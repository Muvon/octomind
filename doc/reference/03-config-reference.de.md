# Konfigurationsreferenz: TOML-Felder und Standardwerte von Octomind

Nutze diese Referenz beim Bearbeiten der TOML-Konfiguration von Octomind oder bei Ladefehlern, mit jedem Feld und seinem Standardwert.
Sie deckt die vollständige ausgelieferte Vorlage, optionale geparste Felder sowie Einstellungen zu Modellen, Rollen, Tools und Plugins ab.

## Loslegen

```bash
octomind config
octomind config --show
octomind config --validate
```

Der Standardpfad ist `~/.local/share/octomind/config/config.toml` auf macOS/Linux und `%LOCALAPPDATA%\octomind\config\config.toml` unter
Windows. Pfad- und Zugangsdaten-Überschreibungen stehen unter [Umgebungsvariablen](04-environment-variables.de.md). `--show` zeigt ausgewählte
Einstellungen, keinen vollständigen TOML-Dump. Der Start kann auch bei Ansichtsbefehlen eine Konfiguration anlegen oder migrieren. Die
vollständige Ausgangsdatei ist [default.toml](../../config-templates/default.toml).

Die Tabellen unten folgen der Reihenfolge der Vorlage. „Standard“ meint den in der Vorlage ausgelieferten Wert, nicht die Erlaubnis, einen
erforderlichen Schlüssel wegzulassen. Beispiele sind Fragmente zum Einfügen in die vollständige Datei; ersetze eine vorhandene Tabelle,
statt sie doppelt zu deklarieren. Arrays benannter Einträge brauchen beim Überschreiben eines Namens den vollständigen Ersatz.

## Konfiguration in mehreren Dateien

Octomind unterstützt aufgeteilte Konfiguration. Alle `*.toml`-Dateien im Konfigurationsverzeichnis werden zusammengeführt:

1. `config.toml` wird zuerst geladen
2. Andere `*.toml`-Dateien folgen alphabetisch
3. Tabellen werden tief zusammengeführt; Arrays von Tabellen aneinandergehängt; skalare Arrays wie `allowed_tools` werden ersetzt
4. Array-Einträge mit gleichem `name` werden entdoppelt (der ganze letzte Eintrag hat Vorrang; kein Feld-Patch)
5. Skalare Werte werden von späteren Dateien überschrieben

So ordnest du die Konfiguration nach Themen (z. B. `mcp-github.toml`, `commands-custom.toml`).

**Sonderfall: Überschreibungsdateien `mcp-*.toml`**

Dateien nach dem Muster `mcp-*.toml` werden **NACH** allen anderen `*.toml`-Dateien geladen, unabhängig von ihrer alphabetischen Position.
So überschreiben sie zuverlässig gleichnamige MCP-Server aus früheren Dateien wie `mcp.toml`.

Ohne diese Sonderbehandlung würde `mcp.toml` lexikografisch nach `mcp-github.toml` sortieren und Server-Überschreibungen still überschreiben.

Diesen Mechanismus nutzt die Aktion `persist` des vom Modell aufrufbaren Tools `mcp`, die bei Aktivierung nach
`<config_dir>/mcp-<name>.toml` mit `auto_bind = ["<role>"]` schreibt. Beim Speichern eines deaktivierten Servers fehlt `auto_bind`; er bleibt
definiert, wird aber beim nächsten Start nicht automatisch aktiviert.

Das gewählte `OCTOMIND_CONFIG_PATH` bestimmt das zusammenzuführende Verzeichnis und den primären Migrations- und Speicherpfad; das Laden
beschränkt sich nicht auf eine Datei. Die Datei namens `config.toml` sortiert weiter zuerst. Gewöhnliche Änderungen speichern in den geladenen
Pfad; `config --upgrade` und angezeigte Pfade nutzen das Standard-`<data>/config/config.toml`. Gibt es kein TOML, legt das Laden die
eingebettete Standardkonfiguration an. Vorhandene Dateien müssen zusammen die Pflichtfelder liefern; sie werden nicht automatisch über die
Vorlage gelegt.

Lege für eine aufgeteilte Konfiguration das Folgende in `model-local.toml` neben `config.toml`:

```toml
[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## Einstellungen auf oberster Ebene

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `version` | u32 | `41` | Konfigurationsversion. Nicht ändern. Dient automatischen Upgrades. |
| `log_level` | string | `"info"` | Ausführlichkeit: `"none"`, `"info"`, `"debug"` |
| `default` | string | `"assistant"` | Standard-Agent für `run`, `acp` und `server` ohne Angabe. Siehe Hinweis unten. |
| `sandbox` | bool | `false` | Schreibzugriffe für `run`, `acp` und `server` beschränken; diese Befehle nehmen auch `--sandbox`. |
| `telemetry` | bool | `true` | Nutzungstelemetrie, anonym, außer du bist beim Octomind-Hub angemeldet. Je Lauf durch `OCTOMIND_TELEMETRY` überschrieben, davor durch `DO_NOT_TRACK=1`. Die exakte Feldliste steht unter [Telemetrie](04-environment-variables.de.md#telemetrie). |
| `commit_attribution` | string | `"Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"` | Git-Trailer, den der Agent an von ihm geschriebene Commits hängt, sofern der Nutzer zur Zuordnung nichts anderes sagt. `""` = kein Trailer und keine Anweisung im System-Prompt. |

> **Zum Wert `default`:** `"assistant"` ist ein **Tap-Agent** aus dem eingebauten Standard-Tap `muvon/tap` (GitHub-Repo `github.com/muvon/octomind-tap`) — *keine* in dieser Datei definierte Rolle. Er ist der globale Assistent. Ein Name wird zuerst gegen deine lokalen `[[roles]]` aufgelöst, eine gleichnamige lokale Rolle hat also Vorrang; sonst startet der gleichnamige Tap-Agent. Der Wert ist ein Tag: `<namespace>` für den Basis-Agenten eines Namensraums oder `<namespace>:<variant>` für eine Variante eines privaten Taps; `<namespace>:default` ist der Basis-Agent.

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"
```

## Leistung und Grenzen

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `mcp_response_tokens_threshold` | usize | `20000` | Harte Grenze für Token von MCP-Antworten. Bei Überschreitung gekürzt. Auch das geteilte Budget je Prompt für eingebettete ACP-Textressourcen und Datei-Links. `0` = unbegrenzt. |
| `max_session_tokens_threshold` | usize | `300000` | Sicherheitsgrenze für den vollen Kontext, zusätzlich gedeckelt durch Modellfenster minus Ausgabereserve. `0` entfernt diese konfigurierte Grenze, nicht die des Modells. Maximum `2,000,000`; ein nicht behebbarer Überlauf ergibt vor der Anbieteranfrage einen Fehler. |
| `cache_keepalive_enabled` | bool | `false` | Den Prompt-Cache mit Pings warm halten, während die Sitzung auf eine Antwort oder einen langen Tool-Lauf wartet. Intervall ist 0,9 × die TTL der neuesten Cache-Marke (270s beim 5m-Gesprächscache). Jeder Ping ist ein Cache-Vorwärmen (`max_tokens: 0`, nur Cache-Lesen, keine Ausgabe). Die Pings je Wartezeit richten sich nach Modellpreis und den eigenen Wartezeiten der Sitzung (Antworten, Hintergrundarbeit und Tool-Läufe getrennt gelernt), begrenzt auf `(cache_write − cache_read) / cache_read × tail share` Pings, auf zwei Pings, bis drei Wartezeiten einer Art gemessen sind, und auf die längste gesehene Wartezeit der Art; ein bekanntes geplantes Aufwachen wird überbrückt, wenn bezahlbar. Kein Ping, wenn die nächste Anfrage das Gespräch ohnehin komprimiert oder kürzt, und ein Ping, der den Cache verfehlt oder ratenbegrenzt wird, stoppt das Warmhalten. `/info` meldet gesendete Pings, ihre Kosten und das letzte Budget. Nur Anbieter mit Keepalive-Richtlinie werden gepingt; über `octohub:` (>= 0.16.3) wärmt der Hub nur die Spur, die das Gespräch bediente, wenn ihr Anbieter eine Richtlinie hat. |

```toml
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false
```

## Benutzeroberfläche

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `enable_markdown_rendering` | bool | `true` | KI-Antworten mit Markdown-Darstellung hübsch ausgeben. |
| `markdown_theme` | string | `"default"` | Theme: `"default"`, `"dark"`, `"light"`, `"ocean"`, `"solarized"`, `"monokai"` |
| `max_session_spending_threshold` | f64 | `0.0` | Seit dem letzten akzeptierten Kontrollpunkt ausgegebene USD; die interaktive CLI fragt, ob weiter, gepipt/ACP/WebSocket lehnt ab. `0.0` = keine Grenze. |
| `max_request_spending_threshold` | f64 | `0.0` | Ausgabengrenze je Anfrage. Bei Überschreitung stoppt die Ausführung. `0.0` = keine Grenze. |
| `max_identical_rounds` | usize | `10` | Harter Stopp für außer Kontrolle geratene Tool-Schleifen: wiederholen so viele Tool-Runden hintereinander seit dem letzten neuen Ergebnis schon gesehene Aufrufe und Ergebnisse (die vorige Runde erneut oder ein Zyklus aus einigen wenigen), endet der Zug mit einem Hinweis statt einer weiteren Modellanfrage. `0` = aus. In der Datei erforderlich; das Upgrade auf Version 32 ergänzt es mit dem Wert des früheren `supervisor.max_identical_rounds`. |

```toml
enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
```

## Automatische Aktivierung von Fähigkeiten

| Feld | Typ | Standard | Beschreibung |
|---|---|---|---|
| `auto_capabilities` | bool | `true` | Automatische Aktivierung von Fähigkeiten bei Nutzernachrichten. Abschalten verlangt manuelle Aufrufe `capability(action="enable")`. |

```toml
# Root keys must precede the first table header.
auto_capabilities = true
```

## `plugins`

Ein Plugin ist ein eigenes Programm, das an der Agentenschleife teilnimmt. Octomind sendet ihm an festen Punkten ein Ereignis (Sitzungsstart,
jeder Prompt, vor und nach Tool-Aufrufen, Zugende usw.) und wendet die Effekte der Antwort an. Die Liste ist optional; fehlt sie oder ist sie
leer, läuft die schlichte Agentenschleife. Wie octomind sie startet und überwacht, steht unter [Plugins](../usage/14-supervisor.de.md).

Die ausgelieferte `config-templates/default.toml` hat `plugins = []`. Eine **neue** Konfiguration, beim ersten Lauf oder durch `octomind config`
angelegt, führt einen Eintrag, Besydr (als Inline-Array, weil Wurzelschlüssel vor dem ersten Tabellenkopf stehen müssen):

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

Ist `besydr` nicht installiert, lädt octomind es beim ersten Einsatz aus dem signierten Release des Eintrags herunter und aktualisiert es nie
von selbst. Um ohne es zu laufen, setze `enabled = false` am Eintrag oder entferne ihn. Einträge dürfen auch als `[[plugins]]`-Tabellen
geschrieben werden, etwa in einer aufgeteilten Konfigurationsdatei.

| Feld | Typ | Standard | Beschreibung |
|---|---|---|---|
| `name` | string | erforderlich | Eindeutiger Name in Hinweisen und Logs. Ein doppelter Name ist ein Prüffehler. |
| `type` | enum | erforderlich | `"stdio"` (octomind startet das Programm und spricht über Standardein- und -ausgabe), `"socket"` (lokaler Unix-Socket; unter Windows nicht unterstützt) oder `"http"` (octomind sendet jede Nachricht als POST an eine URL). |
| `command` | string | fehlt | Zu startendes Programm. Für `stdio` erforderlich; bei `socket` nur gestartet, wenn unter `path` nichts antwortet. |
| `args` | string array | `[]` | Argumente von `command`. |
| `path` | string | fehlt | Socket-Pfad. Für `socket` erforderlich. |
| `url` | string | fehlt | Endpunkt, beginnend mit `http://` oder `https://`. Für `http` erforderlich. |
| `headers` | string map | `{}` | Zusätzliche Anfrage-Header für `http`. Werte unterstützen `{{ENV:KEY}}`. |
| `enabled` | bool | `true` | `false` behält den Eintrag, startet das Plugin aber nicht. |
| `roles` | string array | `[]` | Rollen, für die das Plugin gilt; leer heißt alle. Ein Eintrag passt exakt zum Tag des laufenden Agenten oder nennt seinen Namensraum, `developer` deckt also auch `developer:acme` ab. |
| `timeout_seconds` | u64 | fehlt | Obergrenze in Sekunden, wie lange octomind ohne Lebenszeichen auf die Antwort eines Ereignisses wartet, `1` bis `3600`. Ein Plugin deklariert diese Zeit je Ereignis (30 Sekunden für nicht deklarierte und den Handshake); ist dies gesetzt, gilt der kleinere Wert. |
| `install_manifest` | string | fehlt | `https://`-URL eines signierten Release-Manifests. Ist `command` nicht installiert, lädt octomind daraus das Programm für diesen Rechner. Nur für `stdio` und `socket`; braucht `command` und `install_key`. |
| `install_key` | string | fehlt | Ed25519-Public-Key (Base64 von 32 Byte), mit dem das Manifest signiert sein muss. Braucht `install_manifest`; jedes ist ohne das andere ungültig. |

Unbekannte Schlüssel in einem Eintrag werden abgelehnt. Kann ein Plugin nicht gestartet werden oder antwortet es nicht, macht octomind ohne es
weiter und zeigt einen Hinweis. Nach 3 fehlgeschlagenen oder unbeantworteten Ereignissen in Folge pausiert es das Plugin 30
Sekunden und versucht es dann erneut. Jeder fehlgeschlagene Versuch verdoppelt die Pause, auf höchstens 10 Minuten (siehe
[Fehlschläge](../integration/05-plugins.de.md#fehlschläge)). Die Einstellungen von Besydr stehen in seiner eigenen Konfigurationsdatei, nicht hier:
siehe [Konfiguration von Besydr](https://besydr.com/docs/configuration).

## `[model]`

Das vollständige Profil des Hauptmodells und die Vererbungsbasis. Dauerhafte Rollen- und Komprimierungsprofile nutzen dieselben Felder;
Tap- und Workflow-Überschreibungen nur mit Namen behalten die geerbten Parameter.

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `name` | string | `"octohub:auto"` | Modellkennung mit Anbieter-Präfix |
| `reasoning_effort` | enum | `"medium"` | `"none"`, `"low"`, `"medium"`, `"high"`, `"xhigh"` oder `"max"`. `"none"` verlangt kein Reasoning und schaltet Denken aus, wo der Anbieter einen Schalter hat (Alibaba, DeepSeek, Z.AI, OpenRouter, OpenAI); der Standard für `[compression.model]`, dessen Ausgabe eine Zusammenfassung ist, keine Entscheidung |
| `max_tokens` | u32 | `32768` | Maximale Output-Token; `0` nutzt das Anbieterverhalten |
| `max_retries` | u32 | `1` | Wiederholungsversuche beim Anbieter |
| `retry_timeout` | u64 | `30` | Basis des exponentiellen Backoffs in Sekunden |
| `request_timeout_seconds` | u64 | `300` | Gesamtfrist je HTTP-/WebSocket-Versuch; `0` schaltet sie ab |
| `stream_timeout_seconds` | u64 | `0` | Grenze der Untätigkeit einer SSE-/WebSocket-Antwort; `0` schaltet sie ab; verlängert nie die Gesamtfrist |
| `request_transport` | enum | `"websocket"` | `"websocket"` oder `"http"`. Gilt nur für Modelle `octohub:` und `chatgpt:`; andere Anbieter ignorieren es. In der Datei erforderlich; die Migration v26 ergänzt es als `"websocket"` |

`request_transport` gilt für jeden Modellaufruf `octohub:` und `chatgpt:`, auch für Komprimierungsaufrufe, die es erben. Zum Abwählen setze
`request_transport = "http"`. WebSocket-Fehler fallen nicht still auf HTTP zurück und wiederholen keine Anfrage. Die Bibliothek leitet die
Octohub-WebSocket-URL aus der bestehenden Octohub-HTTP(S)-Basis-URL ab und bewahrt private Hosts und Ports; ein eigener Endpunkt ist nicht nötig.

ChatGPT-WebSocket-Aufrufe: jedes empfangene Antwortereignis oder Ping/Pong setzt den Untätigkeits-Timer zurück; das Warten auf eine
Sitzungsverbindung verbraucht ihn nicht. Der Verbindungsaufbau hat eine eigene Frist.

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
stream_timeout_seconds = 0
request_transport = "websocket"
```

## `[capabilities]`

Zuordnung von Fähigkeitsnamen zu Anbieter-Überschreibungen. Tap-Agenten nutzen sie, um bestimmte Fähigkeiten auf andere Anbieter zu leiten.

```toml
[capabilities]
codesearch = "octocode"  # uses capabilities/codesearch/octocode.toml
```

Typ: Map von Strings auf Strings; Standard `{}`. Jeder Schlüssel zeigt auf eine Anbieter-TOML im `capabilities/`-Verzeichnis des Taps.

## `[taps]`

Map von String auf String, Standard `{}`, vom Tap-Agenten-Tag zum Modellnamen. Ein Schlüssel ist ein Tag (`"acme:reviewer"`) oder ein Namensraum
(`"acme"`, Basis-Agent und jede Variante ohne eigenen Schlüssel); ein exaktes Tag schlägt seinen Namensraum. Sie ändert nur `name`; alle anderen
Parameter kommen vor jeder unabhängigen Rollenüberschreibung aus dem Hauptprofil.

```toml
[taps]
"developer" = "ollama:glm-5.3"
"assistant" = "openai:gpt-5.6-luna"
```

**Priorität (die höchste hat Vorrang):** explizite Laufzeit-Überschreibung > `[roles.model]` der aktiven Rolle > Tap-Namenszuordnung > `[model]`.

1. CLI-Flag `--model` (falls angegeben)
2. Das `model`, das Rolle bzw. Manifest des Agenten deklariert (für `developer` das Rollenmodell des Manifests)
3. Hauptprofil `[model]` — sein `name` wird durch die passende Tap-Zuordnung ersetzt, wenn vorhanden

`[taps]` gilt nur für Tap-Agenten. Schlichte Rollen lösen `[roles.model]` direkt gegen `[model]` auf.

## `[[roles]]`

Eigene Rollen definieren, die von Taps gelieferte Agenten überschreiben oder erweitern.

| Feld | Typ | Erforderlich | Beschreibung |
|-------|------|----------|-------------|
| `name` | string | ja | Rollenkennung (z. B. `"developer"`, `"assistant"`) |
| `system` | string | ja | System-Prompt. Unterstützt Vorlagenvariablen. |
| `welcome` | string | ja | Willkommensnachricht beim Sitzungsstart. Unterstützt Vorlagenvariablen; `""` für kein Banner. |

Die ausgelieferten Rolleneinträge stehen unten; die vollen Standard-Texte `system` stehen in der verlinkten Vorlage. Keiner dieser drei Einträge
deklariert eine Modellüberschreibung. `system` und `welcome` sind erforderliche Strings ohne allgemeinen Standard für eine neue Rolle.

| Name | Zweck des Standard-System / welcome | Standard-`server_refs` | Standard-`allowed_tools` |
|---|---|---|---|
| `task_refiner` | Die echte Nutzerbitte verfeinern; `""` welcome. | `[]` | `[]` |
| `task_researcher` | Gezielten Kontext sammeln; `""` welcome. | `["filesystem"]` | `["view"]` |
| `reduce` | Architekturgeschichte behalten; `""` welcome. | `[]` | `[]` |

### `[roles.model]`

Optionales partielles Modellprofil der Rolle. Jedes weggelassene Feld erbt den Wert aus `[model]`. Das Beispiel unten ändert nur Name und Effort.

### `[roles.mcp]`

MCP-Konfiguration der Rolle. Fehlt die ganze Tabelle, sind die Listen leer; ist sie vorhanden, sind beide Listen erforderlich. Die ausgelieferten
Werte unterscheiden sich je Rolle wie oben.

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `server_refs` | string[] | `[]` | Namen der MCP-Server, die für diese Rolle aktiviert werden |
| `allowed_tools` | string[] | `[]` | Muster für den Tool-Zugriff. Leer = alle Tools. Unterstützt Platzhalter: `"core:*"`, `"filesystem:view"` |

```toml
[[roles]]
name = "assistant"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Ready to code. Working in {{CWD}} (Role: {{ROLE}})"

[roles.model]
name = "openai:gpt-5.6-sol"
reasoning_effort = "high"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

## `[mcp]`

Globale Konfiguration des MCP (Model Context Protocol).

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `allowed_tools` | string[] | `[]` | Äußere Grenze für Tools, für jede Rolle und jeden Server, den du während einer Sitzung aktivierst; ein Server ohne erlaubtes Tool startet nie. Leer = keine Grenze. |
| `code_mode` | bool | `true` | An: externe MCP-Tools (stdio/http) gehen nicht als Tool-Definitionen an das Modell; das eingebaute Tool `code` listet sie nach Signatur, und das Modell ruft sie aus Skripten auf, in jeder Sitzung, was auch immer die Rolle gewährt. Aus: jedes Tool geht als Tool-Definition raus, und es gibt kein Tool `code`. |
| `async_yield_seconds` | integer | `0` | Wie viele Sekunden ein Aufruf eines MCP-Servers, Projekt-Tools oder `code` laufen darf, bevor seine Runde ohne ihn beantwortet wird. Der Aufruf läuft als Job der Sitzung weiter, und sein Ergebnis erreicht das Modell, wenn er endet. `0` = aus: ein Aufruf hält seinen Zug, bis er zurückkehrt, und eine vom Aufruf der Sitzung zurückgegebene Server-Task läuft so oder so als Hintergrundjob. Siehe [Lang laufende Tool-Aufrufe](../usage/07-mcp-tools.de.md#lang-laufende-tool-aufrufe). |
| `async_max_wait_seconds` | integer | `600` | Längste Zeit, die ein `wait`-Aufruf auf das Ergebnis eines laufenden Aufrufs wartet, in Sekunden (1 bis 86400). Nur gelesen, wenn `async_yield_seconds` nicht `0` ist. |

### `[[mcp.servers]]`

Definitionen der MCP-Server. Drei Typen: `builtin`, `http`, `stdio`.

**Eingebaute Server** (in der Vorlage deklariert; über Rollenverweise oder exaktes `auto_bind` aktiviert, kein externer Prozess):

| Server | Tools | Beschreibung |
|--------|-------|-------------|
| `core` | `recall` (wenn attention oder governance aktiviert ist) | Abruf aus dem Sitzungsgedächtnis; governance standardmäßig an |
| `orchestration` | `tap`, `schedule`, `monitor` | Delegation, geplante Nachrichten und Überwachung von Ereignisströmen |
| `runtime` | `mcp`, `skill`, `capability` | Server, Skills und Fähigkeiten während einer Sitzung ändern |

> **`filesystem` ist hier nicht deklariert.** Es ist ein externer `stdio`-Server auf Basis von octofs, bereitgestellt über Tap-Fähigkeiten. Die Tools kommen vom installierten externen Server. `/mcp full` zeigt dessen maßgebliche Schemata.

### Gemeinsame Serverfelder

| Feld | Typ | Erforderlich | Beschreibung |
|-------|------|----------|-------------|
| `name` | string | ja | Eindeutige Serverkennung |
| `type` | string | ja | `"builtin"`, `"http"` oder `"stdio"` |
| `timeout_seconds` | u64 | ja | Timeout je Operation; Fortschritt eines Tool-Aufrufs setzt diese Leerlauf-Frist zurück, und sie pausiert, während der Nutzer eine MCP-Elicitation beantwortet (Vorlage: 30) |
| `tools` | string[] | ja | Tool-Filter. Leer = alle Tools. Unterstützt Platzhalter wie `"github_*"`. |
| `auto_bind` | string[] | nein; fehlt | Exakte Rollennamen, für die der Server automatisch eingebunden wird. |

### Felder von HTTP-Servern

| Feld | Typ | Erforderlich | Beschreibung |
|-------|------|----------|-------------|
| `url` | string | ja | URL des Server-Endpunkts |
| `headers` | string map | nein; `{}` | Header jeder Anfrage. Werte unterstützen `{{ENV:KEY}}`-Platzhalter. Ein konfigurierter Header `Authorization` schaltet die OAuth-Erkennung ab. |

> **Authentifizierung:** Konfiguriere für Bearer-Token oder API-Schlüssel einen statischen Header `Authorization`. Ohne ihn nutzt Octomind die MCP Authorization Discovery (RFC 9728), registriert sich per CIMD/DCR und authentifiziert sich mit PKCE.

### Felder von stdio-Servern

| Feld | Typ | Erforderlich | Beschreibung |
|-------|------|----------|-------------|
| `command` | string | ja | Auszuführende Datei |
| `args` | string[] | ja | Befehlsargumente; `[]`, wenn keine |
| `env` | string map | nein; `{}` | Umgebungseinträge des Kindes; Werte unterstützen `{{ENV:KEY}}` |
| `cwd` | string | nein; fehlt | Arbeitsverzeichnis des Kindes; ohne Angabe wird das von Octomind geerbt (Plugins dürfen ihre Wurzel setzen) |

Die Vorlage deklariert `core`, `runtime` und `orchestration`, jeweils mit `type = "builtin"`, `timeout_seconds = 30` und `tools = []`. HTTP-
und stdio-Einträge sind auskommentierte Beispiele, keine aktiven Standards. Timeouts müssen 1–3600 Sekunden sein. Automatisch gebundene Server
bekommen außerdem `server_refs` und bei Beschränkung eine Erlaubnis `server:*` in der zusammengeführten Rolle. Ausführbare Dateien in
`.agents/tools/` werden ebenfalls zu Tools; du deklarierst dafür keinen Server.

```toml
[mcp]
allowed_tools = []
code_mode = true

[[mcp.servers]]
name = "search"
type = "http"
url = "http://localhost:9000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]

[[mcp.servers]]
name = "files"
type = "stdio"
command = "octofs"
args = []
env = { PROJECT_LABEL = "demo" }
cwd = "."
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Das HTTP-Beispiel braucht deinen laufenden Endpunkt und `MY_MCP_TOKEN`; das stdio-Beispiel braucht installiertes `octofs`. Prüfe in einer
Sitzung die tatsächlich aktivierten Tools:

```text
/mcp full
```

## `[[hooks]]`

Webhook-HTTP-Listener, die Nutzlasten durch Skripte leiten und die Ausgabe in Sitzungen einfügen.

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `name` | string | erforderlich | Eindeutige Hook-Kennung |
| `bind` | string | erforderlich | Adresse des HTTP-Servers (z. B. `"0.0.0.0:9876"`) |
| `script` | string | erforderlich | Pfad zum ausführbaren Skript |
| `timeout` | u64 | `30` | Skript-Timeout in Sekunden (1-3600) |

```toml
[[hooks]]
name = "github-push"
bind = "0.0.0.0:9876"
script = "/tmp/octomind-hook.sh"
timeout = 30
```

In der Vorlage ist kein Hook aktiv. Um das Beispiel zu probieren, lege sein Skript an, füge das TOML oben hinzu, starte dann und sende eine
Nutzlast (der letzte Befehl läuft in einem anderen Terminal):

```bash
printf '#!/bin/sh\ncat\n' > /tmp/octomind-hook.sh
chmod +x /tmp/octomind-hook.sh
echo "Wait for webhook messages" | octomind run --name hooks-demo --daemon --format jsonl --hook github-push
curl --data 'Summarize the current task status' http://127.0.0.1:9876/
```

## `[[commands]]`

Eigene Sitzungsbefehle, ausgelöst mit `/run <name>`. Jeder Eintrag delegiert über ACP an eine Rolle — das eigentliche Modell, der System-Prompt
und die MCP-Konfiguration stehen in `[[roles]]`, nicht hier. `name` ist das Wort, das du nach `/run` tippst. Siehe die Feldtabelle unten, mit den
Pflichtfeldern `input_mode` / `output_mode` / `output_role`.

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

Die Vorlage liefert nur den oben gezeigten Befehl `reduce`. Führe ihn in einer bestehenden Sitzung aus:

```text
/run reduce
```

> **Mehrstufige KI-Workflows** werden nicht mehr in dieser Konfiguration definiert. Nutze die externe CLI: `octomind workflow <file.toml>` — siehe [doc/usage/09-workflows.md](../usage/09-workflows.de.md).

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `name` | string | erforderlich | Befehlsname, getippt nach `/run` |
| `description` | string | erforderlich | Lesbare Beschreibung (in Hilfe und MCP) |
| `command` | string | erforderlich | Auszuführender ACP-Befehl: `"octomind acp <role_name>"` (im Prozess der Sitzung bedient) oder ein anderes Programm, das ACP über stdio spricht (als Kindprozess gestartet) |
| `workdir` | string | `"."` | Arbeitsverzeichnis (relativ zu dem der Sitzung). Das einzige optionale Feld. |
| `input_mode` | string | **erforderlich** | Wie die Eingabe zugeführt wird: `"last"`, `"all"`, `"summary"` |
| `output_mode` | string | **erforderlich** | Wie die Ausgabe auf die Sitzung wirkt: `"none"`, `"append"`, `"replace"`, `"last"`, `"restart"` |
| `output_role` | string | **erforderlich** | Rolle der Ausgabenachrichten: `"assistant"`, `"user"` |

> `input_mode`, `output_mode` und `output_role` haben **keinen Standard** — das Laden scheitert, wenn eines fehlt. Nur `workdir` ist optional.

## Alte Agenten migrieren

Version 36 entfernt das Standardbeispiel `[[agents]]`. Eigene ACP-Befehle und synchrone Tool-Rückgaben haben kein automatisches Gegenstück:
bewahre Befehl und workdir, stelle ihre Aufrufer um und entferne dann die Einträge. Keine Tap-Berechtigung wird automatisch ergänzt. Zur
Delegation per Rolle siehe [Tap-Rollen](../use-cases/05-multi-agent-delegation.de.md).

## `[[prompts]]`

Wiederverwendbare Prompt-Vorlagen, erreichbar über `/prompt <name>`.

| Feld | Typ | Erforderlich | Beschreibung |
|-------|------|----------|-------------|
| `name` | string | ja | Prompt-Kennung |
| `description` | string | nein | Optionaler Text in der Liste von `/prompt` |
| `prompt` | string | ja | In die Sitzung eingefügter Prompt-Text |

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""
```

Die Vorlage liefert `review`, `explain`, `optimize`, `test` und `debug`, jeweils mit eigener Beschreibung und eigenem Prompt-Text in
[default.toml](../../config-templates/default.toml). Für `name` und `prompt` gibt es keinen allgemeinen Standard; `description` fehlt, wenn
weggelassen. Der Text wird wörtlich eingefügt, ohne Variablenersetzung.

```text
/prompt review
```

## `[skills]`

Automatische Aktivierung und Validierung von Skills.

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `auto_activation` | bool | `true` | Deklarative regelbasierte Aktivierung (prüft bei jeder Nutzernachricht) |
| `activation_advice` | bool | `true` | Passende Skills vorschlagen, wenn keiner aktiviert wurde und das Modell das Tool `skill` nutzen kann |
| `auto_validation` | bool | `false` | Ausführung der validate-Skripte am Ende von Assistant-Zügen aktivieren |
| `activation_timeout` | u64 | `3` | Reserviert. Regeln werden im Prozess ausgewertet (kein Timeout nötig) |
| `validation_timeout` | u64 | `60` | Sekunden je validate-Skript. `0` = unbegrenzt |
| `max_retries` | u32 | `3` | Maximale Validierungswiederholungen je Skill, bevor aufgegeben wird |

```toml
[skills]
auto_activation = true
activation_advice = true
auto_validation = false
activation_timeout = 3
validation_timeout = 60
max_retries = 3
```

> **Geltung von `auto_validation`:** Dieses Flag steuert nur die in `SKILL.md`-Dateien deklarierten `validate`-Skripte. Das separate Guardrail-System `[[validator]]` in `.agents/guardrails.toml` steuert es **nicht** — diese Validatoren am Zugende laufen unabhängig davon immer.

## `[timing]`

Persönliche Kalibrierung der Schätzung von menschlicher Zeit und Energie in `/report`. Die Standards sind erste Schätzwerte; Modell, Quellen und
Kalibrierung stehen unter [Menschliche Zeit und Energie](../usage/05-sessions.de.md#menschliche-zeit-und-energie). Lese-, Prüf- und Tippgeschwindigkeit sowie
die Flag-Schwellen sind feste Forschungswerte in [timing.rs](../../src/session/timing.rs), nicht Konfiguration.

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `think_overhead_min` | f64 | `1.5` | Denkzeit, die zur Lese- und Tippschätzung jedes Zuges kommt, in Minuten |
| `deliberation_factor` | f64 | `2.0` | Deckel der aktiven Zeit vor einer Eingabe als Vielfaches der Zugschätzung |
| `attention_window_min` | f64 | `30.0` | Minuten nach deiner letzten Eingabe, in denen ein Agentenlauf Wartezeit anrechnet |
| `review_weight` | f64 | `2.0` | Energie je Minute Codelesen, relativ zu Dialog, Spezifikation und Verhaltensprüfung (Gewicht 1) |
| `wait_weight` | f64 | `0.25` | Energie je Minute beaufsichtigten Wartens |
| `switch_cost_dhe` | f64 | `0.05` | Energiekosten eines Wechsels zwischen parallelen Sitzungen, DHE |

```toml
[timing]
think_overhead_min = 1.5
deliberation_factor = 2.0
attention_window_min = 30.0
review_weight = 2.0
wait_weight = 0.25
switch_cost_dhe = 0.05
```

Konfigurationen vor Schemaversion 20 erhalten diesen Abschnitt beim Upgrade; vorhandene Werte bleiben.

## `[compression]`

System zur automatischen Kontextkomprimierung.

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `knowledge_retention` | usize | `25` | Höchstzahl über Komprimierungen behaltener kritischer Wissenseinträge |
| `analysis_findings_max_tokens` | usize | `6000` | Hartes Token-Budget für behaltene Analyseergebnisse; `0` schaltet das Behalten ab |
| `threshold` | usize | `120000` | Ausgangsschwelle der automatischen Komprimierung in Token; `0` schaltet automatische Prüfungen ab, `/done` kann trotzdem erzwingen |
| `idle` | bool | `true` | Wenn du eine Nachricht sendest, nachdem der Prompt-Cache des Anbieters abgelaufen ist, zuerst komprimieren, sofern die Kostenrechnung sagt, dass es Geld spart |
| `plan` | bool | `true` | Bestätigt ein Plugin eine Aufgabe als fertig und ist noch eine weitere Planaufgabe offen, eine frühe Komprimierung unter den normalen Kosten- und Sicherheitsprüfungen erwägen |

Die Schwelle passt sich innerhalb eines langen Zuges an: jede Komprimierung hebt sie geometrisch, unter der nutzbaren
Obergrenze gedeckelt, und deine nächste Nachricht setzt sie zurück. Die Komprimierung kann also über `threshold` hinaus warten.

> **Die Tiefe wird berechnet, nicht konfiguriert.** Wird eine Komprimierung zulässig, leitet sich ihre Tiefe je Zyklus aus der gemessenen Wachstumsrate der Sitzung und der Kontextobergrenze ab — dem niedrigeren von `max_session_tokens_threshold` (siehe Leistung und Grenzen) und dem nutzbaren Fenster des Sitzungsmodells. Das Verhältnis liegt immer in [2.0, 16.0].

### `[compression.attention]`

Optionale Buchführung im PACT-Stil rund um die Komprimierung: sie hält fest, woher jeder Beleg stammt, und schützt den Zustand
der aktuellen Aufgabe.

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `enabled` | bool | `false` | Kausale Belegauswahl und Darstellung mit Herkunftsangaben aktivieren |
| `validator` | bool | `true` | Optionale Komprimierungen ablehnen, deren komprimierte Einheiten ungültige Zuordnung haben |
| `telemetry` | bool | `true` | Einen inhaltsfreien Entscheidungsdatensatz neben dem verlustfreien Archiv speichern |

### `[compression.attention.governance]`

| Feld | Typ | Standard | Beschreibung |
|---|---|---|---|
| `enabled` | bool | `true` | Laufzeit-eigene Aufgaben-Pins und aktive Front um die Komprimierung bewahren. |
| `verify_hash` | bool | `true` | Governance-Hashes vor dem Festschreiben der Komprimierung prüfen. |

```toml
[compression.attention]
enabled = false
validator = true
telemetry = true

[compression.attention.governance]
enabled = true
verify_hash = true
```

Halte skalare Schlüssel von `[compression]` vor den verschachtelten Köpfen `[compression.attention]` und `[compression.model]`; TOML ordnet spätere
Skalare der zuletzt genannten Tabelle zu.

### `[compression.model]`

Modell für Komprimierungsentscheidungen und Zusammenfassungen.

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `name` | string | `"octohub:auto"` | Name des Komprimierungsmodells |
| `reasoning_effort` | enum | `"none"` | Überschreibung des Denkaufwands; Komprimierung liefert Zusammenfassungen statt Entscheidungen, der Standard schaltet Reasoning also ab, wo unterstützt |
| `max_tokens` | u32 | `32000` | Maximale Token für Entscheidung und Zusammenfassung |
| `max_retries` | u32 | `1` | Wiederholungsversuche |
| `retry_timeout` | u64 | `30` | Basis des Backoffs (Sekunden) |
| `request_timeout_seconds` | u64 | `300` | Gesamtfrist je HTTP-/WebSocket-Versuch; `0` schaltet sie ab |
| `stream_timeout_seconds` | u64 | `0` | Grenze der Untätigkeit einer SSE-/WebSocket-Antwort; `0` schaltet sie ab; verlängert nie die Gesamtfrist |
| `request_transport` | enum | `"websocket"` | `"websocket"` oder `"http"` (nur octohub und chatgpt) |

```toml
[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
idle = true
plan = true

[compression.model]
name = "octohub:auto"
reasoning_effort = "none"
max_tokens = 32000
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

## Geparste Felder, die in aktiven Vorlageneinstellungen fehlen

Octomind liest auch die folgenden Felder, obwohl die Vorlage sie nicht setzt. `role_map`, `runtime_output_mode`,
`working_directory` und `config_path` füllt es selbst während des Laufs; du kannst sie nicht in TOML setzen.

| Pfad | Typ | Verhalten ohne Angabe | Bedeutung |
|---|---|---|---|
| Wurzel `system` | optionaler String | Fehlt | Alter serialisierter Prompt; Sitzungsprompts kommen weiter aus Rollen. Nur in Vorlagenkommentaren erwähnt; vor jede Tabelle setzen. |
| `roles.model` | Teilprofil oder Modell-String | Hauptprofil erben | Alle Felder von `[model]` werden akzeptiert; die Vorlagenrollen lassen es weg. |
| `mcp.servers.auto_bind` | optionales String-Array | Keine automatische Bindung | Aktivierung bei exaktem Rollen- bzw. Tag-Treffer. |
| Stdio `mcp.servers.env` | string map | `{}` | Umgebungsüberschreibungen des Kindes. |
| Stdio `mcp.servers.cwd` | optionaler String | Arbeitsverzeichnis erben | Verzeichnis des Kindprozesses. |
| `commands.workdir` | string | `"."` | Ausführungsverzeichnis relativ zu dem der Sitzung. |
| Alt `compression.decision` | Teilprofil | Nur genutzt, wenn `compression.model` fehlt | Die Normalisierung beim Laden bildet es auf `[compression.model]` ab; ein verschachtelter String `model` wird zu `name`. |
| Alte flache Modellfelder an Wurzel/Rolle | Dieselben Parametertypen wie `[model]` | Lücken des verschachtelten Profils füllen | `reasoning_effort`, `max_tokens`, `max_retries`, `retry_timeout`, `request_timeout_seconds`, `stream_timeout_seconds`, `request_transport`. |
| `registry.cache_ttl_hours` | u64 | `24` | Intervall zum Auffrischen von Manifesten, unten beschrieben. |
| `registry.tap`, `registry.ref` | string | erforderlich; die Vorlage setzt sie | Eingebauter Tap und die bereitzustellende Revision, unten beschrieben. |

Der Wurzel-String `model` und historische flache Modellparameter sind Eingaben der Migration bzw. Normalisierung, nicht das Ausgabeformat der
Version 12; nutze `[model]`. Die Kompatibilitätstypen `ProvidersConfig`/`OpenRouterConfig` in `src/config/providers.rs` sind keine Felder der
geladenen `Config`; sie erlauben keine Speicherung von Zugangsdaten in TOML.

`temperature`, `top_p` und `top_k` sind seit Konfigurationsversion 34 veraltet. Sie werden ignoriert und beim Laden als veraltet gemeldet;
`octomind config --upgrade` entfernt sie, und ein späteres Release wird sie streichen.

## `[registry]`

Steuert das Caching von Agenten-Manifesten aus Taps. Die Quellen selbst verwaltest du mit `octomind tap <user/repo> [path]` und
`octomind untap <user/repo>`.

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `cache_ttl_hours` | u64 | `24` | Wie lange ein geholtes Manifest gecacht wird, bevor neu geprüft wird. |
| `tap` | string | keiner; erforderlich, die Vorlage setzt `"muvon/tap"` | Der eingebaute Tap im Format `user/repo`. Er wird immer geladen, nach den mit `octomind tap` hinzugefügten, und lässt sich damit weder hinzufügen noch entfernen. |
| `ref` | string | keiner; erforderlich, von der Vorlage gesetzt | Branch, Tag oder Commit des eingebauten Taps. Selbst hinzugefügte Taps folgen ihrem Standard-Branch. Octomind hat für keinen der beiden Schlüssel einen eingebauten Ersatzwert; das Konfigurations-Upgrade schreibt sie. |

Geholte Manifeste werden unter `<data>/agents/<tag>.<source>.toml` gecacht, wobei `:` eines Varianten-Tags als `_` geschrieben wird und `<source>`
der Tap ist, beim eingebauten auch der `ref`. Innerhalb der TTL wird das gecachte Manifest sofort geliefert. Ist es älter
als die TTL, nutzt Octomind weiterhin die gecachte Kopie und holt im Hintergrund die neueste Version. Zum Verhalten der Registry siehe [Tap-System](../integration/04-tap-system.de.md).

```toml
[registry]
cache_ttl_hours = 24
tap = "muvon/tap"
ref = "<branch|tag|commit>"
```

## Guardrails (`.agents/guardrails.toml`)

Diese eigene Projektdatei parst `src/config/guardrails.rs`; keiner dieser Schlüssel gehört in die Hauptkonfiguration. Jede Tabelle ist ein optionales
Array, standardmäßig leer. Die vollständige Anleitung und Skriptbeispiele stehen unter [Guardrails](../usage/18-guardrails.de.md).

| Tabelle | Pflichtschlüssel (string) | Optionale Schlüssel (Typ; Standard) | Bedeutung |
|---|---|---|---|
| `[[pipe]]` | `name`, `command` | `match` (Regex-String; fehlt), `when` (`first`/`any`; `any`), `roles` (string array; `[]`) | Eingabe vor dem Modell umformen. |
| `[[guard]]` | `match`, `message` | `has` (string oder string array; `[]`), `when` (string array; `[]`) | Passende Tool-Aufrufe unter Bedingungen zu Fähigkeiten und Historie verweigern. |
| `[[hook]]` | `script` | `match` (Ziel-String; fehlt), `result` (Regex-String; fehlt), `on` (`success`/`error`/`any`; `any`) | Tool-Ergebnisse verarbeiten. |
| `[[validator]]` | `name`, `script` | `match` (Regex auf die Schlussnachricht; fehlt), `when` (string array; `[]`), `roles` (string array; `[]`) | Assistant-Züge prüfen. |

`when`-Bedingungen an Guards und Validatoren nutzen `+target` (benutzt) oder `-target` (nicht benutzt). Ein Rollenfilter hier passt exakt zum Tag
des laufenden Agenten oder nennt seinen Namensraum (`developer` deckt `developer:acme` ab). Das MCP-`auto_bind` der Hauptkonfiguration bleibt reiner
Exaktvergleich. Das Projekt-`[[hook]]` ist etwas anderes als der HTTP-Listener `[[hooks]]` der Hauptkonfiguration.

```toml
# .agents/guardrails.toml
[[guard]]
match = 'shell(command=^rm\s+-rf)'
message = "Recursive force deletion is blocked in this project."
```

## Vorlagenvariablen

Diese Variablen werden beim Erweitern der Prompts in den Rollenfeldern `system` und `welcome` ersetzt:

| Variable | Beschreibung |
|----------|-------------|
| `{{CWD}}` | Aktuelles Arbeitsverzeichnis |
| `{{ROLE}}` | Name der aktiven Rolle |
| `{{DATE}}` | Aktuelles Datum |
| `{{SHELL}}` | Shell des Nutzers |
| `{{OS}}` | Betriebssystem |
| `{{BINARIES}}` | Verfügbare Binärwerkzeuge |
| `{{GIT_STATUS}}` | Status des Git-Repositorys |
| `{{GIT_TREE}}` | Dateibaum des Projekts |
| `{{README}}` | Inhalt der README.md in der Projektwurzel |
| `{{CONTEXT}}` | Projektkontext-Paket (README, Git-Status, verfolgter Baum) |
| `{{SYSTEM}}` | Aktuelle Systeminformationen (Shell, OS, Arbeitsverzeichnis, Binärwerkzeuge) |

> **`{{HOME}}` wird hier nicht ersetzt.** Es wird nur von der Ausgabe des Befehls `octomind vars` aufgelöst, nicht in `system`/`welcome`-Prompts. `{{HOME}}` in einem Rollenprompt bleibt als Text stehen — nutze einen absoluten Pfad oder `{{CWD}}`.

```bash
octomind vars --preview
```

```toml
[[roles]]
name = "brief"
system = "Answer briefly. Working directory: {{CWD}}. Role: {{ROLE}}."
welcome = "Ready in {{CWD}}"

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind run brief
```

## Häufige Fragen

- **Warum hat eine Überschreibung Felder verloren?** Gleichnamige Array-Einträge ersetzen den ganzen früheren Eintrag. Kopiere Rolle, Server oder
  Befehl vollständig, bevor du änderst; skalare Tabellen wie `[model]` werden dagegen tief zusammengeführt.
- **Warum fehlt ein Tool?** Prüfe `server_refs` der Rolle, exakte `auto_bind`-Tags, `tools` des Servers und `allowed_tools` der Rolle und sieh dann
  `/mcp full` an. Ein Rollenverweis in der Vorlage installiert keinen externen Server.
- **Warum wird eine Komprimierungseinstellung ignoriert?** Wurzelschlüssel der Komprimierung müssen vor ihren verschachtelten Tabellenköpfen stehen.
  Nutze `[compression.model]`; `[compression.decision]` ist nur ein altes Lade-Alias, wenn die aktuelle Tabelle fehlt.
- **Warum lehnt die Prüfung eine kurze Konfiguration ab?** Vorhandene Konfigurationen sind streng, keine dünnen Überlagerungen eingebauter
  Standards. Beginne mit der vollständigen Vorlage und teile dann bei Bedarf.

## Quellübersicht

Standards und lange Prompt-Strings: [default.toml](../../config-templates/default.toml). Laden und Zusammenführen:
[loading.rs](../../src/config/loading.rs), [merge.rs](../../src/config/merge.rs). Schemata:
[config/mod.rs](../../src/config/mod.rs), [model.rs](../../src/config/model.rs), [roles.rs](../../src/config/roles.rs),
[mcp.rs](../../src/config/mcp.rs), [plugins.rs](../../src/config/plugins.rs),
[layer_trait.rs](../../src/session/layers/layer_trait.rs).

## Siehe auch

- [CLI-Referenz](01-cli-reference.de.md)
- [Sitzungsbefehle](02-session-commands.de.md)
- [Umgebungsvariablen](04-environment-variables.de.md)
- [Konfigurationsanleitung](../usage/03-configuration.de.md)
