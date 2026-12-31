# 供远程 AI 智能体会话使用的 WebSocket 服务器

你可以使用 Octomind 的 WebSocket 服务器，让网页客户端、机器人和自动化工具通过 JSON 帧来运行远程 AI 智能体会话。本指南涵盖服务器的设置、客户端示例和故障排查。

## 快速上手

```bash
# Start server
octomind server --host 127.0.0.1 --port 8080

# Connect with websocat
websocat ws://127.0.0.1:8080
```

连接建立时，服务器会发送一个欢迎性质的 `status` 帧。请先创建或恢复你的会话，等到收到它的会话状态之后，再发送提示词。在 `websocat` 里，把下面这些 JSON 对象一行一个地输入：

```json
{"type":"session","request_id":"create-1","session_id":"my-session"}
```

在收到 `Session created: my-session` 或 `Session resumed: my-session` 之后：

```json
{"type":"message","request_id":"message-1","session_id":"my-session","content":"Explain src/main.rs"}
```

`session` 帧会让会话就绪，并启动负责投递定时结果和委派结果的后台任务。`message` 和 `command` 也可以直接加载已经存在的会话，但它们永远不会创建一个原本不存在的会话。

## 启动服务器

```bash
octomind server --host 127.0.0.1 --port 8080 --sandbox
```

| 参数 | 默认值 | 说明 |
|------|---------|-------------|
| `TAG` | `default`（`assistant`） | 智能体名称（例如 `developer`）或本地角色名 |
| `--host` | `127.0.0.1` | 绑定地址 |
| `--port`、`-p` | `8080` | 端口。设为 `0` 会挑一个空闲端口；启动时打印的 `WebSocket server started on ws://<addr>` 这一行会给出实际绑定的地址 |
| `--sandbox` | 配置项 `sandbox`（`false`） | 把文件系统写入限制在当前工作目录和少数其他路径内，例如 `~/.local/share`、`~/.npm` 和临时文件夹 |
| `--allow-origin` | 无 | 允许连接的浏览器来源。可以重复指定 |

| 环境变量 | 说明 |
|-------------|-------------|
| `OCTOMIND_SERVER_TOKEN` | 每次握手都必须以 `Authorization: Bearer <token>` 出示的共享密钥；不设置则不做认证。它只能通过环境变量提供，因此永远不会出现在 `ps` 里 |
| `OCTOMIND_MEDIA_ROOT` | 读取 `message` 附件的位置（默认 `/home/octo/.octomind/media`） |

在 Unix 上，请先确认运行中的进程是 Octomind 0.80.2 或更高版本，因为更老的版本收到 SIGHUP 可能会终止。确认之后，在保存好配置的情况下向服务器进程发送 `kill -HUP <pid>`。连接会保持打开，正在进行中的回合继续使用它原来的配置，新会话和之后的回合则使用已接受的改动。监听地址、允许的来源和连接令牌仍然需要重启才能生效。参见[配置重新加载](../usage/03-configuration.zh-cn.md#重新加载正在运行的进程unix)。

## 认证

如果某个嵌入方为自己启动这个服务器（例如桌面应用或编辑器），应当把 `OCTOMIND_SERVER_TOKEN` 设置为一个每次运行都重新生成的随机密钥，并在每个连接上发送它：

```bash
OCTOMIND_SERVER_TOKEN="$(openssl rand -hex 16)" octomind server --port 0
```

```
GET / HTTP/1.1
Authorization: Bearer <OCTOMIND_SERVER_TOKEN>
```

没有携带正确令牌的握手，会在发送欢迎帧之前以 `HTTP 401` 被拒绝。下面讲的 `Origin` 检查在它之前执行：如果某个浏览器页面的来源不在 `--allow-origin` 里，那么无论它发送什么，都会以 `403` 被拒绝；而即使来源已经在允许列表里，它仍然需要提供令牌，否则会得到 `401`。

## 浏览器来源

服务器在握手时检查浏览器来源，因为仅监听环回地址并不能阻止你浏览器里的网页连接上来。一旦连接被接受，它就可以使用配置好的工具，也可以读取会话的回复。

因此，只要某次握手带有一个没有列在 `--allow-origin` 里的 `Origin` 请求头，服务器就会在发送欢迎帧之前以 `HTTP 403` 拒绝它：

```bash
octomind server --allow-origin http://localhost:3000 --allow-origin https://dashboard.example.com
```

来源按照浏览器发送的原样做精确匹配（协议、主机和端口；末尾不带斜杠）。原生客户端（例如 `websocat`、下面的 Python 示例，以及没有配置 Origin 请求头的客户端）不会发送 `Origin` 请求头，因此不需要任何配置就能连接。

## 每个进程只有一个主体

服务器没有“用户”这个概念。一个进程只服务于一个身份：配置、MCP 服务器进程和 OAuth 令牌都是进程级全局的，由所有会话共享，所以任何会话发出的工具调用使用的都是同一套凭据。`session_id` 只是一个名字，并不是密码：任何连接都可以恢复任何会话。

如果要为多个用户提供服务，请为每个用户单独运行一个进程，并给每个进程设置不同的 `OCTOMIND_DATA_DIR`。这样在所有受支持的平台上，各进程的配置、OAuth 状态、会话、日志和缓存都是分开的。媒体文件使用另一个根目录，所以当多个进程共用一台主机时，也要设置 `OCTOMIND_MEDIA_ROOT`。需要文件系统隔离时，请使用不同的操作系统身份或容器，因为运行时套接字目录是按操作系统用户区分的，而不是按 `OCTOMIND_DATA_DIR` 区分。

```bash
OCTOMIND_DATA_DIR="$HOME/.octomind-alice" OCTOMIND_MEDIA_ROOT="$HOME/.octomind-alice/media" \
  octomind server --port 8081
```

## 日志

日志写到 `OCTOMIND_DATA_DIR` 下的 `logs/websocket-debug.log`。如果没有覆盖数据目录，数据根目录在 macOS/Linux 上是 `~/.local/share/octomind`，在 Windows 上是 `%LOCALAPPDATA%/octomind`。这个文件在启动时打开。配置项 `log_level` 默认为 `"info"`；`RUST_LOG` 会覆盖 tracing 过滤器。目前 tracing 过滤器会把无法识别的值（包括配置里的 `"none"`）当作 `info` 处理；如果想关闭 tracing，请使用 `RUST_LOG=off`。

```bash
RUST_LOG=debug octomind server
```

如果想持久地开启调试日志，请在数据根目录下的 `config/config.toml` 里设置下面这个顶层键：

```toml
log_level = "debug"
```

## 协议

通信使用 WebSocket 上的 JSON 消息。

### 客户端到服务器

**创建会话**（自动命名）：

```json
{
  "type": "session",
  "request_id": "req-003"
}
```

**创建会话**（指定名称或恢复）：

```json
{
  "type": "session",
  "request_id": "req-004",
  "session_id": "my-session",
  "cwd": "/home/me/projects/app",
  "role": "developer",
  "capabilities": ["elicitation_v1"]
}
```

`session_id` 是可选的，省略它会创建一个自动命名的会话。如果你给出了名字，而数据目录下存在 `sessions/<session_id>.jsonl.zst` 这个磁盘上的会话，服务器就恢复它，否则就用这个名字新建一个会话。`status` 回复能区分这两种情况：`"Session created: <id>"` 和 `"Session resumed: <id>"`（一条 `session` 消息永远不会发起 AI 调用）。

`cwd` 是可选的：它是会话运行所在的、一个已经存在的绝对目录。octomind 从工作目录解析的所有内容都跟着它走，包括 `AGENTS.md`、`.agents/`（护栏、技能、工具），以及 MCP 服务器用来划分自身状态范围的项目 id。它不会随会话一起保存，所以每次绑定都要发送。一个服务器可以同时承载位于许多不同目录的会话；使用 `--sandbox` 时，写入仍然限制在服务器自己的启动目录之内（外加通常的数据和临时路径），因此请把会话目录放在它下面。

`role` 是可选的：它是一个智能体标签或角色名，让**由这次绑定创建**的会话以它来运行，而不使用服务器的角色。这个标签只为这个会话解析（并启动它的 MCP 服务器），并且固定在该会话上，之后恢复时仍然保留。对于恢复出来的会话，无论绑定时写了什么，它都保留原来运行所用的角色；要切换请使用 `role` 命令。如果某个角色解析失败，会返回一个 `error`，并且什么都不会创建。

`engine` 是可选的：它指定服务器所在机器上的另一个编程程序（例如 `claude`），由它来运行**由这次绑定创建**的会话。参见[外部引擎](#外部引擎)。

`resume` 是可选的：当一个客户端原本在读取这个会话的输出、后来丢失了连接时，可以发送 `{"stream": "<id>", "after": <stream_seq>}`。参见[流位置与恢复](#流位置与恢复)。

`max_cost` 为可选项：按美元计的花费上限，须大于 `0`，对每个回合单独生效。超过上限后，回合在下一次模型请求之前停止，其 `cost` 帧带有 `end_reason`。下一条 `message` 以新的额度得到回复。在该会话中它取代 `max_request_spending_threshold`。每次绑定都要发送：不带它的绑定会取消上限。已经在进行的请求（包括委派代理的运行）不会被中断。

`skills` 为可选项：从第一条消息起就启用的技能名称。用相同名称再次绑定会保持启用。无法加载的名称会使绑定以 `Skill <name> not found` 被拒绝。

附加到正在运行的回合上的绑定不会改变 `max_cost` 和技能。由外部程序执行的会话（`engine` 字段）拒绝这两个字段。

`capabilities` 是可选的：它列出这个客户端实现了哪些功能。每次绑定都要发送。

- `elicitation_v1`：客户端负责回答 MCP 服务器提出的问题（见下面的 [MCP 征询](#mcp-征询)）。没有这项能力时，会话会拒绝这些问题。它归当前拥有会话输出的那个连接所有。
- `commands_v1`：绑定的确认帧会在 `commands` 里列出这个会话能够运行的斜杠命令（见下文）。

带有 `resume` 的绑定会接管会话的输出：从那时起，会话产生的每一个帧都发到这个连接上，包括另一个连接发起的那个回合的剩余部分。不带 `resume` 的绑定只有在没有任何存活连接拥有输出时（原所有者已经断开）才会接管；否则输出留在原处，直到这个连接发送了 `message` 或 `command`，之后它读取自己这个回合的输出。

**Cancel**：停止该会话正在运行的回合：

```json
{"type": "cancel", "request_id": "req-005", "session_id": "my-session"}
```

在某个回合运行期间，服务器会读取任何连接上发来的 `cancel` 帧，并立即确认它。这个回合会像按下 Ctrl+C 那样停止，并以它通常的 `cost` 帧结束，该帧带有 `"cancelled": true`（不会发送 `error` 帧）。它同样能停止会话自己发起的回合（定时任务或委派结果触发的回合）。当没有回合在运行时，确认帧就是唯一的回复。

**Close**：把一个会话从服务器内存中卸载：

```json
{"type": "close", "request_id": "req-006", "session_id": "my-session"}
```

**Elicitation response**：回答 MCP 服务器提出的问题（见 [MCP 征询](#mcp-征询)）：

```json
{"type": "elicitation_response", "request_id": "req-007", "session_id": "my-session", "id": "e1", "result": {"action": "accept", "content": {"size": "L"}}}
```

长期运行的服务器会把每一个绑定过的会话都保留在内存里。`close` 会丢弃该会话以及它的全部会话级状态（包括它的定时任务和后台工作），并回复一个 `status`，其中的 `data` 是 `{"command_type": "close", "was_loaded": true|false}`。会话日志仍然保留在磁盘上，所以之后的 `session` 绑定可以恢复它。当会话正在运行某个回合时，这个请求会以忙碌 `error` 被拒绝。

`message` 和 `command` 帧要求会话已经建立。如果发送时指定的 `session_id` 既不在内存里、也不在磁盘上，会返回：

```json
{
  "type": "error",
  "message": "Session not found: my-session. Send a \"session\" message first to create or resume a session."
}
```

服务器永远不会因为收到 `message` 或 `command` 帧而自动创建会话。

**Message**：发送用户输入：

```json
{
  "type": "message",
  "request_id": "req-001",
  "session_id": "my-session",
  "content": "Explain the auth module"
}
```

**命令消息**：执行会话命令：

```json
{
  "type": "command",
  "request_id": "req-002",
  "session_id": "my-session",
  "command": "mcp",
  "args": ["list"]
}
```

`request_id` 在每个客户端帧上都是可选的。如果提供了，服务器会在即时返回的 `ack` 帧和校验错误里原样回显它，这样客户端不必只靠顺序，就能把输入和它被接受或拒绝的结果对应起来。

**带附件的消息**：媒体文件通过带外方式上传，消息里只用一个不透明的 ID 引用它：

```json
{
  "type": "message",
  "session_id": "my-session",
  "content": "What is wrong with this screenshot?",
  "attachments": [
    {"id": "AbCdEf0123456789GhIjKlMn", "kind": "image", "media_type": "image/png", "name": "screenshot.png", "size": 1234}
  ]
}
```

`attachments` 是可选的。只要至少有一个附件，`content` 就可以为空。`kind` 的取值是 `image`、`video` 或 `audio`。`id` 必须恰好是 24 个 ASCII 字母数字字符，并且永远不会被当作路径解释：服务器在媒体根目录（`OCTOMIND_MEDIA_ROOT`，默认 `/home/octo/.octomind/media`）里查找名字以 `<id>.` 开头的文件。写入方必须把文件保存为 `<id>.<ext>`，扩展名是必需的，一方面因为识别格式需要它，另一方面让文件在文件界面里仍然可以浏览；而且匹配的文件必须恰好只有一个，没有匹配或匹配到多个都会报错。该文件必须是普通文件（符号链接会被拒绝）。在打开任何文件之前，服务器会检查会话使用的模型是否支持所请求的模态（`image` 需要视觉能力，`video` 需要视频能力），如果不支持，就用一个 `error` 帧拒绝整条消息。`audio` 附件目前只校验是否可读，暂时还不会转发给模型。

要准备图片示例，请在当前目录放一个名为 `screenshot.png` 的实际 PNG 文件，然后使用一个由你控制的媒体根目录启动服务器（上面 JSON 里的 `size` 只是示意性的元数据，服务器读取的是实际文件）：

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/AbCdEf0123456789GhIjKlMn.png"
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" octomind server
```

`command` 是斜杠命令的名字，**不带**开头的 `/`（完整列表见[会话命令](../reference/02-session-commands.zh-cn.md)）。`args` 是可选的。命令通道只接受能识别的命令：未知命令会返回一个 `error` 帧，它**不会**被当作给 AI 的自由文本输入。要发自由文本请使用 `message` 帧。

`done` 命令（`/done`）会压缩对话，并回复一个带数据的 `status` 帧（`"Conversation compressed"` 或 `"Nothing to compress"`）。如果带有参数，它随后会把这些参数拼接起来的文本当作一条后续的用户消息来处理：

```json
{"type":"command","session_id":"my-session","command":"done","args":["Summarize the remaining work"]}
```

**Observe**：把这个连接变成服务器上所有会话的只读观察者（见[观察者连接](#观察者连接)）：

```json
{"type": "observe", "sessions": [{"session_id": "my-session", "stream": "3f9a0c6e2b7d41e8a5c09d6f1b2e7a34", "after": 41}]}
```

`sessions` 是可选的：每个会话一个标记，说明之前某个观察者连接读到了哪里。`observe` 得到的回复是 `observing` 帧，而不是 `ack`。

### 并发

一个连接一次只处理一个客户端帧；在某一帧运行期间发来的帧会排队等待，之后按顺序执行。例外是 `cancel`、`run_log`、`elicitation_response`、`oauth_response` 和 `oauth_start`：它们全部会立即处理，即使有另一个帧正在运行。`run_log` 不会获取父会话的锁。跨连接时，当一个会话正在处理另一个请求或收件箱工作时，按会话划分的锁会拒绝新的 `message` 或 `command`：

```json
{
  "type": "error",
  "message": "Session 'my-session' is busy processing another request. Please wait.",
  "request_id": "req-001"
}
```

这个忙碌错误会回显被拒绝帧的 `request_id`（如果那一帧本来就没带，则省略）。

如果整个服务器正在处理的请求太多（见[传输层限制](#传输层限制)），错误消息会是 `WebSocket server is busy processing another request. Please wait.`，并带有 `"code": "server_busy"`。被拒绝的帧没有执行，请稍后重新发送。

请在发送下一个请求之前等待当前请求完成。AI 回合以 `cost` 结束，失败的回合（会先收到一个 `error` 帧）或被停止的回合也一样；命令则以带 `data` 的 `status` 或者一个 `error` 结束。带参数的 `done` 会先发送它的命令状态，然后才开始后续的 AI 回合，所以还要等那个回合的 `cost`。如果一条 `message` 在回合开始之前就被拒绝（会话未知或忙碌、附件无法读取），它以一个携带其 `request_id` 的 `error` 结束，并且没有 cost 帧。要在不同会话上并发工作，请使用不同的连接。

回合并不依赖于发起它的那个连接。即使那个客户端断开了，回合仍然继续运行，它产生的帧会保留下来，等会话下一次被绑定时交付（见[流位置与恢复](#流位置与恢复)）；在回合结束之前，发给该会话的其他帧都会得到忙碌错误。同一时间只有一个连接拥有某个会话的输出：也就是发起当前回合的 `message` 或 `command` 所在的连接，除非之后有某个绑定把它接管了（见上文的 `resume`）。后台回合（定时任务、委派结果）会以流的形式发给这个所有者；当没有任何连接拥有输出时，这些帧只是先保留起来。

### 服务器到客户端

服务器在分派一个通过校验的 JSON 帧之前，会先发送一个通用的 `ack`，但有下面几个例外：`session` 要等绑定成功或失败之后才确认，这样它的确认帧能报告流位置；`observe` 得到的是 `observing`；`oauth_response` 和 `oauth_start` 会立即处理，不发送通用的 `ack`。要注意，`ack` 只表示已经收到，并不表示执行成功：

```json
{
  "type": "ack",
  "request_id": "req-001",
  "message_type": "message",
  "session_id": "my-session",
  "status": "received"
}
```

如果输入里没有带 `request_id` 和 `session_id`，确认帧里也会省略它们。格式错误的 JSON 和校验失败不会产生 `ack`，而是产生一个 `error` 帧；例外是已经解码出来的 `run_log` 请求，它的校验失败使用带 `error` 字段的 `run_log` 回复。如果一个已解码的帧没有通过协议校验，它的错误会回显 `request_id`。`message` 帧的错误同样会回显它；而某些命令错误（包括未知命令错误）会省略它。回复流里不回显请求 ID；但是结束一个 `message` 回合的 `cost` 帧会带上它（见下面的费用统计）。

`session` 帧的 `ack` 还额外带有 `capabilities`，其他确认帧里没有这一项：

- `message_attachments_v1`：`message` 帧可以包含 `attachments`。
- `session_control_v1`：服务器接受 `cancel` 和 `close` 帧以及绑定时的 `role`，并在结束某个回合的 cost 帧上回显该请求的 `request_id`。
- `run_events_v1`：被委派的 `tap` 运行有自己独立的实时事件流，并支持 `run_log` 重放。
- `stream_resume_v1`：会话输出带有 `stream_seq`，并且绑定时可以使用 `resume`（见下文）。
- `elicitation_v1`：MCP 服务器可以在工具调用进行中向用户要求输入（见下文）。客户端通过在 `session` 绑定里列出 `"capabilities": ["elicitation_v1"]` 来选择启用；没有它时，会话会拒绝每一个征询。
- `commands_v1`：在 `session` 绑定里列出它的客户端，会在该绑定的确认帧上得到 `commands`，也就是这个会话能运行的斜杠命令，按 `/help` 的顺序排列，每一项是 `{"name", "description", "hint"?}`。`name` 不带开头的 `/`，它就是 `command` 帧里要填的内容（自定义命令列为 `run <name>`）。`hint` 说明参数的形式，例如 `[provider:model]`，只有当命令不接受任何参数时才没有这一项。作用于命令行界面自身终端的命令（`copy`、`reply`、`clear`、`new`、`image`、`video`、`analyze`、`exit`）不会列出。这个列表取决于会话运行所用的配置，所以请从每一次绑定的确认帧里读取它。没有这项能力时，确认帧里没有 `commands`。
- `observe_v1`：服务器接受 `observe` 帧，并把那个连接变成只读观察者（见[观察者连接](#观察者连接)）。它在 `observing` 帧里同样会列出。
- `engine_<id>_v1`：这台机器上每安装一个[外部引擎](#外部引擎)就有一项，例如 `engine_claude_v1`。它在 `observing` 帧里同样会列出。

```json
{"type":"ack","message_type":"session","session_id":"my-session","status":"received","capabilities":["…","commands_v1"],"commands":[{"name":"help","description":"Show this help message"},{"name":"model","description":"View or change current AI model","hint":"[provider:model]"}],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":0}
```

#### 提供商重试

当某个模型请求失败、回合正在等待重试时，`retry` 帧用来指明是哪个请求失败了。`purpose` 是 `main` 或 `compression`（压缩判断和摘要）。`provider` 和 `model` 标识 Octomind 发出的请求；像 `octohub:auto` 这样的路由别名由上游解析。`attempt` 是重试次数，从 1 开始计数，`max_retries` 不包括最初那次请求。`reason` 是一个简短的原因，例如 `HTTP 503`、`connection error`，或者笼统的 `request failed`；其中不包含响应体或凭据。客户端可以直接显示 `message`。收到重试帧并不表示回合结束。

```json
{"type":"retry","purpose":"compression","provider":"octohub","model":"auto","attempt":1,"max_retries":1,"delay_ms":30000,"reason":"request failed","message":"Model request failed [compression, octohub:auto] (request failed) — retrying in 30s, retry 1/1","session_id":"my-session","stream_seq":7}
```

#### 流位置与恢复

加载在服务器进程里的每个会话都拥有一个输出**流**，它用一个不透明的十六进制 id 标识；当进程重启，或者会话被关闭后重新加载时，这个 id 会改变。会话产生的每一个帧（`assistant`、`thinking`、`tool_use`、`tool_result`、`cost`、`status`、`error`、`mcp_notification`、`skill`、`evolution`、`injected`、`retry`、`elicitation`）都带有一个顶层的 `stream_seq`：在每个流内按 1、2、3 …… 递增，中间没有空缺，没有任何连接绑定时产生的帧也一样编号。只用来回答某个连接上某一个客户端帧的那些帧则不带编号，包括 `ack`、`run_log`、绑定自己的 `status`、`close` 的回复，以及在回合开始之前就拒绝某一帧的错误（忙碌、`Session not found`、附件有问题、`Internal error`、格式错误或无效的输入）。`run_event` 则保留它自己按运行划分的 `seq`。

```json
{"type":"assistant","content":"The auth module validates credentials.","session_id":"my-session","stream_seq":7}
```

绑定成功时，确认帧会报告这个流以及目前分配到的最大 `stream_seq`（如果还没有则为 0）：

```json
{"type":"ack","request_id":"bind-2","message_type":"session","session_id":"my-session","status":"received","capabilities":["message_attachments_v1","session_control_v1","run_events_v1","stream_resume_v1","elicitation_v1","commands_v1","observe_v1"],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":7,"resumed":true}
```

绑定失败时，确认帧不带 `stream` 或 `stream_seq`。服务器保留每个流里最新的帧，每个流最多 2 MiB、4096 个帧（超出时先丢弃最旧的；最新的那一帧无论多大都一定保留）。丢失连接的客户端带上 `"resume": {"stream": "<id>", "after": <last stream_seq it received>}` 重新绑定。当流匹配、该位置之后的每一帧都还保留着、并且这些帧能放进一次重放（8 MiB、4096 个帧，即连接出站限制的一半，因此单个超过这个大小的保留帧永远不会被重放）时，确认帧带有 `"resumed": true`，紧接着立即发送这些帧，顺序和内容与第一次发送时逐字节一致，它们排在绑定的 `status` 和任何新帧之前；之后流继续实时发送，包括正在运行中的那个回合的剩余部分。否则确认帧带有 `"resumed": false`，什么都不重放，客户端应当从自己的存储里重新加载状态。只有当绑定时请求了恢复，确认帧里才会出现 `resumed`。

一个成功的 AI 回合以一个帧**流**的形式到达：零个或多个 `thinking`、`tool_use`、`tool_result` 和 `assistant` 帧，最后以一个标记回合结束的 `cost` 帧收尾。

一次 `code` 调用（代码模式，见 [MCP 工具](../usage/07-mcp-tools.zh-cn.md#从脚本调用外部工具code-工具)）之后，它的脚本每发起一次工具调用，就会跟着一个 `tool_use` 帧和一个 `tool_result` 帧，分别在这次调用开始和结束时发送。它们的 `tool_id` 是 `<code tool_id>:<n>`，其中 `n` 按脚本启动这些调用的顺序计数。

**助手回复：**

```json
{
  "type": "assistant",
  "content": "The auth module validates credentials and creates sessions.",
  "session_id": "my-session"
}
```

`step` 是助手帧上的一个可选字段，由外部工作流的 JSONL 输出使用；普通的 WebSocket 会话回复会省略它。

**思考内容**（支持扩展思考的模型）：

```json
{
  "type": "thinking",
  "content": "I will inspect the available tools first.",
  "session_id": "my-session"
}
```

**被委派的智能体运行（`run_events_v1`）：**

用一个 `session` 帧绑定父会话之后，绑定到它的每一个连接都会收到 `tap(action="run")` 智能体的 `run_event` 帧。这些帧产生后立即到达，无论是在父回合进行中还是两个回合之间，也包括在带 `pending_work: true` 的 `cost` 之后。客户端断开并不会停止记录；重新连接、绑定，然后请求重放即可。tap 子智能体的思考、文本和工具不再作为普通的父级 `thinking`、`assistant`、`tool_use` 或 `tool_result` 帧到达。父智能体自己的输出，以及子智能体最终通过收件箱交回的结果，仍然保持原来的格式。命令行、JSONL 和 ACP 的 tap 输出没有变化。

```json
{"type":"run_event","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","seq":17,"event":{"kind":"assistant","content":"Checking the implementation…"}}
```

`seq` 对每个运行 ID 从 1 开始，每发出一个事件就加一。恢复同一个运行 ID 时会延续它原来的序号。`event` 是下面这几种形状之一：

```json
{"kind":"prompt","content":"Review the implementation"}
{"kind":"assistant","content":"Response chunk"}
{"kind":"thinking","content":"Reasoning chunk"}
{"kind":"tool_use","tool":"read","tool_id":"call-1","params":{"path":"src/main.rs"}}
{"kind":"tool_result","tool_id":"call-1","content":"File contents","success":true}
{"kind":"usage","cost":0.12,"input_tokens":1200,"output_tokens":300}
{"kind":"status","status":"running"}
{"kind":"status","status":"failed","error":"Failure details"}
```

状态在启动时是 `running`，结束时是 `done`、`failed` 或 `cancelled`。`error` 是可选的。提示词事件包含在初次运行和每次恢复的回合里发给子智能体的任务。工具结果只包含终态的更新。用量反映子智能体累计的 `octomind.usage` 元数据。无法映射为运行事件的更新会记入日志并跳过；它不会让运行停止，也不会阻止之后的事件继续流出。

请求重放时不需要等父回合结束：

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","request_id":"log-1"}
```

一个有效的请求先收到通常的 `ack`，然后收到：

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","status":"running","source":"live","seq":3,"truncated":false,"events":[{"kind":"status","status":"running"},{"kind":"prompt","content":"Review the implementation"},{"kind":"assistant","content":"Checking…"}],"request_id":"log-1"}
```

当这个运行在该父会话的注册表里仍然处于运行中时，`source` 是 `live`。快照里连续的 assistant 或 thinking 分块会合并在一起。每个运行的缓冲区上限是 4 MiB 内容或 4096 个事件；必要时丢弃最旧的事件，并把 `truncated` 置为 `true`。终态事件会释放这个实时缓冲区。恢复运行时，会为那个回合开启一个全新的缓冲区。

实时快照和它的 `seq` 是与事件发出过程原子性地一起捕获的。在重放请求尚未返回时，请把该运行新到达的 `run_event` 帧先缓存起来。安装快照之后，丢弃缓存或实时帧中 `seq <=` 回复里 `seq` 的那些，然后按顺序应用序号更大的帧。这样即使事件在回复之前就到达了，也不会出现缺口或重复的分块。当 `truncated: true` 时，快照明确地省略了较早的内容。

否则 `source` 是 `disk`：由现有的会话加载器读取 `<sessions dir>/<run_id>.jsonl.zst`。保存下来的用户、助手、思考、工具调用和工具结果消息会映射为对应的事件；系统消息和标记会被跳过。磁盘重放反映的是加载器还原出来的对话（包括压缩和还原的边界），内容和事件数量的限制与实时快照相同。被上限截断的回复会设置 `truncated: true`。目前持久化的工具消息没有成功与否的字段，所以磁盘上的 `tool_result` 事件省略 `success`；客户端不能把它的缺失理解为成功。状态在已知时取自父会话的注册表，否则为 `unknown`；`role` 在未知时省略。对于保留下来的运行记录，`seq` 是最后观察到的序号，没有记录时为 0。如果请求提供了 `request_id`，会原样回显。当会话记录过用量时，最后会有一个携带总量的 `usage` 事件（费用包括该运行自身的子级委派）；没有记录过用量的会话不发送这个事件。

当带上 `"summary":true` 时，回复的字段相同，但 `events` 里只有最新的一个 `usage` 事件（如果没有任何已知用量则为空），并且 `truncated` 为 `false`。早于这个字段的服务器会忽略它，仍然发送完整日志。

运行 ID 必须符合生成时的 `tap-<role-slug>-<6 lowercase hex digits>` 格式。校验失败和重放失败都使用带 `error` 字段的 `run_log` 回复，永远不会用回合级的 `error` 帧。无效的 ID 会被直接拒绝，不发送 `ack`；有效的请求在重放之前会收到一个 `ack`。失败的回复会回显会话 ID、运行 ID 和可选的请求 ID，省略 `role`，格式如下：

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-missing-000000","status":"unknown","source":"disk","seq":0,"truncated":false,"events":[],"error":"run not found: tap-missing-000000","request_id":"log-1"}
```

成功的回复省略 `error`。当既没有实时数据、也没有会话文件时，错误消息是 `run not found: <id>`。重放失败并不会把正在进行的父回合标记为失败。

**工具执行：**

```json
{
  "type": "tool_use",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "params": {"action": "list"},
  "session_id": "my-session"
}
```

**工具结果：**

```json
{
  "type": "tool_result",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "content": "No capabilities installed in any tap.",
  "success": true,
  "session_id": "my-session"
}
```

**费用统计**：所有计数器和费用都是整个会话的累计值，而不只是本次请求的：

```json
{
  "type": "cost",
  "session_tokens": 9500,
  "session_cost": 0.0,
  "input_tokens": 5000,
  "output_tokens": 1000,
  "cache_read_tokens": 3000,
  "cache_write_tokens": 500,
  "reasoning_tokens": 0,
  "session_id": "my-session"
}
```

`session_cost` 始终是数字。价格未知的请求按 `0` 计算，此时事件会带有 `unpriced: true`。

`end_reason` 只出现在被绑定的 `max_cost` 停止的回合上，值为 `cost_limit`。

`pending_work: true` 表示这个回合留下了一些工作，之后会自行以后续回合的形式流出；`cancelled: true` 表示有一个 `cancel` 帧停止了这个回合。两者为 false 时都会省略。

`request_id` 回显的是由这个 cost 帧结束其回合的那个客户端帧的 id。会话自己运行的回合（在某条 `message` 之前排空的注入工作，或后台收件箱回合）的费用帧不带这个字段，所以客户端应当精确匹配自己请求的结束，而不是去数 cost 帧。每个回合都以它自己的 cost 帧结束：失败的回合先发送它的 `error` 帧，被 `cancel` 停止的回合则不发送 `error` 帧。

**状态：**

```json
{
  "type": "status",
  "message": "Command '/mcp list' executed successfully",
  "session_id": "my-session",
  "data": { "command_type": "mcp" }
}
```

`session_id` 和 `data` 都是可选的。连接建立时的欢迎状态省略 `session_id`。命令完成时的状态总是包含 `data`，内容要么是命令元数据（对于普通的已处理命令），要么是该命令的结构化 JSON 结果（例如 `mcp list`、`info`）。这样客户端可以把命令完成和连接或会话的状态帧区分开。

**错误：**

```json
{
  "type": "error",
  "message": "session_id cannot be empty",
  "request_id": "req-001"
}
```

只有当服务器能够把错误和客户端提供的 ID 对应起来时，才会出现 `request_id`。

**MCP 通知：**

```json
{
  "type": "mcp_notification",
  "server": "filesystem",
  "method": "notifications/tools/list_changed",
  "params": {},
  "tool_id": "call_123"
}
```

`tool_id` 是可选的，当某个 MCP 进度令牌能够和一次工具调用对应起来时才会出现。

**技能生命周期：**

```json
{
  "type": "skill",
  "action": "activate",
  "name": "programming-rust",
  "trigger": "file(Cargo.toml)",
  "session_id": "my-session"
}
```

**有依据的行为演化生命周期**（这个帧的定义仍然存在，但当前的 octomind 代码并不会产生它）：

```json
{
  "type": "evolution",
  "action": "promoted",
  "id": "evo-schema-check-a1b2c3d4",
  "name": "evolved-schema-check-a1b2c3",
  "kind": "validator",
  "state": "active",
  "scope": { "project": "octomind", "domain": "developer" },
  "session_id": "my-session"
}
```

演化用的是一个专门的事件，而不是带 `data` 的 `status`，因为现有客户端把带数据的状态当作命令已经完成。

**注入消息**：由用户之外的来源添加到会话里的消息，在 AI 处理它之前发出：

```json
{
  "type": "injected",
  "source_kind": "schedule",
  "source_label": "schedule abc12345",
  "content": "Run the test suite",
  "session_id": "my-session"
}
```

`source_kind` 的取值是以下之一：`schedule`、`monitor`、`background_job`、`tap_run`、`skill`、`skill_validator`、`inject`、`webhook`、`guardrail_hook`、`guardrail_validator`。

会话被加载之后（无论是通过绑定，还是通过针对磁盘上会话的 `message` 或 `command`），服务器会为它运行一个后台监视器，直到会话被卸载（`close`、`/exit`）。它监视会话收件箱（定时任务、后台智能体、webhook、委派结果）。这些事件会**在没有任何用户提示词的情况下异步触发**，先产生 `injected` 帧，随后是通常的 `thinking`、`tool_use`、`tool_result`、`assistant`、`cost` 流。监视器属于会话，而不属于某个连接：即使在所有客户端都断开之后，定时或空闲触发的任务，或者才到达的委派结果，仍然会执行，它的帧写入会话的流。之后带 `resume` 绑定的客户端可以读到它们；[观察者](#观察者连接)则会实时收到。客户端应当能处理任何时刻到达的服务器帧，而不只是作为某条 `message` 直接回应的帧。

#### MCP 征询

当某个 MCP 服务器发送 `elicitation/create` 时，以 `elicitation_v1` 绑定的客户端会收到一个 `elicitation` 帧。`params` 是 MCP 自己的请求，原样不变（`"mode":"form"` 配合 `message` 和 `requestedSchema`，或者 URL 模式）。当问题属于某个已知的工具调用时，会带有 `tool_id`。

```json
{"type":"elicitation","session_id":"my-session","id":"e1","server":"forms","tool_id":"call-1","params":{"mode":"form","message":"Pick a size","requestedSchema":{"type":"object","properties":{"size":{"type":"string"}}}}}
```

回答时发送一个 `elicitation_response`，带上相同的 `id` 和 MCP 自己的结果格式（`action` 为 `accept`、`decline` 或 `cancel`；`content` 与 `accept` 一起使用）：

```json
{"type":"elicitation_response","session_id":"my-session","id":"e1","result":{"action":"accept","content":{"size":"L"}}}
```

即使会话的回合正在运行，这个回答也会立即被确认并应用。如果某个 `id` 已经没有对应的待回答问题（已经回答过，或者它的工具调用已经结束），会收到一个回显该回答 `request_id` 的 `error` 帧，其中带有 `"code": "elicitation_gone"`。请按错误代码来判断，因为代理可能会改写错误文字：

```json
{"type":"error","message":"no pending elicitation 'e1'","request_id":"req-007","code":"elicitation_gone"}
```

问题由拥有会话输出的那个连接来回答（见上文的 `resume`），前提是它最近一次绑定列出了 `elicitation_v1`；否则会话会拒绝这些问题。当一个具备该能力的连接接管输出时，服务器会在绑定确认帧和任何恢复帧之后，把每一个尚未回答的 `elicitation` 帧重新发送一次，所以客户端要按 `id` 去重。问题会在以下情况结束（按 `cancel` 处理）：它的工具调用结束了、不再有任何存活连接拥有输出，或者会话被关闭。当该回合的 `cost` 帧到达时，客户端应当关闭所有仍然打开的表单。

#### MCP 浏览器 OAuth

受信任的 API 在会话绑定时让拥有输出的 WebSocket 连接选择启用：

```json
{"type":"session","session_id":"my-session","capabilities":["oauth_v1"],"oauth_redirect_uri":"https://octomind.run/oauth/callback"}
```

请传入实际的浏览器回调地址：使用 HTTPS，或者在本地开发时使用环回地址上的 HTTP。地址里不允许带凭据、查询参数或片段。不要使用由不受信任的浏览器选择的重定向地址。在重新绑定已加载的会话时保持它不变。没有这项能力时，现有的登录行为不变。

一个请求（包括来自嵌套 tap 的请求）会发给每个以 `oauth_v1` 绑定主会话的连接，不论输出归哪个连接所有，其中任何一个都可以回复。请原样打开 `url`；`via` 是可选的，在已知时标明发起它的 tap 运行。

```json
{"type":"oauth_request","session_id":"my-session","id":"opaque-id","server":"calendar","resource":"https://calendar.example/mcp","url":"https://provider.example/authorize?...","via":"tap-run-id"}
```

在启动过程中或回合进行中，用返回的 state 加上 `code` 和 `error` 中恰好一个来回复。如果要跳过，就发送 `"error":"access_denied"` 以及请求 URL 里的 state。如果没有人可以询问，就发送 `"error":"interaction_required"`：工作会在没有该服务器的情况下继续，这次尝试以 `cancelled` 结束。

```json
{"type":"oauth_response","session_id":"my-session","id":"opaque-id","state":"provider-state","code":"provider-code"}
{"type":"oauth_result","session_id":"my-session","id":"opaque-id","server":"calendar","status":"connected"}
```

结果状态有 `connected`、`cancelled`、`failed` 和 `expired`。这次尝试最多等待五分钟。格式错误、无效、state 不对、已经使用过或已经过期的 OAuth 回复，会在发送回复的那个套接字上得到一条代码为 `oauth_gone` 的私有 `error`，并且不会消耗任何待处理的请求。它的 `request_id` 是回复里的 OAuth `id`，而不是回合 ID。只有当这个 ID 是 1 到 128 个 ASCII 字母、数字、点、下划线或连字符时才会包含它。在断开连接期间，授权仍然使用协商好的浏览器路径，并等待一个具备能力的所有者。重新绑定的具备能力的所有者会收到尚未回答的请求，以及过去 60 秒内最多 32 条结果。请按 `id` 去重；重新发送的结果只包含会话、请求 ID、服务器名称和状态。这些私有帧不会进入流重放，不会写入聊天或 tap 日志，也不会发给观察者。PKCE 和令牌交换都留在发起尝试的一方，令牌从不经过这个协议。

用户也可以稍后再登录，这时不需要有回合在运行。请保存请求里的 `server` 和 `resource`（MCP 服务器的地址，可选）；当绑定确认帧列出 `oauth_start_v1` 时，把它们连同你自己的 `id` 一起发送：

```json
{"type":"oauth_start","session_id":"my-session","id":"client-id","server":"calendar","resource":"https://calendar.example/mcp"}
```

这个过程不会调用模型。服务器会先用你的 `id` 返回 `oauth_request`，再返回 `oauth_result`；如果已经有有效的令牌，就只会收到结果。如果同一个服务器还有请求在等待，则会改为用它自己的 `id` 重新发送那个请求。会话的下一个回合就能使用该服务器的工具。如果收到代码为 `oauth_unavailable`、`request_id` 为你的 `id` 的 `error`，说明无法在这里开始登录：帧无效、会话没有加载，或者这个连接没有以 `oauth_v1` 绑定该会话。

#### 外部引擎

会话可以由另一个编程程序来运行，而不是由 octomind 自己运行。这个程序使用它自己的登录、自己的模型和自己的工具。[外部引擎](06-outside-engines.zh-cn.md)提供了一个完整的客户端、各个程序的登录方式以及它们之间的差异。创建会话时在 `engine` 里写明这个程序：

```json
{"type":"session","session_id":"my-session","engine":"claude","cwd":"/home/me/projects/app","role":"developer"}
```

| `engine` | 程序 | `PATH` 里必须有的命令 |
|----------|---------|--------------------------------|
| `octomind`（不写时也是它） | octomind 自己 | 无 |
| `claude` | Claude Code | `claude` |
| `codex` | Codex | `codex-acp` |
| `antigravity` | Antigravity | `agy` |
| `opencode` | OpenCode | `opencode` |
| `pi` | Pi，不支持 Windows | `pi-acp` 和 `pi` |

会话的引擎和 `cwd` 在创建之后不再改变。每次绑定都要发送相同的 `engine`：省略它或写了另一个引擎的绑定会被拒绝。这个程序对机器有完全的访问权限，从不请求许可。octomind 会把角色的 `system` 文本加进它的指令，并向它提供该角色的 MCP 服务器的工具，但不提供 octomind 自己的工具。

帧与上文描述的相同，区别如下：

- `cost` 带有程序报告的令牌数。`session_cost` 始终是 `0`，因为用户向程序的厂商付费。
- 当程序自己开始一个回合时（例如某条后台命令结束之后），由一个 `source_kind` 为 `background_job` 的 `injected` 帧开启。
- 回合运行期间，即使程序没有任何输出，每分钟也会收到一个不带 `data` 的 `status`。
- 程序向用户提出的问题是一个 `elicitation` 帧。
- 可用的命令只有 `model` 和 `effort`。应答里的 `new_model` 是程序自己的模型 id，在程序使用默认模型时为空。在回合的 `cost` 之后，如果作答的模型与之前不同，会有一个 `model` 状态说明是哪个模型。

程序随第一条消息启动。当机器的内存容不下更多程序时，服务器会结束空闲最久的那一个；对 `cancel` 在五秒内没有反应的程序也会被结束。下一条消息会从程序自己的文件里继续这段对话。

这类会话的错误带有 `code`。回合期间出错之后，照常会收到该回合的 `cost`。

| `code` | 含义 |
|--------|---------|
| `engine_unavailable` | octomind 不认识这个引擎，或者它的程序没有安装 |
| `engine_sign_in` | 用户需要登录这个程序，或者给它一个密钥 |
| `engine_limit` | 用户自己在程序厂商那里的账户额度已用完 |
| `engine_session_lost` | 程序里已经没有这段对话 |
| `engine_failed` | 其他任何情况，用程序自己的话说明 |

#### 观察者连接

观察者只记录服务器上各个会话在做什么，而不驱动其中任何一个：一个观察者连接能看到每个会话的输出，包括没有任何客户端绑定时运行的回合。请在这个连接绑定任何会话之前发送一次 `observe`（在绑定之后发送会以 `observe must come before any session bind on a connection` 被拒绝，因为拥有某个会话输出或回答其问题的连接无法停止这样做）；这个连接在整个生命周期内都是观察者。在它上面发送任何其他客户端帧（`session`、`message`、`cancel`、第二个 `observe` 等）都会收到 `{"type":"error","message":"observer connections are read-only"}`，而连接保持打开。观察者永远不会拥有某个会话的输出，不回答征询，也不算作已绑定的客户端。可以连接任意数量的观察者，每一个都收到全部内容。

服务器发给观察者的帧如下：

1. `observing`，总是第一个，带有与绑定确认帧相同的 `capabilities` 列表（包括 `observe_v1`）：

   ```json
   {"type":"observing","capabilities":["message_attachments_v1","…","observe_v1"]}
   ```

2. 对服务器上每一个打开的流，先发 `stream_open`，然后是该流的重放。之后才打开的流（某个会话被加载）会在它的第一个帧之前发送 `last_seq` 为 0、`gap` 为 false 的 `stream_open`：

   ```json
   {"type":"stream_open","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","last_seq":41,"gap":false}
   ```

3. `observed`，用于会话流编号过的每一个帧，无论是重放的还是实时的。`frame` 就是绑定客户端读到的那个帧本身，包括 `stream_seq`：

   ```json
   {"type":"observed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","frame":{"type":"assistant","content":"Done.","session_id":"my-session","stream_seq":42}}
   ```

4. `stream_closed`，当会话被卸载时（`close`、`/exit`）。再次加载它会打开一个新的流：

   ```json
   {"type":"stream_closed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34"}
   ```

同一个会话的帧按顺序到达，重放部分和实时帧衔接起来，既没有缺口，也没有重复。重放取自 `resume` 绑定所用的同一份 2 MiB 保留区：

- 如果为某个会话提供的标记带有**相同的** `stream`，就重放保留区里 `stream_seq` 大于 `after` 的帧。当保留的最旧帧编号大于 `after + 1` 时，`gap` 为 `true`：说明保留区丢掉了观察者从未见过的帧，因此应当记录 `after` 和第一个重放的 `stream_seq` 之间的输出已经丢失。
- 没有标记，或者标记带的是另一个 `stream`（会话被重新加载过或服务器重启过），就重放保留区里的所有帧。当保留的最旧 `stream_seq` 大于 1 时，`gap` 为 `true`。

一次 `observe` 总共最多重放 8 MiB、4096 个帧，即连接出站限制的一半，所以重放总能装得下。如果某个流的帧装不下，就只重放它最新的那些，并把 `gap` 置为 `true`（一个帧都分不到的流也一样）。被省略的帧之后不会再重放：应当像对待保留区丢弃的帧那样，把这段范围记为丢失。因此，单个大于整个预算的保留帧永远不会重放给观察者。

观察者和任何连接一样有同样的出站限制。跟不上的观察者会被断开，它带着自己的标记重新连接即可。只回答某一个客户端帧的那些帧（`ack`、`run_log`、绑定状态）属于发送请求的那个连接，永远不会被观察到。

## 客户端示例

### JavaScript/TypeScript

```typescript
// Start the server with --allow-origin matching your page's origin.
const ws = new WebSocket('ws://127.0.0.1:8080');
let sessionId = '';
let promptSent = false;

ws.onopen = () => {
  ws.send(JSON.stringify({
    type: 'session',
    request_id: 'create-1',
    session_id: 'my-session'
  }));
};

ws.onmessage = (event) => {
  const msg = JSON.parse(event.data);
  switch (msg.type) {
    case 'status':
      if (msg.session_id && !promptSent) {
        sessionId = msg.session_id;
        promptSent = true;
        ws.send(JSON.stringify({
          type: 'message',
          request_id: 'message-1',
          session_id: sessionId,
          content: 'Explain the auth module'
        }));
      }
      break;
    case 'assistant':
      console.log('AI:', msg.content);
      break;
    case 'tool_use':
      console.log('Tool:', msg.tool, msg.params);
      break;
    case 'cost':
      console.log('Turn complete; session tokens:', msg.session_tokens);
      break;
    case 'error':
      console.error('Error:', msg.message);
      break;
  }
};
```

### Python

先安装客户端依赖：

```bash
python3 -m pip install websockets
```

```python
import asyncio
import json
import websockets

async def main():
    async with websockets.connect('ws://127.0.0.1:8080') as ws:
        # Create session
        await ws.send(json.dumps({
            'type': 'session',
            'session_id': 'my-session'
        }))

        while True:
            msg = json.loads(await ws.recv())
            if msg['type'] == 'error':
                raise RuntimeError(msg['message'])
            if msg['type'] == 'status' and msg.get('session_id'):
                session_id = msg['session_id']
                break

        # Send message
        await ws.send(json.dumps({
            'type': 'message',
            'session_id': session_id,
            'content': 'Explain the auth module'
        }))

        # Process responses
        async for message in ws:
            msg = json.loads(message)
            if msg['type'] == 'assistant':
                print(f"AI: {msg['content']}")
            elif msg['type'] == 'cost':
                break
            elif msg['type'] == 'error':
                raise RuntimeError(msg['message'])

asyncio.run(main())
```

## 常见问题

| 现象 | 检查什么 |
|---------|---------------|
| 浏览器握手返回 403 | 按照上面的说明，用与页面确切来源一致的 `--allow-origin` 启动服务器。 |
| 收到了 `ack` 却没有助手文本 | 命令是以 `status.data` 表示完成的；同时也要处理终结性的 `error` 帧。 |
| 会话忙碌 | 等另一个连接上的工作完成，或者等后台工作结束。 |
| 附件缺失或不受支持 | 检查配置的媒体根目录、唯一的 ID 文件名，以及模型是否支持该模态。 |
| 界面空闲时仍有事件到达 | 收件箱工作会产生主动推送的流；请持续接收帧。 |
| MCP 工具的问题被拒绝 | 绑定时带上 `"capabilities": ["elicitation_v1"]`，并回答 `elicitation` 帧。 |
| 二进制上传被拒绝 | 发送 JSON 文本帧；媒体请带外保存，再发送附件引用。 |

服务器本身不提供 TLS。`OCTOMIND_SERVER_TOKEN` 会对每个客户端做认证；如果没有设置它，本机上的任何进程都可以连接。远程部署时，请使用带认证的 TLS 反向代理，并为每个身份划定单独的进程边界。

## 校验规则

- `message.session_id` 和 `command.session_id` 必须是非空字符串；`session.session_id` 是可选的，提供时会传给会话初始化过程
- `session_id` 必须是一个纯名称：任何包含 `/` 或 `\` 的值，以及 `.` 和 `..` 这两个名字，都会被拒绝

- 除非消息至少带有一个附件，否则 `content` 必须非空
- `request_id` 是可选的，但提供时必须非空且不超过 256 字节
- 消息的 `content` 限制为 10MB
- 附件的 `id` 必须恰好是 24 个 ASCII 字母数字字符
- 命令必须是非空字符串（不带开头的 `/`）
- 命令的 `args` 是可选的
- `session.cwd` 如果提供，必须是指向一个已存在目录的绝对路径
- `session.role` 如果提供，必须非空
- `session.resume` 如果提供，需要一个非空的 `stream` 和一个数值型的 `after`
- `cancel.session_id`、`close.session_id` 和 `run_log.session_id` 必须非空
- `elicitation_response.session_id` 和 `elicitation_response.id` 必须非空；`result.action` 为 `accept`、`decline` 或 `cancel`
- `run_log.run_id` 必须是生成出来的 tap 运行 ID

格式错误的 JSON 帧会返回一个 `error`，其消息以 `Invalid JSON:` 开头，并且连接**保持打开**；校验失败的情况也一样，因此客户端可以恢复并继续发送。

### 传输层限制

除了内容校验之外，传输层还强制执行下面这些限制：

- **帧和消息的最大尺寸：10MB**。更大的帧或消息会被 WebSocket 层拒绝。
- **待处理输入：每个连接 256 个帧或 10 MiB**。超出的输入会收到一个错误，如果提供了 `request_id` 则会带上它。已经排队的帧保持原有顺序；取消和征询回答仍然可以使用。
- **出站队列：每个连接最多缓冲 8192 个帧或 16 MiB**，字节限制也包括正在写出的那个帧。超过任一限制的客户端会被断开；它正在运行的回合会继续，并保留输出供流恢复使用。
- **最多 64 个打开的连接**，握手时限为 10 秒。更多的连接要等待空闲容量。在回合进行中关闭的连接，不必等回合结束就会让出位置。
- **最多 64 个正在处理的请求**。正在运行的消息、命令或会话准备工作在结束之前都会计入，即使客户端已经断开。达到上限时，新的请求会以 `server_busy` 被拒绝。已经加载的会话仍然可以绑定，除非这是它第一次带 `oauth_redirect_uri` 绑定。
- **最多加载 128 个会话**。达到容量时，已有的会话仍然可以重新连接。要加载另一个会话，需要先对某个空闲会话发送 `close` 帧；仅仅断开连接会保留会话状态和后台交回的结果。
- **未做掩码的帧会被拒绝**。按照规范，客户端帧必须做掩码；标准客户端会自动完成。
- **Ping/Pong**：服务器对客户端的 `Ping` 帧回复 `Pong` 以保持连接存活，回合运行期间也一样。
- **关闭**：客户端的 `Close` 帧会先得到服务器自己的关闭帧回应，然后套接字才结束。

使用同一个操作系统运行时目录的 WebSocket 和 ACP 智能体进程，共享同一个嵌入模型所有者。其他进程连接到这个所有者，而不用加载模型权重。每个进程的向量缓存最多保存 8192 个向量；服务最多接纳 16 个并发客户端，把协议行限制在 8 MiB，并把请求拆分成每批 256 条文本。如果所有者进程退出，客户端在遇到传输失败时会重新选举，并把那次只读的推理请求重新提交一次。

## 另请参阅

- [ACP 协议](02-acp-protocol.zh-cn.md)：另一种基于 stdio 的传输方式。
- [协议源码](../../src/protocol.rs)和[服务器源码](../../src/websocket/server.rs)。
- [命令行参数](../../src/commands/server.rs)、[路径](../../src/directories.rs)以及[日志过滤器](../../src/logging/tracing_setup.rs)。

- [结构化输出](../usage/11-structured-output.zh-cn.md)：JSONL 输出模式使用同一套 `ServerMessage` 结构。
- [会话命令](../reference/02-session-commands.zh-cn.md)：可以通过 `command` 通道使用的命令。
