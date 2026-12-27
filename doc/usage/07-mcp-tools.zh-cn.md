# MCP 工具参考：为你的 CLI 智能体添加 MCP 服务器

用本参考为 MCP 客户端 Octomind 添加 MCP 服务器，并查看你的 CLI 智能体会话可用的工具。
它涵盖内置控制、tap 能力、外部 MCP 服务器和项目本地工具。

## 开始使用

启动会话，然后查看它实际有哪些工具：

```bash
octomind run
```

```text
/mcp list
/mcp full
```

`/mcp full` 显示已启用服务器公布的 schema。下面的 JSON 示例是给指定 MCP 工具的参数，不是斜杠命令；
展示多个对象时，每个对象发起一次工具调用。

## 架构

Octomind 随附三个内置 MCP 服务器（`core`、`orchestration`、`runtime`），外加用于项目脚本的自动发现的 `local` 服务器：

| 服务器 | 类型 | 说明 |
|--------|------|-------------|
| `core` | builtin | 会话记忆检索（启用 attention 或 governance 时的 `recall`，由 `tap` 启动的智能体中的 `context`）和 `code`（调用外部工具的脚本；见[下文](#从脚本调用外部工具code-工具)） |
| `orchestration` | builtin | 委派（`tap`）、定时消息/工具调用（`schedule`）和事件流（`monitor`） |
| `runtime` | builtin | 更改运行中的会话：添加 MCP 服务器（`mcp`）、加载技能（`skill`）、启用能力（`capability`） |
| `local` | builtin | 从 `<workdir>/.agents/tools/` 自动发现的项目本地 shebang 脚本工具。见[本地工具](17-local-tools.zh-cn.md)。 |

文件系统工具来自 `octofs` 之类的外部服务器，Octomind 并不实现它们。要启用它们，请使用已安装的能力（来自 tap 的、打包好的一组 MCP 服务器），或自己配置服务器。

计划由插件（安装并启用时为 Besydr）完成，而不是 MCP 工具。Octomind 保存插件写入的计划状态，用 `/plan` 显示。见
[Besydr 插件](14-supervisor.zh-cn.md)。

可以通过 `[[mcp.servers]]` 配置添加 `http` 或 `stdio` 类型的额外服务器。

## 配置外部 MCP 服务器

### 添加 HTTP 服务器

把端点换成你的服务器 URL，启动 Octomind 前把 `CUSTOM_API_TOKEN` 设为其签发的令牌。添加 `auto_bind` 或在角色中引用该服务器使其可见。

```toml
[[mcp.servers]]
name = "custom_api"
type = "http"
url = "https://api.example.com/mcp"
headers = { Authorization = "Bearer {{ENV:CUSTOM_API_TOKEN}}" }  # optional
timeout_seconds = 30
tools = []
```

`headers` 随每个请求发送。值可使用 `{{ENV:KEY}}` 占位符；占位符引用未设置或为空的环境变量的服务器无法连接，并记录启动错误。
配置了 `Authorization` 头时原样使用，该服务器的 OAuth 发现被禁用；没有时，Octomind 执行 MCP Authorization Discovery（RFC 9728），
并在服务器要求时尝试 OAuth 认证。

启动前把服务器签发的令牌设到环境中：

```bash
export CUSTOM_API_TOKEN='token-issued-by-your-server'
octomind run
```

### 添加 Stdio 服务器

本示例要求已安装你的 Python MCP 模块 `my_mcp_server`。`env` 向子进程传值，`cwd` 设置工作目录。
把这些与部署相关的值换成你的服务器设置。

```toml
[[mcp.servers]]
name = "custom_tools"
type = "stdio"
command = "python"
args = ["-m", "my_mcp_server"]
env = { API_TOKEN = "{{ENV:CUSTOM_API_TOKEN}}" }
cwd = "."
timeout_seconds = 30
tools = []
```

对工具调用，`timeout_seconds` 是空闲截止时间而不是总运行时限：每个 MCP 进度通知都会重置它。调用仍有 20 倍该值的绝对上限。
在你回答服务器针对该调用提出的问题期间（见[服务器提问](#服务器提问elicitation)），两个截止时间都暂停：问题关闭时空闲截止时间重新开始，绝对上限按问题开启时长顺延。
超时后，完成情况和副作用可能未知，重试前先检查状态；对本来就耗时长的工作，优先用范围更窄的操作、后台/monitor 工作流或 MCP 任务。

### 服务器提问（Elicitation）

MCP 服务器可以在工具调用中途向你要输入：确认退款、选择环境、补充缺失细节或打开登录页。这就是 MCP elicitation。
只要有人在场，Octomind 就会回应：

| 会话运行在哪里 | 你如何回答 |
|---|---|
| 交互式 CLI（`octomind run`） | 终端提示：每个字段一行并做类型检查，然后 `Send? [Y/n]`。Ctrl+C 取消。URL 类问题显示完整 URL 及其域名，确认后才打开。 |
| WebSocket 客户端（`octomind server`） | 客户端绑定时带 `elicitation_v1` 能力时，收到 `elicitation` 帧并回答（[WebSocket 服务器](../integration/01-websocket-server.zh-cn.md)）。 |
| ACP 客户端（`octomind acp`） | 当客户端声明了 `clientCapabilities.elicitation` 时，作为 ACP `elicitation/create` 转发（[ACP 协议](../integration/02-acp-protocol.zh-cn.md)）。 |

当没人能回答时，问题**不问任何人直接拒绝**：管道和 `--format` 运行、子智能体和后台任务、未选择加入的客户端，
以及 Octomind 无法归属到单个会话的调用（见下）。你的回答——带值接受、拒绝或取消——原样返回服务器。
未决问题在其工具调用结束、会话关闭，或回答它的 WebSocket 客户端断开且无人接手时以 `cancel` 结束。

使用 MCP 2026-07-28 的服务器把问题作为工具调用结果的一部分返回，因此总能到达正确会话。旧版服务器在调用进行中推送问题：
经 HTTP 时携带所属调用，经 stdio 则不携带，因此当多个会话的工具调用在等待同一个 stdio 服务器时（为多个客户端服务的守护进程），
问题会被拒绝而不是靠猜。Octomind 向旧版服务器提供协议版本 2025-11-25，它是第一个支持 URL 类问题的版本。

### 自动绑定到角色

使用确切角色标签。本示例为任一列出的角色启用服务器：

```toml
[[mcp.servers]]
name = "my_server"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = []
auto_bind = ["developer", "assistant"]
```

### 工具过滤

使用服务器公布的名称；下面的 `search` 和 `get_record` 是服务器特定名称的示例。

```toml
# Only expose specific tools
[[mcp.servers]]
name = "local_api"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = ["search", "get_record"]

# Alternative wildcard filter: tools = ["get_*"]
```

### 覆盖文件（mcp-*.toml）

名为 `mcp-*.toml` 的文件有特殊加载顺序——无论字母顺序如何，都在其他所有 `*.toml` 文件**之后**加载。
这确保它们能可靠覆盖同名服务器。

**用例：持久化动态服务器**

当你用 `mcp(action="persist", name="my_server")` 时，Octomind 写出：

- 文件：`<config_dir>/mcp-my_server.toml`
- 内容：完整服务器配置；启用的服务器得到 `auto_bind = ["<current_role>"]`，禁用的清除它

下次启动时，该文件在其他所有配置文件之后加载，因此：

1. 覆盖任何已有的 `my_server` 服务器（同名条目以后者为准）
2. 若持久化时服务器已启用，自动绑定到持久化它的角色

**持久化覆盖文件示例：**

```toml
[[mcp.servers]]
name = "my_server"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

下次启动时，该服务器将自动对 `developer` tap 智能体可用。

## Core 服务器工具

### 由插件做计划

没有模型可调用的 `plan` MCP 工具。聚焦任务直接执行。计划来自 Besydr 之类的插件，它更改 octomind 为会话保存的计划。
用这个会话命令查看当前清单：

```text
/plan
```

### `recall` — 取回归档的压缩块

只有在启用压缩 attention 或其 governance 层时才公布 `recall`。它接受 `ids`：一个或两个会话句柄数组（如 `block17`，
或旧式 `b:<hex>` ID），由压缩后的 `<folded_state>` 单元引用；在当前会话的归档中查找它们，返回其角色标签和原文（首尾空白已去除）。
未知 ID 和无归档的会话返回错误；更多召回需要另一次调用。把摘要中的实际 ID 复制到这个载荷：

```json
{"ids": ["block17"]}
```

所示 ID 仅说明格式；必须换成你自己会话中引用的块 ID。

## Orchestration 服务器工具

### `context` — 搜索委派背后的对话

在同一工作区由 `tap run` 启动的智能体，可以搜索它上层智能体看到过的内容：你先前的决定、助手讨论和选定证据。
传 `query`，可选 `scope`（`ancestors`、`parent` 或 `root`）和 `limit`（默认 5，最大 12）。
结果含来源标签、祖先深度、引用和确切摘录。把空结果当作定论之前，先检查词法和语义覆盖标志。

搜索只能看到每个祖先在派发该运行那一刻之前的对话。恢复运行时保持这个截止点。用 `tap send` 给运行中的智能体发新指令。
用带压缩块 ID 的 `recall` 从当前会话取回确切归档内容。

如果父级取消并移除某个回合，祖先搜索会排除它，包括已有授权中的。

### `tap` 工具：从 Tap 运行智能体

把工作委派给经 tap 安装的智能体（例如 `developer`）。每个智能体自带系统提示词、模型偏好和 MCP 工具包。
用 `tap` 交接聚焦任务、监控运行状况、停止运行。运行时把提示词匹配到智能体。调用方也可以用 `role` 指名。

声明了 `orchestration` 能力的智能体还可以启动自己的副本：`role` 设为自己的名称，或当它够不到其他智能体时不给 `role`。
每个副本是同一智能体的全新会话，没有调用方对话的记忆。可同时运行多个可写副本处理独立部分，各处理各自的文件。
副本不能再启动副本；它的 `run` 返回错误，让它自己完成那部分。

**参数：**

| 参数 | 类型 / 要求 | 含义 |
|-----------|--------------------|---------|
| `action` | string，必填 | `run`、`create`、`persist`、`unpersist`、`list`、`stop`、`send`、`capability`、`workflow` |
| `prompt` | string | `run` 的任务（运行时匹配到智能体）、`send` 的用户消息，或 `capability` 的能力意图。这些动作必填。 |
| `role` | string | 新 `run` 时不经匹配直接启动的智能体：调用方可达智能体中的名称（`developer`）。可选。用 `session` 恢复时忽略。对 `persist` 和 `unpersist`：`create` 返回的标签。 |
| `readonly` | boolean | 与 `run` 一起，`true` 以只读会话启动子智能体：只提供并可运行 MCP `readOnlyHint` 注解为 true 的工具，所以子智能体没有 shell 且不能委派。可选，默认 `false`。运行保持其启动时的模式：对以可写方式启动的运行同时给 `true` 和 `session` 是错误。 |
| `session` | string | 运行 ID（例如 `tap-developer-red-door`）。`stop` 和 `send` 必填。对 `run`，提供它以恢复现有运行而不是新开。 |
| `workdir` | string | 角色操作的工作目录。可选——默认父会话当前 cwd。 |
| `name` | string | `create` 的角色小写 slug 名；`workflow` 的工作流名。 |
| `description`、`system` | strings | `create` 必填：一行描述和系统提示词。 |
| `model` | string | 可选。对 `create`，设置角色默认模型；省略则继承配置模型。对 `run`，覆盖新建或恢复子会话的模型，不改角色。恢复时省略则保留会话保存的模型。 |
| `effort` | string | 可选，仅 `run`：`none`、`low`、`medium`、`high`、`xhigh` 或 `max`。覆盖新建或恢复子会话的推理强度。省略则用角色配置级别；恢复的运行保持启动时级别。 |
| `tools` | 字符串数组 | `create` 的可选工具名。省略 `tools` 表示没有工具。每个名称必须是创建者现在能调用的工具；orchestration、runtime 和 local 服务器的工具以及 `code`、`search_tools`、`context` 不能授予。 |
| `input` | string | `workflow` 的输入文本（与 `name` 一起时必填）。 |

| 动作 | 说明 |
|--------|-------------|
| `create` | 为当前会话定义私有专家智能体并返回其标签 `<namespace>:<name>`。基础 tap 角色在自己的命名空间创建；本地配置角色在 `personal` 命名空间创建。变体、副本和只读运行不能创建、保存或删除角色。会话内再次创建同名角色会替换定义。 |
| `persist` | 把本会话创建的角色保存到个人 tap，不弹确认（同 `mcp persist`）。以 `role` 传 `create` 返回的标签。再次保存覆盖先前的。之后的会话能找到保存的角色：`run` 能匹配它，`role` 能指名它。当另一个 tap 已提供该标签、标签是别名，或你手动放在个人 tap 中的文件同名时被拒绝。 |
| `unpersist` | 从个人 tap 删除用 `persist` 保存的角色。以 `role` 传其标签。只能删除调用方自己命名空间中的角色；手动放进去的文件不动。 |
| `run` | 把 `prompt` 匹配到智能体并后台启动（或用 `session` 恢复运行，复用原角色、不再匹配）。带 `role` 时不经匹配直接启动该智能体。立即返回 `{id, role, title, workdir, message}`，回复稍后注入。没有匹配的智能体时什么也不启动，返回列出最接近者的错误。见[智能体匹配](#智能体匹配)。恢复仍在执行上一回合的运行会以忙碌错误拒绝；用 `send` 在其运行时排队后续。 |
| `send` | 为本会话拥有的运行中智能体排队用户提示词。立即返回；子智能体在后续回合按序处理提示词，保留对话和当前工作。要求非空 `session` 和 `prompt`。已结束运行必须用 `run` 恢复；工作流不接受提示词。队列已满或运行正在关闭输入时返回错误。 |
| `list` | 显示本会话所有运行：id、角色、工作目录、状态（`running` / `done` / `failed` / `cancelled`）、开始时间。 |
| `stop` | 按 id 取消运行中的角色。运行在下一个检查点停止。 |
| `capability` | 打开与提示词匹配的能力（工具包），就像对你自己的消息自动做的那样。 |
| `workflow` | 以后台运行方式执行已安装的 tap 工作流（`name` + `input`）；最后一步的输出稍后注入。不带 `name` 时列出已安装工作流。用返回的 id 做 `stop` 可取消。 |

```jsonl
{"action": "run", "prompt": "Review src/main.rs and report concrete bugs."}
{"action": "run", "prompt": "Audit this auth module", "role": "developer"}
{"action": "list"}
{"action": "send", "session": "tap-developer-red-door", "prompt": "Also check cancellation before you finish."}
{"action": "stop", "session": "tap-developer-red-door"}
{"action": "run", "session": "tap-developer-red-door", "prompt": "Check the error handling too."}
```

把示例会话 ID 换成 `run` 或 `list` 返回的 ID。

#### 智能体匹配

候选是调用方可达的智能体。带 `orchestration` 能力的基础智能体可达自己命名空间的变体。其 `# Uses:` 头部增加智能体：
逗号分隔的 `<namespace>`、`<namespace>:<variant>` 列表，或用 `*` 表示其他所有智能体（含变体）。该头部只在基础智能体上读取；
变体只可达自己的副本。带该头部的智能体声明 `orchestration` 能力；社区 tap 中 `assistant` 有 `# Uses: *`，
其他智能体列出接手其部分工作的智能体。当前交接关系请读调用方的 `# Uses:` 头部。带该头部的智能体只有把 `role` 设为自己名称时才启动自身副本；
不带 `role` 的运行从不选中调用方。不是 tap 智能体的调用方（如本地配置中的角色）可达每个已安装智能体。
自动匹配使用本地嵌入模型的余弦相似度：

1. 给每个可达智能体的标题和描述打分。胜者需要至少 0.70 分，并比可达的第二名至少领先 0.08。
2. 如果没有任何头部被选中，对目录中每个智能体重新打分：30% 头部得分加 70% 对其自有技能标题和描述的最佳匹配。没有自有技能的智能体保留头部得分。
   只有当智能体可达、得分至少 0.62，且比目录中其他所有智能体（含不可达的）至少领先 0.06 时才启动。插件不能替换结果或推翻弃权。

路由只比较元数据，不加载技能。没有任何匹配时，`run` 什么也不启动，列出最多五个最接近的可达头部供诊断。
当用户或调用方指令指定了确切角色时，直接传入，即使刚匹配失败。名称不必出现在建议中；Tap 会检查可达性。
不要猜角色来强行交接。调用方不可达的 `role` 会被拒绝，错误中列出可传的名称。什么智能体都够不到的调用方会得到
`No agent matches this task. Do it with the tools you have, or report that it is
outside what you can do.`

**生命周期**。tap 运行随父会话存续。父会话退出时，所有进行中的运行被取消。磁盘上的角色清单不受影响。

**非交互**。tap 运行以非交互模式运行，因此本应提示 stdin 的 `{{INPUT:KEY}}` / `{{ENV:KEY}}` 占位符改为返回结构化错误。
委派前先解决交互占位符并提供必需的环境变量：

```bash
octomind run developer
```

其他编排工具是 [`schedule`](#schedule-工具定时消息与工具调用) 和 `monitor`。`monitor` 运行事件流命令，
限量并合并输出注入，用 `/status monitors` 查看。

定时任务（`schedule1-2`）、monitor（`monitor2`）和已批准的技能清单（`manifest3`）在其会话内命名。
已保存会话打开时预留一个定时命名空间：它的第二个定时任务可能是 `schedule1-2`。恢复保留现有定时 ID，并为新条目开新命名空间。
原生后台 MCP 任务（如 `job1-2`）使用进程号和任务号；从启动它的会话中停止。服务器提供的资源链接保留原 URI。

### `schedule` 工具：定时消息与工具调用

智能体的 MCP `schedule` 工具在当前会话中安排一条将来注入的消息，或一次直接 MCP 工具调用——在特定时间或下次空闲时。
面向用户的 [`/schedule`](../reference/02-session-commands.zh-cn.md#schedule-subcommand-args) 斜杠命令仍只支持消息。

**参数：**

| 参数 | 类型 / 要求 | 含义 |
|-----------|--------------------|---------|
| `command` | string，必填 | `"add"`、`"list"`、`"remove"`、`"edit"` |
| `message` | string，`add` 时与载荷二选一 | 条目触发时作为用户消息注入的确切文本；与 `tool_call` 互斥 |
| `tool_call` | object，`add` 时与载荷二选一 | `{"name":"tool_name","arguments":{...}}`；直接运行已启用的 MCP 工具，不经父模型回合 |
| `when` | string，`add` 可选 | 何时触发。`when` 和 `every` 都省略时默认 `"idle"`。 |
| `every` | string，可选 | 重复间隔——条目每次触发后重新安排，直到删除 |

**`when` 格式**（本地时区）：

- `"idle"` — 下次会话空闲时触发（没有运行中的 tap、没有运行中的后台任务）
- `"now"`（在下一个调度节拍立即触发）
- 相对时间：`"in 5m"`、`"in 2h"`、`"in 1h30m"`、`"in 90s"`
- 今天的时刻：`"15:30"`、`"3:30pm"`、`"9am"`（已过的时刻在明天触发）
- 确切时间：`"2030-03-22 15:30"`

**`every` 格式**（一次性时省略）：

- `"idle"` — 每次转入空闲时触发（与 `when="idle"` 或省略配合）
- 语法同去掉 `in` 前缀的相对 `when`——`"10m"`、`"1h"`、`"1h30m"`
- 在 `edit` 中传 `"none"`（或 `"off"`）清除现有间隔

| 命令 | 必需参数 | 说明 |
|---------|----------------|-------------|
| `add` | `message` 或 `tool_call` 恰好一个 | 安排消息或工具调用。`when` 默认 `"idle"`。`description` 和 `every` 可选。 |
| `list` | -- | 显示待定条目及其载荷和倒计时 |
| `remove` | `id` | 按 ID 取消将来的触发，不影响已启动的工作 |
| `edit` | `id` | 更新 `when`、`description` 或 `every`；提供 `message` 或 `tool_call` 会替换整个载荷（从不合并参数）。最多提供一个载荷。修改 `when` 可在定时触发和空闲触发之间切换，ID 不变。 |

- 单次定时提醒改为下次空闲时触发 — `/schedule edit <id> when="idle"`
- 重复定时提醒改为每次进入空闲时触发 — `/schedule edit <id> when="idle" every="idle"`
- 重复空闲提醒改为每 10 分钟触发 — `/schedule edit <id> when="in 10m" every="10m"`

切换重复提醒的触发模式时，需同时将 `every` 设为与新模式匹配的值，或用 `every="none"` 取消重复。若重复间隔与新模式冲突，原条目保持不变。

一次性条目触发一次后移除；重复条目（设了 `every`）每次触发后自动重新安排。空闲条目只在响应循环空闲且没有 tap 运行或分离 shell 任务时触发，
因此消息不会打断进行中的工作。定时任务保存在会话日志中，会话恢复时还原；进程停止期间不触发。

直接工具调用在安排时和触发时都必须在会话中可用。定时不绕过常规权限或护栏：它们在触发时生效。工具调用使用安排时记录的工作目录，
结果和错误进入会话收件箱。定时任务绑定会话，不是系统 cron。重复工具调用在同一定时任务忙碌时跳过节拍，而不是重叠或排队执行；
已启动的 `tap` 运行在结束前算忙碌。删除定时只停止将来的触发；要取消已启动的运行用 `tap(action="stop", session="<run-id>")`。

重复定时器要同时给出 `when` 和 `every`；仅有时间间隔会被拒绝。给重复消息一个停止条件。调用 `schedule`：

```jsonl
{"command": "add", "when": "in 10m", "every": "10m", "message": "Check the deployment status. If complete, remove this schedule using its ID from schedule list."}
{"command": "list"}
```

启用 `tap` 时，把普通 `tap` 参数嵌在 `tool_call.arguments` 下直接安排智能体运行——没有 tap 专属的定时字段：

```json
{"command":"add","when":"in 5m","tool_call":{"name":"tap","arguments":{"action":"run","prompt":"Review auth"}}}
```

当父智能体应先结合对话上下文理解任务再选工具时，改用 `message`。

### `monitor` — 长期事件流

编排类 `monitor` 工具有 `start`、`list` 和 `stop` 动作。`start` 需要内联 `command`，可选
`description`、`working_directory`、`flush_interval_seconds`、`max_batch_bytes`、`timeout_ms` 和
`persistent`。命令经 `sh -c` 运行一次；stdout 以有界合并批次送到会话收件箱，stderr 用于诊断，意外退出注入一次。
monitor 归会话所有，从不自动重启，在显式 `stop` 或会话清理时停止。

| monitor 选项 | 默认值 | 接受范围 / 含义 |
|----------------|---------|--------------------------|
| `flush_interval_seconds` | `30` | 投递间隔 `5`–`3600` 秒 |
| `max_batch_bytes` | `65536` | 每批保留 `1024`–`1048576` 字节 |
| `timeout_ms` | `600000` | `1000`–`86400000` 毫秒生命周期 |
| `persistent` | `false` | 忽略截止时间，直到被停止或会话被清理 |

monitor 默认生命周期 600000 毫秒。`persistent = true` 去掉该截止时间，但会话清理仍会停止它。对现有日志文件，调用
`monitor`（需要 `sh` 和 `tail`）：

```jsonl
{"action": "start", "command": "tail -n 0 -f /tmp/service.log", "flush_interval_seconds": 30, "persistent": true}
{"action": "list"}
```

用返回的 ID 停止它：

```json
{"action": "stop", "id": "monitor-id-from-list"}
```

```text
/status monitors
```

## Runtime 服务器工具

用这些工具在会话中添加服务器，或激活技能和能力。

### `mcp` — 动态 MCP 服务器管理

运行时管理 MCP 服务器，无需编辑配置。

**参数：**

| 参数 | 类型 / 要求 | 含义 |
|-----------|--------------------|---------|
| `action` | string，必填 | `"list"`、`"add"`、`"enable"`、`"disable"`、`"remove"`、`"persist"`、`"unpersist"` |

| 动作 | 说明 |
|--------|-------------|
| `list` | 显示所有服务器及状态和持久化信息 |
| `add` | 注册新服务器（暂不连接） |
| `enable` | 连接并激活已注册服务器的工具。接受可选 `tools` 数组做本次启用过滤（覆盖注册的过滤器；空/省略 = 服务器公布的所有工具）。对已经启用的服务器，新匹配到的工具会添加到它已公开的工具里。 |
| `disable` | 停用服务器工具（配置保留） |
| `remove` | 完全注销 |
| `persist` | 把服务器配置保存到配置目录。服务器已启用时自动绑定到当前角色；已禁用时清除 `auto_bind`（文件保留但不会自动加载）。 |
| `unpersist` | 删除持久化的配置文件 |

**add 参数：**

| 参数 | 类型 / 要求 | 含义 |
|-----------|--------------------|---------|
| `name` | string | 唯一服务器名 |
| `server_type` | string | `"stdio"` 或 `"http"` |
| `command` | string | 可执行文件（stdio） |
| `args` | array | 参数（stdio） |
| `url` | string | 端点（http） |
| `timeout_seconds` | number | 单次操作超时；工具调用进度重置此空闲截止时间，回答服务器提问期间暂停（默认 30） |
| `tools` | array | 工具过滤（空 = 全部，支持 `"github_*"` 之类通配）。`enable` 也接受它做本次启用过滤。 |

对已在该端点监听的本地 HTTP MCP 服务器，依次调用 `mcp`：

```jsonl
{"action": "add", "name": "local_api", "server_type": "http", "url": "http://localhost:3000/mcp"}
{"action": "enable", "name": "local_api"}
{"action": "persist", "name": "local_api"}
{"action": "disable", "name": "local_api"}
{"action": "unpersist", "name": "local_api"}
{"action": "remove", "name": "local_api"}
```

### `skill` — 来自 Tap 的技能管理

管理本地、tap、Agent Plugin 和 MCP 技能。手动目录包含每个已安装智能体命名空间的 tap 技能。其他命名空间的技能用列出的
`namespace/name`。这样只加载指令：不含能力、打包资源或验证器。自动激活和启动预加载仍按所属范围。

**参数：**

| 参数 | 类型 / 要求 | 含义 |
|-----------|--------------------|---------|
| `action` | string，必填 | `"list"`、`"use"`、`"forget"` |
| `name` | string | 裸技能名、跨命名空间 tap 引用（`namespace/name`），或带服务器限定的 MCP 技能引用（`use` 以及遗忘本地或 tap 技能时必填） |
| `resource` | string | MCP 技能 `use` 的辅助文件 URI |
| `manifest` | string | MCP 技能 `use` 返回的清单标识，读辅助文件时必填 |
| `pattern` | string | 子串过滤（用于 `list`） |
| `offset` | integer | 分页偏移（默认 0） |
| `limit` | integer | 最大结果数（默认 20） |

调用 `skill` 列出、激活再遗忘已安装技能。例如从 `developer` 之外：

```jsonl
{"action": "list", "pattern": "spec-authoring"}
{"action": "use", "name": "developer/spec-authoring"}
{"action": "forget", "name": "developer/spec-authoring"}
```

激活注入指令；遗忘移除活动条目，让下次自动压缩清理其旧内容。

对 MCP 上的技能（SEP-2640），`list` 包含本会话启用的已连接服务器提供的技能。把带服务器限定的引用（例如
`docs:skill://release/SKILL.md`）传给 `use`。Octomind 请用户批准该技能，并以工具输出返回其经校验的指令。
要读辅助文件，用同样的 `name`、以文件 URI 作 `resource`、带返回的 `manifest` 标识调用 `use`。
MCP 技能需要静态清单和能回应 elicitation 的会话。现有会话工具权限照常适用。

**技能资源**：技能可含 `scripts/`、`references/` 和 `assets/` 子目录。激活时，对本地和所属命名空间的激活提供带绝对路径的资源目录。

> **注意：**`/skill` 命令和启动时预加载无需模型调用工具即可加载技能。

要在会话启动时强制加载已安装技能，用其确切名称：

```bash
OCTOMIND_SKILLS=code-review octomind run
```

把 `code-review` 换成已安装名称；多个名称用逗号分隔。

### `capability` — 发现与激活领域组合

按需激活 MCP 服务器组合（“能力”）。能力是经 tap 分发、用 TOML 定义的 MCP 服务器和工具过滤器组合
（`<tap>/capabilities/<name>/<provider>.toml`）。

**参数：**

| 参数 | 类型 / 要求 | 含义 |
|-----------|--------------------|---------|
| `action` | string，必填 | `"list"`、`"discover"`、`"enable"`、`"disable"` |
| `name` | string | 能力名（`enable` 和 `disable` 必填） |
| `intent` | string | `discover` 的自由文本意图（例如 `"I need to query a database"`） |

| 动作 | 说明 |
|--------|-------------|
| `list` | 显示每个已安装能力并标记活动项 |
| `discover` | 按意图语义搜索——返回余弦得分高于 0.2 的前 5 个能力 |
| `enable` | 注册并连接能力的 MCP 服务器（受域门槛约束——见下） |
| `disable` | 断开能力的工具（考虑引用计数——见下） |

用 `list` 返回的已安装名称代替 `database-postgres`：

```jsonl
{"action": "list"}
{"action": "discover", "intent": "I need to query a Postgres database"}
{"action": "enable", "name": "database-postgres"}
{"action": "disable", "name": "database-postgres"}
```

**`discover` 需要嵌入模型**。语义发现用本地嵌入模型（muvon/octomind-embed）嵌入你的意图。模型尚未初始化时，
`discover` 返回错误而不是降级——启动后稍等再试。结果过滤为余弦得分 > 0.2，并限前 5 个。

**`enable` 受域门槛约束**。清单绑定到特定域的能力只有当会话当前域匹配时才能启用；启用绑定其他域的能力会以错误拒绝。
没有 `domains` 列表的能力是通用的，任何地方都能启用。

**`disable` 考虑引用计数**。当多个活动能力（或角色静态配置）引用同一个底层 MCP 服务器时，禁用一个能力只剥离*该*能力的工具——服务器为其他使用者继续运行。
只有当它是最后一个引用者且没有静态角色配置拥有时，服务器进程才完全关闭。

**自动激活**。当用户消息与能力手写触发短语强匹配时，每次 API 调用前能力也会自动激活（经本地嵌入做语义匹配，环路中没有 LLM）。
激活使用 0.68 相似度阈值和 0.05 分差阈值（分差小于它视为平手，不做选择），取触发短语得分前 3；仅当 `mcp.code_mode = false` 时活动集合受 LRU 淘汰策略限制（软上限 4）。
完整算法见 [Token 效率](16-token-efficiency.zh-cn.md#确定性的自动激活)。代码模式下，当匹配能力的工具已能在角色已配置的外部服务器上调用时，运行时跳过激活。
在脚本中调用这些工具即可；能力标记为未激活并不表示其工具不可用。

**启动时强制**。用 `OCTOMIND_CAPABILITIES` 在启动时强制启用逗号分隔的能力列表。每个值必须是确切的已安装能力目录/名称；
该路径不做语义发现、别名展开或模糊匹配。强制启用的能力仍受域和环境门槛约束。对名为 `database-postgres` 的已安装能力：

```bash
OCTOMIND_CAPABILITIES=database-postgres octomind run
```

## 从脚本调用外部工具（`code` 工具）

模型可以写一个简短脚本来调用外部 MCP 服务器（`stdio` 或 `http`）的工具，而不是每步一次 JSON 工具调用，
包括运行时用 `mcp` 工具或能力添加的服务器。`code` 工具运行脚本，只返回脚本打印或返回的内容。`code` 工具属于内置服务器 `core`。

**发送给模型的内容**。内置工具（`recall`、`tap`、`mcp` 等）照常发送，外加 `code`。外部工具不作为工具定义发送。
`code` 的描述逐行列出每个工具：调用方式 `server.tool({arg: type, ...})`（嵌套对象和列表项字段展开写出），然后是描述的前几句。
文本还说明为何一个脚本应包含多个调用：每次 `code` 调用都会重发对话。脚本内 `help("server")` 和
`help("server.tool")` 按需打印完整描述。若没有列出任何外部工具（未连接，或全部保留为定义），不发送 `code`。

当列表长度超过单个工具结果上限（`mcp_response_tokens_threshold`，默认 20,000 token）时，不随每个请求发送。
`code` 描述改为列出每个服务器及其工具数，并附带第二个内置工具 `search_tools`。给它说明工具应该做什么（用模型自己的话或按名称），
它打印最匹配的五个工具，可直接在下一个脚本中调用；脚本内 `help("server")` 也列出服务器的工具。
匹配用 reciprocal rank fusion 融合两种排名：对每个工具的服务器、名称、描述和参数名做 BM25（找模型键入的确切词），
以及 octomind 本地嵌入模型的嵌入余弦相似度（找用别的措辞描述的工具，例如用 "remove a file" 找 `delete_path`）。
只列出和搜索角色自己的工具。与 `code` 一样，`search_tools` 随代码模式提供，与角色授予无关，整个列表放得下时不发送。

对列出工具的每次调用都通过脚本运行。模型仍可能把这类调用写成独立工具，用列出名称（`server.tool`）或工具本名；
octomind 在显示或运行前把它转成对应的 `code` 调用 `return await server.tool({...})`。拼写数字、布尔、null、列表或对象的文本，
先按工具 schema 的类型读取，因为模型写调用时没有 schema；仍不符合的部分由类型检查给出回应。指向服务器而非工具的调用变为 `help("server")`，
列出服务器的工具。首次这样调用某工具时，模型还会得到该工具的完整描述，压缩移除它之后会再给一次。

**示例**。并行读两个文件，再用脚本里写的多行文本替换配置文件：

```ts
const [a, b] = await Promise.all([
  files.read({ path: "src/a.rs" }),
  files.read({ path: "src/b.rs" }),
]);
print(`a: ${a.split("\n").length} lines, b: ${b.split("\n").length} lines`);
await files.write({ path: "notes.txt", content: `first line
second line` });
```

`files` 服务器及其工具代表你的服务器暴露的任何内容。`code` 调用只有一个参数 `script`；没有第二个文本参数。

**脚本规则。**
- TypeScript；纯 JavaScript 有效。支持顶层 `await` 和 `return`。
- 脚本需要的一切都写在其中。长文本或多行文本（文件内容、补丁）用模板字面量 `` `...` ``，其中的反引号和 `${` 像任何
  TypeScript 字面量一样转义。
- `await server.tool({...})` 解析为工具的文本输出。声明了 MCP `outputSchema` 的工具改为解析为结构化结果，按该 schema 定类型；
  列表在 `->` 后显示类型。工具失败抛 `Error`，声明了输出 schema 却没返回结构化结果也会。服务器仍在后台运行的此类工具调用抛出指明任务的错误，因为还没有值（见
  [长时间运行的工具调用](#长时间运行的工具调用)）。`help` 列出 schema 中有描述的结果字段。
- 最后一个表达式或 `return` 的值是结果。`print(...)` 向其添加行。文本原样显示，其他值按 JSON 显示，一个例外：
  文本列表中至少一项跨多行时（`Promise.all` 读取的文件）逐项显示，每项前有指明位置的行，如 `── 2 of 5 ──`。
- `Promise.all` 同时运行调用。`sleep(ms)` 等待。
- 没有 import、文件、网络或进程访问。工具是唯一出口。
- 限制：256 MB 脚本内存、打印和返回文本 1 MB、总时长一小时。计算 10 秒而不调用工具、睡眠或结束的脚本会被停止。

**脚本运行前的检查**。脚本由 TypeScript 编译器（版本 6.0.3）在严格模式下做类型检查。编译器嵌在 Octomind 二进制中，
在嵌入的 QuickJS 引擎里运行，因此不需要 Node.js。未知工具、参数错误或缺失、缺少 `await`，或把文本结果当列表用，
都会拒绝整个脚本，且不调用任何工具。每次调用前，参数还会对照工具的 JSON schema 再检查一次。这能抓住类型为 `any` 的值以及整数与数值之分。

脚本的每次调用都经过与直接调用相同的护栏和 `tool.before` 插件检查；脚本只在会话内运行，这些检查就在会话里。
脚本中途失败时，错误说明哪些工具调用已运行。插件看到的是该轮开始时的对话，并以 `script_call_id`（`code` 调用的 id）标记这类调用。
插件为此类调用返回的备注或计划变更在该轮结束时应用。

**会话的其余部分能看到脚本的哪些内容。**`code` 结果保留脚本每次调用的记录：工具、参数、是否失败或被拒、输出。
读取的输出仅在脚本打印了它时保留，因为模型从未看到其余部分。由此：
- 终端在 `code` 调用下为每次调用显示一行（`▸ server.tool(arguments) ✓`）；
- 压缩把脚本读取并打印过、或编辑过的文件，视同模型直接读过或编辑过的文件；
- `tool.after` 插件事件在 `script_calls` 中列出其 `code` 调用下的每次调用。插件只能替换 `code` 调用的输出：
  读取各调用结果的是脚本，不是模型。

WebSocket、JSONL 和 ACP 客户端实时收到每次调用：脚本启动时一个 `tool_use` 帧，结束时带完整输出的 `tool_result` 帧，
如同直接调用。其 `tool_id` 为 `<code call id>:<n>`，`n` 按脚本启动顺序计数，客户端可将其显示在所属 `code` 调用下。

服务器会被告知哪些调用来自脚本：octomind 在此类调用的会话上下文中发送 `script: true`
（客户端能力中的 `experimental.session`）。该调用结果给脚本，模型只看到脚本打印的内容。`octofs` 利用这一点：
脚本查看的文件不算被模型看过，因此模型之后自己查看时是完整的。对脚本来说，其他一切照旧，包括 `octofs` 在 shell 输出
（`grep -n`、`nl -ba`）带编号文件行上附的行 ID：打印这类行的脚本把可据以编辑的 ID 交给模型。

**关闭代码模式（`code_mode`）。**`[mcp] code_mode`（默认 `true`）适用于每个会话：主会话、智能体、层和工作流。
开启时，每个外部工具都经脚本到达，只要会话有外部工具就有 `code`，与角色的服务器和 `allowed_tools` 无关；
`allowed_tools` 仍决定列表显示哪些外部工具。同一服务器两个工具脚本名冲突时，第二个编号（`get_item_2`）。
关闭时，每个工具以普通工具定义发给模型，没有 `code` 工具。

```toml
[mcp]
code_mode = false
```

**已知限制。**
- 进程中第一个脚本要等约一秒加载编译器。一旦有请求提供 `code` 工具，加载就在后台开始。

嵌入的编译器用 `assets/typescript/vendor.sh` 重建（固定版本、校验和验证），它把文件写在自身旁边。

## 长时间运行的工具调用

对 MCP 服务器、项目工具或 `code` 的调用可能超过该轮应等待的时间。`[mcp]` `async_yield_seconds`（默认 `0`，关闭）
规定调用最多可以运行多久；超过后，这一轮会不带该调用的结果先行应答。调用既不重启也不截断：它原地继续，作为会话的一个任务——由 `/status` 列出，
像任何任务一样经 `monitor` 停止——结束时结果到达模型。

任务没有时间限制。运行期间，模型在约 3、9、21 和 45 分钟后（每次停顿加倍）收到带最新输出的简短状态检查，
并决定任务是否仍有意义。到期时间接近的任务共用一次检查。

调用在交接过程中保持其回合内顺序：后续的写操作会等待已交接的写操作完成，而读操作看不到它。

交接本身对每个提供商相同：只有告知模型运行中调用的方式不同。该设置默认关闭；要启用：

```toml
[mcp]
# Hand a call off after 10 s (the shipped default is 0: off)
async_yield_seconds = 10
```

服务器也可能用任务（它自己持续运行的工作）回应调用，而不是已完成结果。这类任务同样作为会话任务运行，即使
`async_yield_seconds` 为 `0`：调用结果指明任务，任务结局在结束时到达模型。

告知模型的内容取决于其提供商。

**原生支持异步工具结果的模型**。只有当提供商在该端点报告模型具备此能力时（Anthropic 自己的 API 经 Models API 报告），
才按 Anthropic 的[让工具调用异步](https://platform.claude.com/docs/en/agents-and-tools/tool-use/make-tool-calls-async)定义的方式应答：

- 调用的首个结果很短，说明调用仍在运行；以 `tool_result_status: "running"` 发送。只有当请求还提供其他工具且其中没有叫
  `wait` 的时才提供 `wait` 工具——API 不允许同一请求中两者并存，因此服务器自己的 `wait` 工具保留该名称。
- 调用运行期间 `wait` 保持，直到结果到达、用户发消息、回合被取消或超过 `timeout_seconds`，以先发生者为准。
  保持时间不超过 `[mcp] async_max_wait_seconds`（默认 `600`）。回复中并非单独出现的 `wait`，或发现没有任何运行项的，立即应答。
- 调用结束时，结局作为同一调用的第二个结果发送，带 `completed` 或 `failed`。内容为工具返回值，像任何工具结果一样设上限。

**其他任何模型**得到指明任务并说明输出将作为下一条消息到达的普通结果。之后输出确实会以任务投递的方式到达：只投递一次，内容为文本。

交接把 `code` 调用当作一个整体；octomind 从不交接脚本内部的调用。返回给此类调用的服务器任务作为会话任务运行，与直接调用相同：
调用解析为指明任务的文本，脚本继续，任务结局在结束时到达模型。`code` 结果指明其调用遗留运行的每个任务，无论脚本是否打印了通知。
声明了输出 schema 的工具此时没有结构化结果，因此其调用抛错。

## 外部文件系统工具

Octomind 在连接时加载外部工具 schema。本仓库不定义 `octofs` 或其他配套服务器的参数约定；调用其工具前查看你安装的服务器：

```text
/mcp full
/status jobs
```

`/status jobs` 也显示经 MCP 资源链接发现的分离 shell 任务。要暴露自己的项目脚本，见[本地工具](17-local-tools.zh-cn.md)。

## 健康监控

MCP 服务器自动监控：

- 外部服务器（HTTP + stdio）每 120 秒做健康检查
- 内置服务器总视为健康
- 只有可重启的本地进程会自动重启：stdio 服务器。HTTP 端点会检查但 Octomind 无法重启（HTTP 配置没有启动命令）。
- 连续三次重启失败把服务器标记为失败；尝试间隔 30 秒冷却
- 监控器不再动处于终态 `Failed` 的服务器；不自动探测或重启
- 用 `/mcp health` 立即对当前角色的外部服务器做检查。它不是只读的：应用与后台监控相同的规则，因此已死的 stdio 服务器会被重启
  （受上述冷却和失败上限约束），没有活动连接的 HTTP 服务器会重新连接，`Failed` 服务器跳过

## 常见问题

**为什么配置的工具缺失**？检查当前角色、确切的 `auto_bind` 标签、`server_refs` 和工具过滤器。已安装的服务器不一定已启用。运行：

```text
/role
/mcp list
/mcp full
/mcp health
```

**为什么发现失败**？等本地嵌入模型初始化后重试 `discover`；`list` 不需要语义匹配。能力激活被拒时检查缺失的环境变量。

**持久化的服务器在哪里**？在数据目录的 `config/` 子目录。macOS/Linux 默认 `~/.local/share/octomind/config/`；
Windows 为 `%LOCALAPPDATA%/octomind/config/`。`OCTOMIND_DATA_DIR` 移动该数据树。`auto_bind` 需要确切角色名。

## 源码参考

- [内置工具与路由](../../src/mcp/tool_map.rs)
- [MCP 配置与默认值](../../src/config/mcp.rs)
- [运行时工具](../../src/mcp/runtime/mod.rs)
- [定时与监控](../../src/mcp/orchestration/mod.rs)
- [外部服务器生命周期](../../src/mcp/health_monitor.rs)
- [长时间运行的工具调用](../../src/session/chat/response/async_calls.rs)

## 另请参阅

- [配置参考](../reference/03-config-reference.zh-cn.md)
- [会话命令](../reference/02-session-commands.zh-cn.md)
- [Tap 系统](../integration/04-tap-system.zh-cn.md)
- [本地工具](17-local-tools.zh-cn.md)
