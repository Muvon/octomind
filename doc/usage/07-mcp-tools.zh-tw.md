# MCP 工具參考：把 MCP 伺服器加進你的 CLI 代理

用這份參考把 MCP 伺服器加進 Octomind 這個 MCP 用戶端，並檢視你的 CLI 代理工作階段有哪些可用工具。內容涵蓋內建控制項、tap 能力、外部 MCP 伺服器和專案本機工具。

## 開始使用

先開一個工作階段，再檢視它實際提供的工具範圍：

```bash
octomind run
```

```text
/mcp list
/mcp full
```

`/mcp full` 會顯示你啟用的伺服器所公告的結構描述。下面的 JSON 範例是所指 MCP 工具的參數，並不是斜線指令；如果列出好幾個物件，就每個物件各呼叫一次工具。

## 架構

Octomind 隨附三個內建 MCP 伺服器（`core`、`orchestration`、`runtime`），另外還有一個為專案腳本自動探索的 `local` 伺服器：

| 伺服器 | 類型 | 說明 |
|--------|------|-------------|
| `core` | 內建 | 工作階段記憶取回（啟用注意力或治理時的 `recall`、由 `tap` 啟動的代理中的 `context`）以及 `code`（呼叫外部工具的腳本，見[下文](#從腳本呼叫外部工具code-工具)） |
| `orchestration` | 內建 | 委派（`tap`）、排程訊息和工具呼叫（`schedule`）以及事件串流（`monitor`） |
| `runtime` | 內建 | 變更執行中的工作階段：新增 MCP 伺服器（`mcp`）、載入技能（`skill`）、啟用能力（`capability`） |
| `local` | 內建 | 從 `<workdir>/.agents/tools/` 自動探索的專案本機 shebang 腳本工具。見[本機工具](17-local-tools.zh-tw.md)。 |

檔案系統工具來自 `octofs` 之類的外部伺服器，Octomind 並沒有實作它們。要啟用它們，請使用已安裝的能力（來自 tap、打包成具名組合的一組 MCP 伺服器），或自己設定伺服器。

規劃是由外掛（已安裝並啟用時就是 Besydr）完成的，而不是由 MCP 工具完成。Octomind 保存外掛寫入的計畫狀態，並用 `/plan` 顯示。見 [Besydr 外掛](14-supervisor.zh-tw.md)。

其他伺服器可以透過 `[[mcp.servers]]` 設定以 `http` 或 `stdio` 類型加入。

## 設定外部 MCP 伺服器

### 新增 HTTP 伺服器

把端點換成你的伺服器網址，並在啟動 Octomind 之前把 `CUSTOM_API_TOKEN` 設成它核發的權杖。加上 `auto_bind` 或在你的角色裡參照這個伺服器，它才會顯示出來。

```toml
[[mcp.servers]]
name = "custom_api"
type = "http"
url = "https://api.example.com/mcp"
headers = { Authorization = "Bearer {{ENV:CUSTOM_API_TOKEN}}" }  # optional
timeout_seconds = 30
tools = []
```

`headers` 會隨每個請求送出。值可以使用 `{{ENV:KEY}}` 佔位符；如果伺服器的佔位符參照到未設定或空的環境變數，就無法連線，並記錄成啟動錯誤。當設定了 `Authorization` 標頭時會原樣使用，該伺服器的 OAuth 探索也會停用；沒有設定時，Octomind 執行 MCP 授權探索（RFC 9728），並在伺服器要求時嘗試 OAuth 認證。

啟動前，在環境裡設定你的伺服器核發的權杖：

```bash
export CUSTOM_API_TOKEN='token-issued-by-your-server'
octomind run
```

### 新增 Stdio 伺服器

這個範例需要已經安裝你的 Python MCP 模組 `my_mcp_server`。`env` 把值傳給子行程，`cwd` 設定它的工作目錄。請把這些和部署環境有關的值換成你自己的伺服器設定。

```toml
[[mcp.servers]]
name = "custom_tools"
type = "stdio"
command = "python"
args = ["-m", "my_mcp_server"]
env = { API_TOKEN = "{{ENV:CUSTOM_API_TOKEN}}" }
cwd = "."
timeout_seconds = 30
tools = []
```

對工具呼叫來說，`timeout_seconds` 是閒置期限，而不是總執行時間上限：每一則 MCP 進度通知都會重設它。呼叫仍然受這個值 20 倍的絕對上限限制。當你在回答伺服器針對該呼叫提出的問題時（見[伺服器提問](#伺服器提問elicitation)），兩個期限都會暫停：問題關閉後閒置期限重新起算，絕對上限則往後延問題開啟的時間。逾時之後，是否完成、有沒有產生副作用都可能無法得知，所以重試前請先檢查狀態；對本來就耗時很長的工作，請優先選擇範圍較小的操作、背景或監控流程，或 MCP 任務。

### 伺服器提問（elicitation）

MCP 伺服器可以在工具呼叫中途向你要求輸入：確認一筆退款、挑選環境、補上缺少的細節，或開啟登入頁面。這就是 MCP elicitation。只要有人在場，Octomind 就會回應它：

| 工作階段的執行位置 | 你怎麼回答 |
|---|---|
| 互動式 CLI（`octomind run`） | 終端機裡的提示：每個欄位一行並做型別檢查，然後問 `Send? [Y/n]`。Ctrl+C 取消。網址類問題會顯示完整網址和網域，你確認之後才開啟。 |
| WebSocket 用戶端（`octomind server`） | 當用戶端以 `elicitation_v1` 能力綁定時，會收到一個 `elicitation` 框架並回答它（[WebSocket 伺服器](../integration/01-websocket-server.zh-tw.md)）。 |
| ACP 用戶端（`octomind acp`） | 當用戶端公告了 `clientCapabilities.elicitation` 時，以 ACP `elicitation/create` 轉送（[ACP 通訊協定](../integration/02-acp-protocol.zh-tw.md)）。 |

當沒有人能回答時，問題會**直接拒絕**，不詢問任何人：例如管線輸入和 `--format` 執行、子代理和背景任務、沒有選擇加入的用戶端，以及 Octomind 無法歸屬到單一工作階段的呼叫（見下文）。你的回答（接受並附上值、拒絕或取消）會原封不動地傳回伺服器。開啟中的問題在工具呼叫結束、工作階段關閉，或回答它的 WebSocket 用戶端中斷連線而沒有其他用戶端接手時，以 `cancel` 結束。

使用 MCP 2026-07-28 的伺服器把問題放在工具呼叫結果裡回傳，所以一定會送到正確的工作階段。舊版伺服器在呼叫執行期間推送它：透過 HTTP 時帶著所屬呼叫，但透過 stdio 時沒有，所以當多個工作階段的工具呼叫同時在等同一個 stdio 伺服器時（服務多個用戶端的常駐程式），問題會被拒絕而不是用猜的。Octomind 對舊版伺服器提供通訊協定 2025-11-25，也就是第一個支援網址類問題的版本。

### 自動綁定到角色

請使用精確的角色標籤。下面的範例會為列出的任一角色啟用這個伺服器：

```toml
[[mcp.servers]]
name = "my_server"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = []
auto_bind = ["developer", "assistant"]
```

### 工具過濾

請使用你伺服器公告的名稱；下面的 `search` 和 `get_record` 是示範用的伺服器專屬名稱。

```toml
# Only expose specific tools
[[mcp.servers]]
name = "local_api"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = ["search", "get_record"]

# Alternative wildcard filter: tools = ["get_*"]
```

### 覆寫檔（mcp-*.toml）

名為 `mcp-*.toml` 的檔案有特殊的載入順序：不論字母順序，它們會在所有其他 `*.toml` 檔**之後**載入。這樣才能可靠地覆寫同名伺服器。

**使用情境：持久化動態伺服器**

當你使用 `mcp(action="persist", name="my_server")` 時，Octomind 會寫出：

- 檔案：`<config_dir>/mcp-my_server.toml`
- 內容：完整的伺服器設定；啟用中的伺服器帶有 `auto_bind = ["<current_role>"]`，停用中的伺服器則清除它

下次啟動時，這個檔案在所有其他設定檔之後載入，因此它會：

1. 覆寫任何名為 `my_server` 的既有伺服器（同名項目以最後者為準）
2. 如果持久化時伺服器是啟用的，就自動綁定到做持久化的那個角色

**持久化覆寫檔範例：**

```toml
[[mcp.servers]]
name = "my_server"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

下次啟動時，這個伺服器會自動供 `developer` tap 代理使用。

## Core 伺服器工具

### 由外掛做規劃

沒有模型可呼叫的 `plan` MCP 工具。聚焦的任務直接執行。計畫來自 Besydr 之類的外掛，它會修改 octomind 為工作階段保存的計畫。用下面的工作階段指令查看目前的核對清單：

```text
/plan
```

### `recall`：取回封存的壓縮區塊

只有在啟用壓縮注意力或治理層時才會公告 `recall`。它接受 `ids`，也就是一或兩個工作階段代號組成的陣列，例如被壓縮的 `<folded_state>` 單元所引用的 `block17`（或舊版的 `b:<hex>` ID），在目前工作階段的封存中查找它們，並回傳角色標籤和原始文字（前後空白已修剪）。未知 ID 和沒有封存的工作階段會回傳錯誤；要取回更多就再呼叫一次。把你摘要裡的實際 ID 複製到下面的內容：

```json
{"ids": ["block17"]}
```

顯示的 ID 只是示意格式，必須換成你自己工作階段裡引用的區塊 ID。

## Orchestration 伺服器工具

### `context`：搜尋委派背後的對話

同一工作區中由 `tap run` 啟動的代理，可以搜尋它上層代理看過的內容：你先前做出的決定、助理的討論內容，以及選定的佐證資料。呼叫時傳入 `query`，另外可以選填 `scope`（`ancestors`、`parent` 或 `root`）和 `limit`（預設 5，上限 12）。每筆結果包含來源標籤、上層工作階段的深度、參照和精確摘錄。在把空白結果當成定論之前，請先查看字面比對和語意比對的涵蓋範圍旗標。

搜尋只看得到每個上層對話到它分派這次執行那一刻為止的內容。續接執行時，這個截止點維持不變。如果要給執行中的代理新指示，請使用 `tap send`。如果要從目前的工作階段取回封存內容的原文，請使用 `recall` 並帶上壓縮區塊 ID。

如果父工作階段取消並移除了一個回合，祖先搜尋會排除它，包括已經授予的存取權。

### `tap` 工具：執行 Tap 裡的代理

把工作委派給透過 tap 安裝的代理（例如 `developer`）。每個代理帶著自己的系統提示詞、模型偏好和 MCP 工具組。用 `tap` 交出一項聚焦的任務、監看執行中的項目、停止一次執行。執行環境把提示詞比對到某個代理，呼叫者也可以用 `role` 指定。

宣告了 `orchestration` 能力的代理也可以啟動自己的副本：`role` 設成自己的名稱，或在接觸不到其他代理時省略 `role`。每個副本是同一代理的全新工作階段，不記得呼叫者的對話。多個可寫副本可以同時處理獨立的部分，各自處理自己的檔案。副本不能再啟動副本，它的 `run` 會回傳錯誤，要它自己完成那一部分。

**參數：**

| 參數 | 型別／要求 | 意義 |
|-----------|--------------------|---------|
| `action` | 字串，必填 | `run`、`create`、`persist`、`unpersist`、`list`、`stop`、`send`、`capability`、`workflow` |
| `prompt` | 字串 | `run` 的任務（執行環境把它比對到代理）、`send` 的使用者訊息，或 `capability` 的能力意圖。這些動作必填。 |
| `role` | 字串 | 新的 `run` 不做比對、直接啟動的代理：呼叫者可接觸代理中的代理名稱（`developer`）。選填。用 `session` 續接時忽略。`persist` 和 `unpersist` 時是 `create` 回傳的標籤。 |
| `readonly` | 布林 | 搭配 `run`，`true` 讓子代理在唯讀工作階段啟動：只提供且只能執行 MCP `readOnlyHint` 註記為 true 的工具，因此子代理沒有 shell、也不能委派。選填，預設 `false`。執行會保持啟動時的模式：對以可寫方式啟動的執行同時給 `true` 和 `session` 是錯誤。 |
| `session` | 字串 | 執行 ID（例如 `tap-developer-red-door`）。`stop` 和 `send` 必填。`run` 提供它則是續接既有執行，而不是開新的。 |
| `workdir` | 字串 | 角色運作的工作目錄。選填，預設為父工作階段目前的 cwd。 |
| `name` | 字串 | `create` 的角色名稱（小寫短代號）；`workflow` 的工作流程名稱。 |
| `description`、`system` | 字串 | `create` 必填：一行描述和系統提示詞。 |
| `model` | 字串 | 選填。`create` 時設定角色預設模型，省略則沿用設定的模型。`run` 時覆寫新的或續接子工作階段的模型而不改角色；續接時省略就保留工作階段儲存的模型。 |
| `effort` | 字串 | 選填，僅限 `run`：`none`、`low`、`medium`、`high`、`xhigh` 或 `max`。覆寫新的或續接子工作階段的推理強度。省略則用角色設定的強度；續接的執行保持啟動時的強度。 |
| `tools` | 字串陣列 | `create` 的選填工具名稱。省略 `tools` 表示沒有工具。每個名稱必須是建立者現在能呼叫的工具；orchestration、runtime 和 local 伺服器的工具，以及 `code`、`search_tools`、`context`，無法授予。 |
| `input` | 字串 | `workflow` 的輸入文字（有 `name` 時必填）。 |

| 動作 | 說明 |
|--------|-------------|
| `create` | 為目前的工作階段定義一個私有的專家代理，並回傳它的標籤 `<namespace>:<name>`。基本 tap 角色會在自己的命名空間中建立；本機設定中的角色則在 `personal` 命名空間中建立。變體、副本和唯讀執行不能建立、儲存或刪除角色。在同一個工作階段中再次建立同名角色，會取代原本的定義。 |
| `persist` | 把本工作階段建立的角色存到個人 tap，不需核准提示（和 `mcp persist` 相同）。把 `create` 回傳的標籤當作 `role` 傳入。再次儲存會覆蓋先前的。之後的工作階段找得到儲存的角色：`run` 可以比對它、`role` 可以指名它。如果另一個 tap 提供該標籤、標籤是別名，或個人 tap 裡有你手動放的同名檔案，就會拒絕。 |
| `unpersist` | 從個人 tap 刪除用 `persist` 儲存的角色。把標籤當 `role` 傳入。只能刪呼叫者自己命名空間的角色；手動放的檔案不會動。 |
| `run` | 把 `prompt` 比對到代理並在背景啟動（或透過 `session` 續接執行，沿用原角色不做比對）。帶 `role` 時不比對直接啟動。立即回傳 `{id, role, title, workdir, message}`，回覆稍後注入。如果沒有相符的代理，不啟動任何東西，回傳列出最接近代理的錯誤。見[代理比對](#代理比對)。續接仍在執行上一回合的執行會以忙碌錯誤拒絕，執行中要追加請用 `send` 排入。 |
| `send` | 為本工作階段擁有的執行中代理排入一則使用者提示詞。立即返回；子代理依序在後續回合處理，保留對話和目前工作。需要非空的 `session` 和 `prompt`。已結束的執行要用 `run` 續接；工作流程不接受提示詞。佇列已滿或執行正在關閉輸入會回傳錯誤。 |
| `list` | 列出本工作階段的每一次執行，包括 ID、角色、工作目錄、狀態（`running`／`done`／`failed`／`cancelled`）和開始時間。 |
| `stop` | 依 ID 取消執行中的角色。該次執行會在下一個檢查點停止。 |
| `capability` | 啟用符合提示詞的能力（工具組合），就像你自己的訊息會自動觸發一樣。 |
| `workflow` | 把已安裝的 tap 工作流程（`name` + `input`）當背景執行；最後步驟的輸出稍後注入。不帶 `name` 時列出已安裝工作流程。用回傳的 ID 執行 `stop` 可取消。 |

```jsonl
{"action": "run", "prompt": "Review src/main.rs and report concrete bugs."}
{"action": "run", "prompt": "Audit this auth module", "role": "developer"}
{"action": "list"}
{"action": "send", "session": "tap-developer-red-door", "prompt": "Also check cancellation before you finish."}
{"action": "stop", "session": "tap-developer-red-door"}
{"action": "run", "session": "tap-developer-red-door", "prompt": "Check the error handling too."}
```

請把範例工作階段 ID 換成 `run` 或 `list` 回傳的 ID。

#### 代理比對

候選者是呼叫者可接觸的代理。具有 `orchestration` 能力的基本代理可接觸自己命名空間的變體。它的 `# Uses:` 標頭用來增加代理：以逗號分隔的 `<namespace>`、`<namespace>:<variant>`，或代表所有其他代理（含變體）的 `*`。這個標頭只在基本代理上讀取；變體只能接觸自己的副本。帶標頭的代理要宣告 `orchestration` 能力；社群 tap 裡 `assistant` 有 `# Uses: *`，其他代理列出接手自己部分工作的代理。要知道目前的交接關係，請看呼叫者的 `# Uses:` 標頭。帶標頭的代理只有在 `role` 設成自己名稱時才啟動自己的副本；沒有 `role` 的執行永遠不會選中呼叫者。不是 tap 代理的呼叫者（例如本機設定裡的角色）可以接觸所有已安裝代理。自動比對使用本機嵌入模型的餘弦相似度：

1. 對每個可接觸代理的標題和描述評分。第一名的分數至少 0.70，並且領先可接觸的第二名至少 0.08。
2. 如果沒有任何標頭獲選，就對目錄裡每個代理重新評分：30% 標頭分數加上 70% 與所屬技能標題和描述的最佳相符程度。沒有所屬技能的代理保留標頭分數。只有當代理可接觸、分數至少 0.62，且領先其他每個目錄代理（含不可接觸的）至少 0.06 時才啟動。外掛無法取代結果，也無法推翻棄權。

路由只比較中繼資料，不載入技能。如果沒有符合項目，`run` 不啟動任何東西，並列出最多五個最接近的可接觸標頭供診斷。當使用者或呼叫者的指示指定了確切角色時，即使比對落空，也直接傳入它。名稱不必出現在建議清單裡，Tap 會檢查能否接觸。不要為了硬做交接而猜角色。呼叫者接觸範圍外的 `role` 會被拒絕，錯誤訊息列出可以改傳的名稱。接觸不到任何代理的呼叫者會收到 `No agent matches this task. Do it with the tools you have, or report that it is outside what you can do.`

**生命週期。** tap 執行存活到父工作階段結束。父工作階段離開時，所有進行中的執行都會取消。磁碟上的角色清單不受影響。

**非互動。** tap 執行在非互動模式下運作，原本會從標準輸入詢問的 `{{INPUT:KEY}}`／`{{ENV:KEY}}` 佔位符會改回傳結構化錯誤。委派前請先解決互動式佔位符並備妥必要的環境變數：

```bash
octomind run developer
```

其他編排工具是 [`schedule`](#schedule-工具排程訊息與工具呼叫) 和 `monitor`。`monitor` 執行事件串流指令、限制並合併輸出注入，可以用 `/status monitors` 查看。

排程（例如 `schedule1-2`）、監控器（`monitor2`）和已核准的技能清單（`manifest3`）都是在各自的工作階段內命名。已儲存的工作階段在開啟時，會保留一個排程命名空間，因此它的第二個排程可能叫做 `schedule1-2`。續接工作階段時，既有的排程 ID 維持不變，新項目則使用新的命名空間。像 `job1-2` 這樣的原生背景 MCP 任務，名稱由行程編號和任務編號組成，請在啟動它的工作階段中停止它。伺服器提供的資源連結則保留原本的 URI。

### `schedule` 工具：排程訊息與工具呼叫

代理的 MCP `schedule` 工具可以在目前工作階段裡排定未來要注入的訊息，或直接的 MCP 工具呼叫，時間可以是指定時刻或下次閒置。使用者面向的 [`/schedule`](../reference/02-session-commands.zh-tw.md#schedule-subcommand-args) 斜線指令仍然只支援訊息。

**參數：**

| 參數 | 型別／要求 | 意義 |
|-----------|--------------------|---------|
| `command` | 字串，必填 | `"add"`、`"list"`、`"remove"`、`"edit"` |
| `message` | 字串，`add` 需剛好一個內容 | 項目觸發時作為使用者訊息注入的確切文字；與 `tool_call` 互斥 |
| `tool_call` | 物件，`add` 需剛好一個內容 | `{"name":"tool_name","arguments":{...}}`；直接執行已啟用的 MCP 工具，不需父模型回合 |
| `when` | 字串，`add` 選填 | 觸發時間。`when` 和 `every` 都省略時預設 `"idle"`。 |
| `every` | 字串，選填 | 重複間隔；每次觸發後自行重新排定直到移除 |

**`when` 格式**（本地時區）：

- `"idle"`：工作階段下次閒置時觸發（沒有執行中的 tap 或背景工作）
- `"now"`（下一次排程器 tick 立即觸發）
- 相對時間：`"in 5m"`、`"in 2h"`、`"in 1h30m"`、`"in 90s"`
- 今天的時刻：`"15:30"`、`"3:30pm"`、`"9am"`（已過的時刻改在明天）
- 精確時間：`"2030-03-22 15:30"`

**`every` 格式**（一次性就省略）：

- `"idle"`：每次轉為閒置都觸發（搭配 `when="idle"` 或省略）
- 語法同相對 `when` 但不加 `in`：`"10m"`、`"1h"`、`"1h30m"`
- `edit` 時傳 `"none"`（或 `"off"`）清除既有間隔

| 指令 | 必要參數 | 說明 |
|---------|----------------|-------------|
| `add` | `message` 或 `tool_call` 剛好一個 | 排定訊息或工具呼叫。`when` 預設 `"idle"`。`description` 和 `every` 選填。 |
| `list` | -- | 顯示待處理項目、內容和倒數 |
| `remove` | `id` | 依 ID 取消未來的觸發，不影響已啟動的工作 |
| `edit` | `id` | 更新 `when`、`description` 或 `every`；提供 `message` 或 `tool_call` 會取代整個內容（不合併參數）。最多提供一個內容。修改 `when` 可在定時觸發與閒置觸發之間切換，ID 不變。 |

- 單次定時提醒改為下次閒置時觸發 — `/schedule edit <id> when="idle"`
- 重複定時提醒改為每次進入閒置時觸發 — `/schedule edit <id> when="idle" every="idle"`
- 重複閒置提醒改為每 10 分鐘觸發 — `/schedule edit <id> when="in 10m" every="10m"`

切換重複提醒的觸發模式時，需同時將 `every` 設為與新模式相符的值，或用 `every="none"` 取消重複。若重複間隔與新模式衝突，原項目維持不變。

一次性項目觸發一次之後就會移除；重複項目（設有 `every`）在每次觸發後會自動排定下一次。閒置項目只有在回應迴圈閒置、而且沒有任何 tap 執行或分離的 shell 工作時才會觸發，因此訊息不會打斷進行中的工作。排程儲存在工作階段記錄中，續接該工作階段時會一併還原；行程停止期間不會觸發任何排程。

直接呼叫的工具，在排定時和觸發時都必須能在工作階段中使用。排程不會繞過一般的權限檢查或防護規則，這些檢查會在觸發時套用。工具呼叫使用排定當時記下的工作目錄，結果和錯誤會送到工作階段收件匣。排程是綁定在工作階段上的，並不是系統的 cron。如果同一個排程的上一次工作還沒結束，重複的工具呼叫會略過這次觸發，而不是重疊或排隊執行；由排程啟動的 `tap` 執行，在結束之前都算是忙碌。移除排程只會停止之後的觸發；如果要取消已經啟動的執行，請使用 `tap(action="stop", session="<run-id>")`。

如果要建立重複計時器，`when` 和 `every` 兩者都要提供；只給時間間隔會被拒絕。重複送出的訊息請附上停止條件。呼叫 `schedule` 的範例如下：

```jsonl
{"command": "add", "when": "in 10m", "every": "10m", "message": "Check the deployment status. If complete, remove this schedule using its ID from schedule list."}
{"command": "list"}
```

啟用 `tap` 時，可以直接排定代理執行，把一般的 `tap` 參數放在 `tool_call.arguments` 底下，沒有 tap 專用的排程欄位：

```json
{"command":"add","when":"in 5m","tool_call":{"name":"tap","arguments":{"action":"run","prompt":"Review auth"}}}
```

當父代理應該先結合對話脈絡解讀任務、再挑工具時，改用 `message`。

### `monitor`：長時間的事件串流

orchestration 伺服器的 `monitor` 工具提供 `start`、`list` 和 `stop` 三種動作。`start` 必須帶有直接寫在呼叫中的 `command`，另外可以選填 `description`、`working_directory`、`flush_interval_seconds`、`max_batch_bytes`、`timeout_ms` 和 `persistent`。指令會透過 `sh -c` 執行一次；標準輸出會合併成大小有上限的批次，送到工作階段收件匣，標準錯誤僅供診斷，指令意外結束時只會通知一次。監控器隸屬於工作階段，永遠不會自動重新啟動，它會在你明確執行 `stop` 或工作階段清理時停止。

| 監控器選項 | 預設值 | 可接受範圍／意義 |
|----------------|---------|--------------------------|
| `flush_interval_seconds` | `30` | 兩次遞送間隔 `5`–`3600` 秒 |
| `max_batch_bytes` | `65536` | 每批保留 `1024`–`1048576` 位元組 |
| `timeout_ms` | `600000` | 存活時間 `1000`–`86400000` 毫秒 |
| `persistent` | `false` | 忽略期限，直到停止或工作階段清理 |

監控器的預設存活時間是 600000 毫秒。設定 `persistent = true` 可以取消這個期限，但工作階段清理時仍然會停止它。如果要監看既有的記錄檔，請呼叫 `monitor`（需要 `sh` 和 `tail`）：

```jsonl
{"action": "start", "command": "tail -n 0 -f /tmp/service.log", "flush_interval_seconds": 30, "persistent": true}
{"action": "list"}
```

請使用回傳的 ID 停止它：

```json
{"action": "stop", "id": "monitor-id-from-list"}
```

```text
/status monitors
```

## Runtime 伺服器工具

用這些工具在工作階段中加入伺服器，或啟用技能和能力。

### `mcp`：動態管理 MCP 伺服器

你不需要修改設定檔，就能在執行階段管理 MCP 伺服器。

**參數：**

| 參數 | 型別／要求 | 意義 |
|-----------|--------------------|---------|
| `action` | 字串，必填 | `"list"`、`"add"`、`"enable"`、`"disable"`、`"remove"`、`"persist"`、`"unpersist"` |

| 動作 | 說明 |
|--------|-------------|
| `list` | 顯示所有伺服器、狀態和持久化資訊 |
| `add` | 註冊新的伺服器（此時還不會連線） |
| `enable` | 連接已註冊的伺服器並啟用它的工具。可以選填 `tools` 陣列，只針對這次啟用做過濾（它會覆蓋註冊時設定的過濾條件；空陣列或省略表示啟用伺服器公告的所有工具）。如果伺服器已經啟用，新比對到的工具會加到它已開放的工具中。 |
| `disable` | 停用伺服器的工具（設定會保留） |
| `remove` | 完全取消註冊 |
| `persist` | 把伺服器設定存到設定目錄。若伺服器已啟用，自動綁定到目前角色；若停用則清除 `auto_bind`（檔案保留但不會自動載入）。 |
| `unpersist` | 刪除持久化的設定檔 |

**Add 參數：**

| 參數 | 型別／要求 | 意義 |
|-----------|--------------------|---------|
| `name` | 字串 | 唯一的伺服器名稱 |
| `server_type` | 字串 | `"stdio"` 或 `"http"` |
| `command` | 字串 | 執行檔（stdio 用） |
| `args` | 陣列 | 參數（stdio 用） |
| `url` | 字串 | 端點（http 用） |
| `timeout_seconds` | 數字 | 每個操作的逾時；工具呼叫進度會重設這個閒置期限，在你回答伺服器問題時暫停（預設 30） |
| `tools` | 陣列 | 工具過濾（空 = 全部，支援 `"github_*"` 之類的萬用字元）。`enable` 也接受它做單次過濾。 |

如果本機已經有一個 HTTP MCP 伺服器在這個端點監聽，依序呼叫 `mcp`：

```jsonl
{"action": "add", "name": "local_api", "server_type": "http", "url": "http://localhost:3000/mcp"}
{"action": "enable", "name": "local_api"}
{"action": "persist", "name": "local_api"}
{"action": "disable", "name": "local_api"}
{"action": "unpersist", "name": "local_api"}
{"action": "remove", "name": "local_api"}
```

### `skill`：管理 Tap 裡的技能

管理本機、tap、Agent Plugin 和 MCP 技能。手動目錄包含每個已安裝代理命名空間的 tap 技能。其他命名空間的技能用清單裡的 `namespace/name`，它只載入指示：沒有能力、隨附資源或驗證器。自動啟用和啟動時預先載入仍限定在所屬命名空間。

**參數：**

| 參數 | 型別／要求 | 意義 |
|-----------|--------------------|---------|
| `action` | 字串，必填 | `"list"`、`"use"`、`"forget"` |
| `name` | 字串 | 單純技能名稱、跨命名空間的 tap 參照（`namespace/name`），或帶伺服器前綴的 MCP 技能參照（`use` 以及忘記本機或 tap 技能時必填） |
| `resource` | 字串 | MCP 技能 `use` 的支援檔案 URI |
| `manifest` | 字串 | MCP 技能 `use` 回傳的清單識別碼，支援檔案必填 |
| `pattern` | 字串 | 子字串過濾（`list` 用） |
| `offset` | 整數 | 分頁偏移（預設 0） |
| `limit` | 整數 | 最多結果數（預設 20） |

呼叫 `skill` 列出、啟用、再忘記一個已安裝技能。例如從 `developer` 之外：

```jsonl
{"action": "list", "pattern": "spec-authoring"}
{"action": "use", "name": "developer/spec-authoring"}
{"action": "forget", "name": "developer/spec-authoring"}
```

啟用會注入指示；忘記會移除啟用項目，並讓下一次自動壓縮清掉舊內容。

對於 MCP 上的技能（SEP-2640），`list` 包含為本工作階段啟用的已連接伺服器提供的技能。把帶伺服器前綴的參照（例如 `docs:skill://release/SKILL.md`）傳給 `use`。Octomind 請使用者核准該技能，並把驗證過的指示當工具輸出回傳。要讀支援檔案，用相同 `name`、以檔案 URI 作 `resource`、加上回傳的 `manifest` 識別碼呼叫 `use`。MCP 技能需要靜態清單和能回答詢問的工作階段。既有的工作階段工具權限適用。

**技能資源：** 技能可以包含 `scripts/`、`references/` 和 `assets/` 子目錄。本機和所屬命名空間啟用時，會提供帶絕對路徑的資源目錄。

> **備註：** `/skill` 指令和啟動時的預先載入，不需要模型發出工具呼叫就能載入技能。

要在工作階段啟動時強制載入已安裝技能，用它的精確名稱：

```bash
OCTOMIND_SKILLS=code-review octomind run
```

把 `code-review` 換成已安裝的名稱；多個名稱用逗號分隔。

### `capability`：探索並啟用領域組合

隨需啟用 MCP 伺服器組合（「能力」）。能力是透過 tap 散布、用 TOML 定義的 MCP 伺服器和工具過濾群組（`<tap>/capabilities/<name>/<provider>.toml`）。

**參數：**

| 參數 | 型別／要求 | 意義 |
|-----------|--------------------|---------|
| `action` | 字串，必填 | `"list"`、`"discover"`、`"enable"`、`"disable"` |
| `name` | 字串 | 能力名稱（`enable` 和 `disable` 必填） |
| `intent` | 字串 | `discover` 的自由文字意圖（例如 `"I need to query a database"`） |

| 動作 | 說明 |
|--------|-------------|
| `list` | 顯示每個已安裝能力和啟用標記 |
| `discover` | 依意圖做語意搜尋，回傳餘弦值高於 0.2 的能力前 5 名 |
| `enable` | 註冊並連接能力的 MCP 伺服器（受領域限制，見下） |
| `disable` | 中斷能力的工具（依參照次數，見下） |

用 `list` 回傳的已安裝名稱取代 `database-postgres`：

```jsonl
{"action": "list"}
{"action": "discover", "intent": "I need to query a Postgres database"}
{"action": "enable", "name": "database-postgres"}
{"action": "disable", "name": "database-postgres"}
```

**`discover` 需要嵌入模型。** 語意探索用本機嵌入模型（muvon/octomind-embed）嵌入你的意圖。模型尚未初始化時，`discover` 回傳錯誤而不是降級，啟動後稍等再試。結果過濾到餘弦分數 > 0.2，最多前 5 名。

**`enable` 受領域限制。** 清單把能力綁定到特定領域時，只有工作階段目前領域相符才能啟用；啟用綁定到其他領域的能力會以錯誤拒絕。沒有 `domains` 清單的能力是通用的，任何地方都能啟用。

**`disable` 依參照次數。** 當多個啟用中能力（或角色的靜態設定）參照同一個底層 MCP 伺服器時，停用一項能力只移除*該*能力的工具，伺服器仍為其他使用者運作。只有當它是最後一個參照者、且沒有靜態角色設定擁有它時，伺服器行程才完全關閉。

**自動啟用。** 每次 API 呼叫前，當使用者訊息和能力手寫的觸發語句高度相符（用本機嵌入做語意比對，迴圈中沒有 LLM）時，能力也會自動啟用。啟用使用 0.68 的相似度門檻和 0.05 的平手棄權差距，取觸發分數前 3 名；只有 `mcp.code_mode = false` 時啟用集合才受 LRU 淘汰政策限制（軟性上限 4）。完整演算法見 [Token 效率](16-token-efficiency.zh-tw.md#決定性的自動啟用)。在程式模式下，如果相符能力的工具在角色已設定的外部伺服器上已經可呼叫，執行環境會略過啟用。請在腳本裡呼叫那些工具；能力顯示未啟用不代表它的工具不可用。

**啟動時強制。** 用 `OCTOMIND_CAPABILITIES` 在啟動時強制啟用以逗號分隔的能力清單。每個值都必須是確切的已安裝能力目錄名稱；這條路徑不做語意探索、別名展開或模糊比對。強制啟用仍受領域和環境限制。以名為 `database-postgres` 的已安裝能力為例：

```bash
OCTOMIND_CAPABILITIES=database-postgres octomind run
```

## 從腳本呼叫外部工具（`code` 工具）

模型不必每一步各發一個 JSON 工具呼叫，而是可以寫一段短腳本呼叫你外部 MCP 伺服器（`stdio` 或 `http`）的工具，包括執行階段用 `mcp` 工具或能力加入的伺服器。`code` 工具執行腳本，只回傳腳本印出或回傳的內容。`code` 工具屬於內建的 `core` 伺服器。

**模型收到什麼。** 內建工具（`recall`、`tap`、`mcp` 等）照常傳送，外加 `code`。外部工具不以工具定義傳送。`code` 的描述逐行列出每一個：呼叫方式 `server.tool({arg: type, ...})`（巢狀物件和清單項目的欄位會寫出），接著是描述的前幾句。這段文字也說明為什麼一個腳本應該包含多個呼叫：每次 `code` 呼叫都會重送一次對話。在腳本裡，`help("server")` 和 `help("server.tool")` 隨需印出完整描述。如果沒有任何外部工具被列出（沒有連接，或全部保留為定義），就不傳送 `code`。

當清單長度超過單一工具結果的上限（`mcp_response_tokens_threshold`，預設 20,000 token）時，不會隨每個請求傳送。此時 `code` 描述只列出每個伺服器和它的工具數量，並多送一個內建工具 `search_tools`。給它工具該做的事（用模型自己的話或名稱），它印出最相符的五個工具，可直接在下一個腳本呼叫；腳本裡的 `help("server")` 也能列出伺服器的工具。比對用倒數排名融合兩種排名：對每個工具的伺服器、名稱、描述和參數名稱做 BM25（找出模型打的確切字詞），以及 octomind 本機嵌入模型的嵌入餘弦相似度（找出用別的詞描述的工具，例如用「remove a file」找到 `delete_path`）。只列出和搜尋角色自己的工具。和 `code` 一樣，`search_tools` 隨程式模式提供，與角色授權無關，清單整份放得下時不傳送。

列出工具的每次呼叫都透過腳本。模型仍可能把這類呼叫寫成自己的工具（用清單名稱 `server.tool` 或工具本身名稱）；octomind 會在顯示或執行前把它轉成它代表的 `code` 呼叫 `return await server.tool({...})`。寫成數字、布林、null、清單或物件的文字先依工具結構描述讀成對應型別，因為模型寫呼叫時沒有結構描述；仍不符的由型別檢查回報。指名伺服器而不是工具的呼叫變成 `help("server")`，列出該伺服器的工具。工具第一次這樣被呼叫時，模型也會拿到它的完整描述，壓縮移除描述後再給一次。

**範例。** 平行讀兩個檔案，再用腳本裡寫的多行文字替換一個設定檔：

```ts
const [a, b] = await Promise.all([
  files.read({ path: "src/a.rs" }),
  files.read({ path: "src/b.rs" }),
]);
print(`a: ${a.split("\n").length} lines, b: ${b.split("\n").length} lines`);
await files.write({ path: "notes.txt", content: `first line
second line` });
```

`files` 伺服器和它的工具代表你伺服器公開的任何東西。`code` 呼叫只有一個參數 `script`，沒有第二個文字參數。

**腳本規則。**
- TypeScript，純 JavaScript 也有效。支援頂層 `await` 和 `return`。
- 腳本需要的一切都寫在裡面。長文字或多行文字（檔案內容、修補）用樣板字串 `` `...` ``，裡面的反引號和 `${` 要跳脫，和任何 TypeScript 字面值一樣。
- `await server.tool({...})` 解析成工具的文字輸出。宣告 MCP `outputSchema` 的工具則解析成結構化結果，型別依該結構描述；清單在 `->` 之後顯示型別。失敗的工具拋出 `Error`；宣告輸出結構描述但沒回傳結構化結果的工具也一樣。這類工具的呼叫如果伺服器仍在背景執行，會拋出指出工作名稱的錯誤，因為還沒有值（見[長時間執行的工具呼叫](#長時間執行的工具呼叫)）。`help` 列出有描述的結果欄位。
- 最後一個運算式或 `return` 的值是結果。`print(...)` 追加行。文字原樣顯示，其他值顯示為 JSON，唯一例外：至少一項跨多行的文字清單（`Promise.all` 讀的檔案）逐項顯示，每項前面有標明位置的行，例如 `── 2 of 5 ──`。
- `Promise.all` 同時執行呼叫。`sleep(ms)` 等待。
- 沒有 import、檔案、網路或行程存取。工具是唯一出口。
- 限制：腳本記憶體 256 MB、印出和回傳文字 1 MB、總時間一小時。腳本連續計算 10 秒沒有呼叫工具、睡眠或結束就會被停止。

**執行前檢查。** 腳本由 TypeScript 編譯器（版本 6.0.3）以嚴格模式做型別檢查。編譯器內嵌在 Octomind 執行檔中，在內嵌的 QuickJS 引擎上執行，不需要 Node.js。未知工具、錯誤或缺少的參數、漏掉 `await`，或把文字結果當清單用，都會讓整個腳本被拒絕，不呼叫任何工具。每次呼叫前，參數會再對照工具的 JSON 結構描述檢查一次，抓出型別為 `any` 的值以及整數與數字的差異。

腳本的每次呼叫都通過和直接呼叫相同的防護規則和 `tool.before` 外掛檢查；腳本只在工作階段內執行，因為檢查就在那裡。如果腳本中途失敗，錯誤會說明哪些工具呼叫已執行。外掛看到的是回合開始時的對話，並用 `script_call_id`（即 `code` 呼叫的 ID）標記這類呼叫；它對此呼叫回傳的筆記或計畫變更在回合結束時套用。

**工作階段其他部分看到腳本的什麼。** `code` 結果保存腳本每次呼叫的紀錄：工具、參數、是否失敗或被拒、輸出。讀取操作的輸出只有在腳本印出時才保留，因為模型從未看到其餘部分。有了它：
- 終端機在 `code` 呼叫下每個呼叫顯示一行（`▸ server.tool(arguments) ✓`）；
- 壓縮把腳本讀取並印出、或編輯過的檔案，當作模型直接讀取或編輯的檔案處理；
- `tool.after` 外掛事件在 `script_calls` 中列出 `code` 呼叫下的每個呼叫。外掛只能取代 `code` 呼叫的輸出，因為讀到各呼叫結果的是腳本而不是模型。

WebSocket、JSONL 和 ACP 用戶端即時收到每個呼叫：腳本啟動時一個 `tool_use` 框架，結束時帶完整輸出的 `tool_result` 框架，和直接呼叫相同。它的 `tool_id` 是 `<code call id>:<n>`，`n` 依腳本啟動呼叫的順序編號，讓用戶端能顯示在所屬 `code` 呼叫之下。

伺服器會知道腳本做了哪些呼叫：octomind 在該呼叫的工作階段脈絡送出 `script: true`（用戶端能力裡的 `experimental.session`）。該呼叫的結果給腳本，模型只看到腳本印出的內容。`octofs` 利用這點：腳本查看的檔案不算模型看過，所以模型之後自己查看時是完整的。其他方面對腳本一視同仁，包括 `octofs` 在 shell 輸出中帶行號檔案行上加的行 ID（`grep -n`、`nl -ba`）：印出這些行的腳本會把可供編輯的 ID 交給模型。

**關閉程式模式（`code_mode`）。** `[mcp] code_mode`（預設 `true`）適用於每個工作階段：主工作階段、代理、層和工作流程。開啟時，每個外部工具都透過腳本到達，只要工作階段有外部工具，`code` 就存在，與角色的伺服器和 `allowed_tools` 無關；`allowed_tools` 仍決定清單顯示哪些外部工具。同一伺服器兩個工具的腳本名稱衝突時，第二個加編號（`get_item_2`）。關閉時，每個工具以一般工具定義送給模型，沒有 `code` 工具。

```toml
[mcp]
code_mode = false
```

**已知限制。**
- 行程中的第一個腳本會等待編譯器載入，大約需要一秒。只要有請求提供 `code` 工具，編譯器就會開始在背景載入。

內嵌編譯器用 `assets/typescript/vendor.sh` 重建（固定版本、驗證檢查碼），它把檔案寫在旁邊。

## 長時間執行的工具呼叫

MCP 伺服器、專案工具或 `code` 的呼叫，執行時間可能超過回合該等的長度。`[mcp]` 的 `async_yield_seconds`（預設 `0`，關閉）是呼叫能執行多久、之後回合不等它先回覆。呼叫既不重啟也不中斷，而是在原處繼續，成為工作階段的工作（`/status` 列出、像任何工作一樣用 `monitor` 停止），結束時結果送達模型。

工作沒有時間限制。執行期間，模型大約在 3、9、21、45 分鐘後（每次間隔加倍）收到帶最新輸出的簡短狀態檢查，判斷這項工作是否仍有意義。到期時間相近的工作共用一次檢查。

交接時呼叫保留它在回合中的順序位置：之後的寫入會等交出去的寫入，讀取則看不到它。

交接本身對每個供應商都相同，差別只在模型被告知執行中呼叫的方式。這個設定預設關閉，啟用方式：

```toml
[mcp]
# Hand a call off after 10 s (the shipped default is 0: off)
async_yield_seconds = 10
```

伺服器也可以用任務（它自己持續執行的工作）回覆呼叫，而不是完成的結果。即使 `async_yield_seconds` 是 `0`，這類任務也以相同方式作為工作階段工作執行：呼叫結果指出工作名稱，任務成果在結束時送達模型。

模型被告知什麼取決於供應商。

**原生接受非同步工具結果的模型。** 只有供應商回報該模型在該端點具備此能力時（Anthropic 自家 API 會透過 Models API 回報），才依 Anthropic 的[讓工具呼叫非同步](https://platform.claude.com/docs/en/agents-and-tools/tool-use/make-tool-calls-async)所定義的方式回覆：

- 呼叫的第一個結果很短，說明呼叫仍在執行，以 `tool_result_status: "running"` 送出。請求只有在同時提供工具、且沒有任何工具已叫 `wait` 時才提供 `wait` 工具；API 拒絕兩者並存，所以伺服器自己的 `wait` 保留這個名稱。
- 呼叫執行中時 `wait` 會保持，直到結果到達、使用者送訊息、回合取消或 `timeout_seconds` 過去，以先發生者為準。保持時間不超過 `[mcp] async_max_wait_seconds`（預設 `600`）。不是回應中唯一呼叫、或找不到執行中項目的 `wait` 呼叫會立即回覆。
- 呼叫結束時，結果以同一呼叫的第二個結果送出，帶 `completed` 或 `failed`。內容是工具回傳值，像任何工具結果一樣受上限限制。

**其他模型**收到一般結果，指出工作名稱並說明輸出會作為下一則訊息到達。實際上也是如此：以工作的遞送送出一次，作為文字。

交接把一次 `code` 呼叫當一個單位；octomind 絕不交接腳本內部的呼叫。回傳給這類呼叫的伺服器任務，像直接呼叫一樣作為工作階段工作執行：呼叫解析成指出工作名稱的文字，腳本繼續，任務成果在結束時送達模型。`code` 結果會列出呼叫留下的每個執行中工作，不論腳本有沒有印出通知。宣告輸出結構描述的工具此時沒有結構化結果，因此呼叫會拋出錯誤。

## 外部檔案系統工具

Octomind 在連線時載入外部工具結構描述。這個儲存庫沒有定義 `octofs` 或其他伴隨伺服器的參數約定，呼叫其工具前請檢查你安裝的伺服器：

```text
/mcp full
/status jobs
```

`/status jobs` 也顯示透過 MCP 資源連結發現的分離 shell 工作。如果想公開你自己的專案腳本，見[本機工具](17-local-tools.zh-tw.md)。

## 健康監控

MCP 伺服器會自動監控：

- 外部伺服器（HTTP 和 stdio）每 120 秒做健康檢查
- 內建伺服器一律視為健康
- 只有可重啟的本機行程會自動重啟，也就是 stdio 伺服器。HTTP 端點會檢查，但 Octomind 無法重啟它（HTTP 設定沒有啟動指令）。
- 連續三次重啟失敗會把伺服器標為失敗；嘗試之間有 30 秒冷卻
- 監控器不理會終端的 `Failed` 狀態，不會再自動探測或重啟
- 用 `/mcp health` 可立即對作用中角色的外部伺服器做檢查。它不是唯讀：套用和背景監控器相同的規則，所以掛掉的 stdio 伺服器會重啟（受上述冷卻和失敗上限限制），沒有即時連線的 HTTP 伺服器會重新連接，`Failed` 伺服器略過

## 常見問題

**為什麼設定過的工具不見了？** 檢查作用中角色、精確的 `auto_bind` 標籤、`server_refs` 和工具過濾。安裝的伺服器不一定有啟用。執行：

```text
/role
/mcp list
/mcp full
/mcp health
```

**為什麼探索失敗？** 等本機嵌入模型初始化完成再試 `discover`；`list` 不需要語意比對。如果能力啟用被拒，檢查缺少的環境變數。

**持久化的伺服器在哪裡？** 在資料目錄的 `config/` 子目錄。macOS/Linux 預設是 `~/.local/share/octomind/config/`，Windows 是 `%LOCALAPPDATA%/octomind/config/`。`OCTOMIND_DATA_DIR` 會搬移整個資料樹。`auto_bind` 要求角色名稱完全一致。

## 原始碼參考

- [內建工具與路由](../../src/mcp/tool_map.rs)
- [MCP 設定與預設值](../../src/config/mcp.rs)
- [執行階段工具](../../src/mcp/runtime/mod.rs)
- [排程與監控器](../../src/mcp/orchestration/mod.rs)
- [外部伺服器生命週期](../../src/mcp/health_monitor.rs)
- [長時間執行的工具呼叫](../../src/session/chat/response/async_calls.rs)

## 另請參閱

- [設定參考](../reference/03-config-reference.zh-tw.md)
- [工作階段指令](../reference/02-session-commands.zh-tw.md)
- [Tap 系統](../integration/04-tap-system.zh-tw.md)
- [本機工具](17-local-tools.zh-tw.md)
