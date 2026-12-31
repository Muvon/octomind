# Quickstart: Getting Started with the Octomind CLI Agent

Install Octomind, choose where its models come from, and start an interactive session. Then learn the commands you need
day-to-day.

## Start in Two Commands

```bash
# Install
curl -fsSL https://octomind.run/install.sh | bash

# Start an interactive session in the current directory
octomind
```

The first command installs the binary. The second is equivalent to `octomind run`. On the first interactive launch,
before any config exists, it asks where to get models:

| Choice | What happens |
|--------|--------------|
| Octomind hub (recommended) | Runs the browser sign-in from `octomind login` and keeps `octohub:auto` for both models. You pay with credits you buy in advance. |
| A provider from the list | Asks for any missing key with hidden input, saves it to the user `.env`, and lets you pick models. |
| `local` | Uses a model server on this computer, at `localhost:11434` unless `LOCAL_API_URL` is set. Asks for no key and lists the models that server has. |
| Skip for now | Writes the default config unchanged (`octohub:auto`). |

Providers whose key is already in your environment are listed first. After you pick the main model, setup asks whether
compression should use it too; answer `n` to choose a cheaper model for it. Esc on the first
screen works like Skip.

Besydr, the program that checks the agent's work, uses two models of its own, `octohub:auto` by default, which need
the hub. Octomind downloads Besydr when the first session starts. If you picked your own provider, run
`octomind configure` again after that: it then asks `Set up Besydr's models now? [y/N]`, and `y` opens Besydr's setup.

Startup then loads the default agent, `assistant`, from a tap (a repository of agent definitions). Run
`octomind configure` to change providers or models later. Non-interactive runs (piped input, `--format`, `--daemon`)
create the default config without prompting.

The first use of a tap agent downloads its definition and dependencies, so it needs network access. Once the prompt
appears, ask Octomind to inspect, explain, change, or verify the project in the directory where you started it.

## Bring Your Own Key

The hub is optional. Run `octomind configure`, pick your provider, enter the key, and pick the models. See
[AI Providers](04-providers.md#bring-your-own-keys) to set the key and models by hand.

## Try a First Task

Enter a request at the session prompt:

```text
Explain how this project is structured and identify the best starting point for a new contributor.
```

Octomind can use the tools enabled for the active role. Check the current tools before you ask for file edits, shell
commands, or delegation; the agent's downloaded definition decides which ones you get:

```text
/mcp
```

## Essential Session Commands

| Command | Purpose |
|---------|---------|
| `/help` | List the session commands |
| `/info` | Show session, token, and cost details |
| `/status [agents\|monitors\|jobs]` | Show background activity |
| `/model <provider:model>` | Change the session model |
| `/image <path>` | Attach an image to the next message |
| `/done` | Compress the conversation now (with the Besydr plugin, also start lesson extraction) |
| `/clear` | Clear the terminal |
| `/copy [scope]` | Copy the last response, or `assistant`/`user`/`all` |
| `/reply [N]` | Quote an earlier reply into the prompt to answer it point by point; `>` at a line start picks single lines |
| `/exit` | Exit the session; `Ctrl+D` also exits interactive input |

For example, check what the session has used, compress it, and exit:

```text
/help
/info
/status
/done
/exit
```

See [Sessions](05-sessions.md) for model switching and image attachment examples.

## Choose a Role or Tap Agent

The optional positional argument to `octomind run` is a tag:

- A name such as `developer` starts the tap agent of that name from the configured taps, unless a local `[[roles]]` entry has the same name; the local role takes priority.
- A tag `<namespace>:<variant>` starts a variant from a private tap, for example `acme:reviewer`. Taps group agents into namespaces: `developer` is the base agent of the namespace `developer`, and `acme:default` is the base agent `acme`. A variant that does not exist is an error that lists the variants of the namespace. To specialize an agent you normally add a skill, not a variant: [Skill or Variant](../integration/04-tap-system.md#skill-or-variant).

```bash
# Configured default tag
octomind

# Registry agent
octomind run developer
```

A name selects a configured local role, or else a tap agent. See [Roles](06-roles.md) for a complete local-role example and the [Tap
System](../integration/04-tap-system.md) for how Octomind looks up a name.

## Name and Resume Sessions

```bash
# Create a named session, or resume it when it already exists
octomind run --name my-feature

# Resume a named session
octomind run --resume my-feature

# Open the interactive recent-session picker
octomind run --resume

# Resume the most recent session for this working directory
octomind run --resume-recent
```

## Run Non-Interactively

With `--format`, `octomind run` reads the prompt from stdin instead of opening a session prompt. Use `plain` for text or
`jsonl` for events. The positional argument is the agent tag, so pipe the prompt through stdin:

```bash
echo "Explain the authentication module" | \
  octomind run developer --format plain

echo "List TODO items" | \
  octomind run developer --format jsonl
```

Piped stdin also selects non-interactive operation without `--format`, using plain output. Empty stdin is an error.

## Common Questions

**Why does startup need network access?** Octomind downloads agent definitions from the tap and may install their
dependencies. Model requests also need to reach your provider. For a failed login on a headless machine:

```bash
octomind login --no-browser
```

**Why does a command say no input was provided?** A non-interactive run needs a nonempty stdin prompt:

```bash
printf '%s\n' 'Summarize this project.' | octomind run --format plain
```

## See also

- [Configuration](03-configuration.md) — customize models, roles, tools, and limits
- [AI Providers](04-providers.md) — choose the Octomind hub or set up provider credentials
- [Sessions](05-sessions.md) — manage interactive and persistent sessions
- [MCP Tools](07-mcp-tools.md) — see which tools an agent can use
