# MCP 服务器开发：用 Rust 构建内置 MCP 服务器

当你要扩展 Octomind 本身时，可以用 Rust 添加一个内置 MCP 服务器，从工具定义、路由一直到验证。
这份面向贡献者的指南还涵盖角色激活、错误处理和一个完整示例。

## 何时添加新服务器

在需要以下能力时添加内置服务器：

- 与 Octomind 内部（会话状态、配置）深度集成
- 做成外部进程没有意义的功能
- 需要访问 MCP 协调器的工具

外部工具请使用配置好的 `stdio` 或 `http` 服务器，见 [MCP 工具](../usage/07-mcp-tools.zh-cn.md)。项目脚本请见
[本地工具](../usage/17-local-tools.zh-cn.md)。

> 术语：代码库用 `McpFunction` 结构体（包含 `name`、`description` 和 JSON Schema 格式的
> `parameters`）定义工具，把运行时的一次调用称为 `McpToolCall`，它返回 `McpToolResult`。“Function”指
> 静态定义；“tool”指可调用的运行时接口。

> 可照抄的最小参考：阅读 `src/mcp/core/functions.rs`、`src/mcp/core/recall.rs`，以及 `core` 服务器是如何
> 接入 `src/mcp/mod.rs` 的。计划功能由插件完成，不是工具定义的示例。

## 内置服务器

三个内置服务器以 `[[mcp.servers]]` 条目的形式随 `config-templates/default.toml` 发布（`core`、
`orchestration`、`runtime`）：

| 服务器 | 位置 | 工具 |
|--------|----------|-------|
| `core` | `src/mcp/core/` | 启用 attention 或 attention governance 时的 `recall`；委派会话中的 `context` |
| `orchestration` | `src/mcp/orchestration/` | `tap`、`schedule`、`monitor` |
| `runtime` | `src/mcp/runtime/` | `mcp`、`skill`、`capability` |

出厂角色会引用 `filesystem`，但默认服务器数组中没有声明它。外部工具来自解析到的 tap/capability 或你的配置；
请查看它们实际发现到的 schema，不要假定工具列表是固定的（`src/agent/registry.rs`、`src/mcp/server.rs`）。

## 分步指南

### 1. 创建服务器模块

下面的示例添加 `text_metrics`，它提供 `text_length` 来统计字符串中的 Unicode 标量值数量。这些名称是供你实现的示例代码，
并不是已经发布的工具。

```text
src/mcp/
  text_metrics/
    mod.rs        # Function definitions + execute fn
```

每个新的 Rust 文件都以仓库的 Apache 2.0 头开头。

### 2. 实现 `get_all_functions()`

返回一组 `McpFunction` 定义。`parameters` 字段是用 `serde_json::json!` 构建的 JSON Schema。
`src/mcp/core/recall.rs` 中的 `get_recall_function()` 是目前最小的示例：

```rust
use crate::mcp::McpFunction;
use serde_json::json;

pub fn get_all_functions() -> Vec<McpFunction> {
    vec![McpFunction {
        name: "text_length".to_string(),
        description: "Count Unicode scalar values in a non-empty string.".to_string(),
        freeform: None,
        parameters: json!({
            "type": "object",
            "properties": {
                "text": {
                    "type": "string",
                    "description": "The text to count",
                    "minLength": 1
                }
            },
            "required": ["text"],
            "additionalProperties": false
        }),
    }]
}
```

如果你的函数列表取决于配置，就像[依赖配置的函数](#依赖配置的函数)中那样直接接收
`&Config`。

### 3. 注册列举、路由和工具映射

添加一个模块声明和**三个** match 分支：`src/mcp/mod.rs` 中的列举和执行分支，以及
`src/mcp/tool_map.rs` 中的映射。只接入列举分支或只接入执行分支，工具就会不可用或无法路由。

**(a)** 在其他 `pub mod` 行附近声明模块（`src/mcp/mod.rs`）：

```rust
pub mod text_metrics;
```

**(b)** 在 `server_functions_for` 中添加列举分支，让该工具提供给模型。无状态的服务器使用缓存辅助函数
`get_filtered_server_functions`：

```rust
"text_metrics" => {
    get_filtered_server_functions("text_metrics", &allowed, text_metrics::get_all_functions)
}
```

**(c)** 在 `route_builtin_tool`（`src/mcp/mod.rs`）中添加执行分支，分派到你的执行函数，并把硬错误转换为软错误结果：

```rust
"text_metrics" => {
    let result = text_metrics::execute_tool(call)
        .await
        .map_err(|e| format!("text_metrics tool failed: {}", e));
    match result {
        Ok(mut r) => {
            r.tool_id = call.tool_id.clone();
            Ok(r)
        }
        Err(msg) => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            msg,
        )),
    }
}
```

**(d)** 在 `src/mcp/tool_map.rs` 的 `build_tool_server_map_impl` 中添加内置分支：

```rust
"text_metrics" => crate::mcp::get_filtered_server_functions(
    "text_metrics",
    server.tools(),
    crate::mcp::text_metrics::get_all_functions,
),
```

遇到重名工具时，两处映射都使用第一个配置的服务器。请选一个独特的工具名以避免冲突
（`build_tool_server_map` 和 `build_tool_server_map_impl`）。

### 4. 实现工具执行

执行函数接收 `&McpToolCall`（带有 `tool_name`、`parameters` 和 `tool_id`），通常还接收
`&Config`，返回 `anyhow::Result<McpToolResult>`。从 `call.parameters` 读取参数：

```rust
use crate::mcp::{McpToolCall, McpToolResult};
use anyhow::Result;

pub async fn execute_tool(call: &McpToolCall) -> Result<McpToolResult> {
    match call.tool_name.as_str() {
        "text_length" => {
            let text = match call.parameters.get("text").and_then(|v| v.as_str()) {
                Some(v) if !v.is_empty() => v,
                // Soft (user-facing) failure: return Ok(error result), do NOT bail with Err.
                _ => return Ok(McpToolResult::error(
                    call.tool_name.clone(),
                    call.tool_id.clone(),
                    "text must be a non-empty string".to_string(),
                )),
            };

            Ok(McpToolResult::success(
                call.tool_name.clone(),
                call.tool_id.clone(),
                text.chars().count().to_string(),
            ))
        }
        other => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            format!("Unknown tool: {}", other),
        )),
    }
}
```

确切签名可参考现有代码：

- `pub async fn execute_recall(call: &McpToolCall) -> Result<McpToolResult>`（`src/mcp/core/recall.rs`）
- `pub async fn execute_tap_command(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  （`src/mcp/orchestration/tap.rs`）
- `pub async fn execute_runtime_tool(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  （`src/mcp/runtime/mod.rs`）

**错误处理约定：**

- **软性 / 面向用户的失败**（缺参数、输入错误、工具层面的拒绝）：返回
  `Ok(McpToolResult::error(name, tool_id, msg))`。模型能看到错误文本并重试。
- **处理函数的意外失败**也应在处理函数边界上转换为 `Ok(McpToolResult::error(...))`。
  `route_builtin_tool` 会保险起见把返回的 `Err` 转成工具结果，但工具实现不应依赖这个兜底来处理常规失败。

### 5. 添加配置注册

发布服务器时，在 `config-templates/default.toml` 中注册它。开发阶段运行时，编译好新的处理函数后，
在配置目录中的同级文件 `mcp-text-metrics.toml` 里添加下面内容。`auto_bind` 为所示的确切角色标签启用它：

```toml
[[mcp.servers]]
name = "text_metrics"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`tools = []` 表示暴露该服务器的**全部**工具。非空数组按确切名称或以 `*` 结尾的前缀模式过滤
（`is_tool_allowed_by_patterns`），例如 `tools = ["text_*"]`。在运行时启用能力
（`capability` 工具配 `action = "enable"`）可以解锁这个过滤器隐藏的工具。

另一种做法是通过角色的 `server_refs` 和 `allowed_tools` 绑定服务器。在配置目录中的同级文件
`roles.toml` 里添加这个新角色：

```toml
[[roles]]
name = "text_counter"
system = "Use text_length to count the supplied text."
welcome = "Send text to count."

[roles.mcp]
server_refs = ["text_metrics"]
allowed_tools = ["text_metrics:*"]
```

```bash
octomind run text_counter
```

仅声明服务器并不会为每个角色启用它。不要添加只写了一部分的重复 `[[roles]]` 条目：
同名条目会替换整个角色。

```bash
octomind config --validate
octomind run developer
```

在该会话中：

```text
/mcp
Use text_length to count the characters in "hello".
```

处理函数收到下面这种内部 `McpToolCall` 结构，返回文本 `5`：

```json
{"tool_name":"text_length","parameters":{"text":"hello"},"tool_id":"demo-1"}
```

### 6. 对误用给出提示（可选）

没有需要声明的静态提示表。要在模型误用工具时给它提个醒，就在执行函数内部以命令式的方式推入一条提示：

```rust
if crate::mcp::tool_map::get_server_for_tool("text_length").is_some() {
    crate::mcp::hint_accumulator::push_hint(
        "Use text_length when you need a Unicode scalar count of supplied text.",
    );
}
```

提示以会话为范围、经过去重，由会话层在每轮工具调用时取出一次（`drain_hints()`），再作为一条 user 角色消息注入——
这样既能引导模型，又不污染各个工具结果字符串（`src/mcp/hint_accumulator.rs`）。

## 协议合规

所有工具都必须遵循 MCP 协议：

- 返回 `McpToolResult::error(...)`，而不是 panic。
- 校验所有参数，并给出清晰的错误信息。
- 妥善处理缺失、为空或类型错误的参数。
- 长时间运行的工具可以接收取消令牌。否则取消由 `try_execute_tool_call` 集中处理：它用 `tokio::select!`
  让你的 future 与取消信号赛跑。`execute_recall` 和 `execute_tap_command` 不接收令牌。
- `McpToolResult` 是一个内部封装结构，包含 `tool_name`、`tool_id` 和嵌套的 rmcp `CallToolResult`。
  请返回 success/error 辅助函数的结果；嵌套的协议结果携带内容块和可选的 `isError`。
  内置分派在进程内完成，所以这个封装结构本身不是对外的 JSON-RPC 响应。

### 在文本之外返回元数据

要给成功结果附加结构化元数据，使用 `McpToolResult::success_with_metadata(name, tool_id, text,
json_value)`。元数据保存为结果的 `structured_content`；`extract_content()` 会把它作为
`[Metadata: ...]` 块追加到文本后面（`src/mcp/mod.rs`）。例如，可以用它替换 `text_length` 中的成功返回：

```rust
Ok(McpToolResult::success_with_metadata(
    call.tool_name.clone(),
    call.tool_id.clone(),
    text.chars().count().to_string(),
    serde_json::json!({"unit": "unicode_scalar", "count": text.chars().count()}),
))
```

## 测试

构造一个真实的 `McpToolCall` 传给执行函数。按仓库惯例把测试主体放在同级文件中，生产模块只做声明：

```rust
#[cfg(test)]
#[path = "text_metrics_tests.rs"]
mod tests;
```

在 `text_metrics_tests.rs` 开头加上同样的许可证头，并检查成功情形和无效参数两种情况。
`is_error()` 是一个方法：

```rust
use super::*;
use crate::mcp::McpToolCall;

#[tokio::test]
async fn counts_unicode_scalars() {
    let call = McpToolCall {
        tool_name: "text_length".to_string(),
        parameters: serde_json::json!({"text": "aé"}),
        tool_id: "test-id".to_string(),
    };
    let result = execute_tool(&call).await.unwrap();
    assert!(!result.is_error());
    assert!(matches!(
        &result.result.content[0],
        rmcp::model::ContentBlock::Text(text) if text.text == "2"
    ));
    assert_eq!(result.tool_id, "test-id");
}

#[tokio::test]
async fn invalid_text_is_a_tool_error() {
    for parameters in [
        serde_json::json!({}),
        serde_json::json!({"text": ""}),
        serde_json::json!({"text": 42}),
    ] {
        let call = McpToolCall {
            tool_name: "text_length".to_string(),
            parameters,
            tool_id: "test-id".to_string(),
        };
        let result = execute_tool(&call).await.unwrap();
        assert!(result.is_error());
        assert_eq!(result.extract_content(), "text must be a non-empty string");
    }
}
```

添加示例模块并完成注册后运行：

```bash
cargo test mcp::text_metrics::tests
cargo check --all-targets --all-features
```

还要用上面的会话示例确认工具能通过已配置的角色被列出和路由；仅靠处理函数的单元测试覆盖不到三个注册分支。

## 常见问题

| 现象 | 检查 |
|---------|-------|
| 工具一直不出现 | 两个列举分支、角色的 `server_refs`/`auto_bind` 和工具过滤器 |
| 列出的工具无法执行 | `route_builtin_tool` 和 `build_tool_server_map_impl` |
| 调用被错误的服务器处理 | 工具重名；以最先配置的服务器为准 |
| 没有 `recall` | attention 和 governance 都已关闭，或角色排除了 `core` |
| 外部服务器启动失败 | 命令/URL、缺失的环境变量替换和捕获到的 stderr |

改路由之前先用会话诊断：

```text
/mcp
/loglevel debug
```

## 参考模式

### 依赖配置的函数

依赖配置的工具列表见 `core::get_all_functions(config)`。

### 函数缓存

无状态的内置函数列表通过 `get_filtered_server_functions(...)` 做记忆化，它在 `INTERNAL_FUNCTION_CACHE`
（`src/mcp/mod.rs`）中按 `server_type` + allowed-tools 键缓存。当前的 `runtime` 和
`orchestration` 列表使用此缓存。依赖配置的服务器（如 `core`）跳过缓存，每次调用
`get_all_functions(config)`。`clear_function_cache()` 在测试或配置变更时清空缓存。

### 超时与取消

`timeout_seconds` 是服务器字段，不是 `config.timeout`。外部 MCP 调用使用空闲截止时间，在
`src/mcp/client.rs` 中由进度通知刷新。内置路由会提供取消机制，但不会自动用这个服务器超时包住每个处理函数。
外部调用还有一个绝对上限，为空闲超时的二十倍。用户回答该调用的 elicitation 期间，这两个计时都暂停（见下文）。
自己持有长时间操作的内置工具必须自行实现截止时间，到期时返回软错误；时长从解析后的服务器配置中复制。

下面这段包装代码是围绕上面处理函数的完整示例；需要这种策略时，从执行分支调用它：

```rust
pub async fn execute_with_timeout(
    call: &crate::mcp::McpToolCall,
    config: &crate::config::Config,
) -> anyhow::Result<crate::mcp::McpToolResult> {
    use crate::mcp::McpToolResult;
    let Some(server) = config.get_server_config("text_metrics") else {
        return Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics is not configured".into(),
        ));
    };
    match tokio::time::timeout(
        std::time::Duration::from_secs(server.timeout_seconds()),
        execute_tool(call),
    ).await {
        Ok(result) => result,
        Err(_) => Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics timed out".into(),
        )),
    }
}
```

### 动态工具的会话归属检查

如果你添加动态或运行时注册的工具（例如来自动态服务器的工具），要注意
`execute_tool_without_cancellation`（`src/mcp/mod.rs`）会强制检查会话归属：全局工具映射可能包含其他会话注册的工具，
所以在会话上下文中，它会确认动态工具要么由配置定义，要么属于当前会话，否则返回 "belongs to another session" 错误。
静态内置工具（`recall`、`tap`、`schedule` 等）和合成 `local` 服务器下的项目本地工具不做这项检查。

### 服务器 stderr 捕获

对 stdio 服务器，后台读取任务把 stderr 行排入私有的 `SERVER_STDERR` 映射（`src/mcp/process.rs` 中的
`Arc<RwLock<HashMap<String,
StderrBuffer>>>`），并在初始化诊断中呈现。没有公开的 `get_server_stderr` 访问器。

### 初始化进度

要把初始化进度展示到界面上，向 `initialize_servers_for_role_with_callback(config,
Some(&callback))`（`src/mcp/mod.rs`）传入回调。它在初始化前收到 `McpInitProgress::Starting { servers }`，
每个外部服务器完成时收到 `McpInitProgress::Completed { server, success, function_count }`。内置服务器不需要启动进程。
例如，在返回 `anyhow::Result<()>` 的异步函数中：

```rust
let callback = |progress: crate::mcp::McpInitProgress| {
    crate::log_debug!("MCP initialization: {:?}", progress);
};
crate::mcp::initialize_servers_for_role_with_callback(config, Some(&callback)).await?;
```

### 外部服务器的会话上下文

外部服务器在 `capabilities.experimental.session` 中收到调用方会话（`src/mcp/client.rs` 中的
`build_client_info`）。新式（2026-07-28）连接在每个请求的 `_meta` 中携带它；旧式连接只在
`initialize` 中携带一次。到某个服务器的一条连接由进程内所有会话共享，所以每次工具调用和每次
`tools/list` 都用调用方会话的上下文覆盖连接时的值。

工具列表按服务器缓存（`src/mcp/server.rs` 中的 `FUNCTION_CACHE`），直到服务器重启或发送
`tools/list_changed`。服务器标记为 `cacheScope: private` 的列表每个会话获取一次，并在
`cleanup_session` 中丢弃；其他列表只获取一次，由所有会话共享。

| 字段 | 值 |
|-------|-------|
| `role` | 角色名（`developer` 智能体为 `developer`） |
| `project` | `octolib::utils::path_to_id(workdir)`：由归一化的 git 远程地址哈希得到的 16 个十六进制字符，没有远程时用规范路径。它是稳定的键，不用于显示 |
| `session_id` | Octomind 会话 ID；会话之外为空 |
| `workdir` | 会话的锚定目录（绝对路径），不是当前的 `workdir` 覆盖值 |
| `git` | `workdir` 本身是否为 git 仓库根目录（不是父级仓库） |
| `shell` | 会话此刻能否调用该服务器的 `shell` 工具（布尔值）。当角色对该服务器的工具过滤器排除了 `shell` 时为 `false`。只有它为 `true` 时，才提供会执行命令的功能（octofs 编辑工具上的 `check` 参数）。旧式连接发送的是连接时的值 |
| `context_epoch` | 会话模型上下文的代次（无符号整数，仅新式连接）。每当模型丢失已经给过它的工具结果时它就改变：压缩、原地裁剪、`/run` 历史重写、因取消而丢弃的结果、会话（重新）初始化。取值从不重复 |
| `script` | 代码模式脚本发起的工具调用上为 `true`（仅新式连接）。模型只看到脚本打印的内容，所以不要认为模型看过这个结果 |

给服务器作者的规则：

- 按请求解析上下文，并以 `session_id` 作为会话状态的键。绝不要每个连接只应用一次：下一个请求可能属于另一个会话。
- 只需要一个不透明的稳定键时用 `project`。需要可读的键（`github.com/org/repo`，没有远程时为
  `local/<parent>/<dir>`）时，使用 `octolib::utils::path_to_scope(workdir)`；两个函数读取同一个 git 远程地址，
  所以两种键指向的始终是同一个项目。
- 没有 `experimental.session` 时，视为不带会话的客户端（Claude Code 及其他宿主），回退到服务器自己的根目录。
- 如果工具列表取决于会话（参数或允许的取值随会话而异），把 `tools/list` 结果标记为
  `cacheScope: private`。公开列表会展示给每个会话。
- 如果某个结果是相对于服务器之前返回的内容作答（octofs 的增量视图："unchanged since your
  last view"），按 `session_id` 保存该状态，并在 `context_epoch` 变化时丢弃——模型可能已经不再持有那些内容。
  没有 `context_epoch` 时（旧式连接、其他宿主），绝不要相对于之前的结果作答。

Octobrain（记忆范围来自 `path_to_scope(workdir)`，私有工具列表列出会话的仓库）、octofs
（按会话的工作目录和视图缓存）和 octocode（像 `mcp --auto` 那样服务每个会话的目录）都遵循这些规则。

### Elicitation

外部服务器的 `elicitation/create` 由负责替发起该工具调用的会话应答的一方来回答
（`src/mcp/elicitation.rs`）。每个入口点用 `set_answerer` 注册应答方，因为它随入口点和客户端而不同：
交互式 CLI 注册 `Answerer::Terminal`（问题由 `src/session/chat/elicitation.rs` 在输入框中提出）；
WebSocket 服务器让它跟随输出归属（`src/websocket/stream.rs` 中的 `SessionStream::set_owner`）：
当持有归属的连接在绑定时列出了 `elicitation_v1`，为 `Answerer::Client`，否则没有应答方；没有存活的归属者时，
会话中未决的问题随即结束；当客户端的 `initialize` 声明了 `clientCapabilities.elicitation` 时，ACP 智能体注册
`Client`。`Client` 问题作为 `ServerMessage::Elicitation` 经会话的通知通道发出（ACP 将其转换为自己的
`elicitation/create`），在待处理表中等待，并通过 `resolve` 得到回答。`cleanup_session` 把会话中未决的问题以
`cancel` 结束；没有应答方的会话会拒绝。

把问题路由到它的会话（`src/mcp/client.rs` 中的 `calls_awaiting_elicitation`）依靠 `IN_FLIGHT_CALLS`，
即按服务器和请求 ID 索引的进行中 `tools/call` 轮次登记表：

- **2026-07-28 版本的服务器**把问题作为调用本身的一轮 `input_required` 返回，因此在该调用自己的任务和会话中、
  两轮之间回答（`fulfill_input_requests`），期间没有轮次计时器在运行。
- **基于 Streamable HTTP 的旧版服务器**把问题推送到其调用的响应流上；rmcp 用该调用的请求 ID 标记它
  （`InboundStreamOrigin::OutboundRequest`）。
- **基于 stdio 的旧版服务器**不带任何关联信息（SEP-2260 没有定义传输字段）：只有当该服务器上所有进行中的调用都属于同一会话时
  才路由问题，否则拒绝。

在 `with_non_interactive` 内发起的调用（分离的 MCP 任务）永远不会向任何人提问。问题未决期间，该调用的
`awaiting_user` 计数器同时暂停空闲截止时间和绝对上限；轮次结束时，它的 `ended` 令牌会撤回问题，即使服务器从未取消。
能力声明遵循同样的规则：按请求的能力声明只有在调用方会话有应答方时才提供 `elicitation`；旧式握手代表整条共享连接，
当进程调用 `accept_elicitations`（交互式 CLI、`octomind server`、`octomind acp`）时提供它。向旧版服务器提供的协议版本是
2025-11-25。

## 另请参阅

- [架构](02-architecture.zh-cn.md)
- [从源码构建](01-building-from-source.zh-cn.md)
- [MCP 工具](../usage/07-mcp-tools.zh-cn.md)
- [本地工具](../usage/17-local-tools.zh-cn.md)
- [配置参考](../reference/03-config-reference.zh-cn.md)
