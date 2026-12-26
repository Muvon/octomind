# Octomind — AGENTS.md

Octomind is a single Rust binary for interactive and piped CLI sessions, ACP stdio agents, and WebSocket sessions.

- **Config → role → tools.** The resolved role determines which MCP servers and tools a session can use.
- **Input → session → response.** Transports share the turn pipeline. The task-local `SessionId` scopes session services.
- **Runtime → plugins.** Octomind owns the model/tool loop, compression and guardrails; Besydr handles supervision and learning.

For module boundaries, see the [source layout](doc/dev/02-architecture.md#source-layout). Before opening a PR, use the [validation checklist](CONTRIBUTING.md#validation-checklist).

## Where to start

| Task | Code entry point |
|---|---|
| Config defaults, loading or role merge | `config-templates/default.toml` → `src/config/{loading,merge,migrations}.rs`; missing tool? Check [MCP permissions](doc/dev/02-architecture.md#configuration-and-roles) |
| Session setup, cleanup or resume | `src/session/context.rs` → [transport callers and lifecycle](doc/dev/02-architecture.md#entry-points-and-session-setup) |
| Add or route a slash command | `src/session/chat/session/commands/mod.rs` → `process_command`; registry in `src/session/chat/commands.rs` |
| Turn processing or activation | `src/session/chat/session/api_executor.rs` → `src/session/chat/response.rs`; hooks in `src/mcp/runtime/skill_auto.rs` |
| Add an MCP tool or debug routing | `src/mcp/{core/functions,orchestration/mod,runtime/mod}.rs` → `src/mcp/tool_map.rs` and `src/mcp/mod.rs`; see [MCP server development](doc/dev/03-mcp-server-development.md) |
| Code mode or tool discovery | `src/mcp/mod.rs` → `get_model_functions`; catalog, type checker and sandbox in `src/mcp/code/` |
| Async tool calls, `wait` or late results | `src/session/chat/response/async_calls.rs` → [job storage, transcript and provider handoffs](doc/dev/02-architecture.md#user-turns-and-async-tool-calls) |
| MCP elicitation | `src/mcp/{elicitation,client}.rs`; [answerer ownership and routing](doc/dev/03-mcp-server-development.md#elicitation) |
| Taps, hosted ACP or no-reply prompts | `src/agent/`, `src/acp/{driver,hosted}.rs` and `src/session/prompt.rs` → `no_reply_section` |
| Compression, guardrails, layers or pipes | `src/session/chat/conversation_compression/`; `src/session/{guardrails,pipe}.rs` and `src/session/layers/` |
| Plugins, accounting or telemetry | `src/plugins/`, `src/config/plugins.rs`, `src/session/accounting/`, `src/telemetry.rs` |
| Transport events and output | `src/protocol.rs` and `src/session/output.rs` |
| Embedding model, protocol or tests | [Keep the Besydr copy in sync](CONTRIBUTING.md#embedding-changes) |

## Conventions

- Initialize session state in `init_session_services` under `with_session_id`;
  tear down through `cleanup_session`. Check CLI, ACP new/load, and WebSocket bind/reload. Elicitation answerers are transport-owned.
- Propagate session context to spawned work. Run skill activation for user turns on every transport and through the inbox.
- Keep the shared `/done` handler: WebSocket and ACP extension commands bypass the CLI and ACP prompt intercepts.
- Change defaults in `config-templates/default.toml` first. For key changes, bump the version, migrate and test upgrades.
  For CLI flags, config keys, install or login changes, [update installed skills and evidence](CONTRIBUTING.md#new-config-field).
- Validate at the MCP boundary; handlers return `Ok(McpToolResult::error(...))` on failure. Only suggest a better tool if it is enabled.
- For new Rust files, use the [Apache header](CONTRIBUTING.md#copyright-header) and sibling `*_tests.rs` files.
  Follow the [logging conventions](CONTRIBUTING.md#logging) and [commit format](CONTRIBUTING.md#commit-messages).

## Never

- Never gate shared commands (`run`, `workflow`, `acp`, `compact`) behind `tui` or `server`.
  Gate [dependency-specific items or modules](CONTRIBUTING.md#build-and-platform-boundaries) and explain OS-specific test exclusions.
- Never hold a `std::sync::Mutex` guard across `.await`.
- Never bypass the [crate’s I/O macros](CONTRIBUTING.md#print-macros) with `std::println!` or `std::eprintln!`.

## Commands

### Validation on dev

Run builds, checks and tests locally by default. See [setup and focused checks](doc/dev/01-building-from-source.md).
If your working tree auto-syncs to a dev host, run them only on that host.

```bash
ssh dev 'cd /home/box/work/muvon/octomind && make dev'
```

For token-efficiency benchmarks, use the [benchmark protocol](bench/README.md).

## Done

For remote validation, verify that both hosts have the same commit SHA and that all changed build inputs
(including new files) match in path and content.
`make dev` must exit 0. CI tests the pushed commit.
A focused test or the exit status of a log-printing command is not a gate result.
