# 長時間開發：接續具名的 AI 代理工作階段

你可以使用具名工作階段和接續功能，把同一項開發分成好幾次持續進行，同時保留已經儲存的工作成果，並控制脈絡的成長幅度。本指南也會說明，接續後的工作階段能夠重建哪些內容。

## 開始並接續任務

具名工作階段會把可以重建的對話狀態保存到磁碟上。只要接續同一個工作階段，就能繼續進行它的任務；如果你需要一段獨立的對話，請另外開啟一個工作階段。

### 第 1 天：開始任務

```bash
octomind run --name auth-refactor
```

在你的專案中，明確說明任務和限制：

```text
Refactor the authentication module to support OAuth2. First inspect the current implementation,
identify the affected files, and propose a design. Wait for my approval before editing.
```

用工作階段指令結束這次工作：

```text
/exit
```

在你工作的過程中，訊息和狀態更新會持續寫入記錄，而正常結束時也會一併儲存工作階段的中繼資料。如果你突然關閉終端機，請不要指望背景工作或經驗萃取仍然能夠完成。

### 第 2 天：接續已儲存的脈絡

```bash
octomind run --resume auth-refactor
```

```text
Summarize the retained design decisions, inspect the current files for changes since our last sitting,
and continue with the implementation phase.
```

進行中的對話是從記錄重建出來的，其中包含壓縮檢查點和保留下來的知識。壓縮過的歷史會以摘要的形式回到模型脈絡中，而不是把每一則原始訊息都放回去。接續時如果沒有明確指定標籤，系統會還原先前儲存的角色；如果你提供了標籤，就代表你刻意改用那個角色。

### 第 3 天：快速接續

記不得確切的工作階段名稱？用 `--resume-recent`：

```bash
octomind run --resume-recent
```

這個指令會選取名稱中包含目前目錄名稱作為**以連字號分隔的片段**（例如 `-myproject-`）且最近修改的工作階段。像 `auth-refactor` 這樣的自訂名稱，可能完全比對不到；遇到這種情況，請改用 `--resume auth-refactor`。另外，名稱相同的不同目錄，也可能比對到同一批已儲存的工作階段。

要互動式挑選已儲存的工作階段，使用不帶值的 `--resume`（需要終端機）：

```bash
octomind run --resume
```

或列出所有工作階段：

```bash
octomind run
```

```text
/list
# Lists saved sessions with metadata including name, date, model, tokens, and cost.
# Paginated 15 per page — use "/list 2" for the next page.
```

## 設定脈絡管理

預設範本啟用自動壓縮。以下是出廠上限，從範本複製而來；在設定檔中，請把根層級欄位放在任何表格標題之前：

```toml
max_session_tokens_threshold = 300000

[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
```

| 欄位 | 預設值 | 意義 |
|---|---|---|
| `max_session_tokens_threshold` | `300000` | 脈絡上限，另受模型視窗扣除輸出保留量的限制；`0` 表示只用模型本身的限制 |
| `compression.threshold` | `120000` | 以絕對 token 數表示的基本自動觸發值；`0` 停用自動觸發資格 |
| `compression.knowledge_retention` | `25` | 保留的關鍵知識項目數；`0` 停用這些項目的裁剪 |
| `compression.analysis_findings_max_tokens` | `6000` | 保留分析發現的 token 預算；`0` 停用保留 |

基本觸發值在長時間的自主回合中會等比成長，並在真正的新使用者回合時重設。壓縮深度和時機也會考慮實測的成長量和預期節省。一般壓縮可以在代理工作時在背景執行；摘要在之後的回合邊界套用。接近脈絡上限時，會強制壓縮並等待完成。如果剩下的脈絡仍超過可用上限，請求會失敗，而不是送出過大的提示詞。

自動壓縮會保留正在進行的交流和啟用中的技能指引。`/done` 使用同一套壓縮機制作為明確的任務邊界：它可以把整個任務摺起來，且不保留注入的技能。兩條路徑都不保證每個細節都能在摘要中保留下來。壓縮模型在 `[compression.model]` 另外設定；完整機制請見[脈絡壓縮](../usage/08-compression.zh-tw.md)。

## 操作長時間的工作階段

檢視用量和目前脈絡中的訊息：

```text
/info
/context
/context large
```

`/context large` 篩選文字超過 1000 位元組的訊息。它檢視的是進行中的脈絡，不是整份歷史記錄。

### 完成任務或開始下一階段

```text
/done
```

`/done` 會強制進行壓縮，不必等到自動門檻或成本防護允許。在 CLI 工作階段中，你可以在指令後面接上下一個請求，系統會先完成壓縮，再把那段文字當作新的使用者訊息來處理：

```text
/done focus on the API layer and the migration plan
```

後面的文字不會影響壓縮摘要的方向。單獨的 `/done` 在壓縮後返回，不會結束工作階段。ACP 提示路徑也支援附加指示；WebSocket 指令訊息和 ACP 指令擴充呼叫使用一般處理程式，下一則提示詞應另外傳送。

設定中的 `reduce` 指令是另一個 ACP 轉換，與自動壓縮無關：

```text
/run reduce
```

只有當 `[[commands]]` 設定中有 `reduce` 項目（預設範本中就有）時才能使用。

### 相關任務分開在不同工作階段

用不同的工作階段平行處理相關任務：

```bash
# Main feature work
octomind run --name auth-refactor

# Bug found during refactoring
octomind run --name auth-bugfix-csrf

# Tests for the new feature
octomind run --name auth-tests
```

`/list` 檢視已儲存的工作階段；它不會切換對話。先結束目前的工作階段，再接續另一個：

```text
/exit
```

```bash
octomind run --resume auth-bugfix-csrf
```

要在互動式工作階段中重新開始，`/new` 接受選用的**顯示標題**並產生新的工作階段 ID。標題不是可用來接續的工作階段名稱：

```text
/new Investigate the CSRF bug
```

每個工作階段有獨立的對話狀態。它不會建立 Git 分支，也不會隔離工作目錄樹中的檔案。

### 搭配代理

大型任務時，把聚焦的研究委派出去，主工作階段則作為任務紀錄。在已設定預設範本的 `context_gatherer` 代理時，可以這樣要求：

```text
Use context_gatherer to inspect the authentication tests. Report what their assertions cover and identify
missing cases before we change the implementation.
```

代理設定、工具引數和執行行為請見[多代理委派](05-multi-agent-delegation.zh-tw.md)。

### 跨工作階段傳承知識

壓縮只會摘要單一工作階段的內容。新設定預設列出的 Besydr 外掛會儲存經過挑選、有依據的經驗，供之後跨工作階段取用，包括專案與角色紀錄以及全域使用者規則。Octomind 本身不做這件事：沒有這個外掛就沒有學習功能，它的設定在 Besydr 的設定中，不在 `config.toml`。

`/done` 會在對話被摺起之前告知外掛，讓經驗萃取可以從原始訊息開始。Besydr 也會在工作階段正常結束時萃取；突然關閉終端機可能讓用戶端在回報工作階段結束前就終止，那樣就不會從該工作階段萃取任何內容。

回想功能會針對目前的請求，在脈絡中加入一組數量有限的經驗。它不會把另一個工作階段的完整歷史複製到新的工作階段，也不保證每條經驗都被回想起來。外掛連上後，可在萃取後檢視儲存的經驗：

```text
/learning
/learning show 1
```

使用 `/learning` 回傳的索引。經驗如何形成、回想和淘汰，請見[跨工作階段學習](../usage/13-learning.zh-tw.md)和 [Besydr 的學習頁面](https://besydr.com/docs/learning)。

## 排解接續與壓縮問題

**為什麼 `/done` 說沒有東西可壓縮？** 它的候選範圍至少需要三則使用者／助理訊息（一般壓縮需要五則）。這是範圍的最小大小，不是尾端保留的訊息數。很短的對話，或任務已摺起後再次 `/done`，可能沒有符合資格的範圍。

**為什麼找不到我的工作階段？** `--resume NAME` 需要一個確實存在而且可以讀取的工作階段。請使用 `/list` 或挑選器中顯示的確切 ID，並沿用相同的 `OCTOMIND_DATA_DIR`；如果是自訂名稱，請明確使用 `--resume` 指定。要改用隔離的資料目錄，可以這樣做：

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --name auth-refactor
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --resume auth-refactor
```

**為什麼昨天的工具或工作不見了？** 接續重建的是對話狀態，不是正在執行的子行程。請重新建立需要的連線，並重新檢查停止時仍在執行的工作。如果希望下次選用動態 MCP 設定，結束前請先持久化；請見[動態 MCP 伺服器](06-dynamic-mcp-servers.zh-tw.md)。

**為什麼 AI 需要再次檢查檔案？** 因為儲存下來的對話狀態和壓縮摘要，描述的可能是比較舊的簽出內容。繼續工作之前，請先要求它檢查目前的檔案，尤其是在工作階段之外發生過變更的時候。

## 持久化參考

工作階段是只能附加的 `.jsonl.zst` 檔案（zstd 壓縮的 JSON 行），位於 Octomind 的 `sessions` 目錄下：

| 平台或覆寫 | 目錄 |
|---|---|
| macOS/Linux 預設 | `~/.local/share/octomind/sessions/` |
| Windows 預設 | `%LOCALAPPDATA%/octomind/sessions/` |
| 已設定 `OCTOMIND_DATA_DIR` | `$OCTOMIND_DATA_DIR/sessions/` |

接續會重播訊息紀錄以及 `SUMMARY`、`COMPRESSION_POINT`、`RESTORATION_POINT`、`KNOWLEDGE_ENTRY`、`COMMAND` 等標記。計畫和排程快照會還原各自的狀態。

| 已儲存的狀態 | 接續行為 |
|---|---|
| 訊息、工具呼叫與結果 | 套用壓縮／還原標記後重建目前檢視 |
| token 與費用統計 | 還原儲存的累計中繼資料和較新的用量紀錄 |
| 壓縮知識 | 重播保留的知識項目；摘要取代壓縮過的範圍 |
| 排程 | 還原最新的可讀 `SCHEDULE_SNAPSHOT` |
| 模型與角色 | 還原儲存的狀態，明確的啟動覆寫優先 |
| 圖片／影片附件 | 隨訊息紀錄序列化；在進行中脈絡的可用性取決於訊息保留 |

執行中的工作和動態伺服器註冊屬於執行期狀態。儲存對話不會重啟背景行程，也不會接續被中斷的工作流程執行。

實作：[工作階段重播](../../src/session/persistence.rs)、[壓縮](../../src/session/chat/conversation_compression/mod.rs)、[壓縮範圍](../../src/session/chat/conversation_compression/range.rs)，以及[預設設定](../../config-templates/default.toml)。

## 另請參閱

- [工作階段](../usage/05-sessions.zh-tw.md)
- [脈絡壓縮](../usage/08-compression.zh-tw.md)
- [適應性學習](../usage/13-learning.zh-tw.md)
- [動態 MCP 伺服器](06-dynamic-mcp-servers.zh-tw.md)
- [多代理委派](05-multi-agent-delegation.zh-tw.md)