# Token 效率：降低 LLM 的 token 用量和成本

本指南帮你降低 LLM token 用量：用按需加载的能力保持工具 schema 精简，并查看会话发送的上下文。
它涵盖运行时激活、工具淘汰（把工具再卸载掉）以及这些机制的限制。

## 开始使用

从带运行时工具的角色开始，查看当前有哪些工具，再请求你需要的能力：

```bash
octomind run developer
```

```text
/mcp full
Use the capability tool to list the database tools available to this role.
```

能力是来自已安装 tap 的工具组合。少加载一些可选组合，可以减少工具 schema 占用的上下文；具体能省多少，取决于实际的 schema。静态角色服务器不参与运行时淘汰。

## 配置激活

下面这些是根级设置，请把它们放在现有配置中所有 TOML 表之前：

```toml
auto_capabilities = true
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
```

| 设置 | 出厂默认值 | 用途 |
|---------|----------------:|-----|
| `auto_capabilities` | `true` | 发起请求前，用新的用户意图匹配能力的触发短语 |
| `mcp_response_tokens_threshold` | `20000` | 限制单个工具结果的上下文 |
| `max_session_tokens_threshold` | `300000` | 配置的会话上下文上限，还受模型容量限制 |

历史压缩见[压缩](08-compression.zh-cn.md)。超大工具结果的精简由 Besydr 插件完成，而不是 Octomind；见[Besydr 插件](14-supervisor.zh-cn.md)和
[Besydr 的工作机制](https://besydr.com/docs/mechanics)。能力淘汰不会缩减之前的对话文本。

### 能力的构成

每个能力由两类文件组成：

- **`config.toml`** — 能力级元数据，所有提供方共享。包含**必需**的 `triggers = [...]` 数组（驱动自动激活和 `discover` 的短语）
  和**可选**的 `domains = [...]` 数组（可以加载它的命名空间；命名空间即智能体标签去掉 `:<variant>`）。缺少 `config.toml`
  或没有非空字符串的 `triggers` 数组时，能力解析失败。
- **`<provider>.toml`** — 提供方专属的 MCP 配置：`[[mcp.servers]]`、`server_refs`、`allowed_tools` 和 `[deps]`。
  提供方名来自 `[capabilities]` 配置映射（`<name> = "<provider>"`），默认是字面量 `default`，所以兜底文件是 `default.toml`。

触发短语放在 `config.toml`，绝不放在提供方文件里。例如，在你拥有的本地 tap 中创建
`project-tools/capabilities/project-read/config.toml`。先创建其目录：

```bash
mkdir -p project-tools/capabilities/project-read
```

```toml
triggers = ["read project files", "inspect repository contents", "find the source file"]
domains = ["developer"]
```

如果 PATH 上已安装 `octofs` 可执行文件，`project-tools/capabilities/project-read/default.toml` 可包含：

```toml
[roles.mcp]
server_refs = ["project-files"]
allowed_tools = ["project-files:view"]

[[mcp.servers]]
name = "project-files"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
```

这里的 `[roles.mcp]` 属于能力提供方文件的 schema，不是你用户配置中的角色声明。注册包含这些文件的 tap 目录，然后开新会话：

```bash
octomind tap myorg/project-tools ./project-tools
octomind run developer
```

具名引用可以是裸名（`project-read`）、固定到基线 tap（`octomind/memory-read`），或固定到某个已连接 tap 的组织
（`myorg/project-read`）。同一组织下以第一个已连接的 tap 为准。在 `[capabilities]` 中覆盖提供方时要用裸名，固定引用也不例外。
要显式选择示例中的 `default.toml` 提供方：

```toml
[capabilities]
project-read = "default"
```

## `capability` 工具

内置的 `runtime` MCP 工具。`runtime` 服务器承载 `mcp`、`skill` 和 `capability`；`orchestration`
承载 `tap`、`schedule` 和 `monitor`；`core` 有条件地暴露 `recall`。计划不是工具：它归插件管（见[Besydr 插件](14-supervisor.zh-cn.md)）。

| 动作 | 说明 |
|--------|-------------|
| `list` | 显示当前域中所有已安装能力，活动的会标记。 |
| `discover` | 语义搜索：`intent="read project files"` 按触发短语相似度给能力打分，丢弃余弦 0.2 噪声底线及以下的，返回最多前 5 个。 |
| `enable` | 注册并连接能力的 MCP 服务器。工具在后续模型请求中可用。 |
| `disable` | 移除运行时激活及其工具贡献；共享/静态服务器保持启用。 |

每次调用向 `capability` MCP 工具传一个参数对象。启用/禁用示例使用上面的本地 `project-read` 能力：

```json
{"action":"list"}
```

```json
{"action":"discover","intent":"read the project source files"}
```

```json
{"action":"enable","name":"project-read"}
```

```json
{"action":"disable","name":"project-read"}
```

`enable` 和 `disable` 是幂等的。自动激活器和环境变量预加载使用同一运行时注册表。技能声明的能力走单独的服务器加载/引用计数路径，
direct 模式（`mcp.code_mode = false`，见 [LRU 淘汰](#lru-淘汰)）下四个活动能力的上限不约束它们。LRU 指最近最少使用。

**域**。列出、发现和新的具名激活都限于当前会话的*域*——当前角色标签名去掉 `:<variant>`（例如 `developer:acme` 的域是 `developer`）。
`domains` 列表非空的能力只对这些域中的角色可见；空列表表示通用。`list` 和 `discover` 静默省略域外能力，`enable`
对其**直接失败**（返回指明需要运行哪个角色的错误）。见下面的[域门槛](#域门槛)。

### “激活”实际做什么

对解析出的能力 `<provider>.toml` 中每个 `[[mcp.servers]]` 块：

1. 从能力的 `allowed_tools` 计算该服务器的工具过滤器——去掉命名空间前缀（`playwright:*` 变成 `*`）；指向其他服务器的模式丢弃。
2. 按服务器是否已在角色的**静态**配置中分支：
   - **已是静态的**（智能体清单的 `capabilities = [...]` 在启动时带入）：服务器已在运行，不重新注册。而是经
     `runtime_overlay::set_capability_extras` 扩展角色对该服务器的生效过滤器，并把本能力点名的工具登记到全局工具映射以便分派路由。
     因为服务器属于角色，淘汰从不拆掉它——只剥离本能力叠加添加的工具。
   - **完全动态的**（能力在运行时带入服务器）：在动态注册表中注册，`dynamic::enable_server` 连接它、获取工具列表、应用过滤器并注册得到的工具。
3. 能力连同其 `(server, tools)` 记录进入活动集合。只有 direct 模式记录 `last_used`。

没有 `[[mcp.servers]]` 块但 `[deps].require` 列表非空的能力是工具链能力（例如 `programming-nodejs`）：
激活就是运行依赖安装器。它们以空服务器列表记录在活动注册表中。

## 确定性的自动激活

如果每个回合之前都问模型“你需要数据库工具吗？”，每条消息都要多花一个路由回合。Octomind 的做法是对用户消息做嵌入，再与每个能力 `config.toml` 中手写的触发短语匹配。路由过程中没有 LLM 参与。
中手写的触发短语匹配。路由循环中没有 LLM。

### 何时运行

在 `prepare_for_api_call` 中，请求准备阶段（激活本身要求新的用户意图）：

```text
user message arrives
  → skill activation
  → optional input pipe
  → prepare_for_api_call
       ├─ compression check
       ├─ if config.auto_capabilities:    ← master toggle (default true)
       │     auto_activate_capabilities   ← here
       └─ system message caching
  → API call
```

`default.toml` 中的 `auto_capabilities = true` 是整条路径的总开关。设为 `false` 禁用请求前的自动路径。
具名 enable 调用、环境变量预加载、技能声明的能力以及显式的 `tap` 能力意图动作仍是独立的激活路径。
后者在 `tap` MCP 工具上接受以下参数对象，对所给提示词评估技能/能力：

```json
{"action":"capability","prompt":"read the project source files"}
```

以下情况它静默不做任何事：

- `config.auto_capabilities` 为 `false`（整个调用由总开关控制）。
- 会话最后一条消息不是新的用户消息（例如工具循环中途）。
- 清理后的用户消息少于 `MIN_INTENT_NON_WS_CHARS`（8）个非空白字符——`ok` 或 `do it` 之类简短应答被抑制，
  因为它们产生嘈杂嵌入，可能碰巧对无关触发短语越过阈值。
- 本地嵌入模型（`muvon/octomind-embed`）尚未就绪（首次运行还在下载）。
- 没有符合条件的未激活能力同时具备触发短语和全部所需环境变量。
- 没有得分越过门槛。

### 如何决定

```text
1. Strip XML blocks (skill injections, <log> pastes, <instructions>, etc.)
   from the user message so pasted content does not drive matches.

2. Bail if the cleaned intent has < 8 non-whitespace chars.

3. Drop out-of-domain capabilities (current role's domain), then keep
   only inactive ones whose required environment variables are set.

4. Embed the (cleaned) intent once.

5. For each remaining capability:
     - Embed its triggers (cached by content hash; free after first turn).
     - Score = mean of top-3 cosines between intent and trigger vectors.

6. Margin gate:
     activate iff   top1 >= 0.68   AND   top1 - top2 >= 0.05.

7. On a hit, register + enable the capability's MCP servers directly.
   Subsequent model requests receive the changed tool surface.
```

| 常量 | 值 | 用途 |
|----------|-------|---------|
| `AUTO_ACTIVATE_THRESHOLD` | `0.68` | 自动激活所需的 top-3 余弦均值下限。 |
| `AUTO_ACTIVATE_MARGIN` | `0.05` | top-1 与 top-2 之间要求的差距。防止开启接近平手的竞争者。 |
| `AUTO_ACTIVATE_TOP_K` | `3` | 每个能力取平均的触发短语数。top-K 均值能平滑单个噪声短语，同时仍奖励与能力作者意图一致的短语。 |

这些是 `src/mcp/runtime/capability.rs` 中的编译期常量；路由测试数据在 `src/mcp/runtime/capability_inline_tests.rs`。

### 为什么分差门槛重要

两个数据库能力可能都超过阈值，但得分过于接近，无法有把握地做出选择。分差门槛让系统在这种情况下**弃权**。
由用户（或智能体在之后回合用 `capability(action="discover")`）提供消歧信号。

### 为什么用触发短语而不是描述

描述是写给人看的，常用抽象的领域语言（“用于关系查询的 PostgreSQL 适配器”）。用户消息是具体、口语化的（“我想看看 Postgres
生产环境里那个慢查询”）。手写的示例触发短语（"query a postgres database"、"EXPLAIN ANALYZE a slow postgres query"、
"look at the postgres schema"）听起来像用户实际输入的话，所以对它们做 top-K 均值余弦能更好地匹配消息。

## 域门槛

能力可在 `config.toml` 中声明可选的 `domains = [...]`。**会话域**是当前角色标签的命名空间：`developer` 智能体及其变体运行在
`developer` 域。规则很简单：

- **`domains` 为空** → 通用。每个角色可用（文件系统类工具的典型情况）。
- **`domains` 非空** → 仅当会话域在列表中时能力可用。

能力工具在以下路径应用域过滤；技能声明的服务器加载是另一条路径：

- `capability(action="list")` 和 `capability(action="discover")` 静默省略域外能力。
- 自动激活在嵌入触发短语*之前*过滤域外能力——所以 `developer` 的消息绝不会意外开启 `medical` 域能力。
- `capability(action="enable")` 对域外能力**直接失败**，错误类似 `Capability 'X' is bound to
  domains ["medical"]; current domain is 'developer'. Run the matching role (e.g. octomind run doctor) to
  access it.`
- `OCTOMIND_CAPABILITIES` 启动加载（见下）走同一个 `enable` 路径，所以同样受限。

根本没有设置域时（早期初始化、会话外工具调用），只有通用能力保留——这是对“域受限能力需要已知域上下文”的严格解读。

## LRU 淘汰

`mcp.code_mode = true`（默认）时，外部工具一直留在脚本目录中，直到禁用或会话结束。过长的工具索引会收拢为带
`search_tools` 的服务器列表；激活另一个能力不会淘汰任何一个。

`mcp.code_mode = false` 时，外部工具以直接定义发送。活动集合有四个运行时能力的软上限：激活第五个会禁用
**最近最少使用**的那个。没有空闲计时器。

### 共享与静态服务器

能力可以以互不相交的工具过滤器共享一个服务器。禁用其中一个移除它记录的工具名，并保持仍被引用的服务器启用。
重叠的工具名并不构成单独的按工具所有权保证。

每个 `CapState` 记录 `server_tools: Vec<(String, Vec<String>)>`——*本*能力在各支撑服务器上注册的裸工具名精确列表。
淘汰（和显式 `disable`）计算活动集合中的引用计数：

- **disable server = true** → 服务器*不在*角色静态配置中**且**没有其他活动能力引用它。服务器标记为禁用，清除其函数缓存，
  注销记录的工具。该路径不保证进程立即终止。
- **disable server = false** → 另一个活动能力仍引用该服务器，**或**服务器在角色静态配置中声明。只从 `TOOL_MAP`
  剥离**本能力**的工具；服务器保持启用，进程继续运行。

因此角色静态配置中的服务器**绝不会**被淘汰或 `disable` 拆掉——`kill = !static_owned
&& refcount == 0`。能力只给角色已拥有的服务器贡献了叠加过滤器和一些工具映射条目；这些叠加添加的工具被剥离，服务器保持启用。

决定按（能力，服务器）对做出，在单个注册表写锁下原子计算，使引用计数不会看到部分状态。这意味着 tap 作者可以把臃肿能力拆成聚焦的子能力
（`filesystem` + `filesystem-edit`、`memory` + `memory-knowledge`、`codesearch` +
`codesearch-structural` + `codesearch-graph`），同时保留其他组合引用的服务器——即使它们都指向同一个 MCP 服务器二进制。

### “最近使用”指什么

direct 模式下，激活后分派会刷新新近度：

- 每次外层分派结果为 `Ok(McpToolResult)` 的执行，检查该工具是否来自动态服务器支撑的能力。
- 若是，第一个匹配能力条目的 `last_used` 更新为 `Instant::now()`。
- 工具级错误本身是 `Ok(McpToolResult { is_error: true, ... })`，所以仍刷新新近度。只有外层路由/执行
  `Err` 才跳过。

这个刷新是对会话活动注册表的一次扫描。使用共享服务器只刷新第一个匹配条目，不一定是该服务器上的所有能力；纯静态分派不触发这个动态服务器钩子。

### 淘汰顺序

当新的运行时激活到达软上限时，注册表移除一个最近最少使用的条目，清除其静态服务器叠加，禁用它记录的工具，然后继续新激活。
仅依赖的激活使用同一淘汰步骤。禁用工具不会卸载依赖包。

### 限制

- **未达上限时不做任何事**。在 `MAX_ACTIVE_CAPS` 个槽位填满之前，淘汰步骤是一个开销很小的空操作。
- **每次激活淘汰一个**。与调用模式一致（每次新激活为自己腾位置），无需循环。
- **仅按需驱动**。没有后台计时器，没有空闲清理。槽位为 4/4 时，闲置的能力也会一直保持活动，直到第 5 次激活把最近最少使用的那个挤出去。
- **容忍失败**。禁用某个服务器失败会记录日志，但不阻止新激活。最坏情况：能力从活动集合移除而某个服务器保持启用——好过拒绝激活。
- **静态服务器受保护**。角色静态配置中声明的服务器绝不会被淘汰或 `disable` 杀掉，即使引用计数为 0——只从 `TOOL_MAP`
  剥离能力叠加添加的工具。
- **启动时预加载的能力不跟踪**。启动时从智能体清单解析的内容合并进角色生效配置，表现为普通 MCP 服务器。LRU 注册表只管运行时激活的能力。

## 运行注意事项

- **日志**。自动激活以 `info` 记录（`· capability auto-activated: 'X' (score 0.NN) — servers: [...]`）。
  淘汰以 `info` 记录（`capability LRU evicted: 'X' (N server-tool-group(s) processed)`）。嵌入模型预热和静默跳过
  （含意图太短和域跳过）以 `debug` 记录。
- **发现已安装内容。**`capability(action="list")` 显示当前域可用的全部内容并标记活动项。
  `capability(action="discover", intent="read project files")` 按触发短语相似度排列域内能力，丢弃 0.2
  噪声底线及以下的得分，返回最多 5 个。`discover` 只用嵌入——没有关键字兜底，所以嵌入模型仍在下载时会报错。
- **技能可以拉取能力**。技能声明的能力经自己的引用计数路径加载服务器，在运行时 LRU 之外。见[技能](15-skills.zh-cn.md#能力自动加载)。
- **启动时强制加载。**`OCTOMIND_CAPABILITIES=project-read octomind run developer` 在会话开始时强制激活所列能力。
  每个逗号分隔项必须是已安装能力名或受支持的 tap 限定引用；没有模糊、工具名或提供方名解析。激活仍经过环境/域检查，direct 模式下还经 LRU；
  失败会记录并跳过。
- **总开关。**`auto_capabilities = true`（`default.toml` 中默认）控制整条自动激活路径；设为 `false` 禁用请求前路径。
- **`MAX_ACTIVE_CAPS = 4`** 是 `src/mcp/runtime/capability.rs` 中的编译期常量。它只在 direct 模式限制运行时激活的能力；
  暴露工具的确切数量仍取决于每个实时服务器的 schema。
- **下次匹配即重新激活**。如果下一条用户消息或 `enable` 调用需要，淘汰的能力可立即重新激活。淘汰移除激活/工具状态；触发短语嵌入仍缓存。

## token 成本的大致判断

direct 模式下，每回合携带活动工具的定义。代码模式下，外部工具贡献给 `code` 索引，而不是每个工具加一个定义。

在会话中比较可用工具和用量：

```text
/mcp full
/usage
/info
```

它们显示可用工具和实测用量，不能预测某能力固定节省多少 token。四条的软上限覆盖 direct 模式下会话运行时激活的能力，不是所有工具。
静态服务器和技能加载的服务器可能暴露更多工具。

## 常见问题

**为什么什么都没激活**？使用具体的请求，查看调试得分，检查域和必需环境变量。接近平手的匹配会弃权；点名已知能力来显式启用。
`discover` 需要嵌入；`list` 和具名 `enable` 不需要相似度得分。

```text
/loglevel debug
Read the project source files using the project-read capability.
/mcp full
/loglevel info
```

**如何预加载示例能力**？注册上面的 tap 后：

```bash
OCTOMIND_CAPABILITIES=project-read octomind run developer
```

环境变量加载的能力只在 direct 模式下计入运行时 LRU。智能体清单的能力成为静态角色服务器。

## 代码地图

| 事项 | 文件 |
|---------|------|
| 活动注册表、淘汰、打分、自动激活 | [src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) |
| 工具分派中的刷新钩子 | [src/mcp/mod.rs](../../src/mcp/mod.rs)（`try_execute_tool_call` 处附近） |
| 自动激活调用点 | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs) → `prepare_for_api_call` |
| 服务器启用 / 禁用 / 注销 | [src/mcp/runtime/dynamic.rs](../../src/mcp/runtime/dynamic.rs) |
| 静态服务器过滤器扩展 | [src/config/runtime_overlay.rs](../../src/config/runtime_overlay.rs) → `set_capability_extras` |
| 域门槛 | [src/agent/registry.rs](../../src/agent/registry.rs) → `cap_available_in_domain`；[src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) → `filter_caps_by_domain` |
| 嵌入模型 | [src/embeddings/mod.rs](../../src/embeddings/mod.rs)（`muvon/octomind-embed`，经 octolib 的内部本地模型） |
| 能力 TOML 解析（`config.toml` + `<provider>.toml`） | [src/agent/registry.rs](../../src/agent/registry.rs) → `read_capability_config`、`parse_capability_toml`、`list_all_capabilities` |
| 总开关 / 意图门槛 | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs)；[src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) → `MIN_INTENT_NON_WS_CHARS` |
| Tap 布局（capabilities 目录） | [doc/integration/04-tap-system.md](../../doc/integration/04-tap-system.zh-cn.md) |

## 另请参阅

- [MCP 工具参考](07-mcp-tools.zh-cn.md) — 内置工具完整参考。
- [技能](15-skills.zh-cn.md) — 技能可声明要自动加载的能力。
- [Tap 系统](../integration/04-tap-system.zh-cn.md) — 能力在磁盘上的位置。
- [角色](06-roles.zh-cn.md) — 运行时激活前每个角色的基础工具集。
