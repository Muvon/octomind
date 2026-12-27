# 結構化輸出：供 LLM 回應使用的 JSON Schema 與 JSONL

本指南說明如何以 JSONL 格式取用 Octomind 的工作階段活動，以及如何要求模型以符合 JSON Schema 結構、程式可讀的形式回答。適用對象是腳本和用戶端程式。

這兩個選項做的是不同的事：`--format jsonl` 把工作階段的動作印成 JSON 事件；`--schema` 要求模型按照你的 JSON Schema 結構回答。WebSocket 和 ACP 透過各自的協定提供活動資料。

## 開始使用 JSONL

`run` 指令的 `--format` 旗標接受兩種值：

- `plain`：供人閱讀的終端機輸出（預設值）。
- `jsonl`：在 stdout 上每行輸出一個 JSON 物件（JSON Lines）。

傳入其他值時，引數解析器會在工作階段開始前就拒絕。

設定 `--format jsonl` 之後，Octomind 會切換到非互動模式：它從 **stdin** 讀取提示詞，並以 JSONL 串流輸出整個工作階段。

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

省略標籤時，會使用設定中的預設值（出廠設定為 `assistant`）：

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

注意事項：

- 在提供工作階段服務的子指令當中，只有 `run` 使用 `--format`；`server` 和 `acp` 使用各自的協定。另外，`workflow` 指令也接受 `--format`，但只有 `jsonl` 會在 stdout 產生事件。
- 一般的單次執行如果指定了 `--format`，就必須透過管線提供 stdin。即使沒有指定 `--format`，只要 stdin 被重新導向，也會以非互動方式執行並輸出純文字。空的管線輸入會被拒絕。當 stdin 是終端機時，`--format jsonl --daemon` 可以在沒有初始提示詞的情況下啟動。
- 預設角色是 `assistant`（內建預設 tap `muvon/tap` 提供的 tap 代理）；原廠設定另外附有本機角色 `task_refiner`、`task_researcher` 和 `reduce`。完整的旗標清單請見 [CLI 參考](../reference/01-cli-reference.zh-tw.md)，角色名稱請見[角色](06-roles.zh-tw.md)。

## JSONL 串流的內容

每一行都是一個 JSON 物件。工作階段事件以 `type` 識別；透過管線傳入的斜線指令，其結果則可能改用頂層的 `command_type` 識別。下表列出工作階段事件。

| `type` | 意義 | 主要欄位 |
|--------|---------|-----------|
| `assistant` | 助理回應的文字 | `content`、`session_id` |
| `thinking` | 模型的推理或思考內容（與回答分開） | `content`、`session_id` |
| `tool_use` | 代理即將呼叫某個工具 | `tool`、`tool_id`、`server`、`params`、`session_id` |
| `tool_result` | 工具呼叫的結果 | `tool`、`tool_id`、`server`、`content`、`success`、`session_id` |
| `cost` | token 與費用統計 | `session_tokens`、`session_cost`、`input_tokens`、`output_tokens`、`cache_read_tokens`、`cache_write_tokens`、`reasoning_tokens`、`session_id` |
| `status` | 不影響執行的狀態或資訊 | `message`、`session_id?`、`data?` |
| `error` | 錯誤訊息 | `message`、`request_id?` |
| `retry` | 一次失敗的模型呼叫即將重試；回合尚未結束 | `purpose`、`provider`、`model`、`attempt`、`max_retries`、`delay_ms`、`reason`、`message`、`session_id?` |
| `mcp_notification` | 從 MCP 伺服器轉送的通知 | `server`、`method`、`params`、`tool_id?` |
| `skill` | 技能生命週期事件（`activate` / `use` / `forget`） | `action`、`name`、`trigger?`、`session_id` |
| `evolution` | 自動產生之行為的生命週期事件 | `action`、`id`、`name`、`kind`、`state`、`scope`、`session_id` |
| `injected` | 注入到執行迴圈中、並非來自使用者的訊息（排程、監看、背景代理或工作、tap 執行、技能、webhook、防護規則等等） | `source_kind`、`source_label`、`content`、`session_id` |

`session_cost` 一律是數字。價格未知的請求以 `0` 計算，此時事件會帶有 `unpriced: true`。

此外，WebSocket 傳輸收到用戶端送來的有效訊框時，會回傳 `ack`，其中包含用來對應請求的資訊和工作階段識別碼。透過管線執行 `run --format jsonl` 時，沒有需要確認的 WebSocket 傳入訊框。

以下是一次 `jsonl` 執行的範例事件（實際輸出中每個物件各佔一行）：

```jsonl
{"type":"status","message":"Session created: my-session","session_id":"my-session"}
{"type":"tool_use","tool":"mcp","tool_id":"call_abc","server":"runtime","params":{"action":"list"},"session_id":"my-session"}
{"type":"tool_result","tool":"mcp","tool_id":"call_abc","server":"runtime","content":"No MCP servers configured or registered.","success":true,"session_id":"my-session"}
{"type":"assistant","content":"No additional MCP servers were found.","session_id":"my-session"}
{"type":"cost","session_tokens":1234,"session_cost":0.0,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":30,"cache_write_tokens":4,"reasoning_tokens":0,"session_id":"my-session"}
```

如果要串流顯示每一則助理訊息，可以用 `jq` 篩選（`jq` 需要另外安裝）：

```bash
echo "Summarize recent changes" | octomind run --format jsonl \
  | jq -r 'select(.type == "assistant") | .content'
```

如果只想取得一次單次執行完成後的最後一則助理訊息，可以先收集所有事件，再取最後一則：

```bash
printf '%s\n' 'Summarize recent changes' | octomind run --format jsonl \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content // empty'
```

這個做法要等到 EOF 才會有結果，因此常駐工作階段請改用串流篩選。除了留意 `error` 事件，也要檢查產生輸出的行程的結束狀態；在工作階段初始化之前發生的失敗，可能只會出現在 stderr。

### 透過管線執行斜線指令

依這兩個欄位區分各行。假設新的工作階段 `notes` 只向模型發出一次請求，以下範例會依序輸出 `assistant`、`cost`、`cost`，接著是 `list` 和 `effort`。

```bash
echo 'hello' | octomind run --format jsonl --name notes > notes.jsonl
jq -r '.type // .command_type' notes.jsonl
echo '/list' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
echo '/effort' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
```

這兩個指令輸出結果後就結束，無須等待後續的 `cost` 事件。WebSocket 將指令結果放在 `status.data` 中。以下僅列出 CLI 結果的部分欄位。

```jsonl
{"command_type":"list","sessions":[{"name":"notes"}],"total_sessions":1}
{"command_type":"effort","new_effort":"medium","changed":false}
```

### 讀取工作階段累計費用

單次執行結束時可能再送出一個 `cost` 事件。讀到檔案結尾後，對每個 `session_id` 取最後一個 `cost` 事件的 `session_cost`，不要加總各次的累計值。上例只有一個工作階段，可以使用以下篩選器。

```bash
jq -s 'map(select(.type == "cost")) | last.session_cost // empty' notes.jsonl
```

若這次請求花費 0.01 美元，出現兩次 `0.01` 時總費用仍是 0.01 美元。使用 `--resume` 接續工作階段後，扣除先前的累計費用即可估算本回合的費用（`0.02 - 0.01 = 0.01` 美元）。

## 強制回答符合結構定義（`--schema`）

把下面的結構定義存成 `todos.schema.json`：

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["todos"],
  "properties": {
    "todos": {"type": "array", "items": {"type": "string"}}
  }
}
```

執行 `octomind run` 時傳入這個檔案，就能要求模型依照這個結構回答：

```bash
printf '%s\n' 'List three follow-up tasks for a completed deployment' | octomind run --format jsonl --schema todos.schema.json
```

- 在整個行程執行期間，每一個模型請求都會附上這份結構定義，包括工具呼叫之後的後續請求和常駐模式的各個回合。活動事件仍維持原本的外層格式，模型的回答則放在 `assistant.content` 字串中。
- 你的模型供應商必須回報支援結構化輸出，否則啟動時就會失敗。這項回報來自建置 Octomind 時使用的供應商函式庫，並不保證每一條路由都會強制套用結構定義。
- 結構定義和 `--model` 一樣屬於**執行期覆寫**：它不會隨工作階段儲存，所以接續工作階段時必須再傳一次。
- 這個檔案必須能解析為 JSON，而且最外層是物件；Octomind 載入時不會編譯整份結構定義。可直接使用的範例附在 [`config-templates/todos.schema.json`](../../config-templates/todos.schema.json)。
- 只有 `octomind run` 有 `--schema` 選項；WebSocket 和 ACP 的工作階段初始化訊息不接受結構定義。

成功產生的結構化回答，仍然會包在事件裡輸出：

```json
{"type":"assistant","content":"{\"todos\":[\"Check logs\",\"Verify health\",\"Record the release\"]}","session_id":"deployment"}
```

請先取出事件中的回答，再另外解碼：

```bash
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content | fromjson'
```

接續工作階段時，要再次提供結構定義：

```bash
printf '%s\n' 'List remaining tasks' | octomind run --name deployment --format jsonl --schema todos.schema.json
```

請在你自己的應用程式中用你的結構定義驗證回答。啟動檢查和 JSON 解析並不保證每個回答都符合結構定義。

壓縮會另外檢查這一點：如果供應商表示它會對該模型強制套用結構定義，壓縮就送出嚴格的 JSON 結構定義；否則改為要求 XML，並在本機解析。設定方式請見[脈絡壓縮](08-compression.zh-tw.md)。

## 雙向用戶端

如果用戶端需要持續傳送後續回合，可以啟動任一種伺服器模式：

```bash
octomind server --host 127.0.0.1 --port 8080
```

也可以讓 ACP 用戶端啟動下面的指令：

```bash
octomind acp
```

WebSocket 使用和 JSONL 相同的一組事件。先送出 session 訊框，等收到它的狀態回覆後，再送出使用者訊息：

```jsonl
{"type":"session","request_id":"create-1","session_id":"deployment"}
{"type":"message","request_id":"turn-1","session_id":"deployment","content":"Summarize the deployment status"}
```

`ack` 只表示伺服器接受了一個有效的訊框，不代表工作已經完成。確認訊息和錯誤請用 `request_id` 對應，工作階段事件則用 `session_id` 對應。瀏覽器連線必須符合 `--allow-origin` 指定的來源：

```bash
octomind server --allow-origin http://localhost:3000
```

ACP 會把活動對應成該協定原生的工作階段更新，並支援 `_octomind/command` 請求。完整的指令資料格式請見[編輯器整合](12-editor-integration.zh-tw.md)。這兩種傳輸方式在建立工作階段時都不接受結構定義。

## 常見問題

**為什麼回答仍然是字串？** `--schema` 規範的是 `assistant.content` 裡面的回答內容，請把那個字串當成 JSON 解析。事件的外層格式不會改變。

**為什麼啟動時拒絕我的結構定義？** 請確認檔案可以讀取、內容是有效的 JSON，而且最外層是物件。如果模型回報不支援結構化輸出，請用 `--model` 改選相容的模型。

**為什麼 Octomind 失敗了，管線看起來卻像成功？** 請在 Bash 中啟用 `pipefail`，避免下游的篩選指令掩蓋了上游的失敗：

```bash
set -o pipefail
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -c 'select(.type == "assistant")'
```

## 原始碼參考

- [CLI 與 stdin](../../src/commands/run.rs)
- [事件資料格式](../../src/protocol.rs)
- [結構定義載入與能力檢查](../../src/session/completion.rs)
- [壓縮時選擇 JSON 或 XML](../../src/session/chat/conversation_compression/ai.rs)

## 另請參閱

- [CLI 參考](../reference/01-cli-reference.zh-tw.md)
- [工作流程](09-workflows.zh-tw.md)
- [脈絡壓縮](08-compression.zh-tw.md)
- [編輯器整合](12-editor-integration.zh-tw.md)
- [WebSocket 伺服器](../integration/01-websocket-server.zh-tw.md)
