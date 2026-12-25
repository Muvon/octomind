# Octomind AI 代理執行環境架構

這是一份給貢獻者的指南，你可以用它追蹤一個請求在 Octomind 執行環境中的完整路徑：從 CLI 設定出發，經過工作階段、MCP 工具和外掛。指南也標出了你在修改程式碼時必須維持的各個執行期邊界。

## 進入點與工作階段的設置

`src/main.rs` 會解析 clap 子指令並載入 `Config`，然後才分派到 `src/commands/`。如果只輸入 `octomind` 而不帶子指令，程式會使用 `run` 的預設參數。

| 模式 | 指令處理程式 | 工作階段的設置位置 |
|------|-----------------|---------------|
| 互動式或管線式 CLI | `src/commands/run.rs` | `src/session/chat/session/main_loop.rs` |
| WebSocket | `src/commands/server.rs` | `src/websocket/server.rs` |
| ACP stdio | `src/commands/acp.rs` | `src/acp/agent.rs` |
| 外部工作流程 | `src/commands/workflow.rs` | 由 `src/workflow/proc.rs` 驅動的 `octomind run --format jsonl` 子行程 |

所有傳輸方式都會在 `with_session_id` 內，把角色和 `SessionMode` 傳給 `src/session/context.rs` 中的 `init_session_services`。呼叫它的有 CLI 的 `init_session_runtime`（互動式與管線式）、ACP 的 `new_session` 和 `load_session`（不是 `initialize`），以及 WebSocket 在綁定工作階段和從磁碟重新載入時的流程。以工作階段為鍵的狀態應該在這裡加入，並在 `cleanup_session` 中釋放，而不是放在某一種傳輸方式裡。為工作階段另外產生的工作也必須進入 `with_session_id`。

MCP elicitation（伺服器向使用者索取輸入）是例外：每種傳輸方式會依照使用者能用什麼方式回應，設定自己的回答處理程式。互動式 CLI 在切換工作階段時會重新設定一次。回答處理程式由誰持有、請求如何轉送、資源如何清理，請參閱 [MCP elicitation](03-mcp-server-development.zh-tw.md#elicitation)。

CLI 的 `run` 路徑負責 `octomind send` 的 IPC 監聽器，以及設定檔中指定的 webhook 監聽器。ACP 和 WebSocket 使用各自的傳輸方式，並另外啟動 inbox 監看器，用來接收非同步的排程事件和工作事件。

你可以用下列進入點啟動工作階段或選擇傳輸方式（請分開執行每一個指令）：

```bash
octomind login
octomind run --name architecture-notes
printf '%s\n' 'Explain the session initialization contract.' | octomind run --format jsonl
octomind acp
octomind server --host 127.0.0.1 --port 8080
```

`run` 接受的位置參數是角色或標籤，而不是訊息。經由管線傳入的提示詞是從 stdin 讀取的；`--format plain` 和 `--format jsonl` 則是明確指定使用非互動式輸出。ACP 指令預期另一端是使用其 stdio 協定的用戶端；WebSocket 指令則是等待用戶端連線，不會從終端機讀取提示詞。工作流程的定義方式請參閱[工作流程](../usage/09-workflows.zh-tw.md)。

### 託管的 ACP 與無法回覆的執行

tap 執行或 `[[commands]]` 中的 ACP 項目，都會經過 `src/acp/driver.rs` 中的 `run_acp_command`。當對方看到的環境會與本行程相同時，它的 `open_peer` 會透過 `src/acp/hosted.rs` 中的 `AcpCommand::parse` 和 `Agent::start`，在另一個執行緒上經由記憶體內管道提供這個執行檔本身的 ACP 指令。如果遇到下列任一情況，同一套驅動程式會改為啟動子行程：要執行的是其他執行檔、需要沙箱、使用了 `--resume-recent`、工作目錄不同、該代理 ID 已經被託管，或是同名且已連線的 MCP 伺服器有互相衝突的啟動設定（`runs_with_other_launch`）。

託管的代理共用同一個行程，但不共用工作階段：它們使用各自工作階段的工具對應表，以及以「受服務的工作階段」為單位的遙測資料。宿主端不可以讓 ACP 寫入影響整個行程的旗標：`initialize` 會檢查 `on_agent_thread()`，而 `is_hosted()` 也能辨識在該執行緒之外執行的工作階段任務。託管代理的診斷訊息會寫入 `acp-debug.log`。在 release 模式下，託管代理一旦 panic，整個行程就會中止；它開啟的 MCP 連線則會一直保持到行程結束為止。

對於由 Octomind 驅動的代理（包括託管代理和 tap 代理），`src/session/prompt.rs` 中的 `no_reply_section` 會注入 `<delegated_run>`；對於其他非互動式或 JSONL 執行（包括工作流程步驟），它則注入 `<autonomy>`。互動式 CLI、WebSocket 和一般的 IDE ACP 工作階段兩者都不會注入。是否屬於委派執行，是依據 `initialize` 中的 ACP 用戶端身分或 `is_hosted()` 判斷的（請見 `src/agent/inputs.rs` 中的 `is_delegated`）。這兩個區段共用 `NO_REPLY_RULES`。如果要修改這些規則，請在執行環境中修改，並用多個模型測試，不要寫在 tap 提示詞、技能或工作流程步驟裡；那些地方只應該指定哪些動作需要明確核准，以及在無法請求核准時，該領域要採用什麼預設做法。

## 設定與角色

`src/config/loading.rs` 中的 `Config::load` 會選定設定檔路徑，必要時升級該檔案，然後合併它所在目錄中的所有 TOML 檔。載入順序是先 `config.toml`，接著是同一目錄中的其他一般檔案（依字母順序），最後才是 `mcp-*.toml`。合併時，資料表（table）會做深度合併；資料表陣列會串接起來，並且每個 `name` 只保留最後一個完整項目；純量陣列則會整個取代先前的陣列。合併完成後才進行反序列化、建立角色對應表和驗證。`OCTOMIND_CONFIG_PATH` 指定的是一個檔案和它所在的目錄，並不是只單獨載入那一個檔案。

`src/config/merge.rs` 中的 `Config::get_merged_config_for_role` 會挑出角色有引用的伺服器，以及透過 `auto_bind`（字串必須完全相同）比對到的伺服器。如果角色的 `allowed_tools` 清單不是空的，它會用來過濾明確列出的 `server_refs`。對於透過 `auto_bind` 加入的伺服器，解析時可能會把 `"<server>:*"` 附加到這份清單上，但這樣做並不會繞過伺服器自己的 `tools` 過濾條件，也不會繞過全域的 `[mcp].allowed_tools` 允許清單。合併時請讓全域過濾條件保持獨立。如果經過過濾後，某個伺服器沒有任何工具可用，就捨棄該伺服器；另外要注意，伺服器的 `tools` 清單留空代表**全部**工具，而不是**沒有**工具。

互動式 CLI 的角色通常會再套上 `schedule` 和 `monitor` 的覆蓋層（overlay）；管線、ACP 和 WebSocket 路徑則維持一般的角色合併結果。如果某個自行撰寫的角色帶有不可變的「工具對伺服器」授權對應表，那麼無論是自動綁定、重新合併還是覆蓋層，都無法擴大它的授權範圍。

舉例來說，你可以把下面這個角色加到設定目錄中與 `config.toml` 同層的 `roles.toml` 裡。如果是要取代同名的項目，就必須寫出完整的角色定義；名稱必須完全相符。

```toml
[[roles]]
name = "architecture_reader"
system = "Explain the supplied architecture text. State what the text does not establish."
welcome = "Paste the source or question to inspect."

[roles.model]
max_tokens = 8192

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind config --validate
octomind run architecture_reader
```

### 模型用途

Octomind 發出模型請求的用途有兩種，由 `src/providers.rs` 中的 `ModelPurpose` 表示。這個 enum 仍保留 `Supervisor` 變體，因為它是與 Octomind hub 之間契約的一部分；不過目前 octomind 的程式碼都不會送出這個值。

| 用途 | 設定來源 | 典型呼叫者 |
|---------|---------------------|-----------------|
| 主要 | `[model]`，可由角色設定檔和執行期指定的名稱覆寫 | 一般工作階段和工作流程步驟的請求 |
| 壓縮 | `[compression.model]` | 對話壓縮 |

完整的 `[model]` 設定是其他設定繼承的基準。角色和 `[compression.model]` 資料表只需要寫出要覆寫的部分。出廠設定中，這兩種用途的預設模型都是 `octohub:auto`，並如上所示透過 `octomind login` 完成驗證。覆寫設定中沒寫的欄位，`src/config/model.rs` 會依主要設定補齊；壓縮用途明確指定的預設值則來自 `config-templates/default.toml`。像 Besydr 這樣的外掛使用自己的模型設定。

## MCP 啟用與工具路由

執行環境會把呼叫路由到下列內建伺服器：

| 伺服器 | 提供的工具 |
|--------|--------------|
| `core` | code mode（`code` 和目錄搜尋）；啟用注意力或注意力治理功能時另有 `recall`；在委派的工作階段中另有 `context` |
| `orchestration` | `tap`、`schedule`、`monitor` |
| `runtime` | `mcp`、`skill`、`capability` 的管理 |
| `local` | `<workdir>/.agents/tools/` 底下的專案可執行工具 |

`initialize_servers_for_role_with_callback` 會啟動設定中的 stdio 和 HTTP 伺服器，並回報進度。接著 `tool_map::initialize_tool_map` 把每個可見的工具名稱對應到所屬伺服器的設定。一次工具呼叫會依序經過 `execute_tool_call` 和 `try_execute_tool_call`；內建工具的呼叫會進到 `route_builtin_tool`，外部工具的呼叫則經由 `mcp::server::execute_tool_call` 轉發出去。

系統中有兩份工具清單。`get_available_functions` 回傳所有可以呼叫的工具，供路由和顯示使用。`get_model_functions` 回傳的則是實際送給模型的工具。當 `[mcp] code_mode` 開啟時（這是預設值），送給模型的是內建工具；如果工作階段有外部工具，還會加上 `code`。外部工具的名稱會整理成目錄，放在 `code` 的描述中。當這份目錄超過 `mcp_response_tokens_threshold` 個 token（預設 20000，設為 `0` 表示不限制）時，`src/mcp/code/mod.rs` 會改為送出伺服器清單，並加入 `search_tools` 工具；腳本也可以用 `help("server")` 查詢某個伺服器。腳本中的工具呼叫會回到 `execute_tool_call` 處理，所以每一次呼叫都會經過防護規則和 `tool.before` 檢查。

動態 MCP 伺服器會在執行期更新工具對應表。當工作階段脈絡處於啟用狀態時，它們的登錄表以工作階段為鍵，執行前的檢查也會拒絕呼叫屬於其他工作階段的動態工具。`<workdir>/.agents/tools/` 底下的專案本機可執行工具使用名為 `local` 的虛擬伺服器，並會依照目前的工作目錄重新驗證。

## 工作階段脈絡與非同步輸入

`src/session/context.rs` 以工作階段 ID 為鍵，管理 inbox、tap 執行狀態、技能、排程、私有的 tap 角色、動態 MCP 伺服器和其他執行期服務。因此，即使底層的 MCP 連線是共用的，同時進行的 ACP 和 WebSocket 工作階段在邏輯上仍各有自己的佇列。當設定相符時，`src/mcp/tool_map.rs` 中的 `target_tool_map` 可以共用行程層級的工具對應表；託管工作階段和工具設定不同的工作階段則使用自己的對應表。

來自外部的非同步輸入會以 `InboxMessage` 的形式進入 `src/session/inbox.rs`，每則訊息都帶有具型別的來源標記，例如 schedule、monitor、背景代理或背景工作、tap 執行、技能、inject、webhook、防護規則的掛鉤或驗證器。外掛的備註走的是另外的路徑，並不是所有外掛備註都是 inbox 訊息。CLI 常駐程式、ACP 和 WebSocket 的迴圈會處理完佇列中的訊息，而且每一個注入的回合都走同一套 AI 回應管線。

如果要試用 CLI 常駐程式，請讓第一個指令持續執行，再從另一個終端機送出訊息：

```bash
printf '%s\n' 'Wait for the next request.' | octomind run --name architecture-demo --daemon --format jsonl
```

```bash
octomind send --name architecture-demo 'Explain which session services are initialized.'
```

Unix 的 IPC socket 位於 `$XDG_RUNTIME_DIR/octomind`，或是系統暫存目錄中帶有 UID 後綴的位置；Windows 則使用具名管道。即使持久化資料是共用的，這些通訊端點也只能在本機上使用（`src/directories.rs`、`src/commands/send.rs`）。

### 使用者回合與非同步工具呼叫

每個回合會先處理斜線指令，再針對使用者輸入執行技能啟用，之後提示詞才會進入防護規則、pipe、工作流程和各個層。下列位置都必須保留 `run_activation`：兩個 CLI 迴圈、ACP 的 `prompt`、WebSocket 的 `handle_user_message`，以及 `add_inbox_batch` 中處理 inbox 使用者回合的部分。行內的 tap capability 也會啟用技能。要追蹤模型請求，請從 `src/session/chat/session/api_executor.rs` 開始看；要追蹤回應處理、工具迴圈和 `run_validators`，請從 `src/session/chat/response.rs` 開始看。

符合條件的工具呼叫如果執行時間超過 `mcp.async_yield_seconds`，就可能轉為背景工作繼續執行（預設值 `0` 表示關閉此功能）。讓出控制權、交接、「執行中」回覆和 `wait` 的邏輯都在 `src/session/chat/response/async_calls.rs`。結果會儲存在 `src/session/background_jobs.rs`，再透過 `src/session/chat/response/tool_execution.rs` 中的 `add_late_tool_results` 併回對話紀錄。`src/providers.rs` 中的 `project_async_results` 會依供應商是否原生支援非同步，把結果整理成對應的格式。

### 輸出介面

`src/session/output.rs` 中的各種輸出接收端（sink）都使用核心 `src/protocol.rs` 中的 `ServerMessage`，與 `server` 這個 feature 是否啟用無關：

- `SilentSink` 會丟棄結構化事件，因為 CLI 的畫面是另外繪製的。
- `JsonlSink` 把每一則伺服器訊息序列化成 stdout 上的一行。
- `WebSocketSink` 透過 channel 轉發伺服器訊息。

ACP 會把同樣的內部事件轉換成 ACP 的 `session/update` 通知和擴充中繼資料，而不是把 WebSocket 的 JSON 序列化到 stdout。

## 持久化與壓縮

每個工作階段都有一份只能附加寫入、以 zstd 壓縮的 JSONL 紀錄檔，其路徑由 `src/session/logger.rs` 決定。`src/session/persistence.rs` 會重播紀錄中的摘要、訊息、指令紀錄、壓縮點與還原點，以及保留下來的知識。plan 和 schedule 模組則另外從同一份紀錄還原它們的快照。

負責協調壓縮的是 `src/session/chat/conversation_compression/` 中的 `check_and_compress_conversation`。自動壓縮通常會等到內容脈絡超過 Octomind 自行調整的某個 token 水位（觸發線）才執行。一項計畫任務完成，或是你送出新訊息時提示詞快取已過期，都可能讓它提早啟動。冷卻時間可能讓壓縮延後，但不會拖到超過內容脈絡上限。`/done` 使用同一套引擎，觸發類型是 `CompressionTrigger::Done`。壓縮成功後，系統會寫入一個 `COMPRESSION_POINT`、儲存新的狀態、保留數量有限的關鍵知識，並且通常會保存一份無損封存，用來保留摘要省略的內容。PACT 是由 `compression.attention.enabled` 或 `compression.attention.governance.enabled` 啟用的壓縮模式（後者預設開啟）。在 `conversation_compression/apply.rs` 中，如果封存驗證失敗，選用的 PACT 壓縮會中止；強制的 PACT 壓縮在儲存失敗後仍可繼續，只是該次週期無法精確回想原始內容。

在上面那個互動式的 `architecture-notes` 工作階段中，先完成任務並壓縮對話，然後離開：

```text
/done
/exit
```

```bash
octomind run --resume architecture-notes
```

`/done` 在 CLI 和 ACP 中會在提示詞階段被攔截，另外也有一個共用的指令處理程式，供 ACP 擴充指令和 WebSocket 指令訊息使用。使用者看得到的行為請參閱[壓縮](../usage/08-compression.zh-tw.md)。

### 外掛與可觀測性

監督和學習並不屬於 octomind 本身。外掛是一支獨立的程式，octomind 會把事件傳給它（工作階段開始、每一則提示詞、工具呼叫前後、回合結束），再套用它的回覆。外掛的宿主端程式碼在 `src/plugins/`，設定項目在 `src/config/plugins.rs`。新建立的設定檔會列出一個外掛，也就是 Besydr。octomind 從舊版內建監督器中保留下來的部分有 `src/session/accounting/`、`src/session/self_report.rs`、`src/session/recite.rs`、`src/session/notice.rs`、`src/session/repeat_guard.rs`、`src/mcp/tool_shape.rs`、`src/acp/handback.rs` 和 `src/plugins/workdir.rs`。使用者層面的說明請參閱 [Besydr 外掛](../usage/14-supervisor.zh-tw.md)和[學習](../usage/13-learning.zh-tw.md)。

Octomind 保留了 `max_identical_rounds` 這個強制停止上限、防護規則、壓縮和計畫狀態（可用 `/plan` 查看）。不要根據某一個可觀測性資料去處的內容，推斷另一個去處的內容：

- **費用記帳：** `src/session/accounting/` 追蹤外掛和背景壓縮代替工作階段花掉的費用，這些費用會顯示在 `/info`，以及費用紀錄的 `supervisor_accounting` 區段中。
- **持久化：** `src/session/mod.rs` 中的 `SessionInfo` 是會持久化的工作階段紀錄。只有在某項指標必須在重新啟動後仍然存在時，才把它加在這裡；加入時請使用 `#[serde(default)]`，並為續接工作階段補上測試。暫時性的狀態可以繼續以工作階段為鍵存放在記憶體中。
- **遙測：** `src/telemetry.rs` 中的 `Event` 定義了匿名傳輸資料的結構描述（schema）。呼叫 `record_count` 時請使用固定的 `Count` 變體，不要使用來自使用者設定的字串。`SessionScope::Served` 的資料列在 `record_session` 中取用其任務本地（task-local）工作階段的計數；其餘的計數歸到 `Process` 資料列。新增傳輸欄位時，請同時檢查產生端，以及接收端 `../octomind-api/app/src/Telemetry/EventModel.php` 中的欄位允許清單。另外要逐一檢查 CLI 結束和切換工作階段、ACP 中斷連線、WebSocket 關閉、結束和伺服器關閉，以及工作流程遙測（`record_workflow`）。panic 掛鉤會把一筆錯誤資料寫入 `telemetry-crashes.jsonl`，其中包含 `error_kind = "panic"` 和只指向原始碼的 `location`，留待下次執行時送出；絕對不要在那裡記錄使用者的路徑。

```text
/info
```

## 疑難排解與錯誤邊界

- 指令層和設置層使用 `anyhow::Result`，錯誤會附帶脈絡資訊。
- MCP 的參數錯誤和工具失敗會回傳 `Ok(McpToolResult::error(...))`，讓模型收到一個可以自行修正的工具錯誤。
- 中央路由或取消機制可能回傳硬性的 `Err`，由回應管線在傳輸邊界呈現出來。
- ACP 把 stdout 和 stderr 保留給協定流量使用；追蹤訊息和結構化的協定錯誤會寫入 Octomind 紀錄目錄中的檔案。

如果找不到某個工具，請先檢查角色的 `server_refs`、是否有完全相符的 `auto_bind` 標籤，以及 `allowed_tools`，然後再檢查 `src/mcp/tool_map.rs` 中的對應關係。在工作階段中，可以先執行：

```text
/mcp
/loglevel debug
```

要新增工作階段狀態時，請在動手修改之前，先找出所有的初始化和清理路徑：

```bash
rg -n 'init_session_services|cleanup_session' src/session src/acp src/websocket
```

## 原始碼目錄結構

```text
src/
  main.rs                         CLI parsing and subcommand dispatch
  commands/                       run, login, server, acp, tap, send, workflow
  config/                         TOML loading, merge, validation, migrations, roles
  agent/                          tap registry, manifests, capabilities, dependencies
  acp/                            ACP stdio agent and extension commands
  protocol.rs                     shared JSONL, WebSocket and ACP event frames
  websocket/                      WebSocket transport and server
  engine/                         outside coding programs that can run a WebSocket session
  workflow/                       external workflow schema, validation, execution
  mcp/
    mod.rs                        initialization and builtin/external tool routing
    tool_map.rs                   process and per-session tool-to-server maps
    process.rs                    external process state and notification bridges
    server.rs                     stdio and HTTP MCP clients
    core/                         recall and local project tools
    code/                         code mode and catalog search
    orchestration/                tap, schedule, monitor
    runtime/                      mcp, skill, capability management
    oauth/                        OAuth discovery, PKCE, callback, token storage
  session/
    context.rs                    session-keyed service registries
    persistence.rs                session replay and listing
    logger.rs                     compressed JSONL event log
    inbox.rs                      injected-message queue and source labels
    inject_listener.rs            octomind send IPC endpoint
    webhook_listener.rs           HTTP POST → script → inbox
    output.rs                     silent, JSONL, and WebSocket sinks
    chat/
      response.rs                 response and tool-call processing
      conversation_compression/   compression gate, summary, archive, knowledge
      session/                     setup, loops, commands, API preparation/execution
  plugins/                        plugin host: protocol, transports, install, per-session state
  sandbox/                        Linux Landlock and macOS Seatbelt policies
  logging/                        CLI/ACP/WebSocket tracing and ACP error sink
  providers.rs                    octolib adapter and model-purpose tagging
  directories.rs                 data, config, session, log, and runtime paths
```

測試通常放在同層的 `*_tests.rs` 檔案中，再用明確的 `#[path = "..."]` 模組宣告掛載進來。

## 主要相依套件

- `octolib`：供應商實作、模型中繼資料和本機向量嵌入
- `rmcp`：MCP 用戶端和協定型別
- `agent-client-protocol`：ACP 型別和 stdio 連線迴圈
- `tokio`：非同步執行環境、任務、行程、網路和 channel
- `clap`：CLI 解析
- `serde`、`serde_json` 和 `toml`：設定和協定序列化
- `hyper`：webhook HTTP 伺服器
- `tokio-tungstenite`：WebSocket 傳輸
- `crossterm`：互動式終端機輸入框（原始按鍵、bracketed paste、重繪即時顯示的那幾行）

## 另請參閱

- [從原始碼建置](01-building-from-source.zh-tw.md)
- [MCP 伺服器開發](03-mcp-server-development.zh-tw.md)
- [新增引擎](06-adding-an-engine.zh-tw.md)
- [設定參考](../reference/03-config-reference.zh-tw.md)
- [ACP 整合](../integration/02-acp-protocol.zh-tw.md)
- [WebSocket 伺服器](../integration/01-websocket-server.zh-tw.md)