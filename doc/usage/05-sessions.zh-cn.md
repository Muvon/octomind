# 会话：恢复并持久保存智能体对话

在终端中启动、恢复和查看 Octomind AI 智能体对话，让它们在多次运行之间持续保存。
本指南还涵盖管道运行、后台运行、保存的设置，以及 ACP 和 WebSocket 客户端的入口。

## 启动会话

```bash
# Default agent (assistant)
octomind run

# A tap agent from the registry
octomind run developer

# Read-only session: only tools marked read-only run
octomind run developer --readonly

# Named session
octomind run --name feature-auth

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6
```

不带参数时，`octomind run` 使用配置的 `default`，即 `assistant`。给出的名称指配置中的角色；如果没有这个角色，则指同名的 tap 智能体：
`developer` 启动 `developer` 智能体。配置中与 tap 智能体同名的角色优先。标签要么是 `<namespace>`（命名空间的基础智能体，如
`developer`），要么是 `<namespace>:<variant>`（私有 tap 中的变体，如 `acme:reviewer`）；
`<namespace>:default` 即基础智能体。

## 只读会话

`octomind run <name> --readonly`（以及 `octomind acp <name> --readonly`）启动的会话中，只提供并可运行 MCP
`readOnlyHint` 注解为 true 的工具。没有提示的工具视为可修改，shell 执行器声明 `readOnlyHint: false`，所以会话没有 shell。
它不能委派，`/run` 和 `/workflow` 会被拒绝。你配置的脚本仍然运行：护栏钩子、验证器、管道、技能的 `validate` 脚本和插件。
该模式限制的是模型能调用的工具，不限制这些脚本。代码模式下，目录中只有只读工具。

该模式在会话整个生命周期内固定，恢复时无论带不带参数都会还原。恢复一个可写会话时传 `--readonly`，它此后即为只读。

## 恢复会话

```bash
# Resume by name
octomind run --resume feature-auth

# Resume most recent
octomind run --resume-recent

# Pick a recent session interactively
octomind run --resume
```

在选择器中按 Enter 恢复选中的会话。按 Esc 则正常退出，不会启动会话或创建会话日志，也不会向模型发送请求。没有已保存的会话时，`--resume` 会跳过选择器，直接新建会话。

如果会话已存在，`--name feature-auth` 会恢复它。没有显式标签时，恢复的会话保留其保存的角色；显式标签会选用另一个角色。
`--resume-recent` 搜索当前工作目录的会话。单独的 `--resume` 需要交互终端；脚本必须提供会话名。

列出已保存会话，每页 15 个：

```text
/list
/list 2
```

在对话中途开一个新会话：

```text
/new
/new Auth Refactor
```

`/new Auth Refactor` 给新会话一个显示标题。要改当前会话的标题而不改 `--resume` 或 `send` 使用的名称，
用 `/rename`；不带参数清除标题：

```text
/rename Auth Refactor
/rename
```

## 输出格式

| 模式 | 行为 |
|------|----------|
| 交互式（无 `--format`，TTY） | 带颜色、markdown 和动画的终端会话 |
| `--format plain` | 从 stdin 读取提示词并非交互运行；管道 stdin 选择非交互渲染 |
| `--format jsonl` | 非交互运行，无论是否 TTY 总是输出结构化 JSON Lines。适合自动化。 |

请通过管道传入非空的提示词，而不要把它作为位置参数：

```bash
printf '%s\n' 'Explain the authentication module.' | octomind run developer --format plain
printf '%s\n' 'List the project entry points.' | octomind run --format jsonl > session-events.jsonl
```

即使没有 `--format`，管道 stdin 也会选择非交互运行。JSONL 是事件流，不是单个 JSON 结果。plain 模式的终端检测依据 stdin；
它并不是无条件去掉颜色的开关。

如果需要受 schema 约束的最终回答，请参见[结构化输出](11-structured-output.zh-cn.md)中的 `--schema` 示例。

## 守护进程模式

让会话在后台保持存活，以便其他进程向它注入消息：

```bash
printf '%s\n' 'Wait for further instructions.' | \
  octomind run --name ci-watcher --daemon --format jsonl > ci-watcher.jsonl 2> ci-watcher.err &
```

用 `octomind send` 向它发送消息：

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Summarize your progress."
```

shell 的 `&` 把进程放到后台；`--daemon` 让它在回合结束后继续监听。发送前等启动完成。`send` 成功只确认消息已投递，
不表示模型工作已完成。即使在守护模式下，非 TTY 的 stdin 也必须包含提示词；`/dev/null` 会产生空输入错误。

stdin 是终端时，`--daemon --format jsonl` 可以不带初始提示词启动。终端上只有 `--daemon` 而没有 `--format`
会进入交互输入路径。无人值守时，优先用上面显式的管道示例。

webhook 集成见[守护进程与钩子](../integration/03-daemon-and-hooks.zh-cn.md)。

## 会话命令

Octomind 运行它认识的斜杠命令。其中如 `/done`、`/run` 和 `/prompt` 可能调用模型。
在 CLI 中，未知命令会作为普通输入发给模型。各命令的参数见[会话命令参考](../reference/02-session-commands.zh-cn.md)。

| 类别 | 命令与具体示例 |
|---------|--------------------------------|
| 生命周期 | `/help`、`/exit`、`/quit`、`/clear`、`/list 2`、`/new Auth Refactor`、`/rename Auth Refactor` |
| 监控 | `/status`、`/info`、`/report`、`/loglevel debug` |
| 模型与行为 | `/model octohub:auto`、`/role assistant`、`/effort high`、`/prompt` |
| 上下文与压缩 | `/done`、`/context tool`、`/context large` |
| 回复 | `/reply`、`/reply 2`、`/reply parser fix`、提示行开头的 `>` |
| 媒体与剪贴板 | `/image screenshot.png`、`/video demo.mp4`、`/copy all` |
| 工具与计划 | `/mcp`、`/run`、`/plan`、`/skill`、`/schedule` |
| 账户、学习与查看 | `/usage`、`/login`、`/share`、`/analyze`；启用 Besydr 插件时还有 `/learning list` |

`/?` 是 `/help` 的别名。

`/status` 是活动面板：默认视图简洁，只显示活跃的智能体、MCP 后台任务和命令 monitor。用 `/status agents`、
`/status monitors` 或 `/status jobs` 查看完整分类视图。状态限于当前进程和会话。

例如，查看可用工具、当前计划和后台活动：

```text
/mcp
/plan
/status agents
/status monitors
/status jobs
```

`/run`、`/prompt`、`/skill` 和 `/schedule` 不带参数时列出各自可用条目。`/plan` 显示计划；
只有插件能修改它。`/share` 上传日志，让你通过链接查看。`/analyze` 从本机 localhost 把日志提供给浏览器查看器，所以什么都不会上传。

`/workflow` 列出 tap 工作流；`/workflow <name> <input>` 运行一个——它调用外部命令
`octomind workflow <name> --format jsonl`，把输入放到 stdin，返回最后一步的输出。文件格式和 CLI 示例见[工作流](09-workflows.zh-cn.md)。

## 针对回复中的部分内容作答

用 `/reply` 逐点回应之前的某条助手回复。它用该回复的 markdown 引用开头你的下一条提示词；删掉不需要的行，在下面写回答：

```text
/reply
```

裁剪后提示词中的内容例如：

```text
> Fixed the parser and added a regression test.
> Should I also update the CLI docs?

Yes, update the docs too.
```

`/reply 2` 引用倒数第二条回复，`/reply parser fix` 引用包含这些词的最新回复。在 `/reply ` 后按 Tab 从菜单中选择：
每行显示回复的发送时间、长度和开头，让你按内容而不是编号挑选。

要引用单独的几行而不是整条回复，在提示行开头输入 `>`。菜单按从新到旧列出近期回复中的行；输入词语缩小范围，按 Enter 插入高亮行。
再输入 `>` 引用下一行，然后写回答。Esc 关闭菜单。完整行为见 [`/reply`](../reference/02-session-commands.zh-cn.md#reply-nwords)。

## 成本监控

跟踪 token 用量和花费：

```text
/info
/report
```

`/info` 显示：

- token 数（输入、输出、缓存、推理）
- 会话累计成本；详细用量明细见 `/report`
- 本会话在过去 24 小时、过去 7 天和当前自然月的成本与 token
- 估计的缓存节省
- 按工具、按回复、按请求（输入）和按压缩的平均 token（仅非零时显示）
- 缓存标记统计（system / tool / content 标记、未缓存 token）
- 压缩统计（发生过压缩时）
- 请求/回合耗时，以及每个响应状态请求的插件给出的一组行

插件自己的模型调用明细也随会话成本记录保存在 `supervisor_accounting` 下。

在任何表头之前编辑这些根键设置美元阈值（默认都是 `0.0`，即关闭）：

```toml
max_session_spending_threshold = 5.0
max_request_spending_threshold = 1.0
```

会话阈值向终端用户询问是否继续，接受后重置检查点；管道输入和 ACP/WebSocket 自动拒绝。请求阈值停止当前请求的后续工作。
这些检查使用已记录的花费，所以一次提供商调用可能在下一次检查前就越过阈值。

## 人的时间与精力

`/report` 还会估算这个会话花了*你*多少：它占用的工时，以及消耗的脑力。`/report day`、`/report week` 和
`/report month` 汇总自本地时间午夜、周一或每月 1 日以来你的交互式 CLI 会话，按天和按项目列出；加 `here` 只统计当前项目。

```text
/report
/report day
/report week here
/report month
```

对每个请求，`human` 是该请求占用你的时间，`DHE` 是以深度工作小时当量计的精力（1 DHE 为 AI 出现之前一小时的深度编码；
每日预算为 4 DHE），`lines` 是其运行改动的行数，`read` 是发下一条消息之前你用掉了阅读它们所需时间的多少——最后一个回答标为
`unread`。表下方把你的时间分为代码审查、对话/行为检查和等待，并列出警示标记。

### 为什么有两个数字

当智能体写代码时，你的工作从编写转向说明要求和审查，时间也就不再能很好地反映投入的精力：审查智能体输出一小时比手写代码一小时更耗神，
等待智能体一小时耗神则少得多。工时表需要小时数（**time**）；你的工作量上限需要消耗量（**energy**）。一天可能记了 8 小时，
而精力消耗在中午就已经达到每日预算。

在这件事上，自我报告并不可靠——一项随机对照试验中，开发者用 AI 时慢了 19%，却以为自己快了 20%（METR 2025）——
所以两个数字都从会话日志计算，而不是去问。

### 时间如何估算

每条真正的用户消息开启一个回合。智能体的运行持续到你下一次输入前它的最后一条助手或工具消息；斜杠命令和注入的系统消息不算回合。

1. **回合估算**。按 238 词/分钟阅读上一次运行的可见文字（Brysbaert 2019），按 6.7 行/分钟（约 400 行/小时）审查它改动的行
   （Cohen 2006），按 52 词/分钟打字输入（Dhakal 等 2018），再加 `think_overhead_min`。
2. 某次输入之前的**活跃时间**，是上次运行结束以来的间隔，以 `deliberation_factor` × 估算值封顶：
   更长的间隔意味着你走开了或在做别的，短间隔（粘贴输入）就保持短。会话的第一条输入从会话打开时算起。
   最后一次运行之后，会加上阅读其文字的时间——当你在回答后立刻运行 `/report` 时已计入；它改动的行在你发下一条消息前一直是 `unread`。
3. **重叠**。注意力是单线程的。并行会话的活跃区间重叠时，这些分钟在会话间平分。
4. **等待**。运行进行中、任何地方都没有活跃区间的时间计为等待，但只在你最后一次给该会话输入后的
   `attention_window_min` 内。长时间自主运行只计你的启动和审查时间，不计其时长。两者都没有的时间为空闲，不计。

会话时间是活跃分钟加等待分钟，当天总计绝不重复计任何一分钟。各周期按天计算，因为精力预算和标记都以天为单位。
项目是会话名中的目录名（`YYMMDD-<project>-HHMM-<id>`）；用自定义 `--name` 启动的会话自成一个项目。

### 代码审查还是行为检查

你读了什么是量出来的，不是假设的。下一条消息之前的时间首先用于读智能体的文字、做决定和打字（含 `deliberation_factor`
余量）；只有剩下的时间才算阅读改动代码，上限为读完所需的时间（按 400 行/小时）。大改动之后的简短回复是**行为检查**——
你信任结果、运行它或读总结——显示较低的 `read`；长回复是**代码审查**，最高显示 100%。你知道自己做的是哪种；
报告把两部分并排显示，选择行为检查不会被标记。

### 精力如何估算

阅读代码的分钟按 `review_weight` 加权；对话、写需求和行为检查权重为 1；专注等待权重为 `wait_weight`。
并行会话之间每次没有 10 分钟休息的切换计 `switch_cost_dhe`。

审查权重高于编写，因为验证输出是警觉性工作：发现率在 15–30 分钟内下降，而且这种工作费力、有压力，并非被动
（Mackworth 1948；Warm、Parasuraman 和 Matthews 2008）。监控自动化系统往往比自己做任务更难（Bainbridge 1983）。
生成式 AI 把精力从产出转向验证（Lee 等 2025），验证负担部分解释了使用 AI 编程助手时跨任务累积的压力和疲劳
（When Help Hurts，CHI 2026），超出自身能力的 AI 工具监督会产生一种特有的精神疲劳（“AI brain fry”，Bedard 等 2026）。

4 DHE 预算依据顶尖表现者在刻意练习中能持续的每天约 4 小时（Ericsson、Krampe 和 Tesch-Römer 1993）。
按默认权重，1.5 小时写需求加 1.25 小时审查即达到。

### 警示标记

| 标记 | 出现条件 | 依据 |
|------|------------|-------|
| `rubber-stamp`（行内） | 一次运行改动了 50 行以上，而你的下一条消息用时不到读智能体文字并回复所需时间的 30% | 对智能体输出的投入随任务进行而下降（Catalan 等 2026） |
| Deep block | 活跃区间连续超过 90 分钟且没有 10 分钟休息 | 60–90 分钟的审查时长（Cohen 2006）；10 分钟休息可消除累积压力（Microsoft WorkLab 2021） |
| Over budget | 精力超过 4 DHE | Ericsson、Krampe 和 Tesch-Römer 1993 |

rubber-stamp 不是行为检查：它表示大改动在连总结都来不及读完时就被批准了，疲劳正是这样把 bug 发出去的。

### 校准

阅读、审查和打字速度以及标记阈值是固定的研究值。六个 `[timing]` 键（见[配置参考](../reference/03-config-reference.zh-cn.md#timing)）
是起始猜测，应按个人拟合：

1. 连续 5–10 个工作日，手动用计时器记录每个任务的时间，每次换任务时切换，并记录每天结束时的疲劳分（NASA-TLX 或 1–10 打分）。
2. 调整 `think_overhead_min`、`deliberation_factor` 和 `attention_window_min`，直到 `/report day`
   的会话时间与记录吻合；目标是每任务误差中位数在 15% 以内。
3. 对话和写需求权重保持 1，用疲劳分拟合 `review_weight`、`wait_weight` 和 `switch_cost_dhe`。

### 局限

- 会话之外的工作——读文档、在 IDE 里审查、开会——看不到。
- 改动行数是智能体自己编辑按行号编辑器（octofs 的 `text_edit`、`batch_edit`）报告的行。智能体只读的 diff
  （如 shell 里的 `git diff`）不计，经 `shell` 写入或整体新建的文件看不到。
- 阅读和打字速度是人群平均值；复杂代码读起来比 400 行/小时慢。
- `/report day` 只统计人从交互式 CLI 驱动的会话。tap 运行、工作流步骤、一次性 `octomind run` 提示词和
  ACP/WebSocket 会话不计，因为它们的提示词常来自另一个智能体；这也排除了在 ACP 编辑器里打字的人。
  在这个标记出现之前最后使用的会话同样不计。
- 精力权重是假设而非测量值，而且一个数字把执行性负荷（审查、写需求）与其他类型的疲劳混在一起。
- 该估计用于自我报告和团队约定。用于按分钟监控会改变行为，就不再测量它声称要测的东西。

### 参考文献

- Bainbridge, L. (1983). Ironies of automation. *Automatica*, 19(6), 775–779.
- Bedard, J., Kropp, M., Hsu, M., Karaman, O. T., Hawes, J., & Kellerman, G. R. (2026, March). When using AI leads to
  "brain fry". *Harvard Business Review*. <https://hbr.org/2026/03/when-using-ai-leads-to-brain-fry>
- Brysbaert, M. (2019). How many words do we read per minute? A review and meta-analysis of reading rate. *Journal of
  Memory and Language*, 109, 104047.
- Catalan, C. R., Dizon, L. M., Monderin, P. N., & Kuang, E. (2026). "I'm not reading all of that": Understanding
  software engineers' level of cognitive engagement with agentic coding assistants. CHI 2026 Workshop on Tools for
  Thought. <https://arxiv.org/abs/2603.14225>
- Cohen, J. (2006). *Best Kept Secrets of Peer Code Review*. SmartBear Software (Cisco case study).
- Dhakal, V., Feit, A. M., Kristensson, P. O., & Oulasvirta, A. (2018). Observations on typing from 136 million
  keystrokes. *CHI 2018*.
- Ericsson, K. A., Krampe, R. T., & Tesch-Römer, C. (1993). The role of deliberate practice in the acquisition of expert
  performance. *Psychological Review*, 100(3), 363–406.
- Lee, H.-P., et al. (2025). The impact of generative AI on critical thinking: Self-reported reductions in cognitive
  effort and confidence effects from a survey of knowledge workers. *CHI 2025*.
- Mackworth, N. H. (1948). The breakdown of vigilance during prolonged visual search. *Quarterly Journal of Experimental
  Psychology*, 1(1), 6–21.
- METR (2025). Measuring the impact of early-2025 AI on experienced open-source developer productivity.
  <https://arxiv.org/abs/2507.09089>
- Microsoft WorkLab (2021). Research proves your brain needs breaks.
- Warm, J. S., Parasuraman, R., & Matthews, G. (2008). Vigilance requires hard mental work and is stressful. *Human
  Factors*, 50(3), 433–441.
- When help hurts: Verification load and fatigue with AI coding assistants (2026). *CHI 2026*.
  <https://doi.org/10.1145/3772318.3791176>

## 调整模型与行为

有几个命令可以更改运行时设置而不动全局配置：

- `/model <provider:model>` 切换当前模型并**保存到会话文件**，恢复时会还原。它不改全局配置。
- `/effort <level>` 设置会话的推理强度（`none`、`low`、`medium`、`high`、`xhigh`、`max`），也保存到会话文件。
  它对应 `reasoning_effort` 配置字段，非思考模型会忽略它。见[配置](03-configuration.zh-cn.md)。
- `/loglevel <none|info|debug>` 只为运行中的会话更改日志详细度。它**从不**保存到会话文件或全局配置。

```text
/model octohub:auto
/effort high
/loglevel debug
```

## 多模态（视觉）

附加图片供 AI 分析：

```text
/image screenshot.png
Explain the error shown in this screenshot.
```

使用现有的图片路径。系统剪贴板中有图片时，可不带路径附加：

```text
/image
Describe this image.
```

支持的图片格式：PNG、JPEG、GIF、WebP。大于 5 MiB 的图片会被拒绝，图片会自动缩放到 1568x1568 以内。

附加视频：

```text
/video demo.mp4
Summarize the actions in this video.
```

使用现有的视频路径。`/video` 需要路径；不带参数时，在模型能力检查后什么也不附加。
支持的视频格式：mp4、mov、avi、webm、mkv、m4v、3gp。大于 100 MiB 的视频会被拒绝。交互模式下
`Ctrl+V` 也可以附加复制的视频文件或剪贴板图片。

附件排队附到你的**下一条**消息上，而不是立即发送，视觉/视频支持取决于当前模型。用 `/model` 查看或切换到支持视觉的模型。

## 上下文管理

会话变大时，管理上下文以控制成本：

| 命令 | 作用 |
|---------|--------|
| `/done` | 强制压缩上下文；启用 Besydr 插件时还启动经验提取 |
| `/context` | 查看当前上下文（同 `/context all`） |
| `/context all` | 显示全部消息 |
| `/context assistant` | 只显示助手消息 |
| `/context user` | 只显示用户消息 |
| `/context tool` | 只显示工具消息 |
| `/context large` | 显示内容超过 1000 个 UTF-8 字节的消息 |

无法识别的过滤器会返回错误并列出有效过滤器。

会话增长时也会自动压缩。见[压缩](08-compression.zh-cn.md)。

```text
/context large
/done
/learning list    # only with the Besydr plugin
```

`/done` 绕过自动压缩阈值并保持会话打开。启用 Besydr 插件时，经验提取异步处理压缩前的对话记录；学习列表可能不会立即更新。

## 项目指令

`AGENTS.md` 加载器和项目指令示例见[配置](03-configuration.zh-cn.md#项目指令与模板变量)。

## 连接 ACP 或 WebSocket 客户端

让 ACP 客户端经 stdio 启动此命令：

```bash
octomind acp developer --name editor-session
```

ACP 在客户端请求时创建会话。客户端生命周期见 [ACP 协议](../integration/02-acp-protocol.zh-cn.md)。要为客户端启动 WebSocket 服务器：

```bash
octomind server developer --host 127.0.0.1 --port 8080
```

浏览器客户端必须把确切的源加入允许列表，例如：

```bash
octomind server --allow-origin http://localhost:3000
```

会话和消息的 JSON 载荷见 [WebSocket 服务器](../integration/01-websocket-server.zh-cn.md)。命令可用性和生命周期效果取决于传输方式；
本指南的交互记录针对 CLI。

## 会话存储

会话存储在 `~/.local/share/octomind/sessions/`（Windows 上是 `%LOCALAPPDATA%\octomind\sessions\`）。
每个会话是一个只追加的 zstd 压缩 JSONL 日志文件，名为 `<session_name>.jsonl.zst`。每一行是独立的 zstd 帧，记录对话消息、工具调用、
成本和 token 快照以及压缩标记——所以文件随会话继续而增长，而不是被重写。

`OCTOMIND_DATA_DIR` 更改父级数据目录。重启后，运行时进程、monitor 和 MCP 连接必须重新初始化；保存对话不会保留运行中的进程。

`octomind run` 和 `/new` 按 `YYMMDD-<basename>-HHMM-<word>-<word>` 格式生成会话名，例如 `261226-project-1539-red-power`。其中 `basename` 是工作目录的最后一级目录名。可用 `--name` 指定名称。脚本可将返回的 `session_id` 传给 `--resume`。旧会话名保持不变，仍可使用。

备份或迁移会话时，要包含 `sessions/handles/`（分配计数器）和 `sessions/archive/`（归档消息、索引和块名映射）。
它们是持久状态，不是可丢弃的缓存。

要查看已保存会话，恢复它并打开本地查看器：

```bash
octomind run --resume feature-auth
```

```text
/analyze
```

如果安装了 `zstd`，把日志解压后再交给文本工具（Unix 默认路径）：

```bash
zstd -dc ~/.local/share/octomind/sessions/feature-auth.jsonl.zst
```

## 故障排查

**为什么回复停了**？用 `/info` 查看已记录花费，用 `/status` 查看活动工作。取消当前操作按 `Ctrl+C`；
退出交互输入用 `/exit` 或 `Ctrl+D`。

**为什么 `send` 提示没有正在运行的会话**？仅有已保存的会话文件是不够的。先启动或恢复具名会话，等初始化完成，再从同一机器/用户运行时环境发送。

**为什么附件被拒绝**？检查路径、大小，以及当前模型的图片/视频支持。先附加，再发送文字；仅附加并不会请求回答。

## 另请参阅

- [角色](06-roles.zh-cn.md)
- [会话命令参考](../reference/02-session-commands.zh-cn.md)
- [压缩](08-compression.zh-cn.md)
- [守护进程与钩子](../integration/03-daemon-and-hooks.zh-cn.md)
