# 上下文压缩与上下文窗口管理

配置和查看上下文压缩：它通过自动压缩和任务边界管理长时间运行的 Octomind 会话的上下文窗口。一次压缩处理称为一个 fold。
本指南还说明保留的上下文和归档恢复。

## 开始使用

压缩功能默认开启，阈值为 `120000` token。启动会话后，可以用 `/info` 查看上下文；当你完成一个任务，想在开始下一个任务之前压缩它的历史时，请使用 `/done`：

```bash
octomind run
```

```text
/info
/done
/info
```

## 概述

会话增长时，token 成本上升、上下文窗口逐渐填满。压缩系统会：

1. 按可配置阈值监控 token 用量
2. 判断压缩是否能省钱（考虑缓存的成本核算）
3. 把较早的交互汇总进 AI 生成的摘要，同时重新注入最近的意图
4. 跨多次压缩保留关键知识

另有两项相关功能与自动压缩配合工作：

- **上下文上限** — `max_session_tokens_threshold`（根配置，默认 `300000`）与会话模型可用窗口中较小者；
  到达其安全余量时请求强制压缩（见[硬上限](#硬上限)）。
- **缓存保活** — 可选开启的子系统，在空闲时间保持提示词缓存温热（见[缓存保活](#配置缓存保活)）。

## 配置

```toml
# Root config field — the user half of the hard compression ceiling (0 = model window only)
max_session_tokens_threshold = 300000

[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000

# The baseline compression trigger, in absolute tokens (0 = compression disabled).
# Depth is NOT configured — it is computed per cycle from the measured session
# growth rate and the context ceiling.
threshold = 120000
plan = true

[compression.model]
name = "openai:gpt-5.6-luna"
reasoning_effort = "none"
max_tokens = 32000
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

示例使用显式的压缩模型覆盖；出厂名称是 `octohub:auto`。

| 字段 | 出厂默认值 | 用途 |
|-------|-----------------|---------|
| `compression.threshold` | `120000` | 软性自动触发值；`0` 关闭自动压缩 |
| `compression.idle` | `true` | 当提示词缓存已过期且压缩能省钱时，在发送新消息之前先压缩 |
| `compression.plan` | `true` | 当插件把现有计划推进到下一个任务时，考虑一次提前压缩 |
| `compression.knowledge_retention` | `25` | 滚动保留的关键知识条目上限 |
| `compression.analysis_findings_max_tokens` | `6000` | 保留分析发现的预算；`0` 关闭该通道 |
| `compression.attention.enabled` | `false` | 启用带归属的 PACT 摘要 |
| `compression.attention.validator` | `true` | 校验摘要归属 |
| `compression.attention.telemetry` | `true` | 写本地压缩诊断信息 |
| `compression.attention.governance.enabled` | `true` | 保留并校验运行时所有的治理上下文 |
| `compression.attention.governance.verify_hash` | `true` | 提交压缩前校验治理内容 |

计划完成只是时机提示，不是压缩指令：常规的成本、冷却和安全检查照样适用。交互终端在这次提前检查运行时会显示提示；
提示并不表示发生了压缩。开始、修订或结束计划都不会请求压缩。设 `plan = false` 可在没有该提示的情况下保持常规自动策略；
它不改变插件管理计划的方式。

要启用带归属的 PACT 摘要，在 `[compression]` 的标量字段之后设置这些表；替换现有表，不要重复定义同一张表：

```toml
[compression.attention]
enabled = true
validator = true
telemetry = true

[compression.attention.governance]
enabled = true
verify_hash = true
```

全部字段见[配置参考](../reference/03-config-reference.zh-cn.md#compression)。

## 压缩模型

Octomind 有两种持久的模型用途：主 `[model]` 和 `[compression.model]`。压缩配置档同时负责压缩决策和摘要生成；
它不是第三种模型用途。出厂配置档使用 `octohub:auto`，省略的覆盖字段继承 `[model]`。

## 配置缓存保活

当你在 AI 回复后走开，或某个长工具在运行时，提示词缓存的 TTL 在倒计时，下一回合可能缓存未命中。缓存保活针对对话的冻结快照发送缓存预热 ping
（`max_tokens: 0`，只读缓存，无输出）。把这个根字段放在任何表头之前：

```toml
cache_keepalive_enabled = true  # opt in; shipped default is false
```

- 只对提供商返回保活策略的模型发 ping；运行时跳过其他模型。
- 经 `octohub:` 时由 hub 按线路决定：ping 只发给服务过该对话的提供商，无法预热的线路（即通往某个模型提供商的一条路由）返回零读取、零成本的回复，从而结束保活。需要
  octohub >= 0.16.3。
- ping **间隔是最新缓存标记 TTL 的 0.9 倍**（5 分钟对话缓存为 270 秒），不是配置值。
- 一次等待能发多少个 ping 按价格决定，而不是配置值。一次 ping 花费一次提示词缓存读取；让缓存过期则要付重写对话尾部的费用
  （工具和系统提示词仍在 1 小时缓存上保持温热）。只有当“等待在下一间隔内结束”的概率高于 ping 成本 / 节省的重写成本时，才发第 n 个 ping。
  该概率按会话从其自身的等待中学习——回复、后台工作（tap 运行、shell 或智能体任务）和工具运行分别统计，近期等待权重最高，
  包括被中途打断（退出、断连）的等待。ping 从不超过该类型已见过的最长等待；第一次更长的等待付一次重写并延长记录。
  所有预算都在滑雪租赁界限 `(cache_write − cache_read) / cache_read × tail share` 之内；某类等待在测得三次之前上限为两个 ping。
- 已知的定时唤醒在负担得起时会精确衔接。
- 当下一个请求无论如何都会压缩或裁剪对话时不发 ping：缓存的提示词不会再被读取。
- 未命中缓存的 ping 会停止保活。
- 被提供商限流（HTTP 429）的 ping 会停止该次等待的保活：配额与真实请求共享。
- 只有快照中确实有缓存消息时才发 ping（否则没有可保温的内容）。
- 每个 ping 只记入会话成本；不计为 API 调用或提示词 token。
- `/info` 显示已发 ping 数、其成本和最后一次预算及依据（冷启动、学习所得、已知唤醒、前缀已替换）。

## 监控

用 `/info` 查看压缩统计。三次压缩后的示例数值：

```text
compression
  runs               3 · 3 conversation
  messages removed   128
  tokens saved       45,000
  avg ratio          81.8%
```

- `runs` — 总次数，按压缩类型细分（仅大于 0 时显示）。
- `messages removed` — 所有压缩累计移出的消息数。
- `tokens saved` — 累计回收的 token。
- `avg ratio` — 一个饱和型启发值，`tokens_saved / (tokens_saved + 10000)` 以百分比呈现，并非字面的压缩比。

可用时，该块还报告压缩模型的输入/输出 token、吞吐量和成本。它不报告金额节省；仅凭节省 token 不能证明压缩省了钱。

## 调整压缩

从出厂阈值开始。如果摘要过于频繁地打断有用上下文，在配置中调高它：

```toml
[compression]
threshold = 100000
```

模型窗口上限仍限制可用余量。要为短会话工作流关闭自动压缩：

```toml
[compression]
threshold = 0
```

手动 `/done` 仍然可用。最终的上下文上限检查仍可能拒绝过大的请求。

## 故障排查

**压缩不触发：**

- 检查 `compression.threshold` 非零且确实已超过。
- `max_session_tokens_threshold` 为零会取消配置的上限；可用模型窗口仍然适用。
- 用 `/info` 对比当前 token 数和阈值。

**压缩过于激进：**

- 调高 `compression.threshold`；压缩深度是计算出来的，没有 `target_ratio` 配置键。

**压缩没有减少重复上下文：**

- 如果摘要质量差，重新审视 `[compression.model]` 配置档
- 调高阈值以降低压缩频率

**上下文仍超过上限**：运行时在付费压缩前先给超大的已存工具结果设上限，并在发送前再次检查实际上下文。受保护的当前请求仍可能过大。
缩短该请求、减少工具输出，或换一个可用上下文更大的模型；调高软阈值解决不了。

```text
/info
/loglevel debug
```

调试日志会说明是否达到触发线、压缩是否可行，以及压缩在成本上是否划算；`/info` 则显示累计结果。

## 压缩参考

### 基于 token 的触发

当完整上下文（消息 + 系统提示词 + 工具定义 + 安全余量）超过**触发线**时，才有资格压缩：即 `compression.threshold`，
在模型窗口小时会自动下调，使实测增长下至少 5 次 API 调用仍能放在上限之下。

**计算出的深度**。每次压缩多深不是配置出来的。控制器直接根据实测的会话动态选取压缩后的 token 目标：

```text
target_after = fire_line − runway × growth
```

- `growth` — 自上一个压缩检查点以来每次 API 调用的实测完整上下文增长，含工具结果和运行时注入；首次压缩前使用整个生命周期的完整上下文增长，以输出增长为下限
- `runway` — 自主的单回合阶梯，`5 × 2^consecutive_compressions`

目标限制在可达的最深与最浅尺寸之间（推导出的比率总落在 **[2.0, 16.0]**），且必须比触发线低至少 5 次 API 调用的增长量——
会立即再次触发的压缩在付费调用前就被拒绝。效果是：热会话（增长高、预计后续长）压得深，换来长时间安静；收尾中的会话可能得到较轻的压缩。

（强制的 `/done` 压缩跳过控制器，使用固定的最轻比率 2.0x——它是任务边界，没有可投射到下一任务的会话动态；见
[强制与自动压缩](#强制与自动压缩)。）

### 硬上限

上下文上限是 `max_session_tokens_threshold`（根配置，默认 `300000`）与会话模型物理窗口减去预留补全预算
（`max_tokens`）中较小者。启用自动压缩时，会提前一个 runway 余量**强制**压缩——当完整上下文 token 数加 5 次调用的实测增长达到上限时
（自上次压缩至少测得 5 次调用后才套用该余量；此前只看上限本身）——使接下来几轮不会超出窗口。强制压缩绕过摊销门槛、失败冷却和压缩模型的否决，
内联运行，使用允许的最深比率（**16.0x**）。如果余量区间内的压缩调用本身失败，错误直接出现在请求上，而不是一轮轮重试。

空闲压缩不等触发线。当你在会话模型的提示词缓存过期后发送消息时，如果能省钱，Octomind 就先压缩。`compression.idle = false` 或 `threshold = 0` 可关闭此功能。

### 自适应触发线与 runway

在一个自主回合内，每次成功压缩都使 `consecutive_compressions` 加一。软触发线遵循
`ceiling − (ceiling − threshold) × 0.75^k`（每次压缩增加硬上限下剩余空间的四分之一），期望的安静 runway 遵循
`5 × 2^k` 次 API 调用：5、10、20、40 等。真正的新用户回合重置 `k`；强制 `/done` 在压缩后也重置它。如果付费调用之后压缩仍被否决，只会设置冷却时间，不会抬高触发线。

套用上限封顶之前，触发线至少抬到上次压缩后水位加五次调用的实测增长。上限封顶可以把它压到配置阈值之下。如果区间为空，
或连 `16.0x` 压缩也无法有效落到线下，则直接返回，不发起付费的压缩调用。被否决、失败、取消或丢弃的后台压缩另外设置
`fold_cooldown_until_call`，持续一个 runway；硬上限绕过该冷却。

### 摊销门槛

即使越过了触发线，压缩仍须证明自己划算。这里分两种情形：

- **真正的回合边界**（用户消息与其首次 API 调用之间）：通过资格和可行性检查后，经济门槛无需摊销即接受压缩。
- **回合中途**：压缩必须能在会话自身节奏预测的工作量上摊销。

```text
expected_calls = (median_calls_per_turn − calls_this_turn)⁺ + median_calls_per_turn × turns_seen
                 (never below calls_this_turn; first turn: calls_this_turn)
fold iff expected_calls ≥ runway
     and (current − target_after) × cache_read × expected_calls
         ≥ sent × folder_input + summary × folder_output + target_after × cache_write
```

- `median_calls_per_turn` 来自最近 16 个已完成的真实回合（`turn_call_counts`）；`turns_seen` 是该有界历史中记录的回合数，用作未来工作量估计。
- `runway` 是自主阶梯（回合内每次连续压缩为 5、10、20……），所以同一回合中每多压缩一次都需要更长的预测视野。
- 触发线本身是朝上限的单回合阶梯：第 k 次连续成功的回合内压缩把它放在
  `ceiling − (ceiling − threshold) × 0.75^k`，并在上限之下一个安全余量处封顶——因此在 300k 上限下，单个长回合得到
  120k → 165k → 199k → 224k 的空间，而不是在同一个位置反复压缩。真正的用户回合重置该级别。
- 摊销计算在可用时使用提供商记账，否则用保守的内部兜底权重。
- `sent` 估为可压缩范围的 45%；`summary` 估为该范围除以 16，非零时以压缩模型的输出预算封顶。

这些估计指导回合中途压缩；它们并不知道任务实际需要多少次调用。

### 后台压缩

上限余量区间之外的自动压缩不阻塞智能体。提示词由移出的范围构建，决策加摘要调用在派生任务中运行，智能体继续工作；
摘要在之后的轮次边界应用，且只应用到它据以计算的确切范围（移出消息的内容指纹——范围变化则丢弃摘要）。同时只有一个压缩在进行。

- **回合结束**：已完成的压缩在会话保存前应用——只替换，从不自动继续。仍在运行的压缩会继续挂起，留到下一轮次再收取；回合结束时从不等待它。如果一次性运行先退出了，Octomind 会把该压缩交给一个子进程，让之后的恢复能收取它。
- **上限余量区间**：待定压缩会被等待，结果不经否决直接应用；没有待定压缩时，触发以内联强制方式运行（见[硬上限](#硬上限)）。
- **失败冷却**：失败、取消或丢弃的压缩会把非强制尝试搁置一个 runway 的调用次数（阶梯上为 5、10、20……），而不是下一轮就重试。
  缓慢或损坏的压缩模型因此每个 runway 只得到一次尝试，而不是每次调用一次。

### 强制与自动压缩

`/done` 命令触发**强制压缩**，其行为不同于自动压缩：

| 行为 | 强制（`/done`） | 自动 |
|----------|------------------|-----------|
| 失败冷却 | 绕过 | 在上限余量区间之外适用 |
| 摊销门槛 | 绕过 | 在上限余量区间之外强制执行 |
| 可行性检查（“降不到阈值以下”） | 绕过 | 在上限余量区间之外强制执行 |
| AI 否决 | 强制——AI 不能拒绝 | 上限余量区间之外 AI 可拒绝 |
| 最少对话消息数 | 3 | 通常 5；被上限强制时 3 |
| 压缩比 | 固定最轻比率 `2.0x` | 由会话增长和 runway 计算，限制在 `2.0x`–`16.0x`；硬上限压缩使用 `16.0x` |
| 成功后的连续压缩计数器 | 重置为 0 | 递增 |
| 目的 | 会话边界——干净起点 | 会话中途的成本优化 |

注意 `/done` 在比率上**不如**高压力下的自动压缩激进：它使用固定的最轻比率（2.0x），不做自适应调整。它的“干净起点”特性来自绕过门槛，
并把 `consecutive_compressions` 重置为 0、记录实际的压缩后上下文大小，使下一任务不背累积的压缩债务——而不是来自更高的比率。

### 技能保留

注入上下文的技能按压缩触发方式区别处理：

| 触发 | 技能保留行为 |
|---------|----------------------------|
| 自动（基于阈值） | 保留所有活动技能——其内容留在上下文中 |
| `/done`（强制） | 不保留任何注入的技能，包括环境变量加载的技能 |
| `skill(forget)` | 不立即压缩——技能从活动列表移除，其过时内容在下次自动压缩时自然排除 |

**`/done` 为何不同**：它标记任务边界。下一任务从干净的压缩状态开始，只激活或注入实际需要的技能。

**为何 `skill(forget)` 不强制压缩**：没有必要立即压缩。被遗忘技能的内容在下次自动压缩时自然消失，因为它已不在活动列表中。

### 上下文保留

范围选择是结构化的。保留锚点是第一条陈述任务的消息之前紧邻的最后一条不可变前言消息；system、welcome 和
`<instructions>` 脚手架留在移出范围之外，而旧的用户任务、较早的摘要和较早的续接信封可以并入新摘要。

自动压缩逐字节保留正在进行的交互。当最新的是新的用户请求时，它保留之前的助手回复、该请求及中间的控制消息。任务进行中时，
保留最新的助手步骤及其后续工具往来。`/done` 是有意的例外，可以压缩整个任务边界。

移出范围被替换为保留的活动技能消息、生成的摘要，以及（需要时）携带上一条助手回复和用户请求原文的续接信封。摘要保留较早的用户任务和活动计划。
常规自动压缩要求候选范围中至少有五条对话消息；强制压缩（包括 `/done` 和上限压缩）要求三条。

### 无损归档与召回

压缩掉的文本可以取回。移出的消息写入按会话的 JSONL 归档，并且（当 PACT attention/governance 机制开启时——governance 默认开启）
每次移出还写一个内容寻址的**块 ID**（`b:<hex>`）旁路索引。活动摘要改为引用 `block17` 之类稳定的会话句柄。
反复压缩对同一块复用同一句柄；召回仍校验底层块，并接受较早摘要中的规范 ID。归档及其会话本地名称映射留在磁盘上。

通过 **`recall` 工具**，模型每次调用最多传 2 个引用的块 ID，拿回带角色标签的原文（首尾空白已去除）。
召回内容作为普通工具结果到达——追加在尾部，从不改写历史——并受全局 `mcp_response_tokens_threshold` 约束。
如果会话还没有块登记表，或 ID 未知，工具返回错误，而不是猜测或扫描未被引用的归档。

例如，模型用从当前摘要中复制的真实块 ID 调用 `recall`：

```json
{"ids": ["block17"]}
```

示例 ID 只展示格式，必须替换。归档位于 `sessions/archive/<session-name>/`，包含
`<compression-id>.jsonl` 消息和 `.blocks.jsonl` 旁路文件。启用 attention/governance 时，可选压缩在归档校验失败时中止；
强制压缩可在存储故障后继续，但该轮无法召回。治理校验失败绝不会被绕过。

### 知识保留

每次压缩可能提取关键知识（决策、约束、偏好）。新条目追加后，列表按先进先出裁剪到最近 N 条（由 `knowledge_retention` 配置，默认 25）
——超过上限时丢弃最旧的。另外，`analysis_findings_max_tokens`（默认 `6000`）按相关性、新近度和多样性限制保留的发现；
`0` 关闭该发现通道。

**中途学习**。Octomind 在压缩丢弃消息之前和应用之后都会告知每个插件。启用 Besydr 插件时，每次成功的自动压缩都可以从压缩前的消息启动一次经验提取，
因此被压缩丢弃的回合仍能从中学习，包括一次性自主运行（无论工作多久都只有一条用户消息）。这是异步的，从不阻塞压缩。见[学习](13-learning.zh-cn.md)。

## 源码参考

- [默认值](../../config-templates/default.toml)
- [触发与后台压缩](../../src/session/chat/conversation_compression/mod.rs)
- [控制器计算](../../src/session/chat/conversation_compression/decision.rs)
- [归档与上下文替换](../../src/session/chat/conversation_compression/apply.rs)
- [保活策略](../../src/session/cache_keepalive.rs)

## 另请参阅

- [配置参考](../reference/03-config-reference.zh-cn.md)
- [MCP 工具与召回](07-mcp-tools.zh-cn.md)
- [学习](13-learning.zh-cn.md)
- [Token 效率](16-token-efficiency.zh-cn.md)
