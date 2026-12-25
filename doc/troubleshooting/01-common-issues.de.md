# Häufige Probleme und Fehlerbehebung

Nutze diese Prüfungen, wenn Installation, Anmeldung, Konfiguration, MCP-Tools oder Sitzungen von Octomind nicht wie erwartet funktionieren.
Die Anleitung deckt auch Sandbox-Einschränkungen und Startprobleme von ACP und WebSocket ab.

## Installation

### Binary nicht gefunden

```text
octomind: command not found
```

Stelle sicher, dass das Binary im PATH liegt:

```bash
command -v octomind
# If you installed the binary in ~/.local/bin:
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

### Zugriff verweigert

Mache ein heruntergeladenes Binary in `~/.local/bin` ausführbar:

```bash
chmod +x "$HOME/.local/bin/octomind"
```

### Falsche Architektur

Lade das passende Binary für deine Plattform. Prüfe unter Linux/macOS die Architektur:

```bash
uname -m
```

- `x86_64` / `amd64` — Intel/AMD
- `arm64` / `aarch64` — Apple Silicon / ARM

## API-Schlüssel

### Standard-Anmeldung bei OctoHub

Die ausgelieferten Modellprofile für Hauptmodell und Komprimierung stehen beide auf `octohub:auto`, ein Modell vom Octomind-Hub. Melde dich dort an:

```bash
octomind login
```

Eine erfolgreiche Anmeldung speichert deinen Octomind-Hub-Schlüssel als `OCTOHUB_API_KEY` im nutzerweiten `.env` von Octomind.
`octomind login --force` ersetzt eine bestehende Anmeldung. Auf einem Rechner ohne Browser gibst du die Bestätigungs-URL aus:

```bash
octomind login --force --no-browser
```

### Schlüssel nicht gefunden

Prüfe bei einem Authentifizierungsfehler des Anbieters die in der ausgelieferten Konfiguration genannten Variablen:

| Anbieter | Variable für die Zugangsdaten |
|---|---|
| OctoHub | `OCTOHUB_API_KEY` (von `octomind login` geschrieben) |
| OpenRouter | `OPENROUTER_API_KEY` |
| OpenAI | `OPENAI_API_KEY` |
| Anthropic | `ANTHROPIC_API_KEY` |
| DeepSeek | `DEEPSEEK_API_KEY` |
| Google | `GOOGLE_APPLICATION_CREDENTIALS` (Pfad zur JSON mit Zugangsdaten) |
| Amazon | `AWS_ACCESS_KEY_ID` |
| Cloudflare | `CLOUDFLARE_API_KEY` |

Setze zum Beispiel deinen vom Anbieter ausgestellten Schlüssel ein:

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

Die Einrichtung je Anbieter steht unter [Umgebungsvariablen](../reference/04-environment-variables.de.md). Die Ladereihenfolge ist Prozessumgebung →
`<data-root>/config/.env` → `.env` im Startverzeichnis; spätere Werte haben Vorrang. `OCTOMIND_CONFIG_PATH` verschiebt das nutzerweite `.env` nicht.
Wirkt eine frische Anmeldung trotzdem nicht, prüfe, ob das `.env` des Projekts `OCTOHUB_API_KEY` überschreibt.

Prüfe die aktuelle Konfiguration:

```bash
octomind config --show
```

### Ungültiges Modellformat

Ein Modell ohne Anbieter-Präfix wird abgelehnt, zum Beispiel:

```text
model must be in provider:model format
```

Nutze beim Setzen einen Namen mit Anbieter:

```bash
octomind config --model octohub:auto
```

Zur aktuellen Form des TOML-Profils und den Vererbungsregeln siehe
[Modellprofil und Anbieterformat](02-migration-guide.de.md#modellprofil-und-anbieterformat).

## Konfiguration

### Konfigurationsprüfung scheitert

```bash
octomind config --validate
```

Häufige Ursachen sind fehlende Pflichtfelder, ungültiges TOML oder Werte außerhalb des Bereichs. Vergleiche deine Datei mit
[der Standardvorlage](../../config-templates/default.toml). Die Prüfung umfasst:

| Feld | Zulässige Werte |
|---|---|
| `name` jedes aufgelösten Modellprofils | Ein von der Anbieter-Factory akzeptierter Name |
| `max_session_tokens_threshold` | Höchstens `2000000`; `0` schaltet die konfigurierte Grenze ab |
| `timeout_seconds` von MCP-Servern | `1`–`3600` Sekunden |
| `timeout` von Webhooks | `1`–`3600` Sekunden |

### Konfiguration wird nicht geladen

Sieh dir die geladenen Einstellungen an:

```bash
octomind config --show
```

Unter Linux/macOS ist der Standard `~/.local/share/octomind/config/config.toml`. Windows und Überschreibungen des Datenordners stehen unter
[Pfade und Logs](#pfade-und-logs). Die Pfadüberschrift in `config --show` zeigt immer den Standard des Datenordners; sie bestätigt kein eigenes
`OCTOMIND_CONFIG_PATH`. Um eine eigene Wahl zu prüfen, setze den Pfad beim Validieren ausdrücklich wie unten.

Octomind führt `config.toml` mit allen anderen `*.toml`-Dateien desselben Verzeichnisses zusammen: zuerst `config.toml`, dann andere alphabetisch,
dann `mcp-*.toml`-Überschreibungen alphabetisch. Eine verirrte `.toml`-Sicherung kann also die geladenen Einstellungen ändern. Gleichnamige
Array-Einträge wie Rollen und Server ersetzt der letzte Eintrag, ohne Zusammenführung Feld für Feld.

Überschreibe den Konfigurationsdateipfad (voller Pfad zu einer `.toml`-Datei, kein Verzeichnis — ihr Elternverzeichnis dient dann zum Zusammenführen
der `*.toml`-Nachbarn):

```bash
OCTOMIND_CONFIG_PATH="$HOME/.local/share/octomind/config/config.toml" octomind config --validate
```

Ältere Konfigurationen werden beim Start vor der Prüfung angehoben. Für Sicherungen, manuelle Upgrades und die Wiederherstellung bei Ladefehlern
folge der [Migrationsanleitung](02-migration-guide.de.md).

## MCP-Tools

### Tool nicht gefunden

Wähle statische Server über `server_refs` oder einen exakten `auto_bind`-Treffer. Interaktive CLI-Sitzungen bekommen auch `schedule` und
`monitor`; diese implizite Gewährung fügt kein `tap` hinzu. MCP-Tools und Fähigkeiten zur Laufzeit können während einer Sitzung Tools ergänzen.
Die ausgelieferte Konfiguration deklariert drei eingebaute Server: `core`, `orchestration` und `runtime`. `filesystem` ist ein externer
Begleitserver, kein eingebauter; ein Rollenverweis allein konfiguriert ihn nicht. Prüfe die aufgelösten Tools:

```text
/mcp list
/mcp full
```

Ist `octocode` installiert, füge diesen Server und eine eigene Rolle in eine `reviewer.toml` neben der Konfiguration ein:

```toml
# Define the server (this stdio example is from default.toml)
[[mcp.servers]]
name = "octocode"
type = "stdio"
command = "octocode"
args = ["mcp", "--path=."]
timeout_seconds = 240
tools = []

# Reference it from a complete custom role
[[roles]]
name = "octocode-reviewer"
system = "Use the configured tools to inspect and review this project."
welcome = ""
[roles.mcp]
server_refs = ["octocode"]
allowed_tools = ["octocode:*"]
```

Starte die eigene Rolle:

```bash
octomind run octocode-reviewer
```

Alternativ füge im Serverblock `auto_bind = ["developer"]` hinzu, um ihn an genau diesen Rollennamen zu hängen. Automatisch gebundene Server
bekommen einen Server-Platzhalter, wenn die Erlaubnisliste der Rolle nicht leer ist.

`server_refs` steuert, welche statischen Server die Rolle sieht. Eine leere Liste `allowed_tools` ist unbeschränkt; ist sie nicht leer, muss sie
auch jedes gewünschte Tool oder einen passenden Server-Platzhalter gewähren.

### Server antwortet nicht

Untersuche die MCP-Schicht:

| Befehl | Zweck |
|---|---|
| `/mcp` oder `/mcp info` | Serverübersicht |
| `/mcp list` | Tool-Namen |
| `/mcp full` | Tool-Details und Schemata |
| `/mcp health` | Zustandsprüfungen der Server |
| `/mcp dump` | Tool-Definitionen zur Ansicht |
| `/mcp validate` | Prüfung der Parameterschemata |

```text
/mcp health
/mcp list
/mcp validate
```

Bei Start- oder Handshake-Fehlern aktiviere vor dem Neustart der Sitzung das [Debug-Logging](#debug-modus).

Prüfe bei stdio-Servern, ob der Befehl im PATH liegt (setze das Binary deines Servers ein):

```bash
which octocode
```

### Tool-Berechtigung verweigert

Prüfe `allowed_tools` in der Rollenkonfiguration:

| Muster | Bedeutung |
|---|---|
| `"core:*"` | Alle verfügbaren Tools von `core` |
| `"filesystem:view"` | Nur `view` des konfigurierten `filesystem`-Servers |
| `[]` | Keine Filterung der gewählten Server |

Nutze das Rollenbeispiel oben, um `octocode:*` zu gewähren. So siehst du, welche Schemata die Sitzung tatsächlich erreicht haben:

```text
/mcp full
```

## Taps und Agenten

### Agent nicht gefunden

Tap-Agenten werden per Tag angesprochen: `developer`, der Basis-Agent des Namensraums `developer`, oder `acme:reviewer`, eine Variante von `acme`.
Wird ein Tag nicht gefunden, liste die aktiven Taps und prüfe, ob die Agentendatei `agents/<name>/default.toml` (bei Varianten
`agents/<namespace>/<variant>.toml`) existiert. Eine Datei `agents/<name>.toml` direkt unter `agents/` ist kein Agent; der Fehler nennt den nötigen
Pfad. Eine unbekannte Variante listet die Agenten ihres Namensraums.

```bash
octomind tap            # list active taps (no URL = list mode)
```

Der eingebaute Standard-Tap (`muvon/tap`) ist immer als letzter Fallback vorhanden, doch das Auflösen eines Tags verlangt weiter, dass Manifest
und Abhängigkeiten verfügbar sind. Setze bei einem eigenen Repository den echten Besitzer und Tap-Namen ein:

```bash
octomind tap myorg/my-agents     # clones github.com/myorg/octomind-my-agents
octomind untap myorg/my-agents   # remove a tap
```

### Abfragen von Manifest-Platzhaltern

Beim ersten Start eines Tap-Agenten kann sein Manifest nach `{{INPUT:KEY}}`-Werten fragen. Die Antworten werden in `<data-root>/inputs.toml`
gespeichert und wiederverwendet. `{{ENV:KEY}}` im Manifest selbst liest die Umgebung; ungesetzt fragt es nach und speichert die Antwort im `.env` des
Startverzeichnisses. Ein ausdrücklich leerer Umgebungswert gilt. Eine aufgelistete Fähigkeit fragt nie: solange ein Schlüssel ihrer Verdrahtung
ungesetzt oder leer ist, überspringt octomind sie, und der Agent läuft ohne ihre Tools; setze den Schlüssel und starte eine neue Sitzung, um sie zu
laden. `{{CWD}}` ist das Arbeitsverzeichnis zur Laufzeit.

Meldet ein delegierter Lauf fehlende Eingaben, starte die Rolle einmal interaktiv, um die Manifestwerte zu liefern:

```bash
octomind run developer
```

Nutze das exakte Tag aus dem Fehler, falls es eine andere Rolle nennt.

## Sitzungen

### Sitzung lässt sich nicht fortsetzen

Sitzungen liegen in `<data-root>/sessions/`. Prüfe in einer interaktiven Sitzung:

```text
/list
```

Per Name fortsetzen:

```bash
octomind run --resume my-session
```

Weißt du den Namen nicht, setze die neueste Sitzung des aktuellen Arbeitsverzeichnisses fort:

```bash
octomind run --resume-recent
```

Bloßes `--resume` öffnet im Terminal eine Sitzungsauswahl; gepipte Läufe brauchen einen Namen. Ohne ausdrückliches Rollen-Tag stellt das
Fortsetzen die gespeicherte Rolle wieder her:

```bash
octomind run --resume
```

### Gepipte Eingabe scheitert

`run` nimmt optional eine Rolle bzw. ein Tag, kein Nachrichtenargument. Pipe den Prompt; `--format` akzeptiert `plain` oder `jsonl`:

```bash
printf '%s\n' 'Explain the project structure.' | octomind run --format plain
```

Eine leere Pipe scheitert mit `No input provided via stdin`. Bei Terminal-stdin verlangt `--format` gepipte Eingabe, außer du nutzt zusätzlich
`--daemon`.

### Hoher Token-Verbrauch

Überwache mit:

```text
/info
```

Mit `/done` erzwingst du die Komprimierung an einer Aufgabengrenze. Der ausgelieferte Befehl `/run reduce` ist eine Alternative, die den
Sitzungsverlauf durch die Ausgabe seiner ACP-Rolle ersetzt:

```text
/done
```

```text
/run reduce
```

Die automatische Komprimierung ist in der Vorlage schon aktiv. Um die ausgelieferte Schwelle wiederherzustellen, setze diesen Schlüssel in der
bestehenden Tabelle `[compression]`, vor verschachtelten Tabellen wie `[compression.model]`:

```toml
[compression]
threshold = 120000
```

`0` schaltet die automatische Komprimierung ab; `/done` umgeht weiter Schwellen- und Abkühlschranken. Automatische Prüfungen laufen an den Grenzen
von API-Aufrufen und Tool-Ergebnissen; dass die Auslöseschwelle erreicht ist, garantiert nicht, dass sofort komprimiert wird. Das volle Verhalten steht unter
[Komprimierung](../usage/08-compression.de.md).

### Senden an eine laufende Sitzung geht nicht

`send` braucht eine lebende Sitzung, nicht nur eine gespeicherte Datei. Starte in einem Terminal einen benannten Daemon:

```bash
octomind run --daemon --format jsonl -n my-daemon
```

Dann in einem anderen Terminal desselben Hosts:

```bash
octomind send -n my-daemon "Summarize your current status."
```

`--daemon` allein bleibt interaktiv, wenn stdin ein Terminal ist. Bei gepiptem stdin ist `--format` optional, aber der erste Prompt darf nicht leer
sein:

```bash
printf '%s\n' 'Wait for my next request.' | octomind run --daemon --format jsonl -n my-daemon
```

Interaktive CLI-Sitzungen starten ebenfalls einen Nachrichten-Listener. Fehlt der Socket oder scheitert die Verbindung, prüfe den Sitzungsnamen,
ob der Prozess noch läuft und ob beide Terminals dasselbe Laufzeitverzeichnis nutzen. Unter Unix liegen Sockets unter `$XDG_RUNTIME_DIR/octomind`
(wenn nicht leer) oder `<system tmp>/octomind-<uid>`. Lange Sitzungsnamen werden gekürzt und gehasht, damit sie in die Pfadgrenze passen; nutze
`send`, statt den Pfad selbst zu bauen. Windows nutzt `\\.\pipe\octomind-<name>`.

## Transporte

### Browser-WebSocket liefert 403

Ein Handshake mit `Origin`-Header muss exakt zu einer erlaubten Origin passen. Native Clients ohne diesen Header sind ausgenommen. Für eine
Browser-App unter `http://localhost:3000`:

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin http://localhost:3000
```

Wiederhole `--allow-origin` für weitere Origins. Das Client-Protokoll steht unter [WebSocket-Server](../integration/01-websocket-server.de.md).

### ACP zeigt keinen interaktiven Prompt

ACP bedient ein Client-Protokoll über stdio; starte eine interaktive CLI-Sitzung stattdessen mit `run`. Konfiguriere für einen ACP-Client diesen
Aufruf:

```bash
octomind acp
```

Schlägt die Initialisierung fehl, aktiviere vor dem Start das Debug-Logging und sieh in die ACP-Logdateien unten. Protokollnachrichten stehen unter
[ACP-Protokoll](../integration/02-acp-protocol.de.md).

## Fehlerbehebung für Plattform und Sandbox

Die Sandbox (`--sandbox` oder Wurzelfeld `sandbox = true`) gilt für `run`, `server` und `acp`:

```bash
octomind run --sandbox
```

Starte aus dem Projektverzeichnis, das du ändern willst.

| Plattform | Dateisystemrichtlinie |
|---|---|
| Linux (Landlock) | Lesen bleibt unbeschränkt; Schreiben ist erlaubt für cwd, das Laufverzeichnis (Inject-Sockets, PID-Dateien) und, falls vorhanden, `~/.local/share`, `<config_dir>/octolib`, `~/.npm`, `/tmp`, `$TMPDIR`, `/dev/null`, `/dev/zero`, `/dev/full`, `/dev/tty` und `/dev/pts`. |
| macOS (Seatbelt) | Schreiben: cwd, `~/.local/share`, `<config_dir>/octolib`, Laufverzeichnis, `~/.npm`, `/dev`, `/tmp`, `/private/tmp`, `/private/var/folders`. |
| Windows | Sandbox-Anforderungen protokollieren eine Warnung und laufen ohne Schreibbeschränkungen des Betriebssystems weiter. |

macOS verweigert außerdem das Lesen von `~/.ssh`, `~/.gnupg`, `~/.aws`, `~/.kube`, `~/.config/gcloud`, `~/.azure` und `~/.config/op`. Unter Linux
sind diese Pfade nur außerhalb der erlaubten Verzeichnisse schreibgeschützt; ein Start aus dem Home-Verzeichnis erlaubt Schreiben im ganzen
Verzeichnis. Ein eigenes `OCTOMIND_DATA_DIR` außerhalb der erlaubten Pfade bekommt nicht automatisch Schreibrecht.

### Linux: Sandbox funktioniert nicht

Landlock verlangt Kernel 5.13 oder neuer:

```bash
uname -r  # Check kernel version
```

Auf älteren Kerneln scheitert Octomind nicht. Es läuft mit teilweisen Beschränkungen oder ohne jede,
wenn der Kernel Landlock nicht durchsetzt. Das Info-Log sagt, welcher Fall vorliegt.

### macOS: Sandbox-Berechtigungen

Seatbelt kann bestimmte Operationen blockieren (auch das Lesen der oben genannten Zugangsdaten-Verzeichnisse). Prüfe den konfigurierten Dateipfad
und verlege schreibbare Projektausgaben unter cwd. Der Sandbox-Aufruf oben reproduziert dieselben Beschränkungen für MCP-Kindprozesse.

### Windows: Pfadprobleme

Der Standard-Datenordner kommt aus Windows Local AppData, mit Fallback auf `%USERPROFILE%\AppData\Local\octomind`. Maskiere Backslashes in
TOML-Pfaden oder nutze Literal-Strings. Zum Beispiel in einem bestehenden stdio-MCP-Serverblock:

```toml
command = 'C:\Tools\octocode.exe'
```

## Debug-Modus

Detailliertes Logging einschalten:

```text
/loglevel debug
```

Für Startdiagnosen setze das Wurzelfeld in deiner Konfiguration, bevor du CLI, ACP-Client oder Server neu startest:

```toml
log_level = "debug"
```

### Pfade und Logs

`<data-root>` ist `~/.local/share/octomind` unter Linux/macOS und das Verzeichnis `octomind` in Windows Local AppData. `OCTOMIND_DATA_DIR`
überschreibt diese Wurzel. Laufzeit-Sockets bleiben im Laufzeit- bzw. Temp-Verzeichnis des Hosts.

| Zustand | Ort |
|---|---|
| Konfiguration | `<data-root>/config/config.toml`; `OCTOMIND_CONFIG_PATH` wählt eine andere Datei samt Nachbarverzeichnis |
| Gemeinsame Zugangsdaten | `<data-root>/config/.env` |
| Sitzungen | `<data-root>/sessions/` |
| Manifest-Eingaben | `<data-root>/inputs.toml` |
| CLI-Logs | Terminalausgabe |
| WebSocket-Logs | `<data-root>/logs/websocket-debug.log` |
| ACP-Logs | `<data-root>/logs/acp-debug.log` |
| ACP-Fehler | `<data-root>/logs/acp-errors.jsonl` |

Für einen eigenen Datenordner setze ihn vor dem Start von Octomind:

```bash
export OCTOMIND_DATA_DIR="$HOME/octomind-state"
octomind config --show
```

ACP-Logs liest du unter Linux/macOS mit:

```bash
tail -n 100 "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/logs/acp-debug.log"
```

## Siehe auch

- [Umgebungsvariablen](../reference/04-environment-variables.de.md) — vollständige Liste der API-Schlüssel je Anbieter
- [MCP-Tools](../usage/07-mcp-tools.de.md) — MCP-Server und -Tools konfigurieren
- [Lokale Tools](../usage/17-local-tools.de.md) — ausführbare Projekt-Tools aus `.agents/tools/`
- [Komprimierung](../usage/08-compression.de.md) — wie die automatische Kontextkomprimierung funktioniert
- [Migrationsanleitung](02-migration-guide.de.md) — Upgrades, Sicherungen und Wiederherstellung
