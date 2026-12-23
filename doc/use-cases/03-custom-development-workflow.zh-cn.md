# 自定义 AI 开发工作流

本指南用来构建一个自定义开发工作流：细化请求、研究当前检出的代码，然后实现修复。
它面向编写本地工作流 TOML 的用户，涵盖顺序步骤和一个有上限的审查循环。

## 开始使用

使用外部命令 `octomind workflow <file.toml>` 把多次独立的 `octomind run` 调用串联起来。每个步骤都是一个独立会话，
有自己的角色、模型和工具。输出通过 `{{step_name}}` 替换在步骤之间传递。

独立的工作流文件在 shell 中用 `workflow` 子命令运行。在会话内部，
`/workflow <name> <input>` 运行 tap 工作流。两种入口见[工作流](../usage/09-workflows.zh-cn.md)。
运行示例之前，先安装 Octomind 并完成认证：

```bash
octomind login
```

> 本用例涵盖**顺序**步骤和**循环**步骤。工作流还支持**并行**和**条件**步骤，以及**图路由**
> （有上限的 `[[edges]]` 控制流图，带 `entry` 和 `max_transitions`）——这些内容以及
> `retries`、`timeout`、`model` 和变量替换的完整参考见[工作流](../usage/09-workflows.zh-cn.md)。

### 架构

```text
echo "fix the login bug" | octomind workflow dev.toml
    |
    v
[refine]        Clarify the request and identify likely files
    |
    v
[research]      Read code, search patterns, gather context
    |
    v
[execute]       Produce the fix with full understanding
    |
    v
stderr (each step's response + per-step stats + totals)
```

## 配置工作流

把下面内容保存为当前检出目录中的 `dev.toml`。它的 context 块读取 `AGENTS.md`；如有需要，把路径改成你的项目说明文件。
角色标签通过已配置的 tap 解析，以 `muvon/tap` 作为内置兜底（首次使用时克隆，之后解析时尝试更新）。你可以换成已安装的标签，
或显式定义的本地 `[[roles]]`。执行步骤演示了覆盖为 Anthropic 模型，需要 `ANTHROPIC_API_KEY`
以及该模型的访问权限；去掉它的 `model` 行即可使用解析出的角色自带的模型。

```toml
name   = "dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = """
Refine this request into a clear, actionable task. Guess which files might
be relevant, labeling guesses. Do not edit files. If already clear, return unchanged. Respond ONLY with the
refined task.

Request:
{{input}}
"""

[[steps]]
name    = "research"
role    = "developer"
session = "fresh"
workdir = "."                          # relative to the directory running the workflow
timeout = 300                          # seconds; 0 = no timeout (default)
prompt  = """
Gather the key context for this task. Search relevant files, read
implementations needed to verify behavior, and note conventions. Do not edit files. Output:
- Starting Points: key files/functions
- Patterns: code conventions
- Context: dependencies / related components

Task:
{{refine}}

Working directory: {{CWD}}
Project instructions:
<context>AGENTS.md</context>
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
model   = "anthropic:claude-sonnet-4-6"     # main model name override
retries = 1                                # one extra attempt on failure
prompt  = """
Implement the task using the gathered context.

Task:
{{refine}}

Context:
{{research}}
"""
```

示例使用了以下可选的顺序步骤字段（默认值来自 `src/workflow/schema.rs`，而不是全局配置）：

| 字段 | 默认值 | 作用 |
|-------|---------|--------------|
| `session` | `"fresh"` | `"fresh"` = 全新会话；`"continue"` = 在循环的各次迭代间恢复同一会话 |
| `model` | _（角色默认值）_ | 作为 `--model` 传递的 `provider:model` 覆盖；设置时不能为空 |
| `timeout` | `0` | 子进程被终止前的秒数；`0` = 不超时。超时计为一次失败 |
| `retries` | `0` | 步骤失败时的额外尝试次数（总尝试次数 = `retries + 1`） |
| `workdir` | 继承工作流的 cwd | 子进程目录；相对路径以工作流进程为基准解析，而不是它的 TOML 文件 |

当步骤的 `octomind run` 子进程以非零状态退出、没有产生 assistant 输出或触发 `timeout` 时，该步骤**失败**。
所有尝试用尽后，整个工作流停止，并以非零状态退出，信息为 `step '<name>' failed after <N>
attempts: <reason>`。

## 运行并查看结果

```bash
octomind workflow dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow dev.toml
```

每个步骤累积的 assistant 文本会连同耗时、成本和 token 数一起渲染到 stderr。子进程的多个 assistant 事件用换行连接。
普通的工作流执行不向 stdout 输出内容。要获取机器可读的输出，运行：

```bash
printf 'Fix the login bug: valid credentials return 401.\n' \
  | octomind workflow dev.toml --format jsonl > results.jsonl 2> progress.log &&
  jq -ers '.[] | select(.type == "assistant" and .step == "execute") | .content' results.jsonl
```

如果 `execute` 失败，`results.jsonl` 中仍可能包含 `research` 的回复。由于使用了 `&&`，只有工作流成功后 `jq`
才会运行。过滤器选出 `execute` 的回复。

工作流 JSONL 会输出带 `step` 名称的各步骤最终回复，最后是一个汇总的 `cost` 事件。`--dry-run`
只做校验并打印计划，不读取 stdin，也不启动会话；它不验证提供商访问权限，也不保证任务成功。

> **工作流步骤提示词解析三类 `{{var}}`：**`{{input}}`（stdin）、任意之前步骤的 `{{step_name}}` 输出，以及内置占位符
> （`{{DATE}}`、`{{CWD}}`、`{{GIT_STATUS}}` 等）。预检（`src/workflow/validate.rs`，`--dry-run` 下也会运行）
> 会在工作流运行前拒绝**任何其他** `{{var}}`。你还可以用 `<context>path</context>` /
> `<context>path:start:end</context>` 块内联文件内容。见[工作流 → 变量替换](../usage/09-workflows.zh-cn.md#variable-substitution)。

## 添加有上限的验证循环

把下面的替代版本保存为 `validated-dev.toml`，加入研究员/测试员循环。两个子步骤都通过
`session = "continue"` 保持会话延续，因此每次循环迭代都建立在上一次之上，而不是从零开始：

```toml
name   = "validated_dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = "Refine: {{input}}"

[[steps]]
name           = "verify"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", matches = '^\s*READY\s*$' }

  [[steps.run]]
  name    = "research"
  role    = "developer"
  session = "continue"
  prompt  = "Gather context for: {{refine}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = """
Is the gathered context sufficient to proceed?
- Yes  → reply READY
- No   → state what's missing

Context:
{{research}}
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
prompt  = "Implement: {{refine}}\n\nContext:\n{{research}}"
```

运行方式：

```bash
octomind workflow validated-dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow validated-dev.toml
```

continue 会话的行为如下：

- **第 1 次迭代**：用模板提示词（`Gather context for: <refined task>`）运行 `research`，再用各自的模板提示词运行 `tester`。
- **第 2 次及以后**：对每个 continue 会话步骤，`octomind` 先尝试 `/done`（尽力而为）压缩之前的上下文，然后
  **用最近一个前序步骤的原始输出替换模板提示词**。所以第 2 轮时 `research` 不会再次收到
  `Gather context for: …`，而是收到 `tester` 上一次的结论并据此回应。同样，`tester` 回应的是新的 `research` 输出。
  会话里已经有完整任务，所以每一轮只喂给它最新的信号。
- 每次迭代后检查 `exit_when`。一旦 `tester` 的输出是 `READY`（允许前后空白），循环就停止。带锚点的正则可以避免匹配到
  `NOT READY`。

continue 会话名称的复用**仅限一次 `octomind workflow` 调用之内**——自动生成的会话名
（`wf-<workflow>-<step>-<uuid>`）每次运行都重新生成；其持久化历史不会自动删除。
这一行为的完整说明见[工作流 → 会话模式](../usage/09-workflows.zh-cn.md#session-modes)。

达到 `max_iterations` 仍未匹配时，会发出警告，并带着最后的输出继续执行 `execute`。这是一个有上限的细化循环，
不是强制的审批关卡。当实现必须取决于某个结论时，使用[条件或图路由](../usage/09-workflows.zh-cn.md#step-types)。

## 常见问题

- **为什么 stdout 是空的**？普通工作流渲染到 stderr。用上面的 JSONL 命令收集步骤输出。
- **为什么研究员收到了测试员的回复**？复用会话时，continue 步骤收到的是最近一个前序步骤的输出，而不是原来的模板。
  每个具名步骤保留自己的对话，步骤之间不共享对话。
- **为什么某个步骤重复改了文件**？重试会重新运行失败的步骤，但不会回滚文件系统上的改动。示例允许 `execute` 重试一次，
  因此只有在重复部分工作可以接受时才这样用。
- **为什么某个变量被拒绝**？顺序提示词可以引用 `input`、已完成步骤的输出和内置占位符。`--dry-run` 能在开工前发现引用了尚不可用的后续步骤，
  以及格式错误的循环条件。

## 模型用途与覆盖

Octomind 有两种模型用途：**主模型**和**压缩**。工作流步骤是普通的 `octomind run` 子进程，所以步骤的可选
`model` 只改变该子进程的主模型；它不会创建第三种用途。出厂默认通过 `octomind login` 使用 OctoHub，两种用途都是
`octohub:auto`；上面的工作流是有意演示覆盖为一个具体的主模型。

工作流步骤的主模型名称按以下优先级选择（靠前者优先）：

1. **步骤级 `model = "provider:model"`** — 最简单、最直接的手段，如上所示。它只覆盖名称，保留所有已解析的参数。
2. 步骤的角色/tap 智能体定义中声明的模型（普通的 `[[roles]]` 条目，或 tap 智能体清单中的角色）。
3. 以智能体标签为键的标量 `[taps]` 模型名映射。
4. 必需的 `[model]` 基线。

## 另请参阅

- [工作流参考](../usage/09-workflows.zh-cn.md)
- [CI/CD 代码审查](01-ci-cd-code-review.zh-cn.md)
- [多智能体委派](05-multi-agent-delegation.zh-cn.md)
