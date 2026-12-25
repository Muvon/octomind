# Privaten Code in lokalen Modellsitzungen mit Ollama behalten

Richte lokale Modellsitzungen mit Ollama ein, die privaten Code auf deinem Rechner halten und jeden Wechsel zu einem Cloud-Modell ausdrücklich
machen.

## Das Problem

Du brauchst Hilfe beim Verstehen von privatem Code, aber dein Team darf ihn nicht an ein gehostetes Modell senden. Vielleicht willst du auch
Routine-Erklärungen auf dem eigenen Rechner statt über eine bezahlte API. Einen lokal klingenden Modellnamen zu wählen reicht nicht: Endpunkt,
interne Modellanfragen und jeder spätere Wechsel zu einer Cloud-Rolle zählen.

## Was du einrichtest

- [Routing zum Anbieter Ollama](../usage/04-providers.de.md) über eine ausdrückliche lokale `OLLAMA_API_URL`.
- [Eine isolierte Konfiguration](../usage/03-configuration.de.md) mit einem lokalen Hauptmodell, einem lokalen Modell für die Komprimierung (das Verkleinern eines langen Gesprächs) und
  abgeschaltetem Plugin Besydr.
- [Modellwahl je Rolle](../usage/06-roles.de.md) für private und öffentliche Gespräche.
- [Eine Modellzuordnung je Tap](../integration/04-tap-system.de.md) für einen selbst geschriebenen Agenten.
- [Laufzeit-Überschreibungen und Ansicht](../reference/02-session-commands.de.md) mit `-m` und `/info`.

## Voraussetzungen

Nutze Bash unter macOS oder Linux. Prüfe Octomind, deine bestehende Anmeldung für das spätere Cloud-Beispiel und die Werkzeuge zum Einrichten:

```bash
octomind --version
octomind login
bash --version
git --version
python3 --version
curl --version
```

Installiere Ollama und lade nach seiner [CLI-Dokumentation](https://docs.ollama.com/cli) ein Modell, das dein Rechner ausführen kann. Wähle ein lokal
gespeichertes Modell, kein Cloud-Modell. Prüfe den installierten Befehl und die Modellliste des Servers:

```bash
command -v ollama
ollama ls
curl --fail http://localhost:11434/api/tags
```

Der letzte Befehl sollte ein Array `models` mit deinem Modell liefern, wie in Ollamas [API zum Auflisten](https://docs.ollama.com/api/tags)
dokumentiert. Verfügbarkeit, Speicherbedarf und Funktionen hängen von deiner Installation ab. Du gibst den echten installierten Namen ein, statt
hier ein fest vorgegebenes Modell zu laden. Der Tap-Start braucht außerdem Git und beim ersten Mal Netzzugang zum Laden des eingebauten
Fallback-Taps.

## Schritte

### 1. Ollamas Cloud-Funktionen abschalten

Folge für einen bestehenden Dienst Ollamas [Anleitung zum Abschalten der Cloud](https://docs.ollama.com/faq) und starte ihn neu. Bestätige, dass seine
Logs `Ollama cloud disabled: true` enthalten. Die Einstellung muss den Prozess des Ollama-Servers erreichen, nicht nur Octomind.

Betreibst du den Server von Hand, stoppe zuerst die laufende Instanz und starte dies in einem eigenen Terminal. Lass es laufen, während du im
ursprünglichen weitermachst:

```bash
OLLAMA_NO_CLOUD=1 ollama serve
```

### 2. Das installierte Modell und den lokalen Endpunkt wählen

Gib einen Modellnamen genau wie in `ollama ls` ein, ohne Anbieterpräfix `ollama:`. Die Shell setzt das Präfix für Octomind davor. Zum Beispiel steht
`ollama:glm-5.3` in der Anbieteranleitung, ist aber nur nutzbar, wenn dein Server das Modell wirklich hosten kann. Wähle ein Modell, das du schon
hast.

Standardmäßig schicken `ollama:`-Modelle ihre Anfragen an `https://ollama.com/v1/chat/completions`, also an die Cloud von
Ollama. Setze die volle lokale URL für Chat Completions selbst. Ollama dokumentiert diese API unter
[OpenAI-Kompatibilität](https://docs.ollama.com/api/openai-compatibility).

```bash
printf 'Installed local Ollama model name: '
read -r PRIVATE_OLLAMA_MODEL
test -n "$PRIVATE_OLLAMA_MODEL"
export PRIVATE_MODEL="ollama:$PRIVATE_OLLAMA_MODEL"
export OLLAMA_API_URL='http://localhost:11434/v1/chat/completions'
```

### 3. Eine eigene Konfiguration für diese Sitzungen anlegen

Lege außerhalb deines privaten Repositorys ein neues Experimentverzeichnis an. Octomind erzeugt seine vollständige Standardkonfiguration, wenn das
angegebene Konfigurationsverzeichnis keine TOML-Dateien hat. Deine Anmeldung bleibt verfügbar, weil sich nur der Konfigurationsort ändert, nicht das
Datenverzeichnis.

Die erste Validierung erzeugt und prüft Standards; sie sendet keinen Code-Prompt. Lass diese Shell offen, denn die folgenden Befehle nutzen ihre
Umgebungsvariablen.

```bash
mkdir octomind-private-lab
cd octomind-private-lab
mkdir settings public
export OCTOMIND_CONFIG_PATH="$PWD/settings/config.toml"
octomind config --validate
unset OCTOMIND_CAPABILITIES OCTOMIND_SKILLS
```

### 4. Die Konfiguration des Modell-Routings speichern

Speichere dieses vollständige Overlay unter `octomind-private-lab/settings/privacy.toml`. Es wird mit der erzeugten `config.toml` zusammengeführt. Der nächste
Schritt ersetzt den beispielhaften lokalen Namen durch deine Wahl, bevor ein Gespräch beginnt.

Das Hauptmodell und das Komprimierungsmodell bleiben lokal. Das Plugin Besydr ist abgeschaltet: es macht eigene Modellaufrufe mit
eigenen Modellen (standardmäßig `octohub:auto`, der Octomind-Hub in der Cloud) und sendet ihnen Sitzungstext. Die private Rolle
hat ihre eigene Modelltabelle; die öffentliche nutzt den Octomind-Hub. Leere Serververweise und abgeschaltete automatische
Aktivierung halten das Beispiel auf eingefügten Text fokussiert. Starte in diesem neuen Verzeichnis, ohne projektlokale Tools
oder Anweisungen.

```toml
auto_capabilities = false
telemetry = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "ollama:glm-5.3"
reasoning_effort = "medium"
max_tokens = 4096
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[compression.model]
name = "ollama:glm-5.3"
max_tokens = 4096

[skills]
auto_activation = false
auto_validation = false

[taps]
"private-notes-review" = "ollama:glm-5.3"

[[roles]]
name = "private_review"
system = "Explain the code supplied in this conversation. Do not request external tools or delegate work."
welcome = "Local code discussion. Check /info before pasting code."

[roles.model]
name = "ollama:glm-5.3"

[roles.mcp]
server_refs = []
allowed_tools = []

[[roles]]
name = "public_brief"
system = "Write short explanations from public information supplied by the user."
welcome = "Cloud conversation: public information only."

[roles.model]
name = "octohub:auto"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 5. Dein lokales Modell einsetzen und den Endpunkt bestätigen

Dieses kleine Skript ersetzt jedes beispielhafte lokale Modell im Overlay. Die JSON-String-Quotierung ergibt für eine gewöhnliche Modellkennung auch
einen gültigen TOML-Basisstring. Es schreibt nur `settings/privacy.toml`.

Speichere auch eine Projekt-`.env` mit dem ausdrücklichen Endpunkt. Octomind lädt nach exportierten Werten die `.env` auf Nutzerebene und zuletzt die
des Projekts. Die Projektzuweisung verhindert, dass ein alter Endpunkt auf Nutzerebene diese Sitzung umleitet.

```bash
python3 - <<'PY'
import json
import os
from pathlib import Path
path = Path('settings/privacy.toml')
text = path.read_text()
path.write_text(text.replace('"ollama:glm-5.3"', json.dumps(os.environ['PRIVATE_MODEL'])))
PY
printf '%s\n' 'OLLAMA_API_URL=http://localhost:11434/v1/chat/completions' > .env
octomind config --validate
```

### 6. Eine lokale Antwort prüfen, bevor du privaten Code einfügst

Nutze eine frische Sitzung. `-m` wählt das Hauptmodell für diesen Lauf. Die Komprimierung nutzt weiter das Modell aus dem
Overlay, das du gerade gespeichert hast.

```bash
octomind run private_review --name local-code-check -m "$PRIVATE_MODEL"
```

Tippe jeden Eintrag einzeln. `/info` sollte dein `ollama:`-Modell und die Rolle `private_review` zeigen. Nutze zuerst dieses harmlose Beispiel und
prüfe nach der Antwort erneut. Die richtige Erklärung: der Slice lässt das letzte Element weg.

```text
/info
Explain this Python function: def total(items): return sum(items[:-1])
/info
/exit
```

### 7. Eine reine Namenszuordnung auf einen Tap-Agenten anwenden

Lege dein eigenes lokales Tap-Verzeichnis an und speichere das Manifest unten unter
`octomind-private-lab/octomind-private-notes/agents/private-notes-review/default.toml`. Diesen Agenten liefert die Datei, die du anlegst; er wird nicht
im eingebauten Tap vorausgesetzt.

```bash
mkdir -p octomind-private-notes/agents/private-notes-review
```

Die Rolle hat kein `[roles.model]`, deshalb wählt der Eintrag `[taps]` in `privacy.toml` ihr Hauptmodell. `PRIVATE_WORKSPACE` ist
eine nicht geheime Bezeichnung, die Octomind beim Laden des Manifests einsetzt.

```toml
# Title: Private Code Notes
# Description: Explain supplied code and record unresolved questions for a local workspace.

[[roles]]
name = "private-notes-review"
system = "Explain code supplied for {{ENV:PRIVATE_WORKSPACE}}. Use only conversation content."
welcome = "Local notes for {{ENV:PRIVATE_WORKSPACE}}. Check /info before adding code."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 8. Den zugeordneten Agenten ausführen

Registriere das Verzeichnis als lokalen Tap. `tutorial/private-notes` ist in diesem Beispiel nur eine lokale Registrierung; kein entferntes
Repository nötig. Prüfe `/info` in der entstandenen Sitzung und beende mit `/exit`, bevor du weitermachst.

```bash
export PRIVATE_WORKSPACE='Private code lab'
octomind tap tutorial/private-notes ./octomind-private-notes
octomind run private-notes-review
```

### 9. Cloud-Arbeit in einem frischen öffentlichen Gespräch halten

Führe die Cloud-Rolle aus dem leeren Verzeichnis `public` in einem neuen Prozess und einer neuen Sitzung aus. Der absolute Konfigurationspfad zeigt
weiter auf deine Übungseinstellungen. Setze ein privates Gespräch nicht mit Cloud-Überschreibung fort: sein Verlauf kann an den neuen Anbieter
gehen.

```bash
cd public
printf '%s\n' 'Explain what a CSV file is in two sentences.' | octomind run public_brief --format plain
cd ..
```

## Prüfen, ob es funktioniert

Starte ein neues lokales Gespräch und sieh es vor und nach einer harmlosen Anfrage an:

```bash
octomind run private_review -m "$PRIVATE_MODEL"
```

```text
/info
Reply with the word local.
/info
```

Suche dein gewähltes `ollama:`-Modell. In einem zweiten Terminal sollte `ollama ps` das auf deinem Server geladene Modell zeigen. Prüfe, dass
`settings/privacy.toml` Haupt- und Komprimierungsprofil demselben lokalen Anbieter zuweist und den Plugin-Eintrag `besydr` deaktiviert. `/info` meldet
das Hauptmodell der Sitzung; es ist weder ein Audit jeder internen Anfrage noch ein Beleg für null Netzverkehr. Diese Einrichtung steuert das
Modell-Routing, keine Netzwerkrechte des Betriebssystems.

## Varianten

- **Ein anderes installiertes Modell.** Ändere die lokalen Modellnamen an allen vier Stellen des Overlays. Eine Änderung nur mit `-m` aktualisiert die Komprimierung nicht. Wähle ein Modell mit den Funktionen und der Kontextgröße, die deine Arbeit braucht.
- **Besydr mit lokalen Modellen.** Besydrs Modelle werden in seiner eigenen Konfigurationsdatei gesetzt, nicht in der von Octomind: `[model] name` und `[decision] model` (siehe die [Konfiguration von Besydr](https://besydr.com/docs/configuration)). Richte beide auf `ollama:`-Modelle und führe `besydr config` aus, das die genutzten Modelle druckt, bevor du die `plugins`-Überschreibung entfernst. Octominds Einstellungen steuern nicht, wohin Besydr Text sendet.
- **Rein private Konfiguration.** Entferne die Rollendeklaration `public_brief` und ihre verschachtelten Tabellen, um das Cloud-Beispiel wegzulassen. Halte das Komprimierungsmodell lokal.
- **Zurück zu normalen Einstellungen.** In einer neuen Shell ist der exportierte Konfigurationspfad weg. In dieser Shell nutze vor einem neuen Lauf `unset OCTOMIND_CONFIG_PATH`, um den Standardort wiederherzustellen.

## Fehlersuche

**Die Anfrage geht an einen Cloud-Endpunkt.** Prüfe die `.env`-Zuweisungen auf Projekt- und Nutzerebene, die volle `OLLAMA_API_URL` und die Logmeldung
des Ollama-Servers zur abgeschalteten Cloud. Starte den Server nach Einstellungsänderungen neu.

**Das Modell fehlt oder scheitert bei einer Anfrage.** Vergleiche den exakten Namen mit `ollama ls`. Die Konfigurationsprüfung lädt keine Gewichte und
belegt keine API-Kompatibilität. Prüfe Ollamas Logs, freien Speicher sowie unterstützten Kontext und strukturierte Ausgabe des Modells;
Komprimierungsanfragen brauchen vielleicht mehr als einfache Textvervollständigung.

**Die Tap-Zuordnung scheint ignoriert.** Ein ausdrückliches Rollenmodell im Manifest hat Vorrang vor `[taps]`; `-m` vor beiden. Das Beispielmanifest
lässt das Rollenmodell bewusst weg. Prüfe das gecachte Manifest des Tags, wenn du es nach dem ersten Lauf geändert hast, nach der Cache-Anleitung
des Tap-Leitfadens.

**Die erste lokale Antwort klappt, spätere Anfragen nutzen ein anderes Modell.** Prüfe den Namen des Komprimierungsmodells, Rollen-Überschreibungen,
das gewählte Konfigurationsverzeichnis und dass der Plugin-Eintrag `besydr` deaktiviert ist. Schalte ein privates Gespräch nie mit `/model` zu einem
Cloud-Anbieter. Beginne öffentliche Arbeit in einem frischen Gespräch ohne private Anweisungen oder Dateien im Kontext.

## Siehe auch

- [Anbieter](../usage/04-providers.de.md)
- [Konfiguration](../usage/03-configuration.de.md)
- [Rollen](../usage/06-roles.de.md)
- [Tap-System](../integration/04-tap-system.de.md)
- [Sitzungsbefehle](../reference/02-session-commands.de.md)
- [Komprimierung](../usage/08-compression.de.md)
- [Besydr-Plugin](../usage/14-supervisor.de.md)
