# 护栏：安全的 AI 智能体策略、钩子与验证器

用 `.agents/guardrails.toml` 设置 AI 智能体护栏：转换会话输入、拒绝匹配的工具调用、运行反馈脚本。
本指南面向配置这些规则并检查其执行边界的项目作者。

如需针对用户请求的语义检查，Besydr 插件提供工具准入检查（默认开启）。它在工具执行前运行；见[Besydr 插件](14-supervisor.zh-cn.md)和
[Besydr 的工作机制](https://besydr.com/docs/mechanics)。

## 开始使用

在项目根目录创建一个输入转换脚本：

```bash
mkdir -p .agents scripts
cat > scripts/prepare-input.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' 'Project rule: distinguish observed results from assumptions.'
cat
EOF
chmod +x scripts/prepare-input.sh
```

把此条目添加到 `.agents/guardrails.toml`（文件不存在则创建）：

```toml
[[pipe]]
name = "prepare"
command = "./scripts/prepare-input.sh"
roles = ["developer"]
```

开新会话以加载：

```bash
printf '%s\n' 'Explain the project rule added to this request.' | octomind run developer --format jsonl
```

该管道会把规则加在输入前面。下面的示例是该文件的替代或补充内容；不要组合多个匹配所有的管道，因为一条消息最多匹配一个。
脚本示例假定是 Unix 且已安装相应解释器；保存后给每个文件加可执行权限。`command` 和 `script` 是可执行文件路径，
不是带参数的 shell 命令字符串。

## 概述

| 段 | 阶段 | 作用 | 副作用 |
|---|---|---|---|
| `[[pipe]]` | 模型之前 | 在模型看到之前转换或校验用户输入 | 非零退出 → 硬停止；stdout 替换用户消息 |
| `[[guard]]` | 调用之前 | 阻止工具运行 | 向模型返回合成的错误结果 |
| `[[hook]]` | 结果之后 | 针对工具结果运行脚本 | 非零退出 → 脚本 stdout 推入会话收件箱（在后续请求中作为系统托管反馈送达） |
| `[[validator]]` | 回合结束 | 在助手最终消息后运行脚本 | 非零退出 → stdout 放在 `<validation>` 标签里推入会话收件箱 |

四者都在同一文件中。没有任何一项是必需的；文件不存在就表示没有自定义规则。插件可以为会话注册更多规则；Octomind 把它们追加在自定义规则之后（见[常见问题](#常见问题)）。

**谁能阻止、谁只能提醒**：只有 `[[pipe]]` 和 `[[guard]]` 能*拦截*——管道在模型看到消息前停下它，guard 在工具运行前阻止调用。
`[[hook]]` 和 `[[validator]]` 只能*提醒*：它们的反馈不撤销工具结果，只是向收件箱推一条模型在下一回合读到的消息。

## 文件位置

`<workdir>/.agents/guardrails.toml` — 会话开始时重新加载。解析错误打印到 stderr 并按没有自定义规则处理；损坏的文件绝不会使交互会话崩溃。
没有人能应答的运行（管道输入或 `--format`，带或不带 `--daemon`）则改为启动失败，给出解析错误并以非零状态退出，
从而绝不会在本应强制执行的规则缺失的情况下运行。

规则和运行历史只在当前会话范围内有效。修改不会热加载。开新会话以重新加载规则并重置历史。

规则运行的脚本与规则一起做快照：内容在规则加载时读取，每次运行执行的是 Octomind 数据目录中的私有副本（`<data>/guardrails/`），
而不是工作目录中的文件。因此会话中途编辑管道、钩子或验证器脚本，规则仍按原样运行；修改在下次重载时生效。
这也防止智能体通过改写脚本来更改或禁用规则。规则加载时缺失的脚本，即使会话中途出现也不会被采用。

因为 `$0` 指向私有副本，需要加载自身旁边文件的脚本必须用 `$OCTOMIND_SCRIPT_DIR`（原始脚本的目录），而不是
`dirname "$0"`。相对工作目录的路径照常有效：`cwd` 仍是会话工作目录。

## 匹配 DSL

用于 `match`（guard、hook）内部，以及 `when` 条目内部（guard、validator）：

```text
capability                       # any call to that capability
capability(regex)                # regex matched against full args JSON
capability(arg_name=regex)       # regex matched against a specific arg
```

- **capability** = 从 tap 清单或运行时叠加解析出的确切 MCP 能力名（例如 `shell`、`filesystem-read`、`filesystem-write`）。
  匹配是相等比较，不是前缀或模糊检查：工具名或 MCP 服务器名只有恰好等于解析出的能力名时才有效。没有所属能力的工具永不匹配。
- **对完整参数 JSON 的正则** = 把调用的 params 对象序列化为 JSON 后匹配。用于任意参数的模式。
- **针对参数** = 只对该参数值做正则匹配。字符串参数直接匹配（不带引号）；数组/对象/数字按其 JSON 形式匹配。
  例如：`paths=secret` 匹配 `paths=["a","b/secret.env"]`，因为待匹配文本是 `["a","b/secret.env"]`。

> **两个命名空间，一个词。**“能力”一词出现在三处，有**两种不同含义**，请留意：
> - 在 `match` / `when` 目标和钩子载荷（`capability` 字段 / `OCTOMIND_CAPABILITY` 环境变量）中，指
> **能力名**——拥有该工具的、解析出的 tap 能力（例如 `shell`、`filesystem-read`）。
> - 在 `[[guard]] has` 中指 **MCP 服务器名**——角色中生效的已配置 `[[mcp.servers]]` 条目名
> （例如 `core`、`runtime`、`orchestration`、`filesystem`）。它们*不是*能力名，所以 `has = "filesystem-read"`
> 只有当它同时也是实际配置的服务器名时才有效。

### 工具调用如何解析到能力

`match` / `when` 目标以及钩子的 `capability`/`OCTOMIND_CAPABILITY` 值都使用**能力名**。Octomind 按如下方式把调用的
`(server, tool)` 对解析为该名称：

1. **静态 tap 清单优先** — 从每个已安装能力的 `allowed_tools` 构建 `(server, tool) → capability` 映射。
  当 `allowed_tools` 列出 `server:tool`（精确）或 `server:*`（通配）时，该能力“拥有”此工具。精确的
  `(server, tool)` 条目优先于 `server:*`；同一映射内以先发现的所有者为准。
2. **运行时叠加兜底** — 再检查运行时能力激活贡献的静态服务器工具追加项，使用确切工具名。
3. **没有所有者 → 不匹配**。两个查找表都没有的工具解析不到能力，无法匹配 DSL 目标。如果某个已安装能力声明了直接配置工具的
  `(server, tool)` 对，它仍可有所有者。

因此例如 `view` 工具的能力名，是在 `allowed_tools` 中列出 `filesystem:view`（或 `filesystem:*`）的那个 tap 能力——
而不是服务器名 `filesystem`。`/mcp full` 显示服务器/工具名，而不是解析后的能力所有权映射。查看已安装的能力提供方文件，
要实时观察则看钩子载荷的 `capability` 值。下面的钩子不带 `match` 过滤即可工作，包括没有能力所有者的本地工具：

```toml
[[hook]]
on = "any"
script = ".agents/hooks/show-owner"
```

```bash
mkdir -p .agents/hooks
cat > .agents/hooks/show-owner <<'EOF'
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
print(json.dumps({key: payload[key] for key in ("tool", "capability")}), file=sys.stderr)
sys.exit(1)
EOF
chmod +x .agents/hooks/show-owner
```

用 `/loglevel debug` 运行并发起一次工具调用。这个诊断脚本以 1 退出，使钩子执行器记录 stderr；它的 stdout 为空，避免收件箱反馈。
用完删除该诊断钩子。

```text
/loglevel debug
Use an available read-only tool to inspect the project directory.
/loglevel info
```

## `when` 条件（带符号列表）

用于 `[[guard]]`（会话全程历史）和 `[[validator]]`（自上次运行以来的历史）。每个条目是一个带符号前缀的 DSL 目标：

```toml
when = [
  "+filesystem-write",                  # was used
  "-shell(command=cargo test)",         # was NOT used
]
```

- `+target` = 相关历史窗口中至少存在一次匹配调用。
- `-target` = 相关历史窗口中不存在匹配调用。

所有 `when` 项必须同时满足。历史是会话中被放行调用的日志，在执行前记录；被拦截的调用不进入，之后的工具错误也不会抹掉已放行的调用。

## `pipe` 护栏：模型之前的输入转换

在**模型看到之前**对原始用户输入运行匹配的脚本。脚本从 stdin 接收用户消息；它的 stdout 替换发给模型的消息。非零退出是硬停止——
消息不发给模型，并显示错误。

每条用户消息最多匹配一个 `[[pipe]]`；匹配多个是错误。

```toml
[[pipe]]
name    = "prepare"                        # required: identifier
command = "./scripts/prepare-input.sh"       # required: path relative to workdir
match   = ".*"                              # optional: regex on user message text
when    = "any"                             # optional: "first" | "any" (default)
roles   = ["developer"]                    # optional: role filter
```

### 语义

- 对每条用户消息求值（受过滤器约束）。
- 过滤求值顺序（从最廉价开始）：`roles` → `when` → `match`。
- 每条消息最多匹配一个管道。匹配两个及以上时显示错误，消息不发给模型。
- 管道在会话工作目录中运行。
- 输出等待超时：300 秒（与钩子和验证器相同）；stdin 并发写入。

### 字段

| 字段 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `name` | string | 是 | 标识，用于错误消息和 `PIPE_NAME` 环境变量 |
| `command` | path | 是 | 脚本路径，相对工作目录（或绝对路径） |
| `match` | regex | 否 | 对用户消息文本的正则；空 = 匹配所有消息 |
| `when` | enum | 否 | `"first"`（仅首条消息）或 `"any"`（默认，每条消息） |
| `roles` | 字符串列表 | 否 | 角色过滤；条目与运行中智能体的标签完全匹配，或指其命名空间（`:` 之前的部分）。`developer` 匹配 `developer` 和 `developer:acme`；`developer:acme` 只匹配该变体；`developer:default` 即 `developer` |

### 脚本约定

| 通道 | 用途 |
|---|---|
| **cwd** | 会话工作目录 |
| **stdin** | 原始用户消息文本 |
| **env** | `OCTOMIND_ROLE`、`OCTOMIND_WORKDIR`、`OCTOMIND_SCRIPT_DIR`、`PIPE_NAME`、`PIPE_RUN_COUNT`、`SESSION_MESSAGE_COUNT` |
| **stdout** | 替换用户消息（原样使用，不修剪） |
| **stderr** | 以 debug 级记录；非零退出时用于拒绝错误 |
| **exit 0** | stdout 成为新的用户消息 |
| **exit ≠ 0** | 硬停止——显示错误，消息不发给模型 |
| **timeout** | 300 秒；被终止 → 硬停止 |

### 环境变量

| 变量 | 说明 |
|---|---|
| `OCTOMIND_ROLE` | 当前会话角色（例如 `developer`） |
| `OCTOMIND_WORKDIR` | 会话工作目录路径 |
| `OCTOMIND_SCRIPT_DIR` | 原始脚本目录（`$0` 是会话快照副本） |
| `PIPE_NAME` | `[[pipe]]` 条目的 `name` 字段 |
| `PIPE_RUN_COUNT` | 本会话中该管道被调用次数（从 `1` 开始） |
| `SESSION_MESSAGE_COUNT` | 经过管道处理路径的条目数，包括当前这次，即使没有管道匹配或被拒绝；不是斜杠命令的计数 |

### 示例：校验输入格式

```toml
[[pipe]]
name    = "validate"
command = "./scripts/validate-input.sh"
```

保存为 `scripts/validate-input.sh` 并运行 `chmod +x scripts/validate-input.sh`：

```bash
#!/usr/bin/env bash
set -euo pipefail
input=$(cat)
if [[ "$input" != Task:* ]]; then
  printf '%s\n' 'Start the request with Task: followed by the work to do.' >&2
  exit 1
fi
printf '%s\n' "$input"
```

用此管道替换快速开始的管道后试试：

```bash
printf '%s\n' 'Task: Explain the project layout.' | octomind run developer --format jsonl
```

已知斜杠命令单独分派；管道无法用来禁止 `/exit` 或 `/done`。

### 示例：用上下文丰富首条消息

复用快速开始的脚本，用此管道代替匹配所有的条目：

```toml
[[pipe]]
name    = "context-enricher"
command = "./scripts/prepare-input.sh"
when    = "first"
roles   = ["developer"]
```
---

## `[[guard]]` — 调用前拒绝规则

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"   # required: DSL target on the call
has     = "filesystem"                   # optional: MCP server must be in merged config
when    = ["-filesystem-read"]           # optional: history filter
message = "rm -rf blocked."              # required: shown to the model
```

### 语义

- 按声明顺序求值；**以第一个匹配者为准**。
- 所有条件必须同时满足。只有在以下情况下规则才会触发：
  - `match` 目标匹配当前调用，且
  - 每个 `has` 条目都是合并后角色配置中某 MCP **服务器**的名称，且
  - 每个 `when` 项对会话调用日志都成立。
- **`has` 使用 MCP 服务器名，不是能力名**。它对照当前角色生效的已配置 `[[mcp.servers]]` 条目集合（例如 `core`、
  `runtime`、`orchestration`、`filesystem`）——*不是* `match`/`when` 用的能力词汇。该检查读取合并配置的服务器名；
  不验证实时连接，也不包含每个动态注册的服务器。
- 规则触发时，调用在执行器运行前被**拦截**。模型收到合成的工具错误：`[guardrail] <message>`。

### 字段

| 字段 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `match` | DSL 目标 | 是 | 要匹配的调用 |
| `has` | 字符串或列表 | 否 | 已配置 MCP **服务器**名过滤（例如 `core`、`filesystem`）；空 = 不过滤。不是能力名。 |
| `when` | `+/-target` 列表 | 否 | 历史过滤；空 = 不过滤 |
| `message` | string | 是 | 模型看到的文本 |

### 示例：分层 shell 策略

这些示例要求已安装能力所有权名称 `shell` 和 `filesystem-read`，以及用到 `has` 时名为 `filesystem` 的已配置服务器。
它们匹配字面参数文本，而不是 shell 语义；并不覆盖所有等价的破坏性命令。

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?\\s+/)"
message = "Refusing rm -rf on root paths."

[[guard]]
match   = 'shell(command=git push.*(?:--force(?:\s|$)|-f(?:\s|$)))'
message = "Force push blocked. Use --force-with-lease and ask first."

[[guard]]
match   = "shell(command=^ls\\b)"
has     = "filesystem"
when    = ["-filesystem-read"]
message = "Use the available file-listing tool instead of ls."
```

`has = "filesystem"` 检查 `filesystem` MCP 服务器在合并角色配置中；`when = ["-filesystem-read"]` 检查
`filesystem-read` *能力*本会话尚未使用——两个不同命名空间协同工作。

### 性能

guard **在任何工具启动前按到达顺序批量**求值。每个放行的调用记入会话日志，使同一批次的下一个调用能经 `when` 看到它，
即使前一个调用尚未执行或成功。被拦截的调用永远到不了执行器——不浪费时间。

---

## `[[hook]]` — 结果后脚本

```toml
[[hook]]
match  = "shell(command=^cargo build)"   # optional: filter on the call
result = "error\\[E\\d+\\]"              # optional: regex on result text
on     = "any"                           # optional: "success" | "error" | "any"
script = ".agents/hooks/cargo-summary.sh"   # required: path relative to workdir
```

### 语义

- 在每个工具结果落地后触发：普通工具批次完成之后、截断/精简和交给模型之前。
- 所有匹配的钩子都触发（并不是只触发第一个匹配的钩子）。多个钩子可组合。
- 被护栏拦截的工具不会触发钩子，因为它的合成结果并不是真实结果。
- 脚本在 stdin 和环境变量中拿到工具上下文。退出 0 = 无操作；退出 ≠ 0 = stdout 推入会话收件箱（在后续请求中作为系统托管反馈送达）。
  stdout 先修剪；修剪后为空时，即使非零退出也不推送任何内容。

### 字段

| 字段 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `match` | DSL 目标 | 否 | 调用过滤；空/空白 = 任意工具（跳过，视为无过滤） |
| `result` | regex | 否 | 对结果文本的正则；`result = ""` 编译为匹配一切的正则（与跳过空值的 `match` 不同），所以匹配任何结果，含空结果 |
| `on` | enum | 否 | `success`、`error` 或 `any`（默认） |
| `script` | path | 是 | 相对工作目录或绝对路径 |

### 脚本约定

| 通道 | 用途 |
|---|---|
| **cwd** | 会话工作目录 |
| **stdin** | JSON `{capability, tool, tool_id, params, result, success}`（`capability` = 解析出的能力名；工具不属于任何能力时为 `null`） |
| **env** | `OCTOMIND_CAPABILITY`、`OCTOMIND_TOOL`、`OCTOMIND_SUCCESS=1\|0`、`OCTOMIND_WORKDIR`、`OCTOMIND_SCRIPT_DIR` |
| **stdout** | 退出 ≠ 0 时推入会话收件箱；先修剪 |
| **stderr** | 非零退出时以 debug 记录，从不注入；退出 0 的 stderr 不记录 |
| **exit 0** | 无操作 |
| **exit ≠ 0** | 修剪后的 stdout → 收件箱；修剪后为空则不推送 |
| **timeout** | 300 秒；被终止 → 不注入 |

### 示例：每次构建后解析 cargo 错误

```toml
[[hook]]
match  = "shell(command=cargo (build|test|check))"
result = "error\\["
script = ".agents/hooks/cargo-summary.sh"
```

保存为 `.agents/hooks/cargo-summary.sh`（需要 `jq`）并加可执行权限：

```bash
#!/usr/bin/env bash
set -euo pipefail
payload=$(cat)
errors=$(printf '%s' "$payload" | jq -r '.result' | grep -oE 'error\[E[0-9]+\]' | sort -u || true)
[ -z "$errors" ] && exit 0
printf '%s\n' "Build emitted: $errors. Inspect the diagnostics before continuing."
exit 1
```

```bash
chmod +x .agents/hooks/cargo-summary.sh
printf '%s' '{"capability":"shell","tool":"shell","tool_id":"build-1","params":{"command":"cargo check"},"result":"error[E0308]: mismatched types","success":false}' | .agents/hooks/cargo-summary.sh
```

这个直接调用应打印诊断消息并以 1 退出；它不会运行 Cargo。

---

## `[[validator]]` — 回合结束脚本

```toml
[[validator]]
name   = "test-before-done"
match  = "(?i)\\b(done|finished|completed)\\b"   # optional: regex on assistant message
when   = [                                        # optional: tool-history filter
  "+filesystem-write",
  "-shell(command=cargo test)",
]
roles  = ["developer"]                            # optional: role filter
script = ".agents/validators/remind-tests.sh"
```

### 语义

- 在助手回合结束时触发一次（模型给出不再带工具调用的最终消息之后）。
- 每个验证器有自己在会话调用日志中的游标。`when` 对 `call_log[cursor..]` 求值——即**该验证器上次运行以来的调用**。
  运行时游标推进到 `call_log.len()`。
- 所有过滤器必须同时满足。一个都没设 → 每回合都触发（类似技能）。
- 护栏验证器在**每个**助手回合结束时运行（只受 `roles`/`when`/`match` 过滤器约束）。它们与技能 `SKILL.md`
  的 validate 脚本是独立系统，**不**受 `[skills].auto_validation` 配置开关控制——该开关只控制技能验证器。
- 退出 ≠ 0 时，stdout 经修剪后放进 `<validation validator="<name>">…</validation>` 推入会话收件箱。
  修剪后为空时，即使非零退出也不推送。

### 字段

| 字段 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `name` | string | 是 | 唯一标识，用于游标和 XML 标签 |
| `match` | regex | 否 | 对助手最终消息文本匹配 |
| `when` | `+/-target` 列表 | 否 | 对上次运行以来片段的历史检查 |
| `roles` | 字符串列表 | 否 | 角色过滤；条目与运行中智能体的标签完全匹配，或指其命名空间（`:` 之前的部分）。`developer` 匹配 `developer` 和 `developer:acme`；`developer:acme` 只匹配该变体；`developer:default` 即 `developer` |
| `script` | path | 是 | 相对工作目录或绝对路径 |

### 过滤短路顺序（从最廉价开始）

1. **角色过滤** — 列表中没有条目匹配当前会话角色时整个跳过该验证器。
2. **`when` 过滤** — 从该验证器游标处切分调用日志，执行 `+used / -unused` 检查。
3. **`match` 正则** — 对助手最终消息文本运行正则。

只有通过三个过滤器的验证器才启动脚本。游标**在异步执行任务被调度时**推进，早于得知操作系统进程是否启动成功。
启动失败、超时或非零退出仍会消耗该历史窗口。

### 脚本约定

| 通道 | 用途 |
|---|---|
| **cwd** | 会话工作目录 |
| **stdin** | JSON `{validator, role, assistant_text, triggered_by:[{capability,params}, …]}` |
| **env** | `OCTOMIND_VALIDATOR`、`OCTOMIND_ROLE`、`OCTOMIND_WORKDIR`、`OCTOMIND_SCRIPT_DIR` |
| **stdout** | 经修剪；退出 ≠ 0 时加上外层标签并推入收件箱 |
| **stderr** | 非零退出时以 debug 记录；退出 0 的 stderr 不记录 |
| **exit 0** | 无操作 |
| **exit ≠ 0** | `<validation validator="<name>">stdout</validation>` → 收件箱；stdout 修剪后为空则不推送 |
| **timeout** | 300 秒 |

`triggered_by` 列出上次运行以来片段中匹配 `+used` 目标的调用。当验证器未配置任何 `+used` 目标时，它包含该片段中的
**所有**调用——即该验证器上次运行以来发生的一切——所以常开验证器仍能看到完整的活动窗口。

### 示例：编辑后提醒检查

历史无法证明测试通过：下面的否定 shell 条件表示没有尝试过匹配调用，并不代表没有成功运行过。脚本要求模型尊重用户的验证要求。

```toml
[[validator]]
name   = "test-after-edit"
when   = ["+filesystem-write", "-shell(command=cargo test)"]
script = ".agents/validators/remind-tests.sh"
```

保存为 `.agents/validators/remind-tests.sh` 并加可执行权限：
```bash
#!/usr/bin/env bash
printf '%s\n' "Edits were attempted without a recorded cargo test call. Follow the user’s verification instructions and report validation limits."
exit 1
```

```bash
mkdir -p .agents/validators
# Save remind-tests.sh above in this directory before running chmod.
chmod +x .agents/validators/remind-tests.sh
```

### 示例：常开的回复检查

```toml
[[validator]]
name   = "validation-statement"
script = ".agents/validators/validation-statement"
```

没有过滤器意味着它经共享回复路径在每个回合结束时运行。把这个完整脚本保存为 `.agents/validators/validation-statement`：

```python
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
if "validation" not in payload["assistant_text"].lower():
    print("Include a validation statement describing what you checked and what remains unverified.")
    sys.exit(1)
```

```bash
chmod +x .agents/validators/validation-statement
printf '%s' '{"validator":"validation-statement","role":"developer","assistant_text":"Changed the docs.","triggered_by":[]}' | .agents/validators/validation-statement
```

这个直接检查会发出反馈并以 1 退出；包含验证说明即可得到退出 0。护栏验证器没有 `[skills].max_retries` 上限，
所以要让脚本在问题解决后停止发出反馈。

---

## 历史如何工作（调用日志）

对普通工具批次，会话维护一个单一的有序调用日志：`Vec<(capability, params)>`。每个**放行的**工具调用在执行前追加，
所以即使外部工具之后返回错误，调用仍留在历史中。被拦截的调用从不执行，故不记录。

- `[[guard]]` 的 `when` 读取整个日志（会话全程历史）。
- `[[validator]]` 的 `when` 读取 `log[cursor..]`，游标按验证器各自维护。
- `[[hook]]` 不用 `when`——它是逐结果的反应。

这些条件跟踪的是尝试过的调用，不是结果。`+shell(command=cargo test)` 条件可由失败的测试或同一批次中较早放行的调用满足。
要确认成功，请用实际脚本检查或工具结果。

主会话中单次调用的 `tap` 动作 `capability` 以内联方式运行。`[[guard]]` 规则对它生效，它也进入调用日志，但 `[[hook]]` 脚本不会为它运行。
护栏并不是完整的进程或文件系统沙箱。

---

## 执行顺序

```text
User sends message
  ├── run_pipe (pre-model):
  │     evaluate [[pipe]] rules (roles → when → match)
  │     at most one pipe may match; multiple = error
  │     if matched → spawn script, stdin = user message
  │       exit 0 → stdout replaces user message
  │       exit ≠ 0 → hard stop, error displayed
  │     if no match → pass through unchanged
LLM receives (possibly transformed) user message
LLM emits tool calls [t0, t1, …]
  ├── check_batch (pre-call):
  │     for each ti in arrival order:
  │       resolve capability
  │       evaluate [[guard]] rules
  │       if blocked → don't spawn, return synthetic error
  │       if allowed → record in call log; execute after batch checks
  ├── join_all (parallel tool execution)
  ├── run_hooks (post-result):
  │     for each (call, real result):
  │       evaluate [[hook]] rules
  │       spawn matching scripts in parallel
  │       non-zero exits with non-empty (trimmed) stdout → inbox push
  ├── truncate large plain-text outputs (a plugin may also condense them)
  ├── return results to the LLM
LLM produces final assistant message (no more tool calls)
  ├── run_turn_validators:
  │     for each [[validator]] in declaration order:
  │       role filter → when filter → match filter
  │       survivors spawn scripts; advance their cursors immediately
  │         (cursor moves regardless of exit code — "the validator ran")
  │       collect outputs; non-zero exits → wrap + inbox push
Inbox feedback flows into a subsequent API request as system-managed user-role content
```

---

## 收件箱路由

钩子和验证器的注入进入**会话收件箱**——与技能验证器、定时消息、webhook 等共用的队列。会话循环在下一次 API 请求前清空收件箱。
每个非零退出且修剪后 stdout 非空的脚本产生一条收件箱条目；条目按入队顺序送出。

护栏发出的收件箱来源类型（JSONL/WebSocket 输出中的 `source_kind` 字段）：

| 来源 | 时机 |
|---|---|
| `guardrail_hook` | 某个 `[[hook]]` 脚本非零退出（且修剪后 stdout 非空） |
| `guardrail_validator` | 某个 `[[validator]]` 脚本非零退出（且修剪后 stdout 非空） |

这两个值让你区分护栏注入与同一队列中的其他来源——`skill_validator`、`schedule`、`monitor`、`background_job`、`webhook`、
`tap_run`、`skill` 和 `inject`。按 `source_kind` 搜索 JSONL/WebSocket 流即可只过滤出护栏输出。
完整的结构化输出 schema 见 [WebSocket 服务器](../integration/01-websocket-server.zh-cn.md)。

---

## 编写建议

- **先宽松，逐步收紧**。错误的 `[[guard]]` 会阻断实际工作；错误的 `[[validator]]` 只是唠叨。迭代阶段优先用验证器。
- **条件规则用 `+used / -unused`，不要堆多个 `[[guard]]`**。用 `when` 组合两条规则比三条不带历史的规则清晰。
- **保持脚本快速**。钩子和验证器脚本在回合边界同步运行；30 秒的脚本就是 30 秒停顿。300 秒超时是兜底，不是目标。
- **stdout = 消息，stderr = 调试**。注入噪声会消耗模型上下文并可能触发另一次回复。反馈由系统托管，不是新的用户指令。要精确。
- **先检查脚本行为**。用上面的直接 stdin 示例，再观察实际会话注入。例如安装了 validation-statement 验证器后：

```bash
printf '%s\n' 'Reply with the single word Hello.' | octomind run developer --format jsonl \
  | jq 'select(.type == "injected") | select(.source_kind == "guardrail_validator")'
```

这检查的是反馈事件，不是 guard 是否拒绝了工具。guard 返回工具错误而不是注入的钩子/验证器事件，模型的工具选择也可能不同。

---

## 与技能的区别

| | 技能验证器（`programming-rust` 等） | 护栏（`[[validator]]`） |
|---|---|---|
| 来源 | `<tap>/agents/<namespace>/skills/<name>/validate` | `.agents/guardrails.toml`（项目） |
| 触发 | 技能活动且启用验证 | 在护栏文件中声明 |
| 状态 | 技能自动激活 | 每个验证器在调用日志中的游标 |
| 过滤 | 技能活动时总是 | `roles` + `when` + `match` |
| 受 `[skills].auto_validation` 控制 | 是——该开关启用/禁用技能 validate 脚本 | 否——护栏验证器总在回合结束时运行 |
| 外层标签 | `<validation skill="…">` | `<validation validator="…">` |

它们共用收件箱路径和“失败即激活”模式，但位于不同层——技能可跨项目复用，护栏是项目本地策略。

## 常见问题

**为什么规则没加载**？交互会话中，解析错误会使整个自定义文件失效（非交互运行则拒绝启动）。检查 TOML 语法、正则转义、
带符号的 `when` 条目以及管道/验证器名称唯一。开新会话并查看调试输出：

```bash
octomind config --log-level debug
octomind run developer
```

**为什么拒绝规则不匹配**？它的目标是解析出的能力名，不是工具名。用上面的所有权钩子；没有所有者的工具需要不带过滤的钩子或其他强制机制。
`has` 检查配置中的服务器成员，`roles` 过滤匹配智能体的标签或其命名空间。

**为什么没有脚本反馈**？钩子/验证器只在非零退出时注入非空 stdout。超时或启动失败不注入修复反馈。检查可执行权限和脚本路径。
超时时直接子进程被杀掉；但不保证清理它的后代进程。

**生成的规则会覆盖这个文件吗**？不会。插件可以为会话注册规则，Octomind 把它们追加在自定义规则之后。Besydr 插件对其生成的规则就是这样做的，
默认开启；用它的 `/learning evolution` 命令管理。见[学习](13-learning.zh-cn.md)。

## 源码参考

| 功能 | 源码 |
|---------|--------|
| 文件 schema 与匹配 | [src/config/guardrails.rs](../../src/config/guardrails.rs) |
| 会话状态、所有权、历史 | [src/session/guardrails.rs](../../src/session/guardrails.rs) |
| 管道执行 | [src/session/pipe.rs](../../src/session/pipe.rs) |
| 钩子与验证器 | [src/session/hooks.rs](../../src/session/hooks.rs) |
| 批次排序与收件箱路由 | [src/session/chat/response/tool_execution.rs](../../src/session/chat/response/tool_execution.rs)、[src/session/inbox.rs](../../src/session/inbox.rs) |
| 插件注册的规则 | [src/session/guardrails.rs](../../src/session/guardrails.rs)（`sync_plugin_rules`） |

## 另请参阅

- [技能](15-skills.zh-cn.md)
- [本地工具](17-local-tools.zh-cn.md)
- [Token 效率](16-token-efficiency.zh-cn.md)
- [跨会话学习](13-learning.zh-cn.md)
- [WebSocket 服务器](../integration/01-websocket-server.zh-cn.md)
- [配置参考](../reference/03-config-reference.zh-cn.md)
