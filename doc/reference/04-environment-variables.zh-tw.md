# 環境變數參考

當你要設定憑證、搬移狀態資料，或診斷和環境變數有關的啟動及腳本行為時，請使用這份參考。它列出 Octomind 自己讀取的變數（在 `src/` 裡）、它使用的模型函式庫讀取的變數，以及只有建置和測試會用到的變數。

## 開始使用

```bash
octomind login
octomind run
```

如果供應商金鑰由你自己管理，請把它的實際值放在環境變數或 `.env` 裡，然後選擇對應的模型。`octomind config` 會顯示憑證是否存在和它的來源，但不會顯示金鑰本身。

## .env 檔案支援

Octomind 在啟動時會自動載入 `.env` 檔案，作為在 shell 裡匯出變數的替代方式。這對 API 金鑰很方便：

```bash
# .env
OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
```

會載入兩個位置的 `.env`，依優先順序（後者優先）：

1. **使用者層級**：共用設定目錄裡的 `<config_dir>/.env`（位於 `OCTOMIND_DATA_DIR` 或標準資料根目錄之下，與 `OCTOMIND_CONFIG_PATH` 無關），所有專案共用。
2. **專案本機**：目前工作目錄的 `./.env`，覆蓋使用者層級的檔案。

系統環境變數是底層，兩個 `.env` 檔都會覆蓋它們。

主要行為：

- **`.env` 覆蓋系統環境變數。** 兩邊都定義了某個變數時，以 `.env` 的值為準。
- **專案本機的 `.env` 覆蓋使用者層級的 `.env`。** 工作目錄裡設定的鍵，優先於共用設定目錄裡的同名鍵。
- **空值視為「未設定」。** 值為空（或只有空白字元）的變數，在偵測 API 金鑰來源時會回報 `NotFound`，但它仍然會覆蓋先前的值。個別供應商不一定把空字串當作不存在。
- **來源追蹤。** `octomind config` 的憑證狀態列會顯示每個變數來自系統環境（`System`）還是 `.env` 檔（`DotEnv`）。Octomind 會比較載入 `.env` 前後的值，所以內容相同的 `.env` 值仍然會回報為原本的環境來源。

`YOUR_PROVIDER_KEY` 是你向該供應商取得的憑證。`.env` 的解析發生在 CLI 和設定載入之前；解析錯誤會印出警告，並停止後續的 dotenv 步驟。如果你想讓 `OCTOMIND_DATA_DIR` 決定使用者層級 `.env` 的位置，請在啟動環境裡設定它。

## API 金鑰

基於安全考量，所有 API 金鑰都從環境變數讀取。**絕對不要把 API 金鑰寫在設定檔裡**：`octomind config --api-key provider:key` 指令在執行時會刻意拒絕（訊息是 "API keys can no longer be set in config file for security reasons"），並要你改匯出對應的環境變數。

供應商變數由 Octomind 使用的模型函式庫 octolib 讀取（版本 0.62.3，經由 [providers.rs](../../src/providers.rs)）。下列名稱是各供應商明確指定的，而不是「大寫前綴」的通用規則。金鑰在供應商檢查憑證和發出請求時讀取。網址覆寫在組成請求時讀取，CLI 後端設定則是例外，它在建立後端時就擷取下來。

### 供應商憑證

除非該列另有說明，否則都是必要的；未設定的憑證不會沿用其他供應商的。

| 變數 | 模型前綴 | 讀取時機與效果 |
|---|---|---|
| `OPENROUTER_API_KEY` | `openrouter` | OpenRouter 憑證。 |
| `OPENAI_API_KEY` | `openai` | OpenAI 憑證；請見下方的 OAuth 注意事項。 |
| `ANTHROPIC_API_KEY` | `anthropic` | Anthropic 憑證；請見下方的 OAuth 注意事項。 |
| `DEEPSEEK_API_KEY` | `deepseek` | DeepSeek 憑證。 |
| `GOOGLE_STUDIO_API_KEY` | `google-studio` | Google AI Studio 憑證。 |
| `GOOGLE_VERTEX_CREDENTIAL_FILE` | `google-vertex` | 非空的服務帳號 JSON 路徑，優先於標準的 Google 變數。 |
| `GOOGLE_APPLICATION_CREDENTIALS` | `google-vertex` | 備用的服務帳號 JSON 路徑。Octomind 檢視設定時也會顯示它。 |
| `AWS_BEARER_TOKEN_BEDROCK` | `amazon` | 非空的 Bedrock 持有人權杖；這個轉接器不使用 SigV4 存取金鑰。 |
| `AWS_ACCESS_KEY_ID` | 僅供檢視 | `octomind config` 的狀態列會讀取它；設定它並不會讓目前的 Bedrock 轉接器通過認證。 |
| `CLOUDFLARE_API_KEY` | `cloudflare` | Workers AI 權杖。 |
| `CLOUDFLARE_ACCOUNT_ID` | `cloudflare` | 組成請求時必要的帳號識別碼。 |
| `CEREBRAS_API_KEY` | `cerebras` | Cerebras 憑證。 |
| `GROQ_API_KEY` | `groq` | Groq 憑證。 |
| `TOGETHER_API_KEY` | `together` | Together 憑證。 |
| `FIREWORKS_API_KEY` | `fireworks` | Fireworks 憑證。 |
| `NVIDIA_API_KEY` | `nvidia` | NVIDIA 憑證。 |
| `MINIMAX_API_KEY` | `minimax` | MiniMax 憑證。 |
| `MOONSHOT_API_KEY` | `moonshot`、`kimi` | 標準前綴和別名共用的憑證。 |
| `XAI_API_KEY` | `xai` | xAI 憑證。 |
| `ZAI_API_KEY` | `zai` | Z.AI 憑證。 |
| `BYTEPLUS_API_KEY` | `byteplus` | BytePlus 憑證。 |
| `ALIBABA_API_KEY` | `alibaba` | Alibaba 憑證。 |
| `FEATHERLESS_API_KEY` | `featherless` | Featherless 憑證。 |
| `HETZNER_API_KEY` | `hetzner` | Hetzner 憑證。 |
| `OPENCODE_API_KEY` | `opencode-zen`、`opencode-go` | 兩個 OpenCode 轉接器共用的憑證。 |
| `INCEPTION_API_KEY` | `inception` | Inception Labs 憑證。 |
| `META_API_KEY` | `meta` | Meta Model API 憑證；沒有設定時改用 `MODEL_API_KEY`。 |
| `TINKER_API_KEY` | `tinker` | Tinker 憑證。 |
| `WEBWRIGHT_API_KEY` | `webwright` | WebWright 憑證。 |
| `ISOQUANT_API_KEY` | `isoquant` | Isoquant 憑證。 |
| `REFLECTION_API_KEY` | `reflection` | Reflection 憑證。 |
| `XIAOMI_API_KEY` | `xiaomi` | Xiaomi MiMo 憑證。 |
| `OCTOHUB_API_KEY` | `octohub` | 閘道憑證；`octomind login` 會把它寫入共用的 `.env` 和目前行程。帳號查詢在舊版遷移時也會讀取它。 |
| `OLLAMA_API_KEY` | `ollama` | 選用；省略時就是空憑證。 |
| `LOCAL_API_KEY` | `local` | 選用；省略時就是空憑證。 |

```bash
export OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
echo "Explain this project" | octomind run --model openrouter:anthropic/claude-sonnet-4 --format plain
```

### OAuth 變數

| 變數 | 讀取時機與效果 |
|---|---|
| `OPENAI_OAUTH_ACCESS_TOKEN` | octolib 的 OpenAI OAuth 請求路徑優先於 API 金鑰認證。 |
| `OPENAI_OAUTH_ACCOUNT_ID` | 它的請求路徑要求和 OpenAI OAuth 權杖一起提供。 |
| `ANTHROPIC_OAUTH_ACCESS_TOKEN` | octolib 的 Anthropic OAuth 請求路徑優先於 API 金鑰認證。 |

CLI 工作階段啟動前，Octomind 會檢查 API 金鑰；只要任一 OAuth 存取權杖變數存在，這項檢查就會失敗。因此只靠 OAuth 的設定無法啟動 `octomind run`，即使供應商支援 OAuth。如果要使用 API 金鑰，請從 `.env` 和啟動環境兩邊移除衝突的權杖：

```bash
unset OPENAI_OAUTH_ACCESS_TOKEN ANTHROPIC_OAUTH_ACCESS_TOKEN
octomind config
```

### 供應商路由與端點覆寫

每個網址變數會取代轉接器的預設請求網址，除非該列寫明是「基礎網址」。不設定就使用內建端點。沒有通用的 `GOOGLE_API_URL`，也沒有通用的 `<PREFIX>_API_URL` 備用變數。

| 變數 | 讀取時機與效果 |
|---|---|
| `GOOGLE_VERTEX_PROJECT_ID` | 非空值覆寫服務帳號 JSON 裡的 `project_id`，用於預設的 Vertex 網址。 |
| `GOOGLE_VERTEX_LOCATION` | 預設 Vertex 網址的區域；未設定或空白時預設 `us-central1`。 |
| `AWS_BEDROCK_REGION` | 預設 Bedrock 網址的區域；未設定時預設 `us-east-1`。 |
| `OPENROUTER_API_URL` | OpenRouter 請求端點。 |
| `OPENAI_API_URL` | OpenAI 請求端點。 |
| `ANTHROPIC_API_URL` | Anthropic 請求端點。 |
| `GOOGLE_VERTEX_API_URL` | 完整的 Vertex 端點；略過依專案和區域組網址。 |
| `GOOGLE_STUDIO_API_URL` | Google AI Studio 端點。 |
| `AWS_BEDROCK_API_URL` | Bedrock 端點，覆寫依區域組網址。 |
| `CLOUDFLARE_API_URL` | 完整覆寫 Workers AI 端點；預設網址是根據 `CLOUDFLARE_ACCOUNT_ID` 組成的。 |
| `CEREBRAS_API_URL` | Cerebras 端點。 |
| `GROQ_API_URL` | Groq 端點。 |
| `FIREWORKS_API_URL` | Fireworks 端點。 |
| `NVIDIA_API_URL` | NVIDIA 端點。 |
| `MINIMAX_API_URL` | MiniMax 端點。 |
| `ZAI_API_URL` | Z.AI 端點。 |
| `BYTEPLUS_API_URL` | BytePlus 端點。 |
| `ALIBABA_API_URL` | Alibaba 端點。 |
| `FEATHERLESS_API_URL` | Featherless 端點。 |
| `HETZNER_API_URL` | Hetzner 端點。 |
| `OPENCODE_ZEN_API_URL` | OpenCode Zen 端點。 |
| `OPENCODE_GO_API_URL` | OpenCode Go 端點。 |
| `XAI_API_URL` | xAI Responses 端點。 |
| `OCTOHUB_API_URL` | OctoHub 基礎網址。 |
| `OLLAMA_API_URL` | Ollama 的 OpenAI 相容聊天端點。 |
| `LOCAL_API_URL` | 自架的 OpenAI 相容聊天端點。 |
| `INCEPTION_API_URL` | Inception Labs 請求端點。 |
| `META_API_URL` | Meta Model API 請求端點。 |
| `TINKER_API_URL` | Tinker 請求端點。 |
| `WEBWRIGHT_API_URL` | WebWright 請求端點。 |
| `DEEPSEEK_API_URL` | DeepSeek 端點。 |
| `MOONSHOT_API_URL` | Moonshot 端點。 |
| `TOGETHER_API_URL` | Together 端點。 |
| `ISOQUANT_API_URL` | Isoquant 端點。 |
| `REFLECTION_API_URL` | Reflection 端點。 |
| `XIAOMI_API_URL` | Xiaomi MiMo 端點。 |
| `ALIBABA_WORKSPACE_ID` | Alibaba workspace；沒有設定 `ALIBABA_API_URL` 時，除非 `ALIBABA_API_MODE=openai`，否則會選用該 workspace 的 Anthropic Messages 端點。 |
| `<PREFIX>_API_MODE` | 要使用的通訊協定：`anthropic` 或 `openai`；其他值會被拒絕。`alibaba`、`deepseek`、`isoquant`、`local`、`minimax`、`moonshot`、`tinker`、`xiaomi` 和 `zai` 會讀取它。 |
| `LOCAL_ANTHROPIC_MODELS` | 以逗號分隔的 `local:` 模型 ID，這些模型一律使用 Anthropic Messages 通訊協定。 |

如果你有正在執行的本機服務（把模型換成它提供的那個）：

```bash
export LOCAL_API_URL="http://127.0.0.1:8080/v1/chat/completions"
octomind run --model local:my-model
```

### CLI 元供應商的後端變數

`cli:BACKEND/MODEL` 會執行一個已安裝的執行檔。Octomind 不會檢查 `cli` 的憑證，由外部程式自己管理認證。變數名稱裡的後端名稱要經過正規化並轉成大寫。

| 變數 | 建立後端時的預設值與覆寫行為 |
|---|---|
| `CLI_<BACKEND>_COMMAND` | 執行檔；通常是後端名稱（`cursor` 使用 `cursor-agent`）。 |
| `CODEX_COMMAND` | `CLI_CODEX_COMMAND` 沒有設定時改用的舊版 Codex 執行檔變數；預設 `codex`。 |
| `CLI_<BACKEND>_EXTRA_ARGS` | 空；以空白分隔的額外參數，不做 shell 引號解析。 |
| `CLI_<BACKEND>_MODEL_FLAG` | `-m`；通用後端的模型參數旗標。 |
| `CLI_<BACKEND>_PROMPT_FLAG` | `-p`；通用後端的提示詞參數旗標。 |
| `CLI_CODEX_REASONING_EFFORT`、`CODEX_REASONING_EFFORT` | 以第一個有值的為準；`low`、`medium`、`high`；未設定或無效時為 `high`。 |
| `CLI_CODEX_SKIP_GIT_CHECK`、`CODEX_SKIP_GIT_CHECK` | 任一個為真值就啟用略過；預設 false。真值是 `1`、`true`、`yes`、`on`，不分大小寫。 |

```bash
export CLI_CODEX_COMMAND="codex"
export CLI_CODEX_REASONING_EFFORT="high"
octomind run --model cli:codex/gpt-5
```

## Octomind 設定

| 變數 | 說明 |
|----------|-------------|
| `OCTOMIND_DATA_DIR` | 覆寫存放 Octomind 持久狀態（設定、工作階段、記錄、快取）的目錄。主機本機的執行 socket 和由相依套件掌管的模型快取是分開的。每次解析資料路徑時讀取。預設是 `~/.local/share/octomind`（Linux/macOS）或 `%LOCALAPPDATA%\octomind`（Windows）。在 Windows 上改變 `HOME` 沒有用，所以要讓 octomind 針對一個可丟棄的狀態目錄執行，這是可攜的做法。 |
| `OCTOMIND_CONFIG_PATH` | 啟動時讀取，用來決定主設定的載入、遷移和儲存路徑。值是主設定 TOML 的路徑；它的上層目錄成為多檔合併的設定目錄（該目錄裡所有 `*.toml` 檔都會合併）。預設檔案是 `~/.local/share/octomind/config/config.toml`（Linux/macOS）或 `%LOCALAPPDATA%\octomind\config\config.toml`（Windows）。 |
| `OCTOMIND_SKILLS` | 以逗號分隔、工作階段開始時要預先載入的**精確技能名稱**。沒有別名、glob 或語意查找；未知的名稱會各自失敗。 而工作流程步驟或 WebSocket 綁定中指定的技能則會以 `Skill <name> not found` 失敗。 |
| `OCTOMIND_CAPABILITIES` | 以逗號分隔、工作階段開始時要強制啟用的**精確已安裝能力名稱**。沒有供應商或工具別名，也不做模糊比對；領域和必要環境變數的限制仍然適用。 |
| `OCTOMIND_RUN_LEDGER` | 由 `octomind workflow` 為其步驟設定：本次執行的私有費用帳本路徑。子行程會繼承它，並記入每次模型回應的費用。不需要自行設定。 |
| `OCTOMIND_RUN_STEP` | 與 `OCTOMIND_RUN_LEDGER` 一起設定：行程是在為哪個工作流程步驟工作，讓執行能依步驟回報費用。 |
| `OCTOMIND_SERVER_TOKEN` | 每次 WebSocket 握手都必須以 `Authorization: Bearer <token>` 提供的共享密鑰。只能透過環境變數設定，所以永遠不會出現在 `ps` 裡；不設定就停用認證。詳見 [WebSocket 伺服器](../integration/01-websocket-server.zh-tw.md)。 |
| `OCTOMIND_API_URL` | 進行帳號、裝置登入或遙測呼叫時讀取；預設 `https://api.octomind.run`。覆寫的是控制平面基礎網址，不是模型路由。 |
| `OCTOMIND_PANEL_URL` | 組成登入連結時讀取；把 `/app` 之前的前綴換成設定的控制台網址。未設定，或網址不含 `/app` 時，維持不變。 |
| `OCTOMIND_MEDIA_ROOT` | 每次解析附件時讀取；WebSocket 伺服器在這個目錄裡尋找唯一一個名稱以 `<id>.` 開頭的附件檔案。預設 `/home/octo/.octomind/media`。詳見 [WebSocket 伺服器](../integration/01-websocket-server.zh-tw.md)。 |
| `OCTOMIND_SHARE_URL` | 分享或分析時讀取；`/share`（上傳端點）和 `/analyze`（檢視器連結）使用的網頁檢視器基礎網址。預設 `https://octomind.run`。只有指向自架實例或本機開發伺服器時才覆寫。 |
| `OCTOMIND_TELEMETRY` | 遙測初始化時讀取。設為 `0`／`false`／`off`／`no` 停用本次執行的用量遙測；設為 `log` 會把內容印到標準錯誤而不傳送；設為其他任何值則不論設定如何都強制開啟。未設定時依照設定裡的 `telemetry`（預設開啟）。見[遙測](#遙測)。 |
| `DO_NOT_TRACK` | 跨工具的選擇退出標準（[consoledonottrack.com](https://consoledonottrack.com)）。遙測初始化時讀取。修剪後任何不是空白、`0` 或 `false`（`false` 不分大小寫）的值都會停用遙測，而且它的優先順序**高於** `OCTOMIND_TELEMETRY` 和設定。 |
| `RUST_LOG` | 追蹤過濾器（標準 `tracing`／`env_logger` 語法，例如 `RUST_LOG=debug` 或 `RUST_LOG=octomind=debug`）。在 CLI 模式（包括 `run --daemon`）初始化日誌時，設定它會開啟標準錯誤的 tracing 訂閱者（未設定時只有彩色記錄巨集，不輸出 tracing）。在 ACP／WebSocket 模式下，它覆寫由 `log_level` 推導、用於各模式除錯記錄檔的過濾器。 |

```bash
OCTOMIND_DATA_DIR=/tmp/octomind-demo octomind config
OCTOMIND_CONFIG_PATH=./octomind-config/config.toml octomind config --validate
RUST_LOG=octomind=debug octomind run
OCTOMIND_API_URL=http://127.0.0.1:8000 OCTOMIND_PANEL_URL=http://127.0.0.1:5173 octomind login --no-browser
OCTOMIND_MEDIA_ROOT=/srv/octomind/media octomind server
OCTOMIND_SHARE_URL=http://127.0.0.1:5173 octomind run
```

要預先載入時，請從工作階段的 `/skill` 和能力探索挑選實際已安裝的名稱。例如 `code-review` 和 `filesystem` 已安裝且符合條件時：

```bash
OCTOMIND_SKILLS=code-review OCTOMIND_CAPABILITIES=filesystem octomind run developer
```

## 遙測

Octomind 回報使用情況，讓我們能決定 CLI 有哪些地方要改進。除非你登入了 Octomind hub，否則回報是匿名的；登入後，回報會連結到你的帳號。遙測**預設開啟**。可以用 `DO_NOT_TRACK=1`、`OCTOMIND_TELEMETRY=0` 或在設定裡寫 `telemetry = false` 關閉。關閉的動作在本機完成，並且立即生效：不會為此發出任何通知請求，也不會暫存任何東西。

第一次在標準錯誤是終端機的情況下執行時，會印出一次三行的通知：傳送什麼、怎麼關閉，以及怎麼查看內容。設定目錄裡名為 `telemetry-notice` 的檔案記錄它已經顯示過。

要確切看到會傳送什麼，用 `OCTOMIND_TELEMETRY=log` 執行任何指令。JSON 內容會在結束時印到標準錯誤，不會發出請求。`DO_NOT_TRACK=1` 仍然優先：設定它時什麼都不會記錄或印出。

**傳送的內容**：每次呼叫一筆 `start` 紀錄，工作階段或工作流程結束時一筆 `session` 紀錄，指令失敗或程式 panic 時一筆 `error` 紀錄：

- 子指令名稱，以及使用的長旗標**名稱**（絕不含它們的值）
- CLI 版本、作業系統、架構、安裝來源（brew/cargo/docker/source/binary）、發行變體（`full`、`tui`、`server`、`headless`）、是否在 WSL 裡執行，以及設定開啟了幾個外掛
- 這次執行是否互動式、是否在 CI 裡、是否已登入、是否首次執行
- 工作階段的輪廓：代理標籤、供應商和模型 ID、持續時間、回合數、工具呼叫次數、token 數（輸入、輸出、快取讀取、快取寫入、推理、壓縮省下的量）、費用、壓縮次數、MCP 伺服器數量、續接／沙箱／唯讀旗標，以及你用 Ctrl+C 中斷的次數
- 工作階段如何結束：`ok`、因花費門檻結束的 `stopped`，或帶固定類型的 `error`（下面的供應商類型，或 `io`、`parse`、`other`）。只有管線執行和工作流程會記為 `error`：互動式、ACP 或 WebSocket 工作階段在一個失敗回合後仍然存活，該失敗會計在供應商失敗裡
- 等待模型的時間、執行工具的時間，以及你啟動的回合數和總時間
- 工作階段啟動了幾次子代理執行
- 工作階段內下列事件的**次數**，使用固定名稱：在本行程服務或以行程啟動的子代理、啟動失敗的 MCP 伺服器、被防護規則拒絕的工具呼叫、輸出送到模型的防護掛鉤或驗證器、失敗的技能驗證腳本、啟用的技能或能力、因相同回合上限而結束的回合，以及被重新要求的空模型回覆
- 每個工具的呼叫**次數**、每個工具的失敗**次數**，以及每個斜線指令的**次數**。內建工具名稱照原樣傳送；其他（MCP）工具一律歸成固定類別如 `ext:github`，因為 MCP 工具名稱來自你的設定
- 依固定類型（`rate_limit`、`overloaded`、`auth`、`context_length`、`server`、`timeout`、`network`）統計的供應商失敗**次數**——只有次數，絕不含供應商的訊息
- 對 `octomind workflow`：工作流程宣告的 `name`（檔案內的標籤，絕不是載入它的路徑）、步驟數、總量和是否失敗
- 對 panic：Octomind 自身原始碼中引發它的位置，以原始檔和行號表示，例如 `src/acp/hosted.rs:332`（相依套件則像 `tokio-1.54.1/src/runtime/park.rs:7`），連同子指令和啟動後經過的時間。不傳送 panic 訊息
- 在你機器上產生的隨機本機安裝 ID，不綁定任何身分。如果你已登入，事件會歸到你的帳號。

**絕不傳送的內容**：你的程式碼、提示詞、模型回應、檔案路徑、工具參數、shell 指令、環境變數值、儲存庫名稱或遠端，以及錯誤訊息。失敗只以固定代號回報（`network`、`timeout`、`io`、`parse`、`panic`、`other`）；panic 另外附上前述的原始碼位置。

傳輸格式裡精確的鍵如下：

| 物件 | 鍵 |
|---|---|
| 批次 | `v`、`machine_id`、`version`、`os`、`arch`、`install`、`events` |
| 事件識別 | `name`、`ts`、`command`、`flags`、`kind`、`agent`、`provider`、`model`、`outcome`、`error_kind`、`location` |
| 事件量測 | `duration_ms`、`turns`、`tool_calls`、`tokens_in`、`tokens_out`、`tokens_cached`、`tokens_reasoning`、`cost_micro`、`compressions`、`mcp_servers`、`api_ms`、`tool_ms`、`user_turns`、`turn_ms`、`tokens_cache_write`、`tokens_saved`、`agent_runs`、`plugins`、`cancels` |
| 事件次數 | `tools`、`tool_errors`、`commands`、`api_errors`、`counts` |
| 事件狀態 | `build`、`wsl`、`readonly`、`resumed`、`sandbox`、`tty`、`ci`、`signed_in`、`first_run` |

`counts` 的鍵是 `agent_hosted`、`agent_process`、`mcp_start_failed`、`guardrail_block`、`hook_note`、`validator_note`、`skill_validation_failed`、`skill`、`capability`、`stop_identical_rounds` 和 `empty_retry`。

空值或預設值的選用欄位會省略；費用以整數的百萬分之一美元表示。

所有傳送的內容都是 `src/telemetry.rs` 裡某個結構的具名欄位；宣告的代理、模型和工作流程識別碼是字串。本機的費用記帳資料不屬於這個傳輸格式。事件在記憶體中緩衝，結束時在 2 秒逾時內一次送出；清空緩衝最多讓結束時間多出那個逾時，失敗只記在 debug 層級。

panic 會在任何東西送出之前就結束程式，所以它的紀錄會寫到資料目錄裡的 `telemetry-crashes.jsonl`，由下一次執行送出。最多保留最新 10 筆等待。關閉遙測的執行什麼都不送，並刪除該檔案。

`complete` 和 `compact` 略過遙測初始化。工具、指令和事件次數依工作階段保存，因此服務多個工作階段的行程（WebSocket 伺服器、ACP 代理、寄宿在另一工作階段行程中的代理、`/new` 之後的互動式執行）會回報每個工作階段自己的次數，以及自載入該工作階段以來的時間。WebSocket 伺服器在用戶端關閉工作階段或用指令結束它時記錄工作階段紀錄，並立即送出。收到 Ctrl+C 或 SIGTERM 時，它會為仍持有的每個工作階段記錄一筆、關閉 MCP 伺服器、送出緩衝內容，再以狀態 0 結束；第二次 Ctrl+C 或 SIGTERM 會立即以狀態 130 結束。那一刻正在回合中途的工作階段不會回報，伺服器在任何工作階段之外累計的事項（例如啟動時失敗的 MCP 伺服器）也不會。啟動紀錄另外讀取 `CI`（判定真值的規則和 `DO_NOT_TRACK` 相同）和 `GITHUB_ACTIONS`（任何存在的 Unicode 值，包括空字串）；它們設定 `ci` 欄位，不改變工作階段的行為。

```bash
DO_NOT_TRACK=1 octomind run
OCTOMIND_TELEMETRY=0 octomind run
OCTOMIND_TELEMETRY=log octomind run   # print the payload, send nothing
```

## 安裝腳本

`install.sh` 用於自動化或 CI 環境的變數。

| 變數 | 說明 |
|----------|-------------|
| `GITHUB_TOKEN` | 已認證安裝請求用的 GitHub API 權杖 |
| `GH_TOKEN` | 替代的權杖變數（GitHub CLI 慣例） |
| `OCTOMIND_INSTALL_DIR` | 覆寫安裝目錄（預設 `~/.local/bin/`） |
| `OCTOMIND_VERSION` | 安裝指定版本而不是最新版 |

```bash
OCTOMIND_INSTALL_DIR="$HOME/.local/bin" bash install.sh
```

請在原始碼 checkout 中執行；需要時 `GITHUB_TOKEN`、`GH_TOKEN` 和 `OCTOMIND_VERSION` 由使用者提供。這些是安裝程式的輸入，Rust 執行環境不會讀取。

## OpenRouter 專屬

這些歸屬標頭控制 OpenRouter 如何識別和排名應用程式。

| 變數 | 預設值 | 說明 |
|----------|---------|-------------|
| `OPENROUTER_APP_TITLE` | `"Octomind"` | 送給 OpenRouter 的應用程式名稱 |
| `OPENROUTER_HTTP_REFERER` | `"https://octomind.run"` | 送給 OpenRouter 的 HTTP referer |
| `OPENROUTER_APP_CATEGORIES` | `"cli-agent"` | 以逗號分隔的 OpenRouter 應用程式類別（`X-OpenRouter-Categories`） |

通常你不需要自己設定：Octomind 在啟動時（`.env` 載入步驟中，即使沒有 `.env` 檔也一定執行）會自動把它們設成上列預設值，**而且只在尚未定義時**。要覆寫預設值就匯出你自己的值。

```bash
OPENROUTER_APP_TITLE="My Octomind setup" OPENROUTER_HTTP_REFERER="https://example.org" octomind run
```

## 範本變數

角色提示詞佔位符和 `octomind vars` 記載在[設定參考](03-config-reference.zh-tw.md#範本變數)，它們不是行程環境變數。

## Webhook 掛鉤環境變數

處理傳入的 webhook 時，掛鉤腳本可以使用。

| 變數 | 說明 |
|----------|-------------|
| `HOOK_NAME` | 觸發的掛鉤名稱 |
| `HOOK_METHOD` | HTTP 方法，永遠是 `POST`，因為其他方法在腳本執行前就被拒絕 |
| `HOOK_PATH` | 請求路徑 |
| `HOOK_QUERY` | 查詢字串 |
| `HOOK_CONTENT_TYPE` | Content-Type 標頭值 |
| `HOOK_SESSION` | 掛鉤所附接的工作階段名稱 |
| `HOOK_HEADER_*` | 每個 HTTP 標頭以 `HOOK_HEADER_<NAME>` 提供（轉大寫，連字號換成底線） |

處理 webhook 的腳本，原始的請求本文會從標準輸入傳入。下面這個可執行腳本本體會印出要注入的訊息：

```bash
#!/bin/sh
printf 'Webhook %s received at %s\n' "$HOOK_NAME" "$HOOK_PATH"
cat
```

用 `[[hooks]].script` 設定它的路徑；可執行的完整設定見[設定參考](03-config-reference.zh-tw.md#hooks)。

## 本機工具與防護腳本變數

這些是 Octomind 設定給子行程的約定，不是啟動設定：

| 變數 | 腳本範圍 |
|----------|----------------|
| `OCTOMIND_TOOL_NAME` | 專案本機工具名稱 |
| `OCTOMIND_PARAM_<NAME>` | 單一本機工具參數，參數名稱轉大寫；複雜的值是 JSON 字串 |
| `OCTOMIND_WORKDIR` | 本機工具、管線、掛鉤、驗證器和監控器；目前工作階段的工作目錄 |
| `OCTOMIND_SCRIPT_DIR` | 防護管線、掛鉤和驗證器；原始腳本的目錄，因為 `$0` 是工作階段快照副本 |
| `OCTOMIND_ROLE` | 防護管線和驗證器；目前角色 |
| `PIPE_NAME`、`PIPE_RUN_COUNT`、`SESSION_MESSAGE_COUNT` | 防護 `[[pipe]]` 的識別和每工作階段計數器 |
| `OCTOMIND_CAPABILITY`、`OCTOMIND_TOOL`、`OCTOMIND_SUCCESS` | 防護 `[[hook]]` 的呼叫中繼資料；success 是 `1` 或 `0` |
| `OCTOMIND_VALIDATOR` | 防護 `[[validator]]` 名稱 |
| `OCTOMIND_MONITOR_ID` | 內建監控指令識別碼 |

請在對應的腳本裡使用匯出的中繼資料，例如本機工具：

```bash
#!/bin/sh
printf 'Tool %s in %s\n' "$OCTOMIND_TOOL_NAME" "$OCTOMIND_WORKDIR"
```

MCP stdio 子行程繼承行程環境；伺服器明確的 `env` 項目覆蓋繼承值。詳見 [MCP 工具](../usage/07-mcp-tools.zh-tw.md)。

## 動態環境變數名稱

| 範圍 | 讀取時機與覆寫行為 |
|---|---|
| Tap 的 `{{ENV:KEY}}` 佔位符 | 解析代理期間讀取該名稱變數；未設定的值可能以互動方式詢問、附加到啟動目錄的 `./.env` 並存入行程；明確的空值會被接受。 |
| 含 `{{ENV:KEY}}` 的 MCP stdio `command`、`args`、`env` 或 HTTP `headers` | 啟動或連線前由父行程環境解析。如果所需的值缺少或為空，相關的能力就不會啟用。明確的子行程項目覆蓋繼承值。 |
| 技能 `env(KEY)`／`env(KEY=value)` 規則述詞 | 規則比對時，把該變數和指定的精確值比較；沒有指定值時要求存在且非空。 |
| 憑證來源檢視 | `octomind config` 在載入 `.env` 之前記錄所有 Unicode 環境變數，並讀取顯示狀態所需的鍵；它沒有定義其他設定。 |

```toml
[[mcp.servers]]
name = "private-api"
type = "http"
url = "http://127.0.0.1:9000/mcp"
headers = { Authorization = "Bearer {{ENV:PRIVATE_API_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

連線前請把 `PRIVATE_API_TOKEN` 設成你伺服器的憑證；這個鍵名是由此設定決定的。

## 執行環境與平台變數

| 變數 | 效果 |
|----------|--------|
| `XDG_RUNTIME_DIR` | 在 Unix 上，工作階段 socket 和 PID 檔放在 `$XDG_RUNTIME_DIR/octomind` 下；否則 Octomind 使用每使用者的系統暫存目錄。 |
| `KITTY_WINDOW_ID` | 表示支援用於行內影像顯示的 Kitty 圖形。 |
| `TERM` | 值包含 `kitty` 也會選用 Kitty 行內影像通訊協定。 |
| `TERM_PROGRAM` | `ghostty`／`WezTerm` 選用 Kitty 圖形；`iTerm.app`／`Tabby`／`vscode` 選用 iTerm2 影像通訊協定。 |
| `SHELL` | 讀取作為提示詞的系統資訊；未設定顯示 `unknown`。它不決定 tap 相依的執行器。 |
| `ProgramFiles`、`ProgramFiles(x86)` | Windows 相依腳本啟動時，先在這些目錄下探測 `Git/bin/bash.exe`，找不到時才改用 PATH 上的 `bash`。 |
| `HOME`、`LOCALAPPDATA` | 目錄函式庫決定預設資料和家目錄路徑的平台輸入；技能測試中也會直接儲存和還原 `HOME`。 |
| `TMPDIR` | macOS/Unix 上的平台暫存目錄輸入；透過 `std::env::temp_dir()` 影響執行檔案和解壓快照。 |
| `PATH` | 子行程和相依套件尋找執行檔；原始碼測試會直接儲存和還原它，CLI 供應商也會讀取。 |
| `CODEX_API_KEY`、`OPENAI_API_KEY`、`GEMINI_API_KEY` | `codex` 和 `antigravity` 引擎的 API 金鑰；沒有設定時，引擎使用自己的登入。見[外部引擎](../integration/06-outside-engines.md)。 |
| `WSL_DISTRO_NAME` | 只要它存在，遙測資料列就會標記為來自 WSL。 |

這些輸入是在解析目錄、執行檔、提示詞或影像通訊協定時讀取，並不是 TOML 覆寫。`KITTY_WINDOW_ID` 存在時優先於 `TERM`，`TERM` 又優先於 `TERM_PROGRAM`。`src/` 裡沒有讀取 Octomind 的 `HF_HUB_CACHE` 或 `HF_HOME`；鎖定版本的 octolib Hugging Face 載入器會把 `HF_HOME` 設到它的共用模型快取。不要依賴那些舊文件裡的名稱來搬移 Octomind 的嵌入權重。模型下載和 `OCTOMIND_DATA_DIR/cache/embeddings` 下的向量快取是分開的。

```bash
XDG_RUNTIME_DIR=/tmp octomind run --name runtime-demo
```

在 Unix 上這會使用 `/tmp/octomind`，並檢查私有目錄的擁有權和權限。

## 僅供建置與測試的變數

下面這些出現在 `src/` 裡，但不是正式環境的 CLI 設定。設定它們不會執行基準測試或測試。

| 變數 | 讀取時機、預設值與用途 |
|---|---|
| `CARGO_PKG_VERSION` | 編譯期 `env!`；嵌入 CLI 版本、品牌資訊、ACP/MCP 實作資訊、帳號用戶端資訊和遙測。由 Cargo 提供。 |
| `CARGO_MANIFEST_DIR` | 測試中的編譯期 `env!`；用來定位儲存庫測試素材。 |
| `OCTOMIND_ACP_TEST_FIXTURE` | 非空標記會選用子行程 ACP 測試素材；平常不存在。 |
| `OCTOMIND_RESOLVER_PROBE` | 解析器的暫時測試標記；儲存和還原以驗證相依隔離。 |
| `GIT_DIR`、`GIT_WORK_TREE` | 外掛測試中儲存和還原以隔離 Git 檢查；不是 Octomind 設定覆寫。 |

測試環境保護機制也會讀取、儲存和還原任意由測試選定的名稱，包括上面的執行環境和供應商變數。這些素材名稱和值不會增加正式環境的設定選項。

## 常見問題

- **為什麼匯出的金鑰沒有生效？** 兩個 `.env` 檔都覆蓋匯出的變數。最後檢查專案檔案；即使是空的指定也會蓋掉先前的值。
- **為什麼自訂設定路徑沒有載入它的 `.env`？** 使用者 dotenv 一律從資料根目錄下的標準共用設定目錄載入。`OCTOMIND_CONFIG_PATH` 只決定 TOML 的載入和儲存行為。
- **為什麼 config 顯示 AWS 已設定，Bedrock 卻說缺少金鑰？** 狀態列檢查的是 `AWS_ACCESS_KEY_ID`，而供應商需要 `AWS_BEARER_TOKEN_BEDROCK`。
- **為什麼 OAuth 在第一次請求之前就失敗？** 工作階段啟動前，Octomind 需要有 API 金鑰；見上面的 OAuth 注意事項。
- **為什麼關閉遙測後仍然有本機檔案？** 關閉遙測並不會停用工作階段記錄、本機費用記帳或壓縮封存。

## 原始碼地圖

直接讀取：[env_source.rs](../../src/config/env_source.rs)、[loading.rs](../../src/config/loading.rs)、[directories.rs](../../src/directories.rs)、[account.rs](../../src/account.rs)、[telemetry.rs](../../src/telemetry.rs)、[client.rs](../../src/mcp/client.rs)、[skill_auto.rs](../../src/mcp/runtime/skill_auto.rs)（`OCTOMIND_SKILLS`）、[skill.rs](../../src/mcp/runtime/skill.rs)（技能 `env(KEY)` 述詞）、[capability.rs](../../src/mcp/runtime/capability.rs)。供應商委派與預檢：[providers.rs](../../src/providers.rs)、[setup.rs](../../src/session/chat/session/setup.rs)。供應商名稱和變數已在鎖定版本 `octolib 0.62.3` 的原始碼 `src/llm/factory.rs` 和 `src/llm/providers/*.rs`（包括 `cli/mod.rs`）中核對。模型快取行為在其 `src/embedding/provider/huggingface/mod.rs` 和 `src/storage.rs`。

## 另請參閱

- [CLI 參考](01-cli-reference.zh-tw.md)
- [工作階段指令](02-session-commands.zh-tw.md)
- [設定參考](03-config-reference.zh-tw.md)
- [供應商指南](../usage/04-providers.zh-tw.md)
