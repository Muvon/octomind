# MCP 伺服器開發：用 Rust 打造內建 MCP 伺服器

如果你要擴充 Octomind 本身，可以用 Rust 新增一個內建 MCP 伺服器。本指南從工具定義、呼叫分派一直講到驗證方式，同時涵蓋角色啟用、錯誤處理和一個完整範例，適合要貢獻程式碼的開發者。

## 什麼時候需要新增伺服器

遇到以下需求時，才需要新增內建伺服器：

- 需要和 Octomind 內部機制（工作階段狀態、設定）深度整合
- 功能做成外部行程並不合理
- 工具需要存取 MCP 協調器

如果是外部工具，請在設定中使用 `stdio` 或 `http` 伺服器，詳見 [MCP 工具](../usage/07-mcp-tools.zh-tw.md)。如果只是專案腳本，請參考[本機工具](../usage/17-local-tools.zh-tw.md)。

> 術語說明：程式碼庫用 `McpFunction` 結構來定義工具（包含 `name`、`description` 和 JSON-Schema 格式的 `parameters`），執行期的一次呼叫稱為 `McpToolCall`，它會回傳 `McpToolResult`。「function」指的是靜態定義，「tool」指的是執行期可以呼叫的介面。

> 最適合仿照的最小範例：請閱讀 `src/mcp/core/functions.rs`、`src/mcp/core/recall.rs`，以及 `core` 伺服器如何接入 `src/mcp/mod.rs`。規劃功能是由外掛完成的，不適合當作工具定義的範例。

## 內建伺服器

`config-templates/default.toml` 中以 `[[mcp.servers]]` 項目附帶了三個內建伺服器（`core`、`orchestration`、`runtime`）：

| 伺服器 | 位置 | 工具 |
|--------|----------|-------|
| `core` | `src/mcp/core/` | 啟用注意力（attention）或注意力治理時提供 `recall`；在委派的工作階段中提供 `context` |
| `orchestration` | `src/mcp/orchestration/` | `tap`、`schedule`、`monitor` |
| `runtime` | `src/mcp/runtime/` | `mcp`、`skill`、`capability` |

出廠的角色會引用 `filesystem`，但預設的伺服器陣列並沒有宣告它。外部工具的範圍取決於解析出來的 tap 或能力，或是你自己的設定；請查看實際探索到的結構定義，不要假設有固定的工具清單（`src/agent/registry.rs`、`src/mcp/server.rs`）。

## 逐步教學

### 1. 建立伺服器模組

下面的範例會新增 `text_metrics` 伺服器，它提供 `text_length` 工具，用來計算字串中的 Unicode 純量值數量。這些名稱只是供你實作的範例程式，並不是現有的內建工具。

```text
src/mcp/
  text_metrics/
    mod.rs        # Function definitions + execute fn
```

每個新的 Rust 檔案開頭都要加上儲存庫使用的 Apache 2.0 授權標頭。

### 2. 實作 `get_all_functions()`

回傳一份 `McpFunction` 定義清單。其中 `parameters` 欄位是用 `serde_json::json!` 建立的 JSON Schema。`src/mcp/core/recall.rs` 中的 `get_recall_function()` 是目前最精簡的例子：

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

如果函式清單會隨設定而不同，就像[依設定決定的函式](#依設定決定的函式)所示，直接接收 `&Config`。

### 3. 註冊清單、呼叫分派和工具對應表

你需要加入一行模組宣告和**三個** match 分支：在 `src/mcp/mod.rs` 中加入清單分支和執行分支，在 `src/mcp/tool_map.rs` 中加入對應分支。如果只接了清單或只接了執行，工具就會無法使用或無法分派。

**(a)** 在其他 `pub mod` 宣告附近宣告這個模組（`src/mcp/mod.rs`）：

```rust
pub mod text_metrics;
```

**(b)** 在 `server_functions_for` 中加入清單分支，讓模型能拿到這個工具。無狀態的伺服器請使用帶快取的輔助函式 `get_filtered_server_functions`：

```rust
"text_metrics" => {
    get_filtered_server_functions("text_metrics", &allowed, text_metrics::get_all_functions)
}
```

**(c)** 在 `route_builtin_tool`（`src/mcp/mod.rs`）中加入執行分支，把呼叫分派給你的 execute 函式，並把硬性錯誤轉成軟性的錯誤結果：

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

**(d)** 在 `src/mcp/tool_map.rs` 的 `build_tool_server_map_impl` 中加入內建伺服器的分支：

```rust
"text_metrics" => crate::mcp::get_filtered_server_functions(
    "text_metrics",
    server.tools(),
    crate::mcp::text_metrics::get_all_functions,
),
```

遇到重複的工具名稱時，這兩個對應表都會採用設定中排在最前面的伺服器。請取一個不重複的工具名稱以免衝突（見 `build_tool_server_map` 和 `build_tool_server_map_impl`）。

### 4. 實作工具執行

execute 函式接收 `&McpToolCall`（內含 `tool_name`、`parameters` 和 `tool_id`），通常還會接收 `&Config`，並回傳 `anyhow::Result<McpToolResult>`。參數要從 `call.parameters` 讀取：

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

以下是現有程式中的實際函式簽章，可供參考：

- `pub async fn execute_recall(call: &McpToolCall) -> Result<McpToolResult>`（`src/mcp/core/recall.rs`）
- `pub async fn execute_tap_command(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  （`src/mcp/orchestration/tap.rs`）
- `pub async fn execute_runtime_tool(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  （`src/mcp/runtime/mod.rs`）

**錯誤處理的約定：**

- **軟性失敗，也就是要讓使用者看到的錯誤**（缺少參數、輸入錯誤、工具本身拒絕執行）：回傳 `Ok(McpToolResult::error(name, tool_id, msg))`。模型會看到錯誤訊息，並可以重試。
- **處理函式中非預期的失敗**，也應該在處理函式的邊界轉成 `Ok(McpToolResult::error(...))`。雖然 `route_builtin_tool` 會防禦性地包裝回傳的 `Err`，但工具實作不應該靠這個備援機制來處理一般的失敗。

### 5. 加入設定中的註冊項目

如果要隨產品發布這個伺服器，請在 `config-templates/default.toml` 中註冊它。如果只是開發時測試，請在編譯好新的處理函式之後，在設定目錄中另外建立 `mcp-text-metrics.toml` 並加入下列內容。`auto_bind` 會讓標籤完全相符的角色啟用這個伺服器：

```toml
[[mcp.servers]]
name = "text_metrics"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`tools = []` 表示開放這個伺服器的**所有**工具。如果陣列不是空的，就依完整名稱或結尾帶 `*` 的前綴樣式過濾（`is_tool_allowed_by_patterns`），例如 `tools = ["text_*"]`。在執行期啟用能力（使用 `action = "enable"` 的 `capability` 工具）可以解鎖被這個過濾器隱藏的工具。

另一種做法是透過角色的 `server_refs` 和 `allowed_tools` 來綁定伺服器。請在設定目錄中另外建立 `roles.toml`，加入下面這個新角色：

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

只宣告伺服器，並不會讓每個角色都啟用它。請不要加入只寫了部分內容的重複 `[[roles]]` 項目，因為同名的項目會整個取代原本的角色。

```bash
octomind config --validate
octomind run developer
```

接著在該工作階段中輸入：

```text
/mcp
Use text_length to count the characters in "hello".
```

處理函式會收到下面這種內部 `McpToolCall` 結構，並回傳文字 `5`：

```json
{"tool_name":"text_length","parameters":{"text":"hello"},"tool_id":"demo-1"}
```

### 6. 提供誤用提示（選用）

不需要宣告任何靜態提示表。如果想在模型誤用工具時引導它，可以在 execute 函式中直接呼叫程式推送提示：

```rust
if crate::mcp::tool_map::get_server_for_tool("text_length").is_some() {
    crate::mcp::hint_accumulator::push_hint(
        "Use text_length when you need a Unicode scalar count of supplied text.",
    );
}
```

提示的範圍是單一工作階段，重複的內容只保留一份。工作階段層會在每個工具回合把累積的提示一次取出（`drain_hints()`），再以單一使用者角色訊息的形式注入。這樣既能引導模型，又不會污染個別工具的結果字串（`src/mcp/hint_accumulator.rs`）。

## 遵循 MCP 協定

所有工具都必須遵循 MCP 協定：

- 發生錯誤時回傳 `McpToolResult::error(...)`，不要讓程式 panic。
- 驗證所有參數，並提供清楚的錯誤訊息。
- 妥善處理缺少、空白或型別錯誤的參數。
- 執行時間長的工具可以接收取消用的 token。如果不接收，取消動作會由 `try_execute_tool_call` 統一處理：它用 `tokio::select!` 讓你的 future 和取消訊號競速。`execute_recall` 和 `execute_tap_command` 都不接收 token。
- `McpToolResult` 是內部使用的包裝型別，包含 `tool_name`、`tool_id`，以及內層的 rmcp `CallToolResult`。請使用 success 和 error 這兩個輔助函式來回傳結果；內層的協定結果帶有內容區塊和選用的 `isError` 欄位。內建工具是在同一個行程內分派的，所以這個包裝型別本身並不是對外的 JSON-RPC 回應。

### 在文字之外回傳中繼資料

如果要在成功結果上附加結構化的中繼資料，請使用 `McpToolResult::success_with_metadata(name, tool_id, text,
json_value)`。中繼資料會存放在結果的 `structured_content` 中，而 `extract_content()` 會把它以 `[Metadata: ...]` 區塊的形式附加到文字後面（`src/mcp/mod.rs`）。例如，你可以用下面的寫法取代 `text_length` 中原本的成功回傳：

```rust
Ok(McpToolResult::success_with_metadata(
    call.tool_name.clone(),
    call.tool_id.clone(),
    text.chars().count().to_string(),
    serde_json::json!({"unit": "unicode_scalar", "count": text.chars().count()}),
))
```

## 測試

建立一個實際的 `McpToolCall`，傳給你的 execute 函式。依照儲存庫的慣例，測試內容要放在旁邊的另一個檔案中，正式程式的模組只負責宣告：

```rust
#[cfg(test)]
#[path = "text_metrics_tests.rs"]
mod tests;
```

在 `text_metrics_tests.rs` 開頭加上同樣的授權標頭，並同時測試正常運作和無效參數兩種情況。注意 `is_error()` 是方法：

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

加入範例模組並完成接線後，執行：

```bash
cargo test mcp::text_metrics::tests
cargo check --all-targets --all-features
```

另外也要用前面的工作階段範例，確認工具能透過所設定的角色被列出和分派；只跑處理函式的單元測試，測不到那三個註冊分支。

## 常見問題

| 症狀 | 檢查 |
|---------|-------|
| 工具一直沒有出現 | 兩個清單分支、角色的 `server_refs` 或 `auto_bind`，以及工具過濾設定 |
| 列出的工具無法執行 | `route_builtin_tool` 和 `build_tool_server_map_impl` |
| 呼叫被錯誤的伺服器處理 | 工具名稱重複；設定中排在最前面的伺服器優先 |
| 沒有 `recall` | 注意力和治理功能都已停用，或角色沒有包含 `core` |
| 外部伺服器啟動失敗 | 指令或 URL、缺少的環境變數代換值，以及擷取到的 stderr |

在修改分派邏輯之前，請先用工作階段的診斷指令檢查：

```text
/mcp
/loglevel debug
```

## 可參考的實作模式

### 依設定決定的函式

工具清單會隨設定改變的寫法，請參考 `core::get_all_functions(config)`。

### 函式快取

無狀態的內建函式清單會透過 `get_filtered_server_functions(...)` 做記憶化：它以 `server_type` 加上 allowed-tools 作為鍵，快取在 `INTERNAL_FUNCTION_CACHE`（`src/mcp/mod.rs`）中。目前 `runtime` 和 `orchestration` 的清單使用這個快取。會隨設定改變的伺服器（例如 `core`）則不使用快取，每次都呼叫 `get_all_functions(config)`。測試或設定變更時，可以用 `clear_function_cache()` 清空快取。

### 逾時與取消

`timeout_seconds` 是伺服器上的欄位，而不是 `config.timeout`。外部 MCP 呼叫採用閒置期限，每當收到進度通知就會重新計時（`src/mcp/client.rs`）。內建工具的分派會提供取消機制，但不會自動替每個處理函式套用伺服器逾時。外部呼叫另外還有一個絕對上限，是閒置逾時的二十倍。使用者在回答該呼叫的 elicitation（向使用者提問）時，這兩個計時都會暫停（見下文）。如果內建工具要執行耗時的操作，就必須自己實作期限，並在逾時時回傳軟性錯誤；時間長度請從解析後的伺服器設定取得。

下面這個包裝函式是搭配前述處理函式的完整範例；如果需要這樣的逾時機制，就在執行分支中呼叫它：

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

### 動態工具的工作階段歸屬檢查

如果你加入的是動態工具或執行期註冊的工具（例如來自動態伺服器的工具），請注意 `execute_tool_without_cancellation`（`src/mcp/mod.rs`）會強制檢查工作階段歸屬。全域工具對應表中可能含有其他工作階段註冊的工具，因此在工作階段中呼叫時，它會確認該動態工具是由設定定義的，或屬於目前的工作階段，否則回傳「belongs to another session」錯誤。靜態的內建工具（`recall`、`tap`、`schedule` 等）和虛擬 `local` 伺服器底下的專案本機工具不做這項檢查。

### 擷取伺服器的 stderr

stdio 伺服器輸出到 stderr 的每一行，會由背景讀取任務收進私有的 `SERVER_STDERR` 對應表（即 `src/mcp/process.rs` 中的 `Arc<RwLock<HashMap<String,
StderrBuffer>>>`），並顯示在初始化診斷資訊中。目前沒有公開的 `get_server_stderr` 存取函式。

### 初始化進度

如果要在介面上顯示初始化進度，請把回呼函式傳給 `initialize_servers_for_role_with_callback(config,
Some(&callback))`（`src/mcp/mod.rs`）。初始化開始前它會收到 `McpInitProgress::Starting { servers }`，之後每個外部伺服器完成時會收到 `McpInitProgress::Completed { server, success, function_count }`。內建伺服器不需要啟動行程。以下是在回傳 `anyhow::Result<()>` 的 async 函式中使用的例子：

```rust
let callback = |progress: crate::mcp::McpInitProgress| {
    crate::log_debug!("MCP initialization: {:?}", progress);
};
crate::mcp::initialize_servers_for_role_with_callback(config, Some(&callback)).await?;
```

### 提供給外部伺服器的工作階段資訊

外部伺服器可以從 `capabilities.experimental.session` 取得發出呼叫的工作階段資訊（`src/mcp/client.rs` 中的 `build_client_info`）。新式（2026-07-28）連線會在每個請求的 `_meta` 中帶上這份資訊；舊式連線只在 `initialize` 時帶一次。同一個行程中的所有工作階段共用一條到伺服器的連線，因此每次工具呼叫和每次 `tools/list` 都會用發出呼叫的工作階段資訊，覆蓋連線建立時的值。

工具清單依伺服器快取（`src/mcp/server.rs` 中的 `FUNCTION_CACHE`），直到伺服器重新啟動或送出 `tools/list_changed` 為止。伺服器標記為 `cacheScope: private` 的清單，每個工作階段各取得一次，並在 `cleanup_session` 時丟棄；其他清單只取得一次，由所有工作階段共用。

| 欄位 | 值 |
|-------|-------|
| `role` | 角色名稱（`developer` 代理就是 `developer`） |
| `project` | `octolib::utils::path_to_id(workdir)`：16 個十六進位字元，由正規化後的 git remote 雜湊而得（沒有 remote 時改用標準化路徑）。這是穩定的識別鍵，不是用來顯示的 |
| `session_id` | Octomind 工作階段 ID；不在工作階段中時為空 |
| `workdir` | 工作階段固定的基準目錄（絕對路徑），不是目前以 `workdir` 覆寫後的目錄 |
| `git` | `workdir` 本身是否為 git 儲存庫的根目錄（位在上層儲存庫中不算） |
| `shell` | 此時工作階段能否呼叫這個伺服器的 `shell` 工具（布林值）。如果角色對這個伺服器的工具過濾排除了 `shell`，就是 `false`。只有在值為 `true` 時，才應提供會執行指令的功能（例如 octofs 編輯工具的 `check` 參數）。舊式連線送出的是建立連線當時的值 |
| `context_epoch` | 工作階段中模型脈絡的世代編號（無號整數，僅新式連線提供）。當模型失去先前收到的工具結果時，這個值就會改變，例如壓縮、原地修剪、`/run` 改寫歷史、取消呼叫而丟棄結果，以及工作階段（重新）初始化。同一個值不會重複出現 |
| `script` | 由 code mode 腳本發出的工具呼叫上為 `true`（僅新式連線提供）。模型只看得到腳本印出的內容，因此不要把該結果當成模型已經看過 |

伺服器開發者應遵守以下規則：

- 每個請求都要重新解析這份資訊，並以 `session_id` 作為工作階段狀態的鍵。絕對不要每條連線只套用一次，因為下一個請求可能來自另一個工作階段。
- 如果只需要不透明的穩定鍵，使用 `project` 即可。如果需要人看得懂的鍵（`github.com/org/repo`，沒有 remote 時則是 `local/<parent>/<dir>`），請用 `octolib::utils::path_to_scope(workdir)` 推導。這兩個函式讀取的是同一個 git remote，所以兩種鍵一定指向同一個專案。
- 如果沒有 `experimental.session`，就把對方視為沒有工作階段概念的用戶端（Claude Code 或其他宿主程式），並改用伺服器自己的根目錄。
- 如果你的工具清單會隨工作階段而不同（參數或允許的值因工作階段而異），請把 `tools/list` 的結果標記為 `cacheScope: private`。公開的清單會讓所有工作階段看到。
- 如果回應內容是相對於伺服器先前回傳的內容（例如 octofs 的差異檢視會回覆「unchanged since your last view」），請依 `session_id` 保存這份狀態，並在 `context_epoch` 改變時丟棄，因為模型可能已經不再持有那些內容。在沒有 `context_epoch` 的情況下（舊式連線或其他宿主程式），絕對不要以相對於先前結果的方式回答。

Octobrain（記憶範圍取自 `path_to_scope(workdir)`，並以私有工具清單列出該工作階段的儲存庫）、octofs（每個工作階段各有工作目錄和檢視快取）和 octocode（像 `mcp --auto` 那樣服務每個工作階段的目錄）都遵守這些規則。

### Elicitation

外部伺服器送出的 `elicitation/create`，由發出該工具呼叫的工作階段所屬的回答者來回答（`src/mcp/elicitation.rs`）。回答者因進入點和用戶端而異，所以每個進入點都要用 `set_answerer` 註冊自己的回答者。互動式 CLI 註冊 `Answerer::Terminal`（由 `src/session/chat/elicitation.rs` 在輸入框中提問）。WebSocket 伺服器的回答者則跟著輸出的擁有權走（`src/websocket/stream.rs` 中的 `SessionStream::set_owner`）：當擁有輸出的連線在 bind 時列出 `elicitation_v1`，就是 `Answerer::Client`，否則沒有回答者；而且一旦沒有存活的擁有者，該工作階段中尚未回答的問題就會結束。ACP 代理則在用戶端於 `initialize` 時宣告 `clientCapabilities.elicitation` 的情況下註冊 `Client`。交給 `Client` 的問題會以 `ServerMessage::Elicitation` 送到工作階段的通知頻道（ACP 會轉譯成自己的 `elicitation/create`），接著在待處理表中等待，透過 `resolve` 回答。`cleanup_session` 會以 `cancel` 結束該工作階段中尚未回答的問題；沒有回答者的工作階段則直接拒絕。

要把問題分派到正確的工作階段（`src/mcp/client.rs` 中的 `calls_awaiting_elicitation`），靠的是 `IN_FLIGHT_CALLS`，也就是以伺服器和請求 ID 為鍵、記錄進行中 `tools/call` 回合的登錄表：

- **2026-07-28 版伺服器**把問題當作呼叫本身的 `input_required` 回合回傳，因此問題會在該呼叫自己的任務和工作階段中回答（`fulfill_input_requests`）。這發生在兩個回合之間，此時沒有任何回合計時器在運作。
- **使用 Streamable HTTP 的舊版伺服器**會把問題推送到該呼叫的回應串流上，rmcp 會用該呼叫的請求 ID 標記它（`InboundStreamOrigin::OutboundRequest`）。
- **使用 stdio 的舊版伺服器**無法提供任何關聯資訊（SEP-2260 沒有定義傳輸欄位）。只有當這個伺服器上所有進行中的呼叫都屬於同一個工作階段時，才會分派問題，否則一律拒絕。

在 `with_non_interactive` 內發出的呼叫（分離執行的 MCP 任務）永遠不會向任何人提問。問題尚未回答時，該呼叫的 `awaiting_user` 計數器會暫停閒置期限和絕對上限。回合結束時，它的 `ended` token 會撤回問題，即使伺服器從未取消。能力宣告也遵循同一條規則：逐請求的能力宣告，只有在發出呼叫的工作階段有回答者時才提供 `elicitation`；代表整條共用連線的舊式握手，則在行程呼叫過 `accept_elicitations`（互動式 CLI、`octomind server`、`octomind acp`）時提供。舊式伺服器提供的是 2025-11-25 版協定。

## 另請參閱

- [架構](02-architecture.zh-tw.md)
- [從原始碼建置](01-building-from-source.zh-tw.md)
- [MCP 工具](../usage/07-mcp-tools.zh-tw.md)
- [本機工具](../usage/17-local-tools.zh-tw.md)
- [設定參考](../reference/03-config-reference.zh-tw.md)
