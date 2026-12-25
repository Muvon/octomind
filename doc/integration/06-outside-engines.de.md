# Fremde Engines: ein Client für Claude Code, Codex und mehr

Schreibe einen Client, und App oder Bot sprechen mit sechs Programmierprogrammen, von Claude Code und Codex bis Octomind, in denselben
JSON-Nachrichten. `octomind server` führt eine Sitzung mit Octomind oder mit Claude Code, Codex, Antigravity, OpenCode oder Pi aus, und dein
Client muss die Unterschiede nicht kennen.

Eine **Engine** ist das Programm, das in einer Sitzung denkt und arbeitet. Eine **fremde Engine** ist eine der fünf,
die nicht Octomind sind. Diese Seite ist für Leute, die einen Client bauen. Die Nachrichten selbst stehen unter
[WebSocket-Server](01-websocket-server.de.md#outside-engines); um ein weiteres Programm hinzuzufügen, lies
[Eine Engine hinzufügen](../dev/06-adding-an-engine.de.md).

## Was dein Client bekommt

```mermaid
flowchart LR
    client["Your app or bot"] <-->|"JSON messages<br/>over WebSocket"| server["octomind server"]
    server --> own["Octomind's own engine"]
    server <--> claude["Claude Code"]
    server <--> codex["Codex"]
    server <--> antigravity["Antigravity"]
    server <--> opencode["OpenCode"]
    server <--> pi["Pi"]
```

Mit jeder Engine kann dein Client:

- eine Nachricht senden und die Antwort lesen, während sie geschrieben wird (`assistant`), dazu die Gedanken des Programms (`thinking`) und jeden
  Befehl, jede Dateiänderung oder jeden Tool-Aufruf mit seinem Ergebnis (`tool_use`, `tool_result`);
- einen Zug stoppen (`cancel`). Ein **Zug** ist alles zwischen einer Nachricht und dem `cost`-Frame, das ihn beendet;
- der Person eine Frage des Programms zeigen und die Antwort zurückschicken (`elicitation`, `elicitation_response`);
- Bilder mit einer Nachricht senden (`attachments`);
- das Gespräch später fortsetzen, auch nach einem Neustart des Servers, mit derselben `session_id`;
- das Modell und den Reasoning-Effort lesen oder ändern (`command` mit `model` oder `effort`);
- dem Programm eigene Tools geben (siehe [Eigene Tools und Anweisungen](#your-own-tools-and-instructions)).

Das Programm ist das des Herstellers, unverändert. Es nutzt seine eigenen Modelle, seine eigenen Tools und seine eigenen Dateien. Octomind startet es,
reicht Nachrichten weiter und übersetzt, was es sagt.

## Installation

Installiere die gewünschten Programme auf dem Rechner, auf dem `octomind server` läuft, für denselben Nutzer. Der Server findet sie in
seinem `PATH` und sucht bei jeder Verbindung neu, ein frisch installiertes Programm braucht also keinen Neustart.

| Engine | Installation | Version, mit der unsere Tests aufgezeichnet wurden |
|--------|--------------|-----------------------------------------------------|
| `claude` | `npm install -g @anthropic-ai/claude-code` | 2.1.358 |
| `codex` | `npm install -g @agentclientprotocol/codex-acp` | 2.18.0 |
| `antigravity` | [Antigravity CLI](https://antigravity.google/docs/cli/acp), als `agy` | 1.6.4 |
| `opencode` | `npm install -g opencode-ai` | 1.19.6 |
| `pi` | `npm install -g @earendil-works/pi-coding-agent pi-acp` | 1.11.0, mit `pi-acp` 0.0.36 |

`codex-acp` und `pi-acp` sind Adapter: kleine Programme, die Codex und Pi ein Protokoll geben, das ein anderes Programm sprechen kann.
`codex-acp` bringt seine eigene Kopie von Codex mit. Installiere zusätzlich `@openai/codex`, wenn du zum Anmelden den Befehl `codex`
brauchst. Pi funktioniert unter Windows nicht als Engine.

## Anmeldung und Bezahlung

Wer das Programm nutzt, bezahlt dessen Hersteller, über einen Tarif oder einen API-Schlüssel. Octomind fügt dieser Rechnung nichts hinzu und
kann sie nicht sehen: `session_cost` ist immer `0`.

Melde dich einmal in einem Terminal auf diesem Rechner an, als der Nutzer, unter dem der Server läuft. Jede Sitzung des Servers nutzt dann diese
Anmeldung. Oder setze einen Schlüssel in der Umgebung von `octomind server` und starte ihn neu.

| Engine | Anmeldung im Terminal | Schlüssel in der Umgebung |
|--------|-----------------------|---------------------------|
| `claude` | `claude auth login` | `ANTHROPIC_API_KEY` |
| `codex` | `codex login` | `CODEX_API_KEY` oder `OPENAI_API_KEY` |
| `antigravity` | `agy login --no-browser` | `GEMINI_API_KEY` |
| `opencode` | `opencode auth login` | die Variable des Modellanbieters, den du nutzt |
| `pi` | `pi auth login <provider>` | die Variable des Modellanbieters, den du nutzt |

Ein Schlüssel für Codex wird bei jedem Start übergeben, und Codex speichert ihn in seiner Anmeldedatei. Ist die Variable weg, meldet Octomind
Codex wieder ab, lässt aber eine Anmeldung, die die Person selbst vorgenommen hat, unberührt.

Die Hersteller haben Regeln für Produkte, die auf ihren Programmen aufbauen. Lies sie, bevor du etwas veröffentlichst. Stand 25. Dezember 2026:

- Anthropic verlangt, dass jeder Endnutzer sich mit eigenem Schlüssel oder Tarif anmeldet und dass du die Claude-Nutzung
  nicht für ihn bezahlst oder weiterverkaufst ([Rechtsseite von Claude Code](https://code.claude.com/docs/en/legal-and-compliance)).
- OpenAI schreibt, dass die Anmeldung über den Codex App Server, den `codex-acp` ausführt, „has never been permitted for
  commercial or hosted services“ (für kommerzielle oder gehostete Dienste nie erlaubt war) ([Codex App Server](https://learn.chatgpt.com/docs/app-server)).
- Google erlaubt, das unveränderte Antigravity über seine unterstützten Schnittstellen auszuführen, und verbietet, den Zugang einer
  Person unter mehreren Nutzern zu teilen ([Antigravity-Bedingungen](https://antigravity.google/terms)).

## Ein vollständiger Client

Dieser Client braucht Node.js 22 oder neuer und keine Pakete. Er listet die installierten Engines auf, öffnet eine Sitzung mit der
von dir genannten, sendet eine Nachricht, gibt Text und Schritte aus, stellt dir die Fragen des Programms und stoppt den Zug bei Ctrl+C.

Speichere ihn als `engine-client.mjs`:

```js
// engine-client.mjs: talk to any coding program that octomind server can run.
import { createInterface } from 'node:readline/promises';

const server = process.env.OCTOMIND_URL ?? 'ws://127.0.0.1:8080';
const [engine, content] = process.argv.slice(2);

// An observer connection learns what is installed without creating a session.
const installed = await new Promise((resolve, reject) => {
  const ws = new WebSocket(server);
  ws.onerror = () => reject(new Error(`no octomind server at ${server}`));
  ws.onopen = () => ws.send(JSON.stringify({ type: 'observe' }));
  ws.onmessage = ({ data }) => {
    const { type, capabilities } = JSON.parse(data);
    if (type !== 'observing') return;
    ws.close();
    resolve(capabilities.flatMap((name) => name.match(/^engine_(.+)_v1$/)?.[1] ?? []));
  };
});
if (!content || !installed.includes(engine)) {
  console.log('usage: node engine-client.mjs <engine> "<message>"\ninstalled:', installed.join(', ') || 'none');
  process.exit(1);
}

const session_id = `example-${engine}`; // the same id continues the same conversation
const terminal = createInterface({ input: process.stdin, output: process.stdout });
const ws = new WebSocket(server);
const send = (frame) => ws.send(JSON.stringify({ session_id, ...frame }));
let running = false; // a turn is open
let answered = false; // our message has its answer
let questions = 0; // forms the person has not filled in yet
let exitCode = 0;
const leaveWhenDone = () => { if (answered && !running && !questions) process.exit(exitCode); };
const stop = () => (running ? send({ type: 'cancel' }) : process.exit(exitCode));
terminal.on('SIGINT', stop); // Ctrl+C while the terminal reads a line
process.on('SIGINT', stop);

async function ask({ id, params }) {
  questions += 1;
  console.log(`\n? ${params.message}`);
  const given = {};
  for (const [name, field] of Object.entries(params.requestedSchema?.properties ?? {})) {
    const choices = field.oneOf ?? field.items?.anyOf ?? [];
    choices.forEach((choice, index) => console.log(`  ${index + 1}. ${choice.title}`));
    const line = await terminal.question(`${field.title ?? name}: `);
    const pick = (text) => choices[text - 1]?.const ?? text.trim();
    if (line) given[name] = field.type === 'array' ? line.split(',').map(pick) : pick(line);
  }
  const accepted = Object.keys(given).length > 0;
  send({ type: 'elicitation_response', id, result: accepted ? { action: 'accept', content: given } : { action: 'decline' } });
  questions -= 1;
  // An answer given after the turn starts another one, whose cost frame ends the program.
  if (!accepted) leaveWhenDone();
}

ws.onopen = () => send({ type: 'session', engine, cwd: process.cwd(), capabilities: ['elicitation_v1'] });
ws.onclose = () => process.exit(1);
ws.onmessage = ({ data }) => {
  const frame = JSON.parse(data);
  if (frame.type === 'ack' && frame.stream) { // only a session that is open has a stream
    running = true;
    send({ type: 'message', request_id: 'turn-1', content });
  }
  if (frame.type === 'injected') running = true; // the program goes on by itself
  if (frame.type === 'assistant') process.stdout.write(frame.content);
  if (frame.type === 'tool_use') console.log(`\n> ${frame.tool} ${JSON.stringify(frame.params)}`);
  if (frame.type === 'tool_result') console.log(`  ${frame.success ? 'done' : 'failed'}: ${frame.content}`);
  if (frame.type === 'elicitation') ask(frame);
  if (frame.type === 'error') {
    exitCode = 1;
    console.error(`\n${frame.code ?? 'error'}: ${frame.message}`);
    // A refused request has no place in the stream, and no cost frame follows it.
    if (!frame.stream_seq && frame.code !== 'elicitation_gone') process.exit(exitCode);
  }
  if (frame.type === 'cost') {
    console.log(`\n${frame.cancelled ? 'stopped' : 'turn over'}, tokens so far: ${frame.session_tokens}`);
    running = false;
    answered ||= frame.request_id === 'turn-1';
    if (frame.cancelled) process.exit(exitCode);
    leaveWhenDone();
  }
};
```

Starte den Server und dann den Client in dem Ordner, in dem das Programm arbeiten soll:

```bash
octomind server --port 8080
```

```bash
node engine-client.mjs
node engine-client.mjs claude "Which files are in this folder?"
```

Der erste Befehl gibt die installierten Engines aus:

```text
usage: node engine-client.mjs <engine> "<message>"
installed: claude, codex, opencode, pi
```

Ein Zug mit einem Schritt sieht so aus. Der Text stammt aus einem Test mit einem Platzhalter anstelle des Modells:

```text
I will run it.
> Bash {"command":"echo out-line; echo err-line >&2; pwd","description":"Run a test command"}
  done: out-line
err-line
/tmp/work
It ran.
turn over, tokens so far: 13084
```

Vier Dinge in diesem Client macht man leicht falsch:

- **Die Liste der Engines kommt von `observe`.** Das `observing`-Frame listet `engine_<id>_v1` für jede installierte Engine.
  Die Antwort auf ein `session`-Frame listet sie auch, aber dieses Frame legt eine Sitzung an.
- **Das `cost`-Frame beendet einen Zug, nicht der letzte Text.** Ein fehlgeschlagener Zug sendet zuerst `error` und dann `cost`. Nur eine Anfrage,
  die vor Beginn ihres Zuges abgelehnt wurde, hat kein `cost`. Ihr `error` hat keine `stream_seq`.
- **Eine Frage kann ihren Zug überdauern.** Codex macht womöglich ohne Antwort weiter und beendet den Zug. Eine später gesendete Antwort startet
  einen weiteren Zug, der mit einem `injected`-Frame beginnt und mit einem `cost`-Frame ohne `request_id` endet.
- **`thinking` ersetzt, `assistant` ergänzt.** Jedes `thinking`-Frame einer fremden Engine enthält den aktuellen Gedanken bis hierhin,
  gekürzt auf seine letzten 2 KB. Dieser Client lässt Gedanken weg.

Der Client lehnt Fragen ohne Formular ab, etwa die Bitte, eine Webseite zu öffnen. Er beendet sich auch, wenn die Verbindung
abbricht. Eine App sollte sich neu verbinden und `resume` senden; siehe
[Stream-Position und Fortsetzen](01-websocket-server.de.md#stream-position-and-resume).

Hat der Server ein Token (`OCTOMIND_SERVER_TOKEN`), übergib es beim Verbinden. Dieses zweite Argument funktioniert in Node.js;
Browser haben es nicht:

```js
new WebSocket(server, { headers: { Authorization: `Bearer ${token}` } });
```

## Eigene Tools und Anweisungen

Nenne eine [Rolle](../usage/06-roles.de.md) im Feld `role` des `session`-Frames. Das Programm bekommt daraus zwei Dinge: den
`system`-Text der Rolle, ergänzend zu seinen eigenen Anweisungen, und die Tools der MCP-Server der Rolle. **MCP** ist das
Model Context Protocol, ein verbreiteter Weg, einem Modell Tools anzubieten.

```toml
[[mcp.servers]]
name = "tickets"
type = "stdio"
command = "node"
args = ["/srv/app/tickets-mcp.mjs"]
timeout_seconds = 900
tools = []

[[roles]]
name = "support"
system = "Look up the ticket before you change code."
welcome = ""

[roles.mcp]
server_refs = ["tickets"]
allowed_tools = ["tickets:*"]
```

Octomind führt die Aufrufe selbst aus und gibt dem Programm die Einstellungen deiner MCP-Server nicht weiter. In `tool_use` trägt ein solcher Aufruf
den Namen des Tools und den Namen deines Servers in `server`. Bei einem Aufruf der eigenen Tools des Programms steht dort die ID der Engine.
Die eingebauten Tools von Octomind werden fremden Engines nicht angeboten.

## Unterschiede zwischen den Engines

| | Claude Code | Codex | Antigravity | OpenCode | Pi |
|---|---|---|---|---|---|
| Namen in `tool` | eigene, etwa `Bash` | `shell`, `view`, `edit`, `agent` | `shell`, `view`, `edit`, `agent`, `update_plan` | eigene, etwa `bash` | eigene, etwa `bash` |
| Fragen an die Person | der Zug wartet | kann den Zug überdauern | der Zug wartet | in unseren Tests keine gesehen | in unseren Tests keine gesehen |
| Züge, die sie selbst startet | nach Hintergrundarbeit | nach einer späten Antwort | nachdem ein weiterlaufender Server endet | nicht gemeldet | nicht gemeldet |
| Token-Zahlen in `cost` | ja | ja | ja | ja | in unseren Tests immer 0 |
| Längster Aufruf eines deiner Tools | keine Grenze gesetzt | 15 Minuten | 3 Minuten | 15 Minuten | 15 Minuten |
| Speicher nach einem kurzen Zug | 140 bis 145 MB | 250 bis 300 MB | etwa 270 MB | 420 bis 620 MB | 116 bis 132 MB |

- Codex und Antigravity beschreiben Schritte auf ihre eigene Art, deshalb gibt Octomind den häufigen kurze Namen. Nicht aufgeführte Schritte
  behalten den Namen des Programms.
- Bei Claude Code trägt `cost` `"pending_work": true`, solange ein Subagent noch arbeitet. Ein weiterer Zug folgt.
- Für deine Tools gilt außerdem `timeout_seconds` des MCP-Servers. Die 3 Minuten von Antigravity kann nur eine Einstellung der Person
  erhöhen.
- `/model` und `/effort` akzeptieren, was das Programm anbietet, und lehnen den Rest namentlich ab. Welche Effort-Stufen es gibt, hängt vom
  Modell ab.
- Den Speicher haben wir am 25. Dezember 2026 unter Linux gemessen.

## Fehler

| Fehler | Was deine App tun sollte |
|--------|--------------------------|
| `engine_unavailable` | Nichts wurde angelegt. Sage, welches Programm fehlt, oder biete eine andere Engine an. |
| `engine_sign_in` | Bitte die Person, sich auf diesem Rechner anzumelden, und sende die Nachricht dann erneut. Die nächste Nachricht startet das Programm neu, und es liest die neue Anmeldung. Ein geänderter Schlüssel erfordert einen Neustart des Servers. |
| `engine_limit` | Zeige die Meldung und wiederhole nicht selbstständig: Das eigene Konto der Person ist aufgebraucht. |
| `engine_session_lost` | Beginne eine neue Sitzung mit neuer `session_id`. Das Programm hat das Gespräch gelöscht, und jede weitere Nachricht hier scheitert genauso. |
| `engine_failed` | Zeige die Meldung, sie enthält die Worte des Programms. Die Sitzung bleibt benutzbar. |
| `elicitation_gone` | Schließe das Formular: Auf diese Antwort wartet niemand mehr. |
| kein `code`, „is busy processing another request“ | Warte und sende erneut. Das passiert auch einige Sekunden nach einem Stopp, während ein Programm, das nicht reagiert hat, beendet wird. |

Fehler ohne `code` können auch die Anfrage betreffen, etwa einen fehlenden Anhang.

## Grenzen

- **Voller Zugriff.** Das Programm führt Befehle aus und ändert Dateien ohne Rückfrage, mit den Rechten des Nutzers des Servers.
  Es bekommt auch die Umgebung des Servers, außer `OCTOHUB_API_KEY`, `OCTOHUB_API_URL` und `OCTOMIND_SERVER_TOKEN`. Wer sich
  verbinden kann, kann es nutzen. Setze `OCTOMIND_SERVER_TOKEN` und betreibe einen Server je Person, in einem Container, wenn der
  Rechner noch anderes enthält. Siehe
  [Ein einziger Principal je Prozess](01-websocket-server.de.md#single-principal-per-process).
- **Eine Engine und ein Ordner je Sitzung.** Beides steht beim Anlegen der Sitzung fest. Sende in jedem `session`-Frame dieselbe `engine`.
  Um eines davon zu ändern, beginne eine neue Sitzung.
- **Keine Videos.** Bilder funktionieren mit jeder Engine; eine Nachricht mit Video wird abgelehnt.
- **Laufende Programme.** Jedes offene Gespräch hat sein eigenes Programm. Octomind erlaubt ihnen die Hälfte des Arbeitsspeichers des Rechners
  und rechnet 640 MiB für jedes, ein Rechner mit 4 GiB führt also drei aus. Wo es den Speicher nicht lesen kann (macOS und Windows),
  liegt die Grenze bei vier. Dann beendet es das am längsten untätige; sein Gespräch geht mit der nächsten Nachricht weiter.
  Arbeitende Programme werden dafür nie beendet, auch nicht oberhalb der Grenze.
- **Start.** Ein Programm, das nach 120 Sekunden nicht bereit ist, lässt den Zug mit `engine_failed` scheitern.
- **Lange Schritte.** Ein Text von mehr als 64 KiB in einem Schritt behält Anfang und Ende, mit einem Hinweis, wie viel weggelassen wurde.
- **Octomind-Funktionen, die nicht greifen.** Komprimierung, Plugins, Skills, Zeitpläne und Ausgabenlimits gehören zu
  Octominds eigener Engine. Eine fremde Engine nutzt, was sie selbst hat.

## Siehe auch

- [WebSocket-Server](01-websocket-server.de.md): alle Nachrichten, das Token, Fortsetzen und Beobachten.
- [Eine Engine hinzufügen](../dev/06-adding-an-engine.de.md): wie man ein weiteres Programm anbindet.
- [ACP-Protokoll](02-acp-protocol.de.md): die andere Richtung, bei der ein Editor oder ein anderer Agent Octomind ausführt.
- [Rollen](../usage/06-roles.de.md) und [MCP-Tools](../usage/07-mcp-tools.de.md): Anweisungen und Tools für eine Sitzung.
