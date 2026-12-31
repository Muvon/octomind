# 設定：在 TOML 中設定模型、角色與 MCP

本指南說明如何用 TOML 設定 Octomind 的模型、角色、工具和執行期上限，內容包括設定檔的位置、合併順序和覆寫方式。適合自行維護 TOML 設定的使用者。

## 建立和檢視設定

如果找不到任何 TOML 設定，Octomind 會自動建立預設設定。你也可以自己用指令建立或檢視：

```bash
octomind config             # create config.toml when absent
octomind config --show      # display key effective settings
octomind config --validate  # validate the merged configuration
octomind config --upgrade   # run the current migration explicitly
octomind configure          # interactive provider, credentials, and model setup
```

第一次以互動方式啟動 `octomind` 或 `octomind run` 時，如果還沒有設定檔，設定程式會在寫入範本之前讓你選擇：使用 Octomind hub、使用自己的供應商，或是略過。`octomind configure` 只會修改主要模型和壓縮模型的名稱，註解和其他設定都會保留；憑證則另外存放在使用者的 `.env` 檔案裡。如果你選擇自己的供應商，而且已安裝檢查代理工作的程式 Besydr，它也會詢問是否要設定 Besydr 的模型。

預設範本來自 `config-templates/default.toml`，已內嵌在執行檔中。較舊的設定會在載入時自動升級；遷移流程在取代原始檔案之前，會先在旁邊寫入一份帶版本號的備份。

## 檔案位置

| 平台 | 資料目錄 | 主要設定檔 |
|----------|----------------|------------------|
| macOS | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Linux | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Windows | `%LOCALAPPDATA%/octomind/` | `%LOCALAPPDATA%/octomind/config/config.toml` |

資料目錄裡還存放已儲存的工作階段、記錄檔、快取資料和 tap。以下兩個環境變數可以改變設定和狀態的存放位置：

| 變數 | 效果 |
|----------|--------|
| `OCTOMIND_DATA_DIR` | 取代平台的資料目錄，作為設定和其他持久狀態的存放位置 |
| `OCTOMIND_CONFIG_PATH` | 指定要使用的主要設定檔；它的上層目錄會成為多檔合併的目錄 |

如果想要一套獨立且會保存下來的環境，請在啟動 Octomind 之前設定資料目錄：

```bash
OCTOMIND_DATA_DIR="$HOME/.local/share/octomind-demo" octomind config --show
```

如果要載入另一份既有的設定，請使用它的絕對路徑。同一目錄裡的所有 TOML 檔也會一併載入：

```bash
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

`OCTOMIND_CONFIG_PATH` 不會改變憑證的位置：使用者的 `.env` 仍然放在 `<data-dir>/config/` 底下。只屬於本機的 socket 和 PID 檔使用系統的 runtime 目錄或暫存目錄，而不是 `OCTOMIND_DATA_DIR`。

使用自訂的設定路徑時，`config --show` 仍然會用標準設定路徑來標示輸出，`config --upgrade` 處理的也是那個標準路徑。一般載入則會自動遷移你指定的自訂檔案。

## 核心設定

隨附的根層設定開頭如下。請在任何 TOML 表格標頭之前修改這些既有的鍵，不要把它們加在 `[model]` 底下。`version` 交給遷移系統處理，不要自己修改。

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"

mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false

enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
auto_capabilities = true
```

當 `octomind run` 沒有收到標籤時，就使用 `default` 所指定的標籤。`assistant` 是內建 `muvon/tap` 提供的全域助理代理。如果 `[[roles]]` 裡的本機角色和某個 tap 代理同名，以本機角色為優先。

用下面的指令列出主題並選用其中一個：

```bash
octomind config --list-themes
octomind config --markdown-theme dark
```

所有根層欄位和驗證規則請參閱[設定參考](../reference/03-config-reference.zh-tw.md)。

## 模型設定檔和用途

Octomind 本身呼叫模型只做兩件事：

| 用途 | 設定 | 用在哪裡 |
|---------|---------------|----------|
| `main` | `[model]` | 目前工作階段的對話及其快取保溫 |
| `compression` | `[compression.model]` | 壓縮對話時所做的決定和摘要 |

`[model]` 設定了每一個欄位，其他設定檔都從它出發：

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

`[compression.model]` 和 `[roles.model]` 接受相同的欄位，用來做部分覆寫；省略的值會沿用 `[model]`。隨附範本為壓縮另外準備了一份完整的設定檔，模型名稱是 `octohub:auto`。像 Besydr 這樣的外掛是在它自己的設定裡選擇模型，不在這裡設定。Besydr 的兩個模型預設是 `octohub:auto`，需要登入 hub；當你選擇自己的供應商時，`octomind configure` 會詢問是否要設定它們。

模型名稱必須使用 `provider:model` 格式。在互動式 CLI 中，模型名稱的優先順序如下：

```text
runtime override > active role profile > tap model mapping > main [model]
```

舉例來說，設定好供應商的憑證之後，可以這樣執行：

```bash
octomind run -m 'openai:gpt-5.6-sol'
```

這樣改的是工作階段的模型名稱。壓縮仍然使用自己的模型設定檔；如果你要改用 Octomind hub 以外的供應商，也要一併設定它。請參閱 [AI 供應商](04-providers.zh-tw.md#使用你自己的金鑰)。

## 角色和標籤

指定一個名稱時，會先選用本機的 `[[roles]]` 項目，找不到才選用同名的 tap 代理。tap 代理的標籤有兩種寫法：`<namespace>` 代表某個命名空間的基本代理（`developer`），`<namespace>:<variant>` 代表私有 tap 提供的變體（`acme:reviewer`）；`<namespace>:default` 就是基本代理。完整範例、設定檔繼承和工具權限請參閱[角色](06-roles.zh-tw.md)。

## MCP 伺服器

預設的登錄清單宣告了三個內建 MCP 伺服器：

| 伺服器 | 工具群組 |
|--------|------------|
| `core` | `recall`，在啟用壓縮注意力或其治理功能時提供 |
| `orchestration` | tap、排程和監看工具 |
| `runtime` | MCP、技能和能力的管理 |

外部伺服器使用 `http` 或 `stdio`。如果使用 stdio，請把 `PROJECT_MCP_COMMAND` 設為你已安裝的 MCP 伺服器執行檔的絕對路徑；本範例假設它不需要任何引數就能透過 stdio 以 MCP 溝通。如果它需要引數，請加到 `args`。在用來啟動 Octomind 的 shell 裡匯出這個路徑（把範例路徑換成你自己的）：

```bash
export PROJECT_MCP_COMMAND="/path/to/installed/mcp-server"
```

把下面的定義存成設定目錄裡的 `mcp-project.toml`：

```toml
[[mcp.servers]]
name = "project_tools"
type = "stdio"
command = "{{ENV:PROJECT_MCP_COMMAND}}"
args = []
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

接著啟動對應的角色，並檢視伺服器：

```bash
octomind run developer
```

```text
/mcp
```

`auto_bind` 只比對完全相同的角色名稱。對於這樣新加入的伺服器參照，如果該角色的允許清單不是空的，它還會加上 `project_tools:*` 授權。只註冊伺服器並不會啟用它，必須透過 `auto_bind` 或角色的 `server_refs`。HTTP 標頭的值支援 `{{ENV:KEY}}`；如果沒有明確設定 `Authorization` 標頭，HTTP 用戶端可以使用 MCP 授權探索。HTTP 的設定方式請參閱 [MCP 工具](07-mcp-tools.zh-tw.md)和[設定參考](../reference/03-config-reference.zh-tw.md#mcp)。

## 多檔案設定

Octomind 會合併所選設定目錄裡的每一個 `*.toml` 檔：

1. 先載入 `config.toml`。
2. 其他一般的 TOML 檔依字母順序載入。
3. 名稱為 `mcp-*.toml` 的檔案最後載入；`mcp.toml` 屬於一般檔案。
4. 表格會遞迴合併，後面的純量值取代前面的值。
5. 表格陣列會串接起來；`name` 相同的項目會去除重複，保留最後一個。
6. 其他陣列由後面的值整個取代。

因此，像 `mcp-project.toml` 這樣的檔案，可以明確覆寫先前宣告的同名伺服器。同名的陣列項目中，最後一個會取代整個項目，所以伺服器或角色的必填欄位要全部重寫一次。即使設定了 `OCTOMIND_CONFIG_PATH`，也只有檔名字面上就是 `config.toml` 的檔案會最先載入。

舉例來說，把下面這段部分覆寫放進 `config.toml` 旁邊的 `settings.toml`，再驗證合併後的結果：

```toml
log_level = "debug"

[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## 重新載入執行中的行程（Unix）

送出 SIGHUP 之前，請先確認執行中的行程是 Octomind 0.80.2 或更新的版本。較舊的版本收到 SIGHUP 可能會直接終止。如果無法確認執行中的版本，就不要送出訊號。

儲存設定檔之後，對 Octomind 行程送出 SIGHUP：

```bash
kill -HUP <pid>
```

收到 SIGHUP 時，不論是互動模式或常駐模式的 `octomind run`，還是 `octomind acp` 和 `octomind server`，都會依照平常的合併順序重新讀取原本的設定目錄，並套用啟動時的 `-c` 覆寫。重新載入不會建立或遷移任何檔案，也不會重新讀取 `.env`。如果行程拒絕這次重新載入，它會把原因寫到 stderr 或服務記錄，並繼續使用上一次接受的設定。請修正檔案後再送一次訊號。

以下項目必須通過和新工作階段相同的本機憑證檢查：有變更的預設模型和已設定的角色模型、新增或變更的 `[taps]` 模型覆寫，以及新增或變更的明確壓縮模型（`[compression.model]` 的 `name`）。移除 tap 或明確壓縮模型的覆寫需要重新啟動，因為移除之後改用的模型，可能取決於啟動時載入的代理定義。沒有變更的選擇在套用新設定時不會再次檢查，過程中也不會聯絡任何供應商。如果你使用分割的設定檔，請把所有檔案都寫完再送出訊號。

同一個行程會繼續執行，既有的工作階段和 WebSocket 連線保持開啟。新的工作階段，以及下一個請求或收件匣回合，會使用通過檢查的變更，例如模型預設值、請求上限和設定的指令。進行中的回合仍沿用原本的設定。

既有工作階段會在實際套用重新載入時顯示通知，而不是在訊號抵達時。CLI 把通知寫到 stderr；JSONL 和 WebSocket 會送出 `status` 訊框，ACP 則送出代理思考更新。如果模型改變，通知會寫出新的模型名稱；如果工作階段無法切換，則寫出保留的模型和原因。在 CLI 中，啟用色彩時這則警告會以黃色標示。

既有的對話紀錄保留原本的系統訊息和歡迎訊息。以下選擇也會保留：你為工作階段明確指定的模型（包括 `--model` 和 `/model`）、從磁碟還原的模型、WebSocket 的 `/loglevel` 覆寫（跨角色切換時也一樣），以及 WebSocket 和 ACP 的結構化輸出模式。如果新的設定檔無法強制套用既有工作階段的 JSON 結構描述，或替代模型沒有通過供應商憑證驗證，該工作階段會保留原本的模型和請求設定，但仍套用其他可重新載入的設定。之後若有相容的重新載入，就能更新它的設定檔。使用 `commands_v1` 的 WebSocket 用戶端要到下一次綁定工作階段時，才會收到更新後的指令選單，而不是在訊號抵達時。

以下變更需要重新啟動：角色成員或預設角色、MCP 伺服器項目（包括網址、指令、工具和逾時）、角色或全域的工具權限、程式碼模式、能力對應或自動授權，以及會影響工具的注意力或治理開關。沙箱、外掛定義、遙測、內建 tap 來源、WebSocket 監聽位址、允許的來源和連線權杖屬於啟動設定。變更 `skills.auto_activation`、webhook 定義（`[[hooks]]`）或 `max_session_tokens_threshold` 同樣需要重新啟動；只要包含其中任何一項，整次重新載入都會被拒絕。重新載入不會重新啟動既有的 MCP 連線，也不會重建它們的工具對應表。Windows 不支援這個訊號。

## Tap 和能力覆寫

`[capabilities]` 用來選擇 tap 裡的供應商檔案。如果某個能力沒有覆寫，它的供應商名稱就是 `default`：

```toml
[capabilities]
codesearch = "octocode"
```

`[taps]` 只會改變 tap 代理的模型名稱；主要模型設定檔的其他部分仍然沿用，直到作用中角色的設定檔覆寫它們：

```toml
[taps]
"developer" = "ollama:glm-5.3"
```

這些範例需要某個 tap 裡有所選的能力供應商檔案，而且 Ollama 裡有所選的模型。把其中任一覆寫套用到既有的表格，然後執行：

```bash
octomind run developer
```

內建 tap 和要提供的版本由 `[registry] tap` 和 `ref` 設定；請參閱[設定參考](../reference/03-config-reference.zh-tw.md)。

## 專案指示和範本變數

如果工作目錄裡有 `AGENTS.md`，Octomind 會把其中的非空白內容當成專案指示載入新的工作階段，並且展開和角色 `system`、`welcome` 文字相同的預留位置。

舉例來說，把下面的文字放進專案的 `AGENTS.md`：

```text
Working directory: {{CWD}}
Explain your proposed changes before editing files. Preserve unrelated changes.
```

| 預留位置 | 值 |
|-------------|-------|
| `{{CWD}}` | 目前的工作目錄 |
| `{{ROLE}}` | 作用中的角色；展開時如果沒有提供角色，則為 `unknown` |
| `{{DATE}}` | 目前日期和時區 |
| `{{SHELL}}` | 目前的 shell 資訊 |
| `{{OS}}` | 作業系統資訊 |
| `{{BINARIES}}` | 偵測到的開發工具 |
| `{{GIT_STATUS}}` | Git 狀態；無法取得時為空字串 |
| `{{GIT_TREE}}` | 專案檔案樹；無法取得時為空字串 |
| `{{README}}` | 根目錄 README 的內容；無法取得時為空字串 |
| `{{SYSTEM}}` | 合併後的 shell、作業系統、目錄和工具資訊 |
| `{{CONTEXT}}` | 合併後的 README、Git 狀態和檔案樹脈絡 |

用下面的指令檢視脈絡值：

```bash
octomind vars            # list names
octomind vars --preview  # preview values (-p)
octomind vars --expand   # print full values (-e)
```

`octomind vars` 還會回報 `{{HOME}}`，但角色提示詞和 `AGENTS.md` 並不會展開 `{{HOME}}`。反過來說，角色提示詞的展開支援 `{{ROLE}}`，而單獨執行的 `vars` 指令沒有作用中的角色值可以列出。

## 疑難排解

**為什麼我改的設定沒有生效？** 檢查合併目錄裡載入順序較後面的檔案，並確認這個鍵放在正確的表格標頭底下。修改後請驗證：

```bash
octomind config --validate
octomind config --show
```

**為什麼我匯出的憑證被另一個值蓋掉了？** 載入順序是 shell 環境、使用者的 `<data-dir>/config/.env`，最後是工作目錄的 `.env`；後面載入的檔案會覆寫前面的值。範例請參閱 [AI 供應商](04-providers.zh-tw.md#環境檔案的優先順序)。

## 另請參閱

- [設定參考](../reference/03-config-reference.zh-tw.md)：完整的欄位參考
- [環境變數](../reference/04-environment-variables.zh-tw.md)：執行期和憑證相關變數
- [AI 供應商](04-providers.zh-tw.md)：模型閘道和供應商的設定
- [壓縮](08-compression.zh-tw.md)：壓縮的行為和設定
- [Besydr 外掛](14-supervisor.zh-tw.md)：`plugins` 清單，以及 Besydr 為 octomind 做什麼
- [工作流程](09-workflows.zh-tw.md)：外部工作流程的設定
