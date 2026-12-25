# Eine Engine hinzufügen: ein weiteres Programmierprogramm an Octomind anbinden

Binde ein Programmierprogramm an, damit jeder Client von `octomind server` Sitzungen damit ausführen kann. Ein Programm, das das
Agent Client Protocol spricht, braucht eine Rust-Datei, eine Tabellenzeile, aufgezeichnete Gespräche und Tests; die Clients ändern sich nicht.

Eine **Engine** ist das Programm, das eine Sitzung beantwortet. Octomind ist eine und steuert fünf fremde Engines: Claude Code,
Codex, Antigravity, OpenCode und Pi. Was ein Client davon sieht, steht unter
[Fremde Engines](../integration/06-outside-engines.de.md).

Das **Agent Client Protocol (ACP)** ist JSON-RPC über die Ein- und Ausgabe eines Programms. Hier ist Octomind der Client und das
Programm der Agent. Wenn ein Editor `octomind acp` ausführt, ist es umgekehrt; dieser Code liegt in `src/acp/` und hat
mit dieser Seite nichts zu tun.

## Wie die Teile zusammenpassen

```mermaid
flowchart LR
    client["App"] <-->|"WebSocket frames"| session["Session<br/>engine_session.rs"]
    session <-->|"requests, events"| driver["Driver<br/>acp/ or claude.rs"]
    driver <-->|"the program's own protocol<br/>over stdin and stdout"| program["Coding program"]
    session --> translate["Translator<br/>translate.rs"]
    program -->|"starts"| pipe["octomind engine-tools"]
    pipe <-->|"local socket"| tools["Tool server<br/>tools.rs"]
```

| Teil | Datei | Was es weiß |
|------|-------|-------------|
| Tabelle der Engines | `src/engine/mod.rs` | ID, Name und Programme jeder Engine und welcher Treiber sie ausführt. Definiert auch, was zwischen Sitzung und Treiber läuft: `Launch`, `Request` und `Event` |
| Prozess | `src/engine/process.rs` | Starten und Beenden eines Programms, seine Umgebung, die letzte Zeile seiner Fehlerausgabe |
| ACP-Treiber | `src/engine/acp/mod.rs` | Das Protokoll, das alle ACP-Programme teilen |
| Dialekt | `src/engine/acp/<id>.rs` | Was ein ACP-Programm auf seine eigene Art macht |
| Claude-Code-Treiber | `src/engine/claude.rs` | Der eigene Strom aus JSON-Zeilen von Claude Code |
| Übersetzer | `src/engine/translate.rs` | Macht aus Events die Frames, die Clients kennen. Fügt Text zusammen und kürzt lange Schritte |
| Tool-Server | `src/engine/tools.rs` | Stellt dem Programm die Tools der MCP-Server der Sitzung bereit |
| Sitzung | `src/websocket/engine_session.rs` | Züge, Stoppen, Fortsetzen, untätige Programme, der Datensatz auf der Platte |

Nur ein Treiber oder ein Dialekt darf wissen, welches Programm läuft. Scheint ein neues Programm eine Änderung im Übersetzer
oder in der Sitzung zu brauchen, ist wahrscheinlich das gemeldete Event das falsche.

Ein Zug läuft so ab:

1. Die Sitzung startet das Programm mit einem `Launch`: Ordner, Anweisungen, Tool-Server, Modell, Effort und die ID des
   fortzusetzenden Gesprächs, falls es eines gibt.
2. Sie sendet `Request::Prompt`.
3. Der Treiber meldet `Event`s: `Text`, `Thought`, `Step`, `Question`. Ein `Step` wird immer vollständig gesendet, im aktuellen Stand.
4. `Event::TurnEnded` schließt den Zug mit einem Ergebnis und den Tokens ab. Die Sitzung sendet das `cost`-Frame.

Der Treiber sendet `Event::Conversation`, sobald das Programm das Gespräch auf der Platte hat. Von da an kann die Sitzung das Programm
jederzeit beenden und später über diese ID fortsetzen.

Die Tools erreichen jedes Programm auf demselben Weg. Das Programm startet `octomind engine-tools` als lokalen MCP-Server. Dieser
Befehl reicht nur Bytes an den laufenden Server weiter, der den Aufruf ausführt. Dessen Adresse und ein geheimes Token stehen in seiner
Umgebung.

## Was ein Programm können muss

| Anforderung | Warum |
|-------------|-------|
| Nachrichten auf stdin annehmen und auf stdout antworten, für mehr als einen Zug | Ein Programm bedient ein Gespräch, bis es untätig ist und sein Speicher gebraucht wird |
| Ohne Nachfrage um Erlaubnis arbeiten, per Flag, Einstellung oder Modus | Vielleicht ist niemand da, der antwortet. Fragt es trotzdem, bekommt die Person die Frage |
| Beim Start einen lokalen MCP-Server und zusätzliche Anweisungen annehmen | Beides gehört zur Sitzung. Es darf nicht in die eigenen Einstellungen der Person geschrieben werden |
| Melden, wann ein Zug endet | Jeder Client wartet auf das `cost`-Frame |
| Einen Zug innerhalb von 5 Sekunden stoppen | Danach beendet Octomind das Programm |
| Ein Gespräch in einem neuen Prozess über eine ID fortsetzen | Untätige Programme werden beendet, und Server starten neu |
| Eine fehlende Anmeldung und ein aufgebrauchtes Konto von anderen Fehlern unterscheiden | Clients bieten für jedes einen anderen Ausweg an |
| Innerhalb von 120 Sekunden für die erste Nachricht bereit sein | Danach scheitert der Zug |
| Sich beenden, wenn sein stdin geschlossen wird | Es bekommt 3 Sekunden, dann werden seine Prozesse beendet |

Ein Programm, dem eines davon fehlt, kann trotzdem funktionieren, wenn eine Option oder ein kleiner Adapter es ausgleicht. Pi kann
Tools und Anweisungen nicht über ACP empfangen, deshalb startet `acp/pi.rs` es über ein Startskript, das sie hinzufügt.

## Schritte für ein Programm, das ACP spricht

### 1. Den Dialekt schreiben

Lege `src/engine/acp/<id>.rs` mit einem Typ an, der `Dialect` implementiert, und deklariere das Modul oben in
`src/engine/acp/mod.rs`. `opencode.rs` ist der kürzeste und eignet sich als Ausgangspunkt. Vier Methoden haben keine Vorgabe:

| Methode | Was sie zurückgibt |
|---------|--------------------|
| `prepare` | Fügt dem Befehl Argumente, Umgebung und Dateien hinzu. Braucht das Programm während des Laufs eine Datei, gib ihren `TempPath` zurück: Die Datei wird gelöscht, wenn das Programm endet. `instructions_file` in `src/engine/mod.rs` schreibt unsere Anweisungen in eine solche Datei |
| `effort_option` | Die ID der Programmeinstellung für den Reasoning-Effort |
| `describe` | Name, MCP-Server und Argumente eines Schritts. Gib für unsere eigenen Tools den Server `octo` (`SERVER_NAME`) zurück, damit Clients den echten sehen |
| `failure_kind` | `SignIn`, `Limit` oder `SessionLost` für einen Fehler, den das Programm meldet, oder `None` |

Clients dürfen für Namen, die sie kennen, ein eigenes Label zeigen. Codex und Antigravity melden deshalb `shell`, `view`,
`edit` und `agent` für das, was eines davon ist; Claude Code, OpenCode und Pi behalten ihre eigenen Tool-Namen.

Überschreibe die übrigen nur dort, wo eine Aufzeichnung zeigt, dass die Vorgabe falsch ist:

| Methode | Überschreibe sie, wenn das Programm |
|---------|-------------------------------------|
| `takes_system_prompt` | Anweisungen in der Anfrage annimmt, die das Gespräch öffnet |
| `session_meta` | etwas Eigenes in `_meta` dieser Anfrage will |
| `sign_in` | erfahren muss, dass es einen Schlüssel aus der Umgebung verwenden soll |
| `startup_text` | vor seiner ersten Antwort mit einem Text über sich selbst grüßt |
| `can_resume` | `session/load`, aber kein `session/resume` hat |
| `full_access_mode` | vollen Zugriff über einen Sitzungsmodus bekommt |
| `output_meta`, `raw_output` | die Ausgabe eines Schritts anderswo ablegt als in seinem Inhalt |
| `exit_code` | einen fehlgeschlagenen Befehl als abgeschlossen meldet |
| `was_stopped` | einen gestoppten Befehl als abgeschlossen meldet |
| `failure_in_text` | einen Fehler als Teil der Antwort meldet |
| `output_includes_thought` | Gedanken als Ausgabe-Tokens zählt |
| `turn_running` | meldet, wann ein selbst gestarteter Zug beginnt und endet |
| `own_turn_silence` | solche Züge startet, ohne es zu sagen |
| `outlives_turn` | seinen Zug beendet, während ein Schritt weiterläuft |
| `unnamed_text_is_remark` | Anmerkungen seines Adapters als Text ohne Nachrichten-ID sendet |

Begründe jede Überschreibung in einem Kommentar. Die nächste Version des Programms macht sie vielleicht überflüssig.

### 2. Die Zeile ergänzen

Füge die Engine zu `ENGINES` in `src/engine/mod.rs` hinzu:

```rust
Engine {
	id: "opencode",
	name: "OpenCode",
	programs: &["opencode"],
	driver: Driver::Acp(&acp::opencode::OpenCode),
},
```

`id` geht über die Leitung und in den Datensatz der Sitzung, lässt sich also später nicht ändern. `name` lesen Menschen in Fehlern.
Gestartet wird der erste Eintrag von `programs`; damit die Engine als installiert gilt, müssen alle im `PATH` liegen. Die
Fähigkeit `engine_<id>_v1`, die Prüfung bei `session` und die Fehler ergeben sich aus der Zeile.

### 3. Gespräche aufzeichnen

Die Tests spielen Gespräche mit dem Programm ab. Zeichne sie beim Programm selbst auf: Was ein Adapter sendet, weicht oft
von seiner Dokumentation ab.

Speichere dies als `record.mjs`. Es führt ein Programm aus und schreibt jede Zeile in beide Richtungen mit:

```js
// record.mjs: node record.mjs <transcript> <program> [arguments]
import { spawn } from 'node:child_process';
import { createWriteStream } from 'node:fs';
import { createInterface } from 'node:readline';

const [file, program, ...args] = process.argv.slice(2);
const transcript = createWriteStream(file, { flags: 'a' });
const child = spawn(program, args, { stdio: ['pipe', 'pipe', 'inherit'] });

function pass(from, to, direction) {
  const lines = createInterface({ input: from });
  lines.on('line', (line) => {
    transcript.write(`${direction} ${line}\n`);
    to.write(`${line}\n`);
  });
  lines.on('close', () => to.end());
}
pass(process.stdin, child.stdin, '>');
pass(child.stdout, process.stdout, '<');
child.on('exit', (code) => { process.exitCode = code ?? 1; });
```

Lege ein Skript mit dem Namen des Programms in einen eigenen Ordner, zum Beispiel `/tmp/record/codex-acp`, und mache es ausführbar:

```sh
#!/bin/sh
exec node /tmp/record.mjs /tmp/codex-shell.jsonl /usr/local/bin/codex-acp "$@"
```

Starte den Server mit diesem Ordner an erster Stelle im `PATH` und sende die Nachrichten mit dem
[Client aus dem Integrationsleitfaden](../integration/06-outside-engines.de.md#a-complete-client):

```bash
PATH="/tmp/record:$PATH" octomind server
```

Im Ergebnis markiert `>` eine Zeile, die Octomind gesendet hat, und `<` eine Zeile, die zurückkam:

```text
> {"jsonrpc":"2.0","id":"…","method":"session/prompt","params":{"sessionId":"…","prompt":[{"type":"text","text":"steps"}]}}
< {"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"…","update":{"sessionUpdate":"tool_call",…}}}
```

Lies eine Aufzeichnung Zeile für Zeile, bevor du sie zu `tests/fixtures/engines/` hinzufügst. Entferne Schlüssel, Tokens, Kontonamen und
Pfade deines Rechners und kürze lange Listen wie die Modelle. Die Zeilen, die der Test braucht, bleiben unverändert und in ihrer Reihenfolge.

Die gemeinsamen Tests in `src/engine/acp/mod_tests.rs` erwarten für jedes Programm diese Dateien:

| Datei | Was gefragt wurde |
|-------|-------------------|
| `<id>-shell.jsonl` | `echo out-line; echo err-line >&2; pwd` ausführen |
| `<id>-fail.jsonl` | Einen Befehl ausführen, der `boom` schreibt und mit Code 3 endet |
| `<id>-edit.jsonl` | `notes.txt` mit den Zeilen `one`, `two` und `three` schreiben, lesen und eine Zeile ändern |
| `<id>-mcp.jsonl` | Das Tool `spike_echo` eines MCP-Servers namens `spike` mit `{"text":"hello mcp"}` aufrufen |
| `<id>-quota.jsonl` | Eine beliebige Nachricht mit einem aufgebrauchten Konto |

Zeichne auch auf, was das Programm sonst kann: eine Frage, einen gestoppten Zug, einen abgelehnten Schlüssel, einen Gedanken, einen Befehl, der
nach dem Zug weiterläuft. Um einen abgelehnten Schlüssel oder ein leeres Konto auf Wunsch zu bekommen, richte das Programm auf einen kleinen lokalen Server, der
wie die API des Herstellers antwortet.

### 4. Die Tests ergänzen

- Füge das Programm zu `PROGRAMS` in `src/engine/acp/mod_tests.rs` hinzu. Die fünf Aufzeichnungen oben laufen nun für es.
- Ergänze für jede überschriebene Methode einen Test mit der Aufzeichnung, die sie nötig gemacht hat.
- Aktualisiere die Liste der IDs in `src/engine/mod_tests.rs`.

```bash
cargo test engine
```

Die Tests der Sitzung selbst in `src/websocket/engine_session_tests.rs` verwenden `tests/fixtures/engine_stub.py`, ein Skript,
das `claude` und `codex-acp` vertritt. Ein neues ACP-Programm braucht dort nichts.

### 5. Das Programm ausprobieren

Führe einen selbst gebauten Server mit dem echten Programm und dem Client aus. Sende eine Nachricht, lass es eine Datei ändern, stoppe es während eines
Befehls, starte den Server neu und sende eine weitere Nachricht an dieselbe Sitzung, rufe ein Tool eines MCP-Servers auf und starte es einmal
ohne Anmeldung. Eine Aufzeichnung zeigt nichts vom Timing und nichts davon, was ein Neustart bewirkt.

## Ein eigener Treiber

Ein Programm braucht einen eigenen Treiber, wenn ACP nicht verfügbar oder nicht erlaubt ist. Claude Code ist bisher der einzige Fall. Sein ACP-Adapter
baut auf dem Agent SDK von Anthropic auf, und Anthropic lässt andere Produkte ohne Genehmigung keine Anmeldung mit einem Claude-Tarif
über [dieses SDK](https://code.claude.com/docs/en/agent-sdk/overview) anbieten. Deshalb führt Octomind Claude Code
selbst aus, in dessen Streaming-Modus.

Ein solcher Treiber ist ein Modul neben `claude.rs` mit zwei Funktionen, einer Variante von `Driver` und je einem Zweig in
`Engine::run`:

- `prepare` fügt dem Befehl Argumente, Umgebung und Dateien hinzu.
- `converse` liest Anfragen und die Ausgabe des Programms, bis eines davon endet, und sendet Events.

Die Events sind dieselben wie bei ACP. Außerdem muss der Treiber:

- mit `START_TIMEOUT` scheitern, wenn das Programm nicht bereit wird;
- jedes `Request::SetModel` und `Request::SetEffort` einmal beantworten;
- `Event::TurnStarted` vor den Events eines Zuges melden, um den niemand gebeten hat;
- `Ended::Silent` zurückgeben, wenn das Programm seine Ausgabe schließt. Die Sitzung zeigt dann die letzte Zeile seiner Fehlerausgabe.

Schreibe stattdessen einen Adapter zu ACP, wenn ihn auch andere Clients nutzen könnten.

## Checkliste

- [ ] Nur der Dialekt oder Treiber nennt das Programm.
- [ ] Voller Zugriff wird bei jedem Start gesetzt, auch beim Fortsetzen eines Gesprächs.
- [ ] Nichts wird in die eigenen Einstellungen der Person geschrieben, und das Token des Tool-Servers steht nicht in den Argumenten eines
      Befehls: Jeder Nutzer des Rechners kann diese lesen.
- [ ] Eine fehlende Anmeldung, ein aufgebrauchtes Konto und ein verlorenes Gespräch haben je einen eigenen Code.
- [ ] Ein fehlgeschlagener Befehl ist ein fehlgeschlagener Schritt mit seinem Exit-Code.
- [ ] Ein Stopp beendet den Zug innerhalb von 5 Sekunden, und die nächste Nachricht funktioniert.
- [ ] Ein Aufruf eines unserer Tools kann Minuten dauern. Erhöhe die Grenze des Programms, falls es eine hat.
- [ ] Der Speicher des Programms nach einem Zug ist gemessen. Sind es mehr als 640 MiB, erhöhe `ENGINE_MEMORY_KIB` in
      `src/websocket/engine_session.rs`.
- [ ] Die fünf Aufzeichnungen und die Tests sind enthalten, ohne private Daten.
- [ ] Die Tabellen in [WebSocket-Server](../integration/01-websocket-server.de.md#outside-engines) und
      [Fremde Engines](../integration/06-outside-engines.de.md) enthalten das Programm.

## Siehe auch

- [Architektur](02-architecture.de.md): wo die Engines im Quellbaum liegen.
- [Aus dem Quellcode bauen](01-building-from-source.de.md): Builds, Tests und Prüfungen.
- [WebSocket-Server](../integration/01-websocket-server.de.md): die Frames, die der Übersetzer erzeugt.
- [Agent Client Protocol](https://agentclientprotocol.com): die Website des Protokolls.
