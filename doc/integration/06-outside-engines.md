# Outside Engines: One Client for Claude Code, Codex and More

Write one client and let your app or bot talk to six coding programs, from Claude Code and Codex to Octomind itself, in
the same JSON messages. `octomind server` runs a session on Octomind or on Claude Code, Codex, Antigravity, OpenCode or
Pi, and your client does not have to know the differences.

An **engine** is the program that does the thinking and the work in a session. An **outside engine** is one of the five
that are not Octomind. This page is for people who build a client. The messages themselves are in
[WebSocket Server](01-websocket-server.md#outside-engines); to add another program, read
[Adding an Engine](../dev/06-adding-an-engine.md).

## What your client gets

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

With every engine your client can:

- send a message and read the answer as it is written (`assistant`), what the program thinks (`thinking`), and each
  command, file change or tool call with its result (`tool_use`, `tool_result`);
- stop a turn (`cancel`). A **turn** is everything between a message and the `cost` frame that ends it;
- show a question of the program to the person and send the answer back (`elicitation`, `elicitation_response`);
- send pictures with a message (`attachments`);
- continue the conversation later, also after a restart of the server, by using the same `session_id`;
- read or change the model and the effort (`command` with `model` or `effort`);
- give the program tools of your own (see [Your own tools and instructions](#your-own-tools-and-instructions)).

The program is the maker's own, unchanged. It uses its own models, its own tools and its own files. Octomind starts it,
passes messages, and translates what it says.

## Installation

Install the programs you want on the machine that runs `octomind server`, for the same user. The server finds them on
its `PATH` and looks again on every connection, so a newly installed program needs no restart.

| Engine | Install | Version our tests were recorded with |
|--------|---------|--------------------------------------|
| `claude` | `npm install -g @anthropic-ai/claude-code` | 2.1.358 |
| `codex` | `npm install -g @agentclientprotocol/codex-acp` | 2.18.0 |
| `antigravity` | [Antigravity CLI](https://antigravity.google/docs/cli/acp), as `agy` | 1.6.4 |
| `opencode` | `npm install -g opencode-ai` | 1.19.6 |
| `pi` | `npm install -g @earendil-works/pi-coding-agent pi-acp` | 1.11.0, with `pi-acp` 0.0.36 |

`codex-acp` and `pi-acp` are adapters: small programs that give Codex and Pi a protocol another program can speak.
`codex-acp` brings its own copy of Codex. Install `@openai/codex` as well if you want the `codex` command for signing
in. Pi does not work as an engine on Windows.

## Sign-in and payment

The person who uses the program pays its maker, by a plan or by an API key. Octomind adds nothing to that bill and
cannot see it: `session_cost` is always `0`.

Sign in once in a terminal on that machine, as the user that runs the server. Every session of the server then uses this
sign-in. Or put a key in the environment of `octomind server` and restart it.

| Engine | Sign-in in a terminal | Key in the environment |
|--------|-----------------------|------------------------|
| `claude` | `claude auth login` | `ANTHROPIC_API_KEY` |
| `codex` | `codex login` | `CODEX_API_KEY` or `OPENAI_API_KEY` |
| `antigravity` | `agy login --no-browser` | `GEMINI_API_KEY` |
| `opencode` | `opencode auth login` | the variable of the model provider you use |
| `pi` | `pi auth login <provider>` | the variable of the model provider you use |

A key for Codex is passed on at every start, and Codex stores it in its login file. When the variable is gone, Octomind
signs Codex out again, but leaves a sign-in the person made alone.

The makers have rules for products built on their programs. Read them before you ship. As of 25 December 2026:

- Anthropic asks that each end user signs in with their own key or plan, and that you do not pay for or resell Claude
  use on their behalf ([Claude Code legal page](https://code.claude.com/docs/en/legal-and-compliance)).
- OpenAI says that signing in through the Codex app server, which `codex-acp` runs, "has never been permitted for
  commercial or hosted services" ([Codex app server](https://learn.chatgpt.com/docs/app-server)).
- Google permits running the unmodified Antigravity through its supported interfaces, and forbids sharing one person's
  access among several users ([Antigravity terms](https://antigravity.google/terms)).

## A complete client

This client needs Node.js 22 or later and no packages. It lists the installed engines, opens a session on the one you
name, sends a message, prints text and steps, asks you the program's questions, and stops the turn on Ctrl+C.

Save it as `engine-client.mjs`:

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

Start the server, then the client in the folder the program should work in:

```bash
octomind server --port 8080
```

```bash
node engine-client.mjs
node engine-client.mjs claude "Which files are in this folder?"
```

The first command prints the installed engines:

```text
usage: node engine-client.mjs <engine> "<message>"
installed: claude, codex, opencode, pi
```

A turn with one step looks like this. The text is from a test with a stand-in for the model:

```text
I will run it.
> Bash {"command":"echo out-line; echo err-line >&2; pwd","description":"Run a test command"}
  done: out-line
err-line
/tmp/work
It ran.
turn over, tokens so far: 13084
```

Four things in this client are easy to get wrong:

- **The list of engines comes from `observe`.** The `observing` frame lists `engine_<id>_v1` for each installed engine.
  The answer to a `session` frame lists them too, but that frame creates a session.
- **The `cost` frame ends a turn, not the last text.** A failed turn sends `error` first and then `cost`. Only a request
  that was refused before its turn began has no `cost`. Its `error` has no `stream_seq`.
- **A question can outlast its turn.** Codex may go on without the answer and end the turn. An answer sent later starts
  another turn, which opens with an `injected` frame and ends with a `cost` frame without `request_id`.
- **`thinking` replaces, `assistant` adds.** Each `thinking` frame of an outside engine holds the current thought so far,
  cut to its last 2 KB. This client leaves thoughts out.

The client declines questions that hold no form, such as a request to open a web page. It also ends when the connection
drops. An app should connect again and send `resume`; see
[Stream position and resume](01-websocket-server.md#stream-position-and-resume).

If the server has a token (`OCTOMIND_SERVER_TOKEN`), pass it when you connect. This second argument works in Node.js;
browsers do not have it:

```js
new WebSocket(server, { headers: { Authorization: `Bearer ${token}` } });
```

## Your own tools and instructions

Name a [role](../usage/06-roles.md) in the `role` field of the `session` frame. The program gets two things from it: the
role's `system` text, added to the program's own instructions, and the tools of the role's MCP servers. **MCP** is the
Model Context Protocol, a common way to offer tools to a model.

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

Octomind makes the calls itself and does not hand the program the settings of your MCP servers. In `tool_use` such a call has
the tool's name and your server's name in `server`. A call of the program's own tools has the engine's id there.
Octomind's built-in tools are not offered to outside engines.

## Differences between the engines

| | Claude Code | Codex | Antigravity | OpenCode | Pi |
|---|---|---|---|---|---|
| Names in `tool` | its own, such as `Bash` | `shell`, `view`, `edit`, `agent` | `shell`, `view`, `edit`, `agent`, `update_plan` | its own, such as `bash` | its own, such as `bash` |
| Questions to the person | the turn waits | may outlast the turn | the turn waits | none seen in our tests | none seen in our tests |
| Turns it starts by itself | after background work | after a late answer | after a server it left running ends | not reported | not reported |
| Token counts in `cost` | yes | yes | yes | yes | always 0 in our tests |
| Longest call of one of your tools | no limit set | 15 minutes | 3 minutes | 15 minutes | 15 minutes |
| Memory after one short turn | 140 to 145 MB | 250 to 300 MB | about 270 MB | 420 to 620 MB | 116 to 132 MB |

- Codex and Antigravity describe steps in their own way, so Octomind gives the common ones short names. Steps not listed
  keep the program's name.
- With Claude Code, `cost` carries `"pending_work": true` while a subagent still works. Another turn will follow.
- For your tools, `timeout_seconds` of the MCP server applies as well. Only a setting of the person can raise the 3
  minutes of Antigravity.
- `/model` and `/effort` accept what the program offers and refuse the rest by name. Which efforts exist depends on the
  model.
- We measured the memory on 25 December 2026 on Linux.

## Errors

| Error | What your app should do |
|-------|-------------------------|
| `engine_unavailable` | Nothing was created. Say which program is missing, or offer another engine. |
| `engine_sign_in` | Ask the person to sign in on that machine, then send the message again. The next message starts the program anew, and it reads the new sign-in. A changed key needs a restart of the server. |
| `engine_limit` | Show the message and do not retry by yourself: the person's own account ran out. |
| `engine_session_lost` | Start a new session with a new `session_id`. The program deleted the conversation, and every further message here fails the same way. |
| `engine_failed` | Show the message, which has the program's own words. The session stays usable. |
| `elicitation_gone` | Close the form: nobody waits for this answer any more. |
| no `code`, "is busy processing another request" | Wait and send again. This also happens for a few seconds after a stop, while a program that did not react is being ended. |

Errors without a `code` can also be about the request, such as an attachment that is missing.

## Limits

- **Full access.** The program runs commands and changes files without asking, with the rights of the server's user.
  It also gets the server's environment, except `OCTOHUB_API_KEY`, `OCTOHUB_API_URL` and `OCTOMIND_SERVER_TOKEN`. Anyone
  who can connect can use it. Set `OCTOMIND_SERVER_TOKEN`, and run one server per person, in a container if the
  machine holds anything else. See
  [Single principal per process](01-websocket-server.md#single-principal-per-process).
- **One engine and one folder per session.** Both are fixed when the session is created. Send the same `engine` on every
  `session` frame. To change either, start a new session.
- **No videos.** Pictures work with every engine; a message with a video is refused.
- **Running programs.** Each open conversation has its own program. Octomind allows half of the machine's memory for them
  and counts 640 MiB for each, so a machine with 4 GiB runs three. Where it cannot read the memory (macOS and Windows),
  the limit is four. Then it ends the one that has been idle longest; its conversation continues with the next message.
  Programs that are working are never ended for this, even above the limit.
- **Start.** A program that is not ready after 120 seconds fails the turn with `engine_failed`.
- **Long steps.** A text longer than 64 KiB in a step keeps its beginning and end, with a note of how much was left out.
- **Octomind features that do not apply.** Compression, plugins, skills, schedules and spending limits belong to
  Octomind's own engine. An outside engine uses what it has itself.

## See also

- [WebSocket Server](01-websocket-server.md): every message, the token, resuming and observing.
- [Adding an Engine](../dev/06-adding-an-engine.md): how to connect another program.
- [ACP Protocol](02-acp-protocol.md): the other direction, where an editor or another agent runs Octomind.
- [Roles](../usage/06-roles.md) and [MCP Tools](../usage/07-mcp-tools.md): instructions and tools for a session.
