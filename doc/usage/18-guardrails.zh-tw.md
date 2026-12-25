# 防護規則：安全的 AI 代理政策、掛鉤與驗證器

用 `.agents/guardrails.toml` 設定 AI 代理的防護規則：轉換工作階段的輸入、拒絕符合條件的工具呼叫，以及執行回饋腳本。本指南適合要設定這些規則、並了解它們執行邊界的專案作者。

如果需要針對使用者請求做語意檢查，Besydr 外掛有一項工具放行檢查（預設開啟）。它會在工具執行前進行，詳見 [Besydr 外掛](14-supervisor.zh-tw.md)和 [Besydr 的運作機制](https://besydr.com/docs/mechanics)。

## 開始使用

在專案根目錄建立一個輸入轉換腳本：

```bash
mkdir -p .agents scripts
cat > scripts/prepare-input.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' 'Project rule: distinguish observed results from assumptions.'
cat
EOF
chmod +x scripts/prepare-input.sh
```

把下面這個項目加進 `.agents/guardrails.toml`（如果檔案不存在就建立它）：

```toml
[[pipe]]
name = "prepare"
command = "./scripts/prepare-input.sh"
roles = ["developer"]
```

開一個新的工作階段來載入它：

```bash
printf '%s\n' 'Explain the project rule added to this request.' | octomind run developer --format jsonl
```

這個管線（pipe）會把規則加在輸入的前面。下面的範例是對這個檔案的替代或補充；請不要組合多個比對全部訊息的管線，因為每則訊息最多只能比對到一個。腳本範例假設使用 Unix，並且已安裝各自指定的直譯器；儲存之後要把每個檔案設成可執行。`command` 和 `script` 是執行檔路徑，而不是帶參數的 shell 指令字串。

## 總覽

| 區段 | 階段 | 作用 | 副作用 |
|---|---|---|---|
| `[[pipe]]` | 模型之前 | 在模型看到之前轉換或驗證使用者輸入 | 非零結束碼 → 直接中止；標準輸出取代使用者訊息 |
| `[[guard]]` | 呼叫之前 | 阻止某個工具執行 | 回傳一個合成的錯誤結果給模型 |
| `[[hook]]` | 結果之後 | 針對工具結果執行腳本 | 非零結束碼 → 腳本的標準輸出放進工作階段收件匣（在之後的請求中以系統管理的回饋送出） |
| `[[validator]]` | 回合結束 | 在助理的最後訊息之後執行腳本 | 非零結束碼 → 用 `<validation>` 包起來的標準輸出放進工作階段收件匣 |

這四種都寫在同一個檔案裡。沒有任何一項是必填的；沒有這個檔案就表示沒有自訂規則。外掛可以為某個工作階段註冊更多規則，Octomind 會把它們接在你寫的規則後面（詳見[常見問題](#常見問題)）。

**誰能阻擋、誰只能提醒：** 只有 `[[pipe]]` 和 `[[guard]]` 可以*阻擋*——管線在模型看到之前擋下訊息，guard 在工具呼叫執行之前擋下它。`[[hook]]` 和 `[[validator]]` 只能*提醒*：它們的回饋不會撤銷工具結果，而是把訊息放進收件匣，讓模型在下一輪讀到。

## 檔案位置

`<workdir>/.agents/guardrails.toml`，在工作階段開始時重新載入。解析錯誤會印到標準錯誤，並視為沒有自訂規則；壞掉的檔案永遠不會讓互動式工作階段當掉。如果是沒有人能回應的執行方式（透過管線輸入或使用 `--format`，不論是否搭配 `--daemon`），則會直接啟動失敗、顯示解析錯誤並以非零狀態碼結束，因此它絕不會在缺少本該執行的規則時照樣跑下去。

規則和執行歷史都限定在工作階段之內。修改檔案不會即時重新載入，要開一個新的工作階段才會重新讀取規則並重設歷史。

規則會執行的腳本會和規則一起做成快照：載入規則時讀取它們的內容，之後每次執行都使用 Octomind 資料目錄裡的私有副本（`<data>/guardrails/`），而不是工作目錄裡的檔案。因此在工作階段中途修改管線、掛鉤或驗證器腳本，規則仍照原樣執行，修改要到下次重新載入才生效。這也能防止代理靠改寫腳本來變更或停用規則。載入規則時就不存在的腳本，即使之後在工作階段中出現，也不會被撿起來。

由於 `$0` 指向私有副本，如果腳本要載入自己旁邊的檔案，就必須使用 `$OCTOMIND_SCRIPT_DIR`（原始腳本的目錄），而不是 `dirname "$0"`。相對於工作目錄的路徑照常有效，因為 `cwd` 仍然是工作階段的工作目錄。

## 比對語法

用在 `match`（guard、掛鉤）以及 `when` 的項目裡（guard、validator）：

```text
capability                       # any call to that capability
capability(regex)                # regex matched against full args JSON
capability(arg_name=regex)       # regex matched against a specific arg
```

- **capability**（能力名稱）：從 tap 清單或執行階段覆蓋層解析出來的 MCP 能力完整名稱（例如 `shell`、`filesystem-read`、`filesystem-write`）。比對是完全相等，不做前綴或模糊比對：工具名稱或 MCP 伺服器名稱只有在剛好也是解析出的能力名稱時才有效。沒有所屬能力的工具永遠不會比對到。
- **對完整參數 JSON 的正規表示式**：呼叫的參數物件序列化成 JSON 後再比對。適合「任何參數符合即可」的樣式。
- **指定參數**：正規表示式只比對該參數的值。字串參數直接比對（不含引號）；陣列、物件、數字則比對它們的 JSON 形式。舉例來說，`paths=secret` 會比對 `paths=["a","b/secret.env"]`，因為被搜尋的字串是 `["a","b/secret.env"]`。

> **一個詞、兩個命名空間。**「capability」這個詞出現在三個地方，卻有**兩種不同的意思**，請特別小心：
> - 在 `match` / `when` 的目標以及掛鉤的輸入資料（`capability` 欄位 / `OCTOMIND_CAPABILITY` 環境變數）裡，它指**能力名稱**，也就是擁有這個工具、解析出的 tap 能力（例如 `shell`、`filesystem-read`）。
> - 在 `[[guard]] has` 裡，它指**MCP 伺服器名稱**，也就是角色啟用中的某個 `[[mcp.servers]]` 項目名稱（例如 `core`、`runtime`、`orchestration`、`filesystem`）。這些*不是*能力名稱，所以 `has = "filesystem-read"` 只有在它剛好也是實際設定的伺服器名稱時才有效。

### 工具呼叫如何解析成能力

`match` / `when` 的目標，以及掛鉤的 `capability`／`OCTOMIND_CAPABILITY` 值，都使用**能力名稱**。Octomind 依下列方式把呼叫的 `(server, tool)` 組合解析成名稱：

1. **先看靜態 tap 清單**：從每個已安裝能力的 `allowed_tools` 建立 `(server, tool) → capability` 對應表。當能力的 `allowed_tools` 列出 `server:tool`（精確）或 `server:*`（萬用字元）時，它就「擁有」那個工具。精確的 `(server, tool)` 項目優先於 `server:*`；每個對應表內以最先發現的擁有者為準。
2. **再以執行階段覆蓋層作為備援**：接著檢查執行階段啟用能力時為靜態伺服器增加的工具，使用精確的工具名稱。
3. **沒有擁有者就不比對。** 兩種查詢都查不到的工具不會解析成任何能力，也無法符合比對語法的目標。直接設定的工具，只要有某個已安裝能力宣告了它的 `(server, tool)` 組合，仍然可以有擁有者。

所以像 `view` 工具的能力名稱，是在 `allowed_tools` 裡列出 `filesystem:view`（或 `filesystem:*`）的那個 tap 能力，而不是伺服器名稱 `filesystem`。`/mcp full` 顯示的是伺服器和工具名稱，不是解析出的能力歸屬表。要查歸屬，請檢查已安裝能力的供應商檔案，或在實際觀察時查看掛鉤輸入資料裡的 `capability` 值。下面的掛鉤不需要 `match` 過濾就能運作，連沒有能力擁有者的本機工具也適用：

```toml
[[hook]]
on = "any"
script = ".agents/hooks/show-owner"
```

```bash
mkdir -p .agents/hooks
cat > .agents/hooks/show-owner <<'EOF'
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
print(json.dumps({key: payload[key] for key in ("tool", "capability")}), file=sys.stderr)
sys.exit(1)
EOF
chmod +x .agents/hooks/show-owner
```

以 `/loglevel debug` 執行並觸發一次工具呼叫。這個診斷腳本以 1 結束，讓掛鉤執行器記錄它的標準錯誤；因為標準輸出是空的，不會產生收件匣回饋。用完之後請移除這個診斷掛鉤。

```text
/loglevel debug
Use an available read-only tool to inspect the project directory.
/loglevel info
```

## `when` 條件（帶符號的清單）

用於 `[[guard]]`（整個工作階段的歷史）和 `[[validator]]`（自上次執行以來的歷史）。每一項是一個比對目標，前面加上符號：

```toml
when = [
  "+filesystem-write",                  # was used
  "-shell(command=cargo test)",         # was NOT used
]
```

- `+target` = 相關歷史區間內至少有一次符合的呼叫。
- `-target` = 相關歷史區間內沒有任何符合的呼叫。

所有 `when` 項目以 AND 結合。歷史是工作階段中「被允許的呼叫」記錄，在執行之前就寫入；被擋下的呼叫不會寫入，而之後工具回傳錯誤也不會抹掉已允許的呼叫。

## `pipe` 防護規則：模型之前的輸入轉換

**在模型看到之前**，針對使用者的原始輸入執行符合條件的腳本。腳本從標準輸入收到使用者訊息，它的標準輸出會取代送給模型的訊息。非零結束碼會直接中止：訊息不會送給模型，畫面上顯示錯誤。

每則使用者訊息最多只能比對到一個 `[[pipe]]`，比對到多個是錯誤。

```toml
[[pipe]]
name    = "prepare"                        # required: identifier
command = "./scripts/prepare-input.sh"       # required: path relative to workdir
match   = ".*"                              # optional: regex on user message text
when    = "any"                             # optional: "first" | "any" (default)
roles   = ["developer"]                    # optional: role filter
```

### 語意

- 每則使用者訊息都會評估（受過濾條件限制）。
- 過濾條件的評估順序（先做成本最低的）：`roles` → `when` → `match`。
- 每則訊息最多只能比對一個管線。如果比對到兩個以上，就顯示錯誤，訊息不會送給模型。
- 管線在工作階段的工作目錄中執行。
- 等待輸出的逾時時間是 300 秒（和掛鉤、驗證器相同）；標準輸入會同時寫入。

### 欄位

| 欄位 | 型別 | 必填 | 說明 |
|---|---|---|---|
| `name` | 字串 | 是 | 識別名稱，用於錯誤訊息和 `PIPE_NAME` 環境變數 |
| `command` | 路徑 | 是 | 腳本路徑，相對於工作目錄（或絕對路徑） |
| `match` | 正規表示式 | 否 | 比對使用者訊息文字；空白表示比對所有訊息 |
| `when` | 列舉 | 否 | `"first"`（只有第一則訊息）或 `"any"`（預設，每則訊息） |
| `roles` | 字串清單 | 否 | 角色過濾；項目要和執行中代理的標籤完全相符，或寫出它的命名空間（`:` 之前的部分）。`developer` 符合 `developer` 和 `developer:acme`；`developer:acme` 只符合那個變體；`developer:default` 就是 `developer` |

### 腳本的約定

| 管道 | 用途 |
|---|---|
| **cwd** | 工作階段的工作目錄 |
| **stdin** | 原始的使用者訊息文字 |
| **env** | `OCTOMIND_ROLE`、`OCTOMIND_WORKDIR`、`OCTOMIND_SCRIPT_DIR`、`PIPE_NAME`、`PIPE_RUN_COUNT`、`SESSION_MESSAGE_COUNT` |
| **stdout** | 取代使用者訊息（原樣使用，不做修剪） |
| **stderr** | 以 debug 層級記錄；非零結束時用在拒絕錯誤訊息裡 |
| **exit 0** | 標準輸出成為新的使用者訊息 |
| **exit ≠ 0** | 直接中止：顯示錯誤，訊息不送給模型 |
| **逾時** | 300 秒；強制結束後直接中止 |

### 環境變數

| 變數 | 說明 |
|---|---|
| `OCTOMIND_ROLE` | 目前工作階段的角色（例如 `developer`） |
| `OCTOMIND_WORKDIR` | 工作階段工作目錄的路徑 |
| `OCTOMIND_SCRIPT_DIR` | 原始腳本所在的目錄（`$0` 是工作階段的快照副本） |
| `PIPE_NAME` | `[[pipe]]` 項目的 `name` 欄位 |
| `PIPE_RUN_COUNT` | 這個管線在本工作階段被呼叫的次數（從 `1` 開始） |
| `SESSION_MESSAGE_COUNT` | 經過管線處理路徑的訊息數，包含目前這次嘗試（即使沒有管線符合或被拒絕也算）；它不是斜線指令的次數 |

### 範例：驗證輸入格式

```toml
[[pipe]]
name    = "validate"
command = "./scripts/validate-input.sh"
```

把下面內容存成 `scripts/validate-input.sh`，再執行 `chmod +x scripts/validate-input.sh`：

```bash
#!/usr/bin/env bash
set -euo pipefail
input=$(cat)
if [[ "$input" != Task:* ]]; then
  printf '%s\n' 'Start the request with Task: followed by the work to do.' >&2
  exit 1
fi
printf '%s\n' "$input"
```

用這個管線取代快速上手裡的那一個之後，試試看：

```bash
printf '%s\n' 'Task: Explain the project layout.' | octomind run developer --format jsonl
```

已知的斜線指令是另外分派的；管線並不能用來禁止 `/exit` 或 `/done`。

### 範例：在第一則訊息加上脈絡

沿用快速上手的腳本，把比對全部的項目換成下面這個管線：

```toml
[[pipe]]
name    = "context-enricher"
command = "./scripts/prepare-input.sh"
when    = "first"
roles   = ["developer"]
```
---

## `[[guard]]`：呼叫之前的拒絕規則

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"   # required: DSL target on the call
has     = "filesystem"                   # optional: MCP server must be in merged config
when    = ["-filesystem-read"]           # optional: history filter
message = "rm -rf blocked."              # required: shown to the model
```

### 語意

- 依宣告順序評估，**以第一個符合的規則為準**。
- 所有條件以 AND 結合。只有在下列全部成立時才觸發：
  - `match` 目標符合目前的呼叫，而且
  - 每一個 `has` 項目都是合併後角色設定裡某個 MCP **伺服器**的名稱，而且
  - 每一個 `when` 項目都符合工作階段的呼叫記錄。
- **`has` 使用的是 MCP 伺服器名稱，不是能力名稱。** 它檢查的是目前角色啟用中的 `[[mcp.servers]]` 項目集合（例如 `core`、`runtime`、`orchestration`、`filesystem`），_不是_ `match`／`when` 使用的能力詞彙。這項檢查讀的是合併後設定裡的伺服器名稱，不會確認是否實際連上，也不包含所有動態註冊的伺服器。
- 規則觸發時，呼叫會在執行器啟動之前就被**擋下**。模型收到一個合成的工具錯誤：`[guardrail] <message>`。

### 欄位

| 欄位 | 型別 | 必填 | 說明 |
|---|---|---|---|
| `match` | 比對目標 | 是 | 要比對的呼叫 |
| `has` | 字串或清單 | 否 | 以已設定的 MCP **伺服器**名稱過濾（例如 `core`、`filesystem`）；空白表示不過濾。不是能力名稱。 |
| `when` | `+/-target` 清單 | 否 | 歷史過濾；空白表示不過濾 |
| `message` | 字串 | 是 | 模型看到的文字 |

### 範例：分級的 shell 政策

這些範例需要已安裝能力的歸屬名稱 `shell` 和 `filesystem-read`，以及（在使用 `has` 的地方）一個名為 `filesystem` 的已設定伺服器。它們比對的是參數的字面文字，而不是 shell 的語意，因此無法涵蓋所有等效的破壞性指令。

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?\\s+/)"
message = "Refusing rm -rf on root paths."

[[guard]]
match   = 'shell(command=git push.*(?:--force(?:\s|$)|-f(?:\s|$)))'
message = "Force push blocked. Use --force-with-lease and ask first."

[[guard]]
match   = "shell(command=^ls\\b)"
has     = "filesystem"
when    = ["-filesystem-read"]
message = "Use the available file-listing tool instead of ls."
```

`has = "filesystem"` 檢查合併後的角色設定裡有 `filesystem` MCP 伺服器；`when = ["-filesystem-read"]` 檢查本工作階段還沒用過 `filesystem-read` 這項*能力*——兩個不同的命名空間搭配運作。

### 效能

guard 會**在任何工具啟動之前，依呼叫抵達順序整批評估**。每個被允許的呼叫都會記入工作階段記錄，讓同一批的下一個呼叫透過 `when` 看得到，即使前一個呼叫還沒執行或成功。被擋下的呼叫不會到達執行器，不浪費時間。

---

## `[[hook]]`：結果之後的腳本

```toml
[[hook]]
match  = "shell(command=^cargo build)"   # optional: filter on the call
result = "error\\[E\\d+\\]"              # optional: regex on result text
on     = "any"                           # optional: "success" | "error" | "any"
script = ".agents/hooks/cargo-summary.sh"   # required: path relative to workdir
```

### 語意

- 在每個工具結果產生後觸發，時機是一般工具批次完成之後、截斷或精簡以及送給模型之前。
- 所有符合的掛鉤都會執行（沒有「以第一個符合者為準」），多個掛鉤可以組合。
- 被防護規則擋下的工具會略過，因為它的合成結果不是真正的結果。
- 腳本透過標準輸入和環境變數取得工具脈絡。結束碼 0 表示什麼都不做；非 0 表示把標準輸出放進工作階段收件匣（在之後的請求中以系統管理的回饋送出）。標準輸出會先修剪，如果修剪後是空的，即使結束碼非 0 也不放入任何內容。

### 欄位

| 欄位 | 型別 | 必填 | 說明 |
|---|---|---|---|
| `match` | 比對目標 | 否 | 呼叫過濾；空白或只有空白字元表示任何工具（略過，視為不過濾） |
| `result` | 正規表示式 | 否 | 比對結果文字；`result = ""` 會編譯成比對任何內容的正規表示式（和略過空值的 `match` 不同），所以任何結果（包括空的）都符合 |
| `on` | 列舉 | 否 | `success`、`error` 或 `any`（預設） |
| `script` | 路徑 | 是 | 相對於工作目錄或絕對路徑 |

### 腳本的約定

| 管道 | 用途 |
|---|---|
| **cwd** | 工作階段的工作目錄 |
| **stdin** | JSON `{capability, tool, tool_id, params, result, success}`（`capability` 是解析出的能力名稱；如果工具不屬於任何能力則為 `null`） |
| **env** | `OCTOMIND_CAPABILITY`、`OCTOMIND_TOOL`、`OCTOMIND_SUCCESS=1\|0`、`OCTOMIND_WORKDIR`、`OCTOMIND_SCRIPT_DIR` |
| **stdout** | 結束碼非 0 時放進工作階段收件匣；先修剪 |
| **stderr** | 非零結束時以 debug 記錄，絕不注入；結束碼 0 時的 stderr 不記錄 |
| **exit 0** | 什麼都不做 |
| **exit ≠ 0** | 修剪後的標準輸出 → 收件匣；如果修剪後是空的，什麼都不放 |
| **逾時** | 300 秒；強制結束後不注入 |

### 範例：每次建置後解析 cargo 錯誤

```toml
[[hook]]
match  = "shell(command=cargo (build|test|check))"
result = "error\\["
script = ".agents/hooks/cargo-summary.sh"
```

把下面內容存成 `.agents/hooks/cargo-summary.sh`（需要 `jq`），並設成可執行：

```bash
#!/usr/bin/env bash
set -euo pipefail
payload=$(cat)
errors=$(printf '%s' "$payload" | jq -r '.result' | grep -oE 'error\[E[0-9]+\]' | sort -u || true)
[ -z "$errors" ] && exit 0
printf '%s\n' "Build emitted: $errors. Inspect the diagnostics before continuing."
exit 1
```

```bash
chmod +x .agents/hooks/cargo-summary.sh
printf '%s' '{"capability":"shell","tool":"shell","tool_id":"build-1","params":{"command":"cargo check"},"result":"error[E0308]: mismatched types","success":false}' | .agents/hooks/cargo-summary.sh
```

直接這樣呼叫應該會印出診斷訊息並以 1 結束；它並不會執行 Cargo。

---

## `[[validator]]`：回合結束腳本

```toml
[[validator]]
name   = "test-before-done"
match  = "(?i)\\b(done|finished|completed)\\b"   # optional: regex on assistant message
when   = [                                        # optional: tool-history filter
  "+filesystem-write",
  "-shell(command=cargo test)",
]
roles  = ["developer"]                            # optional: role filter
script = ".agents/validators/remind-tests.sh"
```

### 語意

- 在助理回合結束時觸發一次（模型給出不再呼叫工具的最後訊息之後）。
- 每個驗證器在工作階段呼叫記錄裡有自己的游標。`when` 是針對 `call_log[cursor..]` 評估的，也就是**自這個驗證器上次執行以來的呼叫**。執行後游標前進到 `call_log.len()`。
- 所有過濾條件以 AND 結合。如果都沒有設定，就每個回合都觸發（類似技能）。
- 防護規則的驗證器在**每一個**助理回合結束時執行（只受 `roles`／`when`／`match` 過濾）。它和技能 `SKILL.md` 的驗證腳本是兩個獨立的系統，**不受** `[skills].auto_validation` 設定旗標控制——那個旗標只控制技能驗證器。
- 結束碼非 0 時，標準輸出先修剪，再包成 `<validation validator="<name>">…</validation>` 並放進工作階段收件匣。如果修剪後是空的，即使結束碼非 0 也不放入任何內容。

### 欄位

| 欄位 | 型別 | 必填 | 說明 |
|---|---|---|---|
| `name` | 字串 | 是 | 唯一識別名稱，用於游標和 XML 標籤 |
| `match` | 正規表示式 | 否 | 比對助理最後訊息的文字 |
| `when` | `+/-target` 清單 | 否 | 對自上次執行以來的區段做歷史檢查 |
| `roles` | 字串清單 | 否 | 角色過濾；項目要和執行中代理的標籤完全相符，或寫出它的命名空間（`:` 之前的部分）。`developer` 符合 `developer` 和 `developer:acme`；`developer:acme` 只符合那個變體；`developer:default` 就是 `developer` |
| `script` | 路徑 | 是 | 相對於工作目錄或絕對路徑 |

### 過濾短路順序（成本最低的先做）

1. **角色過濾**：如果清單裡沒有任何項目符合目前工作階段的角色，就完全略過這個驗證器。
2. **`when` 過濾**：從這個驗證器的游標位置切出呼叫記錄，執行 `+used / -unused` 檢查。
3. **`match` 正規表示式**：對助理最後訊息的文字執行比對。

只有通過全部三道過濾的驗證器才會啟動它的腳本。游標在**非同步執行任務排定時**就前進，此時還不知道作業系統的行程是否成功啟動。啟動失敗、逾時或非零結束碼，仍然會消耗掉那段歷史區間。

### 腳本的約定

| 管道 | 用途 |
|---|---|
| **cwd** | 工作階段的工作目錄 |
| **stdin** | JSON `{validator, role, assistant_text, triggered_by:[{capability,params}, …]}` |
| **env** | `OCTOMIND_VALIDATOR`、`OCTOMIND_ROLE`、`OCTOMIND_WORKDIR`、`OCTOMIND_SCRIPT_DIR` |
| **stdout** | 修剪後，若結束碼非 0 就包裝並放進收件匣 |
| **stderr** | 非零結束時以 debug 記錄；結束碼 0 時的 stderr 不記錄 |
| **exit 0** | 什麼都不做 |
| **exit ≠ 0** | `<validation validator="<name>">stdout</validation>` → 收件匣；如果修剪後的標準輸出是空的，什麼都不放 |
| **逾時** | 300 秒 |

`triggered_by` 列出自上次執行以來的區段裡符合 `+used` 目標的呼叫。如果驗證器沒有設定任何 `+used` 目標，它則包含該區段裡的**每一次**呼叫，也就是自這個驗證器上次執行以來發生的一切，因此常駐的驗證器仍然看得到完整的活動區間。

### 範例：修改後提醒檢查

歷史無法證明測試通過了：下面的否定 shell 條件表示沒有嘗試過符合的呼叫，而不是沒有成功的執行。腳本要求模型遵守使用者的驗證指示。

```toml
[[validator]]
name   = "test-after-edit"
when   = ["+filesystem-write", "-shell(command=cargo test)"]
script = ".agents/validators/remind-tests.sh"
```

把下面內容存成 `.agents/validators/remind-tests.sh` 並設成可執行：
```bash
#!/usr/bin/env bash
printf '%s\n' "Edits were attempted without a recorded cargo test call. Follow the user’s verification instructions and report validation limits."
exit 1
```

```bash
mkdir -p .agents/validators
# Save remind-tests.sh above in this directory before running chmod.
chmod +x .agents/validators/remind-tests.sh
```

### 範例：常駐的回覆檢查

```toml
[[validator]]
name   = "validation-statement"
script = ".agents/validators/validation-statement"
```

沒有任何過濾條件，表示它透過共用的回覆路徑在每個回合結束時執行。把下面的完整腳本存成 `.agents/validators/validation-statement`：

```python
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
if "validation" not in payload["assistant_text"].lower():
    print("Include a validation statement describing what you checked and what remains unverified.")
    sys.exit(1)
```

```bash
chmod +x .agents/validators/validation-statement
printf '%s' '{"validator":"validation-statement","role":"developer","assistant_text":"Changed the docs.","triggered_by":[]}' | .agents/validators/validation-statement
```

直接執行這項檢查會輸出回饋並以 1 結束；要得到結束碼 0，就在內容裡加上驗證說明。防護規則的驗證器沒有 `[skills].max_retries` 上限，所以腳本要設計成問題一旦處理完就停止輸出回饋。

---

## 歷史記錄的運作方式（呼叫記錄）

對於一般的工具批次，工作階段維護一份依序排列的呼叫記錄：`Vec<(capability, params)>`。每一個**被允許**的工具呼叫都在執行前附加上去，所以即使外部工具之後回傳錯誤，呼叫仍留在歷史裡。被擋下的呼叫從未執行，因此不記錄。

- `[[guard]]` 的 `when` 讀取整份記錄（整個工作階段的歷史）。
- `[[validator]]` 的 `when` 讀取 `log[cursor..]`，游標是每個驗證器各自的。
- `[[hook]]` 不使用 `when`，它是針對單一結果的反應。

這些條件追蹤的是嘗試過的呼叫，而不是結果。`+shell(command=cargo test)` 條件可能因為一次失敗的測試，或同一批次裡較早被允許的呼叫而成立。要確認是否成功，請使用實際的腳本檢查或工具結果。

主工作階段裡單一呼叫的 `tap` 動作 `capability` 會行內執行。`[[guard]]` 規則適用於它，它也會進入呼叫記錄，但 `[[hook]]` 腳本不會為它執行。防護規則並不是完整的行程或檔案系統沙箱。

---

## 執行順序

```text
User sends message
  ├── run_pipe (pre-model):
  │     evaluate [[pipe]] rules (roles → when → match)
  │     at most one pipe may match; multiple = error
  │     if matched → spawn script, stdin = user message
  │       exit 0 → stdout replaces user message
  │       exit ≠ 0 → hard stop, error displayed
  │     if no match → pass through unchanged
LLM receives (possibly transformed) user message
LLM emits tool calls [t0, t1, …]
  ├── check_batch (pre-call):
  │     for each ti in arrival order:
  │       resolve capability
  │       evaluate [[guard]] rules
  │       if blocked → don't spawn, return synthetic error
  │       if allowed → record in call log; execute after batch checks
  ├── join_all (parallel tool execution)
  ├── run_hooks (post-result):
  │     for each (call, real result):
  │       evaluate [[hook]] rules
  │       spawn matching scripts in parallel
  │       non-zero exits with non-empty (trimmed) stdout → inbox push
  ├── truncate large plain-text outputs (a plugin may also condense them)
  ├── return results to the LLM
LLM produces final assistant message (no more tool calls)
  ├── run_turn_validators:
  │     for each [[validator]] in declaration order:
  │       role filter → when filter → match filter
  │       survivors spawn scripts; advance their cursors immediately
  │         (cursor moves regardless of exit code — "the validator ran")
  │       collect outputs; non-zero exits → wrap + inbox push
Inbox feedback flows into a subsequent API request as system-managed user-role content
```

---

## 收件匣路由

掛鉤和驗證器注入的內容會進入**工作階段收件匣**，也就是技能驗證器、排程訊息、webhook 等共用的同一個佇列。工作階段迴圈在下一次 API 請求之前清空收件匣。每個以非零結束且修剪後標準輸出非空的腳本會產生一筆收件匣項目，並依排入順序送出。

防護規則發出的收件匣來源類型（JSONL/WebSocket 輸出裡的 `source_kind` 欄位）：

| 來源 | 何時出現 |
|---|---|
| `guardrail_hook` | 某個 `[[hook]]` 腳本以非零結束（且修剪後的標準輸出非空） |
| `guardrail_validator` | 某個 `[[validator]]` 腳本以非零結束（且修剪後的標準輸出非空） |

這兩個值讓你能把防護規則注入的內容，和共用同一佇列的其他收件匣來源區分開來——`skill_validator`、`schedule`、`monitor`、`background_job`、`webhook`、`tap_run`、`skill` 和 `inject`。在 JSONL/WebSocket 串流裡依 `source_kind` 搜尋，就能只篩出防護規則的輸出。完整的結構化輸出格式請參閱 [WebSocket 伺服器](../integration/01-websocket-server.zh-tw.md)。

---

## 撰寫建議

- **先寬鬆，再逐步收緊。** 寫錯的 `[[guard]]` 會擋住正事，寫錯的 `[[validator]]` 只是一直嘮叨。反覆調整時，優先用驗證器。
- **用 `+used / -unused` 寫條件規則，而不是另外堆 `[[guard]]`。** 用 `when` 組合兩條規則，比三條不看歷史的規則清楚。
- **腳本要快。** 掛鉤和驗證器腳本在回合邊界同步執行，一個 30 秒的腳本就是 30 秒的停頓。300 秒逾時是最後防線，不是目標。
- **stdout 是訊息，stderr 是除錯。** 如果你注入了雜訊，它會佔用模型脈絡，還可能引發另一次回覆。回饋是系統管理的，不是新的使用者指示，請寫得精確。
- **先確認腳本行為。** 先用上面直接餵標準輸入的範例，再觀察工作階段實際的注入。例如裝好 validation-statement 驗證器之後：

```bash
printf '%s\n' 'Reply with the single word Hello.' | octomind run developer --format jsonl \
  | jq 'select(.type == "injected") | select(.source_kind == "guardrail_validator")'
```

這項檢查看的是回饋事件，而不是某個 guard 是否擋下工具。guard 回傳的是工具錯誤而不是注入的掛鉤或驗證器事件，而且模型選擇哪個工具也可能不同。

---

## 和技能的差別

| | 技能驗證器（`programming-rust` 等） | 防護規則（`[[validator]]`） |
|---|---|---|
| 來源 | `<tap>/agents/<namespace>/skills/<name>/validate` | `.agents/guardrails.toml`（專案） |
| 觸發 | 技能啟用中且驗證開啟 | 在防護規則檔案中宣告 |
| 狀態 | 技能自動啟用 | 每個驗證器各自的呼叫記錄游標 |
| 過濾 | 技能啟用時一律執行 | `roles` + `when` + `match` |
| 受 `[skills].auto_validation` 控制 | 是，這個旗標開關技能的驗證腳本 | 否，防護規則驗證器一律在回合結束時執行 |
| 包裝格式 | `<validation skill="…">` | `<validation validator="…">` |

兩者共用收件匣路徑和「失敗才啟動」的模式，但位於不同層級：技能可以跨專案重複使用，防護規則則是專案本機的政策。

## 常見問題

**為什麼規則沒有載入？** 在互動式工作階段中，解析錯誤會讓整個自訂檔案失效（非互動式執行則改為拒絕啟動）。請檢查 TOML 語法、正規表示式的跳脫、帶符號的 `when` 項目，以及管線和驗證器名稱是否唯一。開一個新的工作階段並查看除錯輸出：

```bash
octomind config --log-level debug
octomind run developer
```

**為什麼拒絕規則沒有比對上？** 它的目標是解析後的能力名稱，而不是工具名稱。請使用上面的歸屬掛鉤；沒有擁有者的工具需要不過濾的掛鉤或其他強制機制。`has` 檢查的是設定裡的伺服器成員，`roles` 過濾比對的是代理的標籤或命名空間。

**為什麼沒有腳本回饋？** 掛鉤和驗證器只在非零結束且標準輸出非空時注入。逾時或啟動失敗不會注入修正回饋。請檢查執行權限和腳本路徑。逾時時直接子行程會被終止，但不保證清理它的後代行程。

**自動產生的規則會覆寫這個檔案嗎？** 不會。外掛可以為工作階段註冊規則，Octomind 會把它們接在自訂規則後面。Besydr 外掛對它產生的規則就是這麼做的，這些規則預設開啟；用它的 `/learning evolution` 指令管理。詳見[學習](13-learning.zh-tw.md)。

## 原始碼參考

| 項目 | 原始碼 |
|---------|--------|
| 檔案結構與比對 | [src/config/guardrails.rs](../../src/config/guardrails.rs) |
| 工作階段狀態、歸屬、歷史 | [src/session/guardrails.rs](../../src/session/guardrails.rs) |
| 管線執行 | [src/session/pipe.rs](../../src/session/pipe.rs) |
| 掛鉤與驗證器 | [src/session/hooks.rs](../../src/session/hooks.rs) |
| 批次順序與收件匣路由 | [src/session/chat/response/tool_execution.rs](../../src/session/chat/response/tool_execution.rs)、[src/session/inbox.rs](../../src/session/inbox.rs) |
| 外掛註冊的規則 | [src/session/guardrails.rs](../../src/session/guardrails.rs)（`sync_plugin_rules`） |

## 另請參閱

- [技能](15-skills.zh-tw.md)
- [本機工具](17-local-tools.zh-tw.md)
- [Token 效率](16-token-efficiency.zh-tw.md)
- [跨工作階段學習](13-learning.zh-tw.md)
- [WebSocket 伺服器](../integration/01-websocket-server.zh-tw.md)
- [設定參考](../reference/03-config-reference.zh-tw.md)
