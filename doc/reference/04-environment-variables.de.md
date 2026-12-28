# Referenz der Umgebungsvariablen

Nutze diese Referenz, wenn du Zugangsdaten konfigurierst, Zustand verlegst oder Start- und Skriptverhalten mit Umgebungsvariablen diagnostizierst.
Sie listet die Variablen, die Octomind selbst liest (in `src/`), die seiner Modellbibliothek und die, die nur Builds und Tests
nutzen.

## Loslegen

```bash
octomind login
octomind run
```

Für einen selbst verwalteten Anbieterschlüssel lege seinen echten Wert in der Umgebung oder in `.env` ab und wähle ein passendes Modell.
`octomind config` zeigt Vorhandensein und Quelle der Zugangsdaten, ohne den Schlüssel anzuzeigen.

## Unterstützung für .env-Dateien

Octomind lädt beim Start automatisch `.env`-Dateien, als Alternative zum Exportieren in der Shell. Das hilft bei API-Schlüsseln:

```bash
# .env
OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
```

Zwei `.env`-Orte werden in Rangfolge geladen (spätere haben Vorrang):

1. **Nutzerweit** — `<config_dir>/.env` im gemeinsamen Konfigurationsverzeichnis (unter `OCTOMIND_DATA_DIR` oder dem Standard-Datenordner, unabhängig von `OCTOMIND_CONFIG_PATH`). Für alle Projekte.
2. **Projektlokal** — `./.env` im aktuellen Arbeitsverzeichnis. Überschreibt die nutzerweite Datei.

Die Systemumgebung ist die Basis; beide `.env`-Dateien überschreiben sie.

Wichtige Verhaltensweisen:

- **`.env` überschreibt die Systemumgebung.** Ist eine Variable in beiden gesetzt, hat der Wert aus `.env` Vorrang.
- **Projektlokales `.env` überschreibt das nutzerweite.** Ein Schlüssel im Arbeitsverzeichnis hat Vorrang vor demselben im gemeinsamen Konfigurationsverzeichnis.
- **Leere Werte gelten als „nicht gesetzt“.** Eine leere (oder nur aus Leerraum bestehende) Variable wird bei der Erkennung der API-Schlüsselquelle als `NotFound` gemeldet — überschreibt aber trotzdem einen früheren Wert. Einzelne Anbieter müssen Leerstrings nicht als fehlend behandeln.
- **Quellenverfolgung.** Die Statuszeilen der Zugangsdaten in `octomind config` zeigen, ob jede Variable aus der Systemumgebung (`System`) oder aus einer `.env`-Datei (`DotEnv`) stammt. Octomind vergleicht die Werte vor und nach dem Laden von `.env`, ein identischer `.env`-Wert wird also weiter mit der ursprünglichen Umgebungsquelle gemeldet.

`YOUR_PROVIDER_KEY` ist der Schlüssel, den du vom Anbieter erhältst. `.env` wird vor dem Laden von CLI und Konfiguration geparst; Parsefehler geben
eine Warnung aus und stoppen die restlichen dotenv-Schritte. Setze `OCTOMIND_DATA_DIR` in der Startumgebung, wenn es den Ort des nutzerweiten
`.env` bestimmen soll.

## API-Schlüssel

Alle API-Schlüssel werden aus Sicherheitsgründen aus Umgebungsvariablen gelesen. **Schreibe API-Schlüssel nie in Konfigurationsdateien** — der
Befehl `octomind config --api-key provider:key` wird zur Laufzeit absichtlich abgelehnt („API keys can no longer be set in config file for security
reasons“) und sagt dir, stattdessen die passende Umgebungsvariable zu exportieren.

Anbietervariablen liest octolib, die Modellbibliothek von Octomind (Version 0.62.3, über [providers.rs](../../src/providers.rs)).
Die Namen unten gelten ausdrücklich je Anbieter, es gibt keine allgemeine Präfixregel in Großbuchstaben. Schlüssel werden bei der
Prüfung der Zugangsdaten und bei Anfragen gelesen. URL-Überschreibungen werden beim Bauen der Anfragen gelesen, außer bei
CLI-Backends, deren Einstellungen beim Bauen des Backends erfasst werden.

### Anbieter-Zugangsdaten

Erforderlich, sofern die Zeile nichts anderes sagt; fehlende Zugangsdaten werden nicht von einem anderen Anbieter geerbt.

| Variable | Modellpräfix | Lesezeitpunkt / Wirkung |
|---|---|---|
| `OPENROUTER_API_KEY` | `openrouter` | Schlüssel für OpenRouter. |
| `OPENAI_API_KEY` | `openai` | Schlüssel für OpenAI; siehe OAuth-Einschränkung unten. |
| `ANTHROPIC_API_KEY` | `anthropic` | Schlüssel für Anthropic; siehe OAuth-Einschränkung unten. |
| `DEEPSEEK_API_KEY` | `deepseek` | Schlüssel für DeepSeek. |
| `GOOGLE_STUDIO_API_KEY` | `google-studio` | Schlüssel für Google AI Studio. |
| `GOOGLE_VERTEX_CREDENTIAL_FILE` | `google-vertex` | Nicht leerer Pfad zur Service-Account-JSON, hat Vorrang vor der Standardvariable von Google. |
| `GOOGLE_APPLICATION_CREDENTIALS` | `google-vertex` | Ersatzpfad zur Service-Account-JSON. Wird auch bei der Konfigurationsansicht angezeigt. |
| `AWS_BEARER_TOKEN_BEDROCK` | `amazon` | Nicht leeres Bedrock-Bearer-Token; dieser Adapter nutzt keine SigV4-Zugangsschlüssel. |
| `AWS_ACCESS_KEY_ID` | Nur Ansicht | Von den Statuszeilen von `octomind config` gelesen; authentifiziert den Bedrock-Adapter nicht. |
| `CLOUDFLARE_API_KEY` | `cloudflare` | Token für Workers AI. |
| `CLOUDFLARE_ACCOUNT_ID` | `cloudflare` | Erforderliche Konto-ID beim Bilden einer Anfrage. |
| `CEREBRAS_API_KEY` | `cerebras` | Schlüssel für Cerebras. |
| `GROQ_API_KEY` | `groq` | Schlüssel für Groq. |
| `TOGETHER_API_KEY` | `together` | Schlüssel für Together. |
| `FIREWORKS_API_KEY` | `fireworks` | Schlüssel für Fireworks. |
| `NVIDIA_API_KEY` | `nvidia` | Schlüssel für NVIDIA. |
| `MINIMAX_API_KEY` | `minimax` | Schlüssel für MiniMax. |
| `MOONSHOT_API_KEY` | `moonshot`, `kimi` | Gemeinsamer Schlüssel für das kanonische Präfix und das Alias. |
| `XAI_API_KEY` | `xai` | Schlüssel für xAI. |
| `ZAI_API_KEY` | `zai` | Schlüssel für Z.AI. |
| `BYTEPLUS_API_KEY` | `byteplus` | Schlüssel für BytePlus. |
| `ALIBABA_API_KEY` | `alibaba` | Schlüssel für Alibaba. |
| `FEATHERLESS_API_KEY` | `featherless` | Schlüssel für Featherless. |
| `HETZNER_API_KEY` | `hetzner` | Schlüssel für Hetzner. |
| `OPENCODE_API_KEY` | `opencode-zen`, `opencode-go` | Gemeinsamer Schlüssel für beide OpenCode-Adapter. |
| `INCEPTION_API_KEY` | `inception` | Schlüssel für Inception Labs. |
| `META_API_KEY` | `meta` | Schlüssel für die Meta Model API; ohne ihn wird `MODEL_API_KEY` genutzt. |
| `TINKER_API_KEY` | `tinker` | Schlüssel für Tinker. |
| `WEBWRIGHT_API_KEY` | `webwright` | Schlüssel für WebWright. |
| `ISOQUANT_API_KEY` | `isoquant` | Schlüssel für Isoquant. |
| `REFLECTION_API_KEY` | `reflection` | Schlüssel für Reflection. |
| `XIAOMI_API_KEY` | `xiaomi` | Schlüssel für Xiaomi MiMo. |
| `OCTOHUB_API_KEY` | `octohub` | Gateway-Schlüssel; `octomind login` schreibt ihn ins gemeinsame `.env` und in den laufenden Prozess. Die Kontoabfrage liest ihn auch zur Alt-Migration. |
| `OLLAMA_API_KEY` | `ollama` | Optional; ohne Angabe leerer Schlüssel. |
| `LOCAL_API_KEY` | `local` | Optional; ohne Angabe leerer Schlüssel. |

```bash
export OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
echo "Explain this project" | octomind run --model openrouter:anthropic/claude-sonnet-4 --format plain
```

### OAuth-Variablen

| Variable | Lesezeitpunkt / Wirkung |
|---|---|
| `OPENAI_OAUTH_ACCESS_TOKEN` | Der OpenAI-OAuth-Anfragepfad von octolib hat Vorrang vor der Authentifizierung per API-Schlüssel. |
| `OPENAI_OAUTH_ACCOUNT_ID` | Von diesem Anfragepfad zusammen mit dem OpenAI-OAuth-Token verlangt. |
| `ANTHROPIC_OAUTH_ACCESS_TOKEN` | Der Anthropic-OAuth-Anfragepfad von octolib hat Vorrang vor der Authentifizierung per API-Schlüssel. |

Bevor eine CLI-Sitzung startet, prüft Octomind auf einen API-Schlüssel, und diese Prüfung scheitert, wenn eine der beiden
Variablen für OAuth-Zugriffstoken gesetzt ist. Ein reines OAuth-Setup kann `octomind run` also nicht starten, obwohl der Anbieter
OAuth unterstützt. Um einen API-Schlüssel zu nutzen, entferne das störende Token aus `.env` und aus der Startumgebung:

```bash
unset OPENAI_OAUTH_ACCESS_TOKEN ANTHROPIC_OAUTH_ACCESS_TOKEN
octomind config
```

### Anbieter-Routing und Endpunkt-Überschreibungen

Jede URL-Variable ersetzt die Standard-Anfrage-URL des Adapters, sofern die Zeile nicht „Basis-URL“ sagt. Ungesetzt gilt der eingebaute Endpunkt.
Ein allgemeines `GOOGLE_API_URL` oder ein universelles `<PREFIX>_API_URL` als Fallback gibt es nicht.

| Variable | Lesezeitpunkt / Wirkung |
|---|---|
| `GOOGLE_VERTEX_PROJECT_ID` | Nicht leerer Wert überschreibt `project_id` aus der Service-Account-JSON für die Standard-Vertex-URL. |
| `GOOGLE_VERTEX_LOCATION` | Region der Standard-Vertex-URL; ungesetzt oder leer gilt `us-central1`. |
| `AWS_BEDROCK_REGION` | Region der Standard-Bedrock-URL; ungesetzt gilt `us-east-1`. |
| `OPENROUTER_API_URL` | Anfrage-Endpunkt von OpenRouter. |
| `OPENAI_API_URL` | Anfrage-Endpunkt von OpenAI. |
| `ANTHROPIC_API_URL` | Anfrage-Endpunkt von Anthropic. |
| `GOOGLE_VERTEX_API_URL` | Voller Vertex-Endpunkt; umgeht den Aufbau aus Projekt und Ort. |
| `GOOGLE_STUDIO_API_URL` | Endpunkt von Google AI Studio. |
| `AWS_BEDROCK_API_URL` | Bedrock-Endpunkt, überschreibt den regionalen URL-Aufbau. |
| `CLOUDFLARE_API_URL` | Vollständige Überschreibung des Workers-AI-Endpunkts; die Standard-URL entsteht aus `CLOUDFLARE_ACCOUNT_ID`. |
| `CEREBRAS_API_URL` | Endpunkt von Cerebras. |
| `GROQ_API_URL` | Endpunkt von Groq. |
| `FIREWORKS_API_URL` | Endpunkt von Fireworks. |
| `NVIDIA_API_URL` | Endpunkt von NVIDIA. |
| `MINIMAX_API_URL` | Endpunkt von MiniMax. |
| `ZAI_API_URL` | Endpunkt von Z.AI. |
| `BYTEPLUS_API_URL` | Endpunkt von BytePlus. |
| `ALIBABA_API_URL` | Endpunkt von Alibaba. |
| `FEATHERLESS_API_URL` | Endpunkt von Featherless. |
| `HETZNER_API_URL` | Endpunkt von Hetzner. |
| `OPENCODE_ZEN_API_URL` | Endpunkt von OpenCode Zen. |
| `OPENCODE_GO_API_URL` | Endpunkt von OpenCode Go. |
| `XAI_API_URL` | Endpunkt von xAI Responses. |
| `OCTOHUB_API_URL` | Basis-URL von OctoHub. |
| `OLLAMA_API_URL` | OpenAI-kompatibler Chat-Endpunkt von Ollama. |
| `LOCAL_API_URL` | Selbst gehosteter OpenAI-kompatibler Chat-Endpunkt. |
| `INCEPTION_API_URL` | Anfrage-Endpunkt von Inception Labs. |
| `META_API_URL` | Anfrage-Endpunkt der Meta Model API. |
| `TINKER_API_URL` | Anfrage-Endpunkt von Tinker. |
| `WEBWRIGHT_API_URL` | Anfrage-Endpunkt von WebWright. |
| `DEEPSEEK_API_URL` | Endpunkt von DeepSeek. |
| `MOONSHOT_API_URL` | Endpunkt von Moonshot. |
| `TOGETHER_API_URL` | Endpunkt von Together. |
| `ISOQUANT_API_URL` | Endpunkt von Isoquant. |
| `REFLECTION_API_URL` | Endpunkt von Reflection. |
| `XIAOMI_API_URL` | Endpunkt von Xiaomi MiMo. |
| `ALIBABA_WORKSPACE_ID` | Alibaba-Workspace; ohne `ALIBABA_API_URL` und sofern nicht `ALIBABA_API_MODE=openai` gesetzt ist, wählt er den Anthropic-Messages-Endpunkt des Workspace. |
| `<PREFIX>_API_MODE` | `anthropic` oder `openai`, das zu verwendende Protokoll; andere Werte werden abgelehnt. Gelesen für `alibaba`, `deepseek`, `isoquant`, `local`, `minimax`, `moonshot`, `tinker`, `xiaomi` und `zai`. |
| `LOCAL_ANTHROPIC_MODELS` | Kommagetrennte `local:`-Modell-IDs, die immer das Anthropic-Messages-Protokoll nutzen. |

Für deinen
laufenden lokalen Dienst (ersetze das Modell durch eines, das er anbietet):

```bash
export LOCAL_API_URL="http://127.0.0.1:8080/v1/chat/completions"
octomind run --model local:my-model
```

### Variablen für CLI-Metaanbieter-Backends

`cli:BACKEND/MODEL` führt ein installiertes Programm aus. Octomind prüft für `cli` keine Zugangsdaten; das externe Programm regelt seine
Authentifizierung selbst. Der normalisierte Backend-Name steht in den Variablennamen in Großbuchstaben.

| Variable | Standard / Überschreibung beim Bauen des Backends |
|---|---|
| `CLI_<BACKEND>_COMMAND` | Programm; normalerweise der Backend-Name (`cursor` nutzt `cursor-agent`). |
| `CODEX_COMMAND` | Alter Ersatz für das Codex-Programm nach `CLI_CODEX_COMMAND`; Standard `codex`. |
| `CLI_<BACKEND>_EXTRA_ARGS` | Leer; zusätzliche Argumente werden an Leerraum getrennt, ohne Shell-Quoting. |
| `CLI_<BACKEND>_MODEL_FLAG` | `-m`; allgemeines Flag für das Modellargument. |
| `CLI_<BACKEND>_PROMPT_FLAG` | `-p`; allgemeines Flag für das Prompt-Argument. |
| `CLI_CODEX_REASONING_EFFORT`, `CODEX_REASONING_EFFORT` | Die erste Variable hat Vorrang; `low`, `medium`, `high`; ungesetzt oder ungültig wird `high`. |
| `CLI_CODEX_SKIP_GIT_CHECK`, `CODEX_SKIP_GIT_CHECK` | Ein wahrer Wert in einer der beiden schaltet das Überspringen ein; Standard false. Wahr: `1`, `true`, `yes`, `on`, ohne Groß-/Kleinschreibung. |

```bash
export CLI_CODEX_COMMAND="codex"
export CLI_CODEX_REASONING_EFFORT="high"
octomind run --model cli:codex/gpt-5
```

## Konfiguration von Octomind

| Variable | Beschreibung |
|----------|-------------|
| `OCTOMIND_DATA_DIR` | Verzeichnis für dauerhaften Zustand von Octomind überschreiben — Konfiguration, Sitzungen, Logs, Cache. Host-lokale Lauf-Sockets und von Abhängigkeiten verwaltete Modellcaches sind getrennt. Gelesen, sobald ein Datenpfad aufgelöst wird. Standard: `~/.local/share/octomind` (Linux/macOS) oder `%LOCALAPPDATA%\octomind` (Windows). `HOME` umzubiegen wirkt unter Windows nicht, dies ist also der portable Weg für ein Wegwerf-Zustandsverzeichnis. |
| `OCTOMIND_CONFIG_PATH` | Beim Start gelesen, um den primären Lade-, Migrations- und Speicherpfad zu wählen. Der Wert ist der Pfad zur primären TOML; sein Elternverzeichnis wird zum Verzeichnis der Zusammenführung mehrerer Dateien (alle `*.toml` dort). Standarddatei: `~/.local/share/octomind/config/config.toml` (Linux/macOS) oder `%LOCALAPPDATA%\octomind\config\config.toml` (Windows). |
| `OCTOMIND_SKILLS` | Kommagetrennte **exakte Skill-Namen**, die beim Sitzungsstart vorgeladen werden. Keine Aliase, Globs oder semantische Suche; unbekannte Namen scheitern einzeln. Ein Workflow-Schritt oder ein WebSocket-Bind, der einen Skill nennt, scheitert dagegen mit `Skill <name> not found`. |
| `OCTOMIND_CAPABILITIES` | Kommagetrennte **exakte Namen installierter Fähigkeiten**, die beim Start erzwungen werden. Keine Anbieter- oder Tool-Aliase, kein unscharfes Matching; Domänen- und Umgebungsschranken gelten weiter. |
| `OCTOMIND_RUN_LEDGER` | Von `octomind workflow` für seine Schritte gesetzt: Pfad des privaten Kassenbuchs für die Kosten des Laufs. Kindprozesse erben es und tragen die Kosten jeder Modellantwort ein. Du setzt es nicht selbst. |
| `OCTOMIND_RUN_STEP` | Wird zusammen mit `OCTOMIND_RUN_LEDGER` gesetzt: für welchen Workflow-Schritt ein Prozess arbeitet, damit der Lauf die Kosten je Schritt melden kann. |
| `OCTOMIND_SERVER_TOKEN` | Geteiltes Geheimnis, das jeder WebSocket-Handshake als `Authorization: Bearer <token>` vorlegen muss. Nur aus der Umgebung, erscheint also nie in `ps`; ungesetzt ist die Authentifizierung aus. Siehe [WebSocket-Server](../integration/01-websocket-server.de.md). |
| `OCTOMIND_API_URL` | Bei Konto-, Geräteanmeldungs- und Telemetrieaufrufen gelesen; Standard `https://api.octomind.run`. Überschreibt die Basis-URL der Steuerebene, nicht das Modell-Routing. |
| `OCTOMIND_PANEL_URL` | Beim Bauen von Anmeldelinks gelesen; ersetzt den Teil vor `/app` durch die konfigurierte Panel-URL. Ungesetzt, oder URLs ohne `/app`, bleiben unverändert. |
| `OCTOMIND_MEDIA_ROOT` | Je Auflösung eines Anhangs gelesen; Verzeichnis, in dem der WebSocket-Server genau eine Anhangdatei sucht, deren Name mit `<id>.` beginnt. Standard: `/home/octo/.octomind/media`. Siehe [WebSocket-Server](../integration/01-websocket-server.de.md). |
| `OCTOMIND_SHARE_URL` | Beim Teilen und Analysieren gelesen; Basis-URL des Web-Viewers für `/share` (Upload-Endpunkt) und `/analyze` (Viewer-Link). Standard `https://octomind.run`. Nur für eine selbst gehostete Instanz oder einen lokalen Entwicklungsserver ändern. |
| `OCTOMIND_TELEMETRY` | Beim Start der Telemetrie gelesen. `0`/`false`/`off`/`no` schaltet die Nutzungstelemetrie für diesen Lauf ab, `log` gibt die Nutzlast auf stderr aus statt sie zu senden, jeder andere Wert erzwingt sie unabhängig von der Konfiguration. Ungesetzt = `telemetry` der Konfiguration (Standard an). Siehe [Telemetrie](#telemetrie). |
| `DO_NOT_TRACK` | Der toolübergreifende Widerspruchsstandard ([consoledonottrack.com](https://consoledonottrack.com)). Beim Start der Telemetrie gelesen. Jeder getrimmte Wert außer leer/`0`/`false` (bei `false` ohne Groß-/Kleinschreibung) schaltet die Telemetrie ab und wird **vor** `OCTOMIND_TELEMETRY` und der Konfiguration beachtet. |
| `RUST_LOG` | Tracing-Filter (Standardsyntax von `tracing`/`env_logger`, z. B. `RUST_LOG=debug` oder `RUST_LOG=octomind=debug`). Beim Start des Loggings im CLI-Modus (auch `run --daemon`) schaltet er den Tracing-Subscriber auf stderr ein (ungesetzt = nur die farbigen Log-Makros, kein Tracing). In ACP-/WebSocket-Modi überschreibt er den aus `log_level` abgeleiteten Filter der Debug-Logdatei je Modus. |

```bash
OCTOMIND_DATA_DIR=/tmp/octomind-demo octomind config
OCTOMIND_CONFIG_PATH=./octomind-config/config.toml octomind config --validate
RUST_LOG=octomind=debug octomind run
OCTOMIND_API_URL=http://127.0.0.1:8000 OCTOMIND_PANEL_URL=http://127.0.0.1:5173 octomind login --no-browser
OCTOMIND_MEDIA_ROOT=/srv/octomind/media octomind server
OCTOMIND_SHARE_URL=http://127.0.0.1:5173 octomind run
```

Wähle für das Vorladen tatsächlich installierte Namen aus `/skill` der Sitzung und der Fähigkeitssuche. Sind zum Beispiel `code-review` und
`filesystem` installiert und zulässig:

```bash
OCTOMIND_SKILLS=code-review OCTOMIND_CAPABILITIES=filesystem octomind run developer
```

## Telemetrie

Octomind meldet die Nutzung, damit wir entscheiden können, was wir an der CLI verbessern. Die Berichte sind anonym, außer du
bist beim Octomind-Hub angemeldet; dann werden sie mit deinem Konto verknüpft. Die Telemetrie ist **standardmäßig an**.
Schalte sie mit `DO_NOT_TRACK=1`, `OCTOMIND_TELEMETRY=0` oder `telemetry = false` in der Konfiguration ab. Der Widerspruch wirkt lokal und sofort: keine
Anfrage kündigt ihn an, und nichts wird gepuffert.

Der erste Lauf, dessen stderr ein Terminal ist, gibt einmal einen dreizeiligen Hinweis aus: was gesendet wird, wie man abschaltet und wie man die
Nutzlast sieht. Eine Datei namens `telemetry-notice` im Konfigurationsverzeichnis hält fest, dass er gezeigt wurde.

Um genau zu sehen, was gesendet würde, führe einen Befehl mit `OCTOMIND_TELEMETRY=log` aus. Die JSON-Nutzlast wird beim Beenden auf stderr
ausgegeben, und es geht keine Anfrage raus. `DO_NOT_TRACK=1` hat weiterhin Vorrang: ist es gesetzt, wird nichts erfasst oder ausgegeben.

**Was gesendet wird** — eine Zeile `start` je Aufruf, eine Zeile `session`, wenn eine Sitzung oder ein Workflow endet, und eine Zeile `error`,
wenn ein Befehl scheitert oder das Programm in Panik gerät:

- Name des Unterbefehls und die **Namen** der benutzten langen Flags (nie ihre Werte)
- CLI-Version, OS, Architektur, Installationsquelle (brew/cargo/docker/source/binary), Release-Variante (`full`, `tui`, `server`, `headless`), ob unter WSL, und wie viele Plugins die Konfiguration einschaltet
- ob der Lauf interaktiv, in CI, angemeldet oder ein erster Lauf ist
- Gestalt der Sitzung: Agent-Tag, Anbieter und Modell-ID, Dauer, Züge, Anzahl der Tool-Aufrufe, Token-Zahlen (Input, Output, Cache-Lesen, Cache-Schreiben, Reasoning, durch Komprimierung gespart), Kosten, Anzahl der Komprimierungen, Anzahl der MCP-Server, Flags für Fortsetzen/Sandbox/Nur-Lesen und wie oft du mit Ctrl+C unterbrochen hast
- wie die Sitzung endete: `ok`, `stopped`, wenn eine Ausgabenschwelle sie beendete, oder `error` mit fester Art (die Anbieterarten unten oder `io`, `parse`, `other`). Nur ein gepipter Lauf und ein Workflow werden als `error` geführt: eine interaktive, ACP- oder WebSocket-Sitzung überlebt einen gescheiterten Zug, der bei den Anbieterfehlern zählt
- Zeit mit Warten auf das Modell, Zeit mit Tool-Läufen sowie Anzahl und Gesamtzeit der von dir begonnenen Züge
- wie viele Sub-Agent-Läufe die Sitzung startete
- **Anzahlen** dieser Ereignisse in einer Sitzung unter festen Namen: ein im Prozess bedienter oder als Prozess gestarteter Sub-Agent, ein nicht gestarteter MCP-Server, ein von einem Guardrail verweigerter Tool-Aufruf, ein Guardrail-Hook oder -Validator, dessen Ausgabe das Modell erreichte, ein gescheitertes Skill-Validierungsskript, ein aktivierter Skill oder eine aktivierte Fähigkeit, ein durch die Grenze identischer Runden beendeter Zug und eine leere Modellantwort, die erneut angefordert wurde
- **Anzahlen** der Aufrufe je Tool, der Fehlschläge je Tool und je Slash-Befehl. Eingebaute Tool-Namen gehen als sie selbst; jedes andere (MCP-)Tool wird auf eine feste Kategorie wie `ext:github` reduziert, weil MCP-Tool-Namen aus deiner Konfiguration stammen
- **Anzahlen** der Anbieterfehler nach fester Art (`rate_limit`, `overloaded`, `auth`, `context_length`, `server`, `timeout`, `network`) — nur Zahlen, nie die Meldung des Anbieters
- bei `octomind workflow`: den deklarierten `name` des Workflows (das Etikett in der Datei, nie der Ladepfad), Schrittzahl, Summen und ob er scheiterte
- bei einer Panik: die Stelle im Quellcode von Octomind, als Datei und Zeile wie `src/acp/hosted.rs:332` (bei einer Abhängigkeit `tokio-1.54.1/src/runtime/park.rs:7`), mit Unterbefehl und Zeit seit Start. Die Panikmeldung wird nicht gesendet
- eine zufällige lokale Installations-ID, auf deinem Rechner erzeugt, an keine Identität gebunden. Bist du angemeldet, wird das Ereignis deinem Konto zugeordnet.

**Was nie gesendet wird** — dein Code, Prompts, Modellantworten, Dateipfade, Tool-Argumente, Shell-Befehle, Umgebungswerte, Repository-Namen oder
Remotes und Fehlermeldungen. Fehlschläge werden nur als festes Kürzel gemeldet (`network`, `timeout`, `io`, `parse`, `panic`, `other`); eine
Panik ergänzt den oben beschriebenen Quellort.

Die exakten Schlüssel im Übertragungsformat:

| Objekt | Schlüssel |
|---|---|
| Batch | `v`, `machine_id`, `version`, `os`, `arch`, `install`, `events` |
| Ereignisidentität | `name`, `ts`, `command`, `flags`, `kind`, `agent`, `provider`, `model`, `outcome`, `error_kind`, `location` |
| Ereignismessungen | `duration_ms`, `turns`, `tool_calls`, `tokens_in`, `tokens_out`, `tokens_cached`, `tokens_reasoning`, `cost_micro`, `compressions`, `mcp_servers`, `api_ms`, `tool_ms`, `user_turns`, `turn_ms`, `tokens_cache_write`, `tokens_saved`, `agent_runs`, `plugins`, `cancels` |
| Ereigniszähler | `tools`, `tool_errors`, `commands`, `api_errors`, `counts` |
| Ereigniszustand | `build`, `wsl`, `readonly`, `resumed`, `sandbox`, `tty`, `ci`, `signed_in`, `first_run` |

Die Schlüssel von `counts` sind `agent_hosted`, `agent_process`, `mcp_start_failed`, `guardrail_block`, `hook_note`, `validator_note`,
`skill_validation_failed`, `skill`, `capability`, `stop_identical_rounds` und `empty_retry`.

Leere bzw. standardmäßige optionale Felder entfallen; Kosten sind ganzzahlige Mikro-USD.

Alles Übertragene ist ein benanntes Feld einer Struct in `src/telemetry.rs`; die deklarierten Kennungen für Agent, Modell und Workflow sind
Strings. Die lokale Buchhaltung gehört nicht zu diesem Schema. Ereignisse werden im Speicher gepuffert und beim Beenden einmal hinter einem Timeout
von 2 Sekunden gesendet — das Leeren kann den Exit bis zu diesem Timeout verlängern, und Fehlschläge werden nur auf Debug-Stufe protokolliert.

Eine Panik beendet das Programm, bevor etwas gesendet werden kann, ihre Zeile wird daher in `telemetry-crashes.jsonl` im Datenverzeichnis
geschrieben und vom nächsten Lauf gesendet. Höchstens die 10 neuesten warten dort. Ein Lauf mit abgeschalteter Telemetrie sendet nichts und löscht
die Datei.

`complete` und `compact` überspringen die Telemetrie-Initialisierung. Tool-, Befehls- und Ereigniszähler werden je Sitzung geführt, ein Prozess mit
mehreren Sitzungen (WebSocket-Server, ACP-Agent, in einem anderen Sitzungsprozess gehosteter Agent, interaktiver Lauf nach `/new`) meldet also die
Zähler jeder Sitzung und die Zeit seit ihrem Laden. Der WebSocket-Server erfasst eine Sitzungszeile, wenn ein Client die Sitzung schließt oder mit
einem Befehl beendet, und sendet sie sofort. Bei Ctrl+C oder SIGTERM erfasst er eine Zeile für jede noch gehaltene Sitzung, schließt seine
MCP-Server und sendet das Gepufferte, bevor er mit Status 0 endet; ein zweites Ctrl+C oder SIGTERM beendet ihn sofort mit Status 130. Eine Sitzung
mitten in einem Zug wird nicht gemeldet, ebenso wenig, was der Server außerhalb jeder Sitzung zählte, etwa ein beim Serverstart gescheiterter
MCP-Server. Start-Zeilen lesen außerdem `CI` (wahr nach derselben Regel wie `DO_NOT_TRACK`) und `GITHUB_ACTIONS` (jeder vorhandene
Unicode-Wert, auch leer); diese setzen das Feld `ci` und ändern den Sitzungsbetrieb nicht.

```bash
DO_NOT_TRACK=1 octomind run
OCTOMIND_TELEMETRY=0 octomind run
OCTOMIND_TELEMETRY=log octomind run   # print the payload, send nothing
```

## Installationsskript

Variablen, die `install.sh` in automatisierten bzw. CI-Umgebungen nutzt.

| Variable | Beschreibung |
|----------|-------------|
| `GITHUB_TOKEN` | GitHub-API-Token für authentifizierte Installationsanfragen |
| `GH_TOKEN` | Alternative Token-Variable (Konvention der GitHub CLI) |
| `OCTOMIND_INSTALL_DIR` | Installationsverzeichnis überschreiben (Standard: `~/.local/bin/`) |
| `OCTOMIND_VERSION` | Eine bestimmte Version statt der neuesten installieren |

```bash
OCTOMIND_INSTALL_DIR="$HOME/.local/bin" bash install.sh
```

Aus einem Quellcode-Checkout ausführen; `GITHUB_TOKEN`, `GH_TOKEN` und `OCTOMIND_VERSION` sind bei Bedarf von dir gelieferte Werte. Das sind
Eingaben des Installers, keine Lesezugriffe der Rust-Laufzeit.

## Speziell für OpenRouter

Diese Zuordnungs-Header steuern, wie OpenRouter die App erkennt und einordnet.

| Variable | Standard | Beschreibung |
|----------|---------|-------------|
| `OPENROUTER_APP_TITLE` | `"Octomind"` | An OpenRouter gesendeter Anwendungstitel |
| `OPENROUTER_HTTP_REFERER` | `"https://octomind.run"` | An OpenRouter gesendeter HTTP-Referer |
| `OPENROUTER_APP_CATEGORIES` | `"cli-agent"` | Kommagetrennte App-Kategorien bei OpenRouter (`X-OpenRouter-Categories`) |

Normalerweise setzt du sie nicht selbst: Octomind setzt sie beim Start automatisch auf die Standards (im Ladeschritt für `.env`, der immer läuft,
auch ohne `.env`-Datei), **nur wenn sie nicht schon definiert sind**. Exportiere einen eigenen Wert, um den Standard zu überschreiben.

```bash
OPENROUTER_APP_TITLE="My Octomind setup" OPENROUTER_HTTP_REFERER="https://example.org" octomind run
```

## Vorlagenvariablen

Platzhalter in Rollenprompts und `octomind vars` sind in der [Konfigurationsreferenz](03-config-reference.de.md#vorlagenvariablen) dokumentiert; sie
sind keine Umgebungsvariablen des Prozesses.

## Umgebungsvariablen für Webhook-Hooks

Für Hook-Skripte bei der Verarbeitung eingehender Webhooks verfügbar.

| Variable | Beschreibung |
|----------|-------------|
| `HOOK_NAME` | Name des ausgelösten Hooks |
| `HOOK_METHOD` | HTTP-Methode, immer `POST`, weil andere vor dem Skript abgelehnt werden |
| `HOOK_PATH` | Anfragepfad |
| `HOOK_QUERY` | Query-String |
| `HOOK_CONTENT_TYPE` | Wert des Headers Content-Type |
| `HOOK_SESSION` | Name der Sitzung, an der der Hook hängt |
| `HOOK_HEADER_*` | Jeder HTTP-Header als `HOOK_HEADER_<NAME>` (Großbuchstaben, Bindestriche zu Unterstrichen) |

Bei einem Webhook-Skript ist der rohe Body die Standardeingabe. Dieser ausführbare Rumpf gibt eine einzufügende Nachricht aus:

```bash
#!/bin/sh
printf 'Webhook %s received at %s\n' "$HOOK_NAME" "$HOOK_PATH"
cat
```

Konfiguriere seinen Pfad mit `[[hooks]].script`; die lauffähige Einrichtung steht in der [Konfigurationsreferenz](03-config-reference.de.md#hooks).

## Variablen lokaler Tools und Guardrail-Skripte

Das sind Verträge für Kindprozesse, die Octomind setzt, keine Startkonfiguration:

| Variable | Skripte |
|----------|----------------|
| `OCTOMIND_TOOL_NAME` | Name des projektlokalen Tools |
| `OCTOMIND_PARAM_<NAME>` | Ein Parameter des lokalen Tools, Name in Großbuchstaben; komplexe Werte sind JSON-Strings |
| `OCTOMIND_WORKDIR` | Lokale Tools, Pipes, Hooks, Validatoren und Monitore; Arbeitsverzeichnis der Sitzung |
| `OCTOMIND_SCRIPT_DIR` | Guardrail-Pipes, -Hooks und -Validatoren; Verzeichnis des Originalskripts, da `$0` die Kopie im Sitzungs-Snapshot ist |
| `OCTOMIND_ROLE` | Guardrail-Pipes und -Validatoren; aktuelle Rolle |
| `PIPE_NAME`, `PIPE_RUN_COUNT`, `SESSION_MESSAGE_COUNT` | Identität und Sitzungszähler von `[[pipe]]` |
| `OCTOMIND_CAPABILITY`, `OCTOMIND_TOOL`, `OCTOMIND_SUCCESS` | Metadaten des Aufrufs bei `[[hook]]`; success ist `1` oder `0` |
| `OCTOMIND_VALIDATOR` | Name des `[[validator]]` |
| `OCTOMIND_MONITOR_ID` | Kennung des eingebauten Monitorbefehls |

Nutze die exportierten Metadaten im jeweiligen Skript, zum Beispiel einem lokalen Tool:

```bash
#!/bin/sh
printf 'Tool %s in %s\n' "$OCTOMIND_TOOL_NAME" "$OCTOMIND_WORKDIR"
```

MCP-stdio-Kinder erben die Prozessumgebung; ausdrückliche `env`-Einträge des Servers überschreiben geerbte Werte. Siehe
[MCP-Tools](../usage/07-mcp-tools.de.md).

## Dynamische Umgebungsnamen

| Bereich | Lesezeitpunkt / Überschreibverhalten |
|---|---|
| Tap-Platzhalter `{{ENV:KEY}}` | Bei der Auflösung des Agenten die benannte Variable lesen; fehlende Werte können interaktiv erfragt, an `./.env` im Startverzeichnis angehängt und im Prozess gespeichert werden; ein ausdrücklich leerer Wert gilt. |
| MCP-stdio `command`, `args`, `env` oder HTTP-`headers` mit `{{ENV:KEY}}` | Vor Start bzw. Verbindung aus der Elternumgebung auflösen. Fehlende oder leere Abhängigkeiten sperren die Aktivierung der Fähigkeit. Ausdrückliche Einträge des Kindes überschreiben geerbte Werte. |
| Regelprädikate `env(KEY)` / `env(KEY=value)` von Skills | Beim Abgleich die benannte Variable mit dem exakten Wert vergleichen oder ohne Wert ein nicht leeres Vorhandensein verlangen. |
| Prüfung der Zugangsdatenquelle | `octomind config` erfasst vor dem Laden von `.env` alle Unicode-Umgebungsvariablen und liest die für den Status nötigen Schlüssel; weitere Einstellungen definiert es nicht. |

```toml
[[mcp.servers]]
name = "private-api"
type = "http"
url = "http://127.0.0.1:9000/mcp"
headers = { Authorization = "Bearer {{ENV:PRIVATE_API_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Setze `PRIVATE_API_TOKEN` vor dem Verbinden auf den Schlüssel deines Servers; den Schlüsselnamen wählt diese Konfiguration.

## Variablen von Laufzeit und Plattform

| Variable | Wirkung |
|----------|--------|
| `XDG_RUNTIME_DIR` | Unter Unix liegen Sitzungs-Sockets und PID-Dateien unter `$XDG_RUNTIME_DIR/octomind`; sonst nutzt Octomind ein nutzereigenes temporäres Systemverzeichnis. |
| `KITTY_WINDOW_ID` | Signalisiert Kitty-Grafik für die Anzeige von Bildern in der Zeile. |
| `TERM` | Ein Wert mit `kitty` wählt ebenfalls das Kitty-Bildprotokoll. |
| `TERM_PROGRAM` | `ghostty`/`WezTerm` wählen Kitty-Grafik; `iTerm.app`/`Tabby`/`vscode` das iTerm2-Bildprotokoll. |
| `SHELL` | Für die Systemangaben im Prompt gelesen; ungesetzt steht `unknown`. Wählt nicht den Runner der Tap-Abhängigkeiten. |
| `ProgramFiles`, `ProgramFiles(x86)` | Unter Windows sucht der Start von Abhängigkeitsskripten `Git/bin/bash.exe` darunter, bevor er auf `bash` im PATH zurückfällt. |
| `HOME`, `LOCALAPPDATA` | Plattformeingaben der Verzeichnisbibliothek für Standard-Daten- und Home-Pfade; `HOME` wird in Skill-Tests auch direkt gesichert und wiederhergestellt. |
| `TMPDIR` | Temporäres Verzeichnis der Plattform unter macOS/Unix; wirkt über `std::env::temp_dir()` auf Laufzeitdateien und Extraktions-Snapshots. |
| `PATH` | Programmsuche von Unterprozessen und Abhängigkeiten; von Quelltests direkt gesichert und wiederhergestellt und vom CLI-Anbieter gelesen. |
| `CODEX_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY` | API-Schlüssel für die Engines `codex` und `antigravity`; ohne Schlüssel nutzt die Engine ihre eigene Anmeldung. Siehe [Externe Engines](../integration/06-outside-engines.de.md). |
| `WSL_DISTRO_NAME` | Ist sie vorhanden, wird ein Telemetrie-Datensatz als aus WSL stammend markiert. |

Diese Eingaben werden beim Auflösen eines Verzeichnisses, Programms, Prompts oder Bildprotokolls gelesen, nicht als TOML-Überschreibungen.
Die Anwesenheit von `KITTY_WINDOW_ID` schlägt `TERM`, das `TERM_PROGRAM` schlägt. Ein Lesen von `HF_HUB_CACHE` oder `HF_HOME` durch Octomind gibt
es in `src/` nicht; der festgeschriebene Hugging-Face-Loader von octolib setzt `HF_HOME` auf seinen gemeinsamen Modellcache. Verlass dich nicht
auf diese alten dokumentierten Namen, um die Embedding-Gewichte von Octomind zu verlegen. Modell-Downloads liegen getrennt vom Vektorcache unter
`OCTOMIND_DATA_DIR/cache/embeddings`.

```bash
XDG_RUNTIME_DIR=/tmp octomind run --name runtime-demo
```

Unter Unix nutzt dies `/tmp/octomind` mit Eigentums- und Rechteprüfung für das private Verzeichnis.

## Variablen nur für Build und Tests

Diese stehen in `src/`, sind aber keine Einstellungen der produktiven CLI. Sie zu setzen startet keinen Benchmark oder Test.

| Variable | Lesezeitpunkt / Standard / Zweck |
|---|---|
| `CARGO_PKG_VERSION` | `env!` zur Compile-Zeit; in CLI-Version, Branding, ACP-/MCP-Implementierungsinfo, Kontoclient und Telemetrie eingebettet. Cargo liefert es. |
| `CARGO_MANIFEST_DIR` | `env!` zur Compile-Zeit in Tests; findet Test-Fixtures im Repository. |
| `OCTOMIND_ACP_TEST_FIXTURE` | Nicht leere Markierung wählt das ACP-Fixture als Kindprozess; normalerweise nicht gesetzt. |
| `OCTOMIND_RESOLVER_PROBE` | Temporäre Testmarkierung des Resolvers; gesichert und wiederhergestellt, um die Isolation der Abhängigkeiten zu prüfen. |
| `GIT_DIR`, `GIT_WORK_TREE` | In Plugin-Tests gesichert und wiederhergestellt, um Git-Prüfungen zu isolieren; keine Konfigurationsüberschreibungen von Octomind. |

Test-Guards lesen, sichern und stellen auch beliebige vom Test gewählte Namen wieder her, darunter die Laufzeit- und Anbietervariablen oben. Diese
Fixture-Namen und -Werte fügen keine produktiven Konfigurationsoptionen hinzu.

## Häufige Fragen

- **Warum hat ein exportierter Schlüssel verloren?** Beide `.env`-Dateien überschreiben Exporte. Prüfe die Projektdatei zuletzt; schon eine leere
  Zuweisung verdeckt den früheren Wert.
- **Warum lädt ein eigener Konfigurationspfad sein `.env` nicht?** Das nutzerweite dotenv nutzt immer das gemeinsame Konfigurationsverzeichnis unter
  dem Datenordner. `OCTOMIND_CONFIG_PATH` wählt nur das Laden und Speichern der TOML.
- **Warum meldet Bedrock einen fehlenden Schlüssel, obwohl die Konfiguration AWS als gesetzt zeigt?** Die Statuszeile prüft `AWS_ACCESS_KEY_ID`; der
  Anbieter verlangt `AWS_BEARER_TOKEN_BEDROCK`.
- **Warum scheitert OAuth vor der ersten Anfrage?** Octomind braucht vor dem Start einer Sitzung einen API-Schlüssel; siehe die OAuth-Einschränkung.
- **Warum bleiben lokale Dateien trotz abgeschalteter Telemetrie?** Der Widerspruch schaltet weder Sitzungslogs noch lokale Buchhaltung oder
  Komprimierungsarchive ab.

## Quellübersicht

Direkte Lesezugriffe: [env_source.rs](../../src/config/env_source.rs), [loading.rs](../../src/config/loading.rs),
[directories.rs](../../src/directories.rs), [account.rs](../../src/account.rs), [telemetry.rs](../../src/telemetry.rs),
[client.rs](../../src/mcp/client.rs), [skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) (`OCTOMIND_SKILLS`),
[skill.rs](../../src/mcp/runtime/skill.rs) (Skill-Prädikate `env(KEY)`),
[capability.rs](../../src/mcp/runtime/capability.rs). Delegation an Anbieter und Vorprüfung:
[providers.rs](../../src/providers.rs), [setup.rs](../../src/session/chat/session/setup.rs). Anbieternamen und Variablen wurden im
festgeschriebenen Quellcode von `octolib 0.62.3` geprüft, `src/llm/factory.rs` und `src/llm/providers/*.rs` (inklusive `cli/mod.rs`).
Das Verhalten des Modellcaches steht in dessen `src/embedding/provider/huggingface/mod.rs` und `src/storage.rs`.

## Siehe auch

- [CLI-Referenz](01-cli-reference.de.md)
- [Sitzungsbefehle](02-session-commands.de.md)
- [Konfigurationsreferenz](03-config-reference.de.md)
- [Anbieter-Anleitung](../usage/04-providers.de.md)
