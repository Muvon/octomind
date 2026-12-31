# CLI 參考：Octomind 指令、旗標和選項

你可以從 shell 啟動工作階段、設定 Octomind，以及自動化工作流程。本參考說明每一個指令、旗標和引數，包括隱藏的項目。

## 概要

```bash
octomind [COMMAND]
octomind COMMAND --help
```

大多數選項要寫在所屬的子指令後面。全域的 `-c/--config` 選項可以寫在子指令之前或之後。除非另有說明，布林開關的預設值是 `false`，選填的值預設為未設定，可重複指定的選項預設為空清單。

子指令是選填的。只輸入 `octomind` 時，行為等同於以設定中的預設標籤執行 `octomind run`。

| 指令 | 用途 |
|---------|---------|
| `run` | 啟動互動式或非互動式的 AI 工作階段（主要指令）。 |
| `login` | 登入 Octomind 帳號或 ChatGPT 訂閱。 |
| `configure` | 以互動方式選擇供應商、憑證，以及主模型和壓縮模型。 |
| `server` | 啟動供遠端工作階段使用的 WebSocket 伺服器。詳見 [WebSocket 伺服器](../integration/01-websocket-server.zh-tw.md)。 |
| `acp` | 以 Agent Client Protocol 代理的形式透過 stdio 執行，用於整合編輯器。詳見 [ACP 通訊協定](../integration/02-acp-protocol.zh-tw.md)。 |
| `config` | 建立、驗證、顯示或升級設定。詳見[設定參考](03-config-reference.zh-tw.md)。 |
| `tap` | 加入登錄庫 tap（代理來源）、列出啟用中的 tap，或用 `tap init` 產生新 tap 的骨架。 |
| `untap` | 移除先前加入的 tap。 |
| `vars` | 顯示預留位置變數和它們解析後的值。 |
| `send` | 把訊息注入到正在執行中的具名工作階段。 |
| `workflow` | 列出 tap 的工作流程，或依名稱或本機 TOML 檔案執行其中一個。詳見[工作流程](../usage/09-workflows.zh-tw.md)。 |
| `completion` | 產生 shell 自動補全腳本。 |
| `complete` | 隱藏指令：印出快取的補全候選項目。 |
| `help [COMMAND]...` | 由 Clap 產生的說明，也支援巢狀指令，例如 `help tap init`。 |

### 全域設定覆寫

你可以用 `-c/--config KEY=VALUE` 在單次執行中覆寫某個既有的設定值。`KEY` 是以點號分隔的路徑，這個選項可以重複使用。值能當作 TOML 值解析時就依 TOML 解析，否則當作字串。指定未知的鍵，或路徑穿過陣列時會回報錯誤；不支援陣列索引。覆寫的值不會存進設定檔，而且不能和 `config` 或 `configure` 子指令一起使用。

```bash
octomind -c max_identical_rounds=0 run
octomind run -c max_identical_rounds=0 -c log_level=debug
```

在 macOS 和 Linux 上，全域設定檔位於 `~/.local/share/octomind/config/config.toml`（Windows 上是 `%LOCALAPPDATA%\octomind\config\config.toml`）。你可以用 `OCTOMIND_CONFIG_PATH` 覆寫載入路徑，或用 `OCTOMIND_DATA_DIR` 搬移整個資料目錄。載入和儲存如何使用這些路徑，請見[環境變數](04-environment-variables.zh-tw.md)。

### 設定重新載入（Unix）

在 Unix 上，請先確認執行中的行程是 Octomind 0.80.2 或更新版本，因為舊版本收到 SIGHUP 時可能會直接結束。儲存設定之後，對正在執行的 `octomind run`、`octomind acp` 或 `octomind server` 行程使用 `kill -HUP <pid>`。同一個行程會繼續執行，進行中的回合沿用原本的設定。通過檢查的變更會套用到新的工作階段和下一個回合；沒有通過的變更會被拒絕，系統繼續使用最後一次接受的設定。Windows 不支援這個訊號。哪些設定需要重新啟動才會生效，請見[重新載入設定](../usage/03-configuration.zh-tw.md#重新載入執行中的行程unix)。

### TAG 解析

`run`、`server` 和 `acp` 接受一個選填的 `TAG`：

- **角色名稱**：比對你設定中的 `[[roles]]`。如果角色和某個 tap 代理同名，角色優先。
- **tap 代理名稱**（例如 `developer`）：透過你已安裝的 [tap](../integration/04-tap-system.zh-tw.md) 解析；命名空間 `<name>` 的基礎代理是某個 tap 中的 `agents/<name>/default.toml` 檔案。`acp` 和 `/role` 指令也是如此。`tap` 工具的 `role` 參數只能指向 tap 代理，因此設定中的角色在那裡永遠不會獲選。
- **變體** `<namespace>:<variant>`（例如 `acme:reviewer`）：私有 tap 中的 `agents/<namespace>/<variant>.toml` 檔案。`<namespace>:default` 就是基礎代理 `<namespace>`。如果沒有任何 tap 提供該變體，系統會回報錯誤，並列出該命名空間下的代理。變體屬於例外做法；專長應該寫成技能（見 [技能或變體](../integration/04-tap-system.zh-tw.md#技能還是變體)）。
- 省略時：使用設定中的 `default` 標籤。

模型的解析優先順序由高到低依序是：明確指定的執行期覆寫 > 角色設定檔 > tap 名稱對應 > 必填的主模型 `[model]`。

只有 `run` 和 `workflow` 接受 `--format`。兩者都只接受 `plain` 或 `jsonl`；其他任何值都會被 clap 拒絕。

## `octomind configure`

畫面上只有一份清單：最前面是 Octomind hub（建議選項），接著是所有支援的供應商，最後是「Skip for now」。輸入文字可以篩選，按 Enter 選取，按 Esc 的效果和 Skip 相同。hub 的設定流程沿用 `octomind login`，並把主模型和壓縮模型都設為 `octohub:auto`。已經有金鑰的供應商會排在最前面。如果你選擇直接使用某個供應商，設定流程會以隱藏輸入的方式詢問它的金鑰和其他缺少的必要變數（沒有輸入任何內容時會再問一次），接著提供可篩選的模型清單，其中有一列「other」讓你自行輸入模型 ID。OpenRouter 和 Ollama Cloud 的清單是從它們的公開模型目錄抓取的；如果抓取失敗，你就自行輸入 ID。選好主模型後，設定流程會詢問 `Use <model> for compression too? It shortens long conversations; a cheaper model often fits. [Y/n]`；按 Enter 表示兩個用途都使用同一個模型，輸入 `n` 則會開啟壓縮模型的選擇清單。

```bash
octomind configure
```

在所選的設定檔中，只有 `[model].name` 和 `[compression.model].name` 會改變，註解和其他設定都會保留。新建立的設定檔使用內嵌的範本。憑證會寫入使用者範圍的 `<data-dir>/config/.env`（在 Unix 上只有擁有者可以讀寫），絕對不會寫進 `config.toml`。選擇 Skip 時，既有的設定維持不變；如果是第一次執行，則寫入預設範本。最後的摘要會列出每個模型和供應商，以及對應的金鑰是否存在。
之後要修改時，可以再執行一次 `octomind configure`；只想在單一工作階段中切換時，使用 `/model provider:model`；也可以直接編輯畫面上顯示的設定檔路徑。

檢查代理工作的程式 Besydr 使用自己的兩個模型，預設是 `octohub:auto`，需要 hub。在你選擇自己的供應商之後，而且只有在已安裝 Besydr 時，設定流程才會說明 Besydr、顯示 `besydr config --check` 的那一行，並詢問 `Set up Besydr's models now? [y/N]`；`y` 會執行 `besydr configure`，按 Enter 則略過。選 hub 和 Skip 時不會詢問任何事。當設定中有啟用的 `besydr` 外掛時，摘要會有一列 `besydr`：`on` 加上模型、`off` 加上原因、`not installed yet`，或在檢查失敗時顯示 `unknown`。

當設定檔不存在，而你第一次以互動方式啟動 `octomind` 或 `octomind run` 時，建立設定檔之前也會先顯示這個畫面。條件是 stdin 和 stdout 都是終端機，而且沒有指定 `--format` 或 `--daemon`。其他指令和非互動執行沿用原本直接建立預設設定的行為，不會提示你。明確執行 `configure` 時，stdin 和 stdout 也都必須是終端機；如果要自動化，請使用 `octomind config --model provider:model`，並編輯 `config.toml`。

## `octomind login`

登入 Octomind hub：你在瀏覽器中確認代碼，Octomind 會把你的 hub 金鑰存到它的 `.env` 檔案。

| 旗標 | 說明 |
|------|-------------|
| `--force` | 即使這台機器上已經有帳號的登入工作階段，仍然重新登入。 |
| `--no-browser` | 只印出確認網址，不嘗試開啟瀏覽器。 |

```bash
octomind login
octomind login --force --no-browser
```

使用 `octomind login chatgpt` 可以用 ChatGPT 帳號登入。帶有 `chatgpt:` 前綴的模型會使用已登入帳號的 ChatGPT 方案：

```bash
octomind login chatgpt
octomind run -m 'chatgpt:<model>'
```

加上 `--force` 可以重新登入；加上 `--no-browser` 則只印出授權網址，不開啟瀏覽器。`chatgpt:` 前綴的說明請見[供應商參考](../usage/04-providers.zh-tw.md#供應商參考)。

## `octomind config [OPTIONS]`

建立、驗證、顯示或升級設定。不帶任何旗標時，如果還沒有設定檔就建立預設設定；否則這個指令本身不做任何變更。

Octomind 會先載入設定再執行子指令，所以即使是 `--show` 或 `--validate` 也可能建立或移轉設定。

**會修改設定的旗標**（套用變更後，儲存到載入設定時使用的路徑）：

| 旗標 | 說明 |
|------|-------------|
| `--model MODEL` | 設定根層級的模型（格式為 `provider:model`）。 |
| `--log-level <none\|info\|debug>` | 設定記錄層級（不分大小寫）；其他值會回報錯誤。 |
| `--mcp-providers <a,b,c>` | **取代** MCP 伺服器清單：先清除所有已設定的伺服器，再把指定的每個名稱以 `builtin` 伺服器的形式加入（逾時 30 秒）。 |
| `--mcp-server <name,key=value,...>` | 加入或更新一個 MCP 伺服器。格式說明見下面的 [`--mcp-server` 格式細節](01-cli-reference.zh-tw.md)。 |
| `--system TEXT` | 寫入或重設舊版的根層級 `system` 欄位。目前的工作階段提示詞來自 `[[roles]].system`，因此建議改為編輯角色。 |
| `--markdown-enable BOOL` | 啟用或停用 markdown 呈現。 |
| `--markdown-theme THEME` | 設定 markdown 主題（必須是 `--list-themes` 列出的主題之一）。 |

**檢視與維護用的旗標：**

| 旗標 | 說明 |
|------|-------------|
| `--show` | 顯示精選的摘要（模型、記錄、呈現方式、角色、憑證和 MCP），而不是完整輸出 TOML 內容。 |
| `--validate` | 驗證設定，不做任何變更。 |
| `--list-themes` | 列出可用的 markdown 主題。 |
| `--upgrade` | 在需要移轉時升級並改寫標準設定檔。 |

**關於 `--api-key`：** 參數解析器接受 `--api-key provider:key` 引數，但基於安全考量，API 金鑰永遠不能儲存在設定檔裡，因此修改設定的流程在執行時會拒絕它。請改為設定供應商的環境變數；[環境變數](04-environment-variables.zh-tw.md)列出了各個憑證變數，並附有範例。

`--list-themes`、`--show`、`--validate` 和 `--upgrade` 只能單獨使用：把它們彼此併用，或和會修改設定的旗標（包括 `--api-key`）併用，都會視為用法錯誤而拒絕。需要值的選項只接受一個值。`--markdown-enable` 必須是 `true` 或 `false`；`--system default` 會清除舊版提示詞。

```bash
octomind config --model octohub:auto --log-level debug
octomind config --markdown-enable true --markdown-theme dark
octomind config --system default
octomind config --mcp-providers core,runtime,orchestration
octomind config --upgrade
```

`--api-key PROVIDER:KEY` 沒有短旗標，只接受一個字串；請改用環境變數提供憑證。

### `--mcp-server` 格式

`--mcp-server name,key=value,...`：以逗號分隔的第一個部分是伺服器名稱，其餘部分是 `key=value` 配對：

| 鍵 | 意義 |
|-----|---------|
| `type` | `http`、`stdio` 或 `builtin`（預設為 `http`）。 |
| `url` | 端點網址，類型為 `http` 時**必填**。 |
| `command` | 要啟動的執行檔，類型為 `stdio` 時**必填**。 |
| `args` | 傳給 `stdio` 指令的引數，以空格分隔。 |
| `timeout` / `timeout_seconds` | 每次操作的逾時秒數（預設 `30`）；工具呼叫回報進度時會重新計算閒置期限，使用者正在回答 MCP 詢問時則暫停計時。 |

名稱不可以是空白，而且每個選項都必須包含 `=`。只有第一個 `=` 用來分隔鍵和值，因此 `url=http://localhost:9000/mcp?mode=read` 和 `args=--mode=read` 的值都會完整保留。輸入格式錯誤時會回報錯誤，而且不會儲存任何內容。

```bash
# HTTP server
octomind config --mcp-server "search,url=http://localhost:9000,timeout=60"

# stdio server
octomind config --mcp-server "files,type=stdio,command=octofs"
```

**範例：**

```bash
# Create a default config (only if none exists; otherwise reports
# the current state with no changes — it does NOT regenerate).
octomind config

# Show current settings
octomind config --show

# Validate config
octomind config --validate

# List themes
octomind config --list-themes
```

## `octomind run [TAG]`

啟動互動式或非互動式的 AI 工作階段。

| 旗標 | 短 | 說明 |
|------|-------|-------------|
| `TAG` | | 角色名稱或 tap 代理標籤（例如 `developer`，或私有 tap 中的變體 `acme:reviewer`）。省略時使用設定中的 `default`（`assistant`）。 |
| `--name NAME` | `-n` | 建立具名工作階段；如果同名工作階段已經存在，就續接它。 |
| `--resume [SESSION]` | `-r` | 依名稱續接工作階段；在互動式 TTY 中只輸入 `--resume` 時，會開啟最近工作階段的選擇清單 |
| `--resume-recent` | | 續接目前目錄中最近的工作階段 |
| `--format FORMAT` | | 輸出模式：只接受 `plain` 或 `jsonl`，其他值會被拒絕。預設未設定，此時視為 `plain`。 |
| `--model MODEL` | `-m` | 覆寫模型（格式為 `provider:model`） |
| `--readonly` | | 啟動唯讀工作階段：只有 MCP `readOnlyHint` 註記為 true 的工具會提供給模型並可以執行。沒有任何註記的工具視為可修改資料，而 shell 執行器宣告 `readOnlyHint: false`，所以唯讀工作階段沒有 shell。這種工作階段不能委派任務，`/run` 和 `/workflow` 也會被拒絕。唯讀模式在整個工作階段期間有效，續接時不論有沒有加這個旗標都會恢復；用 `--readonly` 續接原本可寫入的工作階段，會讓它從此變成唯讀。在程式模式中，工具目錄只列出唯讀工具。這項限制只針對模型可以呼叫的工具；你自行設定的腳本（技能的 `validate` 腳本、防護規則腳本、掛鉤）仍然會執行。 |
| `--daemon` | | 讓工作階段持續存活，以便接收注入的訊息。無介面使用時請搭配 `--format jsonl`；在 TTY 中使用時仍可互動。 |
| `--sandbox` | | 把檔案系統寫入限制在工作目錄內。詳見[沙箱](#sandbox)。 |
| `--hook NAME` | | 依名稱啟用 webhook 掛鉤（在 `[[hooks]]` 設定中定義）。可重複指定。詳見[常駐程式與掛鉤](../integration/03-daemon-and-hooks.zh-tw.md)。 |
| `--schema PATH` | | JSON Schema **物件**檔案的路徑，用來限制模型的輸出必須符合它（結構化輸出）。解析出的模型必須支援結構化輸出，否則執行會立即失敗。詳見下面的說明。 |

**互動模式與 `--format`：** `--format` 預設未設定。如果省略它而且 stdin 是 TTY，工作階段會以**互動**方式執行。如果指定了 `--format`（`plain` 或 `jsonl`），**或是** stdin 是管線輸入，工作階段會以**非互動**方式執行，並從 stdin 讀取輸入。在程式內部，未設定的格式視為 `plain`。

`run` 沒有訊息引數，唯一的位置引數是 `TAG`。指定 `--format` 時，非常駐的執行需要從管線傳入非空的 stdin；如果 stdin 是 TTY，會回報錯誤。續接工作階段而沒有明確指定標籤時，會恢復儲存下來的角色。

**常駐模式：** `--daemon` 會讓工作階段在回合結束後繼續存活。搭配 `--format jsonl` 可以得到無介面的事件串流。如果在 TTY 中執行且沒有指定 `--format`，啟動時會使用空白的初始輸入，終端機維持互動狀態。要再注入訊息，請使用 [`octomind send --name <name>`](#octomind-send)。

**結構化輸出（`--schema`）：** 傳入 JSON Schema **物件**檔案的路徑，即可限制模型的輸出。這個結構定義會套用到工作階段整個生命週期中的每一則助理回覆，包括多回合對話、續接和常駐模式，而底層的工具呼叫仍照常進行。如果解析出的模型回報不支援結構化輸出，執行會在向供應商發出請求之前就失敗。結構定義只是執行期的覆寫，不會保存下來，所以續接時要再傳一次。它和 `--format jsonl` 搭配使用最有幫助。可直接使用的範例在 [`config-templates/todos.schema.json`](../../config-templates/todos.schema.json)。

**範例：**

```bash
# Interactive session with the default tap agent
octomind run

# Tap agent
octomind run developer

# Read-only session
octomind run developer --readonly

# Non-interactive: pipe message via stdin
echo "Explain the auth module" | octomind run --format plain

# Named session
octomind run --name feature-auth

# Resume session
octomind run --resume feature-auth
octomind run --resume-recent

# Daemon mode with webhook
echo "Wait for build events" | octomind run --name ci-watcher --daemon --format jsonl --hook github-push

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6

# Structured output — constrain replies to a JSON Schema (structured-output models only)
echo "List the top 3 TODOs" | octomind run developer --format jsonl --schema config-templates/todos.schema.json
```

## `octomind server [TAG]`

啟動供遠端 AI 工作階段使用的 WebSocket 伺服器。

| 旗標 | 短 | 說明 |
|------|-------|-------------|
| `TAG` | | 角色名稱或 tap 代理名稱 |
| `--host HOST` | | 綁定位址（預設 `127.0.0.1`） |
| `--port PORT` | `-p` | 連接埠（預設 `8080`） |
| `--sandbox` | | 把檔案系統寫入限制在工作目錄內。詳見[沙箱](#sandbox)。 |
| `--allow-origin ORIGIN` | | 允許帶有指定 `Origin` 標頭的瀏覽器連線；可重複指定。未列出的來源會被拒絕，沒有 `Origin` 的原生用戶端則不需要列入。 |

**範例：**

```bash
octomind server
octomind server --host 0.0.0.0 --port 9090
octomind server developer --sandbox
octomind server --allow-origin http://localhost:3000
```

## `octomind acp [TAG]`

以 Agent Client Protocol 代理的形式透過 stdio 執行（用於整合編輯器）。

| 旗標 | 短 | 說明 |
|------|-------|-------------|
| `TAG` | | 角色名稱或 tap 代理名稱 |
| `--readonly` | | 和 `octomind run --readonly` 相同：只有 MCP `readOnlyHint` 註記為 true 的工具會提供並可以執行，而且工作階段不能委派任務。 |
| `--name NAME` | `-n` | 工作階段名稱（用戶端建立工作階段時使用） |
| `--resume SESSION` | `-r` | 依名稱續接指定的工作階段 |
| `--resume-recent` | | 續接最近的工作階段 |
| `--model MODEL` | `-m` | 覆寫模型（格式為 `provider:model`） |
| `--effort LEVEL` | | 覆寫推理力度，可用值為 `none`、`low`、`medium`、`high`、`xhigh` 或 `max`。沒有指定時，工作階段使用角色設定的層級。續接時如果沒有加這個旗標，會沿用啟動時的層級。 |
| `--sandbox` | | 把檔案系統寫入限制在工作目錄內。詳見[沙箱](#sandbox)。 |

**範例：**

```bash
octomind acp
octomind acp developer --sandbox
octomind acp -m openai:gpt-5.6-luna
```

## `octomind tap [TAP] [PATH]`

加入或列出登錄庫 tap（類似 Homebrew 的代理來源）。請把下面的 `myorg/my-tap` 和本機路徑換成你自己的 tap。`myorg/my-tap` 會解析成儲存庫 `myorg/octomind-my-tap`。

| 引數 | 說明 |
|----------|-------------|
| `TAP` | tap 識別字（格式為 `user/repo`）。省略時列出所有 tap。 |
| `PATH` | 選填的本機路徑。提供時會建立符號連結，而不是從 GitHub clone。 |

**範例：**

```bash
# List all taps
octomind tap

# Add tap from GitHub
octomind tap myorg/my-tap

# Add local tap (symlink)
octomind tap myorg/my-tap /path/to/local/tap
```

## `octomind tap init <TAP>`

依照預設 tap 的骨架（[muvon/octomind-tap](https://github.com/muvon/octomind-tap) 中的 `scaffolds/tap/`）建立新的 tap 儲存庫。這個指令會產生範本內容、驗證它、執行 `git init`，並把目錄註冊為本機 tap，因此入門代理可以立即執行。

| 引數 | 說明 |
|----------|-------------|
| `TAP` | 新 tap 的識別字（格式為 `user/repo`）。 |
| `--agent NAME` | 入門代理的名稱，只能使用小寫字母、數字和連字號，不可包含 `:`。它會寫入 `agents/<name>/default.toml`。預設為儲存庫名稱。 |
| `--dir DIR` | 目的目錄。預設為 `./octomind-<repo>`。 |

**範例：**

```bash
# Scaffold ./octomind-team, validate, git init, register as local tap
octomind tap init acme/team --agent team

# Then run the starter agent (team)
octomind run team

# Custom starter agent and destination
octomind tap init acme/team --agent legal --dir ~/work/acme-tap
```

目的目錄必須不存在或是空的。如果骨架中還有任何 token 沒有替換完成，或是已安裝骨架所宣告的驗證指令執行失敗，產生範本的步驟就會失敗。

## `octomind untap <TAP>`

移除先前加入的 tap。`TAP` 是必填引數，請使用 `octomind tap` 列出的識別字。

```bash
octomind untap myorg/my-tap
```

## `octomind vars`

顯示所有預留位置變數和它們目前的值。

| 旗標 | 短 | 說明 |
|------|-------|-------------|
| `--preview` | `-p` | 顯示每個預留位置值的簡短預覽（最多 3 行） |
| `--expand` | `-e` | 顯示預留位置完整展開後的值 |

不帶任何旗標時，`vars` 以**清單**模式執行（顯示名稱和說明）。`--preview` 和 `--expand` 不能併用。

```bash
octomind vars
octomind vars --preview
octomind vars --expand
```

顯示 `octomind vars` 回報的整組預留位置：`{{DATE}}`、`{{SHELL}}`、`{{OS}}`、`{{BINARIES}}`、`{{CWD}}`、`{{HOME}}`、`{{SYSTEM}}`（完整的系統資訊）、`{{CONTEXT}}`（README、git status 和 git tree）、`{{GIT_STATUS}}`、`{{GIT_TREE}}` 和 `{{README}}`。（`{{ROLE}}` 會在角色提示詞中代換，但**不在** `vars` 列出的值之中。）

## `octomind send`

把訊息注入到正在執行中的具名工作階段。

任何已經啟動注入監聽器的執行中工作階段都可以接收（通常是用 `--daemon` 啟動的工作階段，但不限於此）。訊息透過各作業系統對應的傳輸方式送達：

- **Unix：** 位於 `<run_dir>/<stem>.sock` 的 Unix domain socket（過長的名稱會縮短，並加上八位數的 SHA-256 前綴作為後綴）。執行目錄是 `$XDG_RUNTIME_DIR/octomind/`；沒有設定該變數時則是 `<system tmp>/octomind-<uid>/`。
- **Windows：** 具名管道 `\\.\pipe\octomind-<name>`。

訊息成功送達時，工作階段會回覆 `ok`；其他任何回覆都視為錯誤並回報給你。

| 旗標 | 短 | 說明 |
|------|-------|-------------|
| `--name NAME` | `-n` | 要接收訊息的執行中工作階段名稱（必填） |
| `MESSAGE` | | 訊息文字。省略時從 stdin 讀取。 |

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Check build status"
```

## `octomind workflow [NAME|FILE]`

執行定義在 TOML 檔案中的多步驟工作流程。

| 旗標 | 短 | 說明 |
|------|-------|-------------|
| `NAME|FILE` | | tap 工作流程的名稱或本機 TOML 檔案路徑。省略時列出可用的 tap 工作流程。 |
| `--dry-run` | | 驗證並印出執行計畫，但不執行任何步驟 |
| `--format <FORMAT>` | | 只接受 `plain` 或 `jsonl`，其他值會被拒絕。使用 `jsonl` 時，每個步驟會向 stdout 串流一個 `assistant` 事件，最後再輸出一個彙總的 `cost` 事件 |

執行工作流程時會從 stdin 讀取輸入；列出工作流程和使用 `--dry-run` 時則不會。公開的 tap 工作流程只能引用公開的 tap 角色，本機檔案不受這項限制。每個步驟的助理回應、進度、費用和 token 統計都寫到 **stderr**。指定要執行的目標時，只有 `--dry-run`（執行計畫）或 `jsonl` 會在 **stdout** 產生輸出。沒有指定目標而只列出清單時，清單也印到 stdout。使用 `--format jsonl` 時，stdout 會在**每個步驟完成時**串流一行 `{"type":"assistant","content":...,"step":"<name>","session_id":""}`（最終結果就是最後那一行），接著輸出一行 `{"type":"cost",...}`，內含彙總的 token 數和費用。這些事件的格式和 `octomind run --format jsonl` 輸出的相同，只是多了一個 `step` 欄位，標示事件來自哪個步驟（`run` 的輸出沒有這個欄位）。工作流程沒有單一可續接的工作階段，所以 `session_id` 是空的。詳見[工作流程](../usage/09-workflows.zh-tw.md)。

在工作目錄中建立 `myflow.toml`，內容是下面這個可以直接執行的單步驟定義：

```toml
name = "refine"

[[steps]]
name = "refine"
role = "task_refiner"
prompt = "{{input}}"
```

```bash
octomind workflow
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
octomind workflow myflow.toml --dry-run
```

## `octomind completion <SHELL>`

產生 shell 自動補全腳本。

| 引數 | 說明 |
|----------|-------------|
| `SHELL` | 目標 shell：`bash`、`zsh`、`fish`、`powershell`、`elvish` |

| Shell | 指令 |
|-------|---------|
| Bash | `octomind completion bash > ~/.local/share/bash-completion/completions/octomind` |
| Zsh | `octomind completion zsh > ~/.zfunc/_octomind` |
| Fish | `octomind completion fish > ~/.config/fish/completions/octomind.fish` |
| PowerShell | `octomind completion powershell > octomind.ps1` |
| Elvish | `octomind completion elvish > octomind.elv` |

請先建立目的目錄，再把輸出重新導向過去。如果使用 Zsh：

```bash
mkdir -p ~/.zfunc
octomind completion zsh > ~/.zfunc/_octomind
```

在 shell 設定檔中，請在 `compinit` 之前把 `~/.zfunc` 加入 Zsh 的 `fpath`。

**bash**、**zsh**、**fish** 和 **PowerShell** 的腳本會補全 `octomind run <TAB>` 的代理標籤和角色名稱、`octomind workflow <TAB>` 的 tap 工作流程，以及 `octomind untap <TAB>` 的已安裝 tap。這些名稱來自隱藏的 `complete` 指令。Elvish 的腳本不會補全這些名稱。

## 隱藏內部指令

一般的說明不會列出這些指令，但你仍然可以呼叫它們。它們是由 Octomind 和你的 shell 代你執行的。`complete` 讀取快取的 tap 資料；遇到未知的子指令時什麼都不印。

| 指令／引數 | 必填／預設 | 意義 |
|---|---|---|
| `complete SUBCOMMAND` | 必填 | `run` 列出代理標籤和設定中的角色；`workflow` 列出公開的工作流程；`untap` 列出已安裝的 tap。 |
| `compact --fold PATH --session-file PATH` | 兩者皆必填 | 一次性的 `run` 在結束時啟動它，在背景完成尚未做完的壓縮。 |
| `engine-tools` | 不接受引數；僅限含 `server` 的建置 | 外部引擎啟動它，以存取其工作階段的工具。 |
| `acp --copy` | 關閉 | 由啟動自身副本的工作階段設定；該副本不能再啟動其他副本。 |
| `acp --bound-tap` | 關閉；需要 `TAG` 和 `--name` | 由 tap 執行設定，用來載入固定給該次執行的那一份清單。 |

```bash
octomind complete run
octomind complete workflow
```

## Sandbox

啟用沙箱後，它在 Linux 上以 Landlock、在 macOS 上以 Seatbelt 限制寫入，同時保留各後端所定義的狀態與暫存路徑例外。只要設定中的 `sandbox` 或 `--sandbox` 旗標**任一個**啟用，沙箱就會生效，而且只適用於 `run`、`server` 和 `acp`，其他子指令會忽略這兩者。在其他平台上，程式會記錄一則訊息說明不支援沙箱。

```bash
octomind run developer --sandbox
```

## 結束代碼

| 代碼 | 意義 |
|------|---------|
| `0` | 成功。 |
| `1` | 指令執行失敗，錯誤訊息印到 stderr。非常駐的 `run` 在供應商呼叫失敗時也會以 `1` 結束。 |
| `2` | 命令列引數無效（引數解析器在執行任何動作之前就會回報）。 |
| `75` | 非互動的 `run` 因為達到花費門檻而停止（`max_request_spending_threshold` 或 `max_session_spending_threshold`）。stderr 的最後會是 `Stopped: request spending threshold reached` 或 `Stopped: session spending threshold reached`。工作階段已經儲存，因此可以續接執行（`EX_TEMPFAIL`）。 |
| `130` | `run` 工作階段被強制停止：第二次按下 Ctrl+C，或在 Unix 上收到 SIGTERM。第一次按 Ctrl+C 只會取消目前的操作。如果第二次停止要求打斷了 `server` 的關閉流程，`server` 也會以 `130` 結束。 |

在互動式 TTY 中達到工作階段花費門檻時，程式會詢問 `Do you want to continue? (y/N)`，而不是以 `75` 結束行程。

## 常見問題

- **為什麼指定 `--format` 後無法啟動？** 請從管線傳入非空的提示詞；在常駐模式下，重新導向的空白 stdin 同樣會失敗。
- **為什麼在腳本中只用 `--resume` 會失敗？** 請提供工作階段名稱，因為選擇清單需要互動式 TTY。
- **為什麼 `send` 失敗？** 接收端的工作階段必須仍在執行，而且注入監聽器已經啟用。只存在於磁碟上的工作階段無法接收訊息。
- **為什麼掛鉤失敗？** `--hook` 指定的名稱必須存在於 `[[hooks]]` 中；完整的掛鉤設定範例請見[常駐程式與掛鉤](../integration/03-daemon-and-hooks.zh-tw.md)。

## 說明與版本

| 旗標 | 短 | 說明 |
|------|-------|-------------|
| `--help` | `-h` | 顯示根指令或子指令的說明。 |
| `--version` | `-V` | 根指令的版本旗標，子指令不會繼承。 |

```bash
octomind --version
octomind help tap init
octomind run --help
```

## 原始碼地圖

CLI 指令的註冊位於 [main.rs](../../src/main.rs)。各指令的引數結構和行為定義在：[run.rs](../../src/commands/run.rs)、[config.rs](../../src/commands/config.rs)、[server.rs](../../src/commands/server.rs)、[acp.rs](../../src/commands/acp.rs)、[tap.rs](../../src/commands/tap.rs)、[untap.rs](../../src/commands/untap.rs)、[login.rs](../../src/commands/login.rs)、[send.rs](../../src/commands/send.rs)、[vars.rs](../../src/commands/vars.rs)、[workflow.rs](../../src/commands/workflow.rs)、[complete.rs](../../src/commands/complete.rs)。工作流程檔案的結構定義在 [schema.rs](../../src/workflow/schema.rs)，狀態路徑定義在 [directories.rs](../../src/directories.rs)。

## 另請參閱

- [工作階段指令](02-session-commands.zh-tw.md)
- [設定參考](03-config-reference.zh-tw.md)
- [環境變數](04-environment-variables.zh-tw.md)
- [工作流程](../usage/09-workflows.zh-tw.md)
