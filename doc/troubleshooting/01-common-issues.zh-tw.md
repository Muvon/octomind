# 常見問題與疑難排解

如果 Octomind 的安裝、驗證、設定、MCP 工具或工作階段沒有照預期運作，可以依照本頁的項目逐一排查。本指南也涵蓋沙箱限制，以及 ACP 和 WebSocket 的啟動問題。

## 安裝

### 找不到執行檔

```text
octomind: command not found
```

請確認執行檔所在的目錄已經加入 PATH：

```bash
command -v octomind
# If you installed the binary in ~/.local/bin:
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

### 存取被拒

如果執行檔是下載到 `~/.local/bin`，請替它加上執行權限：

```bash
chmod +x "$HOME/.local/bin/octomind"
```

### 架構錯誤

請下載符合你平台的執行檔。在 Linux 或 macOS 上，可以這樣檢查處理器架構：

```bash
uname -m
```

- `x86_64` / `amd64`：Intel/AMD
- `arm64` / `aarch64`：Apple Silicon / ARM

## API 金鑰

### 預設的 OctoHub 登入

出廠設定的主模型和壓縮模型設定檔，預設都是 Octomind hub 的模型 `octohub:auto`。請登入它：

```bash
octomind login
```

登入成功後，系統會把你的 Octomind hub 金鑰以 `OCTOHUB_API_KEY` 的名稱，存進 Octomind 使用者層級的 `.env`。如果要取代既有的登入，請用 `octomind login --force`。在沒有瀏覽器的機器上，可以讓它印出確認用的網址：

```bash
octomind login --force --no-browser
```

### 找不到金鑰

遇到供應商的驗證錯誤時，請檢查出廠設定中指定的環境變數：

| 供應商 | 憑證變數 |
|---|---|
| OctoHub | `OCTOHUB_API_KEY`（由 `octomind login` 寫入） |
| OpenRouter | `OPENROUTER_API_KEY` |
| OpenAI | `OPENAI_API_KEY` |
| Anthropic | `ANTHROPIC_API_KEY` |
| DeepSeek | `DEEPSEEK_API_KEY` |
| Google | `GOOGLE_APPLICATION_CREDENTIALS`（憑證 JSON 路徑） |
| Amazon | `AWS_ACCESS_KEY_ID` |
| Cloudflare | `CLOUDFLARE_API_KEY` |

舉例來說，把下面的值換成供應商核發給你的金鑰：

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

各供應商的設定方式請見[環境變數](../reference/04-environment-variables.zh-tw.md)。載入順序依序是行程的環境變數、`<data-root>/config/.env`、啟動目錄的 `.env`，後載入的值會覆蓋先前的值。`OCTOMIND_CONFIG_PATH` 不會改變使用者層級 `.env` 的位置。如果剛登入完卻好像沒有生效，請檢查專案的 `.env` 是否覆蓋了 `OCTOHUB_API_KEY`。

檢查目前設定：

```bash
octomind config --show
```

### 模型格式無效

設定模型時如果沒有加上供應商前綴，就會被拒絕，例如出現下列訊息：

```text
model must be in provider:model format
```

設定模型時，請使用包含供應商的完整名稱：

```bash
octomind config --model octohub:auto
```

目前 TOML 中模型設定檔的結構和繼承規則，請見[模型設定檔與供應商格式](02-migration-guide.zh-tw.md#模型設定段落與供應商格式)。

## 設定

### 設定驗證失敗

```bash
octomind config --validate
```

常見的原因是缺少必填欄位、TOML 語法錯誤，或數值超出允許範圍。請把你的檔案和[預設範本](../../config-templates/default.toml)比對。驗證的項目包括：

| 欄位 | 接受的值 |
|---|---|
| 每一個解析後的模型設定檔中的 `name` | 供應商工廠能接受的名稱 |
| `max_session_tokens_threshold` | 最大為 `2000000`；設為 `0` 表示停用這個設定上限 |
| MCP 伺服器 `timeout_seconds` | `1`–`3600` 秒 |
| Webhook `timeout` | `1`–`3600` 秒 |

### 設定沒載入

檢視載入的設定：

```bash
octomind config --show
```

在 Linux 和 macOS 上，預設的設定檔是 `~/.local/share/octomind/config/config.toml`。Windows 的位置和資料根目錄的覆寫方式，請見[路徑與紀錄](#路徑與紀錄)。`config --show` 的路徑標題一律顯示資料根目錄下的預設路徑，因此不能用它確認自訂的 `OCTOMIND_CONFIG_PATH` 是否生效。要驗證自訂路徑，請在驗證時像下面那樣明確指定。

Octomind 會把 `config.toml` 和同一目錄中其他所有 `*.toml` 檔案合併，順序是先讀 `config.toml`，接著按字母順序讀其他檔案，最後按字母順序讀 `mcp-*.toml` 覆寫檔。因此，一個不小心留下的 `.toml` 備份檔可能就會改變載入的設定。角色、伺服器這類陣列中如果有同名項目，後面的項目會整個取代前面的，不會逐欄合併。

如果要改用其他設定檔，請指定 `.toml` 檔案的完整路徑（不是目錄）；它所在的目錄中的其他 `*.toml` 檔案也會一併合併：

```bash
OCTOMIND_CONFIG_PATH="$HOME/.local/share/octomind/config/config.toml" octomind config --validate
```

較舊版本的設定會在啟動時先升級，再進行驗證。如何備份、手動升級，以及載入失敗時如何復原，請見[遷移指南](02-migration-guide.zh-tw.md)。

## MCP 工具

### 找不到工具

靜態伺服器是透過 `server_refs` 或完全相符的 `auto_bind` 名稱選用的。互動式 CLI 工作階段另外會取得 `schedule` 和 `monitor`，但這項隱含授權不包含 `tap`。執行期的 MCP 工具和能力可以在工作階段進行中加入工具。出廠設定宣告了三個內建伺服器：`core`、`orchestration` 和 `runtime`。`filesystem` 是外部的配套伺服器，並非內建；只在角色中引用它，並不會完成它的設定。請用下面的指令檢查實際解析出的工具：

```text
/mcp list
/mcp full
```

如果已經安裝 `octocode`，可以在設定目錄中另外建立 `reviewer.toml`，加入這個伺服器和自訂角色：

```toml
# Define the server (this stdio example is from default.toml)
[[mcp.servers]]
name = "octocode"
type = "stdio"
command = "octocode"
args = ["mcp", "--path=."]
timeout_seconds = 240
tools = []

# Reference it from a complete custom role
[[roles]]
name = "octocode-reviewer"
system = "Use the configured tools to inspect and review this project."
welcome = ""
[roles.mcp]
server_refs = ["octocode"]
allowed_tools = ["octocode:*"]
```

啟動自訂角色：

```bash
octomind run octocode-reviewer
```

另一種做法是在伺服器區塊中加上 `auto_bind = ["developer"]`，把它掛到名稱完全相同的角色上。如果該角色的允許清單不是空的，自動綁定的伺服器會一併取得該伺服器的萬用字元授權。

`server_refs` 決定角色能看到哪些靜態伺服器。`allowed_tools` 清單留空表示不設限制；清單不是空的時候，就必須另外授權每一個需要的工具，或授權符合的伺服器萬用字元。

### 伺服器沒回應

請用下列指令檢查 MCP 層的狀態：

| 指令 | 用途 |
|---|---|
| `/mcp` 或 `/mcp info` | 伺服器概覽 |
| `/mcp list` | 工具名稱 |
| `/mcp full` | 工具詳細資訊和結構定義 |
| `/mcp health` | 伺服器健康檢查 |
| `/mcp dump` | 供檢視的工具定義 |
| `/mcp validate` | 驗證工具參數的結構定義 |

```text
/mcp health
/mcp list
/mcp validate
```

如果是啟動或握手（handshake）時出錯，請先開啟[除錯紀錄](#除錯模式)，再重新啟動工作階段。

使用 stdio 伺服器時，請確認它的指令在 PATH 上（把下面的名稱換成你的伺服器執行檔）：

```bash
which octocode
```

### 工具權限被拒

請檢查角色設定中的 `allowed_tools`：

| 模式 | 意義 |
|---|---|
| `"core:*"` | `core` 提供的所有可用工具 |
| `"filesystem:view"` | 只允許所設定的 `filesystem` 伺服器的 `view` |
| `[]` | 不以允許清單過濾所選的伺服器 |

可以參考上面的自訂角色範例，授權 `octocode:*`。如果要查看哪些工具的結構定義實際進入了工作階段：

```text
/mcp full
```

## Tap 與代理

### 找不到代理

tap 代理用標籤指定：`developer` 是命名空間 `developer` 的基本代理，`acme:reviewer` 則是命名空間 `acme` 的一個變體。如果找不到某個標籤，請列出目前啟用的 tap，並確認代理檔案 `agents/<name>/default.toml`（變體則是 `agents/<namespace>/<variant>.toml`）是否存在。直接放在 `agents/` 底下的 `agents/<name>.toml` 不會被當成代理，錯誤訊息會指出它應該放在哪個路徑。如果指定了不存在的變體，錯誤訊息會列出該命名空間現有的代理。

```bash
octomind tap            # list active taps (no URL = list mode)
```

內建的預設 tap（`muvon/tap`）一定存在，作為最後的備援來源，但要解析某個標籤，仍然需要能取得它的資訊清單和相依項目。如果要加入你自己擁有的儲存庫，請換成實際的擁有者和 tap 名稱：

```bash
octomind tap myorg/my-agents     # clones github.com/myorg/octomind-my-agents
octomind untap myorg/my-agents   # remove a tap
```

### 資訊清單的輸入提示

第一次執行某個 tap 代理時，它的資訊清單可能會要求你輸入 `{{INPUT:KEY}}` 的值。你的回答會存到 `<data-root>/inputs.toml`，之後重複使用。資訊清單本身的 `{{ENV:KEY}}` 會讀取環境變數；如果沒有設定，就會提示你輸入，並把答案存到啟動目錄的 `.env`。環境變數如果明確設為空值，系統會接受。清單中列出的能力則不會跳出提示：只要它的接線設定引用的任一金鑰未設定或為空，octomind 就會略過這項能力，代理會在沒有它的工具的情況下執行；設定好金鑰並開啟新的工作階段後就會載入。`{{CWD}}` 代表執行期的工作目錄。

如果委派出去的執行回報缺少輸入值，請以互動方式執行該角色一次，填入資訊清單需要的值：

```bash
octomind run developer
```

如果錯誤訊息指的是其他角色，請使用訊息中顯示的確切標籤。

## 工作階段

### 工作階段無法續接

工作階段儲存在 `<data-root>/sessions/`。可以在互動式工作階段中查詢：

```text
/list
```

用名稱續接：

```bash
octomind run --resume my-session
```

如果不記得名稱，可以續接目前工作目錄中最近一次的工作階段：

```bash
octomind run --resume-recent
```

在終端機中單獨執行 `--resume` 會開啟工作階段選單；透過管線執行時則必須指定工作階段名稱。續接時如果沒有明確指定角色標籤，會還原工作階段儲存的角色：

```bash
octomind run --resume
```

### 管線輸入失敗

`run` 接受的引數是選填的角色或標籤，不是訊息內容。提示詞要透過管線傳入；`--format` 可以是 `plain` 或 `jsonl`：

```bash
printf '%s\n' 'Explain the project structure.' | octomind run --format plain
```

如果管線傳入的內容是空的，會出現 `No input provided via stdin` 錯誤。當 stdin 是終端機時，除非同時使用 `--daemon`，否則 `--format` 需要透過管線提供輸入。

### Token 用量高

可以用下面的指令監看用量：

```text
/info
```

用 `/done` 可以在任務告一段落時強制壓縮脈絡。另一個做法是出廠設定提供的 `/run reduce` 指令，它會用所屬 ACP 角色的輸出取代工作階段歷史：

```text
/done
```

```text
/run reduce
```

範本已經預設啟用自動壓縮。如果要還原出廠的觸發值，請在既有的 `[compression]` 資料表中設定這個鍵，而且要放在 `[compression.model]` 這類巢狀資料表之前：

```toml
[compression]
threshold = 120000
```

設為 `0` 會停用自動壓縮；`/done` 仍然不受門檻和冷卻限制。自動檢查發生在 API 呼叫和工具結果的邊界上，即使達到觸發點，也不保證會立刻執行壓縮。完整的運作方式請見[壓縮](../usage/08-compression.zh-tw.md)。

### 無法傳送到執行中的工作階段

`send` 需要一個正在執行中的工作階段，只有儲存下來的工作階段檔案是不夠的。請先在終端機中啟動一個具名的常駐程式：

```bash
octomind run --daemon --format jsonl -n my-daemon
```

接著在同一台主機的另一個終端機中執行：

```bash
octomind send -n my-daemon "Summarize your current status."
```

當 stdin 是終端機時，只加 `--daemon` 仍然會保持互動模式。如果透過管線提供 stdin，可以不指定 `--format`，但初始提示詞不能是空的：

```bash
printf '%s\n' 'Wait for my next request.' | octomind run --daemon --format jsonl -n my-daemon
```

互動式 CLI 工作階段也會啟動訊息監聽器。如果找不到 socket 或連線失敗，請確認工作階段名稱是否正確、該行程是否仍在執行，以及兩個終端機使用的是否為同一個執行期目錄。在 Unix 上，socket 位於 `$XDG_RUNTIME_DIR/octomind`（當該變數不是空值時）或 `<system tmp>/octomind-<uid>`。過長的工作階段名稱會被縮短並加上雜湊，以符合 socket 的路徑長度限制，因此請直接使用 `send`，不要自行拼湊路徑。Windows 使用的是 `\\.\pipe\octomind-<name>`。

## 傳輸

### 瀏覽器的 WebSocket 連線收到 403

握手請求如果帶有 `Origin` 標頭，就必須和允許的來源完全相符；不帶這個標頭的原生用戶端則不受限制。如果你的瀏覽器應用程式是在 `http://localhost:3000` 提供服務：

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin http://localhost:3000
```

如果要允許多個來源，可以重複指定 `--allow-origin`。用戶端協定請見 [WebSocket 伺服器](../integration/01-websocket-server.zh-tw.md)。

### ACP 沒有顯示互動提示

ACP 是透過 stdio 提供服務的用戶端協定；如果你要的是互動式 CLI 工作階段，請改用 `run`。如果要讓 ACP 用戶端連接，請把它的執行指令設定為：

```bash
octomind acp
```

如果用戶端初始化失敗，請先開啟除錯紀錄再啟動它，然後查看下文列出的 ACP 紀錄檔。協定訊息的格式請見 [ACP 協定](../integration/02-acp-protocol.zh-tw.md)。

## 平台與沙箱問題排查

沙箱（用 `--sandbox` 或根層級的 `sandbox = true` 啟用）適用於 `run`、`server` 和 `acp`：

```bash
octomind run --sandbox
```

請在你打算修改的專案目錄中執行。

| 平台 | 檔案系統政策 |
|---|---|
| Linux（Landlock） | 讀取不受限制。可寫入的位置有目前的工作目錄、執行期目錄（存放注入用的 socket 和 PID 檔），以及下列實際存在的路徑：`~/.local/share`、`<config_dir>/octolib`、`~/.npm`、`/tmp`、`$TMPDIR`、`/dev/null`、`/dev/zero`、`/dev/full`、`/dev/tty` 和 `/dev/pts`。 |
| macOS（Seatbelt） | 可寫入的位置：目前的工作目錄、`~/.local/share`、`<config_dir>/octolib`、執行期目錄、`~/.npm`、`/dev`、`/tmp`、`/private/tmp`、`/private/var/folders`。 |
| Windows | 要求啟用沙箱時只會記錄一則警告，然後在作業系統沒有任何寫入限制的情況下繼續執行。 |

macOS 另外會禁止讀取 `~/.ssh`、`~/.gnupg`、`~/.aws`、`~/.kube`、`~/.config/gcloud`、`~/.azure` 和 `~/.config/op`。在 Linux 上，這些路徑只有位在已授權的目錄之外時才會受到寫入保護；如果從家目錄啟動，整個家目錄都會取得寫入權限。自訂的 `OCTOMIND_DATA_DIR` 如果位在允許的路徑之外，不會自動取得寫入權限。

### Linux：沙箱沒有作用

Landlock 需要 5.13 以上版本的核心：

```bash
uname -r  # Check kernel version
```

在較舊的核心上，Octomind 不會失敗。它會以部分限制執行；如果核心不強制執行 Landlock，則完全沒有限制。info 層級的記錄會說明是哪一種。

### macOS：沙箱權限

Seatbelt 可能會擋下某些操作（包括讀取上面列出的憑證目錄）。請檢查你設定的檔案路徑，並把需要寫入的專案輸出移到目前的工作目錄底下。用上面的沙箱啟動方式，子 MCP 行程也會受到相同的限制，可以藉此重現問題。

### Windows：路徑問題

預設的資料根目錄取自 Windows 的 Local AppData，取不到時改用 `%USERPROFILE%\AppData\Local\octomind`。請確認 TOML 路徑中的反斜線已經跳脫，或改用字面字串（literal string）。例如在既有的 stdio MCP 伺服器區塊中這樣寫：

```toml
command = 'C:\Tools\octocode.exe'
```

## 除錯模式

啟用詳細紀錄：

```text
/loglevel debug
```

如果要診斷啟動階段的問題，請先在現有設定中加入下面這個根層級欄位，再重新啟動 CLI、ACP 用戶端或伺服器：

```toml
log_level = "debug"
```

### 路徑與紀錄

`<data-root>` 在 Linux 和 macOS 上是 `~/.local/share/octomind`，在 Windows 上是 Local AppData 中的 `octomind` 目錄。可以用 `OCTOMIND_DATA_DIR` 覆寫這個根目錄。執行期的 socket 仍然放在主機的執行期或暫存目錄中。

| 狀態 | 位置 |
|---|---|
| 設定 | `<data-root>/config/config.toml`；`OCTOMIND_CONFIG_PATH` 可以改用其他檔案和它所在的目錄 |
| 共用憑證 | `<data-root>/config/.env` |
| 工作階段 | `<data-root>/sessions/` |
| 資訊清單的輸入值 | `<data-root>/inputs.toml` |
| CLI 紀錄 | 終端機輸出 |
| WebSocket 紀錄 | `<data-root>/logs/websocket-debug.log` |
| ACP 紀錄 | `<data-root>/logs/acp-debug.log` |
| ACP 錯誤 | `<data-root>/logs/acp-errors.jsonl` |

如果要使用另一個資料根目錄，請在啟動 Octomind 之前先設定：

```bash
export OCTOMIND_DATA_DIR="$HOME/octomind-state"
octomind config --show
```

在 Linux 和 macOS 上，可以這樣查看 ACP 紀錄：

```bash
tail -n 100 "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/logs/acp-debug.log"
```

## 另請參閱

- [環境變數](../reference/04-environment-variables.zh-tw.md)：各供應商 API 金鑰的完整清單
- [MCP 工具](../usage/07-mcp-tools.zh-tw.md)：如何設定 MCP 伺服器和工具
- [本機工具](../usage/17-local-tools.zh-tw.md)：放在 `.agents/tools/` 中、可執行的專案工具
- [壓縮](../usage/08-compression.zh-tw.md)：自動脈絡壓縮的運作方式
- [遷移指南](02-migration-guide.zh-tw.md)：升級、備份和復原
