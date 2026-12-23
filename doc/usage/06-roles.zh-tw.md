# AI 代理的角色與工具權限

你可以透過設定角色，選擇 AI 代理要使用的系統提示詞、模型設定和工具授權，並檢查工具實際生效的權限。本指南適合想建立本機角色，或想檢視 tap 代理實際權限的使用者。

## 角色如何運作

每個工作階段都以某一個角色執行。角色決定下列事項：

- **系統提示詞**：給 AI 的指示
- **MCP 伺服器存取**：可以使用哪些工具伺服器
- **工具權限**：可以使用哪些特定工具
- **模型設定檔**：選用的 `[roles.model]` 覆寫設定，未指定的部分沿用 `[model]`

> **角色與 tap 代理的差別。** **角色**是你設定檔中的一般 `[[roles]]` 項目，用它的名稱來指定（例如 `helper`）。**tap 代理**則是發布在 tap（代理登錄庫）中的現成清單（manifest），同樣用名稱來指定（例如 `developer`）。如果你的設定裡沒有同名的角色，Octomind 會透過登錄庫解析這個名稱，抓取清單並合併到你的設定之上。當設定中的角色和 tap 代理同名時，設定中的角色優先。tap 代理的標籤可以是 `<namespace>`（某個命名空間的基礎代理，例如 `developer`），或 `<namespace>:<variant>`（私有 tap 提供的變體，例如 `acme:reviewer`；專長則是技能，請見[技能或變體](../integration/04-tap-system.zh-tw.md#skill-or-variant)）。詳情請參閱 [Tap 系統](../integration/04-tap-system.zh-tw.md)。

## 內建的設定角色與 tap 代理

先了解開箱即用時實際有哪些東西，會很有幫助。預設設定附有三個一般角色，而預設 tap（`muvon/tap`，對應到 GitHub 儲存庫 `github.com/muvon/octomind-tap`）則提供可以用名稱指定的 tap 代理：

| 種類 | 識別名稱 | 說明 |
|------|------------|------------|
| 設定角色 | `task_refiner` | 用來精煉查詢，沒有明確參照任何伺服器 |
| 設定角色 | `task_researcher` | 研究輔助角色，當 `filesystem` 可以解析時，會明確授予 `view` |
| 設定角色 | `reduce` | 用來摘要與精簡內容，沒有明確參照任何伺服器 |
| Tap 代理 | `assistant` | 設定中的 `default`；提示詞和工具來自它解析出的清單 |
| Tap 代理 | `developer` | 開發代理範例；提示詞和工具來自它解析出的清單 |

```bash
octomind run                       # The config default, the tap agent assistant
octomind run developer             # Tap agent developer
octomind run task_refiner          # Plain config role
```

tap 代理不能用萬用字元選取，你必須傳入確切的代理名稱。啟動之後，請檢視實際開放的工具：

```text
/role
/mcp list
```

## 定義自訂角色

把下面這個完整的角色項目寫進 `roles.toml`，放在產生的 `config.toml` 旁邊。請使用帶有 `name` 的 `[[roles]]`，不要使用以角色命名的表格。名稱要選一個不重複的一般名稱；名稱衝突時的處理方式請見[角色優先順序](#role-priority)。

```toml
[[roles]]
name = "helper"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Working in {{CWD}} (Role: {{ROLE}})"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

```bash
octomind config --validate
octomind run helper
```

### 角色欄位

`name`、`system` 和 `welcome` 用來定義角色。`[roles.model]` 是選用的；其中省略的欄位都沿用 `[model]` 的值。

| 欄位 | 型別 | 必填 | 說明 |
|-------|------|----------|-------------|
| `name` | string | 是 | 角色的識別名稱 |
| `system` | string | 是 | 系統提示詞（支援[範本變數](../reference/04-environment-variables.zh-tw.md#template-variables)） |
| `welcome` | string | 是 | 工作階段開始時顯示的歡迎訊息 |
| `model` | table | 否 | 部分模型設定檔；省略的欄位沿用 `[model]` |
| `mcp` | table | 否 | 如果有寫，要同時包含 `server_refs` 和 `allowed_tools`；如果沒寫，兩者一開始都是空的 |

`[roles.model]` 接受主要 `[model]` 表格中的每一個欄位。

**模型解析的優先順序。** 當多個來源都設定了模型時，實際使用的模型依下列順序決定（越前面越優先）：

```text
runtime override  >  role model profile  >  tap name mapping  >  [model]
```

角色的 `[roles.model]` 可以覆寫完整設定檔中的任意一部分欄位。缺少的欄位會沿著上面的順序往下繼承；如果整個區塊都省略，就原封不動使用繼承來的設定檔。模型選擇的完整說明請參閱[供應商](04-providers.zh-tw.md)。

如果要在工作階段之外執行多個步驟，請參閱[工作流程](09-workflows.zh-tw.md)。

## 工具權限

### 伺服器參照

`server_refs` 列出明確授予的伺服器。舉例來說，可以把 `helper` 角色的 MCP 表格換成：

```toml
[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

`server_refs` 留空會移除明確的授權，但 `auto_bind` 完全相符的伺服器仍然會加入這個角色。此外，即使角色沒有參照任何伺服器，互動式 CLI 工作階段也會取得 `orchestration` 的 `schedule` 和 `monitor`。互動模式附加的這些工具本身並不會授予 `tap`。

如果 `server_refs` 的某個項目指向全域登錄庫中不存在的伺服器，它會**在沒有任何提示的情況下被丟棄**（只會產生一筆偵錯記錄：`referenced by role but not found in global registry`）。請參閱下面關於 `filesystem` 的說明。

### 允許的工具

`allowed_tools` 用來控制明確參照的伺服器中有哪些工具可用。下面這個替代表格只使用預設範本中已宣告的伺服器：

```toml
[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = [
  "core:*",              # recall, when attention or governance is enabled
  "orchestration:*",     # tap, schedule, monitor
  "runtime:mcp",         # only mcp from runtime (schedule belongs to orchestration)
]
```

四個內建伺服器和它們的工具群組，請參閱[設定](03-configuration.zh-tw.md#mcp-servers)。

預設的伺服器登錄庫並沒有宣告 `filesystem`。在使用下面的範例之前，請先透過外部 MCP 設定或 tap 的能力（capability）提供它。工具名稱由該外部伺服器的結構描述決定，所以選擇篩選條件之前請先查看：

```text
/mcp list
/mcp full
```

**樣式語法：**

- `"server:*"`：某個伺服器的所有工具
- `"server:prefix_*"`：在伺服器內做前綴比對（例如 `filesystem:sh*` 會符合 `shell`）
- `"server:tool_name"`：一個特定的工具
- `"tool_name"`（沒有冒號）：為了向後相容而保留的寫法，會在**所有**參照的伺服器中比對這個工具名稱
- 空陣列 `[]`：不做角色層級的篩選；每個已註冊伺服器自己的 `tools` 篩選仍然有效

如果角色的允許清單不是空的，但某個明確參照的伺服器沒有任何樣式比對到，該伺服器就會被丟棄。角色的篩選條件會取代該伺服器的 `tools` 篩選，因此即使登錄庫中的項目設了比較嚴格的篩選，`server:*` 還是會開放它的所有工具。

### 實際生效的權限

合併角色設定時，沒有全域的允許清單可以作為備援。如果你寫了 `[roles.mcp]`，請兩個欄位都指定：

```toml
[roles.mcp]
server_refs = []
allowed_tools = []
```

工具授權並不是作業系統層級的沙箱。互動模式的 `monitor` 可以執行指令；runtime 工具和自動啟用的能力也可能加入新工具。另外，當工作階段有 MCP 伺服器時，`.agents/tools/` 底下的專案執行檔也會加入，不受角色允許清單限制。啟用能力或變更角色之後，請用 `/mcp list` 檢查。

如果要停用能力的自動啟用，請編輯下面這個根層的鍵，並放在所有表格標頭之前：

```toml
auto_capabilities = false
```

這不會移除互動式工作階段的工具，也不會移除專案本機工具。runtime 提供的工具請參閱 [MCP 工具](07-mcp-tools.zh-tw.md)。

## 自動綁定伺服器

MCP 伺服器可以自動附加到特定角色上。舉例來說，把下面內容存成設定目錄中的 `mcp-core.toml`，就能取代原有的 `core` 伺服器定義，並把它綁定到指定名稱的代理：

```toml
[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`auto_bind` 以**完全相符**的字串比對角色名稱。

被綁定的伺服器即使沒有明確列出，也會自動加入角色的 `server_refs`。另外還有容易忽略的一點：

- 對於新加入的伺服器參照，如果角色使用**受限**的 `allowed_tools`（非空清單），auto-bind 也會把 `"<server>:*"` 附加到 `allowed_tools`，讓後續使用這些設定的部分和新加入的伺服器保持一致。
- 如果 `allowed_tools` 是**空的**（不設限），就不需要做任何修補，因為被綁定伺服器提供的一切本來就允許使用。

如果某個明確參照的伺服器被角色篩選排除了，auto-bind 可以把它加回來。伺服器自己的 `tools` 篩選仍然會套用在自動綁定的定義上。查看結果的方式如下：

```bash
octomind run developer
```

```text
/mcp list
```

## 角色範例

把下面這些項目加進 `roles.toml`。這些範例假設你已經註冊了一個提供 `view` 和 `text_edit` 的 `filesystem` 伺服器；請依照[外部伺服器設定](03-configuration.zh-tw.md#mcp-servers)，用這個伺服器名稱和你已安裝的執行檔完成設定。範例示範的是伺服器授權，並不是完整的沙箱。

### 完整的開發者權限

```toml
[[roles]]
name = "developer"
system = """
You are an expert software developer.
Working directory: {{CWD}}
Git status: {{GIT_STATUS}}
"""
welcome = "Developer role ready in {{CWD}}"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

### 只授予 view 的分析師

```toml
[[roles]]
name = "analyst"
system = "You analyze code and provide insights. Do not modify files."
welcome = "Analyst role ready."

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view"]
```

### 文件撰寫者

```toml
[[roles]]
name = "docs"
system = "You write clear documentation."
welcome = "Docs role ready."

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view", "filesystem:text_edit"]
```

## 使用自訂角色

加入範例並設定好檔案系統伺服器之後，就可以用本機名稱啟動各個角色：

```bash
octomind run developer
octomind run analyst
octomind run docs
```

`docs` 範例需要 OpenAI 的憑證。隨附的設定中沒有一般的 `developer` 角色；上面的範例建立了它，而本機角色會優先於同名的 tap 代理。如果沒有這個角色，`octomind run developer` 啟動的是 tap 代理 `developer`。

### 在工作階段中切換角色

下面這些不含冒號的名稱，明確指向上面範例中的本機 `[[roles]]` 項目：

```text
/role
/role analyst
```

`/role` 切換成功後，會重建系統提示詞、重新初始化 MCP、套用新角色解析出的模型設定檔，並把角色儲存到工作階段中。全域設定維持不變。套用設定檔可能會蓋掉你先前用 `/model` 或 `/effort` 做的選擇；如有需要，請在切換之後重新執行這些指令。

### 角色優先順序

這裡有兩種不同的情況，請不要混淆：

1. **清單和設定之間的名稱衝突。** 如果 tap 清單中某個 `[[roles]]` 項目的 `name`，和你基礎設定中已定義的角色重複，**以基礎（設定）角色為準**，清單中的同名角色會被略過（合併清單時依名稱去除重複，以基礎設定為準）。
2. **和 tap 代理同名的本機角色優先。** 這時 `octomind run developer` 啟動的是你本機的 `developer` 角色，而不是 tap 代理。如果兩個都要用，請幫本機角色取一個沒有任何 tap 代理使用的名稱。

> **不認得的一般角色名稱會被拒絕。** 使用者輸入的不含冒號的名稱，會在建立工作階段或用 `/role` 切換之前先驗證，除非它是 `developer` 這類 tap 代理的名稱（同名的本機角色仍然優先）。如果含有 `:` 的標籤沒有任何 tap 提供，就會失敗，錯誤訊息會列出該命名空間現有的變體，或說明沒有任何已安裝的 tap 擁有它。本機角色名稱請務必拼寫正確。

## 疑難排解

**為什麼少了某個工具？** 請確認提供它的伺服器已經註冊、已被參照或自動綁定，而且該工具符合允許清單。接著檢查連線狀態和結構描述：

```text
/mcp health
/mcp full
```

**為什麼 `server_refs` 是空的，卻還是有工具？** 請檢查 auto-bind、互動模式附加的 `schedule`／`monitor`、自動啟用的能力，以及專案本機工具。明確授權是空的，並不代表整個執行階段的工具就只有這些。

**為什麼修改角色之後，舊的設定不見了？** 合併多個設定檔時，同名的角色只會保留最後一個完整項目。所以請在該項目中重寫所有必填欄位；合併 tap 清單時則相反，會保留基礎設定中的項目。修改之後請驗證：

```bash
octomind config --validate
```

## 另請參閱

- [設定](03-configuration.zh-tw.md)
- [AI 供應商](04-providers.zh-tw.md)
- [工作階段](05-sessions.zh-tw.md)
- [MCP 工具](07-mcp-tools.zh-tw.md)
- [Tap 系統](../integration/04-tap-system.zh-tw.md)