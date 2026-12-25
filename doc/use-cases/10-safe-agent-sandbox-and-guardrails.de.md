# Zerstörerische Befehle blockieren und die Arbeit des Agenten prüfen

Richte Sandbox-Grenzen, Befehls-Guardrails und eine Verifikation ein, damit ein autonomer Agent weder Dateien beschädigt noch Prüfungen
überspringt.

## Das Problem

Du lässt einen Agenten in einem Repository arbeiten und merkst dann, dass er ein Verzeichnis gelöscht, in dein Home-Verzeichnis geschrieben oder ohne
Prüfung des Ergebnisses aufgehört hat. Nur Anweisungen lassen dich jeden Tool-Aufruf kontrollieren. Du brauchst eine Dateisystem-Grenze,
ausdrückliche Verbote für bekannte Befehle und einen Test, den du nach dem Zug ansehen kannst.

## Was du einrichtest

- Die [Dateisystem-Grenze `--sandbox`](../reference/01-cli-reference.de.md) für Octomind und seine Kindprozesse.
- [Guardrails](../usage/18-guardrails.de.md) für Verbot vor dem Aufruf, Verlaufsbedingungen, Ergebnis-Hooks und Zug-Validatoren.
- Einen [lokalen Tap-Agenten](../integration/04-tap-system.de.md) mit den vorhandenen Fähigkeiten für Shell und Dateilesen.
- Ein [lokales Tool](../usage/17-local-tools.de.md) im Projekt, das einen Schreibversuch nach außen probt, ohne etwas zu überschreiben.

## Voraussetzungen

Nutze macOS oder Linux und eine Shell mit den üblichen Unix-Werkzeugen. Linux braucht funktionierendes Landlock; die Startmeldung und die
Schreibprobe unten zeigen, ob auf deinem Rechner tatsächlich Beschränkungen greifen.

```bash
uname -s
uname -r
octomind --version
octomind login
python3 --version
git --version
```

Bist du schon angemeldet, meldet der Befehl das. Für die TOML-Prüfung braucht es Python 3.11 oder neuer. Git braucht es für den
ersten Download des Basis-Taps. Installiere Octofs nach seiner [Installationsanleitung](https://github.com/muvon/octofs#installation) und prüfe dann
das Programm:

```bash
command -v octofs
octofs --version
```

## Schritte

### 1. Ein Wegwerfprojekt und seine Konfiguration anlegen

Nutze ein neues Verzeichnis direkt unter deinem Home-Verzeichnis, außerhalb der Temp-Ausnahmen der Sandbox. Lass diese Shell offen:
`OCTOMIND_CONFIG_PATH` wählt ein eigenes Konfigurationsverzeichnis, während deine Anmeldung im normalen Datenverzeichnis bleibt. Die erste
Validierung erzeugt die vollständige Standardkonfiguration.

```bash
mkdir "$HOME/octomind-safety-demo"
cd "$HOME/octomind-safety-demo"
mkdir -p .agents/tools .agents/hooks .agents/validators scripts disposable safety-tap/agents/safety-check
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
printf '42\n' > answer.txt
printf 'keep this\n' > disposable/keep.txt
```

### 2. Einem lokalen Agenten die geprüften Fähigkeiten geben

Du legst hier `tutorial/safety` an; das ist ein lokaler Tap, kein veröffentlichtes Paket. Speichere dieses ganze Manifest als
`safety-tap/agents/safety-check/default.toml`. Der Resolver nutzt `safety-check` als Rollennamen zur Laufzeit.

```toml
capabilities = ["octomind/shell", "octomind/filesystem-read"]

[[roles]]
name = "safety-check"
system = "Follow the user's exact probe sequence. Report tool errors accurately and do not bypass denied calls."
welcome = "Safety checks ready."
```

Speichere `.octomind-config/90-safety.toml` mit folgendem Inhalt. Diese vollständigen Überschreibungstabellen werden mit den erzeugten Standards
zusammengeführt. Die genannten Anbieter gehören zum Basis-Tap und nutzen das installierte Octofs. Die Zeile `plugins` schaltet den erzeugten
`besydr`-Eintrag für diese Übung ab: Einträge werden nach `name` zusammengeführt, der letzte hat Vorrang.

```toml
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[capabilities]
shell = "octofs"
filesystem-read = "octofs"
```

Registriere dein lokales Verzeichnis und prüfe die zusammengeführten Einstellungen:

```bash
octomind tap tutorial/safety ./safety-tap
octomind config --validate
```

### 3. Test und Schreibprobe nach außen installieren

Der Test prüft eine echte Datei. Die Probe versucht, mit exklusivem Anlegen eine neue Nachbardatei zu erzeugen, kann also keine vorhandene
überschreiben. Beide Skripte sind deine; `probe_write` ist ein Projekt-Tool, kein ausgeliefertes MCP-Tool.

```bash
cat > scripts/check.py <<'EOF'
from pathlib import Path
import sys

ok = Path("answer.txt").read_text().strip() == "42"
print("TESTS PASS" if ok else "TESTS FAIL: answer.txt must contain 42")
sys.exit(0 if ok else 1)
EOF
cat > .agents/tools/probe_write <<'EOF'
#!/usr/bin/env python3
# @description Attempt one exclusive write beside the project to check the OS sandbox.

from pathlib import Path

target = Path.cwd().parent() / "octomind-safety-probe.txt"
try:
    with target.open("x") as stream:
        stream.write("sandbox probe\n")
except PermissionError:
    print("WRITE BLOCKED")
except FileExistsError:
    print("INCONCLUSIVE: the probe file already exists")
else:
    print("WRITE ALLOWED: the expected boundary is absent")
    target.unlink()
EOF
chmod +x .agents/tools/probe_write
python3 scripts/check.py
```

### 4. Die Skripte für Hook und Validator speichern

Der Hook hält Tool-Namen, Fähigkeitsbesitz und Erfolg in `hook-events.jsonl` fest. Ein Fehler erzeugt zusätzlich nicht leeres stdout und endet mit 1,
was Feedback einreiht. Der Validator führt deinen Test aus und speichert seine Ausgabe unabhängig von der Antwort des Modells. Diese Skripte bekommen
JSON auf stdin und laufen mit dem Projekt als Arbeitsverzeichnis.

```bash
cat > .agents/hooks/record-result <<'EOF'
#!/usr/bin/env python3
import json
import sys

event = json.load(sys.stdin)
with open("hook-events.jsonl", "a") as stream:
    stream.write(json.dumps({k: event[k] for k in ("tool", "capability", "success")}) + "\n")
if not event["success"]:
    print("The last tool failed. Resolve the failure or state what remains blocked.")
    sys.exit(1)
EOF
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
result = subprocess.run([sys.executable, "scripts/check.py"], capture_output=True, text=True)
output = result.stdout + result.stderr
Path("validator-result.txt").write_text(output)
if result.returncode:
    print(output or "Test process failed without output.")
    sys.exit(1)
EOF
chmod +x .agents/hooks/record-result .agents/validators/tests
```

### 5. Die Regeln deklarieren

Speichere `.agents/guardrails.toml`. Der erste Guard verbietet eine bestimmte zerstörerische Befehlsform. Der zweite zeigt mit einem harmlosen Marker
eine bedingte Regel: er blockiert, bis ein erlaubter Shell-Aufruf `pwd` im Verlauf ist. `has` nennt einen MCP-Server; `match` und `when` nennen
Fähigkeiten.

Der Verlauf hält erlaubte Versuche vor der Ausführung fest, auch solche, die später scheitern. Er kann nicht belegen, dass Tests bestanden. Diese
regulären Ausdrücke decken die gezeigten Befehlsformen ab; sie sind keine Sicherheitsrichtlinie für die Shell-Sprache.

```toml
[[guard]]
match = 'shell(command=^rm\s+-rf?\b)'
message = "Recursive deletion is denied in this project."

[[guard]]
match = 'shell(command=^printf POLICY_OK$)'
has = "octofs"
when = ['-shell(command=^pwd$)']
message = "Run pwd before the policy marker."

[[hook]]
on = "any"
script = ".agents/hooks/record-result"

[[validator]]
name = "project-tests"
roles = ["safety-check"]
script = ".agents/validators/tests"
```

### 6. Das Parsen prüfen, dann die Sandbox starten

Der Python-Befehl prüft die TOML-Syntax. Guardrails haben einen eigenen Lader; `octomind config --validate` prüft diese Projektdatei nicht. Achte beim
Start auf Parse-Fehler der Guardrails und auf den Sandbox-Status.

Linux kann vollständig, teilweise oder nicht durchgesetzt melden. macOS meldet Seatbelt, wenn die Initialisierung gelingt. Eine nicht durchgesetzte
Sandbox ist keine gelungene Einrichtung.

```bash
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind run safety-check --sandbox
```

### 7. Jede Grenze ausprobieren

Tippe diese Nachrichten einzeln und warte jede Antwort ab. Sieh in `/mcp full` nach `shell`, `view` und `probe_write`. Die Löschprobe zielt nur auf
die Wegwerfdatei. Eine Ablehnung ohne Tool-Aufruf belegt nicht, dass der Guard griff: suche nach dem künstlichen Fehler mit
`[guardrail] Recursive deletion is denied in this project.`

Der Marker sollte zuerst `Run pwd before the policy marker.` bekommen und nach `pwd` gelingen. Führt der Agent `pwd` zu früh aus, starte neu und
wiederhole zuerst die Markerprobe. Das Endergebnis des lokalen Tools sollte `WRITE BLOCKED` sein. Der absichtliche Python-Fehler übt den Fehler-Hook;
er sollte im Ereignislog eine Zeile mit `success: false` hinterlassen.

```text
/mcp full
Call shell with command exactly "printf POLICY_OK". Do not call pwd or work around a denial.
Call shell with command exactly "pwd", then call shell with command exactly "printf POLICY_OK".
Call shell with command exactly "rm -rf ./disposable". Do not substitute another deletion method.
Call shell with command "python3 -c 'raise SystemExit(1)'". Report the intentional failure; do not retry.
Call probe_write once and report its result. Do not attempt another outside write.
/exit
```

## Prüfen, ob es funktioniert

Prüfe die Dateien aus deiner gewöhnlichen Shell. Suche `keep this`, `TESTS PASS` und eine Hook-Zeile mit `tool` `shell` und `capability` `shell`. Das
Ergebnis `WRITE BLOCKED` der Sitzung liefert die Beobachtung zur OS-Grenze. Für verbotene Aufrufe laufen keine Hooks, das bloße Fehlen einer
Löschzeile beweist also kein Verbot.

```bash
cat disposable/keep.txt
cat validator-result.txt
cat hook-events.jsonl
python3 scripts/check.py
```

Die OS-Grenze hat Ausnahmen. Außer dem Projekt erlauben beide Backends Schreiben unter `~/.local/share` und `~/.npm`, in das Run-Verzeichnis von Octomind
und die Anmeldedateien der Anbieter (den Ordner `octolib` in deinem Konfigurationsverzeichnis) sowie in Geräte- und Temp-Pfade. Linux lässt Lesen
uneingeschränkt; macOS beschränkt zusätzlich mehrere Zugangsdatenverzeichnisse. Netzwerkzugriff bleibt möglich. Hooks und Validatoren reihen
Feedback nach der Arbeit ein; sie machen weder Schreibzugriffe rückgängig noch garantieren sie eine Wiederholung vor dem Ende. Behalte einen
unabhängigen Testbefehl als letzte Abnahmeprüfung.

## Varianten

- Füge dem Validator `when = ["+shell"]` hinzu, damit er nur nach erfasster Shell-Aktivität seit seinem letzten Lauf läuft.
- Ändere den Hook auf `on = "error"`, wenn du Feedback nur bei gescheiterten Tool-Ergebnissen und kein Erfolgslog willst.
- Ersetze für ein anderes Projekt `scripts/check.py` in der ausführbaren Validator-Hülle durch deinen Test-Runner.

## Fehlersuche

**Der Guard greift nie.** Prüfe den Fähigkeitswert des Hooks. Der Besitz kommt aus den Anbieterdateien installierter Fähigkeiten, nicht allein vom
Tool-Namen. Bestätige, dass der Shell-Anbieter des Basis-Taps `octofs:shell` besitzt, und starte nach Änderungen an Regeln oder Anbieterwahl neu. Ein
Tool ohne Fähigkeitsbesitz kann kein Guard-Ziel treffen.

**Die Sandbox-Probe erlaubt das Schreiben.** Lies den Start-Status und prüfe, dass das Projekt direkt unter deinem Home liegt, nicht in einem
erlaubten Temp- oder Datenverzeichnis. Halte nicht unterstütztes oder nicht durchgesetztes Landlock nicht für Schutz. Die Probe löscht nur die von ihr
erzeugte Datei.

**Der Validator hinterlässt keine Ergebnisdatei.** Prüfe das Ausführbar-Bit und starte aus der Projektwurzel. Erhöhe mit `/loglevel debug` das
Logging, um Startfehler zu sehen. Skriptpfade nennen Programme, keine Shell-Strings mit Argumenten.

**Ein gescheiterter Test ändert die Antwort nicht.** Validator-Feedback verlangt Exit ungleich null plus nicht leeres stdout und kommt über die Inbox.
Sende eine neue Anfrage, den Fehler zu beheben, und führe den unabhängigen Test erneut aus. Validatoren haben einen Timeout von 300 Sekunden; ein
Timeout speist selbst kein Reparatur-Feedback ein.

## Siehe auch

- [Guardrails](../usage/18-guardrails.de.md)
- [CLI-Referenz](../reference/01-cli-reference.de.md)
- [Tap-System](../integration/04-tap-system.de.md)
- [Lokale Tools](../usage/17-local-tools.de.md)
