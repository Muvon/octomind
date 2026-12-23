# 在 CI/CD 管線中自動進行 AI 程式碼審查

本指南說明如何在 CI 管線中加入 Octomind 審查。內容涵蓋 stdin 提示詞、結構化的審查結果，以及用於 pull request 的 shell 關卡。

## 開始使用

依照[安裝指南](../usage/01-installation.zh-tw.md)安裝 Octomind，並確保 CI 執行器上可以使用 `git` 與 `jq`。先在本機完成驗證，再把產生的 `OCTOHUB_API_KEY` 存進 CI 的密鑰管理工具：

```bash
octomind login
```

登入的輸出會顯示存放金鑰的檔案。隨附的主模型是 `octohub:auto`；請在執行器的環境中以 `OCTOHUB_API_KEY` 注入該密鑰。`run` 的位置引數只接受角色或 tap 標籤；提示詞內容來自 stdin。

## 選擇輸出格式

以下所有內容都取決於兩件事，請先弄清楚：

1. **`--format plain` 是給人看的輸出，不是資料。** 助理的回覆預設會用 `─────` 水平線框起來，並以 markdown 呈現；當輸出環境支援時還會套用終端機樣式。它不能當作 `jq` 的輸入。
2. **`--format jsonl` 才是機器可讀的介面。** 它輸出的是一串帶有類型標記的 JSON 物件，每行一個：`assistant`、`cost`，以及（發生時的）`thinking`、`tool_use`、`tool_result`、`status`。它**不是**單一的 JSON 物件。要取得模型的答案，請從串流中篩出 `assistant` 行。

> **結構化輸出：** `octomind run --schema <PATH>` 會載入一個 JSON Schema，並要求解析出的模型支援受 schema 限制的輸出。`--format jsonl` 仍然控制傳輸方式：模型的回應出現在 JSONL 串流的 `assistant` 事件中。嚴格的 schema 強制是向供應商提出的請求。

> **關於代理的說明：** 下列指令使用 `developer` 這個 tap 代理。它隨內建的預設 tap `muvon/tap` 提供，該 tap 會在首次使用時自動 clone，並在之後的解析中嘗試更新。請參閱 [Tap System](../integration/04-tap-system.zh-tw.md)。

### 基本用法：從 stdin 審查

簽出 pull request 的 head 並抓取目標分支。範例使用 `origin/main`。如果你的目標 ref 不同，請自行替換。在淺層簽出中，請抓取足夠的歷史，讓 Git 能找到共同祖先。`git diff origin/main...HEAD` 中的三個點是拿那個祖先與 `HEAD` 比較，因此只在目標分支上做的變更不會進入審查。

在非互動模式下，Octomind 會從 stdin 讀取**整則**訊息，也就是單一串流。不要把管線和 here-string（`<<<`）併用；只有其中一個會進入 stdin，另一個會被默默丟棄。請組好完整的提示詞（包含 diff），再一次送進管線：

```bash
# Feed the prompt + diff to Octomind and print a human-readable review
diff=$(git diff origin/main...HEAD) &&
  printf 'Review this diff for bugs and security issues. Cite files and lines.\n\n%s' "$diff" \
    | octomind run developer --format plain
```

`--format plain` 的輸出有外框，也可能帶有終端機樣式，對閱讀記錄的人來說沒問題。要以程式擷取答案時，請使用 JSONL。

## 設定結構化審查

建立一個 schema 檔案，用 `--schema` 傳入，以 `--format jsonl` 執行，再從串流中取出最後一個 `assistant` 內容：

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["summary", "issues", "approval"],
  "properties": {
    "summary": {"type": "string"},
    "issues": {
      "type": "array",
      "items": {
        "type": "object",
        "additionalProperties": false,
        "required": ["file", "line", "severity", "description"],
        "properties": {
          "file": {"type": "string"},
          "line": {"type": "integer", "minimum": 0},
          "severity": {"type": "string", "enum": ["error", "warning", "info"]},
          "description": {"type": "string"}
        }
      }
    },
    "approval": {"type": "string", "enum": ["approve", "request_changes"]}
  }
}
```

把它存成儲存庫根目錄下的 `review-schema.json`。把以下腳本存成 `ci-review.sh`：

```bash
#!/bin/bash
# ci-review.sh
set -euo pipefail

diff=$(git diff origin/main...HEAD)

# Run non-interactively. jsonl is a stream of type-tagged objects, one per line.
stream=$(printf 'Review this diff for issues. Return the requested structured review.\n\n%s' "$diff" \
  | octomind run developer --schema review-schema.json --format jsonl)

# Assistant events contain complete responses. Select the last one and fail on missing/invalid JSON.
review=$(printf '%s\n' "$stream" | jq -esc '
  [.[] | select(.type == "assistant") | .content] | last | fromjson
  | if (.approval == "approve" or .approval == "request_changes") and (.issues | type == "array")
    then . else error("missing review fields") end
  | if all(.issues[]; type == "object" and (.severity | . == "error" or . == "warning" or . == "info"))
    then . else error("missing or invalid issue severity") end')

# Read the checked fields used by this gate.
approval=$(echo "$review" | jq -r '.approval')
errors=$(echo "$review" | jq '[.issues[] | select(.severity == "error")] | length')

echo "Review: $approval ($errors errors)"

if [ "$approval" = "request_changes" ] || [ "$errors" -gt 0 ]; then
  echo "$review" | jq '.issues[]'
  exit 1
fi
```

## 執行 CI 關卡

從儲存庫根目錄執行腳本。請設定你的 CI 工作，讓腳本以非零狀態結束時視為失敗。

```bash
bash ci-review.sh
```

當出現要求修改，或有嚴重程度為 `error` 的問題時，腳本會以 1 結束。`set -euo pipefail` 也會讓指令、供應商和 JSON 解析的失敗使工作失敗。只做人類可讀的 `--format plain` 審查，本身並不會依據發現結果擋下任何東西。

多步驟審查請參閱[自訂開發工作流程](03-custom-development-workflow.zh-tw.md)。

## 保持 CI 記錄整潔

要讓 CI 輸出保持整齊：

- 非互動模式（`--format plain`/`jsonl` 搭配管線輸入的 stdin）不會顯示轉圈動畫或其他動畫，這些只出現在互動式終端機。
- 在設定中設定 `log_level = "none"`（或執行 `octomind config --log-level none`）以停用資訊性記錄。
- 用 `--sandbox` 旗標（或在設定中設 `sandbox = true`）限制檔案系統寫入。作業系統政策允許寫入工作目錄樹，以及沙箱實作所描述的平台特定狀態與暫存路徑。Octomind 可以使用設定好的檔案與 shell 工具，而不只是你用管線送入的 diff。

```bash
octomind config --log-level none
printf 'Review the current checkout for bugs. Do not edit files.\n' \
  | octomind run developer --sandbox --format jsonl
```

沙箱會限制受支援的 Linux/macOS 系統上的寫入；除了簽出目錄之外，它也允許狀態路徑。它不會讓簽出目錄變成唯讀。不支援的平台會發出警告並在沒有寫入限制的情況下繼續執行；Linux 上若 Landlock 無法使用，也可能在未強制執行的情況下繼續。

## 常見問題

- **為什麼 stdin 看起來是空的？** 請用管線送入非空的提示詞。diff 可能是空的，所以即使沒有任何檔案變更，也要附上指示。除非使用常駐模式，否則 stdin 是終端機時指定 `--format` 會失敗。
- **為什麼 `jq` 失敗？** 請把 JSONL 當作串流解析，選取最後一個 `assistant` 回應，再解析它的 `content`。不要串接多個 assistant 回應，也不要把帶框線的一般輸出餵給 `jq`。
- **為什麼 schema 請求失敗？** 解析出的模型必須支援結構化輸出，而且供應商必須接受你的 schema。`--schema` 是從檔案讀取 JSON 物件；它不會把一般傳輸變成 JSONL。

## 另請參閱

- [設定參考](../reference/03-config-reference.zh-tw.md)
- [Tap 系統](../integration/04-tap-system.zh-tw.md)
- [自訂開發工作流程](03-custom-development-workflow.zh-tw.md)
