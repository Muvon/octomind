<div align="center">
  <a href="https://octomind.run">
    <img src="assets/logo.svg" width="560" alt="Octomind, the open-source AI coding agent" />
  </a>

  <h3>The open-source AI coding agent that burns fewer tokens.</h3>

  [![CI](https://github.com/Muvon/octomind/actions/workflows/ci.yml/badge.svg)](https://github.com/Muvon/octomind/actions/workflows/ci.yml)
  [![Crates.io](https://img.shields.io/crates/v/octomind?style=flat-square&color=7c3aed)](https://crates.io/crates/octomind)
  [![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmuvon%2Foctomind%2Fbadges%2Fcoverage.json&style=flat-square)](https://github.com/muvon/octomind/actions/workflows/ci.yml)
  [![License](https://img.shields.io/badge/license-Apache%202.0-7c3aed?style=flat-square)](LICENSE)
  [![Stars](https://img.shields.io/github/stars/muvon/octomind?style=flat-square&color=7c3aed)](https://github.com/muvon/octomind/stargazers)

  [Website](https://octomind.run) · [Docs](https://octomind.run/docs/) · [Tap Registry](https://github.com/muvon/octomind-tap) · [Benchmarks](#benchmarks) · [Issues](https://github.com/muvon/octomind/issues)

  <a href="README.md">English</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.pt-br.md">Português (Brasil)</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.zh-cn.md">简体中文</a> |
  <a href="README.zh-tw.md">繁體中文</a>
</div>

---

Octomind reads and edits your code and runs commands and tests, in your terminal or in CI. On the same model, gpt-6.3-astra, it used 1.6M tokens per solved task. Codex CLI used 2.9M, Pi 3.1M, and [Freehand](https://github.com/microsoft/FreeHand), Microsoft's one-tool agent, 1.7M. Each solved 53 to 56 of 65 one-shot runs, where the agent gets a single request. We make Octomind and ran the test ourselves, and [every round is published](#octomind-vs-codex-cli-freehand-and-pi-on-the-same-model).

<p align="center">
  <a href="https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gold--13-one-shots--2-long-run-sequences">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/bench-tokens-dark.svg">
      <img src="assets/bench-tokens-light.svg" width="100%" alt="Octomind vs Codex CLI, Freehand and Pi on the same model, octobench GOLD suite, 5 rounds per client. gpt-6.1-sol: one-shot runs solved 38 of 65 for both, tokens per solve 3.4M for Codex CLI and 2.2M for Octomind, cost per solve $0.59 and $0.45. gpt-6.2-astra: solved 56 of 65 for Codex CLI and 53 of 65 for Octomind, tokens per solve 3.0M and 1.5M, cost per solve $1.85 and $1.15. gpt-6.3-astra: solved 54 of 65 for both Freehand and Octomind, tokens per solve 1.7M for Freehand and 1.6M for Octomind, cost per solve $1.44 and $1.36. Pi solved 56 of 65 and Codex CLI 53 of 65, tokens per solve 3.1M and 2.9M, cost per solve $1.88 and $1.81">
    </picture>
  </a>
</p>

The chart shows all three models we tested. Octomind used about a third fewer tokens per solve than Codex CLI on gpt-6.1-sol, and about half as many on gpt-6.2-astra. The differences in solved runs are too small to name a winner.

Octomind steps in at three moments:

- **The context fills up.** Older messages are replaced by a summary, and the agent can bring the originals back word for word. [Compression](doc/usage/08-compression.md)
- **A command breaks your rules.** Octomind blocks it before it runs. You write the rules in a file, and there are none until you do. [Guardrails](#guardrails-rules-in-a-file)
- **"Done" isn't really done.** [Besydr](#besydr), a plugin that comes with the default setup, checks the work against your request and sends the agent back if something is missing. It is closed source and so far free.

Use it with your ChatGPT plan, an API key from OpenAI, Anthropic, OpenRouter, DeepSeek or another provider, or a model on your own machine. Octomind itself is open source under Apache 2.0.

## Quick Start

**1. Install** (macOS on Apple Silicon, Linux):

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
```

For Windows, Homebrew and other options, see [Installation](#installation).

**2. Choose where models come from.** Start octomind once in a terminal:

```bash
octomind
```

Before it writes a config, the first interactive run asks where to get models:

- **Octomind hub** (recommended): our paid model service. One browser sign-in, `auto` picks a model for each job, paid with credits you buy.
- **Your own provider**: OpenRouter, OpenAI, Anthropic, DeepSeek, Ollama Cloud, and every other provider octomind supports. Octomind asks for the key with hidden input, saves it to its own `.env` (readable only by you), and lists the provider's models to pick from. One model can serve both the main agent and compression, or you can pick each.
- **Your ChatGPT plan**: choose `chatgpt` and sign in through the browser. It needs no API key.
- **On this computer**: choose `local` for any model server you run. It needs no key and lists the models that server has. The default address is `localhost:11434`, the one Ollama uses; set `LOCAL_API_URL` for another server.
- **Skip**: keep the shipped defaults (`octohub:auto`).

Run `octomind configure` to change this later. Scripts, piped input, and `--format` runs never show this question; they use the default config. [Besydr](#besydr), the program that checks the agent's work, uses two models of its own. Both are `octohub:auto` by default, which needs a hub login. If you pick your own provider, run `octomind configure` again after your first session: Octomind has downloaded Besydr by then, and setup offers to set its models.

**3. Run an agent** in your project:

```bash
cd ~/your/project
octomind run developer
```

You're now in a session with the `developer` agent. Type what you want done. It reads your code and runs commands without asking first. The first time you run an agent, it may install its tools and ask for credentials. The interface is a plain line prompt with markdown output, so it also works over SSH, in `tmux` and in CI logs.

> `developer` comes from [`muvon/tap`](https://github.com/muvon/octomind-tap), the default tap (a shared git repository of agents), not from your local config. Without a name, `octomind run` starts your config's `default`: `assistant`, a general assistant. A role in your config with the same name as a tap agent takes priority over the tap agent.

<p align="center">
  <a href="examples/fix-a-bug">
    <img src="examples/fix-a-bug/demo.gif" width="720" alt="Octomind fixes the nested-range bug, passes all seven tests, and leaves the test file unchanged">
  </a>
</p>

The [recorded bug-fix demo](examples/fix-a-bug): two failing tests, an agent fix, and an independent test rerun.

## Defaults to Know About

- **It doesn't ask before it runs a command.** Until you write [rules](#guardrails-rules-in-a-file), an agent can do anything its tools allow. On macOS and Linux, `--sandbox` blocks writes outside your project, except to a few paths such as `~/.local/share` and temporary folders. On Linux this needs a kernel with Landlock (5.13 or later); without it, nothing is blocked. The sandbox doesn't block network access or most reading. `--readonly` starts an agent that can only use tools marked read-only.
- **There is no spending limit until you set one.** `max_request_spending_threshold` caps one request, and `max_session_spending_threshold` caps the whole session, both in US dollars. At the request limit, the request stops. At the session limit, a terminal session asks whether to go on. A non-interactive run stops with exit code 75 at either limit.
- **One part is closed source.** Octomind downloads [Besydr](#besydr) on first use. Set `enabled = false` on its entry in the config to run without it.
- **Usage reports are on.** They never include your code or prompts. [What is sent and how to turn it off](#telemetry).

## How It Works

The diagram follows one turn, from your message to the answer: what the model gets to see, how it runs tools, when the turn may end, and what the next session remembers. Octomind, on the left, runs the loop. [Besydr](https://besydr.com), on the right, is asked at five points of it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-it-works-dark.svg">
  <img src="assets/how-it-works-light.svg" width="100%" alt="Two lanes. Octomind (open source) runs the agent loop: prompt, context assembly (AGENTS.md and skills, compression), model, tool loop (guards, MCP tools, hooks, repeat stop), turn end, validators, response. Besydr (closed source, free with Octomind, besydr.com) answers five events from that loop: on each prompt it adds matching lessons and standing rules, before tools it may refuse a call, after tools it condenses big results and adds loop notes, when the model says done it runs the completion check, and on /done or exit it learns lessons that later sessions recall">
</picture>

- **What the model sees** is built once per user message, not per tool round: `AGENTS.md`, the skills whose rules match the prompt (standard `SKILL.md` folders), and the tool bundles those skills need (they start their own MCP servers on demand). Besydr adds the few past lessons that match and your standing rules. [Skills](doc/usage/15-skills.md) · [Learning](doc/usage/13-learning.md)
- **Compression** replaces older turns with a summary when the conversation gets long, and keeps the task and your last few messages. The original messages stay in the session's archive, and the summary says which block of it each part came from. The agent can bring any block back word for word with the `recall` tool. It arrives as a normal tool result, so the messages before it don't change and the prompt cache stays valid. [Compression](doc/usage/08-compression.md)
- **Guards, hooks, validators** are rules in `.agents/guardrails.toml` and the scripts they call. No model decides whether they apply, and they run before Besydr's checks. [Guardrails](doc/usage/18-guardrails.md)
- **Repeated tool rounds** end the turn with a notice once `max_identical_rounds` (default 10) identical rounds in a row have run. Octomind does this itself, with or without Besydr.

### Besydr

[Besydr](https://besydr.com) plans the work, checks it and learns from it. It is a separate, closed-source program, and so far it is free with Octomind. Octomind itself is open source (Apache 2.0) and runs the agent loop, the tools and the guardrails.

Octomind runs Besydr as a plugin. At fixed points of the loop Octomind sends it an event, waits for the answer and applies it:

| When | What Besydr does |
|---|---|
| Each prompt | Adds the few past lessons that match and your standing rules to what the model sees |
| Before tool calls | Checks the round of calls and refuses one only when it confirms a conflict |
| After tool calls | Cuts an oversized result down to the lines the task needs, and adds a note when rounds repeat or bring nothing new |
| The model says it is done | Checks the work against a checklist built from your request; gaps send the agent back to work |
| `/done` or session end | Extracts lessons from the session in your own words; later sessions recall the ones that match |

Besydr also creates and advances the plan that `/plan` shows. A new config lists Besydr, and Octomind downloads it on first use; one Besydr server then serves all your sessions. It uses two models of its own, `octohub:auto` by default, which need a hub login; if you pick your own provider, `octomind configure` offers to set them. Set `enabled = false` on its entry to run a plain agent loop without it. [How Octomind runs Besydr](doc/usage/14-supervisor.md) · [Plugin protocol](doc/integration/05-plugins.md) · [Learning](doc/usage/13-learning.md) · [Besydr docs](https://besydr.com/docs)

## Guardrails: Rules in a File

Put a `.agents/guardrails.toml` in your repo, and Octomind applies its rules to every session you start there. There is no code to compile and no plugin to install. Nobody has to click anything, so the rules also work in CI, in a daemon and in scheduled runs.

```toml
# Block a kind of command before it runs
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"
message = "rm -rf blocked."

# Block a push until the agent has run git status in this session
[[guard]]
match   = "shell(command=git push)"
when    = ["-shell(command=git status)"]
message = "Run git status and review the changes before pushing."
```

| Layer | When it runs | What it does |
|---|---|---|
| **Guards** | Before a tool call | Block a call by its capability (the kind of tool, such as `shell`), its arguments (regex) and what already ran in the session. The agent gets your message instead of a result. |
| **Hooks** | After a tool result | Run your script. If it exits non-zero, the agent gets its stdout as a message and can fix a lint or format error in the same turn. |
| **Validators** | After a turn | Run your script when the agent finishes. If it exits non-zero, the agent gets its stdout and starts another turn, so nobody has to approve the change by hand. |

If you know Claude Code hooks: a guard is a `PreToolUse` deny written in TOML, with no script. The hooks in this table match `PostToolUse`, and validators match `Stop`.

Hook and validator script examples: [Guardrails guide](doc/usage/18-guardrails.md).

## Where It Runs

There are five ways to start it. Your roles, tools and guardrails work the same in all of them.

| Surface | Use it for | Docs |
|---|---|---|
| Interactive CLI | Daily work, any domain | [Sessions](doc/usage/05-sessions.md) |
| Non-interactive (`--format plain` / `jsonl`) | CI, scripts, scheduled jobs | [CLI reference](doc/reference/01-cli-reference.md) |
| Daemon + `send` | Background agents, continuous monitoring | [Daemon & hooks](doc/integration/03-daemon-and-hooks.md) |
| WebSocket (`octomind server`) | IDE plugins, dashboards, integrations | [WebSocket server](doc/integration/01-websocket-server.md) |
| ACP (`octomind acp`) | Agent inside Zed, JetBrains, VS Code, Neovim, or any ACP editor | [ACP protocol](doc/integration/02-acp-protocol.md) |

```bash
# Interactive
octomind run developer

# Non-interactive — CI, scripts, automation
echo "Explain the auth module" | octomind run developer --format plain

# Daemon — keep it alive, talk to it from another terminal
echo "watch the build" | octomind run --name watcher --daemon --format jsonl
octomind send --name watcher "run the test suite"
```

Need machine-readable results? Pass `--schema schema.json` to constrain the final response to a JSON Schema (requires a model with structured-output support). See [Structured output](doc/usage/11-structured-output.md).

## Features

| Feature | What you get | Learn more |
|---|---|---|
| **Agents & taps** | Packaged agents with model, prompt, MCP servers, and permissions; installs their tool dependencies on first use | [Tap system](doc/integration/04-tap-system.md) |
| **Models** | The Octomind hub, your ChatGPT plan, your own API key or a local model; a different one for each role if you like | [Providers & models](doc/usage/04-providers.md) |
| **Roles** | Per-role model, system prompt, and tools | [Roles](doc/usage/06-roles.md) |
| **Workflows** | Multi-step pipelines, each step with its own model and toolset | [Workflows](doc/usage/09-workflows.md) |
| **MCP client** | stdio and Streamable HTTP servers, with OAuth; enable/disable servers mid-session | [MCP tools](doc/usage/07-mcp-tools.md) |
| **Agent Skills** | Standard `SKILL.md` skills from the session’s tap namespace, project `.agents/skills/`, and `~/.agents/skills/` in that order. They activate on demand, so your context stays small | [Skills](doc/usage/15-skills.md) |
| **Local project tools** | Executable scripts in `.agents/tools/` auto-register as tools | [Local tools](doc/usage/17-local-tools.md) |
| **Plugins & `AGENTS.md`** | Agent Plugins (`plugin.json` + skills + `mcp.json`) from taps, `.agents/plugins/`, or `~/.config/agents/plugins/`; project `AGENTS.md` loads at session start | [Configuration](doc/usage/03-configuration.md) |
| **Besydr** | Plans the work, checks that it is done, shortens long tool output and keeps lessons per project and role | [Besydr](#besydr) |
| **Sandbox** | `--sandbox` blocks writes outside the working directory, except to a few paths such as `~/.local/share` and temporary folders. It uses Landlock (Linux) or Seatbelt (macOS), and every shell, MCP server, and sub-agent inherits it | [Config reference](doc/reference/03-config-reference.md) |
| **Token efficiency** | Costs counted with prompt-cache prices, and compression that runs when it should save more than it costs | [Token efficiency](doc/usage/16-token-efficiency.md) |

### Agents

An agent is one file, `agents/<name>/default.toml`. It holds the prompt, the model, the MCP servers and the tool permissions, and you write no code. Specialist knowledge comes from skills, which load when your request matches them. You share agents through a [tap](doc/integration/04-tap-system.md), a git repository that others can add. A private tap can add your own variants of an agent, such as `acme:reviewer`.

```bash
octomind run developer            # engineering work
octomind run doctor               # health questions
octomind run lawyer               # legal questions; jurisdiction procedures are skills
OCTOMIND_SKILLS=doctor-blood-tests octomind run doctor   # preload one specialty skill
octomind run developer --readonly # only tools marked read-only can run
```

Running an agent downloads its file from the tap, installs the programs it needs, collects its credentials, starts the right MCP servers and opens the session.

Build and register your own:

```bash
octomind tap init yourteam/my-tap   # scaffold, validate, git-init, and register locally
octomind tap yourteam/my-tap        # on another machine, after publishing to GitHub
```

The `octomind-` prefix is added automatically: `yourteam/my-tap` maps to the repository
`yourteam/octomind-my-tap`.

## Benchmarks

Measured on [octobench](https://github.com/Muvon/octobench), a benchmark built from merged pull requests in open-source projects. Each agent works in the pre-fix repo; held-out tests from the merged fix decide pass or fail. These are published results, not a measurement of this checkout.

### Octomind vs Codex CLI, Freehand and Pi on the same model

octobench's GOLD suite is 13 one-shot tasks and two 15-turn sequences that outgrow the model's context window. For each model, Octomind and one other client ran the suite five times with the same reasoning effort and context window, between November 8 and December 27, 2026. Pi and Codex CLI also ran gpt-6.3-astra five times, between December 23 and 27. A solve is a passed one-shot task or a passed sequence turn.

| Model | Client | One-shot runs solved | Sequence turns passed | Tokens per solve | Cost per solve |
|---|---|---|---|---|---|
| gpt-6.1-sol | Codex CLI | 38/65 | 140/140 | 3.4M | $0.59 |
| | Octomind | 38/65 | 140/140 | 2.2M | $0.45 |
| gpt-6.2-astra | Codex CLI | 56/65 | 136/140 | 3.0M | $1.85 |
| | Octomind | 53/65 | 134/140 | 1.5M | $1.15 |
| gpt-6.3-astra | Codex CLI | 53/65 | 140/140 | 2.9M | $1.81 |
| | Freehand | 54/65 | 140/140 | 1.7M | $1.44 |
| | Pi | 56/65 | 140/140 | 3.1M | $1.88 |
| | Octomind | 54/65 | 140/140 | 1.6M | $1.36 |

- **Same solves, fewer tokens than Codex CLI.** On gpt-6.1-sol both clients solved 38 of 65 one-shot runs and all 140 scored sequence turns. A round used 76.6M tokens with Octomind and 122.4M with Codex CLI.
- **The gpt-6.2-astra solve gap is not a clear difference.** Codex CLI solved 56 one-shot runs and Octomind 53; octobench's paired test gives p=0.45. A round used 54.5M tokens with Octomind and 114.8M with Codex CLI.
- **Close to Freehand on gpt-6.3-astra.** Both solved 54 of 65 one-shot runs and passed all 140 scored sequence turns. A round cost $52.78 with Octomind and $55.94 with Freehand: total tokens were close, but Freehand paid the full input price for more of them and wrote more output ([why the cost differs](https://octomind.run/blog/octomind-vs-freehand)).
- **Octomind used fewer tokens on the longest sequence, Freehand on most other items.** The DuckDB sequence took a median 16.3M tokens with Octomind and 29.9M with Freehand. Freehand used fewer tokens on the ESLint sequence (2.2M against 6.4M) and on 12 of the 13 one-shot tasks. Item by item, on work both solved, Freehand was also cheaper (relative cost index 0.80 against 1.11), and its rounds took less agent time (2.8 hours against 3.6).
- **Pi and Codex CLI used more tokens on gpt-6.3-astra.** [Pi](https://www.npmjs.com/package/@earendil-works/pi-coding-agent) solved 56 of 65 one-shot runs and Codex CLI 53, which is not a clear difference; both passed all 140 scored sequence turns. A round used 120.9M tokens with Pi and 110.8M with Codex CLI, almost all of them cache reads, and took 4.3 and 3.1 hours of agent time. A round used 63.9M tokens with Octomind and 64.6M with Freehand.
- **Every round is published.** Scorecards: [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-61-sol) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-62-astra) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-63-astra). Per-round records: Codex CLI [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.3-astra.md), Freehand [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/freehand-gpt-6.3-astra.md), Pi [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/pi-gpt-6.3-astra.md), Octomind [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.3-astra.md). How the suite was chosen: [GOLD.md](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/GOLD.md).

### Four agents on 25 tasks

The July 30, 2026 run: **25 tasks harvested from merged pull requests** across Python, PHP, Rust, C++, and JavaScript, four agents. Claude Code, Codex and opencode ran untuned. Octomind ran with settings adjusted for glm-5.2 and in a build with an extra check that sends the agent back when it stops too early.

| | solved | judge Σ / 2500 | cost | wall time |
|---|---|---|---|---|
| **octomind + glm-5.2** | **24/25** | **2264** | $63.43 | 3.6h |
| claude code + claude-opus-5 | 23/25 | 2262 | $81.79 | 6.7h |
| codex + gpt-5.6-sol | 21/25 | 2127 | $14.86 | 1.0h |
| opencode + glm-5.2 | 19/25 | 2093 | $129.54 | 3.3h |

- **The harness matters.** opencode used the same model and endpoint; octomind solved 24 vs 19 at roughly half the cost. This compares whole harnesses, including the adjusted octomind settings, not individual features.
- **No prompt caching for glm-5.2.** It paid the full input price, while Opus billed ~97% of its context re-reads at cache rates. octomind still beat claude code on solves, cost, and wall time. codex was cheaper and faster, and solved fewer tasks.
- **Reproducible.** Per-case table, artifacts, and reproduction guide: [BENCHMARK.md](https://github.com/Muvon/octobench/blob/8aa39684ff6103782aacb1bd79ea98e96e50d6cf/BENCHMARK.md). Background: [blog post](https://octomind.run/blog/coding-agent-benchmark-real-prs).

## Installation

| Method | Command |
|---|---|
| **Install script** (recommended) | `curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh \| bash` |
| **Install script** (Windows PowerShell) | `irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 \| iex` |
| **Homebrew** (macOS) | `brew install muvon/tap/octomind` |
| **Scoop** (Windows) | `scoop bucket add muvon https://github.com/Muvon/scoop-bucket` then `scoop install muvon/octomind` |
| **Cargo** (Rust 1.95+) | `cargo install octomind` |
| **Docker** | `docker run --rm ghcr.io/muvon/octomind --help` |
| **From source** | `git clone https://github.com/muvon/octomind.git && cd octomind && cargo build --release` |

The install script detects your OS and architecture (Linux on x86_64/aarch64, macOS on Apple Silicon) and installs to `~/.local/bin/`. Pass `--install-dir <DIR>` or set `OCTOMIND_INSTALL_DIR` to override. On Windows (x86_64/aarch64), `install.ps1` installs to `%LOCALAPPDATA%\octomind\bin` and adds it to your user `PATH`; it honors `OCTOMIND_INSTALL_DIR` and `OCTOMIND_VERSION` too. `install.sh` still works from Git Bash or MSYS2.

**Command not found?** Add the install directory to your `PATH`:

```bash
export PATH="$HOME/.local/bin:$PATH"
```

Building from source requires `protoc`; see [Building from source](doc/dev/01-building-from-source.md) for per-OS prerequisites.

Verify:

```bash
octomind --version
octomind config      # generate the default config
octomind run         # start your first session
```

Shell completions: `octomind completion <bash|zsh|fish|elvish|powershell>`.

### Model access

Run `octomind configure` any time to switch between the hub and your own provider. It changes only the two model names (main, compression) and keeps the rest of your config and its comments. If you pick your own provider and Besydr is installed, it also offers to set up Besydr's two models.

**Octomind hub** — choose the hub in `octomind configure`, or run `octomind login` (you confirm a code in the browser, like `gh auth login`). Either way, the hub key is saved on your machine. The default config already uses `octohub:auto`. [Learn more](https://octomind.run/hub).

**ChatGPT plan** — choose `chatgpt` in `octomind configure` and sign in through the browser. Octomind then uses your plan instead of an API key.

**Bring your own key** — choose your provider in `octomind configure`. To set it up by hand instead, set the provider's environment variable (`OPENROUTER_API_KEY`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `DEEPSEEK_API_KEY`, …) and put that provider's models in the config. The compression model also defaults to `octohub:auto`, so change both:

```toml
[model]
name = "anthropic:claude-sonnet-5-5"

[compression.model]
name = "anthropic:claude-haiku-5-5"
```

Provider details and per-role overrides: [Providers & models](doc/usage/04-providers.md).

## Configuration

Config lives at `~/.local/share/octomind/config/config.toml` on macOS and Linux, and under `%LOCALAPPDATA%/octomind/config/` on Windows. Set `OCTOMIND_DATA_DIR` to override the data root.

```bash
octomind config --show       # view current config
octomind config --validate   # validate config
```

Override any value for a single run with `-c`:

```bash
octomind run -c max_identical_rounds=0
```

On Unix, confirm the running process is Octomind 0.80.2 or later; older versions may terminate on SIGHUP.
Then send `kill -HUP <pid>` to a running `octomind run`, `octomind acp`, or `octomind server` to
[reload configuration without restarting](doc/usage/03-configuration.md#reload-a-running-process-unix).

Full reference: [Configuration reference](doc/reference/03-config-reference.md) · [Environment variables](doc/reference/04-environment-variables.md).

### Session commands

| Command | Description |
|---|---|
| `/help` | Show all commands |
| `/info` | Token usage and costs |
| `/model anthropic:claude-sonnet-5-5` | Switch model mid-session |
| `/role developer` | Switch to a configured role or tap agent |
| `/new Review auth` | Start a fresh session (title optional) |
| `/done` | Force context compression (with the Besydr plugin, also starts lesson extraction) |
| `/exit` | Exit the session |

Full list: [Session commands](doc/reference/02-session-commands.md).

### Telemetry

Octomind reports usage: which commands, tools, and models are used, plus timings, token counts, error kinds, and the source file and line in Octomind where a panic was raised. The reports are anonymous unless you are signed in to the Octomind hub; then they are linked to your account. They never include your code, prompts, file paths, tool arguments, or environment values. The first run in a terminal says once that telemetry is on, and `OCTOMIND_TELEMETRY=log` prints the payload instead of sending it. Opt out in any of three ways:

```bash
export DO_NOT_TRACK=1          # the cross-tool standard, honored first
export OCTOMIND_TELEMETRY=0    # for subsequent commands in this shell
# or set `telemetry = false` in config.toml
```

Exact field list: [Telemetry](doc/reference/04-environment-variables.md#telemetry).

## Documentation

| Start here | Go deeper | Integrate | Reference |
|---|---|---|---|
| [Installation](doc/usage/01-installation.md) | [Roles](doc/usage/06-roles.md) | [WebSocket server](doc/integration/01-websocket-server.md) | [CLI](doc/reference/01-cli-reference.md) |
| [Quickstart](doc/usage/02-quickstart.md) | [Workflows](doc/usage/09-workflows.md) | [ACP protocol](doc/integration/02-acp-protocol.md) | [Config](doc/reference/03-config-reference.md) |
| [Configuration](doc/usage/03-configuration.md) | [Compression](doc/usage/08-compression.md) | [Daemon & hooks](doc/integration/03-daemon-and-hooks.md) | [Session commands](doc/reference/02-session-commands.md) |
| [Providers & models](doc/usage/04-providers.md) | [Guardrails](doc/usage/18-guardrails.md) | [Editor integration](doc/usage/12-editor-integration.md) | [Environment variables](doc/reference/04-environment-variables.md) |

Full index: [doc/README.md](doc/README.md) · Hosted: [octomind.run/docs](https://octomind.run/docs/).

## Contributing

What helps most is **agents and skills**. A cardiologist could publish the `doctor-medication-info` skill, a tax attorney `lawyer-us-law`, a security researcher `security-code-review`. It takes one `SKILL.md` file, and everyone with that problem gets an agent that knows the field.

- [How to write a tap agent](https://github.com/muvon/octomind-tap)
- [Open issues](https://github.com/Muvon/octomind/issues/171)

Code contributions are welcome too. Set up the hooks and run the gate before you push:

```bash
pip install pre-commit && pre-commit install
make dev    # fmt check, check, Clippy on 4 feature sets, debug tests
```

Commits follow [Conventional Commits](https://www.conventionalcommits.org). Full guide, architecture overview, and code conventions: [CONTRIBUTING.md](CONTRIBUTING.md) · internals: [Architecture](doc/dev/02-architecture.md).

Community participation follows our [Code of Conduct](CODE_OF_CONDUCT.md). Report vulnerabilities privately using the [security policy](SECURITY.md).

## License

Apache License 2.0 — see [LICENSE](LICENSE).

---

<div align="center">
  <strong>Octomind</strong> by <a href="https://muvon.io">Muvon</a> · <a href="https://octomind.run">Website</a> · <a href="https://octomind.run/docs/">Documentation</a>
</div>
