# Architektur der Octomind-Laufzeit für KI-Agenten

Verfolge als Mitwirkender eine Anfrage von der CLI-Konfiguration über Sitzungen, MCP-Tools und Plugins in der Octomind-Laufzeit.
Diese Anleitung zeigt die Grenzen der Laufzeit, die du beim Ändern von Code bewahren musst.

## Einstiegspunkte und Sitzungsaufbau

`src/main.rs` parst den clap-Unterbefehl und lädt `Config`, bevor es an `src/commands/` weitergibt. Bloßes `octomind` nutzt
die Standardargumente von `run`.

| Modus | Befehlsbehandlung | Sitzungsaufbau |
|------|-----------------|---------------|
| Interaktive oder gepipte CLI | `src/commands/run.rs` | `src/session/chat/session/main_loop.rs` |
| WebSocket | `src/commands/server.rs` | `src/websocket/server.rs` |
| ACP über stdio | `src/commands/acp.rs` | `src/acp/agent.rs` |
| Externer Workflow | `src/commands/workflow.rs` | Kindprozesse `octomind run --format jsonl`, gesteuert von `src/workflow/proc.rs` |

Alle Transporte übergeben die Rolle und einen `SessionMode` an `init_session_services` in `src/session/context.rs` innerhalb von
`with_session_id`. Die Aufrufer sind `init_session_runtime` der CLI (interaktiv und gepipt), ACP `new_session` und
`load_session` (nicht `initialize`) sowie WebSocket-Bind und Neuladen von der Disk. Füge sitzungsbezogenen Zustand dort hinzu
und gib ihn in `cleanup_session` frei, nicht in einem einzelnen Transport. Gestartete Sitzungsarbeit muss auch in
`with_session_id` eintreten.

MCP-Elicitation ist die Ausnahme: jeder Transport setzt seinen Beantworter danach, wie der Nutzer antworten kann. Die
interaktive CLI setzt ihn beim Sitzungswechsel erneut. Zu Besitz, Routing und Aufräumen der Beantworter siehe
[MCP-Elicitation](03-mcp-server-development.de.md#elicitation).

Der `run`-Pfad der CLI besitzt den IPC-Listener für `octomind send` und konfigurierte Webhook-Listener. ACP und WebSocket
nutzen eigene Transporte und starten Inbox-Monitore für asynchrone Zeitplan- und Job-Ereignisse.

Starte eine Sitzung oder wähle einen Transport mit diesen Einstiegspunkten (jeden einzeln ausführen):

```bash
octomind login
octomind run --name architecture-notes
printf '%s\n' 'Explain the session initialization contract.' | octomind run --format jsonl
octomind acp
octomind server --host 127.0.0.1 --port 8080
```

`run` nimmt ein Positionsargument für Rolle/Tag, kein Nachrichtenargument. Gepipte Prompts kommen von stdin; `--format plain`
und `--format jsonl` wählen ausdrücklich die nicht-interaktive Ausgabe. ACP erwartet einen Client, der sein stdio-Protokoll
spricht; der WebSocket-Befehl wartet auf Clients statt einen Terminal-Prompt zu lesen. Zu Workflow-Definitionen siehe
[Workflows](../usage/09-workflows.de.md).

### Gehostetes ACP und Läufe ohne Antworten

Ein Tap-Lauf oder ein ACP-Eintrag in `[[commands]]` geht durch `run_acp_command` in `src/acp/driver.rs`. Sein `open_peer`
nutzt `AcpCommand::parse` und `Agent::start` in `src/acp/hosted.rs`, um den ACP-Befehl dieser Binary auf einem anderen Thread
über eine In-Memory-Pipe zu bedienen, wenn er dieselbe Umgebung sähe. Derselbe Treiber startet einen Kindprozess für eine
andere ausführbare Datei, Sandboxing, `--resume-recent`, ein anderes Arbeitsverzeichnis, eine schon gehostete Agent-ID oder
widersprüchliche Startoptionen für einen gleichnamigen verbundenen MCP-Server (`runs_with_other_launch`).

Gehostete Agenten teilen den Prozess, nicht die Sitzung: sie nutzen sitzungslokale Tool-Maps und Telemetrie der bedienten
Sitzung. Halte ACP-Schreibzugriffe auf prozessweite Flags aus dem Host heraus: `initialize` prüft `on_agent_thread()`, und
`is_hosted()` erkennt auch Sitzungs-Tasks außerhalb dieses Threads. Gehostete Diagnosen gehen nach `acp-debug.log`. Ein
Panic eines gehosteten Agenten im Release-Modus bricht den ganzen Prozess ab, und seine MCP-Verbindungen bleiben offen, bis
der Prozess endet.

`no_reply_section` in `src/session/prompt.rs` fügt `<delegated_run>` für von Octomind gesteuerte Agenten ein, auch für
gehostete und Tap-Agenten, oder `<autonomy>` für andere nicht-interaktive oder JSONL-Läufe, auch Workflow-Schritte.
Interaktive CLI-, WebSocket- und gewöhnliche IDE-ACP-Sitzungen bekommen keines von beiden. Das delegated-Flag kommt aus der
ACP-Client-Identität in `initialize` oder von `is_hosted()` (siehe `is_delegated` in `src/agent/inputs.rs`). Beide
Abschnitte teilen `NO_REPLY_RULES`. Ändere und teste diese Regeln modellübergreifend in der Laufzeit, nicht in Tap-Prompts,
Skills oder Workflow-Schritten; diese sollen nur Aktionen nennen, die ausdrückliche Freigabe brauchen, und einen
domänenspezifischen Standard, wenn keine Freigabe angefragt werden kann.

## Konfiguration und Rollen

`Config::load` in `src/config/loading.rs` wählt den Konfigurationspfad, aktualisiert die Datei bei Bedarf und führt dann alle
TOML-Dateien ihres Verzeichnisses zusammen. `config.toml` lädt zuerst, gewöhnliche Geschwisterdateien alphabetisch danach,
`mcp-*.toml` zuletzt. Tabellen werden tief zusammengeführt; Arrays von Tabellen werden aneinandergehängt und behalten je
`name` den letzten ganzen Eintrag; bei skalaren Arrays ersetzt das spätere das frühere. Danach folgen Deserialisierung, Aufbau der Rollen-Map und
Validierung. `OCTOMIND_CONFIG_PATH` wählt eine Datei und ihr Geschwisterverzeichnis, lädt also nicht nur die eine Datei.

`Config::get_merged_config_for_role` in `src/config/merge.rs` wählt Server, die die Rolle referenziert oder die über exakt
passendes `auto_bind` zutreffen. Eine nicht leere Rollenliste `allowed_tools` filtert explizite `server_refs`. Für über
`auto_bind` hinzugefügte Server kann die Auflösung `"<server>:*"` an diese Liste anhängen, das umgeht aber weder den eigenen
`tools`-Filter des Servers noch die globale Allowlist `[mcp].allowed_tools`. Halte den globalen Filter über Zusammenführungen
getrennt. Lass einen Server weg, wenn die Filter ihm keine Tools gewähren; eine leere `tools`-Liste eines Servers bedeutet
*alle*, nicht *keine*.

Interaktive CLI-Rollen bekommen normalerweise ein Overlay für `schedule` und `monitor`; gepipte, ACP- und WebSocket-Pfade
behalten die normale Rollen-Zusammenführung. Hat eine verfasste Rolle eine unveränderliche Tool-zu-Server-Zuordnung, können
weder Auto-Binding noch erneutes Zusammenführen noch Overlays diese Rechte erweitern.

Füge zum Beispiel diese Rolle einer Geschwisterdatei `roles.toml` in deinem Konfigurationsverzeichnis hinzu. Beim Ersetzen
eines gleichnamigen Eintrags ist die volle Rollendefinition nötig; Namen müssen exakt passen.

```toml
[[roles]]
name = "architecture_reader"
system = "Explain the supplied architecture text. State what the text does not establish."
welcome = "Paste the source or question to inspect."

[roles.model]
max_tokens = 8192

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind config --validate
octomind run architecture_reader
```

### Modellzwecke

Octomind stellt Modellanfragen für zwei Zwecke, dargestellt durch `ModelPurpose` in `src/providers.rs`. Das Enum hat noch eine
Variante `Supervisor`, die zum Vertrag mit dem Octomind-Hub gehört; kein Code in octomind sendet sie mehr.

| Zweck | Wo konfiguriert | Typische Aufrufer |
|---------|---------------------|-----------------|
| Main | `[model]`, mit Überschreibungen durch Rollenprofil und Laufzeitname | normale Sitzungs- und Workflow-Schritt-Anfragen |
| Compression | `[compression.model]` | Komprimierung des Gesprächs |

Das vollständige Profil `[model]` ist die Vererbungsbasis. Rollen- und `[compression.model]`-Tabellen überschreiben nur
Teile. Ausgeliefert ist für beide Zwecke `octohub:auto`, authentifiziert über `octomind login` wie oben. `src/config/model.rs`
füllt fehlende Überschreibungsfelder aus dem Hauptprofil; der explizite Standard für die Komprimierung kommt aus
`config-templates/default.toml`. Ein Plugin wie Besydr nutzt eigene Modelleinstellungen.

## MCP-Aktivierung und Tool-Routing

Die Laufzeit bedient diese eingebauten Server:

| Server | Tool-Umfang |
|--------|--------------|
| `core` | Code-Modus (`code` und Katalogsuche); `recall`, wenn attention oder attention governance aktiviert ist; `context` in einer delegierten Sitzung |
| `orchestration` | `tap`, `schedule`, `monitor` |
| `runtime` | Verwaltung von `mcp`, `skill`, `capability` |
| `local` | Ausführbare Projekt-Tools unter `<workdir>/.agents/tools/` |

`initialize_servers_for_role_with_callback` startet konfigurierte stdio- und HTTP-Server und meldet den Fortschritt.
`tool_map::initialize_tool_map` ordnet dann jeden sichtbaren Tool-Namen seiner Serverkonfiguration zu. Ein Aufruf läuft durch
`execute_tool_call` und `try_execute_tool_call`; eingebaute Aufrufe erreichen `route_builtin_tool`, externe werden über
`mcp::server::execute_tool_call` weitergeleitet.

Es gibt zwei Inventare. `get_available_functions` liefert jedes aufrufbare Tool und dient Routing und Anzeige.
`get_model_functions` liefert, was an das Modell geht. Mit `[mcp] code_mode` an (Standard) sind das die eingebauten Tools und,
wenn die Sitzung externe Tools hat, `code`. Die Namen externer Tools bilden einen Katalog in der Beschreibung von `code`.
Ist dieser Katalog länger als `mcp_response_tokens_threshold` Tokens (standardmäßig 20000, `0` hebt die Grenze auf), sendet
`src/mcp/code/mod.rs` stattdessen eine Liste der Server und ergänzt das Tool `search_tools`; Skripte können einen Server auch
mit `help("server")` nachschlagen. Die Tool-Aufrufe eines Skripts gehen zurück durch `execute_tool_call`, Guardrails und die
Prüfung `tool.before` gelten also für jeden.

Dynamische MCP-Server aktualisieren die Tool-Map zur Laufzeit. Ihre Register sind bei aktivem Sitzungskontext nach Sitzung
geschlüsselt, und Ausführungsprüfungen lehnen ein dynamisches Tool ab, das einer anderen Sitzung gehört. Projektlokale
ausführbare Tools unter `<workdir>/.agents/tools/` nutzen den synthetischen Server `local` und werden gegen das aktuelle
Arbeitsverzeichnis neu geprüft.

## Sitzungskontext und asynchrone Eingabe

`src/session/context.rs` schlüsselt Inbox, Tap-Lauf-Zustand, Skills, Zeitpläne, private Tap-Rollen, dynamische MCP-Server und
andere Laufzeitdienste nach Sitzungs-ID. So teilen gleichzeitige ACP- und WebSocket-Sitzungen ihre logischen Warteschlangen
nicht, selbst wo darunterliegende MCP-Verbindungen geteilt werden. `target_tool_map` in `src/mcp/tool_map.rs` kann bei
passenden Konfigurationen die Prozess-Map teilen; gehostete Sitzungen und Sitzungen mit abweichender Tool-Konfiguration
nutzen eigene Maps.

Asynchrone externe Eingabe kommt in `src/session/inbox.rs` als `InboxMessage` mit typisierter Quelle an: Zeitplan, Monitor,
Hintergrund-Agent/-Job, Tap-Lauf, Skill, Inject, Webhook, Guardrail-Hook oder Validator. Plugin-Notizen haben eigene Wege;
sie sind nicht alle Inbox-Nachrichten. Die Schleifen von CLI-Daemon, ACP und WebSocket leeren die Warteschlange und führen für
jeden eingefügten Zug dieselbe KI-Antwort-Pipeline aus.

Lass bei einem CLI-Daemon den ersten Befehl laufen und sende aus einem anderen Terminal:

```bash
printf '%s\n' 'Wait for the next request.' | octomind run --name architecture-demo --daemon --format jsonl
```

```bash
octomind send --name architecture-demo 'Explain which session services are initialized.'
```

Unix-IPC-Sockets liegen unter `$XDG_RUNTIME_DIR/octomind` oder im temporären Systemverzeichnis mit UID-Suffix; Windows nutzt
Named Pipes. Sie sind hostlokal, selbst wenn dauerhafte Daten geteilt werden (`src/directories.rs`, `src/commands/send.rs`).

### Nutzerzüge und asynchrone Tool-Aufrufe

Ein Zug verarbeitet zuerst Slash-Befehle und führt dann die Skill-Aktivierung für die Nutzereingabe aus, bevor der Prompt
Guardrails, Pipe, Workflows und Layer erreicht. Behalte `run_activation` in beiden CLI-Schleifen, in ACP `prompt`, in
WebSocket `handle_user_message` und bei Inbox-Nutzerzügen in `add_inbox_batch` bei. Inline-Tap-Fähigkeiten aktivieren ebenfalls Skills.
Für Modellanfragen beginne bei `src/session/chat/session/api_executor.rs`, für Antwortverarbeitung, Tool-Schleife und
`run_validators` bei `src/session/chat/response.rs`.

Geeignete Tool-Aufrufe, die `mcp.async_yield_seconds` überdauern, können als Hintergrundjobs weiterlaufen (`0`, der Standard, schaltet das ab).
`src/session/chat/response/async_calls.rs` besitzt die Logik für Yield, Übergabe, Laufbeleg und `wait`. Ergebnisse liegen in
`src/session/background_jobs.rs` und kehren über `add_late_tool_results` in `src/session/chat/response/tool_execution.rs`
ins Transkript zurück. `project_async_results` in `src/providers.rs` formt sie für Anbieter mit und ohne native
Async-Unterstützung.

### Ausgabeflächen

Ausgabe-Sinks in `src/session/output.rs` nutzen `ServerMessage` aus dem Kern-`src/protocol.rs`, unabhängig vom Feature
`server`:

- `SilentSink` verwirft strukturierte Ereignisse, weil das CLI-Rendering separat geschieht.
- `JsonlSink` serialisiert eine Server-Nachricht je stdout-Zeile.
- `WebSocketSink` leitet Server-Nachrichten durch einen Kanal.

ACP übersetzt dieselben internen Ereignisse in ACP-`session/update`-Benachrichtigungen und Erweiterungs-Metadaten, statt
WebSocket-JSON auf stdout zu serialisieren.

## Persistenz und Komprimierung

Jede Sitzung nutzt ein append-only, zstd-komprimiertes JSONL-Log, aufgelöst von `src/session/logger.rs`.
`src/session/persistence.rs` spielt Zusammenfassungen, Nachrichten, Befehlseinträge, Komprimierungs-/Wiederherstellungspunkte
und behaltenes Wissen erneut ab. Die Module für Plan und Zeitplan stellen ihre Snapshots separat aus demselben Log wieder her.

Der Komprimierungs-Orchestrator ist `check_and_compress_conversation` in `src/session/chat/conversation_compression/`.
Automatische Läufe warten normalerweise, bis der Kontext eine Token-Marke überschreitet, die Octomind anpasst (die
Auslöselinie). Eine abgeschlossene Planaufgabe oder ein abgelaufener Prompt-Cache beim Senden einer neuen Nachricht kann einen
Lauf früher starten. Eine Abkühlzeit kann einen Lauf verzögern, aber nicht über das Kontextlimit hinaus. `/done` nutzt dieselbe Engine mit
`CompressionTrigger::Done`. Eine erfolgreiche Komprimierung schreibt einen `COMPRESSION_POINT`, speichert den neuen Zustand,
behält eine begrenzte Menge an kritischem Wissen und führt normalerweise ein verlustfreies Archiv dessen, was die
Zusammenfassung auslässt. PACT ist der Komprimierungsmodus, den `compression.attention.enabled` oder
`compression.attention.governance.enabled` einschaltet (der zweite ist standardmäßig an). In `conversation_compression/apply.rs` bricht eine optionale PACT-Komprimierung ab, wenn die Archivprüfung
scheitert; eine erzwungene kann nach einem Speicherfehler weiterlaufen, ohne exakten Recall für diesen Zyklus.

Schließe in der interaktiven Sitzung `architecture-notes` oben die Aufgabe ab, komprimiere das Gespräch und beende dann:

```text
/done
/exit
```

```bash
octomind run --resume architecture-notes
```

`/done` wird sowohl in CLI und ACP beim Prompt abgefangen als auch von einer gemeinsamen
Befehlsbehandlung für ACP-Erweiterungs- und WebSocket-Befehlsnachrichten verarbeitet. Zum Verhalten für Nutzer siehe [Komprimierung](../usage/08-compression.de.md).

### Plugins und Beobachtbarkeit

Überwachen und Lernen gehören nicht zu octomind. Ein Plugin ist ein eigenes Programm, dem octomind Ereignisse sendet
(Sitzungsstart, jeder Prompt, vor und nach Tool-Aufrufen, das Ende eines Zuges) und dessen Antworten es anwendet; der Host ist
`src/plugins/` und der Konfigurationseintrag `src/config/plugins.rs`. Eine neue Konfiguration führt ein Plugin auf, Besydr.
Die Teile, die octomind vom alten eingebauten Supervisor behalten hat, sind `src/session/accounting/`,
`src/session/self_report.rs`, `src/session/recite.rs`, `src/session/notice.rs`, `src/session/repeat_guard.rs`,
`src/mcp/tool_shape.rs`, `src/acp/handback.rs` und `src/plugins/workdir.rs`. Zur Nutzerseite siehe
[Besydr-Plugin](../usage/14-supervisor.de.md) und [Lernen](../usage/13-learning.de.md).

Octomind behält den harten Stopp `max_identical_rounds`, Guardrails, Komprimierung und Planzustand (angezeigt mit `/plan`).
Schließe nicht vom Inhalt eines Beobachtungsziels auf ein anderes:

- **Buchhaltung:** `src/session/accounting/` erfasst Ausgaben, die Plugins und Hintergrund-Komprimierungen im Namen einer Sitzung
  machen, angezeigt in `/info` und im Abschnitt `supervisor_accounting` des Kosteneintrags.
- **Persistenz:** `SessionInfo` in `src/session/mod.rs` ist der dauerhafte Sitzungseintrag. Füge dort nur eine Metrik hinzu,
  wenn sie einen Neustart überstehen muss; nutze `#[serde(default)]` und decke das Fortsetzen ab. Flüchtiger Zustand kann
  nach Sitzung geschlüsselt bleiben.
- **Telemetrie:** `Event` in `src/telemetry.rs` definiert das anonyme Übertragungsschema. Nutze `record_count` mit einer
  festen `Count`-Variante, nicht einen String aus der Nutzerkonfiguration. Eine Zeile `SessionScope::Served` übernimmt in
  `record_session` die Zähler ihrer task-lokalen Sitzung; die Zeile `Process` übernimmt den Rest. Bei einem neuen
  Übertragungsfeld prüfe den Erzeuger und die Feld-Allowlist des Empfängers in
  `../octomind-api/app/src/Telemetry/EventModel.php`. Prüfe CLI-Ende und Sitzungswechsel, ACP-Trennung, WebSocket-Schließen,
  Beenden und Server-Shutdown sowie Workflow-Telemetrie (`record_workflow`). Der Panic-Hook schreibt eine Fehlerzeile mit
  `error_kind = "panic"` und einer reinen Quell-`location` in `telemetry-crashes.jsonl`, die der nächste Lauf sendet; halte
  dort nie einen Nutzerpfad fest.

```text
/info
```

## Fehlerbehebung und Fehlergrenzen

- Befehls- und Setup-Schichten nutzen `anyhow::Result` mit Kontext-Fehlern.
- MCP-Parameter- und Tool-Fehler liefern `Ok(McpToolResult::error(...))`, damit das Modell einen behebbaren Tool-Fehler bekommt.
- Zentrales Routing bzw. Abbruch kann ein hartes `Err` liefern, das die Antwort-Pipeline an der Transportgrenze anzeigt.
- ACP reserviert stdout und stderr für Protokollverkehr; Tracing und strukturierte Protokollfehler gehen in Dateien im
  Octomind-Logverzeichnis.

Fehlt ein Tool, prüfe die `server_refs` der Rolle, das exakte `auto_bind`-Tag und `allowed_tools`, dann die Zuordnung in
`src/mcp/tool_map.rs`. In einer Sitzung beginne mit:

```text
/mcp
/loglevel debug
```

Wenn du Sitzungszustand hinzufügst, finde vor dem Ändern jeden Initialisierer und Aufräumpfad:

```bash
rg -n 'init_session_services|cleanup_session' src/session src/acp src/websocket
```

## Aufbau des Quellcodes

```text
src/
  main.rs                         CLI parsing and subcommand dispatch
  commands/                       run, login, server, acp, tap, send, workflow
  config/                         TOML loading, merge, validation, migrations, roles
  agent/                          tap registry, manifests, capabilities, dependencies
  acp/                            ACP stdio agent and extension commands
  protocol.rs                     shared JSONL, WebSocket and ACP event frames
  websocket/                      WebSocket transport and server
  engine/                         outside coding programs that can run a WebSocket session
  workflow/                       external workflow schema, validation, execution
  mcp/
    mod.rs                        initialization and builtin/external tool routing
    tool_map.rs                   process and per-session tool-to-server maps
    process.rs                    external process state and notification bridges
    server.rs                     stdio and HTTP MCP clients
    core/                         recall and local project tools
    code/                         code mode and catalog search
    orchestration/                tap, schedule, monitor
    runtime/                      mcp, skill, capability management
    oauth/                        OAuth discovery, PKCE, callback, token storage
  session/
    context.rs                    session-keyed service registries
    persistence.rs                session replay and listing
    logger.rs                     compressed JSONL event log
    inbox.rs                      injected-message queue and source labels
    inject_listener.rs            octomind send IPC endpoint
    webhook_listener.rs           HTTP POST → script → inbox
    output.rs                     silent, JSONL, and WebSocket sinks
    chat/
      response.rs                 response and tool-call processing
      conversation_compression/   compression gate, summary, archive, knowledge
      session/                     setup, loops, commands, API preparation/execution
  plugins/                        plugin host: protocol, transports, install, per-session state
  sandbox/                        Linux Landlock and macOS Seatbelt policies
  logging/                        CLI/ACP/WebSocket tracing and ACP error sink
  providers.rs                    octolib adapter and model-purpose tagging
  directories.rs                 data, config, session, log, and runtime paths
```

Tests liegen meist in Geschwisterdateien `*_tests.rs` und werden mit einer expliziten Moduldeklaration `#[path = "..."]`
angehängt.

## Wichtige Abhängigkeiten

- `octolib`: Anbieter-Implementierungen, Modell-Metadaten und lokale Embeddings
- `rmcp`: MCP-Clients und Protokolltypen
- `agent-client-protocol`: ACP-Typen und stdio-Verbindungsschleife
- `tokio`: asynchrone Laufzeit, Tasks, Prozesse, Netzwerk und Kanäle
- `clap`: CLI-Parsing
- `serde`, `serde_json` und `toml`: Serialisierung von Konfiguration und Protokoll
- `hyper`: Webhook-HTTP-Server
- `tokio-tungstenite`: WebSocket-Transport
- `crossterm`: interaktives Eingabefeld im Terminal (rohe Tasten, Bracketed Paste, Neuzeichnen der Live-Zeilen)

## Siehe auch

- [Aus dem Quellcode bauen](01-building-from-source.de.md)
- [MCP-Server-Entwicklung](03-mcp-server-development.de.md)
- [Eine Engine hinzufügen](06-adding-an-engine.de.md)
- [Konfigurationsreferenz](../reference/03-config-reference.de.md)
- [ACP-Integration](../integration/02-acp-protocol.de.md)
- [WebSocket-Server](../integration/01-websocket-server.de.md)
