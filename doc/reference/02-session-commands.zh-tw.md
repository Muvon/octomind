# 工作階段指令參考：工作階段內的斜線指令

用這份參考來操作 CLI 工作階段，或建置 ACP／WebSocket 用戶端：裡面列出每個斜線指令、它的參數和輸出，以及不同傳輸方式之間的差異。

## 開始使用

```bash
octomind run
```

每次輸入一個指令。大多數指令以空白分割參數；`/schedule` 則另外支援加引號的 `key=value` 參數。斜線指令後面不要貼上 shell 註解，因為它們會變成參數。

```text
/help
/model
/role
/info
```

在互動式 CLI 裡輸入 `!`，可以看到 **Shell** 標籤和建議。繼續輸入再按 Enter，就會原樣執行你的指令，例如 `!git status`。Tab 開啟自動完成選單（Enter 選取，Esc 關閉）。路徑在本機補全；指令名稱在已安裝時來自本機的 zsh，不含使用者外掛。執行時使用角色啟用的 MCP `shell` 工具，包括由某項能力授予的那個。沒有寫死任何伺服器，輸入 `!` 也不會授予任何 shell 權限。指令和工具結果會留在工作階段脈絡裡，供下一次模型請求使用；按 Enter 並不會要求模型回覆。和其他沒有縮排的輸入一樣，這個指令會存進 CLI 歷史紀錄。請使用非互動式指令，不要開終端機編輯器。如果要把 `!` 當成一般聊天內容送出，請在前面加一個空格。多行文字、Markdown 圖片和 Ctrl+G 永遠不會執行指令。

## 指令摘要

| 指令 | 用途 |
|---------|---------|
| `/?` | `/help` 的別名 |
| `/help` | 顯示終端機的說明清單和自訂的 `/run` 指令 |
| `/exit`（`/quit`） | 離開工作階段 |
| `/clear` | 清除終端機畫面 |
| `/list [PAGE]` | 列出已儲存的工作階段 |
| `/new [TITLE]` | 以統一的命名方式開啟新工作階段（標題選填） |
| `/rename [TITLE]` | 設定或清除目前工作階段的標題 |
| `/info` | 顯示工作階段統計（token、費用、快取、壓縮） |
| `/status [agents [ID]\|monitors\|jobs]` | 顯示本工作階段目前的行程活動 |
| `/report` | 依每個請求列出詳細用量報告 |
| `/usage` | 顯示 Octomind 帳號的用量、配額和餘額 |
| `/login` | 登入 Octomind 帳號 |
| `/share` | 上傳工作階段記錄並印出回傳的分享網址 |
| `/analyze` | 在網頁檢視器裡以本機方式開啟工作階段，不上傳 |
| `/copy [SCOPE]` | 複製上一則回覆，或指定範圍：`last`、`assistant`、`user`、`all` |
| `/model [MODEL]` | 顯示或切換模型（執行階段和工作階段檔案） |
| `/role [ROLE]` | 顯示或切換角色 |
| `/effort [LEVEL]` | 顯示或設定推理強度（執行階段和工作階段檔案） |
| `/loglevel [LEVEL]` | 設定記錄層級（僅執行階段） |
| `/context [FILTER]` | 檢視對話脈絡 |
| `/reply [N\|WORDS]` | 在下一個提示詞開頭引用先前的助理回覆，逐點回應 |
| `/done [INSTRUCTIONS]` | 強制壓縮脈絡 |
| `/image [PATH]` | 附加影像（來自路徑或剪貼簿） |
| `/video [PATH]` | 附加影片 |
| `/mcp [ACTION]` | 檢視 MCP 伺服器和工具 |
| `/run [COMMAND] [INPUT...]` | 執行 `[[commands]]` 設定裡的自訂指令 |
| `/prompt [NAME]` | 注入 `[[prompts]]` 設定裡的提示詞範本 |
| `/plan [show]` | 顯示目前的結構化計畫 |
| `/skill [NAME\|PAGE\|PATTERN]` | 列出或切換技能 |
| `/schedule [SUBCOMMAND]` | 排定未來或重複注入的訊息 |
| `/workflow [NAME [INPUT...]]` | 列出 tap 工作流程、顯示某一個的定義（只給名稱），或把該行其餘部分當輸入執行它 |

[外掛](../usage/14-supervisor.zh-tw.md)註冊的指令（例如 Besydr 的 `/learning`）列在這張表之後，見[外掛提供的指令](#commands-from-plugins)。

## 傳輸方式支援

摘要裡的每個指令，都能透過 CLI 輸入、ACP 提示詞或 `_octomind/command`，以及 WebSocket 的 `type: "command"` 訊息到達同一個分派器。下表列出行為不完全相同的例外；其餘所有指令都在伺服器上執行共用的處理程式，並回傳它的型別化輸出。CLI 把輸出呈現為終端機文字。ACP 提示詞把它以 JSON 文字放在代理訊息裡送出；ACP 擴充回傳 `success`、`output` 和 `error`。WebSocket 回傳帶 `command_type` 的 `status.data`。已處理的輸出本身可能含有錯誤或 `success: false`；請檢查它，而不是只看傳輸外層。

| 指令 | CLI | ACP | WebSocket 指令 |
|---|---|---|---|
| `/exit`、`/quit` | 離開迴圈。 | 離開要求的文字／`{ "action": "exit" }`；工作階段仍然註冊著。 | 儲存並移除工作階段；連線保持開啟。 |
| `/new [TITLE]` | 重新初始化一個全新工作階段。 | 設定新名稱並回傳離開要求；要開全新對話請使用 ACP 的工作階段建立。 | 設定新名稱、儲存並移除工作階段；要繼續請另建一個工作階段。 |
| `/clear` | 呈現器清除終端機。 | 回傳成功；由用戶端決定怎麼清畫面。 | 回傳成功；由用戶端決定怎麼清畫面。 |
| `/copy`、`/image`、`/video` | 使用本機剪貼簿和檔案。 | 使用代理主機的剪貼簿和檔案，而不是用戶端的。 | 使用伺服器主機的剪貼簿和檔案，而不是瀏覽器的。 |
| `/reply [N\|WORDS]` | 以引用內容開始下一個提示詞。 | 以 JSON 文字／`output` 回傳引用。 | 在 `status.data` 回傳引用。 |
| `/done [INSTRUCTIONS]` | 壓縮，如果有附指示就接著處理。 | 提示詞路徑會接著處理指示；擴充方法只壓縮、不回傳輸出。 | 回報壓縮狀態，然後把串接的參數當訊息處理。 |
| `/analyze` | 印出本機回送位址的橋接網址。 | 網址指向代理主機的回送位址。 | 網址指向伺服器主機的回送位址。 |

ACP 探索所公告的指令，正是分派器實際路由的指令（`build_available_commands()` 在 `acp/agent_tests.rs` 裡對照 `COMMANDS` 檢查），所以用戶端可以信任公告清單，包括 `/reply`、`/new`、`/rename`、`/status`、`/share`、`/analyze` 和 `/workflow`。已連接外掛的指令也會在外掛回應握手之後公告。

假設既有工作階段的 ID 是 `demo`，下面是完整的指令封包：

```json
{"jsonrpc":"2.0","id":1,"method":"_octomind/command","params":{"session_id":"demo","command":"/context","args":["tool"]}}
```

```json
{"type":"command","session_id":"demo","command":"context","args":["tool"]}
```

請把 `demo` 換成建立工作階段時回傳的 ID。ACP 要包含斜線；WebSocket 會自己補上。連線和工作階段建立方式請參閱 [ACP 通訊協定](../integration/02-acp-protocol.zh-tw.md)和 [WebSocket 伺服器](../integration/01-websocket-server.zh-tw.md)。

## 設定目前的工作階段

### `/model [MODEL]`

顯示或變更目前的模型。不帶參數時顯示目前模型。帶參數時切換到指定的 `provider:model` 格式模型。這個變更作用在**執行階段並儲存到工作階段檔案**，不會改動你的全域設定。

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

### `/role [ROLE]`

顯示或變更目前的角色。不帶參數時顯示目前角色。

參數可以是：

- 設定裡 `[[roles]]` 定義的**角色名稱**（會先驗證，未知名稱以 `Invalid role` 拒絕），或
- **tap 代理名稱**（例如 `developer`），它會解析清單、INPUT／ENV 佔位符和相依腳本。如果設定裡有同名角色，以角色為準。

成功時儲存工作階段；失敗時還原先前的角色和完整解析後的模型設定。

```text
/role developer
/role assistant
```

> 預設設定隨附 `task_refiner`、`task_researcher` 和 `reduce` 三個角色。上面的 `developer` 和 `assistant` 是 tap 代理。

### `/effort [LEVEL]`

顯示或變更推理強度。不帶參數時顯示目前強度。帶參數時設為 `low`、`medium`、`high`、`xhigh`、`max` 其中之一。這個變更**儲存到工作階段檔案**（不是全域設定），不支援思考的模型會忽略它。

```text
/effort high
/effort max
```

### `/loglevel [LEVEL]`

不帶參數時顯示目前層級和有效選項。帶參數時變更記錄層級。選項有 `none`、`info`、`debug`。它**只作用於執行階段**，永遠不寫到磁碟。

```text
/loglevel debug
```

debug 輸出偏好每個供應商回應、用量更新和工具分派各一行精簡事件。工具參數序列化在一行內、上限 200 token；例行的動畫轉場和完整的原始供應商回應不會印出。

## 工作階段管理

### `/help`

顯示 30 個內建指令和說明、自訂的 `/run` 指令，以及已連接外掛的指令（列在自己的 `plugin` 區段）。

```text
/help
```

### `/exit`／`/quit`

離開目前的工作階段。`/quit` 是 `/exit` 的別名。

```text
/quit
```

### `/list [PAGE]`

列出已儲存工作階段的名稱、標題、建立時間、模型、token 總量、費用和目前工作階段標記。每頁 15 個，預設第 1 頁。0、無效或超出範圍的頁碼會回傳錯誤。

```text
/list 1
```

### `/new [TITLE]`

- `/new`（不帶參數）建立一個**新的**工作階段，名稱以和 `octomind run` 相同的格式產生：`YYMMDD-basename-HHMM-sessionN`。
- `/new <title...>` 建立新工作階段並設定標題（等同 `/rename`）。標題可以含空格（所有參數會串接起來）。

這個指令**不會**顯示目前工作階段的資訊，要看請用 [`/info`](#info)。

```text
/new Authentication review
```

### `/rename [TITLE]`

設定目前工作階段的顯示標題。參數以空格串接。不帶標題執行 `/rename` 會清除它；底層的工作階段名稱和記錄檔名不變。

```text
/rename Authentication review
/rename
```

### `/clear`

清除終端機畫面。

```text
/clear
```

## 資訊與監控

### `/status [agents [ID]|monitors|jobs]`

本工作階段唯一的行程活動介面。舊的 `/agents` 和 `/monitor` 指令已經移除。

| 用法 | 說明 |
|-------|-------------|
| `/status` | 代理、MCP 背景工作和指令監控器中，只顯示進行中項目的精簡檢視 |
| `/status agents` | 完整代理檢視：執行中的工作，加上已儲存的已完成、失敗、取消和未附接 tap 執行；有資料時保留模型、token、快取和費用資訊 |
| `/status agents <id>` | 單一 tap 執行的詳細卡片 |
| `/status monitors` | 進行中指令監控器的完整設定和經過時間 |
| `/status jobs` | 進行中、由 MCP 資源支撐的工作之完整即時狀態和有上限的輸出 |

tap 執行帶有即時或持久化的用量帳務。`jobs` 適用於任何 MCP 伺服器：工具必須從公告標準 `resources.subscribe` 能力的伺服器回傳標準的 `ResourceLink`，因為只有這樣的伺服器才能通知工作結束。其他伺服器的連結只是一般參照，不會追蹤。Octomind 保留來源伺服器並把 URI 當成不透明值。完整的 jobs 檢視對每個啟用中資源執行一次有上限的 `resources/read` 呼叫。完成通知仍然是透過 `resources/updated` 事件驅動並自動注入。

所有狀態都是行程本機、限定在工作階段內。續接的行程無法重新接上前一個行程擁有的工作。

```text
/status
/status agents
/status monitors
/status jobs
```

### `/info`

顯示完整的工作階段統計：

- token 用量（輸入、輸出、快取、推理）
- 總費用和主要模型費用，分開記錄並在續接時保留
- 本工作階段在最近 24 小時、最近 7 天和本日曆月份（本地時間）的用量：總費用和主要模型費用，以及主要模型的 token，讀取自工作階段記錄裡的用量快照。終端機顯示費用、輸入、輸出和快取讀取 token。其他用戶端取得 `usage_windows`，含 `last_24h`、`last_7d` 和 `this_month`，各自包含以美元計的 `cost` 和 `main_cost`（未知時 `main_cost` 為 `null`），以及 `input_tokens`、`output_tokens`、`cache_read_tokens`、`cache_write_tokens`、`reasoning_tokens`
- 已儲存的 tap 代理歷史和回報的用量；沒有即時控制代碼的歷史執行顯示為未附接
- 快取節省（token 和帳務估計值）
- 壓縮統計（如果發生過壓縮）
- 每個已連接外掛一個區塊，內容是外掛回報的標籤和數值列。Besydr 在那裡顯示它的檢查、經驗和費用，詳見 [Besydr 的文件](https://besydr.com/docs)。
- `supervisor` 區塊，顯示外掛自己的費用明細（當外掛有回報時）
- 模型資訊

```text
/info
```

從未分開記錄主要模型費用的舊工作階段，會顯示為未知。結構化的 tap 回執即使在脈絡壓縮之後也能找回歷史執行 ID；有可用的子工作階段檔案時會提供它們的用量。載入或查看代理歷史不會把它的費用再次加進工作階段總額。

### `/report`

產生本工作階段的用量報告，逐個請求列出費用、工具呼叫、任務／AI／工具時間，以及每個請求花掉你的估計人力時間（`human`）和精力（`DHE`）。如果一段大量差異的核准速度快到不可能讀完，該列會標上 `⚠ rubber-stamp`（蓋章式核准）。摘要行顯示工時表時數、相對於每日 4 DHE 預算的精力，以及任何警告旗標。

`/report day`、`/report week` 和 `/report month` 分別從本地午夜、週一或當月 1 日起，加總互動式 CLI 工作階段的人力時間和精力，並列出各專案小計。`day` 列出每個工作階段；`week` 和 `month` 列出每一天及其專案，超過精力預算的日子會標記。重疊的工作階段會拆分而不重複計算。加上 `here` 只計算目前專案。

```text
/report
/report day
/report week here
/report month
```

估計方式和校準方法請參閱[人力時間與精力](../usage/05-sessions.zh-tw.md#human-time-and-energy)。

### `/usage`

顯示已登入 Octomind 帳號的花費區間、儲存空間和網路用量。這是帳號層級的資訊；`/info` 是目前工作階段的本機帳務。未登入時，這個指令回傳正常的未登入狀態，而不是失敗。

```text
/usage
```

### `/login`

啟動由瀏覽器確認的 Octomind 登入流程。在 ACP 類型的用戶端裡，它立即回傳驗證網址和代碼，同時在背景輪詢；已經登入的行程只回報帳號，不會再開新流程。完成後會更新 `octohub:auto` 使用的已儲存 OctoHub 憑證。

```text
/login
```

### `/share`

把目前工作階段的 JSONL 記錄上傳到分享端點，並印出回傳、指向網頁檢視器的分享網址（`octomind.run/r/<id>`）。上傳的內容是已儲存的 JSONL 記錄，包含記錄下來的訊息、工具活動和帳務。

CLI **不會**自動開啟網址，要不要點由你決定。

```text
/share
```

輸出包含伺服器回傳的 `url` 和分享 `id`，它們的值由分享服務指定。

環境變數覆寫：

- `OCTOMIND_SHARE_URL`：讓 `/share` 和 `/analyze` 指向另一個主機（預設 `https://octomind.run`）。只有在指向自架實例或本機開發伺服器時才使用。

### `/analyze`

在網頁檢視器開啟目前工作階段，**不上傳任何東西**。一個小型 HTTP 伺服器綁定在 `127.0.0.1` 的隨機埠，印出的網址指向 `octomind.run/analyze?b=127.0.0.1:<port>&t=<token>`，讓瀏覽器直接從你的機器抓取 JSONL。

這個橋接：

- 只監聽本機回送位址，其他機器無法連到，
- 以每次呼叫產生的 24 字元權杖（在該橋接存活期間可重複使用）放在 `X-Bridge-Token` 標頭，控管工作階段資料請求，
- 重新執行 `/analyze` 時中止前一個橋接（每次都是新的埠和新的權杖），
- 隨 `octomind` 行程一起關閉，沒有持久狀態，也沒有上傳。

```text
/analyze
```

輸出包含檢視器 `url`、隨機的回送 `port`，以及結構化輸出中的權杖。請在執行 Octomind 的同一台機器上開啟印出的網址。

要私下短暫檢視進行中的工作階段時用 `/analyze`；要拿分享連結寄給別人時用 `/share`。

## 脈絡管理

### `/context [FILTER]`

查看工作階段脈絡（訊息歷史）。篩選值：

- `all`：顯示所有訊息
- `assistant`：只有助理訊息
- `user`：只有使用者訊息
- `tool`：只有角色為 `tool` 的訊息；助理的工具呼叫訊息需要用 `assistant` 或 `all`
- `large`：只有內容超過 1000 位元組的訊息

無法辨識的篩選值會回傳列出有效篩選值的錯誤。

```text
/context
/context tool
/context large
```

### `/reply [N|WORDS]`

引用先前的助理回覆，讓你逐點回應。回覆指任何非空的助理訊息，包括同時呼叫工具的訊息裡的文字；工具呼叫和工具輸出永遠不會被引用。回覆從最新開始編號：

| 形式 | 引用對象 |
|------|--------|
| `/reply` | 最新的回覆（預設） |
| `/reply N` | 第 N 新的回覆，`1` 是最新 |
| `/reply WORDS` | 包含每個詞（不分大小寫和順序）的最新回覆 |

CLI 以 markdown 引言區塊（每行前加 `> `，空行只加 `>`）開始下一個提示詞，下面留一個空行。刪掉你不需要的引用行，在下面打你的回應，然後按 Enter；Ctrl+C 會丟棄草稿。未知的編號，或沒有任何回覆包含的詞，會回傳錯誤。其他用戶端取得 `command_type: "reply"`，帶有 `number`、`timestamp`（Unix 秒）、`lines` 和 `quote` 文字，不會替它們預先填入任何內容。

在 CLI 裡挑選：

- 在 `/reply ` 之後按 Tab，會出現最新在前的回覆選單。每一列像回覆本身的摘要：送出時間、長度，以及一行開頭文字，例如 `4m ago    14 lines  You're right — I can launch…`。輸入文字按內容篩選，輸入數字按回覆編號篩選。選取一列會在提示詞留下 `/reply N`，按 Enter 引用它。
- 在任何提示行開頭輸入 `>`，改成引用單一行。選單列出所有回覆中不重複的行，最新在前，每行前面標示該回覆的時間；輸入文字可以縮小範圍，顯示前 50 個符合項目。空行和程式碼圍欄行會排除。選取一行會插入 `> line` 並換行，再輸入一個 `>` 就引用下一行。行中間輸入的 `>`（像 `->` 或 `a > b`）維持普通文字。
- 選單有符合項目時，Enter 取用反白項目。Esc 關閉選單。

引用行在提示詞和送出的訊息裡會以淡色顯示。

```text
/reply
/reply 3
/reply parser fix
```

### `/done [INSTRUCTIONS]`

**略過所有自動門檻、冷卻和費用保護**，強制壓縮對話脈絡，然後告訴已連接的外掛工作階段重新開始。用它在完成一段工作之後手動回收脈絡。

- 強制壓縮不保留任何注入的技能，包括環境變數載入的技能。
- 在摺掉任何內容之前，octomind 會通知已連接的外掛；摺疊成功後，外掛的工作階段重新開始。Octomind 本身不再萃取任何經驗，詳見[學習](../usage/13-learning.zh-tw.md)。
- 它**不會**動到進行中的計畫，也不會自動提交。

```text
/done
/done Now review the error handling.
```

## 媒體

### `/image [PATH]`

附加影像供 AI 分析。帶路徑時附加該路徑的影像檔；不帶路徑時附加剪貼簿裡的影像（剪貼簿沒有影像就什麼都不做）。需要支援視覺的模型。

```text
/image screenshot.png
/image /path/to/diagram.jpg
/image
```

### `/video [PATH]`

附加影片供 AI 分析。需要支援影片的模型。不帶路徑時，檢查模型支援後回傳未附加狀態。兩個媒體指令都會回報附加狀態、路徑和任何錯誤；附件會隨你下一則訊息送出。

```text
/video demo.mp4
```

### `/copy [SCOPE]`

把工作階段文字複製到剪貼簿。不帶參數時原樣複製上一則助理回覆。範圍參數可以選取更多內容，並依工作階段順序以帶 markdown 標籤的區塊呈現：

| 範圍 | 複製內容 |
|-------|--------|
| `last` | 上一則助理回覆（預設） |
| `assistant` | 每一則助理訊息 |
| `user` | 每一則使用者訊息 |
| `all` | 使用者和助理訊息交錯排列 |

工具呼叫、工具結果和系統管理的注入內容永遠不會複製。成功時回傳成功狀態和位元組長度；當範圍沒有選到任何東西或主機剪貼簿不可用時回傳 `copied: false`。未知範圍回傳列出有效值的錯誤。

```text
/copy
/copy all
```

## MCP 與工具

### `/mcp [ACTION]`

檢視 MCP 伺服器和它們的工具。工作階段的 `/mcp` 指令無法新增、啟用、停用或移除伺服器，它只有下面六個子指令：

| 動作 | 說明 |
|--------|-------------|
| `/mcp` 或 `/mcp info` | 預設：伺服器狀態，加上工具和簡短說明 |
| `/mcp list` | 依伺服器分組的工具名稱 |
| `/mcp full` | 完整工具資訊，包括參數 |
| `/mcp health` | 立刻檢查目前角色的每個外部伺服器。重新啟動掛掉的 stdio 伺服器，重新連接沒有即時連線的 HTTP 伺服器，冷卻時間和失敗上限與背景監控器相同 |
| `/mcp dump` | 傾印所有工具的名稱、說明和參數結構描述 |
| `/mcp validate` | 驗證工具參數結構描述 |

其他子指令回傳 `Invalid MCP subcommand`。

> 執行階段的伺服器管理（新增、啟用、停用或移除伺服器）是由 `mcp` 這個 **MCP 工具**（模型可以呼叫）完成的，不是由這個斜線指令。

```text
/mcp full
/mcp health
/mcp validate
```

## 指令

### `/run [COMMAND] [INPUT...]`

執行 `[[commands]]` 設定區段定義的自訂指令。不帶參數時列出目前角色可用的指令。後面的文字是輸入；沒有的話使用最近一則真正的使用者任務訊息。回傳指令名稱、執行狀態和指令結果。

執行前，`/run` 會做工作階段和請求的花費檢查。互動式的工作階段上限檢查可能詢問是否繼續；被拒絕、超過請求上限或檢查出錯都會阻止執行。

```text
/run reduce
/run reduce Summarize the current implementation decisions
```

> **多步驟工作流程**既可以在 shell 用 `octomind workflow <file.toml>` 執行，也可以在工作階段裡用 `/workflow <name> <input>` 執行 tap 工作流程。兩種入口請參閱[工作流程](../usage/09-workflows.zh-tw.md)。

### `/prompt [NAME]`

把 `[[prompts]]` 設定區段定義的提示詞範本注入工作階段收件匣；它會在下一輪迴圈**原封不動**地作為使用者訊息送出。不帶參數時列出可用的提示詞。目前沒有範本變數替換。

```text
/prompt review
/prompt explain
```

### `/plan [ACTION]`

顯示由執行環境掌管的結構化任務計畫。

| 用法 | 說明 |
|-------|-------------|
| `/plan` 或 `/plan show` | 顯示目前計畫、進度，以及壓縮保留的關鍵知識 |

**注意：** `/plan` 只做顯示。模型沒有計畫工具。只有當外掛建立、推進、修訂或完成計畫時計畫才存在；沒有外掛時，`/plan` 回報沒有計畫。

```text
/plan
```

### `/skill [NAME|PAGE|PATTERN [PAGE]]`

手動瀏覽所有已安裝 tap 代理的技能。用列出的 `namespace/name` 可以切換另一個命名空間的 tap 技能；這只會載入指示。自動啟用和啟動時預先載入仍然限定在所屬命名空間。詳見[技能](../usage/15-skills.zh-tw.md)。

| 用法 | 說明 |
|-------|-------------|
| `/skill` | 列出所有技能（啟用中的在前，其次依字母），每頁 15 個 |
| `/skill <name>` | 依列出的名稱切換技能。未知名稱回傳 `Skill not found`。 |
| `/skill <namespace>/<name>` | 以僅指示模式切換另一個命名空間的 tap 技能。 |
| `/skill <page>` | 顯示技能清單第 N 頁 |
| `/skill *pattern*` | 用 glob 樣式篩選技能 |
| `/skill *pattern* <page>` | 顯示篩選結果的第 N 頁 |

```text
/skill
/skill 1
/skill *review*
/skill *review* 2
```

用列出的精確技能名稱來切換，例如：

```text
/skill code-review
```

這個範例需要 `code-review` 出現在你的技能清單裡。

### `/schedule [SUBCOMMAND] [ARGS]`

直接控制內建的 `schedule` MCP 工具：排定一則訊息，在未來某個時間或下一次閒置時作為使用者訊息注入。功能和 MCP 工具相同，只是從聊天輸入操作。更廣泛的使用情境請參閱[排程任務](../use-cases/07-scheduled-tasks.zh-tw.md)。

| 用法 | 說明 |
|-------|-------------|
| `/schedule` 或 `/schedule list` | 列出所有待處理項目的 ID、觸發時間和倒數 |
| `/schedule remove <id>` | 取消排定項目（別名：`rm`、`delete`、`del`） |
| `/schedule add message="<text>"` | 排定一次性訊息在下次閒置時送出（預設 `when="idle"`） |
| `/schedule add when="<when>" message="<text>" [every="<interval>"] [description="<label>"]` | 排定新項目 |
| `/schedule edit <id> [when="..."] [message="..."] [every="..."] [description="..."]` | 更新既有項目（用 `every="none"` 清除重複） |
| `/schedule help` 或 `/schedule ?` | 顯示行內用法 |
| `/schedule message="Check progress"` | `add` 的簡寫；開頭是 `key=value` 就代表新增。 |

key=value 參數支援 shell 風格的引號，多個單字的值也能用：`when="in 1h 30m"`、`message='hello world'`。支援的 `when` 格式：`idle`（下次閒置時觸發，即沒有執行中的 tap 或背景工作）、`now`（立即觸發）、相對時間（`in 5m`、`in 1h30m`、`in 90s`）、時刻（`15:30`、`3:30pm`、`9am`，已過則是明天），或絕對時間（`2030-03-30 15:30`）。`every` 接受 `idle`（每次閒置都觸發）或和相對 `when` 相同的時長語法（`10m`、`1h`、`1h30m`）。`add` 同時省略 `when` 和 `every` 時，`when` 預設是 `idle`。

範例：

```text
/schedule add message="summarize what we just did"
/schedule add when="idle" message="run lint and report results"
/schedule add every="idle" message="remind me to commit"
/schedule add when="now" message="say the date" every="5m"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup reminder" every="1h" description="daily"
/schedule edit abc12345 when="in 1h"
/schedule remove abc12345
```

把 `abc12345` 換成 `/schedule list` 回傳的 ID。排程回應對每個操作包含 ID 或錯誤訊息；項目存在於目前的行程和工作階段中。

## 外掛提供的指令

外掛在連接時可以註冊斜線指令。它們出現在 `/help` 的 `plugin` 區段，以及 ACP 用戶端收到的指令清單裡。外掛指令和內建指令同名時，以外掛指令為準。Octomind 把參數送給外掛並顯示它回覆的文字；指令實際做什麼由外掛決定。

使用預設的 Besydr 外掛時，`/learning` 可以列出、顯示和刪除 Besydr 儲存的經驗，也能管理它產生的規則和技能（`/learning evolution`）。Octomind 不再有內建的 `/learning`。子指令和效果由 Besydr 說明：[學習](https://besydr.com/docs/learning)。沒有連接外掛時，這個指令不存在。

Besydr 也註冊了 `/board`，顯示專案的共享看板：`/board` 列出看板，`/board <board>` 列出它的項目（後續頁用 `page <n>`），`/board <board> <id>` 完整印出項目。

## 常見問題

- **為什麼沒有 `/learning`？** 這個指令由 Besydr 外掛提供，所以只有當 Besydr 連接到工作階段時才存在。詳見[學習](../usage/13-learning.zh-tw.md)。
- **為什麼媒體還沒送出？** 附件排在下一則使用者訊息；附加之後請再送出文字。
- **為什麼遠端的複製或分析失敗？** 剪貼簿和本機回送存取屬於 Octomind 主機。請使用你用戶端的附件或剪貼簿介面，如果本來就打算上傳記錄則用 `/share`。
- **為什麼 `/plan show` 沒有改變任務？** 計畫參數會被忽略，這個指令只顯示執行階段狀態。
- **為什麼 Enter 放進了一行回覆內容，而不是我自己的 `>` 文字？** 當 `>` 選單有符合項目時，Enter 取用反白行。先按 Esc 關閉選單，再按 Enter 就會送出訊息。
- **為什麼 `/reply` 沒有填入我編輯器的輸入欄？** 只有 CLI 提示詞會預先填入。ACP 和 WebSocket 用戶端把引用當資料接收，自行決定如何處理。

## 原始碼地圖

指令清單：[commands.rs](../../src/session/chat/commands.rs)。分派和輸出變體：[commands/mod.rs](../../src/session/chat/session/commands/mod.rs)，個別處理程式放在它旁邊。傳輸轉接層：[main_loop.rs](../../src/session/chat/session/main_loop.rs)、[acp/commands.rs](../../src/acp/commands.rs)、[acp/agent.rs](../../src/acp/agent.rs)、[websocket/server.rs](../../src/websocket/server.rs)。

## 另請參閱

- [CLI 參考](01-cli-reference.zh-tw.md)
- [設定參考](03-config-reference.zh-tw.md)
- [環境變數](04-environment-variables.zh-tw.md)
- [學習指南](../usage/13-learning.zh-tw.md)