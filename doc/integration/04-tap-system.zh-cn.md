# Tap 系统：分享与安装可复用的 AI 智能体

用 tap（可分享的智能体包系统）安装和编写可复用的 Octomind 智能体、技能、能力、工作流和插件。本指南涵盖 tap 管理、清单配置，以及开发 tap 时需要了解的缓存行为。

## 管理 tap

### 列出 tap

```bash
octomind tap
```

### 添加 tap

```bash
# From GitHub
octomind tap myorg/my-agents

# From local directory (symlink)
octomind tap myorg/my-agents ./octomind-my-agents
```

本地目录必须已经存在。使用 `./` 或绝对路径，软链接目标才能正确解析。

### 移除 tap

```bash
octomind untap myorg/my-agents
```

移除本地 tap 会删除其注册和软链接，保留源目录。移除 GitHub tap 会把它的克隆留在磁盘上。两种操作都不清除单独的智能体清单缓存。

### 创建新 tap

```bash
octomind tap init myorg/my-agents --agent my-agents
```

该命令使用默认 tap 中的脚手架（本地下载的内置 tap 里的 `scaffolds/tap/`）生成一个可以直接使用的 tap。一条命令完成以下工作：

1. 把脚手架渲染到 `./octomind-my-agents/`（可用 `--dir` 指定其他目录），并替换文件路径和文件内容中的 `__TOKEN__` 占位符（例如起步智能体名称 `__AGENT_NAME__`）。只要有占位符未被替换，渲染就会失败；目标目录非空时也会拒绝执行。

2. 用 `sh -c` 运行 `scaffold.toml` 中 `[post_create] validate` 配置的可选命令。
3. 初始化 Git 仓库。
4. 把目录注册为本地 tap。

`--agent` 用来指定起步智能体的名称，默认与仓库名相同。名称只能由小写字母、数字和连字符组成，并以字母开头，因此不含 `:`。起步智能体写入 `agents/<name>/default.toml`，它的标签是 `<name>`。用这个名称启动它：

```bash
octomind run my-agents
```

如果要同时指定输出目录和起步智能体：

```bash
octomind tap init myorg/review-tools --dir ./review-tools --agent review-tools
```

发布时，请使用你自己 GitHub 账户下的 tap ID。从远程安装时要求仓库名为 `octomind-<repo>`；对 `myorg/my-agents` 来说，就是 `myorg/octomind-my-agents`。

### 内置 tap

默认 tap `muvon/tap` 始终作为**最低优先级兜底**存在。它首次使用时自动克隆，不能添加（`tap muvon/tap` 被拒绝）也不能移除（`untap muvon/tap` 被拒绝）。

配置的 `[registry]` 段指定它以及要提供的修订版：

```toml
# In config.toml
[registry]
tap = "muvon/tap"   # built-in tap, in user/repo form
ref = "<branch|tag|commit>"   # revision of the built-in tap to serve
```

两个键都来自你的配置；Octomind 对它们没有内置兜底。配置升级从模板写入它们。你用 `octomind tap` 添加的 tap 跟随其默认分支。

## tap 优先级

清单没有缓存时，按以下优先级查找：

1. 用户添加的 tap（按添加顺序）
2. 内置默认 tap（`muvon/tap`）

多个 tap 提供同名智能体时，**以列在前面的 tap 为准**，并输出一行 debug 级日志（`'…' found in multiple taps — using first match`）。技能查找同样是先到先得。清单中不带前缀的能力引用先尝试智能体自己的 tap；固定引用和提供方覆盖进一步限定能力查找，见下。

## tap 布局

tap 是含以下内容的 Git 仓库（或本地目录）：

```text
agents/
  namespace/
    default.toml         # Base agent (tag = namespace)
    variant.toml         # Variant (tag = namespace:variant)
    skills/
      skill-name/
        SKILL.md         # Owned skill, applies to the whole namespace
        scripts/         # Executable scripts
        references/      # Documentation files
        assets/          # Static files
deps/
  org/
    tool.sh              # Dependency install script (idempotent)
capabilities/
  capability-name/
    config.toml          # REQUIRED: triggers = [...] (drives auto-activation); optional domains = [...]
    default.toml         # Provider wiring (deps / server_refs / allowed_tools / mcp.servers)
    local.toml           # Alternate provider, selected via [capabilities] override
workflows/
  review.toml            # Public external workflow definition
plugins/
  plugin-name/           # Agent Plugin package discovered from the tap
```

`agents/` 下每个目录是一个**命名空间**。其 `default.toml` 是命名空间的**基础智能体**，标签为 `<namespace>`。其他每个 `<variant>.toml` 是一个**变体**，标签为 `<namespace>:<variant>`。标签 `<namespace>:default` 是基础智能体，规范形式为 `<namespace>`。命名空间可以只有变体而没有 `default.toml`。`agents/<namespace>/skills/` 下的技能属于该命名空间。见[技能](#skills)。

> 使用 tap 涉及两类文件：**磁盘上的 tap 仓库**（上面的树——`agents/`、`deps/`、`capabilities/`、`workflows/` 和 `plugins/`）和**你的 `config.toml`**（`[taps]`、`[capabilities]` 和 `[registry]` 所在处）。下面每个 TOML 片段都标明属于哪个文件。

## 智能体清单

智能体清单是 TOML 文件，位于 `agents/<namespace>/default.toml`（基础智能体）和 `agents/<namespace>/<variant>.toml`（变体）。命名空间名和变体名都只能由小写字母、数字和连字符组成，并以字母开头。`agents/<namespace>/` 下的符号链接不会被列为智能体；但如果它用纯文件名指向同一目录中的清单（`chief.toml -> default.toml`），它就是一个**别名**，tap 用这种方式让旧的智能体名称继续可用。这时 `<namespace>:chief` 启动链接背后的智能体，用旧名称保存的会话会以该智能体恢复，info 级日志会记录 `` `<tag>` is an alias of `<target>`; using `<target>` ``。标签补全和智能体列表不包含别名。指向本目录之外的链接不算别名；同名的实体清单则是一个独立的智能体，永远不会被重定向。直接放在 `agents/` 下的 `agents/<name>.toml` 文件是错误，错误信息会指出它应有的路径 `agents/<name>/default.toml`。变体是一份完整独立的清单，不从基础智能体继承任何内容。为了让智能体能被发现，清单必须带有 `# Title:` 和 `# Description:` 头部注释，它们供 `tap` 工具匹配智能体使用（即嵌入语料）。`octomind run` 的 shell 自动补全**不**使用这些注释，只根据文件名推导标签：

```toml
# agents/developer/default.toml
# Agent: developer
# Title: Developer
# Description: Review source code and explain implementation choices.

[[roles]]
name = "developer"
system = "Review source code and explain implementation choices. Working directory: {{CWD}}."
welcome = ""

[roles.mcp]
server_refs = ["core", "runtime", "orchestration"]
allowed_tools = ["core:*", "runtime:*", "orchestration:*"]
```

角色的 `name` **总是由标签强制注入**：智能体名称会写入第一个 `[[roles]]` 条目的 `name`，覆盖你在那里声明的任何值。你可以为了可读性声明 `name`，但应以文件名决定的标签为准。清单可以包含任意配置段，例如角色、命令和 MCP 服务器。

`octomind run <tag>` 启动该智能体。`octomind run developer` 启动 `agents/developer/default.toml`，`octomind run acme:reviewer` 启动私有 tap 的 `agents/acme/reviewer.toml`。未知变体是错误，会列出该命名空间的智能体。智能体的专长是技能，变体是例外；见[技能还是变体](#skill-or-variant)。

如果角色需要能管理自身配置的工具（`mcp` / `skill` / `capability`），请在 `server_refs` 中加入 `"runtime"`。需要 `tap`、`schedule` 或 `monitor` 时，加入 `"orchestration"`。规划由插件完成，不是工具；只有在启用了压缩注意力或治理、需要条件性的 `recall` 时，才需要 `core`。

## 技能还是变体

智能体覆盖一整个工作领域并亲自做事。领域内的专长（某流程、格式、司法辖区、平台）是该智能体命名空间的技能。这是默认做法，社区 tap `muvon/tap` 就是这样构建的：34 个基础智能体、数百个归属命名空间的技能、没有变体。

变体（`<namespace>:<variant>`）是例外。它用于私有 tap，且仅当技能做不到时。按此顺序提问来选择：

1. 智能体需要某流程、格式、司法辖区或平台的额外指令吗？写技能。
2. 它需要基础智能体之外的额外工具吗？写一个在 frontmatter 中用 `capabilities:` 带上它们的技能。
3. 它需要自己的系统提示词和身份、自己的能力集（更少或不同工具）、自己的模型或自己的安全规则吗？写变体。

变体是完整独立清单，因此它从基础智能体重复的每一项都得手工保持同步。

## 技能

每个 tap 技能位于 `agents/<namespace>/skills/<skill>/SKILL.md`。其归属命名空间来自该路径，包含基础智能体和每个变体。Octomind 忽略旧版顶层 tap `skills/` 目录以及 tap 技能 frontmatter 中的任何 `domains:`。把每个旧技能移到其归属命名空间下并删掉该字段；单独的能力 `domains` 门槛不变。

规则、工作流步骤、`OCTOMIND_SKILLS` 以及按裸名称加载，都只能在技能所属的命名空间内激活 tap 技能。手动列表会包含所有已安装 tap 的命名空间。要借用另一个命名空间的指令，请使用 `/skill <namespace>/<name>`，或向 `skill` 工具传入同样的引用；这种方式不会激活能力或验证器。如果任务需要该专家智能体的工具，应直接运行它或把任务委派给它。见[技能](../usage/15-skills.zh-cn.md)。

技能**不只来自 tap**。它们按以下顺序解析（先到先得，按名去重）：tap，然后 `<workdir>/.agents/skills/`，然后 `~/.agents/skills/`。接着搜索 Agent Plugin 技能，再之后是 Besydr 之类插件生成的技能。后面的来源不能遮蔽已按名找到的编写技能。tap 归属规则不改变这些来源。[经 MCP 的技能](../usage/07-mcp-tools.zh-cn.md#skill--skill-management-from-taps)是另一套机制：`skill` 工具从已连接服务器加载，不从 tap 目录。

技能可以在 frontmatter 中声明 `capabilities: [...]`。完整激活会加载这些能力的服务器，手动跨命名空间加载则不会。遗忘技能会释放它持有的服务器引用；此前注入的内容会在下一次压缩时清理。

### 技能结构

```text
agents/developer/skills/code-review/
  SKILL.md              # Instructions (injected into context)
  validate              # Optional: validation script
  scripts/
    lint.sh             # Executable scripts
    test.sh
  references/
    style-guide.md      # Documentation for AI to read
    patterns.md
  assets/
    config.json         # Static files
```

### 在会话中使用技能

MCP `skill` 调用使用这些 JSON 参数。先列出技能，再使用确切的已安装名称（这里是 `code-review`）：

```json
{"action":"list"}
```

```json
{"action":"use","name":"code-review"}
```

```json
{"action":"forget","name":"code-review"}
```

编写说明和完整 `SKILL.md` 示例见[技能](../usage/15-skills.zh-cn.md)。

激活时，技能指令以及脚本、参考资料和素材的资源目录被注入上下文；资源路径为绝对路径。

## 清单占位符

INPUT 和 ENV 占位符在[解析流水线](#from-the-cli)中解析，在依赖脚本和 MCP 初始化之前。CWD 稍后在渲染提示词时解析。不想被替换的字面量用双倍花括号转义（`{{{{INPUT:KEY}}}}`）。

- **`{{INPUT:KEY}}`**：持久保存的值。只向用户询问**一次**，之后保存到数据根目录下的 `inputs.toml`，以后每次运行直接复用。适合只想输入一次的凭据或 ID。（在非交互解析模式下，缺少值会导致失败。在会话进程内提供服务的 tap 运行属于这种模式，单独启动的 `octomind acp` 进程则不属于。无人值守运行之前，请先填好这些输入。）

- **`{{ENV:KEY}}`**：环境变量。只要 `KEY` 已经设置（即使是空字符串），就直接使用；否则会询问用户，并把输入值追加到当前目录的 `./.env`（下次运行时自动加载），同时设置到当前进程中。

- **`{{CWD}}`** — 运行时当前工作目录（由提示词占位层解析，例如在角色 `system` 提示词中）。

当智能体调用 `tap(action="run", prompt=…)` 时，运行时从该调用者可达的智能体中挑选目标：

- 带 `orchestration` 能力的基础智能体，无需任何头部注释就能调用自己命名空间中的变体。
- 基础智能体的 `# Uses:` 头部注释可以增加能调用的智能体：它是一个逗号分隔的列表，条目可以是 `<namespace>`、`<namespace>:<variant>`，或表示其他所有智能体（含变体）的 `*`。带有此头部注释的智能体要声明 `orchestration` 能力。如果列表中有空条目、智能体自己的名称或不存在的智能体，加载该智能体时就会报错。
- 变体没有 `# Uses:` 头部注释（运行时不读取它），只能调用自身的副本。
- 不是 tap 智能体的调用方（例如本地配置中的角色）可以调用所有已安装的智能体。

```toml
# agents/assistant/default.toml
# Uses: *
```

在社区 tap 中，只有 `assistant` 带 `# Uses: *`；其他带 `orchestration` 能力的智能体只列出负责接手其部分工作的智能体。在 tap 检出目录中运行 `grep -H '^# Uses:' agents/*/default.toml`，即可查看当前的交接关系。即使一个智能体不能调用任何其他智能体，它仍可以用 `tap` 启动自身的副本（见[在会话内](#from-within-a-session--the-tap-orchestration-tool)）。

例如，在清单中使用存储的项目标签和环境提供的服务 URL：

```toml
# agents/service/default.toml
# Title: Service Reviewer
# Description: Review the service identified by your configured project label and URL.
[[roles]]
name = "service"
system = "Project {{INPUT:PROJECT_LABEL}} at {{ENV:SERVICE_URL}}. Working directory: {{CWD}}."
welcome = ""
```

先以交互方式运行一次，回答 `PROJECT_LABEL` 的提问。现有的 `.env` 会在 CLI 启动时加载，并覆盖进程环境变量中的同名值，因此请确保其中的 `SERVICE_URL` 与你期望的值一致：

```bash
SERVICE_URL=http://127.0.0.1:9000 octomind run service
```

## 依赖（`[deps]`）

智能体清单（及能力提供方文件）在 `[deps] require` 下声明外部工具依赖：

```toml
# In an agent manifest or capability provider .toml (in the tap repo)
[deps]
require = ["local/git"]
```

每个条目是 `org/tool` 字符串，对应脚本 `<tap_root>/deps/<org>/<tool>.sh`（如 `local/git` → `deps/local/git.sh`）。扁平名称在语法上不被拒绝；它们直接解析到 `deps/<name>.sh`，文件存在才有效。脚本：

- 每次解析智能体标签时（不只是首次运行）都会按顺序用 `bash` 运行这些脚本，因此它们必须是**幂等**的：工具已经安装时立即以 `0` 退出，需要中止时返回非零值。
- 它们在 `{{INPUT}}`/`{{ENV}}` 占位符解析**之后**、MCP 初始化**之前**运行。
- 执行约定：stdin 为 null，stdout 会被抑制（留给 Octomind 使用），stderr 会被捕获，并在失败时写入错误信息；以 `0` 退出表示成功，非零表示中止并报错。

依赖检查脚本 `deps/local/git.sh` 可以在缺少前提条件时给出明确的失败信息：

```bash
#!/bin/bash
if command -v git >/dev/null 2>&1; then
  exit 0
fi
printf '%s\n' 'Install Git and rerun the agent.' >&2
exit 1
```

## 能力

可在运行时发现的能力需要元数据加至少一个提供方文件：

```text
capabilities/
  git-tools/
    config.toml      # REQUIRED: triggers = [...]; optional domains = [...]
    default.toml     # default provider wiring
    local.toml       # alternate provider
```

`config.toml` 携带所有提供方文件共享的元数据：

| 键 | 要求 | 行为 |
|-----|-------------|----------|
| `triggers` | 非空数组 | 用于语义自动激活的短语；运行时加载拒绝缺失/为空的 triggers。 |
| `domains` | 可选的命名空间数组；空表示通用 | 运行时激活要求运行中智能体的命名空间在列，如 `developer` 和 `developer:acme` 对应 `developer`。 |

域限制适用于运行时自动激活、`capability list`/`discover`/`enable` 和 `OCTOMIND_CAPABILITIES`。智能体清单中静态的 `capabilities = [...]` 展开则直接读取提供方的配置，不执行这项元数据限制。每个提供方文件包含 `[deps]`、`[roles.mcp]` 引用和工具过滤器，还可以包含 `[[mcp.servers]]` 定义。

对 `capabilities/git-tools/config.toml`：

```toml
triggers = ["inspect git history", "check repository changes"]
domains = ["developer"]
```

把能力文件保存在前面创建的 `octomind-my-agents` tap 下，并保留依赖示例中的 `deps/local/git.sh` 脚本。这些元数据键由注册表解析，不是 Octomind 顶层配置。创建默认提供方：

```toml
# capabilities/git-tools/default.toml
[deps]
require = ["local/git"]
```

这是一个只声明依赖的能力：激活它会检查 Git 是否已安装，但不会提供额外的 MCP 工具。提供方也可以绑定一个已经配置好的服务器，供清单静态展开使用：

```toml
# capabilities/runtime-control/default.toml
[roles.mcp]
server_refs = ["runtime"]
allowed_tools = ["runtime:*"]
```

这里的 `[roles.mcp]` 是由清单展开消费的提供方片段，不是角色声明。在智能体清单中保留带显式 `name` 的 `[[roles]]`。运行时启用能力需要具体的 `[[mcp.servers]]` 配置或要安装的依赖；仅含引用的片段用于静态清单展开。

### 引用能力

能力引用——智能体清单中的 `capabilities = [...]`、技能 frontmatter 中的 `capabilities: [...]`、`capability(action="enable", name="git-tools")` 和 `OCTOMIND_CAPABILITIES`——接受同样三种形式：

- `git-tools` — 按顺序搜索各 tap，先命中者胜（智能体清单先试自己的 tap）。
- `octomind/git-tools` — 只看内置基线 tap；它不提供该能力则失败。
- `myorg/git-tools` — 固定到第一个所有者为 `myorg` 的已连接 tap。

如果某个第三方 tap 提供了与基线能力同名的能力，固定引用就很重要：不带前缀的引用会解析到列表中排在最前的 tap。固定引用的能力，其 `[deps]` 脚本在它自己所在的 tap 中运行，而不是在引用它的智能体所在的 tap 中运行。提供方覆盖（见下文）和已激活能力的注册表都以不带前缀的名称为键，因此加载之后，`myorg/git-tools` 和 `git-tools` 就是同一个能力。

例如，把本地 tap 中之前的 `agents/developer/default.toml` 换成下面的清单。能力引用放在顶层、任何表头之前：

```toml
# agents/developer/default.toml
# Title: Developer
# Description: Review source code after checking that Git is installed.
capabilities = ["myorg/git-tools"]

[[roles]]
name = "developer"
system = "Review source code and explain your findings."
welcome = ""
```

运行时激活时，先列出可用能力并选确切名称：

```json
{"action":"list"}
```

```json
{"action":"enable","name":"myorg/git-tools"}
```

要在启动时为 developer 域角色请求它：

```bash
OCTOMIND_CAPABILITIES=myorg/git-tools octomind run developer
```

### 提供方覆盖

要换用其他提供方，请先创建它的文件。本例使用同样的依赖检查：

```toml
# capabilities/git-tools/local.toml
[deps]
require = ["local/git"]
```

然后在 `config/config.toml` 中选它：

```toml
# In config.toml
[capabilities]
git-tools = "local"
```

这样就选中了 tap 内的 `capabilities/git-tools/local.toml`。如果不做覆盖，使用的文件名是 `default.toml`。

## 模型覆盖

在配置中为特定 tap 智能体设置首选模型：

```toml
# In config.toml
[taps]
"my-agents" = "octohub:auto"
```

键是标签或命名空间。`"acme:reviewer"` 适用于该变体；`"acme"` 适用于基础智能体和所有没有自己键的变体，精确标签优先于其命名空间。以智能体别名写的键排在精确标签之后、命名空间之前。

这只替换 `octomind run my-agents` 的主模型名；其他参数继承 `[model]`，除非角色覆盖。显式运行时字段优先，其次是清单角色配置档，然后是 tap 名称映射，最后是 `[model]`。

## 使用 tap 智能体

### 从 CLI

按名称运行 tap 智能体：

```bash
octomind run my-agents
```

这使用上面创建的起步智能体。用以下命令发现本机已安装的标签：

```bash
octomind complete run
```

不带参数的 `octomind run` 启动配置中的 `default`，即 `assistant`。如果配置中定义了与某个 tap 智能体同名的角色，该角色优先于 tap 智能体；`octomind acp` 和 `/role` 命令也是如此。`tap(action="run")` 的 `role` 参数只会选择已安装的或会话私有的 tap 角色，绝不会选择本地配置中的角色。带 `:` 的标签如果在任何 tap 中都找不到，就会报错：错误信息会列出该命名空间中的智能体，或说明该标签不在任何已安装的 tap 中。

要定义一个会话私有的专家智能体，先调用 `tap(action="create")`，再运行返回的角色标签。除非显式授予，否则该专家智能体没有任何工具。`tap(action="persist")` 会把它保存到个人 tap，且不弹出审批提示；`tap(action="unpersist")` 则将其删除。见[委派示例](../use-cases/05-multi-agent-delegation.zh-cn.md)。

要以只读会话启动智能体（护栏钩子等用户配置脚本仍运行；`/run` 和 `/workflow` 被拒绝），加 `--readonly`；见[只读会话](../usage/05-sessions.zh-cn.md#read-only-sessions)。

当名称解析到 tap 智能体时，Octomind 运行完整解析流水线：

1. 从 tap **获取**匹配的智能体清单（先到先得；本地缓存——见[清单缓存](#manifest-caching)）

2. **展开能力** — 清单中声明的 `capabilities = [...]` 会解析并合并（见[引用能力](#referencing-capabilities)）。如果某项能力的配置引用了未设置或为空的 `{{ENV:KEY}}`，它会连同其依赖和服务器一起被跳过，与自动激活同样的门槛，因此智能体不带该工具启动而不是索要其密钥。

3. **解析占位符** — 替换 `{{INPUT:KEY}}`（询问一次并缓存）和 `{{ENV:KEY}}`（环境值，含显式空字符串，或询问后写入 `.env` 兜底）（见[清单占位符](#manifest-placeholders)）

4. **运行依赖脚本** — `[deps] require = [...]` 脚本在 MCP 初始化前运行（见[依赖](#dependencies-deps)）

5. **注入标签**作为角色名（智能体名成为角色的 `name`）
6. 把清单**合并**进配置并启动会话

如果清单缺少某个必需的值，解析过程可能在会话开始前通过 stderr 向你询问。在自动化运行 ACP 智能体和 tap 任务之前，请先提供好凭据；不要指望能通过它们的 stdin 交互输入凭据。

### 在会话内 — `tap` 编排工具

在运行中的会话里，模型可以使用 `orchestration` 内置服务器提供的 `tap` 工具，把任务交给另一个智能体。运行时根据提示词匹配智能体，模型也可以用 `role`（智能体名称）直接指定。智能体可以用这种方式启动自身的副本（把 `role` 设为自己的名称；如果它无法调用其他智能体，也可以不传 `role`），传入 `readonly: true` 则启动只读副本。

被启动的智能体知道自己要向另一个智能体汇报，因为 octomind 在它的系统提示词中加入了 `<delegated_run>` 段。运行过程中没有人能回答它，所以它不会提问，而是按任务简报最合理的理解完成工作，并说明自己做了哪些假设。需要用户明确同意的步骤（删除、部署、发送、发布、付款）除非简报点名了该具体步骤，否则不会执行，并会在最终消息中说明。最终消息以结果开头。因此，简报只需写清任务、依据和验收检查，不必写“不要提问”或“返回完整结果”之类的话。管道运行和 JSONL 运行（包括工作流步骤）会在 `<autonomy>` 段中得到同样的规则。

以下是各次 MCP 调用的 JSON 参数对象：

```json
{"action": "run", "prompt": "Summarize the project instructions", "workdir": "/tmp"}
```

```json
{"action": "list"}
```

请把下面的示例 ID 换成 `run` 实际返回的 `id`：

```json
{"action": "stop", "session": "tap-my-agents-red-door"}
```

运行停止或结束后，可以在同一个父会话中恢复它：

```json
{"action": "run", "session": "tap-my-agents-red-door", "prompt": "Summarize your conclusions"}
```

`model` 是可选参数，用来覆盖子智能体的模型，而不改变角色。省略时，新的运行使用配置的模型，恢复的运行沿用它保存的模型。

`effort` 是可选参数，用来覆盖子智能体的推理强度（`none`、`low`、`medium`、`high`、`xhigh` 或 `max`）。省略时，新的运行使用角色配置的级别，恢复的运行沿用启动时的级别。

`workdir` 默认为父会话的目录。恢复运行时沿用原来的角色和工作目录；如果任务仍在运行，恢复请求会被拒绝。任务记录在父会话中，因此 `list` 列出的是运行记录，而不是已安装角色的目录。

要在当前会话中按意图激活能力，请使用附加的 `capability` 动作：

```json
{"action": "capability", "prompt": "Search the codebase for authentication handlers"}
```

每次 `run` 返回形如 `tap-<role-with-dashes>-<word>-<word>` 的运行 ID（如 `my-agents` 对应 `tap-my-agents-red-door`）。没有两次运行得到相同词对，相邻运行两个词都不共用。用该 ID `stop` 运行或恢复它（在后续 `run` 中作为 `session` 传回）。

不传 `role` 时，`run` 会[匹配任务简报](../usage/07-mcp-tools.zh-cn.md#agent-matching)：先与可调用智能体的头部注释比较，再与全目录中头部注释和所属技能元数据的综合得分比较。只有可调用的智能体才能被选中，插件的判断也不能推翻评分器。如果两轮都没有匹配，`run` 不会启动任何智能体，而是返回一条以 `No agent was matched to this task.` 开头的错误，并附上最接近的可调用智能体头部注释。显式指定一个可调用的 `role` 则跳过匹配。匹配需要本地嵌入模型。运行总在后台执行，回复会在下一回合以用户消息的形式送达。完整 schema 见 [MCP 工具 — `tap`](../usage/07-mcp-tools.zh-cn.md#tap-tool-run-agents-from-taps)。

## 常见问题

| 现象 | 检查内容 |
|---------|---------------|
| GitHub 克隆失败 | tap `user/repo` 映射到 `user/octomind-repo`；检查该仓库和你的 Git 凭据。 |
| 本地编辑不生效 | 软链接是实时的，但新鲜的清单缓存优先。检查该标签的缓存文件。 |
| 已移除 tap 的智能体仍能解析 | 移除 tap 不删除缓存清单。 |
| 元数据导致发现失败 | 在第一个 TOML 表之前加非空的 `# Title:` 和 `# Description:` 头注释。 |
| 后台运行在初始化前等待 | 使用 ACP 前交互预填 INPUT 和 ENV 值。 |
| 某能力不可用 | 检查所选提供方文件、确切名称/前缀和运行时域门槛。 |
| 模型覆盖似乎被忽略 | 角色的显式模型名和运行时覆盖优先于 `[taps]`。 |

做短期缓存实验时，在 `config/config.toml` 中用：

```toml
[registry]
cache_ttl_hours = 0
```

即使缓存文件已经过期，也会先返回现有副本，再在后台刷新。如果想让某个在本地编辑过的清单立即同步读取，只删除它的缓存副本即可：

```bash
# macOS/Linux default; set OCTOMIND_DATA_DIR here if you use another data root.
rm -f "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}"/agents/developer.*.toml
octomind run developer
```

## 存储

以下路径都相对数据根目录：设置了 `OCTOMIND_DATA_DIR` 时用它，否则 macOS/Linux 为 `~/.local/share/octomind`、Windows 为 `%LOCALAPPDATA%/octomind`。tap 注册存在 `taps.toml`；`config/config.toml` 中的 `[taps]` 保存模型覆盖，不是注册表来源列表。tap 位于 `taps/`。名为 `user/repo` 的 tap 位于 `taps/<user>/octomind-<repo>/`——首段是用户名，每个仓库目录带 `octomind-` 前缀：

```text
taps/
  myorg/
    octomind-my-agents/   # git clone or symlink (tap myorg/my-agents)
  muvon/
    octomind-tap/         # built-in default (muvon/tap)
```

GitHub tap 从 `github.com/<user>/octomind-<repo>` 克隆（注意仓库名的 `octomind-` 前缀），在完整加载 tap 时同步，最多每 15 分钟一次，新版 octomind 首次运行时立即同步。热路径发现使用已在本地的 tap 数据，不同步。本地 tap 是实时软链接，但智能体解析仍使用下面单独的清单缓存。默认 `muvon/tap` 首次使用时自动克隆。

GitHub tap 的克隆是只读镜像：每次同步把它重置到上游默认分支（内置 tap 则到 `[registry] ref`），丢弃其中的本地编辑、本地提交和新文件。内置 tap 同步失败时，Octomind 在 stderr 打印一行（`Could not update tap …; the previous checkout is still in use`），下次启动再试。要定制智能体，用本地 tap 或推送到 tap 的仓库。

同步在后台进行。克隆中还没有的智能体名会等待该次运行启动的同步（最多 30 秒），然后再查一次，因此上次同步之后发布的智能体首次尝试即可解析。

### 清单缓存

获取的智能体清单与 tap 仓库分开缓存于：

```text
agents/<tag>.<source>.toml
```

变体标签中的 `:` 写作 `_`，因此 `acme:reviewer` 缓存为 `agents/acme_reviewer.<source>.toml`。`<source>` 是清单来源 tap；对内置 tap 还含 `[registry] ref`，字母、数字、`-` 和 `.` 以外字符写作 `_`。从另一 tap 或 ref 缓存的清单是不同文件，因此改 `[registry] tap` 或 `ref` 永远不会提供旧清单。

缓存寿命由配置中的 `[registry] cache_ttl_hours` 控制（默认 `24`）：

```toml
# In config.toml
[registry]
cache_ttl_hours = 24
```

缓存清单**新鲜**时直接使用。**过期但存在**时立即返回缓存副本并在后台刷新——因此编辑可能一直看不到，直到过期且后台刷新成功。改变 tap 优先级或移除 tap 不会使按标签键的缓存失效。没有缓存时，从 tap 同步获取清单（先到先得）并写入缓存。

保存下来的 `{{INPUT:KEY}}` 答案与缓存一起放在数据根目录下的 `inputs.toml` 中。

> `<name>@version` 标签可接受（`@version` 段会解析）但目前未使用——版本固定尚未实施。

## 另请参阅

- [tap 管理](../../src/agent/taps.rs)、[脚手架](../../src/agent/tap_scaffold.rs)和[清单解析](../../src/agent/resolver.rs)。

- [注册表与能力解析](../../src/agent/registry.rs)、[输入替换](../../src/agent/inputs.rs)、[依赖脚本](../../src/agent/deps.rs)和 [tap 工具](../../src/mcp/orchestration/tap.rs)。

- [MCP 工具](../usage/07-mcp-tools.zh-cn.md) — tap、runtime 和智能体工具参数。
- [技能](../usage/15-skills.zh-cn.md) — 技能编写与激活规则。
- [工作流](../usage/09-workflows.zh-cn.md) — tap 工作流文件与 CLI 执行。
- [配置参考](../reference/03-config-reference.zh-cn.md) — 角色与模型设置。
- [ACP 协议](02-acp-protocol.zh-cn.md) — tap 运行使用的协议，在会话进程内或经子进程 stdio。
