# 常駐模式與 Webhook 掛鉤：執行背景 AI 代理

讓 Octomind 以常駐工作階段的形式執行，回應外部事件，並用 `octomind send` 或 HTTP webhook 掛鉤把工作排入佇列。本指南適合撰寫自動化流程的人。

## 常駐模式

從終端機啟動一個處理完後保持存活、接受注入訊息的工作階段：

```bash
octomind run --name ci-watcher --daemon --format jsonl
```

| 旗標 | 用途 |
|------|---------|
| `--name` | 選用。沒有時工作階段得到自動產生的名稱。若要用 `octomind send` 注入訊息，請給穩定名稱。 |
| `--daemon` | 第一回合後保持工作階段存活，等待注入訊息。 |
| `--format <plain\|jsonl>` | stdin 為終端機時選擇非互動輸出。建議程式化取用者用 `jsonl`；`plain` 也行。 |
| `--hook <NAME>` | 啟用設定的 webhook 監聽器。可重複。 |

`--daemon` 在非互動迴圈中生效。傳入任何 `--format` 值或 stdin 不是 TTY 時工作階段為非互動。所以從終端機請傳 `--format plain` 或 `--format jsonl`；管線 stdin 時 `--format` 可省略。

管線、服務或背景 shell 工作要提供非空的初始提示詞。行程在啟動監聽器前讀 stdin 到 EOF；即使帶 `--daemon`，`/dev/null` 和空管線也會失敗。`--daemon` 讓行程存活但不與終端機分離：

```bash
printf '%s\n' 'Wait for CI events and summarize each event.' | \
  octomind run --name ci-watcher --daemon --format jsonl >ci-watcher.jsonl 2>ci-watcher.log &
ci_watcher_pid=$!
```

用完該背景行程後，從同一 shell 停掉它：

```bash
kill -TERM "$ci_watcher_pid"
```

在 Unix 上，收到 SIGTERM 時，行程會清理 MCP 伺服器並以狀態 130 結束。這是終止行程，不是請它完成目前的 AI 回合；可能留下 IPC 檔供下次綁定時清理。

沒有 `--daemon` 時，非互動執行仍會等待待處理的排程、有設定逾時的 monitor、分離的 shell 工作和 tap 執行，這些都完成後就結束；它不會等待常駐型（persistent）monitor。有 `--daemon` 時，模型呼叫失敗會回報，常駐程式會繼續監聽，但啟動錯誤和其他某些錯誤仍會終止行程。

### 其他長時間背景工作階段

`octomind run --daemon` 不是唯一的長時間進入點，`octomind server`（WebSocket）和 `octomind acp` 也跑持久工作階段。但觸及方式不同：

- **`octomind server`**：WebSocket 伺服器（見 [WebSocket 伺服器](01-websocket-server.zh-tw.md)）。用戶端透過 WebSocket 連線傳訊息；沒有注入 socket，不支援 `--hook`。

- **`octomind acp`**：Agent Client Protocol 橋接。ACP 用戶端透過 stdio 驅動工作階段；`octomind acp` 沒有 `--hook` 旗標，也不公開 `octomind send` socket。

所有進入點使用同一套內部訊息佇列，但只有 `octomind run` 綁定下述的外部 `octomind send` 和 `--hook` webhook 監聽器。

在 Unix 上，確認執行中的行程是 Octomind 0.80.2 以上；舊版可能在 SIGHUP 時終止。儲存設定後，對常駐行程送出 `kill -HUP <pid>`。常駐程式和進行中的回合會繼續執行；下一個 inbox 回合使用已接受的變更。被拒的重新載入保留上次接受的設定，webhook 定義（`[[hooks]]`）的變更需要重啟。見[重新載入設定](../usage/03-configuration.zh-tw.md#重新載入執行中的行程unix)。

### 傳送訊息

依名稱向執行中的工作階段注入訊息。作為參數傳入或用管線經 stdin：

```bash
# As an argument
octomind send --name ci-watcher "Check the build status"

# Or piped from stdin
echo "Check the build status" | octomind send --name ci-watcher
```

傳送成功表示訊息已排入佇列，不代表 AI 已經回答；回應請看常駐程式的輸出。監聽器成功時回覆 `ok\n`、失敗時回覆 `error: ...\n`，遇到錯誤時 `send` 以非零狀態結束。沒有該名稱的工作階段在執行時 `send` 立即失敗。錯誤中的端點取決於執行期目錄和使用者 ID：

```text
no running session named 'ci-watcher' (socket not found at "/tmp/octomind-1000/ci-watcher.sock")
```

### IPC 端點

每個執行中的工作階段公開一個以名稱區分的 IPC 端點供 `octomind send` 連線：

| 平台 | 端點 | 其他 |
|----------|----------|-------|
| Unix（macOS/Linux） | `$XDG_RUNTIME_DIR/octomind/<name>.sock` 的 Unix socket（備援：`<system tmp>/octomind-<uid>/<name>.sock`） | PID 寫到 `<name>.pid` |
| Windows | 具名管道 `\\.\pipe\octomind-<name>` | — |

長的 Unix socket 名稱會縮短並加雜湊後綴以符合平台路徑上限；`send` 推導出同一檔名。以相同作業系統使用者和相同執行期環境執行傳送端。`OCTOMIND_DATA_DIR` 不搬移這些主機本機端點。避免兩個活著的 `run` 行程用同一工作階段名稱。

這些檔案在工作階段啟動時建立，結束時自動清理（當機留下的過期 socket 在下次綁定時移除）。注入訊息會去頭尾空白；空訊息以 `error: empty message` 拒絕。

## Webhook 掛鉤

掛鉤（hook）是一個 HTTP 監聽器。它把每個請求本文交給你的腳本，再把腳本的輸出當成訊息加進工作階段。

### 設定

以下 Bash 範例需要 `jq` 並建立本機可執行腳本。在你要啟動常駐程式的目錄執行：

```bash
mkdir -p hooks
cat >hooks/process-github-push.sh <<'SH'
#!/bin/bash
set -euo pipefail
jq -er '"New push to \(.repository.full_name) (\(.ref | sub("^refs/heads/"; ""))) by \(.pusher.name): \(.commits | length) commit(s). Please review the changes."'
SH
chmod +x hooks/process-github-push.sh
```

在 Octomind 資料目錄下的 `config/config.toml` 加入此項目（`OCTOMIND_DATA_DIR`，或 macOS/Linux 的 `~/.local/share/octomind`、Windows 的 `%LOCALAPPDATA%/octomind`）。相對腳本路徑從行程啟動目錄解析；服務部署用絕對路徑。

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/process-github-push.sh"
timeout = 30
```

| 欄位 | 型別 | 預設 | 說明 |
|-------|------|---------|-------------|
| `name` | string | 必填 | 唯一的掛鉤識別名稱（供 `--hook` 引用）。在 `[[hooks]]` 中必須唯一。 |
| `bind` | string | 必填 | HTTP 監聽器 `address:port`。必須能解析為 socket 位址且在 `[[hooks]]` 中唯一。 |
| `script` | string | 必填 | 可執行腳本路徑 |
| `timeout` | u64 | 30 | 腳本逾時秒數（必須 > 0，最大 3600） |

> **啟動驗證。** 設定驗證拒絕重複的掛鉤名稱、重複的綁定位址、空白/無效的綁定位址，以及 `1..=3600` 之外的逾時。啟用掛鉤時在綁定前再驗證一次：綁定位址要能解析、腳本要存在且是一般檔案，Unix 上要可執行（`chmod +x`）。任何失敗都中止工作階段啟動，所以少了 `chmod +x` 是啟動錯誤，不是無聲略過。

### 啟用掛鉤

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push
```

要啟用兩個監聽器，先加一個名稱和綁定位址唯一的設定項目：

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/process-github-push.sh"
timeout = 30
```

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push --hook github-push-secondary
```

這些啟動範例假設終端機 stdin。如果是背景服務，請使用上面那種非空的管線輸入。只有 `run` 會啟動這些監聽器，詳情請見上面的傳輸方式比較。

### 腳本介面

只有 **POST** 請求會呼叫腳本。非 POST 請求在腳本啟動**之前**以 `405` 拒絕，所以 `HOOK_METHOD`（見下）實際上一律是 `POST`。

POST 抵達時：

| 通道 | 內容 |
|---------|---------|
| **stdin** | 原始 HTTP 請求本文 |
| **stdout** | 要注入工作階段的訊息（exit 0 時） |
| **stderr** | 錯誤資訊（非零結束時記錄） |

**結束代碼：**

- `0`：成功。stdout **去頭尾空白**後作為使用者訊息注入。若去空白後 stdout **為空，什麼都不注入**，監聽器回 `204`，即使 exit 0。

- 非零：失敗。記錄 stderr，監聽器回 `500`。

### HTTP 回應契約

外部傳送端（GitHub、Slack 等）可解讀這些狀態碼：

| 狀態 | 意義 |
|--------|---------|
| `200 ok` | 腳本成功；去空白的 stdout 已注入工作階段 |
| `204` | 腳本成功但輸出為空；未注入 |
| `400` | 讀取請求本文失敗 |
| `413` | 請求本文大於 10 MiB（腳本未執行） |
| `405` | 拒絕非 POST 請求（腳本未執行） |
| `500` | 腳本啟動失敗、I/O 錯誤或非零結束 |
| `504` | 腳本超過 `timeout` 秒被終止 |

> **除錯「為什麼我的訊息沒注入？」** 若傳送端記到 `204`，腳本執行正常但（去空白後）沒印任何東西，確認它有輸出訊息。`405` 表示請求到了監聽器但不是 POST。

### 環境變數

掛鉤腳本可以使用以下變數：

| 變數 | 說明 |
|----------|-------------|
| `HOOK_NAME` | 掛鉤識別名稱 |
| `HOOK_METHOD` | HTTP 方法，一律 `POST`（非 POST 請求到不了腳本） |
| `HOOK_PATH` | 請求路徑 |
| `HOOK_QUERY` | 查詢字串 |
| `HOOK_CONTENT_TYPE` | Content-Type 標頭 |
| `HOOK_SESSION` | 工作階段名稱 |
| `HOOK_HEADER_*` | 每個 HTTP 標頭（大寫，連字號換底線） |

### 測試 GitHub push payload

常駐程式執行時，從另一個終端機送本機測試事件：

```bash
curl -i 'http://127.0.0.1:9876/push?source=local' \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' \
  --data '{"repository":{"full_name":"example/demo"},"ref":"refs/heads/main","pusher":{"name":"alice"},"commits":[{"id":"abc123"}]}'
```

預期 HTTP `200` 帶 `ok`，隨後常駐程式的輸出中出現注入回合。腳本可讀自訂標頭 `HOOK_HEADER_X_GITHUB_EVENT`、路徑 `HOOK_PATH=/push`、查詢 `HOOK_QUERY=source=local`。所有路徑接受 POST；沒有設定的路由過濾。監聽器不驗證 webhook 簽章，也不提供 TLS/驗證。此本機範例不做簽章驗證；接受遠端事件前在腳本或代理中加上。掛鉤回傳 `200` 表示訊息已排入佇列，不代表 AI 已經完成工作。

## 統一 Inbox

每一則注入的訊息都會進到 inbox，也就是每個工作階段各自擁有的佇列。新訊息會喚醒閒置的工作階段。

**訊息來源：**

- **Schedule**：來自 `schedule` 工具的排程訊息
- **Monitor**：來自 `monitor` 工具的有界輸出批次
- **BackgroundJob**：完成的分離 shell 工作
- **TapRun**：完成的 tap 執行工作
- **技能**：需要注入內容的技能啟用
- **SkillValidator**：技能驗證結果
- **Inject**：透過 `octomind send` 的外部注入
- **Webhook**：HTTP webhook 請求
- **GuardrailHook**：防護規則的工具結果後 `[[hook]]` 腳本的輸出（見[防護規則](../usage/18-guardrails.zh-tw.md)）

- **GuardValidator**：防護規則回合結束 `[[validator]]` 的輸出（見[防護規則](../usage/18-guardrails.zh-tw.md)）

回合之間，Octomind 從佇列前端取出訊息。接連到達的背景工作結果可以共用一個 AI 回合；每則 `send` 或 webhook 訊息各自占一回合。回合進行中，Octomind 可能先取走佇列後面的背景結果，讓你的新訊息繼續等待。同一 monitor 尚未處理的輸出會合併，大小也有上限。所以不要假設一個事件對應一回合，也不要假設嚴格依到達順序處理。

## 常見問題

| 症狀 | 要檢查什麼 |
|---------|---------------|
| `No input provided via stdin` | 用管線傳非空初始提示詞；即使是常駐程式，空的 stdin 也會被拒絕。 |
| `send` 找不到工作階段 | 用活著的 `run` 工作階段、確切名稱、相同作業系統使用者和執行期目錄。 |
| 掛鉤在啟動時失敗 | 檢查名稱/綁定唯一、腳本存在且可執行、埠可用。 |
| HTTP `204` | 腳本只輸出空白或沒有 stdout；印出要注入的訊息。 |
| HTTP `405` | 如上面 `curl --data` 範例送 POST。 |
| HTTP `500` 或 `504` | 查腳本 stderr 和逾時；逾時涵蓋腳本 I/O，不含請求本文上傳。 |
| HTTP `200` 但還沒有 AI 回答 | 訊息已排隊；查看常駐程式的串流和目前工作。 |

## 另請參閱

- [Run 旗標](../../src/commands/run.rs)、[監聽器啟動](../../src/session/chat/session/main_loop.rs)和 [send 指令](../../src/commands/send.rs)。

- [HTTP 掛鉤實作](../../src/session/webhook_listener.rs)、[掛鉤驗證](../../src/config/validation.rs)和 [inbox 批次](../../src/session/inbox.rs)。

- [自訂掛鉤](../use-cases/09-custom-hooks.zh-tw.md)：更多掛鉤腳本範例。
- [WebSocket 伺服器](01-websocket-server.zh-tw.md)：透過 WebSocket 的遠端工作階段。
- [ACP 協定](02-acp-protocol.zh-tw.md)：stdio 工作階段和背景 inbox 更新。
- [防護規則](../usage/18-guardrails.zh-tw.md)：防護規則腳本，與 HTTP `[[hooks]]` 不同。
