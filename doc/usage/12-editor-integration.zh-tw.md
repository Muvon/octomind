# 編輯器整合：透過 ACP 使用 Neovim、Zed 和 JetBrains

本指南說明如何把支援 ACP 的編輯器或用戶端（例如 Neovim、Zed 或 JetBrains）連接到 Octomind，讓 Octomind 作為你的程式開發代理。內容涵蓋啟動指令、工作階段設定、MCP 注入、支援的提示詞內容，以及疑難排解。

## 開始使用

| 編輯器 | 啟動 ACP 代理的方式 | 章節 |
|--------|----------------------------|---------|
| Neovim | 由外掛設定的子行程 | [Neovim](#neovim) |
| Zed | 原生支援的外部 ACP 代理 | [Zed](#zed) |
| JetBrains IDE | AI Assistant 的外部 ACP 代理 | [JetBrains IDE](#jetbrains-ides) |

Octomind 以 ACP 代理的身分執行時，透過標準輸入輸出（stdio）使用 JSON-RPC 通訊：

```bash
octomind acp assistant
```

請把用戶端的執行檔設為 `octomind`，引數設為 `acp`、`assistant`。編輯器會把它啟動成子行程，並透過 stdio 上的 JSON-RPC 和它通訊。一般的 ACP 追蹤記錄會寫到資料目錄底下 `logs/` 子目錄的檔案裡。stdout 保留給 JSON-RPC 使用；如果在 ACP 記錄功能初始化之前就失敗，請查看行程的結束狀態和 stderr。

位置引數中的角色或標籤是選用的。省略時，代理會使用你設定中的預設角色（隨附的預設值是 `assistant`）。`TAG` 可以是：

- 你設定中的**本機角色名稱**，或
- 用標籤指定的 **tap 代理**：`<namespace>` 代表某個命名空間的基礎代理（例如 `developer`），`<namespace>:<variant>` 代表私有 tap 提供的變體（例如 `acme:reviewer`）。

當本機角色和 tap 代理同名時，本機角色優先。`<namespace>:default` 就是基礎代理 `<namespace>`。

如果要啟動某個 tap 角色：

```bash
octomind acp developer
```

省略標籤時會使用設定中的 `default`，也就是 `assistant`。tap 代理名稱必須能從已安裝或已抓取的清單中解析出來。內建的預設 tap 是 `muvon/tap`。

每個 ACP 工作階段還會啟動一個背景收件匣監看程式。它會處理在內部排入佇列的排程、監看、tap 執行、分離執行的工作、技能、防護規則回饋和背景代理結果，不需要等使用者送出提示詞；這些內容會以使用者端訊息片段的形式出現在編輯器中。ACP 不會啟動 `octomind send` 或 webhook 監聽器，那些是由 `octomind run` 負責的。

## 設定啟動指令

| 旗標 | 說明 |
|------|-------------|
| `TAG` | 代理名稱（例如 `developer`）或本機角色名稱。省略時使用設定中的預設值。 |
| `--readonly` | 只提供並執行 MCP `readOnlyHint` 註記為 true 的工具。沒有這項提示的工具一律視為會修改內容，因此這種工作階段沒有 shell，也不能委派工作。這個模式在整個工作階段中固定不變，接續工作階段時也會還原。它限制的是模型可以呼叫的工具；你自己設定的腳本（技能的 `validate` 腳本、防護規則腳本、掛鉤）仍然會執行。 |
| `--name`、`-n` | 下一次 `new_session` 請求偏好使用的工作階段名稱 |
| `--resume`、`-r` | 下一次 `new_session` 時，依名稱接續指定的工作階段 |
| `--resume-recent` | 接續目前工作目錄中最近的一個工作階段 |
| `--model`、`-m` | 覆寫這個代理所啟動工作階段的模型名稱（優先順序為執行階段 > 角色 > tap > 主要 `[model]`） |
| `--sandbox` | 以啟動時的工作目錄套用平台沙箱；詳見設定參考 |

如果要使用具名工作階段或指定接續目標，請在編輯器的引數清單中傳入對應的旗標：

```bash
octomind acp assistant --name editor-review
octomind acp --resume editor-review
octomind acp --resume-recent
```

如果要覆寫模型或要求使用沙箱：

```bash
octomind acp assistant --model octohub:auto --sandbox
```

`--name`、`--resume` 和 `--resume-recent` 會由第一個 `session/new` 請求用掉。模型選項則適用於這個 ACP 行程存續期間建立或載入的所有工作階段。請在專案目錄中啟動這個行程；`session/new` 也會提供工作階段的工作目錄。

本儲存庫並沒有實作各編輯器外掛的設定格式。請在用戶端的外部代理設定中使用上述執行檔和引數清單；下面的協定範例說明連線中 Octomind 這一端的行為。

## Neovim

> 下面編輯器端的程式片段僅供示意。外掛的設定寫法會隨時間改變，請對照各外掛目前的文件確認。

### CodeCompanion.nvim

CodeCompanion 並沒有內建 `octomind` 轉接器，所以你要把 Octomind 設定成自訂的 ACP 轉接器。請依你安裝的 CodeCompanion 版本調整。

```lua
require("codecompanion").setup({
  adapters = {
    octomind = function()
      return require("codecompanion.adapters").extend("octomind", {
        command = "octomind",
        args = { "acp", "assistant" },
      })
    end,
  },
  strategies = {
    chat = { adapter = "octomind" },
    inline = { adapter = "octomind" },
  },
})
```

如果要選用其他 tap 代理，請把 `assistant` 換成它的名稱，例如 `developer`；寫 `{ "acp" }` 則使用設定中的預設值 `assistant`。

### avante.nvim

```lua
require("avante").setup({
  provider = "octomind",
  vendors = {
    octomind = {
      command = "octomind",
      args = { "acp", "assistant" },
    },
  },
})
```

## Zed

Zed 原生支援 ACP，外部 ACP 代理設定在 `agent_servers` 之下；自訂代理項目要寫 `"type": "custom"`，再加上 `command`、`args` 和 `env`。把下面內容加到 Zed 的 `settings.json`：

```json
{
  "agent_servers": {
    "Octomind": {
      "type": "custom",
      "command": "octomind",
      "args": ["acp", "assistant"],
      "env": {}
    }
  }
}
```

你可以把 `assistant` 換成其他代理名稱（例如 `developer`），或是拿掉第二個引數，改用設定中的預設值。正式的結構定義請參閱 Zed 的外部代理設定文件。

## JetBrains IDEs

JetBrains IDE 透過 AI Assistant 外掛支援 ACP。請設定一個外部 ACP 代理：

1. 開啟 **Settings > Tools > AI Assistant**
2. 新增外部代理
3. 設定指令：`octomind acp assistant`（可以把 `assistant` 換成 `developer` 等其他代理名稱，或省略它以使用設定中的預設值）

正式的結構定義請參閱 JetBrains AI Assistant 的外部代理文件。

## 建立與接續工作階段

ACP 用戶端會先初始化連線，再建立工作階段。下面的 JSON-RPC 請求要逐行分開傳送，而且要收到前一個請求的回應之後才能送出下一個。請把 `/absolute/project` 換成你實際的專案路徑：

```jsonl
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{}}}
{"jsonrpc":"2.0","id":2,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[]}}
```

後續請求要使用回傳的 `sessionId`；下面的 `session-id-from-new` 就代表那個回傳值：

```json
{"jsonrpc":"2.0","id":3,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Explain the project structure."}]}}
```

代理會宣告支援 `loadSession`。用戶端可以直接用儲存下來的 ID 還原工作階段：

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"session-id-from-new","cwd":"/absolute/project","mcpServers":[]}}
```

## MCP 伺服器注入

編輯器可以透過 ACP 的 `session/new` 和 `session/load` 請求，把額外的 MCP 伺服器注入 Octomind 工作階段。行為如下：

- **範圍限於個別工作階段**：注入的伺服器會併入該工作階段專屬的設定快照，而且只在那個工作階段中加入角色的 `server_refs`。你的基礎設定永遠不會被修改。
- **支援的傳輸方式**：只支援 `stdio` 和 `HTTP`。代理在初始化時會宣告支援 HTTP MCP（`mcp_capabilities.http = true`），所以用戶端會提供 HTTP 伺服器。
- **不支援的傳輸方式**：`SSE` 和任何未知的傳輸方式都會略過（只記錄，不連線）。
- **逾時時間**：注入的伺服器每次操作的逾時時間是 30 秒；工具回報進度會重新計算閒置期限，但絕對上限是這個值的 20 倍。
- **憑證**：目前的轉換程式會複製 stdio 的指令和引數，以及 HTTP 的名稱和 URL，但會忽略 ACP 中 stdio 的 `env` 項目和 HTTP 的 `headers`。請把憑證設定在 Octomind 設定中，或放在父行程的環境變數裡。
- **名稱衝突**：以設定中既有的伺服器為準；注入的伺服器不會取代同名的伺服器。角色的工具篩選仍然有效，所以只加入伺服器參照，並不保證它的工具看得到。

假設本機有一個已經在連接埠 3000 上監聽的 HTTP 伺服器：

```json
{"jsonrpc":"2.0","id":5,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[{"type":"http","name":"local_api","url":"http://localhost:3000/mcp","headers":[]}]}}
```

用 `/mcp full` 查看最後得到哪些工具。需要驗證的 TOML 伺服器設定範例，請參閱 [MCP 工具](07-mcp-tools.zh-tw.md)。

## 附加檔案、圖片和影片

ACP 接受文字區塊、內嵌的文字資源（用 @ 提及的檔案）、本機檔案連結、以 base64 內嵌的圖片，以及 MIME 類型以 `video/` 開頭的內嵌 blob 資源。提示詞中的所有圖片和影片都會附加上去。音訊和其他 blob 資源目前仍不支援。

內嵌文字會放進標示其 URI 的圍欄區塊，並維持它和前後提示詞文字之間的順序：

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/src/main.rs","text":"fn main() {}"}}
```

資源連結只有在解析後的路徑位於工作階段的工作目錄之內時，才會以 UTF-8 文字讀取：

```json
{"type":"resource_link","name":"main.rs","uri":"file:///absolute/project/src/main.rs"}
```

如果連結指向該目錄之外（包括透過符號連結跳出目錄）、是遠端連結、檔案不存在、指向目錄，或內容不是有效的 UTF-8，提示詞中只會放入一段簡短說明。Octomind 不會抓取遠端資源連結。內嵌文字和連結文字，和工具結果一樣受每則提示詞的 token 上限 `mcp_response_tokens_threshold`（預設 `20000`）限制。超過上限的部分會被截斷，並附上說明。

以圖片為例，下面這個 JSON-RPC 提示詞請求附加了一張 1 像素的 PNG：

```json
{"jsonrpc":"2.0","id":6,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Describe this image."},{"type":"image","mimeType":"image/png","data":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4//8/AAX+Av4N70a4AAAAAElFTkSuQmCC"}]}}
```

如果是影片，請用檔案的 base64 位元組組成一個資源區塊：

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/clip.mp4","mimeType":"video/mp4","blob":"BASE64_VIDEO_BYTES"}}
```

把 `BASE64_VIDEO_BYTES` 換成編碼後的影片資料，再把這個區塊和文字一起放進 `session/prompt.params.prompt`。URI 用來標示資源，處理程式實際讀取的是 `blob`。你選用的模型必須支援你傳送的媒體類型。

## 可用的斜線指令

ACP 代理目前會在工作階段中宣告 **26 個指令名稱**。這些名稱傳送時**不帶開頭的 `/`**，由用戶端在顯示時補上：

`help`、`role`、`model`、`done`、`info`、`clear`、`copy`、`context`、`list`、`session`、`run`、`workflow`、`mcp`、`plan`、`prompt`、`image`、`video`、`loglevel`、`report`、`skill`、`effort`、`schedule`、`agents`、`usage`、`login`、`exit`

注意事項：

- 選單沒有列出全部已註冊的指令，還包含了兩個不支援的名稱。`/share`、`/analyze`、`/rename`、`/reply` 和 `/status` 等指令不會透過 ACP 宣告。手動輸入 `/reply` 仍然會執行，但它是以 JSON 文字回傳引用內容，而不是填入編輯器的輸入框。
- `/done` 在 ACP 中有特別處理：它會壓縮對話並回報結果。如果後面附了指示（`/done <instructions>`），代理會先壓縮，送出壓縮狀態，然後把這段指示當作一般提示詞處理。
- 有兩個已宣告的名稱並沒有接到共用的斜線指令分派器：`session` 和 `agents`。呼叫它們時，ACP 會回報不支援。用戶端的工作階段管理請使用 ACP 的 `session/new`／`session/load`，查看活動狀態請使用 `/status agents`。
- `/workflow` 依名稱執行 tap 工作流程：只輸入 `/workflow` 會列出所有工作流程，`/workflow <name>` 顯示某個工作流程的定義但不執行，`/workflow <name> <input>` 則會執行它，並在完成後回傳輸出和費用。磁碟上的工作流程檔案仍然要用 `octomind workflow` CLI 執行。
- `/effort` 接受 `low`、`medium`、`high`、`xhigh` 或 `max`（宣告的輸入提示只顯示前三個）。
- 如果編輯器允許輸入任意斜線指令，即使選單中沒有，也可以送出其他已註冊的指令；不認得的斜線指令會收到「不支援」的回應，而不會送到模型。

如果用戶端接受任意斜線指令輸入，可以這樣用：

```text
/info
/mcp full
/status agents
/effort high
/done Review the next requirement.
```

宣告的 `/done` 說明提到自動提交（auto-commit），但它的處理程式做的是壓縮對話（如果搭配能從工作階段學習的外掛，還會開始萃取經驗）；它並不會提交任何變更。只有透過提示詞路徑時，附帶指示的 `/done` 才有特別處理。

### 以程式方式執行指令

除了斜線指令選單之外，用戶端也可以透過 ACP 的擴充線路方法 `_octomind/command`，以程式方式呼叫指令。請求帶有 `{ session_id, command, args }`，回應則回傳 `{ success, output, error }`，其中包含結構化的 JSON 輸出。`command` 的值必須包含開頭的斜線：

```json
{"jsonrpc":"2.0","id":7,"method":"_octomind/command","params":{"session_id":"session-id-from-new","command":"/mcp","args":["list"]}}
```

除了外層的 `success`，也請檢查 `output.command_type` 和該指令專屬的資料：指令即使已經處理，仍可能在結構化輸出中回傳錯誤。這個擴充方法不會套用提示詞路徑中 `/done <instructions>` 的後續行為。

## 費用與用量回報

工作階段執行時，代理會發出 `SessionInfoUpdate` 通知，並在工作階段通知上附帶 `_meta["octomind.usage"]` 資料，內容包括 `session_tokens`、`session_cost`、`input_tokens`、`output_tokens`、`cache_read_tokens`、`cache_write_tokens` 和 `reasoning_tokens`。會把 `_meta` 傳遞下去的用戶端，就能即時顯示費用和 token 用量。用量區塊的格式如下（數值僅供示意）：

```json
{"octomind.usage":{"session_tokens":1200,"session_cost":0.01,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":0,"cache_write_tokens":0,"reasoning_tokens":0}}
```

## 角色的工具選擇

所選的角色決定要求哪些 MCP 伺服器，以及套用哪些工具篩選；這只是設定，並不是獨立的安全邊界。本機角色要用 `[[roles]]` 和確切的 `name` 值來定義。設定方式請參閱[角色](06-roles.zh-tw.md)，行程層級的限制請參閱[設定參考](../reference/03-config-reference.zh-tw.md#root-level-settings)。

## 疑難排解

**找不到代理：** 請確認編輯器找得到執行檔，而且指定的角色可以解析。用下面的指令檢查 CLI 是否可用：

```bash
command -v octomind
octomind acp --help
```

**沒有回應或卡住：**

- 如果使用隨附的 `octohub:auto` 設定檔，請執行 `octomind login`；如果直接使用供應商的模型，請確認它的憑證變數有傳到編輯器行程中
- 編輯器可能需要繼承 shell 的環境變數
- 查看 `~/.local/share/octomind/logs/acp-debug.log` 中是否有執行階段錯誤

**工具無法使用：**

- 確認角色的 `server_refs` 和 `allowed_tools` 設定正確
- 查看 `~/.local/share/octomind/logs/acp-errors.jsonl` 中的結構化錯誤細節

**代理完全無法啟動：**

- ACP 的追蹤或錯誤接收端初始化失敗時，會記錄在 `acp-init-errors.log`。更早發生的設定或角色錯誤，仍然可能只輸出到 stderr；請在用戶端中擷取子行程的結束狀態和 stderr。

上面的路徑是 macOS/Linux 的預設值。Windows 使用 `%LOCALAPPDATA%/octomind/logs/`；`OCTOMIND_DATA_DIR` 會把整個資料目錄樹移到別處。如果使用預設位置，可以在 shell 中這樣查看：

```bash
octomind login
tail -n 50 "$HOME/.local/share/octomind/logs/acp-debug.log"
tail -n 20 "$HOME/.local/share/octomind/logs/acp-errors.jsonl"
```

**為什麼背景結果處理期間，請求會一直在等？** 提示詞、擴充指令和收件匣工作共用同一個工作階段層級的互斥鎖，因此在同一個工作階段中會依序執行。

## 原始碼參考

- [啟動旗標](../../src/commands/acp.rs)
- [工作階段、提示詞內容、選單和 MCP 注入](../../src/acp/agent.rs)
- [指令擴充](../../src/acp/commands.rs)
- [記錄功能初始化](../../src/acp/mod.rs)
- [資料路徑](../../src/directories.rs)

## 另請參閱

- [ACP 協定](../integration/02-acp-protocol.zh-tw.md)：完整的交握流程、能力和工作階段生命週期
- [WebSocket 伺服器](../integration/01-websocket-server.zh-tw.md)：另一種整合用的傳輸方式
- [CLI 參考](../reference/01-cli-reference.zh-tw.md)：完整的 `octomind` 指令和旗標參考
- [工作階段指令](../reference/02-session-commands.zh-tw.md)：所有互動式工作階段指令