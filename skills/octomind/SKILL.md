---
name: octomind
description: Delegate coding to the Octomind CLI — a token-efficient, model-agnostic coding agent. Use when the user asks to use Octomind, or to hand off features, fixes, refactors, reviews, or long-running coding work to an external agent.
license: Apache-2.0
compatibility: Requires the octomind CLI (Linux, macOS, Windows) and model access via `octomind login` or a provider API key
metadata:
  author: Muvon
  version: "1.0.0"
---

# Octomind CLI

Use Octomind as an autonomous coding worker orchestrated by Hermes terminal/process tools. Octomind is an open-source,
model-agnostic coding agent in one Rust binary, built for long autonomous runs at low token cost (adaptive cache-aware
context compaction, out-of-band planning and loop detection).

## When to Use

- User explicitly asks to use Octomind
- You want an external coding agent to implement, fix, refactor, or review code
- Long-running coding sessions where token cost matters
- Parallel task execution in isolated workdirs/worktrees

## Prerequisites

- Install: follow https://github.com/muvon/octomind/blob/master/doc/usage/01-installation.md — Homebrew
  (`brew install muvon/tap/octomind`), `cargo install octomind`, or a release binary from
  https://github.com/muvon/octomind/releases
- Servers and CI without a terminal: the release's `octomind-headless-<version>-<target>` archive (no interactive
  session) or `octomind-server-<version>-<target>` (adds `octomind server`)
- Model access: `octomind login` (Octomind Cloud), or set a provider key such as `OPENROUTER_API_KEY` and choose that
  provider's model in `~/.local/share/octomind/config/config.toml`
- Verify: `octomind --version`
- Git repository for code tasks (recommended)

## One-Shot Tasks

`octomind run` takes no message argument — its positional argument is the agent name. Pipe the task through stdin; piped
input runs non-interactively and exits when the work is done:

```
terminal(command="echo 'Add retry logic to API calls and update tests' | octomind run developer --format plain", workdir="~/project")
```

Machine-readable events instead of text:

```
terminal(command="echo 'List the TODO items in src/' | octomind run developer --format jsonl", workdir="~/project")
```

Force a specific model:

```
terminal(command="echo 'Refactor the auth module' | octomind run developer --format plain --model openrouter:anthropic/claude-sonnet-4", workdir="~/project")
```

Restrict file writes to the working directory with `--sandbox`.

When automatic skill activation loads nothing, Octomind can suggest relevant skills to a model with access to the skill tool.
Set `[skills].activation_advice` to `false` to disable these suggestions without disabling automatic or manual skill loading.

The optional Besydr plugin checks completion before a turn may end, plans, condenses tool output and learns lessons. It is
listed in a new config and downloaded on first use; set `enabled = false` on its `[[plugins]]` entry (or remove the entry)
to run a plain agent loop. Its settings live in Besydr's own config file; see https://besydr.com/docs.
It uses two models of its own, `octohub:auto` by default, which need a hub login. `octomind configure` does not change
them; after you pick your own provider it offers to run `besydr configure`, which does.

Background jobs (such as long shell commands) have no time limit and no settings. A job still running after about 3 minutes sends a status check with its latest output, then again at about 9, 21 and 45 minutes, each pause twice as long. The result still arrives by itself, so do not poll. Stop a job that is stuck, too broad or no longer needed with `monitor` action `stop` and its ID. Delegated runs and workflows get no status checks.

Inside a session, delegation uses the orchestration `tap` tool, not config-defined agents. Run an installed tap role, or use `create` with a variant slug, description, system prompt and optional exact tool names/model. Run the returned tag. `persist` saves it to the personal tap without approval and overwrites an earlier save; `unpersist` deletes it.

## Iterative Work (Daemon + send)

For multi-step work, keep one named session alive and inject follow-ups from separate commands:

```
terminal(command="echo 'Implement the OAuth refresh flow' | octomind run developer --name oauth --daemon --format jsonl", workdir="~/project", background=true)
# Returns session_id

# Monitor progress
process(action="poll", session_id="<id>")
process(action="log", session_id="<id>")

# Send a follow-up to the running session
terminal(command="octomind send --name oauth 'Now add error handling for token expiry'", workdir="~/project")

# Stop
process(action="kill", session_id="<id>")
```

Before sending SIGHUP on Unix, confirm that the running process is Octomind 0.80.2 or later. Older versions can
terminate on SIGHUP. If you cannot confirm the running version, do not send the signal.

After saving configuration changes, send `kill -HUP <pid>` to the running `octomind run`, `octomind acp`,
or `octomind server` process. Use its OS PID, not the Hermes session ID. In-flight work continues; new sessions and
the next turn use accepted changes. Check stderr or service logs: a rejected reload keeps the last accepted config.
See [configuration reload](https://github.com/muvon/octomind/blob/master/doc/usage/03-configuration.md#reload-a-running-process-unix)
for restart-only settings. Windows does not support this signal.

## Resuming Sessions

Sessions persist on disk. `--name <name>` resumes an existing session of that name; `--resume-recent` picks the most
recent session for the working directory:

```
terminal(command="echo 'Continue with the remaining tests' | octomind run developer --name oauth --format plain", workdir="~/project")
```

## Common Flags

| Flag | Use |
|------|-----|
| `run <name>` | Start an agent: `developer` for coding; other agent names come from Octomind's tap registry; a private tap can add variants, written `<name>:<variant>` |
| `--format plain` / `--format jsonl` | Non-interactive output for piped input |
| `--name <name>` / `-n` | Create or resume a named session |
| `--resume-recent` | Resume the latest session in this directory |
| `--model <provider:model>` / `-m` | Override the model |
| `--daemon` | Keep the session alive for `octomind send` |
| `--sandbox` | Limit filesystem writes to the working directory |
| `--readonly` | Offer and run only tools whose MCP `readOnlyHint` annotation is true; no shell, no delegation. Scripts the user configured (skill `validate`, guardrails, hooks) still run |
| `--schema <file>` | Constrain output to a JSON Schema (model must support structured output) |

Hosts that speak the Agent Client Protocol (ACP) can run the same agent as a sub-agent over stdio:
`octomind acp developer`.

## Procedure

1. Verify readiness: `terminal(command="octomind --version")`.
2. For bounded tasks, pipe the task into `octomind run developer --format plain`.
3. For iterative tasks, start a named `--daemon` session in the background and use `octomind send`.
4. Monitor long tasks with `process(action="poll"|"log")`.
5. Summarize file changes, test results, and remaining risks back to the user.

## Parallel Work Pattern

Use separate workdirs/worktrees to avoid collisions:

```
terminal(command="echo 'Fix issue #101 and commit' | octomind run developer --format plain", workdir="~/.hermes/cache/scratch/issue-101", background=true)
terminal(command="echo 'Add parser regression tests and commit' | octomind run developer --format plain", workdir="~/.hermes/cache/scratch/issue-102", background=true)
process(action="list")
```

## Pitfalls

- Passing the task as an argument (`octomind run 'fix it'`) treats the text as an agent name — always pipe the task.
- `--format` at a terminal without piped input errors unless combined with `--daemon`.
- The first run of an agent fetches its tap and installs tool dependencies, so it is slower than later runs.
- A missing `OCTOHUB_API_KEY` with the default `octohub:auto` model means `octomind login` was not run.
- Avoid sharing one working directory across parallel Octomind sessions.
- Run inside the project's git repository: the code-search server `octocode` refuses to start outside one, leaving
  the agent without semantic search.

## Verification

Smoke test:

```
terminal(command="echo 'Respond with exactly: OCTOMIND_SMOKE_OK' | octomind run developer --format plain")
```

Success criteria:

- Output includes `OCTOMIND_SMOKE_OK`
- Command exits without provider/model errors
- For code tasks: expected files changed and tests pass

## Rules

1. Prefer piped one-shot runs for automation — they exit on their own.
2. Use a named daemon session only when iteration is needed.
3. Always scope Octomind sessions to a single repo/workdir.
4. For long tasks, provide progress updates from `process` logs.
5. Report concrete outcomes (files changed, tests, remaining risks).

Model profiles accept `request_timeout_seconds` (total deadline per HTTP/WebSocket attempt) and `stream_timeout_seconds` (SSE/WebSocket response inactivity, default `0` = disabled). Stream activity never extends the total deadline; WebSocket ping/pong does not reset response inactivity.

Model profiles also accept `request_transport` (`"websocket"` default, or `"http"` to opt out). It applies to `octohub:` and `chatgpt:` models only; other providers ignore it.
