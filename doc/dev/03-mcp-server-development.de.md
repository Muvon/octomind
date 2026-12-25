# MCP-Server-Entwicklung: einen eingebauten MCP-Server in Rust bauen

Füge einen eingebauten MCP-Server in Rust hinzu, wenn du Octomind selbst erweiterst, von Tool-Definitionen und Routing bis zur
Verifikation. Diese Anleitung für Mitwirkende behandelt auch Rollenaktivierung, Fehlerbehandlung und ein vollständiges Beispiel.

## Wann du einen neuen Server hinzufügst

Füge einen eingebauten Server hinzu, wenn du Folgendes brauchst:

- Tiefe Integration in die Interna von Octomind (Sitzungszustand, Konfiguration)
- Funktionalität, die als externer Prozess keinen Sinn ergibt
- Tools, die Zugriff auf den MCP-Koordinator brauchen

Für externe Tools nutze einen konfigurierten `stdio`- oder `http`-Server; siehe [MCP-Tools](../usage/07-mcp-tools.de.md). Für ein
Projektskript siehe [Lokale Tools](../usage/17-local-tools.de.md).

> Begriffe: die Codebasis definiert ein Tool mit der Struktur `McpFunction` (ein `name`, `description` und `parameters` als
> JSON-Schema) und nennt den Aufruf zur Laufzeit einen `McpToolCall`, der ein `McpToolResult` zurückgibt. „Function“ ist die
> statische Definition; „tool“ ist das, was zur Laufzeit aufrufbar ist.

> Kleinste Vorlage zum Kopieren: lies `src/mcp/core/functions.rs`, `src/mcp/core/recall.rs` und wie der Server `core` in
> `src/mcp/mod.rs` verdrahtet ist. Die Planung macht ein Plugin und ist kein Beispiel für Tool-Definitionen.

## Eingebaute Server

Drei eingebaute Server werden als `[[mcp.servers]]`-Einträge in `config-templates/default.toml` ausgeliefert (`core`,
`orchestration`, `runtime`):

| Server | Ort | Tools |
|--------|----------|-------|
| `core` | `src/mcp/core/` | `recall`, wenn attention oder attention governance aktiviert ist; `context` in einer delegierten Sitzung |
| `orchestration` | `src/mcp/orchestration/` | `tap`, `schedule`, `monitor` |
| `runtime` | `src/mcp/runtime/` | `mcp`, `skill`, `capability` |

`filesystem` wird von ausgelieferten Rollen referenziert, ist aber nicht im Standard-Server-Array deklariert. Externe
Tools kommen aus dem aufgelösten Tap bzw. der Fähigkeit oder deiner Konfiguration; prüfe ihre entdeckten Schemata,
statt eine feste Tool-Liste anzunehmen (`src/agent/registry.rs`, `src/mcp/server.rs`).

## Schritt-für-Schritt-Anleitung

### 1. Servermodul anlegen

Das Beispiel unten ergänzt `text_metrics`, das `text_length` bereitstellt, um Unicode-Skalarwerte in einer Zeichenkette zu
zählen. Diese Namen sind Beispielcode zum Implementieren, keine ausgelieferten Tools.

```text
src/mcp/
  text_metrics/
    mod.rs        # Function definitions + execute fn
```

Beginne jede neue Rust-Datei mit dem Apache-2.0-Header des Repositorys.

### 2. `get_all_functions()` implementieren

Gib eine Liste von `McpFunction`-Definitionen zurück. Das Feld `parameters` ist ein mit `serde_json::json!` gebautes
JSON-Schema. `get_recall_function()` in `src/mcp/core/recall.rs` ist das kleinste aktuelle Beispiel:

```rust
use crate::mcp::McpFunction;
use serde_json::json;

pub fn get_all_functions() -> Vec<McpFunction> {
    vec![McpFunction {
        name: "text_length".to_string(),
        description: "Count Unicode scalar values in a non-empty string.".to_string(),
        freeform: None,
        parameters: json!({
            "type": "object",
            "properties": {
                "text": {
                    "type": "string",
                    "description": "The text to count",
                    "minLength": 1
                }
            },
            "required": ["text"],
            "additionalProperties": false
        }),
    }]
}
```

Hängt deine Funktionsliste von der Konfiguration ab, nimm `&Config` direkt, wie unter [Konfigurationsabhängige
Funktionen](#konfigurationsabhängige-funktionen) gezeigt.

### 3. Auflistung, Routing und Tool-Map registrieren

Füge eine Moduldeklaration und **drei** Match-Arme hinzu: Auflistung und Ausführung in `src/mcp/mod.rs`, plus die Zuordnung in
`src/mcp/tool_map.rs`. Wer nur Auflistung oder nur Ausführung verdrahtet, lässt ein Tool unverfügbar oder nicht routbar.

**(a)** Deklariere das Modul bei den anderen `pub mod`-Zeilen (`src/mcp/mod.rs`):

```rust
pub mod text_metrics;
```

**(b)** Füge in `server_functions_for` einen Auflistungsarm hinzu, damit dem Modell das Tool angeboten wird. Für einen
zustandslosen Server nutze den Cache-Helfer `get_filtered_server_functions`:

```rust
"text_metrics" => {
    get_filtered_server_functions("text_metrics", &allowed, text_metrics::get_all_functions)
}
```

**(c)** Füge in `route_builtin_tool` (`src/mcp/mod.rs`) einen Ausführungsarm hinzu, der an deine Ausführungsfunktion
weitergibt und einen harten Fehler in ein weiches Fehlerergebnis umwandelt:

```rust
"text_metrics" => {
    let result = text_metrics::execute_tool(call)
        .await
        .map_err(|e| format!("text_metrics tool failed: {}", e));
    match result {
        Ok(mut r) => {
            r.tool_id = call.tool_id.clone();
            Ok(r)
        }
        Err(msg) => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            msg,
        )),
    }
}
```

**(d)** Füge in `build_tool_server_map_impl` in `src/mcp/tool_map.rs` den Arm für eingebaute Server hinzu:

```rust
"text_metrics" => crate::mcp::get_filtered_server_functions(
    "text_metrics",
    server.tools(),
    crate::mcp::text_metrics::get_all_functions,
),
```

Beide Maps nutzen bei doppeltem Tool-Namen den ersten konfigurierten Server. Wähle einen eindeutigen Namen, um Kollisionen zu
vermeiden (`build_tool_server_map` und `build_tool_server_map_impl`).

### 4. Tool-Ausführung implementieren

Ausführungsfunktionen nehmen den `&McpToolCall` (mit `tool_name`, `parameters` und `tool_id`) und meist `&Config`. Sie geben
`anyhow::Result<McpToolResult>` zurück. Lies Parameter aus `call.parameters`:

```rust
use crate::mcp::{McpToolCall, McpToolResult};
use anyhow::Result;

pub async fn execute_tool(call: &McpToolCall) -> Result<McpToolResult> {
    match call.tool_name.as_str() {
        "text_length" => {
            let text = match call.parameters.get("text").and_then(|v| v.as_str()) {
                Some(v) if !v.is_empty() => v,
                // Soft (user-facing) failure: return Ok(error result), do NOT bail with Err.
                _ => return Ok(McpToolResult::error(
                    call.tool_name.clone(),
                    call.tool_id.clone(),
                    "text must be a non-empty string".to_string(),
                )),
            };

            Ok(McpToolResult::success(
                call.tool_name.clone(),
                call.tool_id.clone(),
                text.chars().count().to_string(),
            ))
        }
        other => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            format!("Unknown tool: {}", other),
        )),
    }
}
```

Vorhandene Vorlagen für die exakten Signaturen:

- `pub async fn execute_recall(call: &McpToolCall) -> Result<McpToolResult>` (`src/mcp/core/recall.rs`)
- `pub async fn execute_tap_command(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  (`src/mcp/orchestration/tap.rs`)
- `pub async fn execute_runtime_tool(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  (`src/mcp/runtime/mod.rs`)

**Vertrag zur Fehlerbehandlung:**

- **Weiche bzw. nutzerseitige Fehler** (fehlender Parameter, schlechte Eingabe, Ablehnung auf Tool-Ebene): gib
  `Ok(McpToolResult::error(name, tool_id, msg))` zurück. Das Modell sieht den Fehlertext und kann es erneut versuchen.
- **Unerwartete Handler-Fehler** sollten an der Handler-Grenze ebenfalls in `Ok(McpToolResult::error(...))` umgewandelt werden.
  `route_builtin_tool` umhüllt ein zurückgegebenes `Err` defensiv, eine Tool-Implementierung sollte sich für normale Fehler
  aber nicht auf diesen Fallback verlassen.

### 5. Konfigurationsregistrierung hinzufügen

Registriere deinen Server beim Ausliefern in `config-templates/default.toml`. Für einen Entwicklungslauf füge nach dem
Kompilieren des neuen Handlers Folgendes in eine Geschwisterdatei `mcp-text-metrics.toml` in deinem Konfigurationsverzeichnis
ein. `auto_bind` aktiviert ihn für genau das gezeigte Rollen-Tag:

```toml
[[mcp.servers]]
name = "text_metrics"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`tools = []` bedeutet, dass **alle** Tools dieses Servers offengelegt werden. Ein nicht leeres Array filtert nach exaktem Namen
oder Präfixmuster mit nachgestelltem `*` (`is_tool_allowed_by_patterns`), z. B. `tools = ["text_*"]`. Wird zur Laufzeit eine
Fähigkeit aktiviert (das Tool `capability` mit `action = "enable"`), kann das Tools freischalten, die dieser Filter verbirgt.

Alternativ bindest du den Server über `server_refs` und `allowed_tools` einer Rolle. Füge diese neue Rolle in eine
Geschwisterdatei `roles.toml` in deinem Konfigurationsverzeichnis ein:

```toml
[[roles]]
name = "text_counter"
system = "Use text_length to count the supplied text."
welcome = "Send text to count."

[roles.mcp]
server_refs = ["text_metrics"]
allowed_tools = ["text_metrics:*"]
```

```bash
octomind run text_counter
```

Eine Server-Deklaration allein aktiviert ihn nicht für jede Rolle. Füge keinen teilweise doppelten `[[roles]]`-Eintrag hinzu:
gleichnamige Einträge ersetzen die ganze Rolle.

```bash
octomind config --validate
octomind run developer
```

In dieser Sitzung:

```text
/mcp
Use text_length to count the characters in "hello".
```

Der Handler erhält diese interne Form eines `McpToolCall` und gibt den Text `5` zurück:

```json
{"tool_name":"text_length","parameters":{"text":"hello"},"tool_id":"demo-1"}
```

### 6. Hinweise bei Fehlgebrauch anzeigen (optional)

Es gibt keine statische Hinweistabelle zum Deklarieren. Um das Modell bei Fehlgebrauch eines Tools zu lenken, schiebe einen
Hinweis imperativ aus deiner Ausführungsfunktion:

```rust
if crate::mcp::tool_map::get_server_for_tool("text_length").is_some() {
    crate::mcp::hint_accumulator::push_hint(
        "Use text_length when you need a Unicode scalar count of supplied text.",
    );
}
```

Hinweise gelten je Sitzung, werden dedupliziert, einmal je Tool-Runde von der Sitzungsschicht geleert (`drain_hints()`) und dann
als eine Nachricht mit Nutzerrolle eingefügt — so lenken sie das Modell, ohne einzelne Tool-Ergebnisse zu verschmutzen
(`src/mcp/hint_accumulator.rs`).

## Protokollkonformität

Alle Tools müssen dem MCP-Protokoll folgen:

- Gib `McpToolResult::error(...)` zurück statt einen Panic auszulösen.
- Prüfe alle Parameter mit klaren Fehlermeldungen.
- Behandle fehlende, leere oder falsch typisierte Parameter sauber.
- Lang laufende Tools dürfen ein Abbruch-Token annehmen. Sonst wird der Abbruch zentral von `try_execute_tool_call`
  durchgesetzt, das dein Future per `tokio::select!` gegen das Abbruchsignal laufen lässt. `execute_recall` und
  `execute_tap_command` nehmen kein Token.
- `McpToolResult` ist ein interner Wrapper mit `tool_name`, `tool_id` und einem verschachtelten rmcp-`CallToolResult`. Nutze die
  Erfolgs- und Fehlerhelfer; das verschachtelte Protokollergebnis trägt Inhaltsblöcke und optional `isError`. Der Dispatch
  eingebauter Tools läuft im Prozess, dieser Wrapper ist also selbst keine externe JSON-RPC-Antwort.

### Metadaten zusammen mit Text zurückgeben

Um strukturierte Metadaten an ein erfolgreiches Ergebnis zu hängen, nutze `McpToolResult::success_with_metadata(name, tool_id,
text, json_value)`. Die Metadaten werden als `structured_content` des Ergebnisses gespeichert; `extract_content()` hängt sie als
Block `[Metadata: ...]` an den Text (`src/mcp/mod.rs`). Das kann zum Beispiel die Erfolgsrückgabe in `text_length` ersetzen:

```rust
Ok(McpToolResult::success_with_metadata(
    call.tool_name.clone(),
    call.tool_id.clone(),
    text.chars().count().to_string(),
    serde_json::json!({"unit": "unicode_scalar", "count": text.chars().count()}),
))
```

## Testen

Baue einen echten `McpToolCall` und übergib ihn deiner Ausführungsfunktion. Halte die Testrümpfe in einer Geschwisterdatei,
gemäß der Repository-Konvention. Das Produktionsmodul deklariert sie nur:

```rust
#[cfg(test)]
#[path = "text_metrics_tests.rs"]
mod tests;
```

Setze in `text_metrics_tests.rs` denselben Lizenz-Header davor und prüfe sowohl erfolgreiche Arbeit als auch ungültige
Parameter. `is_error()` ist eine Methode:

```rust
use super::*;
use crate::mcp::McpToolCall;

#[tokio::test]
async fn counts_unicode_scalars() {
    let call = McpToolCall {
        tool_name: "text_length".to_string(),
        parameters: serde_json::json!({"text": "aé"}),
        tool_id: "test-id".to_string(),
    };
    let result = execute_tool(&call).await.unwrap();
    assert!(!result.is_error());
    assert!(matches!(
        &result.result.content[0],
        rmcp::model::ContentBlock::Text(text) if text.text == "2"
    ));
    assert_eq!(result.tool_id, "test-id");
}

#[tokio::test]
async fn invalid_text_is_a_tool_error() {
    for parameters in [
        serde_json::json!({}),
        serde_json::json!({"text": ""}),
        serde_json::json!({"text": 42}),
    ] {
        let call = McpToolCall {
            tool_name: "text_length".to_string(),
            parameters,
            tool_id: "test-id".to_string(),
        };
        let result = execute_tool(&call).await.unwrap();
        assert!(result.is_error());
        assert_eq!(result.extract_content(), "text must be a non-empty string");
    }
}
```

Nach dem Hinzufügen des Beispielmoduls und der Verdrahtung führe aus:

```bash
cargo test mcp::text_metrics::tests
cargo check --all-targets --all-features
```

Prüfe mit dem Sitzungsbeispiel oben auch, dass das Tool gelistet und über die konfigurierte Rolle geroutet wird; Unit-Tests des
Handlers allein prüfen nicht alle drei Registrierungsarme.

## Häufige Fragen

| Symptom | Prüfen |
|---------|-------|
| Tool erscheint nie | Beide Auflistungsarme, `server_refs`/`auto_bind` der Rolle und die Tool-Filter |
| Gelistetes Tool lässt sich nicht ausführen | `route_builtin_tool` und `build_tool_server_map_impl` |
| Falscher Server behandelt den Aufruf | Doppelte Tool-Namen; der zuerst konfigurierte Server hat Vorrang |
| `recall` fehlt | attention und governance sind beide deaktiviert, oder die Rolle schließt `core` aus |
| Externer Server startet nicht | Befehl/URL, fehlende Umgebungsersetzungen und erfasstes stderr |

Nutze die Sitzungsdiagnose, bevor du das Routing änderst:

```text
/mcp
/loglevel debug
```

## Referenzmuster

### Konfigurationsabhängige Funktionen

Eine Tool-Liste, die von der Konfiguration abhängt, siehst du in `core::get_all_functions(config)`.

### Funktions-Caching

Funktionslisten zustandsloser eingebauter Server werden über `get_filtered_server_functions(...)` memoisiert, das je Schlüssel
aus `server_type` und erlaubten Tools in `INTERNAL_FUNCTION_CACHE` cacht (`src/mcp/mod.rs`). Die aktuellen Listen von
`runtime` und `orchestration` nutzen diesen Cache. Konfigurationsabhängige Server (wie `core`) umgehen ihn und rufen jedes Mal
`get_all_functions(config)` auf. `clear_function_cache()` leert den Cache für Tests oder Konfigurationsänderungen.

### Timeouts und Abbruch

`timeout_seconds` ist ein Serverfeld, nicht `config.timeout`. Externe MCP-Aufrufe nutzen eine Leerlauf-Frist, die Fortschrittsmeldungen
in `src/mcp/client.rs` erneuern. Das eingebaute Routing liefert Abbruch, umhüllt aber nicht automatisch jeden Handler mit
diesem Server-Timeout. Externe Aufrufe haben außerdem eine absolute Obergrenze vom Zwanzigfachen des Leerlauf-Timeouts. Beide
pausieren, während der Nutzer eine Elicitation für den Aufruf beantwortet (siehe unten). Ein eingebautes Tool mit einer langen
Operation muss seine Frist selbst umsetzen und bei Ablauf einen weichen Fehler liefern; übernimm die Dauer aus der aufgelösten
Serverkonfiguration.

Dieser Wrapper ist ein vollständiges Beispiel um den Handler oben; rufe ihn aus dem Ausführungsarm auf, wenn du diese Richtlinie
brauchst:

```rust
pub async fn execute_with_timeout(
    call: &crate::mcp::McpToolCall,
    config: &crate::config::Config,
) -> anyhow::Result<crate::mcp::McpToolResult> {
    use crate::mcp::McpToolResult;
    let Some(server) = config.get_server_config("text_metrics") else {
        return Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics is not configured".into(),
        ));
    };
    match tokio::time::timeout(
        std::time::Duration::from_secs(server.timeout_seconds()),
        execute_tool(call),
    ).await {
        Ok(result) => result,
        Err(_) => Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics timed out".into(),
        )),
    }
}
```

### Prüfung des Sitzungsbesitzes bei dynamischen Tools

Wenn du dynamische oder zur Laufzeit registrierte Tools hinzufügst (z. B. Tools aus dynamischen Servern), beachte, dass
`execute_tool_without_cancellation` (`src/mcp/mod.rs`) den Sitzungsbesitz durchsetzt: die globale Tool-Map kann Tools enthalten,
die andere Sitzungen registriert haben, in einem Sitzungskontext prüft es also, dass ein dynamisches Tool entweder in der
Konfiguration definiert ist oder zur aktuellen Sitzung gehört, und liefert sonst den Fehler „belongs to another session“.
Statische eingebaute Tools (`recall`, `tap`, `schedule` usw.) und projektlokale Tools unter dem synthetischen Server `local`
umgehen diese Prüfung.

### Erfassung des Server-stderr

Bei stdio-Servern leeren Hintergrund-Leser die stderr-Zeilen in eine private Map `SERVER_STDERR`
(`Arc<RwLock<HashMap<String, StderrBuffer>>>` in `src/mcp/process.rs`), und sie erscheinen in der Initialisierungsdiagnose. Einen
öffentlichen Zugriff `get_server_stderr` gibt es nicht.

### Fortschritt der Initialisierung

Um den Initialisierungsfortschritt in die Oberfläche zu bringen, übergib einen Callback an
`initialize_servers_for_role_with_callback(config, Some(&callback))` (`src/mcp/mod.rs`). Er erhält vor der Initialisierung
`McpInitProgress::Starting { servers }` und, sobald jeder externe Server fertig ist,
`McpInitProgress::Completed { server, success, function_count }`. Eingebaute brauchen keinen Prozessstart. Zum Beispiel in einer
async-Funktion, die `anyhow::Result<()>` zurückgibt:

```rust
let callback = |progress: crate::mcp::McpInitProgress| {
    crate::log_debug!("MCP initialization: {:?}", progress);
};
crate::mcp::initialize_servers_for_role_with_callback(config, Some(&callback)).await?;
```

### Sitzungskontext für externe Server

Externe Server erhalten die aufrufende Sitzung in `capabilities.experimental.session` (`build_client_info` in
`src/mcp/client.rs`). Moderne Verbindungen (2026-07-28) tragen sie in `_meta` jeder Anfrage; alte Verbindungen tragen sie
einmal in `initialize`. Eine Verbindung zu einem Server teilen sich alle Sitzungen des Prozesses, jeder Tool-Aufruf und jedes
`tools/list` überschreibt daher den Wert vom Verbindungsaufbau mit dem Kontext der aufrufenden Sitzung.

Tool-Listen werden je Server gecacht (`FUNCTION_CACHE` in `src/mcp/server.rs`), bis der Server neu startet oder
`tools/list_changed` sendet. Eine Liste, die der Server mit `cacheScope: private` markiert, wird einmal je Sitzung geholt und in
`cleanup_session` verworfen; jede andere wird einmal geholt und von allen Sitzungen geteilt.

| Feld | Wert |
|-------|-------|
| `role` | Rollenname (`developer` für den Agenten `developer`) |
| `project` | `octolib::utils::path_to_id(workdir)`: 16 Hex-Zeichen, gehasht aus dem normalisierten Git-Remote oder ohne Remote aus dem kanonischen Pfad. Ein stabiler Schlüssel, nicht zur Anzeige |
| `session_id` | Sitzungs-ID von Octomind; außerhalb einer Sitzung leer |
| `workdir` | Das Ankerverzeichnis der Sitzung (absolut), nicht die aktuelle `workdir`-Überschreibung |
| `git` | Ob `workdir` selbst Wurzel eines Git-Repositorys ist (nicht ein übergeordnetes) |
| `shell` | Ob die Sitzung das Tool `shell` dieses Servers jetzt aufrufen darf (boolesch). `false`, wenn der Tool-Filter der Rolle für diesen Server `shell` weglässt. Biete Funktionen, die Befehle ausführen (den Parameter `check` von octofs bei Bearbeitungs-Tools), nur an, wenn es `true` ist. Eine alte Verbindung sendet den Wert vom Verbindungsaufbau |
| `context_epoch` | Generation des Modellkontexts der Sitzung (vorzeichenlose Ganzzahl, nur moderne Verbindungen). Sie ändert sich, wenn das Modell erhaltene Tool-Ergebnisse verliert: Komprimierung, Kürzen an Ort und Stelle, Umschreiben der Historie durch `/run`, per Abbruch verworfene Ergebnisse, (Neu-)Initialisierung der Sitzung. Werte wiederholen sich nie |
| `script` | `true` bei einem Tool-Aufruf aus einem Code-Modus-Skript (nur moderne Verbindungen). Das Modell sieht nur, was das Skript ausgibt, werte dieses Ergebnis also nicht als vom Modell gesehen |

Regeln für Server-Autoren:

- Löse den Kontext je Anfrage auf und schlüssle Sitzungszustand nach `session_id`. Wende ihn nie einmal je Verbindung an: die
  nächste Anfrage kann zu einer anderen Sitzung gehören.
- Nutze `project`, wenn ein opaker stabiler Schlüssel reicht. Für einen lesbaren Schlüssel (`github.com/org/repo` oder ohne
  Remote `local/<parent>/<dir>`) leite `octolib::utils::path_to_scope(workdir)` ab; beide Funktionen lesen dasselbe
  Git-Remote, die beiden Schlüssel benennen also immer dasselbe Projekt.
- Behandle ein fehlendes `experimental.session` als Client ohne Sitzungen (Claude Code, andere Hosts) und falle auf die eigene
  Wurzel des Servers zurück.
- Hängt die Tool-Liste von der Sitzung ab (Parameter oder erlaubte Werte je Sitzung verschieden), markiere das
  `tools/list`-Ergebnis mit `cacheScope: private`. Eine öffentliche Liste sieht jede Sitzung.
- Wird ein Ergebnis relativ zu früher Zurückgegebenem beantwortet (Delta-Ansichten von octofs: "unchanged since your last
  view"), halte diesen Zustand je `session_id` und verwirf ihn, wenn sich `context_epoch` ändert — das Modell hat ihn
  vielleicht nicht mehr. Ohne `context_epoch` (alte Verbindungen, andere Hosts) antworte nie relativ zu einem früheren Ergebnis.

Octobrain (Speicher-Scope aus `path_to_scope(workdir)`, private Tool-Liste mit den Repos der Sitzung), octofs
(Arbeitsverzeichnis und Ansichts-Cache je Sitzung) und octocode (Verzeichnis jeder Sitzung wie `mcp --auto` bedient) folgen
diesen Regeln.

### Elicitation

Auf ein `elicitation/create` eines externen Servers antwortet, wer für die Sitzung des Tool-Aufrufs antwortet
(`src/mcp/elicitation.rs`). Jeder Einstiegspunkt registriert diesen Beantworter mit `set_answerer`, weil er sich je
Einstiegspunkt und Client unterscheidet: die interaktive CLI registriert `Answerer::Terminal` (Fragen im Eingabefeld durch
`src/session/chat/elicitation.rs`); der WebSocket-Server lässt ihn dem Besitz der Ausgabe folgen (`SessionStream::set_owner` in
`src/websocket/stream.rs`): `Answerer::Client`, solange der Bind der besitzenden Verbindung `elicitation_v1` aufführte, sonst
keiner, und ohne lebenden Besitzer enden die offenen Fragen der Sitzung; der ACP-Agent registriert `Client`, wenn das
`initialize` des Clients `clientCapabilities.elicitation` angekündigt hat. Eine `Client`-Frage geht als
`ServerMessage::Elicitation` über den Benachrichtigungskanal der Sitzung (ACP übersetzt sie in sein eigenes
`elicitation/create`), wartet in einer Tabelle offener Fragen und wird über `resolve` beantwortet. `cleanup_session` löst die
offenen Fragen einer Sitzung als `cancel` auf; Sitzungen ohne Beantworter lehnen ab.

Das Zuordnen einer Frage zu ihrer Sitzung (`calls_awaiting_elicitation` in `src/mcp/client.rs`) nutzt `IN_FLIGHT_CALLS`, das
Register laufender `tools/call`-Runden, geschlüsselt nach Server und Anfrage-ID:

- **Server 2026-07-28** liefern die Frage als `input_required`-Runde des Aufrufs selbst, sie wird also in Task und Sitzung des
  Aufrufs beantwortet (`fulfill_input_requests`), zwischen den Runden, ohne laufenden Runden-Timer.
- **Ältere Server über Streamable HTTP** schieben sie in den Antwortstrom ihres Aufrufs; rmcp versieht sie mit der Anfrage-ID
  dieses Aufrufs (`InboundStreamOrigin::OutboundRequest`).
- **Ältere Server über stdio** tragen keine Zuordnung (SEP-2260 definiert dafür kein Feld im Protokoll): die Frage wird nur
  zugeordnet, wenn alle laufenden Aufrufe auf diesem Server zu einer Sitzung gehören, sonst abgelehnt.

Ein Aufruf innerhalb von `with_non_interactive` (ein abgekoppelter MCP-Task) fragt nie jemanden. Solange eine Frage offen
ist, pausiert der Zähler `awaiting_user` ihres Aufrufs sowohl die Leerlauf-Frist als auch die absolute Grenze; endet die Runde,
zieht ihr `ended`-Token die Frage zurück, selbst wenn der Server sie nie abbricht. Fähigkeiten folgen derselben Regel:
Fähigkeiten je Anfrage bieten `elicitation` nur, wenn die aufrufende Sitzung einen Beantworter hat; ein alter Handshake, der für
die ganze geteilte Verbindung spricht, bietet sie, wenn der Prozess `accept_elicitations` aufruft (interaktive CLI,
`octomind server`, `octomind acp`). Alten Servern wird Protokoll 2025-11-25 angeboten.

## Siehe auch

- [Architektur](02-architecture.de.md)
- [Aus dem Quellcode bauen](01-building-from-source.de.md)
- [MCP-Tools](../usage/07-mcp-tools.de.md)
- [Lokale Tools](../usage/17-local-tools.de.md)
- [Konfigurationsreferenz](../reference/03-config-reference.de.md)
