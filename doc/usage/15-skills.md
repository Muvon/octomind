# Agent Skills: Auto-Activating Skills and Validators

Use skills to load reusable instructions and supporting resources into an Octomind agent session, with activation rules
and optional validators. This guide covers using skills and authoring their metadata.

## Get started

Create a project skill from the project root, then start a new session so its automatic activation pool includes it:

```bash
mkdir -p .agents/skills/project-review
cat > .agents/skills/project-review/SKILL.md <<'EOF'
---
name: project-review
description: Review project changes with explicit evidence and validation limits.
domains: developer
rules:
  - content(review)
---
Report each finding with its file path, the observed behavior, and the smallest correction.
Separate source inspection from checks you actually ran. Do not claim a test passed without its result.
EOF
octomind run developer
```

Activate it manually, or send a fresh request such as `Review the current changes and report concrete findings.`:

```text
/skill
/skill project-review
```

Typing `/skill project-review` again toggles it off. This project skill’s `domains:` and `rules:` do not restrict
manual activation. Use a qualified `namespace/name` reference to load instructions from another agent’s tap skill.

## How Skills Work

A skill is a directory containing a `SKILL.md` file (frontmatter metadata + instruction body). When activated, the
skill’s instruction body is injected into the session context, giving the AI domain-specific knowledge.

> New to taps? Skills are most commonly distributed via taps. See [Tap System](../integration/04-tap-system.md) for how
> to add one (for example, register your local tap with `octomind tap myorg/my-skills ./my-skills`) before any tap skill
> becomes available.

### Skill Locations

For bare names, Octomind discovers skills in this order, with **first-wins** deduplication by frontmatter `name`:

1. **Taps** (highest priority) — `<tap>/agents/<namespace>/skills/<name>/SKILL.md` for the current session namespace
2. **Project universal dir** — `<workdir>/.agents/skills/<name>/SKILL.md`
3. **Global universal dir** — `~/.agents/skills/<name>/SKILL.md`
4. **Agent plugins** — skills below discovered plugin roots (`plugins/<plugin>/skills/<name>/SKILL.md`)
5. **Skills a plugin registers** — for example, skills the Besydr plugin generates from past sessions; always lowest priority

When Octomind starts, it moves any skills still in `~/.config/agents/skills/` to `~/.agents/skills/`, leaving any skill whose name already exists there in the old folder and logging the conflict.

To give an agent a specialty, add a skill, not a new agent; a variant is the exception (see [Skill or Variant](../integration/04-tap-system.md#skill-or-variant)).
A namespace is a directory `agents/<namespace>/` of a tap. Its base agent has the tag `<namespace>` and its variants
have `<namespace>:<variant>`; see [Tap System](../integration/04-tap-system.md#tap-layout). Manual lists show tap
skills across all installed agent namespaces. Use a bare name for a skill in the current namespace and
`namespace/name` for one in another namespace. A cross-namespace load injects the instructions only: it does not
activate the skill’s capabilities, expose bundled resources, or run its validator. Run or delegate to the owner
if the task requires its tools. Cross-namespace loads are cleared on a namespace switch. The legacy top-level
`<tap>/skills/` directory is not searched; move those skills under their owner namespace and remove `domains:`.

A skill pack in either universal directory works without a tap. Plugin skills support listing and manual/env loading,
but automatic activation currently looks only in taps, universal directories, and the skills a plugin registers.
[Skills over MCP](07-mcp-tools.md#skill--skill-management-from-taps) are discovered separately by the `skill` tool
and require interactive approval to load. Tap namespace ownership does not apply to local, plugin, or MCP skills.

## Configuration

The shipped template has this `[skills]` section. Every field except `activation_advice` is required. Edit the
existing section instead of replacing your config with a partial snippet:

```toml
[skills]
auto_activation = true       # enable/disable auto-activation via declarative rules
activation_advice = true     # suggest relevant skills when none activated and the model can use the skill tool
auto_validation = false      # enable/disable auto-validation via validate scripts (default: false)
activation_timeout = 3       # reserved (rules are in-process, no timeout needed)
validation_timeout = 60      # seconds per script; 0 uses a one-hour timeout
max_retries = 3              # per-skill failure cap; 0 disables the cap
```

## Activate skills

**1. Environment variable** — preload skills at session start:
```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

**2. Auto-activation** — declarative `rules:` in frontmatter match project and message context (e.g.,
`Cargo.toml` exists and the user mentions Rust). For a tap skill, the owner directory scopes those rules to
its namespace. A project or global skill needs a matching `domains:` entry or `"*"` to join the automatic
activation pool. Automatic user-input activation skips already-active skills; the runtime capability intent path
can also evaluate skill rules.

**3. Manual** — via the `/skill` command or the `skill` MCP tool:
```text
/skill project-review
```

For the AI-facing `skill` MCP tool, use this arguments object for manual activation:

```json
{"action":"use","name":"project-review"}
```

**4. Workflow step** — set `skills = ["spec-authoring"]` on a step with `role = "developer"` to preload that
namespace’s tap skill. A workflow step cannot load a tap skill from another namespace.

### Skill Directory Structure

```text
<name>/
  SKILL.md      # Required: metadata (frontmatter) + instructions (body)
  validate      # Optional: validation script (exit 0 = valid, stderr = error)
  scripts/      # Optional: executable scripts the skill references
  references/   # Optional: supplementary documentation
  assets/       # Optional: templates, config files, resources
```

When a skill is activated, immediate files in `scripts/`, `references/`, and `assets/` (not nested descendants) are
listed (with their absolute paths) in a `## Skill Resources` section appended to the injected skill block, so the AI can
open them on demand via `shell`/`view`.

## SKILL.md Format

### Frontmatter

This example is for a skill under the project or global `.agents/skills/` directory. Omit `domains:` for tap skills.

```yaml
---
name: project-rust
description: "Rust conventions, idiomatic patterns, and cargo tooling. Auto-activates in Rust projects."
license: Apache-2.0
compatibility: "Requires cargo and rustc."
domains: developer
allowed-tools: shell text_edit
rules:
  - file(Cargo.toml)
  - content(rust)
  - content(rust) file(Cargo.toml)
---
```

Octomind's parser reads exactly these keys: `name`, `description`, `compatibility`, `license`, `allowed-tools`,
`capabilities`, `domains`, and `rules`. Any other key (including the AgentSkills-spec `title`) is silently ignored —
adding it does nothing. The skill is loaded only if **both `name` and `description` are present**; if either is missing,
the skill is skipped entirely.

| Field | Required | Description |
|-------|----------|-------------|
| `name` | yes | Use a lowercase hyphenated name by convention. Used as the skill identifier. Must equal the directory name to be activatable by name (`use`/`forget`/auto-activation look up `skills/<name>/` and verify the frontmatter `name` matches). Tap skills also require this match to appear in the `/skill` and `skill` list views. |
| `description` | yes | What the skill does and when to use it. |
| `capabilities` | no | Capabilities to auto-load when skill activates. Space-delimited or `["git", "memory"]`. |
| `domains` | no | Namespaces for project/global automatic activation: the agent tag without its `:<variant>`. Tap skills ignore this field; the owner directory is authoritative. |
| `allowed-tools` | no | Space-delimited expected tool names, not permission grants. The MCP `skill` list/use results warn about missing tools; the slash-command list does not show that compatibility warning. |
| `license` | no | License name (e.g., `Apache-2.0`). |
| `compatibility` | no | Free-text environment requirements (shown by the MCP skill list). |
| `rules` | no | Declarative activation rules. Each `- ` line is an OR-group; space-separated checks within a line are AND. Empty = no declarative matches. |

The parser is a small line-oriented frontmatter reader, not a general YAML loader. Keep metadata on one line; use
space-separated values or inline arrays for `domains` and `capabilities`. Avoid inline comments on values: `domains:
developer # review` would include extra domain tokens. Unknown keys are ignored; name/description lengths and naming
conventions are not validated.

### Body

The body after frontmatter contains the instructions, as in the complete `project-review` example above. Keep actions
concrete and put longer supporting material in `references/` for the agent to read when needed.

## Declarative Activation Rules

The `rules:` field in SKILL.md frontmatter defines when a skill should auto-activate. Rules are evaluated in-process (no
script spawning) on each fresh user message that carries enough intent (see [Activation Gating](#activation-gating)
below).

### Logic

- Each `- ` line is an **OR-group** — if **any** group matches, the skill activates.
- Space-separated checks within a line are **AND** — **all** must match for the group to activate.
- Empty or omitted `rules:` means no declarative matches.

```yaml
rules:
  - content(rust) file(Cargo.toml)
  - content(cargo) bin(cargo)
```

### Check Types

| Check | Syntax | Description |
|-------|--------|-------------|
| `file` | `file(pattern)` | File or glob exists in working directory. Example: `file(Cargo.toml)`, `file(*.go)` |
| `content` | `content(word)` | Case-insensitive word-boundary match against user message. Example: `content(rust)` matches "rust" but not "thrust" |
| `grep` | `grep(pattern)` or `grep(pattern, glob)` | Search file contents in working directory (respects .gitignore). A glob with `/` matches the path from the working directory, a glob without one matches the file name. Example: `grep(fn main)`, `grep(fn main, *.rs)`, `grep(fn main, src/**/*.rs)` |
| `env` | `env(VAR)` or `env(VAR=val)` | Environment variable is set and non-empty, or equals a specific value. Example: `env(CI)`, `env(CI=true)` |
| `match` | `match(regex)` | Regex match against user message content. Example: `match(\brust\b)` |
| `bin` | `bin(name)` | Executable is findable on PATH using the platform lookup rules. Example: `bin(cargo)`, `bin(node)` |
| `session` | `session(pattern)` | Case-insensitive substring match on current session name. Example: `session(octomind)` matches "260421-octomind-a1b2" |
| `workdir` | `workdir(pattern)` | Case-insensitive substring match on working directory path. Example: `workdir(rust)` matches "/home/dev/rust-project" |
| `semantic` | `semantic(phrase)` or `semantic(phrase, threshold)` | Local embedding cosine match of `phrase` against the user message (via `muvon/octomind-embed`). Fires when cosine ≥ threshold (default `0.68`). Example: `semantic(deploying to production)` can match paraphrases when their computed score reaches the threshold. |

### Evaluation Context

- **`file`**, **`grep`**, **`workdir`** — evaluated against the project working directory.
- **`content`**, **`match`**, **`semantic`** — evaluated against the user's message text.
- **`env`** — evaluated against environment variables.
- **`bin`** — evaluated against the system PATH.
- **`session`** — evaluated against the current session name.
- Already-active skills are skipped.

### Activation Gating

Auto-activation skips some messages, so that a stray word does not start MCP servers you do not need:

- **Intent gate** — the user message must have **at least 8 non-whitespace characters** (after XML stripping). Short
  acknowledgments like `try`, `ok`, `do it`, or `fix bug` never trigger any skill (or capability) auto-activation.
- **XML-block stripping** — `<tag>...</tag>` blocks (injected `<skill>` content, `<validation>` feedback, log pastes,
  system tags) are removed from the message before any `content`/`match`/`semantic` evaluation, so injected context
  cannot trigger false positives.
- **Semantic abstain-on-tie** — when every matching rule group contains a `semantic(...)` check, it must win by a margin
  of **0.05** cosine over the next-best semantic candidate across the activation pool; if two skills are near-tied,
  **neither** activates. A matching group containing no semantic check bypasses this margin gate; adding `file(...)` to
  a semantic group does not bypass it. `semantic` checks evaluate to `false` when the embedding model isn't ready.

### Domain Scoping

Project and global skills use `domains:` to limit which namespaces evaluate their rules:

```yaml
domains: developer devops
```

- Matching uses the namespace of the role tag: `developer` and `developer:acme` both match
  `domains: developer`. `domains: "*"` matches any namespace.
- Omitting `domains:` keeps a project or global skill out of the automatic activation pool but does not
  prevent manual activation or explicit preloading.
- Tap skills derive automatic activation and preload scope from `agents/<namespace>/skills/`. A `domains:` field
  in a tap skill does not change that scope. Qualified cross-namespace references are for manual loads only.

## Environment Variable: OCTOMIND_SKILLS

Preload skills at session start. Values are comma-delimited exact skill names:

```bash
export OCTOMIND_SKILLS=project-review
octomind run developer
```

- Skills are loaded at startup and marked as env-loaded; successful `/done` compression omits their injected blocks,
  while automatic compression preserves active skill blocks
- Declarative rules are not evaluated for env-loaded skills
- Use bare names. For tap skills, only the current namespace is eligible. Project, global, and other non-tap
  sources keep their usual lookup precedence.
- Unknown skill names are skipped with a warning
- No alias, substring, glob, or semantic lookup is applied to `OCTOMIND_SKILLS`
- Already-active skills are not re-injected

## Validate Script

An optional executable script named `validate` in the skill's own directory (`<tap>/agents/<namespace>/skills/<name>/validate` for a tap skill) checks the assistant response. Automatic validation
currently searches tap directories only: a validator in a universal directory or plugin is not run by this path,
and a manual cross-namespace load does not enroll a validator. Enable `[skills].auto_validation` to use it.

**Protocol:**

- Runs only on the final assistant message (end of turn)
- On Unix the script must be executable; Windows routes scripts through Git Bash
- `argv[1]` = `"assistant"` (always — the script receives the assistant's response)
- `stdin` = the assistant message content
- Runs in the project working directory
- **exit 0** = output is valid (also resets the per-skill retry counter)
- **failure (retry + LLM feedback)** requires **non-zero exit AND non-empty captured output**. The captured output is
  stderr, or stdout when stderr is empty. A non-zero exit that produces no stderr/stdout output yields **no feedback**
  and does **not** increment the retry counter — so don't write a silent `exit 1` and expect the model to be corrected.

For example, copy the earlier `project-review` skill into a local tap’s `developer` namespace and add this validator. It checks that the response states its
validation limits and emits actionable feedback on failure:

```bash
mkdir -p my-skills/agents/developer/skills/project-review
sed '/^domains:/d' .agents/skills/project-review/SKILL.md > my-skills/agents/developer/skills/project-review/SKILL.md
cat > my-skills/agents/developer/skills/project-review/validate <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
if grep -qi 'validation' ; then
  exit 0
fi
printf '%s\n' 'Include a validation statement saying what you inspected or ran.' >&2
exit 1
EOF
chmod +x my-skills/agents/developer/skills/project-review/validate
octomind tap myorg/my-skills ./my-skills
```

Enable validation in the existing config and start a new session:

```toml
[skills]
auto_validation = true
```

```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

The model gets another turn to fix the issue. Retries are capped by `max_retries` in `[skills]` config.

## Capabilities Auto-Loading

When a skill declares capability names from your installed taps, for example:

```yaml
capabilities: git memory
```

Activation then:

1. Resolves the named capabilities and selected provider files from taps.
2. Skips capabilities with missing required environment variables while still activating the skill body.
3. Runs the install scripts of a capability that brings a command instead of a server, as `capability enable` does.
   If they fail, the skill activates without that capability and the result says so.
4. Enables backing servers with only the tools each capability allows, and records the servers loaded by the skill for
   later release. A server two capabilities share keeps the tools it exposes and adds the ones the next one allows.
5. On a server the role already runs, makes the tools the capability grants available while the skill is active, even
   when the role's own tool list hides them. A role whose manifest grants exact `server:tool` pairs gets nothing added.

Forgetting a skill decrements those server references and removes the tools it granted on role servers, except those
another active capability or skill still grants. A shared server is disabled/removed when the last tracked reference is
released. This is separate from the capability tool’s direct-mode LRU and does not run its domain gate. Plugin skills can
also load the plugin’s `mcp.json` servers.

For installed `memory`/`codesearch` capabilities with these provider files, override the provider in config:

```toml
[capabilities]
memory = "octobrain"
codesearch = "octocode"
```

For capability metadata, semantic routing, tap-qualified references, and `OCTOMIND_CAPABILITIES`, see [Token
efficiency](16-token-efficiency.md).

## /skill Command

List or toggle skills interactively during a session:

| Command | Effect |
|---------|--------|
| `/skill` | List active skills first, then alphabetical; 15 per page |
| `/skill 2` | Show page two, if present |
| `/skill *review*` | Filter names/descriptions by a case-insensitive `*` pattern |
| `/skill *review* 2` | Show page two of the filtered list |
| `/skill project-review` | Toggle the exact skill name |
| `/skill developer/spec-authoring` | Toggle that tap skill’s instructions from outside `developer` |

```text
/skill
/skill *review*
/skill *review* 2
/skill project-review
```

Tab completion suggests bare names and qualified tap references after `/skill `.

### `skill` MCP tool

The AI-facing `skill` tool exposes three actions: `list`, `use`, and `forget`. The `list` action accepts optional
`pattern` (substring filter on name/description), `offset`, and `limit` (default `20`) parameters for pagination. Pass
one of these argument objects to the `skill` tool:

```json
{"action":"list","pattern":"review","offset":0,"limit":20}
```

```json
{"action":"forget","name":"project-review"}
```

## Authoring Checklist

There is no shipped lint tool. When authoring a skill, verify by hand:

- `SKILL.md` has valid frontmatter with both `name` and `description` (missing either silently drops the skill).
- The frontmatter `name` matches the skill's directory name (required for `use`/`forget`/auto-activation).
- If you ship a `validate` script, make it executable (`chmod +x`) — a non-executable script fails to spawn at
  end-of-turn.
- A `validate` script that should correct the model must exit non-zero **and** write to stderr/stdout; a silent `exit 1`
  produces no feedback.

## Common questions

**Why did my rule not activate?** Check that the skill is in a supported automatic location and its name matches the
directory. For a tap skill, check `agents/<namespace>/skills/` against the session namespace. For a project or global
skill, check that `domains:` contains the namespace or `*`. Restart after adding a skill, and send a request with at least
eight non-whitespace characters. Use `/skill project-review` to test manual loading independently.

**Why did validation not run?** It is disabled by default and the runner searches taps only. Check the executable bit on
Unix. `validation_timeout = 0` means one hour in the current implementation, not an unlimited wait. Timeouts and spawn
errors are debug-logged; they do not generate model repair feedback.

```text
/loglevel debug
/skill
Review the current changes and include a validation statement.
/loglevel info
```

**Why are tools missing after activation?** `allowed-tools` does not install or authorize tools. Capability loading can
fail or skip missing required environment variables while the skill body still activates. Inspect the AI-facing `skill`
list/use result and your installed capability configuration.

## Source reference

| Surface | Source |
|---------|--------|
| Metadata, discovery, and tool actions | [src/mcp/runtime/skill.rs](../../src/mcp/runtime/skill.rs) |
| Activation, env loading, and validators | [src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) |
| Slash command | [src/session/chat/session/commands/skill.rs](../../src/session/chat/session/commands/skill.rs) |
| Defaults and configuration | [config-templates/default.toml](../../config-templates/default.toml), [src/config/mod.rs](../../src/config/mod.rs) |
| Compression boundary | [src/session/chat/conversation_compression/mod.rs](../../src/session/chat/conversation_compression/mod.rs) |

## See also

- [Tap system](../integration/04-tap-system.md)
- [MCP tools](07-mcp-tools.md)
- [Cross-session learning](13-learning.md)
- [Token efficiency](16-token-efficiency.md)
- [Configuration reference](../reference/03-config-reference.md)
