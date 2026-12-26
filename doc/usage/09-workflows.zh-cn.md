# 工作流：多智能体与多步骤 AI 智能体工作流

用 AI 智能体工作流，从本地 TOML 文件或已安装的 tap 运行可重复的多步骤任务，直接在终端执行。
本指南涵盖用于 CLI 自动化的顺序、并行、循环、条件和图执行。

## 开始使用

把下面内容保存为 `myflow.toml`。`assistant` 是默认智能体，随内置 tap 提供：

```toml
name = "summarize"

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize this in one sentence:\n{{input}}"
```

```bash
octomind workflow myflow.toml --dry-run
printf '%s\n' 'The deployment succeeded. Two checks remain.' | octomind workflow myflow.toml --format jsonl
```

实际运行时，进度和回复显示在 stderr 上。如果需要在 stdout 上得到结构化输出，请使用 `--format jsonl`；不带这个参数时，stdout 是空的。
`--dry-run` 只打印计划，不读 stdin，也不启动步骤。

会话内的输入预处理见[护栏](18-guardrails.zh-cn.md#pipe-护栏模型之前的输入转换)。

## 概念

```text
stdin ─► octomind workflow NAME|file.toml
                    │
                    ├── step "spec"      → octomind run (subprocess)
                    ├── step "developer" → octomind run (subprocess)  ─┐
                    └── step "tester"    → octomind run (subprocess)  ─┘  loop
                    │
                    ▼
        stderr: per-step responses + progress, cost, tokens, totals (human)
        stdout: empty by default · --format jsonl → per-step + cost events · --dry-run → plan
```

工作流文件是一个可移植的 TOML 文档。你不需要在主配置里为它添加任何内容。它用到的角色和必需工具必须事先就能解析。每个步骤都会调用
`octomind run --format jsonl`，读取 JSONL 事件日志流，累计助手文本以及成本和 token 总数，然后把捕获到的输出交给下一步。

## 选择工作流

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml

# If research appears in the list, run that installed tap workflow
echo "research this topic" | octomind workflow research

# List public tap workflows
octomind workflow

# Validate + print execution plan without spawning anything
octomind workflow myflow.toml --dry-run
```

- 所选的本地文件或获取到的 tap 工作流会在读取 stdin 之前先完成 TOML 解析和校验，因此 `--dry-run` 从不读取 stdin。
  tap 工作流还额外受到限制，只能使用公开的 tap 角色；本地文件则不受此限制。
- 实际运行时必须提供 stdin（`--dry-run` 不需要）。stdin 是终端（没有管道输入）和管道传入的 stdin 为空（修剪后为空）这两种情况，都会以同样的错误失败：
  `workflow requires input via stdin`。
- stderr 接收每个步骤的助手消息（启用 `enable_markdown_rendering` 时按 markdown 渲染）、进度行、步骤统计、警告和最终总计，
  这是给人看的视图。**stdout 默认是空的**；传入 `--format jsonl` 可以在 stdout 上得到机器可读的结果（每个步骤的 `assistant` 事件和最终的
  `cost` 事件，见[机器可读输出](#机器可读输出jsonl-格式)），或者用 `--dry-run` 打印执行计划。

## 文件格式

把下面完整示例保存为 `my-workflow.toml`。步骤的 `role` 是智能体名称；示例使用 `developer`，你也可以换成本地
`[[roles]]` 名称。需要专长的步骤列出要预加载的技能，例如 `skills = ["spec-authoring"]`。所示模型名是显式覆盖，
不是出厂默认值；它们必须能通过你配置的提供商使用。

```toml
name        = "my-workflow"
description = "Specify, implement, review, and score a requested change"

# ── Sequential step (the default) ─────────────────────────────────────
[[steps]]
name    = "spec"
role    = "developer"   # any installed role or tap agent name
prompt  = """
User request:
{{input}}

Write a tight implementation spec.
"""
session = "fresh"               # "fresh" (default) | "continue"
timeout = 0                     # seconds; 0 = no timeout (default)
retries = 0                     # extra attempts on failure (default 0)
# model = "anthropic:claude-sonnet-4-6"   # optional main-purpose name override
# skills = ["code-review"]              # use an exact installed skill name
# capabilities = ["cron", "docker"]      # exact capability names, forwarded through OCTOMIND_CAPABILITIES

# ── Parallel block — sub-steps run concurrently ───────────────────────
[[steps]]
name     = "review"
parallel = true

  [[steps.run]]
  name   = "security"
  role   = "developer"
  prompt = "Security review of:\n{{spec}}"

  [[steps.run]]
  name   = "performance"
  role   = "developer"
  prompt = "Performance review of:\n{{spec}}"

# ── Loop block — generator/evaluator refine pattern ───────────────────
[[steps]]
name           = "refine"
loop           = true
max_iterations = 3                                       # default 10
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"            # see "Session modes" below
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nCode:\n{{developer}}\nReply NO ISSUES only when verification passes."

# ── Conditional block — branch on a pattern match ─────────────────────
[[steps]]
name        = "route"
conditional = true
condition   = { output = "spec", contains = "security" }
on_match    = ["deep-dive"]
on_no_match = ["quick-summary"]

  [[steps.run]]
  name   = "deep-dive"
  role   = "developer"
  prompt = "Deep analysis:\n{{spec}}"

  [[steps.run]]
  name   = "quick-summary"
  role   = "developer"
  prompt = "One-line summary:\n{{spec}}"

# ── Final step ────────────────────────────────────────────────────────
[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score 1-10:
{{developer}}

SCORE: <n>/10
"""
```

保存后运行该文件：

```bash
octomind workflow my-workflow.toml --dry-run
printf '%s\n' 'Build a JSON-to-CSV CLI in Rust' | octomind workflow my-workflow.toml
```

## 图路由

顺序工作流仍是默认。要把同样的步骤类型连成有界的控制流图，声明 `entry`、`max_transitions` 和有序的 `[[edges]]`：

```toml
name            = "review-cycle"
entry           = "implement"
max_transitions = 12

[[steps]]
name   = "implement"
role   = "developer"
prompt = "Implement:\n{{input}}"

[[steps]]
name    = "review"
role    = "developer"
session = "continue"
prompt  = "Review the implementation. Reply PASS when complete."

[[steps]]
name    = "fix"
role    = "developer"
session = "continue"
prompt  = "Apply this review:\n{{review}}"

[[edges]]
from = "implement"
to   = "review"

[[edges]]
from = "review"
to   = "$end"
when = { contains = "PASS" }

[[edges]]
from = "review"
to   = "fix"       # required unconditional route, declared last

[[edges]]
from = "fix"
to   = "review"
```

节点的出边按声明顺序测试。条件边测试刚完成节点的输出，除非 `when.output` 指定另一个可用输出。
每个节点都需要恰好一条无条件边，并声明在最后；`$end` 是保留的终点目标。允许成环，`max_transitions` 严格限定节点执行总次数。

现有的所有步骤类型都是图节点，因此组合不需要递归语法：并行块可以路由到循环、条件块、另一个并行块，或回到更早的节点。
既没有 `entry` 也没有 `[[edges]]` 时，按声明顺序的行为不变。可直接运行的并行审查/修复循环见
[`config-templates/workflow-graph.toml`](../../config-templates/workflow-graph.toml)。

## 变量替换

每个步骤的提示词分**三遍**展开：

**第 1 遍——工作流变量**。提示词中任意位置的 `{{name}}` 替换为：

| 变量           | 值                                                                  |
|--------------------|------------------------------------------------------------------------|
| `{{input}}`        | 原始 stdin 内容（修剪后）                                        |
| `{{step_name}}`    | 之前已完成步骤的完整文本输出（按名称）          |
| `{{parallel_step}}`| 并行**块**的名称 → 所有子步骤输出拼接；展开的子步骤名 → 其全部副本输出拼接（见[并行](#parallel-模式true-启用并发)）。在**动态并行块**（带 `match`）中，块名在模板内是逐项循环变量，扇出完成后变为拼接的块输出（见[动态扇出](#动态扇出match)）。 |

未知的 `{{var}}` 在本遍**原样保留**，让下一遍可以作为内置占位符认领。

**第 2 遍——内置占位符**。然后像聊天中一样展开这些内置项（不带引号，在提示词中裸用）：

| 占位符      | 展开为                                              |
|------------------|---------------------------------------------------------|
| `{{DATE}}`       | 当前日期/时间                                       |
| `{{CWD}}`        | 项目工作目录                               |
| `{{SHELL}}`      | 检测到的 shell                                          |
| `{{OS}}`         | 操作系统                                        |
| `{{BINARIES}}`   | PATH 上可用的开发工具                    |
| `{{ROLE}}`       | 解析出的角色名                                  |
| `{{SYSTEM}}`     | 系统信息摘要                                     |
| `{{CONTEXT}}`    | 项目上下文包                                  |
| `{{GIT_STATUS}}` | 工作目录的 `git status`                   |
| `{{GIT_TREE}}`   | Git 跟踪的文件树                                   |
| `{{README}}`     | 项目 README 内容                                 |

> 第一个步骤之前运行的检查接受上面这些内置项。如果某个 `{{var}}` 不是 `{{input}}`、已声明的步骤名或这些内置项之一，会在任何步骤运行前以*未知变量*被拒绝。
> 不是 `{{input}}`、已声明步骤名或上述内置项——才会在步骤运行前以 *unknown variable* 被拒绝。

**第 3 遍——上下文文件内联**。任何 `<context>path</context>` 或 `<context>path:start:end</context>` 块都替换为指定文件内容，
按 XML 渲染（和聊天一样）。用 `path:start:end` 只内联某一行范围。因为这对每个步骤提示词都运行，
步骤也可以在*自己的*回复里输出 `<context>src/main.rs</context>` 块，下一个插入 `{{that_step}}` 的步骤就会收到内联的文件。

在顺序工作流中，前向引用（较早步骤里的 `{{later}}`）在执行前被拒绝。图工作流允许任意文件顺序引用已声明输出，
但若所选路线尚未产生它们，运行时失败。步骤名在整个文件中（含所有子步骤）必须唯一。`<context>` 块使用尖括号而不是
`{{ }}`，所以不会被当作变量引用。

例如，在 `spec` 之后添加这个顺序步骤，把它的输出和一个源文件都包含进来：

```toml
[[steps]]
name = "source-review"
role = "developer"
prompt = "Review in {{CWD}}:\n{{spec}}\n<context>src/main.rs:1:40</context>"
```

## 步骤类型

### 顺序（默认）

用解析后的提示词运行一次 `octomind run`。无需标记——任何没有 `parallel`/`loop`/`conditional = true` 的
`[[steps]]` 表都是顺序步骤。

任何顺序步骤（含 parallel/loop/conditional 块内的子步骤）的可选字段：

| 字段 | 默认值 | 说明 |
|-------|---------|-------------|
| `session` | `"fresh"` | 会话复用策略（见[会话模式](#会话模式)） |
| `timeout` | `0` | 子进程被终止前的秒数；0 = 不超时 |
| `retries` | `0` | 非零退出或空输出时的额外尝试次数 |
| `model` | _（角色默认值）_ | 覆盖本步骤的主模型；格式为 `provider:model`（例如 `anthropic:claude-sonnet-4-6`）。作为 `--model` 传给子进程。指定时不能为空。 |
| `workdir` | _（编排器 cwd）_ | 子进程工作目录；相对路径以编排器 cwd 解析。执行时必须存在且为目录。 |
| `skills` | _（继承环境）_ | 子进程首个回合前强制加载的技能名列表。以 `OCTOMIND_SKILLS`（逗号拼接）传递——与交互会话的环境变量加载机制相同。 无法加载的技能会使该步骤以 `Skill <name> not found` 失败。 |
| `capabilities` | _（继承环境）_ | 首个回合前强制加载的确切已安装能力名。以 `OCTOMIND_CAPABILITIES`（逗号拼接）传递；不做别名或模糊匹配。 |
| `readonly` | `false` | 以 `--readonly` 启动本步骤的智能体：只提供并可运行 MCP `readOnlyHint` 注解为 true 的工具，所以没有 shell，也不能委派。必须是 `true` 或 `false`。 |

### `parallel` 模式：true 启用并发

子步骤并发运行，全部汇合后块才完成。下一个顶层步骤要等每个子步骤完成才开始。子步骤之间不能互相引用，只能引用外层范围。

并行子步骤上的 `session = "continue"` 字段会被**静默忽略**，因为并行子步骤总是使用全新的会话运行。continue 会话的复用只适用于顺序执行，
包括循环迭代和图的重复访问。

**块字段**（在带 `parallel = true` 的 `[[steps]]` 表上）：

| 字段 | 默认值 | 说明 |
|-------|---------|-------------|
| `min_success` | _（全部）_ | 块通过所需的最少成功副本数（`count` 展开后按整个块计）。让扇出容忍不稳定分支。超出范围 → 预检错误。 |
| `max_parallel` | _（无上限）_ | 并发运行副本数上限（用信号量限流）。省略则全部同时启动。必须 ≥ 1。 |

**不同模型 / 不同提示词**就是普通的具名子步骤——各自带 `model` 和 `prompt`。没有专门的“模型扫描”字段；每个分支复制一个
`[[steps.run]]` 块（名称唯一，因此每个分支都可引用）。唯一的扇出字段是 `count`，用于重复同一个子步骤：

| 字段 | 默认值 | 说明 |
|-------|---------|-------------|
| `count` | _（1）_ | 将该子步骤**原样**运行 N 次——相同的 `role`、`model` 和 `prompt`。采样可能产生不同输出；再由聚合器挑选/合并最佳者（N 选最优采样）。只是把同一块复制 N 次的简写。必须 ≥ 2。**仅**在并行子步骤上有效；其他地方拒绝。 |

```toml
name = "parallel-candidates"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2          # two successes out of five replicas are enough
# max_parallel = 4       # optional concurrency cap

  # Same task on two different models → two named sub-steps.
  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve:\n{{input}}"

  # Best-of-3 with one model + prompt → use count instead of copy-pasting.
  [[steps.run]]
  name   = "sampler"
  role   = "developer"
  prompt = "Solve:\n{{input}}"
  count  = 3
```

**聚合变量**。并行块完成后，后续步骤可用两类 `{{var}}`：

- `{{<sub-step-name>}}` — 带 `count` 的子步骤解析为**全部副本输出拼接**，置于 `── <name> #N ──` 标题下。
  普通子步骤解析为它单一的原始输出，与以前完全一样。
- `{{<parallel-step-name>}}` — 解析为**每个子步骤（聚合后）输出的拼接**，聚合器因此可以一次引用整个块，而不必列出各分支。

失败副本（在 `min_success` 下）在两种拼接中都跳过。

### 动态扇出（`match`）

上面全是**静态的**——分支在文件里固定。要扇出**运行时决定**数量的分支（例如规划步骤输出一个列表，每项一个分支），
给并行块加一个 `match` 正则。它的存在把块切换为**动态**模式：

- `match` 是应用于显式指定的 `source` 输出的正则。每个匹配一个分支。
- 块**恰好有一个**子步骤——逐项模板。
- 块自身的名称是**循环变量**。在模板内，`{{<block-name>}}` 解析为*本分支匹配到的项*（一个任务）。
  每个分支的输出累积在**子步骤名**下，所以后续步骤读 `{{<sub-step-name>}}` 得到*所有分支的拼接*。
- 项文本 = 正则的**第 1 捕获组**（正则必须定义一个）。修剪后，空匹配丢弃。
- 分支数在运行前未知。`max_parallel` 限制并发；`max_cost` 在分支运行期间同样生效（见成本预算）；`min_success` 是绝对数量。

```toml
name = "dynamic-research"

[[steps]]
name   = "plan"
role   = "developer"
prompt = "Break this into independent research tasks, each wrapped in <task>…</task>:\n{{input}}"

[[steps]]
name         = "research"
parallel     = true
source       = "plan"
match        = "(?s)<task>(.*?)</task>"   # one branch per <task> block
max_parallel = 4
min_success  = 1
  [[steps.run]]
  name   = "researcher"
  role   = "developer"
  prompt = "Research this task thoroughly:\n{{research}}"     # {{research}} = THIS branch's one task

[[steps]]
name   = "summary"
role   = "developer"
prompt = "Synthesize all findings:\n\n{{researcher}}"         # {{researcher}} = every branch's output joined
```

`(?s)` 允许任务内容跨行；`(.*?)` 是非贪婪的，所以每个 `<task>…</task>` 自成一项。扇出时两个名称分工不同：
`{{research}}`（块）是循环变量——每个分支一个匹配任务——而 `{{researcher}}`（子步骤）累积每个分支的输出。
块完成后，`{{researcher}}` 和块自身的输出 `{{research}}` 都包含拼接结果。可直接运行的版本见
[`config-templates/workflow-research.toml`](../../config-templates/workflow-research.toml)。

### 循环（`loop = true`）

每次迭代内子步骤顺序运行。迭代之间，对指定步骤的输出检查 `exit_when`：

- `exit_when = { output = "tester", contains = "NO ISSUES" }` — 子串匹配
- `exit_when = { output = "tester", matches = "^PASS" }` — Rust 正则匹配
- 省略 `output` 则测试最近一步的输出

如果达到 `max_iterations` 仍未退出，循环带着最后一次迭代的输出退出，并向 stderr 发警告（工作流**不**失败）。

### 条件（`conditional = true`）

`condition` 测试之前步骤的输出（形状同 `exit_when`）。匹配时运行 `on_match` 中的名称；否则运行
`on_no_match`。被跳过的子步骤名在之后替换中解析为空字符串。

`condition` 中省略 `output` 时测试最近完成的步骤。如果**尚无**步骤完成（条件步骤是第一步），工作流失败，提示
`conditional step '<name>': no prior step output to test`。

## 会话模式

| 模式                          | 行为                                                              |
|-------------------------------|------------------------------------------------------------------------|
| `session = "fresh"`（默认） | 每次调用开新会话；不复用之前的会话历史。会话文件和工具副作用可能保留。                 |
| `session = "continue"`        | 首次运行：新会话，记住 ID。成功运行之后的后续运行（循环第 2 次起或重试）复用同一会话，复用前会尝试向它发送 `/done`。在任何一次成功运行之前的重试会开新会话。自动复用限于本次工作流调用。 |

**continue 会话的提示词规则**：continue 会话*首次*运行发送模板提示词。上次调用成功后的后续运行，模板提示词被**替换**为最近一个前序步骤的原始输出——
会话已经拥有完整上下文，只需要对最新信号作出回应。这样生成者/测试者循环每次迭代都不必重新发送整份需求。

每个步骤拥有自己的会话 ID。在循环中，`developer` 和 `tester` 各自累积独立历史。生成的会话名形如
`wf-<sanitized-workflow-name>-<step-name>-runN`（工作流和步骤名清理为 ASCII 字母数字和 `-`；N 在共享会话目录中预留）。
工作流只在本次调用内记住这些名称，之后的工作流运行不复用。这不会删除其持久化会话文件，也不撤销文件系统改动。

## 成本预算（`max_cost`）

`max_cost` 是一次工作流运行花费的硬性上限（美元）。运行成本一旦达到上限，任何步骤都不会再发送模型请求。顺序步骤和并行步骤、重试、循环，以及步骤启动的一切（委派的代理、历史压缩、嵌套工作流）都受此限制。已经在进行的请求会执行完，因此超出部分至多是当时正在运行的每个进程各一次请求。

在任何 `[[steps]]` 表之前设置正的美元金额，例如：

```toml
name = "budgeted-summary"
max_cost = 1.0

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize:\n{{input}}"
```

省略 `max_cost` 时没有上限。`--dry-run` 会显示所配置的金额。

被停止的运行以非零状态退出。因上限停止的步骤不会重试。最后一次请求恰好达到上限的运行会正常结束。

向价格未知的模型发出的请求按 `0` 计算，因此不会让运行更接近上限。此时该运行的报告会带有 `unpriced: true`。

为了跨进程统计花费，工作流维护一个账本：临时目录中的私有文件，运行结束时删除。每个步骤进程在每次模型响应后追加一行。插件上报的费用也计入，但上限不会阻止插件自身的请求。把账本传给步骤的变量见[环境变量](../reference/04-environment-variables.zh-cn.md)，会话花费字段见[配置参考](../reference/03-config-reference.zh-cn.md)。

## 重试与超时

- `retries = N` — 失败时最多额外尝试 N 次（默认 0 即只尝试一次）。
- 子进程非零退出**或**没有产生助手输出时步骤“失败”。
- `timeout = S` — 子进程被终止前的秒数（默认 0 即不超时）。超时在重试逻辑中计为失败。
- 重试全部用尽 → 工作流以非零状态退出，提示 `step '<name>' failed after <N> attempts: <reason>`，其中
  `<reason>` 是最后一次尝试的失败——例如 `failed exit code Some(1) (attempt N/N)`、`timed out after Ss (attempt
  N/N)`、`produced no assistant output (attempt N/N)`，或指明失败可执行文件的启动错误。

要限制每次尝试，在下一个表之前给顺序步骤设置这些字段（替换现有值）：

```toml
timeout = 300
retries = 1
workdir = "."
```

提示词占位符和 `<context>` 展开在子进程启动前由编排器执行；设置 `workdir` 改变子进程目录，而不是初次展开使用的基准目录。

## 端到端示例

把这个生成者/测试者循环保存为 `gan.toml`；它会构建、审查并打分：

```toml
name   = "gan"

[[steps]]
name   = "spec"
role   = "developer"
prompt = "User request:\n{{input}}\n\nWrite an implementation spec."

[[steps]]
name           = "refine"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nImplementation:\n{{developer}}\nReply NO ISSUES only when verification passes."

[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score this 1-10:
Spec: {{spec}}
Code: {{developer}}
Verdict: {{tester}}

SCORE: <n>/10
VERDICT: <PASS|FAIL>
"""
```

运行：

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow gan.toml
```

### 扇出 → 聚合（跨模型）

保存为 `fanout.toml`：在三个模型上并行运行同一任务，容忍一个失败，再由聚合器挑选并综合最佳答案。
每个分支是带自己 `model` 的普通具名子步骤。可直接运行的副本见
[`config-templates/workflow-fanout.toml`](../../config-templates/workflow-fanout.toml)。

```toml
name        = "fan-out-aggregate"
description = "Same task on three models in parallel, one judge synthesizes"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2                     # one model may fail; two is enough

  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gemini"
  role   = "developer"
  model  = "google:gemini-3-pro"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

[[steps]]
name   = "judge"
role   = "developer"
prompt = """
Independent solutions to the same task, one per model:

{{candidates}}

Pick the strongest, fix any flaws, and produce one final answer.
"""
```

`{{candidates}}`（块名）展开为三个分支输出，置于 `── opus ──`、`── gpt ──`、`── gemini
──` 标题下拼接；也可以用 `{{opus}}` / `{{gpt}}` / `{{gemini}}` 直接引用各分支。运行：

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow fanout.toml
```

## 进度输出（stderr）

所有进度写到 **stderr**。具体呈现取决于 stderr 是否为终端：

- **交互式（stderr 是 TTY）**：每个步骤打开一个 `╭ <name>` 框，运行时实时 spinner 显示最新流事件和变暗的累计值
  （耗时 · 成本 · ⚒工具数）。步骤完成时 spinner 清除，框以 `╰ ✓ <name>  …stats` 收尾。
- **管道 / 重定向**：没有 spinner——事件到达时即打印，位于 `│ ` 轨道后面。你会看到
  `ToolUse`（`▸ tool · server` 加参数）、`Skill`、`Status`、`McpNotification`、`Retry` 和 `Error`。
  助手文本、思考和成本事件不在这里打印；失败的工具调用体现在步骤和总计统计的 `⚒N ✗F` 计数中。

省去颜色和记账列后，一次运行的节选如下：

```text
workflow · my-workflow

╭ spec
│ ▸ shell · octofs
╰ ✓ spec  2.1s  · 1240 tok  · ⚒3

╭ developer  [1/3] refine
╰ ✓ developer  8.4s  · 3208 tok  · ⚒12

╭ tester  [1/3] refine
╰ ✓ tester  3.2s  · 1450 tok  · ⚒2
· loop 'refine' exit at iteration 1

╭ evaluator
╰ ✓ evaluator  1.8s  · 890 tok  · ⚒0

total · 15.5s  · 6788 tok  · ⚒17
```

- 并行子步骤不显示实时事件；块结束时每个子步骤打印一行结果。
- 标题为 `workflow · <name>`；实际页脚含时长、汇总记账、token 和工具计数。
- 循环内，框标题带 `[i/max] <loop-name>` 后缀。
- 失败尝试以 `╰ ✗ <name>  <reason>` 收尾，而不是 `╰ ✓ …`。
- `⚒N` 符号是工具调用数；有失败时变为 `⚒N ✗F`（F = 失败的工具调用）。

**数字从何而来**。统计来自 `octomind run --format jsonl` 发出的 JSONL 流：成本、token 总数和逐事件的工具跟踪。
每步的 `cost`、`input_tokens` 和 `output_tokens` 来自 `cost` 事件的载荷，**显示的 token 总数是
`session_tokens`**（本次运行报告的会话总数），*不是* `input + output`。工具数实时累计：每个 `ToolUse`
事件 `⚒N` 加一，每个失败的 `ToolResult` `✗F` 加一。时长是子进程的实际时间。页脚对所有步骤的时长、成本、token 和工具数求和。

> **continue 会话步骤报告的是每次调用的增量。**`session = "continue"` 步骤的子进程每次恢复时（每次循环迭代或重试）报告的都是*累计*的会话成本和 token。
> Octomind 会减去该步骤会话已经报告过的部分，这样步骤行和页脚总数就不会重复计算已经报告过的会话花费。如果不这样做，迭代 N 次的细化循环会因为层层累加，把成本多算大约 N 倍。
> 全新步骤和并行步骤每次调用都是一个新会话，因此按原样报告。

## 机器可读输出：JSONL 格式

普通运行不向 stdout 写任何内容——它是给人在 stderr 上看的。要以编程方式消费工作流结果，传 `--format jsonl`：

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
```

stdout 随后携带按换行分隔的 JSON：

- 顺序步骤完成时发一个 `assistant` 事件：
  `{"type":"assistant","content":"…","step":"<step-name>","session_id":""}`。顺序的最后一步，其
  `assistant` 事件就是最终结果。如果执行以并行块结束，最后一个事件只包含最后一个子步骤的输出；如需输出一个合并后的结果，请添加一个顺序聚合步骤。
  所有并行分支汇合之后，每个子步骤发出一个事件（以子步骤名为键），携带该子步骤累积的输出；块级的聚合结果和动态 `match` 块的循环变量不会发出。
- 工作流成功完成时，末尾有一个含汇总总数的 `cost` 事件（`session_tokens`、`session_cost` 以及输入/输出/缓存/推理
  token 明细）。它的 `session_id` 为空——工作流没有单一可恢复会话。
- `workflow_report` 事件包含同样的总计，以及按文件顺序排列、每个运行模型的步骤一条的记录：`{"name", "cost", "tokens", "result"}`。它在步骤开始或结束时输出，在花费增长期间每 5 秒输出一次，并且无论运行如何结束，最后都会输出一次。最后一个事件还会说明结束原因（`end_reason`：`finished`、`failed`、`cost_limit` 或 `canceled`）。`result` 为 `pending`、`running`、`ok`、`failed`、`canceled`、`cost_limit` 或 `skipped`。多次运行的步骤会累加，包括失败的尝试。费用始终是数字：价格未知的请求按 `0` 计算，此时事件和步骤会带有 `unpriced: true`。

收到 SIGTERM 或 SIGINT 时，工作流停止各步骤，打印 `workflow_report` 事件，然后以该信号结束。步骤被停止时仍在进行的请求不计入。启动前就失败的工作流（例如文件无效）不打印任何事件。

两种模式下每步进度仍写 stderr。实际执行时，只有 `jsonl` 在 stdout 产生结果事件。`--format` 只接受 `plain`（默认）和 `jsonl`。

## 在会话内运行

在会话里启动 tap 工作流有两种方式。两者都以你的输入作为 stdin、在会话的环境中运行
`octomind workflow <name> --format jsonl`，并返回最后一步的 `assistant` 文本。

- `/workflow` 列出已安装的 tap 工作流，`/workflow <name>` 显示某个工作流的定义。`/workflow <name> <input…>` 运行它，命令要等运行结束才返回。名称之后的全部内容原样作为输入。
- `tap` 工具：`tap(action="workflow", name="<name>", input="…")` 以后台 tap 运行执行它，像智能体回复一样把结果注入会话收件箱；
  不带名称的 `tap(action="workflow")` 列出它们；`tap(action="stop", session=<id>)` 终止运行中的一个。见
  [MCP 工具](07-mcp-tools.zh-cn.md#tap-工具从-tap-运行智能体)。

这里只有 tap 工作流按名称解析——本地 TOML 路径是仅限 CLI 的功能。

## 检查执行计划

`octomind workflow myflow.toml --dry-run` 校验文件、解析执行图，并把计划打印到 **stdout**。（这是*默认*运行产生的唯一 stdout；
`--format jsonl` 另外输出每步的 `assistant` 和 `cost` 事件——见上。）它不启动任何 `octomind run` 进程，
也从不读 stdin（校验在读 stdin 步骤之前运行，`--dry-run` 之后立即返回）。在花 token 之前用它检查工作流是否合理。

```bash
octomind workflow myflow.toml --dry-run
```

## 最佳实践

1. **让提示词聚焦**。每个步骤是独立会话——不要把多阶段任务硬塞进一步。
2. **细化循环使用 `session = "continue"`**。用前序步骤的输出替换提示词，生成者/测试者循环靠的就是这一点。
3. **设置 `max_iterations`** 限定循环次数；用 `max_cost` 和步骤超时作为额外控制。
4. 当步骤可能卡在外部依赖上时**设置 `timeout`**。
5. **每次修改前 `--dry-run`**，捕捉未解析变量和笔误。
6. **有意识地选择步骤模型**，只在步骤应覆盖其解析角色时设置 `model`。
7. **盯住总数**。如果工作流花费超出预期，stderr 上的逐步统计会显示是哪一步。
8. **图节点保持在顶层**。用边组合现有的并行、循环和条件块，而不是深层嵌套语法。

## 范围之外

有意不支持（用 shell 组合或直接调用 `octomind run`）：

- `--var key=value` CLI 变量注入（stdin 是唯一输入）
- `default.toml` 内的工作流定义（只用外部文件）
- 工作流会话名跨调用自动复用
- 专用的工作流产物字段（步骤仍可通过工具写文件）

## 常见问题

**为什么 stdout 是空的**？使用 `--format jsonl`。要分别捕获两个通道：

```bash
printf '%s\n' 'Summarize the deployment status' | octomind workflow myflow.toml --format jsonl > result.jsonl 2> progress.log
```

**为什么变量在图中失败**？生产者必须在所选路线上先于消费者执行。图模式下仅靠文件顺序不能保证可用。

**为什么循环没成功就停了**？达到 `max_iterations` 会发警告并保留最新输出。在评估者提示词中明确写出退出标记，并查看其结论。

**为什么 dry-run 通过而执行失败**？dry-run 检查结构；不执行角色、不检查凭据，也不验证步骤的 `workdir` 是否存在。
它可能会获取具名 tap 工作流来解析。

## 校验

预检（任何步骤运行前硬失败）：

- 文件存在且是有效 TOML。
- 步骤名在整个文件中唯一。
- `'input'` 是保留字（步骤不能命名为 `input`）。
- 每个 `{{var}}` 引用 `input`、内置占位符（`{{DATE}}`、`{{CWD}}`、`{{CONTEXT}}`、`{{GIT_STATUS}}`
  等）或已声明输出。顺序工作流要求生产者在声明顺序中更早；图工作流在所选路线先到达消费者而生产者未运行时，运行时失败。
- 静态 `parallel` 步骤至少有 2 个子步骤；`loop` 有至少 1 个子步骤和 `exit_when`；`conditional` 有
  `condition` 以及 `on_match` / `on_no_match` 中至少一个。
- `matches` 中的正则能编译。
- 任何步骤指定 `model` 时不能为空字符串。
- 设置 `max_cost` 时为正的有限数。
- 图模式要求 `entry`、`max_transitions >= 1` 和至少一条边。每个边目标必须存在或为 `$end`；每个节点必须可达，
  且恰好有一条位于最后的无条件路由；至少有一条到 `$end` 的路由可达。
- `count` 只出现在并行子步骤上且 ≥ 2。
- 设置 `min_success` 时在 1 到块的副本总数之间；设置 `max_parallel` 时 ≥ 1。
- `max_iterations` ≥ 1。
- 带 `match` 的并行块（动态）：`source` 指向可用输出、正则能编译、**恰好一个**子步骤，且其模板不使用
  `count`。`min_success`（设置时）≥ 1。

## 源码参考

- [CLI](../../src/commands/workflow.rs)
- [工作流 TOML 字段](../../src/workflow/schema.rs)
- [校验](../../src/workflow/validate.rs)
- [路由、会话与记账](../../src/workflow/run.rs)
- [子进程与环境](../../src/workflow/proc.rs)

## 另请参阅

- [命令与智能体](10-commands-and-layers.zh-cn.md)
- [结构化输出](11-structured-output.zh-cn.md)
- [护栏](18-guardrails.zh-cn.md)
- [Tap 系统](../integration/04-tap-system.zh-cn.md)
