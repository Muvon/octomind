# 設定參考：Octomind 的 TOML 設定欄位與預設值

當你要編輯 Octomind 的 TOML 設定，或診斷載入錯誤時，請使用這份參考，裡面列出每個欄位和它的預設值。內容涵蓋隨附的完整範本、可選擇解析的欄位，以及模型、角色、工具和外掛的設定。

## 開始使用

```bash
octomind config
octomind config --show
octomind config --validate
```

在 macOS/Linux 上，預設路徑是 `~/.local/share/octomind/config/config.toml`，在 Windows 上是 `%LOCALAPPDATA%\octomind\config\config.toml`。路徑和憑證的覆寫方式請參閱[環境變數](04-environment-variables.zh-tw.md)。`--show` 只顯示部分設定，並不是完整的 TOML 傾印。即使只是執行檢視類指令，啟動時也可能建立或遷移設定。完整的起始檔案請使用 [default.toml](../../config-templates/default.toml)。

下面的表格依照範本的順序排列。「預設值」是指範本隨附的值，並不代表必填的鍵可以省略。範例只是片段，要合併到那份完整的檔案裡；請取代既有的表格，而不是宣告兩次。具名項目組成的陣列在覆寫某個名稱時，必須整個完整替換。

## 多檔案設定

Octomind 支援拆分的設定檔。設定目錄裡所有 `*.toml` 檔都會合併：

1. 先載入 `config.toml`
2. 其他 `*.toml` 檔依字母順序載入
3. 表格做深層合併；表格陣列串接；像 `allowed_tools` 這類純量陣列則整個取代
4. `name` 相同的陣列項目會去重（以最後一個項目整個為準，並不是逐欄位修補）
5. 純量值由後面的檔案覆蓋

這讓你可以依主題整理設定（例如 `mcp-github.toml`、`commands-custom.toml`）。

**特例：`mcp-*.toml` 覆寫檔**

符合 `mcp-*.toml` 樣式的檔案，會在所有其他 `*.toml` 檔**之後**才載入，不論它們的字母順序位置。這樣才能可靠地覆寫先前檔案（如 `mcp.toml`）定義的同名 MCP 伺服器。

如果沒有這個特殊處理，`mcp.toml` 在字典序上會排在 `mcp-github.toml` 之後，默默蓋掉任何伺服器覆寫。

模型可以呼叫的 `mcp` 工具裡的 `persist` 動作就使用這個機制：啟用時它寫入 `<config_dir>/mcp-<name>.toml`，並帶 `auto_bind = ["<role>"]`。持久化一個停用中的伺服器會省略 `auto_bind`，它仍然保有定義，但下次啟動不會自動啟用。

所選的 `OCTOMIND_CONFIG_PATH` 決定要合併的目錄，以及主要的遷移和儲存路徑；它並不會讓載入只限於單一檔案。字面上叫 `config.toml` 的檔案仍然排在最前面。一般的修改會存回載入的路徑；`config --upgrade` 和顯示的路徑標籤使用標準的 `<data>/config/config.toml`。如果沒有任何 TOML 檔，載入時會建立內嵌的預設設定。既有檔案必須合起來提供所有必填欄位，系統不會自動把它們疊在範本上。

如果要拆分設定，把下面內容放進 `config.toml` 旁邊的 `model-local.toml`：

```toml
[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## 根層設定

| 欄位 | 型別 | 預設值 | 說明 |
|-------|------|---------|-------------|
| `version` | u32 | `41` | 設定版本。請勿修改，用於自動升級。 |
| `log_level` | 字串 | `"info"` | 記錄詳細程度：`"none"`、`"info"`、`"debug"` |
| `default` | 字串 | `"assistant"` | 單獨執行 `run`、`acp`、`server` 時的預設代理。見下方說明。 |
| `sandbox` | 布林 | `false` | 限制 `run`、`acp`、`server` 的寫入；這些指令也接受 `--sandbox`。 |
| `telemetry` | 布林 | `true` | 用量遙測，除非你登入了 Octomind hub，否則是匿名的。每次執行可用 `OCTOMIND_TELEMETRY` 覆寫，而 `DO_NOT_TRACK=1` 優先於兩者。確切的欄位清單見[遙測](04-environment-variables.zh-tw.md#遙測)。 |
| `commit_attribution` | 字串 | `"Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"` | 代理在它撰寫的提交上附加的 Git 尾註，除非使用者另有關於署名的指示。`""` 表示不加尾註，也不給系統提示詞指示。 |

> **關於 `default` 的值**：`"assistant"` 是內建預設 tap `muvon/tap`（解析到 GitHub 儲存庫 `github.com/muvon/octomind-tap`）提供的 **tap 代理**，*不是*這個設定檔裡定義的角色。它是全域助理。名稱會先對照你本機的 `[[roles]]` 解析，所以和某個 tap 代理同名的本機角色優先；否則就啟動該名稱的 tap 代理。這個值是一個標籤：`<namespace>` 代表命名空間的基本代理，`<namespace>:<variant>` 代表私有 tap 的變體，而 `<namespace>:default` 就是基本代理。

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"
```

## 效能與上限

| 欄位 | 型別 | 預設值 | 說明 |
|-------|------|---------|-------------|
| `mcp_response_tokens_threshold` | usize | `20000` | MCP 回應 token 的硬上限。超過時截斷回應。也是 ACP 內嵌文字資源和檔案連結在每個提示詞共用的預算。`0` 表示無限制。 |
| `max_session_tokens_threshold` | usize | `300000` | 完整脈絡的安全上限，另外受模型視窗扣除輸出保留量限制。`0` 移除這個設定上限，但不移除模型本身的天花板。最大值 `2,000,000`；無法復原的溢出會在送出供應商請求前報錯。 |
| `cache_keepalive_enabled` | 布林 | `false` | 工作階段等待回覆或長時間執行工具時，用 ping 讓提示詞快取保持溫熱。間隔是最新快取標記 TTL 的 0.9 倍（5 分鐘對話快取就是 270 秒）。每次 ping 是一次快取預熱（`max_tokens: 0`，只讀快取、不輸出）。每次等待可送幾次 ping，是依模型定價和工作階段自己的等待經驗（回覆、背景工作和工具執行分開學習）計算的，上限是 `(cache_write − cache_read) / cache_read × tail share` 次 ping、在某一類累積三次等待量測前最多兩次，且不超過該類型看過的最長等待；已知的排程喚醒在負擔得起時會橋接。當下一個請求反正會壓縮或修剪對話時不送 ping，錯過快取或被限制速率的 ping 會停止保溫。`/info` 回報送出的 ping 次數、費用和最後一次預算。只有具保溫政策的供應商會被 ping；透過 `octohub:`（>= 0.16.3）時，hub 只預熱實際服務該對話、且供應商有政策的路線。 |

```toml
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false
```

## 使用者介面

| 欄位 | 型別 | 預設值 | 說明 |
|-------|------|---------|-------------|
| `enable_markdown_rendering` | 布林 | `true` | 以 markdown 呈現方式美化 AI 回應。 |
| `markdown_theme` | 字串 | `"default"` | 主題：`"default"`、`"dark"`、`"light"`、`"ocean"`、`"solarized"`、`"monokai"` |
| `max_session_spending_threshold` | f64 | `0.0` | 自上次接受的檢查點以來的美元花費；互動式 CLI 會詢問是否繼續，管線／ACP／WebSocket 則拒絕。`0.0` 表示無上限。 |
| `max_request_spending_threshold` | f64 | `0.0` | 單一請求花費上限，超過就停止執行。`0.0` 表示無上限。 |
| `max_identical_rounds` | usize | `10` | 失控工具迴圈的硬停止：當連續這麼多個工具回合都在重複自上次新結果以來已看過的呼叫和結果（重複上一回合，或在少數幾個之間循環），回合就以通知結束，不再發出模型請求。`0` 表示關閉。檔案中必填；第 32 版升級會加入它，沿用原本 `supervisor.max_identical_rounds` 的值。 |

```toml
enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
```

## 能力自動啟用

| 欄位 | 型別 | 預設值 | 說明 |
|---|---|---|---|
| `auto_capabilities` | 布林 | `true` | 依使用者訊息自動啟用能力。停用後需要手動呼叫 `capability(action="enable")`。 |

```toml
# Root keys must precede the first table header.
auto_capabilities = true
```

## `plugins`

外掛是參與代理迴圈的獨立程式。Octomind 在固定時點（工作階段開始、每個提示詞、工具呼叫前後、回合結束等）送事件給它，並套用它回覆的效果。這個清單是選填的；沒有或空白表示單純的代理迴圈。octomind 如何啟動和監督它們，請參閱[外掛](../usage/14-supervisor.zh-tw.md)。

隨附的 `config-templates/default.toml` 是 `plugins = []`。**全新**的設定（第一次執行或由 `octomind config` 建立）會列出一個項目 Besydr（寫成行內陣列，因為根層鍵必須放在第一個表格標頭之前）：

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

如果沒有安裝 `besydr`，octomind 會在第一次使用時從項目指定的已簽署版本下載，之後不會自動更新。如果不想使用，就在項目上設 `enabled = false` 或移除它。項目也可以寫成 `[[plugins]]` 表格，例如在拆分設定檔裡。

| 欄位 | 型別 | 預設值 | 說明 |
|---|---|---|---|
| `name` | 字串 | 必填 | 唯一名稱，用於通知和記錄。重複的名稱是驗證錯誤。 |
| `type` | 列舉 | 必填 | `"stdio"`（octomind 啟動程式並透過標準輸入輸出溝通）、`"socket"`（本機 unix socket，Windows 不支援）或 `"http"`（octomind 把每則訊息 post 到網址）。 |
| `command` | 字串 | 無 | 要啟動的程式。`stdio` 必填；`socket` 只有在 `path` 上沒有任何回應時才啟動它。 |
| `args` | 字串陣列 | `[]` | `command` 的參數。 |
| `path` | 字串 | 無 | socket 路徑。`socket` 必填。 |
| `url` | 字串 | 無 | 端點，以 `http://` 或 `https://` 開頭。`http` 必填。 |
| `headers` | 字串對應表 | `{}` | `http` 的額外請求標頭。值支援 `{{ENV:KEY}}`。 |
| `enabled` | 布林 | `true` | 設 `false` 可保留項目但不啟動外掛。 |
| `roles` | 字串陣列 | `[]` | 外掛適用的角色；空表示全部角色。項目要和執行中代理的標籤完全相符，或寫出命名空間，所以 `developer` 也涵蓋 `developer:acme`。 |
| `timeout_seconds` | u64 | 無 | octomind 在沒有收到外掛消息的情況下，等待單一事件回應的秒數上限，`1` 到 `3600`。外掛會替每個事件宣告時間（未宣告的事件和握手是 30 秒）；設定這個值時取較小者。 |
| `install_manifest` | 字串 | 無 | 已簽署發行清單的 `https://` 網址。當 `command` 未安裝時，octomind 從中下載本機適用的程式。僅限 `stdio` 和 `socket`；需要 `command` 和 `install_key`。 |
| `install_key` | 字串 | 無 | 清單必須用它簽署的 Ed25519 公鑰（32 位元組的 base64）。需要 `install_manifest`；兩者缺一即無效。 |

項目裡的未知鍵會被拒絕。當外掛無法啟動或沒有回應時，octomind 在沒有它的情況下繼續，並顯示通知；連續 3 個事件失敗或沒有回應後，它會把外掛暫停 30 秒再重試。每次重試失敗，暫停時間加倍，最長 10 分鐘（見[失敗處理](../integration/05-plugins.zh-tw.md#失敗)）。Besydr 自己的設定在 Besydr 的設定檔裡，不在這裡，見 [Besydr 的設定](https://besydr.com/docs/configuration)。

## `[model]`

完整的主要模型設定段落，也是繼承的基準。持久的角色和壓縮設定使用相同欄位；只改名稱的 tap 或工作流程覆寫會保留繼承的參數。

| 欄位 | 型別 | 預設值 | 說明 |
|-------|------|---------|-------------|
| `name` | 字串 | `"octohub:auto"` | 帶供應商前綴的模型識別名稱 |
| `reasoning_effort` | 列舉 | `"medium"` | `"none"`、`"low"`、`"medium"`、`"high"`、`"xhigh"` 或 `"max"`。`"none"` 要求不做推理，並在供應商有開關時關閉思考（Alibaba、DeepSeek、Z.AI、OpenRouter、OpenAI）；它是 `[compression.model]` 的預設值，因為那裡輸出的是摘要而不是決定 |
| `max_tokens` | u32 | `32768` | 最大輸出 token；`0` 使用供應商行為 |
| `max_retries` | u32 | `1` | 供應商重試次數 |
| `retry_timeout` | u64 | `30` | 指數退避的基準秒數 |
| `request_timeout_seconds` | u64 | `300` | 每次 HTTP/WebSocket 請求嘗試的總期限；`0` 停用 |
| `stream_timeout_seconds` | u64 | `0` | SSE/WebSocket 回應閒置上限；`0` 停用；永遠不會延長總期限 |
| `request_transport` | 列舉 | `"websocket"` | `"websocket"` 或 `"http"`。只適用於 `octohub:` 和 `chatgpt:` 模型，其他供應商忽略它。檔案中必填；v26 遷移以 `"websocket"` 加入它 |

`request_transport` 適用於每一個 `octohub:` 和 `chatgpt:` 模型呼叫，包括沿用它的壓縮呼叫。設 `request_transport = "http"` 可退出。WebSocket 錯誤不會默默改用 HTTP 或重播請求。函式庫從既有的 Octohub HTTP(S) 基礎網址推導 WebSocket 網址，保留私有主機和埠，不需要另外設定端點。

ChatGPT WebSocket 呼叫：每收到一個回應事件或 ping/pong 就重設閒置計時器；等待工作階段連線不會消耗它。連線建立有獨立的期限。

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
stream_timeout_seconds = 0
request_transport = "websocket"
```

## `[capabilities]`

能力名稱到供應商覆寫的對應表。tap 代理用它把特定能力導向不同供應商。

```toml
[capabilities]
codesearch = "octocode"  # uses capabilities/codesearch/octocode.toml
```

型別：字串對字串的對應表，預設 `{}`。每個鍵對應到 tap 的 `capabilities/` 目錄裡的一個供應商 TOML 檔。

## `[taps]`

字串對字串的對應表，預設 `{}`，把 tap 代理標籤對應到模型名稱。鍵是標籤（`"acme:reviewer"`）或命名空間（`"acme"`，涵蓋基本代理和每個沒有自己鍵的變體）；精確標籤優先於命名空間。它只改 `name`，其他參數在任何獨立角色覆寫之前都來自主要設定。

```toml
[taps]
"developer" = "ollama:glm-5.3"
"assistant" = "openai:gpt-5.6-luna"
```

**優先順序（高者優先）：** 明確的執行階段覆寫 > 作用中角色的 `[roles.model]` > tap 名稱對應 > `[model]`。

1. `--model` CLI 旗標（如果有）
2. 代理的角色或清單宣告的 `model`（以 `developer` 為例，就是清單的角色模型）
3. 主要 `[model]` 設定，當有相符的 tap 對應時，它的 `name` 會被取代

`[taps]` 只適用於 tap 代理。一般角色直接以 `[model]` 為基礎解析 `[roles.model]`。

## `[[roles]]`

定義自訂角色，用來覆寫或擴充 tap 提供的代理。

| 欄位 | 型別 | 必填 | 說明 |
|-------|------|----------|-------------|
| `name` | 字串 | 是 | 角色識別名稱（例如 `"developer"`、`"assistant"`） |
| `system` | 字串 | 是 | 系統提示詞。支援範本變數。 |
| `welcome` | 字串 | 是 | 工作階段開始時顯示的歡迎訊息。支援範本變數；不要橫幅就用 `""`。 |

隨附的角色項目如下；完整的預設 `system` 字串在連結的範本裡。這三個項目都沒有宣告模型覆寫。`system` 和 `welcome` 是必填字串，新角色沒有通用預設值。

| 名稱 | 預設系統用途 / 歡迎訊息 | 預設 `server_refs` | 預設 `allowed_tools` |
|---|---|---|---|
| `task_refiner` | 精煉使用者真正的請求；歡迎訊息 `""`。 | `[]` | `[]` |
| `task_researcher` | 蒐集聚焦的脈絡；歡迎訊息 `""`。 | `["filesystem"]` | `["view"]` |
| `reduce` | 保留架構性歷史；歡迎訊息 `""`。 | `[]` | `[]` |

### `[roles.model]`

角色的選填部分模型設定。省略的欄位一律沿用 `[model]` 的值。下面的範例只改名稱和推理強度。

### `[roles.mcp]`

角色的 MCP 設定。整個表格省略時清單為空；如果表格存在，兩個清單都是必填。隨附值因角色而異，如上表。

| 欄位 | 型別 | 預設值 | 說明 |
|-------|------|---------|-------------|
| `server_refs` | 字串陣列 | `[]` | 為此角色啟用的 MCP 伺服器名稱 |
| `allowed_tools` | 字串陣列 | `[]` | 工具存取樣式。空 = 所有工具。支援萬用字元：`"core:*"`、`"filesystem:view"` |

```toml
[[roles]]
name = "assistant"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Ready to code. Working in {{CWD}} (Role: {{ROLE}})"

[roles.model]
name = "openai:gpt-5.6-sol"
reasoning_effort = "high"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

## `[mcp]`

全域 MCP（Model Context Protocol）設定。

| 欄位 | 型別 | 預設值 | 說明 |
|-------|------|---------|-------------|
| `allowed_tools` | 字串陣列 | `[]` | 所有角色、以及你在工作階段中啟用的所有伺服器，其工具的外層上限；沒有任何允許工具的伺服器永遠不會啟動。空清單 = 不限制。 |
| `code_mode` | 布林 | `true` | 開啟：外部 MCP 工具（stdio/http）不以工具定義送給模型；內建 `code` 工具列出它們的簽章，模型從腳本呼叫它們，無論角色授予什麼，每個工作階段皆如此。關閉：每個工具以工具定義送出，沒有 `code` 工具。 |
| `async_yield_seconds` | 整數 | `0` | 對 MCP 伺服器、專案工具或 `code` 的呼叫最多執行幾秒，之後該回合就不等它先回覆。呼叫以工作階段工作的形式繼續，結束時結果送達模型。`0` = 關閉：呼叫會佔住回合直到返回，工作階段呼叫回傳的伺服器任務仍以背景工作執行。見[長時間執行的工具呼叫](../usage/07-mcp-tools.zh-tw.md#長時間執行的工具呼叫)。 |
| `async_max_wait_seconds` | 整數 | `600` | 單次 `wait` 呼叫最多等待進行中呼叫結果的秒數（1 到 86400）。只在 `async_yield_seconds` 不是 `0` 時讀取。 |

### `[[mcp.servers]]`

MCP 伺服器定義。支援三種類型：`builtin`、`http`、`stdio`。

**內建伺服器**（宣告在範本裡；透過角色參照或精確的 `auto_bind` 啟用，沒有外部行程）：

| 伺服器 | 工具 | 說明 |
|--------|-------|-------------|
| `core` | `recall`（啟用注意力或治理時） | 工作階段記憶取回；治理預設開啟 |
| `orchestration` | `tap`、`schedule`、`monitor` | 委派、排程訊息和事件串流監控 |
| `runtime` | `mcp`、`skill`、`capability` | 在工作階段中變更伺服器、技能和能力 |

> **`filesystem` 不在這裡宣告。** 它是由 octofs 支撐、透過 tap 能力提供的外部 `stdio` 伺服器。工具是否可用取決於已安裝的外部伺服器。`/mcp full` 顯示已安裝伺服器的權威結構描述。

### 共通伺服器欄位

| 欄位 | 型別 | 必填 | 說明 |
|-------|------|----------|-------------|
| `name` | 字串 | 是 | 唯一的伺服器識別名稱 |
| `type` | 字串 | 是 | `"builtin"`、`"http"` 或 `"stdio"` |
| `timeout_seconds` | u64 | 是 | 每個操作的逾時；工具呼叫的進度會重設這個閒置期限，在使用者回答 MCP 詢問時則暫停（範本：30） |
| `tools` | 字串陣列 | 是 | 工具過濾。空 = 所有工具。支援 `"github_*"` 這類萬用字元。 |
| `auto_bind` | 字串陣列 | 否；無 | 自動納入此伺服器的精確角色名稱。 |

### HTTP 伺服器欄位

| 欄位 | 型別 | 必填 | 說明 |
|-------|------|----------|-------------|
| `url` | 字串 | 是 | 伺服器端點網址 |
| `headers` | 字串對應表 | 否；`{}` | 每個請求送出的標頭。值支援 `{{ENV:KEY}}` 佔位符。設定了 `Authorization` 標頭會停用 OAuth 探索。 |

> **認證：** 使用持有人權杖或 API 金鑰時，請設定靜態的 `Authorization` 標頭。沒有設定時，Octomind 使用 MCP 授權探索（RFC 9728）、透過 CIMD/DCR 註冊，並用 PKCE 認證。

### Stdio 伺服器欄位

| 欄位 | 型別 | 必填 | 說明 |
|-------|------|----------|-------------|
| `command` | 字串 | 是 | 要執行的執行檔 |
| `args` | 字串陣列 | 是 | 指令參數；沒有就用 `[]` |
| `env` | 字串對應表 | 否；`{}` | 子行程環境項目；值支援 `{{ENV:KEY}}` 佔位符 |
| `cwd` | 字串 | 否；無 | 子行程工作目錄；省略時沿用 Octomind 的工作目錄（外掛可能設定自己的根目錄） |

範本宣告 `core`、`runtime` 和 `orchestration`，每個都是 `type = "builtin"`、`timeout_seconds = 30`、`tools = []`。HTTP／stdio 項目是註解掉的範例，不是作用中的預設值。逾時必須是 1–3600 秒。自動綁定的伺服器在合併後的角色裡也會得到 `server_refs`，受限制時還會得到 `server:*` 授權。`.agents/tools/` 裡的執行檔也會成為工具；你不需要為它們宣告伺服器。

```toml
[mcp]
allowed_tools = []
code_mode = true

[[mcp.servers]]
name = "search"
type = "http"
url = "http://localhost:9000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]

[[mcp.servers]]
name = "files"
type = "stdio"
command = "octofs"
args = []
env = { PROJECT_LABEL = "demo" }
cwd = "."
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

HTTP 範例需要你正在執行的端點和 `MY_MCP_TOKEN`；stdio 範例需要已安裝 `octofs`。在工作階段裡檢查實際啟用的範圍：

```text
/mcp full
```

## `[[hooks]]`

把收到的內容透過腳本處理、再把輸出注入工作階段的 Webhook HTTP 監聽器。

| 欄位 | 型別 | 預設值 | 說明 |
|-------|------|---------|-------------|
| `name` | 字串 | 必填 | 唯一的掛鉤識別名稱 |
| `bind` | 字串 | 必填 | HTTP 伺服器位址（例如 `"0.0.0.0:9876"`） |
| `script` | 字串 | 必填 | 可執行腳本路徑 |
| `timeout` | u64 | `30` | 腳本逾時秒數（1-3600） |

```toml
[[hooks]]
name = "github-push"
bind = "0.0.0.0:9876"
script = "/tmp/octomind-hook.sh"
timeout = 30
```

範本沒有啟用任何掛鉤。要試這個範例，請建立它的腳本、加上上面的 TOML，然後啟動並送出內容（最後一個指令在另一個終端機執行）：

```bash
printf '#!/bin/sh\ncat\n' > /tmp/octomind-hook.sh
chmod +x /tmp/octomind-hook.sh
echo "Wait for webhook messages" | octomind run --name hooks-demo --daemon --format jsonl --hook github-push
curl --data 'Summarize the current task status' http://127.0.0.1:9876/
```

## `[[commands]]`

用 `/run <name>` 觸發的自訂工作階段指令。每個項目透過 ACP 委派給一個角色，實際的模型、系統提示詞和 MCP 設定在 `[[roles]]`，不在這裡。`name` 是你在 `/run` 後面輸入的詞。欄位見下表，其中 `input_mode` / `output_mode` / `output_role` 是必填。

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

範本只隨附上面的 `reduce` 指令。請在既有工作階段裡執行它：

```text
/run reduce
```

> **多步驟 AI 工作流程**不再定義在這個設定裡。請使用外部 CLI：`octomind workflow <file.toml>`，見 [doc/usage/09-workflows.md](../usage/09-workflows.zh-tw.md)。

| 欄位 | 型別 | 預設值 | 說明 |
|-------|------|---------|-------------|
| `name` | 字串 | 必填 | 指令名稱，打在 `/run` 後面 |
| `description` | 字串 | 必填 | 給人看的說明（用於說明清單、MCP） |
| `command` | 字串 | 必填 | 要執行的 ACP 指令：`"octomind acp <role_name>"`（在工作階段行程內服務），或另一個在標準輸入輸出上說 ACP 的程式（以子行程啟動） |
| `workdir` | 字串 | `"."` | 工作目錄（相對於工作階段工作目錄）。唯一的選填欄位。 |
| `input_mode` | 字串 | **必填** | 輸入如何餵入：`"last"`、`"all"`、`"summary"` |
| `output_mode` | 字串 | **必填** | 輸出如何影響工作階段：`"none"`、`"append"`、`"replace"`、`"last"`、`"restart"` |
| `output_role` | 字串 | **必填** | 輸出訊息的角色：`"assistant"`、`"user"` |

> `input_mode`、`output_mode` 和 `output_role` **沒有預設值**，缺任何一個設定載入就會失敗。只有 `workdir` 是選填。

## 遷移舊版代理

第 36 版移除了內建的 `[[agents]]` 範例。自訂 ACP 指令和同步的工具回傳沒有自動的對應做法：保留它們的指令和工作目錄、遷移呼叫端，然後移除項目。系統不會自動加入任何 tap 權限。以角色為基礎的委派請參閱 [tap 角色](../use-cases/05-multi-agent-delegation.zh-tw.md)。

## `[[prompts]]`

可重複使用的提示詞範本，用 `/prompt <name>` 取用。

| 欄位 | 型別 | 必填 | 說明 |
|-------|------|----------|-------------|
| `name` | 字串 | 是 | 提示詞識別名稱 |
| `description` | 字串 | 否 | 顯示在 `/prompt` 清單的選填文字 |
| `prompt` | 字串 | 是 | 注入工作階段的提示詞文字 |

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""
```

範本隨附 `review`、`explain`、`optimize`、`test` 和 `debug`，各自的說明和提示詞文字在 [default.toml](../../config-templates/default.toml)。`name` 和 `prompt` 沒有通用預設值；省略 `description` 就是沒有。文字原封不動注入，不做變數替換。

```text
/prompt review
```

## `[skills]`

自動技能啟用與驗證。

| 欄位 | 型別 | 預設值 | 說明 |
|-------|------|---------|-------------|
| `auto_activation` | 布林 | `true` | 啟用宣告式規則啟用（每則使用者訊息都檢查） |
| `activation_advice` | 布林 | `true` | 當沒有技能被啟用、且模型能使用 `skill` 工具時，建議相關技能 |
| `auto_validation` | 布林 | `false` | 在助理回合結束時執行驗證腳本 |
| `activation_timeout` | u64 | `3` | 保留欄位。規則在行程內評估（不需逾時） |
| `validation_timeout` | u64 | `60` | 每個驗證腳本的秒數。`0` = 無限制 |
| `max_retries` | u32 | `3` | 每個技能放棄前的最多驗證重試次數 |

```toml
[skills]
auto_activation = true
activation_advice = true
auto_validation = false
activation_timeout = 3
validation_timeout = 60
max_retries = 3
```

> **`auto_validation` 的範圍：** 這個旗標只控制 `SKILL.md` 裡宣告的 `validate` 腳本。它**不**控制 `.agents/guardrails.toml` 裡另一套防護規則 `[[validator]]` 系統——那些回合結束驗證器無論這個設定如何都會執行。

## `[timing]`

`/report` 裡人力時間和精力估計的個人校準值。預設值是起始猜測；模型、來源和校準步驟見[人力時間與精力](../usage/05-sessions.zh-tw.md#人的時間與精力)。閱讀、審查和打字速度以及旗標門檻是 [timing.rs](../../src/session/timing.rs) 裡固定的研究值，不是設定。

| 欄位 | 型別 | 預設值 | 說明 |
|-------|------|---------|-------------|
| `think_overhead_min` | f64 | `1.5` | 加到每個回合閱讀加打字估計上的思考時間，分鐘 |
| `deliberation_factor` | f64 | `2.0` | 輸入前活動時間的上限，以回合估計的倍數表示 |
| `attention_window_min` | f64 | `30.0` | 你最後一次輸入後，代理執行可計入等待時間的分鐘數 |
| `review_weight` | f64 | `2.0` | 閱讀程式碼每分鐘的精力，相對於對話、寫規格和行為檢查（權重 1） |
| `wait_weight` | f64 | `0.25` | 有人看顧的等待每分鐘的精力 |
| `switch_cost_dhe` | f64 | `0.05` | 平行工作階段之間切換一次的精力成本，DHE |

```toml
[timing]
think_overhead_min = 1.5
deliberation_factor = 2.0
attention_window_min = 30.0
review_weight = 2.0
wait_weight = 0.25
switch_cost_dhe = 0.05
```

結構版本 20 之前的設定在升級時會得到這個區段；已經存在的值保留。

## `[compression]`

自動脈絡壓縮系統。

| 欄位 | 型別 | 預設值 | 說明 |
|-------|------|---------|-------------|
| `knowledge_retention` | usize | `25` | 跨多次壓縮保留的關鍵知識條目上限 |
| `analysis_findings_max_tokens` | usize | `6000` | 保留分析發現的硬性 token 預算；`0` 停用保留 |
| `threshold` | usize | `120000` | 自動壓縮的基準觸發 token 數；`0` 停用自動檢查，`/done` 仍可強制壓縮 |
| `idle` | 布林 | `true` | 當你在供應商的提示詞快取過期後才送出訊息時，如果成本試算顯示能省錢，就先壓縮 |
| `plan` | 布林 | `true` | 當外掛確認一項任務完成、且還有下一項計畫任務時，在一般成本和安全檢查下考慮提早摺疊一次 |

觸發點會在長回合內自適應：每次壓縮都讓它呈幾何成長，上限在可用天花板之下，你的下一則訊息會重設它。因此壓縮可能超過 `threshold` 才發生。

> **深度是計算出來的，不是設定的。** 當壓縮具備資格時，每次壓多深是依量測到的工作階段成長率和脈絡天花板（`max_session_tokens_threshold`，見效能與上限，和模型可用視窗兩者較低者）逐次推導。推導出的比率一定落在 [2.0, 16.0]。

### `[compression.attention]`

壓縮周邊的選用 PACT 風格紀錄管理：記錄每一項證據的來源，並保護目前任務的狀態。

| 欄位 | 型別 | 預設值 | 說明 |
|-------|------|---------|-------------|
| `enabled` | 布林 | `false` | 啟用帶出處標記的因果證據選取與呈現 |
| `validator` | 布林 | `true` | 拒絕摺疊單元出處無效的選擇性壓縮 |
| `telemetry` | 布林 | `true` | 在無損封存旁保存不含內容的壓縮決策紀錄 |

### `[compression.attention.governance]`

| 欄位 | 型別 | 預設值 | 說明 |
|---|---|---|---|
| `enabled` | 布林 | `true` | 在壓縮前後保留由執行環境掌管的任務固定項和作用中前緣。 |
| `verify_hash` | 布林 | `true` | 提交壓縮前檢查治理雜湊。 |

```toml
[compression.attention]
enabled = false
validator = true
telemetry = true

[compression.attention.governance]
enabled = true
verify_hash = true
```

`[compression]` 的純量鍵要放在巢狀的 `[compression.attention]` 和 `[compression.model]` 標頭之前；TOML 會把後面的純量歸給最近的巢狀表格。

### `[compression.model]`

用於壓縮決策和摘要產生的模型。

| 欄位 | 型別 | 預設值 | 說明 |
|-------|------|---------|-------------|
| `name` | 字串 | `"octohub:auto"` | 壓縮模型名稱 |
| `reasoning_effort` | 列舉 | `"none"` | 思考強度覆寫；壓縮產生的是摘要而不是決定，所以隨附預設在支援時停用推理 |
| `max_tokens` | u32 | `32000` | 決策加摘要的最大 token |
| `max_retries` | u32 | `1` | 重試次數 |
| `retry_timeout` | u64 | `30` | 重試退避基準（秒） |
| `request_timeout_seconds` | u64 | `300` | 每次 HTTP/WebSocket 請求嘗試的總期限；`0` 停用 |
| `stream_timeout_seconds` | u64 | `0` | SSE/WebSocket 回應閒置上限；`0` 停用；永遠不延長總期限 |
| `request_transport` | 列舉 | `"websocket"` | `"websocket"` 或 `"http"`（僅 octohub 和 chatgpt） |

```toml
[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
idle = true
plan = true

[compression.model]
name = "octohub:auto"
reasoning_effort = "none"
max_tokens = 32000
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

## 會解析但作用中範本沒有的欄位

下列欄位 Octomind 也會讀取，雖然範本沒有設定它們。`role_map`、`runtime_output_mode`、`working_directory` 和 `config_path` 則由 Octomind 在執行時自行填入；你無法在 TOML 裡設定它們。

| 路徑 | 型別 | 省略時行為 | 意義 |
|---|---|---|---|
| 根層 `system` | 選填字串 | 無 | 舊版序列化提示詞；工作階段提示詞仍來自角色。只在範本註解提及；請放在任何表格之前。 |
| `roles.model` | 部分設定或模型字串 | 沿用主要設定 | 接受所有 `[model]` 欄位；範本角色省略它。 |
| `mcp.servers.auto_bind` | 選填字串陣列 | 不自動綁定 | 精確比對的角色/標籤啟用。 |
| Stdio `mcp.servers.env` | 字串對應表 | `{}` | 子行程環境覆寫。 |
| Stdio `mcp.servers.cwd` | 選填字串 | 沿用工作目錄 | 子行程目錄。 |
| `commands.workdir` | 字串 | `"."` | 相對於工作階段工作目錄的執行目錄。 |
| 舊版 `compression.decision` | 部分設定 | 只有缺少 `compression.model` 時使用 | 載入正規化把它對應到 `[compression.model]`；巢狀的 `model` 字串變成 `name`。 |
| 根層/角色上的舊版扁平模型欄位 | 型別同 `[model]` | 填補巢狀設定的缺口 | `reasoning_effort`、`max_tokens`、`max_retries`、`retry_timeout`、`request_timeout_seconds`、`stream_timeout_seconds`、`request_transport`。 |
| `registry.cache_ttl_hours` | u64 | `24` | 清單重新整理間隔，見下文。 |
| `registry.tap`、`registry.ref` | 字串 | 必填；由範本設定 | 內建 tap 和要提供的版本，見下文。 |

根層 `model` 字串和歷史上的扁平模型參數是遷移與正規化的輸入，不是第 12 版的輸出格式，請使用 `[model]`。`src/config/providers.rs` 裡的相容型別 `ProvidersConfig`／`OpenRouterConfig` 不是載入後 `Config` 的欄位，它們不會啟用 TOML 憑證儲存。

`temperature`、`top_p` 和 `top_k` 自設定第 34 版起棄用。載入時會忽略並回報為已棄用；`octomind config --upgrade` 會移除它們，之後的版本會正式移除。

## `[registry]`

控制從 tap 取得的代理清單快取。登錄來源本身用 `octomind tap <user/repo> [path]` 和 `octomind untap <user/repo>` 管理。

| 欄位 | 型別 | 預設值 | 說明 |
|-------|------|---------|-------------|
| `cache_ttl_hours` | u64 | `24` | 取得的 tap 清單快取多久才重新檢查。 |
| `tap` | 字串 | 無；必填，範本設為 `"muvon/tap"` | 內建 tap，`user/repo` 格式。永遠載入，排在你用 `octomind tap` 新增的 tap 之後，不能用該指令新增或移除。 |
| `ref` | 字串 | 無；必填，由設定範本設定 | 要提供的內建 tap 分支、標籤或提交。你自己新增的 tap 跟隨各自的預設分支。兩個鍵 Octomind 都沒有內建備援，由設定升級寫入。 |

取得的清單快取在 `<data>/agents/<tag>.<source>.toml`，變體標籤的 `:` 寫成 `_`；`<source>` 是 tap，內建 tap 還包含 `ref`。快取清單會立即提供。超過 TTL 之後，Octomind 仍然使用快取副本，並在背景抓取最新版本。登錄行為見 [Tap 系統](../integration/04-tap-system.zh-tw.md)。

```toml
[registry]
cache_ttl_hours = 24
tap = "muvon/tap"
ref = "<branch|tag|commit>"
```

## 防護規則（`.agents/guardrails.toml`）

這是另一個專案檔案，由 `src/config/guardrails.rs` 解析；這些鍵都不屬於主設定。每個表格是選填陣列，預設為空。完整的操作指南和腳本範例在[防護規則](../usage/18-guardrails.zh-tw.md)。

| 表格 | 必填鍵（字串） | 選填鍵（型別；預設值） | 意義 |
|---|---|---|---|
| `[[pipe]]` | `name`、`command` | `match`（正規表示式字串；無）、`when`（`first`/`any`；`any`）、`roles`（字串陣列；`[]`） | 在模型之前轉換輸入。 |
| `[[guard]]` | `match`、`message` | `has`（字串或字串陣列；`[]`）、`when`（字串陣列；`[]`） | 依能力/歷史條件拒絕符合的工具呼叫。 |
| `[[hook]]` | `script` | `match`（目標字串；無）、`result`（正規表示式字串；無）、`on`（`success`/`error`/`any`；`any`） | 處理工具結果。 |
| `[[validator]]` | `name`、`script` | `match`（最終訊息正規表示式；無）、`when`（字串陣列；`[]`）、`roles`（字串陣列；`[]`） | 驗證助理回合。 |

guard／validator 的 `when` 條件用 `+target`（用過）或 `-target`（沒用過）。這裡的角色過濾要和執行中代理的標籤完全相符，或寫出命名空間（`developer` 涵蓋 `developer:acme`）。主設定的 MCP `auto_bind` 仍然只做精確比對。專案的 `[[hook]]` 和主設定的 HTTP 監聽器 `[[hooks]]` 是不同的東西。

```toml
# .agents/guardrails.toml
[[guard]]
match = 'shell(command=^rm\s+-rf)'
message = "Recursive force deletion is blocked in this project."
```

## 範本變數

下列變數在展開提示詞時代入角色的 `system` 和 `welcome` 欄位：

| 變數 | 說明 |
|----------|-------------|
| `{{CWD}}` | 目前工作目錄 |
| `{{ROLE}}` | 作用中角色名稱 |
| `{{DATE}}` | 目前日期 |
| `{{SHELL}}` | 使用者的 shell |
| `{{OS}}` | 作業系統 |
| `{{BINARIES}}` | 可用的二進位工具 |
| `{{GIT_STATUS}}` | Git 儲存庫狀態 |
| `{{GIT_TREE}}` | 專案檔案樹 |
| `{{README}}` | 專案根目錄 README.md 的內容 |
| `{{CONTEXT}}` | 專案脈絡包（README、Git 狀態、受追蹤檔案樹） |
| `{{SYSTEM}}` | 目前系統資訊（shell、OS、工作目錄、執行檔） |

> **這裡不會代入 `{{HOME}}`。** 它只由 `octomind vars` 指令列表解析，不在 `system`／`welcome` 提示詞裡解析。在角色提示詞裡使用 `{{HOME}}` 會保留字面文字，請改用絕對路徑或 `{{CWD}}`。

```bash
octomind vars --preview
```

```toml
[[roles]]
name = "brief"
system = "Answer briefly. Working directory: {{CWD}}. Role: {{ROLE}}."
welcome = "Ready in {{CWD}}"

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind run brief
```

## 常見問題

- **為什麼覆寫後欄位不見了？** 同名的陣列項目會取代整個先前項目。修改前先複製完整的角色、伺服器或指令；像 `[model]` 這樣的純量表格則做深層合併。
- **為什麼少了某個工具？** 檢查角色的 `server_refs`、精確的 `auto_bind` 標籤、伺服器的 `tools` 和角色的 `allowed_tools`，再查看 `/mcp full`。範本裡的角色參照並不會安裝外部伺服器。
- **為什麼某個壓縮設定被忽略？** 根層壓縮鍵必須在巢狀表格標頭之前。請使用 `[compression.model]`；`[compression.decision]` 只是缺少目前表格時的舊版載入別名。
- **為什麼簡短的設定驗證不過？** 既有設定是嚴格的，不是疊在內建預設值上的稀疏覆蓋。請從完整範本開始，需要時再拆分。

## 原始碼地圖

預設值和長提示詞字串：[default.toml](../../config-templates/default.toml)。載入與合併：[loading.rs](../../src/config/loading.rs)、[merge.rs](../../src/config/merge.rs)。結構定義：[config/mod.rs](../../src/config/mod.rs)、[model.rs](../../src/config/model.rs)、[roles.rs](../../src/config/roles.rs)、[mcp.rs](../../src/config/mcp.rs)、[plugins.rs](../../src/config/plugins.rs)、[layer_trait.rs](../../src/session/layers/layer_trait.rs)。

## 另請參閱

- [CLI 參考](01-cli-reference.zh-tw.md)
- [工作階段指令](02-session-commands.zh-tw.md)
- [環境變數](04-environment-variables.zh-tw.md)
- [設定指南](../usage/03-configuration.zh-tw.md)
