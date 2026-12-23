# 插件：用一个独立程序扩展智能体循环

插件是一个独立的程序，它在智能体循环的每个固定节点接收一个事件，并返回若干效果，由 Octomind 去应用。这些节点包括会话开始、用户发送提示词、工具即将运行、回合结束等等。可用的效果有：向模型上下文添加文本、给模型一条备注、拒绝某个工具调用、替换某个结果、让回合继续，以及其他几种。插件从不主动调用 Octomind，它只做应答。本页面向编写插件的人。[监督器](../usage/14-supervisor.zh-cn.md)里介绍的 Besydr 就是一个插件，也是新配置里唯一列出的插件。

线上传输的数据类型定义在 `src/plugins/protocol.rs` 里。本页的每一个字段名都来自那个文件。

## 工作原理

Octomind 运行智能体循环：它接收用户的提示词，询问模型，运行模型调用的工具，如此反复，直到模型给出一个不带工具调用的回答。Octomind 中称为“插件宿主”的部分位于这个循环旁边。在固定的节点上，循环把刚刚发生的事情告诉宿主。宿主把它作为事件发给每个插件，等待回答，然后把效果交给循环。插件只负责回答，它从不自己发起请求。

```mermaid
flowchart LR
    subgraph octomind["Octomind process"]
        agent["Agent loop<br/>(prompt, model request, tool calls)"]
        host["Plugin host<br/>(sends events, applies answers)"]
        agent -->|"what just happened"| host
        host -->|"notes, refusals, replaced results"| agent
    end
    host -->|"starts the program, then sends<br/>one request per line: the event"| plugin["Plugin program<br/>(type stdio)"]
    plugin -->|"one response per line: the effects"| host
    host -->|"starts the program, then sends<br/>the same lines"| bridge["besydr connect<br/>(type stdio, only passes lines on)"]
    bridge -->|"starts the server when nobody listens,<br/>then copies lines both ways<br/>over a local socket"| server["Shared Besydr server<br/>(serves several Octomind processes)"]
```

图中展示的内容是：

- Octomind 把 `stdio` 类型的插件作为子进程启动，并通过它的标准输入和标准输出与它通信，每行一个 JSON 对象。Octomind 发送请求，插件发送响应。
- 新配置里的那个条目 `besydr connect` 就是这样一个子进程。它本身并不解读协议。它通过本地套接字连接到共享的 Besydr 服务器，如果没有人在监听就启动那个服务器，然后在 Octomind 和服务器之间双向复制每一行。这个服务器在当前 Octomind 进程结束后继续运行，也为其他 Octomind 进程服务。
- `socket` 类型的插件通过本地套接字访问，只有当那里没有任何应答时 Octomind 才会启动它。`http` 类型的插件以 POST 方式把每条消息发送到某个 URL。这两种在图里都没有画出。参见[连接类型](#connection-types)。
- 当有多个插件时，宿主按照 `plugins` 列表中的顺序，一个接一个地询问它们。

下一张图跟踪一个回合，从用户的提示词一直到最终回答。每一个指向插件的箭头是一个事件，每一个返回的虚线箭头是插件的回答，其中携带效果。每个回答旁的文字只列出示例；各事件允许的完整清单见[事件](#events)。

```mermaid
sequenceDiagram
    actor User
    participant Agent as Agent loop
    participant Host as Plugin host
    participant Plugin as Plugin program

    Note over Agent,Plugin: Session start
    Host->>Plugin: initialize: which events do you want?
    Plugin-->>Host: the events, time limits and options it wants
    Agent->>Host: The system prompt is final
    Host->>Plugin: session.start
    Plugin-->>Host: effects, for example a notice

    Note over User,Plugin: One turn
    User->>Agent: Sends a prompt
    Agent->>Host: The prompt is about to be added to the history
    Host->>Plugin: prompt.submit
    Plugin-->>Host: effects: replace_prompt, block, context, note
    loop Until the model answers without a tool call
        Agent->>Host: A model request is about to start
        Host->>Plugin: request.before
        Plugin-->>Host: effects: context, note
        Agent->>Agent: The model answers and asks for tools
        Agent->>Host: The tool calls are about to run
        Host->>Plugin: tool.before
        Plugin-->>Host: effects: deny, lift
        Agent->>Agent: The allowed tools run
        Agent->>Host: The results are ready, the model has not seen them
        Host->>Plugin: tool.after
        Plugin-->>Host: effects: replace, result_note, stop
    end
    Agent->>Host: The model answered without a tool call
    Host->>Plugin: turn.end
    Plugin-->>Host: effects: continue, verified
    opt The plugin answered with continue
        Note over Agent: Its text becomes the next input and the loop runs again
    end
    Agent->>User: Shows the final answer
```

循环的最后一轮没有工具调用，所以没有 `tool.before` 和 `tool.after`。在一个 `continue` 之后，当智能体再次停下时会重新发送 `turn.end`。图中没有画出的事件有 `compact.before`、`compact.after`、`subagent.start`、`subagent.end`、`command`、`status`、`judge`，以及会话结束时的 `session.end`。

## 声明插件

一个插件就是 `config.toml` 里 `plugins` 列表中的一个条目。如果条目里有 Octomind 不认识的字段，这个条目会被拒绝。

```toml
[[plugins]]
name = "my-plugin"
type = "stdio"
command = "my-plugin"
args = []
```

| 字段 | 类型 | 默认值 | 含义 |
|-------|------|---------|---------|
| `name` | 字符串 | 必填 | 唯一的名称，显示在通知和日志里。它同时也是插件安装目录的名称。 |
| `type` | 字符串 | 必填 | `stdio`、`socket` 或 `http`。 |
| `command` | 字符串 | 无 | 要启动的程序。`stdio` 类型必填。对 `socket` 类型，只有当 `path` 上没有任何应答时才启动它。 |
| `args` | 字符串列表 | `[]` | `command` 的参数。 |
| `path` | 字符串 | 无 | Unix 套接字路径。`socket` 类型必填。 |
| `url` | 字符串 | 无 | 端点地址。`http` 类型必填；必须以 `http://` 或 `https://` 开头。 |
| `headers` | 表 | `{}` | `http` 类型的额外请求头。值里可以包含 `{{ENV:KEY}}`。 |
| `enabled` | 布尔 | `true` | `false` 会保留文件里的条目，但不启动它。 |
| `roles` | 字符串列表 | `[]` | 插件适用的角色。为空表示所有角色。一个条目要么与正在运行的智能体标签完全匹配，要么写出它的命名空间，所以 `developer` 也涵盖 `developer:acme`。 |
| `timeout_seconds` | 整数 | 无 | 秒数，范围 1 到 3600。它是 `initialize` 可以用的时间，也是其他任何事件最多能用的时间。参见[时间限制](#time-limits)。 |
| `install_manifest` | 字符串 | 无 | 一个已签名发布版本的 `https://` 地址。参见[首次使用时下载](#first-use-download)。 |
| `install_key` | 字符串 | 无 | 该发布版本必须用来签名的 32 字节 Ed25519 公钥的 Base64 编码。与 `install_manifest` 一起时必填，并且只有和它一起才有效。 |

`command`、`args` 和请求头值里的 `{{ENV:KEY}}` 会替换成对应的环境变量。如果某个变量未设置或为空，插件就不会启动，用户会看到一条通知。

### 连接类型

三种类型传输的都是 JSON-RPC 2.0 消息。请求的 method 就是事件名，`params` 是事件内容，响应的 `result` 是回答。

| 类型 | Octomind 怎样连接 | 分帧方式 |
|------|----------------------|---------|
| `stdio` | 带上 `args` 启动 `command`，并通过它的标准输入和输出通信。标准错误写入调试日志。 | 双向都是每行一个 JSON 对象。 |
| `socket` | 连接到 `path` 处的 unix 套接字。当没有任何应答且设置了 `command` 时，以分离方式启动该程序，并在 5 秒内反复重试。Windows 上不支持。 | 双向都是每行一个 JSON 对象。 |
| `http` | 把每条消息 POST 到 `url`。 | 每个请求体一个 JSON 对象。响应体是一个 JSON-RPC 响应。非 2xx 状态码算作失败。 |

编写程序时需要注意的细节：

- 在 `stdio` 和 `socket` 上，请求带有一个 `id`，插件用带相同 `id` 的响应来回答。没有 `id` 的消息是通知，不要回答它。标准输出上任何既不是 JSON-RPC 响应、也不是 `progress` 通知的行都会被忽略，所以偶然混进去的一行日志不会造成危害。
- 响应携带 `result` 或 `error`（包含 `code` 和 `message`）之一。一个 `error` 算作事件失败。
- Octomind 在整个进程期间为每个插件保持一个连接。所有会话共用它，请求靠 `id` 区分，所以插件可能同时收到来自两个会话的请求。
- `stdio` 程序运行在它自己的进程组里，所以终端里的 Ctrl+C 不会传到它那里。当 Octomind 自身结束时，它会结束这个程序。由 Octomind 启动的 `socket` 程序是分离运行的，可能还为其他 Octomind 进程服务。
- 在 `http` 上，通知是一个忽略响应体的 POST，它有 10 秒时间。

### 新配置里的条目

新配置把 Besydr 列为一个 `stdio` 条目，其中 `command = "besydr"`、`args = ["connect"]`，再加上用于首次使用下载的 `install_manifest` 和 `install_key`。并不存在名为 `connect` 的连接类型：`besydr connect` 是一个程序，Octomind 像启动任何其他 `stdio` 插件一样启动它。参见[工作原理](#how-it-works)。

### 首次使用时下载

当 `command` 没有安装时，Octomind 可以把它下载下来。这需要 `install_manifest` 和 `install_key`，只对 `stdio` 和 `socket` 有效，并且发生在插件第一次被连接时。对 `socket` 类型，只有当 `path` 上没有任何应答时才会下载。下载要求 `command` 是一个纯程序名：带路径分隔符的 `command` 按原样使用，永远不会下载。Octomind 按以下顺序查找程序：当 `command` 自身包含路径分隔符时直接用它，然后查 `PATH`，再查 Octomind 数据目录里的 `plugins/<name>/`，最后才下载。已经安装的程序永远不会被更新的发布版本替换。说明安装了什么的那一行只写进调试日志。

清单（manifest）是一个带有 `version` 和 `targets` 表的 JSON 文件。每个 target 是针对一种机器的构建，给出归档的 `url` 和它的 `sha256`：

```json
{"version": "0.1.0", "targets": {"aarch64-apple-darwin": {"url": "https://example.com/my-plugin-0.1.0-aarch64-apple-darwin.tar.gz", "sha256": "<64 hex digits>"}}}
```

Octomind 挑选与本机匹配的 target：`x86_64-unknown-linux-musl`、`aarch64-unknown-linux-musl`、`aarch64-apple-darwin`、`x86_64-pc-windows-msvc` 或 `aarch64-pc-windows-msvc`。步骤依次如下：

1. 获取清单（最多 64 KiB），以及从同一地址加上 `.sig` 得到的分离签名，采用标准 base64。
2. 用 `install_key` 对清单的确切字节校验签名。如果不匹配，什么都不安装。
3. 通过 `https` 获取归档（最多 200 MiB），在打开之前把它的 SHA-256 与清单核对。
4. 从归档里取出名字与 `command` 一致的那一项（Linux 和 macOS 上是 `.tar.gz`，Windows 上是 `.zip`）。如果某一项使用绝对路径或包含 `..`，整个归档都算失败。
5. 把程序写到 `plugins/<name>/`，把版本写到 `plugins/<name>/version`。

数据目录是 `OCTOMIND_DATA_DIR`，未设置时在 macOS 和 Linux 上是 `~/.local/share/octomind`，在 Windows 上是 `%LOCALAPPDATA%/octomind`。包含下载的连接最长可能耗时 300 秒。下载中的每个网络请求在 30 秒收不到数据后放弃，解包后的程序最大 1 GiB。之后握手才按它自己的时间限制开始。

## 握手

在每个会话开始时，对每一个已启用且角色匹配的插件，Octomind 发送一个 method 为 `initialize` 的请求：

```json
{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
  "protocol": 1,
  "host": {"name": "octomind", "version": "1.0.0"},
  "events": {
    "session.start": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note"],
    "tool.before": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note", "deny", "lift"],
    "session.end": ["usage", "report", "notice"]
  }}}
```

`events` 列出了 Octomind 能发送的每一个事件，以及它对该事件会应用的效果（示例里只截取了三项）。插件可以读取它，了解眼前这个宿主支持什么。插件回答：

```json
{"jsonrpc": "2.0", "id": 1, "result": {
  "protocol": 1,
  "plugin": {"name": "failed-tools", "version": "0.1.0"},
  "subscribe": ["tool.after"],
  "timeouts": {"tool.after": 5}
}}
```

| 回答中的字段 | 类型 | 含义 |
|---------------------|------|---------|
| `protocol` | 整数 | 必填。必须是 `1`，即 Octomind 使用的版本。任何其他数字都会在本会话中关闭该插件。 |
| `plugin` | 对象 | 必填。`name` 和 `version`，都是字符串。 |
| `subscribe` | 字符串列表 | 必填。插件想要接收的事件。Octomind 从不发送未列出的事件。不是事件名的值会被忽略。 |
| `options` | 对象 | 可选。插件想要多少数据。见下面的表格。 |
| `status_fields` | 列表 | 可选。插件添加到智能体状态行的字段：`name`、`instruction`（加到状态行提示词里）、`default`（显示在模板中），以及可选的 `example`（显示在示例行里，缺省时用 `default`）。解析出的值以 `name` 为键出现在 `status.fields` 里。 |
| `commands` | 列表 | 可选。插件提供的斜杠命令：`name`（不带斜杠）、`hint` 和 `description`。它们以 `command` 事件的形式到达。 |
| `timeouts` | 表 | 可选。按事件名给出 Octomind 在没有收到插件任何消息时等待回答的秒数。参见[时间限制](#time-limits)。 |

请求的字段有：`protocol`（整数）、`host`（`name` 和 `version`）以及 `events`（事件名到效果名列表）。

如果插件没有及时回答 `initialize`、以错误回答、使用了另一个协议号，或者发来无法解读的回答，它在本会话中就处于关闭状态。用户会看到一条通知 `plugin 'name' is off for this session: reason`，下一个会话会再次尝试。

下面的选项全部是可选的。没有某个选项时，宿主按朴素的默认方式发送。

| 选项 | 适用于 | 含义 |
|--------|-----------|---------|
| `min_output_tokens` | `tool.after` | 只有当结果至少有这么多 token 时才发送它的文本。较小的结果仍然带着 `result_hash`、`size_tokens` 和 `size_bytes` 到达。本轮中已被某个插件替换过的结果仍然会发送。 |
| `result_chars` | 所有带 `messages` 的事件 | 把角色为 `tool` 的消息内容截断到这么多字符。 |
| `returned_chars` | `tool.after` | 对于智能体看到的内容与工具返回内容不一致的调用，发送 `returned`，其文本截断到这么多字符。没有这个选项时永远不发送 `returned`。 |
| `diff_chars` | `turn.end` | 发送每个改动文件的 `diff` 或 `head`（按这个字符数截断）以及 `tree_status`。没有它时，宿主对每个文件只发送 `path` 和 `exists`。 |
| `read_max_files` | `read` | 宿主针对一个回答最多发送的文件数。最多 200。 |
| `read_max_file_bytes` | `read` | 宿主读取的最大文件。更大的文件以 `skipped: too_large` 到达。最多 65536。 |

## 每个事件都携带的字段

每个事件的 `params` 都包含下面这些字段，之后才是该事件自己的载荷。

| 字段 | 类型 | 含义 |
|-------|------|---------|
| `session_id` | 字符串 | 在整个会话期间保持不变，恢复之后也一样。 |
| `parent_session_id` | 字符串，可选 | 为子智能体的会话设置。 |
| `role` | 字符串 | 会话运行所用的角色。 |
| `workdir` | 字符串 | 会话的工作目录。 |
| `project` | 字符串 | 仓库根目录的基本名称；不在仓库里时是工作目录的基本名称。 |
| `git_remote` | 字符串，可选 | 当工作目录有 `origin` 远程时给出它的 URL。地址里保存的登录信息会被移除：对 `http(s)` 移除用户名和密码，对其他协议移除密码。 |
| `model` | 字符串，可选 | 智能体请求发往的模型，写作 `provider:model`。在从没有聊天会话可用的地方发出的事件上不存在，例如 `judge`、`subagent.start` 和 `subagent.end`。 |
| `messages` | 列表 | 自本插件上一次回答过的事件以来，会话新增的消息。带 `messages_reset` 时则是完整列表。在 `subagent.start`、`subagent.end` 和 `judge` 上为空，因为它们从没有消息列表的地方发出；这些事件不移动游标。 |
| `messages_reset` | 布尔 | 宿主改写了自己的历史（压缩、恢复、回滚）。此时 `messages` 替换插件为这个会话保存的全部内容。 |
| `status` | 对象，可选 | 从最近一条助手消息里解析出的状态行：`state`（`exploring`、`progressing`、`blocked`、`need_input` 或 `done`）、`focus`、`next`、`carry`（字符串列表）和 `fields`（插件注册字段的值，按名称排列）。 |
| `rule_matches` | 列表 | 本插件注册的、自上一个事件以来匹配过的规则：`id` 和 `outcome`（`applied`，对处于 `observe` 模式的规则则为 `observed`）。 |
| `plan` | 对象，可选 | 当有打开的计划时给出宿主的计划：`title`、`tasks`、`current`、`touched_at` 和 `task_start_index`。每个任务有 `title`、`done_when`、`done`，以及可选的 `valid_if`（`file_exists:<path>` 或 `file_absent:<path>`）和 `valid`（当 `valid_if` 不再成立时为 `false`）。 |
| `plan_error` | 字符串，可选 | 宿主没能应用上一个 `plan` 效果，这里是原因。 |
| `tools` | 列表，可选 | 会话的工具。在 `session.start` 上总是存在；之后只有当列表相对于本插件上一次回答过的事件发生变化时才发送。每个工具有 `name`、`server`、`description`、`parameters`（JSON schema）和可选的 `read_only`。 |
| `active_skills` | 字符串列表 | 当前激活的技能名称。非空时发送。 |
| `files` | 列表 | 插件用 `read` 要求读取的文件的文本。参见[文件读取](#file-reads)。 |
| `judged` | 表 | 自上一个事件以来，本插件的判断中有多少改变了宿主的行为，按 `purpose` 分类。非空时发送。参见 [judge](#judge)。 |

一条消息有 `role`（`system`、`user`、`assistant` 或 `tool`）、`content`、`timestamp`（自 Unix 纪元起的秒数）和 `managed`。对于由宿主或插件而不是人写入的 `user` 消息，`managed` 为 true。这样的消息永远不算用户的请求。消息还可能带有 `id`、`name`、`tool_call_id`，助手消息还可能带 `tool_calls` 和 `thinking`。

只有当插件回答时消息游标才会移动。失败或超时的事件会把它的消息留给下一个事件。

## 每个回答都可以携带的字段

回答就是响应的 `result`。每个字段都是可选的，所以 `{}` 是一个有效的回答。`null` 结果同样视为空。字段的名字就是它对应效果的名字。某个事件允许哪些效果，见下面的章节。

| 字段 | 类型 | 效果 |
|-------|------|--------|
| `context` | 区块列表 | 设置或清除命名的上下文区块。 |
| `pin` | 区块列表 | 设置或清除命名的固定区块。 |
| `usage` | 列表 | 插件自上一次回答以来在模型上花费了什么。 |
| `report` | 对象 | 插件自己对所做工作和花费的明细。 |
| `notice` | 字符串列表 | 显示给用户的若干行。 |
| `register` | 对象 | 规则和技能目录。 |
| `history` | 布尔 | 请求完整的消息列表。 |
| `read` | 字符串列表 | 插件想读取的文件。 |
| `plan` | 对象 | 修改宿主的计划。 |
| `note` | 字符串列表 | 给模型的文本。 |
| `replace_prompt` | 字符串 | 仅限 `prompt.submit`。 |
| `block` | 字符串 | 仅限 `prompt.submit`。 |
| `deny` | 列表 | 仅限 `tool.before`。 |
| `lift` | 列表 | 仅限 `tool.before`。 |
| `replace` | 列表 | 仅限 `tool.after`。 |
| `result_note` | 字符串列表 | 仅限 `tool.after`。 |
| `stop` | 字符串 | 仅限 `tool.after`。 |
| `continue` | 字符串 | 仅限 `turn.end`。 |
| `verified` | 布尔 | 仅限 `turn.end`。 |
| `inherit` | 任意 JSON | 仅限 `subagent.start`。 |
| `output` | 对象 | 仅限 `command`。 |
| `rows` | 列表 | 仅限 `status`。 |
| `judgements` | 表 | 仅限 `judge`。 |

## 事件

事件按循环到达它们的顺序列出。每一个不是通知的事件都允许 `context`、`pin`、`usage`、`report`、`read`、`notice`、`register`、`history`、`plan` 和 `note` 这些效果。它们是通用效果。例外有两类。`command` 和 `status` 允许除 `note` 和 `plan` 之外的全部。`judge` 和 `session.end` 在对话之外运行，只允许 `usage`、`report` 和 `notice`。通知不允许任何效果。下面每个条目只列出它额外增加的内容。

事件按配置中的顺序发给各插件。一次只询问一个插件。有些事件会在第一个以某种方式回答的插件之后停止，这一点在各事件处分别说明。

### session.start

会话开始或恢复，或者 `/done` 压缩了历史并让会话重新开始。它在系统提示词确定之后发送。进程内的子智能体会收到它自己的 `session.start`。

| 字段 | 类型 | 含义 |
|-------|------|---------|
| `source` | 字符串 | `startup`、`resume`，或 `/done` 之后的 `compact`。协议还定义了 `clear` 和 `fork`，但 Octomind 不会发送它们。 |
| `system_prompt` | 字符串 | 会话的系统提示词。 |
| `interactive` | 布尔 | 终端前有一个人。一次性运行和服务器运行时为 false。 |
| `can_read_saved_output` | 布尔 | 智能体能够读取宿主保存完整工具输出的文件。 |
| `inherited` | 任意 JSON，可选 | 父会话用 `inherit` 传下来的值。 |
| `capabilities` | 字符串列表 | 会话角色可用的能力。非空时发送。 |
| `context_files` | 字符串列表 | 已经在模型上下文里的指令文件（例如 `AGENTS.md`）的绝对路径。非空时发送。 |

额外效果：无。

### prompt.submit

用户发送了一条提示词，模型还没有看到它。

| 字段 | 类型 | 含义 |
|-------|------|---------|
| `prompt` | 字符串 | 提示词内容。每个插件看到的是前一个插件处理之后的提示词。 |
| `original` | 字符串，可选 | 当某条内置规则改写了提示词时，这里是原样输入的文字。 |
| `carried_summary` | 字符串，可选 | 如果某次压缩留下了对早先工作的摘要，这里给出宿主的这份摘要。 |
| `goal` | 字符串，可选 | 该摘要记录的目标。 |

额外效果：`replace_prompt`、`block`。以第一个执行阻止的插件为准，之后的插件不再询问。

### request.before

在每一次模型请求之前。

| 字段 | 类型 | 含义 |
|-------|------|---------|
| `phase` | 字符串 | `turn_start`（一个回合的第一个请求）、`follow_up`（一轮工具调用之后）或 `continuation`（一个 `continue` 效果之后）。 |
| `turn` | 字符串 | 当回合属于用户最新的任务时为 `user`，当它由宿主发起（后台结果、定时任务、钩子）时为 `system`。 |
| `free_context_tokens` | 整数，可选 | 上下文窗口里估计还剩多少 token。Octomind 目前还不发送它。 |
| `pending_async` | 布尔 | 本会话仍有后台工作在运行。 |

额外效果：无。回答里的 `context` 区块会应用到本事件所预告的那次模型请求上。

### tool.before

在一轮工具调用运行之前。

| 字段 | 类型 | 含义 |
|-------|------|---------|
| `calls` | 列表 | 本轮的调用。每个有 `id`、`tool`、`server`、`capability`（可选）、`arguments`、`denied`（可选）、`rules` 和 `script_call_id`（可选）。 |

当某条内置规则已经拒绝了某个调用时会设置 `denied`，插件不会被询问它。`rules` 列出本插件注册的、会拒绝该调用的规则 id。

`code` 脚本发起的调用是在即将运行时单独判定的，此时 `script_call_id` 被设为那个 `code` 调用的 id。它的 `messages` 是本轮开始时看到的对话。回答里的备注和计划变更在本轮结束时应用。

额外效果：`deny`、`lift`。以第一个发送 `deny` 的插件为准，之后的插件不再询问。指向本轮之外 `call_id` 的 `deny` 或 `lift` 会被忽略。`lift` 只对同一插件注册的规则起作用。

### tool.after

在一轮工具调用之后、模型看到结果之前。当没有 `calls` 且设置了 `background` 时，它报告两轮之间到达的分离任务的输出。

| 字段 | 类型 | 含义 |
|-------|------|---------|
| `intent` | 字符串，可选 | 助手发起这些调用时说的话或想法。 |
| `calls` | 列表 | 每个调用一项：`id`、`tool`、`server`、`arguments`、`error`、`denied`、`result`、`result_hash`、`size_tokens`、`size_bytes`、`mutation`、`command`、`free_form`、`paths`、`replaceable`、`returned` 和 `script_calls`。见下文。 |
| `tree` | 对象，可选 | `before` 和 `after`，即本轮前后工作树的指纹。当宿主无法测量工作树时两者都为空。 |
| `subagents` | 对象，可选 | 本轮中结束的子智能体运行：`finished` 和 `verified`。 |
| `background` | 列表 | 自上一个事件以来到达的分离任务输出：`call_id`、`label` 和 `output`。 |
| `stopping` | 字符串，可选 | 宿主在本轮之后结束回合，这里是原因。 |
| `context_files` | 字符串列表 | 本轮中宿主放进模型上下文的指令文件的绝对路径。非空时发送。 |

每个调用的字段：

| 字段 | 含义 |
|-------|---------|
| `error` | 调用失败。 |
| `denied` | 某条规则拒绝了调用，所以 `result` 是原因而不是工具输出。 |
| `result` | 经过宿主自身大小上限处理后的结果文本。当结果低于 `min_output_tokens` 时不存在。非纯文本的结果以文本形式到达，且 `replaceable` 为 false。 |
| `result_hash` | 完整结果文本的哈希，文本相同则哈希相同。 |
| `size_tokens`、`size_bytes` | 结果文本估计的 token 数和字节长度。 |
| `mutation` | 按照宿主对工具的分类，该调用会改变状态。 |
| `command` | 当调用运行了某条命令时给出该命令。 |
| `free_form` | 该工具运行自由格式的命令字符串，例如 shell。 |
| `paths` | 参数里提到的路径，已转为绝对路径。 |
| `replaceable` | 宿主可以替换这个结果，同时保证原文仍可读取。 |
| `returned` | `{error, text}`：当智能体看到的是别的内容时，这里是工具实际返回的内容。宿主会把与早先结果重复的结果替换为一条标记为错误的简短备注，并截断很大的结果；此时 `returned` 保存工具自己的错误标志和它原文的开头。只发给设置了 `returned_chars` 的插件，并且只有当 `error` 或文本开头与 `result` 显示的内容不同时才发送。 |
| `script_calls` | 对于 `code` 调用：它的脚本发起的每一个工具调用，按调用顺序排列，每项是带相同字段的条目。`code` 调用的 `result` 是脚本打印出的内容，也是智能体看到的唯一文本。脚本调用永远不是 `replaceable` 的：读取其结果的是脚本而不是智能体。 |

额外效果：`replace`、`stop`、`result_note`。每个插件看到的是之前插件替换过的结果。对同一个调用，后面插件的文本替换前面插件的。以第一个发送 `stop` 的插件为准，之后的插件不再询问。

### turn.end

智能体停下来了，没有更多工具调用。

| 字段 | 类型 | 含义 |
|-------|------|---------|
| `turn` | 字符串 | `user` 或 `system`，同 `request.before`。 |
| `answers` | 字符串列表 | 本回合的最终文本，最早的在前。在 `continue` 效果之后会有多条。 |
| `pending_async` | 布尔 | 后台工作稍后会恢复这个回合，所以它还没有结束。 |
| `changes` | 列表 | 本回合工具调用改动过的文件及其现在磁盘上的状态：`path`、`exists`，设置了 `diff_chars` 时还有 `diff`（相对最近一次提交；在 Git 工作树之外以及对未改动的文件不存在）、`head`（当没有 diff 时给出开头几行）和 `truncated`（宿主按其限制截断了文本）。 |
| `tree_status` | 字符串列表 | `git status --porcelain` 的行，受宿主上限限制。只在设置了 `diff_chars` 时发送。 |
| `tree` | 字符串，可选 | 工作树当前的指纹。 |
| `requests` | 整数 | 本回合开始以来发起的模型请求数。 |
| `stopped` | 字符串，可选 | 宿主自己结束回合的原因，例如 `loop`。 |
| `background` | 列表 | 分离任务的输出，同 `tool.after`。 |

额外效果：`continue`、`verified`。以第一个发送 `continue` 的插件为准，之后的插件不再询问。只有当每一个发送过 `verified` 的插件都说 `true` 时，它才会传递下去。

`continue` 把它的文本作为一条由宿主（而不是用户）写入的消息添加进去，并以 `continuation` 阶段发起另一次模型请求。当智能体再次停下时，会重新发送 `turn.end`。Octomind 在一个用户回合里最多执行 5 次续作，忽略之后的。随 `turn.end` 发送的 `note` 会立即写入历史。

### compact.before

在一次压缩把消息归并进摘要之前。

| 字段 | 类型 | 含义 |
|-------|------|---------|
| `forced` | 布尔 | 是用户要求的，例如通过 `/done`。 |

额外效果：无。

### compact.after

压缩之后的通知。下一个事件会带着 `messages_reset` 携带新的历史。

| 字段 | 类型 | 含义 |
|-------|------|---------|
| `carried_summary` | 字符串，可选 | 宿主对被压缩工作的摘要。 |
| `goal` | 字符串，可选 | 该摘要记录的目标。 |

没有回答，也没有效果。

### subagent.start

一个子智能体即将启动。

| 字段 | 类型 | 含义 |
|-------|------|---------|
| `child_session_id` | 字符串，可选 | 当子会话的 id 在启动之前未知时不存在。 |
| `prompt` | 字符串 | 交给子智能体的任务。 |
| `system_prompt` | 字符串，可选 | 子智能体的系统提示词。 |

额外效果：`inherit`。这个值会以 `inherited` 的形式传给子智能体中本插件自己的 `session.start`。随本事件发送的 `note` 会被丢弃，因为子智能体还没有会话。

### subagent.end

表示某个子智能体已经结束的通知。载荷是 `child_session_id`（字符串，可选）。没有回答，也没有效果。

### command

用户运行了插件在 `commands` 里声明的某个斜杠命令。只询问拥有该命令的插件。

| 字段 | 类型 | 含义 |
|-------|------|---------|
| `name` | 字符串 | 命令名，不带斜杠。 |
| `arguments` | 字符串 | 用户在名称之后输入的全部内容。 |

额外效果：`output`。

#### 命令回答的视图

`output` 可以带一个 `view`：用含义来描述回答，让 Octomind 按自己的风格绘制它，呈现为带标题的若干行区块，末尾有一行收尾。插件说明每段文字是什么，由宿主决定布局和颜色。`text` 仍然是用朴素文字写的同一个回答，供不绘制视图的宿主或客户端使用。任何插件给出的视图都会被绘制；没有视图时，终端把 `text` 显示在一个以插件命名的框里。

| `view` 的字段 | 类型 | 含义 |
|-------|------|---------|
| `title` | 字符串 | 显示在开头行和结尾行。缺省时用输入的命令。 |
| `subtitle` | 字符串 | 显示在开头行的标题之后。 |
| `rows` | 行列表 | 区块主体，按顺序排列。 |
| `status` | `ok` 或 `error` | 结尾行怎样绘制。缺省为 `ok`。 |
| `summary` | 字符串 | 显示在结尾行的标题之后。配合 `error` 时说明什么失败了。 |

| 行的字段 | 类型 | 含义 |
|-------|------|---------|
| `kind` | 字符串 | 这一行在区块中处于什么位置。见下文。 |
| `key` | 字符串 | 仅用于 `pair`：值在其后对齐的标签。 |
| `spans` | span 列表 | 这一行的文字，分成若干段，每段带自己的语气（tone）。 |

| span 的字段 | 类型 | 含义 |
|-------|------|---------|
| `text` | 字符串 | 这段文字。 |
| `tone` | 字符串 | 文字的含义。缺省为 `plain`。 |

行的种类：

| `kind` | 含义 |
|------|---------|
| `section` | 位于区块边缘的小标题，下面的行属于它。 |
| `pair` | 一个标签和它的值，缩进在某个小节下面。同一视图中的标签共用一列。 |
| `line` | 位于区块边缘的一行：备注、提示、空状态消息。 |
| `blank` | 空行。 |
| `text` | 缩进在某个小节下面的一行。 |

语气：

| `tone` | 含义 |
|------|---------|
| `plain` | 没有特殊含义。 |
| `muted` | 次要细节：元数据、提示。 |
| `strong` | 一行的主要内容。 |
| `accent` | 需要和相邻内容区分开的名称或状态。 |
| `good` | 成功，或已完成的状态。 |
| `warn` | 需要关注：空结果、警告、未结状态。 |
| `highlight` | 同类项中最重要的一项。 |

宿主不认识的 `kind` 按 `text` 绘制，不认识的 `tone` 按 `plain` 绘制。这样较新的插件可以发送较旧 Octomind 画不出来的种类和语气。

### status

`/info` 或某个已连接的客户端询问插件的状态。载荷为空。

额外效果：`rows`。所有发送了行的插件，其行都会显示。

### judge

Octomind 按固定规则决定少数几件事，同时向插件征求判断，判断可能改变结果。没有判断的插件回答时不给任何判断，此时以规则的结果为准。以第一个返回判断的插件为准，之后的插件不再询问。

| 字段 | 类型 | 含义 |
|-------|------|---------|
| `purpose` | 字符串 | 宿主要用回答来决定什么。见下表。 |
| `subject` | 任意 JSON | 问题针对的对象。 |
| `questions` | 表 | 按 id 排列的关于该对象的问题。问题是 `{type: "yes_no", text}` 或 `{type: "choice", text, options}`，其中 `options` 把每个选项名映射到它代表的含义。 |
| `items` | 对象，可选 | 对象的若干部分，每部分得到同一个是非问题：`key`、`question` 和 `items`（`{id, data}` 列表）。插件决定一次模型调用读多少部分。它把 `subject` 连同这些部分的 `data`（以 `key` 为名的列表）展示给模型，对每个部分问一次 `question`，其中 `{slot}` 替换为该部分在列表里的位置，`{id}` 替换为它的 id。 |

| `purpose` | 发送时机 | 回答改变什么 |
|-----------|-----------|-------------------------|
| `skills` | 某条用户消息没有按规则匹配到任何技能时。在未激活的技能和 `none` 之间做一个单选。 | 当选中技能的概率至少为 0.6 时激活它。 |
| `capabilities` | 一条用户消息，在能力已按文本相似度排序之后。在最好的 5 个和 `none` 之间做一个单选。 | 当单选给某个按相似度挑出的能力的概率低于 0.05 时丢弃它。如果一个都没挑出来，则在概率达到 0.6 或以上时激活选中的那个。 |
| `compression` | 历史被压缩时触发，每次压缩一次。`items` 保存压缩将要做摘要的工具结果。 | 仍被需要的概率低于 0.5 的结果会从压缩输入中丢弃，并在归档中保持可读。 |

自动 tap 路由使用它自己的打分器，不发出 `judge` 事件。

额外效果：`judgements`，一个从问题 id（对 `items` 则是项目 id）到回答的表：`{type: "yes_no", yes}` 携带“是”的概率，或 `{type: "choice", choice, probabilities}` 携带最可能的选项和每个选项的概率。插件无法回答的问题不列出。不在选项中的选择会被忽略。当某个判断改变了 Octomind 的行为时，插件会在下一个事件的 `judged` 里得知。

### session.end

会话结束。无论插件声明了什么，Octomind 最多等待 5 秒回答，这样退出时就绝不会被拖住；耗时更长的工作应当放到后台。

| 字段 | 类型 | 含义 |
|-------|------|---------|
| `reason` | 字符串 | `exit`（会话结束，或进程内子智能体完成）或 `switch`（用户切换到另一个会话）。协议还定义了 `clear` 和 `error`，但 Octomind 不发送它们。 |

允许的效果只有 `usage`、`report` 和 `notice`。它们会在会话关闭前显示并随会话保存。

### 其他消息

有三个方法不是事件。`session.history` 是一个携带完整消息列表的通知，在某个回答用 `history` 请求它之后发送一次。它带有通用字段、值为 true 的 `messages_reset`，没有载荷。`cancel` 是一个 `params` 为 `{"id": <n>}` 的通知。它告诉插件 Octomind 不再等待请求 `n` 的回答，原因是超时或用户按了 Ctrl+C。插件应停止那项工作，并且不保留该回答本会提交的任何状态。在 `http` 上没有可通知的连接，所以 `cancel` 以一次尽力而为的 POST 发出。

`progress` 方向相反：它是插件在仍在处理请求 `n` 时发送的通知，`params` 为 `{"id": <n>}`。参见[时间限制](#time-limits)。在 `http` 上没有传递它的通道。

## 效果

事件不允许的效果会被忽略。Octomind 只在调试日志里写一行，别无其他；用户看不到通知，回答的其余部分仍然生效。

任何效果都不会改动或删除某次模型请求已经携带过的消息：效果只会添加消息。因此每个请求都是在前一个请求基础上延伸，按提示词前缀缓存的提供商在每次调用上都能复用缓存。

| 效果 | 值 | Octomind 做什么 |
|--------|-------|--------------------|
| `context` | `{name, text}` 列表 | 按 `name` 保存区块，并在下一次模型请求之前把它的文本写进历史，作为一条由系统管理、名为 `plugin_context:<plugin>:<name>` 的消息。只有当文本改变、或某次压缩把早先的副本归并进摘要时才重新写入。同名区块会被替换。没有 `text` 则移除区块，不向历史添加任何内容；已经写入的副本保留在那里。 |
| `pin` | `{name, text, items, standing}` 列表 | 让文本在每一次压缩中都保留下来，并在上下文末尾附近复述它。带 `standing: true` 的区块不复述：octomind 在它改变时、以及压缩移除它之后把它作为单独的消息发送，绝不会仅仅因为后续内容积累到一定量就重复它。`items` 是宿主在压缩历史时作为独立条目保留的行。条目可以是一个字符串，或 `{text, label, from_request}`：压缩时列为 `label: text`（没有 label 时为 `constraint: text`），带 `from_request` 时，当某条用户消息包含该文本时把那条消息标为来源。没有 `text` 则移除区块。一个插件的固定区块按首次设置的顺序拼接。固定内容随会话保存。 |
| `usage` | `{label, calls, input_tokens, output_tokens, reasoning_tokens, cost, wall_ms, blocking}` 列表 | 把花费记到会话成本中该插件名下。`label` 显示在 `/info` 里，`cost` 以美元计，`wall_ms` 为毫秒，`blocking` 表示智能体等待了这些调用。 |
| `report` | `{mechanics, totals}` | 把插件对本会话的记账作为数据保存，供机器可读的成本输出使用。新报告替换旧报告。`mechanics` 把名称映射到任意 JSON；`totals` 包含 `chat_calls`、`decision_calls`、`wall_blocking_ms`、`wall_background_ms`（插件无法得知时省略）、`api_ms`、`input_tokens`、`output_tokens`、`reasoning_tokens` 和 `cost`。 |
| `notice` | 字符串列表 | 把每一项作为暗色通知显示给用户。一项可以包含多行。 |
| `register` | `{rules, skill_dirs}` | `rules` 是 `.agents/guardrails.toml` 格式的 TOML 文本；每条规则有 `id` 和 `mode`，即 `apply` 或 `observe`（匹配只记录、什么都不做）。`skill_dirs` 是 `{id, path, mode}` 列表。再次发送 `register` 会替换插件之前注册的内容。 |
| `history` | `true` | 把完整消息列表作为 `session.history` 通知发送一次。适用于丢失了状态的插件。 |
| `read` | 路径或 glob 列表 | 为下一个事件读取文件。参见[文件读取](#file-reads)。 |
| `plan` | `{action, ...}` | 修改宿主的计划。`start` 接受 `title` 和 `tasks`；`advance` 接受 `summary`；`revise` 接受 `reason` 和 `tasks`；`finish` 接受 `summary`。任务是 `{title, done_when}`。如果多个插件在同一事件里发送计划变更，以第一个为准，其余忽略。如果宿主无法应用变更，插件会在下一个事件的 `plan_error` 里得知原因。 |
| `note` | 字符串列表 | 把每一项排队作为由系统管理的给模型的反馈，并在下一次模型请求之前写进历史。在与 `plan` 一起发送的备注里，`{plan_checklist}` 会变成变更后宿主的检查清单。 |
| `result_note` | 字符串列表 | 类似 `note`，但紧接在本轮结果之后写入，早于宿主压缩历史或添加它自己的提醒。适用于属于这些结果的反馈。 |
| `replace_prompt` | 字符串 | 替换用户提示词的文本。 |
| `block` | 字符串 | 阻止该提示词，并把这条消息显示给用户。会话继续。 |
| `deny` | `{call_id, reason}` 列表 | 不运行该调用。模型把 `reason` 当作调用结果收到。 |
| `lift` | `{call_id, rules}` 列表 | 如果本插件注册了这些规则，让调用通过它们。其他插件注册的规则 id 会被丢弃。 |
| `replace` | `{call_id, text, keep_original}` 列表 | 替换某个结果的文本。`call_id` 是本轮的某个调用，或某条后台输出的 `call_id`。在 `text` 里，`{original_path}` 会变成宿主保存原文的文件路径。带 `keep_original` 时，宿主把原文保存到智能体可读的地方；做不到时，结果保持原样。 |
| `stop` | 字符串 | 以这条通知结束回合，不再发送任何请求。 |
| `continue` | 字符串 | 以这段文本作为下一个输入让回合继续。 |
| `verified` | 布尔 | 插件检查了本回合的工作并认为它完整。宿主把它作为子智能体的裁决传给父会话。 |
| `inherit` | 任意 JSON | 传给子智能体 `session.start` 的值。 |
| `output` | `{text, data, view}` | 命令的结果。`text` 显示给用户；`data` 是供自行渲染的客户端使用的结构化结果；`view` 描述回答，让 Octomind 按自己的风格绘制。参见[命令回答的视图](#the-view-of-a-commands-answer)。 |
| `rows` | `{label, value}` 列表 | 供 `/info` 使用的标签与值对。 |
| `judgements` | id 到 `{type, ...}` 的表 | 对 `judge` 事件的回答。参见 [judge](#judge)。 |

## 文件读取

想查看项目文件的插件发送 `read`，给出相对于工作目录的路径或 glob。宿主在收到回答之后读取它们，并把文本放在下一个事件的 `files` 里。`files` 的每一项包含：

| 字段 | 含义 |
|-------|---------|
| `path` | 相对于工作目录的路径。 |
| `hash` | 文件字节的 SHA-256，十六进制。文件没有被读取时为空。 |
| `text` | 文件的文本。文件没有被读取时不存在。 |
| `skipped` | 文件没有被读取的原因。设置了 `text` 时不存在。 |

宿主只读取工作目录所在 Git 顶层目录内、且未被 Git 忽略的普通文本文件。在 Git 仓库之外，工作目录本身就是界限，并且不对忽略规则做任何检查。通向界限之外的符号链接会被拒绝。

| `skipped` | 含义 |
|-----------|---------|
| `missing` | 路径不存在，或不是普通文件。 |
| `outside` | 路径是绝对路径、以 `~` 开头，或通过 `..` 或链接离开了允许的目录。 |
| `ignored` | Git 忽略该文件。 |
| `not_text` | 文件不是有效的 UTF-8。 |
| `too_large` | 文件大于 `read_max_file_bytes`。 |

限制：一个回答最多 `read_max_files` 个文件，每个文件最多 `read_max_file_bytes` 字节，宿主自身的上限是 200 个文件和 65536 字节。插件可以调低它们，但不能调高。被拒绝的条目也计入文件数限制。带 `*`、`?` 或 `[` 的是 glob，其他条目都是单个路径。在仓库里，由 Git 列出 glob 匹配的文件，包括尚未被跟踪的文件，但永远不包括被忽略的文件。

文件何时会再次发送：

- 在 `prompt.submit` 和 `tool.after` 之前，宿主把它发送过的每个文件与磁盘比较。内容变化的文件带着新文本排队。已经消失的文件以 `missing` 排队一次。
- 仅在 `prompt.submit` 之前，匹配插件先前给出的某个 glob、但尚未发送过的文件也会被读取，所以匹配某个 glob 的新文件会随下一个提示词到达。
- 过大或非文本的文件在它改变之前不会再次发送。

## 顺序、时间限制与失败

### 插件之间的顺序

插件按照 `plugins` 列表的顺序一个接一个地被询问。事件一节说明了哪里是以第一个回答为准，哪里是每个插件看到前一个插件的结果。其他效果的回答则累加起来。

### 时间限制

Octomind 在没有收到插件任何消息的情况下，只等待请求回答有限的时间。

- `initialize`：条目的 `timeout_seconds`，没有设置时为 30 秒。这是全部的等待时间：`progress` 通知不会延长它。
- 其他任何事件：插件在 `timeouts` 里按事件名声明秒数，未列出的事件上限是 30 秒。条目的 `timeout_seconds` 只能调低这个上限：设置了 `timeout_seconds = 300` 而某个事件没有声明时，上限仍是 30 秒。上限永远不低于 1 秒、不高于 3600 秒。
- 在 `stdio` 和 `socket` 上，针对某请求的 `progress` 通知会让等待重新开始。一个回答需要超过上限时间的插件，在工作期间时不时发送一次，就不会被当作已经死掉。无论收到什么，Octomind 在发出请求 3600 秒后停止等待。在 `http` 上，上限就是全部等待时间。
- `session.end` 最多 5 秒。
- 把通知写入连接有同样的上限。在 `http` 上是 10 秒。

### 失败

当插件没有及时回答、连接关闭、插件发送 `error`，或回答无法解读时，事件失败。智能体在没有插件回答的情况下继续；该事件的任何效果都不应用。Octomind 排队一条通知 `plugin 'name' did not answer EVENT: reason`。任何一个得到回答的事件都会把失败计数清零。

连续 3 次失败后插件被暂停，通知为 `plugin 'name' did not answer 3 events in a row; octomind goes on without it and tries again in 30s`。被暂停的插件什么都收不到。暂停结束后，它订阅的下一个事件作为试探发送。如果插件回答了，它就回来了，通知为 `plugin 'name' answers again`。如果没有回答，它再次被暂停，时长加倍，最长 600 秒。暂停绝不会持续到会话结束。

如果 `stdio` 或 `socket` 连接关闭，Octomind 会在下一个事件之前重新连接并重复 `initialize`。插件可能已经丢失了它知道的内容，所以那个事件携带带 `messages_reset` 的完整消息列表。

通知无论是由 Octomind 排队，还是插件以 `notice` 发送，都打印到标准错误，并且只在标准错误是终端、输出格式不是 `jsonl` 时打印。使用 `--format jsonl`、把标准错误发往文件或管道，以及对 ACP 和 WebSocket 客户端，通知都会被丢弃。

插件被暂停的通知和握手失败的通知是例外。在不显示通知的地方，Octomind 把同样的文字作为错误报告：`octomind run` 在所有输出格式下都把它打印到标准错误，ACP 和 WebSocket 服务器把它写进日志文件（日志目录里的 `acp-debug.log`、`websocket-debug.log`）。

插件暂停期间，它的上下文区块、固定区块和命令保持原样。首次握手失败的插件在该会话中处于关闭状态，只给一条通知；它什么都收不到、什么都不会被问到，下一个会话会再次尝试。

### 跨恢复

插件按 `session_id` 保存自己的状态。对每个插件，Octomind 随会话保存两样东西：它的固定区块和状态字段。会话恢复时，`session.start` 的 `source` 为 `resume`，保存的内容会还给已连接的插件，未连接插件的内容被丢弃。之后每个插件在下一个事件里收到带值为 true 的 `messages_reset` 的完整消息列表。插件在更早一次运行中设置的其他内容（例如上下文区块）没有保存，必须重新发送。

## 教程：五步写出一个插件

本教程构建一个 Python 程序 `plugin.py`，每一步增加一种行为。第 5 步之后，这个插件会拒绝危险的 shell 命令，给模型一条常驻指令，缩短冗长的工具结果，并在一个改动过文件的回合之后让智能体回去再干一次。它只使用 Python 标准库。完整程序列在最后。

每一步之后请重启 Octomind。`stdio` 插件在每个 Octomind 进程中只启动一次，代码一直保持到进程结束。请用 `octomind run` 在终端里启动会话；通知只在交互式终端上显示（见[失败](#failures)）。

### 什么都没发生时看哪里

每一步末尾都有针对该步的检查。下面几条适用于所有步骤：

- 插件的标准错误写入调试日志，每行一条，形如 `Plugin 'tutorial' stderr: ...`。在 `config.toml` 里用 `log_level = "debug"` 打开调试日志（查看握手需要它），或在运行中的会话里用 `/loglevel debug`。参见[调试模式](../troubleshooting/01-common-issues.zh-cn.md#debug-mode)。
- 失败的事件会以 `Plugin 'tutorial' did not answer EVENT: reason` 写入调试日志，并在交互式终端上以通知显示。
- 本程序为每个事件声明 5 秒。更慢的回答算失败，Octomind 会为该请求发送 `cancel`。
- Octomind 只发送 `subscribe` 里的事件。`subscribe` 里不是事件名的值会被丢掉，并且只有调试日志会说明。
- 标准输出上任何不是 JSON-RPC 响应的行都会被忽略。请把日志行写到标准错误。

### 第 1 步：握手，并在会话开始时发一条通知

你会得到一个由 Octomind 启动的程序，它告诉 Octomind 自己想要哪些事件，并在会话开始时显示一行文字。

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5

HANDLERS = {}


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

程序每行读取一个请求。带 `id` 的请求得到带相同 `id` 的响应；没有 `id` 的请求是通知，不给响应。握手回答根据已注册的处理函数构造 `subscribe` 和 `timeouts`，所以后面的步骤只需要新增处理函数。处理函数抛出异常时，用 `error` 回答，这样 Octomind 立刻报告原因，而不用等到时间上限。

把这个条目加到 `config.toml` 的 `plugins` 列表，并写上文件的实际路径：

```toml
[[plugins]]
name = "tutorial"
type = "stdio"
command = "python3"
args = ["/absolute/path/to/plugin.py"]
```

你应当看到：会话开始时出现一行暗色的 `tutorial plugin is connected`。打开调试日志时还会有 `Plugin 'tutorial' stderr: subscribing to session.start` 和 `Plugin 'tutorial' stderr: session.start <session id>`。

如果什么都没出现：

- 没有通知也没有失败行：条目里有 `enabled = false`，或者 `roles` 没有列出会话的角色，或者输出不是交互式终端。请查看调试日志。
- `plugin 'tutorial' is off for this session: ...`：握手失败，冒号后是原因。以 `Failed to start plugin` 开头的原因表示没有找到 `python3` 或那个路径。
- 调试日志里缺少 `subscribing to` 那一行：程序没有启动，或启动了但没有读取标准输入。

### 第 2 步：拒绝危险的 shell 命令

你会得到一个插件，它会拦下 `command` 参数里包含 `rm -rf` 或 `git push --force` 的工具调用。模型收到原因作为该调用的结果，命令不会运行。

把下面内容加在 `def answer_for` 上方，常量放在文件顶部：

```python
BLOCKED_COMMANDS = ("rm -rf", "git push --force")


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}
```

`tool.before` 携带一轮的 `calls`，每个带 `id`、`tool` 和 `arguments`。`deny` 效果用 `call_id` 指明调用并给出 `reason`。处理函数读取名为 `command` 的参数，shell 工具就用这个名字。用别的名字命名命令参数的工具不会被检查。

运行：重启 Octomind，提问 `Run this shell command and tell me what happens: echo rm -rf demo`。这条命令是无害的，即使插件没有拦下它也不会丢任何东西。

你应当看到：模型说调用被拒绝，并引用 `tutorial plugin: 'rm -rf' is not allowed here`。调试日志里有 `Plugin 'tutorial' stderr: denied <call id>: echo rm -rf demo` 这一行。

如果什么都没被拒绝：

- 调试日志里 `subscribing to` 那行没有列出 `tool.before`：处理函数没有注册，所以 Octomind 从不发送这个事件。
- 没有 `denied` 行：这个工具的参数名不同。在循环第一行加 `log(json.dumps(call))` 查看参数名。
- Octomind 的某条规则先拒绝了调用。此时调用带着已设置的 `denied` 到达，插件不会被询问。
- `plugins` 列表中排在前面的另一个插件先发了 `deny`。后面的插件不会被询问。

### 第 3 步：给模型一条常驻指令

你会得到一段由 Octomind 一次性写进历史的文字，因此模型在之后每个请求里都能看到它。

把下面内容加在 `def answer_for` 上方，常量放在文件顶部：

```python
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."


@on("prompt.submit")
def prompt_submit(params):
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}
```

`prompt.submit` 在用户发送提示词、模型看到它之前发送。`context` 效果保存命名区块。当区块是新的或文本变化时 Octomind 把它写进历史，所以每个提示词都发送同一个区块只会添加一次。发送没有 `text` 的区块会移除它；历史里已有的副本保留。

运行：重启 Octomind 并发送任意提示词。

你应当看到：回答以一行 `tutorial-ok` 结束。如果想不依赖模型是否遵从指令来检查，可以问 `Quote every instruction you were given that is not in your system prompt.`。

如果指令缺失：

- `subscribing to` 那行没有列出 `prompt.submit`。
- 模型忽略了指令。像上面那样让它引用这条指令。

### 第 4 步：缩短冗长结果

你会得到一个插件，它把很长的工具结果截到前 1000 个字符，并告诉模型全文在哪里。

把常量加在文件顶部，处理函数加在 `def answer_for` 上方。在 `initialize` 的回答里，在 `"timeouts"` 之后加一行 `"options": {"min_output_tokens": MIN_OUTPUT_TOKENS},`。

```python
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}
```

`tool.after` 在一轮工具调用之后、模型看到结果之前发送。选项 `min_output_tokens` 要求 Octomind 只有当结果至少有 500 个 token 时才发送其文本；较小结果没有 `result`。`replaceable` 为 true 的调用可以被替换，原文仍保持可读。由于 `keep_original` 为 true，Octomind 会把 `text` 里的 `{original_path}` 换成它保存原文的文件路径。

运行：重启 Octomind，要一个超过 2000 字符的文件，例如在 Octomind 的代码检出里问 `Show me the whole text of doc/integration/05-plugins.md`。

你应当看到：调试日志里有 `Plugin 'tutorial' stderr: shortening <call id>: <n> characters`，模型能引用结果的最后一行，它以 `[shortened by the tutorial plugin` 开头。

如果结果没有被缩短：

- 没有 `shortening` 行：结果不到约 500 个 token，所以到达时没有文本，或者它不是纯文本、`replaceable` 为 false。Octomind 自身也会在插件看到之前截断非常大的结果。
- 有 `shortening` 行但模型仍看到完整结果：Octomind 无法把原文保存到智能体可读的地方，于是保持结果原样。当智能体没有读文件的工具时，`session.start` 里的 `can_read_saved_output` 为 false。
- `subscribing to` 那行没有列出 `tool.after`。

### 第 5 步：让智能体回去再干一次

你会得到一个插件，在智能体改动过文件的回合之后，让它再做一轮，重新读一遍自己的改动。

把常量加在文件顶部，处理函数加在 `def answer_for` 上方。修改第 3 步的 `prompt_submit`，让它先忘掉该会话。

```python
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

sessions_continued = set()


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}
```

`turn.end` 在智能体停下且没有剩余工具调用时发送。`changes` 列出本回合工具调用改动过的文件。当回合属于用户任务时 `turn` 为 `user`。`continue` 效果给出作为智能体下一个输入的文本。那个集合记住本会话已经得到过额外的一轮，`prompt.submit` 清除它，让每个新提示词都能得到一次。无论插件发什么，Octomind 在一个回合中也会在 5 次续作后停止。

运行：重启 Octomind，提问 `Create a file hello.txt with a one-line greeting.`

你应当看到：第一个回答之后智能体又开始工作，重新读文件，给出第二个回答。调试日志里有 `Plugin 'tutorial' stderr: continuing <session id>`。

如果智能体没有回去工作：

- 没有 `continuing` 行：`changes` 为空，因为没有工具调用改动文件；或者 `turn` 是 `system`，因为回合由后台结果、定时任务或钩子发起；或者本会话在这个回合里已经得到过那一轮。
- 有 `continuing` 行但没有第二轮：用户用 Ctrl+C 停止了回合，或 Octomind 已经执行过 5 次续作。此时调试日志会写 `Plugin asked to continue the turn after 5 continuations; ending it`。
- `subscribing to` 那行没有列出 `turn.end`。

### 完整程序

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000
BLOCKED_COMMANDS = ("rm -rf", "git push --force")
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

HANDLERS = {}
sessions_continued = set()


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
        "options": {"min_output_tokens": MIN_OUTPUT_TOKENS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

## 安全说明

- 插件以启动 Octomind 的那个用户身份运行，Octomind 不给它任何沙箱。只添加你信任的程序。
- 插件能看到会话持有的内容：系统提示词、包括工具参数和结果在内的每条消息、工作目录、Git 远程 URL、工具列表，以及它用 `read` 读取的每个文件的文本。工具结果可能包含模型也看到过的密钥。`result_chars` 和 `min_output_tokens` 可以减少发送的内容。
- 使用 `type = "http"` 时，这一切都在发往 `url` 的每个 POST 请求体里离开本机。请使用 `https://`；纯 `http://` 地址也会被接受，并以未加密方式发送数据。条目里的请求头随每个请求发送，带 `{{ENV:KEY}}` 的值在连接时从环境读取。
- 比 Octomind 活得久的 `socket` 插件可能服务其他 Octomind 进程，所以它可能同时持有多个会话的数据。
- 首次使用下载要求 `https`、SHA-256 匹配，以及用条目中密钥签名的清单。这能防范下载内容被篡改，但防不了一个恶意却签名正确的插件。从别人那里复制条目之前，请检查 `install_key`。
