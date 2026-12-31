# CLI-Referenz: Octomind-Befehle, Flags und Optionen

Starte Sitzungen, konfiguriere Octomind und automatisiere Workflows aus der Shell. Diese Referenz nennt alle Befehle, Flags und Argumente, auch versteckte.

## Übersicht

```bash
octomind [COMMAND]
octomind COMMAND --help
```

Die meisten Optionen gehören hinter ihren Unterbefehl. Die globale Option `-c/--config` darf vor oder hinter einem Unterbefehl stehen;
boolesche Schalter sind standardmäßig `false`, optionale Werte nicht gesetzt und wiederholbare Optionen eine leere Liste, sofern nicht
anders angegeben.

Der Unterbefehl ist optional. Bloßes `octomind` verhält sich wie `octomind run` mit dem konfigurierten Standard-Tag.

| Befehl | Zweck |
|---------|---------|
| `run` | Eine interaktive oder nicht-interaktive KI-Sitzung starten (der Hauptbefehl). |
| `login` | Bei einem Octomind-Konto oder einem ChatGPT-Abo anmelden. |
| `configure` | Anbieter, Zugangsdaten sowie Haupt- und Komprimierungsmodell interaktiv wählen. |
| `server` | Einen WebSocket-Server für entfernte Sitzungen starten. Siehe [WebSocket-Server](../integration/01-websocket-server.de.md). |
| `acp` | Als Agent-Client-Protocol-Agent über stdio für Editor-Integration laufen. Siehe [ACP-Protokoll](../integration/02-acp-protocol.de.md). |
| `config` | Konfiguration anlegen, prüfen, anzeigen oder aktualisieren. Siehe [Konfigurationsreferenz](03-config-reference.de.md). |
| `tap` | Einen Registry-Tap (Agentenquelle) hinzufügen, aktive Taps auflisten oder mit `tap init` einen neuen Tap erzeugen. |
| `untap` | Einen zuvor hinzugefügten Tap entfernen. |
| `vars` | Platzhaltervariablen und ihre aufgelösten Werte zeigen. |
| `send` | Eine Nachricht in eine laufende benannte Sitzung einfügen. |
| `workflow` | Tap-Workflows auflisten oder einen per Name bzw. lokaler TOML-Datei ausführen. Siehe [Workflows](../usage/09-workflows.de.md). |
| `completion` | Shell-Vervollständigungsskripte erzeugen. |
| `complete` | Versteckt: gecachte Vervollständigungskandidaten ausgeben. |
| `help [COMMAND]...` | Von Clap erzeugte Hilfe, auch für verschachtelte Befehle wie `help tap init`. |

### Globale Konfigurationsüberschreibungen

Mit `-c/--config KEY=VALUE` überschreibst du einen vorhandenen Konfigurationswert für einen Aufruf. `KEY` ist ein Punktpfad, und die Option
ist wiederholbar. Werte werden möglichst als TOML-Werte gelesen, sonst als Zeichenketten. Unbekannte Schlüssel und Pfade durch Arrays sind
Fehler. Array-Indizes werden nicht unterstützt. Überschreibungen werden nicht in die Konfigurationsdatei gespeichert und lassen sich nicht
mit den Unterbefehlen `config` oder `configure` kombinieren.

```bash
octomind -c max_identical_rounds=0 run
octomind run -c max_identical_rounds=0 -c log_level=debug
```

Die globale Konfigurationsdatei liegt unter `~/.local/share/octomind/config/config.toml` auf macOS und Linux
(`%LOCALAPPDATA%\octomind\config\config.toml` unter Windows). Den Ladepfad überschreibst du mit `OCTOMIND_CONFIG_PATH`, den Datenbaum
verlegst du mit `OCTOMIND_DATA_DIR`. Wie Laden und Speichern diese Pfade verwenden, steht unter [Umgebungsvariablen](04-environment-variables.de.md).

### Konfiguration neu laden (Unix)

Unter Unix stelle sicher, dass der laufende Prozess Octomind 0.80.2 oder neuer ist; ältere Versionen können bei SIGHUP enden.
Nach dem Speichern der Konfiguration nutze `kill -HUP <pid>` auf ein laufendes `octomind run`, `octomind acp` oder `octomind server`.
Derselbe Prozess läuft weiter, laufende Züge behalten ihre Konfiguration. Übernommene Änderungen gelten für neue Sitzungen und den
nächsten Zug; abgelehnte lassen die letzte akzeptierte Konfiguration aktiv. Windows unterstützt dieses Signal nicht. Welche Einstellungen
einen Neustart brauchen, steht unter [Konfiguration neu laden](../usage/03-configuration.de.md#einen-laufenden-prozess-neu-laden-unix).

### TAG-Auflösung

`run`, `server` und `acp` nehmen ein optionales `TAG`:

- Ein **Rollenname** — gegen `[[roles]]` in deiner Konfiguration geprüft. Eine Rolle mit dem Namen eines Tap-Agenten hat Vorrang vor ihm.
- Ein **Tap-Agentenname** (z. B. `developer`) — über deine installierten [Taps](../integration/04-tap-system.de.md) aufgelöst; der Basis-Agent eines Namensraums `<name>` ist die Datei `agents/<name>/default.toml` eines Taps. Dasselbe gilt für `acp` und den Befehl `/role`. Der Parameter `role` des Tools `tap` erreicht nur Tap-Agenten, eine Konfigurationsrolle hat dort also nie Vorrang.
- Eine **Variante** `<namespace>:<variant>` (z. B. `acme:reviewer`) — die Datei `agents/<namespace>/<variant>.toml` eines privaten Taps. `<namespace>:default` ist der Basis-Agent `<namespace>`. Eine Variante, die kein Tap hat, ist ein Fehler mit Liste der Agenten des Namensraums. Die Variante ist die Ausnahme; eine Spezialität ist ein Skill ([Skill oder Variante](../integration/04-tap-system.de.md#skill-oder-variante)).
- Weggelassen — nutzt das Tag `default` aus der Konfiguration.

Priorität der Modellauflösung, höchste zuerst: explizite Laufzeit-Überschreibung > Rollenprofil > Tap-Namenszuordnung > das erforderliche
Hauptmodell `[model]`.

Nur `run` und `workflow` akzeptieren `--format`. Beide nehmen nur `plain` oder `jsonl`; clap lehnt jeden anderen Wert ab.

## `octomind configure`

Ein Bildschirm listet zuerst den Octomind-Hub (empfohlen), dann jeden unterstützten Anbieter, dann „Skip for now“. Tippe zum Filtern, Enter
zum Wählen, Esc wirkt wie Skip. Die Hub-Einrichtung nutzt `octomind login` und setzt sowohl das Haupt- als auch das Komprimierungsmodell auf `octohub:auto`. Anbieter mit
schon vorhandenem Schlüssel stehen zuerst. Bei einem direkten Anbieter fragt die Einrichtung verdeckt nach dem Schlüssel und weiteren
fehlenden Variablen (leere Eingabe fragt erneut) und bietet dann eine filterbare Modellliste mit einer Zeile „other“ zum Tippen einer
Modell-ID. Die Listen von OpenRouter und Ollama Cloud kommen aus deren öffentlichen Katalogen; scheitert das, tippst du die ID. Nach dem
Hauptmodell fragt die Einrichtung `Use <model> for compression too? It shortens long conversations; a cheaper model often fits. [Y/n]`; Enter
behält es für beides, `n` öffnet die Auswahl des Komprimierungsmodells.

```bash
octomind configure
```

Nur `[model].name` und `[compression.model].name` ändern sich in der gewählten Konfigurationsdatei; Kommentare und andere Einstellungen
bleiben. Neue Konfigurationen nutzen die eingebettete Vorlage. Zugangsdaten gehen in `<data-dir>/config/.env` im Benutzerbereich, unter Unix
nur für den Besitzer lesbar, und nie in `config.toml`. Skip lässt eine vorhandene Konfiguration unverändert; beim ersten Lauf schreibt es die
Standardvorlage. Die Abschlusszusammenfassung zeigt je Modell, Anbieter und ob sein Schlüssel da ist.

Besydr, das Programm, das die Arbeit des Agenten prüft, nutzt zwei eigene Modelle, standardmäßig `octohub:auto`, die den Hub brauchen. Nachdem du deinen eigenen Anbieter gewählt hast, und nur wenn Besydr installiert ist, erklärt die Einrichtung Besydr, zeigt die Zeile von `besydr config --check` und fragt `Set up Besydr's models now? [y/N]`; `y` führt `besydr configure` aus, Enter überspringt es. Beim Hub und bei Skip wird nichts gefragt. Hat die Konfiguration ein aktiviertes Plugin `besydr`, enthält die Zusammenfassung eine Zeile `besydr`: `on` mit dem Modell, `off` mit dem Grund, `not installed yet` oder `unknown`, wenn die Prüfung fehlschlägt.
Nutze erneut `octomind configure`,
`/model provider:model` für eine Sitzung oder bearbeite den angezeigten Konfigurationspfad.

Der Bildschirm läuft auch, bevor beim ersten interaktiven Start von `octomind` oder `octomind run` eine fehlende Konfiguration angelegt
wird. stdin und stdout müssen Terminals sein, und weder `--format` noch `--daemon` darf gesetzt sein. Andere Befehle und nicht-interaktive
Läufe behalten das Verhalten mit Standardkonfiguration ohne Nachfragen. Ausdrückliches `configure` braucht beide Terminals; für
Automatisierung nutze `octomind config --model provider:model` und bearbeite `config.toml`.

## `octomind login`

Meldet dich beim Octomind-Hub an: Du bestätigst einen Code im Browser, und Octomind speichert deinen Hub-Schlüssel in seiner
`.env`-Datei.

| Flag | Beschreibung |
|------|-------------|
| `--force` | Erneut anmelden, auch wenn der Rechner schon eine Kontositzung hat. |
| `--no-browser` | Die Bestätigungs-URL ausgeben, statt sie zu öffnen. |

```bash
octomind login
octomind login --force --no-browser
```

Mit `octomind login chatgpt` meldest du dich mit einem ChatGPT-Konto an. Modelle mit dem Präfix `chatgpt:` nutzen den ChatGPT-Tarif des
angemeldeten Kontos:

```bash
octomind login chatgpt
octomind run -m 'chatgpt:<model>'
```

Mit `--force` meldest du dich erneut an, mit `--no-browser` wird die Autorisierungs-URL ausgegeben statt geöffnet. Zum Präfix `chatgpt:` siehe
die [Anbieter-Referenz](../usage/04-providers.de.md#anbieterreferenz).

## `octomind config [OPTIONS]`

Konfiguration anlegen, prüfen, anzeigen oder aktualisieren. Ohne Flags legt der Befehl eine
Standardkonfiguration an, falls keine existiert; sonst ändert der Befehl selbst nichts.

Octomind lädt die Konfiguration, bevor es den Unterbefehl ausführt, deshalb kann auch `--show` oder `--validate` eine
Konfiguration anlegen oder migrieren.

**Verändernde Flags** (Änderungen anwenden, dann in den geladenen Konfigurationspfad speichern):

| Flag | Beschreibung |
|------|-------------|
| `--model MODEL` | Modell auf oberster Ebene setzen (Format `provider:model`). |
| `--log-level <none\|info\|debug>` | Protokollstufe setzen (Groß-/Kleinschreibung egal); andere Werte sind Fehler. |
| `--mcp-providers <a,b,c>` | Die MCP-Serverliste **ersetzen**: löscht alle konfigurierten Server und fügt dann jeden genannten als `builtin`-Server hinzu (Timeout 30s). |
| `--mcp-server <name,key=value,...>` | Einen MCP-Server hinzufügen oder ändern. Siehe unten [das Format von `--mcp-server`](01-cli-reference.de.md). |
| `--system TEXT` | Das alte Wurzelfeld `system` schreiben bzw. zurücksetzen. Aktuelle Sitzungsprompts kommen aus `[[roles]].system`, bearbeite also besser die Rolle. |
| `--markdown-enable BOOL` | Markdown-Darstellung ein- oder ausschalten. |
| `--markdown-theme THEME` | Markdown-Theme setzen (muss eines aus `--list-themes` sein). |

**Flags zum Ansehen und Pflegen:**

| Flag | Beschreibung |
|------|-------------|
| `--show` | Eine ausgewählte Zusammenfassung zeigen (Modell, Logging, Darstellung, Rollen, Zugangsdaten, MCP), keinen vollen TOML-Dump. |
| `--validate` | Die Konfiguration prüfen, ohne zu ändern. |
| `--list-themes` | Verfügbare Markdown-Themes auflisten. |
| `--upgrade` | Die Standard-Konfigurationsdatei bei nötiger Migration aktualisieren und neu schreiben. |

**Hinweis zu `--api-key`:** der Parser nimmt ein Argument `--api-key provider:key` an, der Änderungspfad lehnt es aber zur Laufzeit ab —
API-Schlüssel werden aus Sicherheitsgründen nie in der Konfigurationsdatei gespeichert. Setze stattdessen die Umgebungsvariable des Anbieters;
[Umgebungsvariablen](04-environment-variables.de.md) listet die Zugangsdaten-Variablen und enthält ein Beispiel.

`--list-themes`, `--show`, `--validate` und `--upgrade` laufen allein: eine Kombination untereinander oder mit einem verändernden Flag (auch
`--api-key`) wird als Bedienfehler abgelehnt. Wertoptionen nehmen einen Wert. `--markdown-enable` braucht `true` oder `false`;
`--system default` löscht den alten Prompt.

```bash
octomind config --model octohub:auto --log-level debug
octomind config --markdown-enable true --markdown-theme dark
octomind config --system default
octomind config --mcp-providers core,runtime,orchestration
octomind config --upgrade
```

`--api-key PROVIDER:KEY` hat kein Kurzflag und nimmt eine Zeichenkette; nutze stattdessen Zugangsdaten aus der Umgebung.

### Format von `--mcp-server`

`--mcp-server name,key=value,...` — das erste kommagetrennte Token ist der Servername; der Rest sind `key=value`-Paare:

| Schlüssel | Bedeutung |
|-----|---------|
| `type` | `http`, `stdio` oder `builtin` (Standard `http`). |
| `url` | Endpunkt-URL — für `http` **erforderlich**. |
| `command` | Zu startende Datei — für `stdio` **erforderlich**. |
| `args` | Durch Leerzeichen getrennte Argumente eines `stdio`-Befehls. |
| `timeout` / `timeout_seconds` | Timeout je Operation in Sekunden (Standard `30`); Fortschritt eines Tool-Aufrufs setzt die Leerlauf-Frist zurück, und sie pausiert, während der Nutzer eine MCP-Elicitation beantwortet. |

Der Name darf nicht leer sein, und jede Option muss `=` enthalten. Nur das erste `=` trennt Schlüssel und Wert, `url=http://localhost:9000/mcp?mode=read` und `args=--mode=read` behalten ihre Werte also. Fehlerhafte Eingabe wird gemeldet, und nichts wird gespeichert.

```bash
# HTTP server
octomind config --mcp-server "search,url=http://localhost:9000,timeout=60"

# stdio server
octomind config --mcp-server "files,type=stdio,command=octofs"
```

**Beispiele:**

```bash
# Create a default config (only if none exists; otherwise reports
# the current state with no changes — it does NOT regenerate).
octomind config

# Show current settings
octomind config --show

# Validate config
octomind config --validate

# List themes
octomind config --list-themes
```

## `octomind run [TAG]`

Eine interaktive oder nicht-interaktive KI-Sitzung starten.

| Flag | Kurz | Beschreibung |
|------|-------|-------------|
| `TAG` | | Rollenname oder Tap-Agenten-Tag (z. B. `developer` oder `acme:reviewer` für eine Variante in einem privaten Tap). Ohne Angabe gilt `default` der Konfiguration (`assistant`). |
| `--name NAME` | `-n` | Eine benannte Sitzung anlegen oder fortsetzen, wenn sie existiert. |
| `--resume [SESSION]` | `-r` | Per Name fortsetzen; im interaktiven TTY öffnet `--resume` ohne Argument die Auswahl jüngster Sitzungen |
| `--resume-recent` | | Die jüngste Sitzung des aktuellen Verzeichnisses fortsetzen |
| `--format FORMAT` | | Ausgabemodus: nur `plain` oder `jsonl`; andere Werte werden abgelehnt. Standardmäßig nicht gesetzt, was zu `plain` wird. |
| `--model MODEL` | `-m` | Modell überschreiben (Format `provider:model`) |
| `--readonly` | | Eine Nur-Lese-Sitzung starten: nur Tools mit MCP-Annotation `readOnlyHint` true werden angeboten und können laufen. Ein Tool ohne Hinweis gilt als verändernd, und Shell-Runner deklarieren `readOnlyHint: false`, es gibt also keine Shell. Die Sitzung kann nicht delegieren, `/run` und `/workflow` werden verweigert. Der Modus gilt für die ganze Sitzung und wird beim Fortsetzen wiederhergestellt, mit oder ohne Flag; `--readonly` beim Fortsetzen einer schreibbaren Sitzung macht sie von da an nur lesend. Im Code-Modus listet der Tool-Katalog nur Lese-Tools. Das beschränkt die Tools, die das Modell aufrufen kann; selbst konfigurierte Skripte (Skill-`validate`, Guardrail-Skripte, Hooks) laufen weiter. |
| `--daemon` | | Die Sitzung für eingefügte Nachrichten am Leben halten. Für Headless-Betrieb mit `--format jsonl` kombinieren; im TTY bleibt sie interaktiv. |
| `--sandbox` | | Schreibzugriffe auf das Arbeitsverzeichnis beschränken. Siehe [Sandbox](#sandbox). |
| `--hook NAME` | | Webhook-Hook(s) per Name aktivieren (in `[[hooks]]` definiert). Wiederholbar. Siehe [Daemon & Hooks](../integration/03-daemon-and-hooks.de.md). |
| `--schema PATH` | | Pfad zu einer JSON-Schema-**Objekt**datei. Bindet die Ausgabe des Modells daran (strukturierte Ausgabe). Das aufgelöste Modell muss sie unterstützen, sonst scheitert der Lauf sofort. Siehe Hinweis unten. |

**Interaktivität und `--format`:** `--format` ist standardmäßig nicht gesetzt. Fehlt es und ist stdin ein TTY, läuft die Sitzung
**interaktiv**. Ist `--format` angegeben (`plain` oder `jsonl`) **oder** stdin gepipt, läuft sie **nicht-interaktiv** und liest die Eingabe
von stdin. Intern wird ein nicht gesetztes Format zu `plain`.

`run` hat kein Nachrichtenargument: sein einziges Positionsargument ist `TAG`. Mit `--format` braucht ein Lauf ohne Daemon nicht leeres
gepiptes stdin; ein TTY ergibt einen Fehler. Fortsetzen ohne explizites Tag stellt die gespeicherte Rolle wieder her.

**Daemon-Modus:** `--daemon` hält die Sitzung nach einem Zug am Leben. Kombiniere es mit `--format jsonl` für einen Headless-Ereignisstrom.
An einem TTY ohne `--format` startet es mit leerer Anfangseingabe, und das Terminal bleibt interaktiv. Weitere Nachrichten fügst du mit
[`octomind send --name <name>`](#octomind-send) ein.

**Strukturierte Ausgabe (`--schema`):** übergib den Pfad zu einer JSON-Schema-**Objekt**datei, um die Modellausgabe zu binden. Das Schema
gilt für jede Assistant-Antwort über die Lebensdauer der Sitzung — über mehrere Züge, Fortsetzen und Daemon-Modus —, während Tool-Aufrufe
darunter normal laufen. Meldet das aufgelöste Modell keine Unterstützung, scheitert der Lauf vor der Anbieteranfrage. Das Schema ist eine
reine Laufzeit-Überschreibung und wird nicht gespeichert, gib es beim Fortsetzen also erneut an. Am nützlichsten mit `--format jsonl`. Ein
fertiges Beispiel liegt unter [`config-templates/todos.schema.json`](../../config-templates/todos.schema.json).

**Beispiele:**

```bash
# Interactive session with the default tap agent
octomind run

# Tap agent
octomind run developer

# Read-only session
octomind run developer --readonly

# Non-interactive: pipe message via stdin
echo "Explain the auth module" | octomind run --format plain

# Named session
octomind run --name feature-auth

# Resume session
octomind run --resume feature-auth
octomind run --resume-recent

# Daemon mode with webhook
echo "Wait for build events" | octomind run --name ci-watcher --daemon --format jsonl --hook github-push

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6

# Structured output — constrain replies to a JSON Schema (structured-output models only)
echo "List the top 3 TODOs" | octomind run developer --format jsonl --schema config-templates/todos.schema.json
```

## `octomind server [TAG]`

Einen WebSocket-Server für entfernte KI-Sitzungen starten.

| Flag | Kurz | Beschreibung |
|------|-------|-------------|
| `TAG` | | Rollenname oder Tap-Agentenname |
| `--host HOST` | | Bind-Adresse (Standard: `127.0.0.1`) |
| `--port PORT` | `-p` | Port (Standard: `8080`) |
| `--sandbox` | | Schreibzugriffe auf das Arbeitsverzeichnis beschränken. Siehe [Sandbox](#sandbox). |
| `--allow-origin ORIGIN` | | Einen Browser-Header `Origin` erlauben; wiederholbar. Nicht aufgeführte Origins werden abgelehnt, native Clients ohne `Origin` brauchen keinen Eintrag. |

**Beispiele:**

```bash
octomind server
octomind server --host 0.0.0.0 --port 9090
octomind server developer --sandbox
octomind server --allow-origin http://localhost:3000
```

## `octomind acp [TAG]`

Als Agent-Client-Protocol-Agent über stdio laufen (für Editor-Integration).

| Flag | Kurz | Beschreibung |
|------|-------|-------------|
| `TAG` | | Rollenname oder Tap-Agentenname |
| `--readonly` | | Wie `octomind run --readonly`: nur Tools mit MCP-Annotation `readOnlyHint` true werden angeboten und können laufen, und die Sitzung kann nicht delegieren. |
| `--name NAME` | `-n` | Sitzungsname (genutzt, wenn der Client eine Sitzung anlegt) |
| `--resume SESSION` | `-r` | Eine bestimmte Sitzung per Name fortsetzen |
| `--resume-recent` | | Die jüngste Sitzung fortsetzen |
| `--model MODEL` | `-m` | Modell überschreiben (Format `provider:model`) |
| `--effort LEVEL` | | Reasoning-Effort überschreiben: `none`, `low`, `medium`, `high`, `xhigh` oder `max`. Ohne Angabe nutzen Sitzungen die Stufe der Rolle. Eine ohne das Flag fortgesetzte Sitzung behält die Stufe, mit der sie begonnen hat. |
| `--sandbox` | | Schreibzugriffe auf das Arbeitsverzeichnis beschränken. Siehe [Sandbox](#sandbox). |

**Beispiele:**

```bash
octomind acp
octomind acp developer --sandbox
octomind acp -m openai:gpt-5.6-luna
```

## `octomind tap [TAP] [PATH]`

Registry-Taps (Agentenquellen im Homebrew-Stil) hinzufügen oder auflisten. Ersetze `myorg/my-tap` und den lokalen Pfad unten durch deinen
Tap. `myorg/my-tap` löst zum Repository `myorg/octomind-my-tap` auf.

| Argument | Beschreibung |
|----------|-------------|
| `TAP` | Tap-Kennung (Format `user/repo`). Weglassen, um alle Taps zu listen. |
| `PATH` | Optionaler lokaler Pfad. Falls angegeben, wird verlinkt statt von GitHub geklont. |

**Beispiele:**

```bash
# List all taps
octomind tap

# Add tap from GitHub
octomind tap myorg/my-tap

# Add local tap (symlink)
octomind tap myorg/my-tap /path/to/local/tap
```

## `octomind tap init <TAP>`

Ein neues Tap-Repository aus dem Gerüst des Standard-Taps (`scaffolds/tap/` in [muvon/octomind-tap](https://github.com/muvon/octomind-tap))
erzeugen. Rendert die Vorlage, prüft sie, führt `git init` aus und registriert das Verzeichnis als lokalen Tap — der Start-Agent ist sofort
ausführbar.

| Argument | Beschreibung |
|----------|-------------|
| `TAP` | Neue Tap-Kennung (Format `user/repo`). |
| `--agent NAME` | Name des Start-Agenten: Kleinbuchstaben, Ziffern und Bindestriche, kein `:`. Wird nach `agents/<name>/default.toml` geschrieben. Standard ist der Repo-Name. |
| `--dir DIR` | Zielverzeichnis. Standard ist `./octomind-<repo>`. |

**Beispiele:**

```bash
# Scaffold ./octomind-team, validate, git init, register as local tap
octomind tap init acme/team --agent team

# Then run the starter agent (team)
octomind run team

# Custom starter agent and destination
octomind tap init acme/team --agent legal --dir ~/work/acme-tap
```

Das Ziel muss fehlen oder ein leeres Verzeichnis sein. Das Rendern scheitert, wenn ein Gerüst-Token unaufgelöst bleibt oder der vom
installierten Gerüst deklarierte Prüfbefehl scheitert.

## `octomind untap <TAP>`

Einen zuvor hinzugefügten Tap entfernen. `TAP` ist erforderlich; nutze eine von `octomind tap` gelistete Kennung.

```bash
octomind untap myorg/my-tap
```

## `octomind vars`

Alle Platzhaltervariablen und ihre aktuellen Werte zeigen.

| Flag | Kurz | Beschreibung |
|------|-------|-------------|
| `--preview` | `-p` | Kurze Vorschau (bis 3 Zeilen) jedes Platzhalterwerts zeigen |
| `--expand` | `-e` | Volle aufgelöste Werte zeigen |

Ohne Flag läuft `vars` im Modus **list** (Namen und Beschreibungen). `--preview` und `--expand` lassen sich nicht kombinieren.

```bash
octomind vars
octomind vars --preview
octomind vars --expand
```

Zeigt die Platzhalter, die `octomind vars` meldet: `{{DATE}}`, `{{SHELL}}`, `{{OS}}`, `{{BINARIES}}`, `{{CWD}}`, `{{HOME}}`, `{{SYSTEM}}` (volle
Systeminfo), `{{CONTEXT}}` (README, git status, git tree), `{{GIT_STATUS}}`, `{{GIT_TREE}}` und `{{README}}`. (`{{ROLE}}` wird in Rollenprompts
ersetzt, steht aber **nicht** unter den Werten, die `vars` listet.)

## `octomind send`

Eine Nachricht in eine laufende benannte Sitzung einfügen.

Wirkt auf jede laufende Sitzung mit gestartetem Inject-Listener (meist mit `--daemon` gestartet, aber nicht nur). Die Nachricht erreicht die
Sitzung über einen Transport je Betriebssystem:

- **Unix:** ein Unix-Domain-Socket unter `<run_dir>/<stem>.sock` (lange Namen werden gekürzt und mit einem achtstelligen SHA-256-Präfix versehen) (das Laufzeitverzeichnis ist `$XDG_RUNTIME_DIR/octomind/` oder ohne diese Variable `<system tmp>/octomind-<uid>/`).
- **Windows:** eine Named Pipe `\\.\pipe\octomind-<name>`.

Die Sitzung antwortet bei erfolgreicher Zustellung mit `ok`; jede andere Antwort gilt als Fehler und wird gemeldet.

| Flag | Kurz | Beschreibung |
|------|-------|-------------|
| `--name NAME` | `-n` | Name der laufenden Zielsitzung (erforderlich) |
| `MESSAGE` | | Nachrichtentext. Ohne Angabe wird von stdin gelesen. |

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Check build status"
```

## `octomind workflow [NAME|FILE]`

Einen mehrstufigen, in einer TOML-Datei definierten Workflow ausführen.

| Flag | Kurz | Beschreibung |
|------|-------|-------------|
| `NAME|FILE` | | Name eines Tap-Workflows oder lokaler TOML-Pfad. Weglassen, um verfügbare Tap-Workflows zu listen. |
| `--dry-run` | | Ausführungsplan prüfen und ausgeben, ohne Schritte auszuführen |
| `--format <FORMAT>` | | Nur `plain` oder `jsonl`; andere Werte werden abgelehnt. `jsonl` streamt je Schritt ein `assistant`-Ereignis und ein zusammengefasstes `cost`-Ereignis auf stdout |

Ein Workflow-Lauf liest die Eingabe von stdin; das Listen und `--dry-run` nicht. Öffentliche Tap-Workflows dürfen nur öffentliche Tap-Rollen
referenzieren; lokale Dateien unterliegen der Einschränkung nicht. Antworten je Schritt, Fortschritt, Kosten und Token-Statistiken gehen auf
**stderr**. Beim Ausführen erhält **stdout** nur bei `--dry-run` (der Plan) oder `jsonl` Ausgabe. Das Listen ohne Ziel geht ebenfalls auf
stdout. Mit `--format jsonl` streamt stdout eine Zeile
`{"type":"assistant","content":...,"step":"<name>","session_id":""}` **sobald jeder Schritt fertig ist** (das Endergebnis ist einfach die
letzte), gefolgt von einer Zeile `{"type":"cost",...}` mit zusammengefassten Token und Kosten. Das sind dieselben Ereignisformen wie bei
`octomind run --format jsonl`, mit zusätzlichem Feld `step` für den Ursprungsschritt (in `run`-Ausgaben weggelassen). Workflows haben keine
einzelne fortsetzbare Sitzung, `session_id` ist also leer. Siehe [Workflows](../usage/09-workflows.de.md).

Lege `myflow.toml` mit dieser lauffähigen Ein-Schritt-Definition in deinem Arbeitsverzeichnis an:

```toml
name = "refine"

[[steps]]
name = "refine"
role = "task_refiner"
prompt = "{{input}}"
```

```bash
octomind workflow
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
octomind workflow myflow.toml --dry-run
```

## `octomind completion <SHELL>`

Shell-Vervollständigungsskripte erzeugen.

| Argument | Beschreibung |
|----------|-------------|
| `SHELL` | Ziel-Shell: `bash`, `zsh`, `fish`, `powershell`, `elvish` |

| Shell | Befehl |
|-------|---------|
| Bash | `octomind completion bash > ~/.local/share/bash-completion/completions/octomind` |
| Zsh | `octomind completion zsh > ~/.zfunc/_octomind` |
| Fish | `octomind completion fish > ~/.config/fish/completions/octomind.fish` |
| PowerShell | `octomind completion powershell > octomind.ps1` |
| Elvish | `octomind completion elvish > octomind.elv` |

Lege vor dem Umleiten das Zielverzeichnis an. Für Zsh:

```bash
mkdir -p ~/.zfunc
octomind completion zsh > ~/.zfunc/_octomind
```

Füge in deiner Shell-Konfiguration `~/.zfunc` vor `compinit` zum `fpath` von Zsh hinzu.

Die Skripte für **bash**, **zsh**, **fish** und **PowerShell** vervollständigen Agenten-Tags und Rollennamen für `octomind run <TAB>`, Tap-Workflows für
`octomind workflow <TAB>` und installierte Taps für `octomind untap <TAB>`. Die Namen holen sie vom versteckten Befehl
`complete`. Das Skript für Elvish vervollständigt diese Namen nicht.

## Versteckte interne Befehle

Diese Befehle fehlen in der normalen Hilfe, sind aber aufrufbar. Octomind und deine Shell führen sie für dich aus. `complete` liest gecachte
Tap-Daten; ein unbekannter Unterbefehl gibt nichts aus.

| Befehl / Argument | Erforderlich / Standard | Bedeutung |
|---|---|---|
| `complete SUBCOMMAND` | Erforderlich | `run` listet Agenten-Tags und konfigurierte Rollen; `workflow` listet öffentliche Workflows; `untap` listet installierte Taps. |
| `compact --fold PATH --session-file PATH` | Beide erforderlich | Ein One-Shot-`run` startet es beim Beenden, um eine ausstehende Komprimierung im Hintergrund abzuschließen. |
| `engine-tools` | Keine Argumente; nur in Builds mit `server` | Eine externe Engine startet es, um die Tools ihrer Sitzung zu erreichen. |
| `acp --copy` | Aus | Wird von einer Sitzung gesetzt, die eine Kopie ihrer selbst startet; die Kopie kann keine weiteren Kopien starten. |
| `acp --bound-tap` | Aus; braucht `TAG` und `--name` | Wird von einem Tap-Lauf gesetzt, um genau das für diesen Lauf festgelegte Manifest zu laden. |

```bash
octomind complete run
octomind complete workflow
```

## Sandbox

Ist sie aktiviert, beschränkt die Sandbox Schreibzugriffe mit Landlock unter Linux oder Seatbelt unter macOS und behält die vom jeweiligen
Backend definierten Ausnahmen für Zustand und Temp. Sie ist aktiv, wenn **entweder** die Konfiguration `sandbox` **oder** das Flag `--sandbox`
gesetzt ist, und gilt nur für `run`, `server` und `acp` — alle anderen Unterbefehle ignorieren beides. Andere Plattformen protokollieren,
dass die Sandbox nicht unterstützt wird.

```bash
octomind run developer --sandbox
```

## Exit-Codes

| Code | Bedeutung |
|------|---------|
| `0` | Erfolg. |
| `1` | Der Befehl ist gescheitert; der Fehler geht auf stderr. Ein `run` ohne Daemon endet auch bei gescheitertem Anbieteraufruf mit `1`. |
| `2` | Ungültige Befehlszeilenargumente (vom Argument-Parser gemeldet, bevor etwas läuft). |
| `75` | Ein nicht-interaktives `run` stoppte an einer Ausgabenschwelle (`max_request_spending_threshold` oder `max_session_spending_threshold`). stderr endet mit `Stopped: request spending threshold reached` oder `Stopped: session spending threshold reached`. Die Sitzung ist gespeichert, der Lauf kann fortgesetzt werden (`EX_TEMPFAIL`). |
| `130` | Eine `run`-Sitzung wurde zwangsweise gestoppt: ein zweites Ctrl+C oder SIGTERM unter Unix. Das erste Ctrl+C bricht nur die laufende Operation ab. Auch ein `server` endet mit `130`, wenn eine zweite Stopp-Anforderung sein Herunterfahren abbricht. |

Im interaktiven TTY fragt eine Sitzungs-Ausgabenschwelle `Do you want to continue? (y/N)`, statt den Prozess mit `75` zu beenden.

## Häufige Fragen

- **Warum lehnt `--format` den Start ab?** Pipe einen nicht leeren Prompt; umgeleitetes leeres stdin scheitert auch im Daemon-Modus.
- **Warum scheitert `--resume` ohne Argument im Skript?** Gib einen Sitzungsnamen an; die Auswahl braucht ein interaktives TTY.
- **Warum scheitert `send`?** Die empfangende Sitzung muss noch mit aktivem Inject-Listener laufen. Eine nur gespeicherte Sitzung kann
  keine Nachrichten empfangen.
- **Warum scheitert ein Hook?** Die Namen von `--hook` müssen in `[[hooks]]` existieren; eine vollständige Hook-Konfiguration steht unter
  [Daemon & Hooks](../integration/03-daemon-and-hooks.de.md).

## Hilfe und Version

| Flag | Kurz | Beschreibung |
|------|-------|-------------|
| `--help` | `-h` | Hilfe zum Hauptbefehl oder Unterbefehl. |
| `--version` | `-V` | Versionsflag des Hauptbefehls; Unterbefehle erben es nicht. |

```bash
octomind --version
octomind help tap init
octomind run --help
```

## Quellübersicht

CLI-Registrierung: [main.rs](../../src/main.rs). Argumentstrukturen und Verhalten: [run.rs](../../src/commands/run.rs),
[config.rs](../../src/commands/config.rs), [server.rs](../../src/commands/server.rs),
[acp.rs](../../src/commands/acp.rs), [tap.rs](../../src/commands/tap.rs), [untap.rs](../../src/commands/untap.rs),
[login.rs](../../src/commands/login.rs), [send.rs](../../src/commands/send.rs),
[vars.rs](../../src/commands/vars.rs),
[workflow.rs](../../src/commands/workflow.rs), [complete.rs](../../src/commands/complete.rs). Schema der Workflow-Dateien: [schema.rs](../../src/workflow/schema.rs).
Zustandspfade: [directories.rs](../../src/directories.rs).

## Siehe auch

- [Sitzungsbefehle](02-session-commands.de.md)
- [Konfigurationsreferenz](03-config-reference.de.md)
- [Umgebungsvariablen](04-environment-variables.de.md)
- [Workflows](../usage/09-workflows.de.md)
