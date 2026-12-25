# Adding an Engine: Connect Another Coding Program to Octomind

Connect a coding program so that every client of `octomind server` can run sessions on it. A program that speaks the
Agent Client Protocol needs one Rust file, one table row, recorded conversations and tests; no client changes.

An **engine** is the program that answers a session. Octomind is one, and drives five outside engines: Claude Code,
Codex, Antigravity, OpenCode and Pi. What a client sees of them is in
[Outside Engines](../integration/06-outside-engines.md).

The **Agent Client Protocol (ACP)** is JSON-RPC over a program's input and output. Here Octomind is the client and the
program is the agent. When an editor runs `octomind acp`, it is the other way round; that code is in `src/acp/` and has
nothing to do with this page.

## How the parts fit

```mermaid
flowchart LR
    client["App"] <-->|"WebSocket frames"| session["Session<br/>engine_session.rs"]
    session <-->|"requests, events"| driver["Driver<br/>acp/ or claude.rs"]
    driver <-->|"the program's own protocol<br/>over stdin and stdout"| program["Coding program"]
    session --> translate["Translator<br/>translate.rs"]
    program -->|"starts"| pipe["octomind engine-tools"]
    pipe <-->|"local socket"| tools["Tool server<br/>tools.rs"]
```

| Part | File | What it knows |
|------|------|---------------|
| Table of engines | `src/engine/mod.rs` | Id, name and programs of each engine, and which driver runs it. Also defines what goes between session and driver: `Launch`, `Request` and `Event` |
| Process | `src/engine/process.rs` | Starting and ending a program, its environment, the last line of its error output |
| ACP driver | `src/engine/acp/mod.rs` | The protocol all ACP programs share |
| Dialect | `src/engine/acp/<id>.rs` | What one ACP program does in its own way |
| Claude Code driver | `src/engine/claude.rs` | Claude Code's own stream of JSON lines |
| Translator | `src/engine/translate.rs` | Turning events into the frames clients know. Joins text and shortens long steps |
| Tool server | `src/engine/tools.rs` | Serving the tools of the session's MCP servers to the program |
| Session | `src/websocket/engine_session.rs` | Turns, stopping, resuming, idle programs, the record on disk |

Only a driver or a dialect may know which program is running. If a new program seems to need a change in the translator
or the session, the event it reports is probably the wrong one.

A turn runs like this:

1. The session starts the program with a `Launch`: folder, instructions, tool server, model, effort, and the id of the
   conversation to continue, if there is one.
2. It sends `Request::Prompt`.
3. The driver reports `Event`s: `Text`, `Thought`, `Step`, `Question`. A `Step` is always sent whole, as it stands now.
4. `Event::TurnEnded` closes the turn with an outcome and the tokens. The session sends the `cost` frame.

The driver sends `Event::Conversation` once the program has the conversation on disk. From then on the session can end
the program at any time and continue later by that id.

The tools reach every program the same way. The program starts `octomind engine-tools` as a local MCP server. That
command only passes bytes to the running server, which makes the call. Its address and a secret token are in its
environment.

## What a program must be able to do

| Requirement | Why |
|-------------|-----|
| Take messages on stdin and answer on stdout, for more than one turn | One program serves one conversation until it is idle and its memory is needed |
| Work without asking for permission, by a flag, a setting or a mode | Nobody may be there to answer. If it asks all the same, the person gets the question |
| Take a local MCP server and extra instructions at the start | Both belong to the session. They must not be written to the person's own settings |
| Say when a turn ends | Every client waits for the `cost` frame |
| Stop a turn within 5 seconds | After that Octomind ends the program |
| Continue a conversation in a new process, by an id | Idle programs are ended, and servers restart |
| Tell a missing sign-in and a used-up account from other errors | Clients offer a different way out for each |
| Be ready for the first message within 120 seconds | After that the turn fails |
| Exit when its stdin closes | It gets 3 seconds, then its processes are ended |

A program without one of these can still work if an option or a small adapter makes up for it. Pi has no way to receive
tools and instructions over ACP, so `acp/pi.rs` starts it through a launcher script that adds them.

## Steps for a program that speaks ACP

### 1. Write the dialect

Create `src/engine/acp/<id>.rs` with a type that implements `Dialect`, and declare the module at the top of
`src/engine/acp/mod.rs`. `opencode.rs` is the shortest one to start from. Four methods have no default:

| Method | What to return |
|--------|----------------|
| `prepare` | Adds arguments, environment and files to the command. If the program needs a file while it runs, return its `TempPath`: the file is deleted when the program ends. `instructions_file` in `src/engine/mod.rs` writes our instructions to one |
| `effort_option` | The id of the program's setting for reasoning effort |
| `describe` | Name, MCP server and arguments of a step. Return `octo` (`SERVER_NAME`) as the server for our own tools, so that clients see the real one |
| `failure_kind` | `SignIn`, `Limit` or `SessionLost` for an error the program reports, or `None` |

Clients may show a label of their own for names they know. Codex and Antigravity therefore report `shell`, `view`,
`edit` and `agent` for what is one of these; Claude Code, OpenCode and Pi keep their own tool names.

Override the others only where a recording shows that the default is wrong:

| Method | Override it when the program |
|--------|------------------------------|
| `takes_system_prompt` | accepts instructions in the request that opens the conversation |
| `session_meta` | wants something of its own in `_meta` of that request |
| `sign_in` | has to be told to use a key from the environment |
| `startup_text` | greets with a text about itself before its first answer |
| `can_resume` | has `session/load` but no `session/resume` |
| `full_access_mode` | gets full access by a session mode |
| `output_meta`, `raw_output` | puts the output of a step somewhere other than its content |
| `exit_code` | reports a failed command as completed |
| `was_stopped` | reports a stopped command as completed |
| `failure_in_text` | reports an error as part of the answer |
| `output_includes_thought` | counts thoughts as output tokens |
| `turn_running` | says when a turn it started by itself begins and ends |
| `own_turn_silence` | starts such turns without saying so |
| `outlives_turn` | ends its turn while a step goes on |
| `unnamed_text_is_remark` | sends remarks of its adapter as text without a message id |

Say why in a comment at each override. The next version of the program may make it unnecessary.

### 2. Add the row

Add the engine to `ENGINES` in `src/engine/mod.rs`:

```rust
Engine {
	id: "opencode",
	name: "OpenCode",
	programs: &["opencode"],
	driver: Driver::Acp(&acp::opencode::OpenCode),
},
```

`id` goes over the wire and into the session's record, so it cannot change later. `name` is what people read in errors.
The first entry of `programs` is started; all of them must be on `PATH` for the engine to count as installed. The
capability `engine_<id>_v1`, the check at `session` and the errors follow from the row.

### 3. Record conversations

The tests replay conversations with the program. Record them from the program itself: what an adapter sends often
differs from its documentation.

Save this as `record.mjs`. It runs a program and writes down every line in both directions:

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

Put a script with the program's name in a folder of its own, for example `/tmp/record/codex-acp`, and make it executable:

```sh
#!/bin/sh
exec node /tmp/record.mjs /tmp/codex-shell.jsonl /usr/local/bin/codex-acp "$@"
```

Start the server with that folder first on its `PATH`, and send the messages with the
[client from the integration guide](../integration/06-outside-engines.md#a-complete-client):

```bash
PATH="/tmp/record:$PATH" octomind server
```

In the result, `>` marks a line Octomind sent and `<` a line that came back:

```text
> {"jsonrpc":"2.0","id":"…","method":"session/prompt","params":{"sessionId":"…","prompt":[{"type":"text","text":"steps"}]}}
< {"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"…","update":{"sessionUpdate":"tool_call",…}}}
```

Before you add a recording to `tests/fixtures/engines/`, read it line by line. Remove keys, tokens, account names and
paths of your machine, and cut long lists such as the models. Keep the lines the test needs, unchanged and in order.

The shared tests in `src/engine/acp/mod_tests.rs` expect these files for every program:

| File | What was asked |
|------|----------------|
| `<id>-shell.jsonl` | Run `echo out-line; echo err-line >&2; pwd` |
| `<id>-fail.jsonl` | Run a command that writes `boom` and exits with code 3 |
| `<id>-edit.jsonl` | Write `notes.txt` with the lines `one`, `two` and `three`, read it, and change a line |
| `<id>-mcp.jsonl` | Call the tool `spike_echo` of an MCP server named `spike` with `{"text":"hello mcp"}` |
| `<id>-quota.jsonl` | Any message, with an account that has run out |

Record what else the program can do, too: a question, a stopped turn, a refused key, a thought, a command that goes on
after the turn. To get a refused key or an empty account at will, point the program at a small local server that answers
like the maker's API.

### 4. Add the tests

- Add the program to `PROGRAMS` in `src/engine/acp/mod_tests.rs`. The five recordings above now run for it.
- Add a test for each method you override, with the recording that made it necessary.
- Update the list of ids in `src/engine/mod_tests.rs`.

```bash
cargo test engine
```

The tests of the session itself in `src/websocket/engine_session_tests.rs` use `tests/fixtures/engine_stub.py`, a script
that stands in for `claude` and `codex-acp`. A new ACP program needs nothing there.

### 5. Try the program

Run a server you built with the real program and the client. Send a message, let it change a file, stop it during a
command, restart the server and send another message to the same session, call a tool of an MCP server, and start it once
without a sign-in. A recording shows none of the timing, and none of what a restart does.

## A driver of its own

A program needs its own driver when ACP is not available or not allowed. Claude Code is the one case so far. Its ACP
adapter is built on Anthropic's Agent SDK, and Anthropic does not let other products offer a sign-in with a Claude plan
through [that SDK](https://code.claude.com/docs/en/agent-sdk/overview) without approval. So Octomind runs Claude Code
itself, in its streaming mode.

Such a driver is a module beside `claude.rs` with two functions, a variant of `Driver`, and an arm for each in
`Engine::run`:

- `prepare` adds arguments, environment and files to the command.
- `converse` reads requests and the program's output until one of them ends, and sends events.

The events are the same as for ACP. The driver must also:

- fail with `START_TIMEOUT` if the program does not get ready;
- answer each `Request::SetModel` and `Request::SetEffort` once;
- report `Event::TurnStarted` before the events of a turn nobody asked for;
- return `Ended::Silent` when the program closes its output. The session then shows the last line of its error output.

Write an adapter to ACP instead if other clients could use it too.

## Checklist

- [ ] The dialect or driver is the only code that names the program.
- [ ] Full access is set on every start, also when a conversation continues.
- [ ] Nothing is written to the person's own settings, and the token of the tool server is not in the arguments of a
      command: every user of the machine can read those.
- [ ] A missing sign-in, a used-up account and a lost conversation each give their own code.
- [ ] A failed command is a failed step, with its exit code.
- [ ] A stop ends the turn within 5 seconds, and the next message works.
- [ ] A call to one of our tools may take minutes. Raise the program's limit if it has one.
- [ ] The memory of the program after a turn is measured. If it is more than 640 MiB, raise `ENGINE_MEMORY_KIB` in
      `src/websocket/engine_session.rs`.
- [ ] The five recordings and the tests are in, without private data.
- [ ] The tables in [WebSocket Server](../integration/01-websocket-server.md#outside-engines) and
      [Outside Engines](../integration/06-outside-engines.md) have the program.

## See also

- [Architecture](02-architecture.md): where the engines sit in the source tree.
- [Building from Source](01-building-from-source.md): builds, tests and checks.
- [WebSocket Server](../integration/01-websocket-server.md): the frames the translator produces.
- [Agent Client Protocol](https://agentclientprotocol.com): the protocol's own site.
