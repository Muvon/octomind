# 长周期开发：恢复具名的 AI 智能体会话

使用具名会话和恢复功能，分多次持续开发：工作会保存下来，上下文增长受到控制。
本指南还说明恢复的会话能重建出什么。

## 开始并恢复一项任务

Octomind 把具名会话保存到磁盘。恢复同一个会话即可继续它的任务；需要独立对话时就开一个新会话。

### 第 1 天：开始任务

```bash
octomind run --name auth-refactor
```

在你的项目中明确给出任务及其约束：

```text
Refactor the authentication module to support OAuth2. First inspect the current implementation,
identify the affected files, and propose a design. Wait for my approval before editing.
```

用会话命令结束这次工作：

```text
/exit
```

消息和状态更新会随工作进行记录下来；正常退出还会保存会话元数据。不要指望直接关掉终端能让后台工作或经验提取完成。

### 第 2 天：恢复已保存的上下文

```bash
octomind run --resume auth-refactor
```

```text
Summarize the retained design decisions, inspect the current files for changes since our last sitting,
and continue with the implementation phase.
```

活动对话从日志重建，包括压缩检查点和保留的知识。压缩过的历史以摘要形式回来，而不是把每条原始消息放回模型上下文。
不带显式标签恢复时会还原保存的角色；给出标签则是有意改用该角色。

### 第 3 天：快速恢复

记不清确切的会话名？用 `--resume-recent`：

```bash
octomind run --resume-recent
```

它选取最近修改过、且由 Octomind 按同名（basename 相同）目录命名的会话，例如 `<date>-myproject-<time>-<id>`。
像 `auth-refactor` 这样的自定义名称匹配不到；对它请用 `--resume auth-refactor`。
同名目录可能匹配到相同的已保存会话。

要在已保存会话中交互式选择，使用不带参数的 `--resume`（需要终端）：

```bash
octomind run --resume
```

或者列出所有会话：

```bash
octomind run
```

```text
/list
# Lists saved sessions with metadata including name, date, model, tokens, and cost.
# Paginated 15 per page — use "/list 2" for the next page.
```

## 配置上下文管理

默认模板启用了自动压缩。下面是从模板中抄来的出厂限制；配置文件中，根级字段要放在任何表头之前：

```toml
max_session_tokens_threshold = 300000

[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
```

| 字段 | 默认值 | 含义 |
|---|---|---|
| `max_session_tokens_threshold` | `300000` | 上下文上限，还受模型窗口减去输出预留的进一步限制；`0` 表示只用模型上限 |
| `compression.threshold` | `120000` | 自动触发的基准值，以绝对 token 数计；`0` 关闭自动触发资格 |
| `compression.knowledge_retention` | `25` | 保留的关键知识条目数；`0` 表示不裁剪这些条目 |
| `compression.analysis_findings_max_tokens` | `6000` | 保留分析发现的 token 预算；`0` 表示不保留 |

在一个很长的自主回合中，基准触发值呈几何增长，遇到真正的新用户回合时重置。压缩的深度和时机还会考虑实测的增长量和预期节省。
普通压缩可以在智能体工作时后台运行；摘要在之后的某个轮次边界应用。接近上下文上限时会强制压缩并等待完成。
如果剩余上下文仍超过可用上限，请求会失败，而不是发送超大的提示。

自动压缩保留正在进行的交互和已生效的技能指引。`/done` 用同一套压缩机制作为显式的任务边界：它可以压缩整个任务，
并且不保留注入的技能。两条路径都不保证每个细节在摘要后仍然存在。压缩模型在 `[compression.model]` 单独配置；
完整机制见[上下文压缩](../usage/08-compression.zh-cn.md)。

## 操作长会话

查看用量和当前上下文中的消息：

```text
/info
/context
/context large
```

`/context large` 过滤出文本超过 1000 字节的消息。它查看的是活动上下文，而不是整份历史日志。

### 完成任务或开始下一阶段

```text
/done
```

`/done` 直接强制压缩，不等自动阈值或成本保护。在 CLI 会话中，可以在后面附上下一个请求：先压缩，再把那段文字当作新的用户消息处理：

```text
/done focus on the API layer and the migration plan
```

后面附带的文字不会影响压缩摘要。单独的 `/done` 在压缩后返回，不退出会话。ACP 的提示路径同样支持后续指令；
WebSocket 命令消息和 ACP 命令扩展调用使用通用处理器，下一条提示应单独发送。

配置的 `reduce` 命令是一个独立的 ACP 变换，与自动压缩无关：

```text
/run reduce
```

只有当你的 `[[commands]]` 配置中有 `reduce` 条目时（默认模板里有）才能使用它。

### 把相关任务放在不同会话中

用不同会话并行处理相关任务：

```bash
# Main feature work
octomind run --name auth-refactor

# Bug found during refactoring
octomind run --name auth-bugfix-csrf

# Tests for the new feature
octomind run --name auth-tests
```

`/list` 查看已保存的会话，不会切换对话。退出当前会话再恢复另一个：

```text
/exit
```

```bash
octomind run --resume auth-bugfix-csrf
```

要在交互会话里重新开始，`/new` 接受一个可选的**显示标题**，并生成新的会话 ID。标题不是可用于恢复的会话名：

```text
/new Investigate the CSRF bug
```

每个会话有独立的对话状态。它不会创建 Git 分支，也不隔离工作区文件。

### 与智能体配合

对大型任务，把聚焦的调研委派出去，让主会话保留任务记录。如果你的角色有 `tap` 工具（默认的 `assistant` 智能体就有），可以这样提问：

```text
Delegate this to another agent: inspect the authentication tests. Report what their assertions cover and identify
missing cases before we change the implementation.
```

智能体的配置、工具参数和执行行为见[多智能体委派](05-multi-agent-delegation.zh-cn.md)。

### 跨会话延续知识

压缩总结的是一个会话。新配置默认列出的 Besydr 插件会保存经过筛选、有据可依的经验，供以后跨会话检索，
包括项目和角色记录以及全局用户规则。Octomind 本身不做这件事：没有插件就没有学习，相关设置在 Besydr 的配置中，
不在 `config.toml` 里。

`/done` 在对话被压缩之前把内容告知插件，因此经验提取可以从原始消息开始。会话正常结束时 Besydr 也会提取；
直接关掉终端可能让客户端来不及上报会话结束，那么该会话就什么都提取不到。

召回会把数量有限的一组经验加入当前请求的上下文。它不会把另一个会话的完整历史复制到新会话，也不保证每条经验都被召回。
连接了插件时，提取完成后可以查看存下的经验：

```text
/learning
/learning show 1
```

使用 `/learning` 返回的序号。经验如何形成、召回和淘汰，见[跨会话学习](../usage/13-learning.zh-cn.md)和
[Besydr 的学习页面](https://besydr.com/docs/learning)。

## 恢复与压缩的故障排查

**为什么 `/done` 提示没有可压缩的内容**？它的候选范围至少需要三条 user/assistant 消息（普通压缩需要五条）。
这是范围的最小规模，不是尾部保留的消息数。对话很短，或任务已压缩后再次执行 `/done`，都可能没有合格的范围。

**为什么找不到我的会话？**`--resume NAME` 要求存在一个可读的会话。使用 `/list` 或选择器给出的确切 ID、
同一个 `OCTOMIND_DATA_DIR`，自定义名称要显式用 `--resume`。使用隔离数据时：

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --name auth-refactor
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --resume auth-refactor
```

**为什么昨天的工具或任务不见了**？恢复重建的是对话状态，不是正在运行的子进程。重新建立需要的连接，
并重新检查停下时仍在运行的工作。如果想让动态 MCP 配置下次仍被选中，退出前先持久化；见[动态 MCP 服务器](06-dynamic-mcp-servers.zh-cn.md)。

**为什么 AI 需要重新查看某个文件**？保存的对话状态和压缩摘要描述的可能是旧的代码检出。让它先查看当前文件再继续，
尤其是在会话之外改过代码之后。

## 持久化参考

会话是 Octomind `sessions` 目录下只追加的 `.jsonl.zst` 文件（zstd 压缩的 JSON 行）：

| 平台或覆盖设置 | 目录 |
|---|---|
| macOS/Linux 默认 | `~/.local/share/octomind/sessions/` |
| Windows 默认 | `%LOCALAPPDATA%/octomind/sessions/` |
| 设置了 `OCTOMIND_DATA_DIR` | `$OCTOMIND_DATA_DIR/sessions/` |

恢复时重放消息记录和 `SUMMARY`、`COMPRESSION_POINT`、`RESTORATION_POINT`、
`KNOWLEDGE_ENTRY`、`COMMAND` 等标记。计划和定时快照恢复各自的状态。

| 保存的状态 | 恢复行为 |
|---|---|
| 消息、工具调用和结果 | 按压缩/恢复标记重建活动视图 |
| token 和成本记账 | 恢复保存的累计元数据和更新的用量记录 |
| 压缩知识 | 重放保留的知识条目；摘要替代被压缩的范围 |
| 定时任务 | 恢复最新一份可读的 `SCHEDULE_SNAPSHOT` |
| 模型和角色 | 恢复保存的状态，以启动时的显式覆盖为准 |
| 图片/视频附件 | 随消息记录序列化；在活动上下文中是否可用取决于消息是否保留 |

运行中的任务和动态服务器注册属于运行时状态。保存对话不会重启后台进程，也不会恢复被中断的工作流执行。

实现：[会话重放](../../src/session/persistence.rs)、
[压缩](../../src/session/chat/conversation_compression/mod.rs)、[压缩范围](../../src/session/chat/conversation_compression/range.rs)和[默认配置](../../config-templates/default.toml)。

## 另请参阅

- [会话](../usage/05-sessions.zh-cn.md)
- [上下文压缩](../usage/08-compression.zh-cn.md)
- [自适应学习](../usage/13-learning.zh-cn.md)
- [动态 MCP 服务器](06-dynamic-mcp-servers.zh-cn.md)
- [多智能体委派](05-multi-agent-delegation.zh-cn.md)
