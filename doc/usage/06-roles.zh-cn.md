# AI 智能体的角色和工具权限

你可以通过配置角色来选择 AI 智能体的系统提示词、模型设置和工具授权，并检查实际生效的工具权限。本指南面向需要创建本地角色，或检查 tap 智能体生效权限的用户。

## 角色如何工作

每个会话都带一个角色运行。角色决定：

- **系统提示词** — 给 AI 的指令
- **MCP 服务器访问** — 哪些工具服务器可用
- **工具权限** — 哪些具体工具可用
- **模型配置档** — 从 `[model]` 继承的可选 `[roles.model]` 覆盖

> **角色与 tap 智能体。** **角色**是你配置中的普通 `[[roles]]` 条目，按名称引用（如 `helper`）。**tap 智能体**是发布在 tap（智能体注册表）中的现成清单，同样按名称引用（如 `developer`）。如果某个名称在你的配置中没有匹配的角色，就会通过注册表解析：拉取清单并合并到你的配置之上。与 tap 智能体同名的配置角色优先于该 tap 智能体。tap 智能体标签的形式是 `<namespace>`（命名空间的基础智能体，如 `developer`）或 `<namespace>:<variant>`（私有 tap 中的变体，如 `acme:reviewer`；专长应做成技能，见 [技能还是变体](../integration/04-tap-system.zh-cn.md#skill-or-variant)）。详见 [Tap 系统](../integration/04-tap-system.zh-cn.md)。

## 随附配置角色与 tap 智能体

了解开箱即用的内容很有帮助。默认配置自带三个普通角色，默认 tap（`muvon/tap`，解析到 GitHub 仓库 `github.com/muvon/octomind-tap`）则提供按名称引用的 tap 智能体：

| 种类 | 标识 | 是什么 |
|------|------------|------------|
| 配置角色 | `task_refiner` | 查询细化，无显式服务器引用 |
| 配置角色 | `task_researcher` | 研究助手，`filesystem` 可解析时显式授予 `view` |
| 配置角色 | `reduce` | 总结/缩减，无显式服务器引用 |
| tap 智能体 | `assistant` | 配置的 `default`；提示词和工具来自其解析出的清单 |
| tap 智能体 | `developer` | 示例开发智能体；提示词和工具来自其解析出的清单 |

```bash
octomind run                       # The config default, the tap agent assistant
octomind run developer             # Tap agent developer
octomind run task_refiner          # Plain config role
```

tap 智能体不支持通配选择，必须传入确切的智能体名称。启动后，可以查看实际暴露了哪些工具：

```text
/role
/mcp list
```

## 定义自定义角色

在自动生成的 `config.toml` 旁边新建 `roles.toml`，添加下面这个完整的角色条目。要使用带 `name` 字段的 `[[roles]]`，而不是以角色名命名的表。请选一个唯一的普通名称；名称冲突时的处理见 [角色优先级](#role-priority)。

```toml
[[roles]]
name = "helper"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Working in {{CWD}} (Role: {{ROLE}})"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

```bash
octomind config --validate
octomind run helper
```

### 角色字段

`name`、`system` 和 `welcome` 用于定义角色。`[roles.model]` 是可选的；其中省略的任何字段都从 `[model]` 继承。

| 字段 | 类型 | 必填 | 说明 |
|-------|------|----------|-------------|
| `name` | string | 是 | 角色标识 |
| `system` | string | 是 | 系统提示词（支持[模板变量](../reference/04-environment-variables.zh-cn.md#template-variables)） |
| `welcome` | string | 是 | 会话开始时的欢迎消息 |
| `model` | table | 否 | 部分模型配置档；省略字段从 `[model]` 继承 |
| `mcp` | table | 否 | 如果提供该表，须同时包含 `server_refs` 和 `allowed_tools`；如果没有该表，两者一开始都为空 |

`[roles.model]` 接受主 `[model]` 表的所有字段。

**模型解析优先级。** 当多个来源都设置了模型时，按以下顺序确定生效模型（优先级从高到低）：

```text
runtime override  >  role model profile  >  tap name mapping  >  [model]
```

角色的 `[roles.model]` 可以覆盖完整配置档中的任意一部分字段。缺失的字段沿继承链取值；如果省略整个块，则原样使用继承来的配置档。模型选择的完整说明见 [提供商](04-providers.zh-cn.md)。

如需在会话之外执行多步任务，见 [工作流](09-workflows.zh-cn.md)。

## 工具权限

### 服务器引用

`server_refs` 列出显式授权的服务器。例如，把 `helper` 角色的 MCP 表替换为：

```toml
[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

把 `server_refs` 留空会移除所有显式授权，但精确匹配 `auto_bind` 的服务器仍会加入角色。交互式 CLI 会话还会从 `orchestration` 获得 `schedule` 和 `monitor`，即使角色没有任何服务器引用。这项交互模式下的附加本身并不授予 `tap`。

如果某个 `server_refs` 条目指向全局注册表中不存在的服务器，它会被**静默丢弃**（只产生一条调试日志：`referenced by role but not found in global registry`）。见下面关于 `filesystem` 的说明。

### 允许的工具

`allowed_tools` 控制显式引用的服务器中哪些工具可用。下面这个替换用的表只使用默认模板中已声明的服务器：

```toml
[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = [
  "core:*",              # recall, when attention or governance is enabled
  "orchestration:*",     # tap, schedule, monitor
  "runtime:mcp",         # only mcp from runtime (schedule belongs to orchestration)
]
```

四个内置服务器及其工具组见 [配置](03-configuration.zh-cn.md#mcp-servers)。

默认服务器注册表没有声明 `filesystem`。使用下面的示例之前，你需要通过外部 MCP 配置或 tap 能力来提供它。工具名称由该外部服务器的 schema 决定，因此在选择过滤器之前请先查看：

```text
/mcp list
/mcp full
```

**模式语法：**

- `"server:*"` — 某服务器的全部工具
- `"server:prefix_*"` — 服务器内前缀匹配（如 `filesystem:sh*` 匹配 `shell`）
- `"server:tool_name"` — 一个具体工具
- `"tool_name"`（无冒号）— 向后兼容形式：在**所有**引用服务器中匹配该工具名
- 空数组 `[]` — 无角色级过滤；每个注册服务器的 `tools` 过滤仍生效

如果角色的允许列表非空，而某个显式引用的服务器没有任何匹配的模式，该服务器就会被丢弃。角色过滤器会替换该服务器的 `tools` 过滤器，因此 `server:*` 会暴露它的全部工具，即使注册条目中的过滤范围更窄。

### 生效权限

角色合并时不会回退到全局允许列表。如果写了 `[roles.mcp]`，两个字段都要指定：

```toml
[roles.mcp]
server_refs = []
allowed_tools = []
```

工具授权不是操作系统沙箱。交互式 `monitor` 能执行命令；运行时工具和自动能力激活可添加工具。会话有 MCP 服务器时，`.agents/tools/` 下的项目可执行文件也会独立于角色允许列表被添加。激活或角色变更后查看 `/mcp list`。

要禁用自动能力激活，请在所有表头之前修改下面这个根键：

```toml
auto_capabilities = false
```

这不会移除交互会话的工具或项目本地工具。运行时提供的工具见 [MCP 工具](07-mcp-tools.zh-cn.md)。

## 自动绑定服务器

MCP 服务器可自动挂到特定角色上。例如在配置目录中把下面保存为 `mcp-core.toml`，替换现有的 `core` 服务器定义并绑定到确切的智能体名：

```toml
[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`auto_bind` 按**精确**字符串匹配角色名。

绑定的服务器即使没有显式列出，也会自动加入角色的 `server_refs`。此外还有容易忽略的另一半行为：

- 对于新添加的服务器引用，如果角色使用的是**受限**的 `allowed_tools`（非空列表），auto-bind 还会把 `"<server>:*"` 追加到 `allowed_tools`，使下游消费方与新增的服务器保持一致。
- 如果 `allowed_tools` 为**空**（即不受限），就不需要任何补充，因为绑定服务器提供的一切本来就已被允许。

如果某个显式引用被角色过滤器排除了，auto-bind 可以把该服务器重新加回来。服务器自身的 `tools` 过滤器仍适用于自动绑定的定义。查看结果：

```bash
octomind run developer
```

```text
/mcp list
```

## 示例角色

把这些条目添加到 `roles.toml`。它们假定你已经注册了一个提供 `view` 和 `text_edit` 的 `filesystem` 服务器；请按[外部服务器设置](03-configuration.zh-cn.md#mcp-servers)的说明，用这个服务器名称和你安装的可执行文件进行配置。这些示例演示的是服务器授权，并不构成完整的沙箱。

### 完全开发者访问

```toml
[[roles]]
name = "developer"
system = """
You are an expert software developer.
Working directory: {{CWD}}
Git status: {{GIT_STATUS}}
"""
welcome = "Developer role ready in {{CWD}}"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

### 授予 view 的分析者

```toml
[[roles]]
name = "analyst"
system = "You analyze code and provide insights. Do not modify files."
welcome = "Analyst role ready."

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view"]
```

### 文档撰写者

```toml
[[roles]]
name = "docs"
system = "You write clear documentation."
welcome = "Docs role ready."

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view", "filesystem:text_edit"]
```


## 使用自定义角色

添加这些示例并配置好 filesystem 服务器后，可以按本地名称分别启动它们：

```bash
octomind run developer
octomind run analyst
octomind run docs
```

`docs` 示例需要 OpenAI 凭据。随附的配置中没有名为 `developer` 的普通角色；上面的示例创建了它，而本地角色优先于同名的 tap 智能体。如果没有这个角色，`octomind run developer` 启动的是 tap 智能体 `developer`。

### 会话中途切换角色

下面这些不带命名空间的名称，明确指向上面示例中的本地 `[[roles]]` 条目：

```text
/role
/role analyst
```

`/role` 切换成功后，会重建系统提示词、重新初始化 MCP、应用新角色解析出的模型配置档，并把角色保存到会话中。全局配置保持不变。应用配置档可能会覆盖你之前用 `/model` 或 `/effort` 做的选择；如有需要，请在切换后重新执行这些命令。

### 角色优先级

两种不同情况，不要混淆：

1. **清单与配置名称冲突。** tap 清单中的 `[[roles]]` 条目与基础配置已定义角色同名时，**以基础（配置）角色为准**，清单中同名角色被跳过（清单合并按名去重，以基础配置为准）。
2. **与 tap 智能体同名的本地角色优先。** 此时 `octomind run developer` 启动的是你本地的 `developer` 角色，而不是 tap 智能体。如果两者都需要，请给本地角色起一个没有任何 tap 智能体使用的名称。

> **未知的普通角色名会被拒绝。** 用户提供的不带命名空间的名称，会在会话初始化或 `/role` 切换之前接受校验，除非该名称是 `developer` 这样的 tap 智能体（同名的本地角色优先）。带 `:` 的标签如果没有任何 tap 提供，会报错失败；错误信息会列出其命名空间下已有的变体，或说明没有任何已安装的 tap 提供它。本地角色名称必须拼写完全一致。

## 故障排查

**为什么缺少某个工具？** 请检查提供它的服务器是否已注册、是否被引用或自动绑定，以及该工具是否匹配允许列表。然后查看连接状态和 schema：

```text
/mcp health
/mcp full
```

**为什么 `server_refs` 为空却仍有工具？** 请检查 auto-bind、交互模式下附加的 `schedule`/`monitor`、自动能力以及项目本地工具。显式授权为空，并不代表整个运行时里没有工具。

**为什么编辑角色后旧设置不见了？** 多文件配置合并时，同名角色只保留最后一个完整条目。因此你需要在该条目中重复写出必填字段；tap 合并则不同，它保留基础条目。修改后请校验：

```bash
octomind config --validate
```

## 另请参阅

- [配置](03-configuration.zh-cn.md)
- [AI 提供商](04-providers.zh-cn.md)
- [会话](05-sessions.zh-cn.md)
- [MCP 工具](07-mcp-tools.zh-cn.md)
- [Tap 系统](../integration/04-tap-system.zh-cn.md)
