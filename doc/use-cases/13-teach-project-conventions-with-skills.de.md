# Projektkonventionen anwenden, ohne sie in jeder Sitzung zu wiederholen

Verpacke Projektkonventionen als feste Anweisungen, wiederverwendbare Skills und ausführbare Prüfungen, die in jeder passenden Sitzung gelten.

## Das Problem

Du korrigierst immer wieder dieselben Änderungen: Hilfsfunktionen haben den falschen Stil, der Domänencode importiert Transportbibliotheken, und der Agent erklärt eine plausibel wirkende Umsetzung für fertig. Die Regeln in jedem Prompt zu wiederholen kostet Zeit und lässt trotzdem Lücken. Du brauchst feste
Projektanweisungen, einen Skill, der bei passender Arbeit aktiviert wird, und eine ausführbare Prüfung.

## Was du einrichtest

- Beim Sitzungsstart geladene [Anweisungen in `AGENTS.md`](../usage/03-configuration.de.md).
- Einen [Skill im eigenen Namensraum mit Aktivierungsregeln auf Inhalt](../usage/15-skills.de.md).
- Einen [lokalen Tap](../integration/04-tap-system.de.md) (ein Ordner mit Agenten und Skills, den Octomind lädt) mit dem Skill
  und seinem Validator, einem Skript, das das Ergebnis prüft.
- [Ansehen und Umschalten mit `/skill`](../reference/02-session-commands.de.md).
- Einen ausdrücklich konfigurierten [MCP-Server](../usage/07-mcp-tools.de.md) zum Lesen von Dateien und Ausführen von Befehlen.

## Voraussetzungen

Nutze macOS oder Linux, eine Unix-Shell und Python 3.11 oder neuer:

```bash
octomind --version
octomind login
python3 --version
```

Installiere Octofs nach seiner [Installationsanleitung](https://github.com/muvon/octofs#installation). Prüfe das Programm und exportiere seinen
gefundenen Pfad für den Konfigurationswert `{{ENV:TUTORIAL_OCTOFS}}`:

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

Kein entferntes Skill-Paket nötig. Du schreibst unten den lokalen Tap und seinen Skill selbst.

## Schritte

### 1. Das Projekt und seine festen Anweisungen anlegen

Die Testdatei hat eine Funktion für Kundenbezeichnungen, die fälschlich umgebenden Leerraum behält. Die Grenze des Projekts ist einfach:
`domain.py` enthält reine Funktionen, Namen nutzen snake_case.

```bash
mkdir "$HOME/octomind-conventions-demo"
cd "$HOME/octomind-conventions-demo"
mkdir -p project-tap/agents/conventions/skills/customer-domain
cat > domain.py <<'EOF'
def customer_label(customer_name):
    return customer_name
EOF
cat > AGENTS.md <<'EOF'
Keep domain.py independent of transport, database, and filesystem code.
Preserve the public customer_label(customer_name) function.
Change only domain.py for this exercise. Do not weaken check_conventions.py.
Run python3 check_conventions.py after your final edit and report its result.
EOF
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. Eine ausführbare Definition der Konventionen schreiben

Diese Prüfung kontrolliert jeden Funktionsnamen und Parameter, weist Importe im Domänenmodul ab und prüft das Verhalten der Kundenbezeichnung. Sie
prüft die entstandene Datei, eine gut geschriebene Endantwort erfüllt sie also nicht allein.

Der erste Lauf muss scheitern, weil `customer_label("  Ada  ")` den umgebenden Leerraum zurückgibt.

```bash
cat > check_conventions.py <<'EOF'
import ast
from pathlib import Path
import re
import runpy
import sys

def check():
    tree = ast.parse(Path("domain.py").read_text())
    for node in ast.walk(tree):
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            raise ValueError("domain.py must remain import-free")
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.name):
                raise ValueError("function names must use snake_case")
        if isinstance(node, ast.arg):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.arg):
                raise ValueError("parameter names must use snake_case")
    namespace = runpy.run_path("domain.py")
    label = namespace["customer_label"]
    if label("  Ada  ") != "Ada":
        raise ValueError("customer_label must strip surrounding whitespace")
    if label(customer_name="Ada Lovelace") != "Ada Lovelace":
        raise ValueError("customer_label must preserve internal spaces")

try:
    check()
except Exception as error:
    print(f"CONVENTIONS FAIL: {error}")
    sys.exit(1)
print("CONVENTIONS PASS")
EOF
python3 check_conventions.py
```

### 3. Den Skill und seine Aktivierungsregel schreiben

Speichere `project-tap/agents/conventions/skills/customer-domain/SKILL.md` mit genau dem folgenden Inhalt. Verzeichnis und Name im Frontmatter müssen
übereinstimmen. `name` und `description` sind beide Pflicht.

Der Pfad des Skills bindet ihn an den Namensraum `conventions`, passend zum Namen der lokalen Rolle, die du anlegst. Lasse `domains:` im
Tap-Skill weg. Die beiden Prüfungen in einer Regelzeile sind UND: `domain.py` muss existieren und die neue Anfrage muss das Wort `customer` enthalten.
Getrennte Regelzeilen wären ODER.

```markdown
---
name: customer-domain
description: Implement customer domain functions with the project's naming and dependency conventions.
rules:
  - file(domain.py) content(customer)
---
Keep domain.py import-free. Put transport and persistence work outside this module.
Use snake_case for every function name and parameter.
Preserve customer_label(customer_name); strip surrounding whitespace and keep internal spaces.
Read the current implementation before editing it.
Run python3 check_conventions.py after the final edit.
Report the observed result. Do not claim a check passed from reading its source.
```

Prüfe, dass du am Entdeckungspfad eine nicht leere Datei gespeichert hast:

```bash
test -s project-tap/agents/conventions/skills/customer-domain/SKILL.md
```

### 4. Den Skill-Validator in den Tap legen

Speichere das Skript mit dem Befehl unten. Skill-Validatoren bekommen `assistant` als erstes Argument und den finalen Assistant-Text auf stdin. Dieser
Validator verbraucht den Text und prüft dann das echte Projekt.

Endet er mit einem Status ungleich null und gibt einen Fehler auf stderr aus (oder auf stdout, wenn stderr leer ist), schickt
Octomind diesen Text an den Agenten zurück, damit er ihn behebt. Exit 0 setzt den Fehlerzähler des Skills zurück.
`skill-validation.json` zeigt, welche Prüfung lief.

```bash
cat > project-tap/agents/conventions/skills/customer-domain/validate <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

sys.stdin.read()
run = subprocess.run([sys.executable, "check_conventions.py"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("skill-validation.json").write_text(
    json.dumps({"exit_code": run.returncode, "output": output}, indent=2)
)
if run.returncode:
    print(output or "The convention check failed without output.", file=sys.stderr)
    sys.exit(1)
EOF
chmod +x project-tap/agents/conventions/skills/customer-domain/validate
printf 'Proposed change.\n' | project-tap/agents/conventions/skills/customer-domain/validate assistant
```

### 5. Automatische Aktivierung und Validierung einschalten

Speichere `.octomind-config/90-conventions.toml`. Diese vollständige Tabelle `[skills]` aktiviert beide Mechanismen mit 60 Sekunden Skript-Timeout
und einem Deckel von drei Fehlschlägen je Skill. Das Feld für den Aktivierungs-Timeout ist reserviert; die gezeigte Datei-/Inhaltsregel wird im
Prozess ausgewertet.

```toml
auto_capabilities = false

[skills]
auto_activation = true
auto_validation = true
activation_timeout = 3
validation_timeout = 60
max_retries = 3

[[roles]]
name = "conventions"
system = "Follow project instructions and active skills. Make the requested change and verify the result."
welcome = "Convention exercise ready."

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

Registriere `project-tap` als lokalen Tap unter dem Namen `tutorial/conventions`. Octomind führt Validatoren derzeit nur für
Skills in Taps aus. Dasselbe Skript unter `.agents/skills` würde nicht laufen.

```bash
octomind tap tutorial/conventions ./project-tap
octomind config --validate
octomind run conventions
```

### 6. Die automatische Aktivierung prüfen und reparieren

Sende die Anfrage als eine Nachricht. Die automatische Aktivierung braucht mindestens acht Nicht-Leerzeichen, und diese Regel
braucht das Wort `customer`. Aktiviert der Skill, kommen seine Anweisungen in den Modellkontext.

Nach der Antwort sollte `/skill` `customer-domain` als aktiv zeigen. Suche die Ausgabe des Konventionsprüfungs-Tools und sieh dir dann unter
„Prüfen, ob es funktioniert“ das gespeicherte Validator-Ergebnis an.

```text
/mcp full
Fix the customer label function so it strips surrounding whitespace and preserves internal spaces.
/skill
/exit
```

### 7. Manuelle Aktivierung in einer frischen Sitzung prüfen

Starte die Rolle erneut. Die Anweisungen in `AGENTS.md` laden unabhängig von der Skill-Aktivierung.

```bash
octomind run conventions
```

Schalte vor dem Senden einer Aufgabe den exakten Skill ein und liste ihn dann. Manuelle Aktivierung wertet die Regeln nicht aus. Nutze in der
Sitzung `conventions` den Namen ohne Präfix, um den Skill samt Validator zu aktivieren. Gibst du denselben Befehl noch einmal ein, ist der Skill wieder aus. Das Listen mit
`/skill` schaltet nichts um.

```text
/skill customer-domain
/skill
Explain the active naming and dependency rules, then run python3 check_conventions.py without editing files.
/exit
```

## Prüfen, ob es funktioniert

Führe die unabhängige Prüfung aus und sieh dir den Eintrag des Skill-Validators an. Erwarte `CONVENTIONS PASS` und einen gespeicherten
`exit_code` von `0`. Der aktive Eintrag in `/skill` belegt das Laden; die JSON-Datei, dass das Skript lief.

```bash
python3 check_conventions.py
python3 -c 'import json; r=json.load(open("skill-validation.json")); print(r["exit_code"]); print(r["output"])'
```

## Varianten

- Für reine Anweisungs-Skills nutze `.agents/skills/customer-domain/SKILL.md` ohne Validator. Projekt-Skills unterstützen automatische Aktivierung mit `domains: conventions` im Frontmatter; die automatische Validator-Suche verlangt weiter einen Tap.
- Lade den registrierten Skill mit `OCTOMIND_SKILLS=customer-domain octomind run conventions` vor. Das überspringt die Aktivierungsregeln und nutzt exakte kommagetrennte Skill-Namen.
- Ersetze die Inhaltsprüfung durch `content(review)`, um bei Review-Anfragen zu aktivieren, oder füge eine zweite Regelzeile für einen weiteren Auslöser hinzu. Halte den Tap-Skill im Namensraum der Rolle (dem Tag vor einem `:`).

## Fehlersuche

**Der Skill ist gelistet, aktiviert aber nie.** Prüfe sein Besitzerverzeichnis, die Regel und die Übereinstimmung von Verzeichnis- und
Frontmatter-Namen. Starte nach dem Hinzufügen neu. Die automatische Aktivierung überspringt Nachrichten mit weniger als acht Nicht-Leerzeichen, etwa „ok“.

**Der Validator läuft nie.** Lasse `validate` im registrierten Tap, aktiviere `auto_validation` und mache das Skript ausführbar.
`/loglevel debug` zeigt Start- und Timeout-Fehler; diese erzeugen selbst kein Reparatur-Feedback.

**Der Agent bekommt keine Korrekturen mehr.** Nach drei erfassten Fehlschlägen wiederholt der Skill-Validator dieses Beispiels nicht mehr. Behebe die
Ursache und starte eine neue Sitzung. Ein Exit ungleich null ohne erfasste Ausgabe liefert kein Feedback.

**Ein anderer Skill-Text lädt.** Taps haben nach dem Namen im Frontmatter Vorrang vor Projekt- und globalen Verzeichnissen. Nutze einen eindeutigen Namen,
identisch zum Verzeichnis. Metadaten `allowed-tools` würden keine MCP-Rechte gewähren.

## Siehe auch

- [Konfiguration und Projektanweisungen](../usage/03-configuration.de.md)
- [Skills](../usage/15-skills.de.md)
- [Tap-System](../integration/04-tap-system.de.md)
- [Sitzungsbefehle](../reference/02-session-commands.de.md)
- [MCP-Tools](../usage/07-mcp-tools.de.md)
