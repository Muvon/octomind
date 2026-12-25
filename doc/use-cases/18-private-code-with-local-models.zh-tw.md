# 用 Ollama 讓私有程式碼留在本機模型工作階段

用 Ollama 設定本機模型工作階段，讓私有程式碼留在你的機器上，任何切換到雲端模型的動作都必須明確。

## 問題所在

你需要協助理解私有程式碼，但團隊不能把它送到託管模型。你也可能希望日常解說用自己的機器，而不是付費 API。光選一個看似本機的模型名稱並不夠：端點、內部模型請求和之後切換到雲端角色都有影響。

## 你要設定的東西

- 透過明確的本機 `OLLAMA_API_URL` 進行 [Ollama 供應商路由](../usage/04-providers.zh-tw.md)。
- 一份[隔離設定](../usage/03-configuration.zh-tw.md)：使用本機主要模型、用於壓縮（把長對話縮短）的本機模型，並關閉 Besydr 外掛。
- 私有和公開對話的[各角色模型選擇](../usage/06-roles.zh-tw.md)。
- 本機撰寫代理用的 [tap 模型對應](../integration/04-tap-system.zh-tw.md)。
- 使用 `-m` 和 `/info` 的[執行期覆寫與檢視](../reference/02-session-commands.zh-tw.md)。

## 先決條件

在 macOS 或 Linux 上使用 Bash。檢查 Octomind、之後雲端範例用的既有登入，以及設定教學用的公用程式：

```bash
octomind --version
octomind login
bash --version
git --version
python3 --version
curl --version
```

安裝 Ollama，並依其 [CLI 文件](https://docs.ollama.com/cli)下載你的機器跑得動的模型。選擇本機儲存的模型，不要選雲端模型。檢查已安裝的指令和伺服器的模型清單：

```bash
command -v ollama
ollama ls
curl --fail http://localhost:11434/api/tags
```

依 Ollama 的[列出模型 API](https://docs.ollama.com/api/tags)，最後一個指令應回傳包含你所選模型的 `models` 陣列。模型可用性、記憶體需求和支援功能取決於你的安裝。你會輸入實際安裝的名稱，而不是在此下載寫死的模型。tap 啟動還需要 Git，以及首次下載內建備援 tap 的網路。

## 步驟

### 1. 停用 Ollama 的雲端功能

對既有服務依照 Ollama 的[停用雲端說明](https://docs.ollama.com/faq)操作並重新啟動。確認記錄中包含 `Ollama cloud disabled: true`。這個設定必須到達 Ollama 伺服器行程，而不只是 Octomind。

如果你手動執行伺服器，請先停掉現有執行個體，再在另一個終端機啟動以下指令。讓它持續執行，同時在原終端機繼續：

```bash
OLLAMA_NO_CLOUD=1 ollama serve
```

### 2. 選擇已安裝的模型和本機端點

完全依照 `ollama ls` 列出的名稱輸入模型名稱，不加 `ollama:` 供應商前綴。shell 會為 Octomind 加上前綴。例如 `ollama:glm-5.3` 出現在供應商指南中，但只有當你的伺服器真的能承載該模型時才可用。請選你已有的模型。

`ollama:` 模型預設把請求送到 `https://ollama.com/v1/chat/completions`，也就是 Ollama 的雲端。請自行設定完整的本機 Chat Completions URL。Ollama 在 [OpenAI 相容性](https://docs.ollama.com/api/openai-compatibility)中記載了這個 API。

```bash
printf 'Installed local Ollama model name: '
read -r PRIVATE_OLLAMA_MODEL
test -n "$PRIVATE_OLLAMA_MODEL"
export PRIVATE_MODEL="ollama:$PRIVATE_OLLAMA_MODEL"
export OLLAMA_API_URL='http://localhost:11434/v1/chat/completions'
```

### 3. 為這些工作階段建立獨立設定

在私有儲存庫之外建立新的實驗目錄。指定的設定目錄沒有 TOML 檔案時，Octomind 會產生完整預設設定。既有登入仍可用，因為這只改變設定位置，不改資料目錄。

首次驗證會產生並檢查預設值；不會送出任何程式碼提示詞。保持這個 shell 開啟，因為以下指令使用它的環境變數。

```bash
mkdir octomind-private-lab
cd octomind-private-lab
mkdir settings public
export OCTOMIND_CONFIG_PATH="$PWD/settings/config.toml"
octomind config --validate
unset OCTOMIND_CAPABILITIES OCTOMIND_SKILLS
```

### 4. 儲存模型路由設定

把這份完整覆寫層存成 `octomind-private-lab/settings/privacy.toml`。它與產生的 `config.toml` 合併。下一步會在任何對話開始前，把範例本機名稱換成你的實際選擇。

主要模型和壓縮模型保持在本機。Besydr 外掛已關閉：它會用自己的模型（預設 `octohub:auto`，也就是雲端的 Octomind hub）自行呼叫模型，並把工作階段文字送給它們。私有角色有自己的模型表格；公開角色使用 Octomind hub。空的伺服器引用和停用的自動啟用讓本範例專注於貼上的文字。請在這個新目錄中啟動，不帶專案本機工具或指示。

```toml
auto_capabilities = false
telemetry = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "ollama:glm-5.3"
reasoning_effort = "medium"
max_tokens = 4096
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[compression.model]
name = "ollama:glm-5.3"
max_tokens = 4096

[skills]
auto_activation = false
auto_validation = false

[taps]
"private-notes-review" = "ollama:glm-5.3"

[[roles]]
name = "private_review"
system = "Explain the code supplied in this conversation. Do not request external tools or delegate work."
welcome = "Local code discussion. Check /info before pasting code."

[roles.model]
name = "ollama:glm-5.3"

[roles.mcp]
server_refs = []
allowed_tools = []

[[roles]]
name = "public_brief"
system = "Write short explanations from public information supplied by the user."
welcome = "Cloud conversation: public information only."

[roles.model]
name = "octohub:auto"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 5. 換上你的本機模型並確認端點

這支小腳本替換覆寫層中每個範例本機模型。JSON 字串引號對一般模型識別字也會產生有效的 TOML 基本字串。它只寫入 `settings/privacy.toml`。

同時儲存含明確端點的專案 `.env`。Octomind 在匯出值之後載入使用者範圍 `.env`，最後載入專案 `.env`。專案指定值可防止舊的使用者範圍端點把本工作階段導向別處。

```bash
python3 - <<'PY'
import json
import os
from pathlib import Path
path = Path('settings/privacy.toml')
text = path.read_text()
path.write_text(text.replace('"ollama:glm-5.3"', json.dumps(os.environ['PRIVATE_MODEL'])))
PY
printf '%s\n' 'OLLAMA_API_URL=http://localhost:11434/v1/chat/completions' > .env
octomind config --validate
```

### 6. 貼上私有程式碼前先驗證本機回答

請使用新的工作階段。`-m` 會選定這次執行的主要模型。壓縮仍然使用你剛才儲存的覆寫層中的模型。

```bash
octomind run private_review --name local-code-check -m "$PRIVATE_MODEL"
```

請逐一輸入這些項目。`/info` 應該顯示你的 `ollama:` 模型和 `private_review` 角色。請先用這個無害的範例試一次，收到回覆後再檢查一次。正確的解釋是切片排除了最後一項。

```text
/info
Explain this Python function: def total(items): return sum(items[:-1])
/info
/exit
```

### 7. 對 tap 代理套用只含名稱的對應

建立自己的本機 tap 目錄，把下面的清單存到 `octomind-private-lab/octomind-private-notes/agents/private-notes-review/default.toml`。這個代理由你建立的檔案提供；不假設它存在於內建 tap 中。

```bash
mkdir -p octomind-private-notes/agents/private-notes-review
```

該角色沒有 `[roles.model]`，因此由 `privacy.toml` 中的 `[taps]` 項目挑選它的主要模型。`PRIVATE_WORKSPACE` 是一個非機密的標籤，Octomind 在載入清單時填入。

```toml
# Title: Private Code Notes
# Description: Explain supplied code and record unresolved questions for a local workspace.

[[roles]]
name = "private-notes-review"
system = "Explain code supplied for {{ENV:PRIVATE_WORKSPACE}}. Use only conversation content."
welcome = "Local notes for {{ENV:PRIVATE_WORKSPACE}}. Check /info before adding code."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 8. 執行對應好的代理

把目錄註冊為本機 tap。`tutorial/private-notes` 在本範例中只是本機註冊名稱；不需要遠端儲存庫。在產生的工作階段中檢查 `/info`，然後 `/exit` 再繼續。

```bash
export PRIVATE_WORKSPACE='Private code lab'
octomind tap tutorial/private-notes ./octomind-private-notes
octomind run private-notes-review
```

### 9. 雲端工作放在新的公開對話

用新的行程和工作階段，從空的 `public` 目錄執行雲端角色。絕對設定路徑仍指向你的實驗設定。不要用雲端覆寫接續私有對話：它的歷史會被送給新的供應商。

```bash
cd public
printf '%s\n' 'Explain what a CSV file is in two sentences.' | octomind run public_brief --format plain
cd ..
```

## 驗證是否有效

開新的本機對話，在無害請求前後各檢查一次：

```bash
octomind run private_review -m "$PRIVATE_MODEL"
```

```text
/info
Reply with the word local.
/info
```

尋找你選的 `ollama:` 模型。在第二個終端機中，`ollama ps` 應顯示模型已載入到你的伺服器。檢查 `settings/privacy.toml` 為主要和壓縮指定同一個本機供應商，並停用 `besydr` 外掛項目。`/info` 回報主要工作階段模型；它並非所有內部請求的稽核，也不證明零網路流量。這個設定控制模型路由，不控制作業系統網路權限。

## 變化做法

- **其他已安裝模型。** 請修改覆寫層中四處本機模型名稱。如果只用 `-m` 修改主要模型，壓縮模型並不會跟著更新。請選擇具備這項工作所需功能和脈絡大小的模型。
- **Besydr 搭配本機模型。** Besydr 的模型在它自己的設定檔中設定，不在 Octomind：`[model] name` 和 `[decision] model`（見 [Besydr 的設定](https://besydr.com/docs/configuration)）。兩者都指向 `ollama:` 模型，執行 `besydr config`（它會印出 Besydr 將使用的模型）後，才移除 `plugins` 覆寫。Octomind 自己的設定無法控制 Besydr 把文字送到哪裡。
- **僅私有設定。** 如果要省略雲端範例，請移除 `public_brief` 角色宣告和它的巢狀表格。壓縮模型請維持使用本機模型。
- **回到一般設定。** 新 shell 中沒有你匯出的設定路徑。在本 shell 中，下次執行前用 `unset OCTOMIND_CONFIG_PATH` 還原預設設定位置。

## 疑難排解

**請求送到雲端端點。** 檢查專案和使用者範圍的 `.env` 指定值、完整的 `OLLAMA_API_URL`，以及 Ollama 伺服器停用雲端的記錄訊息。改完設定後重新啟動伺服器。

**模型不存在或請求中失敗。** 用 `ollama ls` 比對確切名稱。設定驗證不會載入模型權重，也不證明 API 相容。檢查 Ollama 記錄、可用記憶體，以及模型支援的脈絡和結構化輸出功能；壓縮請求可能需要的不只是基本文字補全。

**tap 對應似乎被忽略。** 清單中明確的角色模型優先於 `[taps]`；`-m` 又優先於兩者。範例清單刻意省略角色模型。如果在首次執行後編輯過，請依 tap 指南的快取步驟檢查該標籤的快取清單。

**第一個本機回覆正常，之後請求改用其他模型。** 請檢查壓縮模型的名稱、所有角色覆寫和選定的設定目錄，並確認 `besydr` 外掛項目已停用。絕不要用 `/model` 把私有對話切到雲端供應商。如果要處理公開的工作，請開啟一個新對話，讓脈絡中不含任何私有指示或檔案。

## 另請參閱

- [供應商](../usage/04-providers.zh-tw.md)
- [設定](../usage/03-configuration.zh-tw.md)
- [角色](../usage/06-roles.zh-tw.md)
- [Tap 系統](../integration/04-tap-system.zh-tw.md)
- [工作階段指令](../reference/02-session-commands.zh-tw.md)
- [壓縮](../usage/08-compression.zh-tw.md)
- [Besydr 外掛](../usage/14-supervisor.zh-tw.md)