# Tap 系統：分享與安裝可重複使用的 AI 代理

用 tap（可分享的代理套件系統）來安裝和撰寫可重複使用的 Octomind 代理、技能、能力、工作流程和外掛。本指南涵蓋 tap 管理、清單設定，以及開發 tap 時需要知道的快取行為。

## 管理 Tap

### 列出 Tap

```bash
octomind tap
```

### 新增 Tap

```bash
# From GitHub
octomind tap myorg/my-agents

# From local directory (symlink)
octomind tap myorg/my-agents ./octomind-my-agents
```

本機目錄必須已經存在。請使用 `./` 或絕對路徑，讓符號連結的目標能正確解析。

### 移除 Tap

```bash
octomind untap myorg/my-agents
```

移除本機 tap 會刪掉它的註冊和符號連結，但保留來源目錄。移除 GitHub tap 則會把它的 clone 留在磁碟上。兩種操作都不會清除另外存放的代理清單快取。

### 建立新的 Tap

```bash
octomind tap init myorg/my-agents --agent my-agents
```

這個指令會用預設 tap 的鷹架（本機下載的內建 tap 裡的 `scaffolds/tap/`）建立一個馬上可以使用的 tap。一個指令會做下面這些事：

1. 把鷹架算繪到 `./octomind-my-agents/`（可以用 `--dir` 改位置），並替換檔案路徑和內容裡的 `__TOKEN__` 佔位符（例如 `__AGENT_NAME__`，也就是起始代理的名稱）。只要有任何佔位符沒有解析成功，算繪就會失敗；目的地非空時也會拒絕。

2. 用 `sh -c` 執行 `scaffold.toml` 裡 `[post_create] validate` 所設定的選用指令。
3. 初始化一個 Git 儲存庫。
4. 把這個目錄註冊成本機 tap。

`--agent` 指定起始代理的名稱，預設是儲存庫名稱。名稱由小寫字母、數字和連字號組成，以字母開頭，因此不含 `:`。起始代理寫在 `agents/<name>/default.toml`，它的標籤就是 `<name>`。用這個名稱啟動它：

```bash
octomind run my-agents
```

如果要同時指定輸出目錄和起始代理：

```bash
octomind tap init myorg/review-tools --dir ./review-tools --agent review-tools
```

發布時請使用你自己 GitHub 帳號底下的 tap ID。遠端安裝期望儲存庫名稱是 `octomind-<repo>`；以 `myorg/my-agents` 為例，就是 `myorg/octomind-my-agents`。

### 內建 Tap

預設 tap `muvon/tap` 永遠存在，作為**優先順序最低的備援**。第一次使用時會自動 clone；它不能被新增（`tap muvon/tap` 會被拒絕），也不能移除（`untap muvon/tap` 會被拒絕）。

你的設定中的 `[registry]` 區段會指定內建 tap，以及要使用的版本：

```toml
# In config.toml
[registry]
tap = "muvon/tap"   # built-in tap, in user/repo form
ref = "<branch|tag|commit>"   # revision of the built-in tap to serve
```

這兩個鍵都來自你的設定，Octomind 沒有內建的備援值。設定升級時會從範本寫入它們。用 `octomind tap` 新增的 tap 則跟隨各自的預設分支。

## Tap 優先順序

在清單沒有快取的情況下查找時，優先順序是：

1. 使用者新增的 tap（依新增順序）
2. 內建的預設 tap（`muvon/tap`）

當多個 tap 提供同名代理時，**以列在最前面的 tap 為準**，並輸出一行 debug 層級的記錄（`'…' found in multiple taps — using first match`）。技能查找也是以先找到者優先。清單裡單純的能力參照會先嘗試代理自己的 tap；固定指向的參照和供應商覆寫會進一步限制能力查找，詳見下文。

## Tap 目錄結構

Tap 是一個 Git 儲存庫（或本機目錄），內容如下：

```text
agents/
  namespace/
    default.toml         # Base agent (tag = namespace)
    variant.toml         # Variant (tag = namespace:variant)
    skills/
      skill-name/
        SKILL.md         # Owned skill, applies to the whole namespace
        scripts/         # Executable scripts
        references/      # Documentation files
        assets/          # Static files
deps/
  org/
    tool.sh              # Dependency install script (idempotent)
capabilities/
  capability-name/
    config.toml          # REQUIRED: triggers = [...] (drives auto-activation); optional domains = [...]
    default.toml         # Provider wiring (deps / server_refs / allowed_tools / mcp.servers)
    local.toml           # Alternate provider, selected via [capabilities] override
workflows/
  review.toml            # Public external workflow definition
plugins/
  plugin-name/           # Agent Plugin package discovered from the tap
```

`agents/` 底下的每個目錄是一個**命名空間**。它的 `default.toml` 是該命名空間的**基本代理**，標籤為 `<namespace>`。其他每個 `<variant>.toml` 是一個**變體**，標籤為 `<namespace>:<variant>`。標籤 `<namespace>:default` 就是基本代理，它的標準寫法是 `<namespace>`。命名空間可以只有變體、沒有 `default.toml`。`agents/<namespace>/skills/` 底下的技能屬於該命名空間，詳見[技能](#skills)。

> 使用 tap 時會牽涉到兩種不同的檔案：**磁碟上的 tap 儲存庫**（上面的目錄樹：`agents/`、`deps/`、`capabilities/`、`workflows/` 和 `plugins/`）和**你的 `config.toml`**（`[taps]`、`[capabilities]` 和 `[registry]` 所在的地方）。下面每段 TOML 都會註明屬於哪個檔案。

## 代理清單

代理清單是位於 `agents/<namespace>/default.toml`（基本代理）和 `agents/<namespace>/<variant>.toml`（變體）的 TOML 檔。命名空間和變體名稱都由小寫字母、數字和連字號組成，以字母開頭。`agents/<namespace>/` 底下的符號連結不會被列為代理，但用單純檔名指向同一目錄裡清單的連結（`chief.toml -> default.toml`）是一個**別名**：tap 就是這樣讓舊的代理名稱繼續可用。`<namespace>:chief` 接著會啟動連結背後的代理，以舊名儲存的工作階段會以該代理續接，info 層級的記錄會寫 `` `<tag>` is an alias of `<target>`; using `<target>` ``。標籤自動完成和代理清單不會列出別名。指向自身目錄之外的連結不是別名，而同名的真實清單是獨立的代理，永遠不會被重導。直接放在 `agents/` 下的 `agents/<name>.toml` 檔案是錯誤，訊息會指出它應該放的路徑 `agents/<name>/default.toml`。變體是完整的獨立清單，不從基本代理繼承任何東西。為了被探索到，`# Title:` 和 `# Description:` 標頭註解是必要的，它們會提供給 `tap` 工具做代理比對（也就是向量嵌入的語料）。它們**不會**被 `octomind run` 的 shell 自動完成使用，那裡的標籤完全由檔名推導：

```toml
# agents/developer/default.toml
# Agent: developer
# Title: Developer
# Description: Review source code and explain implementation choices.

[[roles]]
name = "developer"
system = "Review source code and explain implementation choices. Working directory: {{CWD}}."
welcome = ""

[roles.mcp]
server_refs = ["core", "runtime", "orchestration"]
allowed_tools = ["core:*", "runtime:*", "orchestration:*"]
```

角色的 `name` **永遠會由標籤強制注入**：代理名稱會寫進第一個 `[[roles]]` 項目的 `name`，覆蓋你在那裡宣告的任何值。為了可讀性請宣告 `name`，但以檔名標籤為準。清單可以包含任何設定區段：角色、指令、MCP 伺服器等等。

`octomind run <tag>` 啟動該代理。`octomind run developer` 啟動 `agents/developer/default.toml`，`octomind run acme:reviewer` 啟動私有 tap 的 `agents/acme/reviewer.toml`。未知的變體是錯誤，訊息會列出該命名空間擁有的代理。代理的專長是技能，變體是例外，詳見[技能還是變體](#skill-or-variant)。

如果角色需要管理自身設定的工具（`mcp` / `skill` / `capability`），請在 `server_refs` 中加入 `"runtime"`。需要 `tap`、`schedule` 或 `monitor` 就加入 `"orchestration"`。規劃由外掛而不是工具完成，而 `core` 只有在啟用壓縮注意力或治理功能、需要有條件的 `recall` 時才需要。

## 技能還是變體

一個代理涵蓋一整個工作領域，並且自己完成工作。領域內的專長（一套程序、一種格式、一個司法管轄區、一個平台）就是該代理命名空間的技能。這是預設做法，社群 tap `muvon/tap` 就是這樣建構的：34 個基本代理、數百個命名空間擁有的技能，沒有任何變體。

變體（`<namespace>:<variant>`）是例外。它只用在私有 tap，而且只有在技能做不到的時候。依序問下面三個問題來決定：

1. 代理是否只是需要針對某個程序、格式、司法管轄區或平台的額外指示？寫一個技能。
2. 它是否需要在基本代理之上增加工具？寫一個技能，用 frontmatter 裡的 `capabilities:` 帶入。
3. 它是否需要自己的系統提示詞和身分、自己的能力組合（更少或不同的工具）、自己的模型，或自己的安全規則？寫一個變體。

變體是完整的獨立清單，所以它從基本代理複製的每一項內容都必須手動保持同步。

## 技能

每個 tap 技能位於 `agents/<namespace>/skills/<skill>/SKILL.md`。它的所屬命名空間由這個路徑決定，涵蓋基本代理和每個變體。Octomind 會忽略舊版最上層的 tap `skills/` 目錄，以及 tap 技能 frontmatter 裡的任何 `domains:`。請把每個舊技能移到所屬命名空間底下，並刪除該欄位；能力另外的 `domains` 限制不受影響。

規則、工作流程步驟、`OCTOMIND_SKILLS` 和單純名稱的載入，只能在技能所屬的命名空間啟用 tap 技能。手動清單則包含所有已安裝 tap 的命名空間。可以用 `/skill <namespace>/<name>` 或以相同參照呼叫 `skill` 工具，從其他命名空間借用指示，但不會啟用能力或驗證器。需要該專家代理工具的工作，請直接執行或委派給它。詳見[技能](../usage/15-skills.zh-tw.md)。

技能**並不是 tap 專屬**。它們依下列順序解析（先到先贏、依名稱去重）：tap、`<workdir>/.agents/skills/`、`~/.agents/skills/`。接著搜尋 Agent Plugin 的技能，再來是 Besydr 等外掛產生的技能。較晚的來源無法蓋過已經依名稱找到的自訂技能。tap 的所屬規則不影響這些來源。[透過 MCP 的技能](../usage/07-mcp-tools.zh-tw.md#skill--skill-management-from-taps)是另一套機制：`skill` 工具從已連接的伺服器載入它們，而不是從 tap 目錄。

技能可以在 frontmatter 裡宣告 `capabilities: [...]`。完整啟用時會載入它們的伺服器，手動的跨命名空間載入則不會。忘記（forget）一個技能會釋放它持有的伺服器參照，舊的注入內容在下一次壓縮時清除。

### 技能結構

```text
agents/developer/skills/code-review/
  SKILL.md              # Instructions (injected into context)
  validate              # Optional: validation script
  scripts/
    lint.sh             # Executable scripts
    test.sh
  references/
    style-guide.md      # Documentation for AI to read
    patterns.md
  assets/
    config.json         # Static files
```

### 在工作階段中使用技能

MCP `skill` 呼叫使用下面的 JSON 參數。先列出技能，再使用精確的已安裝名稱（這裡是 `code-review`）：

```json
{"action":"list"}
```

```json
{"action":"use","name":"code-review"}
```

```json
{"action":"forget","name":"code-review"}
```

撰寫方法和完整的 `SKILL.md` 範例請參閱[技能](../usage/15-skills.zh-tw.md)。

啟用時，技能指示以及腳本、參考資料、資產的資源目錄會注入脈絡；資源路徑是絕對路徑。

## 清單佔位符

INPUT 和 ENV 佔位符在[解析流程](#from-the-cli)中解析，早於相依腳本和 MCP 初始化。CWD 則在之後算繪提示詞時才解析。任何不希望被替換的字面值，請用雙重大括號跳脫（`{{{{INPUT:KEY}}}}`）。

- **`{{INPUT:KEY}}`**：持久化的值儲存。只向使用者詢問**一次**，然後存到資料根目錄下的 `inputs.toml`，之後每次執行都沿用。用於你只想輸入一次的憑證或 ID。（非互動式解析範圍遇到缺少的值會失敗。在工作階段行程內服務的 tap 執行屬於這個範圍，單獨啟動的 `octomind acp` 行程則不是。無人看管執行前請先填好輸入值。）

- **`{{ENV:KEY}}`**：環境變數。只要 `KEY` 有設定（即使是空字串），就直接使用；否則詢問使用者，把值附加到目前目錄的 `./.env`（下次執行自動載入），並設定到目前行程。

- **`{{CWD}}`**：執行階段的目前工作目錄（由提示詞佔位符層解析，例如角色的 `system` 提示詞裡）。

當代理呼叫 `tap(action="run", prompt=…)` 時，執行環境會從呼叫者能接觸到的代理中挑選目標：

- 具有 `orchestration` 能力的基本代理，可以接觸同一命名空間的變體，不需要任何標頭。
- 基本代理的 `# Uses:` 標頭用來增加可接觸的代理：以逗號分隔的清單，項目可以是 `<namespace>`、`<namespace>:<variant>`，或代表所有其他代理（含變體）的 `*`。帶這個標頭的代理要宣告 `orchestration` 能力。空項目、代理自己的名稱或不存在的代理，會在代理載入時報錯。
- 變體沒有 `# Uses:` 標頭（執行環境不會讀取它），只能接觸自己的副本。
- 不是 tap 代理的呼叫者（例如你本機設定裡的角色）可以接觸所有已安裝代理。

```toml
# agents/assistant/default.toml
# Uses: *
```

在社群 tap 裡，只有 `assistant` 帶有 `# Uses: *`；其他具有 `orchestration` 的代理只列出會接手它部分工作的代理。在 tap 的 checkout 目錄執行 `grep -H '^# Uses:' agents/*/default.toml` 可以看到目前的交接關係。接觸不到其他代理的代理，仍然可以用 `tap` 啟動自己的副本（詳見[在工作階段內](#from-within-a-session--the-tap-orchestration-tool)）。

舉例來說，在清單裡使用儲存的專案標籤和由環境提供的服務網址：

```toml
# agents/service/default.toml
# Title: Service Reviewer
# Description: Review the service identified by your configured project label and URL.
[[roles]]
name = "service"
system = "Project {{INPUT:PROJECT_LABEL}} at {{ENV:SERVICE_URL}}. Working directory: {{CWD}}."
welcome = ""
```

先以互動方式執行一次來回答 `PROJECT_LABEL`。CLI 啟動時會載入既有的 `.env`，而它會覆蓋行程環境變數，所以請讓其中的 `SERVICE_URL` 和你想要的值一致：

```bash
SERVICE_URL=http://127.0.0.1:9000 octomind run service
```

## 相依套件（`[deps]`）

代理清單（和能力供應商檔案）在 `[deps] require` 底下宣告外部工具相依：

```toml
# In an agent manifest or capability provider .toml (in the tap repo)
[deps]
require = ["local/git"]
```

每個項目是一個 `org/tool` 字串，對應到 `<tap_root>/deps/<org>/<tool>.sh` 腳本（例如 `local/git` → `deps/local/git.sh`）。扁平名稱在語法上不會被拒絕，它們直接解析成 `deps/<name>.sh`，只有該檔案存在時才能運作。這些腳本：

- 依序用 `bash` 執行，**每次解析**代理標籤時都執行（不只第一次），所以必須是**冪等的**：工具已經安裝就立刻以 `0` 結束，需要中止時以非零結束。
- 在 `{{INPUT}}`／`{{ENV}}` 佔位符解析**之後**、MCP 初始化**之前**執行。
- 執行時的約定如下：標準輸入為空；標準輸出會被抑制（保留給 Octomind 使用）；標準錯誤會被擷取，並在失敗時放進錯誤訊息回報。結束碼 `0` 代表成功，非零代表中止並回報錯誤。

下面放在 `deps/local/git.sh` 的相依檢查腳本，會在缺少前置條件時清楚地失敗：

```bash
#!/bin/bash
if command -v git >/dev/null 2>&1; then
  exit 0
fi
printf '%s\n' 'Install Git and rerun the agent.' >&2
exit 1
```

## 能力

可以在執行階段探索的能力，需要中繼資料加上至少一個供應商檔案：

```text
capabilities/
  git-tools/
    config.toml      # REQUIRED: triggers = [...]; optional domains = [...]
    default.toml     # default provider wiring
    local.toml       # alternate provider
```

`config.toml` 帶有所有供應商檔案共用的中繼資料：

| 鍵 | 要求 | 行為 |
|-----|-------------|----------|
| `triggers` | 非空陣列 | 用於語意自動啟用的語句；執行階段載入時，缺少或空的 triggers 會被拒絕。 |
| `domains` | 選填的命名空間陣列；空陣列代表通用 | 執行階段啟用要求執行中代理的命名空間在清單中，例如 `developer` 和 `developer:acme` 對應 `developer`。 |

領域限制適用於執行階段的自動啟用、`capability list`／`discover`／`enable`，以及 `OCTOMIND_CAPABILITIES`。代理清單裡靜態的 `capabilities = [...]` 展開則是直接讀取供應商的連接設定，不會套用這項中繼資料限制。每個供應商檔案帶有 `[deps]`、`[roles.mcp]` 參照與工具篩選，以及選用的 `[[mcp.servers]]` 定義。

以 `capabilities/git-tools/config.toml` 為例：

```toml
triggers = ["inspect git history", "check repository changes"]
domains = ["developer"]
```

把能力檔案存在前面建立的 `octomind-my-agents` tap 底下，並保留相依範例裡的 `deps/local/git.sh` 腳本。這些中繼資料鍵由登錄表解析，不是 Octomind 的頂層設定。建立預設供應商：

```toml
# capabilities/git-tools/default.toml
[deps]
require = ["local/git"]
```

這是一個只有相依套件的能力：啟用它會檢查 Git 是否已安裝，但不公開額外的 MCP 工具。供應商也可以綁定既有的已設定伺服器，供靜態清單展開使用：

```toml
# capabilities/runtime-control/default.toml
[roles.mcp]
server_refs = ["runtime"]
allowed_tools = ["runtime:*"]
```

這裡的 `[roles.mcp]` 是清單展開時使用的供應商片段，不是角色宣告。在代理清單裡，請保留帶有明確 `name` 的 `[[roles]]`。要在執行階段啟用能力，片段中必須有具體的 `[[mcp.servers]]` 連接設定或需要安裝的相依套件；只含參照的片段僅供靜態清單展開使用。

### 參照能力

能力參照（代理清單裡的 `capabilities = [...]`、技能 frontmatter 裡的 `capabilities: [...]`、`capability(action="enable", name="git-tools")` 和 `OCTOMIND_CAPABILITIES`）接受同樣的三種寫法：

- `git-tools`：依序搜尋各 tap，以第一個找到的為準（代理清單會先試自己的 tap）。
- `octomind/git-tools`：只在內建的基準 tap 找；如果它沒有提供該能力就失敗。
- `myorg/git-tools`：固定指向第一個擁有者為 `myorg` 的已連接 tap。

當第三方 tap 提供與基準能力同名的能力時，固定指向就很重要：單純名稱會解析到列在最前面的 tap。固定指向能力的 `[deps]` 腳本在它自己的 tap 上執行，而不是參照它的代理所在的 tap。供應商覆寫（見下）和啟用中能力登錄表以單純名稱為鍵，因此 `myorg/git-tools` 和 `git-tools` 載入後是同一個能力。

舉例來說，把你本機 tap 裡先前的 `agents/developer/default.toml` 換成下面的清單。能力參照放在最上層、任何表格標頭之前：

```toml
# agents/developer/default.toml
# Title: Developer
# Description: Review source code after checking that Git is installed.
capabilities = ["myorg/git-tools"]

[[roles]]
name = "developer"
system = "Review source code and explain your findings."
welcome = ""
```

如果要在執行階段啟用，先列出可用能力，再挑一個精確的名稱：

```json
{"action":"list"}
```

```json
{"action":"enable","name":"myorg/git-tools"}
```

在啟動時為 developer 領域的角色要求它：

```bash
OCTOMIND_CAPABILITIES=myorg/git-tools octomind run developer
```

### 供應商覆寫

要選用替代供應商，先建立它的檔案。下面的例子使用同樣的相依檢查：

```toml
# capabilities/git-tools/local.toml
[deps]
require = ["local/git"]
```

然後在 `config/config.toml` 選擇該供應商：

```toml
# In config.toml
[capabilities]
git-tools = "local"
```

這會選用 tap 裡的 `capabilities/git-tools/local.toml`。沒有覆寫時，檔名是 `default.toml`。

## 模型覆寫

在你的設定裡為特定的 tap 代理指定偏好模型：

```toml
# In config.toml
[taps]
"my-agents" = "octohub:auto"
```

鍵是標籤或命名空間。`"acme:reviewer"` 只套用到那個變體；`"acme"` 套用到基本代理和每個沒有自己鍵的變體，而精確標籤優先於命名空間。寫在代理別名下的鍵，優先順序在精確標籤之後、命名空間之前。

這只會替換 `octomind run my-agents` 的主要模型名稱；除非角色覆寫，其他參數沿用 `[model]`。明確的執行階段欄位優先，其次是清單的角色設定，再來是 tap 名稱對應，最後是 `[model]`。

## 使用 Tap 代理

### 從 CLI

依名稱執行 tap 代理：

```bash
octomind run my-agents
```

這裡使用上面建立的起始代理。用下面指令查看這台機器上安裝了哪些標籤：

```bash
octomind complete run
```

不帶參數的 `octomind run` 啟動設定裡的 `default`，也就是 `assistant`。如果你的設定定義了和某個 tap 代理同名的角色，該角色優先於 tap 代理。`octomind acp` 和 `/role` 指令也是如此。`tap(action="run")` 的 `role` 參數只會選擇已安裝或工作階段私有的 tap 角色，不會是本機設定角色。帶 `:` 而沒有任何 tap 提供的標籤是錯誤，訊息會列出該命名空間有哪些代理，或說明該標籤不在任何已安裝的 tap 裡。

如果要定義工作階段私有的專家代理，呼叫 `tap(action="create")`，再執行回傳的角色標籤。除非明確授予，專家代理沒有任何工具。`tap(action="persist")` 會把它存到個人 tap，不需核准提示，`tap(action="unpersist")` 則刪除它，詳見[委派範例](../use-cases/05-multi-agent-delegation.zh-tw.md)。

如果要以唯讀工作階段啟動代理（使用者設定的腳本如防護掛鉤仍會執行，`/run` 和 `/workflow` 會被拒絕），請加上 `--readonly`，詳見[唯讀工作階段](../usage/05-sessions.zh-tw.md#read-only-sessions)。

當名稱解析到 tap 代理時，Octomind 會執行完整的解析流程：

1. **取得**符合的代理清單（先到先贏；本機有快取，詳見[清單快取](#manifest-caching)）

2. **展開能力**：清單裡宣告的任何 `capabilities = [...]` 會解析並合併進來（見[參照能力](#referencing-capabilities)）。如果某項能力的連接設定參照了未設定或值為空的 `{{ENV:KEY}}`，系統會把該能力連同它的相依套件和伺服器一起略過（與自動啟用套用的限制相同），因此代理會在沒有那個工具的情況下啟動，而不會向你詢問金鑰。

3. **解析佔位符**：替換 `{{INPUT:KEY}}`（詢問一次並快取）和 `{{ENV:KEY}}`（環境值，包括明確的空字串，或詢問後寫入 `.env` 作為備援）（見[清單佔位符](#manifest-placeholders)）

4. **執行相依腳本**：任何 `[deps] require = [...]` 腳本在 MCP 初始化之前執行（見[相依套件](#dependencies-deps)）

5. **注入標籤**作為角色名稱（代理名稱成為角色的 `name`）
6. **合併**清單到設定，並啟動工作階段

如果清單需要缺少的值，解析時可能在工作階段開始前於標準錯誤上詢問。在自動化 ACP 代理和 tap 執行之前請先備妥憑證，不要指望它們的標準輸入能用來互動輸入憑證。

### 在工作階段內：`tap` 編排工具

在執行中的工作階段裡，模型可以用 `orchestration` 內建伺服器的 `tap` 工具把任務交給另一個代理。執行環境會把提示詞比對到某個代理。模型也可以用 `role`（代理名稱）指定。代理可以用這種方式啟動自己的副本（`role` 設成自己的名稱，或在它接觸不到其他代理時省略 `role`），`readonly: true` 會啟動唯讀副本。

被啟動的代理知道自己是向另一個代理回報，因為 octomind 在它的系統提示詞加上 `<delegated_run>` 區段。執行中沒有人能回答它，所以它不提問：對任務說明採取最合理的解讀、完成工作，並陳述它做的假設。保留給使用者明確同意的步驟（刪除、部署、傳送、發布、付款）除非任務說明指名那個確切步驟，否則不會執行，最後訊息會回報。最後訊息以結果開頭。因此任務說明只需帶上任務、證據和驗收檢查，不需要寫「不要提問」或「請回傳完整結果」這類字句。管線輸入和 JSONL 執行（包括工作流程步驟）在 `<autonomy>` 區段中得到相同規則。

下面是各自獨立 MCP 呼叫的 JSON 參數物件：

```json
{"action": "run", "prompt": "Summarize the project instructions", "workdir": "/tmp"}
```

```json
{"action": "list"}
```

請把示意的 ID 換成 `run` 回傳的實際 `id`：

```json
{"action": "stop", "session": "tap-my-agents-red-door"}
```

執行停止或完成後，可以在同一個父工作階段內續接它：

```json
{"action": "run", "session": "tap-my-agents-red-door", "prompt": "Summarize your conclusions"}
```

`model` 可以選擇性地覆寫子代理的模型而不改變角色。省略時，新執行使用設定的模型，續接的執行保留儲存的模型。

`effort` 可以選擇性地覆寫子代理的推理強度（`none`、`low`、`medium`、`high`、`xhigh` 或 `max`）。省略時，新執行使用角色設定的強度，續接的執行保留啟動時的強度。

`workdir` 預設是父工作階段的目錄。續接會重用原本的角色和工作目錄，並拒絕已經在執行中的工作。工作由父工作階段追蹤，因此 `list` 是執行清單，不是已安裝角色目錄。

如果要在目前工作階段中啟用符合某個意圖的能力，使用另一個 `capability` 動作：

```json
{"action": "capability", "prompt": "Search the codebase for authentication handlers"}
```

每次 `run` 回傳一個形如 `tap-<role-with-dashes>-<word>-<word>` 的執行 ID（例如 `my-agents` 的 `tap-my-agents-red-door`）。沒有兩次執行會得到相同的兩個單字，相鄰的執行也不共用任何一個單字。用這個 ID 來 `stop` 執行或續接它（在之後的 `run` 以 `session` 傳回）。

沒有指定 `role` 時，`run` 會先[拿任務說明做比對](../usage/07-mcp-tools.zh-tw.md#agent-matching)：先比對可接觸代理的標頭，再以標頭和所屬技能中繼資料的混合比對整個目錄。只有可接觸的代理能獲選。外掛的判斷無法覆寫評分器。如果兩輪都沒有符合項目，`run` 不啟動任何東西，並回傳以 `No agent was matched to this task.` 開頭的錯誤，附上最接近的可接觸標頭。明確指定可接觸的 `role` 會略過比對。比對需要本機向量嵌入模型。執行一律在背景進行，回覆會在下一回合以使用者訊息送達。完整結構請參閱 [MCP 工具的 `tap`](../usage/07-mcp-tools.zh-tw.md#tap-tool-run-agents-from-taps)。

## 常見問題

| 症狀 | 要檢查什麼 |
|---------|---------------|
| GitHub clone 失敗 | Tap `user/repo` 對應 `user/octomind-repo`；請確認該儲存庫和你的 Git 憑證。 |
| 本機修改沒有出現 | 符號連結是即時的，但新鮮的清單快取優先。檢查該標籤的快取檔案。 |
| 已移除 tap 的代理仍能解析 | 移除 tap 不會刪除快取的清單。 |
| 探索時中繼資料出錯 | 在第一個 TOML 表格之前加上非空的 `# Title:` 和 `# Description:` 標頭註解。 |
| 背景執行在初始化前卡住等待 | 在使用 ACP 前以互動方式預先填好 INPUT 值和 ENV 值。 |
| 某項能力無法使用 | 檢查所選供應商檔案、確切名稱或前綴，以及執行階段的領域限制。 |
| 模型覆寫似乎被忽略 | 角色明確的模型名稱和執行階段覆寫優先於 `[taps]`。 |

如果要做短效的快取實驗，在 `config/config.toml` 使用：

```toml
[registry]
cache_ttl_hours = 0
```

背景重新整理之前，仍然會先回傳既有的檔案。如果要強制同步讀取某個本機修改過的清單，只刪除它的快取副本：

```bash
# macOS/Linux default; set OCTOMIND_DATA_DIR here if you use another data root.
rm -f "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}"/agents/developer.*.toml
octomind run developer
```

## 儲存位置

以下路徑都相對於資料根目錄：有設定 `OCTOMIND_DATA_DIR` 就用它，否則 macOS/Linux 是 `~/.local/share/octomind`，Windows 是 `%LOCALAPPDATA%/octomind`。Tap 註冊資料存在 `taps.toml`；`config/config.toml` 裡的 `[taps]` 存放的是模型覆寫，不是登錄來源清單。Tap 存放在 `taps/`。名為 `user/repo` 的 tap 位於 `taps/<user>/octomind-<repo>/`：第一段路徑是使用者名稱，每個儲存庫目錄都加上 `octomind-` 前綴：

```text
taps/
  myorg/
    octomind-my-agents/   # git clone or symlink (tap myorg/my-agents)
  muvon/
    octomind-tap/         # built-in default (muvon/tap)
```

GitHub tap 從 `github.com/<user>/octomind-<repo>` clone（注意儲存庫名稱的 `octomind-` 前綴），在完整載入 tap 時同步，最多每 15 分鐘一次，新版 octomind 第一次執行時則立即同步。熱路徑的探索使用本機已有的 tap 資料、不做同步。本機 tap 是即時的符號連結，但代理解析仍使用下面說明的另一套清單快取。預設的 `muvon/tap` 在第一次使用時自動 clone。

GitHub tap 的 clone 是唯讀鏡像：每次同步會重設到上游預設分支（內建 tap 則重設到 `[registry] ref`），丟棄其中的本機修改、本機提交和新檔案。如果內建 tap 同步失敗，Octomind 在標準錯誤印一行（`Could not update tap …; the previous checkout is still in use`），下次啟動再試。要自訂代理，請使用本機 tap，或推送到 tap 的儲存庫。

同步在背景執行。如果 clone 裡還沒有某個代理名稱，會等待本次執行啟動的同步最多 30 秒，然後再查一次，所以上次同步之後發布的代理第一次就能解析到。

### 清單快取

取得的代理清單與 tap 儲存庫分開快取在：

```text
agents/<tag>.<source>.toml
```

變體標籤的 `:` 寫成 `_`，所以 `acme:reviewer` 快取為 `agents/acme_reviewer.<source>.toml`。`<source>` 是清單來自的 tap；內建 tap 還包含 `[registry] ref`，除字母、數字、`-` 和 `.` 以外的字元寫成 `_`。從另一個 tap 或 ref 快取的清單是不同的檔案，因此變更 `[registry] tap` 或 `ref` 絕不會提供舊的清單。

快取存活時間由你設定裡的 `[registry] cache_ttl_hours` 控制（預設 `24`）：

```toml
# In config.toml
[registry]
cache_ttl_hours = 24
```

當快取清單**新鮮**時直接使用。**過期但存在**時立即回傳快取副本並在背景重新整理，因此修改可能要到過期且背景重新整理成功後才看得到。變更 tap 優先順序或移除 tap 不會讓這個以標籤為鍵的快取失效。沒有快取時，清單會同步從 tap 取得（以先找到者為準）並寫入快取。

持久化的 `{{INPUT:KEY}}` 答案和快取一起存放在資料根目錄下的 `inputs.toml`。

> 接受 `<name>@version` 標籤（`@version` 部分會被解析），但目前沒有使用，版本鎖定尚未強制執行。

## 另請參閱

- [Tap 管理](../../src/agent/taps.rs)、[鷹架](../../src/agent/tap_scaffold.rs)與[清單解析](../../src/agent/resolver.rs)。

- [登錄表與能力解析](../../src/agent/registry.rs)、[輸入值替換](../../src/agent/inputs.rs)、[相依腳本](../../src/agent/deps.rs)與 [tap 工具](../../src/mcp/orchestration/tap.rs)。

- [MCP 工具](../usage/07-mcp-tools.zh-tw.md)：tap、runtime 和代理工具的參數。
- [技能](../usage/15-skills.zh-tw.md)：技能的撰寫和啟用規則。
- [工作流程](../usage/09-workflows.zh-tw.md)：tap 工作流程檔案與 CLI 執行。
- [設定參考](../reference/03-config-reference.zh-tw.md)：角色和模型設定。
- [ACP 通訊協定](02-acp-protocol.zh-tw.md)：tap 執行所使用的通訊協定，可以在工作階段行程內或透過子行程的 stdio。