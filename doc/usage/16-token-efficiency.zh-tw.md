# Token 效率：降低 LLM 的 token 用量與成本

本指南說明如何降低 LLM 的 token 用量：靠隨需啟用的能力讓工具結構描述保持精簡，並檢查你的工作階段實際送出了哪些脈絡。內容涵蓋執行階段啟用、工具淘汰（再次卸載工具），以及這些機制的限制。

## 開始使用

先用一個帶有執行階段工具的角色啟動，查看它目前提供的工具範圍，再要求你需要的能力：

```bash
octomind run developer
```

```text
/mcp full
Use the capability tool to list the database tools available to this role.
```

能力（capability）是已安裝的 tap 提供的工具組合。少載入一些非必要的組合，可以減少工具結構描述佔用的脈絡；能省多少要看實際的結構描述內容。角色的靜態伺服器不在執行階段淘汰的範圍內。

## 設定啟用方式

下面這些是根層設定；請把它們放在現有設定檔裡任何 TOML 表格之前：

```toml
auto_capabilities = true
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
```

| 設定 | 隨附預設值 | 用途 |
|---------|----------------:|-----|
| `auto_capabilities` | `true` | 在送出請求前，把使用者剛提出的意圖和能力的觸發語句做比對 |
| `mcp_response_tokens_threshold` | `20000` | 限制單一工具結果佔用的脈絡 |
| `max_session_tokens_threshold` | `300000` | 設定的工作階段脈絡上限，同時也受模型容量限制 |

歷史壓縮請參閱[壓縮](08-compression.zh-tw.md)。過大的工具結果是由 Besydr 外掛精簡，而不是由 Octomind 處理；詳見 [Besydr 外掛](14-supervisor.zh-tw.md)和 [Besydr 的運作機制](https://besydr.com/docs/mechanics)。淘汰能力並不會縮短先前的對話文字。

### 能力的組成

每一項能力由兩種檔案組成：

- **`config.toml`**：能力層級的中繼資料，所有供應商共用。裡面有**必填**的 `triggers = [...]` 陣列（驅動自動啟用和 `discover` 的語句），以及**選填**的 `domains = [...]` 陣列（可以載入它的命名空間；命名空間就是代理標籤去掉 `:<variant>` 之後的部分）。如果缺少 `config.toml`，或它沒有非空的字串 `triggers` 陣列，這項能力就無法解析。
- **`<provider>.toml`**：特定供應商的 MCP 連接設定，包括 `[[mcp.servers]]`、`server_refs`、`allowed_tools` 和 `[deps]`。供應商名稱來自 `[capabilities]` 設定對應表（`<name> = "<provider>"`），預設是字面上的 `default`，所以備用的檔案就是 `default.toml`。

觸發語句寫在 `config.toml` 裡，絕不寫在供應商檔案中。舉例來說，在你自己的本機 tap 裡建立 `project-tools/capabilities/project-read/config.toml`。先建立它的目錄：

```bash
mkdir -p project-tools/capabilities/project-read
```

```toml
triggers = ["read project files", "inspect repository contents", "find the source file"]
domains = ["developer"]
```

如果 PATH 上有已安裝的 `octofs` 執行檔，`project-tools/capabilities/project-read/default.toml` 可以寫成：

```toml
[roles.mcp]
server_refs = ["project-files"]
allowed_tools = ["project-files:view"]

[[mcp.servers]]
name = "project-files"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
```

這裡的 `[roles.mcp]` 是能力供應商檔案的結構，並不是在你的使用者設定裡宣告角色。把包含這些檔案的 tap 目錄註冊好，再開一個新的工作階段：

```bash
octomind tap myorg/project-tools ./project-tools
octomind run developer
```

具名參照可以是單純名稱（`project-read`）、固定指向基準 tap（`octomind/memory-read`），或固定指向某個已連接 tap 的組織（`myorg/project-read`）。以該組織最先連接的 tap 為準。`[capabilities]` 裡的供應商覆寫要使用單純名稱，即使參照本身是固定指向的也一樣。如果要明確選擇範例裡的 `default.toml` 供應商：

```toml
[capabilities]
project-read = "default"
```

## `capability` 工具

這是內建的 `runtime` MCP 工具。`runtime` 伺服器提供 `mcp`、`skill` 和 `capability`；`orchestration` 提供 `tap`、`schedule` 和 `monitor`；`core` 則在特定條件下公開 `recall`。規劃並不是一個工具，它由外掛掌管（詳見 [Besydr 外掛](14-supervisor.zh-tw.md)）。

| 動作 | 說明 |
|--------|-------------|
| `list` | 顯示目前領域中所有已安裝的能力，啟用中的會加上標記。 |
| `discover` | 語意搜尋：`intent="read project files"` 會依觸發語句的相似度為能力評分，捨棄餘弦值在 0.2 雜訊底線以下（含）的結果，最多回傳前 5 項。 |
| `enable` | 註冊並連接某項能力的 MCP 伺服器。工具會在之後的模型請求裡可用。 |
| `disable` | 移除執行階段的啟用狀態以及它貢獻的工具；共用和靜態伺服器仍然保持啟用。 |

每次呼叫 `capability` MCP 工具只傳一個參數物件。下面啟用和停用的例子使用前面建立的本機能力 `project-read`：

```json
{"action":"list"}
```

```json
{"action":"discover","intent":"read the project source files"}
```

```json
{"action":"enable","name":"project-read"}
```

```json
{"action":"disable","name":"project-read"}
```

`enable` 和 `disable` 都是冪等的（重複呼叫不會改變結果）。自動啟用器和環境變數預先載入都使用這個執行階段登錄表。由技能宣告的能力走另一條伺服器載入與參照計數的路徑。直接模式（`mcp.code_mode = false`，見 [LRU 淘汰](#lru-淘汰)）下最多四個啟用能力的限制不適用於它們。LRU 是指最久未使用淘汰。

**領域。** 列出、探索和新的具名啟用，都限定在目前工作階段的*領域*內，也就是作用中角色標籤去掉 `:<variant>` 之後的名稱（例如 `developer:acme` 的領域是 `developer`）。如果能力的 `domains` 清單非空，只有屬於那些領域的角色看得到它；空清單代表通用。`list` 和 `discover` 會默默略過不在領域內的能力，而對它們執行 `enable` 會**直接失敗**，錯誤訊息會指出你需要執行哪個角色。詳見下面的[領域限制](#領域限制)。

### 「啟用」實際做了什麼

對解析出來的能力 `<provider>.toml` 裡的每一個 `[[mcp.servers]]` 區塊：

1. 根據能力的 `allowed_tools` 為每個伺服器算出工具篩選條件：命名空間前綴（`playwright:*`）會去掉，只留單純名稱（`*`）；針對其他伺服器的樣式會被捨棄。
2. 再依照這個伺服器是否已經在角色的**靜態**設定裡分成兩條路：
   - **已經是靜態的**（代理清單的 `capabilities = [...]` 在啟動時就帶進來了）：伺服器已經在執行，所以不會重新註冊。我們改用 `runtime_overlay::set_capability_extras` 擴充角色針對這個伺服器的有效篩選條件，並把這項能力指名的工具註冊到全域工具對應表，讓分派可以路由到它們。因為伺服器屬於角色，淘汰時永遠不會拆掉它，只會移除這項能力透過覆蓋層加入的工具。
   - **完全動態的**（伺服器是能力在執行階段帶進來的）：在動態登錄表裡註冊它，接著 `dynamic::enable_server` 會連接它、取得工具清單、套用篩選條件，再註冊結果中的工具。
3. 這項能力會連同它的 `(server, tools)` 紀錄寫入啟用集合。只有直接模式會記錄 `last_used`。

沒有 `[[mcp.servers]]` 區塊、但 `[deps].require` 清單非空的能力，是工具鏈能力（例如 `programming-nodejs`）：啟用時會執行相依套件的安裝程式，而那*就是*啟用本身。它們在啟用登錄表裡會以空的伺服器清單追蹤。

## 決定性的自動啟用

如果每一輪之前都先問模型「你需要資料庫工具嗎？」，每一則訊息都要多花一次路由回合。所以 Octomind 改成把使用者的訊息做向量嵌入，再和每項能力 `config.toml` 裡手寫的觸發語句比對。整個路由迴圈裡沒有任何 LLM。

### 何時執行

它在 `prepare_for_api_call` 裡、準備請求的過程中執行（啟用本身需要使用者剛提出的意圖）：

```text
user message arrives
  → skill activation
  → optional input pipe
  → prepare_for_api_call
       ├─ compression check
       ├─ if config.auto_capabilities:    ← master toggle (default true)
       │     auto_activate_capabilities   ← here
       └─ system message caching
  → API call
```

`default.toml` 裡的 `auto_capabilities = true` 是整條路徑的總開關。設成 `false` 就會停用請求前的自動路徑。具名的啟用呼叫、環境變數預先載入、技能宣告的能力，以及 `tap` 工具明確的 capability 意圖動作，仍然是各自獨立的啟用路徑。最後一種是把下面這個參數物件傳給 `tap` MCP 工具，它會針對提供的提示詞評估技能和能力：

```json
{"action":"capability","prompt":"read the project source files"}
```

下列情況下它什麼都不做，也不會出聲：

- `config.auto_capabilities` 為 `false`（整個呼叫都受總開關控制）。
- 工作階段的最後一則訊息不是新的使用者訊息（例如正在工具迴圈中途）。
- 清理後的使用者訊息少於 `MIN_INTENT_NON_WS_CHARS`（8）個非空白字元；像 `ok` 或 `do it` 這類簡短回應會被略過，因為它們產生的向量雜訊很大，可能碰巧越過某個不相關觸發語句的門檻。
- 本機向量嵌入模型（`muvon/octomind-embed`）還沒準備好（第一次執行時仍在下載）。
- 沒有任何尚未啟用、具有觸發語句且必要環境變數齊全的合格能力。
- 沒有任何分數通過門檻。

### 如何判斷

```text
1. Strip XML blocks (skill injections, <log> pastes, <instructions>, etc.)
   from the user message so pasted content does not drive matches.

2. Bail if the cleaned intent has < 8 non-whitespace chars.

3. Drop out-of-domain capabilities (current role's domain), then keep
   only inactive ones whose required environment variables are set.

4. Embed the (cleaned) intent once.

5. For each remaining capability:
     - Embed its triggers (cached by content hash; free after first turn).
     - Score = mean of top-3 cosines between intent and trigger vectors.

6. Margin gate:
     activate iff   top1 >= 0.68   AND   top1 - top2 >= 0.05.

7. On a hit, register + enable the capability's MCP servers directly.
   Subsequent model requests receive the changed tool surface.
```

| 常數 | 值 | 用途 |
|----------|-------|---------|
| `AUTO_ACTIVATE_THRESHOLD` | `0.68` | 自動啟用所需的前三名餘弦值平均下限。 |
| `AUTO_ACTIVATE_MARGIN` | `0.05` | 第一名和第二名之間必須拉開的差距，避免啟用一個幾乎平手的競爭者。 |
| `AUTO_ACTIVATE_TOP_K` | `3` | 每項能力取平均的觸發語句數量。取前 K 名的平均可以抹平單一雜訊語句，同時仍然獎勵和能力作者意圖一致的觸發語句。 |

這些是 `src/mcp/runtime/capability.rs` 裡的編譯期常數；路由的測試素材放在 `src/mcp/runtime/capability_inline_tests.rs`。

### 為什麼要有差距門檻

兩項資料庫能力可能都超過門檻，卻太接近而無法有把握地選擇。差距門檻讓系統在這種情況下**棄權**，由使用者（或之後某一輪的代理透過 `capability(action="discover")`）提供能夠消除歧義的訊號。

### 為什麼用觸發語句而不是描述

描述是寫給人看的，通常使用抽象的領域術語（「用於關聯式查詢的 PostgreSQL 轉接器」）。使用者的訊息則是具體、口語的（「我想看看正式環境 Postgres 裡那個很慢的查詢」）。手寫的範例觸發語句（"query a postgres database"、"EXPLAIN ANALYZE a slow postgres query"、"look at the postgres schema"）聽起來像使用者會輸入的話，所以對它們取前 K 名餘弦值平均，和訊息比對的效果更好。

## 領域限制

能力可以在自己的 `config.toml` 裡宣告選填的 `domains = [...]`。**工作階段領域**就是作用中角色標籤的命名空間：`developer` 代理和它的各種變體都在 `developer` 領域裡執行。限制規則很簡單：

- **`domains` 為空** → 通用，每個角色都能使用（檔案系統類的工具程式通常如此）。
- **`domains` 非空** → 只有當工作階段領域在清單裡時，這項能力才可用。

capability 工具在下面這些路徑上套用領域過濾；技能宣告的伺服器載入則是另一條路徑：

- `capability(action="list")` 和 `capability(action="discover")` 會默默略過不在領域內的能力。
- 自動啟用會在對觸發語句做向量嵌入*之前*就先濾掉不在領域內的能力，所以一則 `developer` 訊息永遠不會意外啟用 `medical` 領域的能力。
- 對不在領域內的能力執行 `capability(action="enable")` 會**直接失敗**，錯誤訊息類似 `Capability 'X' is bound to domains ["medical"]; current domain is 'developer'. Run the matching role (e.g. octomind run doctor) to access it.`
- `OCTOMIND_CAPABILITIES` 的啟動時載入（見下文）走的是同一條 `enable` 路徑，因此同樣受限。

如果完全沒有設定領域（初始化早期、工作階段外的工具呼叫），只有通用能力會保留下來，這是對「受領域限制的能力需要已知領域脈絡」的嚴格解讀。

## LRU 淘汰

在 `mcp.code_mode = true`（預設值）時，外部工具會留在腳本目錄裡，直到被停用或工作階段結束。很長的工具索引會收合成伺服器清單加上 `search_tools`；啟用另一項能力不會淘汰任何一項。

在 `mcp.code_mode = false` 時，外部工具會直接以工具定義送出。啟用集合的軟性上限是四項執行階段能力：啟用第五項時，會停用**最久沒使用的**那一項。沒有閒置計時器。

### 共用與靜態伺服器

不同能力可以用互不重疊的工具篩選條件共用一個伺服器。停用其中一項時，只會移除它記錄的工具名稱，仍被參照的伺服器會保持啟用。如果工具名稱重疊，並不另外保證每個工具各有歸屬。

每個 `CapState` 都記錄 `server_tools: Vec<(String, Vec<String>)>`，也就是*這項*能力在各個底層伺服器上註冊的單純工具名稱的精確清單。淘汰（以及明確的 `disable`）會在整個啟用集合上計算參照次數：

- **disable server = true** → 伺服器*不*在角色的靜態設定裡 **，而且**沒有其他啟用中的能力參照它。伺服器會被標記為停用、函式快取清空，紀錄中的工具取消註冊。這條路徑不保證行程立即結束。
- **disable server = false** → 還有另一項啟用中的能力參照這個伺服器，**或**伺服器宣告在角色的靜態設定裡。這時只從 `TOOL_MAP` 移除**這項能力的**工具；伺服器保持啟用，行程繼續執行。

因此，存在於角色靜態設定裡的伺服器**永遠不會被淘汰或 `disable` 拆掉**，也就是 `kill = !static_owned && refcount == 0`。能力只是對角色原本就擁有的伺服器貢獻了覆蓋篩選條件和一些工具對應項目；那些由覆蓋層加入的工具會移除，伺服器仍然啟用。

這個決定是以每一組（能力、伺服器）為單位，在單一的登錄表寫入鎖下原子性地算出，所以參照計數永遠不會看到不完整的狀態。這表示 tap 作者可以把一項龐大的能力拆成幾個聚焦的子能力（`filesystem` + `filesystem-edit`、`memory` + `memory-knowledge`、`codesearch` + `codesearch-structural` + `codesearch-graph`），同時保留其他組合仍在參照的伺服器，即使它們全都指向同一個 MCP 伺服器執行檔。

### 「最近使用」的定義

在直接模式下，分派會在啟用之後更新使用時間：

- 每一次執行，只要外層分派器的結果是 `Ok(McpToolResult)`，就會檢查這個工具是否來自由動態伺服器支撐的能力。
- 如果是，就把第一個相符的能力項目的 `last_used` 更新為 `Instant::now()`。
- 工具層級的錯誤本身也是 `Ok(McpToolResult { is_error: true, ... })`，所以仍然會更新使用時間。只有外層路由或執行的 `Err` 才會略過。

更新方式是掃描工作階段的啟用登錄表。使用共用伺服器只會更新第一個相符的項目，不一定更新該伺服器上的每一項能力；純靜態分派不會觸發這個動態伺服器的更新掛鉤。

### 淘汰順序

當新的執行階段啟用遇到軟性上限時，登錄表會移除一個最久未使用的項目、清除它在靜態伺服器上的覆蓋層，並停用它記錄的工具，然後才進行新的啟用。只有相依套件的啟用也走同樣的淘汰步驟。停用工具並不會解除安裝相依套件。

### 限制

- **上限以下是冪等的。** 在 `MAX_ACTIVE_CAPS` 個名額全部填滿之前，這是個成本很低的空操作。
- **每次啟用最多淘汰一項。** 這符合呼叫模式（每次新的啟用替自己挪出空間），不需要迴圈。
- **只依需求觸發。** 沒有背景計時器，也沒有閒置清理。在 4/4 的狀態下，一項沒有人用的能力會一直保持啟用，直到第五次啟用把最久未使用的那項擠掉。
- **容許失敗。** 停用某個伺服器失敗時會記錄下來，但不會阻擋新的啟用。最糟的情況是能力已從啟用集合移除，某個伺服器卻還開著，這比拒絕啟用來得好。
- **靜態伺服器受到保護。** 宣告在角色靜態設定裡的伺服器，即使參照次數是 0，也不會被淘汰或 `disable` 終止，只有能力透過覆蓋層加入的工具會從 `TOOL_MAP` 移除。
- **啟動時預先載入的能力不在追蹤範圍。** 啟動時從代理清單解析出來的一切都會併入角色的有效設定，行為和一般的 MCP 伺服器相同。LRU 登錄表只管理執行階段啟用的能力。

## 維運注意事項

- **記錄。** 自動啟用以 `info` 層級記錄（`· capability auto-activated: 'X' (score 0.NN) — servers: [...]`）。淘汰也以 `info` 記錄（`capability LRU evicted: 'X' (N server-tool-group(s) processed)`）。向量嵌入模型的暖機和默默略過的情況（包括意圖太短和領域不符）則記在 `debug`。
- **查看安裝了什麼。** `capability(action="list")` 會顯示目前領域裡所有可用的能力，並標示啟用中的項目。`capability(action="discover", intent="read project files")` 依觸發語句相似度為領域內的能力排名，捨棄分數在 0.2 雜訊底線以下（含）的結果，最多回傳 5 項。`discover` 完全依靠向量嵌入，沒有關鍵字備援，所以嵌入模型還在下載時會回報錯誤。
- **技能可以帶入能力。** 技能宣告的能力透過自己的參照計數路徑載入伺服器，不在執行階段 LRU 之內。詳見[技能](15-skills.zh-tw.md#能力自動載入)。
- **啟動時強制載入。** `OCTOMIND_CAPABILITIES=project-read octomind run developer` 會在工作階段開始時強制啟用列出的能力。每個以逗號分隔的項目都必須是已安裝的能力名稱或支援的 tap 限定參照，不會做模糊比對，也不會用工具名稱或供應商名稱解析。啟用時仍然要通過環境變數和領域檢查，在直接模式下還要經過 LRU；失敗會記錄下來並略過。
- **總開關。** `auto_capabilities = true`（`default.toml` 的預設值）控制整條自動啟用路徑；設成 `false` 就停用請求前的那條路徑。
- **`MAX_ACTIVE_CAPS = 4`** 是 `src/mcp/runtime/capability.rs` 裡的編譯期常數。它只限制直接模式下在執行階段啟用的能力；實際公開的工具數量仍然取決於每個運作中伺服器的結構描述。
- **下次符合時重新啟用。** 被淘汰的能力，只要下一則使用者訊息或 `enable` 呼叫需要它，就可以立刻重新啟用。淘汰移除的是啟用和工具狀態，觸發語句的向量仍然保留在快取裡。

## Token 成本的直覺理解

在直接模式下，每一輪都會帶上啟用中工具的定義。在程式模式下，外部工具只是加進 `code` 索引，而不是每個工具都多一份定義。

在工作階段中比較工具範圍和用量：

```text
/mcp full
/usage
/info
```

這些指令顯示可用的工具和實際量到的用量，但無法預測某項能力固定能省下多少 token。四個名額的軟性上限只涵蓋直接模式下在執行階段啟用的能力，而不是所有工具。靜態伺服器和技能載入的伺服器可能公開更多工具。

## 常見問題

**為什麼什麼都沒啟用？** 請使用具體的請求、檢查 debug 分數，並確認領域和必要的環境變數。幾乎平手的結果會棄權；直接指名某項已知的能力就能明確啟用它。`discover` 需要向量嵌入；`list` 和指名的 `enable` 則不需要相似度分數。

```text
/loglevel debug
Read the project source files using the project-read capability.
/mcp full
/loglevel info
```

**要怎麼預先載入範例裡的能力？** 註冊好上面的 tap 之後：

```bash
OCTOMIND_CAPABILITIES=project-read octomind run developer
```

透過環境變數載入的能力只有在直接模式下才會計入執行階段 LRU。代理清單裡的能力會成為角色的靜態伺服器。

## 原始碼位置對照

| 主題 | 檔案 |
|---------|------|
| 啟用登錄表、淘汰、評分、自動啟用 | [src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) |
| 工具分派中的使用時間更新掛鉤 | [src/mcp/mod.rs](../../src/mcp/mod.rs)（在 `try_execute_tool_call` 附近） |
| 自動啟用的呼叫位置 | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs) → `prepare_for_api_call` |
| 伺服器啟用、停用、取消註冊 | [src/mcp/runtime/dynamic.rs](../../src/mcp/runtime/dynamic.rs) |
| 靜態伺服器篩選擴充 | [src/config/runtime_overlay.rs](../../src/config/runtime_overlay.rs) → `set_capability_extras` |
| 領域限制 | [src/agent/registry.rs](../../src/agent/registry.rs) → `cap_available_in_domain`；[src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) → `filter_caps_by_domain` |
| 向量嵌入模型 | [src/embeddings/mod.rs](../../src/embeddings/mod.rs)（`muvon/octomind-embed`，透過 octolib 使用的內部本機模型） |
| 能力 TOML 解析（`config.toml` + `<provider>.toml`） | [src/agent/registry.rs](../../src/agent/registry.rs) → `read_capability_config`、`parse_capability_toml`、`list_all_capabilities` |
| 總開關與意圖門檻 | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs)；[src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) → `MIN_INTENT_NON_WS_CHARS` |
| Tap 目錄結構（capabilities 目錄） | [doc/integration/04-tap-system.md](../../doc/integration/04-tap-system.zh-tw.md) |

## 另請參閱

- [MCP 工具參考](07-mcp-tools.zh-tw.md)：內建工具的完整參考。
- [技能](15-skills.zh-tw.md)：技能可以宣告要自動載入的能力。
- [Tap 系統](../integration/04-tap-system.zh-tw.md)：能力在磁碟上的位置。
- [角色](06-roles.zh-tw.md)：每個角色在執行階段啟用之前的基本工具範圍。
