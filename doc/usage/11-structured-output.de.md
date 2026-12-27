# Strukturierte Ausgabe: JSON Schema und JSONL für LLM-Antworten

Verarbeite die Sitzungsaktivität von Octomind als JSONL und fordere Modellantworten nach einem JSON Schema in maschinenlesbarer Form an.
Diese Anleitung ist für Skripte und Clients.

Die beiden Optionen tun Verschiedenes: `--format jsonl` gibt als JSON-Ereignisse aus, was die Sitzung tut; `--schema` verlangt
vom Modell eine Antwort in der Form deines JSON Schema. WebSocket und ACP zeigen Aktivität über ihre eigenen Protokolle.

## Mit JSONL loslegen

Der Befehl `run` nimmt `--format` mit zwei Werten:

- `plain` — für Menschen formatierte Terminalausgabe (Standard).
- `jsonl` — ein JSON-Objekt je Zeile (JSON Lines) auf stdout.

Jeder andere Wert wird vor dem Sitzungsstart vom Argumentparser abgelehnt.

`--format jsonl` schaltet Octomind in den nicht-interaktiven Modus: es liest den Prompt von **stdin** und streamt die Sitzung als JSONL.

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

Ohne Tag gilt der konfigurierte Standard (ausgeliefert `assistant`):

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

Hinweise:

- Unter den sitzungsbedienenden Unterbefehlen gehört `--format` zu `run`; `server` und `acp` nutzen ihre Protokolle. Der eigene Befehl `workflow`
  akzeptiert `--format` ebenfalls, wobei nur `jsonl` stdout-Ereignisse erzeugt.
- Bei gewöhnlichen einmaligen Läufen verlangt `--format` gepiptes stdin. Ohne `--format` startet auch umgeleitetes stdin einen nicht-interaktiven Lauf
  mit reiner Ausgabe. Eine leere Pipe wird abgelehnt. `--format jsonl --daemon` kann ohne ersten Prompt starten, wenn stdin ein Terminal ist.
- Der Standard ist `assistant` (ein Tap-Agent des eingebauten Standard-Taps `muvon/tap`); die Standardkonfiguration liefert auch die lokalen Rollen
  `task_refiner`, `task_researcher` und `reduce`. (Alle Flags stehen in der [CLI-Referenz](../reference/01-cli-reference.de.md), Namen unter
  [Rollen](06-roles.de.md).)

## Was der JSONL-Strom enthält

Jede Zeile enthält ein JSON-Objekt. Sitzungsereignisse verwenden `type`. Ein per Pipe übergebener Slash-Befehl
kann stattdessen ein Ergebnis mit `command_type` auf oberster Ebene liefern. Die Tabelle zeigt die
Sitzungsereignisse.

| `type` | Bedeutung | Wichtige Felder |
|--------|---------|-----------|
| `assistant` | Antworttext des Assistant | `content`, `session_id` |
| `thinking` | Denk- bzw. Reasoning-Inhalt des Modells (getrennt von der Antwort) | `content`, `session_id` |
| `tool_use` | Der Agent ruft gleich ein Tool auf | `tool`, `tool_id`, `server`, `params`, `session_id` |
| `tool_result` | Ergebnis eines Tool-Aufrufs | `tool`, `tool_id`, `server`, `content`, `success`, `session_id` |
| `cost` | Token- und Kostenabrechnung | `session_tokens`, `session_cost`, `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`, `session_id` |
| `status` | Nicht kritische Statusmeldungen oder Hinweise | `message`, `session_id?`, `data?` |
| `error` | Fehlermeldung | `message`, `request_id?` |
| `retry` | Ein fehlgeschlagener Modellaufruf wird gleich wiederholt; der Zug ist nicht vorbei | `purpose`, `provider`, `model`, `attempt`, `max_retries`, `delay_ms`, `reason`, `message`, `session_id?` |
| `mcp_notification` | Von einem MCP-Server weitergereichte Meldung | `server`, `method`, `params`, `tool_id?` |
| `skill` | Ereignis im Skill-Lebenszyklus (`activate` / `use` / `forget`) | `action`, `name`, `trigger?`, `session_id` |
| `evolution` | Ereignis im Lebenszyklus erzeugten Verhaltens | `action`, `id`, `name`, `kind`, `state`, `scope`, `session_id` |
| `injected` | Eine nicht vom Nutzer stammende, in die Schleife eingefügte Nachricht (Zeitplan, Monitor, Hintergrundagent bzw. -job, Tap-Lauf, Skill, Webhook, Guardrail, …) | `source_kind`, `source_label`, `content`, `session_id` |

`session_cost` ist immer eine Zahl. Eine Anfrage, deren Preis unbekannt ist, zählt als `0`, und das Ereignis trägt dann
`unpriced: true`.

Der WebSocket-Transport sendet zusätzlich `ack` für einen gültigen Client-Frame, mit Anfragekorrelation und Sitzungskennungen. Ein gepipter
`run --format jsonl` hat keinen eingehenden WebSocket-Frame zu bestätigen.

Beispielereignisse eines `jsonl`-Laufs (ein Objekt je physischer Zeile):

```jsonl
{"type":"status","message":"Session created: my-session","session_id":"my-session"}
{"type":"tool_use","tool":"mcp","tool_id":"call_abc","server":"runtime","params":{"action":"list"},"session_id":"my-session"}
{"type":"tool_result","tool":"mcp","tool_id":"call_abc","server":"runtime","content":"No MCP servers configured or registered.","success":true,"session_id":"my-session"}
{"type":"assistant","content":"No additional MCP servers were found.","session_id":"my-session"}
{"type":"cost","session_tokens":1234,"session_cost":0.0,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":30,"cache_write_tokens":4,"reasoning_tokens":0,"session_id":"my-session"}
```

Um jede Assistant-Nachricht zu streamen, filtere mit `jq` (getrennt installieren):

```bash
echo "Summarize recent changes" | octomind run --format jsonl \
  | jq -r 'select(.type == "assistant") | .content'
```

Nur die letzte Assistant-Nachricht eines abgeschlossenen Laufs: sammle die Ereignisse und wähle die letzte:

```bash
printf '%s\n' 'Summarize recent changes' | octomind run --format jsonl \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content // empty'
```

Das wartet auf EOF, nutze also für Daemon-Sitzungen den Streaming-Filter. Prüfe den Exit-Status des Erzeugers und etwaige `error`-Ereignisse;
Fehler vor der Sitzungsinitialisierung können auf stderr erscheinen.

### Slash-Befehle per Pipe

Werte beide Felder aus, um die Zeilen zuzuordnen. Bei einer neuen Sitzung `notes` mit einer Modellanfrage gibt
dieses Beispiel `assistant`, `cost`, `cost` und danach `list` und `effort` aus.

```bash
echo 'hello' | octomind run --format jsonl --name notes > notes.jsonl
jq -r '.type // .command_type' notes.jsonl
echo '/list' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
echo '/effort' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
```

Beide Befehle enden nach der Ausgabe ihres Ergebnisses. Warte also nicht auf ein abschließendes `cost`-Ereignis.
Über WebSocket stehen Befehlsergebnisse in `status.data`. Hier ein Auszug aus den CLI-Ergebnissen:

```jsonl
{"command_type":"list","sessions":[{"name":"notes"}],"total_sessions":1}
{"command_type":"effort","new_effort":"medium","changed":false}
```

### Gesamtkosten der Sitzung ablesen

Ein einmaliger Lauf kann beim Beenden ein weiteres `cost`-Ereignis ausgeben. Lies die Datei bis zum Ende und nimm
für jede `session_id` den letzten Wert von `session_cost`. Addiere die Zwischenstände nicht. Für die eine Sitzung
oben genügt dieser Filter:

```bash
jq -s 'map(select(.type == "cost")) | last.session_cost // empty' notes.jsonl
```

Kostet die Anfrage 0,01 USD, bedeuten zwei Zwischenstände von `0.01` weiterhin insgesamt 0,01 USD. Ziehe nach
`--resume` den bisherigen Gesamtbetrag ab, um die Kosten des neuen Zugs zu schätzen (`0.02 - 0.01 = 0.01` USD).

## Schema-Durchsetzung (`--schema`)

Speichere dieses Schema als `todos.schema.json`:

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["todos"],
  "properties": {
    "todos": {"type": "array", "items": {"type": "string"}}
  }
}
```

Übergib die Datei an `octomind run`, um Antworten in dieser Form zu verlangen:

```bash
printf '%s\n' 'List three follow-up tasks for a completed deployment' | octomind run --format jsonl --schema todos.schema.json
```

- Das Schema hängt im ganzen Prozess an den Modellanfragen, auch bei Folgeanfragen nach Tools und Daemon-Zügen. Aktivitätsereignisse behalten ihre
  äußere Form; der String `assistant.content` trägt die Antwort des Modells.
- Der Anbieter deines Modells muss Unterstützung für strukturierte Ausgabe melden, sonst scheitert der Lauf beim Start. Diese
  Meldung kommt aus der Anbieterbibliothek, mit der Octomind gebaut ist; sie garantiert nicht, dass jede Route das Schema
  durchsetzt.
- Wie `--model` ist das Schema eine **Laufzeit-Überschreibung** — es wird nicht mit der Sitzung gespeichert, gib es beim Fortsetzen erneut an.
- Die Datei muss als JSON parsen und ein Objekt als Wurzel haben; Octomind kompiliert nicht das ganze Schema beim Laden. Ein fertiges Beispiel liegt
  unter [`config-templates/todos.schema.json`](../../config-templates/todos.schema.json).
- `--schema` gibt es nur bei `octomind run` — die Sitzungsstartnachrichten von WebSocket und ACP nehmen kein Schema an.

Eine gelungene schemagerechte Antwort ist trotzdem als Ereignis verpackt:

```json
{"type":"assistant","content":"{\"todos\":[\"Check logs\",\"Verify health\",\"Record the release\"]}","session_id":"deployment"}
```

Dekodiere die Antwort getrennt von ihrem Ereignisumschlag:

```bash
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content | fromjson'
```

Gib beim Fortsetzen das Schema erneut an:

```bash
printf '%s\n' 'List remaining tasks' | octomind run --name deployment --format jsonl --schema todos.schema.json
```

Prüfe Antworten in deiner eigenen Anwendung gegen dein Schema. Die Prüfung beim Start und das JSON-Parsen garantieren nicht,
dass jede Antwort das Schema erfüllt.

Die Komprimierung prüft das getrennt: sagt der Anbieter, dass er Schemas für das Modell durchsetzt, sendet die Komprimierung ein
striktes JSON-Schema; sonst verlangt sie XML und parst es lokal. Zur Konfiguration siehe [Kontextkomprimierung](08-compression.de.md).

## Bidirektionale Clients

Starte eine der Servervarianten für einen Client, der weitere Züge senden muss:

```bash
octomind server --host 127.0.0.1 --port 8080
```

Oder lass einen ACP-Client dies starten:

```bash
octomind acp
```

WebSocket nutzt dieselbe Ereignisfamilie wie JSONL. Sende einen Sitzungsframe, warte auf seinen Status und sende dann eine Nutzernachricht:

```jsonl
{"type":"session","request_id":"create-1","session_id":"deployment"}
{"type":"message","request_id":"turn-1","session_id":"deployment","content":"Summarize the deployment status"}
```

Ein `ack` bestätigt die Annahme eines gültigen Frames, nicht den Abschluss seiner Arbeit. Nutze `request_id` zur Zuordnung von Bestätigung und Fehler
und `session_id` für Sitzungsereignisse. Browser-Verbindungen brauchen ein passendes `--allow-origin`:

```bash
octomind server --allow-origin http://localhost:3000
```

ACP bildet Aktivität auf native Sitzungsupdates ab und unterstützt `_octomind/command`-Anfragen. Eine vollständige Befehlsnutzlast steht unter
[Editor-Integration](12-editor-integration.de.md). Keiner der Transporte nimmt beim Anlegen der Sitzung ein Schema an.

## Häufige Fragen

**Warum ist die Antwort noch ein String?** `--schema` formt die Antwort in `assistant.content`; parse diesen String als JSON. Der Ereignisumschlag
bleibt unverändert.

**Warum lehnt der Start mein Schema ab?** Prüfe, dass die Datei lesbar, gültiges JSON und auf oberster Ebene ein Objekt ist. Meldet das Modell keine
Unterstützung strukturierter Ausgabe, wähle per `--model` ein passendes.

**Warum wirkte eine Pipeline erfolgreich, obwohl Octomind scheiterte?** Aktiviere in Bash `pipefail`, damit ein nachgelagerter Filter den
scheiternden Erzeuger nicht verdeckt:

```bash
set -o pipefail
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -c 'select(.type == "assistant")'
```

## Quellenverweise

- [CLI und stdin](../../src/commands/run.rs)
- [Ereignisnutzlasten](../../src/protocol.rs)
- [Laden des Schemas und Fähigkeitsschranke](../../src/session/completion.rs)
- [JSON/XML-Wahl der Komprimierung](../../src/session/chat/conversation_compression/ai.rs)

## Siehe auch

- [CLI-Referenz](../reference/01-cli-reference.de.md)
- [Workflows](09-workflows.de.md)
- [Kontextkomprimierung](08-compression.de.md)
- [Editor-Integration](12-editor-integration.de.md)
- [WebSocket-Server](../integration/01-websocket-server.de.md)
