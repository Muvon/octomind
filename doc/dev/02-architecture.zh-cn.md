# Octomind AI 智能体运行时的架构

这份面向贡献者的指南用来追踪一个请求在 Octomind 运行时中的路径：从 CLI 配置到会话、MCP 工具和插件。
它标出了改代码时必须保持的运行时边界。

## 入口点与会话初始化

`src/main.rs` 解析 clap 子命令并加载 `Config`，然后分派给 `src/commands/`。不带子命令的 `octomind` 使用
`run` 的默认参数。

| 模式 | 命令处理器 | 会话初始化 |
|------|-----------------|---------------|
| 交互式或管道 CLI | `src/commands/run.rs` | `src/session/chat/session/main_loop.rs` |
| WebSocket | `src/commands/server.rs` | `src/websocket/server.rs` |
| ACP stdio | `src/commands/acp.rs` | `src/acp/agent.rs` |
| 外部工作流 | `src/commands/workflow.rs` | 由 `src/workflow/proc.rs` 驱动的子进程 `octomind run --format jsonl` |

所有传输方式都在 `with_session_id` 内，把角色和一个 `SessionMode` 传给 `src/session/context.rs` 中的
`init_session_services`。调用方是 CLI 的 `init_session_runtime`（交互式和管道）、ACP 的 `new_session` 和
`load_session`（不是 `initialize`），以及 WebSocket 的绑定和从磁盘重新加载。按会话索引的状态应在那里添加，并在
`cleanup_session` 中释放，而不是放在某一个传输方式里。会话派生出的任务也必须进入 `with_session_id`。

MCP elicitation 是个例外：每种传输方式根据用户能如何回应来设置自己的应答方。交互式 CLI 在切换会话时会重新设置。
应答方的归属、路由和清理见 [MCP elicitation](03-mcp-server-development.zh-cn.md#elicitation)。

CLI 的 `run` 路径拥有 `octomind send` 的 IPC 监听器和已配置的 webhook 监听器。ACP 和 WebSocket
使用各自的传输通道，并为异步的定时和任务事件启动收件箱监视器。

用下面这些入口启动会话或选择传输方式（逐条单独运行）：

```bash
octomind login
octomind run --name architecture-notes
printf '%s\n' 'Explain the session initialization contract.' | octomind run --format jsonl
octomind acp
octomind server --host 127.0.0.1 --port 8080
```

`run` 接受一个角色/标签位置参数，而不是消息参数。管道输入的提示词来自 stdin；`--format plain`
和 `--format jsonl` 显式选择非交互输出。ACP 期望对端说它的 stdio 协议；WebSocket 命令监听客户端连接，
而不是读取终端里的提示词。工作流定义见[工作流](../usage/09-workflows.zh-cn.md)。

### 进程内托管的 ACP 与无人回复的运行

tap 运行或 `[[commands]]` 中的 ACP 条目会经过 `src/acp/driver.rs` 中的 `run_acp_command`。当子进程看到的环境
会完全相同时，它的 `open_peer` 使用 `src/acp/hosted.rs` 中的 `AcpCommand::parse` 和 `Agent::start`，
在另一个线程上经内存管道提供本二进制文件自身的 ACP 命令。遇到以下情况，同一个驱动会改为启动子进程：
另一个可执行文件、沙箱、`--resume-recent`、不同的工作目录、已被托管的智能体 ID，或同名的已连接 MCP
服务器启动设置冲突（`runs_with_other_launch`）。

托管的智能体共享进程，但不共享会话：它们使用会话本地的工具映射和 served-session 遥测。
不要让 ACP 在宿主进程里写进程级标志：`initialize` 会检查 `on_agent_thread()`，
`is_hosted()` 也能识别该线程之外的会话任务。托管智能体的诊断信息写入
`acp-debug.log`。托管智能体在发布模式下的 panic 会中止整个进程，它的 MCP 连接会一直保持打开，直到进程退出。

`src/session/prompt.rs` 中的 `no_reply_section` 为由 Octomind 驱动的智能体（包括托管和 tap 智能体）注入
`<delegated_run>`，为其他非交互或 JSONL 运行（包括工作流步骤）注入 `<autonomy>`。
交互式 CLI、WebSocket 和普通的 IDE ACP 会话两者都不注入。delegated 标志来自 `initialize` 中的 ACP
客户端身份，或来自 `is_hosted()`（见 `src/agent/inputs.rs` 中的 `is_delegated`）。
两段内容共用 `NO_REPLY_RULES`。这些规则应在运行时中修改，并在多个模型上测试，而不是写在 tap
提示词、技能或工作流步骤里；后者只应说明哪些操作需要明确批准，以及无法请求批准时各领域的默认做法。

## 配置与角色

`src/config/loading.rs` 中的 `Config::load` 选定配置路径，必要时升级该文件，然后合并其目录下的所有 TOML
文件。`config.toml` 最先加载，其次是按字母顺序排列的其他同级文件，最后是 `mcp-*.toml` 文件。
表做深度合并；表数组做拼接，每个 `name` 保留最后一个完整条目；标量数组替换之前的数组。之后是反序列化、
角色映射构建和校验。`OCTOMIND_CONFIG_PATH` 选择的是一个文件及其同级目录，而不是只加载单个文件。

`src/config/merge.rs` 中的 `Config::get_merged_config_for_role` 选出角色引用的服务器，或通过精确字符串
`auto_bind` 匹配到的服务器。角色的非空 `allowed_tools` 列表会过滤显式的 `server_refs`。对于经
`auto_bind` 加入的服务器，解析过程可能把 `"<server>:*"` 追加到该列表，但这不会绕过服务器自身的
`tools` 过滤器或全局 `[mcp].allowed_tools` 白名单。合并时要让全局过滤器保持独立。
当过滤器没有授予某服务器任何工具时就丢弃它；服务器的 `tools` 列表为空表示*全部*，而不是*没有*。

交互式 CLI 角色通常会叠加 `schedule` 和 `monitor`；管道、ACP 和 WebSocket 路径保持普通的角色合并。
当编写好的角色带有不可变的工具到服务器授权映射时，无论自动绑定、重新合并还是叠加，都不能扩大这些授权。

例如，把下面这个角色加到配置目录中的同级文件 `roles.toml` 里。替换同名条目时需要完整的角色定义；
名称按精确匹配。

```toml
[[roles]]
name = "architecture_reader"
system = "Explain the supplied architecture text. State what the text does not establish."
welcome = "Paste the source or question to inspect."

[roles.model]
max_tokens = 8192

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind config --validate
octomind run architecture_reader
```

### 模型用途

Octomind 为两种用途发起模型请求，由 `src/providers.rs` 中的 `ModelPurpose` 表示。该枚举仍有
`Supervisor` 变体，它是与 Octomind hub 之间约定的一部分；现在已经没有 octomind 代码发送它。

| 用途 | 配置归属 | 典型调用方 |
|---------|---------------------|-----------------|
| 主模型 | `[model]`，可由角色配置档和运行时名称覆盖 | 普通会话和工作流步骤请求 |
| 压缩 | `[compression.model]` | 对话压缩 |

完整的 `[model]` 配置档是继承的基线。角色和 `[compression.model]` 表是部分覆盖。两种用途的出厂默认值都是
`octohub:auto`，如上所示通过 `octomind login` 认证。`src/config/model.rs` 对照主配置档解析缺失的覆盖字段；
压缩的显式默认值来自 `config-templates/default.toml`。Besydr 之类的插件使用自己的模型设置。

## MCP 激活与工具路由

运行时路由以下内置服务器：

| 服务器 | 提供的工具 |
|--------|--------------|
| `core` | 代码模式（`code` 和目录搜索）；启用 attention 或 attention governance 时提供 `recall`；委派会话中提供 `context` |
| `orchestration` | `tap`、`schedule`、`monitor` |
| `runtime` | `mcp`、`skill`、`capability` 管理 |
| `local` | `<workdir>/.agents/tools/` 下的可执行项目工具 |

`initialize_servers_for_role_with_callback` 启动已配置的 stdio 和 HTTP 服务器并报告进度。
随后 `tool_map::initialize_tool_map` 把每个可见的工具名映射到它的服务器配置。一次调用经过
`execute_tool_call` 和 `try_execute_tool_call`；内置调用进入 `route_builtin_tool`，外部调用经
`mcp::server::execute_tool_call` 转发。

存在两份清单。`get_available_functions` 返回所有可调用的工具，用于路由和显示。
`get_model_functions` 返回发给模型的内容。开启 `[mcp] code_mode`（默认开启）时，发给模型的是内置工具，
以及在会话有外部工具时的 `code`。外部工具名在 `code` 的描述中形成目录。
当这份目录长于 `mcp_response_tokens_threshold` 个 token（默认 20000，`0` 表示不限制）时，
`src/mcp/code/mod.rs` 改为发送一份服务器列表，并添加 `search_tools` 工具；脚本也可以用 `help("server")` 查询某个服务器。
脚本发起的工具调用同样回到 `execute_tool_call`，因此护栏和 `tool.before` 检查对每一次都生效。

动态 MCP 服务器在运行时更新工具映射。有会话上下文时，它们的注册表按会话索引，执行检查会拒绝属于另一个会话的动态工具。
`<workdir>/.agents/tools/` 下的项目本地可执行工具使用合成的 `local` 服务器，并对照当前工作目录重新校验。

## 会话上下文与异步输入

`src/session/context.rs` 按会话 ID 索引收件箱、tap 运行状态、技能、定时任务、私有 tap 角色、动态 MCP
服务器和其他运行时服务。这样即使底层 MCP 连接是共享的，并发的 ACP 和 WebSocket 会话也不会共用逻辑队列。
配置一致时，`src/mcp/tool_map.rs` 中的 `target_tool_map` 可以共享进程级映射；托管会话和工具配置不同的会话使用自己的映射。

异步的外部输入以 `InboxMessage` 的形式进入 `src/session/inbox.rs`，带有类型化的来源，例如定时任务、
monitor、后台智能体/任务、tap 运行、技能、注入、webhook、护栏钩子或验证器。插件的备注走单独的路径，
并不都是收件箱消息。CLI 守护进程、ACP 和 WebSocket 循环清空队列，并为每个注入的回合运行同一套 AI 响应流水线。

对 CLI 守护进程，让第一条命令保持运行，再从另一个终端发送：

```bash
printf '%s\n' 'Wait for the next request.' | octomind run --name architecture-demo --daemon --format jsonl
```

```bash
octomind send --name architecture-demo 'Explain which session services are initialized.'
```

Unix IPC 套接字位于 `$XDG_RUNTIME_DIR/octomind` 或带 UID 后缀的系统临时目录；Windows 使用命名管道。
即使持久数据是共享的，它们也只在本机有效（`src/directories.rs`、`src/commands/send.rs`）。

### 用户回合与异步工具调用

一个回合先处理斜杠命令，然后对用户输入运行技能激活，之后提示词才到达护栏、管道、工作流和层。
CLI 的两个循环、ACP 的 `prompt`、WebSocket 的 `handle_user_message` 以及 `add_inbox_batch` 中的收件箱用户回合，
都要保留 `run_activation`。内联的 tap 能力也会激活技能。模型请求从
`src/session/chat/session/api_executor.rs` 看起；响应处理、工具循环和 `run_validators` 从
`src/session/chat/response.rs` 看起。

超过 `mcp.async_yield_seconds` 仍未结束的合格工具调用，可以作为后台任务继续（默认值 `0` 表示关闭此功能）。
让出控制权、移交、运行中回执和 `wait` 的逻辑由 `src/session/chat/response/async_calls.rs` 负责。
结果存放在 `src/session/background_jobs.rs`，并通过 `src/session/chat/response/tool_execution.rs` 中的
`add_late_tool_results` 重新进入对话记录。`src/providers.rs` 中的 `project_async_results`
为支持和不支持原生异步的提供商整理这些结果的形式。

### 输出方式

`src/session/output.rs` 中的输出 sink（事件的接收端）使用核心 `src/protocol.rs` 中的 `ServerMessage`，与
`server` feature 无关：

- `SilentSink` 丢弃结构化事件，因为 CLI 的渲染另行完成。
- `JsonlSink` 把每条服务器消息序列化为 stdout 上的一行。
- `WebSocketSink` 通过 channel 转发服务器消息。

ACP 把同样的内部事件转换为 ACP 的 `session/update` 通知和扩展元数据，而不是在 stdout 上序列化 WebSocket JSON。

## 持久化与压缩

每个会话使用一份只追加的 zstd 压缩 JSONL 日志，路径由 `src/session/logger.rs` 确定。
`src/session/persistence.rs` 重放摘要、消息、命令记录、压缩/恢复点和保留的知识。计划和定时任务模块
各自从同一份日志中恢复自己的快照。

压缩的编排入口是 `src/session/chat/conversation_compression/` 中的 `check_and_compress_conversation`。
自动压缩通常会等到上下文超过一个由 Octomind 自行调整的 token 水位（触发线）才执行。计划任务完成，或你发送新消息时提示词缓存已过期，
可能让它提前启动。冷却时间可以推迟一次压缩，但不会推迟到超出上下文上限。`/done` 用同一引擎，触发类型为 `CompressionTrigger::Done`。
一次成功的压缩会写入一个 `COMPRESSION_POINT`，保存新状态，保留有限数量的关键知识，通常还会为摘要遗漏的内容保留一份无损归档。
PACT 是由 `compression.attention.enabled` 或 `compression.attention.governance.enabled`（后者默认开启）开启的压缩模式。
在 `conversation_compression/apply.rs` 中，如果归档校验失败，可选的 PACT 压缩会中止；强制压缩在存储故障后可以继续，
但该轮无法精确召回。

在上面的交互式 `architecture-notes` 会话中，完成任务后压缩对话，然后退出：

```text
/done
/exit
```

```bash
octomind run --resume architecture-notes
```

`/done` 既有 CLI/ACP 的提示词拦截，也有供 ACP 扩展和 WebSocket 命令消息使用的共享命令处理器。
面向用户的行为见[压缩](../usage/08-compression.zh-cn.md)。

### 插件与可观测性

监督和学习不属于 octomind。插件是一个独立的程序，octomind 向它发送事件（会话开始、每条提示词、工具调用前后、
回合结束），并应用它的答复；宿主代码在 `src/plugins/`，配置条目在 `src/config/plugins.rs`。新配置里列出一个插件
Besydr。octomind 从旧的内置监督器中保留的部分是 `src/session/accounting/`、`src/session/self_report.rs`、
`src/session/recite.rs`、`src/session/notice.rs`、`src/session/repeat_guard.rs`、`src/mcp/tool_shape.rs`、
`src/acp/handback.rs` 和 `src/plugins/workdir.rs`。面向用户的部分见 [Besydr 插件](../usage/14-supervisor.zh-cn.md)和
[学习](../usage/13-learning.zh-cn.md)。

Octomind 保留了 `max_identical_rounds` 硬性停止、护栏、压缩和计划状态（用 `/plan` 查看）。
不要从一个可观测性输出渠道的内容推断另一个的内容：

- **记账：** `src/session/accounting/` 记录插件和后台压缩任务代表会话产生的花费，显示在 `/info` 和成本记录的
  `supervisor_accounting` 部分中。
- **持久化：** `src/session/mod.rs` 中的 `SessionInfo` 是持久化的会话记录。只有必须在重启后保留的指标才加在那里；
  使用 `#[serde(default)]` 并覆盖恢复场景。临时状态可以继续按会话索引。
- **遥测：** `src/telemetry.rs` 中的 `Event` 定义匿名的传输 schema。用 `record_count` 配固定的
  `Count` 变体，不要用来自用户配置的字符串。`SessionScope::Served` 行在 `record_session` 中取其任务本地会话的
  计数；`Process` 行取其余部分。新增传输字段时，检查发送方，以及
  `../octomind-api/app/src/Telemetry/EventModel.php` 中接收方的字段白名单。审查 CLI 退出和会话切换、ACP
  断开连接、WebSocket 关闭、服务器的退出和停机，以及工作流遥测（`record_workflow`）。
  panic 钩子把一行错误写入 `telemetry-crashes.jsonl`，其中 `error_kind = "panic"`，`location` 只含源码位置，
  留待下次运行发送；绝不要在里面记录用户路径。

```text
/info
```

## 故障排查与错误边界

- 命令层和初始化层使用带上下文错误信息的 `anyhow::Result`。
- MCP 参数和工具失败返回 `Ok(McpToolResult::error(...))`，让模型收到一个可恢复的工具错误。
- 中央路由/取消可能返回硬性的 `Err`，由响应流水线在传输边界上呈现。
- ACP 把 stdout 和 stderr 留给协议流量；tracing 和结构化协议错误写入 Octomind 日志目录下的文件。

工具缺失时，检查角色的 `server_refs`、确切的 `auto_bind` 标签和 `allowed_tools`，再检查
`src/mcp/tool_map.rs` 中的映射。在会话内部，先运行：

```text
/mcp
/loglevel debug
```

添加会话状态时，动手修改前先找出所有初始化和清理路径：

```bash
rg -n 'init_session_services|cleanup_session' src/session src/acp src/websocket
```

## 源码布局

```text
src/
  main.rs                         CLI parsing and subcommand dispatch
  commands/                       run, login, server, acp, tap, send, workflow
  config/                         TOML loading, merge, validation, migrations, roles
  agent/                          tap registry, manifests, capabilities, dependencies
  acp/                            ACP stdio agent and extension commands
  protocol.rs                     shared JSONL, WebSocket and ACP event frames
  websocket/                      WebSocket transport and server
  engine/                         outside coding programs that can run a WebSocket session
  workflow/                       external workflow schema, validation, execution
  mcp/
    mod.rs                        initialization and builtin/external tool routing
    tool_map.rs                   process and per-session tool-to-server maps
    process.rs                    external process state and notification bridges
    server.rs                     stdio and HTTP MCP clients
    core/                         recall and local project tools
    code/                         code mode and catalog search
    orchestration/                tap, schedule, monitor
    runtime/                      mcp, skill, capability management
    oauth/                        OAuth discovery, PKCE, callback, token storage
  session/
    context.rs                    session-keyed service registries
    persistence.rs                session replay and listing
    logger.rs                     compressed JSONL event log
    inbox.rs                      injected-message queue and source labels
    inject_listener.rs            octomind send IPC endpoint
    webhook_listener.rs           HTTP POST → script → inbox
    output.rs                     silent, JSONL, and WebSocket sinks
    chat/
      response.rs                 response and tool-call processing
      conversation_compression/   compression gate, summary, archive, knowledge
      session/                     setup, loops, commands, API preparation/execution
  plugins/                        plugin host: protocol, transports, install, per-session state
  sandbox/                        Linux Landlock and macOS Seatbelt policies
  logging/                        CLI/ACP/WebSocket tracing and ACP error sink
  providers.rs                    octolib adapter and model-purpose tagging
  directories.rs                 data, config, session, log, and runtime paths
```

测试一般放在同级的 `*_tests.rs` 文件中，并用显式的 `#[path = "..."]` 模块声明挂接。

## 主要依赖

- `octolib`：提供商实现、模型元数据和本地嵌入
- `rmcp`：MCP 客户端和协议类型
- `agent-client-protocol`：ACP 类型和 stdio 连接循环
- `tokio`：异步运行时、任务、进程、网络和 channel
- `clap`：CLI 解析
- `serde`、`serde_json` 和 `toml`：配置和协议序列化
- `hyper`：webhook HTTP 服务器
- `tokio-tungstenite`：WebSocket 传输
- `crossterm`：交互式终端输入框（原始按键、bracketed paste、实时行重绘）

## 另请参阅

- [从源码构建](01-building-from-source.zh-cn.md)
- [MCP 服务器开发](03-mcp-server-development.zh-cn.md)
- [添加引擎](06-adding-an-engine.zh-cn.md)
- [配置参考](../reference/03-config-reference.zh-cn.md)
- [ACP 集成](../integration/02-acp-protocol.zh-cn.md)
- [WebSocket 服务器](../integration/01-websocket-server.zh-cn.md)
