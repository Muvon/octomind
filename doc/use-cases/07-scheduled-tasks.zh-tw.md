# 排程 AI 代理任務與定時訊息

使用內建的 `schedule` 工具或 `/schedule` 指令，在執行中的工作階段裡設定提醒、定期檢查和後續工作。本指南涵蓋互動式排程、常駐程式運作，以及接續已儲存的排程。

## 開始使用

啟動互動式工作階段並直接新增提醒：

```bash
octomind run --name project-monitor
```

```text
/schedule add when="in 5m" message="Remind me to check the build" description="Build reminder"
/schedule
```

在互動式 CLI 工作階段中，你的角色會取得 `orchestration` 伺服器的 `schedule` 和 `monitor` 工具，除非該角色是用 `tap create` 建立的，或你的全域 `mcp.allowed_tools` 排除了它們。非互動、ACP 和 WebSocket 工作階段只給角色授權的工具；預設的 `assistant` tap 代理包含 orchestration。`/schedule` 會直接派送給排程器，不需要 AI 呼叫工具。

對 AI 工具而言，`command="add"` 需要 `message`。同時省略 `when` 和 `every` 時，預設為下次閒置時執行一次。定時的 `every`（例如 `"10m"`）還需要用 `when` 指定第一次觸發的時間。

## 排程後續工作

以下的對話示範提示詞和 AI 呼叫工具時使用的引數，並不是可以直接執行的 shell 指令。排程訊息會進入工作階段的收件匣（待處理訊息的佇列），等回應迴圈有空時才處理，不會打斷正在生成中的模型回應。它會保留「來自排程」的中繼資料，也不會取代使用者目前交付的任務。

### 基本：下次閒置時觸發（預設）

最簡單的排程完全沒有時間：工作階段一進入閒置就觸發（沒有執行中的 tap 或分離的 shell 工作）：

```text
> When you're done with the current work, summarize everything we did today

AI calls: schedule(command="add",
          message="Summarize all changes made in this session today",
          description="Daily summary")

# 'when'/'every' omitted -> defaults to when="idle"
# Fires once the session becomes idle, then is removed
```

### 基本：定時提醒

```text
> Schedule a reminder in 30 minutes to check the CI build

AI calls: schedule(command="add", when="in 30m",
          message="Check the CI build status and report any failures",
          description="CI build check")

# 30 minutes later, the message fires automatically
# AI processes it: reads CI status, reports results
```

### 依時刻排程

```text
> At 3pm, summarize everything we've done today

AI calls: schedule(command="add", when="3:00pm",
          message="Summarize all changes made in this session today",
          description="Daily summary")
```

如果今天那個時間已經過了，就在明天觸發。

### 指定日期時間

```text
> On March 30th at 10am, remind me to deploy the release

AI calls: schedule(command="add", when="2030-03-30 10:00",
          message="Time to deploy the release. Run the deployment checklist.",
          description="Release deployment")
```

### 閒置時重複

用 `every="idle"` 讓它在**每次**閒置時觸發，而不只是第一次：

```text
AI calls: schedule(command="add", every="idle",
          message="Remind me to commit; remove this schedule once I have committed.",
          description="Commit nudge")
# Re-fires each time the session returns to idle, until removed
```

閒置排程不能和指定時間混用：把時間型的 `when`（例如 `"in 5m"`）和 `every="idle"` 一起傳入，或把時間型的 `every` 和 `when="idle"` 一起傳入，都會遭到拒絕並回傳錯誤。請讓兩個欄位都使用 idle 關鍵字，或省略你不需要的欄位。

### 定期檢查

如果要定期重複，請直接使用 `every`，而不是要求模型在每次觸發時再建立一個新的單次排程：

```json
{
  "command": "add",
  "when": "in 10m",
  "every": "10m",
  "message": "Check the CI build status. Report failures. If the build is finished, list schedules and remove the entry described as CI watch.",
  "description": "CI watch"
}
```

角色需要有能查看你 CI 服務的工具；排程只負責送出後續訊息，並不提供這些工具。重複的排程會保有固定的 ID，持續執行到被移除，或改成單次排程為止。如果處理進度落後，下一次觸發會直接跳過錯過的間隔，而不是一口氣補發。每一個定期任務都要附上停止條件。

即時的行程輸出請用 `monitor` 工具而不是計時器；請見[事件驅動代理](02-event-driven-agent.zh-tw.md)。分離的 shell 工作本來就會透過收件匣回報完成。

## 管理排程

使用 `list` 回傳的 ID；下面對話中的 ID 是範例，請換成你自己的。

```text
> What's scheduled?

AI calls: schedule(command="list")
# Shows all pending entries with IDs, trigger times, and countdown

> Cancel the deployment reminder

AI calls: schedule(command="remove", id="abc12345")

> Push the build check back to 20 minutes

AI calls: schedule(command="edit", id="def67890", when="in 20m")

> Stop the daily standup reminder from repeating, but keep its next firing

AI calls: schedule(command="edit", id="ghi13579", every="none")
# every="none" (or every="off") clears the interval, turning a recurring entry into a one-shot
```

### 直接控制：`/schedule` 斜線指令

同樣的操作也以工作階段指令提供，所以你不必經由 AI 就能列出、新增、編輯和移除排程：

```text
/schedule
/schedule add message="summarize what we just did"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup" every="24h" description="daily"
/schedule add every="idle" message="Remind me to commit; remove this schedule once I have committed."
/schedule edit abc12345 when="in 1h"
/schedule edit abc12345 every="none"
/schedule remove abc12345
```

多個單字的值必須加引號（`when="in 1h 30m"`、`message='hello world'`）。完整參考請見[工作階段指令](../reference/02-session-commands.zh-tw.md)。

## 讓常駐程式持續執行

搭配常駐模式可執行長時間的自動化工作流程。如果你照著快速入門做，請先結束互動式工作階段，再重用它的名稱：

```text
/exit
```

```bash
# Keep this process running; send follow-up messages from another terminal.
printf '%s\n' 'Wait for my monitoring instructions.' | \
  octomind run assistant --name project-monitor --daemon --format jsonl
```

接著用 `octomind send` 透過工作階段 socket 傳送設定訊息：

```bash
octomind send --name project-monitor \
  'Schedule a reminder in 30 minutes, repeating every 30 minutes, to review project progress. Stop when I ask.'
```

AI 可以新增一個 `when="in 30m"` 且 `every="30m"` 的項目。`--daemon` 工作階段不論排程佇列如何都會持續存活，因此會一直觸發下去。`octomind send` 如何連到執行中的工作階段，請見[常駐程式與掛鉤](../integration/03-daemon-and-hooks.zh-tw.md)。

## 持久化與常見問題

**關閉 Octomind 後排程還會執行嗎？** 不會。排程的變更和觸發會以盡力而為的方式寫入 `SCHEDULE_SNAPSHOT` 到工作階段的壓縮 `.jsonl.zst` 記錄。接續時會還原最新的可讀快照，但行程停止期間不會執行任何工作。依名稱接續：

```bash
octomind run --resume project-monitor
```

**為什麼管線執行不結束？** 沒有 `--daemon` 時，只要還有排程、監看、tap 執行或分離的 shell 工作，非互動執行就會等待。因此定期排程可能讓它永遠存活。互動式工作階段和常駐執行的存活與排程佇列無關。用 `/schedule` 或 `schedule(command="list")` 取得的 ID 移除不要的重複排程。

**為什麼 `every="10m"` 被拒絕？** 加上 `when="in 10m"` 指定第一次觸發。不要把時鐘時間和 `every="idle"` 併用，也不要把 `when="idle"` 和定時間隔併用。一天用 `24h`；`1d`、`1w` 和 `10min` 都是無效的。

**為什麼閒置重複一直送出提示詞？** 它可以在自己的回應結束後再次觸發；它是自主迴圈，不是計時器。移除它，或用 `edit ... every="none"` 只保留下一次閒置觸發。

**可以把定時項目改成閒置項目嗎？** 可以，`edit` 接受 `when="idle"`。如果該項目依計時器重複，還要傳入 `every="idle"` 或 `every="none"`：

```text
/schedule edit abc12345 when="idle"
/schedule edit def67890 when="idle" every="idle"
```

**使用哪個時區？** 執行中行程的本地時區。已過去的當日時刻會移到明天；過去的指定日期時間視為已到期。無法唯一解析的本地時間會被拒絕。

ACP 和 WebSocket 也有排程／收件匣監看，用來傳送定時和閒置項目。請保持其工作階段連線或行程存活；排程不是外部的 cron 服務。

## 時間格式參考

| 格式 | 範例 | 說明 |
|--------|---------|-------------|
| 閒置 | `idle` | 工作階段下次閒置時觸發（沒有執行中的 tap 或 shell 工作） |
| 立即 | `now` | 在排程器下一次週期觸發 |
| 相對 | `in 5m` | 從現在起幾分鐘 |
| 相對 | `in 2h` | 從現在起幾小時 |
| 相對 | `in 1h30m` | 小時和分鐘組合 |
| 相對 | `in 90s` | 從現在起幾秒 |
| 相對 | `in 2h 30m 10s` | 完整組合（空格可省略） |
| 今天的時間 | `9am` | 只寫小時，12 小時制（分和秒預設為 0） |
| 今天的時間 | `15:30` | 24 小時制（已過則為明天） |
| 今天的時間 | `3:30pm` | 12 小時制（已過則為明天） |
| 絕對 | `2030-03-30 15:30` | 確切的日期和時間 |

相對時間長度只接受 **h**（小時）、**m**（分鐘）和 **s**（秒），可任意組合（`90s`、`10m`、`1h30m`、`2h 30m 10s`）。沒有天或週的單位，`1d` 是無效的。

重複項目的 `every` 欄位使用相同的 `h`/`m`/`s` 時間長度語法（例如 `every="10m"`、`every="1h30m"`）；先在 `when` 觸發，之後依該間隔重複。`every="idle"` 則是每次閒置時重複。

實作：[排程指令與傳送](../../src/mcp/orchestration/schedule/core.rs)、[時間解析與重複](../../src/mcp/orchestration/schedule/storage.rs)，以及[斜線指令解析](../../src/session/chat/session/commands/schedule.rs)。

## 另請參閱

- [工作階段指令](../reference/02-session-commands.zh-tw.md)
- [常駐程式與掛鉤](../integration/03-daemon-and-hooks.zh-tw.md)
- [事件驅動代理](02-event-driven-agent.zh-tw.md)
- [長時間開發](08-long-running-development.zh-tw.md)