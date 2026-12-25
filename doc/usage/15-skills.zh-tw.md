# 代理技能：自動啟用的技能和驗證器

你可以用技能把可重複使用的指示和輔助資源載入 Octomind 代理的工作階段，並搭配啟用規則和選用的驗證器。本指南說明如何使用技能，以及如何撰寫技能的中繼資料。

## 開始使用

在專案根目錄建立一個專案技能，然後開啟新的工作階段，讓自動啟用池納入它：

```bash
mkdir -p .agents/skills/project-review
cat > .agents/skills/project-review/SKILL.md <<'EOF'
---
name: project-review
description: Review project changes with explicit evidence and validation limits.
domains: developer
rules:
  - content(review)
---
Report each finding with its file path, the observed behavior, and the smallest correction.
Separate source inspection from checks you actually ran. Do not claim a test passed without its result.
EOF
octomind run developer
```

你可以手動啟用它，或送出一個新的請求，例如 `Review the current changes and report concrete findings.`（請審查目前的變更，並回報具體的發現）：

```text
/skill
/skill project-review
```

再輸入一次 `/skill project-review` 就會把它關閉。這個專案技能的 `domains:` 和 `rules:` 不會限制手動啟用。要載入另一個代理的 tap 技能指示，請使用限定形式的 `namespace/name` 參照。

## 技能如何運作

技能是一個包含 `SKILL.md` 檔案的目錄，這個檔案由 frontmatter 中繼資料和指示內文組成。技能啟用時，它的指示內文會注入工作階段脈絡，讓 AI 取得特定領域的知識。

> 第一次接觸 tap？技能大多透過 tap 散布。在任何 tap 技能可以使用之前，你要先新增 tap，做法請參閱 [Tap 系統](../integration/04-tap-system.zh-tw.md)（例如用 `octomind tap myorg/my-skills ./my-skills` 註冊本機 tap）。

### 技能的位置

對於不帶命名空間的名稱，Octomind 依下列順序探索技能；frontmatter 的 `name` 重複時，以**先找到的為準**：

1. **Tap**（優先順序最高）：目前工作階段命名空間的 `<tap>/agents/<namespace>/skills/<name>/SKILL.md`
2. **專案通用目錄**：`<workdir>/.agents/skills/<name>/SKILL.md`
3. **全域通用目錄**：`~/.agents/skills/<name>/SKILL.md`
4. **代理外掛**：已探索到的外掛根目錄底下的技能（`plugins/<plugin>/skills/<name>/SKILL.md`）
5. **外掛註冊的技能**：例如 Besydr 外掛根據過往工作階段產生的技能；優先順序永遠最低

Octomind 啟動時，會把 `~/.config/agents/skills/` 裡還留著的技能移到 `~/.agents/skills/`。如果目的地已經有同名的技能，該技能會留在舊資料夾，並記錄這個衝突。

要讓代理具備專長，請新增技能，而不是新的代理；變體是例外（見[技能或變體](../integration/04-tap-system.zh-tw.md#技能還是變體)）。命名空間就是 tap 裡的 `agents/<namespace>/` 目錄。它的基本代理標籤是 `<namespace>`，變體的標籤是 `<namespace>:<variant>`；請參閱 [Tap 系統](../integration/04-tap-system.zh-tw.md#tap-目錄結構)。手動清單會列出所有已安裝代理命名空間的 tap 技能。目前命名空間的技能用單純的名稱，其他命名空間的技能用 `namespace/name`。跨命名空間載入只會注入指示，不會啟用技能的能力、不開放附帶的資源，也不執行它的驗證器。如果任務需要該技能的工具，請執行擁有它的代理，或委派給該代理。切換命名空間時，跨命名空間載入的技能會被清除。系統不會搜尋舊式的頂層 `<tap>/skills/` 目錄；請把那些技能移到所屬的命名空間底下，並移除 `domains:`。

放在任一通用目錄裡的技能包，不需要 tap 就能使用。外掛技能支援列出，以及手動或透過環境變數載入，但自動啟用目前只查找 tap、通用目錄和外掛註冊的技能。[透過 MCP 提供的技能](07-mcp-tools.zh-tw.md#skill管理-tap-裡的技能)由 `skill` 工具另外探索，載入前需要互動式核准。tap 的命名空間所有權不適用於本機、外掛或 MCP 技能。

## 設定

隨附範本提供這個必要的 `[skills]` 區段。除了 `activation_advice` 以外，每個欄位都是必填的。請直接編輯既有的區段，不要用部分片段取代你的設定：

```toml
[skills]
auto_activation = true       # enable/disable auto-activation via declarative rules
activation_advice = true     # suggest relevant skills when none activated and the model can use the skill tool
auto_validation = false      # enable/disable auto-validation via validate scripts (default: false)
activation_timeout = 3       # reserved (rules are in-process, no timeout needed)
validation_timeout = 60      # seconds per script; 0 uses a one-hour timeout
max_retries = 3              # per-skill failure cap; 0 disables the cap
```

## 啟用技能

**1. 環境變數**：在工作階段開始時預先載入技能：
```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

**2. 自動啟用**：frontmatter 裡宣告的 `rules:` 會比對專案和訊息的脈絡（例如專案裡有 `Cargo.toml`，而且使用者提到 Rust）。tap 技能的規則範圍由它所在的擁有者目錄限定在該命名空間。專案或全域技能則需要有相符的 `domains:` 項目或 `"*"`，才會加入自動啟用池。由使用者輸入觸發的自動啟用會略過已經啟用的技能；執行環境的能力意圖路徑也可以評估技能規則。

**3. 手動**：透過 `/skill` 指令或 `skill` MCP 工具：
```text
/skill project-review
```

如果是由 AI 使用的 `skill` MCP 工具，手動啟用時傳入下面的引數物件：

```json
{"action":"use","name":"project-review"}
```

**4. 工作流程步驟**：在 `role = "developer"` 的步驟上設定 `skills = ["spec-authoring"]`，即可預先載入該命名空間的 tap 技能。工作流程步驟不能載入其他命名空間的 tap 技能。

### 技能的目錄結構

```text
<name>/
  SKILL.md      # Required: metadata (frontmatter) + instructions (body)
  validate      # Optional: validation script (exit 0 = valid, stderr = error)
  scripts/      # Optional: executable scripts the skill references
  references/   # Optional: supplementary documentation
  assets/       # Optional: templates, config files, resources
```

技能啟用時，`scripts/`、`references/` 和 `assets/` 底下的直接檔案（不含更深層子目錄裡的檔案）會連同絕對路徑，列在附加於注入技能區塊後方的 `## Skill Resources` 區段，讓 AI 需要時可以用 `shell` 或 `view` 開啟。

## SKILL.md 格式

### Frontmatter

下面的範例適用於專案或全域 `.agents/skills/` 目錄底下的技能。tap 技能請省略 `domains:`。

```yaml
---
name: project-rust
description: "Rust conventions, idiomatic patterns, and cargo tooling. Auto-activates in Rust projects."
license: Apache-2.0
compatibility: "Requires cargo and rustc."
domains: developer
allowed-tools: shell text_edit
rules:
  - file(Cargo.toml)
  - content(rust)
  - content(rust) file(Cargo.toml)
---
```

Octomind 的解析器只讀取以下這些鍵：`name`、`description`、`compatibility`、`license`、`allowed-tools`、`capabilities`、`domains` 和 `rules`。其他任何鍵（包括 AgentSkills 規格的 `title`）都會被默默忽略，加了也沒有作用。技能只有在 **`name` 和 `description` 都存在**時才會載入；缺少任何一個，整個技能就會被略過。

| 欄位 | 必填 | 說明 |
|-------|----------|-------------|
| `name` | 是 | 慣例上使用小寫、以連字號分隔的名稱，作為技能的識別名稱。要能依名稱啟用，它必須和目錄名稱相同（`use`、`forget` 和自動啟用會查找 `skills/<name>/`，並確認 frontmatter 的 `name` 相符）。tap 技能也要相符，才會出現在 `/skill` 和 `skill` 的清單裡。 |
| `description` | 是 | 技能的用途和使用時機。 |
| `capabilities` | 否 | 技能啟用時要自動載入的能力。以空白分隔，或寫成 `["git", "memory"]`。 |
| `domains` | 否 | 專案或全域技能自動啟用的命名空間，也就是去掉 `:<variant>` 之後的代理標籤。tap 技能會忽略這個欄位，以擁有者目錄為準。 |
| `allowed-tools` | 否 | 以空白分隔的預期工具名稱，並不是權限授予。MCP `skill` 的 list 和 use 結果會警告缺少的工具；斜線指令的清單不會顯示這項相容性警告。 |
| `license` | 否 | 授權名稱（例如 `Apache-2.0`）。 |
| `compatibility` | 否 | 以自由文字描述的環境需求（MCP 技能清單會顯示）。 |
| `rules` | 否 | 宣告式啟用規則。每個 `- ` 行是一個 OR 群組；同一行內以空白分隔的檢查是 AND 關係。空白表示沒有任何宣告式比對。 |

這個解析器是一個逐行讀取 frontmatter 的小型程式，不是一般用途的 YAML 載入器。中繼資料請寫在同一行；`domains` 和 `capabilities` 使用以空白分隔的值或行內陣列。避免在值後面加行內註解：`domains: developer # review` 會多出額外的網域詞。未知的鍵會被忽略；名稱和說明的長度以及命名慣例都不會驗證。

### 內文

frontmatter 之後的內文就是指示，如上面完整的 `project-review` 範例。動作要寫得具體，較長的輔助材料放在 `references/`，讓代理需要時再讀。

## 宣告式啟用規則

SKILL.md frontmatter 裡的 `rules:` 欄位定義技能在什麼情況下自動啟用。每當有一則意圖足夠明確的新使用者訊息（見下面的[啟用門檻](#啟用門檻)），規則就會在行程內評估，不會啟動任何腳本。

### 邏輯

- 每個 `- ` 行是一個 **OR 群組**：只要**任一**群組相符，技能就啟用。
- 同一行內以空白分隔的檢查是 **AND** 關係：**全部**相符，這個群組才算啟用。
- `rules:` 空白或省略表示沒有宣告式比對。

```yaml
rules:
  - content(rust) file(Cargo.toml)
  - content(cargo) bin(cargo)
```

### 檢查類型

| 檢查 | 語法 | 說明 |
|-------|--------|-------------|
| `file` | `file(pattern)` | 工作目錄中存在指定的檔案或符合 glob 的檔案。例如 `file(Cargo.toml)`、`file(*.go)` |
| `content` | `content(word)` | 以詞界、不分大小寫的方式比對使用者訊息。例如 `content(rust)` 符合 "rust"，但不符合 "thrust" |
| `grep` | `grep(pattern)` 或 `grep(pattern, glob)` | 搜尋工作目錄裡檔案的內容（遵守 .gitignore）。含有 `/` 的 glob 比對從工作目錄起算的路徑，不含的則比對檔案名稱。例如 `grep(fn main)`、`grep(fn main, *.rs)`、`grep(fn main, src/**/*.rs)` |
| `env` | `env(VAR)` 或 `env(VAR=val)` | 環境變數已設定且非空，或等於指定的值。例如 `env(CI)`、`env(CI=true)` |
| `match` | `match(regex)` | 以正規表示式比對使用者訊息的內容。例如 `match(\brust\b)` |
| `bin` | `bin(name)` | 依照該平台的查找規則，可以在 PATH 上找到這個執行檔。例如 `bin(cargo)`、`bin(node)` |
| `session` | `session(pattern)` | 以不分大小寫的子字串比對目前工作階段名稱。例如 `session(octomind)` 符合 "260421-octomind-a1b2" |
| `workdir` | `workdir(pattern)` | 以不分大小寫的子字串比對工作目錄路徑。例如 `workdir(rust)` 符合 "/home/dev/rust-project" |
| `semantic` | `semantic(phrase)` 或 `semantic(phrase, threshold)` | 以本機嵌入模型（透過 `muvon/octomind-embed`）計算 `phrase` 和使用者訊息的 cosine 相似度。當 cosine ≥ 門檻（預設 `0.68`）時觸發。例如 `semantic(deploying to production)`，只要算出的分數達到門檻，換個說法的訊息也能比對到 |

### 評估依據

- **`file`**、**`grep`**、**`workdir`**：依專案工作目錄評估。
- **`content`**、**`match`**、**`semantic`**：依使用者訊息的文字評估。
- **`env`**：依環境變數評估。
- **`bin`**：依系統 PATH 評估。
- **`session`**：依目前工作階段名稱評估。
- 已經啟用的技能會略過。

### 啟用門檻

自動啟用會略過某些訊息，以免隨口一個字就啟動你不需要的 MCP 伺服器：

- **意圖門檻**：使用者訊息（去除 XML 之後）必須有**至少 8 個非空白字元**。像 `try`、`ok`、`do it` 或 `fix bug` 這類簡短回應，永遠不會觸發任何技能（或能力）的自動啟用。
- **移除 XML 區塊**：在做任何 `content`、`match` 或 `semantic` 評估之前，會先從訊息中移除 `<tag>...</tag>` 區塊（注入的 `<skill>` 內容、`<validation>` 回饋、貼上的記錄、系統標籤），讓注入的脈絡無法造成誤判。
- **語意結果接近時棄權**：如果所有相符的規則群組都含有 `semantic(...)` 檢查，這個技能的 cosine 必須比啟用池中次佳的語意候選高出 **0.05**；如果兩個技能分數幾乎相同，**兩個都不會**啟用。只要有一個相符的群組不含語意檢查，就不受這個差距門檻限制；但在語意群組裡加上 `file(...)` 並不能繞過它。嵌入模型還沒準備好時，`semantic` 檢查的結果是 `false`。

### 網域範圍

專案和全域技能用 `domains:` 限制哪些命名空間會評估它們的規則：

```yaml
domains: developer devops
```

- 比對的是角色標籤的命名空間：`developer` 和 `developer:acme` 都符合 `domains: developer`。`domains: "*"` 符合任何命名空間。
- 省略 `domains:` 會讓專案或全域技能不加入自動啟用池，但仍可手動啟用或明確預先載入。
- tap 技能的自動啟用和預先載入範圍由 `agents/<namespace>/skills/` 的位置決定。tap 技能裡的 `domains:` 欄位不會改變這個範圍。限定形式的跨命名空間參照只用於手動載入。

## 環境變數：OCTOMIND_SKILLS

這個變數用來在工作階段開始時預先載入技能。它的值是以逗號分隔的完整技能名稱：

```bash
export OCTOMIND_SKILLS=project-review
octomind run developer
```

- 技能在啟動時載入，並標記為由環境載入；成功的 `/done` 壓縮會省略它們注入的區塊，自動壓縮則會保留啟用中技能的區塊
- 由環境載入的技能不會評估宣告式規則
- 請使用單純的名稱。tap 技能只有目前命名空間的才符合資格。專案、全域和其他非 tap 來源維持一般的查找優先順序。
- 未知的技能名稱會顯示警告並略過
- `OCTOMIND_SKILLS` 不做別名、子字串、glob 或語意查找
- 已經啟用的技能不會重複注入

## 驗證腳本

技能可以在自己的目錄放一個選用的可執行腳本 `validate`（tap 技能的路徑是 `<tap>/agents/<namespace>/skills/<name>/validate`），用來檢查助理的回應。自動驗證目前只搜尋 tap 目錄：通用目錄或外掛裡的驗證器不會經由這條路徑執行，手動跨命名空間載入也不會登記驗證器。要使用它，請啟用 `[skills].auto_validation`。

**執行規約：**

- 只在最後一則助理訊息上執行（回合結束時）
- 在 Unix 上腳本必須是可執行檔；Windows 透過 Git Bash 執行腳本
- `argv[1]` = `"assistant"`（永遠如此，因為腳本收到的是助理的回應）
- `stdin` = 助理訊息的內容
- 在專案工作目錄中執行
- **exit 0** = 輸出有效（同時會重設該技能的重試計數）
- **失敗**（重試並把回饋交給 LLM）的條件是**結束代碼非零，而且擷取到的輸出非空**。擷取的輸出是 stderr；stderr 為空時改用 stdout。如果腳本以非零代碼結束，卻沒有任何 stderr 或 stdout 輸出，就**不會有回饋**，重試計數**也不會**增加。所以不要只寫一個沒有訊息的 `exit 1`，就期望模型會被修正。

舉例來說，把前面的 `project-review` 技能複製到本機 tap 的 `developer` 命名空間，再加上下面的驗證器。它會檢查回應是否說明了自己的驗證限制，失敗時給出可以據以修改的回饋：

```bash
mkdir -p my-skills/agents/developer/skills/project-review
sed '/^domains:/d' .agents/skills/project-review/SKILL.md > my-skills/agents/developer/skills/project-review/SKILL.md
cat > my-skills/agents/developer/skills/project-review/validate <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
if grep -qi 'validation' ; then
  exit 0
fi
printf '%s\n' 'Include a validation statement saying what you inspected or ran.' >&2
exit 1
EOF
chmod +x my-skills/agents/developer/skills/project-review/validate
octomind tap myorg/my-skills ./my-skills
```

在既有的設定中啟用驗證，然後開啟新的工作階段：

```toml
[skills]
auto_validation = true
```

```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

模型會多得到一個回合來修正問題。重試次數以 `[skills]` 設定中的 `max_retries` 為上限。

## 能力自動載入

技能可以宣告已安裝 tap 提供的能力名稱，例如：

```yaml
capabilities: git memory
```

啟用時會依序進行以下步驟：

1. 從 tap 解析指定名稱的能力和所選的供應商檔案。
2. 缺少必要環境變數的能力會被略過，但技能內文仍然啟用。
3. 如果某個能力提供的是指令而不是伺服器，就像 `capability enable` 一樣執行它的安裝腳本。如果安裝失敗，技能會在沒有該能力的情況下啟用，結果中會說明這一點。
4. 啟用背後的伺服器，只開放各能力允許的工具，並記錄由這個技能載入的伺服器，以便之後釋放。兩個能力共用一台伺服器時，會保留已開放的工具，再加上下一個能力允許的工具。
5. 對於角色已經在執行的伺服器，技能啟用期間會讓能力授予的工具可以使用，即使角色自己的工具清單把它們隱藏起來。如果角色清單授予的是明確的 `server:tool` 組合，則不會增加任何工具。

忘記（forget）一個技能時，系統會遞減這些伺服器的參照計數，並移除它在角色伺服器上授予的工具，但其他啟用中的能力或技能仍有授予的工具除外。當最後一個被追蹤的參照釋放時，共用伺服器才會停用或移除。這套機制和能力工具直接模式的 LRU 是分開的，也不執行它的網域門檻。外掛技能也可以載入外掛的 `mcp.json` 伺服器。

如果 `memory` 或 `codesearch` 能力已安裝，而且有下列供應商檔案，可以在設定中覆寫供應商：

```toml
[capabilities]
memory = "octobrain"
codesearch = "octocode"
```

能力的中繼資料、語意路由、限定 tap 的參照和 `OCTOMIND_CAPABILITIES`，請參閱[token 效率](16-token-efficiency.zh-tw.md)。

## /skill 指令

在工作階段中以互動方式列出或切換技能：

| 指令 | 效果 |
|---------|--------|
| `/skill` | 先列出啟用中的技能，其餘依字母排序；每頁 15 個 |
| `/skill 2` | 顯示第二頁（如果有） |
| `/skill *review*` | 以不分大小寫的 `*` 樣式篩選名稱和說明 |
| `/skill *review* 2` | 顯示篩選結果的第二頁 |
| `/skill project-review` | 切換名稱完全相符的技能 |
| `/skill developer/spec-authoring` | 在 `developer` 之外的命名空間切換該 tap 技能的指示 |

```text
/skill
/skill *review*
/skill *review* 2
/skill project-review
```

在 `/skill ` 之後按 Tab，會建議單純名稱和限定形式的 tap 參照。

### `skill` MCP 工具

供 AI 使用的 `skill` 工具提供三個動作：`list`、`use` 和 `forget`。`list` 動作接受選用的 `pattern`（以子字串篩選名稱和說明）、`offset` 和 `limit`（預設 `20`）參數來分頁。把下列其中一個引數物件傳給 `skill` 工具：

```json
{"action":"list","pattern":"review","offset":0,"limit":20}
```

```json
{"action":"forget","name":"project-review"}
```

## 撰寫檢查清單

Octomind 沒有隨附 lint 工具。撰寫技能時，請手動確認以下幾點：

- `SKILL.md` 的 frontmatter 有效，而且包含 `name` 和 `description`（缺少任何一個，技能都會被默默丟棄）。
- frontmatter 的 `name` 和技能的目錄名稱相同（`use`、`forget` 和自動啟用都需要這一點）。
- 如果附帶 `validate` 腳本，請設為可執行（`chmod +x`）；不可執行的腳本在回合結束時會啟動失敗。
- 要讓 `validate` 腳本能修正模型，它必須以非零代碼結束，**而且**寫入 stderr 或 stdout；沒有任何輸出的 `exit 1` 不會產生回饋。

## 常見問題

**為什麼我的規則沒有啟用技能？** 確認技能放在支援自動啟用的位置，而且名稱和目錄名稱相同。如果是 tap 技能，檢查 `agents/<namespace>/skills/` 是否符合工作階段的命名空間。如果是專案或全域技能，檢查 `domains:` 是否包含該命名空間或 `*`。新增技能後請重新啟動，並送出一則至少有 8 個非空白字元的請求。你也可以用 `/skill project-review` 單獨測試手動載入。

**為什麼驗證沒有執行？** 驗證預設是停用的，而且執行器只搜尋 tap。在 Unix 上請檢查執行權限位元。在目前的實作中，`validation_timeout = 0` 表示一小時，而不是無限等待。逾時和啟動錯誤只記錄在 debug 層級，不會產生給模型的修正回饋。

```text
/loglevel debug
/skill
Review the current changes and include a validation statement.
/loglevel info
```

**為什麼啟用後缺少工具？** `allowed-tools` 不會安裝工具，也不會授權工具。能力載入可能失敗，或因缺少必要環境變數而被略過，但技能內文仍然會啟用。請檢查供 AI 使用的 `skill` list 和 use 結果，以及你已安裝的能力設定。

## 原始碼參考

| 介面 | 原始碼 |
|---------|--------|
| 中繼資料、探索和工具動作 | [src/mcp/runtime/skill.rs](../../src/mcp/runtime/skill.rs) |
| 啟用、環境載入和驗證器 | [src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) |
| 斜線指令 | [src/session/chat/session/commands/skill.rs](../../src/session/chat/session/commands/skill.rs) |
| 預設值和設定 | [config-templates/default.toml](../../config-templates/default.toml)、[src/config/mod.rs](../../src/config/mod.rs) |
| 壓縮邊界 | [src/session/chat/conversation_compression/mod.rs](../../src/session/chat/conversation_compression/mod.rs) |

## 另請參閱

- [Tap 系統](../integration/04-tap-system.zh-tw.md)
- [MCP 工具](07-mcp-tools.zh-tw.md)
- [跨工作階段學習](13-learning.zh-tw.md)
- [token 效率](16-token-efficiency.zh-tw.md)
- [設定參考](../reference/03-config-reference.zh-tw.md)
