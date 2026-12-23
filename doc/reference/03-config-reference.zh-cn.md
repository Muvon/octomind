# 配置参考：Octomind TOML 配置字段与默认值

编辑 Octomind 的 TOML 配置或诊断加载错误时使用本参考，其中列出了每个字段及其默认值。内容涵盖完整出厂模板、可选解析字段，以及模型、角色、工具和插件设置。

## 开始使用

```bash
octomind config
octomind config --show
octomind config --validate
```

默认路径在 macOS/Linux 上是 `~/.local/share/octomind/config/config.toml`，Windows 上是
`%LOCALAPPDATA%\octomind\config\config.toml`。路径和凭据覆盖见[环境变量](04-environment-variables.zh-cn.md)。
`--show` 显示部分设置，不是完整 TOML 转储。即使是查看类命令，启动时也可能创建或迁移配置。完整起步文件用 [default.toml](../../config-templates/default.toml)。

下面的表按模板顺序排列。“默认值”指该模板中出厂的值，不代表必需键可以省略。示例是要合并进完整文件的片段；替换现有表，不要重复声明。覆盖同名条目时，具名条目数组需要整体替换。

## 多文件配置

Octomind 支持拆分配置。配置目录中所有 `*.toml` 文件合并：

1. 先加载 `config.toml`
2. 其他 `*.toml` 按字母顺序加载
3. 表做深度合并；表数组拼接；`allowed_tools` 之类标量数组被替换
4. 同 `name` 的数组条目去重（以最后一条整条为准；不是字段级补丁）
5. 标量值被后续文件覆盖

这样可以按关注点组织配置（如 `mcp-github.toml`、`commands-custom.toml`）。

**特例：`mcp-*.toml` 覆盖文件**

匹配 `mcp-*.toml` 的文件在所有其他 `*.toml` 文件**之后**加载，不论字母顺序。这保证它们能可靠覆盖 `mcp.toml` 等较早文件中定义的同名 MCP 服务器。

没有这一特殊处理，`mcp.toml` 按字典序会排在 `mcp-github.toml` 之后，静默覆盖任何服务器覆盖项。

模型可调用的 `mcp` 工具的 `persist` 动作使用此机制：启用时写到 `<config_dir>/mcp-<name>.toml` 并带 `auto_bind = ["<role>"]`。持久化已禁用服务器时省略 `auto_bind`；它仍被定义，但下次启动不会自动启用。

所选 `OCTOMIND_CONFIG_PATH` 决定要合并的目录和主迁移/保存路径；它不限制只加载一个文件。字面名为 `config.toml` 的文件仍排最前。普通修改保存到已加载路径；`config --upgrade` 和显示的路径标签使用标准 `<data>/config/config.toml`。没有任何 TOML 时，加载会创建内嵌默认配置。现有文件须合起来提供必需字段；它们不会自动叠加到模板上。

拆分配置时，把下面内容放在 `config.toml` 旁的 `model-local.toml` 中：

```toml
[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## 根级设置

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `version` | u32 | `37` | 配置版本。不要修改。用于自动升级。 |
| `log_level` | string | `"info"` | 日志详细程度：`"none"`、`"info"`、`"debug"` |
| `default` | string | `"assistant"` | 不带参数的 `run`、`acp` 和 `server` 使用的默认智能体。见下面说明。 |
| `sandbox` | bool | `false` | 限制 `run`、`acp` 和 `server` 的写入；这些命令也接受 `--sandbox`。 |
| `telemetry` | bool | `true` | 匿名用量遥测。单次运行可被 `OCTOMIND_TELEMETRY` 覆盖，`DO_NOT_TRACK=1` 优先于两者。确切字段清单见[遥测](04-environment-variables.zh-cn.md#telemetry)。 |
| `commit_attribution` | string | `"Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"` | 智能体附加到所写提交的 Git 尾注，除非用户对署名另有要求。`""` = 无尾注且无系统提示词指令。 |

> **关于 `default` 值：**`"assistant"` 是内置默认 tap `muvon/tap`（解析到 GitHub 仓库 `github.com/muvon/octomind-tap`）提供的 **tap 智能体**——*不是*本配置文件中定义的角色。它是全局助手。名称先对照本地 `[[roles]]` 解析，因此与 tap 智能体同名的本地角色优先；否则启动该名称的 tap 智能体。该值是标签：`<namespace>` 表示命名空间的基础智能体，`<namespace>:<variant>` 表示私有 tap 中的变体；`<namespace>:default` 是基础智能体。

```toml
version = 37
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"
```

## 性能与限制

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `mcp_response_tokens_threshold` | usize | `20000` | MCP 响应 token 硬上限。超出时截断。也是 ACP 内嵌文本资源和文件链接的按提示词共享预算。`0` = 无限。 |
| `max_session_tokens_threshold` | usize | `300000` | 全上下文安全上限，并受模型窗口减输出预留进一步限制。`0` 移除此配置上限，不移除模型上限。最大 `2,000,000`；无法挽回的溢出在请求提供商前报错。 |
| `cache_keepalive_enabled` | bool | `false` | 会话等待回复或长工具运行时用 ping 保持提示词缓存温热。间隔为最新缓存标记 TTL 的 0.9 倍（5 分钟对话缓存为 270 秒）。每次 ping 是缓存预热（`max_tokens: 0`，只读缓存，无输出）。每次等待发送多少次 ping，根据模型定价和会话自身的等待记录计算（回复、后台工作和工具运行分别学习），上限为 `(cache_write − cache_read) / cache_read × tail share` 次；某一类等待累计测得三次之前最多发两次，并且不超过该类等待中见过的最长时间。对于已知的定时唤醒，只要划算就会一直保活到唤醒时刻。如果下一个请求本来就会压缩或修剪对话，则不发送 ping；ping 未命中缓存或被限流时，保活随即停止。`/info` 会报告已发送的 ping、它们的费用以及最近一次预算。只对有保活策略的提供商发 ping；经 `octohub:`（>= 0.16.3）时，只有当服务该对话的通道提供商有策略时，hub 预热该通道。 |

```toml
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false
```

## 用户界面

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `enable_markdown_rendering` | bool | `true` | 以 markdown 渲染美化 AI 回复。 |
| `markdown_theme` | string | `"default"` | 主题：`"default"`、`"dark"`、`"light"`、`"ocean"`、`"solarized"`、`"monokai"` |
| `max_session_spending_threshold` | f64 | `0.0` | 自上次接受检查点以来花费的美元；交互 CLI 询问是否继续，管道/ACP/WebSocket 拒绝。`0.0` = 无限制。 |
| `max_request_spending_threshold` | f64 | `0.0` | 请求花费上限。超出时停止执行。`0.0` = 无限制。 |
| `max_identical_rounds` | usize | `10` | 失控工具循环的硬停止：当连续这么多工具轮次重复自上个新结果以来已见过的调用和结果（即再次重复上一轮，或在少数几轮之间循环）时，回合以提示结束，而不是再发一次模型请求。`0` = 关闭。文件中必需；版本 32 升级会添加它，取原 `supervisor.max_identical_rounds` 的值。 |

```toml
enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
```

## 能力自动激活

| 字段 | 类型 | 默认值 | 说明 |
|---|---|---|---|
| `auto_capabilities` | bool | `true` | 启用对用户消息的自动能力激活。关闭后需手动 `capability(action="enable")`。 |

```toml
# Root keys must precede the first table header.
auto_capabilities = true
```

## `plugins`

插件是参与智能体循环的独立程序。Octomind 在固定节点（会话开始、每个提示词、工具调用前后、回合结束等）向它发事件，并应用它回应的效果。列表可选；缺失或为空表示普通智能体循环。octomind 如何启动和监督插件见[插件](../usage/14-supervisor.zh-cn.md)。

出厂 `config-templates/default.toml` 中是 `plugins = []`。**新**配置（首次运行或由 `octomind config` 创建）列出一项 Besydr（内联数组，因为根键必须在第一个表头之前）：

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

如果未安装 `besydr`，octomind 首次使用时从该项指定的签名发布下载，之后绝不自行更新。要不带它运行，在该项设 `enabled = false` 或删除该项。条目也可写成 `[[plugins]]` 表，例如在拆分配置文件中。

| 字段 | 类型 | 默认值 | 说明 |
|---|---|---|---|
| `name` | string | 必需 | 唯一名称，用于提示和日志。重名是校验错误。 |
| `type` | enum | 必需 | `"stdio"`（octomind 启动程序并经其标准输入输出通信）、`"socket"`（本地 unix 套接字；Windows 不支持）或 `"http"`（octomind 把每条消息 POST 到 URL）。 |
| `command` | string | 无 | 要启动的程序。`stdio` 必需；`socket` 仅在 `path` 无应答时启动它。 |
| `args` | string 数组 | `[]` | `command` 的参数。 |
| `path` | string | 无 | 套接字路径。`socket` 必需。 |
| `url` | string | 无 | 端点，以 `http://` 或 `https://` 开头。`http` 必需。 |
| `headers` | string 映射 | `{}` | `http` 的额外请求头。值支持 `{{ENV:KEY}}`。 |
| `enabled` | bool | `true` | 设 `false` 保留条目但不启动插件。 |
| `roles` | string 数组 | `[]` | 插件适用的角色；空表示全部角色。条目与运行中智能体标签精确匹配，或指其命名空间，因此 `developer` 也涵盖 `developer:acme`。 |
| `timeout_seconds` | u64 | 无 | octomind 在没收到插件任何消息时等待单个事件回应的最长秒数，`1` 到 `3600`。插件按事件声明该时间（未声明的事件和握手为 30 秒）；设置本项后取较小值。 |
| `install_manifest` | string | 无 | 签名发布清单的 `https://` URL。`command` 未安装时，octomind 从中下载适合本机的程序。仅用于 `stdio` 和 `socket`；需要 `command` 和 `install_key`。 |
| `install_key` | string | 无 | 清单必须用其签名的 Ed25519 公钥（32 字节的 base64）。需要 `install_manifest`；两者缺一即无效。 |

条目中的未知键被拒绝。插件无法启动或不应答时，octomind 在没有它的情况下继续并显示提示；连续 3 个未应答事件后暂停插件 30 秒再试（见
[故障](../integration/05-plugins.zh-cn.md#failures)）。Besydr 自己的设置在 Besydr 的配置文件中，不在这里：见
[Besydr 配置](https://besydr.com/docs/configuration)。

## `[model]`

完整的主模型配置档和继承基线。持久的角色和压缩配置档使用相同字段；只改名称的 tap/工作流覆盖保留继承参数。

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `name` | string | `"octohub:auto"` | 带提供商前缀的模型标识 |
| `reasoning_effort` | enum | `"medium"` | `"none"`、`"low"`、`"medium"`、`"high"`、`"xhigh"` 或 `"max"`。`"none"` 要求不推理，并在提供商有开关时关闭思考（Alibaba、DeepSeek、Z.AI、OpenRouter、OpenAI）；是 `[compression.model]` 的默认值，因其输出是摘要而非决策 |
| `max_tokens` | u32 | `32768` | 最大输出 token；`0` 用提供商默认行为 |
| `max_retries` | u32 | `1` | 提供商重试次数 |
| `retry_timeout` | u64 | `30` | 指数退避基数（秒） |
| `request_timeout_seconds` | u64 | `300` | 每次 HTTP/WebSocket 请求尝试的总截止时间；`0` 禁用 |
| `stream_timeout_seconds` | u64 | `0` | SSE/WebSocket 响应无活动上限；`0` 禁用；从不延长总截止时间 |
| `request_transport` | enum | `"websocket"` | `"websocket"` 或 `"http"`。仅适用于 `octohub:` 和 `chatgpt:` 模型；其他提供商忽略。文件中必需；v26 迁移将其添加为 `"websocket"` |

`request_transport` 适用于每个 `octohub:` 和 `chatgpt:` 模型调用，包括继承它的压缩调用。如果不想使用它，请设置 `request_transport = "http"`。WebSocket 错误不会静默回退到 HTTP 或重放请求。库从现有 Octohub HTTP(S) 基础 URL 推导 Octohub WebSocket URL，保留私有主机和端口；无需单独端点设置。

ChatGPT WebSocket 调用：收到的每个响应事件或 ping/pong 重置无活动计时器；等待会话连接不消耗它。连接建立有单独截止时间。

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
stream_timeout_seconds = 0
request_transport = "websocket"
```

## `[capabilities]`

能力名到提供方覆盖的映射。tap 智能体用它把特定能力路由到不同提供方。

```toml
[capabilities]
codesearch = "octocode"  # uses capabilities/codesearch/octocode.toml
```

类型：字符串到字符串映射；默认 `{}`。每个键映射到 tap 的 `capabilities/` 目录中某个提供方 TOML 文件。

## `[taps]`

字符串到字符串映射，默认 `{}`，从 tap 智能体标签到模型名。键是标签（`"acme:reviewer"`）或命名空间（`"acme"`，基础智能体和所有没有自己键的变体）；精确标签优先于其命名空间。它只改 `name`；其他参数在任何独立角色覆盖之前来自主配置档。

```toml
[taps]
"developer" = "ollama:glm-5.3"
"assistant" = "openai:gpt-5.6-luna"
```

**优先级（高者胜）**：显式运行时覆盖 > 当前角色的 `[roles.model]` > tap 名称映射 > `[model]`。

1. `--model` CLI 标志（如提供）
2. 智能体角色/清单声明的 `model`（对 `developer`，即清单的角色模型）
3. 主 `[model]` 配置档——有匹配的 tap 映射时其 `name` 被替换

`[taps]` 只适用于 tap 智能体。普通角色直接把 `[roles.model]` 对照 `[model]` 解析。

## `[[roles]]`

定义覆盖或扩展 tap 提供智能体的自定义角色。

| 字段 | 类型 | 必需 | 说明 |
|-------|------|----------|-------------|
| `name` | string | 是 | 角色标识（如 `"developer"`、`"assistant"`） |
| `system` | string | 是 | 系统提示词。支持模板变量。 |
| `welcome` | string | 是 | 会话开始时显示的欢迎语。支持模板变量；不要横幅用 `""`。 |

出厂角色条目如下；完整默认 `system` 字符串见链接的模板。这四条都未声明模型覆盖。`system` 和 `welcome` 是必需字符串，新角色没有通用默认值。

| 名称 | 默认系统提示词用途 / 欢迎语 | 默认 `server_refs` | 默认 `allowed_tools` |
|---|---|---|---|
| `assistant` | 带工作目录的乐于助人的助手；`Hello! Ready to code. Working in {{CWD}} (Role: {{ROLE}})` | `["core", "orchestration", "runtime", "filesystem"]` | `["core:*", "orchestration:*", "runtime:*", "filesystem:*"]` |
| `task_refiner` | 提炼用户真实请求；欢迎语 `""`。 | `[]` | `[]` |
| `task_researcher` | 收集聚焦上下文；欢迎语 `""`。 | `["filesystem"]` | `["view"]` |
| `reduce` | 保留架构历史；欢迎语 `""`。 | `[]` | `[]` |

### `[roles.model]`

角色的可选部分模型配置档。每个省略字段继承 `[model]` 的值。下面示例只改名称和强度。

### `[roles.mcp]`

角色的 MCP 配置。省略整个表得到空列表；表存在时两个列表都必需。出厂值按角色不同，见上表。

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `server_refs` | string[] | `[]` | 为该角色启用的 MCP 服务器名 |
| `allowed_tools` | string[] | `[]` | 工具访问模式。空 = 全部工具。支持通配符：`"core:*"`、`"filesystem:view"` |

```toml
[[roles]]
name = "assistant"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Ready to code. Working in {{CWD}} (Role: {{ROLE}})"

[roles.model]
name = "openai:gpt-5.6-sol"
reasoning_effort = "high"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

## `[mcp]`

全局 MCP（Model Context Protocol）配置。

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `allowed_tools` | string[] | `[]` | 全局工具过滤；角色合并时用该角色的 `allowed_tools` 替换它，包括空列表。 |
| `code_mode` | bool | `true` | 开：外部 MCP 工具（stdio/http）不作为工具定义发给模型；内置 `code` 工具按签名列出它们，模型从脚本调用，每个会话都如此，不论角色授予什么。关：每个工具作为工具定义发送，且没有 `code` 工具。 |
| `async_yield_seconds` | integer | `0` | 对 MCP 服务器、项目工具或 `code` 的调用可运行多少秒，超过这一时间，它所在的轮次会先行应答，不带该调用的结果。调用作为会话任务继续，结束时结果到达模型。`0` = 关：调用占住回合直到返回；会话调用返回的服务器任务无论如何都作为后台任务运行。见[长时间运行的工具调用](../usage/07-mcp-tools.zh-cn.md#long-running-tool-calls)。 |
| `async_max_wait_seconds` | integer | `600` | 一次 `wait` 调用为运行中调用的结果最长等多少秒（1 到 86400）。仅当 `async_yield_seconds` 非 `0` 时读取。 |

### `[[mcp.servers]]`

MCP 服务器定义。支持三种类型：`builtin`、`http`、`stdio`。

**内置服务器**（在模板中声明；经角色引用或精确 `auto_bind` 启用，无外部进程）：

| 服务器 | 工具 | 说明 |
|--------|-------|-------------|
| `core` | `recall`（启用注意力或治理时） | 会话记忆检索；治理默认开启 |
| `orchestration` | `tap`、`schedule`、`monitor` | 委派、定时消息和事件流监控 |
| `runtime` | `mcp`、`skill`、`capability` | 框架和工具集的重新配置 |

> **这里没有声明 `filesystem`**。它是由 octofs 支撑的外部 `stdio` 服务器，经 tap 能力提供。工具可用性来自已安装的外部服务器。`/mcp full` 显示已安装服务器的权威 schema。

### 服务器通用字段

| 字段 | 类型 | 必需 | 说明 |
|-------|------|----------|-------------|
| `name` | string | 是 | 唯一服务器标识 |
| `type` | string | 是 | `"builtin"`、`"http"` 或 `"stdio"` |
| `timeout_seconds` | u64 | 是 | 单次操作超时；工具调用进度重置该空闲截止时间，用户回答 MCP elicitation 期间暂停（模板：30） |
| `tools` | string[] | 是 | 工具过滤。空 = 全部工具。支持 `"github_*"` 之类通配符。 |
| `auto_bind` | string[] | 否；缺省 | 要自动纳入本服务器的确切角色名。 |

### HTTP 服务器字段

| 字段 | 类型 | 必需 | 说明 |
|-------|------|----------|-------------|
| `url` | string | 是 | 服务器端点 URL |
| `headers` | string 映射 | 否；`{}` | 每个请求发送的头。值支持 `{{ENV:KEY}}` 占位符。配置了 `Authorization` 头会禁用 OAuth 发现。 |

> **认证**：bearer 令牌或 API 密钥请配置静态 `Authorization` 头。没有时，Octomind 使用 MCP Authorization Discovery（RFC 9728），经 CIMD/DCR 注册，用 PKCE 认证。

### stdio 服务器字段

| 字段 | 类型 | 必需 | 说明 |
|-------|------|----------|-------------|
| `command` | string | 是 | 要运行的可执行文件 |
| `args` | string[] | 是 | 命令参数；没有时用 `[]` |
| `env` | string 映射 | 否；`{}` | 子进程环境条目；值支持 `{{ENV:KEY}}` 占位符 |
| `cwd` | string | 否；缺省 | 子进程工作目录；省略时继承 Octomind 的工作目录（插件可设为其根） |

模板声明 `core`、`runtime` 和 `orchestration`，各为 `type = "builtin"`、`timeout_seconds =
30`、`tools = []`。HTTP/stdio 条目是注释掉的示例，不是生效默认值。超时须为 1–3600 秒。自动绑定的服务器在合并角色中还获得 `server_refs`，受限时还获得 `server:*` 许可。`.agents/tools/` 中的可执行文件构成另一个动态注册的本地工具；它们不是模板中的另一种服务器条目。

```toml
[mcp]
allowed_tools = []
code_mode = true

[[mcp.servers]]
name = "search"
type = "http"
url = "http://localhost:9000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]

[[mcp.servers]]
name = "files"
type = "stdio"
command = "octofs"
args = []
env = { PROJECT_LABEL = "demo" }
cwd = "."
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

HTTP 示例需要你运行中的端点和 `MY_MCP_TOKEN`；stdio 示例需要已安装 `octofs`。在会话内查看实际启用了哪些工具：

```text
/mcp full
```

## `[[hooks]]`

webhook HTTP 监听器，把载荷经脚本处理并把输出注入会话。

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `name` | string | 必需 | 唯一钩子标识 |
| `bind` | string | 必需 | HTTP 服务器地址（如 `"0.0.0.0:9876"`） |
| `script` | string | 必需 | 可执行脚本路径 |
| `timeout` | u64 | `30` | 脚本超时秒数（1-3600） |

```toml
[[hooks]]
name = "github-push"
bind = "0.0.0.0:9876"
script = "/tmp/octomind-hook.sh"
timeout = 30
```

模板中没有启用任何钩子。要试用示例，创建其脚本、加上面的 TOML，然后启动并发送载荷（最后一条命令在另一终端执行）：

```bash
printf '#!/bin/sh\ncat\n' > /tmp/octomind-hook.sh
chmod +x /tmp/octomind-hook.sh
echo "Wait for webhook messages" | octomind run --name hooks-demo --daemon --format jsonl --hook github-push
curl --data 'Summarize the current task status' http://127.0.0.1:9876/
```

## `[[commands]]`

用 `/run <name>` 触发的自定义会话命令。每条经 ACP 委派给一个角色——实际模型、系统提示词和 MCP 配置在 `[[roles]]` 中，不在这里。`name` 是 `/run` 后输入的记号。字段表见下，含必需的 `input_mode` / `output_mode` / `output_role`。

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

模板只带上面的 `reduce` 命令。在现有会话中运行：

```text
/run reduce
```

> **多步 AI 工作流**不再在本配置中定义。使用外部 CLI：`octomind workflow <file.toml>` — 见 [doc/usage/09-workflows.md](../usage/09-workflows.zh-cn.md)。

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `name` | string | 必需 | 命令名，在 `/run` 后输入 |
| `description` | string | 必需 | 人类可读说明（用于帮助、MCP） |
| `command` | string | 必需 | 要执行的 ACP 命令：`"octomind acp <role_name>"`（在会话进程内服务），或另一个在 stdio 上讲 ACP 的程序（作为子进程启动） |
| `workdir` | string | `"."` | 工作目录（相对会话工作目录）。唯一可选字段。 |
| `input_mode` | string | **必需** | 输入如何供给：`"last"`、`"all"`、`"summary"` |
| `output_mode` | string | **必需** | 输出如何影响会话：`"none"`、`"append"`、`"replace"`、`"last"`、`"restart"` |
| `output_role` | string | **必需** | 输出消息的角色：`"assistant"`、`"user"` |

> `input_mode`、`output_mode` 和 `output_role` **没有默认值**——任一省略则配置加载失败。只有 `workdir` 可选。

## 迁移旧版智能体

版本 36 移除了原有的 `[[agents]]` 示例。自定义 ACP 命令和同步工具返回没有自动等价物：保留其命令和 workdir，迁移调用方，然后删除条目。不会自动添加任何 tap 权限。基于角色的委派见 [tap 角色](../use-cases/05-multi-agent-delegation.zh-cn.md)。

## `[[prompts]]`

经 `/prompt <name>` 使用的可复用提示词模板。

| 字段 | 类型 | 必需 | 说明 |
|-------|------|----------|-------------|
| `name` | string | 是 | 提示词标识 |
| `description` | string | 否 | `/prompt` 列表中显示的可选文字 |
| `prompt` | string | 是 | 注入会话的提示词文本 |

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""
```

模板带 `review`、`explain`、`optimize`、`test` 和 `debug`，各自的说明和提示词文本见 [default.toml](../../config-templates/default.toml)。`name` 和 `prompt` 没有通用默认值；省略 `description` 即为无。文本原样注入，不做变量替换。

```text
/prompt review
```

## `[skills]`

自动技能激活与验证。

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `auto_activation` | bool | `true` | 启用声明式规则激活（每条用户消息检查） |
| `auto_validation` | bool | `false` | 启用在助手回合结束时执行验证脚本 |
| `activation_timeout` | u64 | `3` | 保留。规则在进程内求值（无需超时） |
| `validation_timeout` | u64 | `60` | 每个验证脚本的秒数。`0` = 无限 |
| `max_retries` | u32 | `3` | 每个技能放弃前的最大验证重试次数 |

```toml
[skills]
auto_activation = true
auto_validation = false
activation_timeout = 3
validation_timeout = 60
max_retries = 3
```

> **`auto_validation` 范围**：此标志只控制 `SKILL.md` 文件内声明的 `validate` 脚本。它**不**控制 `.agents/guardrails.toml` 中独立的护栏 `[[validator]]` 系统——那些回合末验证器无论此设置如何都无条件运行。

## `[timing]`

按个人校准 `/report` 中的人时与精力估计。默认值是起始猜测；模型、来源和校准步骤见
[人的时间与精力](../usage/05-sessions.zh-cn.md#human-time-and-energy)。阅读、审阅和打字速度以及标记阈值是
[timing.rs](../../src/session/timing.rs) 中的固定研究值，不是配置。

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `think_overhead_min` | f64 | `1.5` | 加到每回合阅读 + 打字估计上的思考时间（分钟） |
| `deliberation_factor` | f64 | `2.0` | 某次输入前活动时间上限，为回合估计的倍数 |
| `attention_window_min` | f64 | `30.0` | 你最后一次输入后多少分钟内智能体运行计入等待时间 |
| `review_weight` | f64 | `2.0` | 读代码每分钟精力，相对对话、写规格和行为检查（权重 1） |
| `wait_weight` | f64 | `0.25` | 关注中等待每分钟精力 |
| `switch_cost_dhe` | f64 | `0.05` | 在并行会话间切换一次的精力成本（DHE） |

```toml
[timing]
think_overhead_min = 1.5
deliberation_factor = 2.0
attention_window_min = 30.0
review_weight = 2.0
wait_weight = 0.25
switch_cost_dhe = 0.05
```

schema 版本 20 之前的配置在升级时获得本节；已有的值保留。

## `[compression]`

自动上下文压缩系统。

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `knowledge_retention` | usize | `25` | 跨压缩保留的关键知识条目上限 |
| `analysis_findings_max_tokens` | usize | `6000` | 保留分析发现的硬 token 预算；`0` 禁用保留 |
| `threshold` | usize | `120000` | 自动压缩的基线 token 触发值；`0` 禁用自动检查，但 `/done` 仍可强制压缩 |
| `plan` | bool | `true` | 插件确认任务完成且还有其他计划任务后，在正常成本和安全检查下考虑一次提前压缩 |

在一个很长的回合内，自动触发值会自适应调整：连续压缩会让基线按几何级数增长，但始终低于可用上限；出现真实的用户回合时基线重置。因此，压缩可能在超过 `threshold` 之后才发生。

> **压缩深度由程序计算，无需配置**。当可以进行压缩时，每一轮的压缩深度根据实测的会话增长速度和上下文上限推导，上限取 `max_session_tokens_threshold`（见性能与限制）与会话模型可用窗口二者中的较小值。推导出的比率总是落在 [2.0, 16.0] 范围内。

### `[compression.attention]`

围绕压缩过程的可选功能：PACT 式的来源追踪与归档治理。

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `enabled` | bool | `false` | 启用带来源标签的因果证据选择和渲染 |
| `validator` | bool | `true` | 如果可选压缩中被压缩单元的归属无效，则拒绝执行 |
| `telemetry` | bool | `true` | 在无损归档旁持久化不含内容的压缩决策记录 |

### `[compression.attention.governance]`

| 字段 | 类型 | 默认值 | 说明 |
|---|---|---|---|
| `enabled` | bool | `true` | 压缩前后保留运行时拥有的任务固定项和活动前沿。 |
| `verify_hash` | bool | `true` | 提交压缩前检查治理哈希。 |

```toml
[compression.attention]
enabled = false
validator = true
telemetry = true

[compression.attention.governance]
enabled = true
verify_hash = true
```

标量 `[compression]` 键要放在嵌套 `[compression.attention]` 和 `[compression.model]` 表头之前；TOML 把后面的标量归给最近的嵌套表。

### `[compression.model]`

用于压缩决策和摘要生成的模型。

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `name` | string | `"octohub:auto"` | 压缩模型名 |
| `reasoning_effort` | enum | `"none"` | 思考强度覆盖；压缩产出摘要而非决策，所以出厂默认在支持处关闭推理 |
| `max_tokens` | u32 | `32000` | 决策 + 摘要的最大 token |
| `max_retries` | u32 | `1` | 重试次数 |
| `retry_timeout` | u64 | `30` | 重试退避基数（秒） |
| `request_timeout_seconds` | u64 | `300` | 每次 HTTP/WebSocket 请求尝试的总截止时间；`0` 禁用 |
| `stream_timeout_seconds` | u64 | `0` | SSE/WebSocket 响应无活动上限；`0` 禁用；从不延长总截止时间 |
| `request_transport` | enum | `"websocket"` | `"websocket"` 或 `"http"`（仅 octohub 和 chatgpt） |

```toml
[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
plan = true

[compression.model]
name = "octohub:auto"
reasoning_effort = "none"
max_tokens = 32000
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

## 生效模板设置中没有的解析字段

这些是可以接受的配置项，不是额外的出厂默认值。仅运行时的 `role_map`、`runtime_output_mode`、`working_directory` 和 `config_path` 被 serde 跳过，不能在 TOML 中设置。

| 路径 | 类型 | 省略时行为 | 含义 |
|---|---|---|---|
| 根 `system` | 可选 string | 无 | 旧版序列化提示词；会话提示词仍来自角色。只在模板注释中提及；放在任何表之前。 |
| `roles.model` | 部分配置档或模型字符串 | 继承主配置档 | 接受所有 `[model]` 字段；模板角色省略它。 |
| `mcp.servers.auto_bind` | 可选 string 数组 | 不自动绑定 | 角色/标签精确匹配激活。 |
| stdio `mcp.servers.env` | string 映射 | `{}` | 子进程环境覆盖。 |
| stdio `mcp.servers.cwd` | 可选 string | 继承工作目录 | 子进程目录。 |
| `commands.workdir` | string | `"."` | 相对会话工作目录的执行目录。 |
| 旧版 `compression.decision` | 部分配置档 | 仅当缺少 `compression.model` 时使用 | 加载归一化映射到 `[compression.model]`；嵌套 `model` 字符串变为 `name`。 |
| 根/角色上的旧版扁平模型字段 | 参数类型同 `[model]` | 填补嵌套配置档空缺 | `reasoning_effort`、`max_tokens`、`max_retries`、`retry_timeout`、`request_timeout_seconds`、`stream_timeout_seconds`、`request_transport`。 |
| `registry.cache_ttl_hours` | u64 | `24` | 清单刷新间隔，见下。 |
| `registry.tap`、`registry.ref` | string | 必需；模板设置 | 内置 tap 及要提供的修订版，见下。 |

根 `model` 字符串和历史扁平模型参数是迁移/归一化输入，不是版本 12 输出格式；请用 `[model]`。`src/config/providers.rs` 中的 `ProvidersConfig`/`OpenRouterConfig` 兼容类型不是已加载 `Config` 的字段；它们不启用 TOML 凭据存储。

`temperature`、`top_p` 和 `top_k` 自配置版本 34 起弃用。它们被忽略并在加载时报告为弃用；`octomind config --upgrade` 移除它们，以后的版本会删除。

## `[registry]`

控制从 tap 获取的智能体清单的缓存。注册表来源本身用 `octomind tap <user/repo> [path]` 和 `octomind untap <user/repo>` 管理。

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `cache_ttl_hours` | u64 | `24` | 获取的 tap 清单缓存多久后重新检查。 |
| `tap` | string | 无；必需，模板设为 `"muvon/tap"` | 内置 tap，`user/repo` 形式。总是在你用 `octomind tap` 添加的 tap 之后加载，且不能用该命令添加或删除。 |
| `ref` | string | 无；必需，由配置模板设置 | 要提供的内置 tap 分支、标签或提交。你自己添加的 tap 跟随其默认分支。Octomind 对这两个键都没有内置兜底；配置升级会写入。 |

获取的清单缓存在 `<data>/agents/<tag>.<source>.toml`，变体标签中的 `:` 写作 `_`，`<source>` 是 tap，对内置 tap 还含 `ref`。TTL 内立即使用缓存清单；过期后仍提供缓存副本（陈旧服务），同时后台刷新获取最新版本。注册表行为见 [Tap 系统](../integration/04-tap-system.zh-cn.md)。

```toml
[registry]
cache_ttl_hours = 24
tap = "muvon/tap"
ref = "<branch|tag|commit>"
```

## 护栏（`.agents/guardrails.toml`）

这个单独的项目文件由 `src/config/guardrails.rs` 解析；这些键都不属于主配置。每个表是可选数组，默认为空。完整操作指南和脚本示例见[护栏](../usage/18-guardrails.zh-cn.md)。

| 表 | 必需键（string） | 可选键（类型；默认值） | 含义 |
|---|---|---|---|
| `[[pipe]]` | `name`、`command` | `match`（正则 string；无）、`when`（`first`/`any`；`any`）、`roles`（string 数组；`[]`） | 在模型之前变换输入。 |
| `[[guard]]` | `match`、`message` | `has`（string 或 string 数组；`[]`）、`when`（string 数组；`[]`） | 按能力/历史条件拒绝匹配的工具调用。 |
| `[[hook]]` | `script` | `match`（目标 string；无）、`result`（正则 string；无）、`on`（`success`/`error`/`any`；`any`） | 处理工具结果。 |
| `[[validator]]` | `name`、`script` | `match`（最终消息正则 string；无）、`when`（string 数组；`[]`）、`roles`（string 数组；`[]`） | 验证助手回合。 |

guard/validator 上的 `when` 条件用 `+target`（已用过）或 `-target`（未用过）。这里的角色过滤与运行中智能体标签精确匹配，或指其命名空间（`developer` 涵盖 `developer:acme`）。主配置的 MCP `auto_bind` 仍只做精确匹配。项目 `[[hook]]` 与主配置 HTTP 监听器 `[[hooks]]` 不同。

```toml
# .agents/guardrails.toml
[[guard]]
match = 'shell(command=^rm\s+-rf)'
message = "Recursive force deletion is blocked in this project."
```

## 模板变量

这些变量在提示词展开时替换到角色的 `system` 和 `welcome` 字段：

| 变量 | 说明 |
|----------|-------------|
| `{{CWD}}` | 当前工作目录 |
| `{{ROLE}}` | 当前角色名 |
| `{{DATE}}` | 当前日期 |
| `{{SHELL}}` | 用户的 shell |
| `{{OS}}` | 操作系统 |
| `{{BINARIES}}` | 可用二进制工具 |
| `{{GIT_STATUS}}` | Git 仓库状态 |
| `{{GIT_TREE}}` | 项目文件树 |
| `{{README}}` | 项目根目录 README.md 内容 |
| `{{CONTEXT}}` | 项目上下文包（README、Git 状态、跟踪文件树） |
| `{{SYSTEM}}` | 当前系统信息（shell、操作系统、工作目录、二进制） |

> **`{{HOME}}` 在这里不会被替换**。只有 `octomind vars` 命令的列表会解析它，`system`/`welcome` 提示词中不会。在角色提示词里写 `{{HOME}}`，原文会原样保留，请改用绝对路径或 `{{CWD}}`。

```bash
octomind vars --preview
```

```toml
[[roles]]
name = "brief"
system = "Answer briefly. Working directory: {{CWD}}. Role: {{ROLE}}."
welcome = "Ready in {{CWD}}"

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind run brief
```

## 常见问题

- **为什么覆盖后字段丢了**？同名数组条目替换整个较早条目。改前先复制完整的角色/服务器/命令；`[model]` 之类标量表则是深度合并。
- **为什么缺少某个工具**？检查角色 `server_refs`、确切 `auto_bind` 标签、服务器 `tools` 和角色 `allowed_tools`，再看 `/mcp full`。模板角色引用不会安装外部服务器。
- **为什么压缩设置被忽略**？根级压缩键必须在其嵌套表头之前。用 `[compression.model]`；`[compression.decision]` 只是当前表缺失时的旧版加载别名。
- **为什么简短配置校验被拒**？现有配置是严格的，不是内置默认值上的稀疏叠加。从完整模板开始，需要时再拆分。

## 源码地图

默认值和长提示词字符串：[default.toml](../../config-templates/default.toml)。加载与合并：
[loading.rs](../../src/config/loading.rs)、[merge.rs](../../src/config/merge.rs)。schema：
[config/mod.rs](../../src/config/mod.rs)、[model.rs](../../src/config/model.rs)、[roles.rs](../../src/config/roles.rs)、
[mcp.rs](../../src/config/mcp.rs)、[plugins.rs](../../src/config/plugins.rs)、
[layer_trait.rs](../../src/session/layers/layer_trait.rs)。

## 另请参阅

- [CLI 参考](01-cli-reference.zh-cn.md)
- [会话命令](02-session-commands.zh-cn.md)
- [环境变量](04-environment-variables.zh-cn.md)
- [配置指南](../usage/03-configuration.zh-cn.md)
