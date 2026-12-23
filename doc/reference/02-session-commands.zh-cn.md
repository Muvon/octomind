# 会话命令参考：会话内斜杠命令

用本参考操作 CLI 会话或构建 ACP/WebSocket 客户端：每个斜杠命令及其参数和输出，以及传输方式之间的差异。

## 开始使用

```bash
octomind run
```

每次输入一个命令。多数命令按空白切分；`/schedule` 另外支持带引号的 `key=value` 参数。不要在斜杠命令后粘贴 shell 注释：它们会成为参数。

```text
/help
/model
/role
/info
```

在交互式 CLI 中输入 `!` 可看到 **Shell** 标签和建议。继续输入并按 Enter 即原样运行你的命令，例如 `!git status`。
Tab 打开补全选择器（Enter 选中，Esc 关闭）。路径在本地补全；命令名来自本地 zsh（如已安装，不含用户插件）。
执行使用角色已启用的 MCP `shell` 工具，包括能力授予的工具。没有写死任何服务器，输入 `!` 也不授予 shell 权限。
命令和工具结果保留在会话上下文中供下一次模型请求；按 Enter 不会让模型回复。
与其他未缩进的输入一样，命令保存到 CLI 历史。请用非交互命令，而不是终端编辑器。
在前面加一个空格可把字面的 `!` 当聊天发送。多行文本、Markdown 图片和 Ctrl+G 从不执行命令。

## 命令总览

| 命令 | 用途 |
|---------|---------|
| `/?` | `/help` 的别名 |
| `/help` | 显示终端帮助列表以及自定义 `/run` 命令 |
| `/exit`（`/quit`） | 退出会话 |
| `/clear` | 清空终端屏幕 |
| `/list [PAGE]` | 列出已保存会话 |
| `/new [TITLE]` | 以统一命名开始新会话（可选标题） |
| `/rename [TITLE]` | 设置或清除当前会话标题 |
| `/info` | 显示会话统计（token、成本、缓存、压缩） |
| `/status [agents [ID]\|monitors\|jobs]` | 显示本会话当前进程活动 |
| `/report` | 详细的按请求用量报告 |
| `/usage` | 显示 Octomind 账户用量、配额和余额 |
| `/login` | 登录 Octomind 账户 |
| `/share` | 上传会话日志并打印返回的分享 URL |
| `/analyze` | 在本地网页查看器中打开会话，不上传 |
| `/copy [SCOPE]` | 复制最后一条回复，或指定范围：`last`、`assistant`、`user`、`all` |
| `/model [MODEL]` | 显示或切换模型（运行时 + 会话文件） |
| `/role [ROLE]` | 显示或切换角色 |
| `/effort [LEVEL]` | 显示或设置推理强度（运行时 + 会话文件） |
| `/loglevel [LEVEL]` | 设置日志级别（仅运行时） |
| `/context [FILTER]` | 查看对话上下文 |
| `/reply [N\|WORDS]` | 用引用的之前某条助手回复开始下一条提示词，以便逐点回应 |
| `/done [INSTRUCTIONS]` | 强制压缩上下文 |
| `/image [PATH]` | 附加图片（从路径或剪贴板） |
| `/video [PATH]` | 附加视频 |
| `/mcp [ACTION]` | 查看 MCP 服务器和工具 |
| `/run [COMMAND] [INPUT...]` | 运行 `[[commands]]` 配置中的自定义命令 |
| `/prompt [NAME]` | 注入 `[[prompts]]` 配置中的提示词模板 |
| `/plan [show]` | 显示当前结构化计划 |
| `/skill [NAME\|PAGE\|PATTERN]` | 列出或开关技能 |
| `/schedule [SUBCOMMAND]` | 安排将来/重复注入的消息 |
| `/workflow [NAME [INPUT...]]` | 列出 tap 工作流、显示某个定义（仅名称），或以该行其余内容作为输入运行一个 |

[插件](../usage/14-supervisor.zh-cn.md)注册的命令（例如 Besydr 的 `/learning`）列在此表之后；见[插件命令](#commands-from-plugins)。

## 传输支持

总览中的每个命令都可经 CLI 输入、ACP 提示词或 `_octomind/command`，以及 WebSocket `type: "command"` 消息到达共享分派器。
下表列出行为不完全相同的例外；其余命令都在服务器上执行共享处理器并返回带类型的输出。CLI 把该输出渲染为终端文本。
ACP 提示词把它作为 JSON 文本放在智能体消息中发送；ACP 扩展返回 `success`、`output` 和 `error`。
WebSocket 返回带 `command_type` 的 `status.data`。已处理的输出本身可能含错误或 `success: false`；要检查它，不只看传输信封。

| 命令 | CLI | ACP | WebSocket 命令 |
|---|---|---|---|
| `/exit`、`/quit` | 退出循环。 | 返回退出请求文本 / `{ "action": "exit" }`；会话仍保持注册。 | 保存并移除会话；连接保持打开。 |
| `/new [TITLE]` | 重新初始化一个新会话。 | 设置新名称并返回退出请求；要新对话请用 ACP 会话创建。 | 设置新名称、保存并移除会话；另建会话继续。 |
| `/clear` | 渲染器清屏。 | 返回成功；如何清界面由客户端决定。 | 返回成功；如何清界面由客户端决定。 |
| `/copy`、`/image`、`/video` | 使用本地剪贴板/文件。 | 使用智能体主机的剪贴板/文件，不是客户端文件。 | 使用服务器主机的剪贴板/文件，不是浏览器文件。 |
| `/reply [N\|WORDS]` | 用引用开始下一条提示词。 | 以 JSON 文本 / `output` 返回引用。 | 在 `status.data` 中返回引用。 |
| `/done [INSTRUCTIONS]` | 压缩，若提供指令则随后处理。 | 提示词路径继续执行指令；扩展只压缩且无输出。 | 返回压缩状态，再把拼接的参数作为消息处理。 |
| `/analyze` | 打印回环桥接 URL。 | URL 指向智能体主机回环地址。 | URL 指向服务器主机回环地址。 |

ACP 发现公布的命令恰好是分派器路由的那些（`build_available_commands()` 在 `acp/agent_tests.rs` 中与 `COMMANDS` 核对），
因此客户端可信任公布列表——包括 `/reply`、`/new`、`/rename`、`/status`、`/share`、`/analyze` 和 `/workflow`。
已连接插件的命令在插件应答握手后也会公布。

对 ID 为 `demo` 的现有会话，完整命令信封如下：

```json
{"jsonrpc":"2.0","id":1,"method":"_octomind/command","params":{"session_id":"demo","command":"/context","args":["tool"]}}
```

```json
{"type":"command","session_id":"demo","command":"context","args":["tool"]}
```

把 `demo` 换成会话创建返回的 ID。ACP 包含斜杠；WebSocket 自动添加。连接和会话创建见 [ACP 协议](../integration/02-acp-protocol.zh-cn.md)和
[WebSocket 服务器](../integration/01-websocket-server.zh-cn.md)。

## 配置当前会话

### `/model [MODEL]`

显示或更改当前模型。不带参数时显示当前模型。带参数时切换到指定的 `provider:model` 格式模型。
改动是**运行时生效并保存到会话文件**——不修改全局配置。

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

### `/role [ROLE]`

显示或更改当前角色。不带参数时显示当前角色。

参数可以是：

- 配置 `[[roles]]` 中定义的**角色名**（事先校验；未知名称以 `Invalid role` 拒绝），或
- **tap 智能体名**（如 `developer`），会解析清单、INPUT/ENV 占位符和依赖脚本。以你配置中的同名角色为准。

成功时保存会话；失败时还原之前的角色和完整解析的模型配置档。

```text
/role developer
/role assistant
```

> 默认配置随附角色 `task_refiner`、`task_researcher` 和 `reduce`。上面的 `developer` 和 `assistant` 是 tap 智能体。

### `/effort [LEVEL]`

显示或更改推理强度级别。不带参数时显示当前级别。带参数时设为 `low`、`medium`、`high`、`xhigh`、`max` 之一。
改动**保存到会话文件**（不是全局配置），非思考模型忽略它。

```text
/effort high
/effort max
```

### `/loglevel [LEVEL]`

不带参数时显示当前级别和可选项。带参数时更改日志级别。选项：`none`、`info`、`debug`。这**仅运行时**生效——从不写盘。

```text
/loglevel debug
```

调试输出尽量让每次提供商回复、每次用量更新和每次工具分派各只占一条简短事件。工具参数序列化为一行，上限 200 token；例行动画过渡和完整原始提供商回复不打印。

## 会话管理

### `/help`

显示 30 个内置命令及说明、自定义 `/run` 命令，以及单独 `plugin` 部分中已连接插件的命令。

```text
/help
```

### `/exit` / `/quit`

退出当前会话。`/quit` 是 `/exit` 的别名。

```text
/quit
```

### `/list [PAGE]`

列出已保存会话的名称、标题、创建时间、模型、token 总数、成本和当前会话标记。每页 15 个会话；默认第 1 页。
零、无效或超范围页返回错误。

```text
/list 1
```

### `/new [TITLE]`

- `/new`（无参数）创建一个**新**会话，生成名称格式与 `octomind run` 相同：`YYMMDD-basename-HHMM-sessionN`。
- `/new <title...>` 创建新会话并设置给定标题（同 `/rename`）。标题可含空格（所有参数拼接）。

该命令**不**显示当前会话信息——用 [`/info`](#info)。

```text
/new Authentication review
```

### `/rename [TITLE]`

设置当前会话的显示标题。参数用空格拼接。不带标题运行 `/rename` 清除它；底层会话名和日志文件名不变。

```text
/rename Authentication review
/rename
```

### `/clear`

清空终端屏幕。

```text
/clear
```

## 信息与监控

### `/status [agents [ID]|monitors|jobs]`

当前会话唯一的进程活动入口。旧的 `/agents` 和 `/monitor` 命令已移除。

| 用法 | 说明 |
|-------|-------------|
| `/status` | 智能体、MCP 后台任务和命令 monitor 的简洁活动视图 |
| `/status agents` | 完整智能体视图：运行中的工作以及已保存的完成、失败、取消和未挂接的 tap 运行；可用时保留模型、token、缓存和成本数据 |
| `/status agents <id>` | 单个 tap 运行的详情卡片 |
| `/status monitors` | 活动命令 monitor 的完整配置和已用时间 |
| `/status jobs` | 基于 MCP 资源的活动任务的完整实时状态和有界输出 |

tap 运行带实时或持久化的用量记账。`jobs` 对所有 MCP 服务器通用：工具须从公布标准 `resources.subscribe` 能力的服务器返回标准 `ResourceLink`，
因为只有这样的服务器能发出任务结束信号。其他服务器的链接是普通引用，不跟踪。Octomind 保留来源服务器并把 URI 当作不透明值。
完整 jobs 视图对每个活动资源做一次有界 `resources/read` 调用。完成仍经 `resources/updated` 事件驱动并自动注入。

所有状态都是进程本地、会话范围的。恢复的进程无法重新挂接到先前进程拥有的工作。

```text
/status
/status agents
/status monitors
/status jobs
```

### `/info`

显示完整会话统计：

- token 用量（输入、输出、缓存、推理）
- 总成本和主模型成本，分开记录，恢复时保留
- 本会话在过去 24 小时、过去 7 天和当前自然月（本地时间）的用量：总成本和主模型成本以及主模型 token，从会话日志的用量快照读取。
  终端显示成本、输入、输出和缓存读取 token。其他客户端得到含 `last_24h`、`last_7d` 和 `this_month` 的 `usage_windows`，
  各含以美元计的 `cost` 和 `main_cost`（未知时 `main_cost` 为 `null`）以及 `input_tokens`、`output_tokens`、`cache_read_tokens`、`cache_write_tokens`、`reasoning_tokens`
- 保存的 tap 智能体历史和上报用量；没有活动句柄的历史运行显示为未挂接
- 缓存节省（token 和记账估计）
- 压缩统计（发生过压缩时）
- 每个已连接插件一个块，含插件上报的标签和值行。Besydr 在那里显示它的检查、经验和成本；见 [Besydr 文档](https://besydr.com/docs)。
- 当插件上报时，一个含插件自身成本明细的 `supervisor` 块
- 模型信息

```text
/info
```

从未单独记录主模型成本的旧会话显示为未知。结构化 tap 回执即使在上下文压缩后也能恢复历史运行 ID；可用的子会话文件提供其用量。
加载或查看智能体历史不会把其成本再次计入会话总数。

### `/report`

生成会话的用量报告，按请求细分：成本、工具调用、任务/AI/工具时间，以及每个请求花掉你的估计人时（`human`）和精力（`DHE`）。
如果某个大型 diff 获得批准的速度快于阅读它所需的速度，对应的行会标记为 `⚠ rubber-stamp`。摘要行显示工时、相对 4 DHE 每日预算的精力，以及任何警示标记。

`/report day`、`/report week` 和 `/report month` 汇总自本地午夜、周一或每月 1 日起交互式 CLI 会话的人时和精力，带项目总计。
`day` 列出每个会话；`week` 和 `month` 按天列出项目，标出超出精力预算的日子。重叠会话分摊而不是重复计数。加 `here` 只计当前项目。

```text
/report
/report day
/report week here
/report month
```

估计原理和校准方法见[人的时间与精力](../usage/05-sessions.zh-cn.md#human-time-and-energy)。

### `/usage`

显示已登录 Octomind 账户的花费窗口、存储和网络用量。这是账户级信息；`/info` 是当前会话的本地记账。
未登录时命令返回正常的未登录状态而不是失败。

```text
/usage
```

### `/login`

启动 Octomind 浏览器确认的登录流程。在 ACP 类客户端中它立即返回验证 URL 和代码，同时在后台轮询；已登录进程直接报告账户而不另起流程。
完成后更新 `octohub:auto` 使用的已存 OctoHub 凭据。

```text
/login
```

### `/share`

把当前会话的 JSONL 日志上传到分享端点，并打印指向网页查看器（`octomind.run/r/<id>`）的返回分享 URL。
上传内容是已保存的 JSONL 日志，含记录的消息、工具活动和记账。

CLI **不会**自动打开 URL——点不点由你决定。

```text
/share
```

输出包含服务器返回的 `url` 和分享 `id`；其值由分享服务分配。

环境覆盖：

- `OCTOMIND_SHARE_URL` — 让 `/share` 和 `/analyze` 指向其他主机（默认 `https://octomind.run`）。仅在指向自托管实例或本地开发服务器时使用。

### `/analyze`

在网页查看器中打开当前会话，**不上传任何内容**。在 `127.0.0.1` 随机端口绑定一个微型 HTTP 服务器；打印的 URL 指向
`octomind.run/analyze?b=127.0.0.1:<port>&t=<token>`，浏览器直接从你的机器获取 JSONL。

该桥接：

- 只监听回环地址——其他机器无法访问，
- 用每次调用生成的 24 字符令牌（桥接存活期间可复用）经 `X-Bridge-Token` 头保护会话数据请求，
- 再次调用 `/analyze` 时中止之前的桥接（每次新端口和新令牌），
- 随 `octomind` 进程关闭——没有持久状态，也不上传。

```text
/analyze
```

输出包含查看器 `url`、随机回环 `port`，结构化输出中还有令牌。在与 Octomind 同一台机器上打开打印的 URL。

对进行中会话做临时的私密审查用 `/analyze`；想把分享链接发给别人时用 `/share`。

## 上下文管理

### `/context [FILTER]`

查看会话上下文（消息历史）。过滤器：

- `all` — 显示全部消息
- `assistant` — 仅助手消息
- `user` — 仅用户消息
- `tool` — 仅角色为 `tool` 的消息；带工具调用的助手消息需用 `assistant` 或 `all`
- `large` — 仅内容超过 1000 字节的消息

无法识别的过滤值返回列出有效过滤器的错误。

```text
/context
/context tool
/context large
```

### `/reply [N|WORDS]`

引用之前的某条助手回复，以便逐点回应。回复指任何非空的助手消息，包括同时调用工具的消息中的文字部分；工具调用和工具输出从不引用。回复从最新开始编号：

| 形式 | 引用 |
|------|--------|
| `/reply` | 最新回复（默认） |
| `/reply N` | 第 N 新回复；`1` 为最新 |
| `/reply WORDS` | 包含每个词的最新回复，不区分大小写和顺序 |

CLI 用回复的 markdown 引用块开始下一条提示词（每行前加 `> `，空行用单独 `>`），下面留一空行。删掉不需要的引用行，在下面写回答，按 Enter；
Ctrl+C 丢弃草稿。未知编号或没有回复包含的词返回错误。其他客户端得到 `command_type: "reply"`，含 `number`、`timestamp`（Unix 秒）、`lines`
和 `quote` 文本；不为它们预填任何内容。

在 CLI 中挑选：

- 在 `/reply ` 后按 Tab 得到回复菜单，从新到旧。每行像回复本身：发送时间、长度和单行开头文字，例如
  `4m ago    14 lines  You're right — I can launch…`。输入词语按内容过滤，输入数字按回复编号过滤。选中某行后提示中留下 `/reply N`；按 Enter 引用它。
- 在任意提示行开头输入 `>` 可改为引用单行。菜单列出所有回复中去重的行，从新到旧，每行以其回复的时间开头；输入词语缩小范围，显示前 50 个匹配。
  空行和代码围栏行不列出。选中一行插入 `> line` 并换行，再输入 `>` 引用下一行。行中间输入的 `>`（如 `->` 或 `a > b`）仍是普通文本。
- 菜单有匹配时，Enter 取高亮项。Esc 关闭菜单。

引用行在提示词和提交的消息中变暗显示。

```text
/reply
/reply 3
/reply parser fix
```

### `/done [INSTRUCTIONS]`

**绕过所有自动阈值、冷却和成本保护**强制压缩对话上下文，然后告知已连接插件会话重新开始。完成一个工作单元后用它手动回收上下文。

- 强制压缩不保留任何注入的技能，包括环境变量加载的。
- 在压缩掉任何内容之前，octomind 会向已连接插件发送通知；压缩成功后，它会让插件的会话重新开始。Octomind 自身不再提取经验；见[学习](../usage/13-learning.zh-cn.md)。
- 它**不**动活动计划，也不自动提交。

```text
/done
/done Now review the error handling.
```

## 媒体

### `/image [PATH]`

附加图片供 AI 分析。带路径时附加该路径的图片文件；不带路径时从剪贴板附加图片（剪贴板无图片则无操作）。需要支持视觉的模型。

```text
/image screenshot.png
/image /path/to/diagram.jpg
/image
```

### `/video [PATH]`

附加视频供 AI 分析。需要支持视频的模型。不带路径时检查模型支持后返回未附加状态。两个媒体命令都报告附件状态、路径和任何错误；附件随你的下一条消息发送。

```text
/video demo.mp4
```

### `/copy [SCOPE]`

把会话文本复制到剪贴板。不带参数时原样复制最后一条助手回复。范围参数选择会话更多部分，按会话顺序渲染为带 markdown 标签的块：

| 范围 | 复制内容 |
|-------|--------|
| `last` | 最后一条助手回复（默认） |
| `assistant` | 每条助手消息 |
| `user` | 每条用户消息 |
| `all` | 用户和助手消息交错 |

工具调用、工具结果和系统托管注入从不复制。返回成功和字节长度；范围未选中任何内容或主机剪贴板不可用时返回 `copied: false`。未知范围返回列出有效项的错误。

```text
/copy
/copy all
```

## MCP 与工具

### `/mcp [ACTION]`

查看 MCP 服务器及其工具。会话 `/mcp` 命令不能添加、启用、禁用或删除服务器；它恰好有这六个子命令：

| 动作 | 说明 |
|--------|-------------|
| `/mcp` 或 `/mcp info` | 默认：服务器状态加带简短说明的工具 |
| `/mcp list` | 按服务器分组的工具名 |
| `/mcp full` | 完整工具详情，含参数 |
| `/mcp health` | 立即检查当前角色的每个外部服务器。重启已死的 stdio 服务器、重连没有活动连接的 HTTP 服务器，冷却和失败上限与后台监控相同 |
| `/mcp dump` | 导出所有工具的名称、描述和参数 schema |
| `/mcp validate` | 校验工具参数 schema |

其他子命令返回 `Invalid MCP subcommand`。

> 运行时服务器管理——添加、启用、禁用或删除服务器——由 `mcp` **MCP 工具**完成（模型可调用），而不是这个斜杠命令。

```text
/mcp full
/mcp health
/mcp validate
```

## 命令

### `/run [COMMAND] [INPUT...]`

执行 `[[commands]]` 配置段定义的自定义命令。不带参数时列出当前角色可用命令。可选的尾部文字作为输入；否则使用最近一条真实用户任务消息。
返回命令名、执行状态和命令结果。

执行前，`/run` 做会话和请求花费检查。交互式会话上限检查可能询问是否继续；拒绝、超出请求上限或检查错误会阻止执行。

```text
/run reduce
/run reduce Summarize the current implementation decisions
```

> **多步工作流**既可在 shell 中用 `octomind workflow <file.toml>`，也可在会话内用 `/workflow <name> <input>` 运行 tap 工作流。两个入口见[工作流](../usage/09-workflows.zh-cn.md)。

### `/prompt [NAME]`

把 `[[prompts]]` 配置段定义的提示词模板注入会话收件箱；在下一次循环迭代中**原样**作为用户消息投递。不带参数时列出可用提示词。目前不做模板变量替换。

```text
/prompt review
/prompt explain
```

### `/plan [ACTION]`

显示运行时拥有的结构化任务计划。

| 用法 | 说明 |
|-------|-------------|
| `/plan` 或 `/plan show` | 显示当前计划、进度以及压缩保留的关键知识 |

**注意**：`/plan` 仅显示。模型没有计划工具。只有插件创建、推进、修订或结束计划时才有计划；没有插件时 `/plan` 报告没有计划。

```text
/plan
```

### `/skill [NAME|PAGE|PATTERN [PAGE]]`

手动浏览所有已安装 tap 智能体的技能。用列出的 `namespace/name` 开关另一命名空间的 tap 技能；这只加载指令。自动激活和启动预加载仍限所属范围。见[技能](../usage/15-skills.zh-cn.md)。

| 用法 | 说明 |
|-------|-------------|
| `/skill` | 列出所有技能（活动在前，再按字母），每页 15 个 |
| `/skill <name>` | 按列出名称开关技能。未知名称返回 `Skill not found`。 |
| `/skill <namespace>/<name>` | 以仅指令模式开关另一命名空间的 tap 技能。 |
| `/skill <page>` | 显示技能列表第 N 页 |
| `/skill *pattern*` | 按 glob 模式过滤技能 |
| `/skill *pattern* <page>` | 显示过滤列表第 N 页 |

```text
/skill
/skill 1
/skill *review*
/skill *review* 2
```

用列出的确切技能名开关，例如：

```text
/skill code-review
```

本例要求 `code-review` 出现在你的技能列表中。

### `/schedule [SUBCOMMAND] [ARGS]`

直接控制内置 `schedule` MCP 工具——安排消息在将来某时或下次空闲时作为用户消息注入。操作与 MCP 工具相同，但从聊天输入驱动。更广的用例见[定时任务](../use-cases/07-scheduled-tasks.zh-cn.md)。

| 用法 | 说明 |
|-------|-------------|
| `/schedule` 或 `/schedule list` | 列出所有待定条目及 ID、触发时间和倒计时 |
| `/schedule remove <id>` | 取消定时条目（别名：`rm`、`delete`、`del`） |
| `/schedule add message="<text>"` | 安排下次空闲时的一次性任务（默认 `when="idle"`） |
| `/schedule add when="<when>" message="<text>" [every="<interval>"] [description="<label>"]` | 安排新条目 |
| `/schedule edit <id> [when="..."] [message="..."] [every="..."] [description="..."]` | 更新现有条目（用 `every="none"` 清除重复） |
| `/schedule help` 或 `/schedule ?` | 显示内联用法 |
| `/schedule message="Check progress"` | `add` 的简写；起始的 `key=value` 即表示添加。 |

key=value 记号接受 shell 风格引号，多词值可用：`when="in 1h 30m"`、`message='hello world'`。支持的 `when` 格式：`idle`（下次空闲触发——没有运行中的 tap 或后台任务）、`now`（立即触发）、
相对（`in 5m`、`in 1h30m`、`in 90s`）、当天时刻（`15:30`、`3:30pm`、`9am`——已过则明天）或绝对（`2030-03-30 15:30`）。
`every` 接受 `idle`（每次空闲触发）或与相对 `when` 相同的时长语法（`10m`、`1h`、`1h30m`）。`add` 时 `when` 和 `every` 都省略时 `when` 默认 `idle`。

示例：

```text
/schedule add message="summarize what we just did"
/schedule add when="idle" message="run lint and report results"
/schedule add every="idle" message="remind me to commit"
/schedule add when="now" message="say the date" every="5m"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup reminder" every="1h" description="daily"
/schedule edit abc12345 when="in 1h"
/schedule remove abc12345
```

把 `abc12345` 换成 `/schedule list` 返回的 ID。定时回复为每个操作含 ID 或错误消息；条目存于当前进程/会话。

## 插件命令

插件连接时可注册斜杠命令。它们出现在 `/help` 的 `plugin` 部分和 ACP 客户端收到的命令列表中。与内置命令同名的插件命令优先。Octomind 把参数发给插件并显示它回应的文本；命令做什么由插件决定。

使用默认 Besydr 插件时，`/learning` 列出、显示和删除 Besydr 存储的经验，并管理它生成的规则和技能（`/learning evolution`）。Octomind 不再有内置 `/learning`。子命令及其效果由 Besydr 记录：[学习](https://besydr.com/docs/learning)。没有已连接插件时该命令不存在。

Besydr 还注册 `/board`，显示项目的共享看板：`/board` 列出看板，`/board <board>` 列出其条目（`page <n>` 翻页），`/board <board> <id>` 完整打印条目。

## 常见问题

- **为什么没有 `/learning`**？该命令由 Besydr 插件提供，只有 Besydr 连接到会话时才存在。见[学习](../usage/13-learning.zh-cn.md)。
- **为什么媒体还没发送**？附件排队到下一条用户消息；附加后发送文字。
- **为什么复制或 analyze 在远程失败**？剪贴板和回环访问属于 Octomind 主机。用你客户端的附件/剪贴板界面，或在本就打算上传日志时用 `/share`。
- **为什么 `/plan show` 不改变任务**？计划参数被忽略：该命令只显示运行时状态。
- **为什么按 Enter 插入了回复行而不是发送我自己的 `>` 文本？**`>` 菜单有匹配时，Enter 取高亮行。先按 Esc 关闭菜单，再按 Enter 发送。
- **为什么 `/reply` 没填进我编辑器的输入框**？只有 CLI 提示会预填。ACP 和 WebSocket 客户端把引用当数据接收并自行决定如何处理。

## 源码地图

清单：[commands.rs](../../src/session/chat/commands.rs)。分派和输出变体：
[commands/mod.rs](../../src/session/chat/session/commands/mod.rs)；各处理器在其旁。传输适配器：
[main_loop.rs](../../src/session/chat/session/main_loop.rs)、[acp/commands.rs](../../src/acp/commands.rs)、
[acp/agent.rs](../../src/acp/agent.rs)、[websocket/server.rs](../../src/websocket/server.rs)。

## 另请参阅

- [CLI 参考](01-cli-reference.zh-cn.md)
- [配置参考](03-config-reference.zh-cn.md)
- [环境变量](04-environment-variables.zh-cn.md)
- [学习指南](../usage/13-learning.zh-cn.md)
