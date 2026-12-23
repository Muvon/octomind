# 守护进程模式与 Webhook 钩子：运行后台 AI 智能体

你可以把 Octomind 作为响应外部事件的常驻守护会话来运行，并用 `octomind send` 或 HTTP webhook 钩子把工作排入队列。
本指南面向自动化编写者。

## 守护进程模式

从终端启动一个处理完后仍存活、可接收注入消息的会话：

```bash
octomind run --name ci-watcher --daemon --format jsonl
```

| 参数 | 用途 |
|------|---------|
| `--name` | 可选。不给时会话使用自动生成的名称。如果想用 `octomind send` 注入消息，请给一个稳定名称。 |
| `--daemon` | 首个回合后保持会话存活，等待注入消息。 |
| `--format <plain\|jsonl>` | stdin 是终端时选择非交互输出。程序消费方推荐 `jsonl`；`plain` 也可以。 |
| `--hook <NAME>` | 启用一个已配置的 webhook 监听器。可重复。 |

`--daemon` 在非交互循环中生效。当你传了任意 `--format` 值，或 stdin 不是 TTY 时，会话即为非交互
（`is_interactive_session = format.is_none() && stdin.is_terminal()`）。因此在终端中要传
`--format plain` 或 `--format jsonl`；stdin 走管道时 `--format` 可省略。

对管道、服务或后台 shell 任务，请提供非空的初始提示词。进程在启动监听器前会把 stdin 读到 EOF；即使有
`--daemon`，`/dev/null` 和空管道也会失败。`--daemon` 让进程保持存活，但不会把它从终端分离：

```bash
printf '%s\n' 'Wait for CI events and summarize each event.' | \
  octomind run --name ci-watcher --daemon --format jsonl >ci-watcher.jsonl 2>ci-watcher.log &
ci_watcher_pid=$!
```

用完该后台进程后，在同一个 shell 中停止它：

```bash
kill -TERM "$ci_watcher_pid"
```

在 Unix 上，SIGTERM 会清理 MCP 服务器并以状态 130 退出。这是终止进程，而不是请求完成当前 AI 回合；
可能留下一个 IPC 文件，下次绑定时清理。

不带 `--daemon` 时，非交互运行仍会等待待定的定时任务、monitor、智能体、分离的 shell 任务和 tap 运行，
这些工作做完后退出。普通的模型调用失败会被报告，守护进程继续监听，但启动错误或其他向上传播的错误仍可能终止进程。

### 其他长期存活的后台会话

`octomind run --daemon` 并不是唯一的长期存活入口——`octomind server`（WebSocket）和 `octomind acp`
也运行持久会话，但与你的交互方式不同：

- **`octomind server`** — WebSocket 服务器（见 [WebSocket 服务器](01-websocket-server.zh-cn.md)）。
  客户端通过 WebSocket 连接发送消息；没有注入套接字，也不支持 `--hook`。

- **`octomind acp`** — Agent Client Protocol 桥接。ACP 客户端通过 stdio 驱动会话；`octomind acp`
  没有 `--hook` 参数，也不暴露 `octomind send` 套接字。

所有入口点共享同一套内部收件箱抽象，但只有 `octomind run` 绑定下面介绍的外部 `octomind send` 和
`--hook` webhook 监听器。

在 Unix 上，确认运行中的进程是 Octomind 0.80.2 或更高版本；更旧的版本可能在收到 SIGHUP 时终止。
保存配置后向守护进程发送 `kill -HUP <pid>`。守护进程和进行中的回合会继续运行；下一个收件箱回合使用已接受的改动。
被拒绝的重载保留上一次接受的配置，webhook 定义（`[[hooks]]`）的改动需要重启。见
[配置重载](../usage/03-configuration.zh-cn.md#reload-a-running-process-unix)。

### 发送消息

按名称向运行中的会话注入消息。可以作为参数传入，也可以经 stdin 管道传入：

```bash
# As an argument
octomind send --name ci-watcher "Check the build status"

# Or piped from stdin
echo "Check the build status" | octomind send --name ci-watcher
```

发送成功只确认已入队，不表示 AI 已完成；回复请看守护进程输出。监听器会在连接上回复结果：成功时回复 `ok\n`，失败时回复
`error: ...\n`；`send` 命令收到错误时会以非零状态退出。如果没有该名称的会话在运行，`send` 立即失败。
错误中的端点取决于你的运行时目录和用户 ID：

```text
no running session named 'ci-watcher' (socket not found at "/tmp/octomind-1000/ci-watcher.sock")
```

### IPC 端点

每个运行中的会话按名称暴露一个 IPC 端点，供 `octomind send` 连接：

| 平台 | 端点 | 备注 |
|----------|----------|-------|
| Unix（macOS/Linux） | `$XDG_RUNTIME_DIR/octomind/<name>.sock` 处的 Unix 套接字（兜底：`<system tmp>/octomind-<uid>/<name>.sock`） | PID 写入 `<name>.pid` |
| Windows | 命名管道 `\\.\pipe\octomind-<name>` | — |

过长的 Unix 套接字名会被缩短并追加哈希，以满足平台路径长度限制；`send` 推导出同样的文件名。
发送方要以同一操作系统用户、同样的运行时环境运行。`OCTOMIND_DATA_DIR` 不会移动这些本机端点。
避免两个存活的 `run` 进程使用同一会话名。

这些文件在会话启动时创建，会话退出时自动清理（崩溃遗留的套接字在下次绑定时删除）。注入的消息会被去除首尾空白；
空消息以 `error: empty message` 拒绝。

## Webhook 钩子

HTTP webhook 监听器会把请求载荷交给脚本处理，再把脚本的输出注入会话。

### 配置

下面的 Bash 示例需要 `jq`，会创建一个本地可执行脚本。在你将要启动守护进程的目录中运行它：

```bash
mkdir -p hooks
cat >hooks/process-github-push.sh <<'SH'
#!/bin/bash
set -euo pipefail
jq -er '"New push to \(.repository.full_name) (\(.ref | sub("^refs/heads/"; ""))) by \(.pusher.name): \(.commits | length) commit(s). Please review the changes."'
SH
chmod +x hooks/process-github-push.sh
```

把此条目添加到 Octomind 数据目录（`OCTOMIND_DATA_DIR`，或 macOS/Linux 的 `~/.local/share/octomind`、
Windows 的 `%LOCALAPPDATA%/octomind`）下的 `config/config.toml`。相对脚本路径以进程启动目录解析；服务部署请用绝对路径。

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/process-github-push.sh"
timeout = 30
```

| 字段 | 类型 | 默认值 | 说明 |
|-------|------|---------|-------------|
| `name` | string | 必填 | 钩子的唯一标识（由 `--hook` 引用）。在 `[[hooks]]` 中必须唯一。 |
| `bind` | string | 必填 | HTTP 监听器的 `address:port`。必须能解析为套接字地址，并在 `[[hooks]]` 中唯一。 |
| `script` | string | 必填 | 可执行脚本的路径 |
| `timeout` | u64 | 30 | 脚本超时秒数（必须 > 0，最大 3600） |

> **启动校验**。配置校验会拒绝重复的钩子名、重复的绑定地址、空或无效的绑定地址，以及超出 `1..=3600` 的超时。
> 启用钩子时，绑定前还会再校验一次：绑定地址必须能解析，脚本必须存在且为普通文件，Unix 上还必须可执行
> （`chmod +x`）。任何失败都会中止会话启动，所以漏掉 `chmod +x` 是启动错误，而不是悄无声息地什么都不做。

### 启用钩子

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push
```

要启用两个监听器，先添加另一个名称和绑定地址都唯一的配置条目：

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/process-github-push.sh"
timeout = 30
```

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push --hook github-push-secondary
```

这些启动示例假定 stdin 是终端。后台服务请使用上面的非空管道。只有 `run` 启动这些监听器；见上面的传输方式对比。

### 脚本接口

只有 **POST** 请求会调用脚本。非 POST 请求在脚本启动*之前*就以 `405` 拒绝，所以 `HOOK_METHOD`（见下）实际上总是 `POST`。

当 POST 到达时：

| 通道 | 内容 |
|---------|---------|
| **stdin** | 原始 HTTP 请求体 |
| **stdout** | 要注入会话的消息（退出码为 0 时） |
| **stderr** | 错误信息（非零退出时记录） |

**退出码：**

- `0` — 成功。stdout 会**修剪**（去掉首尾空白）后作为 user 消息注入。如果 stdout **修剪后为空，什么都不注入**，
  监听器返回 `204`——即使退出码为 0。

- 非零 — 失败。记录 stderr，监听器返回 `500`。

### HTTP 响应约定

外部发送方（GitHub、Slack 等）可以按这些状态码解读：

| 状态 | 含义 |
|--------|---------|
| `200 ok` | 脚本成功；修剪后的 stdout 已注入会话 |
| `204` | 脚本成功但输出为空；未注入任何内容 |
| `400` | 读取请求体失败 |
| `405` | 非 POST 请求被拒绝（脚本未运行） |
| `500` | 脚本启动失败、遇到 I/O 错误或非零退出 |
| `504` | 脚本超过 `timeout` 秒并被终止 |

> **排查“为什么我的消息没注入？”** 如果发送方记录到 `204`，说明脚本运行正常但（修剪后）什么都没打印——检查它是否真的 echo 了消息。
> `405` 表示请求到达了监听器但不是 POST。

### 环境变量

钩子脚本可用：

| 变量 | 说明 |
|----------|-------------|
| `HOOK_NAME` | 钩子标识 |
| `HOOK_METHOD` | HTTP 方法——总是 `POST`（非 POST 请求到不了脚本） |
| `HOOK_PATH` | 请求路径 |
| `HOOK_QUERY` | 查询字符串 |
| `HOOK_CONTENT_TYPE` | Content-Type 头 |
| `HOOK_SESSION` | 会话名 |
| `HOOK_HEADER_*` | 每个 HTTP 请求头（转大写，连字符变下划线） |

### 测试 GitHub 推送载荷

守护进程运行时，在另一个终端发送本地测试事件：

```bash
curl -i 'http://127.0.0.1:9876/push?source=local' \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' \
  --data '{"repository":{"full_name":"example/demo"},"ref":"refs/heads/main","pusher":{"name":"alice"},"commits":[{"id":"abc123"}]}'
```

预期得到 HTTP `200` 和 `ok`，随后守护进程输出中出现一个注入回合。脚本可以用 `HOOK_HEADER_X_GITHUB_EVENT`
读取自定义头，用 `HOOK_PATH=/push` 读取路径，用 `HOOK_QUERY=source=local` 读取查询串。所有路径都接受 POST；
没有可配置的路由过滤。监听器不校验 webhook 签名，也不提供 TLS/认证。这个本地示例不做任何签名校验；接收远程事件之前，
在脚本或代理服务器中加上。钩子的 `200` 只确认已入队，不表示 AI 的工作已完成。

## 统一收件箱

所有注入的消息都经过统一的收件箱系统。每个会话有自己隔离的队列，支持异步通知。

**消息来源：**

- **Schedule** — `schedule` 工具的定时消息
- **Monitor** — `monitor` 工具的有界输出批次
- **BackgroundJob** — 已完成的分离 shell 任务
- **TapRun** — 已完成的 tap 运行任务
- **Skill** — 需要注入内容的技能激活
- **SkillValidator** — 技能验证结果
- **Inject** — 经 `octomind send` 的外部注入
- **Webhook** — HTTP webhook 请求
- **GuardrailHook** — 护栏结果后 `[[hook]]` 脚本的输出（见[护栏](../usage/18-guardrails.zh-cn.md)）

- **GuardValidator** — 护栏回合结束 `[[validator]]` 的输出（见[护栏](../usage/18-guardrails.zh-cn.md)）

在回合边界，队列从队首开始取出。连续的系统托管结果可以合并到一个 AI 回合；带有人工输入性质的注入（`send` 和 webhook）则各占一个回合。
在活动回合中，运行时可以先消费队列靠后的系统结果，而让新的用户任务保持待处理。同一 monitor 的重复待处理输出会合并并限量，
所以这不是严格的“一个事件一个回合”FIFO 约定。

## 常见问题

| 现象 | 检查内容 |
|---------|---------------|
| `No input provided via stdin` | 管道传入非空的初始提示词；即使是守护进程，空 stdin 也会被拒绝。 |
| `send` 找不到会话 | 使用存活的 `run` 会话、确切名称、同一操作系统用户和运行时目录。 |
| 启动时钩子失败 | 检查名称/绑定唯一、可执行脚本存在、端口可用。 |
| HTTP `204` | 脚本只输出了空白或没有 stdout；打印你要注入的消息。 |
| HTTP `405` | 发送 POST，如上面的 `curl --data` 示例。 |
| HTTP `500` 或 `504` | 查看脚本 stderr 和超时；超时涵盖脚本 I/O，不含请求体上传。 |
| HTTP `200` 但还没有 AI 回答 | 消息已入队；查看守护进程的流和当前工作。 |

## 另请参阅

- [run 参数](../../src/commands/run.rs)、[监听器启动](../../src/session/chat/session/main_loop.rs)和
  [send 命令](../../src/commands/send.rs)。

- [HTTP 钩子实现](../../src/session/webhook_listener.rs)、[钩子校验](../../src/config/validation.rs)和
  [收件箱批处理](../../src/session/inbox.rs)。

- [自定义钩子](../use-cases/09-custom-hooks.zh-cn.md) — 更多钩子脚本示例。
- [WebSocket 服务器](01-websocket-server.zh-cn.md) — 经 WebSocket 的远程会话。
- [ACP 协议](02-acp-protocol.zh-cn.md) — stdio 会话和后台收件箱更新。
- [护栏](../usage/18-guardrails.zh-cn.md) — 护栏脚本，与 HTTP `[[hooks]]` 不同。
