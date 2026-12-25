# 事件驅動的 webhook：在 GitHub 事件發生時執行 AI 代理

本指南說明如何把外部 HTTP 事件（例如 GitHub webhook）接到一個執行 AI 代理的常駐 Octomind 工作階段。內容涵蓋 webhook 腳本、常駐程式啟動、手動訊息，以及傳送問題的排解。

## 開始使用

shell 範例需要 Bash、`jq`，以及已安裝並完成驗證的 Octomind。請從你希望代理檢查的簽出目錄開始；收到 webhook 並不會抓取或更新那份簽出。

### 架構

```text
GitHub/Slack/PagerDuty
    |
    | HTTP POST
    v
Webhook Hook (HTTP listener on port 9876)
    |
    | stdin: raw HTTP body
    v
Hook Script (github-push.sh)
    |
    | stdout: message for AI (only on exit 0)
    v
Daemon Session Inbox
    |
    v
AI processes event, takes action
```

**收件匣**是常駐程式的待處理事件佇列。當掛鉤腳本以 0 結束且有非空輸出時，該 stdout 會被加入工作階段，成為**下一則使用者訊息**：AI 會在下一輪回應它，就像你在互動模式中親手輸入一樣。當事件排到佇列最前面時，常駐程式會把每個外部事件當作獨立的使用者回合處理。

## 撰寫掛鉤腳本

在簽出目錄中建立 `hooks/github-push.sh`，內容如下：

```bash
mkdir -p hooks
```

接下來發生什麼，由腳本的**結束代碼**決定：

- **以 0 結束且 stdout 非空**：去除前後空白的 stdout 會被注入成下一則使用者訊息（監聽器回應 `200 ok`）。
- **以 0 結束但 stdout 為空**：不注入任何內容；監聽器回應 `204 No Content`。
- **非零結束**：不注入任何內容；監聽器回應 `500`，並以 error 等級記錄腳本的 stderr。

對於刻意忽略的事件，請以 `0` 結束且不印出任何內容，讓傳送端收到 `204`。非零結束請保留給腳本真正失敗的情況，它會回傳 `500`，可能觸發傳送端的重試或警示政策。

```bash
#!/bin/bash
# ./hooks/github-push.sh
set -euo pipefail

payload=$(cat)

repo=$(echo "$payload" | jq -r '.repository.full_name')
branch=$(echo "$payload" | jq -r '.ref' | sed 's|refs/heads/||')
pusher=$(echo "$payload" | jq -r '.pusher.name')
commits=$(echo "$payload" | jq -r '.commits | length')

# Only react to main branch
if [ "$branch" != "main" ]; then
  exit 0  # Empty stdout = nothing injected (sender gets HTTP 204)
fi

# Show up to 20 distinct paths across all commits in the payload
files=$(printf '%s' "$payload" |
  jq -r '.commits[] | (.added[]?, .modified[]?, .removed[]?)' |
  sort -u | sed -n '1,20p')

cat <<EOF
Push to $repo/$branch by $pusher ($commits commits).

Changed files:
$files

Please:
1. Review the changes for potential issues
2. Check if any tests might be affected
3. Summarize the changes in 2-3 sentences
EOF
```

把它設為可執行：

```bash
chmod +x ./hooks/github-push.sh
```

## 設定掛鉤

把以下區塊加到 Octomind 設定目錄中的某個 `.toml` 檔案：覆寫時為 `$OCTOMIND_DATA_DIR/config`，否則 Linux/macOS 上是 `~/.local/share/octomind/config`，Windows 上是 `%LOCALAPPDATA%/octomind/config`。腳本的相對路徑是以行程的工作目錄解析。

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/github-push.sh"
timeout = 30
```

每個掛鉤都需要**唯一的 `name`** 和**唯一的 `bind` 位址**。`bind` 必須是數字 ip 加連接埠（例如 `127.0.0.1:9876`），`script` 不可為空，`timeout` 必須介於 1 到 3600 秒之間（預設 30）。Octomind 會在啟動時驗證這些規則，任一條不符就拒絕啟動。啟用的腳本必須存在、是檔案，且在 Unix 上可執行。

## 啟動常駐程式

```bash
printf 'Wait for events and review the local checkout when requested.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl --hook github-push
```

`--daemon` 讓非互動的工作階段持續等待收件匣中的工作。機器可讀的輸出請用 `--format jsonl`。當 stdin 是終端機時可以省略初始提示詞；當 stdin 不是終端機時（包括 `/dev/null`），啟動需要非空的提示詞，如上所示。`--name` 是選用的，但能讓傳送端有可預期的工作階段名稱；重複使用同一名稱會接續既有的歷史紀錄。

## 傳送事件

從另一個終端機送出這份本機測試資料。`200` 回應代表已排入佇列，不代表 AI 審查已完成：

```bash
curl -i http://127.0.0.1:9876/ \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' \
  --data '{
    "repository":{"full_name":"example/project"}, "ref":"refs/heads/main",
    "pusher":{"name":"ci"},
    "commits":[{
      "added":["src/lib.rs"], "modified":["src/main.rs"], "removed":["src/old.rs"]
    }]
  }'
```

監聽器實作的是純 HTTP POST 處理；它不驗證 webhook 簽章，也不提供 TLS。面對外部傳送端時，請在入口代理伺服器上加入驗證與 TLS，並把通過驗證的請求轉送到這個本機回送監聽器。如果你在腳本中實作傳送端驗證，腳本可以收到請求標頭。

### 多個掛鉤

你可以重複使用 `--hook` 來啟用多個已設定的掛鉤。例如，用同一支腳本新增第二個監聽器（上面的 `github-push` 區塊只需保留一份）：

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/github-push.sh"
timeout = 15
```

啟動這個替代版本前，請先停掉第一個常駐程式，因為兩者都會啟用連接埠 9876 上的監聽器：

```bash
printf 'Wait for push events.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl \
      --hook github-push --hook github-push-secondary
```

### 手動注入訊息

除了 webhook，你也可以直接注入訊息：

```bash
echo "Summarize what happened in the last hour" | octomind send --name code-monitor
```

`octomind send` 透過每個工作階段各自的 Unix socket（`<run_dir>/<stem>.sock`，過長的名稱會縮短並雜湊）連到執行中的工作階段，Windows 上則是具名管道（`\\.\pipe\octomind-<name>`）。它只有在**該名稱的常駐程式或工作階段正在執行時**才有效；如果沒有這樣的工作階段，會以 `no running session named '<name>'` 失敗。訊息不可為空，`send` 成功時會讀回 `ok`，否則讀回錯誤字串。（你也可以用引數傳入訊息，不必透過 stdin 管線。）CLI 印出的是傳送回條，不是 AI 的回應：

```bash
octomind send --name code-monitor 'Summarize the events received so far.'
```

在 Unix 上，`run_dir` 在有設定時是 `$XDG_RUNTIME_DIR/octomind`，否則是系統暫存目錄加上 `octomind-<uid>`。它只限本機，不在 `OCTOMIND_DATA_DIR` 底下。

### 回應背景工作

背景代理和 tap 的結果也會經由收件匣送達；請參閱[多代理委派](05-multi-agent-delegation.zh-tw.md)。它們是由系統管理的後續處理，可能會批次合併。webhook 和 `send` 則各自帶來獨立的使用者回合。對每則收件匣訊息，JSONL 會發出一個 `injected` 事件，包含 `source_kind`、`source_label`、`content` 和 `session_id`。

## 常見問題

- **為什麼啟動時說沒有提供輸入？** 當 stdin 不是終端機時，請使用上面以管線送入的啟動提示詞。
- **為什麼掛鉤在開始監聽前就失敗？** 檢查所選的掛鉤是否存在、腳本是否可執行，以及連接埠是否未被占用。只有 `--hook` 指名的掛鉤會被啟用。
- **為什麼還沒審查就收到 HTTP 200？** 它只是確認腳本輸出已進入記憶體中的收件匣。這不是持久的送達回條，也不代表 AI 已完成；行程結束後，待處理的收件匣訊息不會保留。
- **為什麼某一輪失敗了，常駐程式卻還在？** 常駐程式會記錄 API 回應失敗並繼續監聽；單次執行則會回傳這些錯誤。啟動或準備階段的錯誤仍可能讓常駐程式終止。
- **變更的檔案在哪裡？** 代理可以對本機簽出使用它設定好的工具。範例 webhook 只提供中繼資料，不會同步原始檔。

## 掛鉤腳本環境

你的腳本會透過環境變數取得請求的詳細資料：

| 變數 | 範例 |
|----------|---------|
| `HOOK_NAME` | `github-push` |
| `HOOK_METHOD` | `POST` |
| `HOOK_PATH` | `/`（傳送端 POST 到的任何路徑） |
| `HOOK_QUERY` | `repo=foo&action=push`（原始 URL 查詢字串，沒有則為空） |
| `HOOK_CONTENT_TYPE` | `application/json` |
| `HOOK_SESSION` | `code-monitor` |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` |

監聽器服務所有路徑，只要求方法是 `POST`，因此 `HOOK_PATH` 反映傳送端使用的任何 URL。每個值可解碼為文字的請求標頭也會以 `HOOK_HEADER_<NAME>` 提供（轉為大寫，連字號換成底線）。

可以利用這些在單一腳本中分流不同的事件類型：

```bash
#!/bin/bash
event="$HOOK_HEADER_X_GITHUB_EVENT"
payload=$(cat)   # read the HTTP body once — stdin can only be consumed a single time

case "$event" in
  push)
    echo "Code pushed: $(echo "$payload" | jq -r '.commits | length') commits"
    ;;
  pull_request)
    echo "PR $(echo "$payload" | jq -r '.action'): $(echo "$payload" | jq -r '.pull_request.title')"
    ;;
  *)
    exit 0  # Unknown event: empty stdout, nothing injected (HTTP 204)
    ;;
esac
```

## HTTP 回應

監聽器回傳的狀態碼可供 webhook 傳送端用於重試與健康狀態判斷：

| 狀態 | 意義 |
|--------|---------|
| `200` | 腳本以 0 結束且有輸出；訊息已注入（內文 `ok`） |
| `204` | 腳本以 0 結束且輸出為空；未注入任何內容 |
| `400` | 無法讀取請求內文 |
| `405` | 請求不是 `POST` |
| `413` | 請求內文大於 10 MiB；不執行腳本 |
| `500` | 腳本以非零結束，或啟動失敗／發生 io 錯誤 |
| `504` | 腳本超過其 `timeout` |

腳本非零結束時會回傳 `500` 給傳送端（內文 `Script error (exit N)`），並以 error 等級記錄腳本的 stderr。所以你在 webhook 供應商看到的 500，通常代表掛鉤腳本失敗或刻意中止，而不是 Octomind 停擺了。

## 另請參閱

- [cli 參考](../reference/01-cli-reference.zh-tw.md)
- [自訂掛鉤](09-custom-hooks.zh-tw.md)
- [多代理委派](05-multi-agent-delegation.zh-tw.md)