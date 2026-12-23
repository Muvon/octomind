# 遷移指南：升級 Octomind 與它的設定

當你要升級現有的 Octomind 安裝，或是要把手寫的設定移植到目前的設定結構描述（第 32 版）時，請使用本指南。內容涵蓋模型和工具設定的變更，以及升級後無法載入時的復原方法。

## 備份與升級

載入設定時，可能在任何指令處理程式執行之前就先升級所選的檔案，即使是 `config --show` 和 `config --validate` 也一樣。所以請先把整個設定目錄備份起來，讓同層的其他檔案也包含在內。在 Linux/macOS 上，使用標準設定位置時：

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
cp -R "$migration_config_dir" "${migration_config_dir}.before-upgrade"
octomind config --upgrade
octomind config --validate
```

如果 `.before-upgrade` 已經存在，請換一個沒用過的備份目的地。已註冊的遷移鏈會把舊檔案升級到結構描述 `35`；沒有版本號的檔案會視為 `0`。它會在以原子方式取代所選檔案之前先建立備份，並印出備份路徑。它只會轉換自己的遷移步驟所負責的欄位，所以版本號升級了，並不代表一份舊設定已經具備目前所有必填欄位。

不要手動修改 `version` 來強迫執行或略過某次遷移。對已經是最新版本的檔案，`--upgrade` 不會做任何修復。

### 設定檔位置

| 設定 | 選取的對象 |
|---|---|
| Linux/macOS 上的預設值 | `~/.local/share/octomind/config/config.toml` |
| Windows 上的預設值 | 本機 AppData 的 `octomind\config\config.toml` |
| `OCTOMIND_DATA_DIR` | 設定、工作階段、憑證、記錄和其他持久狀態所在的資料根目錄 |
| `OCTOMIND_CONFIG_PATH` | 要載入並自動升級的設定檔；它的上層目錄提供同層的 TOML 檔案 |

系統不會去搜尋舊的設定位置。如果要遷移存放在別處的檔案，請指定它的完整路徑。舉例來說，如果你的舊檔案是 `~/.config/octomind/config.toml`：

```bash
cp -R "$HOME/.config/octomind" "$HOME/.config/octomind.before-upgrade"
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

這次啟動會先自動升級所選檔案，再驗證合併後的設定。明確執行 `config --upgrade` 時，即使 `OCTOMIND_CONFIG_PATH` 指向另一個檔案，目標仍然是 `<data-root>/config/config.toml`；如果使用自訂路徑，請改用上面的驗證指令。使用者層級的 `.env` 仍然位於 `<data-root>/config/` 底下。

### 拆分單一的大型設定檔

載入器會先合併 `config.toml`，接著按字母順序合併其他 `*.toml` 檔案，最後才按字母順序合併 `mcp-*.toml` 檔案。表格會遞迴合併；`[[roles]]` 和 `[[mcp.servers]]` 這類陣列裡同名的項目，會整個被最後一個項目取代。像 `server_refs` 這樣的純量陣列則是整個換掉。

備份請放在那個目錄之外，或使用不是 `.toml` 的副檔名。可以把完整的伺服器項目移到同層的 `mcp-servers.toml`，例如：

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []
```

這會取代先前任何名為 `runtime` 的項目。版本化的升級鏈只針對所選的設定檔執行，不會處理每一個同層檔案，所以也請檢查覆蓋用的檔案裡有沒有舊的鍵、重複的角色和舊的伺服器類型。

## 模型設定段落與供應商格式

第 `12` 版把原本位於根層的模型字串和扁平的生成設定移進 `[model]`。下面這個完整範例保留了明確指定的供應商與模型：

```toml
[model]
name = "openrouter:anthropic/claude-sonnet-4-6"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

所有模型名稱都必須採用 `provider:model` 格式。Octomind 本身為兩種用途發出請求：主要對話和壓縮；角色可以覆寫主要設定段落：

| 設定段落 | 用途與繼承方式 |
|---|---|
| `[model]` | 必填且完整的主要基準設定 |
| `[roles.model]` | 該角色主要請求的部分覆寫；省略的欄位沿用主要設定 |
| `[compression.model]` | 壓縮決策與摘要；省略的欄位沿用主要設定 |

第 `12` 版的遷移會把 `[compression.decision]` 改名為 `[compression.model]`，把其中的 `model` 鍵改名為 `name`。原本巢狀放在 `[supervisor.model]` 裡的監督器模型設定，在第 32 版隨著監督器一起移除了，詳見[第 32 版參考](#version-32-supervisor-moved-to-a-plugin)。遷移後的壓縮區塊會從範本補上缺少的參數；如果你原本希望它跟著主要設定的變動，請檢查這些明確寫出的值。

如果想沿用主要設定、只覆寫壓縮模型的名稱，請把現有區塊換成：

```toml
[compression.model]
name = "octohub:auto"
```

Tap 的對應關係和工作流程步驟裡的 `model` 欄位仍然是字串，而不是設定表格。設定檔裡覆寫 tap 模型的寫法如下：

```toml
[taps]
"developer" = "octohub:auto"
```

隨附的主要和壓縮設定段落都使用 `octohub:auto`。遷移並不要求你把刻意選擇的模型換成這個預設值。預設值的認證方式是：

```bash
octomind login
```

各供應商所需的憑證，請參閱[供應商](../usage/04-providers.zh-tw.md)。

### API 金鑰只能來自環境

供應商憑證是從環境讀取的。把憑證移到環境之後，請移除帶有 `api_key` 的舊供應商區塊。`octomind login` 會把 `OCTOHUB_API_KEY` 存在使用者層級的 `.env` 裡；`config --api-key` 只會回報不支援把金鑰寫進設定檔。如果要用其他供應商，請換上該供應商核發的金鑰：

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

專案的 `.env` 值會覆蓋使用者層級的 `.env` 值，而後者又覆蓋行程的環境變數。如果舊金鑰一直生效，請看[常見問題](01-common-issues.zh-tw.md#key-not-found)。

## 角色設定

把舊式的具名角色表格換成完整的 `[[roles]]` 項目。以一個使用內建伺服器的本機角色為例：

```toml
[[roles]]
name = "developer"
system = "You are the project developer. Work in {{CWD}}."
welcome = ""

[roles.model]
name = "openrouter:anthropic/claude-sonnet-4-6"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*"]
```

| 舊設定 | 目前的做法 |
|---|---|
| 像 `[developer]` 這樣的具名表格 | 改用含 `name`、`system`、`welcome` 的 `[[roles]]` |
| 角色的 `enabled` | 移除它；只要定義了角色就能選用 |
| 角色的 `enable_layers` 或 `workflow` | 移除它；多步驟的編排請改用外部的工作流程 CLI |
| 扁平的角色模型設定 | 把支援覆寫的項目放進 `[roles.model]` |
| MCP 的 `enabled` | 用 `[roles.mcp].server_refs` 選擇伺服器，再用 `allowed_tools` 授予工具 |

啟動上面那個本機角色：

```bash
octomind run developer
```

在範本裡，根層的 `default` 是 `assistant`，當 `run`、`acp` 或 `server` 沒有收到標籤時就會套用它。如果想讓剛定義的本機角色成為預設值，請把下面這行寫在任何表格標頭之前：

```toml
default = "developer"
```

## MCP 設定

請用明確的伺服器項目，取代舊的 `[mcp].enabled` 或 `providers` 清單：

```toml
[mcp]
allowed_tools = []

[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
```

每個伺服器都有自己的類型、逾時時間和工具清單。靜態伺服器要透過 `server_refs` 或完全相符的 `auto_bind` 來選取。角色的 `allowed_tools` 如果是空的，表示不套用允許清單過濾；清單非空時，則需要有相符的授權。

### 執行階段命名空間的調整

目前的內建工具分散在三個伺服器上：

| 伺服器 | 目前的工具 |
|---|---|
| `core` | `recall`，只有在啟用壓縮注意力機制或其治理功能時才會公告 |
| `runtime` | `mcp`、`skill`、`capability` |
| `orchestration` | `tap`、`schedule`、`monitor` |

並沒有 `plan` 這個 MCP 工具。計畫是由外掛設定的，`/plan` 只負責顯示它。如果你的設定是手寫的，請補上缺少的伺服器區塊；範本裡已經包含這些：

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []

[[mcp.servers]]
name = "orchestration"
type = "builtin"
timeout_seconds = 30
tools = []
```

上面的本機角色範例已經授權這些伺服器。不需要的伺服器，請移除它們的參照和授權。如果要委派工作，請明確授予 `orchestration:tap`。設定第 36 版移除了內建的 ACP 包裝層，自訂的 `[[agents]]` 項目需要手動遷移成 tap 角色。請在新的工作階段裡檢查工具：

```text
/mcp list
/plan
```

### 檔案系統是外部的，行程型伺服器使用 `stdio`

`filesystem` 並不是內建伺服器。預設設定裡沒有它的伺服器項目，要由 tap 或 capability 設定提供外部伺服器。角色光是在 `server_refs` 裡列出它，並不會建立這個伺服器。

如果你的設定把 `filesystem` 宣告成 `type = "builtin"`，當你選用的 tap 已經提供這個伺服器時，就刪掉那個區塊。如果伺服器設定是你自己維護的，而且已經安裝 `octofs`，請改成下面這樣：

```toml
[[mcp.servers]]
name = "filesystem"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`auto_bind` 裡要寫完全相符的角色名稱；如果是上面的本機角色，就改成 `["developer"]`。當角色的允許清單非空時，自動綁定的伺服器也會取得萬用字元授權。

TOML 裡的伺服器類型是 `"stdio"`，絕不是 `"stdin"`。升級鏈不會改寫伺服器類型，也不會取代內建的檔案系統宣告。靜態角色的接線方式請參閱[常見問題](01-common-issues.zh-tw.md#tool-not-found)。

## 指令設定

使用者自己呼叫的指令要放在 `[[commands]]` 裡。下面是隨附的 `reduce` 項目；如果有過時的項目，請直接取代，而不是再新增一個同名的：

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

`[[layers]]` 已經不存在了。請刪除舊項目，否則 `octomind config --validate` 會回報未知的鍵並以狀態碼 1 結束。`command` 會選擇一個 ACP 行程和角色；模型、系統提示詞和 MCP 設定都屬於那個角色。範本已經包含上面用到的 `reduce` 角色。

| 欄位 | 要求 |
|---|---|
| `name`、`description`、`command` | 必填字串 |
| `input_mode`、`output_mode`、`output_role` | 必填；在這個例子裡，整段歷史會被助理輸出取代 |
| `workdir` | 選填；預設為 `"."` |

請移除舊的 `builtin`、`enabled`、`enable_tools`、`model` 和 `max_tokens` 欄位。在工作階段裡用下面的方式執行這個指令：

```text
/run reduce
```

### 工作流程設定的遷移

主設定裡的 `[[workflows]]` 和角色的 `workflow` 欄位，都不是目前的工作流程結構。請依照[工作流程](../usage/09-workflows.zh-tw.md)，把舊的工作流程定義移植成獨立檔案。你可以在 shell 裡用 `octomind workflow <file.toml>` 執行檔案，或在工作階段裡用 `/workflow <name> <input>` 執行 tap 工作流程。當你把獨立檔案存成專案裡的 `workflow.toml` 之後：

```bash
octomind workflow workflow.toml --dry-run
printf '%s\n' 'Review the project and summarize the findings.' | octomind workflow workflow.toml --format jsonl
```

`--dry-run` 只驗證定義並印出計畫，不會執行任何步驟。實際執行需要非空的標準輸入；`--format jsonl` 會在標準輸出提供各步驟結果和彙總費用。工作流程檔案請放在設定目錄之外，因為目錄裡的每個 `.toml` 都會被當成設定。

## CLI 與工作階段指令

`octomind run` 接受一個選填的標籤，而不是訊息參數。要移植一次性的呼叫方式，請把提示詞透過管線送入：

```bash
printf '%s\n' 'Explain this project.' | octomind run --format plain
```

| 介面 | 目前的行為 |
|---|---|
| `/save` | 不支援；工作階段會自動儲存，包括正常離開 CLI 時 |
| `/skill` | 列出技能；數字選擇分頁，`*` 用來篩選，完整名稱則切換啟用狀態 |
| `/plan` | 唯讀顯示外掛設定的計畫；沒有外掛就沒有計畫 |
| `/done` | 在明確的任務邊界強制執行壓縮 |
| `/help` | 顯示工作階段指令清單 |

用來探索和檢視：

```text
/help
/skill
/skill 2
/skill *review*
/plan
```

如果要切換某個技能，請把 `NAME` 換成 `/skill` 回傳的完整名稱：

```text
/skill NAME
```

完整的指令介面請參閱[工作階段指令](../reference/02-session-commands.zh-tw.md)。

## 常見的升級問題

### 為什麼在 `--upgrade` 執行之前驗證就失敗了？

CLI 在分派指令之前就會載入並驗證設定，所以無效的 TOML 或不相容的同層檔案都可能讓它停在這一步。請修正錯誤訊息裡指出的檔案，把必填欄位和[範本](../../config-templates/default.toml)對照，然後重試：

```bash
octomind config --validate
```

已經標記為 `35` 的檔案不會再次遷移。請不要調低版本號來修補缺少的欄位，而是把缺少的欄位從範本補到正確的表格裡。特別要注意，壓縮的純量鍵必須放在巢狀的 `[compression.attention]` 或 `[compression.model]` 標頭之前。

### 為什麼角色或伺服器的設定不見了？

後面同名的陣列項目會整個取代前面的項目。請檢查所有同層的 `.toml` 檔案（尤其是 `mcp-*.toml`），並讓最後生效的角色或伺服器項目保持完整。然後檢查實際載入的設定，並開一個新的工作階段：

```bash
octomind config --show
octomind run
```

```text
/mcp full
```

### 要怎麼復原先前的設定？

使用升級前複製的目錄。在 Linux/macOS 上，先停止可能會儲存設定的工作階段，再把升級後的目錄移開，並把備份複製回原處（請選一個沒用過的 `.after-upgrade` 目的地）：

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
mv "$migration_config_dir" "${migration_config_dir}.after-upgrade"
cp -R "${migration_config_dir}.before-upgrade" "$migration_config_dir"
```

如果是自訂位置，請改用你當初備份的那個目錄。用目前的執行檔去啟動復原的舊設定，它會再次被升級。版本比執行檔支援的結構描述更新的設定會被拒絕；這時請使用相容的執行檔或對應的備份，而不是改版本號。

## 壓縮與監督器遷移參考

下面是已註冊的遷移鏈所實作的轉換；對受支援的舊版主要設定，你不需要手動套用：

| 目標版本 | 轉換內容 |
|---|---|
| `3` | 在缺少時加入 `compression.analysis_findings_max_tokens` 和注意力設定 |
| `4` | 把 `compression.pressure_levels` 換成 `threshold` |
| `5` | 加入缺少的監督器 gate 與 plan 設定 |
| `6` | 移除過時的壓縮提示設定 |
| `7` | 移除過時的監督器裁判、委派 gate、偵測器參數，以及 gate/plan 的預算設定 |
| `8` | 移除 `compression.decision.ignore_cost` |
| `9` | 加入 `supervisor.condense.adaptive`（範本預設為 `false`） |
| `10` | 移除學習的 `backend`、`store` 和 `retrieve`；監督器學習改用檔案 |
| `11` | 加入 `supervisor.learning.evolution.enabled`（範本預設為 `false`） |
| `12` | 把模型設定段落改為巢狀結構，並移除監督器各子系統獨立的模型設定 |
| `18` | 加入 `supervisor.learning.evolution` 的影子控制門檻（`min_samples`、`noise_margin`、`cost_allowance`、`cost_per_gain`、`max_trial_uses`） |
| `14`–`17`、`19` | 已停用的評估表插入步驟；既有的舊值由第 22 版轉換 |
| `20` | 加入時間校準段落 |
| `21` | 加入選用的事後檢討（hindsight）段落 |
| `22` | 把評估路由移到 `[decision]`；將六個舊的監督器開關以 OR 合併成 `decision.supervisor` |
| `27` | 加入選用的建議（advise）段落 |
| `32` | 移除 `[supervisor]` 和 `[decision]`，把 `max_identical_rounds` 移到根層，加入 Besydr 外掛項目；詳見下文 |
| `35` | 把已停用的社群 tap 標籤改寫為目前的代理（例如 `content:editor` 改為 `writer`），範圍包括 `default`、`[taps]` 的鍵、外掛的 `roles` 和 MCP 的 `auto_bind`，涵蓋 `config.toml` 及旁邊的其他 `.toml` 檔案；其他標籤（包括像 `acme:reviewer` 這類私有 tap 的變體）維持原樣。每改寫一個標籤就印出一行。它也會移除和舊範本隨附版本完全相同的本機 `assistant` 角色（改過的角色會保留，並提示它會蓋過 tap 代理），並從範本加入 `registry.tap` 和 `registry.ref` |

第 `22` 版會保留舊的模型、recall、技能、capability 和壓縮的值與註解。原本的授權器、condense、distill、plan、gate 和 evolution 開關合併成單一的 `supervisor` 旗標：只要任何一個開關是 true，就啟用符合條件的監督器決策和演化評分。缺少的必填旗標會從範本取得；如果值的格式錯誤，或新舊表格互相衝突，升級會在寫入任何內容之前中止。在單一檔案、目錄覆寫或代理清單這些邊界上，未遷移的舊表格會被拒絕。`decision.model` 空白或缺少時會停用路由；五個布林值仍然都是必填，未知的 decision 鍵會被拒絕。

第 `4` 版會保留既有的門檻值；如果沒有，就採用舊的壓力等級門檻中最低的一個；連舊門檻都沒有時，使用範本值。

隨附的壓縮觸發值是 `120000` 個 token。如果要恢復目前的壓縮設定，請在既有的表格裡更新這個鍵。下面只是一個片段，不是完整的設定：

```toml
[compression]
threshold = 120000
```

### 第 32 版：監督器移到外掛

第 32 版之前，octomind 內建了一個監督器，負責完成度檢查、工具授權、從工作階段學到的經驗、精簡冗長的工具輸出、計畫管理，以及自動產生技能和規則。這些程式碼已經從 octomind 移除了，改由另一個獨立的程式 [Besydr](https://besydr.com/docs) 以外掛形式完成這些工作。升級到第 32 版時，會對 `config.toml` 做下面這些事：

| 變更 | 說明 |
|---|---|
| 移除 `[supervisor]`、所有 `[supervisor.*]` 表格和 `[decision]` | Octomind 不再讀取它們。 |
| 被移除的表格會保存下來 | 包含註解在內原封不動地寫到設定目錄下、`config.toml` 旁邊的 `besydr-carry/supervisor.toml`。Besydr 第一次執行時會讀取這個檔案一次，把設定接手寫進自己的設定檔。只有當舊設定裡有這兩個表格中的其中一個時，才會寫出這個檔案。升級過程中會印出包含該路徑的訊息。 |
| `max_identical_rounds` 移到根層 | 保留 `supervisor.max_identical_rounds` 的值；重複的工具回合仍然由 octomind 自己停止。 |
| 新增一個名為 `besydr` 的 `plugins` 項目 | 除非已經列有同名外掛。如果你原本設定 `supervisor.enabled = false`，這個項目會帶有 `enabled = false`。 |

Besydr 在第一次使用時自行安裝：當找不到 `besydr` 程式時，octomind 會從項目裡指定的已簽署版本下載它，之後不會自動更新。Octomind 先前學到的經驗，會在 Besydr 第一次執行時匯入。`/learning` 指令現在由外掛提供，原本隱藏的 `octomind distill` 指令已經移除。`octomind evaluate` 指令也移除了。Octomind 本身沒有評估模型，判斷由 Besydr 回答。

如果你想讓 octomind 維持單純的代理迴圈，就在 `besydr` 項目上設定 `enabled = false`，或直接刪除它；詳見[外掛](../usage/14-supervisor.zh-tw.md)和[設定參考](../reference/03-config-reference.zh-tw.md#plugins)。

## 另請參閱

- [常見問題](01-common-issues.zh-tw.md)：憑證、MCP、工作階段和傳輸的疑難排解
- [設定](../usage/03-configuration.zh-tw.md)：設定檔結構與合併規則
- [設定參考](../reference/03-config-reference.zh-tw.md)：目前的欄位和預設值
- [MCP 工具](../usage/07-mcp-tools.zh-tw.md)：設定伺服器和工具存取權
- [工作流程](../usage/09-workflows.zh-tw.md)：獨立的工作流程定義