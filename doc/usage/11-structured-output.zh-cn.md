# 结构化输出：面向 LLM 回复的 JSON Schema 和 JSONL

本指南介绍如何以 JSONL 形式读取 Octomind 的会话活动，以及如何让模型按 JSON Schema 规定的结构给出机器可读的回答。本指南面向脚本和客户端。

两个选项做的事不同：`--format jsonl` 把会话做的事打印为 JSON 事件；`--schema` 要求模型按你的 JSON Schema 的形状回答。WebSocket 和 ACP 通过各自的协议暴露活动。

## JSONL 快速开始

`run` 命令的 `--format` 参数接受两个值：

- `plain` — 人类可读的终端输出（默认）。
- `jsonl` — stdout 上每行一个 JSON 对象（JSON Lines）。

传入其他任何值，参数解析器都会在会话开始前拒绝。

设置 `--format jsonl` 后，Octomind 进入非交互模式：它从 **stdin** 读取提示词，并以 JSONL 流式输出会话。

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

省略标签时，使用配置中的默认值（出厂配置为 `assistant`）：

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

说明：

- 在承载会话的子命令中，只有 `run` 带有 `--format`；`server` 和 `acp` 使用各自的协议。另外的 `workflow` 命令也接受 `--format`，但其中只有 `jsonl` 会在 stdout 产生事件。
- 在普通的一次性运行中，使用 `--format` 时 stdin 必须来自管道。即使不带 `--format`，重定向的 stdin 也会启动一次非交互运行，并输出纯文本。空管道会被拒绝。当 stdin 是终端时，`--format jsonl --daemon` 可以在没有初始提示词的情况下启动。
- 默认值是 `assistant`（内置默认 tap `muvon/tap` 中的一个 tap 智能体）；出厂配置还带有本地角色 `task_refiner`、`task_researcher` 和 `reduce`。（完整参数见 [CLI 参考](../reference/01-cli-reference.zh-cn.md)，名称见 [角色](06-roles.zh-cn.md)。）

## JSONL 流包含什么

每行是一个 JSON 对象。会话事件用 `type` 标识；通过管道传入的斜杠命令，其结果则可能改用顶层的 `command_type` 标识。下表列出会话事件。

| `type` | 含义 | 关键字段 |
|--------|---------|-----------|
| `assistant` | assistant 回复文本 | `content`、`session_id` |
| `thinking` | 模型推理/思考内容（与回答分开） | `content`、`session_id` |
| `tool_use` | 智能体即将调用工具 | `tool`、`tool_id`、`server`、`params`、`session_id` |
| `tool_result` | 工具调用结果 | `tool`、`tool_id`、`server`、`content`、`success`、`session_id` |
| `cost` | token/费用核算 | `session_tokens`、`session_cost`、`input_tokens`、`output_tokens`、`cache_read_tokens`、`cache_write_tokens`、`reasoning_tokens`、`session_id` |
| `status` | 非关键状态或信息 | `message`、`session_id?`、`data?` |
| `error` | 错误消息 | `message`、`request_id?` |
| `retry` | 失败的模型调用即将重试；回合尚未结束 | `purpose`、`provider`、`model`、`attempt`、`max_retries`、`delay_ms`、`reason`、`message`、`session_id?` |
| `mcp_notification` | 从 MCP 服务器转发的通知 | `server`、`method`、`params`、`tool_id?` |
| `skill` | 技能生命周期事件（`activate` / `use` / `forget`） | `action`、`name`、`trigger?`、`session_id` |
| `evolution` | 生成行为的生命周期事件 | `action`、`id`、`name`、`kind`、`state`、`scope`、`session_id` |
| `injected` | 注入循环的非用户消息（定时任务、monitor、后台智能体/任务、tap 运行、技能、webhook、护栏等） | `source_kind`、`source_label`、`content`、`session_id` |

`session_cost` 始终是数字。价格未知的请求按 `0` 计算，此时事件会带有 `unpriced: true`。

WebSocket 传输还会对每个有效的客户端帧发送 `ack`，其中包含请求关联信息和会话标识。经管道运行的 `run --format jsonl` 没有传入的 WebSocket 帧，因此无须确认。

`jsonl` 运行的示例事件（每个对象占一个物理行）：

```jsonl
{"type":"status","message":"Session created: my-session","session_id":"my-session"}
{"type":"tool_use","tool":"mcp","tool_id":"call_abc","server":"runtime","params":{"action":"list"},"session_id":"my-session"}
{"type":"tool_result","tool":"mcp","tool_id":"call_abc","server":"runtime","content":"No MCP servers configured or registered.","success":true,"session_id":"my-session"}
{"type":"assistant","content":"No additional MCP servers were found.","session_id":"my-session"}
{"type":"cost","session_tokens":1234,"session_cost":0.0,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":30,"cache_write_tokens":4,"reasoning_tokens":0,"session_id":"my-session"}
```

如果要流式输出每一条 assistant 消息，可以用 `jq` 过滤（`jq` 需要另行安装）：

```bash
echo "Summarize recent changes" | octomind run --format jsonl \
  | jq -r 'select(.type == "assistant") | .content'
```

如果只需要一次性运行结束后的最终 assistant 消息，可以先收集全部事件，再取最后一条：

```bash
printf '%s\n' 'Summarize recent changes' | octomind run --format jsonl \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content // empty'
```

这种方式要等到 EOF 才有结果，因此守护会话应使用流式过滤。请同时检查生产方进程的退出状态和所有 `error` 事件；会话初始化之前发生的失败可能只出现在 stderr 上。

### 通过管道执行斜杠命令

根据这两个字段区分各行。假设新会话 `notes` 只发出一次模型请求，下面的示例会依次输出 `assistant`、`cost`、`cost`，然后是 `list` 和 `effort`。

```bash
echo 'hello' | octomind run --format jsonl --name notes > notes.jsonl
jq -r '.type // .command_type' notes.jsonl
echo '/list' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
echo '/effort' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
```

这两条命令输出结果后就退出，无需等待后续的 `cost` 事件。WebSocket 将命令结果放在 `status.data` 中。以下仅列出 CLI 结果中的部分字段。

```jsonl
{"command_type":"list","sessions":[{"name":"notes"}],"total_sessions":1}
{"command_type":"effort","new_effort":"medium","changed":false}
```

### 读取会话累计费用

单次运行退出时可能再发一帧 `cost`。读到文件末尾后，对每个 `session_id` 取最后一帧 `cost` 的 `session_cost`，不要累加各帧的值。上例只有一个会话，可以用下面的过滤器。

```bash
jq -s 'map(select(.type == "cost")) | last.session_cost // empty' notes.jsonl
```

如果这次请求花费 0.01 美元，出现两次 `0.01` 时总费用仍是 0.01 美元。用 `--resume` 恢复会话后，减去此前的累计费用即可估算本回合的费用（`0.02 - 0.01 = 0.01` 美元）。

## Schema 强制（`--schema`）

把这个 schema 存为 `todos.schema.json`：

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["todos"],
  "properties": {
    "todos": {"type": "array", "items": {"type": "string"}}
  }
}
```

把该文件传给 `octomind run`，即可要求回答符合这一结构：

```bash
printf '%s\n' 'List three follow-up tasks for a completed deployment' | octomind run --format jsonl --schema todos.schema.json
```

- schema 会附加到本进程中的所有模型请求上，包括工具调用之后的后续请求和守护模式下的回合。活动事件仍保持原有的外层结构；模型的回答放在 `assistant.content` 字符串里。
- 你的模型的提供商必须报告支持结构化输出，否则运行在启动时失败。这一报告来自 Octomind 构建时使用的提供商库；它不保证每条路由都会强制执行 schema。
- 与 `--model` 一样，schema 是**运行时覆盖**：它不会随会话持久化，因此恢复会话时需要再次传入。
- 文件必须能解析为 JSON，且根节点是对象；Octomind 在加载时不会编译整个 schema。现成可用的示例见 [`config-templates/todos.schema.json`](../../config-templates/todos.schema.json)。
- `--schema` 只存在于 `octomind run`——WebSocket 和 ACP 的会话初始化消息不接受 schema。

即使回答成功符合 schema，它仍然放在一个事件里返回：

```json
{"type":"assistant","content":"{\"todos\":[\"Check logs\",\"Verify health\",\"Record the release\"]}","session_id":"deployment"}
```

回答需要从事件的外层结构中单独解码出来：

```bash
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content | fromjson'
```

恢复会话时，需要再次提供 schema：

```bash
printf '%s\n' 'List remaining tasks' | octomind run --name deployment --format jsonl --schema todos.schema.json
```

请在你自己的应用中用你的 schema 校验回答。启动检查和 JSON 解析并不保证每个回答都满足 schema。

压缩单独做这项检查：如果提供商声明它对该模型强制执行 schema，压缩就发送严格的 JSON schema；否则要求 XML 并在本地解析。配置方法见 [上下文压缩](08-compression.zh-cn.md)。

## 双向客户端

如果客户端需要发送后续回合，可以启动任一种服务器模式：

```bash
octomind server --host 127.0.0.1 --port 8080
```

或者让 ACP 客户端来启动：

```bash
octomind acp
```

WebSocket 使用与 JSONL 相同的一组事件。先发送 session 帧，等收到它的状态事件后，再发送用户消息：

```jsonl
{"type":"session","request_id":"create-1","session_id":"deployment"}
{"type":"message","request_id":"turn-1","session_id":"deployment","content":"Summarize the deployment status"}
```

`ack` 只确认服务器接受了一个有效的帧，并不表示对应的工作已经完成。请用 `request_id` 关联确认和错误消息，用 `session_id` 关联会话事件。浏览器连接需要匹配的 `--allow-origin`：

```bash
octomind server --allow-origin http://localhost:3000
```

ACP 把活动映射为原生会话更新并支持 `_octomind/command` 请求。完整命令载荷见 [编辑器集成](12-editor-integration.zh-cn.md)。两种传输在创建会话时都不接受 schema。

## 常见问题

**为什么回答仍是字符串？** `--schema` 约束的是 `assistant.content` 内部回答的结构，因此你需要把这个字符串再按 JSON 解析一次。事件的外层结构不变。

**为什么启动时拒绝我的 schema？** 请检查该文件是否可读、是否是合法的 JSON、顶层是否为对象。如果模型报告不支持结构化输出，请用 `--model` 选择一个兼容的模型。

**为什么 Octomind 失败后管道看起来成功？** 在 Bash 中启用 `pipefail`，避免下游过滤器掩盖上游命令的失败：

```bash
set -o pipefail
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -c 'select(.type == "assistant")'
```

## 源码参考

- [CLI 和 stdin](../../src/commands/run.rs)
- [事件载荷](../../src/protocol.rs)
- [schema 加载与能力检查](../../src/session/completion.rs)
- [压缩 JSON/XML 选择](../../src/session/chat/conversation_compression/ai.rs)

## 另请参阅

- [CLI 参考](../reference/01-cli-reference.zh-cn.md)
- [工作流](09-workflows.zh-cn.md)
- [上下文压缩](08-compression.zh-cn.md)
- [编辑器集成](12-editor-integration.zh-cn.md)
- [WebSocket 服务器](../integration/01-websocket-server.zh-cn.md)
