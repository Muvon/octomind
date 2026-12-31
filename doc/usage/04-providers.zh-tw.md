# AI 供應商：多 LLM 模型路由與本機模型

用 `provider:model` 這種寫法來選擇模型並完成認證。本指南涵蓋 Octomind hub、直接連接的供應商、本機端點，以及以 CLI 為後端的模型。

## 從 OctoHub 開始

隨附的設定預設使用 Octomind hub（`octohub:` 模型）。最短的設定方式是在終端機執行 `octomind`，然後在首次啟動畫面選擇這個 hub；或者直接登入：

```bash
octomind login
octomind
```

`octomind login` 會啟動裝置授權流程、顯示一組短代碼，並開啟瀏覽器的核准頁面。核准之後，Octomind 會把 `OCTOHUB_API_KEY` 存到 `<data-dir>/config/.env`，並把帳號工作階段存到 `<data-dir>/config/auth.json`。透過 hub 使用的模型，不需要另外準備各家的憑證。

預設模型是 `octohub:auto`。如果只想在某一個工作階段裡改用 hub 提供的其他模型，請明確傳入模型覆寫值：

```bash
octomind run -m 'octohub:<model>'
```

把 `<model>` 換成 hub 提供的模型名稱。Octomind 會送出任何非空白的名稱，至於你的金鑰能不能使用那個模型，則由 hub 決定。

如果要使用另一套 OctoHub 閘道部署，請把 `OCTOHUB_API_URL` 設成它的基礎網址，並把 `OCTOHUB_API_KEY` 設成該部署核發的憑證。舉例來說，如果你的閘道在本機的 8080 埠監聽：

```bash
export OCTOHUB_API_URL="http://localhost:8080"
export OCTOHUB_API_KEY="your_key"
octomind run -m octohub:auto
```

### 用 `octohub:auto` 依用途路由

Octomind 會用 `X-Model-Purpose` 標頭說明每個請求的用途，讓閘道可以依用途替 `octohub:auto` 挑選模型。它只會送出兩種值之一：

| 用途 | Octomind 設定檔 |
|---------|------------------|
| `main` | `[model]` |
| `compression` | `[compression.model]` |

隨附的設定在兩處都使用 `octohub:auto`。下面這些是對既有設定段落的修改，不是完整的替代設定，所以請保留它們的其他欄位：

```toml
[model]
name = "octohub:auto"

[compression.model]
name = "octohub:auto"
```

這個標頭也保留了 `supervisor` 這個值，不過 Octomind 已經不再送出它：這項工作現在由 Besydr 外掛執行，它用自己的設定發出自己的請求。路由方式和模型是否可用都由閘道控制，Octomind 並沒有實作閘道的路由政策。

## 使用你自己的金鑰

你也可以完全不用 hub。最短的方式是互動式設定：

```bash
octomind configure
```

選擇你的供應商，在被詢問時輸入金鑰（輸入內容會隱藏），再挑選主要模型。接著設定流程會問壓縮要不要沿用同一個模型；如果想替壓縮選一個較便宜的模型，就回答 `n`。金鑰會儲存到使用者層級的 `<data-dir>/config/.env`（在 Unix 上只有擁有者能讀寫），而絕不會寫進 `config.toml`。當還沒有任何設定檔時，第一次以互動方式啟動 `octomind` 也會出現同一個畫面。

檢查代理工作的程式 Besydr 使用自己的兩個模型，預設是 `octohub:auto`，需要 hub。因此，在已安裝 Besydr 的情況下，你選好供應商後，設定流程會詢問 `Set up Besydr's models now? [y/N]`；回答 `y` 會開啟 `besydr configure`。

如果你想手動設定，就把憑證匯出成環境變數。以 OpenAI 為例：

```bash
export OPENAI_API_KEY="your_key"
```

把 `your_key` 換成你的憑證。接著在產生的設定檔裡，修改兩個既有段落的 `name`，其他設定保持不變。要注意，如果只覆寫主要模型，隨附的壓縮設定仍然會留在 Octomind hub 上：

```toml
[model]
name = "openai:gpt-5.6-sol"

[compression.model]
name = "openai:gpt-5.6-sol"
```

然後先驗證，再啟動工作階段：

```bash
octomind config --validate
octomind run -m openai:gpt-5.6-sol
```

請使用你的供應商帳號能夠存取的模型。角色上明確指定的模型可以覆寫主要預設值；如果出現的模型和你預期的不同，請查看[角色](06-roles.zh-tw.md)。

### 環境檔案的優先順序

供應商用戶端從環境裡讀取憑證。`octomind config --api-key` 會拒絕儲存金鑰；請把憑證放在環境變數或 `.env` 檔裡，或讓 `octomind configure` 替你寫入使用者層級的 `.env`。

Octomind 會從三個來源載入憑證，而且排在後面的來源會覆蓋前面的：

1. 行程的環境變數
2. 使用者層級的 `<data-dir>/config/.env`
3. 專案本機的 `./.env`

專案的 `.env` 可以選用和使用者檔案不同的憑證。舉例來說，把下面這行寫進 `.env`（填上你的實際金鑰），並且不要把這個檔案納入版本控制：

```bash
OPENAI_API_KEY="your_key"
```

如果你希望匯出的值生效，請移除後面檔案裡過時的指定。各家供應商對空值的處理方式不一，所以不要用空白指定當作憑證的備援。`OCTOMIND_CONFIG_PATH` 並不會改變使用者的憑證目錄。

## 本機端點網址

在 `octomind configure` 裡，這台電腦上的任何模型伺服器都要選 `local`。`ollama` 那一列指的是 Ollama Cloud。

`local:` 預設使用 `http://localhost:11434/v1/chat/completions`。`ollama:` 預設使用 `https://ollama.com/v1/chat/completions`，所以如果要使用本機的 Ollama 伺服器，請明確設定端點：

```bash
export OLLAMA_API_URL="http://localhost:11434/v1/chat/completions"
octomind run -m ollama:glm-5.3
```

這需要你正在執行的伺服器上有該模型可用。如果你希望所有模型請求都留在本機，壓縮模型也要一併設定；像 Besydr 這類外掛有自己的模型設定。`LOCAL_API_URL` 和 `OLLAMA_API_URL` 要填完整的端點路徑，`OCTOHUB_API_URL` 則填基礎網址。`openai:` 轉接器使用 Responses API；如果是本機上相容 Chat Completions 的端點，請用 `local:`。

## 以本機 CLI 為後端的模型

特殊的 `cli` 元供應商會執行本機的代理 CLI，並跳過供應商憑證的驗證。它的格式是 `cli:<backend>/<model>`：

```toml
[model]
name = "cli:codex/gpt-5.6-sol"
```

請選擇你已安裝的後端能接受的模型，並修改既有的 `[model]` 表格。後端本身需要另外安裝並完成認證。目前內建的轉接器有 `codex`、`claude`、`cursor` 和 `gemini`，其他的後端名稱會使用通用轉接器。執行檔名稱預設和後端名稱相同，唯一例外是 Cursor，它預設是 `cursor-agent`。

| 變數模式 | 效果 |
|------------------|--------|
| `CLI_<BACKEND>_COMMAND` | 執行檔名稱或路徑；變數裡的後端名稱要大寫 |
| `CLI_<BACKEND>_EXTRA_ARGS` | 以空白分隔的額外參數，不做 shell 引號解析 |
| `CLI_<BACKEND>_MODEL_FLAG` | 覆寫轉接器的模型旗標 |
| `CLI_<BACKEND>_PROMPT_FLAG` | 覆寫轉接器的提示詞旗標 |

Codex 後端另外接受下列相容性變數：

```bash
export CODEX_COMMAND="codex"
export CODEX_REASONING_EFFORT="medium"  # low | medium | high
export CODEX_SKIP_GIT_CHECK="false"
octomind run -m cli:codex/gpt-5.6-sol
```

`CLI_CODEX_COMMAND` 和 `CLI_CODEX_REASONING_EFFORT` 的優先順序高於對應的 `CODEX_` 別名。壓縮仍然需要自己的可用供應商。

## 切換模型

只覆寫目前這一次執行：

```bash
octomind run -m 'anthropic:claude-sonnet-4-6'
```

修改進行中的工作階段：

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

或者修改 `[model].name` 作為永久的預設值。角色和壓縮設定可以覆寫主要設定，詳見[設定](03-configuration.zh-tw.md#模型設定檔和用途)。

## 診斷供應商設定

檢查實際載入的設定，並發出一次小型的供應商請求：

```bash
octomind config --show
printf '%s\n' 'Reply with OK.' | octomind run --format plain
```

`config --show` 會把 Octomind 的登入狀態和手動匯出的閘道金鑰分開顯示。它列出的憑證項目並不完整，而且包含舊的 Google/AWS 變數名稱；實際需要的輸入請以下面的供應商參考表為準。設定驗證檢查的是設定內容和模型名稱，不是遠端認證或帳號權限。

常見的失敗訊息：

- `Invalid model format`：`provider:model` 的兩個部分都要寫。
- `Unsupported provider`：請使用下面供應商參考表裡的前綴。
- 缺少憑證：設定所選前綴需要的變數，或是執行 `octomind login` 使用預設的 Octomind hub。
- Octomind hub 拒絕你的金鑰：強制重新登入，以取代這台機器上儲存的憑證：

```bash
octomind login --force
```

## 供應商參考

下表反映的是 `Cargo.lock` 裡鎖定的 `octolib` 0.62.3。端點變數都是選用的覆寫值。

| 供應商 | 前綴 | 憑證與路由變數 | 端點覆寫 |
|----------|--------|----------------------------------|-------------------|
| ChatGPT | `chatgpt` | 用 `octomind login chatgpt` 登入；使用你的 ChatGPT 方案 | — |
| OpenRouter | `openrouter` | `OPENROUTER_API_KEY` | `OPENROUTER_API_URL` |
| OpenAI | `openai` | `OPENAI_API_KEY` | `OPENAI_API_URL` |
| Anthropic | `anthropic` | `ANTHROPIC_API_KEY` | `ANTHROPIC_API_URL` |
| Google Vertex AI | `google-vertex` | `GOOGLE_VERTEX_CREDENTIAL_FILE` 或 `GOOGLE_APPLICATION_CREDENTIALS`；選用 `GOOGLE_VERTEX_PROJECT_ID`、`GOOGLE_VERTEX_LOCATION` | `GOOGLE_VERTEX_API_URL` |
| Google AI Studio | `google-studio` | `GOOGLE_STUDIO_API_KEY` | `GOOGLE_STUDIO_API_URL` |
| Amazon Bedrock | `amazon` | `AWS_BEARER_TOKEN_BEDROCK`；選用 `AWS_BEDROCK_REGION` | `AWS_BEDROCK_API_URL` |
| Cloudflare Workers AI | `cloudflare` | `CLOUDFLARE_API_KEY` 與 `CLOUDFLARE_ACCOUNT_ID` | `CLOUDFLARE_API_URL` |
| DeepSeek | `deepseek` | `DEEPSEEK_API_KEY` | `DEEPSEEK_API_URL` |
| Cerebras | `cerebras` | `CEREBRAS_API_KEY` | `CEREBRAS_API_URL` |
| Groq | `groq` | `GROQ_API_KEY` | `GROQ_API_URL` |
| Together | `together` | `TOGETHER_API_KEY` | `TOGETHER_API_URL` |
| Fireworks | `fireworks` | `FIREWORKS_API_KEY` | `FIREWORKS_API_URL` |
| NVIDIA | `nvidia` | `NVIDIA_API_KEY` | `NVIDIA_API_URL` |
| MiniMax | `minimax` | `MINIMAX_API_KEY` | `MINIMAX_API_URL` |
| Moonshot / Kimi | `moonshot` 或 `kimi` | `MOONSHOT_API_KEY` | `MOONSHOT_API_URL` |
| Z.AI | `zai` | `ZAI_API_KEY` | `ZAI_API_URL` |
| BytePlus | `byteplus` | `BYTEPLUS_API_KEY` | `BYTEPLUS_API_URL` |
| Alibaba Model Studio | `alibaba` | `ALIBABA_API_KEY`；選用 `ALIBABA_WORKSPACE_ID` | `ALIBABA_API_URL` |
| Featherless | `featherless` | `FEATHERLESS_API_KEY` | `FEATHERLESS_API_URL` |
| Hetzner | `hetzner` | `HETZNER_API_KEY` | `HETZNER_API_URL` |
| Meta | `meta` | `META_API_KEY`，沒有設定時改用 `MODEL_API_KEY` | `META_API_URL` |
| OpenCode Zen | `opencode-zen` | `OPENCODE_API_KEY` | `OPENCODE_ZEN_API_URL` |
| OpenCode Go | `opencode-go` | `OPENCODE_API_KEY` | `OPENCODE_GO_API_URL` |
| xAI | `xai` | `XAI_API_KEY` | `XAI_API_URL` |
| Inception Labs | `inception` | `INCEPTION_API_KEY` | `INCEPTION_API_URL` |
| Tinker | `tinker` | `TINKER_API_KEY` | `TINKER_API_URL` |
| Isoquant | `isoquant` | `ISOQUANT_API_KEY` | `ISOQUANT_API_URL` |
| Reflection | `reflection` | `REFLECTION_API_KEY` | `REFLECTION_API_URL` |
| Xiaomi MiMo | `xiaomi` | `XIAOMI_API_KEY` | `XIAOMI_API_URL` |
| OctoHub | `octohub` | 需要時使用 `OCTOHUB_API_KEY` | `OCTOHUB_API_URL` |
| WebWright | `webwright` | `WEBWRIGHT_API_KEY` | `WEBWRIGHT_API_URL` |
| Ollama | `ollama` | `OLLAMA_API_KEY` 為選用 | `OLLAMA_API_URL` |
| 本機 OpenAI 相容端點 | `local` | `LOCAL_API_KEY` 為選用 | `LOCAL_API_URL` |

過去使用的 `google:` 前綴，目前的供應商工廠已經不接受了；請改用 `google-vertex:` 或 `google-studio:`。`kimi:` 前綴是 `moonshot:` 的別名，使用的是 `MOONSHOT_API_KEY`。

如果要用其他前綴，就按照上面同樣的「匯出變數、再修改設定段落」步驟，換成對應的變數和模型即可。只有在相關變數沒有設定時，OpenRouter 的歸屬資訊才會預設為 `Octomind` 和 `https://octomind.run`：

```bash
export OPENROUTER_APP_TITLE="My terminal assistant"
export OPENROUTER_HTTP_REFERER="https://example.com"
```

## 另請參閱

- [設定](03-configuration.zh-tw.md)：模型設定段落與優先順序
- [環境變數](../reference/04-environment-variables.zh-tw.md)：更完整的執行階段變數參考
- [壓縮](08-compression.zh-tw.md)：壓縮設定段落的行為
