# 工作階段：接續並保存代理對話

本指南說明如何從終端機開始、接續和檢視 Octomind 的 AI 代理對話，並讓對話跨多次執行持續保存。內容也涵蓋透過管線執行、背景運作、儲存的設定，以及 ACP 和 WebSocket 用戶端的進入點。

## 開始工作階段

```bash
# Default agent (assistant)
octomind run

# A tap agent from the registry
octomind run developer

# Read-only session: only tools marked read-only run
octomind run developer --readonly

# Named session
octomind run --name feature-auth

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6
```

不帶引數時，`octomind run` 會使用設定中的 `default` 值，也就是 `assistant`。指定名稱時，它代表設定中的某個角色；如果沒有這個角色，就代表同名的 tap 代理，例如 `developer` 會啟動 `developer` 代理。當設定中的角色和 tap 代理同名時，以角色為優先。標籤可以是某個命名空間的基本代理 `<namespace>`（例如 `developer`），或是私有 tap 的變體 `<namespace>:<variant>`（例如 `acme:reviewer`）；`<namespace>:default` 代表基本代理。

## 唯讀工作階段

`octomind run <name> --readonly`（以及 `octomind acp <name> --readonly`）啟動的工作階段，只提供、也只能執行 MCP `readOnlyHint` 註記為 true 的工具。沒有這項註記的工具一律視為可能變更資料；shell 執行器宣告 `readOnlyHint: false`，所以這種工作階段沒有 shell。它也不能委派工作，`/run` 和 `/workflow` 會被拒絕。你自己設定的指令碼仍然會執行，包括防護規則掛鉤、驗證器與管線、技能的 `validate` 指令碼，以及外掛。這個模式限制的是模型可以呼叫的工具，而不是這些指令碼。在程式碼模式下，目錄中只會包含唯讀工具。

工作階段的唯讀模式在整個生命週期中固定不變，接續時不論有沒有加旗標都會還原。如果在接續一個可寫入的工作階段時加上 `--readonly`，它之後就會一直保持唯讀。

## 接續工作階段

```bash
# Resume by name
octomind run --resume feature-auth

# Resume most recent
octomind run --resume-recent

# Pick a recent session interactively
octomind run --resume
```

在選單中按 Enter，即可接續所選的工作階段。按 Esc 會正常結束程式，不會啟動工作階段或建立工作階段記錄，也不會向模型傳送請求。若沒有已儲存的工作階段，`--resume` 會略過選單，直接建立新的工作階段。

如果名為 `feature-auth` 的工作階段已經存在，`--name feature-auth` 就會接續它。沒有明確指定標籤時，接續的工作階段會保留儲存的角色；明確指定標籤則可以改用其他角色。`--resume-recent` 會搜尋目前工作目錄的工作階段。單獨使用 `--resume` 需要互動式終端機，所以在指令碼中必須提供工作階段名稱。

列出儲存的工作階段，每頁顯示 15 個：

```text
/list
/list 2
```

在對話進行中開啟新的工作階段：

```text
/new
/new Auth Refactor
```

`/new Auth Refactor` 會替新工作階段設定顯示標題。如果只想替目前的工作階段改名，而不改變 `--resume` 或 `send` 使用的名稱，請用 `/rename`；不帶引數執行可以清除標題：

```text
/rename Auth Refactor
/rename
```

## 輸出格式

| 模式 | 行為 |
|------|----------|
| 互動（不加 `--format`，且在 TTY 中） | 支援色彩、Markdown 和動畫的終端機工作階段 |
| `--format plain` | 從 stdin 讀取提示詞並以非互動方式執行；stdin 透過管線傳入時會使用非互動的呈現方式 |
| `--format jsonl` | 以非互動方式執行，不論是否在 TTY 中，都輸出結構化的 JSON Lines，適合自動化 |

要透過管線傳入非空白的提示詞，而不是把它當成位置引數：

```bash
printf '%s\n' 'Explain the authentication module.' | octomind run developer --format plain
printf '%s\n' 'List the project entry points.' | octomind run --format jsonl > session-events.jsonl
```

即使沒有加 `--format`，只要 stdin 是管線，也會以非互動方式運作。JSONL 是一連串事件的串流，而不是單一的 JSON 結果。plain 模式是依據 stdin 判斷是否在終端機中，它並不是無條件移除色彩的旗標。

如果要用結構定義限制最終回應的格式，請見[結構化輸出](11-structured-output.zh-tw.md)中的 `--schema` 範例。

## 常駐模式

讓工作階段在背景持續執行，以便其他行程把訊息注入其中：

```bash
printf '%s\n' 'Wait for further instructions.' | \
  octomind run --name ci-watcher --daemon --format jsonl > ci-watcher.jsonl 2> ci-watcher.err &
```

用 `octomind send` 傳送訊息給它：

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Summarize your progress."
```

shell 的 `&` 會把這個行程放到背景執行，而 `--daemon` 會讓它在回合結束後繼續監聽。請等啟動完成後再傳送訊息。`send` 成功只表示訊息已經送達，不代表模型已完成工作。即使在常駐模式下，非 TTY 的 stdin 也必須包含提示詞；把 `/dev/null` 接給它會出現空白輸入錯誤。

當 stdin 是終端機時，`--daemon --format jsonl` 可以不帶初始提示詞啟動。在終端機上只加 `--daemon` 而不加 `--format`，則會進入互動輸入流程。如果是無人看管的用途，建議採用上面明確以管線傳入的寫法。

webhook 的整合方式請見[常駐程式與掛鉤](../integration/03-daemon-and-hooks.zh-tw.md)。

## 工作階段指令

Octomind 會執行它認得的斜線指令。其中有些指令，例如 `/done`、`/run` 和 `/prompt`，可能會呼叫模型。在 CLI 中，不認得的指令會當成一般輸入送給模型。各指令的引數詳見[工作階段指令參考](../reference/02-session-commands.zh-tw.md)。

| 介面 | 指令和具體範例 |
|---------|--------------------------------|
| 生命週期 | `/help`、`/exit`、`/quit`、`/clear`、`/list 2`、`/new Auth Refactor`、`/rename Auth Refactor` |
| 監控 | `/status`、`/info`、`/report`、`/loglevel debug` |
| 模型和行為 | `/model octohub:auto`、`/role assistant`、`/effort high`、`/prompt` |
| 脈絡和壓縮 | `/done`、`/context tool`、`/context large` |
| 回覆 | `/reply`、`/reply 2`、`/reply parser fix`、提示行首的 `>` |
| 媒體和剪貼簿 | `/image screenshot.png`、`/video demo.mp4`、`/copy all` |
| 工具和規劃 | `/mcp`、`/run`、`/plan`、`/skill`、`/schedule` |
| 帳號、學習和檢視 | `/usage`、`/login`、`/share`、`/analyze`；搭配 Besydr 外掛時另有 `/learning list` |

`/?` 是 `/help` 的別名。

`/status` 是活動狀況儀表板：預設畫面很精簡，只顯示代理、MCP 背景工作和指令監看中正在進行的項目。用 `/status agents`、`/status monitors` 或 `/status jobs` 可以查看單一類別的完整內容。顯示的狀態僅限目前的行程和工作階段。

舉例來說，可以這樣查看可用的工具、目前的計畫和背景活動：

```text
/mcp
/plan
/status agents
/status monitors
/status jobs
```

`/run`、`/prompt`、`/skill` 和 `/schedule` 不帶引數時，會列出可用的項目。`/plan` 顯示計畫；只有外掛能變更它。`/share` 會上傳紀錄，讓你透過連結查看。`/analyze` 從本機回送位址把紀錄提供給瀏覽器檢視器，所以不會上傳任何東西。

`/workflow` 會列出 tap 工作流程；`/workflow <name> <input>` 會執行其中一個：它呼叫 `octomind workflow <name> --format jsonl`，把輸入從 stdin 傳入，並回傳最後一個步驟的輸出。檔案格式和 CLI 範例請見[工作流程](09-workflows.zh-tw.md)。

## 回應回覆的一部分

`/reply` 讓你針對先前的助理回覆逐點回應。它會把那則回覆以 Markdown 引用的形式放到下一則提示詞開頭，你只要刪掉不需要的行，再在下面輸入回應即可：

```text
/reply
```

修剪之後的提示詞可能像這樣：

```text
> Fixed the parser and added a regression test.
> Should I also update the CLI docs?

Yes, update the docs too.
```

`/reply 2` 引用最新回覆之前的那一則，`/reply parser fix` 引用包含這些字詞的最新回覆。在 `/reply ` 之後按 Tab，可以從選單中挑選：每一列會顯示回覆的傳送時間、長度和開頭內容，讓你依內容而不是編號來選。

如果只想引用某一行而不是整則回覆，請在提示詞行首輸入 `>`。選單會列出最近回覆中的各行，最新的排在最前面；繼續打字可以縮小範圍，按 Enter 插入反白的那一行。再輸入一次 `>` 可以挑選下一行，然後寫下你的回應。按 Esc 關閉選單。完整的行為說明請見 [`/reply`](../reference/02-session-commands.zh-tw.md#reply-nwords)。

## 費用監控

追蹤 token 用量和花費：

```text
/info
/report
```

`/info` 顯示：

- token 數量（輸入、輸出、快取、推理）
- 工作階段的累計費用；詳細的用量分析由 `/report` 提供
- 工作階段在過去 24 小時、過去 7 天和本月的費用與 token 數
- 估計因快取而節省的費用
- 每個工具、每則回應、每個請求（輸入）和每次壓縮的平均 token 數（只有數值不為零時才顯示）
- 快取標記統計（系統、工具、內容標記，以及未快取的 token）
- 壓縮統計（曾經發生壓縮時）
- 請求和回合的耗時，以及每個回覆了狀態請求的外掛各一個區塊

外掛自身呼叫模型的費用明細，也會以 `supervisor_accounting` 記錄在工作階段的費用紀錄中。

要設定美元門檻，請在任何資料表標頭之前編輯下面這兩個根層級的鍵（預設值都是 `0.0`，表示停用）：

```toml
max_session_spending_threshold = 5.0
max_request_spending_threshold = 1.0
```

超過工作階段門檻時，系統會詢問終端機使用者是否繼續，接受後檢查點會重新計算；透過管線輸入以及在 ACP 或 WebSocket 中則自動拒絕。超過請求門檻時，目前請求的後續工作會停止。這些檢查依據的是已經記錄的花費，因此某次供應商呼叫可能在下一次檢查之前就超過門檻。

## 人的時間與精力

`/report` 也會估計這個工作階段花費了*你*多少成本：佔用了多少工時，以及消耗了多少精力。`/report day`、`/report week` 和 `/report month` 會分別彙整從當地午夜、本週一或本月 1 日起的互動式 CLI 工作階段，並按日期和專案列出；加上 `here` 則只計算目前的專案。

```text
/report
/report day
/report week here
/report month
```

在每個請求的資料中，`human` 是它佔用你的時間，`DHE` 是以「深度工作小時當量」表示的精力（1 DHE 相當於 AI 出現之前一小時的專注寫程式；每日預算為 4 DHE），`lines` 是這次執行變更的程式行數，`read` 是你在下一則訊息之前花在閱讀上的時間比例；最後一則回答會顯示 `unread`。表格下方的幾行把你的時間分成程式碼審查、對話或行為檢查，以及等待，並列出警示旗標。

### 為什麼兩個數字

當代理負責寫程式時，你的工作從撰寫轉為下指示和審查，時間就不再是衡量心力的良好指標：花一小時審查代理的產出，比自己寫一小時程式更累人，而等代理跑一小時則輕鬆得多。工時表需要的是時數（**時間**），而限制你能做多少事的是消耗量（**精力**）。你可能只記了 8 小時，但中午時精力就已經達到每日預算。

這方面的自我回報並不可靠：在一項隨機試驗中，使用 AI 的開發者速度慢了 19%，卻認為自己快了 20%（METR 2025）。因此這兩個數字都是從工作階段紀錄計算出來的，而不是詢問使用者。

### 時間如何估計

每一則真正由使用者送出的訊息都會開啟一個回合。代理的執行時間算到你下一次輸入之前它最後一則助理訊息或工具訊息為止；斜線指令和注入的系統訊息不算回合。

1. **回合估計值。** 以每分鐘 238 個英文單字的速度閱讀上一次執行的可見文字（Brysbaert 2019），以每分鐘 6.7 行（約每小時 400 行，Cohen 2006）審查變更的程式行，以每分鐘 52 個單字的速度打字輸入（Dhakal et al. 2018），再加上 `think_overhead_min`。
2. 一次輸入之前的**作用時間**是上一次執行結束後的間隔，上限是估計值的 `deliberation_factor` 倍。間隔更長表示你離開了或在忙別的事；間隔很短（例如直接貼上內容）則照實計算。工作階段的第一次輸入從開啟工作階段時起算。最後一次執行之後，還會加上閱讀其文字的時間，因此在回答出現後立刻執行 `/report` 時，這段時間已經計入；它變更的程式行在你送出下一則訊息之前仍標示為 `unread`。
3. **重疊。** 人的注意力一次只能放在一件事上。當多個平行工作階段的作用區間重疊時，該分鐘會平均分配給這些工作階段。
4. **等待。** 沒有任何作用區間、但有執行正在進行的時間算作等待，不過只計算在該工作階段最後一次輸入之後的 `attention_window_min` 以內。長時間的自主執行，計入的是你啟動和審查它的時間，而不是它的執行時間。既沒有作用區間也沒有等待的時間視為閒置，不予計算。

工作階段的時間是它的作用分鐘加上等待分鐘，在每日合計中同一分鐘絕不重複計算。因為精力預算和旗標是以日為單位，期間報表會逐日計算。專案取自工作階段名稱中的目錄名稱（`YYMMDD-<project>-HHMM-<id>`）；用自訂 `--name` 啟動的工作階段自成一個專案。

### 程式碼審查或行為檢查

你讀了什麼是實際量測出來的，而不是假設的。下一則訊息之前的時間，會先用來扣除閱讀代理文字、做決定和打字所需的時間（包含 `deliberation_factor` 的寬限）；剩下的時間才算作閱讀變更的程式碼，上限是以每小時 400 行讀完所需的時間。如果大幅變更後你很快簡短回覆，那就是**行為檢查**：你信任結果、實際執行它，或只讀摘要，`read` 會偏低；回覆間隔長則是**程式碼審查**，最高顯示 100%。你自己知道做的是哪一種；報表會並列兩者，選擇行為檢查不會被標記。

### 精力如何估計

閱讀程式碼的分鐘數按 `review_weight` 加權；對話、撰寫規格和行為檢查的權重是 1；照看執行中工作的等待時間按 `wait_weight` 加權。在平行工作階段之間切換時，如果中間沒有休息 10 分鐘，每次切換會耗費 `switch_cost_dhe`。

審查的權重高於撰寫，因為驗證產出屬於需要持續警覺的工作：偵測能力會在 15 到 30 分鐘內下降，而且這種工作費力又帶有壓力，並非被動的活動（Mackworth 1948；Warm, Parasuraman & Matthews 2008）。監看自動化系統往往比自己動手更困難（Bainbridge 1983）。生成式 AI 把心力從產出轉移到驗證（Lee et al. 2025），驗證負擔部分解釋了使用 AI 程式助理時，壓力和疲勞為何會跨任務累積（When Help Hurts, CHI 2026）；超出自身能力範圍地監督 AI 工具，會造成一種特有的心智疲勞（「AI 腦炸」，Bedard et al. 2026）。

4 DHE 的預算依據的是：頂尖表現者在刻意練習中每天大約能維持 4 小時（Ericsson, Krampe & Tesch-Römer 1993）。以預設權重計算，1.5 小時的規格撰寫加上 1.25 小時的審查就會達到這個上限。

### 旗標

| 旗標 | 顯示時機 | 依據 |
|------|------------|-------|
| `rubber-stamp`（列） | 某次執行變更了 50 行以上，而下一則訊息在閱讀代理文字並回覆所需時間的 30% 以內就送出 | 任務越久，對代理產出投入的注意力越低（Catalan et al. 2026） |
| 深度區塊 | 作用區間連續超過 90 分鐘，中間沒有 10 分鐘的休息 | 審查時段以 60 到 90 分鐘為宜（Cohen 2006）；休息 10 分鐘可以重置累積的壓力（Microsoft WorkLab 2021） |
| 超出預算 | 精力超過 4 DHE | Ericsson, Krampe & Tesch-Römer 1993 |

rubber-stamp 並不是行為檢查：它表示一次大幅變更在連摘要都不可能讀完之前就通過了，而這正是疲勞讓 bug 溜過去的時候。

### 校準

閱讀、審查和打字速度，以及旗標門檻，都是固定的研究數值。六個 `[timing]` 鍵（見[設定參考](../reference/03-config-reference.zh-tw.md#timing)）則只是起始的估計，應該依個人情況調整：

1. 在 5 到 10 個工作日中，每次切換任務就切換計時器，手動記錄每個任務的時間，並在一天結束時記下疲勞分數（NASA-TLX 或 1 到 10 分）。
2. 調整 `think_overhead_min`、`deliberation_factor` 和 `attention_window_min`，直到 `/report day` 顯示的工作階段時間和你的紀錄相符；目標是每個任務的誤差中位數在 15% 以內。
3. 對話和撰寫規格的權重固定為 1，再用疲勞分數擬合 `review_weight`、`wait_weight` 和 `switch_cost_dhe`。

### 限制

- 工作階段以外的工作（閱讀文件、在 IDE 中審查、開會）無法得知。
- 變更行數是代理自己的行號式編輯器（octofs 的 `text_edit`、`batch_edit`）回報的數字。代理只是讀取的 diff（例如在 shell 中執行 `git diff`）不計算，透過 `shell` 寫入或整個建立的檔案也看不到。
- 閱讀和打字速度是群體平均值；複雜的程式碼讀起來會比每小時 400 行更慢。
- `/report day` 只計算由人從互動式 CLI 操作的工作階段。tap 執行、工作流程步驟、單次的 `octomind run` 提示詞，以及 ACP 和 WebSocket 工作階段都不列入，因為這些提示詞往往來自另一個代理；這也會排除在 ACP 編輯器中打字的人。在這個標記功能推出之前最後一次使用的工作階段同樣不列入。
- 精力權重是假設值而非量測值，而且這個單一數字把執行功能的負荷（審查、規格）和其他疲勞混在一起。
- 這些估計適合用於自我回報和訂定團隊工作規範。如果拿來逐分鐘監控，人的行為會改變，它量到的就不再是它聲稱要量的東西。

### 參考文獻

- Bainbridge, L. (1983). Ironies of automation. *Automatica*, 19(6), 775–779.
- Bedard, J., Kropp, M., Hsu, M., Karaman, O. T., Hawes, J., & Kellerman, G. R. (2026, March). When using AI leads to "brain fry". *Harvard Business Review*. <https://hbr.org/2026/03/when-using-ai-leads-to-brain-fry>
- Brysbaert, M. (2019). How many words do we read per minute? A review and meta-analysis of reading rate. *Journal of Memory and Language*, 109, 104047.
- Catalan, C. R., Dizon, L. M., Monderin, P. N., & Kuang, E. (2026). "I'm not reading all of that": Understanding software engineers' level of cognitive engagement with agentic coding assistants. CHI 2026 Workshop on Tools for Thought. <https://arxiv.org/abs/2603.14225>
- Cohen, J. (2006). *Best Kept Secrets of Peer Code Review*. SmartBear Software (Cisco case study).
- Dhakal, V., Feit, A. M., Kristensson, P. O., & Oulasvirta, A. (2018). Observations on typing from 136 million keystrokes. *CHI 2018*.
- Ericsson, K. A., Krampe, R. T., & Tesch-Römer, C. (1993). The role of deliberate practice in the acquisition of expert performance. *Psychological Review*, 100(3), 363–406.
- Lee, H.-P., et al. (2025). The impact of generative AI on critical thinking: Self-reported reductions in cognitive effort and confidence effects from a survey of knowledge workers. *CHI 2025*.
- Mackworth, N. H. (1948). The breakdown of vigilance during prolonged visual search. *Quarterly Journal of Experimental Psychology*, 1(1), 6–21.
- METR (2025). Measuring the impact of early-2025 AI on experienced open-source developer productivity. <https://arxiv.org/abs/2507.09089>
- Microsoft WorkLab (2021). Research proves your brain needs breaks.
- Warm, J. S., Parasuraman, R., & Matthews, G. (2008). Vigilance requires hard mental work and is stressful. *Human Factors*, 50(3), 433–441.
- When help hurts: Verification load and fatigue with AI coding assistants (2026). *CHI 2026*. <https://doi.org/10.1145/3772318.3791176>

## 調整模型和行為

有幾個指令可以只改變執行期設定，而不更動全域設定：

- `/model <provider:model>` 切換目前使用的模型，並**存入工作階段檔案**，接續時會還原。全域設定不受影響。
- `/effort <level>` 設定這個工作階段的推理力度（`none`、`low`、`medium`、`high`、`xhigh`、`max`），同樣會存入工作階段檔案。它對應 `reasoning_effort` 設定欄位，不具思考能力的模型會忽略它。詳見[設定](03-configuration.zh-tw.md)。
- `/loglevel <none|info|debug>` 只改變目前執行中工作階段的紀錄詳細程度，**絕不**存入工作階段檔案或全域設定。

```text
/model octohub:auto
/effort high
/loglevel debug
```

## 多模態（視覺）

附加圖片讓 AI 分析：

```text
/image screenshot.png
Explain the error shown in this screenshot.
```

指定一個存在的圖片路徑。如果圖片已經複製到系統剪貼簿，可以不帶路徑直接附加：

```text
/image
Describe this image.
```

支援的圖片格式有 PNG、JPEG、GIF 和 WebP。超過 5 MiB 的圖片會被拒絕，圖片也會自動縮小到 1568x1568 以內。

附加影片：

```text
/video demo.mp4
Summarize the actions in this video.
```

指定一個存在的影片路徑。`/video` 一定要提供路徑；不帶引數時，在檢查模型能力之後不會附加任何內容。支援的影片格式有 mp4、mov、avi、webm、mkv、m4v 和 3gp。超過 100 MiB 的影片會被拒絕。在互動模式中按 `Ctrl+V` 也可以附加複製的影片檔案或剪貼簿中的圖片。

附件會排入你的**下一則**訊息，不會立即送出；能否處理圖片或影片取決於目前使用的模型。請用 `/model` 查看，或切換到支援視覺的模型。

## 脈絡管理

工作階段變大之後，可以管理脈絡以控制費用：

| 指令 | 效果 |
|---------|--------|
| `/done` | 強制壓縮脈絡；搭配 Besydr 外掛時也會開始萃取經驗 |
| `/context` | 檢視目前脈絡（同 `/context all`） |
| `/context all` | 顯示所有訊息 |
| `/context assistant` | 只顯示助理訊息 |
| `/context user` | 只顯示使用者訊息 |
| `/context tool` | 只顯示工具訊息 |
| `/context large` | 顯示內容超過 1000 個 UTF-8 位元組的訊息 |

如果指定了無法辨識的篩選條件，會回傳錯誤並列出有效的篩選條件。

工作階段變大時也會自動壓縮，詳見[壓縮](08-compression.zh-tw.md)。

```text
/context large
/done
/learning list    # only with the Besydr plugin
```

`/done` 不受自動壓縮門檻限制，執行後工作階段仍保持開啟。搭配 Besydr 外掛時，系統會以壓縮前的對話紀錄非同步萃取經驗，因此學習清單可能不會立即更新。

## 專案指示

`AGENTS.md` 的載入機制和專案指示範例請見[設定](03-configuration.zh-tw.md#專案指示和範本變數)。

## 連接 ACP 或 WebSocket 用戶端

讓 ACP 用戶端透過 stdio 啟動下面這個指令：

```bash
octomind acp developer --name editor-session
```

ACP 會在用戶端要求時建立工作階段。用戶端的生命週期請見 [ACP 協定](../integration/02-acp-protocol.zh-tw.md)。要讓用戶端連線，可以啟動 WebSocket 伺服器：

```bash
octomind server developer --host 127.0.0.1 --port 8080
```

瀏覽器用戶端的確切來源必須列入允許清單，例如：

```bash
octomind server --allow-origin http://localhost:3000
```

工作階段和訊息的 JSON 資料格式請見 [WebSocket 伺服器](../integration/01-websocket-server.zh-tw.md)。哪些指令可用、對生命週期有何影響，取決於傳輸方式；本指南中的互動操作紀錄是以 CLI 為例。

## 工作階段儲存

工作階段儲存在 `~/.local/share/octomind/sessions/`（Windows 上是 `%LOCALAPPDATA%\octomind\sessions\`）。每個工作階段是一個只會附加寫入、以 zstd 壓縮的 JSONL 紀錄檔，檔名是 `<session_name>.jsonl.zst`。每一行都是獨立的 zstd 訊框，記錄對話訊息、工具呼叫、費用與 token 快照，以及壓縮標記，因此檔案會隨工作階段增長，而不是整個重寫。

`OCTOMIND_DATA_DIR` 可以改變上層的資料目錄。重新啟動之後，執行期的行程、監看和 MCP 連線都需要重新初始化；儲存下來的對話並不會保存執行中的行程。

`octomind run` 和 `/new` 以 `YYMMDD-<basename>-HHMM-<word>-<word>` 格式產生工作階段名稱，例如 `261226-project-1539-red-power`。其中 `basename` 是工作目錄的最後一層目錄名稱。可用 `--name` 指定名稱。指令碼可將傳回的 `session_id` 傳給 `--resume`。舊名稱維持不變，仍可使用。

備份或搬移工作階段時，請一併包含 `sessions/handles/`（配置計數器）和 `sessions/archive/`（封存的訊息、索引和區塊名稱對應）。它們是需要保存的狀態，不是可以丟棄的快取。

如果要檢查儲存的工作階段，請接續它並開啟本機檢視器：

```bash
octomind run --resume feature-auth
```

```text
/analyze
```

如果已經安裝 `zstd`，可以先解壓縮紀錄檔，再交給文字工具處理（以下是 Unix 的預設路徑）：

```bash
zstd -dc ~/.local/share/octomind/sessions/feature-auth.jsonl.zst
```

## 疑難排解

**為什麼回應停了？** 用 `/info` 查看已記錄的花費，用 `/status` 查看進行中的工作。要取消目前的操作，請按 `Ctrl+C`；要離開互動輸入，請用 `/exit` 或 `Ctrl+D`。

**為什麼 `send` 說沒有執行中的工作階段？** 只有儲存下來的工作階段檔案是不夠的。請先啟動或接續一個具名工作階段，等它初始化完成，再從同一台機器、同一個使用者的執行環境傳送。

**為什麼附件被拒絕？** 請檢查路徑、檔案大小，以及目前模型是否支援圖片或影片。先附加檔案再送出文字；只有附加並不會要求模型回答。

## 另請參閱

- [角色](06-roles.zh-tw.md)
- [工作階段指令參考](../reference/02-session-commands.zh-tw.md)
- [壓縮](08-compression.zh-tw.md)
- [常駐程式與掛鉤](../integration/03-daemon-and-hooks.zh-tw.md)
