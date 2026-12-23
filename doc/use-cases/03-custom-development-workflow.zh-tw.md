# 自訂 AI 開發工作流程

本指南說明如何建立自訂的開發工作流程，讓它精煉需求、研究簽出目錄並實作修正。內容涵蓋循序步驟和有上限的審查迴圈，適合撰寫本機工作流程 TOML 的使用者。

## 開始使用

使用外部的 `octomind workflow <file.toml>` CLI 串接多次獨立的 `octomind run` 呼叫。每個步驟都是自己的工作階段，有自己的角色、模型和工具。輸出透過 `{{step_name}}` 代換在步驟之間傳遞。

在 shell 中用 `workflow` 子指令執行獨立的工作流程檔案。在工作階段內，`/workflow <name> <input>` 會執行 tap 工作流程。兩種進入方式請參閱[工作流程](../usage/09-workflows.zh-tw.md)。執行範例前請先安裝 Octomind 並完成驗證：

```bash
octomind login
```

> 本使用案例涵蓋**循序**步驟和**迴圈**步驟。工作流程也支援**平行**與**條件**步驟，以及**圖路由**（有上限的 `[[edges]]` 控制流程圖，含 `entry` 與 `max_transitions`）；這些內容以及 `retries`、`timeout`、`model` 和變數代換的完整參考，請見[工作流程](../usage/09-workflows.zh-tw.md)。

### 架構

```text
echo "fix the login bug" | octomind workflow dev.toml
    |
    v
[refine]        Clarify the request and identify likely files
    |
    v
[research]      Read code, search patterns, gather context
    |
    v
[execute]       Produce the fix with full understanding
    |
    v
stderr (each step's response + per-step stats + totals)
```

## 設定工作流程

把以下內容存成簽出目錄中的 `dev.toml`。它的脈絡區塊會讀取 `AGENTS.md`；如有需要，請把路徑改成你專案的指示檔案。角色標籤會透過已設定的 tap 解析，並以內建的 `muvon/tap` 作為備援（首次使用時 clone，之後解析時嘗試更新）。你也可以換成已安裝的標籤或明確定義的本機 `[[roles]]`。執行步驟示範覆寫成 Anthropic 模型，需要 `ANTHROPIC_API_KEY` 以及該模型的存取權；省略它的 `model` 行即可使用解析出的角色模型。

```toml
name   = "dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = """
Refine this request into a clear, actionable task. Guess which files might
be relevant, labeling guesses. Do not edit files. If already clear, return unchanged. Respond ONLY with the
refined task.

Request:
{{input}}
"""

[[steps]]
name    = "research"
role    = "developer"
session = "fresh"
workdir = "."                          # relative to the directory running the workflow
timeout = 300                          # seconds; 0 = no timeout (default)
prompt  = """
Gather the key context for this task. Search relevant files, read
implementations needed to verify behavior, and note conventions. Do not edit files. Output:
- Starting Points: key files/functions
- Patterns: code conventions
- Context: dependencies / related components

Task:
{{refine}}

Working directory: {{CWD}}
Project instructions:
<context>AGENTS.md</context>
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
model   = "anthropic:claude-sonnet-4-6"     # main model name override
retries = 1                                # one extra attempt on failure
prompt  = """
Implement the task using the gathered context.

Task:
{{refine}}

Context:
{{research}}
"""
```

範例使用這些選用的循序步驟欄位（預設值來自 `src/workflow/schema.rs`，不是全域設定）：

| 欄位 | 預設值 | 作用 |
|-------|---------|--------------|
| `session` | `"fresh"` | `"fresh"` = 全新的工作階段；`"continue"` = 在迴圈各次疊代間接續同一個工作階段 |
| `model` | _（角色預設）_ | `provider:model` 覆寫值，以 `--model` 轉傳；設定時不可為空 |
| `timeout` | `0` | 子行程被終止前的秒數；`0` = 不逾時。逾時視為失敗 |
| `retries` | `0` | 步驟失敗時的額外嘗試次數（總嘗試次數 = `retries + 1`） |
| `workdir` | 繼承工作流程的 cwd | 子行程目錄；相對路徑是相對於工作流程行程解析，而不是它的 TOML 檔案 |

當 `octomind run` 子行程以非零狀態結束、沒有產生助理輸出，或達到 `timeout` 時，步驟就算**失敗**。所有嘗試都用完後，整個工作流程停止，以非零狀態結束，並顯示 `step '<name>' failed after <N> attempts: <reason>`。

## 執行並檢視結果

```bash
octomind workflow dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow dev.toml
```

每個步驟累積的助理文字會連同時間、費用和 token 一起呈現在 stderr。子行程的多個助理事件以換行串接。一般的工作流程執行不會在 stdout 輸出任何內容。要取得機器可讀的輸出，請執行：

```bash
printf 'Fix the login bug: valid credentials return 401.\n' \
  | octomind workflow dev.toml --format jsonl > results.jsonl 2> progress.log &&
  jq -ers '.[] | select(.type == "assistant" and .step == "execute") | .content' results.jsonl
```

如果 `execute` 失敗，`results.jsonl` 仍可能包含 `research` 的回應。使用 `&&` 時，只有工作流程成功後才會執行 `jq`。篩選器選取 `execute` 的回應。

工作流程的 JSONL 會輸出完成步驟的回應（附 `step` 名稱），最後是一個彙總的 `cost` 事件。`--dry-run` 會驗證並印出計畫，不讀取 stdin，也不建立工作階段；它不驗證供應商存取權，也不保證任務會成功。

> **工作流程步驟的提示詞會解析三種 `{{var}}`：** `{{input}}`（stdin）、任何先前的 `{{step_name}}` 輸出，以及內建預留位置（`{{DATE}}`、`{{CWD}}`、`{{GIT_STATUS}}`、……）。預檢驗證（`src/workflow/validate.rs`，即使在 `--dry-run` 下也會執行）會在工作流程開始前拒絕**任何其他** `{{var}}`。你也可以用 `<context>path</context>` / `<context>path:start:end</context>` 區塊內嵌檔案。請參閱[工作流程 → 變數代換](../usage/09-workflows.zh-tw.md#variable-substitution)。

## 加入有上限的驗證迴圈

把這個替代版本存成 `validated-dev.toml`，加入研究員／測試員循環。兩個子步驟都透過 `session = "continue"` 保留延續的工作階段，因此每次迴圈疊代都建立在上一次之上，而不是從零開始：

```toml
name   = "validated_dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = "Refine: {{input}}"

[[steps]]
name           = "verify"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", matches = '^\s*READY\s*$' }

  [[steps.run]]
  name    = "research"
  role    = "developer"
  session = "continue"
  prompt  = "Gather context for: {{refine}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = """
Is the gathered context sufficient to proceed?
- Yes  → reply READY
- No   → state what's missing

Context:
{{research}}
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
prompt  = "Implement: {{refine}}\n\nContext:\n{{research}}"
```

用以下指令執行：

```bash
octomind workflow validated-dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow validated-dev.toml
```

continue 工作階段的行為如下：

- **第 1 次疊代**以套入範本的提示詞（`Gather context for: <精煉後的任務>`）執行 `research`，接著以它的範本提示詞執行 `tester`。
- **第 2 次以後**：對每個 continue 工作階段步驟，`octomind` 會先嘗試 `/done`（盡力而為）壓縮先前的脈絡，然後**把範本提示詞換成最近一個前置步驟的原始輸出**。因此第 2 輪中 `research` 不會再收到 `Gather context for: …`，而是收到 `tester` 最後的判定並做出回應。同樣地，`tester` 回應最新的 `research` 輸出。工作階段已經持有完整任務，所以每一輪只需餵給它最新的訊號。
- 每次疊代後都會檢查 `exit_when`。只要 `tester` 的輸出是 `READY`（允許前後空白），迴圈就停止。錨定的正規表示式可避免比對到 `NOT READY`。

continue 工作階段的名稱重用**僅限於單一次 `octomind workflow` 呼叫**：它們產生的工作階段名稱（`wf-<workflow>-<step>-<uuid>`）每次執行都會重新產生；保存下來的歷史紀錄不會自動刪除。此行為的完整參考請見[工作流程 → 工作階段模式](../usage/09-workflows.zh-tw.md#session-modes)。

到達 `max_iterations` 仍未比對成功時，會發出警告並以最後的輸出繼續執行 `execute`。這是有上限的精煉迴圈，不是強制的核准關卡。當實作必須取決於判定結果時，請使用[條件或圖路由](../usage/09-workflows.zh-tw.md#step-types)。

## 常見問題

- **為什麼 stdout 是空的？** 一般工作流程輸出到 stderr。要收集步驟輸出，請使用上面的 JSONL 指令。
- **為什麼研究員收到了測試員的回覆？** 重用時，延續的步驟收到的是最近一個前置步驟的輸出，而不是它原本的範本。每個具名步驟保有自己的對話；步驟之間不共用。
- **為什麼某個步驟重複修改了檔案？** 重試會重新執行失敗的步驟；它們不會回復檔案系統上的影響。範例允許 `execute` 重試一次，因此只有在重複部分完成的工作可接受時才使用。
- **為什麼某個變數被拒絕？** 循序提示詞可以引用 `input`、已完成的輸出和內建預留位置。`--dry-run` 會在工作開始前抓出無法使用的前向引用和格式錯誤的迴圈條件。

## 模型用途與覆寫

Octomind 有兩種模型用途：**main**（主要）和 **compression**（壓縮）。工作流程步驟就是一般的 `octomind run` 子行程，因此步驟的選用 `model` 只改變該子行程的主要用途模型；不會產生第三種用途。出廠預設透過 `octomind login` 使用 OctoHub，兩種用途都是 `octohub:auto`；上面的工作流程是刻意示範改用具體的主要用途模型。

工作流程步驟的主要用途模型名稱依以下優先順序選定（排前面者優先）：

1. **各步驟的 `model = "provider:model"`**：最簡單、最直接的方式，如上所示。它只覆寫名稱，保留所有解析出的參數。
2. 步驟的角色或 tap 代理定義所宣告的模型（一般的 `[[roles]]` 項目，或 tap 代理清單檔中的角色）。
3. 以代理標籤為鍵的純量 `[taps]` 模型名稱對應。
4. 必填的 `[model]` 基準值。

## 另請參閱

- [工作流程參考](../usage/09-workflows.zh-tw.md)
- [ci/cd 程式碼審查](01-ci-cd-code-review.zh-tw.md)
- [多代理委派](05-multi-agent-delegation.zh-tw.md)