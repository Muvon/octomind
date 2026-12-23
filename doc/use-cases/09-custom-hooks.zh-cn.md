# 自定义钩子：面向 AI 智能体的 Webhook 脚本

用脚本支撑的 HTTP 监听器，通过自定义 webhook 钩子把外部事件变成发给运行中 Octomind 会话的消息。
本指南面向构建自定义集成的用户，涵盖配置、可执行脚本、请求元数据和故障排查。

> **`[[hooks]]` 与 `[[hook]]`——两套不同的系统**。本文讲的是 **HTTP webhook 钩子**（主配置中的
> `[[hooks]]`，复数）：外部 POST 请求运行你的脚本，当**退出码为 0 且 stdout 非空**时，输出注入会话。
> 这与护栏的 `[[hook]]`（单数，位于 `.agents/guardrails.toml`）无关，后者在工具结果之后运行，规则**相反**——
> **非零退出且 stdout 非空**时注入其 stdout。想要工具结果后的策略钩子，见[护栏](../usage/18-guardrails.zh-cn.md)。
> 本页只讲 webhook 监听器。

## 开始使用

下面的 shell 示例假定是类 Unix 系统，且已安装并配置好 Octomind。在项目中创建一个最小的可执行脚本：

```bash
mkdir -p hooks
cat > hooks/my-hook.sh <<'SH'
#!/bin/sh
set -eu
body=$(cat)
[ -n "$body" ] || exit 0
printf 'External event from %s:\n%s\nPlease summarize this event.\n' "$HOOK_NAME" "$body"
SH
chmod +x hooks/my-hook.sh
```

把下面内容添加到 Octomind 配置目录中的 `hooks.toml`。macOS/Linux 默认目录是
`~/.local/share/octomind/config`；Windows 是 `%LOCALAPPDATA%/octomind/config`。设置了
`OCTOMIND_DATA_DIR` 时用它的 `config` 子目录。设置了 `OCTOMIND_CONFIG_PATH` 时，把 `hooks.toml`
放在所选配置文件旁边。

```toml
[[hooks]]
name = "my-hook"
bind = "127.0.0.1:9876"
script = "./hooks/my-hook.sh"
timeout = 30
```

从含 `hooks/` 的项目目录启动。相对脚本路径以 Octomind 进程的工作目录解析；服务在别处启动时使用绝对脚本路径。

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

在另一个终端发送事件：

```bash
curl -i -X POST http://127.0.0.1:9876/events \
  -H 'Content-Type: text/plain' \
  --data-binary 'Build 42 passed.'
```

预期得到 HTTP `200`，正文为 `ok`。这表示脚本输出已入队，不表示 AI 已处理完。到运行中的会话里看回复。

## 配置并启用钩子

一个钩子由 HTTP 监听器、可执行脚本和会话收件箱组成。每个请求走如下路径：

```text
External System (HTTP POST only)
    |
    v
Hook HTTP Listener (bind address:port)
    |
    | passes raw HTTP body to stdin
    | passes headers as HOOK_HEADER_* env vars
    | passes method, path, query as env vars
    v
Your Script (any language, any logic)
    |
    | exit 0 + non-empty stdout → inject message into AI session  (HTTP 200 "ok")
    | exit 0 + empty stdout      → skipped                        (HTTP 204)
    | exit non-zero              → not injected; stderr logged at error level (HTTP 500)
    v
AI Agent Session (processes message with its configured role and tool grants)
```

HTTP 请求和 AI 看到的内容之间的一切都由你控制。

**监听器只接受 POST**。GET、PUT 或其他方法返回 `405 Method Not Allowed`，脚本不会运行。脚本无法设置响应正文：
stdout 进入会话收件箱。如果事件源要求质询响应，在把事件转发给 Octomind 之前由适配器或代理处理。

### 配置字段

| 字段 | 必填/默认 | 含义 |
|---|---|---|
| `name` | 必填 | `--hook` 选用的唯一标识 |
| `bind` | 必填 | 数字 IP 地址加端口，例如 `127.0.0.1:9876`；不能是主机名 |
| `script` | 必填 | 可执行文件路径；直接调用，不经 shell 命令解析 |
| `timeout` | `30` 秒 | 脚本执行时限；有效范围 `1`–`3600` |

配置加载会对全部已配置钩子校验字段非空、钩子名和 bind 字符串唯一、地址语法和超时范围。每个所选钩子绑定前，启动时检查其脚本存在且为普通文件；
Unix 还要求有可执行位。未选中的钩子不做这项文件系统检查。

用 `octomind run --hook NAME` 启用钩子；重复 `--hook` 可选多个。只有 `run` 有这个参数并启动 HTTP webhook 监听器。

### 让监听器保持运行

钩子监听器在交互和非交互的 `octomind run` 会话中都会启动，会话结束时停止。普通的非交互运行在没有定时条目和后台工作后退出。
用 `--daemon` 让它在两次 webhook 请求之间保持存活；进程退出后监听器消失，新的 HTTP 连接会失败，而不是到达某个会话。
无人值守的钩子驱动智能体用 `--daemon`。

stdin 是终端时，守护进程可以用空输入启动并空闲等待钩子。如果**没有** TTY 也没有管道 stdin，则运行会立即失败，并报错
`No input provided via stdin`。因此要管道传入一条初始消息：

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

## 观察传入事件

在 `--format jsonl` 模式下，每条出队的钩子消息在模型处理前会发出一条 `injected` 记录。对快速开始中的请求，
下面为便于阅读做了格式化（实际 JSONL 记录占一行）：

```json
{
  "type": "injected",
  "source_kind": "webhook",
  "source_label": "webhook my-hook",
  "content": "External event from my-hook:\nBuild 42 passed.\nPlease summarize this event.",
  "session_id": "my-agent"
}
```

多条待处理的收件箱消息可能在一个 AI 回合里一起处理。下游消费者可以匹配 `"type":"injected"` 和
`"source_kind":"webhook"`，区分钩子驱动的回合和用户回合。

## 编写事件适配器

这些脚本定义了示例输入结构，见下面的本地 POST 命令。请把你的服务发来的载荷适配成这些结构；Octomind 只提供原始请求体和元数据，不会解释特定服务的事件。
把每个脚本保存到现有的 `hooks/` 目录下，再用下面的多钩子配置启用。

### Python：Issue 跟踪适配器

把这个可执行文件保存为 `./hooks/jira.py`。

```python
#!/usr/bin/env python3
"""Process the issue-event input shape documented below."""
import json
import os
import sys

payload = json.load(sys.stdin)
event = os.environ.get("HOOK_HEADER_X_ISSUE_EVENT", "")

if event == "issue_created":
    issue = payload["issue"]
    key = issue["key"]
    summary = issue["fields"]["summary"]
    description = issue["fields"].get("description", "No description")
    priority = (issue["fields"].get("priority") or {}).get("name", "Unspecified")
    assignee = (issue["fields"].get("assignee") or {}).get("displayName", "Unassigned")

    print(f"""New issue {key} ({priority}): {summary}
Assigned to: {assignee}

Description:
{description}

Please:
1. Analyze if this issue relates to any recent code changes
2. Identify the relevant source files
3. Suggest an implementation approach if it's a feature, or root cause if it's a bug""")

elif event == "issue_updated":
    changelog = payload.get("changelog", {}).get("items", [])
    status_change = next((c for c in changelog if c["field"] == "status"), None)
    if status_change and status_change["toString"] == "In Review":
        key = payload["issue"]["key"]
        print(f"Issue {key} moved to In Review. Please review the associated code changes.")
    else:
        sys.exit(0)  # Ignore other updates (empty stdout -> HTTP 204)
else:
    sys.exit(0)  # Ignore unknown events (empty stdout -> HTTP 204)
```

### Node.js：聊天提及适配器

把这个可执行文件保存为 `./hooks/slack.js`。

```javascript
#!/usr/bin/env node
const payload = JSON.parse(require('fs').readFileSync(0, 'utf8'));

// Only react to app mentions
if (payload.event?.type !== 'app_mention') {
  process.exit(0);
}

const user = payload.event.user;
const text = payload.event.text.replace(/<@[A-Z0-9]+>/g, '').trim();
const channel = payload.event.channel;

console.log(`Chat request from <@${user}> in #${channel}:

${text}

Summarize the request concisely. Do not send a reply to the chat service.`);
```

### Bash：推送事件适配器

把这个可执行文件保存为 `./hooks/github-push.sh`，供下面的多钩子配置使用。

```bash
#!/bin/bash
set -euo pipefail
# Requires jq. Minimal hook: extract essentials, let the AI figure out the rest

payload=$(cat)
branch=$(printf '%s' "$payload" | jq -r '.ref | sub("^refs/heads/"; "")')

# Only care about main and develop
case "$branch" in
  main|develop) ;;
  *) exit 0 ;;
esac

commits=$(printf '%s' "$payload" | jq -r '.commits[] | "- \(.message) (\(.author.name))"')
files=$(printf '%s' "$payload" | jq -r '.commits[] | (.added[]?, .modified[]?, .removed[]?)' | sort -u)

echo "Push to $branch:
$commits

Files changed:
$files

Review these changes for issues."
```

### Ruby：自定义监控告警

把这个可执行文件保存为 `./hooks/alerts.rb`。

```ruby
#!/usr/bin/env ruby
require 'json'

payload = JSON.parse($stdin.read)
severity = payload['severity']
service = payload['service']
message = payload['message']
metrics = payload['metrics'] || {}

# Only alert on warning and critical
exit 0 unless %w[warning critical].include?(severity)

puts <<~MSG
  #{severity.upcase} alert from #{service}: #{message}

  Metrics: #{metrics.map { |k, v| "#{k}=#{v}" }.join(', ')}

  Please:
  1. Check the #{service} source code for potential causes
  2. Look at recent changes that might have caused this
  3. Suggest immediate mitigation steps
MSG
```

### Go：编译型部署适配器

把下面内容保存为 `hooks/deploy.go`。Go 源码不能带 shebang；编译它，并把生成的可执行文件配置为钩子的 `script`：

```bash
go build -o hooks/deploy hooks/deploy.go
```

```go
package main

import (
    "encoding/json"
    "fmt"
    "io"
    "os"
)

type DeployEvent struct {
    Environment string `json:"environment"`
    Version     string `json:"version"`
    Status      string `json:"status"`
    Services    []struct {
        Name   string `json:"name"`
        Health string `json:"health"`
    } `json:"services"`
}

func main() {
    data, err := io.ReadAll(os.Stdin)
    if err != nil {
        fmt.Fprintln(os.Stderr, err)
        os.Exit(1)
    }
    var event DeployEvent
    if err := json.Unmarshal(data, &event); err != nil {
        fmt.Fprintln(os.Stderr, err)
        os.Exit(1)
    }

    if event.Status != "completed" {
        return // Ignore incomplete deployments: empty stdout produces HTTP 204.
    }

    unhealthy := []string{}
    for _, s := range event.Services {
        if s.Health != "healthy" {
            unhealthy = append(unhealthy, s.Name)
        }
    }

    if len(unhealthy) > 0 {
        fmt.Printf("Deploy %s to %s completed but %d services unhealthy: %v\n",
            event.Version, event.Environment, len(unhealthy), unhealthy)
        fmt.Println("\nInvestigate the unhealthy services and suggest fixes.")
    } else {
        fmt.Printf("Deploy %s to %s successful. All %d services healthy.\n",
            event.Version, event.Environment, len(event.Services))
        fmt.Println("\nRun a quick smoke test on the key API endpoints.")
    }
}
```

## 运行多个钩子

Python、Node.js、Bash 和 Ruby 示例需要各自的解释器；Bash 适配器还需要 `jq`。启动前给脚本加可执行权限：

```bash
chmod +x hooks/jira.py hooks/slack.js hooks/github-push.sh hooks/alerts.rb
```

把这些条目添加到配置目录的 `hooks.toml`。每个脚本路径都相对于启动目录：

```toml
[[hooks]]
name = "github"
bind = "127.0.0.1:9001"
script = "./hooks/github-push.sh"
timeout = 30

[[hooks]]
name = "jira"
bind = "127.0.0.1:9002"
script = "./hooks/jira.py"
timeout = 30

[[hooks]]
name = "monitoring"
bind = "127.0.0.1:9003"
script = "./hooks/alerts.rb"
timeout = 15

[[hooks]]
name = "slack"
bind = "127.0.0.1:9004"
script = "./hooks/slack.js"
timeout = 10
```

```bash
printf '%s\n' 'Standby for adapter events.' | \
  octomind run --name ops-agent --daemon --format jsonl \
  --hook github \
  --hook jira \
  --hook monitoring \
  --hook slack
```

这样，一个 AI 智能体就接入了四个事件源，每个事件源都有用各自语言编写的脚本。每个钩子绑定不同端口（`bind` 地址必须唯一）。
事件进入同一对话，受其正常的上下文和压缩限制。脚本可能并发运行；不要依赖 HTTP 到达顺序来串行化副作用。

### 测试每个适配器

向绑定地址发送 POST，在会话的 JSONL 流中观察注入的回合：

```bash
curl -X POST http://127.0.0.1:9001/ \
  -H 'Content-Type: application/json' \
  -d '{"ref":"refs/heads/main","commits":[{"message":"smoke test","author":{"name":"CI"},"modified":["README.md"]}]}'
```

其他三个适配器使用对应的测试数据：

```bash
curl -i -X POST http://127.0.0.1:9002/ \
  -H 'Content-Type: application/json' -H 'X-Issue-Event: issue_created' \
  -d '{"issue":{"key":"APP-42","fields":{"summary":"Login fails","description":"Login returns 500","assignee":null}}}'
curl -i -X POST http://127.0.0.1:9004/ \
  -H 'Content-Type: application/json' \
  -d '{"event":{"type":"app_mention","user":"U42","channel":"C42","text":"Review the latest changes"}}'
curl -i -X POST http://127.0.0.1:9003/ \
  -H 'Content-Type: application/json' \
  -d '{"severity":"warning","service":"api","message":"Latency increased","metrics":{"p95_ms":800}}'
```

要使用编译好的 Go 适配器，添加其配置并启用：

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 30
```

```bash
printf '%s\n' 'Standby for deployment events.' | \
  octomind run --name deploy-agent --daemon --format jsonl --hook deploy
```

```bash
curl -i -X POST http://127.0.0.1:9005/ \
  -H 'Content-Type: application/json' \
  -d '{"environment":"staging","version":"1.2.3","status":"completed","services":[{"name":"api","health":"unhealthy"}]}'
```

`200` 加正文 `ok` 表示脚本注入了消息；`204` 表示以 0 退出且 stdout 为空（被过滤）；`500` 表示脚本非零退出或执行失败（查看错误日志）。
在智能体的 `--format jsonl` 输出中应看到 `source_kind` 等于 `webhook` 的 `injected` 记录。

## 脚本设计模式

### 尽早过滤，并打印完整的请求

以 0 退出且不输出 stdout，即可干净地忽略事件。诊断错误写到 stderr，stdout 只留给要让 AI 处理的消息。
对只接受推送事件的脚本，在处理请求体之前放置下面代码：

```bash
[ "${HOOK_HEADER_X_GITHUB_EVENT:-}" = "push" ] || exit 0
```

上面的适配器包含事件标识、相关细节和具体请求。打印聊天事件并不会向该聊天服务回复；如有需要，配置必要工具并明确要求投递。

### 打印前先校验签名

监听器本身不对请求做认证。对在 `X-Hub-Signature-256` 中使用 SHA-256 HMAC 约定的适配器，下面这个完整的 Python 脚本在缺少密钥或签名无效时失败。
它读一次请求体，验证这些确切字节，然后解析：

```python
#!/usr/bin/env python3
import hashlib
import hmac
import json
import os
import sys

secret = os.environ.get("WEBHOOK_SECRET")
if not secret:
    sys.exit("WEBHOOK_SECRET is required")
body = sys.stdin.buffer.read()
signature = os.environ.get("HOOK_HEADER_X_HUB_SIGNATURE_256", "")
expected = "sha256=" + hmac.new(secret.encode(), body, hashlib.sha256).hexdigest()
if not hmac.compare_digest(signature, expected):
    sys.exit("Invalid webhook signature")
payload = json.loads(body)
print(f"Verified event: {payload['message']}\nPlease summarize it.")
```

保存为 `hooks/signed.py`，加可执行权限，并把共享的 `WEBHOOK_SECRET` 提供给 Octomind 进程。
`WEBHOOK_SECRET` 是本脚本定义的，不是 Octomind 配置字段。本地测试时两个终端可以用下面的显式测试密钥：

```bash
chmod +x hooks/signed.py
export WEBHOOK_SECRET='local-test-only'
```

```toml
[[hooks]]
name = "signed"
bind = "127.0.0.1:9006"
script = "./hooks/signed.py"
timeout = 30
```

```bash
printf '%s\n' 'Standby for signed events.' | \
  octomind run --name signed-agent --daemon --format jsonl --hook signed
```

在发送端终端：

```bash
export WEBHOOK_SECRET='local-test-only'
body='{"message":"Build 42 passed"}'
signature=$(printf '%s' "$body" | python3 -c \
  'import hashlib,hmac,os,sys; print("sha256="+hmac.new(os.environ["WEBHOOK_SECRET"].encode(),sys.stdin.buffer.read(),hashlib.sha256).hexdigest())')
curl -i -X POST http://127.0.0.1:9006/ \
  -H 'Content-Type: application/json' \
  -H "X-Hub-Signature-256: $signature" --data-binary "$body"
```

### 给脚本更多处理时间

如有需要，可以提高编译版部署适配器现有条目的超时时间：

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 120
```

替换原来的 `deploy` 条目；不要追加重复条目。超时涵盖写入脚本 stdin 和等待输出，不含 AI 的回复，也不含此前的 HTTP 请求体上传。
超时后监听器返回 `504` 并杀掉直接子进程；不保证清理脚本启动的后代进程。

## 常见问题

**为什么启动时提示 `No input provided via stdin`**？非 TTY 的守护进程启动需要非空的管道提示词。使用“开始使用”中完整的管道启动命令。

**为什么在监听前启动失败**？检查所选钩子名存在、脚本可执行、解释器已安装、数字绑定地址空闲。名称和 bind 字符串在配置中必须唯一。

**为什么监听器停了**？监听器随 `run` 会话存活。需要在请求之间等待的无人值守进程用 `--daemon`；交互式的
`run --hook` 也能在提示符处等待。普通非交互运行在没有待执行的定时条目和后台工作之后，可能会退出。

**为什么 curl 里没有 AI 回复**？HTTP 响应只确认脚本执行和收件箱写入。回复请看会话输出。钩子脚本不能自己决定 HTTP 响应正文或状态码。

**为什么事件被跳过或拒绝**？stdout 为空或仅含空白且退出码为 0 时返回 `204`。非零退出返回 `500` 并记录 stderr。
无效 JSON 由你的脚本负责处理。没有监听器级的重放去重：如果事件发送方会重试请求，请在适配器中实现。

对快速开始钩子测试过滤和仅限 POST 的规则：

```bash
curl -i -X POST http://127.0.0.1:9876/events --data-binary ''
curl -i http://127.0.0.1:9876/events
```

在该监听器运行期间，它们分别返回 `204` 和 `405`。

## 监听器参考

**返回给调用方的 HTTP 状态码：**

| 情形 | 状态 | 是否注入 |
|---|---|---|
| 非 POST 方法 | `405 Method Not Allowed` | 否——脚本未运行 |
| 无法读取请求体 | `400 Bad Request` | 否 |
| 脚本退出 0，stdout 非空 | `200 OK`（正文 `ok`） | 是 |
| 脚本退出 0，stdout 为空或仅含空白 | `204 No Content` | 否——跳过 |
| 脚本非零退出 / 启动失败 / 输出 IO 错误 | `500 Internal Server Error` | 否；非零退出记录 stderr，其他失败记录错误 |
| 脚本运行超过 `timeout` | `504 Gateway Timeout` | 否 |

### 请求环境变量

脚本继承 Octomind 进程环境，外加以下与请求相关的变量：

| 变量 | 示例 | 说明 |
|----------|---------|-------------|
| `HOOK_NAME` | `jira-webhook` | 触发的钩子 |
| `HOOK_METHOD` | `POST` | HTTP 方法 |
| `HOOK_PATH` | `/webhook/jira` | 请求路径 |
| `HOOK_QUERY` | `token=abc` | 查询字符串 |
| `HOOK_CONTENT_TYPE` | `application/json` | Content-Type 头 |
| `HOOK_SESSION` | `my-agent` | 会话名 |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` | 任意请求头，形式为 `HOOK_HEADER_*` |

用它们在单个脚本里路由不同事件类型、校验签名或按来源过滤。

请求头名转为大写，连字符变为下划线：`X-Issue-Event` 变成 `HOOK_HEADER_X_ISSUE_EVENT`。只导出可表示为文本的头值。
接受任意 POST 路径；需要路由时在脚本中用 `HOOK_PATH` 和 `HOOK_QUERY`。`0.0.0.0` 绑定所有 IPv4 接口；
示例为本地调用方绑定回环地址。

实现：[HTTP 监听器和脚本执行](../../src/session/webhook_listener.rs)、[配置校验](../../src/config/validation.rs)和
[CLI 会话生命周期](../../src/session/chat/session/main_loop.rs)。

## 另请参阅

- [守护进程与钩子](../integration/03-daemon-and-hooks.zh-cn.md)
- [事件驱动智能体](02-event-driven-agent.zh-cn.md)
- [护栏](../usage/18-guardrails.zh-cn.md)
- [环境变量](../reference/04-environment-variables.zh-cn.md)
