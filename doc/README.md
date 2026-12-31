# Octomind Documentation: Open-Source AI Coding Agent CLI

Octomind is an open-source AI coding agent and agent runtime for the terminal: one Rust binary that works with the model
you choose. It gets its tools from MCP servers. These guides show how to install, configure and run it, and how to work
on its Rust code. Start with a terminal session, then move on to automation, integrations and development.

## Start Here

Install the binary and sign in to your Octomind account. The default config takes its models from the Octomind hub:

```bash
curl -fsSL https://octomind.run/install.sh | bash
octomind login
octomind
```

`octomind login` asks you to confirm a code in the browser and CLI, then saves the hub key in Octomind's own
`config/.env` and your account credentials in `config/auth.json`. It does not change your model selection. New configs use
`assistant` as the default agent and `octohub:auto` as the model name. See
[Installation](usage/01-installation.md) and [Quickstart](usage/02-quickstart.md) for the complete setup.

## Configure

Before you add roles or tools, look at your configuration and check it for errors:

```bash
octomind config --show
octomind config --validate
```

The default config is under `~/.local/share/octomind/config/` on Linux/macOS and `%LOCALAPPDATA%/octomind/config/` on
Windows. Set `OCTOMIND_DATA_DIR` to keep all of Octomind's data in another folder:

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind config --show
```

Use [Configuration](usage/03-configuration.md) for file merging and overrides, or [AI
Providers](usage/04-providers.md#bring-your-own-keys) to supply provider credentials yourself.

## Operate

Create or resume a named interactive session:

```bash
octomind run --name project-review
# After exiting, continue the same session:
octomind run --resume project-review
```

Inside a session, list the commands and see which tools are active:

```text
/help
/mcp
/exit
```

For automation, pipe the prompt through stdin and choose `plain` or `jsonl` output:

```bash
printf '%s\n' 'Summarize the responsibilities of an MCP server in three sentences.' | octomind run --format plain
```

The argument of `octomind run` is the agent to start, so the message goes through stdin. See [Daemon &
Hooks](integration/03-daemon-and-hooks.md) for persistent workers and [Workflows](usage/09-workflows.md) for multi-step
runs.

## Usage Guide

| Document | Description |
|----------|-------------|
| [Installation](usage/01-installation.md) | Recommended setup, alternative installs, and shell completions |
| [Quickstart](usage/02-quickstart.md) | First session, common commands, and non-interactive use |
| [Configuration](usage/03-configuration.md) | Config locations, merging, models, roles, and MCP servers |
| [Providers](usage/04-providers.md) | Octomind hub, provider credentials, model selection, and local CLI backends |
| [Sessions](usage/05-sessions.md) | Interactive sessions, persistence, and multimodal input |
| [Roles](usage/06-roles.md) | Roles, prompts, permissions, and tool access |
| [MCP Tools](usage/07-mcp-tools.md) | Built-in tools and runtime tool management |
| [Compression](usage/08-compression.md) | Automatic context compression |
| [Workflows](usage/09-workflows.md) | Multi-step AI processing workflows |
| [Commands & Agents](usage/10-commands-and-layers.md) | Custom commands, agents, and prompts |
| [Structured Output](usage/11-structured-output.md) | JSON Schema output for automation |
| [Editor Integration](usage/12-editor-integration.md) | Neovim, Zed, and JetBrains setup |
| [Learning](usage/13-learning.md) | Lessons from past sessions, provided by the Besydr plugin |
| [Besydr plugin](usage/14-supervisor.md) | Completion checks, plans, and shorter tool results, provided by the Besydr plugin |
| [Skills](usage/15-skills.md) | Auto-activating skills and validators |
| [Token Efficiency](usage/16-token-efficiency.md) | How Octomind keeps the context small, and what you can tune |
| [Local Tools](usage/17-local-tools.md) | Project-local scripts exposed as MCP tools |
| [Guardrails](usage/18-guardrails.md) | Project rules that block tool calls, and scripts that check results |

## Integration Guide

| Document | Description |
|----------|-------------|
| [WebSocket Server](integration/01-websocket-server.md) | Remote sessions over WebSocket |
| [ACP Protocol](integration/02-acp-protocol.md) | Agent Client Protocol integration |
| [Daemon & Hooks](integration/03-daemon-and-hooks.md) | Long-running sessions and webhook listeners |
| [Tap System](integration/04-tap-system.md) | Agent, skill, capability, and workflow registries |
| [Plugins](integration/05-plugins.md) | Reference for writing a plugin: events, effects, and configuration |
| [Outside Engines](integration/06-outside-engines.md) | One client for Claude Code, Codex, Antigravity, OpenCode, and Pi |
| [Login with Octomind](integration/07-login-with-octomind.md) | Let people sign in to your site with their Octomind account |

## Use Cases

| Document | Description |
|----------|-------------|
| [CI/CD Code Review](use-cases/01-ci-cd-code-review.md) | Automated review with structured output |
| [Event-Driven Agent](use-cases/02-event-driven-agent.md) | Daemon sessions driven by webhooks |
| [Custom Workflow](use-cases/03-custom-development-workflow.md) | Multi-stage development workflows |
| [Web Dashboard](use-cases/04-web-dashboard-integration.md) | Embedding sessions through WebSocket |
| [Multi-Agent Delegation](use-cases/05-multi-agent-delegation.md) | Delegating work to specialized agents |
| [Dynamic MCP Servers](use-cases/06-dynamic-mcp-servers.md) | Runtime tool-server configuration |
| [Scheduled Tasks](use-cases/07-scheduled-tasks.md) | Timed messages and recurring work |
| [Long-Running Development](use-cases/08-long-running-development.md) | Named sessions and resume workflows |
| [Custom Hooks](use-cases/09-custom-hooks.md) | Script-backed webhook integration |
| [Safe Agent: Sandbox & Guardrails](use-cases/10-safe-agent-sandbox-and-guardrails.md) | Block destructive commands and verify the agent’s work |
| [Predictable AI Spend](use-cases/11-keep-ai-spend-predictable.md) | Spending checkpoints, per-role models, and usage reports |
| [Make “Done” Mean Done](use-cases/12-make-done-mean-done.md) | Completion check, plan checks, and a test validator |
| [Project Conventions via Skills](use-cases/13-teach-project-conventions-with-skills.md) | Auto-activating skills and convention validators |
| [Learn from Past Sessions](use-cases/14-learn-from-past-sessions.md) | Carry corrections into the next session |
| [Project Scripts as Tools](use-cases/15-expose-project-scripts-as-tools.md) | Let the agent run your checks through local tools |
| [Build & Share an Agent](use-cases/16-build-and-share-an-agent.md) | Create, publish, and install a tap agent |
| [Understand a Codebase](use-cases/17-understand-an-unfamiliar-codebase.md) | Source-backed onboarding to an unfamiliar repo |
| [Private Code, Local Models](use-cases/18-private-code-with-local-models.md) | Route private roles to Ollama, others to the cloud |
| [Second Opinion via Fan-out](use-cases/19-compare-models-with-parallel-fanout.md) | Parallel branches and a judge step |
| [Research with Dynamic Fan-out](use-cases/20-research-a-topic-with-dynamic-fanout.md) | Planner-driven parallel investigations |
| [Implement–Review–Fix Loop](use-cases/21-implement-review-fix-loop.md) | Bounded graph workflow until review passes |
| [Release Notes from Git History](use-cases/22-release-notes-from-git-history.md) | Plain drafts and schema-validated release data |

## Development Guide

| Document | Description |
|----------|-------------|
| [Building from Source](dev/01-building-from-source.md) | Rust setup and development builds |
| [Architecture](dev/02-architecture.md) | Source modules and internal flows |
| [MCP Server Development](dev/03-mcp-server-development.md) | Building MCP servers for Octomind |
| [Learning Benchmark](dev/05-learning-benchmark.md) | What happened to the learning benchmark now that Besydr does the learning |
| [Adding an Engine](dev/06-adding-an-engine.md) | Connecting another coding program that can run a session |

## Common Questions

If the shell cannot find the binary after the default installation, add the installer directory to your current shell's
path:

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

If login cannot open a local browser, print the URL instead:

```bash
octomind login --no-browser
```

If a piped command hangs, ensure its producer closes stdin; Octomind reads the complete prompt before starting. For
configuration and credential errors, start with `octomind config --validate` above and the guides below.

## Troubleshooting and Reference

| Document | Description |
|----------|-------------|
| [Common Issues](troubleshooting/01-common-issues.md) | Installation, configuration, provider, and session problems |
| [Migration Guide](troubleshooting/02-migration-guide.md) | Upgrading legacy configurations |
| [CLI Reference](reference/01-cli-reference.md) | CLI subcommands and flags |
| [Session Commands](reference/02-session-commands.md) | Interactive slash commands |
| [Config Reference](reference/03-config-reference.md) | Configuration fields and defaults |
| [Environment Variables](reference/04-environment-variables.md) | Credentials, overrides, and runtime variables |

## See also

- [Architecture](dev/02-architecture.md)
- [CLI Reference](reference/01-cli-reference.md)
- [Common Issues](troubleshooting/01-common-issues.md)
- [GitHub Repository](https://github.com/muvon/octomind)
- [Issues](https://github.com/muvon/octomind/issues)
- [Discussions](https://github.com/muvon/octomind/discussions)
- [Provider Library](https://github.com/muvon/octolib)
- [OctoHub Gateway](https://github.com/Muvon/octohub)
