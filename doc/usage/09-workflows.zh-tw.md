# 工作流程：多代理與多步驟的 AI 代理工作流程

用 AI 代理工作流程，直接在終端機裡，從本機 TOML 檔或已安裝的 tap 執行可重複的多步驟任務。本指南涵蓋 CLI 自動化使用的循序、平行、迴圈、條件和圖狀執行。

## 開始使用

把下面內容存成 `myflow.toml`。`assistant` 是預設代理，隨內建 tap 提供：

```toml
name = "summarize"

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize this in one sentence:\n{{input}}"
```

```bash
octomind workflow myflow.toml --dry-run
printf '%s\n' 'The deployment succeeded. Two checks remain.' | octomind workflow myflow.toml --format jsonl
```

實際執行時，進度和回覆顯示在標準錯誤。如果需要結構化的標準輸出，請使用 `--format jsonl`；沒有它的話，標準輸出是空的。`--dry-run` 只印出計畫，不讀取標準輸入，也不啟動步驟。

如果要在工作階段裡做輸入的前置處理，請參閱[防護規則](18-guardrails.zh-tw.md#pipe-防護規則模型之前的輸入轉換)。

## 概念

```text
stdin ─► octomind workflow NAME|file.toml
                    │
                    ├── step "spec"      → octomind run (subprocess)
                    ├── step "developer" → octomind run (subprocess)  ─┐
                    └── step "tester"    → octomind run (subprocess)  ─┘  loop
                    │
                    ▼
        stderr: per-step responses + progress, cost, tokens, totals (human)
        stdout: empty by default · --format jsonl → per-step + cost events · --dry-run → plan
```

工作流程檔案是一份可攜的 TOML 文件。你不需要為它在主設定裡加任何東西。它用到的角色和必要工具必須事先就能解析。每個步驟呼叫 `octomind run --format jsonl`、串流讀取 JSONL 事件記錄、累積助理文字和費用與 token 總量，然後把擷取到的輸出交給下一步。

## 選擇工作流程

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml

# If research appears in the list, run that installed tap workflow
echo "research this topic" | octomind workflow research

# List public tap workflows
octomind workflow

# Validate + print execution plan without spawning anything
octomind workflow myflow.toml --dry-run
```

- 無論是選定的本機檔案，還是取得的 tap 工作流程，都會在讀取標準輸入之前先做 TOML 解析和驗證，因此 `--dry-run` 永遠不讀標準輸入。tap 工作流程另外限制只能使用公開的 tap 角色，本機檔案沒有這個限制。
- 實際執行需要標準輸入（`--dry-run` 不需要）。終端機標準輸入（沒有任何管線輸入）和空的管線輸入（修剪後是空的）都會以同樣的錯誤失敗：`workflow requires input via stdin`。
- 標準錯誤會收到每個步驟的助理訊息（開啟 `enable_markdown_rendering` 時以 markdown 呈現）、進度行、各步驟統計、警告和最後的總計，這是給人看的畫面。**標準輸出預設是空的**；傳入 `--format jsonl` 可以在標準輸出得到機器可讀的結果（每個步驟的 `assistant` 事件和最後的 `cost` 事件，詳見[機器可讀的輸出](#機器可讀的輸出jsonl-格式)），或用 `--dry-run` 印出計畫。

## 檔案格式

把下面的完整範例存成 `my-workflow.toml`。步驟的 `role` 是代理名稱，範例使用 `developer`，你也可以換成本機 `[[roles]]` 的名稱。需要特定專長的步驟可以列出要預先載入的技能，例如 `skills = ["spec-authoring"]`。範例中出現的模型名稱是明確的覆寫值，不是隨附預設值；它們必須能透過你設定的供應商使用。

```toml
name        = "my-workflow"
description = "Specify, implement, review, and score a requested change"

# ── Sequential step (the default) ─────────────────────────────────────
[[steps]]
name    = "spec"
role    = "developer"   # any installed role or tap agent name
prompt  = """
User request:
{{input}}

Write a tight implementation spec.
"""
session = "fresh"               # "fresh" (default) | "continue"
timeout = 0                     # seconds; 0 = no timeout (default)
retries = 0                     # extra attempts on failure (default 0)
# model = "anthropic:claude-sonnet-4-6"   # optional main-purpose name override
# skills = ["code-review"]              # use an exact installed skill name
# capabilities = ["cron", "docker"]      # exact capability names, forwarded through OCTOMIND_CAPABILITIES

# ── Parallel block — sub-steps run concurrently ───────────────────────
[[steps]]
name     = "review"
parallel = true

  [[steps.run]]
  name   = "security"
  role   = "developer"
  prompt = "Security review of:\n{{spec}}"

  [[steps.run]]
  name   = "performance"
  role   = "developer"
  prompt = "Performance review of:\n{{spec}}"

# ── Loop block — generator/evaluator refine pattern ───────────────────
[[steps]]
name           = "refine"
loop           = true
max_iterations = 3                                       # default 10
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"            # see "Session modes" below
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nCode:\n{{developer}}\nReply NO ISSUES only when verification passes."

# ── Conditional block — branch on a pattern match ─────────────────────
[[steps]]
name        = "route"
conditional = true
condition   = { output = "spec", contains = "security" }
on_match    = ["deep-dive"]
on_no_match = ["quick-summary"]

  [[steps.run]]
  name   = "deep-dive"
  role   = "developer"
  prompt = "Deep analysis:\n{{spec}}"

  [[steps.run]]
  name   = "quick-summary"
  role   = "developer"
  prompt = "One-line summary:\n{{spec}}"

# ── Final step ────────────────────────────────────────────────────────
[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score 1-10:
{{developer}}

SCORE: <n>/10
"""
```

存好之後執行這個檔案：

```bash
octomind workflow my-workflow.toml --dry-run
printf '%s\n' 'Build a JSON-to-CSV CLI in Rust' | octomind workflow my-workflow.toml
```

## 圖狀路由

依序執行的工作流程仍然是預設。如果要把相同類型的步驟連成一張有上限的控制流程圖，請宣告 `entry`、`max_transitions` 和依序排列的 `[[edges]]`：

```toml
name            = "review-cycle"
entry           = "implement"
max_transitions = 12

[[steps]]
name   = "implement"
role   = "developer"
prompt = "Implement:\n{{input}}"

[[steps]]
name    = "review"
role    = "developer"
session = "continue"
prompt  = "Review the implementation. Reply PASS when complete."

[[steps]]
name    = "fix"
role    = "developer"
session = "continue"
prompt  = "Apply this review:\n{{review}}"

[[edges]]
from = "implement"
to   = "review"

[[edges]]
from = "review"
to   = "$end"
when = { contains = "PASS" }

[[edges]]
from = "review"
to   = "fix"       # required unconditional route, declared last

[[edges]]
from = "fix"
to   = "review"
```

從某個節點出發的邊，依宣告順序逐一測試。條件邊檢查剛執行完的節點輸出，除非 `when.output` 指定另一個可用的輸出。每個節點都必須剛好有一條無條件的邊，並且宣告在最後；`$end` 是保留的終點目標。允許循環，而 `max_transitions` 嚴格限制節點執行的總次數。

所有現有的步驟種類都可以當作圖的節點，因此組合時不需要遞迴語法：一個平行區塊可以接到迴圈、條件區塊、另一個平行區塊，或回到較早的節點。如果 `entry` 和 `[[edges]]` 都沒有，依宣告順序執行的行為保持不變。可以直接執行的「平行審查與修正」循環範例在 [`config-templates/workflow-graph.toml`](../../config-templates/workflow-graph.toml)。

## 變數替換

每個步驟的提示詞分**三輪**展開。

**第一輪：工作流程變數。** 提示詞中任何位置的 `{{name}}` 會換成：

| 變數           | 值                                                                  |
|--------------------|------------------------------------------------------------------------|
| `{{input}}`        | 原始的標準輸入內容（已修剪）                                        |
| `{{step_name}}`    | 先前某個已完成步驟的完整文字輸出（依名稱）          |
| `{{parallel_step}}`| 平行**區塊**的名稱 → 所有子步驟輸出串接起來；展開後的子步驟名稱 → 它所有複本的輸出串接起來（詳見[平行](#parallel-模式設為-true-啟用並行)）。在**動態平行區塊**（含 `match`）裡，區塊名稱在樣板中是每個項目的迴圈變數，扇出完成後則變成整個區塊串接後的輸出（詳見[動態扇出](#動態扇出match)）。 |

未知的 `{{var}}` 在這一輪**原封不動**，讓下一輪把它當成內建佔位符處理。

**第二輪：內建佔位符。** 接著展開下列內建佔位符，做法和聊天相同（不加引號，直接寫在提示詞裡）：

| 佔位符      | 展開為                                              |
|------------------|---------------------------------------------------------|
| `{{DATE}}`       | 目前日期和時間                                       |
| `{{CWD}}`        | 專案工作目錄                               |
| `{{SHELL}}`      | 偵測到的 shell                                          |
| `{{OS}}`         | 作業系統                                        |
| `{{BINARIES}}`   | PATH 上可用的開發工具執行檔                    |
| `{{ROLE}}`       | 解析出的角色名稱                                  |
| `{{SYSTEM}}`     | 系統資訊摘要                                     |
| `{{CONTEXT}}`    | 專案脈絡包                                  |
| `{{GIT_STATUS}}` | 工作目錄的 `git status`                   |
| `{{GIT_TREE}}`   | Git 追蹤的檔案樹                                   |
| `{{README}}`     | 專案 README 的內容                                 |

> 第一個步驟之前的檢查接受上面這些內建佔位符。任何不是 `{{input}}`、已宣告的步驟名稱或這些內建項目的 `{{var}}`，會在任何步驟執行前以 *unknown variable* 被拒絕。

**第三輪：把脈絡檔案內嵌進來。** 任何 `<context>path</context>` 或 `<context>path:start:end</context>` 區塊，都會換成指定檔案的內容並以 XML 呈現（和聊天的做法相同）。用 `path:start:end` 可以只內嵌某個行範圍。因為每個步驟的提示詞都會經過這一輪，一個步驟也可以在*自己的*回覆裡輸出 `<context>src/main.rs</context>` 區塊，之後引用 `{{that_step}}` 的步驟就會收到內嵌的檔案。

在依序工作流程裡，向前參照（較早的步驟引用 `{{later}}`）會在執行前被拒絕。圖狀工作流程允許引用檔案中任何順序宣告的輸出，但如果所走的路徑還沒有產生它，執行時就會失敗。步驟名稱在整個檔案（包括所有子步驟）中必須唯一。`<context>` 區塊使用角括號而不是 `{{ }}`，所以不會被當成變數參照。

舉例來說，在 `spec` 之後加上下面這個循序步驟，就能同時帶入它的輸出和一個原始碼檔案：

```toml
[[steps]]
name = "source-review"
role = "developer"
prompt = "Review in {{CWD}}:\n{{spec}}\n<context>src/main.rs:1:40</context>"
```

## 步驟類型

### 循序（預設）

用解析好的提示詞執行一次 `octomind run`。不需要任何旗標，只要 `[[steps]]` 表格沒有 `parallel`／`loop`／`conditional = true`，就是循序步驟。

任何循序步驟（包括平行、迴圈、條件區塊裡的子步驟）的選填欄位：

| 欄位 | 預設值 | 說明 |
|-------|---------|-------------|
| `session` | `"fresh"` | 工作階段重用政策（詳見[工作階段模式](#工作階段模式)） |
| `timeout` | `0` | 子行程被終止前的秒數；0 表示不設逾時 |
| `retries` | `0` | 非零結束或輸出為空時額外嘗試的次數 |
| `model` | _（角色預設）_ | 覆寫這個步驟主要用途的模型，使用 `provider:model` 格式（例如 `anthropic:claude-sonnet-4-6`）。以 `--model` 傳給子行程。指定時不可為空。 |
| `workdir` | _（協調器的 cwd）_ | 子行程的工作目錄；相對路徑依協調器的 cwd 解析。執行時必須存在且是目錄。 |
| `skills` | _（繼承的環境）_ | 子行程第一輪之前要強制載入的技能名稱清單。以 `OCTOMIND_SKILLS`（逗號串接）傳入，和互動式工作階段使用的環境載入機制相同。 無法載入的技能會讓該步驟以 `Skill <name> not found` 失敗。 |
| `capabilities` | _（繼承的環境）_ | 第一輪之前要強制載入的已安裝能力完整名稱。以 `OCTOMIND_CAPABILITIES`（逗號串接）傳入，不做別名或模糊比對。 |
| `readonly` | `false` | 用 `--readonly` 啟動該步驟的代理：只提供且只能執行 MCP `readOnlyHint` 註記為 true 的工具，因此它沒有 shell，也無法委派。只能是 `true` 或 `false`。 |

### `parallel` 模式：設為 true 啟用並行

子步驟同時執行，全部匯合之後區塊才算完成。下一個頂層步驟要等每個子步驟完成才開始。子步驟之間不能互相參照，只能引用外層範圍。

平行子步驟上的 `session = "continue"` 欄位會**被默默忽略**，因為平行子步驟永遠使用全新的工作階段。續用工作階段只適用於循序執行，包括迴圈的各次迭代和圖中重複走到的節點。

**區塊欄位**（寫在 `parallel = true` 的 `[[steps]]` 表格上）：

| 欄位 | 預設值 | 說明 |
|-------|---------|-------------|
| `min_success` | _（全部）_ | 整個區塊（依 `count` 展開後）最少要成功的複本數，區塊才算通過。讓扇出容忍不穩定的分支。超出範圍 → 執行前錯誤。 |
| `max_parallel` | _（不限）_ | 同時執行的複本上限（用號誌節流）。省略表示一次全部啟動。必須 ≥ 1。 |

**不同模型或不同提示詞**就是普通的具名子步驟，各自帶自己的 `model` 和 `prompt`。沒有特別的「模型掃描」欄位；每個分支複製一個 `[[steps.run]]` 區塊即可（名稱唯一，所以每個分支都能被參照）。唯一的扇出欄位是 `count`，用來重複執行完全相同的一個子步驟：

| 欄位 | 預設值 | 說明 |
|-------|---------|-------------|
| `count` | _（1）_ | 把這個子步驟**原封不動**執行 N 次，`role`、`model`、`prompt` 全部相同。取樣可能產生不同輸出，再由彙整步驟挑選或合併出最好的（N 選一取樣）。它只是把同一個區塊複製貼上 N 次的簡寫。必須 ≥ 2。**只能**用在平行子步驟上，其他地方會被拒絕。 |

```toml
name = "parallel-candidates"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2          # two successes out of five replicas are enough
# max_parallel = 4       # optional concurrency cap

  # Same task on two different models → two named sub-steps.
  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve:\n{{input}}"

  # Best-of-3 with one model + prompt → use count instead of copy-pasting.
  [[steps.run]]
  name   = "sampler"
  role   = "developer"
  prompt = "Solve:\n{{input}}"
  count  = 3
```

**彙整變數。** 平行區塊完成後，之後的步驟可以使用兩種 `{{var}}`：

- `{{<sub-step-name>}}`：帶 `count` 的子步驟解析成**它所有複本輸出的串接**，每段前面有 `── <name> #N ──` 標題。普通子步驟則和以前一樣，解析成它單一的原始輸出。
- `{{<parallel-step-name>}}`：解析成**每個子步驟（彙整後）輸出的串接**，讓彙整步驟一次參照整個區塊，不必逐一列出各分支。

失敗的複本（在 `min_success` 容許範圍內）在兩種串接中都會略過。

### 動態扇出（`match`）

前面講的都是**靜態**的，分支固定寫在檔案裡。如果要扇出**執行時才決定**的分支數量（例如規劃步驟產生一份清單，你想每個項目跑一個分支），就在平行區塊上加一個 `match` 正規表示式。它的存在會把區塊切換成**動態**模式：

- `match` 套用在明確指定的 `source` 輸出上，每個符合項目就是一個分支。
- 區塊**剛好有一個**子步驟，也就是每個項目的樣板。
- 區塊自己的名稱是**迴圈變數**。在樣板裡，`{{<block-name>}}` 解析成*這個分支比對到的項目*（一個任務）。每個分支的輸出累積在**子步驟的名稱**之下，所以後面的步驟讀 `{{<sub-step-name>}}` 就能拿到*所有分支串接的結果*。
- 項目文字 = 正規表示式的**第一個擷取群組**（必須定義一個）。會修剪，空的比對結果會丟棄。
- 分支數要到執行時才知道。`max_parallel` 限制並行數；`max_cost` 在分支執行期間同樣有效（見費用預算）；`min_success` 是絕對數量。

```toml
name = "dynamic-research"

[[steps]]
name   = "plan"
role   = "developer"
prompt = "Break this into independent research tasks, each wrapped in <task>…</task>:\n{{input}}"

[[steps]]
name         = "research"
parallel     = true
source       = "plan"
match        = "(?s)<task>(.*?)</task>"   # one branch per <task> block
max_parallel = 4
min_success  = 1
  [[steps.run]]
  name   = "researcher"
  role   = "developer"
  prompt = "Research this task thoroughly:\n{{research}}"     # {{research}} = THIS branch's one task

[[steps]]
name   = "summary"
role   = "developer"
prompt = "Synthesize all findings:\n\n{{researcher}}"         # {{researcher}} = every branch's output joined
```

`(?s)` 讓任務內容可以跨多行；`(.*?)` 是非貪婪的，所以每個 `<task>…</task>` 各自成為一個項目。扇出期間兩個名稱扮演不同角色：`{{research}}`（區塊）是迴圈變數，每個分支是一個比對到的任務；`{{researcher}}`（子步驟）則累積每個分支的輸出。區塊完成後，`{{researcher}}` 和區塊自己的輸出 `{{research}}` 都包含串接結果。可直接執行的範例在 [`config-templates/workflow-research.toml`](../../config-templates/workflow-research.toml)。

### 迴圈（`loop = true`）

每次迭代內子步驟依序執行。迭代之間會根據指定步驟的輸出檢查 `exit_when`：

- `exit_when = { output = "tester", contains = "NO ISSUES" }`：子字串比對
- `exit_when = { output = "tester", matches = "^PASS" }`：Rust 正規表示式比對
- 省略 `output` 時，檢查最近一個步驟的輸出

如果達到 `max_iterations` 仍未符合退出條件，迴圈就帶著最後一次迭代的輸出結束，並在標準錯誤發出警告（工作流程**不會**失敗）。

### 條件（`conditional = true`）

`condition` 檢查先前某個步驟的輸出（結構和 `exit_when` 相同）。符合時執行 `on_match` 裡的名稱，否則執行 `on_no_match`。被略過的子步驟名稱在之後的替換中解析成空字串。

`condition` 省略 `output` 時，檢查最近完成的步驟。如果**還沒有任何**步驟完成（條件步驟是第一步），工作流程會以 `conditional step '<name>': no prior step output to test` 失敗。

## 工作階段模式

| 模式                          | 行為                                                              |
|-------------------------------|------------------------------------------------------------------------|
| `session = "fresh"`（預設） | 每次呼叫都開新的工作階段，不重用先前的歷史。工作階段檔案和工具造成的副作用仍可能保留。 |
| `session = "continue"`        | 第一次執行：開新工作階段並記住它的 ID。之後在成功執行過後的執行（迴圈第 2 次以上或重試）：先嘗試對它送出 `/done`，再重用同一個工作階段。在任何成功執行之前重試，會開新的工作階段。自動重用僅限於本次工作流程呼叫之內。 |

**續用工作階段的提示詞規則：** 續用工作階段的*第一次*執行，送出的是套好樣板的提示詞。前一次呼叫成功之後，後續執行時樣板提示詞會**換成**最近一個先前步驟的原始輸出，因為工作階段已經保有完整脈絡，只需要最新的訊號讓它反應。這讓生成器與測試器的迴圈能運作，又不必每次迭代都重送一次完整規格。

每個步驟擁有自己的工作階段 ID。在迴圈裡，`developer` 和 `tester` 各自累積獨立的歷史。產生的工作階段名稱形式是 `wf-<sanitized-workflow-name>-<step-name>-runN`（工作流程和步驟名稱只保留 ASCII 英數字和 `-`，N 是在共用工作階段目錄中保留的序號）。工作流程只在本次呼叫中記得這些名稱，之後的執行不會重用。這不會刪除已保存的工作階段檔案，也不會撤銷檔案系統的變更。

## 費用預算（`max_cost`）

`max_cost` 是一次工作流程執行花費的硬性上限（美元）。執行費用一旦達到上限，任何步驟都不會再送出模型請求。循序與平行步驟、重試、迴圈，以及步驟啟動的一切（委派的代理、歷史壓縮、巢狀工作流程）都受此限制。已經在進行中的請求會執行完畢，因此超出的部分最多是當時正在執行的每個行程各一次請求。

在任何 `[[steps]]` 表格之前設定一個正的美元金額，例如：

```toml
name = "budgeted-summary"
max_cost = 1.0

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize:\n{{input}}"
```

省略 `max_cost` 時沒有上限。`--dry-run` 會顯示設定的金額。

被停止的執行以非零狀態結束。因上限停止的步驟不會重試。最後一次請求恰好達到上限的執行會正常結束。

向價格未知的模型送出的請求以 `0` 計算，因此不會讓執行更接近上限。此時該執行的報告會帶有 `unpriced: true`。

為了跨行程統計花費，工作流程維護一份帳本：暫存目錄中的私有檔案，執行結束時刪除。每個步驟行程在每次模型回應後附加一行。外掛回報的費用也會計入，但上限不會阻止外掛自身的請求。把帳本傳給步驟的變數見[環境變數](../reference/04-environment-variables.zh-tw.md)，工作階段花費欄位見[設定參考](../reference/03-config-reference.zh-tw.md)。

## 重試與逾時

- `retries = N`：失敗時最多再嘗試 N 次（預設 0，即只嘗試一次）。
- 步驟「失敗」指子行程以非零狀態碼結束，**或**沒有產生任何助理輸出。
- `timeout = S`：子行程被終止前的秒數（預設 0，即不設逾時）。逾時在重試邏輯中算一次失敗。
- 重試全部用盡 → 工作流程以非零狀態碼結束，訊息是 `step '<name>' failed after <N> attempts: <reason>`，其中 `<reason>` 是最後一次嘗試的失敗原因，例如 `failed exit code Some(1) (attempt N/N)`、`timed out after Ss (attempt N/N)`、`produced no assistant output (attempt N/N)`，或指出失敗執行檔的啟動錯誤。

要限制每一次嘗試，請在下一個表格之前為循序步驟設定下列欄位（取代既有值）：

```toml
timeout = 300
retries = 1
workdir = "."
```

提示詞佔位符和 `<context>` 展開是在子行程啟動前由協調器執行的；設定 `workdir` 改變的是子行程目錄，而不是最初展開所用的基準目錄。

## 端到端範例

把這個生成器與測試器迴圈存成 `gan.toml`，它會建置、審查並評分：

```toml
name   = "gan"

[[steps]]
name   = "spec"
role   = "developer"
prompt = "User request:\n{{input}}\n\nWrite an implementation spec."

[[steps]]
name           = "refine"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nImplementation:\n{{developer}}\nReply NO ISSUES only when verification passes."

[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score this 1-10:
Spec: {{spec}}
Code: {{developer}}
Verdict: {{tester}}

SCORE: <n>/10
VERDICT: <PASS|FAIL>
"""
```

執行它：

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow gan.toml
```

### 扇出 → 彙整（跨模型）

把下面內容存成 `fanout.toml`，就能讓三個模型平行執行同一任務、容忍一個失敗，再由彙整者挑選並綜合出最好的答案。每個分支都是帶有自己 `model` 的普通具名子步驟。可直接執行的版本在 [`config-templates/workflow-fanout.toml`](../../config-templates/workflow-fanout.toml)。

```toml
name        = "fan-out-aggregate"
description = "Same task on three models in parallel, one judge synthesizes"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2                     # one model may fail; two is enough

  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gemini"
  role   = "developer"
  model  = "google:gemini-3-pro"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

[[steps]]
name   = "judge"
role   = "developer"
prompt = """
Independent solutions to the same task, one per model:

{{candidates}}

Pick the strongest, fix any flaws, and produce one final answer.
"""
```

`{{candidates}}`（區塊名稱）會展開成三個分支輸出的串接，前面分別有 `── opus ──`、`── gpt ──`、`── gemini ──` 標題；也可以直接用 `{{opus}}`／`{{gpt}}`／`{{gemini}}` 參照各分支。執行它：

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow fanout.toml
```

## 進度輸出（stderr）

所有進度都寫到**標準錯誤**。實際呈現方式取決於標準錯誤是不是終端機：

- **互動式（stderr 是 TTY）：** 每個步驟開啟一個 `╭ <name>` 方框，執行期間有即時轉圈顯示最新的串流事件，以及一行淡色的累計值（經過時間 · 費用 · ⚒工具數）。步驟完成時轉圈清除，方框以 `╰ ✓ <name>  …stats` 收尾。
- **透過管線或重新導向：** 沒有轉圈，事件一到就印在 `│ ` 導線後面。你會看到 `ToolUse`（`▸ tool · server` 加參數）、`Skill`、`Status`、`McpNotification`、`Retry` 和 `Error`。助理文字、思考和費用事件不會印在那裡；失敗的工具呼叫顯示在各步驟和總計裡的 `⚒N ✗F` 計數。

下面是一段省略顏色和帳務欄位的簡化執行畫面：

```text
workflow · my-workflow

╭ spec
│ ▸ shell · octofs
╰ ✓ spec  2.1s  · 1240 tok  · ⚒3

╭ developer  [1/3] refine
╰ ✓ developer  8.4s  · 3208 tok  · ⚒12

╭ tester  [1/3] refine
╰ ✓ tester  3.2s  · 1450 tok  · ⚒2
· loop 'refine' exit at iteration 1

╭ evaluator
╰ ✓ evaluator  1.8s  · 890 tok  · ⚒0

total · 15.5s  · 6788 tok  · ⚒17
```

- 平行子步驟不顯示即時事件；區塊完成時各印出一行結果。
- 標頭是 `workflow · <name>`；實際的頁尾包含持續時間、彙總帳務、token 和工具次數。
- 在迴圈內，方框標題帶有 `[i/max] <loop-name>` 後綴。
- 失敗的嘗試以 `╰ ✗ <name>  <reason>` 收尾，而不是 `╰ ✓ …`。
- `⚒N` 是工具呼叫次數；有失敗時變成 `⚒N ✗F`（F 是失敗次數）。

**數字從哪裡來。** 統計來自 `octomind run --format jsonl` 發出的 JSONL 串流：費用、token 總量和逐事件的工具追蹤。各步驟的 `cost`、`input_tokens`、`output_tokens` 取自 `cost` 事件的內容，而**顯示的 token 總數是 `session_tokens`**（執行回報的整個工作階段總量），*不是*輸入加輸出。工具次數即時累加：每個 `ToolUse` 事件讓 `⚒N` 加一，每個失敗的 `ToolResult` 讓 `✗F` 加一。持續時間是子行程的實際經過時間。頁尾是所有步驟的持續時間、費用、token 和工具次數總和。

> **續用工作階段的步驟回報的是每次呼叫的差額。** `session = "continue"` 的子行程每次續接時（每次迴圈迭代或重試）回報的是*累積的*工作階段費用和 token。Octomind 會減掉該步驟的工作階段先前已回報的數字，讓步驟行和頁尾總計不會重複計算已回報過的花費；否則一個 N 次迭代的精煉迴圈會把費用多算約 N 倍（而且會累加放大）。全新步驟和平行步驟每次呼叫都是新工作階段，照原樣回報。

## 機器可讀的輸出：JSONL 格式

一般執行不會在標準輸出寫任何東西，它是設計給人在標準錯誤上觀看的。要用程式取用工作流程結果，請傳入 `--format jsonl`：

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
```

此時標準輸出會帶有以換行分隔的 JSON：

- 循序步驟完成時各發出一個 `assistant` 事件：`{"type":"assistant","content":"…","step":"<step-name>","session_id":""}`。如果最後一步是循序步驟，它的 `assistant` 事件就是最終結果。如果執行結束在平行區塊，最後一個事件只含最後一個子步驟的輸出；要發出一份合併結果，請加一個循序的彙整步驟。所有平行分支匯合後，每個子步驟發出一個事件（以子步驟名稱為鍵），帶有它累積的輸出；區塊層級的彙總和動態 `match` 區塊的迴圈變數不會發出。
- 工作流程成功完成時，最後有一個 `cost` 事件，帶有彙總值（`session_tokens`、`session_cost`，以及輸入、輸出、快取、推理的 token 明細）。它的 `session_id` 是空的，因為工作流程沒有單一可續接的工作階段。
- `workflow_report` 事件包含同樣的總計，以及依檔案順序、每個執行模型的步驟一筆的紀錄：`{"name", "cost", "tokens", "result"}`。它在步驟開始或結束時輸出，在花費增加期間每 5 秒輸出一次，而且不論執行如何結束，最後都會輸出一次。最後一個事件還會說明結束原因（`end_reason`：`finished`、`failed`、`cost_limit` 或 `canceled`）。`result` 為 `pending`、`running`、`ok`、`failed`、`canceled`、`cost_limit` 或 `skipped`。執行多次的步驟會累加，包含失敗的嘗試。費用一律是數字：價格未知的請求以 `0` 計算，此時事件和步驟會帶有 `unpriced: true`。

收到 SIGTERM 或 SIGINT 時，工作流程會停止各步驟、印出 `workflow_report` 事件，然後以該訊號結束。步驟被停止時仍在進行中的請求不會計入。啟動前就失敗的工作流程（例如檔案無效）不會印出任何事件。

兩種模式下，各步驟的進度都仍寫到標準錯誤。實際執行時，只有 `jsonl` 會在標準輸出產生結果事件。`--format` 只接受 `plain`（預設）和 `jsonl`。

## 在工作階段內執行

你可以用兩種方式從工作階段啟動 tap 工作流程。兩者都執行 `octomind workflow <name> --format jsonl`，把你的輸入放在標準輸入、帶上工作階段的環境變數，並回傳最後步驟的 `assistant` 文字。

- `/workflow` 列出已安裝的 tap 工作流程，`/workflow <name>` 顯示某個工作流程的定義。`/workflow <name> <input…>` 執行它，指令要等它完成才返回。名稱之後的所有內容原封不動當作輸入。
- `tap` 工具：`tap(action="workflow", name="<name>", input="…")` 以背景 tap 執行方式啟動，並像代理回覆一樣把結果注入工作階段收件匣；不帶名稱的 `tap(action="workflow")` 會列出它們；`tap(action="stop", session=<id>)` 終止執行中的那一個。詳見 [MCP 工具](07-mcp-tools.zh-tw.md#tap-工具執行-tap-裡的代理)。

這裡只有 tap 工作流程能依名稱解析；本機 TOML 路徑是 CLI 專屬功能。

## 檢查執行計畫

`octomind workflow myflow.toml --dry-run` 會驗證檔案、解析執行圖，並把計畫印到**標準輸出**。（這是*預設*執行唯一產生的標準輸出；`--format jsonl` 另外會串流各步驟的 `assistant` 和 `cost` 事件，見上文。）它不啟動任何 `octomind run` 行程，也不讀標準輸入（驗證發生在讀取標準輸入之前，而 `--dry-run` 緊接著就返回）。在花 token 之前，先用它檢查工作流程是否合理。

```bash
octomind workflow myflow.toml --dry-run
```

## 最佳實務

1. **讓提示詞聚焦。** 每個步驟是自己的工作階段，不要把多階段任務硬塞進一步。
2. **精煉迴圈使用 `session = "continue"`。** 用前一步輸出取代提示詞，生成器與測試器的迴圈才能運作。
3. **設定 `max_iterations`** 限制迴圈迭代次數；另外可以用 `max_cost` 和各步驟逾時做控制。
4. 步驟可能卡在外部相依服務時，**設定 `timeout`**。
5. **每次修改前先 `--dry-run`**，抓出未解析的變數和打字錯誤。
6. **慎選步驟模型**，只在某個步驟需要覆寫解析出的角色時才設定 `model`。
7. **留意總量。** 如果工作流程的花費超出預期，標準錯誤上的各步驟統計會顯示是哪個步驟。
8. **讓圖的節點保持在頂層。** 用邊來組合現有的平行、迴圈和條件區塊，而不是深度巢狀語法。

## 不支援的範圍

下列功能是刻意不支援的（請用 shell 組合或直接呼叫 `octomind run`）：

- `--var key=value` 這種 CLI 變數注入（標準輸入是唯一輸入）
- 在 `default.toml` 裡定義工作流程（只支援外部檔案）
- 自動跨呼叫重用工作流程的工作階段名稱
- 專用的工作流程成品欄位（步驟仍可透過工具寫檔）

## 常見問題

**為什麼標準輸出是空的？** 請使用 `--format jsonl`。要分別擷取兩個管道：

```bash
printf '%s\n' 'Summarize the deployment status' | octomind workflow myflow.toml --format jsonl > result.jsonl 2> progress.log
```

**為什麼圖裡的變數會失敗？** 產生者必須在所走路徑上先於使用者執行。在圖模式裡，光看檔案順序無法保證值可用。

**為什麼迴圈沒成功就停了？** 到達 `max_iterations` 會發出警告並保留最新輸出。請在評估者的提示詞裡把退出標記寫清楚，並檢查它的判定。

**為什麼試跑通過但執行失敗？** 試跑只檢查結構，不執行角色、不檢查憑證，也不確認步驟的 `workdir` 是否存在。它可能會抓取具名的 tap 工作流程來解析。

## 驗證

執行前檢查（在任何步驟執行前就直接失敗）：

- 檔案存在且是有效的 TOML。
- 步驟名稱在整個檔案中唯一。
- `'input'` 是保留字（步驟不能取名為 `input`）。
- 每個 `{{var}}` 都參照 `input`、內建佔位符（`{{DATE}}`、`{{CWD}}`、`{{CONTEXT}}`、`{{GIT_STATUS}}` 等）或已宣告的輸出。依序工作流程要求產生者在宣告順序上較早；圖工作流程如果所走路徑在產生者執行前就到達使用者，會在執行時失敗。
- 靜態的 `parallel` 步驟至少有 2 個子步驟；`loop` 至少有 1 個子步驟加上 `exit_when`；`conditional` 要有 `condition`，以及 `on_match` / `on_no_match` 至少其一。
- `matches` 裡的正規表示式可以編譯。
- 任何步驟指定的 `model` 不可為空字串。
- 有設定 `max_cost` 時，必須是有限的正數。
- 圖模式需要 `entry`、`max_transitions >= 1` 和至少一條邊。每條邊的目標必須存在或是 `$end`；每個節點都必須可到達，且剛好有一條排在最後的無條件路徑；至少要有一條通往 `$end` 的路徑可到達。
- `count` 只能出現在平行子步驟，且 ≥ 2。
- 有設定 `min_success` 時，介於 1 和區塊複本總數之間；有設定 `max_parallel` 時 ≥ 1。
- `max_iterations` ≥ 1。
- 帶 `match` 的（動態）平行區塊：`source` 指向可用的輸出、正規表示式可編譯、**剛好只有一個**子步驟，且樣板不使用 `count`。有設定 `min_success` 時 ≥ 1。

## 原始碼參考

- [CLI](../../src/commands/workflow.rs)
- [工作流程 TOML 欄位](../../src/workflow/schema.rs)
- [驗證](../../src/workflow/validate.rs)
- [路由、工作階段與帳務](../../src/workflow/run.rs)
- [子行程與環境](../../src/workflow/proc.rs)

## 另請參閱

- [指令與代理](10-commands-and-layers.zh-tw.md)
- [結構化輸出](11-structured-output.zh-tw.md)
- [防護規則](18-guardrails.zh-tw.md)
- [Tap 系統](../integration/04-tap-system.zh-tw.md)
