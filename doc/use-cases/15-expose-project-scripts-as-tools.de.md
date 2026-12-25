# Den Agenten deine Projektprüfungen richtig ausführen lassen

Biete Projektskripte als typisierte lokale Tools an, damit KI-Coding-Agenten in deinem Repository die richtigen Builds, Tests und Releases
ausführen.

## Das Problem

Dein Team hat schon Skripte für Builds, Tests und Releases, aber eine neue Agentensitzung kennt weder Namen noch Argumente. Du erklärst immer wieder
dieselben Befehle, und der Agent nimmt manchmal stattdessen einen allgemeinen Testbefehl, der die Prüfungen deines Projekts auslässt. Gib deinem
Skript eine auffindbare Beschreibung und typisierte Argumente, damit der Agent es direkt aufrufen kann.

## Was du einrichtest

- [Lokale Tools](../usage/17-local-tools.de.md), entdeckt aus `.agents/tools/` in deinem Arbeitsverzeichnis.
- [Tool-Beschreibungen und Argumentschemata](../usage/17-local-tools.de.md), erzeugt aus Skript-Headern.
- [MCP-Ansicht](../reference/02-session-commands.de.md) mit `/mcp list` und `/mcp full`.
- [Gepipte Sitzungen](../usage/05-sessions.de.md), um dieselbe Prüfung aus dem Terminal zu wiederholen.

## Voraussetzungen

Nutze macOS oder Linux mit Bash und den üblichen Kommandozeilenwerkzeugen. Prüfe Programm und Shell:

```bash
octomind --version
bash --version
command -v mkdir cat chmod test printf
```

Melde dich beim Octomind-Hub an, dem Modelldienst, den die Standardeinrichtung nutzt. Bist du nicht angemeldet, startet dieser Befehl eine Anmeldung im
Browser; sonst meldet er, dass du schon angemeldet bist:

```bash
octomind login
```

Du nutzt den Standard-Agenten `assistant` aus dem eingebauten Tap und dein konfiguriertes Modell. Prüfe die Konfiguration, bevor du Dateien anlegst:

```bash
octomind config --validate
```

Suche `Configuration is valid.` Für das Beispielskript braucht es keinen externen MCP-Server und keinen Paketmanager.

## Schritte

### 1. Ein kleines Projekt mit echtem Prüfskript anlegen

Führe diese Befehle in Bash in einem Verzeichnis für Experimente aus. Nutze ein neues Verzeichnis, damit das Beispiel keine Skripte eines
vorhandenen Projekts überschreibt. Die Prüfung stellt fest, dass die README des Projekts existiert und Inhalt hat.

```bash
mkdir octomind-tools-lab
cd octomind-tools-lab
mkdir -p scripts .agents/tools
printf '%s\n' '# Tools lab' 'A project with a bespoke documentation check.' > README.md
cat > scripts/check.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail

suite="${1:?suite is required}"
verbose="${2:-false}"

if [[ "$suite" != "docs" ]]; then
  printf 'Unsupported suite: %s; choose docs\n' "$suite" >&2
  exit 2
fi

if [[ ! -s README.md ]]; then
  printf 'README.md is missing or empty\n' >&2
  exit 1
fi

if [[ "$verbose" == "true" ]]; then
  printf 'Checked README.md from the project root\n'
fi
printf 'PASS: docs\n'
EOF
bash scripts/check.sh docs true
```

### 2. Das Skript als lokales Tool verpacken

Speichere die folgende Hülle unter `octomind-tools-lab/.agents/tools/project_check`. Ihr Dateiname wird zum Tool-Namen. Nutze Buchstaben, Ziffern,
Unterstriche oder Bindestriche; hänge dem Dateinamen keine Endung `.sh` an.

Der zusammenhängende Kommentarblock liefert das Schema. `*suite` macht das String-Argument erforderlich. `verbose` ist ein optionaler Boolean. Das
Skript prüft seine Eingaben trotzdem selbst; ein Schema ersetzt keine Prüfung im Skript.

```bash
cat > .agents/tools/project_check <<'EOF'
#!/usr/bin/env bash
# @description Run the project's documentation checks. Use suite docs; report the real exit result.
# @param *suite string Check suite to run. The supported value is docs.
# @param verbose boolean Include the names of checked files. Defaults to false.

set -euo pipefail
: "${OCTOMIND_PARAM_SUITE:?suite is required}"

exec bash scripts/check.sh \
  "$OCTOMIND_PARAM_SUITE" \
  "${OCTOMIND_PARAM_VERBOSE:-false}"
EOF
chmod +x .agents/tools/project_check
```

### 3. Die Hülle prüfen, bevor ein Modell sie nutzt

Octomind führt die Hülle mit dem Arbeitsverzeichnis der Sitzung als aktuellem Verzeichnis aus. Argumente kommen als JSON-Objekt auf stdin und als
Umgebungsvariablen `OCTOMIND_PARAM_<UPPERCASE_NAME>`. Diese Hülle nutzt die Umgebungsform.

Erfolgreiches stdout wird zum Tool-Ergebnis. Exit ungleich null erzeugt ein Fehlerergebnis; stderr kommt mit der Markierung `[stderr]` mit. Erwarte bei
dieser direkten Shell-Prüfung zwei Zeilen: `Checked README.md from the project root`, dann `PASS: docs`.

```bash
OCTOMIND_PARAM_SUITE=docs OCTOMIND_PARAM_VERBOSE=true ./.agents/tools/project_check
```

### 4. Das entdeckte Tool ansehen

Starte die Sitzung aus `octomind-tools-lab`, wo `.agents/tools/` liegt. Ein Skript in einem anderen Arbeitsverzeichnis wird nicht zum Tool dieser
Sitzung.

```bash
octomind run assistant
```

### 5. Das Schema lesen und die Prüfung aufrufen

Tippe die folgenden Einträge einzeln am Prompt von Octomind. `/mcp list` sollte `project_check` unter `local` enthalten. `/mcp full` sollte
Beschreibung, den erforderlichen String `suite` und den optionalen Boolean `verbose` zeigen.

Der letzte Eintrag ist deine Anfrage ans Modell. Ihre Formulierung darf variieren; die erfolgreiche Ausgabe des Skripts ist `PASS: docs`. Prüfe die
echte Tool-Aktivität, bevor du die Zusammenfassung des Agenten akzeptierst.

```text
/mcp list
/mcp full
Call project_check with suite "docs" and verbose true. Report its output and whether it succeeded.
```

### 6. Bestätigen, dass Skriptfehler beim Agenten ankommen

Verlange eine nicht unterstützte Suite. Die Hülle leitet sie ans Skript weiter, das `Unsupported suite: missing; choose docs` nach stderr schreibt und
mit Status 2 endet. Der Agent sollte eine gescheiterte Prüfung melden, nicht behaupten, die Doku sei bestanden.

Beende nach der Antwort mit `/exit`.

```text
Call project_check with suite "missing". Do not change any files; report the tool's error.
/exit
```

### 7. Den erfolgreichen Aufruf ohne interaktive Sitzung wiederholen

Leite den Prompt über stdin. Das Positionsargument von `run` ist die Rolle, nicht die Nachricht. Dieser Aufruf nutzt dasselbe Arbeitsverzeichnis und
entdeckt dieselbe Hülle.

```bash
printf '%s\n' 'Call project_check with suite "docs" and verbose true. Report the result.' | \
  octomind run assistant --format plain
```

## Prüfen, ob es funktioniert

Starte eine weitere Sitzung in `octomind-tools-lab`:

```bash
octomind run assistant
```

Sieh dir das Schema an und verlange einen Aufruf:

```text
/mcp full
Call project_check with suite "docs" and verbose false.
```

Suche `project_check`, seine zwei Parameter und ein erfolgreiches Tool-Ergebnis mit `PASS: docs`. Ein Satz, der ohne Tool-Aufruf Erfolg behauptet,
belegt weder Entdeckung noch Ausführung.

## Varianten

- **Vorhandenes Testskript.** Ersetze den Aufruf `exec bash scripts/check.sh` der Hülle durch das dokumentierte Skript deines Teams und unterstützte Argumente. Lass Parameterwerte in Anführungszeichen und behalte den Exit-Status.
- **Build- oder Deployment-Skript.** Lege eine eigene ausführbare Hülle mit eigenem Namen und eigener Beschreibung an. Hat dein Deployment-Skript einen dokumentierten Dry-Run-Modus, biete ihn ausdrücklich an, bevor du echte Deployments erlaubst.
- **Strukturierte Argumente.** Nutze Header-Typen `array` oder `object` und parse das stdin-JSON im Skript. Komplexe Werte stehen auch als JSON-Strings in den Umgebungsvariablen.
- **Automatisierung.** Nutze den gepipten Befehl aus Schritt 7 in einem Job mit Zugangsdaten und Projekt-Checkout. Wähle `--format jsonl`, wenn der Empfänger strukturierte Sitzungsereignisse braucht.

## Fehlersuche

**Das Tool fehlt in `/mcp list`.** Prüfe Arbeitsverzeichnis, Ausführbar-Bit und Dateinamen. Der Header braucht ein nicht leeres `@description`. Halte
alle Header-Tags zusammen, vor der ersten Leerzeile nach Headerbeginn und vor ausführbaren Anweisungen. Nur die ersten 80 Zeilen werden gelesen. Der
Standard-Agent `assistant` hat MCP-Server; eine eigene Rolle ohne MCP-Server bekommt keine lokalen Tools.

**Das Skript sieht ein leeres Argument.** Nutze `OCTOMIND_PARAM_SUITE`, nicht `SUITE`. Optionale Parameter können fehlen, gib ihnen in der Hülle
Standards. Behalte die Prüfung des Pflichtarguments, auch wenn der Header `suite` als erforderlich markiert.

**Die Hülle funktioniert von Hand, findet in der Sitzung aber keine Projektdateien.** Relative Pfade zählen ab dem Arbeitsverzeichnis der Sitzung,
nicht ab `.agents/tools/`. Starte Octomind in der Projektwurzel oder nutze in der Hülle die bereitgestellte Variable `OCTOMIND_WORKDIR`.

**Ein langes Skript läuft in den Timeout.** Die Ausführung lokaler Tools hat einen Timeout von 300 Sekunden. Teile die Arbeit in begrenzte Prüfungen
oder nutze dein Job-System für Längeres. Ein Kommentar `timeout` im Header konfiguriert die Grenze nicht.

## Siehe auch

- [Lokale Tools](../usage/17-local-tools.de.md)
- [MCP-Tools](../usage/07-mcp-tools.de.md)
- [Sitzungsbefehle](../reference/02-session-commands.de.md)
- [Sitzungen](../usage/05-sessions.de.md)
