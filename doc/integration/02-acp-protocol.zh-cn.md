# ACP 协议：把 Octomind 作为 Agent Client Protocol 智能体运行

Agent Client Protocol（ACP）让 Octomind 能够作为通过 stdio 通信的 JSON-RPC 子智能体运行，用于编辑器集成和智能体之间的委派。

在本页中，Octomind 是由另一个程序运行的智能体。反过来的方向，即由 Octomind 为你的应用运行 Claude Code、Codex 等程序，
请参阅[外部引擎](06-outside-engines.zh-cn.md)。

ACP 提供：

- 基于 stdio 的 JSON-RPC 通信
- 带流式结果的工具执行
- 斜杠命令支持（公布的集合）以及编程式的[扩展命令](#扩展命令)方法
- 由宿主注入 MCP 服务器（Stdio/HTTP）
- 会话生命周期管理
- 经 `_meta` 的带外[成本/token 用量](#成本与-token-用量侧通道)上报

## 启动 ACP 智能体

```bash
octomind acp --name editor-session
```

| 标志 | 说明 |
|------|-------------|
| `TAG` | 智能体名或角色名。省略为 `default`（出厂值 `assistant`）。 |
| `--readonly` | 只提供并运行 MCP `readOnlyHint` 注解为 true 的工具；没有该注解的工具视为可修改数据。只读会话不能委派任务。该模式在整个会话期间固定不变，恢复会话时会沿用。 |
| `--name`、`-n` | 下一次 `new_session` 的首选会话名 |
| `--resume`、`-r` | 在 `new_session` 时按名称恢复特定会话 |
| `--resume-recent` | 在 `new_session` 时恢复 CWD 最近的会话 |
| `--model`、`-m` | 覆盖所有会话的模型 |
| `--effort` | 覆盖所有会话的推理强度：`none`、`low`、`medium`、`high`、`xhigh` 或 `max` |
| `--sandbox` | 把文件系统写入限制在当前工作目录和少数其他路径内，例如 `~/.local/share`、`~/.npm` 和临时文件夹 |

智能体从 stdin 读 JSON-RPC 消息，把响应写到 stdout。初始化后的 ACP 运行时把诊断信息写到数据目录下的文件：

| 文件 | 内容 |
|------|----------|
| `acp-debug.log` | ACP 会话的追踪输出（由 `RUST_LOG` / 配置 `log_level` 控制） |
| `acp-errors.jsonl` | 结构化的 JSONL 错误记录文件，供程序分析协议错误 |
| `acp-init-errors.log` | 记录日志系统就绪*之前*发生的失败（追踪或错误记录初始化阶段）。内容直接写入，不做任何格式化。 |

数据目录是 `OCTOMIND_DATA_DIR`，或 macOS/Linux 的 `~/.local/share/octomind`、Windows 的
`%LOCALAPPDATA%/octomind`；上述文件位于其 `logs/` 目录。stdout 只留给 JSON-RPC。请单独捕获 stderr，因为在 ACP 日志启动之前，CLI 或启动阶段的错误可能会写到那里。

```bash
RUST_LOG=debug octomind acp --name editor-session 2>acp-startup.log
```

在 Unix 上，确认运行中的进程是 Octomind 0.80.2 或更高版本；更旧版本可能在收到 SIGHUP 时终止。
保存配置后向 ACP 进程发 `kill -HUP <pid>`。stdio 连接保持打开，进行中的工作继续。新会话和下一回合使用已接受的改动。
现有会话应用[重载](../usage/03-configuration.zh-cn.md#重新加载正在运行的进程unix)时收到一条智能体思考更新；被拒绝的重载请查 ACP 日志。

> WebSocket 服务器和 ACP 智能体从同一套内部事件出发，所以工具调用携带的信息相同。ACP 把它们作为 `session/update` 通知发送。
> 事件见 [WebSocket 服务器](01-websocket-server.zh-cn.md)。

例如，恢复一个具名会话并覆盖其模型：

```bash
octomind acp assistant --resume editor-session --model octohub:auto
```

或恢复宿主提供目录下最近的会话：

```bash
octomind acp --resume-recent --sandbox
```

## MCP 服务器注入

宿主可在创建会话时（`session/new` 或 `session/load`）注入额外 MCP 服务器。注入的服务器与配置的服务器一起对该会话可用，
让编辑器给 AI 提供项目专属工具（如语言服务器、项目数据库）。

注入语义：

- **传输**：接受 `Stdio` 和 `HTTP` 服务器（超时固定为 30 秒，单个服务器的工具过滤器为空；角色的工具过滤器仍然适用）。`SSE` 和未知的传输方式会被静默跳过，只记录一行日志。

- **按会话生效**：注入不会修改你的配置文件或基础配置。智能体进程内的 MCP 进程和工具注册表仍是共享的，所以这并不隔离凭据或进程。

- **按名去重**：名称已存在的服务器不会重复添加。
- **忽略的字段**：注入的 Stdio `env` 和 HTTP `headers` 不会复制进 Octomind 的服务器配置。请改在智能体环境或配置的 MCP 服务器中安排凭据。

对本地监听的现有 HTTP MCP 服务器，创建载荷为：

```json
{"jsonrpc":"2.0","id":9,"method":"session/new","params":{"cwd":"/tmp","mcpServers":[{"type":"http","name":"project-tools","url":"http://127.0.0.1:9000/mcp","headers":[]}]}}
```

## 协议流程

每步标注由谁行动——**（宿主）** = 编辑器/父客户端，**（智能体）** = Octomind。

1. **（宿主）** 把 `octomind acp [TAG]` 作为子进程启动。
2. **（宿主 → 智能体）** `initialize`：宿主发送能力；智能体回复 `ProtocolVersion::LATEST`、其能力、智能体标识和 `octomind.dev` 扩展标记（见[智能体能力](#智能体能力)）。

3. **（宿主 → 智能体）** `authenticate`：仅当提示词以 `auth_required`（`-32000`）失败时需要，发生于会话模型为 `octohub:*`、未设置 `OCTOHUB_API_KEY` 且 `OCTOHUB_API_URL` 未指向自托管 hub 时。未登录时仍然可以打开会话和运行斜杠命令，只有需要调用模型的提示词会被拒绝。
  `initialize` 公布一个方法 `octomind-login`；用它 `authenticate` 会打开浏览器做 `octomind login` 设备流程，代码确认后返回。其他提供商从智能体环境/配置取凭据。

4. **（宿主 → 智能体）** 创建会话：`session/new` 开新会话；`session/load` 从磁盘恢复特定会话 ID。行为差异见[会话创建细节](02-acp-protocol.zh-cn.md)。

5. **（宿主 ↔ 智能体）** 消息交换：宿主发 `session/prompt`；智能体以 `session/update` 通知流式返回。

6. **（智能体 → 宿主）** 工具执行：智能体以 `ToolCall` 更新宣布工具调用，并流式返回 `ToolCallUpdate` 结果。

7. **（宿主 → 智能体）** 取消：宿主发 `session/cancel`；进行中的提示词返回 `StopReason::Cancelled`。
8. **（宿主）** 关闭：发完最后请求后关闭 stdin。智能体会先等待有限时长的后台工作以及由此产生的收件箱回合完成，然后才关闭 stdout 并退出。请持续读取 stdout 直到 EOF。协议中没有专门的关闭 RPC。

### 消息交换示例

在项目目录中使用这个 Python 客户端。它启动智能体、等待每个响应、打印更新，并使用返回的会话 ID。每行携带一个 UTF-8 JSON 对象。在等待中的响应全部到达之前，请保持 stdin 打开。

```python
import json
import os
import subprocess

agent = subprocess.Popen(
    ["octomind", "acp", "--name", "editor-session"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8", bufsize=1,
)

def request(number, method, params):
    agent.stdin.write(json.dumps({
        "jsonrpc": "2.0", "id": number, "method": method, "params": params
    }) + "\n")
    agent.stdin.flush()
    for line in agent.stdout:
        message = json.loads(line)
        if message.get("id") == number:
            if "error" in message:
                raise RuntimeError(message["error"])
            return message["result"]
        print(json.dumps(message))
    raise RuntimeError("ACP closed before replying")

try:
    request(1, "initialize", {"protocolVersion": 1, "clientCapabilities": {}})
    session = request(2, "session/new", {"cwd": os.getcwd(), "mcpServers": []})
    session_id = session["sessionId"]
    print(request(3, "session/prompt", {
        "sessionId": session_id,
        "prompt": [{"type": "text", "text": "Explain src/main.rs"}],
    }))
finally:
    agent.stdin.close()
    for line in agent.stdout:
        print(line, end="")
    agent.wait()
```

后续载荷示例中，把 `editor-session` 换成宿主创建请求返回的 `sessionId`。要恢复那个已保存会话，发送：

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"editor-session","cwd":"/tmp","mcpServers":[]}}
```

把 `cwd` 设为想让会话使用的项目绝对目录。

### 成本与 token 用量侧通道

Octomind 不使用标准 ACP 的 `UsageUpdate` 变体，而是通过带外的 `SessionInfoUpdate` 通知传递 token 和成本用量，通知的 `_meta` 中携带一个 `octomind.usage` 对象：

```json
{"jsonrpc":"2.0","method":"session/update",
 "params":{"sessionId":"editor-session",
   "update":{"sessionUpdate":"session_info_update"},
   "_meta":{"octomind.usage":{
     "session_tokens": 12000,
     "session_cost": 0.0,
     "input_tokens": 9000,
     "output_tokens": 3000,
     "cache_read_tokens": 0,
     "cache_write_tokens": 0,
     "reasoning_tokens": 0,
     "unpriced": false
   }}}}
```

`session_cost` 统计价格已知的请求。当某个请求价格未知时，该对象还带有 `"unpriced": true`，让父代理知道金额并不完整。

处理完一条普通的 AI 提示词之后，智能体还会发出带元数据的通知：

```json
{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"editor-session","update":{"sessionUpdate":"session_info_update"},"_meta":{"octomind.verified":false,"octomind.pending_work":false}}}
```

只有当插件在最后一个回合结束时报告工作已通过验证，`octomind.verified` 才为 true；没有任何插件时它为 false，有插件但插件未给出结论时则省略该字段。它并不能证明任务的每一项要求都已满足。
`octomind.pending_work` 表示有未完成异步工作，也出现在成功提示词结果的 `_meta` 中；仅 `end_turn` 并不表示后台工作已完成。收件箱监视器处理完积压的工作后也会发出该字段，让保持输入打开的客户端能够知道后台工作何时空闲下来。

保留 ACP `_meta` 的客户端可读此扩展；丢弃 `_meta` 的客户端仍收到正常会话更新，但没有该用量载荷。

`octomind.evolution` `_meta` 对象仍有定义，用于表示有依据的行为生命周期变化，包含 action/id/name/kind/state/scope 字段，但当前 octomind 代码不产生这些事件。

### 会话创建：`new_session` 与 `load_session`

两个调用都以 `websocket` 输出模式运行会话，合并客户端注入的 MCP 服务器（见 [MCP 服务器注入](#mcp-服务器注入)），并启动[后台收件箱监视器](#后台收件箱监视器)。区别在选会话的方式：

- **`session/new`** 创建新会话，并在**首次**调用时消费一次性 CLI 覆盖 `--name` / `--resume` / `--resume-recent`。首次之后这些覆盖恢复默认；后续 `session/new` 忽略它们。

- **`session/load`** 总是恢复客户端给出的特定会话 ID，从磁盘读取。它不动一次性覆盖。

`--model` 值适用于智能体生命周期内创建或加载的**每个**会话。

### 提示词内容

`session/prompt` 内容块按如下映射：

- **文本**块和资源文本按原顺序用换行拼接。
- **内嵌文本资源**（含编辑器 @ 提及的文件）变为标有其 URI 的围栏块。
- 带本地 `file://` URI 的**资源链接**，只有规范路径位于会话工作目录内时才按 UTF-8 文本读取。目录外的穿越和软链接被拒绝。不支持的 URI、缺失文件、目录和无效 UTF-8 在提示词中生成简短说明，而不是静默丢弃。
- **图片**块全部作为内联 base64 图片附件附加（用各块的 `mimeType`）。
- 带 `video/*` MIME 类型 blob 资源的**资源**块作为视频附加（ACP 没有原生视频块）。所有视频按顺序保留。音频和其他 blob 资源忽略。

内嵌和链接文本共享一个按提示词的预算：`mcp_response_tokens_threshold`，即每个工具结果适用的同一 token 上限（默认 `20000`；`0` 禁用）。超出预算的文本会被截断并附带一条说明，文件读取也在达到剩余预算时停止。普通文本块和媒体附件不截断。

要附加实际本地图片或视频，把下面代码缩进到 Python 客户端的 `try` 块内、`finally` 之前（选支持该模态的模型）：

```python
import base64
from pathlib import Path

image_data = base64.b64encode(Path("screenshot.png").read_bytes()).decode("ascii")
print(request(6, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Describe this screenshot"},
        {"type": "image", "mimeType": "image/png", "data": image_data},
    ],
}))
video_data = base64.b64encode(Path("clip.mp4").read_bytes()).decode("ascii")
print(request(7, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Summarize this clip"},
        {"type": "resource", "resource": {
            "uri": "file:///tmp/clip.mp4", "mimeType": "video/mp4", "blob": video_data,
        }},
    ],
}))
```

仅含资源的提示词正常处理。如果提示词没有受支持内容，智能体立即返回 `StopReason::EndTurn`。

## 用例

### 编辑器集成

编辑器启动配置见[编辑器集成](../usage/12-editor-integration.zh-cn.md)。

> 兼容性说明：用量和扩展数据经 ACP `_meta` 传递。转发 `_meta` 的客户端能看到；剥离 `_meta` 的客户端仍能工作，但不呈现这些字段。

### 智能体委派

对 tap 运行，Octomind 充当 **ACP 客户端**：

1. 把所选清单固定到新的运行 ID 上，并按此绑定启动一个 ACP 智能体。本地配置角色不能替换所选清单。
2. 发送 `initialize`（`protocolVersion: 1`）——**不**调用 `authenticate`。
3. 发送 `mcpServers` 列表为空的 `session/new`。
4. 发送 `session/prompt`，以单个文本块携带任务。
5. 把每个 `agent_message_chunk` 文本累积为结果，并把中间的 `session/update` 事件（思考、工具调用、工具结果）转发到父级的通知接收端，让用户能实时看到子智能体的进展。

6. 当 `octomind.pending_work` 为 true 时等待未完成异步工作，然后返回累积文本（有 `session/prompt` 错误时呈现错误而不是空字符串）。

`initialize` 有 30 秒超时：智能体一知道自己的角色就应答。`session/new` 没有固定限制，因为它启动角色的 MCP 服务器，每个有自己的 `timeout_seconds`；等待在智能体应答、退出或运行被取消时结束。自定义 ACP 二进制必须先应答这两个请求才能收到任务。

tap 运行的智能体，以及 `command` 为 `octomind acp <role>` 的 `[[commands]]` 条目的智能体，在会话自己的进程内运行：位于独立线程，同样的 ACP 消息经内存管道而不是 stdio 发送。不启动进程，会话已运行的 MCP 服务器会复用。但如果单独的子进程能看到会话进程看不到的内容，仍会启动子进程，具体包括以下情况：

- 命令指向另一个程序，或另一文件名的 octomind 二进制；
- 智能体处于沙箱（`--sandbox` 或其配置 `sandbox = true`）或以 `--resume-recent` 启动；
- 其 `workdir` 不是会话进程运行目录，会加载另一个 `.env`；
- 其角色配置的 MCP 服务器已在会话进程中以同名运行，但命令、URL 或环境不同；
- 会话进程中已以同一会话名服务着另一个智能体。

这样服务的智能体像智能体进程一样把日志写到 `acp-debug.log`，从不在终端提问：缺失的 `{{INPUT:KEY}}` 值使运行失败并指出键名。与子进程有两点不同：智能体启动的 MCP 服务器持续运行到会话进程退出，之后的运行复用它；发布构建在 panic 时中止，因此智能体内 panic 也结束会话进程。

对 tap 智能体运行，`tap(action="send", session="RUN_ID", prompt="...")` 在现有子连接上再排一个普通 `session/prompt`。提示词在同一子会话中顺序运行。只要还有提示词或后台工作在进行，父级就保持输入打开；在关闭输入之前，它会处理完所有已接受的提示词，然后返回合并后的回复。`send` 的结果只确认提示词已排队，并不表示已经完成。

## 后台收件箱监视器

ACP 会话自动启动后台任务，监视定时任务和会话收件箱中内部入队的消息，如定时工作、后台智能体、tap 运行、技能、monitor、分离任务和护栏反馈。ACP 不启动 `octomind run` 使用的 `octomind send` 或 webhook 监听器。消息到达时：

1. 监视器获取会话（经按会话的互斥锁，因此绝不与并发用户提示词竞争）。
2. 把注入消息以带来源标签前缀的 `UserMessageChunk` 呈现给客户端，例如 `[schedule
  abc12345] run the test suite`。

3. 让消息走完整 AI 流水线（工具调用、流式输出等）。
4. 把响应流式返回 ACP 客户端。
5. 把会话归还池中。

提示词路径也在新用户提示词前把排队的收件箱工作呈现为带来源标签的用户块。

监视器不轮询。它把到期和空闲定时条目排入队列，然后等待下一个定时器或新的收件箱消息。会话销毁时退出。

## MCP Elicitation

当 MCP 服务器在工具调用中途向用户要输入时，Octomind 把它作为 ACP `elicitation/create` 请求转给客户端，限定于触发它的会话和工具调用。这要求客户端在 `initialize` 中公布 `clientCapabilities.elicitation`：带 `form` 能力时转发表单请求；URL 请求还需 `url` 能力。没有该能力时 elicitation 被拒绝。客户端的 `accept`（带内容）、`decline` 或 `cancel` 回答原样返回 MCP 服务器。

## 扩展命令

除作为提示词发送的斜杠命令外，宿主可经 `octomind/command` ACP 扩展方法以编程方式调用会话命令。

> 开头的 `_` 是传输中方法名的一部分。智能体匹配的是 `_octomind/command`。

传输上，方法名带开头下划线，命令带开头斜杠（不同于 WebSocket 命令）：

```json
{"jsonrpc":"2.0","id":8,"method":"_octomind/command","params":{"session_id":"editor-session","command":"/mcp","args":["list"]}}
```

**请求**（`CommandRequest`）：

| 字段 | 类型 | 说明 |
|-------|------|-------|
| `session_id` | string | 要运行命令的会话 |
| `command` | string | 要执行的命令，例如 `/info` |
| `args` | string[] | 可选参数（默认 `[]`） |

**响应**（`CommandResponse`）：

| 字段 | 类型 | 说明 |
|-------|------|-------|
| `success` | bool | 命令是否成功执行 |
| `output` | JSON \| null | 结构化命令输出（如有） |
| `error` | string \| null | `success` 为 false 时的错误消息 |

例如，已处理命令可返回：

```json
{"jsonrpc":"2.0","id":8,"result":{"success":true,"output":null,"error":null}}
```

命令结果到响应的映射：

| 命令结果 | 响应 |
|----------------|----------|
| Handled | `success: true`、`output: null`、`error: null` |
| Handled with output | `success: true`、`output` = 命令的 JSON |
| Exit，或 `/new` 这类会话切换 | `success: true`、`output` = `{ "action": "exit" }` |
| 当作用户输入（未知命令） | `success: false`、`error` = `"Unknown command: <command>"` |

经扩展方法的 `/done` 只做压缩：它忽略尾部 `args`。想让尾部指令被处理时，在 `session/prompt` 中发送 `/done`。其他会话命令（如 `/status`）走哪条通道都可以：

```json
{"jsonrpc":"2.0","id":10,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/status agents"}]}}
```

## 取消

`session/cancel` 通知让目标会话停止正在进行的操作。待处理的提示词随后返回 `StopReason::Cancelled` 而不是 `StopReason::EndTurn`。智能体在单线程上运行，所以只有当正在执行的操作下一次进入等待（例如等网络）时，停止才会生效。

提示词运行时发送不带 JSON-RPC 请求 ID 的取消：

```json
{"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":"editor-session"}}
```

同一会话的提示词和扩展命令等待同一互斥锁。取消通知活动操作；API 失败仍可能返回 JSON-RPC 错误而非成功的取消结果。

## 常见问题

| 现象 | 检查内容 |
|---------|---------------|
| 命令出现在编辑器里，但在那里什么也没发生 | `/clear` 和 `/copy` 作用在智能体所在的机器上。`/new` 只报告一个退出请求。 |
| `/exit` 后宿主永远等待 | `/exit` 只报告意图；关闭子进程 stdin 结束 ACP。 |
| webhook 收不到请求 | ACP 没有 `--hook` 标志，也不启动 HTTP 监听器；请改用 `run` 守护进程。 |
| 找不到扩展方法 | 传输上发送 `_octomind/command`，命令带斜杠前缀如 `/info`。 |
| 没有用量或验证数据 | 保留通知的 `params._meta` 和结果的 `result._meta`。 |
| 没有启动响应 | 查看上面三个日志文件和捕获的启动 stderr。 |

## 智能体能力

`initialize` 响应公布：

- **协议版本**：`ProtocolVersion::LATEST`（内置 `agent_client_protocol` crate 支持的最新版本）。

- **智能体标识**：`agentInfo` = `{ name: "octomind", version: <crate version> }`。
- **会话管理**：`loadSession: true`——支持 `session/new` 和 `session/load`（按会话 ID 恢复）。

- **提示词**：`image: true`（内联 base64 图片）和 `embeddedContext: true`（内嵌文本资源和视频——见[提示词内容](#提示词内容)）。

- **MCP**：`http: true`——公布 HTTP 传输，使客户端提供 HTTP MCP 服务器。**不**支持 SSE，此类服务器静默跳过。

- **取消**：进行中的提示词可取消。
- **扩展命令**：`_meta["octomind.dev"] = { commands: true }` 表示支持 `octomind/command` 扩展方法（见[扩展命令](#扩展命令)）。

## 公布的斜杠命令

会话创建后智能体发送 `AvailableCommandsUpdate`，列出客户端可提供的斜杠命令。名称**不带**开头 `/`（客户端显示时自行添加）。这是 ACP 公布集合，与完整交互 CLI 命令集不同：

| 命令 | 输入提示 | 说明 |
|---------|-----------|-------------|
| `help` | — | 显示可用命令 |
| `role` | `<role_name>` | 查看或更改当前角色 |
| `model` | `<provider:model>` | 查看或更改当前 AI 模型 |
| `done` | — | 强制压缩对话上下文；有从会话学习的插件时还在后台启动经验提取 |
| `info` | — | 显示本会话 token 和成本明细 |
| `clear` | — | 清屏 |
| `copy` | `[last\|assistant\|user\|all]` | 复制最后一条回复到剪贴板 |
| `context` | `[all\|assistant\|user\|tool\|large]` | 显示会话上下文 |
| `list` | `[page]` | 列出所有可用会话 |
| `new` | `[title]` | 只报告一个退出请求；创建会话请用 `session/new` |
| `rename` | `[title]` | 设置会话的显示标题（不给标题则清除） |
| `reply` | `[N\|words]` | 把之前的某条回复作为引用文本返回 |
| `run` | `<command_name>` | 运行一个命令层 |
| `workflow` | `<workflow_name> [input]` | 列出 tap 工作流或运行其中一个 |
| `mcp` | `[info\|list\|full\|health\|dump\|validate]` | MCP 服务器管理 |
| `plan` | — | 显示当前计划 |
| `prompt` | `[template_name]` | 管理提示词模板 |
| `image` | `<path>` | 把图片附到下一条消息 |
| `video` | `<path>` | 把视频附到下一条消息 |
| `loglevel` | `[none\|info\|debug]` | 设置日志级别 |
| `report` | `[day\|week\|month] [here]` | 生成本会话详细用量报告；`day`、`week` 和 `month` 按天和项目涵盖交互 CLI 会话，`here` 仅当前项目 |
| `skill` | `[name\|pattern\|page]` | 列出、过滤或开关技能 |
| `effort` | `[none\|low\|medium\|high\|xhigh\|max]` | 查看或更改推理强度级别 |
| `schedule` | `[list\|add\|remove\|edit] [<id>] [when=...] [message=...] [every=...]` | 安排将来注入的消息 |
| `status` | `[agents\|monitors\|jobs]` | 显示活动中的智能体、MCP 任务和命令监视器 |
| `share` | — | 上传会话并打印可分享的 URL |
| `analyze` | — | 打印该会话的网页查看器 URL；它只在智能体所在的机器上有效 |
| `usage` | — | 显示已登录 Octomind 账户的花费和配额 |
| `login` | — | 启动 Octomind 账户登录流程 |
| `exit` | — | 报告请求退出；宿主仍负责关闭子进程 |

按 ACP 规范，斜杠命令作为普通 `session/prompt` 文本发送。智能体在 AI 流水线*之前*拦截任何以 `/` 开头的提示词，经会话命令处理器运行，以 `agent_message_chunk` 流式返回结果。`/done`（可带尾部指令，如 `/done now write tests`）最先被拦截：它压缩对话、报告状态块，若有尾部指令则继续按普通提示词处理。

例如经提示词通道请求 MCP 信息：

```json
{"jsonrpc":"2.0","id":5,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/mcp list"}]}}
```

参数示例见[会话命令](../reference/02-session-commands.zh-cn.md)参考。插件可以向列表添加自己的命令。`/done` 压缩对话，从会话学习的插件还会启动经验提取。`clear` 和 `copy` 在智能体所在的机器上运行：它们不会清你的编辑器，也不会复制到编辑器的剪贴板。`/reply` 以 JSON 文本返回引用回复；它无法填充编辑器输入框。

## 传给下游 MCP 服务器的会话上下文

这**不**属于与宿主的 ACP 握手。它是 Octomind 向下游 MCP 服务器发送的客户端信息。新式 MCP 请求按请求携带（即使在共享连接上，每次工具调用也指明自己的会话）；旧式兜底在 `initialize` 中携带。两种情况下 `capabilities.experimental.session` 形状如下：

```json
{
  "capabilities": {
    "experimental": {
      "session": {
        "role": "developer",
        "spec": "general",
        "project": "3f9a2c71d04b8e65",
        "session_id": "editor-session",
        "workdir": "/home/me/my-project",
        "git": true,
        "shell": true,
        "context_epoch": 1760697600000000000
      }
    }
  }
}
```

`project` 是 `workdir` 经 `octolib::utils::path_to_id` 哈希值，`workdir` 是会话锚定目录，`git` 表示 `workdir` 本身是否为 git 仓库根，`shell` 表示会话能否调用该服务器的 `shell` 工具，`context_epoch`（仅新式请求）在模型丢失已提供的工具结果时改变。字段细节和服务器遵循的规则见
[MCP 服务器开发](../dev/03-mcp-server-development.zh-cn.md#外部服务器的会话上下文)。

## 另请参阅

- [ACP 实现](../../src/acp/agent.rs)、[扩展分派](../../src/acp/commands.rs)和 [CLI 参数](../../src/commands/acp.rs)。

- [共享命令处理器](../../src/session/chat/session/commands/mod.rs)和 [ACP 子进程客户端](../../src/acp/driver.rs)。

- [WebSocket 服务器](01-websocket-server.zh-cn.md) — JSON 帧传输与共享事件形状。
- [守护进程模式与 Webhook 钩子](03-daemon-and-hooks.zh-cn.md) — 用 `run` 做外部注入。
- [编辑器集成](../usage/12-editor-integration.zh-cn.md) — 编辑器配置。
- [会话命令](../reference/02-session-commands.zh-cn.md) — 命令参数与示例。
