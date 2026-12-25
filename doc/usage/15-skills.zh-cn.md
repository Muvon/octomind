# 智能体技能：自动激活的技能与验证器

用技能把可复用的指令和配套资源加载进 Octomind 智能体会话，可带激活规则和可选验证器。本指南涵盖技能的使用以及元数据的编写。

## 开始使用

在项目根目录创建一个项目技能，然后开新会话，使自动激活池包含它：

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

手动激活它，或发送一个新请求，例如 `Review the current changes and report concrete findings.`：

```text
/skill
/skill project-review
```

再次输入 `/skill project-review` 即关闭。该项目技能的 `domains:` 和 `rules:` 不限制手动激活。
要从另一个智能体的 tap 技能加载指令，请使用限定引用 `namespace/name`。

## 技能如何工作

技能是包含 `SKILL.md` 文件（frontmatter 元数据加指令正文）的目录。激活后，技能的指令正文会被注入会话上下文，让 AI 获得相应的领域知识。

> 刚接触 tap？技能最常通过 tap 分发。添加 tap 的方法见 [Tap 系统](../integration/04-tap-system.zh-cn.md)
> （例如在任何 tap 技能可用之前，用 `octomind tap myorg/my-skills ./my-skills` 注册你的本地 tap）。

### 技能位置

对裸名称，Octomind 按以下顺序发现技能，按 frontmatter 的 `name` **先到先得**去重：

1. **Tap**（最高优先级）— 当前会话命名空间的 `<tap>/agents/<namespace>/skills/<name>/SKILL.md`
2. **项目通用目录** — `<workdir>/.agents/skills/<name>/SKILL.md`
3. **全局通用目录** — `~/.agents/skills/<name>/SKILL.md`
4. **Agent Plugin** — 已发现插件根目录下的技能（`plugins/<plugin>/skills/<name>/SKILL.md`）
5. **插件注册的技能** — 例如 Besydr 插件从过往会话生成的技能；优先级总是最低

Octomind 启动时会把仍在 `~/.config/agents/skills/` 中的技能移到 `~/.agents/skills/`；如果新目录中已经存在同名技能，该技能会保留在旧目录中，并记录这一冲突。

要给智能体增加专长，请添加技能，而不是新智能体；变体是例外（见[技能还是变体](../integration/04-tap-system.zh-cn.md#技能还是变体)）。
命名空间是 tap 中的目录 `agents/<namespace>/`。其基础智能体标签为 `<namespace>`，变体为 `<namespace>:<variant>`；见
[Tap 系统](../integration/04-tap-system.zh-cn.md#tap-布局)。手动列表显示所有已安装智能体命名空间的 tap 技能。
当前命名空间的技能用裸名称，其他命名空间的用 `namespace/name`。跨命名空间加载只注入指令：不会激活该技能的能力，
也不会暴露打包资源或运行其验证器。如果任务需要它的工具，请运行或委派给所属智能体。切换命名空间时清除跨命名空间加载。
旧的顶层 `<tap>/skills/` 目录不再搜索；把这些技能移到所属命名空间下并删除 `domains:`。

任一通用目录中的技能包无需 tap 即可使用。插件技能支持列出和手动/环境变量加载，但自动激活目前只查找 tap、通用目录和插件注册的技能。
[MCP 上的技能](07-mcp-tools.zh-cn.md#skill--来自-tap-的技能管理)由 `skill` 工具单独发现，加载时需要交互确认。
tap 命名空间归属不适用于本地、插件或 MCP 技能。

## 配置

出厂模板带有这个 `[skills]` 段。除 `activation_advice` 外每个字段都是必需的。请编辑现有的段，而不要用不完整的片段替换你的配置：

```toml
[skills]
auto_activation = true       # enable/disable auto-activation via declarative rules
activation_advice = true     # suggest relevant skills when none activated and the model can use the skill tool
auto_validation = false      # enable/disable auto-validation via validate scripts (default: false)
activation_timeout = 3       # reserved (rules are in-process, no timeout needed)
validation_timeout = 60      # seconds per script; 0 uses a one-hour timeout
max_retries = 3              # per-skill failure cap; 0 disables the cap
```

## 激活技能

**1. 环境变量** — 会话开始时预加载技能：
```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

**2. 自动激活** — frontmatter 中声明式的 `rules:` 匹配项目和消息上下文（例如存在 `Cargo.toml` 且用户提到 Rust）。
对 tap 技能，所属目录把这些规则限定在其命名空间。项目或全局技能需要匹配的 `domains:` 条目或 `"*"` 才能加入自动激活池。
基于用户输入的自动激活跳过已激活技能；运行时能力意图路径也可以评估技能规则。

**3. 手动** — 通过 `/skill` 命令或 `skill` MCP 工具：
```text
/skill project-review
```

对面向 AI 的 `skill` MCP 工具，手动激活使用以下参数对象：

```json
{"action":"use","name":"project-review"}
```

**4. 工作流步骤** — 在 `role = "developer"` 的步骤上设 `skills = ["spec-authoring"]`，预加载该命名空间的 tap 技能。
工作流步骤不能加载另一个命名空间的 tap 技能。

### 技能目录结构

```text
<name>/
  SKILL.md      # Required: metadata (frontmatter) + instructions (body)
  validate      # Optional: validation script (exit 0 = valid, stderr = error)
  scripts/      # Optional: executable scripts the skill references
  references/   # Optional: supplementary documentation
  assets/       # Optional: templates, config files, resources
```

技能激活时，`scripts/`、`references/` 和 `assets/` 中的直接文件（不含嵌套子目录）以绝对路径列在追加到注入技能块后的
`## Skill Resources` 段中，AI 可按需用 `shell`/`view` 打开。

## SKILL.md 格式

### Frontmatter

此示例用于项目或全局 `.agents/skills/` 目录下的技能。对 tap 技能请省略 `domains:`。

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

Octomind 的解析器只读取这些键：`name`、`description`、`compatibility`、`license`、`allowed-tools`、
`capabilities`、`domains` 和 `rules`。其他任何键（包括 AgentSkills 规范的 `title`）都会被静默忽略，添加它们不起任何作用。
只有 **`name` 和 `description` 都存在**时才加载技能；缺少其中任何一个，整个技能都会被跳过。

| 字段 | 必填 | 说明 |
|-------|----------|-------------|
| `name` | 是 | 按惯例使用小写加连字符的名称。用作技能标识。必须等于目录名才能按名称激活（`use`/`forget`/自动激活查找 `skills/<name>/` 并校验 frontmatter 的 `name` 匹配）。tap 技能也需匹配才会出现在 `/skill` 和 `skill` 列表视图中。 |
| `description` | 是 | 技能做什么以及何时使用。 |
| `capabilities` | 否 | 技能激活时自动加载的能力。空格分隔或 `["git", "memory"]`。 |
| `domains` | 否 | 项目/全局技能自动激活的命名空间：智能体标签去掉 `:<variant>`。tap 技能忽略此字段，以所属目录为准。 |
| `allowed-tools` | 否 | 空格分隔的预期工具名，不是权限授予。MCP `skill` 的 list/use 结果会对缺失工具发警告；斜杠命令列表不显示该兼容性警告。 |
| `license` | 否 | 许可证名（例如 `Apache-2.0`）。 |
| `compatibility` | 否 | 自由文本的环境要求（在 MCP 技能列表中显示）。 |
| `rules` | 否 | 声明式激活规则。每个 `- ` 行是一个“或”组；行内空格分隔的各项检查必须同时满足。空 = 无声明式匹配。 |

解析器是一个按行处理的小型 frontmatter 读取器，不是通用 YAML 加载器。元数据保持单行；`domains` 和 `capabilities`
用空格分隔或内联数组。避免在值上写行内注释：`domains: developer # review` 会包含额外的域 token。
未知键被忽略；不校验名称/描述长度和命名约定。

### 正文

frontmatter 之后的正文包含指令，如上面完整的 `project-review` 示例。让动作具体，把较长的辅助材料放在 `references/` 中供智能体按需阅读。

## 声明式激活规则

SKILL.md frontmatter 中的 `rules:` 字段定义技能何时应自动激活。规则在进程内求值（不启动脚本），
对每条带足够意图的新用户消息进行（见下面的[激活门槛](#激活门槛)）。

### 逻辑

- 每个 `- ` 行是一个 **“或”组**——**任一**组匹配即激活。
- 行内空格分隔的各项检查必须**同时满足**——组内**全部**匹配才激活。
- 空或省略的 `rules:` 表示无声明式匹配。

```yaml
rules:
  - content(rust) file(Cargo.toml)
  - content(cargo) bin(cargo)
```

### 检查类型

| 检查 | 语法 | 说明 |
|-------|--------|-------------|
| `file` | `file(pattern)` | 工作目录中存在文件或 glob。例如：`file(Cargo.toml)`、`file(*.go)` |
| `content` | `content(word)` | 对用户消息做不区分大小写的单词边界匹配。例如：`content(rust)` 匹配 "rust" 但不匹配 "thrust" |
| `grep` | `grep(pattern)` 或 `grep(pattern, glob)` | 搜索工作目录中的文件内容（遵从 .gitignore）。含 `/` 的 glob 匹配相对工作目录的路径，不含的匹配文件名。例如：`grep(fn main)`、`grep(fn main, *.rs)`、`grep(fn main, src/**/*.rs)` |
| `env` | `env(VAR)` 或 `env(VAR=val)` | 环境变量已设置且非空，或等于特定值。例如：`env(CI)`、`env(CI=true)` |
| `match` | `match(regex)` | 对用户消息内容做正则匹配。例如：`match(\brust\b)` |
| `bin` | `bin(name)` | 按平台查找规则能在 PATH 上找到可执行文件。例如：`bin(cargo)`、`bin(node)` |
| `session` | `session(pattern)` | 对当前会话名做不区分大小写的子串匹配。例如：`session(octomind)` 匹配 "260421-octomind-a1b2" |
| `workdir` | `workdir(pattern)` | 对工作目录路径做不区分大小写的子串匹配。例如：`workdir(rust)` 匹配 "/home/dev/rust-project" |
| `semantic` | `semantic(phrase)` 或 `semantic(phrase, threshold)` | `phrase` 与用户消息的本地嵌入余弦匹配（经 `muvon/octomind-embed`）。余弦 ≥ 阈值（默认 `0.68`）时触发。例如：当计算得分达到阈值时，`semantic(deploying to production)` 可匹配同义改写。 |

### 求值上下文

- **`file`**、**`grep`**、**`workdir`** — 针对项目工作目录求值。
- **`content`**、**`match`**、**`semantic`** — 针对用户消息文本求值。
- **`env`** — 针对环境变量求值。
- **`bin`** — 针对系统 PATH 求值。
- **`session`** — 针对当前会话名求值。
- 已激活的技能会跳过。

### 激活门槛

自动激活会跳过一些消息，这样一个无意间出现的词不会启动你并不需要的 MCP 服务器：

- **意图门槛** — 用户消息（去除 XML 后）必须有**至少 8 个非空白字符**。像 `try`、`ok`、`do it`、`fix bug`
  这样的简短应答永远不会触发任何技能（或能力）自动激活。
- **XML 块剥离** — 在任何 `content`/`match`/`semantic` 求值前，从消息中移除 `<tag>...</tag>` 块（注入的
  `<skill>` 内容、`<validation>` 反馈、粘贴的日志、系统标签），使注入的上下文不会触发误判。
- **语义平手弃权** — 当每个匹配的规则组都含 `semantic(...)` 检查时，它必须在余弦上领先激活池中次优语义候选 **0.05**；
  如果两个技能的得分几乎持平，则**两个都不**激活。不含语义检查的匹配组不受这一分差门槛限制；但给语义组加上 `file(...)` 并不能绕过它。
  嵌入模型未就绪时 `semantic` 检查求值为 `false`。

### 域范围限定

项目和全局技能用 `domains:` 限制哪些命名空间评估其规则：

```yaml
domains: developer devops
```

- 匹配使用角色标签的命名空间：`developer` 和 `developer:acme` 都匹配 `domains: developer`。
  `domains: "*"` 匹配任意命名空间。
- 省略 `domains:` 会使项目或全局技能不进入自动激活池，但不妨碍手动激活或显式预加载。
- tap 技能的自动激活和预加载范围来自 `agents/<namespace>/skills/`。tap 技能中的 `domains:` 字段不改变该范围。
  限定的跨命名空间引用仅用于手动加载。

## 环境变量：OCTOMIND_SKILLS

在会话开始时预加载技能。值为逗号分隔的确切技能名：

```bash
export OCTOMIND_SKILLS=project-review
octomind run developer
```

- 技能在启动时加载并标记为环境变量加载；`/done` 压缩成功后会去掉它们注入的内容块，而自动压缩会保留活动技能的内容块
- 环境变量加载的技能不评估声明式规则
- 使用裸名称。对 tap 技能，只有当前命名空间的才可用。项目、全局及其他非 tap 来源保持常规查找优先级。
- 未知的技能名会被跳过，并发出警告
- `OCTOMIND_SKILLS` 不做别名、子串、glob 或语义查找
- 已激活的技能不会重复注入

## Validate 脚本

技能自己目录中可选的名为 `validate` 的可执行脚本（tap 技能为
`<tap>/agents/<namespace>/skills/<name>/validate`）检查助手回复。自动验证目前只搜索 tap 目录：
通用目录或插件中的验证器不会经此路径运行，手动跨命名空间加载也不会登记验证器。启用 `[skills].auto_validation` 才能使用。

**协议：**

- 仅在最后一条助手消息上运行（回合结束）
- Unix 上脚本必须可执行；Windows 经 Git Bash 运行脚本
- `argv[1]` = `"assistant"`（总是——脚本接收助手回复）
- `stdin` = 助手消息内容
- 在项目工作目录中运行
- **exit 0** = 输出有效（同时重置该技能的重试计数）
- **失败**（重试 + 给 LLM 反馈）要求**非零退出且捕获到的输出非空**。捕获输出为 stderr，stderr 为空时用 stdout。
  没有任何 stderr/stdout 输出的非零退出**不产生反馈**，也**不增加**重试计数——所以别写一个无声的 `exit 1`
  就指望模型被纠正。

例如，把前面的 `project-review` 技能复制到本地 tap 的 `developer` 命名空间并添加这个验证器。
它检查回复是否说明了自己的验证局限，失败时给出可操作的反馈：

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

在现有配置中启用验证并开新会话：

```toml
[skills]
auto_validation = true
```

```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

模型会再得到一个回合来修复问题。重试次数受 `[skills]` 配置中的 `max_retries` 限制。

## 能力自动加载

当技能声明来自已安装 tap 的能力名时，例如：

```yaml
capabilities: git memory
```

激活时会：

1. 从 tap 解析具名能力和所选提供方文件。
2. 跳过缺少必需环境变量的能力，但仍激活技能正文。
3. 对带来命令而非服务器的能力运行其安装脚本，像 `capability enable` 那样。如果脚本失败，技能仍会激活但不带该能力，返回结果中会说明这一点。
4. 启用支撑服务器，只含各能力允许的工具，并记录由该技能加载的服务器以便之后释放。两个能力共享的服务器保留已暴露的工具并加上下一个允许的工具。
5. 对角色本已运行的服务器，在技能活动期间让能力授予的工具可用，即使角色自己的工具列表隐藏了它们。
   清单授予确切 `server:tool` 对的角色不会被追加任何东西。

遗忘技能会减少这些服务器引用，并移除它在角色服务器上授予的工具（其他活动能力或技能仍授予的除外）。
共享服务器在最后一个被跟踪的引用释放时禁用/移除。这与能力工具的 direct 模式 LRU 分开，也不运行其域门槛。
插件技能还可以加载所属插件 `mcp.json` 中定义的服务器。

对带这些提供方文件的已安装 `memory`/`codesearch` 能力，在配置中覆盖提供方：

```toml
[capabilities]
memory = "octobrain"
codesearch = "octocode"
```

能力元数据、语义路由、tap 限定引用和 `OCTOMIND_CAPABILITIES` 见 [Token 效率](16-token-efficiency.zh-cn.md)。

## /skill 命令

在会话中交互式列出或开关技能：

| 命令 | 效果 |
|---------|--------|
| `/skill` | 先列活动技能，再按字母顺序；每页 15 个 |
| `/skill 2` | 显示第二页（如有） |
| `/skill *review*` | 按不区分大小写的 `*` 模式过滤名称/描述 |
| `/skill *review* 2` | 显示过滤列表的第二页 |
| `/skill project-review` | 开关该确切技能名 |
| `/skill developer/spec-authoring` | 从 `developer` 之外开关该 tap 技能的指令 |

```text
/skill
/skill *review*
/skill *review* 2
/skill project-review
```

在 `/skill ` 后按 Tab 会补全裸名称和限定 tap 引用。

### `skill` MCP 工具

面向 AI 的 `skill` 工具有三个动作：`list`、`use` 和 `forget`。`list` 接受可选的
`pattern`（名称/描述子串过滤）、`offset` 和 `limit`（默认 `20`）参数用于分页。向 `skill` 工具传以下参数对象之一：

```json
{"action":"list","pattern":"review","offset":0,"limit":20}
```

```json
{"action":"forget","name":"project-review"}
```

## 编写检查清单

目前没有随附的 lint 工具，编写技能时请手动核对以下几项：

- `SKILL.md` 的 frontmatter 有效，且含 `name` 和 `description`（缺任一个技能会被静默丢弃）。
- frontmatter 的 `name` 与技能目录名一致（`use`/`forget`/自动激活所需）。
- 如果附带 `validate` 脚本，使其可执行（`chmod +x`）——不可执行的脚本在回合结束时启动失败。
- 用于纠正模型的 `validate` 脚本必须非零退出**并且**写 stderr/stdout；无声的 `exit 1` 不产生反馈。

## 常见问题

**为什么我的规则没激活**？请检查技能是否位于支持自动激活的位置，以及名称是否与目录一致。对 tap 技能，请核对 `agents/<namespace>/skills/`
与会话命名空间；对项目或全局技能，请核对 `domains:` 是否包含该命名空间或 `*`。添加技能后重启，并发送至少八个非空白字符的请求。
用 `/skill project-review` 单独测试手动加载。

**为什么验证没运行**？验证默认是关闭的，而且运行器只搜索 tap。在 Unix 上还要检查可执行权限。当前实现中 `validation_timeout = 0`
表示一小时，而不是无限等待。超时和启动错误记入调试日志；它们不产生模型修复反馈。

```text
/loglevel debug
/skill
Review the current changes and include a validation statement.
/loglevel info
```

**为什么激活后缺工具？**`allowed-tools` 不安装也不授权工具。能力加载可能失败，或因缺少必需环境变量而跳过，而技能正文仍会激活。
查看面向 AI 的 `skill` list/use 结果和你已安装的能力配置。

## 源码参考

| 功能 | 源码 |
|---------|--------|
| 元数据、发现和工具动作 | [src/mcp/runtime/skill.rs](../../src/mcp/runtime/skill.rs) |
| 激活、环境变量加载和验证器 | [src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) |
| 斜杠命令 | [src/session/chat/session/commands/skill.rs](../../src/session/chat/session/commands/skill.rs) |
| 默认值和配置 | [config-templates/default.toml](../../config-templates/default.toml)、[src/config/mod.rs](../../src/config/mod.rs) |
| 压缩边界 | [src/session/chat/conversation_compression/mod.rs](../../src/session/chat/conversation_compression/mod.rs) |

## 另请参阅

- [Tap 系统](../integration/04-tap-system.zh-cn.md)
- [MCP 工具](07-mcp-tools.zh-cn.md)
- [跨会话学习](13-learning.zh-cn.md)
- [Token 效率](16-token-efficiency.zh-cn.md)
- [配置参考](../reference/03-config-reference.zh-cn.md)
