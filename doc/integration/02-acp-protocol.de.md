# ACP-Protokoll: Octomind als Agent-Client-Protocol-Agent betreiben

Das Agent Client Protocol (ACP) lässt Octomind als JSON-RPC-Sub-Agent über stdio laufen, für Editor-Integration und Delegation
zwischen Agenten.

Auf dieser Seite ist Octomind der Agent, den ein anderes Programm ausführt. Die andere Richtung, bei der Octomind für deine App Claude Code,
Codex und andere Programme ausführt, steht unter [Fremde Engines](06-outside-engines.de.md).

ACP bietet:

- Kommunikation über JSON-RPC auf stdio
- Tool-Ausführung mit gestreamten Ergebnissen
- Unterstützung für Slash-Befehle (angekündigte Menge) plus eine programmatische Methode für [Erweiterungsbefehle](#erweiterungsbefehle)
- Einschleusen von MCP-Servern durch den Host (Stdio/HTTP)
- Verwaltung des Sitzungslebenszyklus
- Separate Meldung von [Kosten- und Token-Nutzung](#seitenkanal-für-kosten-und-token-nutzung) über `_meta`

## Einen ACP-Agenten starten

```bash
octomind acp --name editor-session
```

| Flag | Beschreibung |
|------|-------------|
| `TAG` | Agenten- oder Rollenname. Weglassen für `default` (ausgelieferter Wert `assistant`). |
| `--readonly` | Nur Tools anbieten und ausführen, deren MCP-Annotation `readOnlyHint` wahr ist; ein Tool ohne Hinweis gilt als verändernd. Eine Nur-Lese-Sitzung kann nicht delegieren. Der Modus ist für die Sitzung fest und wird beim Fortsetzen wiederhergestellt. |
| `--name`, `-n` | Bevorzugter Sitzungsname für das nächste `new_session` |
| `--resume`, `-r` | Bei `new_session` eine bestimmte Sitzung per Name fortsetzen |
| `--resume-recent` | Bei `new_session` die jüngste Sitzung für das CWD fortsetzen |
| `--model`, `-m` | Das Modell für alle Sitzungen überschreiben |
| `--effort` | Reasoning-Effort für alle Sitzungen überschreiben: `none`, `low`, `medium`, `high`, `xhigh` oder `max` |
| `--sandbox` | Schreibzugriffe auf das aktuelle Arbeitsverzeichnis und wenige andere Pfade wie `~/.local/share`, `~/.npm` und Temp-Ordner beschränken |

Der Agent liest JSON-RPC-Nachrichten von stdin und schreibt Antworten auf stdout. Die initialisierte ACP-Laufzeit schickt
Diagnosen in Dateien im Datenverzeichnis:

| Datei | Inhalt |
|------|----------|
| `acp-debug.log` | Tracing-Ausgabe der ACP-Sitzung (gesteuert durch `RUST_LOG` bzw. die Konfiguration `log_level`) |
| `acp-errors.jsonl` | Strukturiertes JSONL-Fehlerziel für programmatische Analyse von Protokollfehlern |
| `acp-init-errors.log` | Fallback für Fehlschläge, die *vor* dem Logging passieren (Initialisierung von Tracing bzw. Fehlerziel). Direkt ohne Formatierung geschrieben. |

Das Datenverzeichnis ist `OCTOMIND_DATA_DIR` oder `~/.local/share/octomind` auf macOS/Linux und `%LOCALAPPDATA%/octomind` unter
Windows; die Dateien oben liegen in seinem Verzeichnis `logs/`. Halte stdout ausschließlich für JSON-RPC frei. Erfasse stderr
separat, weil CLI- bzw. Bootstrap-Fehler dorthin schreiben können, bevor das ACP-Logging beginnt.

```bash
RUST_LOG=debug octomind acp --name editor-session 2>acp-startup.log
```

Unter Unix stelle sicher, dass der laufende Prozess Octomind 0.80.2 oder neuer ist; ältere Versionen können bei SIGHUP enden.
Sende dann nach dem Speichern der Konfiguration `kill -HUP <pid>` an den ACP-Prozess. Die stdio-Verbindung bleibt offen, laufende
Arbeit geht weiter. Neue Sitzungen und der nächste Zug nutzen die übernommenen Änderungen. Eine bestehende Sitzung bekommt ein
Agenten-Thought-Update, wenn sie das [Neuladen](../usage/03-configuration.de.md#einen-laufenden-prozess-neu-laden-unix) anwendet; prüfe das
ACP-Log auf abgelehntes Neuladen.

> Der WebSocket-Server und der ACP-Agent gehen von denselben internen Ereignissen aus, Tool-Aufrufe tragen also dieselben
> Informationen. ACP sendet sie als `session/update`-Benachrichtigungen. Die Ereignisse stehen unter
> [WebSocket-Server](01-websocket-server.de.md).

Setze zum Beispiel eine benannte Sitzung fort und überschreibe ihr Modell:

```bash
octomind acp assistant --resume editor-session --model octohub:auto
```

Oder setze die jüngste Sitzung für das vom Host gelieferte Verzeichnis fort:

```bash
octomind acp --resume-recent --sandbox
```

## Einschleusen von MCP-Servern

Hosts können beim Anlegen einer Sitzung (`session/new` oder `session/load`) zusätzliche MCP-Server einschleusen. Sie stehen der
Sitzung neben ihren konfigurierten Servern zur Verfügung, Editoren können der KI so projektspezifische Tools liefern (z. B.
Sprachserver, Projektdatenbanken).

Semantik des Einschleusens:

- **Transporte**: `Stdio`- und `HTTP`-Server werden angenommen (Timeout fest auf 30s, leerer Tool-Filter je Server;
  Rollen-Tool-Filter gelten weiter). `SSE` und unbekannte Transporte werden still mit einer Logzeile übersprungen.

- **Pro Sitzung**: das Einschleusen ändert weder deine Konfigurationsdatei noch die Basiskonfiguration. MCP-Prozesse und
  Tool-Register bleiben im Agentenprozess geteilt, Zugangsdaten oder Prozesse werden dadurch also nicht getrennt.

- **Nach Name entdoppelt**: ein Server, dessen Name schon da ist, wird nicht erneut hinzugefügt.
- **Ignorierte Felder**: eingeschleustes Stdio-`env` und HTTP-`headers` werden nicht in die Serverkonfiguration von Octomind
  kopiert. Richte Zugangsdaten stattdessen in der Umgebung des Agenten oder im konfigurierten MCP-Server ein.

Für einen vorhandenen lokal lauschenden HTTP-MCP-Server lautet die Nutzlast beim Anlegen:

```json
{"jsonrpc":"2.0","id":9,"method":"session/new","params":{"cwd":"/tmp","mcpServers":[{"type":"http","name":"project-tools","url":"http://127.0.0.1:9000/mcp","headers":[]}]}}
```

## Protokollablauf

Bei jedem Schritt steht, wer handelt — **(host)** = der Editor bzw. Eltern-Client, **(agent)** = Octomind.

1. **(host)** Startet `octomind acp [TAG]` als Unterprozess.
2. **(host → agent)** `initialize`: der Host sendet seine Fähigkeiten; der Agent antwortet mit `ProtocolVersion::LATEST`, seinen
  Fähigkeiten, seiner Identität und einer Erweiterungsmarke `octomind.dev` (siehe [Agentenfähigkeiten](#agentenfähigkeiten)).

3. **(host → agent)** `authenticate`: nur nötig, wenn ein Prompt mit `auth_required` (`-32000`) scheitert. Das passiert, wenn das
  Sitzungsmodell `octohub:*` ist, `OCTOHUB_API_KEY` nicht gesetzt ist und `OCTOHUB_API_URL` nicht auf einen selbst gehosteten Hub
  zeigt. Sitzungen öffnen sich und Slash-Befehle laufen auch abgemeldet; nur an ein Modell gerichtete Prompts werden abgelehnt.
  `initialize` kündigt eine Methode an, `octomind-login`; `authenticate` damit öffnet den Browser für den Device-Flow von
  `octomind login` und kehrt zurück, sobald der Code bestätigt ist. Andere Anbieter nehmen Zugangsdaten aus Umgebung bzw.
  Konfiguration des Agenten.

4. **(host → agent)** Sitzung anlegen: `session/new` startet eine neue Sitzung; `session/load` setzt eine bestimmte Sitzungs-ID von
  der Disk fort. Zum Unterschied siehe [Details zum Anlegen](02-acp-protocol.de.md).

5. **(host ↔ agent)** Nachrichtenaustausch: der Host sendet `session/prompt`; der Agent streamt Antworten als
  `session/update`-Benachrichtigungen.

6. **(agent → host)** Tool-Ausführung: der Agent meldet Tool-Aufrufe als `ToolCall`-Updates und streamt die Ergebnisse als
  `ToolCallUpdate`.

7. **(host → agent)** Abbruch: der Host sendet `session/cancel`; der laufende Prompt liefert `StopReason::Cancelled`.
8. **(host)** Herunterfahren: schließe stdin nach deiner letzten Anfrage. Der Agent wartet auf endliche Hintergrundarbeit und daraus
  folgende Inbox-Züge, bevor er stdout schließt und zurückkehrt. Lies stdout bis EOF. Einen eigenen Shutdown-RPC gibt es nicht.

### Beispiel für einen Nachrichtenaustausch

Nutze diesen Python-Client aus deinem Projektverzeichnis. Er startet den Agenten, wartet auf jede Antwort, gibt Updates aus und nutzt
die zurückgegebene Sitzungs-ID. Jede Zeile trägt ein UTF-8-JSON-Objekt. Halte stdin offen, bis die ausstehenden Antworten da sind.

```python
import json
import os
import subprocess

agent = subprocess.Popen(
    ["octomind", "acp", "--name", "editor-session"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8", bufsize=1,
)

def request(number, method, params):
    agent.stdin.write(json.dumps({
        "jsonrpc": "2.0", "id": number, "method": method, "params": params
    }) + "\n")
    agent.stdin.flush()
    for line in agent.stdout:
        message = json.loads(line)
        if message.get("id") == number:
            if "error" in message:
                raise RuntimeError(message["error"])
            return message["result"]
        print(json.dumps(message))
    raise RuntimeError("ACP closed before replying")

try:
    request(1, "initialize", {"protocolVersion": 1, "clientCapabilities": {}})
    session = request(2, "session/new", {"cwd": os.getcwd(), "mcpServers": []})
    session_id = session["sessionId"]
    print(request(3, "session/prompt", {
        "sessionId": session_id,
        "prompt": [{"type": "text", "text": "Explain src/main.rs"}],
    }))
finally:
    agent.stdin.close()
    for line in agent.stdout:
        print(line, end="")
    agent.wait()
```

Ersetze in den folgenden Nutzlast-Beispielen `editor-session` durch die `sessionId` aus der Anlege-Anfrage deines Hosts. Zum
Fortsetzen dieser gespeicherten Sitzung sende:

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"editor-session","cwd":"/tmp","mcpServers":[]}}
```

Setze `cwd` auf das absolute Projektverzeichnis, das die Sitzung nutzen soll.

### Seitenkanal für Kosten und Token-Nutzung

Die Standard-ACP-Variante `UsageUpdate` wird nicht genutzt. Token- und Kostennutzung kommt stattdessen separat als
Benachrichtigung `SessionInfoUpdate` mit einem Objekt `octomind.usage` in deren `_meta`:

```json
{"jsonrpc":"2.0","method":"session/update",
 "params":{"sessionId":"editor-session",
   "update":{"sessionUpdate":"session_info_update"},
   "_meta":{"octomind.usage":{
     "session_tokens": 12000,
     "session_cost": 0.0,
     "input_tokens": 9000,
     "output_tokens": 3000,
     "cache_read_tokens": 0,
     "cache_write_tokens": 0,
     "reasoning_tokens": 0,
     "unpriced": false
   }}}}
```

`session_cost` zählt die Anfragen, deren Preis bekannt ist. Das Objekt trägt außerdem `"unpriced": true`, wenn der Preis einer Anfrage
unbekannt ist, damit ein übergeordneter Agent weiß, dass der Betrag unvollständig ist.

Nach einem normalen KI-Prompt sendet der Agent außerdem Benachrichtigungs-Metadaten:

```json
{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"editor-session","update":{"sessionUpdate":"session_info_update"},"_meta":{"octomind.verified":false,"octomind.pending_work":false}}}
```

`octomind.verified` ist nur wahr, wenn ein Plugin die Arbeit am Ende seines letzten Zuges als verifiziert gemeldet hat; ohne
Plugin ist es falsch, und bei Plugins ohne Urteil fehlt es. Es ist kein Beweis, dass jede Anforderung der Aufgabe erfüllt ist.
`octomind.pending_work` zeigt ausstehende asynchrone Arbeit an und steht auch im `_meta` des erfolgreichen Prompt-Ergebnisses;
`end_turn` allein heißt nicht, dass die Hintergrundarbeit fertig ist. Der Inbox-Monitor sendet das Feld auch, nachdem er seine
Arbeit geleert hat, ein Client mit offener Eingabe kann also beobachten, wann die Hintergrundarbeit ruht.

Clients, die ACP-`_meta` bewahren, können diese Erweiterung lesen; Clients, die `_meta` verwerfen, erhalten trotzdem die normalen
Sitzungsupdates, aber nicht diese Nutzungsdaten.

Das `_meta`-Objekt `octomind.evolution` ist noch für Änderungen im Lebenszyklus begründeten Verhaltens definiert, mit den Feldern
action/id/name/kind/state/scope, aber der aktuelle octomind-Code erzeugt diese Ereignisse nicht.

### Sitzung anlegen: `new_session` und `load_session` im Vergleich

Beide Aufrufe betreiben die Sitzung im Ausgabemodus `websocket`, führen vom Client eingeschleuste MCP-Server zusammen (siehe
[Einschleusen von MCP-Servern](#einschleusen-von-mcp-servern)) und starten einen [Inbox-Monitor im Hintergrund](#inbox-monitor-im-hintergrund).
Sie unterscheiden sich darin, wie sie die Sitzung wählen:

- **`session/new`** legt eine neue Sitzung an und verbraucht beim **ersten** Aufruf die einmaligen CLI-Überschreibungen `--name` /
  `--resume` / `--resume-recent`. Danach fallen sie auf die Standards zurück; spätere `session/new`-Aufrufe ignorieren sie.

- **`session/load`** setzt immer die vom Client gelieferte Sitzungs-ID fort, von der Disk gelesen. Die einmaligen Überschreibungen
  rührt es nicht an.

Der Wert von `--model` gilt für **jede** Sitzung, die während der Lebensdauer des Agenten angelegt oder geladen wird.

### Prompt-Inhalt

Die Inhaltsblöcke von `session/prompt` werden so abgebildet:

- **Text**-Blöcke und Ressourcentext werden in ihrer ursprünglichen Reihenfolge mit Zeilenumbrüchen zusammengefügt.
- **Eingebettete Textressourcen** (auch per @ erwähnte Dateien aus dem Editor) werden zu umzäunten Blöcken mit ihrer URI.
- **Ressourcen-Links** mit lokalen `file://`-URIs werden nur als UTF-8-Text gelesen, wenn ihr kanonischer Pfad im
  Arbeitsverzeichnis der Sitzung liegt. Traversal und Symlinks außerhalb werden abgelehnt. Nicht unterstützte URIs, fehlende
  Dateien, Verzeichnisse und ungültiges UTF-8 erzeugen eine kurze Notiz im Prompt, statt still zu verschwinden.
- **Image**-Blöcke werden alle als Inline-Base64-Bildanhänge angehängt (mit dem `mimeType` jedes Blocks).
- **Resource**-Blöcke mit Blob-Ressource und MIME-Typ `video/*` werden als Video angehängt (ACP hat keinen nativen Videoblock).
  Alle Videos bleiben in Reihenfolge. Audio und andere Blob-Ressourcen werden ignoriert.

Eingebetteter und verlinkter Text teilen ein Budget je Prompt: `mcp_response_tokens_threshold`, dieselbe Token-Grenze wie für jedes
Tool-Ergebnis (Standard `20000`; `0` schaltet sie ab). Text über dem Budget wird mit einem Hinweis gekürzt, und Dateilesen endet am
restlichen Budget. Gewöhnliche Textblöcke und Medienanhänge werden nicht gekürzt.

Um ein echtes lokales Bild oder Video anzuhängen, rücke diesen Code in den `try`-Block des Python-Clients vor `finally` ein (wähle
ein Modell, das die Modalität unterstützt):

```python
import base64
from pathlib import Path

image_data = base64.b64encode(Path("screenshot.png").read_bytes()).decode("ascii")
print(request(6, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Describe this screenshot"},
        {"type": "image", "mimeType": "image/png", "data": image_data},
    ],
}))
video_data = base64.b64encode(Path("clip.mp4").read_bytes()).decode("ascii")
print(request(7, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Summarize this clip"},
        {"type": "resource", "resource": {
            "uri": "file:///tmp/clip.mp4", "mimeType": "video/mp4", "blob": video_data,
        }},
    ],
}))
```

Prompts nur aus Ressourcen werden normal verarbeitet. Hat der Prompt keinen unterstützten Inhalt, liefert der Agent sofort
`StopReason::EndTurn`.

## Anwendungsfälle

### Editor-Integration

Startkonfigurationen für Editoren findest du unter [Editor-Integration](../usage/12-editor-integration.de.md).

> Hinweis zur Kompatibilität: Nutzungs- und Erweiterungsdaten kommen über ACP-`_meta`. Clients, die `_meta` weiterleiten, sehen sie;
> Clients, die es entfernen, funktionieren trotzdem, zeigen diese Felder aber nicht.

### Delegation an Agenten

Bei einem Tap-Lauf agiert Octomind als **ACP-Client**:

1. Bindet das gewählte Manifest an die neue Lauf-ID und startet einen ACP-Agenten mit dieser Bindung. Eine lokale Konfigurationsrolle kann das gewählte Manifest nicht ersetzen.
2. Sendet `initialize` (mit `protocolVersion: 1`) — `authenticate` wird **nicht** aufgerufen.
3. Sendet `session/new` mit leerer `mcpServers`-Liste.
4. Sendet `session/prompt` mit der Aufgabe als einem Textblock.
5. Sammelt jeden `agent_message_chunk`-Text ins Ergebnis und leitet `session/update`-Zwischenereignisse (Denken, Tool-Aufrufe,
  Tool-Ergebnisse) an das Benachrichtigungsziel des Elternprozesses weiter, sodass der Nutzer den Fortschritt des Sub-Agenten live
  sieht.

6. Wartet auf ausstehende asynchrone Arbeit, wenn `octomind.pending_work` wahr ist, und gibt dann den gesammelten Text zurück (und
  zeigt jeden Fehler von `session/prompt` statt einer leeren Zeichenkette).

`initialize` hat ein Timeout von 30 Sekunden: ein Agent antwortet, sobald er seine Rolle kennt. `session/new` hat keine feste
Grenze, weil es die MCP-Server der Rolle startet und jeder sein eigenes `timeout_seconds` hat; das Warten endet, wenn der Agent
antwortet, sich beendet oder der Lauf abgebrochen wird. Eigene ACP-Binaries müssen beide Anfragen beantworten, bevor sie die Aufgabe
erhalten.

Der Agent eines Tap-Laufs und eines `[[commands]]`-Eintrags, dessen `command` `octomind acp <role>` ist, läuft im eigenen Prozess der
Sitzung: auf einem eigenen Thread, mit denselben ACP-Nachrichten über eine In-Memory-Pipe statt stdio. Es startet kein Prozess, und
schon laufende MCP-Server werden wiederverwendet. Ein Kindprozess startet trotzdem, wenn er etwas sähe, das der Sitzungsprozess
nicht sieht:

- der Befehl nennt ein anderes Programm oder eine octomind-Binary unter anderem Dateinamen;
- der Agent ist sandboxed (`--sandbox` oder `sandbox = true` in seiner Konfiguration) oder mit `--resume-recent` gestartet;
- sein `workdir` ist nicht das Verzeichnis des Sitzungsprozesses, er würde also eine andere `.env` laden;
- seine Rolle konfiguriert einen MCP-Server, der unter gleichem Namen mit anderem Befehl, URL oder Umgebung schon im
  Sitzungsprozess läuft;
- unter demselben Sitzungsnamen wird schon ein anderer Agent im Sitzungsprozess bedient.

Ein so bedienter Agent schreibt sein Log nach `acp-debug.log` wie ein Agentenprozess und fragt nie im Terminal: ein fehlender Wert
`{{INPUT:KEY}}` lässt den Lauf mit Nennung des Schlüssels scheitern. Zwei Dinge unterscheiden sich vom Kindprozess. Ein vom Agent
gestarteter MCP-Server läuft, bis der Sitzungsprozess endet, ein späterer Lauf nutzt ihn also wieder. Und Release-Builds brechen bei
Panic ab, eine Panic im Agent beendet also auch den Sitzungsprozess.

Bei Tap-Agenten-Läufen reiht `tap(action="send", session="RUN_ID", prompt="...")` ein weiteres gewöhnliches `session/prompt` auf der
bestehenden Kindverbindung ein. Prompts laufen nacheinander in derselben Kindsitzung. Der Elternprozess hält die Eingabe offen,
solange ein Prompt oder Hintergrundarbeit aktiv ist, leert dann angenommene Prompts, bevor er die Eingabe schließt und die
kombinierte Antwort zurückgibt. Das `send`-Ergebnis bestätigt das Einreihen, nicht den Abschluss.

## Inbox-Monitor im Hintergrund

ACP-Sitzungen starten automatisch eine Hintergrundaufgabe, die Zeitpläne und die Sitzungs-Inbox nach intern eingereihten Nachrichten
überwacht, etwa geplante Arbeit, Hintergrund-Agenten, Tap-Läufe, Skills, Monitore, abgekoppelte Jobs und Guardrail-Feedback. ACP
startet weder `octomind send` noch die Webhook-Listener von `octomind run`. Kommt eine Nachricht an:

1. Der Monitor erwirbt die Sitzung (über eine Sperre je Sitzung, er kollidiert also nie mit einem gleichzeitigen Nutzerprompt).
2. Er zeigt die eingefügte Nachricht dem Client als `UserMessageChunk` mit Quellenlabel, z. B. `[schedule abc12345] run the test
  suite`.

3. Er verarbeitet die Nachricht durch die volle KI-Pipeline (Tool-Aufrufe, Streaming usw.).
4. Er streamt die Antwort an den ACP-Client zurück.
5. Er gibt die Sitzung in den Pool zurück.

Auch der Prompt-Pfad zeigt eingereihte Inbox-Arbeit als Nutzer-Chunks mit Quellenlabel vor dem neuen Prompt.

Der Monitor pollt nicht. Er reiht fällige Einträge und Leerlauf-Einträge ein und wartet dann auf den nächsten Zeitplan-Timer oder
eine neue Inbox-Nachricht. Er endet, wenn die Sitzung zerstört wird.

## MCP-Elicitation

Fragt ein MCP-Server mitten im Tool-Aufruf den Nutzer, leitet Octomind das als ACP-Anfrage `elicitation/create` an den Client weiter,
bezogen auf Sitzung und auslösenden Tool-Aufruf. Dafür muss der Client `clientCapabilities.elicitation` in `initialize` ankündigen: mit
der Fähigkeit `form` werden Formular-Anfragen weitergeleitet; URL-Anfragen brauchen zusätzlich die Fähigkeit `url`. Ohne die
Fähigkeit wird die Elicitation abgelehnt. Die Antwort `accept` (mit Inhalt), `decline` oder `cancel` des Clients geht unverändert an den
MCP-Server zurück.

## Erweiterungsbefehle

Neben den als Prompts gesendeten Slash-Befehlen kann ein Host Sitzungsbefehle programmatisch über die ACP-Erweiterungsmethode
`octomind/command` aufrufen.

> Das führende `_` ist in der übertragenen Nachricht Teil des Methodennamens. Der Agent vergleicht mit `_octomind/command`.

In der übertragenen Nachricht gehören der führende Unterstrich und ein führender Schrägstrich im Befehl dazu (anders als bei WebSocket-Befehlen):

```json
{"jsonrpc":"2.0","id":8,"method":"_octomind/command","params":{"session_id":"editor-session","command":"/mcp","args":["list"]}}
```

**Anfrage** (`CommandRequest`):

| Feld | Typ | Hinweise |
|-------|------|-------|
| `session_id` | string | Sitzung, in der der Befehl läuft |
| `command` | string | Auszuführender Befehl, z. B. `/info` |
| `args` | string[] | Optionale Argumente (Standard `[]`) |

**Antwort** (`CommandResponse`):

| Feld | Typ | Hinweise |
|-------|------|-------|
| `success` | bool | Ob der Befehl erfolgreich lief |
| `output` | JSON \| null | Strukturierte Befehlsausgabe, falls vorhanden |
| `error` | string \| null | Fehlermeldung, wenn `success` falsch ist |

Ein behandelter Befehl kann zum Beispiel zurückgeben:

```json
{"jsonrpc":"2.0","id":8,"result":{"success":true,"output":null,"error":null}}
```

Das Befehlsergebnis wird so auf die Antwort abgebildet:

| Befehlsergebnis | Antwort |
|----------------|----------|
| Behandelt | `success: true`, `output: null`, `error: null` |
| Behandelt mit Ausgabe | `success: true`, `output` = JSON des Befehls |
| Beenden oder ein Sitzungswechsel wie `/new` | `success: true`, `output` = `{ "action": "exit" }` |
| Als Nutzereingabe behandelt (unbekannter Befehl) | `success: false`, `error` = `"Unknown command: <command>"` |

`/done` über die Erweiterungsmethode komprimiert nur: nachfolgende `args` werden ignoriert. Sende `/done` in `session/prompt`,
wenn die nachfolgenden Anweisungen verarbeitet werden sollen. Andere Sitzungsbefehle wie `/status` funktionieren über beide Wege:

```json
{"jsonrpc":"2.0","id":10,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/status agents"}]}}
```

## Abbruch

Eine Benachrichtigung `session/cancel` weist die Zielsitzung an, die laufende Operation zu stoppen. Der offene Prompt liefert dann
`StopReason::Cancelled` statt `StopReason::EndTurn`. Der Agent läuft auf einem Thread, der Abbruch wirkt also erst, wenn die
laufende Operation das nächste Mal wartet (zum Beispiel auf das Netzwerk).

Sende den Abbruch ohne JSON-RPC-Anfrage-ID, während ein Prompt läuft:

```json
{"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":"editor-session"}}
```

Prompts und Erweiterungsbefehle derselben Sitzung warten auf dieselbe Sperre. Der Abbruch signalisiert die aktive Operation;
API-Fehler können trotzdem einen JSON-RPC-Fehler statt eines erfolgreichen abgebrochenen Ergebnisses liefern.

## Häufige Fragen

| Symptom | Was du prüfst |
|---------|---------------|
| Befehl erscheint im Editor, bewirkt dort aber nichts | `/clear` und `/copy` wirken auf dem Rechner des Agenten. `/new` meldet nur einen Beendigungswunsch. |
| Host wartet nach `/exit` ewig | `/exit` meldet nur die Absicht; schließe das stdin des Unterprozesses, um ACP zu beenden. |
| Webhook erhält keine Anfragen | ACP hat kein Flag `--hook` und startet keinen HTTP-Listener; nutze den run-Daemon. |
| Erweiterungsmethode nicht gefunden | Sende in der Nachricht `_octomind/command` und `/info` oder einen anderen Befehl mit Schrägstrich. |
| Keine Nutzungs- oder Verifikationsdaten | Bewahre `params._meta` bei Benachrichtigungen und `result._meta` bei Ergebnissen. |
| Keine Antwort beim Start | Prüfe die drei Logdateien oben und das erfasste Bootstrap-stderr. |

## Agentenfähigkeiten

Die Antwort auf `initialize` kündigt an:

- **Protokollversion**: `ProtocolVersion::LATEST` (die neueste Version, die das mitgelieferte Crate `agent_client_protocol`
  unterstützt).

- **Agentenidentität**: `agentInfo` = `{ name: "octomind", version: <crate version> }`.
- **Sitzungsverwaltung**: `loadSession: true` — sowohl `session/new` als auch `session/load` (Fortsetzen per Sitzungs-ID) werden
  unterstützt.

- **Prompt**: `image: true` (Inline-Base64-Bilder) und `embeddedContext: true` (eingebettete Textressourcen und Video — siehe
  [Prompt-Inhalt](#prompt-inhalt)).

- **MCP**: `http: true` — der HTTP-Transport wird angekündigt, damit Clients HTTP-MCP-Server anbieten. SSE wird **nicht** unterstützt,
  solche Server werden still übersprungen.

- **Abbruch**: laufende Prompts lassen sich abbrechen.
- **Erweiterungsbefehle**: `_meta["octomind.dev"] = { commands: true }` signalisiert die Unterstützung der Methode
  `octomind/command` (siehe [Erweiterungsbefehle](#erweiterungsbefehle)).

## Angekündigte Slash-Befehle

Nach dem Anlegen einer Sitzung sendet der Agent ein `AvailableCommandsUpdate` mit den Slash-Befehlen, die der Client anbieten darf.
Die Namen kommen **ohne** führendes `/` (der Client setzt es zur Anzeige davor). Das ist die von ACP angekündigte Menge und
unterscheidet sich vom vollen Befehlssatz der interaktiven CLI:

| Befehl | Eingabehinweis | Beschreibung |
|---------|-----------|-------------|
| `help` | — | Verfügbare Befehle anzeigen |
| `role` | `<role_name>` | Aktuelle Rolle ansehen oder ändern |
| `model` | `<provider:model>` | Aktuelles KI-Modell ansehen oder ändern |
| `done` | — | Den Gesprächskontext zwangsweise komprimieren; mit einem lernenden Plugin auch die Lehrenextraktion im Hintergrund starten |
| `info` | — | Token- und Kostenaufschlüsselung dieser Sitzung anzeigen |
| `clear` | — | Den Bildschirm leeren |
| `copy` | `[last\|assistant\|user\|all]` | Letzte Antwort in die Zwischenablage kopieren |
| `context` | `[all\|assistant\|user\|tool\|large]` | Sitzungskontext anzeigen |
| `list` | `[page]` | Alle verfügbaren Sitzungen auflisten |
| `new` | `[title]` | Meldet nur einen Beendigungswunsch; neue Sitzungen legst du mit `session/new` an |
| `rename` | `[title]` | Anzeigetitel der Sitzung setzen (ohne Titel wird er gelöscht) |
| `reply` | `[N\|words]` | Eine frühere Antwort als zitierten Text zurückgeben |
| `run` | `<command_name>` | Einen Command-Layer ausführen |
| `workflow` | `<workflow_name> [input]` | Tap-Workflows auflisten oder einen ausführen |
| `mcp` | `[info\|list\|full\|health\|dump\|validate]` | Verwaltung der MCP-Server |
| `plan` | — | Aktuellen Plan anzeigen |
| `prompt` | `[template_name]` | Prompt-Vorlagen verwalten |
| `image` | `<path>` | Bild an die nächste Nachricht hängen |
| `video` | `<path>` | Video an die nächste Nachricht hängen |
| `loglevel` | `[none\|info\|debug]` | Protokollierungsstufe setzen |
| `report` | `[day\|week\|month] [here]` | Ausführlichen Nutzungsbericht der Sitzung erzeugen; `day`, `week` und `month` decken interaktive CLI-Sitzungen je Tag und Projekt ab, `here` nur das aktuelle Projekt |
| `skill` | `[name\|pattern\|page]` | Skills auflisten, filtern oder umschalten |
| `effort` | `[none\|low\|medium\|high\|xhigh\|max]` | Stufe des Reasoning-Efforts ansehen oder ändern |
| `schedule` | `[list\|add\|remove\|edit] [<id>] [when=...] [message=...] [every=...]` | Eine Nachricht zum späteren Einfügen planen |
| `status` | `[agents\|monitors\|jobs]` | Aktive Agenten, MCP-Jobs und Befehlsmonitore anzeigen |
| `share` | — | Die Sitzung hochladen und eine teilbare URL ausgeben |
| `analyze` | — | Die Web-Viewer-URL der Sitzung ausgeben; sie funktioniert nur auf dem Rechner des Agenten |
| `usage` | — | Ausgaben und Kontingente des angemeldeten Octomind-Kontos anzeigen |
| `login` | — | Anmeldung beim Octomind-Konto starten |
| `exit` | — | Meldet den Beendigungswunsch; das Beenden des Unterprozesses bleibt beim Host |

Slash-Befehle gehen laut ACP-Spezifikation als gewöhnlicher `session/prompt`-Text. Der Agent fängt jeden Prompt mit führendem `/`
*vor* der KI-Pipeline ab, führt ihn über den Sitzungsbefehls-Handler aus und streamt das Ergebnis als `agent_message_chunk` zurück.
`/done` (optional mit nachfolgenden Anweisungen, z. B. `/done now write tests`) wird zuerst abgefangen: es komprimiert das Gespräch,
meldet einen Status-Chunk und — falls Anweisungen folgen — verarbeitet sie als normalen Prompt weiter.

Frage zum Beispiel MCP-Informationen über den Prompt-Kanal an:

```json
{"jsonrpc":"2.0","id":5,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/mcp list"}]}}
```

Argumentbeispiele stehen in der Referenz [Sitzungsbefehle](../reference/02-session-commands.de.md). Plugins können der Liste eigene
Befehle hinzufügen. `/done` komprimiert das Gespräch, und ein Plugin, das aus Sitzungen lernt, startet außerdem die
Lehrenextraktion. `clear` und `copy` laufen auf dem Rechner des Agenten: sie leeren weder deinen Editor noch kopieren sie in
seine Zwischenablage. `/reply` gibt die zitierte Antwort als JSON-Text zurück; es kann das Eingabefeld des Editors nicht füllen.

## An nachgelagerte MCP-Server übergebener Sitzungskontext

Das ist **nicht** Teil des ACP-Handshakes mit dem Host. Es sind Client-Informationen, die Octomind an MCP-Server weitergibt. Moderne
MCP-Anfragen tragen sie je Anfrage (jeder Tool-Aufruf nennt seine eigene Sitzung, auch auf geteilter Verbindung); der alte
Fallback trägt sie in `initialize`. In beiden Fällen hat `capabilities.experimental.session` diese Form:

```json
{
  "capabilities": {
    "experimental": {
      "session": {
        "role": "developer",
        "spec": "general",
        "project": "3f9a2c71d04b8e65",
        "session_id": "editor-session",
        "workdir": "/home/me/my-project",
        "git": true,
        "shell": true,
        "context_epoch": 1760697600000000000
      }
    }
  }
}
```

`project` ist die gehashte `octolib::utils::path_to_id` von `workdir`, `workdir` ist das Ankerverzeichnis der Sitzung, `git` sagt, ob
`workdir` selbst Wurzel eines Git-Repositorys ist, `shell` sagt, ob die Sitzung das `shell`-Tool dieses Servers aufrufen darf, und
`context_epoch` (nur moderne Anfragen) ändert sich, wann immer das Modell erhaltene Tool-Ergebnisse verliert. Details zu den Feldern
und Regeln für Server stehen unter [MCP-Server-Entwicklung](../dev/03-mcp-server-development.de.md#sitzungskontext-für-externe-server).

## Siehe auch

- [ACP-Implementierung](../../src/acp/agent.rs), [Erweiterungs-Dispatch](../../src/acp/commands.rs) und [CLI-Flags](../../src/commands/acp.rs).

- [Gemeinsame Befehlshandler](../../src/session/chat/session/commands/mod.rs) und [ACP-Unterprozess-Client](../../src/acp/driver.rs).

- [WebSocket-Server](01-websocket-server.de.md) — JSON-Frame-Transport und gemeinsame Ereignisformen.
- [Daemon-Modus und Webhook-Hooks](03-daemon-and-hooks.de.md) — externes Einfügen mit `run`.
- [Editor-Integration](../usage/12-editor-integration.de.md) — Einrichtung des Editors.
- [Sitzungsbefehle](../reference/02-session-commands.de.md) — Befehlsargumente und Beispiele.
