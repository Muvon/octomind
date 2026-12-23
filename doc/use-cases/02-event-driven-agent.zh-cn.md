# 事件驱动 webhook：在 GitHub 事件上运行 AI 智能体

本指南介绍如何把外部 HTTP 事件（例如 GitHub webhook）接入一个运行着 AI 智能体的持久 Octomind 会话，内容包括 webhook 脚本的编写、守护进程的启动、手动发送消息以及投递问题的排查。

## 开始使用

运行这些 shell 示例需要 Bash、`jq`，以及已经安装并完成认证的 Octomind。请在希望智能体检查的代码检出目录中启动它。需要注意的是，收到 webhook 并不会拉取或更新这份检出。

### 架构

```text
GitHub/Slack/PagerDuty
    |
    | HTTP POST
    v
Webhook Hook (HTTP listener on port 9876)
    |
    | stdin: raw HTTP body
    v
Hook Script (github-push.sh)
    |
    | stdout: message for AI (only on exit 0)
    v
Daemon Session Inbox
    |
    v
AI processes event, takes action
```

**收件箱**是守护进程的待处理事件队列。当钩子脚本以 0 退出且输出非空时，它的 stdout 会作为**下一条用户消息**加入会话，AI 会在下一回合作出回应，就像是你在交互界面中亲手输入的一样。当外部事件排到队首时，守护进程会把每个事件当作一个单独的用户回合来处理。

## 编写钩子脚本

在检出目录中创建 `hooks/github-push.sh`，内容如下：

```bash
mkdir -p hooks
```

脚本与监听器之间的约定很简单，结果由脚本的**退出码**决定：

- **退出码为 0 且 stdout 非空** — 去掉首尾空白后的 stdout 会作为下一条用户消息注入，监听器返回 `200 ok`。
- **退出码为 0 但 stdout 为空** — 不注入任何内容，监听器返回 `204 No Content`。
- **退出码非零** — 不注入任何内容，监听器返回 `500`，并以 error 级别记录脚本的 stderr。

如果想有意忽略某个事件，请以 `0` 退出且不打印任何内容，这样发送方会收到 `204`。非零退出应当只用于脚本确实出错的情况，因为它会返回 `500`，还可能触发发送方的重试或告警策略。

```bash
#!/bin/bash
# ./hooks/github-push.sh
set -euo pipefail

payload=$(cat)

repo=$(echo "$payload" | jq -r '.repository.full_name')
branch=$(echo "$payload" | jq -r '.ref' | sed 's|refs/heads/||')
pusher=$(echo "$payload" | jq -r '.pusher.name')
commits=$(echo "$payload" | jq -r '.commits | length')

# Only react to main branch
if [ "$branch" != "main" ]; then
  exit 0  # Empty stdout = nothing injected (sender gets HTTP 204)
fi

# Show up to 20 distinct paths across all commits in the payload
files=$(printf '%s' "$payload" |
  jq -r '.commits[] | (.added[]?, .modified[]?, .removed[]?)' |
  sort -u | sed -n '1,20p')

cat <<EOF
Push to $repo/$branch by $pusher ($commits commits).

Changed files:
$files

Please:
1. Review the changes for potential issues
2. Check if any tests might be affected
3. Summarize the changes in 2-3 sentences
EOF
```

给脚本加上可执行权限：

```bash
chmod +x ./hooks/github-push.sh
```

## 配置钩子

把下面这段配置添加到 Octomind 配置目录中的某个 `.toml` 文件里。如果覆盖了数据目录，配置目录就是 `$OCTOMIND_DATA_DIR/config`；否则在 Linux 和 macOS 上是 `~/.local/share/octomind/config`，在 Windows 上是 `%LOCALAPPDATA%/octomind/config`。脚本的相对路径以进程的工作目录为基准进行解析。

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/github-push.sh"
timeout = 30
```

每个钩子都需要一个**唯一的 `name`** 和一个**唯一的 `bind` 地址**。`bind` 必须是数字形式的 IP 加端口（例如 `127.0.0.1:9876`），`script` 不能为空，`timeout` 必须在 1 到 3600 秒之间（默认为 30）。Octomind 会在启动时校验这些规则，只要违反任何一条就拒绝启动。被激活的钩子脚本必须存在且是一个文件，在 Unix 上还必须可执行。

## 启动守护进程

```bash
printf 'Wait for events and review the local checkout when requested.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl --hook github-push
```

`--daemon` 让非交互式会话持续运行，等待收件箱中的工作。如果需要机器可读的输出，请使用 `--format jsonl`。当 stdin 是终端时，可以省略初始提示词；当 stdin 不是终端时（包括 `/dev/null`），启动时必须像上面那样提供一个非空的提示词。`--name` 是可选参数，但它能让发送方使用一个可预期的会话名称；再次使用同一名称会恢复已有的历史记录。

## 投递事件

在另一个终端中发送下面这个本地示例请求。`200` 响应只表示事件已经排队，并不表示 AI 审查已经完成：

```bash
curl -i http://127.0.0.1:9876/ \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' \
  --data '{
    "repository":{"full_name":"example/project"}, "ref":"refs/heads/main",
    "pusher":{"name":"ci"},
    "commits":[{
      "added":["src/lib.rs"], "modified":["src/main.rs"], "removed":["src/old.rs"]
    }]
  }'
```

监听器只实现了普通的 HTTP POST 处理，既不校验 webhook 签名，也不提供 TLS。如果发送方来自外部，请把认证和 TLS 放在入口代理上，再将验证通过的请求转发给这个只监听回环地址的监听器。如果你想在脚本中实现发送方校验，脚本可以拿到请求头。

### 多个钩子

重复使用 `--hook` 参数，可以同时激活多个已配置的钩子。例如，可以用同一个脚本再添加第二个监听器（上面的 `github-push` 配置块保留一份即可）：

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/github-push.sh"
timeout = 15
```

启动下面这个替代进程之前，请先停掉第一个守护进程，因为两者都会在 9876 端口上激活监听器：

```bash
printf 'Wait for push events.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl \
      --hook github-push --hook github-push-secondary
```

### 手动注入消息

除了使用 webhook，你也可以直接注入消息：

```bash
echo "Summarize what happened in the last hour" | octomind send --name code-monitor
```

`octomind send` 通过每个会话专属的 Unix 套接字（`<run_dir>/<stem>.sock`，过长的名称会被缩短并做哈希处理）连接到正在运行的会话，在 Windows 上则通过命名管道（`\\.\pipe\octomind-<name>`）连接。只有当**同名的守护进程或会话正在运行**时它才能工作，否则会报错 `no running session named '<name>'` 并失败。消息内容不能为空；`send` 会读回结果，成功时为 `ok`，失败时为错误字符串。（消息也可以直接作为参数传入，而不必通过 stdin 管道传递。）CLI 打印的只是发送回执，而不是 AI 的回复：

```bash
octomind send --name code-monitor 'Summarize the events received so far.'
```

在 Unix 上，如果设置了 `$XDG_RUNTIME_DIR`，`run_dir` 就是 `$XDG_RUNTIME_DIR/octomind`；否则是系统临时目录下的 `octomind-<uid>`。该目录只在本机有效，并不位于 `OCTOMIND_DATA_DIR` 之下。

### 响应后台工作

后台智能体和 tap 的结果同样通过收件箱送达，参见[多智能体委派](05-multi-agent-delegation.zh-cn.md)。这类结果是由系统管理的后续处理，可能会被合并成一批；而 webhook 和 `send` 发来的内容则各自作为单独的用户回合。在 JSONL 输出中，每条收件箱消息都会产生一个 `injected` 事件，其中包含 `source_kind`、`source_label`、`content` 和 `session_id`。

## 常见问题

- **为什么启动时提示没有输入？** 当 stdin 不是终端时，请像上面那样通过管道传入启动提示词。
- **为什么钩子在开始监听之前就失败了？** 请检查所选的钩子是否存在、脚本是否可执行、端口是否空闲。只有用 `--hook` 指定名称的钩子才会被激活。
- **为什么审查还没开始就收到了 HTTP 200？** 它只确认脚本输出已经进入内存中的收件箱，既不是持久化的投递回执，也不代表 AI 已经处理完成。进程退出后，收件箱中尚未处理的消息不会保留。
- **为什么某个回合失败了，守护进程却还在运行？** 守护进程遇到 API 响应失败时只记录日志，然后继续监听；一次性运行则会把这些错误返回给调用方。不过，设置或准备阶段的错误仍然可能导致守护进程终止。
- **改动过的文件在哪里？** 智能体可以对本地检出使用为它配置的工具。示例中的 webhook 只提供元数据，并不会同步源文件。

## 钩子脚本环境

脚本可以通过环境变量获得丰富的上下文信息：

| 变量 | 示例 |
|----------|---------|
| `HOOK_NAME` | `github-push` |
| `HOOK_METHOD` | `POST` |
| `HOOK_PATH` | `/`（即发送方 POST 请求所用的路径） |
| `HOOK_QUERY` | `repo=foo&action=push`（原始 URL 查询串，无则为空） |
| `HOOK_CONTENT_TYPE` | `application/json` |
| `HOOK_SESSION` | `code-monitor` |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` |

监听器接受任意路径的请求，只要求请求方法是 `POST`，因此 `HOOK_PATH` 反映的就是发送方使用的 URL。所有值可以解码为文本的请求头，也会以 `HOOK_HEADER_<NAME>` 的形式提供给脚本（名称转为大写，连字符替换为下划线）。

你可以利用这些变量，在同一个脚本中分别处理不同类型的事件：

```bash
#!/bin/bash
event="$HOOK_HEADER_X_GITHUB_EVENT"
payload=$(cat)   # read the HTTP body once — stdin can only be consumed a single time

case "$event" in
  push)
    echo "Code pushed: $(echo "$payload" | jq -r '.commits | length') commits"
    ;;
  pull_request)
    echo "PR $(echo "$payload" | jq -r '.action'): $(echo "$payload" | jq -r '.pull_request.title')"
    ;;
  *)
    exit 0  # Unknown event: empty stdout, nothing injected (HTTP 204)
    ;;
esac
```

## HTTP 响应

监听器返回的状态码可供 webhook 发送方实现重试和健康检查逻辑：

| 状态 | 含义 |
|--------|---------|
| `200` | 脚本退出 0 且有输出；消息已注入（正文 `ok`） |
| `204` | 脚本退出 0 且输出为空；未注入 |
| `400` | 无法读取请求体 |
| `405` | 请求不是 `POST` |
| `413` | 请求体大于 10 MiB；不运行脚本 |
| `500` | 脚本以非零码退出，或者启动失败、发生 IO 错误 |
| `504` | 脚本超过其 `timeout` |

当脚本以非零码退出时，监听器会向发送方返回 `500`（正文为 `Script error (exit N)`），并以 error 级别记录脚本的 stderr。因此，你在 webhook 服务商那里看到的 500 通常意味着钩子脚本执行失败或有意中止，而不是 Octomind 宕机了。

## 另请参阅

- [CLI 参考](../reference/01-cli-reference.zh-cn.md)
- [自定义钩子](09-custom-hooks.zh-cn.md)
- [多智能体委派](05-multi-agent-delegation.zh-cn.md)
