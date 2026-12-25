# 為每個任務設定花費檢查點

為每個任務設定請求層級和工作階段層級的花費檢查點，讓 Octomind 中的每個代理任務都有看得見、可預期的費用。

## 問題所在

你開始一個小任務，讓代理自己做，之後卻發現重試和工具後續呼叫花的錢比預期多。單一的帳號餘額無法告訴你是哪個請求造成增加。你需要請求門檻、工作階段檢查點，以及比較各個任務費用的方法。

## 你要設定的東西

- [花費門檻與設定檢視](../reference/03-config-reference.zh-tw.md)。
- [各角色的模型設定檔](../usage/06-roles.zh-tw.md)與[各 tap 的模型對應](../integration/04-tap-system.zh-tw.md)。
- 帳號與工作階段帳務用的 [`/usage`、`/info` 和 `/report`](../reference/02-session-commands.zh-tw.md)。
- 本範例中避免閒置 ping 的[快取保溫設定](../usage/08-compression.zh-tw.md)。
- 用來觀察小型工具後續呼叫檢查點的[本機工具](../usage/17-local-tools.zh-tw.md)。

## 先決條件

使用 Unix shell 和 Python 3.11 或更新版本。範例使用 `octohub:auto` 和你既有的 Octomind 登入。第一次解析 tap 時需要 Git。逐項檢查先決條件：

```bash
octomind --version
octomind login
python3 --version
git --version
```

已登入時會回報你已經登入。不需要外部 MCP 伺服器：你會自己建立本教學中唯一用到的專案工具。

## 步驟

### 1. 為練習建立獨立設定

進行整個步驟期間，請讓這個終端機保持開啟。環境變數覆寫會選取示範專案下完整產生的設定；它不會搬動你已儲存的登入。該目錄中的設定檔會合併。

```bash
mkdir "$HOME/octomind-spend-demo"
cd "$HOME/octomind-spend-demo"
mkdir -p .agents/tools spend-tap/agents/spend-brief
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
octomind config --show
```

### 2. 設定檢查點和模型設定檔

把整個區塊存成 `.octomind-config/90-budget.toml`。根層級的鍵必須放在所有表格標題之前。以下的美元數值是練習用的門檻，不是某個任務會花多少的估計。

`plugins` 行用停用的項目取代產生的 `besydr` 項目：該外掛會自行呼叫模型，會混進這次比較。項目依 `name` 合併，以最後一個為準。

工作階段門檻在自上次檢查點以來的累計費用達到 $1 時詢問是否繼續。接受會重設該檢查點。請求門檻在目前使用者請求開始後累積超過 $0.10 時，於檢查邊界停止後續執行。任一門檻設為 `0.0` 即停用。

```toml
max_session_spending_threshold = 1.0
max_request_spending_threshold = 0.10
cache_keepalive_enabled = false
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 1024
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[taps]
"spend-brief" = "octohub:auto"

[[roles]]
name = "budget"
system = "Answer briefly. When asked to call budget_probe, call it once and report its result."
welcome = "Budget exercise ready."

[roles.model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 512
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 3. 加入具有獨立模型對應的 tap 代理

儲存 `spend-tap/agents/spend-brief/default.toml`。這是你自己撰寫的本機 tap，因此不假設任何未發布的遠端代理。它的清單省略角色模型設定檔：上面的 `[taps]` 對應選定它的模型名稱，它繼承主要設定檔的其他參數。一般的 `budget` 角色則有自己的 512 輸出 token 設定檔。

```toml
[[roles]]
name = "spend_brief"
system = "Give concise answers. Use budget_probe once when the user requests it."
welcome = "Brief-answer exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

註冊 tap，然後驗證。執行期的 `--model` 覆寫優先於角色選擇；角色模型名稱優先於 tap 對應；tap 對應優先於主要模型名稱。兩個範例在此都使用已登入的閘道。

```bash
octomind tap tutorial/spend ./spend-tap
octomind config --validate
```

### 4. 安裝檢查點探測工具

這支腳本沒有外部相依套件。它的檔名會成為合成 `local` 伺服器下的工具名稱。第一次模型請求可以要求呼叫此工具；處理其結果時會在下一次模型呼叫前抵達花費檢查。

```bash
cat > .agents/tools/budget_probe <<'EOF'
#!/usr/bin/env python3
# @description Return a fixed marker for the spending checkpoint exercise.

print("PROBE OK")
EOF
chmod +x .agents/tools/budget_probe
.agents/tools/budget_probe
octomind run budget
```

### 5. 比較帳號用量與個別請求

逐行送出，每行等回答後再送下一行。`/usage` 抓取你的 Octomind 帳號的花費和配額；它不是各工作階段的總計，也不彙總獨立供應商帳號的帳單。`/info` 包含工作階段費用和 token。`/report` 讀取工作階段記錄，依請求分組費用和工具用量。

在報告中找這兩個請求。確切金額取決於實際的供應商計費；沒有預期的固定數字。本次隔離比較中已停用快取保溫，並關閉 Besydr 外掛。

```text
/mcp full
/usage
Call budget_probe once, then report its result in one sentence.
Explain the difference between a request threshold and a session threshold in two sentences.
/info
/report
/exit
```

### 6. 觀察低請求門檻

儲存 `.octomind-config/99-probe.toml`。它排序在後的檔名會覆寫步驟 2 的請求門檻。這個極小的正值門檻讓第一個收費的工具回合有機會在後續呼叫前停止。它不會讓第一次模型呼叫免費，也不會預先限制那次呼叫。

```toml
max_request_spending_threshold = 0.000000001
```

開一個新工作階段以載入新設定：

```bash
octomind config --validate
octomind run budget
```

如果第一次呼叫記錄到正的費用且呼叫了工具，請尋找 `REQUEST SPENDING THRESHOLD EXCEEDED` 和工具後續呼叫已取消的通知。純文字回應或零費用紀錄無法證明這個檢查點有觸發。檢查工具結構定義，再明確重試工具請求。

```text
Call budget_probe exactly once. Wait for its result before answering.
/report
/exit
```

### 7. 還原可用的請求門檻

用這份完整的根層級覆寫文件取代 `.octomind-config/99-probe.toml`：

```toml
max_request_spending_threshold = 0.10
```

以非互動方式執行一個 tap 代理任務。選用引數是代理名稱；訊息從 stdin 傳入。

```bash
printf '%s\n' 'Call budget_probe once and report its result.' | octomind run spend-brief --format plain
```

## 驗證是否有效

驗證合併後的設定，接著檢查儲存的設定和啟動摘要：

```bash
octomind config --validate
python3 -c 'import tomllib; print(tomllib.load(open(".octomind-config/99-probe.toml", "rb")))'
octomind config --show
```

確認設定有效，且 Python 輸出中的 `max_request_spending_threshold` 等於 `0.1`。`config --show` 是挑選過的摘要，不是完整的 TOML 傾印：它不會印出每個預算或保溫欄位。使用自訂設定路徑時，它顯示的路徑仍可能是預設路徑；請繼續使用上面匯出的路徑。步驟 6 的門檻通知是行為檢查，而 `/report` 提供觀察到的請求費用。

這些門檻使用檢查點當下已記錄的費用。進行中的請求可能超出，單一最終回答也不一定會到達工具後續檢查。它們不是各任務的預付保留額度。外掛的背景工作和獨立的外部服務也不會納入一個共用的硬上限。

## 變化做法

- 使用你自己的 OpenAI 憑證時，檢查 `test -n "$OPENAI_API_KEY"`，並把 `openai:gpt-5.6-sol` 作為角色模型名稱或 `"spend-brief"` 對應值。請依[供應商設定](../usage/04-providers.zh-tw.md)進行；比較實測報告。
- 移除 `plugins` 覆寫，讓需要完成檢查的任務再次執行 Besydr 外掛，然後把它的模型呼叫計入花費比較。請見 [Besydr 外掛](../usage/14-supervisor.zh-tw.md)。
- 只有在想讓受支援的供應商刷新快取時才啟用 `cache_keepalive_enabled = true`；ping 預算依模型定價推算，會自行停止。沒有保溫政策的供應商會略過。

## 疑難排解

**帳單超過門檻。** 檢查使用的是已累積費用，不是下一個請求的報價。調低門檻、降低輸出上限，並檢查工具後續呼叫和其他服務。不要把它當成供應商帳單上限。

**tap 使用的模型和預期不同。** 用 `/role` 和 `/info` 檢查解析出的角色。清單中角色的模型設定檔可以覆寫 `[taps]`，`--model` 又可以覆寫兩者。tap 對應只接受模型名稱字串。

**沒有帳號用量。** 如果 `/usage` 回報未登入，請重新執行 `octomind login`。獨立的供應商金鑰可以在沒有 Octomind 帳號的情況下執行工作階段，但其帳號帳單不在此指令範圍內。

**快取保溫沒有發出 ping。** 需要符合資格的供應商、可用的對話快照，以及在有限截止時間前足夠的閒置時間。啟用它不保證快取命中或省錢；請比較實際的工作階段報告。

## 另請參閱

- [設定參考](../reference/03-config-reference.zh-tw.md)
- [角色](../usage/06-roles.zh-tw.md)
- [Tap 系統](../integration/04-tap-system.zh-tw.md)
- [工作階段指令](../reference/02-session-commands.zh-tw.md)
- [壓縮與快取保溫](../usage/08-compression.zh-tw.md)
- [本機工具](../usage/17-local-tools.zh-tw.md)
- [供應商](../usage/04-providers.zh-tw.md)