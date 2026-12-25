# Architecture of the Octomind AI Agent Runtime

Use this contributor guide to trace a request from CLI configuration through sessions, MCP tools, and plugins in the
Octomind runtime. It maps the runtime boundaries you need to preserve when changing code.

## Entry Points and Session Setup

`src/main.rs` parses the clap subcommand and loads `Config` before dispatching to `src/commands/`. Bare `octomind` uses
the default `run` arguments.

| Mode | Command handler | Session setup |
|------|-----------------|---------------|
| Interactive or piped CLI | `src/commands/run.rs` | `src/session/chat/session/main_loop.rs` |
| WebSocket | `src/commands/server.rs` | `src/websocket/server.rs` |
| ACP stdio | `src/commands/acp.rs` | `src/acp/agent.rs` |
| External workflow | `src/commands/workflow.rs` | child `octomind run --format jsonl` processes driven by `src/workflow/proc.rs` |

All transports pass the role and a `SessionMode` to `init_session_services` in `src/session/context.rs` inside
`with_session_id`. The callers are CLI `init_session_runtime` (interactive and piped), ACP `new_session` and
`load_session` (not `initialize`), and WebSocket bind and reload from disk. Add session-keyed state there and
release it in `cleanup_session`, not in a single transport. Spawned session work must enter `with_session_id` too.

MCP elicitation is the exception: each transport sets its answerer based on how the user can respond. The
interactive CLI sets it again on session switches. See [MCP elicitation](03-mcp-server-development.md#elicitation)
for answerer ownership, routing and cleanup.

The CLI `run` path owns the `octomind send` IPC listener and configured webhook listeners. ACP and WebSocket
use their own transports and spawn inbox monitors for asynchronous schedule and job events.

Start a session or select a transport with these entry points (run each separately):

```bash
octomind login
octomind run --name architecture-notes
printf '%s\n' 'Explain the session initialization contract.' | octomind run --format jsonl
octomind acp
octomind server --host 127.0.0.1 --port 8080
```

`run` accepts a role/tag positional argument, not a message argument. Piped prompts come from stdin; `--format plain`
and `--format jsonl` explicitly select non-interactive output. ACP expects a client speaking its stdio protocol; the
WebSocket command listens for clients rather than reading a terminal prompt. For workflow definitions, see
[Workflows](../usage/09-workflows.md).

### Hosted ACP and Runs Without Replies

A tap run or an ACP entry in `[[commands]]` goes through `run_acp_command` in `src/acp/driver.rs`. Its `open_peer`
uses `AcpCommand::parse` and `Agent::start` in `src/acp/hosted.rs` to serve this binary's own ACP command on
another thread over an in-memory pipe when it would see the same environment. The same driver starts a child
process for another executable, sandboxing, `--resume-recent`, a different working directory, an already-hosted
agent ID, or conflicting launch settings for a same-named connected MCP server (`runs_with_other_launch`).

Hosted agents share the process, not the session: they use session-local tool maps and served-session telemetry.
Keep ACP writes to process-wide flags out of the host: `initialize` checks `on_agent_thread()`, and
`is_hosted()` also recognizes session tasks off that thread. Hosted diagnostics go to
`acp-debug.log`. A hosted agent's release-mode panic aborts the whole process, and its MCP connections stay open
until the process exits.

`no_reply_section` in `src/session/prompt.rs` injects `<delegated_run>` for agents driven by Octomind, including
hosted and tap agents, or `<autonomy>` for other non-interactive or JSONL runs, including workflow steps.
Interactive CLI, WebSocket and ordinary IDE ACP sessions get neither. The delegated flag comes from the ACP
client identity in `initialize` or from `is_hosted()` (see `is_delegated` in `src/agent/inputs.rs`).
Both sections share `NO_REPLY_RULES`. Change and test those rules across models in the runtime, not in tap
prompts, skills or workflow steps; those should specify only actions requiring explicit approval and
any domain-specific default when approval cannot be requested.

## Configuration and Roles

`Config::load` in `src/config/loading.rs` chooses the config path, upgrades that file when needed, then merges all TOML
files in its directory. `config.toml` loads first, ordinary siblings alphabetically next, and `mcp-*.toml` files last.
Tables deep-merge; arrays of tables concatenate and keep the last whole entry for each `name`; scalar arrays replace
earlier arrays. Deserialization, role-map construction, and validation follow. `OCTOMIND_CONFIG_PATH` selects a file and
its sibling directory, not an isolated single-file load.

`Config::get_merged_config_for_role` in `src/config/merge.rs` selects servers referenced by the role or matched through
exact-string `auto_bind`. A non-empty role `allowed_tools` list filters explicit `server_refs`. For servers added
through `auto_bind`, resolution can append `"<server>:*"` to that list, but this does not bypass the server's own
`tools` filter or the global `[mcp].allowed_tools` allowlist. Keep the global filter separate across merges.
Drop a server when the filters grant it no tools; an empty server `tools` list means *all*, not *none*.

Interactive CLI roles normally get an overlay for `schedule` and `monitor`; piped, ACP, and WebSocket paths retain
the ordinary role merge. When an authored role has an immutable tool-to-server grant map, neither auto-binding,
re-merging, nor overlays can broaden those grants.

For example, add this role to a sibling `roles.toml` in your config directory. The full role definition is needed when
replacing a same-name entry; names match exactly.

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

### Model Purposes

Octomind makes model requests for two purposes, represented by `ModelPurpose` in `src/providers.rs`. The enum still has a
`Supervisor` variant, which is part of the contract with the Octomind hub; no octomind code sends it now.

| Purpose | Configuration owner | Typical callers |
|---------|---------------------|-----------------|
| Main | `[model]`, with role profile and runtime name overrides | normal session and workflow-step requests |
| Compression | `[compression.model]` | conversation compression |

The complete `[model]` profile is the inheritance baseline. Role and `[compression.model]` tables
are partial overrides. The shipped default for both purposes is `octohub:auto`, authenticated through `octomind login`
as shown above. `src/config/model.rs` resolves missing override fields against the main profile; the explicit
compression default comes from `config-templates/default.toml`. A plugin such as Besydr uses its own model settings.

## MCP Activation and Tool Routing

The runtime routes these builtin servers:

| Server | Tool surface |
|--------|--------------|
| `core` | Code mode (`code` and catalog search); `recall` when attention or attention governance is enabled; `context` in a delegated session |
| `orchestration` | `tap`, `schedule`, `monitor` |
| `runtime` | `mcp`, `skill`, `capability` management |
| `local` | Executable project tools under `<workdir>/.agents/tools/` |

`initialize_servers_for_role_with_callback` starts configured stdio and HTTP servers and reports progress.
`tool_map::initialize_tool_map` then maps each visible tool name to its server configuration. A call flows through
`execute_tool_call` and `try_execute_tool_call`; builtin calls reach `route_builtin_tool`, while external calls are
forwarded through `mcp::server::execute_tool_call`.

Two inventories exist. `get_available_functions` returns every callable tool and serves routing and display.
`get_model_functions` returns what the model is sent. With `[mcp] code_mode` on (the default) that is the builtin tools
and, when the session has external tools, `code`. External tool names form a catalog in the `code` description.
When that catalog is longer than `mcp_response_tokens_threshold` tokens (20000 by default, `0` removes the limit),
`src/mcp/code/mod.rs` sends a list of servers instead and adds the `search_tools` tool; scripts can also look up a
server with `help("server")`. A script's tool calls go back through
`execute_tool_call`, so guardrails and the `tool.before` check apply to each of them.

Dynamic MCP servers update the tool map at runtime. Their registries are session-keyed when a session
context is active, and execution checks reject a dynamic tool owned by another session. Project-local executable tools
under `<workdir>/.agents/tools/` use the synthetic `local` server and are revalidated against the current workdir.

## Session Context and Asynchronous Input

`src/session/context.rs` keys the inbox, tap-run state, skills, schedules, private tap roles, dynamic MCP
servers, and other runtime services by session ID. This keeps concurrent ACP and WebSocket sessions from sharing their
logical queues even where underlying MCP connections are shared. `target_tool_map` in `src/mcp/tool_map.rs`
can share the process map for matching configurations; hosted sessions and sessions with differing tool configs
use their own maps.

Asynchronous external input enters `src/session/inbox.rs` as an `InboxMessage` with a typed source such as schedule,
monitor, background agent/job, tap run, skill, inject, webhook, guardrail hook, or validator. Plugin notes have separate
paths; they are not all inbox messages. CLI daemon, ACP, and WebSocket loops drain the queue and run
the same AI response pipeline for each injected turn.

For a CLI daemon, leave the first command running and send from another terminal:

```bash
printf '%s\n' 'Wait for the next request.' | octomind run --name architecture-demo --daemon --format jsonl
```

```bash
octomind send --name architecture-demo 'Explain which session services are initialized.'
```

Unix IPC sockets live under `$XDG_RUNTIME_DIR/octomind` or the system temporary directory with a UID suffix; Windows
uses named pipes. These are host-local, even if persistent data is shared (`src/directories.rs`,
`src/commands/send.rs`).

### User Turns and Async Tool Calls

A turn handles slash commands first, then runs skill activation for user input before the prompt reaches the
guardrails, pipe, workflows and layers. Keep `run_activation` in both CLI loops, ACP `prompt`, WebSocket
`handle_user_message`, and inbox user turns in `add_inbox_batch`. Inline tap capabilities activate skills too.
Start at `src/session/chat/session/api_executor.rs` for model requests and `src/session/chat/response.rs` for
response processing, the tool loop and `run_validators`.

Eligible tool calls that outlast `mcp.async_yield_seconds` may continue as background jobs (`0`, the default, turns
this off).
`src/session/chat/response/async_calls.rs` owns the yield, hand-off, running receipt and `wait` logic.
Results are stored in `src/session/background_jobs.rs` and rejoin the transcript through
`add_late_tool_results` in `src/session/chat/response/tool_execution.rs`. `project_async_results` in
`src/providers.rs` shapes them for providers with and without native async support.

### Output Surfaces

Output sinks in `src/session/output.rs` use `ServerMessage` from core `src/protocol.rs`, independent of the
`server` feature:

- `SilentSink` discards structured events because CLI rendering happens separately.
- `JsonlSink` serializes one server message per stdout line.
- `WebSocketSink` forwards server messages through a channel.

ACP translates the same internal events into ACP `session/update` notifications and extension metadata rather than
serializing WebSocket JSON on stdout.

## Persistence and Compression

Each session uses an append-only zstd-compressed JSONL log resolved by `src/session/logger.rs`.
`src/session/persistence.rs` replays summaries, messages, command records, compression/restoration points, and retained
knowledge. Plan and schedule modules separately restore their snapshots from the same log.

The compression orchestrator is `check_and_compress_conversation` in `src/session/chat/conversation_compression/`.
Automatic runs normally wait until the context passes a token level that Octomind adapts (the fire line). A finished
plan task, or an expired prompt cache when you send a new message, can start one earlier. A cooldown can delay a run,
though not past the context limit. `/done` uses the same engine with `CompressionTrigger::Done`. A
successful compression writes a `COMPRESSION_POINT`, stores the new state, keeps a limited amount of critical knowledge,
and normally keeps a lossless archive of what the summary leaves out. PACT is the compression mode that
`compression.attention.enabled` or `compression.attention.governance.enabled` turns on (the second is on by default). In `conversation_compression/apply.rs`, an optional PACT compression aborts
if archive verification fails; a forced one can continue after a storage failure, without exact recall for that cycle.

In the interactive `architecture-notes` session above, finish the task and compress the conversation, then exit:

```text
/done
/exit
```

```bash
octomind run --resume architecture-notes
```

`/done` has both CLI/ACP prompt interception and a shared command handler for ACP extension and WebSocket command
messages. See [Compression](../usage/08-compression.md) for the user-facing behavior.

### Plugins and observability

Supervising and learning are not part of octomind. A plugin is a separate program that octomind sends events to (session
start, each prompt, before and after tool calls, the end of a turn) and whose answers it applies; the host is
`src/plugins/` and the config entry is `src/config/plugins.rs`. A new config lists one plugin, Besydr. The pieces octomind
kept from the old built-in supervisor are `src/session/accounting/`, `src/session/self_report.rs`,
`src/session/recite.rs`, `src/session/notice.rs`, `src/session/repeat_guard.rs`, `src/mcp/tool_shape.rs`,
`src/acp/handback.rs`, and `src/plugins/workdir.rs`. See [Besydr plugin](../usage/14-supervisor.md) and
[Learning](../usage/13-learning.md) for the user-facing side.

Octomind keeps the `max_identical_rounds` hard stop, guardrails, compression and plan state (shown by `/plan`).
Do not infer one observability sink's contents from another:

- **Accounting:** `src/session/accounting/` tracks spending on a session's behalf by plugins and background
  compression, shown in `/info` and in the cost record's `supervisor_accounting` section.
- **Persistence:** `SessionInfo` in `src/session/mod.rs` is the persisted session record. Add a metric there only
  if it must survive restart; use `#[serde(default)]` and cover resume. Ephemeral state can stay session-keyed.
- **Telemetry:** `Event` in `src/telemetry.rs` defines the anonymous wire schema. Use `record_count` with a fixed
  `Count` variant, not a string from user config. A `SessionScope::Served` row takes its task-local session's
  counts in `record_session`; the `Process` row takes the rest. For a new wire field, check the producer and the receiver's field
  allowlist in `../octomind-api/app/src/Telemetry/EventModel.php`. Audit the CLI exit and session switch, ACP
  disconnect, WebSocket close, exit and server shutdown, and workflow telemetry (`record_workflow`).
  The panic hook writes an error row with `error_kind = "panic"` and a source-only `location` to
  `telemetry-crashes.jsonl` for the next run to send; never record a user path there.

```text
/info
```

## Troubleshooting and Error Boundaries

- Command and setup layers use `anyhow::Result` with contextual errors.
- MCP parameter and tool failures return `Ok(McpToolResult::error(...))` so the model receives a recoverable tool error.
- Central routing/cancellation may return a hard `Err`, which the response pipeline surfaces at the transport boundary.
- ACP reserves stdout and stderr for protocol traffic; tracing and structured protocol errors go to files under the
  Octomind logs directory.

When a tool is missing, inspect the role's `server_refs`, exact `auto_bind` tag, and `allowed_tools`, then the mapping
in `src/mcp/tool_map.rs`. Inside a session, start with:

```text
/mcp
/loglevel debug
```

When adding session state, find every initializer and cleanup path before editing:

```bash
rg -n 'init_session_services|cleanup_session' src/session src/acp src/websocket
```

## Source Layout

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

Tests generally live in sibling `*_tests.rs` files and are attached with an explicit `#[path = "..."]` module
declaration.

## Key Dependencies

- `octolib`: provider implementations, model metadata, and local embeddings
- `rmcp`: MCP clients and protocol types
- `agent-client-protocol`: ACP types and stdio connection loop
- `tokio`: asynchronous runtime, tasks, processes, networking, and channels
- `clap`: CLI parsing
- `serde`, `serde_json`, and `toml`: configuration and protocol serialization
- `hyper`: webhook HTTP server
- `tokio-tungstenite`: WebSocket transport
- `crossterm`: interactive terminal input box (raw keys, bracketed paste, redraw of the live rows)

## See also

- [Building from Source](01-building-from-source.md)
- [MCP Server Development](03-mcp-server-development.md)
- [Adding an Engine](06-adding-an-engine.md)
- [Configuration Reference](../reference/03-config-reference.md)
- [ACP Integration](../integration/02-acp-protocol.md)
- [WebSocket Server](../integration/01-websocket-server.md)
