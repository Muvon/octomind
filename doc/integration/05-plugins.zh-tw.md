# 外掛：用另一個程式擴充代理迴圈

外掛是一個獨立的程式。它在代理迴圈的每個固定時點收到一個事件，並回覆一些由 Octomind 套用的效果。這些時點包括工作階段開始、使用者送出提示詞、工具即將執行、回合結束等等。效果則包括：加進模型脈絡的文字、給模型的備註、要拒絕的工具呼叫、要取代的結果、要繼續的回合，以及另外幾種。外掛從不主動呼叫 Octomind，它只回答。本頁是寫給要撰寫外掛的人看的。[監督器](../usage/14-supervisor.zh-tw.md)裡介紹的 Besydr 就是一個外掛，而且是全新設定唯一列出的外掛。

傳輸格式定義在 `src/plugins/protocol.rs`。本頁的每個欄位名稱都來自那個檔案。

## 運作方式

Octomind 執行代理迴圈：它取得使用者的提示詞、詢問模型、執行模型呼叫的工具，重複進行，直到模型不再呼叫工具而直接回答。Octomind 裡有一個稱為外掛宿主（plugin host）的部分，位在這個迴圈旁邊。迴圈在固定時點告訴宿主剛剛發生了什麼事，宿主把它當成事件送給每個外掛、等待回應，再把效果交給迴圈。外掛只負責回答，從不發起自己的請求。

```mermaid
flowchart LR
    subgraph octomind["Octomind process"]
        agent["Agent loop<br/>(prompt, model request, tool calls)"]
        host["Plugin host<br/>(sends events, applies answers)"]
        agent -->|"what just happened"| host
        host -->|"notes, refusals, replaced results"| agent
    end
    host -->|"starts the program, then sends<br/>one request per line: the event"| plugin["Plugin program<br/>(type stdio)"]
    plugin -->|"one response per line: the effects"| host
    host -->|"starts the program, then sends<br/>the same lines"| bridge["besydr connect<br/>(type stdio, only passes lines on)"]
    bridge -->|"starts the server when nobody listens,<br/>then copies lines both ways<br/>over a local socket"| server["Shared Besydr server<br/>(serves several Octomind processes)"]
```

圖中顯示的內容如下：

- Octomind 把 `stdio` 外掛當成子行程啟動，透過它的標準輸入和輸出與它溝通，每行一個 JSON 物件。Octomind 送出請求，外掛送出回應。
- 全新設定裡的項目 `besydr connect` 就是這樣一個子行程。它不解讀通訊協定，而是透過本機 socket 連到共享的 Besydr 伺服器（沒有人在監聽時就啟動那個伺服器），並在 Octomind 和伺服器之間雙向轉送每一行。這個伺服器在本次 Octomind 行程結束後仍繼續執行，也服務其他 Octomind 行程。
- `socket` 外掛是透過本機 socket 連接的，而且只有當那裡沒有任何回應時，Octomind 才會啟動它。`http` 外掛則是把每則訊息以 POST 的方式送到一個網址。這兩種類型都沒有畫在圖裡，見[連線類型](#connection-types)。
- 有多個外掛時，宿主依 `plugins` 清單的順序一個接一個詢問。

下一張圖追蹤一個回合，從使用者送出提示詞一直到最後的回答。每一個指向外掛的箭頭代表一個事件，每一個指回來的虛線箭頭代表外掛的回應，回應裡帶有效果。圖上每個回應的文字只是舉例，各事件完整的效果清單請見[事件](#events)。

```mermaid
sequenceDiagram
    actor User
    participant Agent as Agent loop
    participant Host as Plugin host
    participant Plugin as Plugin program

    Note over Agent,Plugin: Session start
    Host->>Plugin: initialize: which events do you want?
    Plugin-->>Host: the events, time limits and options it wants
    Agent->>Host: The system prompt is final
    Host->>Plugin: session.start
    Plugin-->>Host: effects, for example a notice

    Note over User,Plugin: One turn
    User->>Agent: Sends a prompt
    Agent->>Host: The prompt is about to be added to the history
    Host->>Plugin: prompt.submit
    Plugin-->>Host: effects: replace_prompt, block, context, note
    loop Until the model answers without a tool call
        Agent->>Host: A model request is about to start
        Host->>Plugin: request.before
        Plugin-->>Host: effects: context, note
        Agent->>Agent: The model answers and asks for tools
        Agent->>Host: The tool calls are about to run
        Host->>Plugin: tool.before
        Plugin-->>Host: effects: deny, lift
        Agent->>Agent: The allowed tools run
        Agent->>Host: The results are ready, the model has not seen them
        Host->>Plugin: tool.after
        Plugin-->>Host: effects: replace, result_note, stop
    end
    Agent->>Host: The model answered without a tool call
    Host->>Plugin: turn.end
    Plugin-->>Host: effects: continue, verified
    opt The plugin answered with continue
        Note over Agent: Its text becomes the next input and the loop runs again
    end
    Agent->>User: Shows the final answer
```

迴圈的最後一輪沒有工具呼叫，因此不會有 `tool.before` 或 `tool.after`。在 `continue` 之後，當代理再次停下時，`turn.end` 會再送出一次。圖中沒有畫出的事件有 `compact.before`、`compact.after`、`subagent.start`、`subagent.end`、`command`、`status`、`judge`，以及工作階段結束時的 `session.end`。

## 宣告外掛

一個外掛就是 `config.toml` 裡 `plugins` 清單的一個項目。Octomind 會拒絕帶有它不認得欄位的項目。

```toml
[[plugins]]
name = "my-plugin"
type = "stdio"
command = "my-plugin"
args = []
```

| 欄位 | 型別 | 預設值 | 意義 |
|-------|------|---------|---------|
| `name` | 字串 | 必填 | 外掛的唯一名稱，會顯示在通知和記錄裡，同時也是外掛安裝目錄的名稱。 |
| `type` | 字串 | 必填 | `stdio`、`socket` 或 `http`。 |
| `command` | 字串 | 無 | 要啟動的程式。對 `stdio` 來說是必填的；對 `socket` 來說，只有在 `path` 上沒有任何回應時才會啟動它。 |
| `args` | 字串清單 | `[]` | `command` 的參數。 |
| `path` | 字串 | 無 | unix socket 路徑。`socket` 必填。 |
| `url` | 字串 | 無 | 端點。`http` 必填，必須以 `http://` 或 `https://` 開頭。 |
| `headers` | 表格 | `{}` | `http` 的額外請求標頭。值可以包含 `{{ENV:KEY}}`。 |
| `enabled` | 布林 | `true` | 設成 `false` 時，這個項目仍然留在檔案裡，但不會啟動它。 |
| `roles` | 字串清單 | `[]` | 這個外掛適用的角色，清單留空表示適用所有角色。清單裡的項目要和執行中代理的標籤完全相符，或是寫出它的命名空間，所以 `developer` 也涵蓋 `developer:acme`。 |
| `timeout_seconds` | 整數 | 無 | 介於 1 到 3600 的秒數。它是 `initialize` 能得到的時間，也是任何其他事件最多能得到的時間。見[時間限制](#time-limits)。 |
| `install_manifest` | 字串 | 無 | 已簽署發行版的 `https://` 網址。見[首次使用下載](#first-use-download)。 |
| `install_key` | 字串 | 無 | 一把 32 位元組 Ed25519 公鑰的 Base64 編碼，發行版必須用它對應的金鑰簽署。設了 `install_manifest` 就必須填它，而且它只能和 `install_manifest` 一起使用。 |

`command`、`args` 和標頭值裡的 `{{ENV:KEY}}` 會換成環境變數。只要有一個未設定或為空，外掛就不啟動，使用者看到一則通知。

### 連線類型

三種連線類型傳送的都是 JSON-RPC 2.0 訊息。請求的 method 是事件名稱，`params` 是事件內容，回應中的 `result` 則是外掛的回覆。

| 類型 | Octomind 如何連線 | 訊息分框方式 |
|------|----------------------|---------|
| `stdio` | 以 `args` 啟動 `command`，透過標準輸入輸出溝通。標準錯誤寫入除錯記錄。 | 雙向每行一個 JSON 物件。 |
| `socket` | 連到 `path` 上的 unix socket。如果沒有任何回應且設定了 `command`，就以分離（detached）方式啟動程式，並重試 5 秒。不支援 Windows。 | 雙向都是每行一個 JSON 物件。 |
| `http` | 以 POST 把每則訊息送到 `url`。 | 每個請求本文是一個 JSON 物件，回應本文是一個 JSON-RPC 回應。非 2xx 的狀態碼視為失敗。 |

撰寫程式時要注意的細節：

- 在 `stdio` 和 `socket` 上，請求帶有 `id`，外掛要用帶相同 `id` 的回應來回覆。沒有 `id` 的訊息是通知，不要回覆它。標準輸出上如果有不是 JSON-RPC 回應、也不是 `progress` 通知的行，會直接被忽略，因此偶爾混進去的紀錄訊息不會造成問題。
- 回應帶有 `result` 或 `error`（包含 `code` 和 `message`）。收到 `error` 會計為一次失敗的事件。
- Octomind 在整個行程中每個外掛只保持一條連線。所有工作階段共用它，請求靠 `id` 區分，因此外掛可能同時收到兩個工作階段的請求。
- `stdio` 程式在自己的行程群組中執行，所以終端機裡的 Ctrl+C 傳不到它。Octomind 在自己結束時結束它。由 Octomind 啟動的 `socket` 程式是分離的，可能服務其他 Octomind 行程。
- 在 `http` 上，通知是一個 POST 請求，回應本文會被忽略，時限是 10 秒。

### 全新設定裡的項目

全新設定把 Besydr 列為一個 `stdio` 項目，其中 `command = "besydr"`、`args = ["connect"]`，另外還有首次使用時下載所需的 `install_manifest` 和 `install_key`。並沒有名為 `connect` 的連線類型：`besydr connect` 只是一個程式，Octomind 啟動它的方式和其他 `stdio` 外掛完全相同。詳見[運作方式](#how-it-works)。

### 首次使用下載

當 `command` 沒有安裝時，Octomind 可以下載它。這需要 `install_manifest` 和 `install_key`，只適用於 `stdio` 和 `socket`，並在外掛第一次連接時發生。`socket` 只有在 `path` 上沒有回應時才會下載。下載要求 `command` 是單純的程式名稱：含路徑分隔符的 `command` 原樣使用，永遠不下載。Octomind 依下列順序尋找程式：含路徑分隔符時的 `command` 本身、`PATH`、Octomind 資料目錄下的 `plugins/<name>/`，最後才下載。已安裝的程式永遠不會被更新的版本取代。說明安裝了什麼的那行只寫入除錯記錄。

清單是一個 JSON 檔，有 `version` 和 `targets` 表格。每個 target 是針對一種機器的建置，帶壓縮檔的 `url` 和它的 `sha256`：

```json
{"version": "0.1.0", "targets": {"aarch64-apple-darwin": {"url": "https://example.com/my-plugin-0.1.0-aarch64-apple-darwin.tar.gz", "sha256": "<64 hex digits>"}}}
```

Octomind 挑選本機的 target：`x86_64-unknown-linux-musl`、`aarch64-unknown-linux-musl`、`aarch64-apple-darwin`、`x86_64-pc-windows-msvc` 或 `aarch64-pc-windows-msvc`。步驟依序如下：

1. 抓取清單（最多 64 KiB），以及同一網址加上 `.sig` 的分離簽章（標準 base64）。
2. 用 `install_key` 驗證清單的確切位元組簽章。不符就什麼都不安裝。
3. 透過 `https` 抓取壓縮檔（最多 200 MiB），開啟前先對照清單檢查它的 SHA-256。
4. 取出名稱和 `command` 相同的那一個壓縮檔項目（Linux 和 macOS 是 `.tar.gz`，Windows 是 `.zip`）。任何含絕對路徑或 `..` 的項目會讓整個壓縮檔失敗。
5. 把程式寫到 `plugins/<name>/`，版本寫到 `plugins/<name>/version`。

資料目錄是 `OCTOMIND_DATA_DIR`，否則 macOS 和 Linux 是 `~/.local/share/octomind`，Windows 是 `%LOCALAPPDATA%/octomind`。包含下載的連線最多可花 300 秒。下載的每個網路請求在 30 秒沒有資料後放棄，解開的程式最大 1 GiB。之後握手以自己的時間限制開始。

## 握手

每個工作階段開始時，對每個角色相符且啟用的外掛，Octomind 送出 method 為 `initialize` 的請求：

```json
{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
  "protocol": 1,
  "host": {"name": "octomind", "version": "1.0.0"},
  "events": {
    "session.start": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note"],
    "tool.before": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note", "deny", "lift"],
    "session.end": ["usage", "report", "notice"]
  }}}
```

`events` 列出 Octomind 能送的每個事件，各帶它對該事件套用的效果（範例只列三項）。外掛可以讀它來了解面前的宿主支援什麼。外掛回覆：

```json
{"jsonrpc": "2.0", "id": 1, "result": {
  "protocol": 1,
  "plugin": {"name": "failed-tools", "version": "0.1.0"},
  "subscribe": ["tool.after"],
  "timeouts": {"tool.after": 5}
}}
```

| 回覆欄位 | 型別 | 意義 |
|---------------------|------|---------|
| `protocol` | 整數 | 必填。必須是 `1`，即 Octomind 使用的版本。其他數字會讓外掛在本工作階段停用。 |
| `plugin` | 物件 | 必填。`name` 和 `version`，都是字串。 |
| `subscribe` | 字串清單 | 必填。外掛想要的事件。Octomind 絕不送沒列出的事件。不是事件的名稱會忽略。 |
| `options` | 物件 | 選填。外掛想要多少資料，見下表。 |
| `status_fields` | 清單 | 選填。外掛加到代理狀態行的欄位：`name`、`instruction`（加到狀態行提示詞）、`default`（顯示在樣板中），選填 `example`（顯示在範例行，缺少時用 `default`）。解析出的值以 `name` 放在 `status.fields` 回傳。 |
| `commands` | 清單 | 選填。外掛提供的斜線指令：`name`（不帶斜線）、`hint` 和 `description`。它們以 `command` 事件到達。 |
| `timeouts` | 表格 | 選填。Octomind 在沒收到外掛消息時等待回應的秒數，依事件名稱。見[時間限制](#time-limits)。 |

請求的欄位：`protocol`（整數）、`host`（`name` 和 `version`）和 `events`（事件名稱到效果名稱清單）。

如果外掛沒有及時回覆 `initialize`、回覆了錯誤、使用別的通訊協定號碼，或是送出無法讀取的回覆，它在這個工作階段裡就會被停用。使用者會看到一則通知 `plugin 'name' is off for this session: reason`，而下一個工作階段會再嘗試一次。

所有選項都是選填的。沒有設定某個選項時，宿主會送出該項的預設內容。

| 選項 | 適用 | 意義 |
|--------|-----------|---------|
| `min_output_tokens` | `tool.after` | 只有結果至少這麼多 token 時才送它的文字。較小的結果仍帶 `result_hash`、`size_tokens` 和 `size_bytes`。本輪中已被某外掛取代的結果仍會送出。 |
| `result_chars` | 每個帶 `messages` 的事件 | 把角色為 `tool` 的訊息內容截到這麼多字元。 |
| `returned_chars` | `tool.after` | 對代理看到的結果和工具實際回傳不同的呼叫送 `returned`，文字截到這麼多字元。沒有這個選項永遠不送 `returned`。 |
| `diff_chars` | `turn.end` | 傳送每個變更檔案的 `diff` 或 `head`（截到這個字元數），以及 `tree_status`。沒有這個選項時，每個檔案只會傳 `path` 和 `exists`。 |
| `read_max_files` | `read` | 宿主針對一次回覆最多傳送的檔案數，上限是 200。 |
| `read_max_file_bytes` | `read` | 宿主願意讀取的最大檔案大小。超過的檔案會以 `skipped: too_large` 回報。上限是 65536。 |

## 每個事件帶的欄位

每個事件的 `params` 都包含下列欄位，後面接著該事件自己的內容。

| 欄位 | 型別 | 意義 |
|-------|------|---------|
| `session_id` | 字串 | 在整個工作階段中固定不變，續接之後也一樣。 |
| `parent_session_id` | 字串，選填 | 只有子代理的工作階段會設定。 |
| `role` | 字串 | 工作階段執行的角色。 |
| `workdir` | 字串 | 工作階段的工作目錄。 |
| `project` | 字串 | 儲存庫根目錄的基本名稱，在儲存庫外是工作目錄的名稱。 |
| `git_remote` | 字串，選填 | 工作目錄有的話，是 `origin` 遠端網址。網址裡存的登入資訊會移除：`http(s)` 移除使用者和密碼，其他協定移除密碼。 |
| `model` | 字串，選填 | 代理請求送往的模型，`provider:model`。在沒有聊天工作階段的地方發出的事件（如 `judge`、`subagent.start`、`subagent.end`）上沒有。 |
| `messages` | 清單 | 自外掛上一次回覆的事件以來，新加入工作階段的訊息。帶有 `messages_reset` 時則是完整清單。`subagent.start`、`subagent.end` 和 `judge` 是從沒有訊息清單的地方發出的，所以這個欄位是空的，這些事件也不會移動游標。 |
| `messages_reset` | 布林 | 表示宿主改寫了歷史（壓縮、續接或回復）。這時外掛應該用 `messages` 取代它為這個工作階段保存的所有內容。 |
| `status` | 物件，選填 | 從最新的助理訊息解析出的狀態行，包含 `state`（`exploring`、`progressing`、`blocked`、`need_input` 或 `done`）、`focus`、`next`、`carry`（字串清單）和 `fields`（依名稱列出外掛註冊欄位的值）。 |
| `rule_matches` | 清單 | 本外掛註冊的規則中，自上一個事件以來有比對到的項目，包含 `id` 和 `outcome`（`applied`；若是 `observe` 模式的規則則為 `observed`）。 |
| `plan` | 物件，選填 | 有進行中的計畫時，宿主的計畫內容：`title`、`tasks`、`current`、`touched_at` 和 `task_start_index`。每個任務有 `title`、`done_when`、`done`，以及選填的 `valid_if`（`file_exists:<path>` 或 `file_absent:<path>`）和 `valid`（當 `valid_if` 的條件不再成立時為 `false`）。 |
| `plan_error` | 字串，選填 | 宿主無法套用上一個 `plan` 效果時，這裡會說明原因。 |
| `tools` | 清單，選填 | 工作階段的工具。`session.start` 一定有；之後只有清單自外掛上次回應後改變時才有。每個工具有 `name`、`server`、`description`、`parameters`（JSON 結構描述），選填 `read_only`。 |
| `active_skills` | 字串清單 | 目前啟用的技能名稱。非空時送出。 |
| `files` | 清單 | 外掛用 `read` 要求的檔案文字。見[讀取檔案](#file-reads)。 |
| `judged` | 表格 | 自上一個事件以來，本外掛的判斷中有多少個改變了宿主的行為，依 `purpose` 分類。只有在不是空的時候才送出。請見 [judge](#judge)。 |

每則訊息有 `role`（`system`、`user`、`assistant` 或 `tool`）、`content`、`timestamp`（自 Unix 紀元起的秒數）和 `managed`。如果一則 `user` 訊息是由宿主或外掛寫的，而不是本人輸入的，`managed` 就是 true，這種訊息絕對不代表使用者的請求。訊息也可能帶有 `id`、`name`、`tool_call_id`，助理訊息另外可能有 `tool_calls` 和 `thinking`。

只有在外掛回覆時，訊息游標才會往前移動。事件失敗或逾時的話，它的訊息會留到下一個事件再送。

## 每個回覆可以帶的欄位

回覆就是回應中的 `result`。每個欄位都是選填的，因此 `{}` 是有效的回覆，`null` 的結果也視為空回覆。欄位名稱就是效果名稱。各事件允許哪些效果，請見後面幾節。

| 欄位 | 型別 | 效果 |
|-------|------|--------|
| `context` | 區塊清單 | 設定或清除具名脈絡區塊。 |
| `pin` | 區塊清單 | 設定或清除具名固定區塊。 |
| `usage` | 清單 | 外掛自上次回覆以來在模型上的花費。 |
| `report` | 物件 | 外掛自己對所做和所花的分項。 |
| `notice` | 字串清單 | 顯示給使用者的行。 |
| `register` | 物件 | 規則和技能目錄。 |
| `history` | 布林 | 要求完整訊息清單。 |
| `read` | 字串清單 | 外掛想讀的檔案。 |
| `plan` | 物件 | 改變宿主的計畫。 |
| `note` | 字串清單 | 給模型的文字。 |
| `replace_prompt` | 字串 | 僅適用於 `prompt.submit`。 |
| `block` | 字串 | 僅適用於 `prompt.submit`。 |
| `deny` | 清單 | 僅適用於 `tool.before`。 |
| `lift` | 清單 | 僅適用於 `tool.before`。 |
| `replace` | 清單 | 僅適用於 `tool.after`。 |
| `result_note` | 字串清單 | 僅適用於 `tool.after`。 |
| `stop` | 字串 | 僅適用於 `tool.after`。 |
| `continue` | 字串 | 僅適用於 `turn.end`。 |
| `verified` | 布林 | 僅適用於 `turn.end`。 |
| `inherit` | 任意 JSON | 僅適用於 `subagent.start`。 |
| `output` | 物件 | 僅適用於 `command`。 |
| `rows` | 清單 | 僅適用於 `status`。 |
| `judgements` | 表格 | 僅適用於 `judge`。 |

## 事件

以下事件依照迴圈執行到它們的順序排列。凡是不屬於通知的事件，都允許 `context`、`pin`、`usage`、`report`、`read`、`notice`、`register`、`history`、`plan` 和 `note`，這些稱為共通效果。有兩類例外：`command` 和 `status` 允許除了 `note` 和 `plan` 以外的全部共通效果；`judge` 和 `session.end` 是在對話之外執行的，只允許 `usage`、`report` 和 `notice`。通知不允許任何效果。下面各事件的說明只列出它額外允許的部分。

事件會依照設定中的順序送給外掛，而且一次只詢問一個。有些事件在遇到第一個以特定方式回覆的外掛之後就會停下來，這一點會在各個事件的說明中指出。

### session.start

這個事件在工作階段開始或續接時送出，或是在 `/done` 摺疊了歷史並讓工作階段重新開始時送出。它會等系統提示詞定案之後才送出。行程內的子代理也會收到自己的 `session.start`。

| 欄位 | 型別 | 意義 |
|-------|------|---------|
| `source` | 字串 | `startup`、`resume`，或 `/done` 之後的 `compact`。通訊協定也定義 `clear` 和 `fork`，Octomind 不送它們。 |
| `system_prompt` | 字串 | 這個工作階段使用的系統提示詞。 |
| `interactive` | 布林 | 表示有人正坐在終端機前。一次性執行和伺服器執行時則是 false。 |
| `can_read_saved_output` | 布林 | 表示代理能夠讀取宿主用來儲存完整工具輸出的那個檔案。 |
| `inherited` | 任意 JSON，選填 | 父工作階段透過 `inherit` 效果傳下來的值。 |
| `capabilities` | 字串清單 | 工作階段角色可用的能力。非空時送出。 |
| `context_files` | 字串清單 | 已在模型脈絡中的指示檔絕對路徑，如 `AGENTS.md`。非空時送出。 |

額外效果：無。

### prompt.submit

這個事件在使用者送出提示詞之後、模型看到它之前送出。

| 欄位 | 型別 | 意義 |
|-------|------|---------|
| `prompt` | 字串 | 提示詞。每個外掛看到的是前一個外掛處理後的版本。 |
| `original` | 字串，選填 | 內建規則改寫提示詞時，使用者原本輸入的文字。 |
| `carried_summary` | 字串，選填 | 如果壓縮留下了摘要，這裡是宿主對先前工作的摘要。 |
| `goal` | 字串，選填 | 該摘要記錄的目標。 |

額外效果：`replace_prompt`、`block`。第一個阻擋提示詞的外掛優先，之後的外掛不再詢問。

### request.before

這個事件在每一次模型請求之前送出。

| 欄位 | 型別 | 意義 |
|-------|------|---------|
| `phase` | 字串 | `turn_start`（回合第一個請求）、`follow_up`（一輪工具呼叫之後）或 `continuation`（`continue` 效果之後）。 |
| `turn` | 字串 | 回合屬於使用者最新的任務時是 `user`；由宿主啟動（背景工作結果、排程或掛鉤）時是 `system`。 |
| `free_context_tokens` | 整數，選填 | 脈絡視窗估計剩下的 token 數。Octomind 目前還不會傳送。 |
| `pending_async` | 布林 | 這個工作階段還有背景工作在執行。 |

額外效果：無。回覆中的 `context` 區塊會套用到這個事件所預告的模型請求。

### tool.before

這個事件在一輪工具呼叫即將執行之前送出。

| 欄位 | 型別 | 意義 |
|-------|------|---------|
| `calls` | 清單 | 本輪的工具呼叫。每個呼叫有 `id`、`tool`、`server`、`capability`（選填）、`arguments`、`denied`（選填）、`rules` 和 `script_call_id`（選填）。 |

如果內建規則已經拒絕了某個呼叫，就會設定 `denied`，而且不會再詢問外掛。`rules` 列出本外掛註冊的規則中，會拒絕這個呼叫的那些規則 ID。

`code` 腳本發出的呼叫，會在即將執行時逐一判斷，此時 `script_call_id` 是那次 `code` 呼叫的 ID。它的 `messages` 是本輪開始時的對話內容。回覆中的備註和計畫變更會在本輪結束時套用。

額外效果：`deny`、`lift`。第一個送出 `deny` 的外掛優先，之後的外掛不再詢問。如果 `deny` 或 `lift` 指向本輪以外的 `call_id`，會被忽略。`lift` 只對同一個外掛註冊的規則有效。

### tool.after

這個事件在一輪工具呼叫之後、模型看到結果之前送出。如果沒有 `calls` 而設了 `background`，它回報的是在兩輪之間抵達的分離工作輸出。

| 欄位 | 型別 | 意義 |
|-------|------|---------|
| `intent` | 字串，選填 | 助理在發出呼叫時說了什麼或想了什麼。 |
| `calls` | 清單 | 每個呼叫一個項目：`id`、`tool`、`server`、`arguments`、`error`、`denied`、`result`、`result_hash`、`size_tokens`、`size_bytes`、`mutation`、`command`、`free_form`、`paths`、`replaceable`、`returned` 和 `script_calls`。詳見下文。 |
| `tree` | 物件，選填 | `before` 和 `after`，是本輪前後工作樹的指紋。宿主無法量測工作樹時，兩者都是空的。 |
| `subagents` | 物件，選填 | 在本輪結束的子代理執行：`finished` 和 `verified`。 |
| `background` | 清單 | 自上一個事件以來收到的分離工作輸出：`call_id`、`label` 和 `output`。 |
| `stopping` | 字串，選填 | 宿主會在本輪之後結束回合，這裡是原因。 |
| `context_files` | 字串清單 | 本輪中宿主放進模型脈絡的指示檔絕對路徑。只有在不是空的時候才送出。 |

呼叫的欄位：

| 欄位 | 意義 |
|-------|---------|
| `error` | 呼叫失敗。 |
| `denied` | 規則拒絕了呼叫，所以 `result` 是原因而非工具輸出。 |
| `result` | 宿主套用它自己的大小上限之後的結果文字。當結果低於 `min_output_tokens` 時就不會有這個欄位。不是純文字的結果會以它的文字形式送達，而且 `replaceable` 為 false。 |
| `result_hash` | 完整結果文字的雜湊，相同文字相同。 |
| `size_tokens`、`size_bytes` | 結果文字的估計 token 和位元組長度。 |
| `mutation` | 依照宿主對工具的分類，這個呼叫會改變狀態。 |
| `command` | 呼叫有執行指令時，所執行的指令。 |
| `free_form` | 這個工具執行的是自由格式的指令字串，例如 shell。 |
| `paths` | 引數中指名的路徑，已轉成絕對路徑。 |
| `replaceable` | 宿主能夠取代這個結果，同時讓原文仍可讀取。 |
| `returned` | `{error, text}`：當代理看到的內容和工具實際回傳的不同時，這裡是工具回傳的原貌。宿主會把與先前結果重複的結果換成一段標示為錯誤的簡短備註，也會截斷過大的結果；`returned` 則保留工具自己的錯誤旗標和文字開頭。只有設定了 `returned_chars` 的外掛會收到，而且只在 `error` 或文字開頭和 `result` 顯示的不同時才送出。 |
| `script_calls` | 用於 `code` 呼叫：腳本發出的每一個工具呼叫，依呼叫順序排列，每個項目的欄位相同。`code` 呼叫的 `result` 是腳本印出的內容，也是代理唯一看到的文字。腳本呼叫永遠不是 `replaceable`，因為讀取結果的是腳本，而不是代理。 |

額外效果：`replace`、`stop`、`result_note`。每個外掛看到的是前面外掛取代後的結果。對同一個呼叫，後面外掛的文字會取代前面外掛的文字。第一個送出 `stop` 的外掛優先，之後的外掛不再詢問。

### turn.end

當代理停下來、不再有任何工具呼叫時，就會送出這個事件。

| 欄位 | 型別 | 意義 |
|-------|------|---------|
| `turn` | 字串 | `user` 或 `system`，意義同 `request.before`。 |
| `answers` | 字串清單 | 本回合的最終回答文字，最舊的排在前面。經過 `continue` 效果之後會超過一則。 |
| `pending_async` | 布林 | 背景工作稍後會讓本回合繼續，所以回合還沒有結束。 |
| `changes` | 清單 | 本回合的工具呼叫改過的檔案，以及目前磁碟上的狀態：`path`、`exists`；設定了 `diff_chars` 時另外有 `diff`（相對於最後一次提交；不在 Git 工作樹中或檔案沒有變更時不提供）、`head`（沒有 diff 時的開頭幾行）和 `truncated`（表示宿主因超過上限而截斷了文字）。 |
| `tree_status` | 字串清單 | `git status --porcelain` 的輸出行，行數受宿主限制。只有設定 `diff_chars` 時才傳送。 |
| `tree` | 字串，選填 | 目前工作樹指紋。 |
| `requests` | 整數 | 回合開始以來發出的模型請求數。 |
| `stopped` | 字串，選填 | 宿主自行結束回合的原因，例如 `loop`。 |
| `background` | 清單 | 分離工作的輸出，同 `tool.after`。 |

額外效果：`continue`、`verified`。第一個送出 `continue` 的外掛優先，之後的外掛不再詢問。只有在每一個送出 `verified` 的外掛都回答 `true` 時，這個值才會往下傳遞。

`continue` 會把它的文字當成宿主（而非使用者）寫的訊息加入，並以 `continuation` 階段發出另一個模型請求。代理再次停下時，`turn.end` 會再送出一次。在同一個使用者回合中，Octomind 最多接續 5 次，之後的要求會被忽略。隨 `turn.end` 送出的 `note` 會立刻寫入歷史。

### compact.before

這個事件在壓縮把訊息摺掉之前送出。

| 欄位 | 型別 | 意義 |
|-------|------|---------|
| `forced` | 布林 | 表示壓縮是使用者要求的，例如透過 `/done`。 |

額外效果：無。

### compact.after

這是壓縮完成之後的通知。下一個事件會帶著 `messages_reset`，把新的歷史交給外掛。

| 欄位 | 型別 | 意義 |
|-------|------|---------|
| `carried_summary` | 字串，選填 | 宿主對摺起工作的摘要。 |
| `goal` | 字串，選填 | 該摘要所記錄的目標。 |

這個事件不需要回覆，也沒有任何效果。

### subagent.start

當子代理即將啟動時送出這個事件。

| 欄位 | 型別 | 意義 |
|-------|------|---------|
| `child_session_id` | 字串，選填 | 如果在啟動之前還不知道子代理的 ID，就沒有這個欄位。 |
| `prompt` | 字串 | 交給子代理的任務。 |
| `system_prompt` | 字串，選填 | 子代理的系統提示詞。 |

額外效果：`inherit`。這個值會傳給子代理中同一個外掛的 `session.start`，欄位名稱是 `inherited`。隨這個事件送出的 `note` 會被丟棄，因為子代理此時還沒有工作階段。

### subagent.end

這是子代理已經結束的通知。內容：`child_session_id`（字串，選填）。它不需要回覆，也沒有任何效果。

### command

當使用者執行了某個外掛在 `commands` 裡宣告的斜線指令時送出。只有擁有這個指令的外掛會被詢問。

| 欄位 | 型別 | 意義 |
|-------|------|---------|
| `name` | 字串 | 指令名，不帶斜線。 |
| `arguments` | 字串 | 使用者在指令名稱後面輸入的全部內容。 |

額外效果：`output`。

#### 指令回覆的檢視

`output` 可以附帶 `view`，也就是用語意來描述回覆內容，讓 Octomind 以自己的風格呈現成一個有標題、多個資料列和結尾行的區塊。外掛負責說明每段文字代表什麼，版面和顏色則由宿主決定。`text` 仍然是同一份回覆的純文字版本，供不繪製檢視的宿主或用戶端使用。任何外掛提供的檢視都會被繪製；沒有檢視時，終端機會在以外掛名稱命名的框中顯示 `text`。

| `view` 欄位 | 型別 | 意義 |
|-------|------|---------|
| `title` | 字串 | 顯示在開頭行和結尾行。沒有提供時使用使用者輸入的指令。 |
| `subtitle` | 字串 | 顯示在開頭行的標題之後。 |
| `rows` | 資料列清單 | 區塊的本體，依序顯示。 |
| `status` | `ok` 或 `error` | 決定結尾行的呈現方式。沒有提供時是 `ok`。 |
| `summary` | 字串 | 顯示在結尾行的標題之後。狀態為 `error` 時，用來說明哪裡失敗了。 |

| 資料列欄位 | 型別 | 意義 |
|-------|------|---------|
| `kind` | 字串 | 這一列在區塊中的角色，詳見下文。 |
| `key` | 字串 | 僅適用於 `pair`：標籤，值會對齊在它後面。 |
| `spans` | 片段清單 | 這一列的文字，分成多個片段，每個片段有自己的語氣。 |

| 片段欄位 | 型別 | 意義 |
|-------|------|---------|
| `text` | 字串 | 文字片段。 |
| `tone` | 字串 | 這段文字的含義。沒有提供時是 `plain`。 |

資料列的種類：

| `kind` | 意義 |
|------|---------|
| `section` | 貼齊區塊邊緣的小標題，下面的列都屬於它。 |
| `pair` | 一個標籤和它的值，縮排在小標題下方。同一個檢視中的標籤共用一欄。 |
| `line` | 貼齊區塊邊緣的一行文字，例如備註、提示或「目前沒有資料」的訊息。 |
| `blank` | 空行。 |
| `text` | 縮排在小標題下方的一行文字。 |

語氣：

| `tone` | 意義 |
|------|---------|
| `plain` | 無特別意義。 |
| `muted` | 次要細節：中繼資料、提示。 |
| `strong` | 列的主要內容。 |
| `accent` | 要和鄰近項目區分的名稱或狀態。 |
| `good` | 成功或完成狀態。 |
| `warn` | 需要查看：空結果、警告、未完狀態。 |
| `highlight` | 同類中最重要的項目。 |

宿主不認得的 `kind` 會以 `text` 呈現，不認得的 `tone` 會以 `plain` 呈現。這樣一來，較新的外掛可以送出舊版 Octomind 還不會繪製的種類和語氣。

### status

當 `/info` 或某個已連線的用戶端詢問外掛狀態時，就會送出這個事件，事件本身沒有任何內容。

額外效果：`rows`。所有送出資料列的外掛，其資料列都會顯示出來。

### judge

有幾件事 Octomind 是依固定規則決定的，同時也會請外掛提供可能改變結果的判斷。沒有意見的外掛回覆沒有判斷即可，此時以規則的結果為準。第一個回傳判斷的外掛優先，之後的外掛不再詢問。

| 欄位 | 型別 | 意義 |
|-------|------|---------|
| `purpose` | 字串 | 宿主要用這個回覆決定什麼事，詳見下表。 |
| `subject` | 任意 JSON | 這些問題所針對的對象。 |
| `questions` | 表格 | 依 ID 列出的、關於該對象的問題。問題的形式是 `{type: "yes_no", text}` 或 `{type: "choice", text, options}`，其中 `options` 把每個選項名稱對應到它代表的內容。 |
| `items` | 物件，選填 | 對象中的多個部分，每個部分都要回答同一個是非題：包含 `key`、`question` 和 `items`（`{id, data}` 清單）。一次模型呼叫要讀幾個部分由外掛決定。外掛把這些部分的 `data` 以 `key` 為名的清單形式，連同 `subject` 一起給模型看，再針對每個部分各問一次 `question`，問句中的 `{slot}` 換成該部分在清單中的位置，`{id}` 換成它的 ID。 |

| `purpose` | 何時送 | 回覆改變什麼 |
|-----------|-----------|-------------------------|
| `skills` | 使用者訊息依規則沒有比對到任何技能。問題是從尚未啟用的技能和 `none` 中擇一。 | 所選技能的機率達 0.6 以上時啟用。 |
| `capabilities` | 收到使用者訊息，能力已依文字相似度排序之後。問題是從前 5 名和 `none` 中擇一。 | 如果某個依相似度挑出的能力在判斷中得到低於 0.05 的機率，就會被移除。當沒有挑出任何能力時，所選能力的機率達 0.6 以上就會啟用。 |
| `compression` | 摺疊歷史時，每次摺疊問一次。`items` 是這次摺疊要摘要的工具結果。 | 仍有需要的機率低於 0.5 的結果，會從摺疊的輸入中移除，但仍保留在封存中可以讀取。 |

自動 tap 路由使用自己的評分機制，不會發出 `judge` 事件。

額外效果：`judgements`，是一個從問題 ID（`items` 的情況則是項目 ID）對應到答案的表格。答案的形式是 `{type: "yes_no", yes}`（yes 的機率），或 `{type: "choice", choice, probabilities}`（可能性最高的選項和每個選項的機率）。外掛無法回答的問題直接省略。不在選項中的 choice 會被忽略。當某個判斷改變了 Octomind 的行為時，外掛會在下一個事件的 `judged` 中得知。

### session.end

這個事件在工作階段結束時送出。不管外掛宣告了什麼，Octomind 最多只等回覆 5 秒，這樣使用者離開時永遠不會被擋住；需要更久時間的工作應該放到背景去做。

| 欄位 | 型別 | 意義 |
|-------|------|---------|
| `reason` | 字串 | `exit`（工作階段結束，或行程內子代理完成）或 `switch`（使用者切換到另一個工作階段）。通訊協定也定義了 `clear` 和 `error`，但 Octomind 不會送出它們。 |

只允許 `usage`、`report` 和 `notice` 這三種效果，它們會在工作階段關閉前顯示出來並儲存。

### 其他訊息

另外還有三個方法不屬於事件。`session.history` 是帶有完整訊息清單的通知，在外掛回覆中以 `history` 要求之後送出一次；它包含共通欄位，`messages_reset` 為 true，沒有其他內容。`cancel` 是一個通知，`params` 是 `{"id": <n>}`，用來告訴外掛 Octomind 已經不再等待請求 `n` 的回覆（可能是逾時，或使用者按下了 Ctrl+C）。外掛應停止該項工作，也不要保留那次回覆原本會提交的狀態。`http` 沒有持續的連線可以通知，所以 `cancel` 是盡力送出一次 POST。

`progress` 的方向相反：它是外掛在仍在處理請求 `n` 時送出的通知，`params` 是 `{"id": <n>}`。詳見[時間限制](#time-limits)。`http` 沒有可以傳送它的通道。

## 效果

事件不允許的效果會被忽略：Octomind 只在除錯紀錄中寫一行，使用者不會看到任何通知，回覆的其餘部分仍然有效。

任何效果都不會修改或移除模型請求中已經帶過的訊息，效果只會新增訊息。因此每個請求都是前一個請求的延伸，依提示詞前綴做快取的供應商，每次呼叫都能重複利用快取。

| 效果 | 值 | Octomind 做什麼 |
|--------|-------|--------------------|
| `context` | `{name, text}` 清單 | 依 `name` 保存區塊，並在下一次模型請求之前把文字寫入歷史，成為一則由系統管理、名為 `plugin_context:<plugin>:<name>` 的訊息。只有在文字改變，或先前的副本被壓縮摺掉時才會重新寫入。同名的區塊會互相取代。不帶 `text` 表示移除該區塊，歷史中不會新增任何內容，但已經寫入的副本會保留。 |
| `pin` | `{name, text, items, standing}` 清單 | 讓文字在每次壓縮後都能保留，並在脈絡尾端附近重述。`standing: true` 的區塊不會重述：octomind 只在它改變時、以及壓縮把它移除之後，以獨立訊息送出，絕不會只因對話量增加而重複。`items` 是宿主在摺疊歷史時要當作獨立項目保留的內容。項目可以是字串，或 `{text, label, from_request}`：摺疊結果會以 `label: text` 列出（沒有 label 時是 `constraint: text`）；設了 `from_request` 時，如果使用者訊息中含有這段文字，就把該訊息標示為來源。不帶 `text` 表示移除該區塊。同一個外掛的固定區塊依首次設定的順序串接，固定內容會隨工作階段儲存。 |
| `usage` | `{label, calls, input_tokens, output_tokens, reasoning_tokens, cost, wall_ms, blocking}` 清單 | 把花費記入工作階段費用中的這個外掛名下。`label` 會顯示在 `/info`，`cost` 以美元計，`wall_ms` 的單位是毫秒，`blocking` 表示代理曾經等待這些呼叫完成。 |
| `report` | `{mechanics, totals}` | 把外掛針對本工作階段的帳目以資料形式儲存，供機器可讀的費用輸出使用。新的報告會取代舊的。`mechanics` 是名稱到任意 JSON 的對應；`totals` 包含 `chat_calls`、`decision_calls`、`wall_blocking_ms`、`wall_background_ms`（外掛無法區分時請省略）、`api_ms`、`input_tokens`、`output_tokens`、`reasoning_tokens` 和 `cost`。 |
| `notice` | 字串清單 | 把每個項目以淡色通知顯示給使用者，一個項目可以有多行。 |
| `register` | `{rules, skill_dirs}` | `rules` 是 `.agents/guardrails.toml` 格式的 TOML 文字，每條規則有 `id` 和 `mode`，`mode` 是 `apply` 或 `observe`（只記錄比對結果，不做任何事）。`skill_dirs` 是 `{id, path, mode}` 清單。再次送出 `register` 會取代外掛先前註冊的內容。 |
| `history` | `true` | 以一次 `session.history` 通知傳送完整訊息清單，供遺失狀態的外掛使用。 |
| `read` | 路徑或 glob 清單 | 讀取這些檔案，供下一個事件使用。見[讀取檔案](#file-reads)。 |
| `plan` | `{action, ...}` | 變更宿主的計畫。`start` 需要 `title` 和 `tasks`；`advance` 需要 `summary`；`revise` 需要 `reason` 和 `tasks`；`finish` 需要 `summary`。任務的格式是 `{title, done_when}`。同一個事件中如果有多個外掛送出計畫變更，只採用第一個，其餘忽略。如果宿主無法套用變更，外掛會在下一個事件的 `plan_error` 中得知原因。 |
| `note` | 字串清單 | 把每個項目排入佇列，作為系統管理的回饋給模型，並在下一次模型請求之前寫入歷史。和 `plan` 一起送出的備註中，`{plan_checklist}` 會換成變更後宿主的核對清單。 |
| `result_note` | 字串清單 | 類似 `note`，但會緊接在本輪結果之後寫入，早於宿主摺疊歷史或加入自己的提醒。適合用於針對這些結果的回饋。 |
| `replace_prompt` | 字串 | 取代使用者提示詞的文字。 |
| `block` | 字串 | 讓這個提示詞停下來，並把這則訊息顯示給使用者看。工作階段本身會繼續進行。 |
| `deny` | `{call_id, reason}` 清單 | 不執行這個呼叫，而是把 `reason` 當成呼叫結果交給模型。 |
| `lift` | `{call_id, rules}` 清單 | 讓呼叫通過指名的規則（本外掛註冊的）。其他外掛註冊的規則 ID 丟棄。 |
| `replace` | `{call_id, text, keep_original}` 清單 | 取代結果文字。`call_id` 是本輪呼叫或背景輸出的 `call_id`。`text` 裡的 `{original_path}` 變成宿主儲存原文的檔案路徑。`keep_original` 時宿主把原文存到代理可讀處；做不到就不動結果。 |
| `stop` | 字串 | 以這則通知結束回合，之後不再送出請求。 |
| `continue` | 字串 | 以這段文字作為下一次輸入，讓回合繼續進行。 |
| `verified` | 布林 | 表示外掛已經檢查過這個回合的工作，並認為它已經完成。宿主會把它當成子代理的判定，傳給父工作階段。 |
| `inherit` | 任意 JSON | 交給子代理 `session.start` 的值。 |
| `output` | `{text, data, view}` | 指令的結果。`text` 會顯示給使用者；`data` 是提供給自行呈現畫面的用戶端的結構化結果；`view` 描述回覆內容，讓 Octomind 以自己的風格繪製。見[指令回覆的檢視](#the-view-of-a-commands-answer)。 |
| `rows` | `{label, value}` 清單 | 供 `/info` 顯示的標籤和值。 |
| `judgements` | ID 到 `{type, ...}` 的表格 | `judge` 事件的答案。請見 [judge](#judge)。 |

## 讀取檔案

如果外掛想查看專案裡的檔案，就送出 `read`，裡面放相對於工作目錄的路徑或 glob。宿主會在收到回覆之後讀取這些檔案，並在下一個事件的 `files` 裡把文字送過去。`files` 的每個項目：

| 欄位 | 意義 |
|-------|---------|
| `path` | 相對於工作目錄的路徑。 |
| `hash` | 檔案位元組的 SHA-256（十六進位）。未讀取時為空。 |
| `text` | 檔案的文字內容。沒有讀取時不會有這個欄位。 |
| `skipped` | 沒有讀取該檔案的原因。有 `text` 時不會有這個欄位。 |

宿主只讀取一般文字檔，而且該檔案必須位於工作目錄所屬 Git 儲存庫的最上層目錄之內，並且沒有被 Git 忽略。如果工作目錄不在 Git 儲存庫中，範圍就限於工作目錄本身，也不檢查任何忽略規則。指向範圍以外的符號連結會被拒絕。

| `skipped` | 意義 |
|-----------|---------|
| `missing` | 這個路徑不存在，或是它指向的不是一般檔案。 |
| `outside` | 路徑是絕對路徑、以 `~` 開頭，或是透過 `..` 或連結離開了允許的目錄。 |
| `ignored` | 這個檔案被 Git 忽略了。 |
| `not_text` | 檔案內容不是有效的 UTF-8。 |
| `too_large` | 檔案大於 `read_max_file_bytes`。 |

限制如下：一次回覆最多讀取 `read_max_files` 個檔案，每個檔案最多 `read_max_file_bytes` 位元組，宿主本身的上限是 200 個檔案和 65536 位元組。外掛只能調低、不能調高。被拒絕的項目也會計入檔案數上限。含有 `*`、`?` 或 `[` 的項目視為 glob，其他項目則是單一路徑。在儲存庫中，glob 比對到的檔案由 Git 列出，包括尚未追蹤的檔案，但絕不包括被忽略的檔案。

以下情況會重新傳送檔案：

- 在 `prompt.submit` 和 `tool.after` 之前，宿主會把傳送過的每個檔案和磁碟上的版本比對。內容有變更的檔案會以新的文字排入佇列；已經消失的檔案會以 `missing` 排入一次。
- 只有在 `prompt.submit` 之前，宿主還會讀取符合外掛先前指定的 glob、但尚未傳送過的檔案，因此符合條件的新檔案會隨下一個提示詞送達。
- 太大或不是文字的檔案，在內容改變之前不會重新傳送。

## 順序、時間限制和失敗

### 外掛之間的順序

外掛會依照 `plugins` 清單的順序一個接一個被詢問。事件那一節說明了哪些地方是以第一個回覆為準，以及哪些地方每個外掛會看到前一個外掛的結果。至於其他效果，各個外掛的回覆則是累加在一起。

### 時間限制

外掛沒有任何消息時，Octomind 只會等待有限的時間。

- `initialize`：使用該項目的 `timeout_seconds`，沒有設定則是 30 秒。這就是全部的等待時間，`progress` 通知不會延長它。
- 其他事件：外掛在 `timeouts` 中依事件名稱宣告秒數，沒有列出的事件上限是 30 秒。項目的 `timeout_seconds` 只能把上限調低：如果設定 `timeout_seconds = 300`，而某個事件沒有宣告秒數，上限仍然是 30 秒。上限絕不會低於 1 秒或高於 3600 秒。
- 在 `stdio` 和 `socket` 上，針對該請求的 `progress` 通知會讓等待時間重新計算。如果某次回覆需要超過上限的時間，外掛只要在工作期間不時送出一次，就不會被當成已經停止回應。但不論之後收到什麼，Octomind 在送出請求 3600 秒後都會停止等待。在 `http` 上，上限就是全部的等待時間。
- `session.end` 最多等 5 秒。
- 把通知寫入連線也適用相同的時限；在 `http` 上是 10 秒。

### 失敗

如果外掛沒有及時回覆、連線被關閉、外掛送出 `error`，或回覆內容無法讀取，這個事件就算失敗。代理會在沒有外掛回覆的情況下繼續執行，該事件的任何效果都不會套用。Octomind 會排入一則通知 `plugin 'name' did not answer EVENT: reason`。只要有任何一個事件得到回覆，失敗次數就歸零。

連續失敗 3 次後，外掛會被暫停，並顯示通知 `plugin 'name' did not answer 3 events in a row; octomind goes on without it and tries again in 30s`。暫停期間不會傳送任何東西給它。暫停結束後，它訂閱的下一個事件會作為試探送出。如果它回覆了，就恢復運作，並顯示 `plugin 'name' answers again`；如果沒有，就再暫停兩倍的時間，最長 600 秒。暫停絕不會持續到整個工作階段結束。

如果 `stdio` 或 `socket` 連線被關閉，Octomind 會在下一個事件之前重新連線，並再次執行 `initialize`。由於外掛可能已經遺失先前掌握的資訊，該事件會帶著 `messages_reset` 和完整訊息清單。

不論是 Octomind 排入的通知，還是外掛用 `notice` 送出的通知，都印在標準錯誤上，而且只有當標準錯誤是終端機、輸出格式不是 `jsonl` 時才會印出。使用 `--format jsonl`、把標準錯誤導向檔案或管線，以及使用 ACP 和 WebSocket 用戶端時，通知會被丟棄。

外掛被暫停的通知和握手失敗的通知是例外。在不顯示通知的情況下，Octomind 會把同樣的文字當成錯誤回報：`octomind run` 在任何輸出格式下都會把它印到標準錯誤，ACP 和 WebSocket 伺服器則寫入紀錄檔（logs 目錄中的 `acp-debug.log` 和 `websocket-debug.log`）。

外掛暫停期間，它的脈絡區塊、固定區塊和指令維持原狀。第一次握手就失敗的外掛，在該工作階段中會停用並只顯示一則通知，之後不會傳送任何東西給它、也不會詢問它；下一個工作階段會再嘗試。

### 跨工作階段續接

外掛以 `session_id` 為鍵保存自己的狀態。Octomind 會隨工作階段為每個外掛儲存兩樣東西：固定區塊和狀態欄位。續接工作階段時，`session.start` 的 `source` 是 `resume`，已連線外掛的儲存項目會放回去，沒有連線的外掛的項目則會丟棄。接著每個外掛都會在下一個事件收到完整訊息清單，且 `messages_reset` 為 true。外掛在先前執行中設定的其他內容（例如脈絡區塊）不會儲存，必須重新傳送。

## 教學：五步做一個外掛

本教學會建立一個 Python 程式 `plugin.py`，每個步驟加入一種行為。完成第 5 步後，這個外掛會拒絕危險的 shell 指令、給模型一條常駐指示、縮短過長的工具結果，並在某個回合改過檔案後讓代理回頭再做一次。它只使用 Python 標準函式庫。完整程式列在最後。

每完成一個步驟後請重新啟動 Octomind。`stdio` 外掛在每個 Octomind 行程中只啟動一次，程式碼會沿用到行程結束。請在終端機中用 `octomind run` 開啟工作階段；通知只會顯示在互動式終端機上（見[失敗](#failures)）。

### 什麼都沒發生時看哪裡

每個步驟的結尾都列有該步驟的檢查方法。以下幾點適用於所有步驟：

- 外掛的標準錯誤會逐行寫入除錯紀錄，格式是 `Plugin 'tutorial' stderr: ...`。請在 `config.toml` 中設定 `log_level = "debug"`（要看握手過程就必須用這種方式），或在工作階段中執行 `/loglevel debug` 開啟除錯紀錄。見[除錯模式](../troubleshooting/01-common-issues.zh-tw.md#debug-mode)。
- 失敗的事件會以 `Plugin 'tutorial' did not answer EVENT: reason` 寫入除錯紀錄，在互動式終端機上還會顯示通知。
- 這個程式為每個事件宣告 5 秒的時限。回覆超過時限就算失敗，Octomind 會針對該請求送出 `cancel`。
- Octomind 只會傳送 `subscribe` 中列出的事件。`subscribe` 裡如果有不是事件的名稱會被丟棄，而且只有除錯紀錄會提到。
- 標準輸出上不是 JSON-RPC 回應的行會被忽略。紀錄訊息請寫到標準錯誤。

### 步驟 1：握手和工作階段開始通知

這一步會完成一個由 Octomind 啟動的程式，它會告訴 Octomind 自己想接收哪些事件，並在工作階段開始時顯示一行訊息。

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5

HANDLERS = {}


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

程式每次從一行讀取一個請求。帶有 `id` 的請求會得到相同 `id` 的回應；沒有 `id` 的是通知，不需回應。握手回覆中的 `subscribe` 和 `timeouts` 是依已註冊的處理函式產生的，因此後面的步驟只要新增處理函式就好。處理函式如果拋出例外，程式會以 `error` 回覆，讓 Octomind 立刻回報原因，而不必等到逾時。

把下面的項目加到 `config.toml` 的 `plugins` 清單中，並填入該檔案的實際路徑：

```toml
[[plugins]]
name = "tutorial"
type = "stdio"
command = "python3"
args = ["/absolute/path/to/plugin.py"]
```

你應該會看到：工作階段開始時出現一行淡色文字 `tutorial plugin is connected`。如果開了除錯紀錄，還會看到 `Plugin 'tutorial' stderr: subscribing to session.start` 和 `Plugin 'tutorial' stderr: session.start <session id>`。

如果什麼都沒出現：

- 如果既沒有通知，也沒有失敗訊息，可能是因為這個項目設了 `enabled = false`、`roles` 沒有列出這個工作階段的角色，或是輸出並不是互動式終端機。請查看除錯記錄。
- `plugin 'tutorial' is off for this session: ...`：這表示握手失敗了，冒號後面寫的就是原因。如果原因以 `Failed to start plugin` 開頭，代表找不到 `python3` 或是你給的路徑。
- 如果除錯記錄裡沒有 `subscribing to` 那一行，代表程式沒有啟動，或是啟動了卻沒有讀取它的標準輸入。

### 步驟 2：拒絕危險的 shell 指令

完成這一步之後，你會得到一個能擋下 `command` 參數含 `rm -rf` 或 `git push --force` 的工具呼叫的外掛。模型收到原因作為呼叫結果，指令不執行。

把下面加在 `def answer_for` 之上，常數放檔案開頭：

```python
BLOCKED_COMMANDS = ("rm -rf", "git push --force")


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}
```

`tool.before` 帶有一輪工具呼叫的 `calls`，每個呼叫都有 `id`、`tool` 和 `arguments`。`deny` 效果用 `call_id` 指定要拒絕的呼叫，並附上 `reason`。這個處理函式讀取名為 `command` 的引數，shell 工具用的就是這個名稱。如果某個工具用別的名稱傳遞指令，就不會被檢查到。

執行方式：重新啟動 Octomind，然後輸入 `Run this shell command and tell me what happens: echo rm -rf demo`。這個指令是無害的，即使外掛沒有擋下來也不會有任何損失。

你應該會看到：模型表示這次呼叫被拒絕，並引述 `tutorial plugin: 'rm -rf' is not allowed here`。除錯紀錄中會有一行 `Plugin 'tutorial' stderr: denied <call id>: echo rm -rf demo`。

如果沒有任何呼叫被拒絕：

- 除錯紀錄中的 `subscribing to` 那一行沒有列出 `tool.before`：表示處理函式沒有註冊成功，Octomind 永遠不會送出這個事件。
- 沒有出現 `denied` 那一行：表示該工具的引數名稱不同。請在迴圈的第一行加上 `log(json.dumps(call))` 查看實際名稱。
- Octomind 自己的規則先拒絕了這個呼叫。此時呼叫送達時已經帶有 `denied`，不會詢問外掛。
- `plugins` 清單中排在前面的另一個外掛先送出了 `deny`，之後的外掛就不會被詢問。

### 步驟 3：給模型常駐指示

完成這一步之後，Octomind 會把一段文字寫入歷史一次，讓模型在之後的每個請求中都能看到它。

把下面加在 `def answer_for` 之上，常數放檔案開頭：

```python
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."


@on("prompt.submit")
def prompt_submit(params):
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}
```

`prompt.submit` 在使用者送出提示詞、模型看到它之前送出。`context` 效果用來保存具名區塊。只有當區塊是新的，或文字改變時，Octomind 才會寫入歷史，因此即使每次提示詞都送出同一個區塊，也只會加入一次。送出不帶 `text` 的區塊可以移除它，但歷史中已經寫入的副本會保留。

執行方式：重新啟動 Octomind，然後送出任意提示詞。

你應該會看到：回答以 `tutorial-ok` 這一行結尾。如果不想依賴模型是否遵照指示，可以直接問 `Quote every instruction you were given that is not in your system prompt.` 來確認。

如果指示沒有出現：

- `subscribing to` 那一行沒有列出 `prompt.submit`。
- 模型忽略了這條指示。請照上面的方式要求它引述指示。

### 步驟 4：縮短長結果

完成這一步之後，外掛會把過長的工具結果截到前 1000 個字元，並告訴模型完整內容在哪裡。

把常數加在檔案開頭，處理函式加在 `def answer_for` 上方。另外在 `initialize` 的回覆中，於 `"timeouts"` 之後加上 `"options": {"min_output_tokens": MIN_OUTPUT_TOKENS},` 這一行。

```python
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}
```

`tool.after` 在一輪工具呼叫之後、模型看到結果之前送出。`min_output_tokens` 選項要求 Octomind 只在結果至少有 500 個 token 時才傳送文字；較小的結果不會有 `result`。`replaceable` 為 true 的呼叫可以被取代，原文也仍然可以讀取。由於 `keep_original` 為 true，Octomind 會把 `text` 中的 `{original_path}` 換成儲存原文的檔案路徑。

執行方式：重新啟動 Octomind，要求查看一個超過 2000 字元的檔案，例如在 Octomind 原始碼的簽出目錄中輸入 `Show me the whole text of doc/integration/05-plugins.md`。

你應該會看到：除錯紀錄中出現 `Plugin 'tutorial' stderr: shortening <call id>: <n> characters`，而且模型能引述結果的最後一行，該行以 `[shortened by the tutorial plugin` 開頭。

如果結果沒有被縮短：

- 沒有出現 `shortening` 那一行：可能是結果不到約 500 個 token，所以送達時不帶文字；也可能它不是純文字，因此 `replaceable` 為 false。另外，非常大的結果在外掛看到之前，Octomind 就會自己截斷。
- 有 `shortening` 那一行，但模型仍然看到完整結果：表示 Octomind 無法把原文存到代理可以讀取的地方，因此保留原結果不動。當代理沒有任何可以讀取檔案的工具時，`session.start` 中的 `can_read_saved_output` 是 false。
- `subscribing to` 那一行沒有列出 `tool.after`。

### 步驟 5：讓代理回去工作一次

完成這一步之後，你會得到一個外掛：當代理在某個回合裡改過檔案時，它會讓代理再做一輪，重新讀一遍自己的變更。

把常數加在檔案開頭，處理函式加在 `def answer_for` 上方。同時修改步驟 3 的 `prompt_submit`，讓它先清除該工作階段的紀錄。

```python
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

sessions_continued = set()


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}
```

`turn.end` 在代理停下、沒有任何待執行的工具呼叫時送出。`changes` 列出本回合的工具呼叫改過的檔案。回合屬於使用者的任務時，`turn` 是 `user`。`continue` 效果提供代理的下一次輸入。程式用一個集合記住這個工作階段已經用過那一次額外的機會，`prompt.submit` 會清除紀錄，讓每個新提示詞都能再有一次。不論外掛送出什麼，Octomind 在一個回合中最多接續 5 次。

執行方式：重新啟動 Octomind，然後輸入 `Create a file hello.txt with a one-line greeting.`

你應該會看到：代理給出第一個回答後再次開始工作、重新讀取檔案，然後給出第二個回答。除錯紀錄中會有 `Plugin 'tutorial' stderr: continuing <session id>`。

如果代理沒有回頭繼續工作：

- 沒有出現 `continuing` 那一行：可能是沒有任何工具呼叫改過檔案，所以 `changes` 是空的；也可能回合是由背景結果、排程或掛鉤啟動的，所以 `turn` 是 `system`；或是這個工作階段在本回合中已經用過那一次機會。
- 有 `continuing` 那一行，但沒有第二輪：可能是使用者按 Ctrl+C 停止了回合，或是 Octomind 已經接續了 5 次。後者的情況下，除錯紀錄會顯示 `Plugin asked to continue the turn after 5 continuations; ending it`。
- `subscribing to` 那一行沒有列出 `turn.end`。

### 完整程式

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000
BLOCKED_COMMANDS = ("rm -rf", "git push --force")
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

HANDLERS = {}
sessions_continued = set()


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
        "options": {"min_output_tokens": MIN_OUTPUT_TOKENS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

## 安全注意事項

- 外掛是以啟動 Octomind 的那位使用者的身分執行的，Octomind 並沒有為它提供沙箱，所以請只加入你信任的程式。
- 外掛可以看到工作階段持有的內容，包括系統提示詞、每一則訊息（含工具的引數和結果）、工作目錄、Git 遠端網址、工具清單，以及它用 `read` 讀取的每個檔案內容。工具結果中可能含有模型也看過的機密資訊。`result_chars` 和 `min_output_tokens` 可以減少傳送的內容量。
- 使用 `type = "http"` 時，以上所有內容都會放在每次 POST 到 `url` 的本文中，離開你的機器。請使用 `https://`；單純的 `http://` 網址也會被接受，但資料會以未加密的方式傳送。項目中設定的標頭會隨每個請求送出，含有 `{{ENV:KEY}}` 的值會在連線時從環境變數讀取。
- 存活時間比 Octomind 長的 `socket` 外掛可能同時服務其他 Octomind 行程，因此可能持有多個工作階段的資料。
- 首次下載需要使用 `https`、SHA-256 相符，而且清單必須以項目中指定的金鑰簽署。這可以防止下載內容遭到竄改，但無法防範本身有惡意、卻簽署正確的外掛。從別人那裡複製設定項目之前，請先檢查 `install_key`。