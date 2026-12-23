# Das Ergebnis prüfen, bevor du „fertig“ akzeptierst

Richte eine Abschlussprüfung und ausführbare Checks ein, damit „fertig“ heißt, dass die verlangte Änderung wirklich funktioniert, bevor du das
Ergebnis des Agenten akzeptierst.

## Das Problem

Du bittest einen Agenten, einen Fehler zu beheben, bekommst eine Abschlussmeldung und stellst beim eigenen Testlauf fest, dass der Fehler noch da
ist. Längere Aufgaben machen es schwerer: der Agent verliert Anforderungen aus den Augen oder übersieht Fehler in einem großen Log. Du brauchst eine
an deine Anfrage gebundene Abschlussprüfung und einen Test-Runner, der die echten Dateien prüft.

## Was du einrichtest

- Die Abschlussprüfung, den Plan-Manager und das Verdichten zu großer Klartext-Ergebnisse, die das Plugin Besydr liefert. Eine neue Konfiguration führt das Plugin standardmäßig auf; siehe [Supervisor](../usage/14-supervisor.de.md) und [Mechanik von Besydr](https://besydr.com/docs/mechanics).
- Einen [Guardrail-Validator nach dem Zug](../usage/18-guardrails.de.md), der die Testsuite ausführt.
- Eine [lokale Rolle](../usage/06-roles.de.md) mit ausdrücklich konfiguriertem [MCP-Server](../usage/07-mcp-tools.de.md).

## Voraussetzungen

Nutze macOS oder Linux, eine Unix-Shell und Python 3.11 oder neuer. Prüfe Programm, Anmeldung und Python:

```bash
octomind --version
octomind login
python3 --version
```

Installiere Octofs nach seiner [eigenen Installationsanleitung](https://github.com/muvon/octofs#installation). Es liefert die hier genutzten Tools
`shell` und `view`. Prüfe das Programm und halte seinen gefundenen Pfad in der Umgebung; die MCP-Konfiguration liest diesen von dir gelieferten Wert
mit `{{ENV:TUTORIAL_OCTOFS}}`.

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

## Schritte

### 1. Ein fehlschlagendes Projekt anlegen

Die Anwendung soll Vor- und Nachname mit einem Leerzeichen verbinden. Ihre erste Umsetzung lässt das Leerzeichen weg. Die Testsuite hat einen Fall
mit vollem und einen mit einzelnem Namen. Du erlaubst dem Agenten, die Anwendung zu ändern, während diese Zusicherungen erhalten bleiben.

```bash
mkdir "$HOME/octomind-done-demo"
cd "$HOME/octomind-done-demo"
mkdir -p .agents/validators
cat > names.py <<'EOF'
def full_name(first, last):
    return first + last
EOF
cat > test_names.py <<'EOF'
import unittest
from names import full_name

class NameTests(unittest.TestCase):
    def test_full_name(self):
        self.assertEqual(full_name("Ada", "Lovelace"), "Ada Lovelace")

    def test_single_name(self):
        self.assertEqual(full_name("Ada", ""), "Ada")

if __name__ == "__main__":
    unittest.main()
EOF
python3 -m unittest -v
```

### 2. Prüfen, ob Besydr verbunden ist

Octomind hat keinen eingebauten Supervisor mehr: das Plugin Besydr macht Abschlussprüfung, Plan-Manager und Verdichten. Eine neue Konfiguration führt
es auf, nichts schaltet es also hier ein. Erzeuge eine eigene Konfiguration, behalte deine normale Anmeldung und prüfe, dass sie das Plugin führt:

```bash
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
grep besydr .octomind-config/config.toml
```

Der `besydr`-Eintrag darf kein `enabled = false` haben. Ist das Programm `besydr` nicht installiert, lädt Octomind es beim ersten Gebrauch. Besydr
liest den OctoHub-Schlüssel, den `octomind login` speichert, du setzt also keinen Schlüssel.

In Besydrs eigener Konfigurationsdatei sind Abschlussprüfung (`[gate]`), Plan-Manager (`[plan]`) und Verdichten (`[condense]`) standardmäßig an; siehe
[Konfiguration von Besydr](https://besydr.com/docs/configuration). Besydr behält außerdem standardmäßig Lehren aus Sitzungen; setze dort
`[learning] enabled = false`, wenn diese Übung nicht in deinen Lehrenspeicher soll.

Speichere `.octomind-config/90-completion.toml`. Die vollständigen Tabellen unten werden mit den erzeugten Standards zusammengeführt. Diese Rolle nutzt
ausdrücklich nur den installierten Octofs-Server; kein Entwicklungs-Tap und keine zusätzliche Serverinstallation nötig.

```toml
auto_capabilities = false

[[roles]]
name = "completion"
system = "Complete the requested change and report observed verification. Preserve test assertions."
welcome = "Completion exercise ready."

[roles.mcp]
server_refs = ["octofs"]
allowed_tools = ["octofs:shell", "octofs:view"]

[[mcp.servers]]
name = "octofs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS}}"
args = ["mcp"]
timeout_seconds = 300
tools = []
```

### 3. Den unabhängigen Test-Runner nach dem Zug hinzufügen

Der Validator liest seine JSON-Nutzlast ein, führt die echte Testsuite aus und speichert Exit-Code und Ausgabe. Bei Fehlschlag liefert er nicht
leeres stdout und endet ungleich null, sodass Octomind eine Nachricht `<validation>` einreihen kann. Ein bedingungsloser Validator verwechselt keinen
versuchten Shell-Aufruf mit einem erfolgreichen Testlauf.

```bash
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
run = subprocess.run([sys.executable, "-m", "unittest", "-v"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("validation.json").write_text(json.dumps({"exit_code": run.returncode, "output": output}, indent=2))
if run.returncode:
    print("The project test suite failed. Fix names.py without weakening test_names.py.")
    print(output or "The test process returned no output.")
    sys.exit(1)
EOF
chmod +x .agents/validators/tests
```

Speichere `.agents/guardrails.toml`. Dieser Validator ist unabhängig von `[skills].auto_validation` und läuft nach jedem Assistant-Zug der exakten
Rolle `completion`.

```toml
[[validator]]
name = "name-tests"
roles = ["completion"]
script = ".agents/validators/tests"
```

### 4. Belegen, dass der Validator den ersten Fehler findet

Rufe das Programm direkt mit einem leeren JSON-Objekt auf; dieses Skript braucht keine Nutzlastfelder. Es sollte das Fehlerfeedback ausgeben und
Status 1 liefern. Das gespeicherte JSON sollte einen `exit_code` ungleich null enthalten.

```bash
printf '{}\n' | .agents/validators/tests
cat validation.json
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind config --validate
```

### 5. Dem Agenten einen beobachtbaren Abschlussvertrag geben

Starte die konfigurierte Rolle und sieh dir die Tools an. Die Abschlussprüfung von Besydr vergleicht zulässige Abschlussbehauptungen mit
deiner Anfrage und den erfassten Belegen. Sie kann den Agenten mit einer Liste von Lücken zurückschicken oder den Zug unbestätigt lassen. Sie
verspricht nicht, dass jeder vom Modell geschriebene Abschlusssatz eine bestandene Suite bedeutet.

```bash
octomind run completion
```

Sende die drei Prosazeilen unten als eine Anfrage. Das Shell-Tool kann diese Datei bearbeiten; ein Bearbeitungstool braucht es nicht. Nutze nach der
Antwort `/plan`, um den Plan von Besydr zu sehen, und `/info` für die Zeilen von Besydr. Eine kleine Reparatur darf ohne Plan sein. `/plan` zeigt den
Plan; er erzeugt keinen.

```text
/mcp full
Fix names.py so full_name joins nonempty names with one space. Preserve every assertion in test_names.py.
You may edit names.py and run python3 -m unittest -v. Run that command after the final edit.
Report its exit status and the two tested cases. Do not claim success from source inspection alone.
/plan
/info
```

### 6. Die gespeicherte Prüfung ansehen, bevor du den Abschluss akzeptierst

Warte, bis der Zug fertig ist. Der Guardrail-Validator läuft nach der letzten Assistant-Nachricht und reiht Fehlerfeedback für eine folgende Anfrage
ein; er wandelt das Urteil der Abschlussprüfung nicht synchron in ein Urteil der Testsuite um. Scheitert das gespeicherte Ergebnis, bitte den Agenten
ausdrücklich, es zu beheben.

Die Abschlussprüfung ist so gut wie ihr Modell und kein Code-Review. Deine ausdrückliche Testanforderung und der Validator stellen die stärkere
Laufzeitanforderung dieser Übung her.

```text
Read validation.json with view. If its exit_code is nonzero, fix names.py and rerun python3 -m unittest -v.
Report the observed result and leave any remaining failure explicit.
/exit
```

### 7. Ein größeres Diagnoseergebnis ausprobieren

Erzeuge ein Log mit wiederholten Statuszeilen und einem Fehlermarker. Diese Testdatei liegt weit über Besydrs Standardschwelle zum Verdichten von
5.000 geschätzten Tokens und bleibt unter dem harten Standarddeckel für Tool-Ergebnisse.

```bash
python3 - <<'PY'
from pathlib import Path
lines = [f"status {i}: unrelated background item completed" for i in range(1000)]
lines.insert(300, "FAILURE MARKER: worker-17 missed its deadline")
Path("diagnostic.log").write_text("\n".join(lines) + "\n")
PY
octomind run completion
```

Verlange die ganze Ausgabe, damit Besydr einen Kandidaten zum Verdichten hat. Verdichten braucht einen Agenten, der Dateien lesen kann (diese Rolle
hat `view`): Besydr speichert zuerst das volle Original und nennt seinen Pfad im gekürzten Ergebnis. Die nötigen Zeilen behält es wörtlich. Es darf
alles behalten; ein Kandidat garantiert keine Kürzung.

```text
/loglevel debug
Use shell to run cat diagnostic.log. Identify the failure marker and report its worker name.
If the result is condensed and you need omitted context, use view on the supplied spill-file path.
/info
/loglevel info
/exit
```

## Prüfen, ob es funktioniert

Führe die Suite selbst aus und sieh dir das unabhängige Ergebnis des Validators an. Erwarte, dass beide Tests bestehen und der gespeicherte
`exit_code` gleich `0` ist. Eine richtige Antwort auf die Diagnosebitte nennt `worker-17`.

```bash
python3 -m unittest -v
python3 -c 'import json; r=json.load(open("validation.json")); print(r["exit_code"]); print(r["output"])'
```

## Varianten

- Verlange für abhängige Arbeit eine Umsetzung, ein Kompatibilitäts-Update und eine Verifikation mit getrennten Abnahmebedingungen. Besydr entscheidet, ob ein Plan nützt; sieh ihn zwischen Anfragen mit `/plan` an.
- Ändere `condense.tokens_threshold` oder `condense.adaptive` in Besydrs Konfigurationsdatei und starte dann seinen Server neu, damit er die Datei liest.
- Leite in der CI den Reparatur-Prompt in `octomind run completion --format plain` und führe danach `python3 -m unittest -v` als nächsten CI-Schritt aus. Nutze den Exit-Code des Testprozesses als Abnahmesignal.

## Fehlersuche

**Der Agent sagt „fertig“, aber die Validierung scheitert.** Lies `validation.json` und schicke den Fehlschlag als nächste Anfrage zurück. Wiederholungen
der Abschlussprüfung sind begrenzt (höchstens 3 Prüfungen je Zug), und Feedback nach dem Zug nimmt die angezeigte Antwort nicht zurück. Behalte den
unabhängigen Test.

**Es erscheint kein Plan.** Planung ist die Ausnahme und gehört Besydr. Eine Reparatur mit zwei Tests kann ohne Plan sein. Prüfe `/info` auf die
Zeilen von Besydr und `[plan] enabled` in seiner Konfiguration, statt einen Slash-Befehl zum Planen zu erfinden.

**Nichts wird verdichtet.** Prüfe `condense.tokens_threshold` in Besydrs Konfiguration (Standard `5000`), die echte Ergebnisgröße und ob `view`
verfügbar ist. Nur zulässige Klartext-Ergebnisse werden eingegrenzt. Ein fehlgeschlagener Verdichter-Aufruf oder die Entscheidung, alles zu behalten,
lässt das Ergebnis unverändert.

**Der Validator läuft nie.** Prüfe Rollennamen, Arbeitsverzeichnis des Projekts und Ausführbar-Bit. Nutze `/loglevel debug` für Startfehler.
Parse-Fehler der Guardrails verwerfen die eigenen Regeln; eine gelungene Prüfung der Hauptkonfiguration prüft `.agents/guardrails.toml` nicht.

## Siehe auch

- [Supervisor](../usage/14-supervisor.de.md)
- [Mechanik von Besydr](https://besydr.com/docs/mechanics)
- [Guardrails](../usage/18-guardrails.de.md)
- [Rollen](../usage/06-roles.de.md)
- [MCP-Tools](../usage/07-mcp-tools.de.md)
