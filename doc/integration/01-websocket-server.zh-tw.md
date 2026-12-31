# 遠端 AI 代理工作階段的 WebSocket 伺服器

你可以透過 Octomind 的 WebSocket 伺服器，讓網頁用戶端、聊天機器人和自動化工具以 JSON 框架執行遠端的 AI 代理工作階段。本指南說明伺服器的設定方式、用戶端範例和疑難排解。

## 快速開始

```bash
# Start server
octomind server --host 127.0.0.1 --port 8080

# Connect with websocat
websocat ws://127.0.0.1:8080
```

連線成功後，伺服器會送出一個歡迎用的 `status` 框架。請先建立或續接你的工作階段，等伺服器回報工作階段狀態之後，再送出提示詞。如果你使用 `websocat`，請把下面這些 JSON 物件逐行分開輸入：

```json
{"type":"session","request_id":"create-1","session_id":"my-session"}
```

在收到 `Session created: my-session` 或 `Session resumed: my-session` 之後，送出以下內容：

```json
{"type":"message","request_id":"message-1","session_id":"my-session","content":"Explain src/main.rs"}
```

`session` 框架會讓工作階段準備就緒，並啟動負責遞送排程結果和委派結果的背景任務。`message` 和 `command` 也可以直接載入已經存在的工作階段，但永遠不會建立不存在的工作階段。

## 啟動伺服器

```bash
octomind server --host 127.0.0.1 --port 8080 --sandbox
```

| 旗標 | 預設值 | 說明 |
|------|---------|-------------|
| `TAG` | `default`（`assistant`） | 代理名稱（例如 `developer`）或本機角色名稱 |
| `--host` | `127.0.0.1` | 綁定位址 |
| `--port`、`-p` | `8080` | 連接埠。設為 `0` 時會挑選一個可用的連接埠；啟動訊息 `WebSocket server started on ws://<addr>` 會印出實際綁定的位址 |
| `--sandbox` | 設定裡的 `sandbox`（`false`） | 把檔案系統寫入限制在目前工作目錄，以及 `~/.local/share`、`~/.npm` 和暫存資料夾等少數其他路徑 |
| `--allow-origin` | 無 | 允許連線的瀏覽器來源。可重複指定 |

| 環境變數 | 說明 |
|-------------|-------------|
| `OCTOMIND_SERVER_TOKEN` | 共用密鑰，每次握手都必須以 `Authorization: Bearer <token>` 提供它；沒有設定時不做任何認證。它只能透過環境變數設定，因此永遠不會出現在 `ps` 的輸出裡 |
| `OCTOMIND_MEDIA_ROOT` | `message` 附件的讀取位置（預設 `/home/octo/.octomind/media`） |

在 Unix 上，請先確認執行中的行程是 Octomind 0.80.2 或更新版本，因為舊版本收到 SIGHUP 時可能會直接結束。儲存設定檔之後，再對伺服器行程送出 `kill -HUP <pid>`。現有連線會保持開啟，進行中的回合沿用原本的設定，新的工作階段和之後的回合則使用通過檢查的新設定。監聽位址、允許的來源和連線權杖仍然需要重新啟動伺服器才會生效。詳見[重新載入設定](../usage/03-configuration.zh-tw.md#重新載入執行中的行程unix)。

## 認證

如果某個程式（例如桌面應用程式或編輯器）為了自己使用而啟動伺服器，它應該把 `OCTOMIND_SERVER_TOKEN` 設成每次執行都不同的隨機密鑰，並在每一次連線時送出這個權杖：

```bash
OCTOMIND_SERVER_TOKEN="$(openssl rand -hex 16)" octomind server --port 0
```

```
GET / HTTP/1.1
Authorization: Bearer <OCTOMIND_SERVER_TOKEN>
```

如果握手沒有帶上正確的權杖，伺服器會在送出歡迎框架之前以 `HTTP 401` 拒絕它。下面說明的 `Origin` 檢查會先執行：來源不在 `--allow-origin` 清單中的瀏覽器頁面，不論它送出什麼，都會以 `403` 拒絕；清單內的來源仍然需要提供權杖，否則會得到 `401`。

## 瀏覽器來源

伺服器會在握手時檢查瀏覽器來源，因為單靠監聽本機回送位址，擋不住你瀏覽器裡的網頁連進來。一旦連線被接受，它就能使用已設定的工具，也能讀取工作階段的回應。

因此，只要握手帶有的 `Origin` 標頭不在 `--allow-origin` 清單中，伺服器就會在送出歡迎框架之前以 `HTTP 403` 拒絕它：

```bash
octomind server --allow-origin http://localhost:3000 --allow-origin https://dashboard.example.com
```

來源會按照瀏覽器送出的內容做精確比對（包含通訊協定、主機和連接埠，結尾不加斜線）。原生用戶端（例如 `websocat`、下面的 Python 範例，以及沒有設定 Origin 標頭的用戶端）不會送出 `Origin` 標頭，因此不需要任何設定就能連線。

## 一個行程只代表一個身分

伺服器沒有「使用者」的概念。一個行程只代表一個身分：設定、MCP 伺服器行程和 OAuth 權杖都屬於整個行程，並由所有工作階段共用，所以每個工作階段發出的工具呼叫都使用同一組憑證。`session_id` 只是一個名稱，並不是密碼：任何連線都可以續接任何工作階段。

如果要服務多位使用者，請為每位使用者各執行一個行程，並讓每個行程使用獨立的 `OCTOMIND_DATA_DIR`。這樣在所有支援的平台上，各行程的設定、OAuth 狀態、工作階段、記錄和快取都會彼此分開。媒體檔案使用另一個根目錄，所以多人共用同一台主機時，也要一併設定 `OCTOMIND_MEDIA_ROOT`。如果你需要檔案系統層級的隔離，請使用不同的作業系統帳號或容器，因為執行階段的 socket 目錄是依作業系統使用者決定的，而不是依 `OCTOMIND_DATA_DIR` 決定。

```bash
OCTOMIND_DATA_DIR="$HOME/.octomind-alice" OCTOMIND_MEDIA_ROOT="$HOME/.octomind-alice/media" \
  octomind server --port 8081
```

## 記錄

記錄會寫入 `OCTOMIND_DATA_DIR` 下的 `logs/websocket-debug.log`。如果沒有另外指定，資料根目錄在 macOS/Linux 上是 `~/.local/share/octomind`，在 Windows 上是 `%LOCALAPPDATA%/octomind`。記錄檔會在啟動時開啟。設定中的 `log_level` 預設值是 `"info"`，而 `RUST_LOG` 會覆寫追蹤過濾器。追蹤過濾器目前會把無法辨識的值（包括設定中的 `"none"`）當成 `info`；要停用追蹤，請使用 `RUST_LOG=off`。

```bash
RUST_LOG=debug octomind server
```

如果要長期啟用除錯記錄，請在資料根目錄下的 `config/config.toml` 加入這個頂層鍵：

```toml
log_level = "debug"
```

## 通訊協定

用戶端和伺服器透過 WebSocket 以 JSON 訊息溝通。

### 用戶端到伺服器

**建立工作階段**（自動命名）：

```json
{
  "type": "session",
  "request_id": "req-003"
}
```

**建立工作階段**（指定名稱或續接）：

```json
{
  "type": "session",
  "request_id": "req-004",
  "session_id": "my-session",
  "cwd": "/home/me/projects/app",
  "role": "developer",
  "capabilities": ["elicitation_v1"]
}
```

`session_id` 是選填欄位。省略時，伺服器會建立一個自動命名的工作階段。如果你提供了名稱，而資料目錄下已有 `sessions/<session_id>.jsonl.zst`，伺服器就會續接磁碟上的這個工作階段；否則會以這個名稱建立新的工作階段。你可以從 `status` 回覆分辨是哪一種情況：`"Session created: <id>"` 或 `"Session resumed: <id>"`（`session` 訊息永遠不會呼叫 AI）。

`cwd` 是選填欄位，用來指定工作階段執行時所在的目錄，它必須是已經存在的絕對路徑。Octomind 依工作目錄解析的所有內容都會以它為準，包括 `AGENTS.md`、`.agents/`（防護規則、技能、工具），以及 MCP 伺服器用來區分狀態的專案 ID。這個值不會隨工作階段一起儲存，所以每次綁定都要送出。同一個伺服器可以同時承載位於許多不同目錄的工作階段；使用 `--sandbox` 時，寫入範圍仍然限制在伺服器自己的啟動目錄（再加上一般的資料和暫存路徑），因此請把工作階段的目錄放在啟動目錄底下。

`role` 是選填欄位，可以填代理標籤或角色名稱；由這次綁定**建立**的工作階段會使用它，而不是伺服器的角色。這個標籤只為該工作階段解析（並啟動它的 MCP 伺服器），之後就固定在該工作階段上，往後續接時仍然沿用。續接既有工作階段時，不論綁定內容怎麼寫，它都保留原本使用的角色；如果要切換，請使用 `role` 指令。如果角色無法解析，伺服器會回傳 `error`，而且不會建立任何東西。

`engine` 是選填欄位，用來指定伺服器所在機器上的另一個程式開發工具（例如 `claude`），由它執行這次綁定**建立**的工作階段。請參閱[外部引擎](#外部引擎)。

`resume` 是選填欄位，格式是 `{"stream": "<id>", "after": <stream_seq>}`，供原本正在讀取這個工作階段輸出、後來斷線的用戶端使用。請參閱[串流位置與續接](#串流位置與續接)。

`max_cost` 為選填：以美元計的花費上限，須大於 `0`，對每個回合單獨生效。超過上限後，回合會在下一次模型請求之前停止，其 `cost` 框架帶有 `end_reason`。下一則 `message` 以新的額度獲得回覆。在該工作階段中它取代 `max_request_spending_threshold`。每次綁定都要送出：不帶它的綁定會取消上限。已經在進行中的請求（包括委派代理的執行）不會被中斷。

`skills` 為選填：從第一則訊息起就啟用的技能名稱。用相同名稱再次綁定會維持啟用。無法載入的名稱會使綁定以 `Skill <name> not found` 被拒絕。

附加到執行中回合的綁定不會改變 `max_cost` 與技能。由外部程式執行的工作階段（`engine` 欄位）會拒絕這兩個欄位。

`capabilities` 是選填欄位，用來告訴伺服器這個用戶端實作了哪些功能。每次綁定都要送出。

- `elicitation_v1`：用戶端會回答 MCP 伺服器提出的問題（見下面的 [MCP 詢問](#mcp-詢問)）。如果沒有宣告它，工作階段會拒絕這些問題。回答問題的資格屬於目前擁有工作階段輸出的連線。
- `commands_v1`：這次綁定的確認訊息會在 `commands` 中列出工作階段可以執行的斜線指令（說明見下文）。

帶有 `resume` 的綁定會接手工作階段的輸出：從此之後，工作階段產生的每個框架都會送到這個連線，包括由另一個連線啟動的回合中尚未送出的部分。不帶 `resume` 的綁定，只有在沒有任何存活的連線擁有輸出時（原擁有者已斷線）才會接手；否則輸出仍留在原處，直到這個連線送出 `message` 或 `command`，此後它就讀取自己啟動的那一回合。

**取消**：停止工作階段正在執行的回合：

```json
{"type": "cancel", "request_id": "req-005", "session_id": "my-session"}
```

即使回合正在執行，伺服器也會讀取任何連線送來的 `cancel` 框架，並立即確認。回合會像你按下 Ctrl+C 一樣停止，並以平常的 `cost` 框架結束，該框架帶有 `"cancelled": true`（不會送出 `error` 框架）。它也能停止由工作階段自行啟動的回合（例如排程或委派結果）。如果沒有正在執行的回合，你只會收到確認訊息。

**關閉**：把工作階段從伺服器記憶體中卸載：

```json
{"type": "close", "request_id": "req-006", "session_id": "my-session"}
```

**詢問回應**：回答 MCP 伺服器提出的問題（見 [MCP 詢問](#mcp-詢問)）：

```json
{"type": "elicitation_response", "request_id": "req-007", "session_id": "my-session", "id": "e1", "result": {"action": "accept", "content": {"size": "L"}}}
```

長時間執行的伺服器會把每個綁定過的工作階段保留在記憶體中。`close` 會丟棄指定的工作階段以及它範圍內的所有狀態（包括排程和背景工作），並回覆一個 `status`，其 `data` 為 `{"command_type": "close", "was_loaded": true|false}`。工作階段記錄仍然保留在磁碟上，因此之後可以用 `session` 綁定續接它。如果工作階段正在執行回合，這個要求會以忙碌 `error` 拒絕。

`message` 和 `command` 框架只能用於已經建立的工作階段。如果你送出的 `session_id` 在記憶體和磁碟上都不存在，伺服器會回傳：

```json
{
  "type": "error",
  "message": "Session not found: my-session. Send a \"session\" message first to create or resume a session."
}
```

伺服器永遠不會因為收到 `message` 或 `command` 框架就自動建立工作階段。

**訊息**：送出使用者的輸入：

```json
{
  "type": "message",
  "request_id": "req-001",
  "session_id": "my-session",
  "content": "Explain the auth module"
}
```

**指令訊息**：執行工作階段指令：

```json
{
  "type": "command",
  "request_id": "req-002",
  "session_id": "my-session",
  "command": "mcp",
  "args": ["list"]
}
```

每一種用戶端框架的 `request_id` 都是選填的。如果你有提供，伺服器會在立即送出的 `ack` 框架和驗證錯誤中帶回它，讓用戶端不必只靠順序，就能知道哪一個輸入被接受、哪一個被拒絕。

**帶附件的訊息**：媒體檔案先透過其他管道上傳，訊息中再用不透明的 ID 參照它：

```json
{
  "type": "message",
  "session_id": "my-session",
  "content": "What is wrong with this screenshot?",
  "attachments": [
    {"id": "AbCdEf0123456789GhIjKlMn", "kind": "image", "media_type": "image/png", "name": "screenshot.png", "size": 1234}
  ]
}
```

`attachments` 是選填欄位。只要至少有一個附件，`content` 就可以是空的。`kind` 的值是 `image`、`video` 或 `audio`。`id` 必須剛好是 24 個 ASCII 英數字元，而且永遠不會被當成路徑解讀：伺服器會在媒體根目錄（`OCTOMIND_MEDIA_ROOT`，預設為 `/home/octo/.octomind/media`）中尋找名稱以 `<id>.` 開頭的檔案。寫入端必須把檔案存成 `<id>.<ext>`。副檔名不可省略，因為伺服器需要靠它偵測格式，檔案也才能在檔案介面中瀏覽。符合的檔案必須剛好只有一個，找不到或找到多個都會產生錯誤。它也必須是一般檔案（不接受符號連結）。在開啟任何檔案之前，伺服器會先確認工作階段的模型支援所需的模態（`image` 需要視覺能力，`video` 需要影片能力），否則會用 `error` 框架拒絕整則訊息。`audio` 附件目前只會檢查能否讀取，還不會轉送給模型。

要試用影像範例，請先在目前目錄放一個名為 `screenshot.png` 的真實 PNG 檔案，再使用你自己控制的媒體根目錄啟動伺服器（上面 JSON 中的 `size` 只是示意用的中繼資料，伺服器讀取的是實際檔案）：

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/AbCdEf0123456789GhIjKlMn.png"
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" octomind server
```

`command` 是斜線指令的名稱，開頭**不加** `/`（完整清單見[工作階段指令](../reference/02-session-commands.zh-tw.md)）。`args` 是選填欄位。指令通道只接受它認得的指令：未知的指令會回傳 `error` 框架，**不會**被當成自由文字送給 AI。如果你要送自由文字，請使用 `message` 框架。

`done` 指令（`/done`）會壓縮對話，並回覆一個帶有資料的 `status` 框架（`"Conversation compressed"` 或 `"Nothing to compress"`）。如果指令帶有引數，伺服器接著會把這些引數串接成文字，當作下一則使用者訊息處理：

```json
{"type":"command","session_id":"my-session","command":"done","args":["Summarize the remaining work"]}
```

**觀察**：讓這個連線成為伺服器上所有工作階段的唯讀觀察者（見[觀察者連線](#觀察者連線)）：

```json
{"type": "observe", "sessions": [{"session_id": "my-session", "stream": "3f9a0c6e2b7d41e8a5c09d6f1b2e7a34", "after": 41}]}
```

`sessions` 是選填欄位，每個工作階段填一個標記，說明先前的觀察者連線讀到哪裡。伺服器會以 `observing` 框架回覆 `observe`，而不是 `ack`。

### 並行

一個連線一次只處理一個用戶端框架；在處理期間送來的框架會排隊等待，之後依序執行。例外的是 `cancel`、`run_log`、`elicitation_response`、`oauth_response` 和 `oauth_start`：即使有其他框架正在執行，它們也會立即處理。`run_log` 不需要取得父工作階段的鎖。跨連線的情況則由每個工作階段各自的鎖控管：當某個工作階段正在處理另一個請求或收件匣工作時，針對它的 `message` 或 `command` 會被拒絕：

```json
{
  "type": "error",
  "message": "Session 'my-session' is busy processing another request. Please wait.",
  "request_id": "req-001"
}
```

忙碌錯誤會帶回被拒絕框架的 `request_id`（如果該框架沒有帶，就省略）。

如果整個伺服器正在處理的請求太多（請見[傳輸上限](#傳輸上限)），錯誤訊息會是 `WebSocket server is busy processing another request. Please wait.`，並帶有 `"code": "server_busy"`。被拒絕的框架沒有執行，請稍後再送一次。

送出下一個請求之前，請先等上一個請求完成。AI 回合一律以 `cost` 結束，即使它失敗（此時會先送出 `error` 框架）或被停止也一樣；指令則以帶有 `data` 的 `status` 或以 `error` 結束。帶引數的 `done` 會先送出指令狀態，之後才開始後續的 AI 回合，所以你還要等那一回合的 `cost`。如果 `message` 在回合開始前就被拒絕（工作階段不存在或忙碌中、附件無法讀取），只會收到帶有它 `request_id` 的 `error`，不會有費用框架。如果要同時處理不同的工作階段，請使用不同的連線。

回合不會依附於啟動它的連線。即使該用戶端斷線，回合仍會繼續執行，它產生的框架會保留到工作階段下一次綁定時（見[串流位置與續接](#串流位置與續接)）；在回合結束之前，送給該工作階段的其他框架都會收到忙碌錯誤。同一時間只有一個連線擁有工作階段的輸出，也就是送出啟動目前回合的 `message` 或 `command` 的那個連線，除非之後有另一個綁定接手（見上面的 `resume`）。背景回合（排程、委派結果）的輸出會串流給這個擁有者；如果沒有任何連線擁有輸出，伺服器就只把它保留下來。

### 伺服器到用戶端

伺服器在分派通過驗證的 JSON 框架之前，會先送出一個一般的 `ack`，但有幾個例外：`session` 要等綁定成功或失敗之後才確認，這樣它的 ack 才能回報串流位置；`observe` 收到的是 `observing`；`oauth_response` 和 `oauth_start` 會立即處理，不送一般的 `ack`。`ack` 只表示伺服器收到了，並不代表執行成功：

```json
{
  "type": "ack",
  "request_id": "req-001",
  "message_type": "message",
  "session_id": "my-session",
  "status": "received"
}
```

如果輸入中沒有 `request_id` 或 `session_id`，回覆中就省略該欄位。格式錯誤的 JSON 和驗證失敗不會產生 `ack`，而是產生 `error` 框架；唯一的例外是已成功解碼的 `run_log` 請求，它的驗證失敗會以帶有 `error` 欄位的 `run_log` 回覆。如果框架解碼成功但未通過通訊協定驗證，錯誤訊息會帶回 `request_id`。`message` 框架的錯誤同樣會帶回它；部分指令錯誤（包括未知指令）則不帶。回應串流不會帶回請求 ID，但結束 `message` 回合的 `cost` 框架會帶（見費用追蹤）。

`session` 框架的 `ack` 會另外帶有 `capabilities` 欄位，其他的 ack 則沒有：

- `message_attachments_v1`：`message` 框架可以帶 `attachments`。
- `session_control_v1`：伺服器接受 `cancel` 和 `close` 框架以及綁定中的 `role`，並且會在結束回合的費用框架上帶回請求的 `request_id`。
- `run_events_v1`：委派的 `tap` 執行有自己的即時事件串流，並支援用 `run_log` 重播。
- `stream_resume_v1`：工作階段的輸出帶有 `stream_seq`，而且綁定時可以使用 `resume`（說明見下文）。
- `elicitation_v1`：MCP 伺服器可以在工具呼叫進行中向使用者索取輸入（說明見下文）。用戶端要在 `session` 綁定中列出 `"capabilities": ["elicitation_v1"]` 才會啟用；沒有列出時，工作階段會拒絕所有詢問。
- `commands_v1`：在 `session` 綁定中列出它的用戶端，會在該次綁定的 ack 收到 `commands`，也就是工作階段可以執行的斜線指令清單。清單依照 `/help` 的順序排列，每一項的格式是 `{"name", "description", "hint"?}`。`name` 開頭不含 `/`，正是 `command` 框架要帶的值（自訂指令以 `run <name>` 列出）。`hint` 說明引數的格式，例如 `[provider:model]`，只有當指令不接受任何引數時才省略。只作用於 CLI 自身終端機的指令（`copy`、`reply`、`clear`、`new`、`image`、`video`、`analyze`、`exit`）不會列入。清單內容取決於工作階段所使用的設定，因此請在每次綁定的 ack 中重新讀取。沒有宣告這項能力時，ack 就不會有 `commands`。
- `observe_v1`：伺服器接受 `observe` 框架，並把該連線變成唯讀觀察者（見[觀察者連線](#觀察者連線)）。這項能力也會列在 `observing` 框架中。
- `engine_<id>_v1`：這台機器上每安裝一個[外部引擎](#外部引擎)就有一項，例如 `engine_claude_v1`。這項能力也會列在 `observing` 框架中。

```json
{"type":"ack","message_type":"session","session_id":"my-session","status":"received","capabilities":["…","commands_v1"],"commands":[{"name":"help","description":"Show this help message"},{"name":"model","description":"View or change current AI model","hint":"[provider:model]"}],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":0}
```

#### 供應商重試

`retry` 框架表示某個模型請求失敗了，回合正在等待重試。`purpose` 是 `main` 或 `compression`（壓縮決策和摘要）。`provider` 和 `model` 指出 Octomind 實際送出的請求；像 `octohub:auto` 這類代理別名是在上游解析的。`attempt` 是重試次數，從 1 起算；`max_retries` 不包含原始請求。`reason` 是簡短的失敗原因，例如 `HTTP 503`、`connection error` 或籠統的 `request failed`，其中不含回應本文或憑證。用戶端可以直接顯示 `message`。retry 框架不會結束回合。

```json
{"type":"retry","purpose":"compression","provider":"octohub","model":"auto","attempt":1,"max_retries":1,"delay_ms":30000,"reason":"request failed","message":"Model request failed [compression, octohub:auto] (request failed) — retrying in 30s, retry 1/1","session_id":"my-session","stream_seq":7}
```

#### 串流位置與續接

載入到伺服器行程中的每個工作階段都有一條輸出**串流**，以不透明的十六進位 ID 識別；當行程重新啟動，或工作階段關閉後重新載入時，這個 ID 會改變。工作階段產生的每個框架（`assistant`、`thinking`、`tool_use`、`tool_result`、`cost`、`status`、`error`、`mcp_notification`、`skill`、`evolution`、`injected`、`retry`、`elicitation`）都帶有頂層欄位 `stream_seq`：每條串流各自從 1、2、3…… 依序遞增，中間不跳號，沒有任何連線綁定時產生的框架也計入。只用來回應某個連線上單一用戶端框架的框架則不帶這個欄位，包括 `ack`、`run_log`、綁定本身的 `status`、`close` 的回覆，以及在回合開始前拒絕框架的錯誤（忙碌、`Session not found`、附件有問題、`Internal error`、輸入格式錯誤或無效）。`run_event` 另有自己依各次執行編號的 `seq`。

```json
{"type":"assistant","content":"The auth module validates credentials.","session_id":"my-session","stream_seq":7}
```

綁定成功時，ack 會回報串流 ID，以及目前已指派的最大 `stream_seq`（尚未指派時為 0）：

```json
{"type":"ack","request_id":"bind-2","message_type":"session","session_id":"my-session","status":"received","capabilities":["message_attachments_v1","session_control_v1","run_events_v1","stream_resume_v1","elicitation_v1","commands_v1","observe_v1"],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":7,"resumed":true}
```

綁定失敗時，ack 不帶 `stream` 和 `stream_seq`。伺服器會保留每條串流最新的框架，每條串流最多 2 MiB 和 4096 個框架（超出時先丟棄最舊的；最新的框架不論多大都會保留）。斷線的用戶端可以帶上 `"resume": {"stream": "<id>", "after": <最後收到的 stream_seq>}` 重新綁定。當串流相符、該位置之後的框架都還保留著，而且這些框架能在一次重播中送完時（上限是 8 MiB 和 4096 個框架，也就是連線送出上限的一半，因此大於這個上限的單一保留框架永遠不會重播），ack 會帶有 `"resumed": true`，這些框架隨即依序送達，內容和第一次傳送時逐位元組相同，並排在綁定的 `status` 和任何新框架之前；之後串流繼續即時傳送，包括正在執行中的回合的剩餘部分。否則 ack 會帶有 `"resumed": false`，不重播任何內容，用戶端需要從自己的儲存空間重新載入狀態。只有在綁定要求續接時，ack 才會有 `resumed`。

成功的 AI 回合會以一連串框架的**串流**送達：零個或多個 `thinking`、`tool_use`、`tool_result` 和 `assistant` 框架，最後以一個 `cost` 框架收尾，表示回合結束。

在 `code` 呼叫（程式模式，見 [MCP 工具](../usage/07-mcp-tools.zh-tw.md#從腳本呼叫外部工具code-工具)）之後，它的腳本每呼叫一次工具，就會跟著送出一個 `tool_use` 框架和一個 `tool_result` 框架，分別在該次呼叫開始和結束時送出。它們的 `tool_id` 格式是 `<code tool_id>:<n>`，其中 `n` 依照腳本啟動呼叫的順序編號。

**助理回應：**

```json
{
  "type": "assistant",
  "content": "The auth module validates credentials and creates sessions.",
  "session_id": "my-session"
}
```

`step` 是助理框架的選填欄位，供外部工作流程的 JSONL 輸出使用；一般的 WebSocket 工作階段回應不會帶它。

**思考內容**（延伸思考模型）：

```json
{
  "type": "thinking",
  "content": "I will inspect the available tools first.",
  "session_id": "my-session"
}
```

**委派的代理執行（`run_events_v1`）：**

用戶端以 `session` 框架綁定父工作階段之後，每個綁定到它的連線都會收到 `tap(action="run")` 代理的 `run_event` 框架。這些框架一產生就送達，不論父回合正在執行，還是處於兩個回合之間，包括送出帶有 `pending_work: true` 的 `cost` 之後。用戶端斷線並不會讓記錄中斷；重新連線、綁定，再要求重播即可。tap 子代理的思考內容、文字和工具呼叫，不再以父工作階段的一般 `thinking`、`assistant`、`tool_use` 或 `tool_result` 框架送達。父代理自己的輸出，以及子代理最後交回收件匣的內容，仍維持原本的格式。CLI、JSONL 和 ACP 的 tap 輸出沒有改變。

```json
{"type":"run_event","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","seq":17,"event":{"kind":"assistant","content":"Checking the implementation…"}}
```

每個執行 ID 的 `seq` 從 1 開始，每發出一個事件就加一。續接同一個執行 ID 時，序號會接著往下編。`event` 是下列其中一種格式：

```json
{"kind":"prompt","content":"Review the implementation"}
{"kind":"assistant","content":"Response chunk"}
{"kind":"thinking","content":"Reasoning chunk"}
{"kind":"tool_use","tool":"read","tool_id":"call-1","params":{"path":"src/main.rs"}}
{"kind":"tool_result","tool_id":"call-1","content":"File contents","success":true}
{"kind":"usage","cost":0.12,"input_tokens":1200,"output_tokens":300}
{"kind":"status","status":"running"}
{"kind":"status","status":"failed","error":"Failure details"}
```

啟動時的狀態是 `running`，結束時是 `done`、`failed` 或 `cancelled`。`error` 是選填欄位。提示詞事件的內容是送給子代理的任務，第一回合和每次續接的回合都會有。工具結果只包含最終的更新。用量反映子代理累計的 `octomind.usage` 中繼資料。無法對應成執行事件的更新會寫入記錄後略過，它不會讓執行停止，也不會阻擋後續事件的串流。

你不必等父回合結束，就可以要求重播：

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","request_id":"log-1"}
```

有效的請求會先收到一般的 `ack`，接著收到：

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","status":"running","source":"live","seq":3,"truncated":false,"events":[{"kind":"status","status":"running"},{"kind":"prompt","content":"Review the implementation"},{"kind":"assistant","content":"Checking…"}],"request_id":"log-1"}
```

如果該次執行仍在父行程的登錄表中進行，`source` 會是 `live`。快照會把連續的助理或思考片段合併在一起。每次執行的緩衝區上限是 4 MiB 內容或 4096 個事件；必要時會丟棄最舊的事件，並把 `truncated` 設為 `true`。執行的終止事件送出後，即時緩衝區就會釋放。續接執行時，該回合會使用全新的緩衝區。

即時快照和它的 `seq` 是和事件發送以原子方式一起擷取的。在重播回覆尚未到達之前，請先暫存收到的該次執行的 `run_event` 框架。套用快照之後，丟棄 `seq` 小於或等於回覆中 `seq`（即 `seq <=`）的暫存框架和即時框架，再依序套用序號較大的框架。這樣即使事件比回覆先到，也不會出現缺漏或重複的片段。當 `truncated: true` 時，表示快照明確省略了較舊的內容。

否則 `source` 是 `disk`：伺服器使用既有的工作階段載入器讀取 `<sessions dir>/<run_id>.jsonl.zst`。儲存的使用者、助理、思考、工具呼叫和工具結果訊息會對應成相應的事件；系統訊息和標記會略過。磁碟重播呈現的是載入器還原後的對話（包括壓縮和還原的邊界），內容和事件數量的上限與即時快照相同。觸及上限的回覆會設定 `truncated: true`。目前保存下來的工具訊息沒有成功與否的欄位，因此來自磁碟的 `tool_result` 事件會省略 `success`；用戶端不可以把欄位缺少解讀為成功。如果父行程的登錄表知道狀態，就採用登錄表的值，否則為 `unknown`；不知道 `role` 時則省略該欄位。`seq` 是保留下來的執行紀錄最後觀察到的序號，沒有這類紀錄時為 0。如果你提供了 `request_id`，回覆會帶回它。如果工作階段有記錄用量，最後會有一個 `usage` 事件列出總量（費用包含這次執行自己再委派出去的部分）；沒有記錄用量的工作階段則不會發出這個事件。

如果請求帶有 `"summary":true`，回覆的欄位相同，但 `events` 只包含最新的 `usage` 事件（沒有已知用量時為空），而且 `truncated` 是 `false`。不支援這個欄位的舊版伺服器會忽略它，並送出完整記錄。

執行 ID 必須符合系統產生的格式 `tap-<role-slug>-<6 個小寫十六進位字元>`。驗證失敗和重播失敗都以帶有 `error` 欄位的 `run_log` 回覆，絕不會使用回合層級的 `error` 框架。無效的 ID 會直接拒絕，不送 `ack`；有效的請求則會在重播之前先收到 `ack`。失敗的回覆會帶回工作階段 ID、執行 ID 和選填的請求 ID，省略 `role`，格式如下：

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-missing-000000","status":"unknown","source":"disk","seq":0,"truncated":false,"events":[],"error":"run not found: tap-missing-000000","request_id":"log-1"}
```

成功的回覆不含 `error`。如果既沒有即時資料，也沒有工作階段檔案，錯誤訊息是 `run not found: <id>`。重播失敗不會把仍在進行中的父回合標記為失敗。

**工具執行：**

```json
{
  "type": "tool_use",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "params": {"action": "list"},
  "session_id": "my-session"
}
```

**工具結果：**

```json
{
  "type": "tool_result",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "content": "No capabilities installed in any tap.",
  "success": true,
  "session_id": "my-session"
}
```

**費用追蹤**：所有計數器和費用都是整個工作階段的累計值，而不只是這一次請求：

```json
{
  "type": "cost",
  "session_tokens": 9500,
  "session_cost": 0.0,
  "input_tokens": 5000,
  "output_tokens": 1000,
  "cache_read_tokens": 3000,
  "cache_write_tokens": 500,
  "reasoning_tokens": 0,
  "session_id": "my-session"
}
```

`session_cost` 一律是數字。價格未知的請求以 `0` 計算，此時事件會帶有 `unpriced: true`。

`end_reason` 只出現在被綁定的 `max_cost` 停止的回合上，值為 `cost_limit`。

`pending_work: true` 表示這個回合留下了一些工作，它們之後會自行串流出後續的回合；`cancelled: true` 表示回合是被 `cancel` 框架停止的。兩者為 false 時都會省略。

`request_id` 帶回的是啟動這個回合的用戶端框架 ID，也就是這個費用框架所結束的回合。由工作階段自行執行的回合（在 `message` 之前先處理掉的注入工作，或背景收件匣回合），費用框架不帶這個欄位，因此用戶端可以精確比對自己請求的結束點，而不必數費用框架。每個回合都以自己的費用框架收尾：失敗的回合會先送出 `error` 框架，被 `cancel` 停止的回合則不會送出 `error` 框架。

**狀態：**

```json
{
  "type": "status",
  "message": "Command '/mcp list' executed successfully",
  "session_id": "my-session",
  "data": { "command_type": "mcp" }
}
```

`session_id` 和 `data` 都是選填欄位。連線時的歡迎狀態不帶 `session_id`。指令完成的狀態一定帶有 `data`，內容是指令的中繼資料（一般處理的指令），或指令的結構化 JSON 結果（例如 `mcp list`、`info`）。用戶端可以藉此區分指令完成的狀態和連線或工作階段的狀態框架。

**錯誤：**

```json
{
  "type": "error",
  "message": "session_id cannot be empty",
  "request_id": "req-001"
}
```

只有當伺服器能把錯誤對應到用戶端提供的 ID 時，才會帶有 `request_id`。

**MCP 通知：**

```json
{
  "type": "mcp_notification",
  "server": "filesystem",
  "method": "notifications/tools/list_changed",
  "params": {},
  "tool_id": "call_123"
}
```

`tool_id` 是選填欄位，只有當 MCP 進度權杖能對應到某次工具呼叫時才會出現。

**技能生命週期：**

```json
{
  "type": "skill",
  "action": "activate",
  "name": "programming-rust",
  "trigger": "file(Cargo.toml)",
  "session_id": "my-session"
}
```

**有依據的行為演化生命週期**（這個框架仍有定義，但目前的 octomind 程式碼不會產生它）：

```json
{
  "type": "evolution",
  "action": "promoted",
  "id": "evo-schema-check-a1b2c3d4",
  "name": "evolved-schema-check-a1b2c3",
  "kind": "validator",
  "state": "active",
  "scope": { "project": "octomind", "domain": "developer" },
  "session_id": "my-session"
}
```

演化使用專屬的事件，而不是帶有 `data` 的 `status`，因為既有的用戶端會把帶資料的狀態當成指令完成。

**注入訊息**：由使用者以外的來源加入工作階段的訊息，會在 AI 處理它之前送出：

```json
{
  "type": "injected",
  "source_kind": "schedule",
  "source_label": "schedule abc12345",
  "content": "Run the test suite",
  "session_id": "my-session"
}
```

`source_kind` 是下列之一：`schedule`、`monitor`、`background_job`、`tap_run`、`skill`、`skill_validator`、`inject`、`webhook`、`guardrail_hook`、`guardrail_validator`。

工作階段載入之後（不論是透過綁定，還是因為對磁碟上的工作階段送出 `message` 或 `command`），伺服器會為它執行一個背景監控器，直到工作階段卸載（`close`、`/exit`）為止。監控器負責監看工作階段收件匣（排程、背景代理、webhook、委派結果）。這些來源會在**沒有任何使用者提示詞的情況下非同步觸發**，先產生 `injected` 框架，接著是一般的 `thinking`／`tool_use`／`tool_result`／`assistant`／`cost` 串流。監控器屬於工作階段，而不是某個連線：即使所有用戶端都已斷線，定時或閒置排程，以及這之後才送達的委派結果仍然會執行，它們的框架會進入工作階段的串流。之後以 `resume` 綁定的用戶端可以讀到這些框架；[觀察者](#觀察者連線)則會即時收到。用戶端應該隨時準備處理伺服器送來的框架，而不只是在直接回應 `message` 的時候。

#### MCP 詢問

當 MCP 伺服器送出 `elicitation/create` 時，以 `elicitation_v1` 綁定的用戶端會收到 `elicitation` 框架。`params` 是 MCP 原本的請求，內容未經更動（`"mode":"form"` 時帶有 `message` 和 `requestedSchema`，或是網址模式）。如果問題屬於某個已知的工具呼叫，框架會帶有 `tool_id`。

```json
{"type":"elicitation","session_id":"my-session","id":"e1","server":"forms","tool_id":"call-1","params":{"mode":"form","message":"Pick a size","requestedSchema":{"type":"object","properties":{"size":{"type":"string"}}}}}
```

請用 `elicitation_response` 回答，其中帶上相同的 `id` 和 MCP 本身定義的結果格式（`action` 是 `accept`、`decline` 或 `cancel`；選擇 `accept` 時一併提供 `content`）：

```json
{"type":"elicitation_response","session_id":"my-session","id":"e1","result":{"action":"accept","content":{"size":"L"}}}
```

即使工作階段的回合正在執行，伺服器也會立即確認並套用這個回應。如果 `id` 沒有對應的待回答問題（已經回答過，或它的工具呼叫已經結束），你會收到帶回該回應 `request_id` 的 `error` 框架，其中含有 `"code": "elicitation_gone"`。請比對 code，而不是錯誤文字，因為代理伺服器可能會改寫文字：

```json
{"type":"error","message":"no pending elicitation 'e1'","request_id":"req-007","code":"elicitation_gone"}
```

問題只能由擁有工作階段輸出（見上面的 `resume`）、而且最近一次綁定列出 `elicitation_v1` 的連線回答；否則工作階段會拒絕問題。當具備這項能力的連線接手輸出時，伺服器會在綁定的 ack 和所有續接框架之後，重新送出每一個尚未回答的 `elicitation` 框架，因此用戶端要依 `id` 去除重複。當對應的工具呼叫結束、不再有任何存活的連線擁有輸出，或工作階段關閉時，問題就會結束，並以 `cancel` 作為回答。用戶端收到該回合的 `cost` 框架時，應該關閉所有還開著的表單。

#### MCP 瀏覽器 OAuth

受信任的 API 可以在綁定工作階段時，讓擁有輸出的 WebSocket 連線啟用這項功能：

```json
{"type":"session","session_id":"my-session","capabilities":["oauth_v1"],"oauth_redirect_uri":"https://octomind.run/oauth/callback"}
```

請傳入實際的瀏覽器回呼網址：必須是 HTTPS，或是本機開發時使用的回送位址 HTTP。網址中不可以包含憑證、查詢字串和片段。不要使用由不受信任的瀏覽器所指定的重新導向網址。重新綁定已載入的工作階段時，請保持網址不變。沒有宣告這項能力時，原有的登入行為不會改變。

授權請求（包括來自巢狀 tap 的請求）會送給每個以 `oauth_v1` 綁定主工作階段的連線，不論輸出由哪個連線擁有，其中任何一個都可以回覆。請原封不動地開啟 `url`；`via` 是選填欄位，在已知來源時標示發出請求的 tap 執行。

```json
{"type":"oauth_request","session_id":"my-session","id":"opaque-id","server":"calendar","resource":"https://calendar.example/mcp","url":"https://provider.example/authorize?...","via":"tap-run-id"}
```

在啟動期間或回合進行中回覆時，要帶上回傳的 state，以及 `code` 和 `error` 兩者中剛好一個。如果要略過登入，請送出 `"error":"access_denied"` 和請求網址中的 state。如果沒有人可以詢問，請送出 `"error":"interaction_required"`：工作會在沒有該伺服器的情況下繼續，這次嘗試以 `cancelled` 結束。

```json
{"type":"oauth_response","session_id":"my-session","id":"opaque-id","state":"provider-state","code":"provider-code"}
{"type":"oauth_result","session_id":"my-session","id":"opaque-id","server":"calendar","status":"connected"}
```

結果狀態有 `connected`、`cancelled`、`failed` 和 `expired`。每次嘗試最多等待五分鐘。OAuth 回應如果格式錯誤、無效、state 不符、已經使用過或已經過期，送出回應的 socket 會收到一個只有它看得到、code 為 `oauth_gone` 的 `error`，而且不會消耗任何待處理的請求。這個錯誤的 `request_id` 是回應中的 OAuth `id`，而不是回合 ID；只有當該 ID 由 1 到 128 個 ASCII 字母、數字、點、底線或連字號組成時才會帶上。斷線期間，授權流程仍使用先前協商好的瀏覽器路徑，並等待具備這項能力的擁有者。具備能力的擁有者重新綁定後，會收到尚未回答的請求，以及過去 60 秒內最多 32 筆結果。請依 `id` 去除重複；重新送出的結果只包含工作階段、請求 ID、伺服器名稱和狀態。這些私有框架不會出現在串流重播中，不會寫入聊天記錄或 tap 記錄，也不會送給觀察者。PKCE 和權杖交換留在原本發起的嘗試中，權杖永遠不會經過這個通訊協定。

使用者也可以稍後再登入，這時不需要有回合在執行。請保存請求中的 `server` 和 `resource`（MCP 伺服器的位址，選填）；當綁定的 ack 列出 `oauth_start_v1` 時，將它們連同你自己的 `id` 一起送出：

```json
{"type":"oauth_start","session_id":"my-session","id":"client-id","server":"calendar","resource":"https://calendar.example/mcp"}
```

這個過程不會呼叫模型。伺服器會先以你的 `id` 回傳 `oauth_request`，再回傳 `oauth_result`；如果已經有有效的權杖，就只會收到結果。如果同一個伺服器還有請求在等待，則會改以它自己的 `id` 重新送出那個請求。工作階段的下一個回合就能使用該伺服器的工具。如果收到 code 為 `oauth_unavailable`、`request_id` 為你的 `id` 的 `error`，表示無法在這裡開始登入：框架無效、工作階段沒有載入，或者這個連線沒有以 `oauth_v1` 綁定該工作階段。

#### 外部引擎

工作階段可以交給另一個程式開發工具執行，而不是由 octomind 自己執行。這個工具使用它自己的登入、自己的模型和自己的工具。[外部引擎](06-outside-engines.zh-tw.md)提供完整的用戶端、各個程式的登入方式，以及它們之間的差異。建立工作階段時，請在 `engine` 中指定該程式：

```json
{"type":"session","session_id":"my-session","engine":"claude","cwd":"/home/me/projects/app","role":"developer"}
```

| `engine` | 程式 | `PATH` 中必須有的指令 |
|----------|---------|--------------------------------|
| `octomind`（沒有填寫時也是它） | octomind 自己 | 無 |
| `claude` | Claude Code | `claude` |
| `codex` | Codex | `codex-acp` |
| `antigravity` | Antigravity | `agy` |
| `opencode` | OpenCode | `opencode` |
| `pi` | Pi，不支援 Windows | `pi-acp` 和 `pi` |

工作階段的引擎和 `cwd` 在建立之後就不再改變。每次綁定都要送出相同的 `engine`：省略它或指定另一個引擎的綁定會被拒絕。這個程式對機器有完整的存取權，而且從不要求許可。octomind 會把角色的 `system` 文字加進它的指示，並提供該角色的 MCP 伺服器的工具給它，但不提供 octomind 自己的工具。

框架與上面說明的相同，差別如下：

- `cost` 帶有程式回報的權杖數。`session_cost` 一律是 `0`，因為使用者是付費給程式的廠商。
- 當程式自己開始一個回合時（例如某個背景指令結束之後），會由一個 `source_kind` 為 `background_job` 的 `injected` 框架開啟。
- 回合執行期間，即使程式沒有任何輸出，每分鐘也會收到一個不帶 `data` 的 `status`。
- 程式向使用者提出的問題是一個 `elicitation` 框架。
- 可用的指令只有 `model` 和 `effort`。回應中的 `new_model` 是程式自己的模型 id，在程式使用預設模型時為空。在回合的 `cost` 之後，如果作答的模型與先前不同，會有一個 `model` 狀態說明是哪個模型。

程式會隨第一則訊息啟動。當機器的記憶體容不下更多程式時，伺服器會結束閒置最久的那一個；對 `cancel` 在五秒內沒有反應的程式也會被結束。下一則訊息會從程式自己的檔案繼續這段對話。

這類工作階段的錯誤帶有 `code`。回合期間發生錯誤之後，會照常收到該回合的 `cost`。

| `code` | 意義 |
|--------|---------|
| `engine_unavailable` | octomind 不認識這個引擎，或它的程式沒有安裝 |
| `engine_sign_in` | 使用者需要登入這個程式，或給它一組金鑰 |
| `engine_limit` | 使用者自己在程式廠商的帳戶額度已用完 |
| `engine_session_lost` | 程式裡已經沒有這段對話 |
| `engine_failed` | 其他任何情況，以程式自己的話說明 |

#### 觀察者連線

觀察者只記錄伺服器上各工作階段的活動，不會操控其中任何一個：一個觀察者連線可以看到每個工作階段的輸出，包括沒有任何用戶端綁定時執行的回合。請在連線綁定任何工作階段之前送出一次 `observe`（綁定之後再送，會以 `observe must come before any session bind on a connection` 拒絕，因為擁有工作階段輸出或負責回答其問題的連線，無法放棄這個身分）；此後該連線在整個存續期間都是觀察者。在這個連線上送出任何其他用戶端框架（`session`、`message`、`cancel`、第二次的 `observe` 等），都會收到 `{"type":"error","message":"observer connections are read-only"}` 回覆，而連線仍保持開啟。觀察者永遠不擁有工作階段的輸出、不回答詢問，也不算作已綁定的用戶端。觀察者的數量沒有限制，每個觀察者都會收到所有內容。

伺服器會送給觀察者下列框架：

1. `observing`，一定排在最前面，帶有和綁定 ack 相同的 `capabilities` 清單（包含 `observe_v1`）：

   ```json
   {"type":"observing","capabilities":["message_attachments_v1","…","observe_v1"]}
   ```

2. 針對伺服器上每一條開啟中的串流，先送出 `stream_open`，接著送出該串流的重播內容。之後才開啟的串流（某個工作階段被載入時），會在它的第一個框架之前送出 `stream_open`，其中 `last_seq` 是 0、`gap` 是 false：

   ```json
   {"type":"stream_open","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","last_seq":41,"gap":false}
   ```

3. `observed`，工作階段串流中每一個有編號的框架都會以它包裝送出，不論是重播還是即時的。`frame` 就是已綁定用戶端讀到的原始框架，包含 `stream_seq`：

   ```json
   {"type":"observed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","frame":{"type":"assistant","content":"Done.","session_id":"my-session","stream_seq":42}}
   ```

4. `stream_closed`，在工作階段卸載時（`close`、`/exit`）送出。重新載入該工作階段會開啟一條新的串流：

   ```json
   {"type":"stream_closed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34"}
   ```

同一個工作階段的框架會依序到達，重播內容和即時框架之間銜接完整，沒有缺漏，也沒有重複。重播內容來自和 `resume` 綁定相同的 2 MiB 保留區：

- 如果你為該工作階段提供了標記，而且 `stream` **相同**，伺服器會重播保留區中 `stream_seq` 大於 `after` 的框架。如果保留區中最舊框架的編號大於 `after + 1`，`gap` 會是 `true`：表示保留區丟棄了觀察者還沒看過的框架，請記下 `after` 到第一個重播的 `stream_seq` 之間的輸出已經遺失。
- 如果沒有提供標記，或標記中的 `stream` 不同（工作階段重新載入過，或伺服器重新啟動過），伺服器會重播保留區中的所有框架。如果最舊的保留 `stream_seq` 大於 1，`gap` 會是 `true`。

一次 `observe` 總共最多重播 8 MiB 和 4096 個框架，也就是連線送出上限的一半，所以重播內容一定送得出去。如果某條串流的框架放不下，就只重播最新的部分，並把 `gap` 設為 `true`（完全沒有重播任何框架的串流也一樣）。沒有重播的框架之後不會再補送，請和保留區丟棄的框架一樣，把這段範圍記為遺失。因此，大小超過整個配額的單一保留框架，永遠不會重播給觀察者。

觀察者的送出上限和其他連線相同。跟不上速度的觀察者會被中斷連線，它應該帶著標記重新連線。用來回應單一用戶端框架的框架（`ack`、`run_log`、綁定狀態）只屬於送出請求的連線，觀察者永遠看不到。

## 用戶端範例

### JavaScript／TypeScript

```typescript
// Start the server with --allow-origin matching your page's origin.
const ws = new WebSocket('ws://127.0.0.1:8080');
let sessionId = '';
let promptSent = false;

ws.onopen = () => {
  ws.send(JSON.stringify({
    type: 'session',
    request_id: 'create-1',
    session_id: 'my-session'
  }));
};

ws.onmessage = (event) => {
  const msg = JSON.parse(event.data);
  switch (msg.type) {
    case 'status':
      if (msg.session_id && !promptSent) {
        sessionId = msg.session_id;
        promptSent = true;
        ws.send(JSON.stringify({
          type: 'message',
          request_id: 'message-1',
          session_id: sessionId,
          content: 'Explain the auth module'
        }));
      }
      break;
    case 'assistant':
      console.log('AI:', msg.content);
      break;
    case 'tool_use':
      console.log('Tool:', msg.tool, msg.params);
      break;
    case 'cost':
      console.log('Turn complete; session tokens:', msg.session_tokens);
      break;
    case 'error':
      console.error('Error:', msg.message);
      break;
  }
};
```

### Python

請先安裝用戶端需要的相依套件：

```bash
python3 -m pip install websockets
```

```python
import asyncio
import json
import websockets

async def main():
    async with websockets.connect('ws://127.0.0.1:8080') as ws:
        # Create session
        await ws.send(json.dumps({
            'type': 'session',
            'session_id': 'my-session'
        }))

        while True:
            msg = json.loads(await ws.recv())
            if msg['type'] == 'error':
                raise RuntimeError(msg['message'])
            if msg['type'] == 'status' and msg.get('session_id'):
                session_id = msg['session_id']
                break

        # Send message
        await ws.send(json.dumps({
            'type': 'message',
            'session_id': session_id,
            'content': 'Explain the auth module'
        }))

        # Process responses
        async for message in ws:
            msg = json.loads(message)
            if msg['type'] == 'assistant':
                print(f"AI: {msg['content']}")
            elif msg['type'] == 'cost':
                break
            elif msg['type'] == 'error':
                raise RuntimeError(msg['message'])

asyncio.run(main())
```

## 常見問題

| 症狀 | 要檢查什麼 |
|---------|---------------|
| 瀏覽器握手時收到 403 | 啟動伺服器時，用 `--allow-origin` 指定和頁面來源完全相符的值，做法見上文。 |
| 收到了 `ack`，卻沒有助理回覆的文字 | 指令是以帶有 `status.data` 的狀態表示完成；用戶端也要處理代表結束的 `error` 框架。 |
| 工作階段忙碌中 | 請等另一個連線的請求完成，或等背景工作結束。 |
| 附件找不到或不受支援 | 檢查目前設定的媒體根目錄、檔名中的唯一 ID，以及模型是否支援該模態。 |
| 介面閒置時卻收到事件 | 收件匣工作會產生未經請求的串流，用戶端要持續接收框架。 |
| MCP 工具的提問被拒絕 | 綁定時帶上 `"capabilities": ["elicitation_v1"]`，並回答 `elicitation` 框架。 |
| 二進位上傳遭到拒絕 | 請傳送 JSON 文字框架；媒體檔案要透過其他管道儲存，訊息中只送附件參照。 |

伺服器本身不提供 TLS。`OCTOMIND_SERVER_TOKEN` 會認證每一個用戶端；沒有設定它時，本機上的任何行程都可以連線。如果要部署給遠端使用，請使用具備認證功能的 TLS 代理伺服器，並為每個身分建立各自的行程邊界。

## 驗證

- `message.session_id` 和 `command.session_id` 必須是非空字串；`session.session_id` 是選填欄位，有提供時會傳給工作階段的設定流程
- `session_id` 必須是單純的名稱：含有 `/` 或 `\` 的值，以及 `.` 和 `..` 這兩個名稱，都會遭到拒絕

- `content` 不可以是空的，除非訊息至少帶有一個附件
- `request_id` 是選填欄位，但提供時不可以是空的，長度也不可超過 256 位元組
- 訊息的 `content` 上限是 10MB
- 附件的 `id` 必須剛好是 24 個 ASCII 英數字元
- 指令必須是非空字串（開頭不加 `/`）
- 指令的 `args` 是選填欄位
- `session.cwd` 有提供時，必須是已存在目錄的絕對路徑
- `session.role` 有提供時不可以是空的
- `session.resume` 有提供時，必須包含非空的 `stream` 和數值型的 `after`
- `cancel.session_id`、`close.session_id` 和 `run_log.session_id` 不可以是空的
- `elicitation_response.session_id` 和 `elicitation_response.id` 不可以是空的；`result.action` 必須是 `accept`、`decline` 或 `cancel`
- `run_log.run_id` 必須是系統產生的 tap 執行 ID

如果 JSON 框架格式錯誤，伺服器會回傳一個訊息以 `Invalid JSON:` 開頭的 `error`，而且連線**保持開啟**；驗證失敗時也是如此，所以用戶端可以修正後繼續傳送。

### 傳輸上限

除了內容驗證之外，傳輸層還另外強制執行以下限制：

- **框架和訊息的大小上限是 10MB。** 超過的框架或訊息會被 WebSocket 層拒絕。
- **每個連線的待處理輸入上限是 256 個框架或 10 MiB。** 超出的輸入會收到錯誤，若該輸入有提供 `request_id`，錯誤中會帶上它。已經排入佇列的框架維持原有順序；取消和詢問回應仍然可以使用。
- **每個連線的送出佇列上限是 8192 個緩衝框架或 16 MiB**，位元組上限也包含正在寫出的框架。超過任一上限的用戶端會被中斷連線；它正在執行的回合會繼續進行，輸出也會保留下來供串流續接。
- **最多 64 個開啟中的連線**，握手期限為 10 秒。超出的連線會等到有空位。在回合進行中關閉的連線，不必等回合結束就會讓出位置。
- **最多 64 個處理中的請求。** 執行中的訊息、指令或工作階段準備作業在結束之前都會計入，即使用戶端已經斷線。達到上限時，新的請求會以 `server_busy` 被拒絕。已載入的工作階段仍然可以綁定，除非這是它第一次帶 `oauth_redirect_uri` 綁定。
- **最多 128 個已載入的工作階段。** 即使達到上限，已存在的工作階段仍然可以重新連線。要再載入另一個，必須先對某個閒置的工作階段送出 `close` 框架；單純中斷連線仍會保留工作階段狀態和背景交回的結果。
- **沒有遮罩的框架會被拒絕。** 依照規格，用戶端框架必須經過遮罩，標準的用戶端程式庫會自動處理。
- **Ping/Pong：** 伺服器會用 `Pong` 回覆用戶端的 `Ping` 框架以維持連線，回合執行中也是如此。
- **Close：** 收到用戶端的 `Close` 框架後，伺服器會先回送自己的 close 框架，再結束 socket。

使用同一個作業系統執行階段目錄的 WebSocket 和 ACP 代理行程，會共用一個向量嵌入模型的擁有者行程。其他行程會連到這個擁有者，而不必自己載入模型權重。每個行程的向量快取最多保存 8192 個向量；這項服務最多接受 16 個並行用戶端，每行通訊協定訊息限制為 8 MiB，並把請求拆成每批 256 段文字。如果擁有者行程結束，用戶端會在傳輸失敗時重新選出擁有者，並把這個唯讀的推論請求重送一次。

## 另請參閱

- [ACP 通訊協定](02-acp-protocol.zh-tw.md)：另一種透過 stdio 的傳輸方式。
- [通訊協定原始碼](../../src/protocol.rs)和[伺服器原始碼](../../src/websocket/server.rs)。
- [CLI 旗標](../../src/commands/server.rs)、[路徑](../../src/directories.rs)和[記錄過濾器](../../src/logging/tracing_setup.rs)。

- [結構化輸出](../usage/11-structured-output.zh-tw.md)：JSONL 輸出模式使用相同的 `ServerMessage` 結構。
- [工作階段指令](../reference/02-session-commands.zh-tw.md)：可以透過 `command` 通道使用的指令。
