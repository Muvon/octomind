# 自訂掛鉤：給 AI 代理用的 webhook 腳本

使用由腳本支援的 HTTP 監聽器，透過自訂 webhook 掛鉤把外部事件轉成給執行中 Octomind 工作階段的訊息。本指南適合建立自訂整合的使用者，涵蓋設定、可執行腳本、請求中繼資料和疑難排解。

> **`[[hooks]]` 與 `[[hook]]` 是兩套不同的系統。** 本文件說明 **HTTP webhook 掛鉤**（`[[hooks]]`，複數，位於主設定）：外部的 POST 請求執行你的腳本，當它**以 0 結束且 stdout 非空**時，輸出會注入工作階段。這與防護規則的 `[[hook]]`（單數，位於 `.agents/guardrails.toml`）無關，後者在工具結果之後執行，規則**相反**：**非零結束且 stdout 非空**時注入其 stdout。如果你要的是工具結果之後的政策掛鉤，請見[防護規則](../usage/18-guardrails.zh-tw.md)。本頁只談 webhook 監聽器。

## 開始使用

以下 shell 範例假設是類 Unix 系統，並已安裝和設定好 Octomind。在你的專案中建立一個最小的可執行腳本：

```bash
mkdir -p hooks
cat > hooks/my-hook.sh <<'SH'
#!/bin/sh
set -eu
body=$(cat)
[ -n "$body" ] || exit 0
printf 'External event from %s:\n%s\nPlease summarize this event.\n' "$HOOK_NAME" "$body"
SH
chmod +x hooks/my-hook.sh
```

把以下內容加到 Octomind 設定目錄中的 `hooks.toml`。macOS/Linux 的預設目錄是 `~/.local/share/octomind/config`；Windows 是 `%LOCALAPPDATA%/octomind/config`。設定了 `OCTOMIND_DATA_DIR` 時，使用它的 `config` 子目錄。如果設定了 `OCTOMIND_CONFIG_PATH`，請把 `hooks.toml` 放在所選設定檔旁邊。

```toml
[[hooks]]
name = "my-hook"
bind = "127.0.0.1:9876"
script = "./hooks/my-hook.sh"
timeout = 30
```

從含有 `hooks/` 的專案目錄啟動。腳本的相對路徑是以 Octomind 行程的工作目錄解析；當服務從別處啟動時，請使用腳本的絕對路徑。

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

從另一個終端機送出事件：

```bash
curl -i -X POST http://127.0.0.1:9876/events \
  -H 'Content-Type: text/plain' \
  --data-binary 'Build 42 passed.'
```

預期收到 HTTP `200` 與內文 `ok`。這表示腳本的輸出已排入佇列，不代表 AI 已處理完畢。請在執行中的工作階段查看回應。

## 設定並啟用掛鉤

掛鉤由一個 HTTP 監聽器、一支可執行腳本和一個工作階段收件匣組成。每個請求走以下路徑：

```text
External System (HTTP POST only)
    |
    v
Hook HTTP Listener (bind address:port)
    |
    | passes raw HTTP body to stdin
    | passes headers as HOOK_HEADER_* env vars
    | passes method, path, query as env vars
    v
Your Script (any language, any logic)
    |
    | exit 0 + non-empty stdout → inject message into AI session  (HTTP 200 "ok")
    | exit 0 + empty stdout      → skipped                        (HTTP 204)
    | exit non-zero              → not injected; stderr logged at error level (HTTP 500)
    v
AI Agent Session (processes message with its configured role and tool grants)
```

從 HTTP 請求到 AI 看到的內容之間，全部由你控制。

**監聽器只接受 POST。** GET、PUT 或其他方法會回傳 `405 Method Not Allowed`，而且永遠不會執行你的腳本。腳本無法設定回應內文：stdout 會送進工作階段收件匣。如果你的事件來源需要回應驗證挑戰（challenge），請在把事件轉送給 Octomind 之前，用轉接器或代理伺服器處理。

### 設定欄位

| 欄位 | 必填／預設 | 意義 |
|---|---|---|
| `name` | 必填 | 由 `--hook` 選取的唯一識別字 |
| `bind` | 必填 | 數字 ip 位址與連接埠，例如 `127.0.0.1:9876`；不可用主機名稱 |
| `script` | 必填 | 可執行檔路徑；直接呼叫，不經 shell 指令解析器 |
| `timeout` | `30` 秒 | 腳本執行時間上限；有效範圍 `1`–`3600` |

載入設定時會對所有已設定的掛鉤驗證非空欄位、唯一的掛鉤名稱與 bind 字串、位址語法和逾時範圍。每個選取的掛鉤在綁定前，啟動流程會檢查它的腳本是否存在且為一般檔案；Unix 還要求有執行權限。未選取的掛鉤不做這項檔案系統檢查。

用 `octomind run --hook NAME` 啟用掛鉤；重複 `--hook` 可選取多個。只有 `run` 有這個旗標並會啟動 HTTP webhook 監聽器。

### 讓監聽器持續運作

互動式和非互動式的 `octomind run` 工作階段都會啟動掛鉤監聽器，工作階段結束時停止。一般的非互動執行在沒有排程項目或背景工作後就會結束。要讓它在 webhook 請求之間持續存活，請用 `--daemon`；行程結束後監聽器就消失，新的 HTTP 連線會失敗，不會到達工作階段。無人看管、由掛鉤驅動的代理請用 `--daemon`。

當 stdin 是終端機時，常駐程式可以用空白輸入啟動並閒置等待掛鉤。如果**沒有** TTY 也沒有管線 stdin，執行會立即以 `No input provided via stdin` 失敗。所以請用管線送入初始訊息：

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

## 觀察傳入事件

在 `--format jsonl` 模式中，每則取出佇列的掛鉤訊息會在模型處理前發出一筆 `injected` 紀錄。以快速入門的請求為例，以下為方便閱讀而格式化顯示（實際的 JSONL 紀錄只占一行）：

```json
{
  "type": "injected",
  "source_kind": "webhook",
  "source_label": "webhook my-hook",
  "content": "External event from my-hook:\nBuild 42 passed.\nPlease summarize this event.",
  "session_id": "my-agent"
}
```

多則待處理的收件匣訊息可能在同一個 AI 回合中一起處理。下游使用端可以比對 `"type":"injected"` 與 `"source_kind":"webhook"`，區分掛鉤驅動的回合和使用者回合。

## 撰寫事件轉接器

這些腳本定義了範例輸入格式，下面的本機 POST 指令會示範。請把你服務的承載資料調整成這些格式；Octomind 只提供原始內文和中繼資料，不解讀各服務專屬的事件。把每支腳本存到既有的 `hooks/` 目錄下，再用下面的多掛鉤設定啟用。

### Python：議題追蹤系統轉接器

把這個可執行檔存成 `./hooks/jira.py`。

```python
#!/usr/bin/env python3
"""Process the issue-event input shape documented below."""
import json
import os
import sys

payload = json.load(sys.stdin)
event = os.environ.get("HOOK_HEADER_X_ISSUE_EVENT", "")

if event == "issue_created":
    issue = payload["issue"]
    key = issue["key"]
    summary = issue["fields"]["summary"]
    description = issue["fields"].get("description", "No description")
    priority = (issue["fields"].get("priority") or {}).get("name", "Unspecified")
    assignee = (issue["fields"].get("assignee") or {}).get("displayName", "Unassigned")

    print(f"""New issue {key} ({priority}): {summary}
Assigned to: {assignee}

Description:
{description}

Please:
1. Analyze if this issue relates to any recent code changes
2. Identify the relevant source files
3. Suggest an implementation approach if it's a feature, or root cause if it's a bug""")

elif event == "issue_updated":
    changelog = payload.get("changelog", {}).get("items", [])
    status_change = next((c for c in changelog if c["field"] == "status"), None)
    if status_change and status_change["toString"] == "In Review":
        key = payload["issue"]["key"]
        print(f"Issue {key} moved to In Review. Please review the associated code changes.")
    else:
        sys.exit(0)  # Ignore other updates (empty stdout -> HTTP 204)
else:
    sys.exit(0)  # Ignore unknown events (empty stdout -> HTTP 204)
```

### Node.js：聊天提及轉接器

把這個可執行檔存成 `./hooks/slack.js`。

```javascript
#!/usr/bin/env node
const payload = JSON.parse(require('fs').readFileSync(0, 'utf8'));

// Only react to app mentions
if (payload.event?.type !== 'app_mention') {
  process.exit(0);
}

const user = payload.event.user;
const text = payload.event.text.replace(/<@[A-Z0-9]+>/g, '').trim();
const channel = payload.event.channel;

console.log(`Chat request from <@${user}> in #${channel}:

${text}

Summarize the request concisely. Do not send a reply to the chat service.`);
```

### Bash：push 事件轉接器

把這個可執行檔存成 `./hooks/github-push.sh`，供下面的多掛鉤設定使用。

```bash
#!/bin/bash
set -euo pipefail
# Requires jq. Minimal hook: extract essentials, let the AI figure out the rest

payload=$(cat)
branch=$(printf '%s' "$payload" | jq -r '.ref | sub("^refs/heads/"; "")')

# Only care about main and develop
case "$branch" in
  main|develop) ;;
  *) exit 0 ;;
esac

commits=$(printf '%s' "$payload" | jq -r '.commits[] | "- \(.message) (\(.author.name))"')
files=$(printf '%s' "$payload" | jq -r '.commits[] | (.added[]?, .modified[]?, .removed[]?)' | sort -u)

echo "Push to $branch:
$commits

Files changed:
$files

Review these changes for issues."
```

### Ruby：自訂監控警示

把這個可執行檔存成 `./hooks/alerts.rb`。

```ruby
#!/usr/bin/env ruby
require 'json'

payload = JSON.parse($stdin.read)
severity = payload['severity']
service = payload['service']
message = payload['message']
metrics = payload['metrics'] || {}

# Only alert on warning and critical
exit 0 unless %w[warning critical].include?(severity)

puts <<~MSG
  #{severity.upcase} alert from #{service}: #{message}

  Metrics: #{metrics.map { |k, v| "#{k}=#{v}" }.join(', ')}

  Please:
  1. Check the #{service} source code for potential causes
  2. Look at recent changes that might have caused this
  3. Suggest immediate mitigation steps
MSG
```

### Go：編譯型部署轉接器

把以下內容存成 `hooks/deploy.go`。Go 原始碼不能包含 shebang；請編譯它，並把產生的可執行檔設定為掛鉤的 `script`：

```bash
go build -o hooks/deploy hooks/deploy.go
```

```go
package main

import (
    "encoding/json"
    "fmt"
    "io"
    "os"
)

type DeployEvent struct {
    Environment string `json:"environment"`
    Version     string `json:"version"`
    Status      string `json:"status"`
    Services    []struct {
        Name   string `json:"name"`
        Health string `json:"health"`
    } `json:"services"`
}

func main() {
    data, err := io.ReadAll(os.Stdin)
    if err != nil {
        fmt.Fprintln(os.Stderr, err)
        os.Exit(1)
    }
    var event DeployEvent
    if err := json.Unmarshal(data, &event); err != nil {
        fmt.Fprintln(os.Stderr, err)
        os.Exit(1)
    }

    if event.Status != "completed" {
        return // Ignore incomplete deployments: empty stdout produces HTTP 204.
    }

    unhealthy := []string{}
    for _, s := range event.Services {
        if s.Health != "healthy" {
            unhealthy = append(unhealthy, s.Name)
        }
    }

    if len(unhealthy) > 0 {
        fmt.Printf("Deploy %s to %s completed but %d services unhealthy: %v\n",
            event.Version, event.Environment, len(unhealthy), unhealthy)
        fmt.Println("\nInvestigate the unhealthy services and suggest fixes.")
    } else {
        fmt.Printf("Deploy %s to %s successful. All %d services healthy.\n",
            event.Version, event.Environment, len(event.Services))
        fmt.Println("\nRun a quick smoke test on the key API endpoints.")
    }
}
```

## 執行多個掛鉤

Python、Node.js、Bash 和 Ruby 範例需要各自的直譯器；Bash 轉接器還需要 `jq`。啟動前請把腳本設為可執行：

```bash
chmod +x hooks/jira.py hooks/slack.js hooks/github-push.sh hooks/alerts.rb
```

把以下項目加到設定目錄的 `hooks.toml`。每個腳本路徑都相對於啟動目錄：

```toml
[[hooks]]
name = "github"
bind = "127.0.0.1:9001"
script = "./hooks/github-push.sh"
timeout = 30

[[hooks]]
name = "jira"
bind = "127.0.0.1:9002"
script = "./hooks/jira.py"
timeout = 30

[[hooks]]
name = "monitoring"
bind = "127.0.0.1:9003"
script = "./hooks/alerts.rb"
timeout = 15

[[hooks]]
name = "slack"
bind = "127.0.0.1:9004"
script = "./hooks/slack.js"
timeout = 10
```

```bash
printf '%s\n' 'Standby for adapter events.' | \
  octomind run --name ops-agent --daemon --format jsonl \
  --hook github \
  --hook jira \
  --hook monitoring \
  --hook slack
```

一個 AI 代理、四個事件來源，各有自己語言寫的腳本。每個掛鉤綁定不同的連接埠（`bind` 位址必須唯一）。事件進入同一個對話，受一般的脈絡和壓縮限制。腳本可能同時執行；不要依賴 HTTP 到達順序來序列化副作用。

### 測試各個轉接器

對綁定位址送出 POST，並在工作階段的 JSONL 串流中觀察注入的回合：

```bash
curl -X POST http://127.0.0.1:9001/ \
  -H 'Content-Type: application/json' \
  -d '{"ref":"refs/heads/main","commits":[{"message":"smoke test","author":{"name":"CI"},"modified":["README.md"]}]}'
```

其他三個轉接器用相符的測試資料：

```bash
curl -i -X POST http://127.0.0.1:9002/ \
  -H 'Content-Type: application/json' -H 'X-Issue-Event: issue_created' \
  -d '{"issue":{"key":"APP-42","fields":{"summary":"Login fails","description":"Login returns 500","assignee":null}}}'
curl -i -X POST http://127.0.0.1:9004/ \
  -H 'Content-Type: application/json' \
  -d '{"event":{"type":"app_mention","user":"U42","channel":"C42","text":"Review the latest changes"}}'
curl -i -X POST http://127.0.0.1:9003/ \
  -H 'Content-Type: application/json' \
  -d '{"severity":"warning","service":"api","message":"Latency increased","metrics":{"p95_ms":800}}'
```

要使用編譯好的 Go 轉接器，請加入它的設定並啟用：

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 30
```

```bash
printf '%s\n' 'Standby for deployment events.' | \
  octomind run --name deploy-agent --daemon --format jsonl --hook deploy
```

```bash
curl -i -X POST http://127.0.0.1:9005/ \
  -H 'Content-Type: application/json' \
  -d '{"environment":"staging","version":"1.2.3","status":"completed","services":[{"name":"api","health":"unhealthy"}]}'
```

`200` 與內文 `ok` 表示腳本注入了訊息；`204` 表示以 0 結束且 stdout 為空（已被篩除）；`500` 表示腳本非零結束或執行失敗（請查錯誤記錄）。在代理的 `--format jsonl` 輸出中，應該會看到 `source_kind` 等於 `webhook` 的 `injected` 紀錄。

## 腳本設計模式

### 提早篩選並印出完整請求

以零結束且不輸出 stdout，即可乾淨地忽略事件。把診斷錯誤送到 stderr，stdout 保留給要讓 AI 處理的訊息。如果腳本只接受 push 事件，請在處理內文前加上這段：

```bash
[ "${HOOK_HEADER_X_GITHUB_EVENT:-}" = "push" ] || exit 0
```

上面的轉接器包含事件身分、相關細節和具體的請求。印出聊天事件並不會向該聊天服務回覆；如果需要回覆，請設定必要的工具並明確要求傳送。

### 印出前先驗證簽章

監聽器本身不驗證請求。如果某個轉接器的約定使用 `X-Hub-Signature-256` 中的 SHA-256 HMAC，以下完整的 Python 腳本在缺少密鑰或簽章無效時會失敗。它只讀取內文一次，驗證那些確切的位元組，再解析：

```python
#!/usr/bin/env python3
import hashlib
import hmac
import json
import os
import sys

secret = os.environ.get("WEBHOOK_SECRET")
if not secret:
    sys.exit("WEBHOOK_SECRET is required")
body = sys.stdin.buffer.read()
signature = os.environ.get("HOOK_HEADER_X_HUB_SIGNATURE_256", "")
expected = "sha256=" + hmac.new(secret.encode(), body, hashlib.sha256).hexdigest()
if not hmac.compare_digest(signature, expected):
    sys.exit("Invalid webhook signature")
payload = json.loads(body)
print(f"Verified event: {payload['message']}\nPlease summarize it.")
```

把它存成 `hooks/signed.py`、設為可執行，並把共用的 `WEBHOOK_SECRET` 提供給 Octomind 行程。`WEBHOOK_SECRET` 是這支腳本定義的，不是 Octomind 的設定欄位。本機測試時，兩個終端機都可以用下面這個明確的測試密鑰：

```bash
chmod +x hooks/signed.py
export WEBHOOK_SECRET='local-test-only'
```

```toml
[[hooks]]
name = "signed"
bind = "127.0.0.1:9006"
script = "./hooks/signed.py"
timeout = 30
```

```bash
printf '%s\n' 'Standby for signed events.' | \
  octomind run --name signed-agent --daemon --format jsonl --hook signed
```

在傳送端的終端機中：

```bash
export WEBHOOK_SECRET='local-test-only'
body='{"message":"Build 42 passed"}'
signature=$(printf '%s' "$body" | python3 -c \
  'import hashlib,hmac,os,sys; print("sha256="+hmac.new(os.environ["WEBHOOK_SECRET"].encode(),sys.stdin.buffer.read(),hashlib.sha256).hexdigest())')
curl -i -X POST http://127.0.0.1:9006/ \
  -H 'Content-Type: application/json' \
  -H "X-Hub-Signature-256: $signature" --data-binary "$body"
```

### 給腳本更多處理時間

如有需要，調高編譯型部署轉接器既有項目的逾時：

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 120
```

請取代先前的 `deploy` 項目，不要附加重複項目。逾時涵蓋寫入腳本 stdin 和等待輸出，不含 AI 的回應或先前的 HTTP 內文上傳。逾時時監聽器回傳 `504` 並終止直接的子行程；不保證清理腳本啟動的後代行程。

## 常見問題

**為什麼啟動時顯示 `No input provided via stdin`？** 非 TTY 的常駐啟動需要非空的管線提示詞。請使用「開始使用」中完整的管線啟動指令。

**為什麼啟動在開始監聽前就失敗？** 檢查選取的掛鉤名稱是否存在、腳本是否可執行、直譯器是否已安裝，以及數字 bind 位址是否未被占用。名稱和 bind 字串在設定中必須唯一。

**為什麼監聽器停了？** 監聽器隨 `run` 工作階段存活。必須在請求之間等待的無人看管行程請用 `--daemon`；互動式 `run --hook` 也能在提示列等待。一般非互動執行在待處理排程和背景工作用盡後就會結束。

**為什麼 curl 沒有收到 AI 回應？** HTTP 回應只確認腳本已執行並放入收件匣。請閱讀工作階段輸出。掛鉤腳本無法自行指定 HTTP 回應內文或狀態。

**為什麼事件被略過或拒絕？** 空白或僅含空白字元的 stdout 加上零結束，產生 `204`。非零結束產生 `500` 並記錄 stderr。無效的 JSON 由你的腳本負責處理。監聽器層級沒有重送去重：如果事件傳送端會重試請求，請在轉接器中實作。

用快速入門的掛鉤測試篩選和僅限 POST 的規則：

```bash
curl -i -X POST http://127.0.0.1:9876/events --data-binary ''
curl -i http://127.0.0.1:9876/events
```

監聽器執行中時，它們分別回傳 `204` 和 `405`。

## 監聽器參考

**回傳給呼叫端的 HTTP 狀態碼：**

| 情況 | 狀態 | 是否注入 |
|---|---|---|
| 非 POST 方法 | `405 Method Not Allowed` | 否，不執行腳本 |
| 無法讀取內文 | `400 Bad Request` | 否 |
| 腳本以 0 結束，stdout 非空 | `200 OK`（內文 `ok`） | 是 |
| 腳本以 0 結束，stdout 為空或僅空白 | `204 No Content` | 否，略過 |
| 腳本非零結束／啟動失敗／輸出 io 錯誤 | `500 Internal Server Error` | 否；非零結束記錄 stderr，其他失敗記錄其錯誤 |
| 腳本執行超過 `timeout` | `504 Gateway Timeout` | 否 |

### 請求環境

腳本繼承 Octomind 行程環境，另加以下各請求專屬的變數：

| 變數 | 範例 | 說明 |
|----------|---------|-------------|
| `HOOK_NAME` | `jira-webhook` | 觸發的掛鉤 |
| `HOOK_METHOD` | `POST` | HTTP 方法 |
| `HOOK_PATH` | `/webhook/jira` | 請求路徑 |
| `HOOK_QUERY` | `token=abc` | 查詢字串 |
| `HOOK_CONTENT_TYPE` | `application/json` | Content-Type 標頭 |
| `HOOK_SESSION` | `my-agent` | 工作階段名稱 |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` | 任何標頭都以 `HOOK_HEADER_*` 提供 |

可利用這些在單一腳本中分流不同事件類型、驗證簽章或依來源篩選。

標頭名稱會轉為大寫，連字號變成底線：`X-Issue-Event` 變成 `HOOK_HEADER_X_ISSUE_EVENT`。只匯出可用文字表示的標頭值。任何 POST 路徑都接受；需要分流時請在腳本中使用 `HOOK_PATH` 和 `HOOK_QUERY`。`0.0.0.0` 綁定所有 IPv4 介面；範例綁定回送位址供本機呼叫端使用。

實作：[http 監聽器與腳本執行](../../src/session/webhook_listener.rs)、[設定驗證](../../src/config/validation.rs)，以及 [cli 工作階段生命週期](../../src/session/chat/session/main_loop.rs)。

## 另請參閱

- [常駐程式與掛鉤](../integration/03-daemon-and-hooks.zh-tw.md)
- [事件驅動代理](02-event-driven-agent.zh-tw.md)
- [防護規則](../usage/18-guardrails.zh-tw.md)
- [環境變數](../reference/04-environment-variables.zh-tw.md)