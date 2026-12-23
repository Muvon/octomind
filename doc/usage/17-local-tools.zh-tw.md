# 本機工具：把專案腳本變成 MCP 工具

本機工具讓你把專案裡的腳本當成 MCP 動作提供給模型使用，而且不必新增任何 MCP 伺服器設定。本指南說明腳本標頭、輸入和輸出的寫法，以及 Octomind 如何探索工具、發生錯誤時會如何處理。

## 快速入門

```bash
mkdir -p .agents/tools
cat > .agents/tools/echo <<'EOF'
#!/usr/bin/env bash
# @description Echo a message back, optionally uppercased.
# @param *message string The text to echo
# @param uppercase boolean Uppercase the output

set -euo pipefail
: "${OCTOMIND_PARAM_MESSAGE:?message is required}"

if [[ "${OCTOMIND_PARAM_UPPERCASE:-false}" == "true" ]]; then
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE" | tr '[:lower:]' '[:upper:]'
else
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE"
fi
EOF
chmod +x .agents/tools/echo

octomind run developer
```

在工作階段中，模型現在可以在 `local` 伺服器底下看到 `echo` 這個工具。執行 `/mcp list`（或用 `/mcp full` 查看參數的結構定義），確認它已經被探索到：

```text
/mcp full
Call the echo tool with message "hello" and uppercase true.
```

呼叫 `echo` 工具時傳入的引數如下：

```json
{"message":"hello","uppercase":true}
```

成功時的結果是 `HELLO`。如果想不透過模型、直接檢查這支腳本，可以執行：

```bash
printf '%s' '{"message":"hello","uppercase":true}' | \
  OCTOMIND_PARAM_MESSAGE=hello OCTOMIND_PARAM_UPPERCASE=true .agents/tools/echo
```

## 檔案約定

| 面向 | 規則 |
|---|---|
| **路徑** | `<workdir>/.agents/tools/<tool-name>`（不加副檔名） |
| **工具名稱** | 就是檔名，必須符合 `[A-Za-z0-9_-]+`。以 `-` 或 `.` 開頭的名稱會被略過，含有其他無效字元的名稱（例如帶有副檔名的 `.`）也一樣。 |
| **可執行權限** | 在 Unix 上必須先執行 `chmod +x`；沒有執行權限的檔案會被略過（記錄在 debug 層級）。在非 Unix 平台（例如 Windows）上不檢查執行位元，任何存在的檔案都視為可以執行，實際能否執行由作業系統決定。 |
| **Shebang** | 第 1 行可以是 `#!...` 形式的 shebang，解析標頭時會略過這一行。Unix 上的文字腳本請用 shebang 指定直譯器；Windows 直接啟動行程時，不會提供 Bash 或 shebang 的轉接機制。 |
| **標頭** | 檔案開頭的註解區塊，可以使用 `#`、`//`、`--` 這幾種註解前綴。解析到以下任一情況就停止：遇到程式碼、註解開始後遇到第一個空行，或已讀滿 80 行。 |

請選用註解前綴受支援、而且系統上已安裝直譯器的語言。以下範例使用 Bash、Python 和 Node；腳本能否直接執行，取決於你的平台。

## 標頭結構定義

```bash
#!/usr/bin/env bash
# @description Short summary the model sees in the tool list. Continuation
# lines without an @ tag continue the tag above them, @description or
# @param — keep multi-line descriptions readable.
# @param *target string Path to operate on
# @param force boolean Overwrite if the destination exists
# @param count integer Number of iterations
```

### 標籤

| 標籤 | 必填 | 說明 |
|---|---|---|
| `@description`（或 `@desc`） | 是 | 自由格式的文字。後續沒有以 `@` 開頭的行會接在它後面。 |
| `@param NAME TYPE DESC`（或 `@arg`） | 可重複 | 宣告一個參數，詳見下文。後續沒有以 `@` 開頭的行會接在該參數的說明後面。 |

遇到不認識的標籤時，只會記一筆 debug 紀錄然後忽略它，這樣格式日後可以擴充，也不會讓現有的工具失效。

### 參數語法

```text
@param [*]NAME TYPE DESCRIPTION...
```

- **必填**：在名稱前面加上 `*`（例如 `*target`），這和 octomind 在 `/mcp full` 輸出中標示必填參數的方式一致。`*` 必須緊貼著名稱，要寫成 `*target`，不能寫成 `* target`。
- **選填**：名稱前面不加任何前綴，這是預設值。
- **TYPE**：可以是 `string`、`number`、`integer`、`boolean`、`array`、`object` 其中之一。常見的別名會轉成標準名稱（`str`→string、`int`→integer、`num`/`float`→number、`bool`→boolean、`list`→array、`obj`/`map`→object）。如果省略類型或寫了不認識的類型，就當作 `string`。
- **DESCRIPTION**：類型後面的所有文字，各部分以單一空格串接，會顯示在工具的參數說明中。

只寫 `*` 而沒有名稱（例如 `@param * string ...`），或是空白的 `@param` 行，都會直接略過而不提示（只記在 debug 紀錄中）。如果某個參數好像不見了，請檢查名稱的格式是否正確。

下面的範例涵蓋各種寫法：

```bash
# @param *target string  Required path argument
# @param force boolean   Optional flag (no * prefix)
# @param count integer   Optional, default behavior left to the script
# @param tags array      Optional list, JSON-encoded on stdin
```

### 結構定義產生

標頭會轉換成標準的 JSON-Schema 工具定義：

```json
{
  "name": "echo",
  "description": "Echo a message back, optionally uppercased.",
  "parameters": {
    "type": "object",
    "properties": {
      "message":   {"type": "string",  "description": "The text to echo"},
      "uppercase": {"type": "boolean", "description": "Uppercase the output"}
    },
    "required": ["message"]
  }
}
```

結構定義的作用是告訴模型該傳哪些值。本機執行器在啟動腳本之前，不會檢查必填欄位或型別，所以請在腳本裡自行驗證輸入。選填參數不會自動產生預設值；這種標頭格式也無法替陣列定義元素的結構，或替物件定義巢狀結構。

## 呼叫約定

模型呼叫工具時，octomind 會啟動腳本，並透過下列管道傳遞資料：

| 管道 | 內容 |
|---|---|
| **stdin** | 包含所有參數的 JSON 物件（`{"message":"hi","uppercase":true}`）。只寫入一次，接著送出 EOF。 |
| **env `OCTOMIND_PARAM_<UPPER>`** | 每個參數各有一個環境變數。字串、數字和布林值會轉成一般的字串形式；陣列和物件會序列化成 JSON 字串；`null` 會變成空字串。只有實際傳入的參數才會設定。 |
| **env `OCTOMIND_TOOL_NAME`** | 工具名稱，方便同一支執行檔處理多個工具。 |
| **env `OCTOMIND_WORKDIR`** | 工作階段的工作目錄（同時也是 `cwd`）。 |
| **stdout** | 顯示給模型看的結果內容。 |
| **stderr** | 只要 stderr 不是全為空白，就會以 `[stderr]` 標記附加在結果後面，即使執行成功（exit 0）也一樣。因此 stderr 只應輸出你希望模型看到的內容，不要把進度訊息寫到這裡。 |
| **結束代碼** | 非零代表工具發生錯誤。錯誤訊息是 `local tool '<name>' exited with status <code>`，如果有輸出內容，後面會先接 `[stderr]` 區塊，再接另一個 `[stdout]` 區塊。 |

請依照使用的語言選擇合適的輸入方式。Bash 腳本通常讀取環境變數，Python 腳本則常從 stdin 解析 JSON。每次呼叫時，都會收到 JSON 資料和對應已傳入參數的環境變數。子行程也會繼承父行程的環境變數，所以請避免全域匯出 `OCTOMIND_PARAM_*`。呼叫腳本時不會傳入任何位置引數。

### Bash 範例（讀取環境變數）

把下面的內容存成 `.agents/tools/greet`，並像快速入門中一樣設為可執行。

```bash
#!/usr/bin/env bash
# @description Greet someone politely.
# @param *who string Person to greet
# @param shout boolean Yell the greeting
set -euo pipefail
greeting="Hello, ${OCTOMIND_PARAM_WHO}"
if [[ "${OCTOMIND_PARAM_SHOUT:-false}" == "true" ]]; then
  greeting="$(printf '%s' "$greeting" | tr '[:lower:]' '[:upper:]')!"
fi
printf '%s\n' "$greeting"
```

### Python 範例（從 stdin 讀取 JSON）

把下面的內容存成 `.agents/tools/sum-values`：

```python
#!/usr/bin/env python3
# @description Sum a list of integers.
# @param *values array JSON list of integers, e.g. [1,2,3]
import json
import sys
params = json.load(sys.stdin)
values = params.get("values")
if not isinstance(values, list) or any(type(value) is not int for value in values):
    print("values must be a list of integers", file=sys.stderr)
    sys.exit(1)
print(sum(values))
```

存檔之後，可以這樣測試：

```bash
chmod +x .agents/tools/sum-values
printf '%s' '{"values":[1,2,3]}' | .agents/tools/sum-values
```

結果是 `6`。

### Node 範例

把下面的內容存成 `.agents/tools/capitalize`，並設為可執行：

```javascript
#!/usr/bin/env node
// @description Capitalize a string.
// @param *text string Input text
let buf = '';
process.stdin.on('data', d => buf += d);
process.stdin.on('end', () => {
  const { text } = JSON.parse(buf || '{}');
  if (typeof text !== 'string') {
    console.error('text must be a string');
    process.exitCode = 1;
    return;
  }
  console.log(text.toUpperCase());
});
```

```bash
chmod +x .agents/tools/greet .agents/tools/capitalize
printf '%s' '{"text":"hello"}' | .agents/tools/capitalize
```

## 探索與生命週期

- **時機**：每次 Octomind 重建可用函式清單時會探索一次，分派和執行本機工具時會再探索一次。探索的做法是用 `read_dir` 讀取目錄再解析標頭，結果不會快取。
- **位置**：**工作階段目前的工作目錄**。如果在工作階段進行中用 workdir 工具切換了目錄，下一回合的工具清單就會反映新的位置。
- **一律啟用**：本機工具會自動加進每個角色的工具清單。你不需要新增 `[[mcp.servers]]` 項目，也沒有 `allowed_tools` 可以過濾；本機工具刻意設計成與角色無關（型態類似 `OCTOMIND_SKILLS`，但由檔案是否存在決定，而不是由環境變數決定）。
- **名稱衝突**：如果本機工具和角色所用伺服器上的某個工具同名，工作階段會啟動失敗，出現 `Duplicate tool names` 錯誤並指出兩個來源，這時請把腳本改名。如果名稱和工作階段進行中新增的工具相同，則以新增的工具為準。把腳本命名為 `shell` 並不會讓它意外取代 `shell`。
- **熱重載**：直接編輯並存檔即可。每次執行都會重新讀取腳本，下一次重建函式清單時就會公布更新後的結構定義，不需要重新啟動工作階段。

## 錯誤與特殊情況

| 症狀 | 原因 | 解決方法 |
|---|---|---|
| 在 `/mcp` 的 `local` 伺服器底下看不到工具 | 檔案沒有執行權限（Unix） | `chmod +x .agents/tools/<name>` |
| 在 `/mcp` 的 `local` 伺服器底下看不到工具 | 標頭缺少 `@description` | 加上這一行；debug 紀錄會顯示 `parse … failed: missing @description` |
| 在 `/mcp` 的 `local` 伺服器底下看不到工具 | 檔名含有 `.`（例如 `mytool.sh`），或以 `-`、`.` 開頭 | 拿掉副檔名和開頭的標點符號，改成 `mytool` |
| 輸出中出現替代字元 | 二進位或非 UTF-8 的 stdout 在解碼時有資料遺失 | 輸出 UTF-8 文字（不一定要是 JSON） |
| 工具逾時 | stdin 傳送完畢後，等待輸出超過 300 秒；本機工具無法調整這個上限 | 讓腳本執行得更快，或拆成多次呼叫 |
| 參數值不如預期 | 腳本沒有驗證，就假設參數一定存在或型別正確 | 在結構定義中標示必填欄位，並在腳本裡驗證輸入 |

這個 300 秒的計時只涵蓋等待輸出的時間，不包括啟動失敗時的重試，也不包括寫入 stdin 的時間。逾時或取消時，直接啟動的子行程會在其控制代碼被釋放（drop）時終止，但不保證它衍生的整個行程樹都會清除。請讓腳本的執行時間有明確的上限；如果要接收大型 JSON 資料，請從 stdin 讀取。

如果想知道探索時某些檔案為什麼被略過，可以提高紀錄等級：在設定中加上 `log_level = "debug"`、在工作階段中執行 `/loglevel debug` 指令，或使用追蹤（tracing）設定。`--log-level` 是 `octomind config` 的選項，會把設定永久寫入。

```text
/loglevel debug
/mcp full
/loglevel info
```

如果要讓之後啟動的工作階段也記錄 debug 訊息：

```bash
octomind config --log-level debug
```

## 安全注意事項

本機工具就是**磁碟上的任意程式碼**，執行時擁有和 octomind 相同的權限。它預設的使用情境是「專案作者寫好這些腳本並提交到儲存庫」。請把 `.agents/tools/` 當成 `package.json` 的 `scripts:` 或 `Makefile` 看待：只有信任來源時才使用。

如果你簽出的第三方專案附有本機工具，請先檢查內容，再讓模型呼叫它們。探索階段只會公布結構定義；某個工具一旦被選用，它的腳本就會以 Octomind 行程的權限執行。

## 比較

| 需求 | 建議做法 |
|---|---|
| 把特定領域的*指示*注入脈絡 | [技能](15-skills.zh-tw.md) |
| 只在這個專案用到的單一*動作*（發布、lint、抓取內部資料） | **本機工具** |
| 可跨專案重複使用，並包含結構定義、提示詞和多步驟邏輯的工具 | 撰寫附有 MCP 伺服器的 tap |
| 需要長時間執行行程的工具 | 外部的 `stdio` 或 `http` MCP 伺服器，設定在 `[[mcp.servers]]` |

## 原始碼參考

| 介面 | 原始碼 |
|---------|--------|
| 標頭、結構定義、探索、執行 | [src/mcp/core/local_tool.rs](../../src/mcp/core/local_tool.rs) |
| 註冊與分派 | [src/mcp/tool_map.rs](../../src/mcp/tool_map.rs)、[src/mcp/mod.rs](../../src/mcp/mod.rs) |
| 檢視與紀錄指令 | [src/session/chat/session/commands/mcp.rs](../../src/session/chat/session/commands/mcp.rs)、[src/commands/config.rs](../../src/commands/config.rs) |

## 另請參閱

- [技能](15-skills.zh-tw.md)
- [MCP 工具](07-mcp-tools.zh-tw.md)
- [防護規則](18-guardrails.zh-tw.md)
- [Tap 系統](../integration/04-tap-system.zh-tw.md)