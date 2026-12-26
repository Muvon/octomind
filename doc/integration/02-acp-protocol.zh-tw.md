# ACP 通訊協定：把 Octomind 當作 Agent Client Protocol 代理執行

Agent Client Protocol（ACP，代理用戶端通訊協定）讓 Octomind 以透過標準輸入輸出溝通的 JSON-RPC 子代理方式執行，用於編輯器整合和代理之間的委派。

在本頁中，Octomind 是由另一個程式執行的代理。反過來的方向，也就是由 Octomind 為你的應用程式執行 Claude Code、Codex 等程式，
請參閱[外部引擎](06-outside-engines.zh-tw.md)。

ACP 提供下列功能：

- 透過標準輸入輸出的 JSON-RPC 通訊
- 工具執行與串流結果
- 斜線指令支援（公告的指令集），以及程式化呼叫用的[擴充指令](#擴充指令)方法
- 由宿主端注入 MCP 伺服器（Stdio／HTTP）
- 工作階段生命週期管理
- 透過 `_meta` 在頻道外回報[費用與 token 用量](#費用與-token-用量側頻道)

## 啟動 ACP 代理

```bash
octomind acp --name editor-session
```

| 旗標 | 說明 |
|------|-------------|
| `TAG` | 代理名稱或角色名稱。省略時使用 `default`（隨附值為 `assistant`）。 |
| `--readonly` | 只提供並執行 MCP `readOnlyHint` 註記為 true 的工具；沒有註記的工具視為會改動資料。唯讀工作階段無法委派。這個模式在整個工作階段中固定，續接時會還原。 |
| `--name`、`-n` | 下一次 `new_session` 偏好使用的工作階段名稱 |
| `--resume`、`-r` | 在 `new_session` 時依名稱續接特定工作階段 |
| `--resume-recent` | 在 `new_session` 時續接目前目錄最近一次的工作階段 |
| `--model`、`-m` | 覆寫所有工作階段的模型 |
| `--effort` | 覆寫所有工作階段的推理強度：`none`、`low`、`medium`、`high`、`xhigh` 或 `max` |
| `--sandbox` | 把檔案系統寫入限制在目前工作目錄，以及 `~/.local/share`、`~/.npm` 和暫存資料夾等少數其他路徑 |

代理從標準輸入讀取 JSON-RPC 訊息，並把回應寫到標準輸出。初始化完成的 ACP 執行環境會把診斷訊息送到資料目錄下的檔案：

| 檔案 | 內容 |
|------|----------|
| `acp-debug.log` | ACP 工作階段的追蹤輸出（由 `RUST_LOG` 或設定裡的 `log_level` 控制） |
| `acp-errors.jsonl` | 供程式分析通訊協定錯誤用的結構化 JSONL 錯誤收集檔 |
| `acp-init-errors.log` | 備援檔案：用來記錄日誌系統啟動*之前*就發生的失敗（追蹤或錯誤收集器的初始化），內容直接寫入，不做任何格式化。 |

資料目錄是 `OCTOMIND_DATA_DIR`，否則在 macOS/Linux 上是 `~/.local/share/octomind`，在 Windows 上是 `%LOCALAPPDATA%/octomind`；上面的檔案放在它的 `logs/` 目錄裡。標準輸出必須保留給 JSON-RPC 專用。請另外擷取標準錯誤，因為 CLI 或啟動階段的失敗可能在 ACP 日誌啟動之前就寫到那裡。

```bash
RUST_LOG=debug octomind acp --name editor-session 2>acp-startup.log
```

在 Unix 上，請先確認執行中的行程是 Octomind 0.80.2 或更新版本；舊版本收到 SIGHUP 可能會直接結束。然後在儲存設定之後，對 ACP 行程送出 `kill -HUP <pid>`。標準輸入輸出連線保持開啟，進行中的工作會繼續。新工作階段和下一個回合會使用已接受的變更。既有工作階段在套用[重新載入](../usage/03-configuration.zh-tw.md#重新載入執行中的行程unix)時會收到一則代理思考更新；被拒絕的重新載入請查看 ACP 記錄。

> WebSocket 伺服器和 ACP 代理都從同一組內部事件出發，所以工具呼叫帶的資訊相同。ACP 以 `session/update` 通知送出它們。事件內容請參閱 [WebSocket 伺服器](01-websocket-server.zh-tw.md)。

舉例來說，續接某個具名工作階段並覆寫它的模型：

```bash
octomind acp assistant --resume editor-session --model octohub:auto
```

或是續接宿主提供的目錄裡最近一次的工作階段：

```bash
octomind acp --resume-recent --sandbox
```

## 注入 MCP 伺服器

宿主在建立工作階段（`session/new` 或 `session/load`）時可以注入額外的 MCP 伺服器。注入的伺服器會和設定中的伺服器一起供該工作階段使用，讓編輯器能把專案專屬的工具（例如語言伺服器、專案資料庫）提供給 AI。

注入的語意如下：

- **傳輸方式**：接受 `Stdio` 和 `HTTP` 伺服器（逾時固定寫死為 30 秒，每個伺服器的工具篩選是空的；角色的工具篩選仍然適用）。`SSE` 和未知的傳輸方式會默默略過，只留下一行記錄。

- **以工作階段為範圍**：注入不會改動你的設定檔或基本設定。MCP 行程和工具登錄表仍在代理行程內共用，所以這樣並不會隔開憑證或行程。

- **依名稱去重**：名稱已經存在的伺服器不會重複加入。
- **被忽略的欄位**：注入的 Stdio `env` 和 HTTP `headers` 不會複製到 Octomind 的伺服器設定裡。請改在代理的環境或已設定的 MCP 伺服器中安排憑證。

如果有一個在本機監聽的既有 HTTP MCP 伺服器，建立時的內容如下：

```json
{"jsonrpc":"2.0","id":9,"method":"session/new","params":{"cwd":"/tmp","mcpServers":[{"type":"http","name":"project-tools","url":"http://127.0.0.1:9000/mcp","headers":[]}]}}
```

## 通訊流程

每個步驟都標明由誰執行：**（host）** 是編輯器或父用戶端，**（agent）** 是 Octomind。

1. **（host）** 以子行程啟動 `octomind acp [TAG]`。
2. **（host → agent）** `initialize`：宿主傳送它的能力；代理回覆 `ProtocolVersion::LATEST`、自己的能力、代理身分，以及一個 `octomind.dev` 擴充標記（見[代理能力](#代理能力)）。

3. **（host → agent）** `authenticate`：只有在提示詞以 `auth_required`（`-32000`）失敗時才需要。這發生在工作階段模型是 `octohub:*`、`OCTOHUB_API_KEY` 未設定，而且 `OCTOHUB_API_URL` 沒有指向自架 hub 的時候。未登入時仍然可以開啟工作階段、執行斜線指令，只有需要模型的提示詞會被拒絕。`initialize` 公告一個方法 `octomind-login`；用它執行 `authenticate` 會開啟瀏覽器進行 `octomind login` 裝置流程，確認代碼之後返回。其他供應商的憑證取自代理的環境或設定。

4. **（host → agent）** 建立工作階段：`session/new` 開始全新的工作階段；`session/load` 從磁碟續接指定的工作階段 ID。兩者行為差異見[工作階段建立細節](02-acp-protocol.zh-tw.md)。

5. **（host ↔ agent）** 訊息交換：宿主送出 `session/prompt`，代理以 `session/update` 通知串流回應。

6. **（agent → host）** 工具執行：代理以 `ToolCall` 更新宣告工具呼叫，並串流 `ToolCallUpdate` 結果。

7. **（host → agent）** 取消：宿主送出 `session/cancel`，進行中的提示詞回傳 `StopReason::Cancelled`。
8. **（host）** 關閉：送出最後一個請求後關閉標準輸入。代理會等有限時間內可完成的背景工作以及由此產生的收件匣回合結束，才關閉標準輸出並返回。請持續讀取標準輸出直到 EOF。沒有專用的關閉 RPC。

### 訊息交換範例

在專案目錄中使用下面這個 Python 用戶端。它會啟動代理、等待每個回應、印出更新，並使用回傳的工作階段 ID。每一行攜帶一個 UTF-8 的 JSON 物件。在待回應的訊息到達之前，請保持標準輸入開啟。

```python
import json
import os
import subprocess

agent = subprocess.Popen(
    ["octomind", "acp", "--name", "editor-session"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8", bufsize=1,
)

def request(number, method, params):
    agent.stdin.write(json.dumps({
        "jsonrpc": "2.0", "id": number, "method": method, "params": params
    }) + "\n")
    agent.stdin.flush()
    for line in agent.stdout:
        message = json.loads(line)
        if message.get("id") == number:
            if "error" in message:
                raise RuntimeError(message["error"])
            return message["result"]
        print(json.dumps(message))
    raise RuntimeError("ACP closed before replying")

try:
    request(1, "initialize", {"protocolVersion": 1, "clientCapabilities": {}})
    session = request(2, "session/new", {"cwd": os.getcwd(), "mcpServers": []})
    session_id = session["sessionId"]
    print(request(3, "session/prompt", {
        "sessionId": session_id,
        "prompt": [{"type": "text", "text": "Explain src/main.rs"}],
    }))
finally:
    agent.stdin.close()
    for line in agent.stdout:
        print(line, end="")
    agent.wait()
```

在後續的內容範例中，把 `editor-session` 換成宿主建立請求回傳的 `sessionId`。要續接那個已儲存的工作階段，請送出：

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"editor-session","cwd":"/tmp","mcpServers":[]}}
```

把 `cwd` 設成你希望工作階段使用的專案目錄絕對路徑。

### 費用與 token 用量側頻道

Octomind 不使用標準 ACP 的 `UsageUpdate` 變體。token 和費用用量改為在頻道外傳遞：一則 `SessionInfoUpdate` 通知，在通知的 `_meta` 裡帶一個 `octomind.usage` 物件：

```json
{"jsonrpc":"2.0","method":"session/update",
 "params":{"sessionId":"editor-session",
   "update":{"sessionUpdate":"session_info_update"},
   "_meta":{"octomind.usage":{
     "session_tokens": 12000,
     "session_cost": 0.0,
     "input_tokens": 9000,
     "output_tokens": 3000,
     "cache_read_tokens": 0,
     "cache_write_tokens": 0,
     "reasoning_tokens": 0,
     "unpriced": false
   }}}}
```

`session_cost` 統計價格已知的請求。當某個請求價格未知時，該物件還帶有 `"unpriced": true`，讓父代理知道金額並不完整。

一般的 AI 提示詞之後，代理還會發出通知中繼資料：

```json
{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"editor-session","update":{"sessionUpdate":"session_info_update"},"_meta":{"octomind.verified":false,"octomind.pending_work":false}}}
```

只有當外掛回報上一回合結束時工作已驗證，`octomind.verified` 才是 true；沒有任何外掛時是 false，有外掛但沒有給出判定時則不帶這個欄位。它並不代表每項任務要求都通過了。`octomind.pending_work` 表示還有未完成的非同步工作，它也出現在成功提示詞結果的 `_meta` 裡；光是 `end_turn` 並不表示背景工作已經完成。收件匣監控器在清空工作之後也會發出這個欄位，因此保持輸入開啟的用戶端可以觀察到背景工作何時閒置下來。

保留 ACP `_meta` 的用戶端可以讀取這個擴充；丟棄 `_meta` 的用戶端仍然收到一般的工作階段更新，只是收不到這個用量內容。

`octomind.evolution` 這個 `_meta` 物件仍然定義著，用於有根據的行為生命週期變更，帶有 action、id、name、kind、state、scope 欄位，但目前的 octomind 程式碼不會產生這些事件。

### 建立工作階段：`new_session` 與 `load_session`

兩種呼叫都以 `websocket` 輸出模式執行工作階段、合併用戶端注入的 MCP 伺服器（見[注入 MCP 伺服器](#注入-mcp-伺服器)），並啟動一個[背景收件匣監控器](#背景收件匣監控器)。差別在於挑選工作階段的方式：

- **`session/new`** 建立全新工作階段，而且在**第一次**呼叫時會用掉一次性的 CLI 覆寫 `--name`／`--resume`／`--resume-recent`。第一次呼叫之後這些覆寫就回到預設值，之後的 `session/new` 呼叫會忽略它們。

- **`session/load`** 永遠續接用戶端提供的那個工作階段 ID，從磁碟讀取。它不會動到一次性覆寫。

`--model` 的值套用到代理生命週期內建立或載入的**每一個**工作階段。

### 提示詞內容

`session/prompt` 的內容區塊依下列方式對應：

- **文字**區塊和資源文字依原本順序以換行串接。
- **內嵌文字資源**（包括編輯器用 @ 提及的檔案）變成以其 URI 為標籤的圍欄區塊。
- 帶本機 `file://` URI 的**資源連結**，只有當它的正規化路徑位於工作階段工作目錄內時，才會以 UTF-8 文字讀取。指向該目錄之外的路徑穿越和符號連結會被拒絕。不支援的 URI、缺少的檔案、目錄和無效的 UTF-8 會在提示詞中產生簡短說明，而不是默默丟掉。
- **影像**區塊全部以內嵌 base64 影像附件附加（使用各區塊的 `mimeType`）。
- 帶有 `video/*` MIME 類型的二進位**資源**區塊，會以影片附加（ACP 沒有原生的影片區塊）。所有影片依順序保留。音訊和其他二進位資源會被忽略。

內嵌和連結的文字共用每個提示詞的一份預算：`mcp_response_tokens_threshold`，和每個工具結果的 token 上限相同（預設 `20000`，`0` 表示停用）。超出預算的文字會截斷並附上說明，檔案讀取在剩餘預算用完時停止。一般文字區塊和媒體附件不會被截斷。

要附加本機的實際影像或影片，把下面的程式碼縮排到 Python 用戶端的 `try` 區塊裡、`finally` 之前（請選擇支援該模態的模型）：

```python
import base64
from pathlib import Path

image_data = base64.b64encode(Path("screenshot.png").read_bytes()).decode("ascii")
print(request(6, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Describe this screenshot"},
        {"type": "image", "mimeType": "image/png", "data": image_data},
    ],
}))
video_data = base64.b64encode(Path("clip.mp4").read_bytes()).decode("ascii")
print(request(7, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Summarize this clip"},
        {"type": "resource", "resource": {
            "uri": "file:///tmp/clip.mp4", "mimeType": "video/mp4", "blob": video_data,
        }},
    ],
}))
```

只有資源的提示詞會照常處理。如果提示詞沒有任何支援的內容，代理立即回傳 `StopReason::EndTurn`。

## 使用情境

### 編輯器整合

編輯器的啟動設定請參閱[編輯器整合](../usage/12-editor-integration.zh-tw.md)。

> 相容性提醒：用量和擴充資料是透過 ACP 的 `_meta` 傳遞的。轉發 `_meta` 的用戶端看得到它們；丟掉 `_meta` 的用戶端仍可運作，只是不呈現這些欄位。

### 代理委派

執行 tap 時，Octomind 扮演 **ACP 用戶端**：

1. 把選定的清單固定到新的執行 ID，並以這個綁定啟動一個 ACP 代理。本機設定角色無法取代選定的清單。
2. 送出 `initialize`（帶 `protocolVersion: 1`），**不會**呼叫 `authenticate`。
3. 送出 `session/new`，`mcpServers` 清單為空。
4. 送出 `session/prompt`，以單一文字區塊帶著任務。
5. 把每個 `agent_message_chunk` 的文字累積成結果，並把中間的 `session/update` 事件（思考、工具呼叫、工具結果）轉送到父行程的通知接收端，讓使用者即時看到子代理的進度。

6. 當 `octomind.pending_work` 為 true 時，等待未完成的非同步工作，然後回傳累積的文字（如果有任何 `session/prompt` 錯誤，就回報錯誤而不是空字串）。

`initialize` 有 30 秒逾時：代理一知道自己的角色就會回覆。`session/new` 沒有固定上限，因為它要啟動角色的 MCP 伺服器，每個伺服器有自己的 `timeout_seconds`；等待會在代理回覆、結束或執行被取消時終止。自訂的 ACP 執行檔必須先回覆這兩個請求才能收到任務。

tap 執行的代理，以及 `command` 為 `octomind acp <role>` 的 `[[commands]]` 項目，是在工作階段自己的行程內執行：跑在自己的執行緒上，用記憶體內管線而不是標準輸入輸出傳送相同的 ACP 訊息。不會啟動新行程，工作階段已經在執行的 MCP 伺服器會重複使用。當子行程會看到工作階段行程看不到的東西時，仍然會啟動子行程：

- 指令指向另一個程式，或另一個檔名的 octomind 執行檔；
- 代理處於沙箱（`--sandbox`，或其設定中 `sandbox = true`），或是以 `--resume-recent` 啟動；
- 它的 `workdir` 不是工作階段行程執行的目錄，因此會載入另一個 `.env`；
- 它的角色設定了一個 MCP 伺服器，名稱和工作階段行程中已執行的伺服器相同，但指令、網址或環境不同；
- 工作階段行程中已經有另一個代理用同樣的工作階段名稱在服務。

以這種方式服務的代理，和代理行程一樣把記錄寫到 `acp-debug.log`，而且絕不在終端機詢問：缺少 `{{INPUT:KEY}}` 值會讓執行失敗並指出是哪個鍵。和子行程有兩點不同：代理啟動的 MCP 伺服器會持續執行到工作階段行程結束，之後的執行會重用它；而且發行版本在 panic 時會直接中止，所以代理內部的 panic 也會結束工作階段行程。

對於 tap 代理執行，`tap(action="send", session="RUN_ID", prompt="...")` 會在既有的子代理連線上再排入一個普通的 `session/prompt`。提示詞在同一個子工作階段中依序執行。父行程在提示詞或背景工作進行中時保持輸入開啟，然後把已接受的提示詞清空處理完，才關閉輸入並回傳合併後的回覆。`send` 的結果只確認已排入佇列，並不表示完成。

## 背景收件匣監控器

ACP 工作階段會自動啟動一個背景任務，監控排程以及工作階段收件匣裡由內部排入的訊息，例如排程工作、背景代理、tap 執行、技能、監控器、分離的工作和防護規則回饋。ACP 不會啟動 `octomind run` 使用的 `octomind send` 或 webhook 監聽器。當訊息到達時：

1. 監控器取得工作階段（透過每個工作階段的互斥鎖，因此絕不會和使用者同時送出的提示詞互相競爭）。
2. 以 `UserMessageChunk` 把注入的訊息呈現給用戶端，前面加上來源標籤，例如 `[schedule abc12345] run the test suite`。

3. 讓訊息走完整的 AI 流程（工具呼叫、串流等等）。
4. 把回應串流回 ACP 用戶端。
5. 把工作階段歸還到集區。

提示詞路徑也會在新的使用者提示詞之前，把佇列中的收件匣工作以帶來源標籤的使用者區塊呈現出來。

監控器不做輪詢。它會把到期和閒置的排程項目排入佇列，然後等待下一個排程計時器或新的收件匣訊息。工作階段銷毀時它就結束。

## MCP 詢問（elicitation）

當 MCP 伺服器在工具呼叫途中向使用者要求輸入時，Octomind 會以 ACP 的 `elicitation/create` 請求轉給用戶端，範圍限定在該工作階段和觸發它的工具呼叫。這要求用戶端在 `initialize` 裡公告 `clientCapabilities.elicitation`：有 `form` 能力時轉送表單請求；URL 請求另外需要 `url` 能力。沒有這項能力時，詢問會被拒絕。用戶端的 `accept`（附內容）、`decline` 或 `cancel` 回答會原封不動地傳回 MCP 伺服器。

## 擴充指令

除了以提示詞送出的斜線指令之外，宿主也可以透過 ACP 擴充方法 `octomind/command`，以程式方式呼叫工作階段指令。

> 開頭的 `_` 是傳輸層上方法名稱的一部分。代理比對的是 `_octomind/command`。

在傳輸層上，方法名稱要加開頭的底線，指令要加開頭的斜線（和 WebSocket 指令不同）：

```json
{"jsonrpc":"2.0","id":8,"method":"_octomind/command","params":{"session_id":"editor-session","command":"/mcp","args":["list"]}}
```

**請求**（`CommandRequest`）：

| 欄位 | 型別 | 說明 |
|-------|------|-------|
| `session_id` | 字串 | 要在哪個工作階段執行指令 |
| `command` | 字串 | 要執行的指令，例如 `/info` |
| `args` | 字串陣列 | 選用參數（預設 `[]`） |

**回應**（`CommandResponse`）：

| 欄位 | 型別 | 說明 |
|-------|------|-------|
| `success` | 布林 | 指令是否執行成功 |
| `output` | JSON \| null | 指令的結構化輸出（如果有） |
| `error` | 字串 \| null | `success` 為 false 時的錯誤訊息 |

例如，已處理的指令可能回傳：

```json
{"jsonrpc":"2.0","id":8,"result":{"success":true,"output":null,"error":null}}
```

指令結果和回應的對應如下：

| 指令結果 | 回應 |
|----------------|----------|
| 已處理 | `success: true`、`output: null`、`error: null` |
| 已處理且有輸出 | `success: true`、`output` = 指令的 JSON |
| 離開，或 `/new` 之類的工作階段切換 | `success: true`、`output` = `{ "action": "exit" }` |
| 視為使用者輸入（未知指令） | `success: false`、`error` = `"Unknown command: <command>"` |

透過擴充方法執行的 `/done` 只做壓縮：它會忽略後面的 `args`。如果希望後面的指示也被處理，請在 `session/prompt` 中送出 `/done`。其他工作階段指令（例如 `/status`）兩種管道都能用：

```json
{"jsonrpc":"2.0","id":10,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/status agents"}]}}
```

## 取消

`session/cancel` 通知會要求目標工作階段停止進行中的操作。等待中的提示詞接著會回傳 `StopReason::Cancelled`，而不是 `StopReason::EndTurn`。代理只有一個執行緒，所以要等到執行中的操作下一次進入等待（例如等網路回應）時，停止才會生效。

在提示詞執行中送出取消時，不要帶 JSON-RPC 請求 ID：

```json
{"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":"editor-session"}}
```

同一個工作階段的提示詞和擴充指令等待同一把互斥鎖。取消是通知進行中的操作；API 失敗仍可能回傳 JSON-RPC 錯誤，而不是成功的已取消結果。

## 常見問題

| 症狀 | 要檢查什麼 |
|---------|---------------|
| 指令出現在編輯器裡，但在那裡沒有任何作用 | `/clear` 和 `/copy` 作用在代理所在的機器上。`/new` 只回報離開請求。 |
| 宿主在 `/exit` 之後一直等待 | `/exit` 只是回報意圖；要結束 ACP，請關閉子行程的標準輸入。 |
| Webhook 收不到任何請求 | ACP 沒有 `--hook` 旗標，也不會啟動 HTTP 監聽器；請使用 run 常駐程式。 |
| 找不到擴充方法 | 在傳輸層送出 `_octomind/command`，以及 `/info` 或其他帶斜線前綴的指令。 |
| 沒有用量或驗證資料 | 保留通知上的 `params._meta` 和結果上的 `result._meta`。 |
| 啟動時沒有回應 | 檢查上面三個記錄檔，以及擷取到的啟動階段標準錯誤。 |

## 代理能力

`initialize` 回應會公告下列內容：

- **通訊協定版本**：`ProtocolVersion::LATEST`（隨附的 `agent_client_protocol` crate 支援的最新版本）。

- **代理身分**：`agentInfo` = `{ name: "octomind", version: <crate version> }`。
- **工作階段管理**：`loadSession: true`，支援 `session/new` 和 `session/load`（依工作階段 ID 續接）。

- **提示詞**：`image: true`（內嵌 base64 影像）和 `embeddedContext: true`（內嵌文字資源和影片，詳見[提示詞內容](#提示詞內容)）。

- **MCP**：`http: true`，公告 HTTP 傳輸，讓用戶端提供 HTTP MCP 伺服器。**不支援** SSE，這類伺服器會默默略過。

- **取消**：可以取消進行中的提示詞。
- **擴充指令**：`_meta["octomind.dev"] = { commands: true }` 表示支援 `octomind/command` 擴充方法（見[擴充指令](#擴充指令)）。

## 公告的斜線指令

工作階段建立之後，代理會送出 `AvailableCommandsUpdate`，列出用戶端可以提供的斜線指令。名稱**不帶**開頭的 `/`（由用戶端在顯示時補上）。這是 ACP 公告的指令集，和完整的互動式 CLI 指令集不同：

| 指令 | 輸入提示 | 說明 |
|---------|-----------|-------------|
| `help` | — | 顯示可用指令 |
| `role` | `<role_name>` | 查看或變更目前角色 |
| `model` | `<provider:model>` | 查看或變更目前 AI 模型 |
| `done` | — | 強制壓縮對話脈絡；如果有能從工作階段學習的外掛，同時在背景啟動經驗萃取 |
| `info` | — | 顯示本工作階段的 token 和費用明細 |
| `clear` | — | 清除畫面 |
| `copy` | `[last\|assistant\|user\|all]` | 把上一則回覆複製到剪貼簿 |
| `context` | `[all\|assistant\|user\|tool\|large]` | 顯示工作階段脈絡 |
| `list` | `[page]` | 列出所有可用的工作階段 |
| `new` | `[title]` | 只回報離開請求；要建立工作階段請用 `session/new` |
| `rename` | `[title]` | 設定工作階段的顯示標題（不給標題則清除） |
| `reply` | `[N\|words]` | 把先前的某則回覆以引用文字傳回 |
| `run` | `<command_name>` | 執行指令層 |
| `workflow` | `<workflow_name> [input]` | 列出 tap 工作流程，或執行其中一個 |
| `mcp` | `[info\|list\|full\|health\|dump\|validate]` | 管理 MCP 伺服器 |
| `plan` | — | 顯示目前的計畫 |
| `prompt` | `[template_name]` | 管理提示詞範本 |
| `image` | `<path>` | 把影像附加到下一則訊息 |
| `video` | `<path>` | 把影片附加到下一則訊息 |
| `loglevel` | `[none\|info\|debug]` | 設定記錄層級 |
| `report` | `[day\|week\|month] [here]` | 產生本工作階段的詳細用量報告；`day`、`week`、`month` 依日期和專案涵蓋互動式 CLI 工作階段，`here` 只看目前專案 |
| `skill` | `[name\|pattern\|page]` | 列出、篩選或切換技能 |
| `effort` | `[none\|low\|medium\|high\|xhigh\|max]` | 查看或變更推理強度 |
| `schedule` | `[list\|add\|remove\|edit] [<id>] [when=...] [message=...] [every=...]` | 排定未來某個時間注入一則訊息 |
| `status` | `[agents\|monitors\|jobs]` | 顯示使用中的代理、MCP 工作和指令監控器 |
| `share` | — | 上傳工作階段並印出可分享的網址 |
| `analyze` | — | 印出工作階段的網頁檢視器網址；該網址只在代理所在的機器上有效 |
| `usage` | — | 顯示已登入 Octomind 帳號的花費和配額 |
| `login` | — | 啟動 Octomind 帳號登入流程 |
| `exit` | — | 回報要求離開；子行程的關閉仍由宿主掌管 |

依 ACP 規格，斜線指令是以普通的 `session/prompt` 文字送出的。代理在進入 AI 流程*之前*攔截任何以 `/` 開頭的提示詞，交給工作階段指令處理程式執行，並以 `agent_message_chunk` 串流回傳結果。`/done`（可以附帶後續指示，例如 `/done now write tests`）最先攔截：它壓縮對話、回報一段狀態，如果附有後續指示，就接著把它們當一般提示詞處理。

例如，透過提示詞管道要求 MCP 資訊：

```json
{"jsonrpc":"2.0","id":5,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/mcp list"}]}}
```

參數範例請參閱[工作階段指令](../reference/02-session-commands.zh-tw.md)。外掛可以把自己的指令加進清單。`/done` 會壓縮對話，能從工作階段學習的外掛還會一併啟動經驗萃取。`clear` 和 `copy` 在代理所在的機器上執行：不會清除你的編輯器，也不會複製到它的剪貼簿。`/reply` 以 JSON 文字回傳引用的回覆，它無法填入編輯器的輸入欄。

## 傳給下游 MCP 伺服器的工作階段脈絡

這**不屬於**和宿主之間的 ACP 握手，而是 Octomind 往下游傳給 MCP 伺服器的用戶端資訊。現代的 MCP 請求在每個請求上帶著它（即使共用連線，每個工具呼叫也會指明自己的工作階段）；舊式備援機制則在 `initialize` 帶上。兩種情況下，`capabilities.experimental.session` 都是下面的結構：

```json
{
  "capabilities": {
    "experimental": {
      "session": {
        "role": "developer",
        "spec": "general",
        "project": "3f9a2c71d04b8e65",
        "session_id": "editor-session",
        "workdir": "/home/me/my-project",
        "git": true,
        "shell": true,
        "context_epoch": 1760697600000000000
      }
    }
  }
}
```

`project` 是 `workdir` 經過雜湊的 `octolib::utils::path_to_id`，`workdir` 是工作階段的定錨目錄，`git` 表示 `workdir` 本身是否為 git 儲存庫根目錄，`shell` 表示工作階段能否呼叫該伺服器的 `shell` 工具，而 `context_epoch`（僅現代請求）會在模型失去先前收到的工具結果時改變。欄位細節和伺服器應遵循的規則，請參閱 [MCP 伺服器開發](../dev/03-mcp-server-development.zh-tw.md#提供給外部伺服器的工作階段資訊)。

## 另請參閱

- [ACP 實作](../../src/acp/agent.rs)、[擴充分派](../../src/acp/commands.rs)與 [CLI 旗標](../../src/commands/acp.rs)。

- [共用指令處理程式](../../src/session/chat/session/commands/mod.rs)與 [ACP 子行程用戶端](../../src/acp/driver.rs)。

- [WebSocket 伺服器](01-websocket-server.zh-tw.md)：JSON 框架傳輸與共用事件結構。
- [常駐模式與 Webhook 掛鉤](03-daemon-and-hooks.zh-tw.md)：用 `run` 做外部注入。
- [編輯器整合](../usage/12-editor-integration.zh-tw.md)：編輯器設定。
- [工作階段指令](../reference/02-session-commands.zh-tw.md)：指令參數與範例。
