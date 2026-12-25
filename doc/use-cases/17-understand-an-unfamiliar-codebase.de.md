# Eine quellenbelegte Karte einer unbekannten Codebasis bauen

Baue eine quellenbelegte Karte einer unbekannten Codebasis, von Einstiegspunkten und Zustandshoheit bis zu Tests und einem Ausführungspfad.

## Das Problem

Du kommst in ein Team mit einem Altrepository und musst etwas ändern, bevor du verstehst, wie es zusammenhängt. Die README beschreibt das Produkt,
sagt aber nicht, wo Anfragen ankommen, welcher Code den Zustand besitzt oder welche Tests zählen. Nutze ein dauerhaftes Gespräch, um vom Dateibaum
zu einem konkreten Ausführungspfad zu kommen, und halte Quellbelege getrennt von Vermutungen.

## Was du einrichtest

- [Projektanweisungen und Vorlagenvariablen](../usage/03-configuration.de.md) in `AGENTS.md`.
- [Variablenansicht](../reference/01-cli-reference.de.md) mit `octomind vars`.
- [Eine eigene Rolle](../usage/06-roles.de.md) mit einem [lokalen Tool zum Dateilesen](../usage/17-local-tools.de.md).
- [Ansicht von Kontext und Modell](../reference/02-session-commands.de.md) mit `/context` und `/info`.
- [Eine benannte Sitzung](../usage/05-sessions.de.md), die du beim Einarbeiten fortsetzen kannst.

## Voraussetzungen

Nutze Bash unter macOS oder Linux aus der Wurzel des Repositorys, das du verstehen willst. Das Repository muss schon verfolgte Quelldateien und eine
`README.md` haben. Prüfe Werkzeuge und Anmeldung:

```bash
octomind --version
octomind login
git --version
bash --version
command -v cat chmod
```

Bestätige Checkout und README vor dem Start. `git ls-files` sollte Quellpfade drucken:

```bash
git status --short
git ls-files
test -s README.md
```

Du brauchst die Erlaubnis, den Inhalt dieses Repositorys an den konfigurierten Anbieter zu senden. Für eine lokale Anbietereinrichtung nutze zuerst
[Privaten Code in lokalen Modellsitzungen behalten](18-private-code-with-local-models.de.md). Die folgende Anleitung nutzt deine bestehende
Konfiguration und Zugangsdaten.

## Schritte

### 1. Den Kontext ansehen, den Octomind sammeln kann

Führe die Variablenbefehle in der Repository-Wurzel aus. `{{README}}` kommt aus `README.md` im Arbeitsverzeichnis. `{{GIT_TREE}}` wird aus Gits Liste
verfolgter Dateien gebaut; unverfolgte Quelldateien oder ihr Inhalt sind nicht dabei.

Die ausgeklappte Ansicht sollte deinen README-Text und erkennbare verfolgte Pfade enthalten. Kläre ein falsches Verzeichnis oder eine leere README,
bevor du weitermachst.

```bash
octomind vars
octomind vars --expand
```

### 2. Die Einarbeitungsanweisungen speichern

Speichere diesen Block in `<repository-root>/AGENTS.md`. Existiert die Datei, hänge den Block im Editor an und bewahre die Anweisungen des Teams.
Speichere vor dem Öffnen der neuen Sitzung.

Octomind lädt `AGENTS.md` beim Sitzungsstart als Anweisungsnachricht und löst ihre Variablen auf. Ziel und Belegregeln hier zu halten erspart, sie in
jeder Frage zu wiederholen. Diese Anweisungen lenken das Modell; sie setzen keine Dateisystemberechtigung durch.

```markdown
Onboarding instructions:

Explain this repository to a developer who has not worked on it before.
Do not edit files or run builds, tests, migrations, or deployment commands.
Use read_project_file to inspect tracked text files when you need source evidence.
Cite the path and line number for implementation claims.
Separate README claims, source observations, and unverified behavior.
If you cannot establish a fact, say what file or runtime check would settle it.
Explain unfamiliar project terms when you first use them.

Tracked project files:
{{GIT_TREE}}

Project overview:
{{README}}
```

### 3. Der Rolle eine Möglichkeit zum Lesen von Quellen geben

Lege `<repository-root>/.agents/tools/read_project_file` an. Dieser Wrapper prüft vor dem Lesen, dass ein Pfad verfolgt ist, und fügt Zeilennummern für
Zitate hinzu. Sein einziges Argument ist ein Pfad relativ zur Projektwurzel.

Halte dieses Tool für Quelltext. Eine riesige erzeugte Datei oder ein Binary ist kein nützlicher Einarbeitungskontext. Der Wrapper ist ein bequemer
Leser, keine Sicherheits-Sandbox; verfolgte Symlinks können anderswohin zeigen.

```bash
mkdir -p .agents/tools
cat > .agents/tools/read_project_file <<'EOF'
#!/usr/bin/env bash
# @description Read a tracked text file with line numbers to support repository explanations.
# @param *path string Path of a tracked text file relative to the repository root.

set -euo pipefail
path="${OCTOMIND_PARAM_PATH:?path is required}"
git ls-files --error-unmatch -- "$path" >/dev/null
cat -n "$OCTOMIND_WORKDIR/$path"
EOF
chmod +x .agents/tools/read_project_file
```

### 4. Eine Rolle für belegbasierte Erklärungen speichern

Finde das aktive Konfigurationsverzeichnis. Dieser Befehl deckt das Standard-Datenverzeichnis und ein ausdrückliches `OCTOMIND_CONFIG_PATH` ab. Führe
ihn in der Shell aus, die du für die übrigen Befehle nutzt:

```bash
tutorial_config_file="${OCTOMIND_CONFIG_PATH:-${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config/config.toml}"
tutorial_config_dir="$(dirname "$tutorial_config_file")"
printf '%s\n' "$tutorial_config_dir/onboarding.toml"
```

Speichere die folgende vollständige Rollendeklaration unter dem gedruckten Pfad `onboarding.toml`. Nutze eine neue Datei; hast du schon eine mit dem
Namen, wähle im selben Verzeichnis einen anderen freien `.toml`-Namen. Octomind führt diese Dateien mit der Hauptkonfiguration zusammen. `core`
ist ein in Octomind eingebauter Server. Eine Rolle braucht mindestens einen MCP-Server, sonst listet Octomind keine Tools für
sie, auch nicht dein lokales.

```toml
[[roles]]
name = "onboarding"
system = """
Help a new teammate understand the current repository.
Read source before explaining implementation details.
Use short explanations and cite file paths with line numbers.
Follow the project onboarding instructions.
"""
welcome = "Ask about one execution path. Working directory: {{CWD}}"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 5. Eine benannte Sitzung öffnen und ihren Anfangskontext ansehen

Validiere die zusammengeführte Konfiguration und starte die Sitzung. Nutze für den ersten Durchlauf einen neuen Namen:

```bash
octomind config --validate
octomind run onboarding --name legacy-map
```

### 6. Prüfen, was der Agent tatsächlich bekommen hat

Tippe jeden Befehl einzeln. `/info` nennt Rolle `onboarding`, Modell und Sitzungsnamen. `/context user` sollte die ausgeklappten Anweisungen samt
README-Inhalt und verfolgtem Baum enthalten. `/mcp full` sollte `read_project_file` mit dem erforderlichen String-Argument `path` enthalten.

`/context` zeigt die Nachrichten, die die Sitzung schon enthält. Dabei werden keine Dateien gelesen.

```text
/info
/context user
/mcp full
```

### 7. Um die kleinste nützliche Repository-Karte bitten

Beginne mit Orientierung, statt den Agenten jede Datei erklären zu lassen. Sende diese Nachricht und warte die Antwort ab. Du willst drei Pfade zum
nächsten Ansehen, mit klarer Trennung zwischen dem, was die README sagt, und dem, was die Quelle belegt.

```text
I am new to this repository. From the README and tracked tree, explain its purpose in five sentences.
Then identify three files worth reading first and explain why. Label filename-based guesses as guesses.
Use read_project_file to inspect the most likely entry point before describing how execution begins.
```

### 8. Einem Ausführungspfad folgen und die Erklärung prüfen

Sende diese Fragen nacheinander und warte jede Antwort ab. Die erste engt den Umfang ein; die zweite prüft einen Zweig, den eine Übersicht oft
auslässt; die dritte verbindet die Erklärung mit Tests.

Das Repository bestimmt die Antworten. Akzeptiere keine erfundenen Dateinamen und keine Behauptung, Tests seien bestanden, wenn die Sitzung nur
ihre Quelle gelesen hat.

```text
Choose one common operation shown by the entry point. Read its implementation and follow it to its result.
Explain the callers, state changes, and return value. Cite path:line for every link in the chain.
What happens when that operation receives invalid input? Read the relevant branch before answering.
Which tracked tests cover this operation? Read their assertions and distinguish coverage from a passing test run.
```

### 9. Den Stand sichern und fortsetzen

Bitte im Gespräch um eine knappe Übergabe und beende dann. Warte die Übergabe ab, bevor du `/exit` tippst:

```text
Summarize the execution path we established, the source files we read, and three unresolved questions.
Suggest the next file to read. Do not modify files or execute tests.
/exit
```

Setze aus derselben Repository-Wurzel fort. Ohne Rolle beim Fortsetzen bleibt die gespeicherte Rolle der Sitzung:

```bash
octomind run --resume legacy-map
```

## Prüfen, ob es funktioniert

Sieh in der fortgesetzten Sitzung Identität und erfasste Tool-Ergebnisse an:

```text
/info
/context tool
```

Suche Sitzung `legacy-map`, Rolle `onboarding` und Ergebnisse des Dateilesens aus dem früheren Gespräch. Stelle eine Anschlussfrage zum gewählten Pfad;
die Übergabe sollte im Gespräch noch da sein. Prüfe eine zitierte Zeile gegen die echte Datei im Editor, bevor du die Erklärung für eine Änderung
nutzt.

## Varianten

- **Ein anderes Teilsystem.** Starte `octomind run onboarding --name billing-map` und richte dich auf eine andere Operation. Ein schon genutzter Name setzt jenes Gespräch fort, statt ein leeres zu beginnen.
- **Kürzerer Startkontext.** Behalte die README in `AGENTS.md` und entferne `{{GIT_TREE}}`, wenn der verfolgte Baum zu groß ist. Nenne in der ersten Frage wenige relevante Pfade.
- **Zur jüngsten Arbeit zurück.** Nutze `octomind run --resume-recent` aus demselben Arbeitsverzeichnis oder `octomind run --resume` ohne Sitzungsnamen für die interaktive Auswahl.

## Fehlersuche

**Der Baum ist leer oder eine Datei fehlt.** `{{GIT_TREE}}` nutzt `git ls-files`. Prüfe, ob du im beabsichtigten Checkout bist und die Datei verfolgt ist.
Eine unverfolgte Datei musst du separat liefern; auch der Leser verlangt verfolgte Pfade.

**Neue Anweisungen erscheinen nicht.** Speichere `AGENTS.md` in der Wurzel des Arbeitsverzeichnisses der Sitzung und starte eine neue benannte
Sitzung. Nimm nicht an, dass Ändern der Datei ein bestehendes Gespräch umschreibt. Prüfe den geladenen Text mit `/context user`.

**Der Agent kann keine Quellen lesen.** Sieh in `/mcp full`, prüfe das Ausführbar-Bit des Wrappers und dass die Rolle `onboarding` weiter auf den
ausgelieferten Server `core` verweist. Ein fehlender Tool-Aufruf ist etwas anderes als ein Aufruf, der scheiterte, weil der Pfad unverfolgt ist.

**Die Erklärung klingt sicher, hat aber keine Belege.** Bitte den Agenten, die zitierte Datei zu lesen und die relevanten Zeilen zu zitieren. Eine
README beschreibt beabsichtigtes Verhalten, ein Testkörper eine Zusicherung; keines belegt ein aktuelles Laufzeitergebnis. Halte unbelegte
Schlüsse bei den offenen Fragen der Übergabe.

## Siehe auch

- [Konfiguration](../usage/03-configuration.de.md)
- [CLI-Referenz](../reference/01-cli-reference.de.md)
- [Rollen](../usage/06-roles.de.md)
- [Lokale Tools](../usage/17-local-tools.de.md)
- [Sitzungsbefehle](../reference/02-session-commands.de.md)
- [Sitzungen](../usage/05-sessions.de.md)
