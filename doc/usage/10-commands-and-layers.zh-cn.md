# 自定义命令、智能体和提示词模板

为 Octomind 添加自定义命令、ACP 子智能体和提示词模板：在配置目录中的 TOML 文件里定义。

## 开始使用

随附的 `reduce` 命令通过本地 `reduce` 角色压缩对话历史。在现有会话中：

```text
/run
/run reduce
```

在 Unix 上可以[重新加载配置](03-configuration.zh-cn.md#reload-a-running-process-unix)来加载指向现有角色的命令。如果改动添加了 `[[roles]]` 条目（如下面的 `analysis`），整个重载会被拒绝，请改为重启 Octomind。全新启动如下：

```bash
octomind run assistant
```

配置位置和加载规则见 [配置参考](../reference/03-config-reference.zh-cn.md)。

## 扩展类型

- **命令** — 以 ACP 为后端的步骤，用 `/run <name>` 交互触发（`[[commands]]`）。
- **智能体** — 经 `orchestration:tap` 委派的已安装或会话私有 tap 角色。
- **提示词** — 用 `/prompt <name>` 排队的可复用提示词模板（`[[prompts]]`）。

它们都由用户定义（或由 tap 提供）。默认配置带一个命令（`reduce`）和一个智能体（`context_gatherer`）。

## 自定义命令

命令用 `/run <name> [input]` 运行，经 ACP（Agent Client Protocol）执行。模型、系统提示词和 MCP 工具访问放在 `[[roles]]` 配置中——命令经 `command` 字段引用角色。

写成 `octomind acp <role>` 的命令在会话自身进程内运行，因此不为它启动任何东西。其他程序作为子进程启动，并且必须通过 stdio 使用 ACP 通信。某些情况下 `octomind acp` 仍会单独启动一个进程，具体见 [智能体委派](../integration/02-acp-protocol.zh-cn.md#agent-delegation)。

### 配置

下面是一个示例自定义命令——默认不随附，需要 `[[roles]]` 中有匹配的 `analysis` 角色（见下面的角色示例）：

```toml
[[commands]]
name = "analysis"
description = "Analyze the previous response and current request"
command = "octomind acp analysis"
input_mode = "last"
output_mode = "append"
output_role = "assistant"
```

`input_mode`、`output_mode` 和 `output_role` **全部必填**——它们没有 serde 默认值，省略任一个都是 TOML 解析错误。只有 `workdir` 有默认值（`"."`）。

### 输入模式

命令如何接收对话输入：

| 模式 | 说明 |
|------|-------------|
| `"last"` | 显式输入加上最后一条助手回复；输入为空时，则使用最后一条助手回复或最后一个真实的用户任务 |
| `"all"` | 按时间顺序的非系统记录，后跟当前任务 |
| `"summary"` | 将助手文本拼接后截断到 2000 个字符，再加上当前输入和一个总结请求 |

### 输出模式

命令输出如何影响会话：

| 模式 | 说明 |
|------|-------------|
| `"none"` | 中间处理，不修改会话 |
| `"append"` | 把输出作为新消息加入会话 |
| `"replace"` | 保留第一条系统消息，重建欢迎/指令，插入全部命令输出 |
| `"last"` | 只把最后一条回复追加到会话（忽略多个输出） |
| `"restart"` | 清除全部消息，只插入最后一个命令输出 |

### 命令字段

| 字段 | 类型 | 必填 | 说明 |
|-------|------|----------|-------------|
| `name` | string | 是 | 命令名，在 `/run` 后输入 |
| `description` | string | 是 | 人类可读的用途（帮助中显示） |
| `command` | string | 是 | 要执行的 ACP 命令：`octomind acp <role_name>` |
| `workdir` | string | 否 | 工作目录（唯一带默认值的字段：`"."`）。相对路径按会话工作目录解析。 |
| `input_mode` | string | 是 | `"last"`、`"all"` 或 `"summary"` |
| `output_mode` | string | 是 | `"none"`、`"append"`、`"replace"`、`"last"`、`"restart"` |
| `output_role` | string | 是 | `"assistant"` 或 `"user"`——输出消息的角色。无默认值，须显式设置。 |

`command` 字段按空白拆成可执行文件和参数；不经 shell 求值。不要嵌入 shell 引号、管道或环境变量赋值。如果启动逻辑比较复杂，请让 `command` 指向一个负责启动 ACP 服务器的包装可执行文件。模型、系统提示词和工具访问由 ACP 子角色解析。

上面 `analysis` 命令指向的示例角色定义（在配置中或来自 tap）：
```toml
[[roles]]
name = "analysis"
system = "Analyze the supplied code or requirements. Identify assumptions, concrete risks, and next steps."
welcome = ""

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 用法

```text
/run
/run analysis Check the assumptions in this design
```

`/run` 经 `Config::get_role_config` 解析命令；按照当前的配置合并方式，全局的 `[[commands]]` 集合会提供给各个角色。父会话使用当前角色解析出的命令集，而 `command` 指定的可执行文件决定使用哪个子角色。命令名后面的其他文字会作为显式输入；如果没有输入任何内容，`/run` 会提供最后一个真实的用户任务。会话和请求花费检查可能在子进程启动前拒绝执行。

## 智能体

创建、运行和保存专家智能体见 [把工作委派给 tap 角色](../use-cases/05-multi-agent-delegation.zh-cn.md)。

## 提示词模板

经 `/prompt <name>` 发送到会话的可复用提示词。提示词文本排入会话收件箱，下一回合由主循环作为普通**用户消息**取出——因此 AI 会把它当作一个新的用户回合来回应，而不是把它悄悄追加到对话中。模板原样发送：提示词模板变量替换（`{role}`、`{model}` 等）目前未实现。

`description` 字段是可选的；下面示例设置了它，但可省略。

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""

[[prompts]]
name = "explain"
description = "Ask for detailed explanation"
prompt = "Please provide a detailed explanation of the code/concept above."

[[prompts]]
name = "test"
description = "Request test cases"
prompt = """Please help create comprehensive tests:
- Unit test cases
- Edge cases and error conditions
- Integration test considerations"""
```

### 用法

```text
/prompt
/prompt review
```

## 常见问题

**为什么 `/run` 里没有我的命令？** 把它放进 `[[commands]]`。如果目标角色已存在，在 Unix 上重载配置或重启 Octomind。如果还添加了 `[[roles]]` 条目，整个重载会被拒绝，请重启。然后再次执行 `/run` 列出已加载命令。

**为什么命令启动失败？** 确认其可执行文件已安装且角色能解析。定义命令并不会定义角色。

```bash
octomind acp analysis --help
```

这条命令只检查命令行语法，并不会启动或校验自定义角色。要检查能否执行，请开启一个会话，用一小段输入调用该命令：

```text
/run analysis Summarize the assumptions in the previous answer
```

**为什么 replace 删掉了我的对话？** `output_mode = "replace"` 保留第一条系统消息，重建欢迎/指令，并用命令输出替换旧对话。需要保留对话时用 `append`。

## 源码参考

- [随附定义](../../config-templates/default.toml)
- [命令字段与输入准备](../../src/session/layers/layer_trait.rs)
- [命令输出模式](../../src/session/chat/command_executor.rs)
- [智能体执行](../../src/acp/driver.rs)
- [提示词排队](../../src/session/chat/session/commands/prompt.rs)

## 另请参阅

- [MCP 工具](07-mcp-tools.zh-cn.md)
- [上下文压缩](08-compression.zh-cn.md)
- [工作流](09-workflows.zh-cn.md)
- [角色](06-roles.zh-cn.md)
- [编辑器集成](12-editor-integration.zh-cn.md)
