# 迁移指南：升级 Octomind 及其配置

当你升级现有的 Octomind 安装，或把手写配置移植到当前配置 schema（版本 32）时，请使用本指南。
它涵盖模型和工具配置的变化，以及升级后无法加载时的恢复。

## 备份与升级

配置加载可能在任何命令处理器运行之前就升级所选文件，包括 `config --show` 和 `config --validate`。
先备份整个配置目录，把同级文件一起包含进去。在标准配置位置的 Linux/macOS 上：

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
cp -R "$migration_config_dir" "${migration_config_dir}.before-upgrade"
octomind config --upgrade
octomind config --validate
```

如果 `.before-upgrade` 已存在，换一个未使用的备份目标。已注册的迁移链把旧文件升级到 schema `35`；
缺少版本号按 `0` 处理。它在原子替换所选文件之前创建备份并打印备份路径。它只转换其迁移步骤负责的字段：
版本号已升级并不证明历史配置具备当前要求的每个字段。

不要编辑 `version` 来强制或跳过迁移。已经是最新的文件不会由 `--upgrade` 修复。

### 配置文件位置

| 设置 | 选择什么 |
|---|---|
| Linux/macOS 默认 | `~/.local/share/octomind/config/config.toml` |
| Windows 默认 | Local AppData 的 `octomind\config\config.toml` |
| `OCTOMIND_DATA_DIR` | 配置、会话、凭据、日志和其他持久状态的数据根目录 |
| `OCTOMIND_CONFIG_PATH` | 要加载/自动升级的配置文件；其父目录提供同级 TOML 文件 |

不会搜索旧的配置位置。要迁移放在别处的文件，设置它的完整路径。例如旧文件是 `~/.config/octomind/config.toml`：

```bash
cp -R "$HOME/.config/octomind" "$HOME/.config/octomind.before-upgrade"
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

该次启动会先自动升级所选文件，再校验合并后的配置。显式的 `config --upgrade` 处理器针对
`<data-root>/config/config.toml`，即使 `OCTOMIND_CONFIG_PATH` 选了别的文件；自定义路径请用上面的校验命令。
用户级 `.env` 仍在 `<data-root>/config/` 下。

### 拆分单一配置文件

加载器先合并 `config.toml`，再按字母顺序合并其他 `*.toml` 文件，最后按字母顺序合并 `mcp-*.toml`。
表会递归合并；在 `[[roles]]`、`[[mcp.servers]]` 等数组中，同名条目会整体被靠后的条目替换。`server_refs` 之类的标量数组也会整个被替换。

把备份放在该目录之外，或使用非 `.toml` 后缀。把完整的服务器条目移到同级文件 `mcp-servers.toml`，例如：

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []
```

这会替换之前的 `runtime` 条目。版本升级链只在所选配置文件上运行，而不是每个同级文件；
覆盖文件中的旧键、重复角色和服务器类型也要检查。

## 模型配置档与提供商格式

版本 `12` 把旧的根级模型字符串和扁平的生成设置移到 `[model]`。下面完整示例保留显式的提供商/模型选择：

```toml
[model]
name = "openrouter:anthropic/claude-sonnet-4-6"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

所有模型名都要求 `provider:model` 格式。Octomind 为自身的两种用途发起请求：主对话和压缩；角色可以覆盖主配置档：

| 配置档 | 用途与继承 |
|---|---|
| `[model]` | 必需且完整的主基准配置 |
| `[roles.model]` | 该角色主请求的部分覆盖；省略字段继承主配置 |
| `[compression.model]` | 压缩决策和摘要；省略字段继承主配置 |

版本 `12` 迁移把 `[compression.decision]` 改名为 `[compression.model]`，其 `model` 键改为 `name`。
它嵌套在 `[supervisor.model]` 中的监督器模型设置，已随版本 32 中监督器的移除一起消失；
见[版本 32 参考](#version-32-supervisor-moved-to-a-plugin)。迁移后的压缩块从模板补齐缺失参数；
如果你原本希望它们跟随主配置档变化，请检查这些显式值。

要共用主设置、只覆盖压缩模型名，把现有块替换为：

```toml
[compression.model]
name = "octohub:auto"
```

tap 映射和工作流步骤的 `model` 字段仍是字符串，不是配置档表。配置中的 tap 覆盖形如：

```toml
[taps]
"developer" = "octohub:auto"
```

出厂的主模型和压缩配置档使用 `octohub:auto`。迁移不要求你把有意的模型选择换成这个默认值。要对默认模型进行认证，请运行：

```bash
octomind login
```

各提供商凭据见[提供商](../usage/04-providers.zh-cn.md)。

### API 密钥只能来自环境

提供商凭据从环境读取。把凭据移到环境之后，删掉带 `api_key` 的旧提供商块。`octomind login` 把
`OCTOHUB_API_KEY` 存到用户级 `.env`；`config --api-key` 只会提示配置文件中的密钥不受支持。
其他提供商请换成提供商发给你的密钥：

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

项目 `.env` 的值覆盖用户级 `.env`，后者覆盖进程环境。如果生效的始终是旧密钥，请参见
[常见问题](01-common-issues.zh-cn.md#key-not-found)。

## 角色配置

把旧的具名角色表替换为完整的 `[[roles]]` 条目。使用内置服务器的本地角色：

```toml
[[roles]]
name = "developer"
system = "You are the project developer. Work in {{CWD}}."
welcome = ""

[roles.model]
name = "openrouter:anthropic/claude-sonnet-4-6"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*"]
```

| 旧设置 | 现在的做法 |
|---|---|
| `[developer]` 之类的具名表 | 使用带 `name`、`system`、`welcome` 的 `[[roles]]` |
| 角色 `enabled` | 删除；已定义的角色即可选用 |
| 角色 `enable_layers` 或 `workflow` | 删除；多步编排使用外部工作流 CLI |
| 扁平的角色模型设置 | 把支持的覆盖放进 `[roles.model]` |
| MCP `enabled` | 用 `[roles.mcp].server_refs` 选服务器，用 `allowed_tools` 授予工具 |

启动上面的本地角色：

```bash
octomind run developer
```

模板中根级 `default` 是 `assistant`，在 `run`、`acp` 或 `server` 没有收到标签时生效。
要让新定义的本地角色成为默认值，在任何表头之前设置：

```toml
default = "developer"
```

## MCP 配置

用显式服务器条目代替旧的 `[mcp].enabled` 或 `providers` 列表：

```toml
[mcp]
allowed_tools = []

[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
```

每个服务器有自己的类型、超时和工具列表。通过 `server_refs` 或精确的 `auto_bind` 匹配选择静态服务器。
角色的 `allowed_tools` 为空表示不做白名单过滤；非空列表需要匹配的授权。

### 运行时命名空间调整

当前的内置工具分布在三个服务器上：

| 服务器 | 当前工具 |
|---|---|
| `core` | `recall`，在启用压缩 attention 或其 governance 时公布 |
| `runtime` | `mcp`、`skill`、`capability` |
| `orchestration` | `tap`、`schedule`、`monitor` |

没有 `plan` MCP 工具。计划由插件设置，`/plan` 显示它。给手写配置补齐缺失的服务器块；模板中已有这些：

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []

[[mcp.servers]]
name = "orchestration"
type = "builtin"
timeout_seconds = 30
tools = []
```

上面的本地角色示例授予了这些服务器。删掉不需要的服务器引用和授权。要做委派，需显式授予 `orchestration:tap`。
配置 v36 移除了自带的 ACP 包装脚本；自定义的 `[[agents]]` 条目需要手动迁移为 tap 角色。在新会话中查看工具：

```text
/mcp list
/plan
```

### 文件系统是外部服务器；进程服务器用 `stdio`

`filesystem` 不是内置的。默认配置没有它的服务器条目；tap/能力配置可以提供外部服务器。仅靠角色的
`server_refs` 不会创建该服务器。

如果你的配置把 `filesystem` 声明为 `type = "builtin"`，当所选 tap 提供该服务器时删掉这个块。
如果你自己管理服务器配置并安装了 `octofs`，替换为：

```toml
[[mcp.servers]]
name = "filesystem"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

在 `auto_bind` 中使用确切的角色名；对上面的本地角色，改为 `["developer"]`。
当角色白名单非空时，自动绑定的服务器还会得到通配授权。

TOML 服务器类型是 `"stdio"`，绝不是 `"stdin"`。升级链不会改写服务器类型，也不替换内置文件系统声明。
关于如何为角色静态配置服务器，见[常见问题](01-common-issues.zh-cn.md#tool-not-found)。

## 命令配置

用户调用的命令放在 `[[commands]]` 中。下面是出厂的 `reduce` 条目；替换过时的条目，而不是追加同名条目：

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

`[[layers]]` 已不存在。删除旧条目：`octomind config --validate` 会把它们报告为未知键并以 1 退出。
`command` 选择一个 ACP 进程和角色；模型、系统提示词和 MCP 设置属于该角色。模板包含上面用到的 `reduce` 角色。

| 字段 | 要求 |
|---|---|
| `name`、`description`、`command` | 必填字符串 |
| `input_mode`、`output_mode`、`output_role` | 必填；这里全部历史被 assistant 输出替换 |
| `workdir` | 可选；默认 `"."` |

删掉旧的 `builtin`、`enabled`、`enable_tools`、`model` 和 `max_tokens` 字段。在会话内运行该命令：

```text
/run reduce
```

### 工作流配置迁移

主配置中的 `[[workflows]]` 和角色的 `workflow` 字段不是当前的工作流 schema。
参照[工作流](../usage/09-workflows.zh-cn.md)把旧工作流定义移植到独立文件。可以在 shell 中用
`octomind workflow <file.toml>` 运行文件，或在会话内用 `/workflow <name> <input>` 运行 tap 工作流。
把独立文件保存为项目中的 `workflow.toml` 后：

```bash
octomind workflow workflow.toml --dry-run
printf '%s\n' 'Review the project and summarize the findings.' | octomind workflow workflow.toml --format jsonl
```

`--dry-run` 校验定义并打印计划，不执行步骤。执行需要非空 stdin；`--format jsonl` 在 stdout 上输出步骤结果和汇总成本。
工作流文件要放在配置目录之外，否则其中每个 `.toml` 都会被当作配置。

## CLI 与会话命令

`octomind run` 接受可选标签，而不是消息参数。移植一次性调用时，用管道传提示词：

```bash
printf '%s\n' 'Explain this project.' | octomind run --format plain
```

| 命令 | 当前行为 |
|---|---|
| `/save` | 不支持；会话自动保存，包括 CLI 正常退出时 |
| `/skill` | 列出技能；数字选页，`*` 过滤，确切名称切换激活状态 |
| `/plan` | 只读显示插件设置的计划；没有插件就没有计划 |
| `/done` | 在明确的任务边界强制压缩 |
| `/help` | 显示会话命令列表 |

用于发现和查看：

```text
/help
/skill
/skill 2
/skill *review*
/plan
```

要切换技能，把 `NAME` 换成 `/skill` 返回的确切名称：

```text
/skill NAME
```

全部命令见[会话命令](../reference/02-session-commands.zh-cn.md)。

## 常见升级问题

### 为什么在 `--upgrade` 运行前校验就失败？

CLI 在分派命令之前加载并校验配置。无效 TOML 或不兼容的同级文件可能让它停在那里。修复错误中指出的文件，
把必填字段与[模板](../../config-templates/default.toml)对照，然后重试：

```bash
octomind config --validate
```

已标为 `35` 的文件不会再迁移。不要为修复缺失字段而调低版本号；应按模板把缺失字段补到正确的表里。
特别注意，压缩的标量键要放在嵌套的 `[compression.attention]` 或 `[compression.model]` 表头之前。

### 为什么某个角色或服务器丢了设置？

后出现的同名数组条目会整体替换之前的条目。检查所有同级 `.toml` 文件，尤其是 `mcp-*.toml`，并保留最终生效的完整角色/服务器条目。
然后查看加载的配置和一个新会话：

```bash
octomind config --show
octomind run
```

```text
/mcp full
```

### 如何恢复之前的配置？

使用升级前做的目录副本。在 Linux/macOS 上，先停掉可能保存配置的会话，把升级后的目录挪开，再把备份复制回原处
（`.after-upgrade` 目标要选未使用的）：

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
mv "$migration_config_dir" "${migration_config_dir}.after-upgrade"
cp -R "${migration_config_dir}.before-upgrade" "$migration_config_dir"
```

自定义位置则用你当时备份的目录。用当前二进制启动恢复后的旧配置会再次升级它。比二进制支持的 schema 更新的配置会被拒绝；
使用兼容的二进制或与之匹配的备份，而不是改版本号。

## 压缩与监督器迁移参考

以下是已注册迁移链实现的转换；对受支持的旧主配置无需手动操作：

| 目标版本 | 转换 |
|---|---|
| `3` | 缺失时添加 `compression.analysis_findings_max_tokens` 和 attention 配置 |
| `4` | 用 `threshold` 替换 `compression.pressure_levels` |
| `5` | 添加缺失的监督器 gate 和 plan 设置 |
| `6` | 删除过时的压缩提示词设置 |
| `7` | 删除过时的监督器裁判、委派门、检测器旋钮以及 gate/plan 预算设置 |
| `8` | 删除 `compression.decision.ignore_cost` |
| `9` | 添加 `supervisor.condense.adaptive`（模板默认 `false`） |
| `10` | 删除学习的 `backend`、`store` 和 `retrieve`；监督器学习使用文件 |
| `11` | 添加 `supervisor.learning.evolution.enabled`（模板默认 `false`） |
| `12` | 把模型配置档嵌套起来，并删除单独的监督器子系统模型设置 |
| `18` | 添加 `supervisor.learning.evolution` 影子控制阈值（`min_samples`、`noise_margin`、`cost_allowance`、`cost_per_gain`、`max_trial_uses`） |
| `14`–`17`、`19` | 已废弃的评估表插入步骤；现有旧值由版本 22 转换 |
| `20` | 添加计时校准节 |
| `21` | 添加可选的 hindsight 节 |
| `22` | 把评估路由移到 `[decision]`；把六个旧监督器开关做“或”运算得到 `decision.supervisor` |
| `27` | 添加可选的 advise 节 |
| `32` | 删除 `[supervisor]` 和 `[decision]`，把 `max_identical_rounds` 移到根级，添加 Besydr 插件条目；见下文 |
| `35` | 在 `default`、`[taps]` 键、插件 `roles` 和 MCP `auto_bind` 中，把已停用的社区 tap 标签改写为当前智能体（例如 `content:editor` 改为 `writer`），涉及 `config.toml` 及其旁边的其他 `.toml` 文件；其他标签（包括 `acme:reviewer` 之类私有 tap 的变体）保持原样。每改写一个标签打印一行。它还删除与旧模板出厂内容一致的本地 `assistant` 角色（改过的会保留，并提示它遮蔽了 tap 智能体），并从模板添加 `registry.tap` 和 `registry.ref` |

版本 `22` 保留旧的模型、召回、技能、能力和压缩值及注释。旧的 authorizer、condense、distill、plan、gate 和 evolution
开关合并为一个 `supervisor` 标志：任一为 true 即启用符合条件的监督器决策和演化评分。缺失的必需标志来自模板；
格式错误的值以及新旧表冲突会在任何写入之前中止升级。单文件、目录覆盖或智能体清单边界上未迁移的旧表会被拒绝。
`decision.model` 为空或缺失会关闭路由；五个布尔值仍全部必填，未知的 decision 键会被拒绝。

版本 `4` 保留现有阈值；否则取旧压力级别阈值中最低者，没有旧阈值时取模板值。

出厂的压缩触发值是 `120000` token。要恢复当前压缩设置，在现有表中更新此键；这是片段，不是完整配置：

```toml
[compression]
threshold = 120000
```

### 版本 32：监督器移入插件

版本 32 之前，octomind 内置监督器：完成度检查、工具授权、从会话中学到的经验、长工具输出的精简、计划管理器，
以及生成的技能和规则。这些代码已从 octomind 中移除。独立程序 [Besydr](https://besydr.com/docs) 以插件方式完成这些工作。
升级到版本 32 会对 `config.toml` 做以下处理：

| 变更 | 细节 |
|---|---|
| 删除 `[supervisor]`、所有 `[supervisor.*]` 表和 `[decision]` | Octomind 不再读取它们。 |
| 删除的表会被保存 | 连同注释原样保存到配置目录中 `config.toml` 旁的 `besydr-carry/supervisor.toml`。Besydr 在首次运行时读取该文件一次，把设置接收到自己的配置文件中。仅当旧配置含这两个表之一时才写出该文件。升级时会打印带路径的消息。 |
| `max_identical_rounds` 移到根级 | 保留 `supervisor.max_identical_rounds` 的值；octomind 仍自行停止重复的工具轮次。 |
| 添加名为 `besydr` 的 `plugins` 条目 | 除非已列出同名插件。如果原来 `supervisor.enabled = false`，该条目得到 `enabled = false`。 |

Besydr 在首次使用时自行安装：找不到 `besydr` 程序时，octomind 从条目指定的已签名发布版下载，且从不自行更新。
octomind 之前学到的经验由 Besydr 在首次运行时导入。`/learning` 命令现在来自插件，隐藏的 `octomind distill` 命令已删除。
`octomind evaluate` 命令已移除。Octomind 没有自己的评估模型；判断由 Besydr 给出。

要让 octomind 继续作为纯智能体循环运行，把 `besydr` 条目设为 `enabled = false` 或删除它；见
[插件](../usage/14-supervisor.zh-cn.md)和[配置参考](../reference/03-config-reference.zh-cn.md#plugins)。

## 另请参阅

- [常见问题](01-common-issues.zh-cn.md) — 凭据、MCP、会话和传输故障排查
- [配置](../usage/03-configuration.zh-cn.md) — 配置布局与合并
- [配置参考](../reference/03-config-reference.zh-cn.md) — 当前字段和默认值
- [MCP 工具](../usage/07-mcp-tools.zh-cn.md) — 配置服务器和工具访问
- [工作流](../usage/09-workflows.zh-cn.md) — 独立工作流定义
