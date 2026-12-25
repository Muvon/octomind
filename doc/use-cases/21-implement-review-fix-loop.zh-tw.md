# 持續修正變更直到通過審查

建立一個有限次數的迴圈：先實作變更，再交給獨立的審查代理檢查，接著依意見修正，一直重複到變更通過審查為止。

## 問題所在

你請代理實作變更，審查時才發現漏掉的案例，得把回饋複製到另一個提示詞。第二次修正又可能引入新缺陷。你想讓實作、獨立審查和修正回合沿著明確路線走，並有有限的停止點。

## 你要設定的東西

- 含條件邊和 `max_transitions` 的[圖工作流程](../usage/09-workflows.zh-tw.md)。
- 編輯和審查同一批檔案的[獨立角色](../usage/06-roles.zh-tw.md)。
- 由 Octofs 提供的[外部 MCP 工具](../usage/07-mcp-tools.zh-tw.md)。
- 檢視每個判定用的 [jsonl 輸出](../usage/11-structured-output.zh-tw.md)。

## 先決條件

在 macOS 或 Linux 上使用 Bash。安裝 Python 3，並[依 Octofs 自己的安裝指南安裝 Octofs](https://github.com/Muvon/octofs#installation)。Octofs 提供檔案系統和 shell 工具；Octomind 不把那些作為內建工具。

```bash
bash --version
python3 --version
octofs --version
octofs mcp --help
octomind --version
octomind login
```

登入檢查應回報 `already signed in`；否則完成其瀏覽器流程。工作流程使用 `octohub:auto`。請在新目錄中做此練習：實作和修正步驟會在那裡寫 Python 模組。

## 步驟

### 1. 建立練習並找出 Octofs 執行檔

伺服器指令會使用必填的環境變數。這樣就能解析出你安裝的執行檔，而不必假設它的安裝路徑。執行其餘指令時，請讓這個終端機保持開啟：

```bash
mkdir review-loop-demo
cd review-loop-demo
export TUTORIAL_OCTOFS_BIN="$(command -v octofs)"
test -x "$TUTORIAL_OCTOFS_BIN"
octomind config --show
```

### 2. 註冊伺服器和兩個角色

在 macOS/Linux 上把此完整設定附加內容存成 `~/.local/share/octomind/config/tutorial-review-loop.toml`。若覆寫了資料或設定路徑，請改存在作用中基礎設定旁。`mcp` 引數是[文件記載的 Octofs stdio 進入點](https://github.com/Muvon/octofs#quick-start)。

```toml
[[roles]]
name = "tutorial-implement"
system = """
Implement the supplied request in the current directory using the available
tools. Read existing files first. Change only slug.py. Never change tests.
Run python3 -m unittest -v test_slug.py and report its actual result.
Do not claim a successful check unless you ran it successfully.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view", "tutorial-fs:text_edit", "tutorial-fs:shell"]

[[roles]]
name = "tutorial-review"
system = """
Review the actual current files against the supplied request. Use view to
read them. You cannot execute tests: distinguish source inspection from
reported test results. Follow the requested output format. For reviews,
return actionable issues, or exactly NO ISSUES. For evaluation, use PASS or FIX.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view"]

[[mcp.servers]]
name = "tutorial-fs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS_BIN}}"
args = ["mcp"]
timeout_seconds = 60
tools = ["view", "text_edit", "shell"]
```

### 3. 儲存行為檢查

把 `test_slug.py` 存到 `review-loop-demo/`。實作必須把 ascii 字母轉小寫、把每段非 ascii 英數字元換成一個連字號，並移除開頭和結尾的連字號。

```python
import unittest
from slug import slugify

class SlugTests(unittest.TestCase):
    def test_words(self):
        self.assertEqual(slugify("Hello World"), "hello-world")

    def test_punctuation(self):
        self.assertEqual(slugify("  Ship...It!! "), "ship-it")

    def test_empty(self):
        self.assertEqual(slugify(""), "")
        self.assertEqual(slugify(" !!! "), "")

    def test_digits_and_non_ascii(self):
        self.assertEqual(slugify("Release 42"), "release-42")
        self.assertEqual(slugify("café"), "caf")

if __name__ == "__main__":
    unittest.main()
```

### 4. 儲存有上限的圖

把 `review-loop.toml` 存到 `review-loop-demo/`。每個葉節點使用新工作階段。審查者每次造訪都讀目前工作目錄樹，因此修正可見，不依賴先前的實作摘要。

```toml
name = "slug-review-loop"
entry = "implement"
max_transitions = 12
max_cost = 3.0

[[steps]]
name = "implement"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Implement and test this request:\n{{input}}"

[[steps]]
name = "reviews"
parallel = true
min_success = 2
max_parallel = 2

[[steps.run]]
name = "correctness"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review correctness against:\n{{input}}"

[[steps.run]]
name = "edge_cases"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review boundary cases and unnecessary complexity:\n{{input}}"

[[steps]]
name = "verdict"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = """
Evaluate both reviews against the request. If both report NO ISSUES and
neither has an actionable concern, return exactly PASS with no other text.
Otherwise return FIX followed by every valid actionable issue. Never include
a standalone PASS line in a rejection.
Request: {{input}}
Reviews: {{reviews}}
"""

[[steps]]
name = "fix"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Apply valid review issues and rerun the tests.\nRequest: {{input}}\nVerdict: {{verdict}}"

[[edges]]
from = "implement"
to = "reviews"

[[edges]]
from = "reviews"
to = "verdict"

[[edges]]
from = "verdict"
to = "$end"
when = { matches = "(?m)^PASS\\s*$" }

[[edges]]
from = "verdict"
to = "fix"

[[edges]]
from = "fix"
to = "reviews"
```

### 5. 驗證路線並檢視工具存取

從同一個步驟出發的邊（步驟之間的路徑）按檔案順序測試。以第一個符合者為準；最後的無條件邊是必需的備援。沒有 `when.output` 時，比對檢視剛完成的節點，此處是 `verdict`。

範本中的 `(?m)^PASS\s*$` 會比對回答中任何位置的獨立 `PASS` 行，包括在較長的拒絕裡。它區分大小寫，不理解判定的意義。這就是評估者提示詞禁止在拒絕時出現 `PASS` 行的原因。同時指定 `contains` 和 `matches` 時，任一測試都可選中該邊；並非 AND。

檢查計畫顯示 graph 模式、進入點 `implement`、條件出口和到 `fix` 的備援：

```bash
octomind config --validate
octomind workflow review-loop.toml --dry-run
octomind run tutorial-review
```

檢視啟用的工具。對 `tutorial-fs`，審查者應只看到 `view`；然後離開檢視工作階段：

```text
/mcp full
/exit
```

### 6. 執行實作與審查循環

計數器衡量頂層節點執行次數，包括重複造訪。一次就通過花三次：`implement`、`reviews`、`verdict`。每個修正循環再加三次。平行審查者算一個圖節點，但各自呼叫模型。耗盡會以錯誤結束；那不是通過審查。

從 `review-loop-demo/` 執行，讓每個子行程看到同樣檔案。費用門檻在工作完成後檢查，不是進行中請求的嚴格上限：

```bash
printf '%s\n' \
  'Create slug.py exporting slugify(text). Lowercase ASCII letters; replace runs outside a-z and 0-9' \
  'with one hyphen; trim edge hyphens. Use only the standard library. Preserve test_slug.py.' \
  | octomind workflow review-loop.toml --format jsonl > review.jsonl
```

## 驗證是否有效

執行獨立檢查。預期四個測試通過和 `OK`；接著檢視最後的評估者回答。下面的精確 `PASS` 檢查比工作流程範本的多行正規表示式更嚴格。

```bash
python3 -m unittest -v test_slug.py && python3 - <<'PY'
import json
from pathlib import Path
with Path("review.jsonl").open(encoding="utf-8") as stream:
    events = [json.loads(line) for line in stream]
verdicts = [e["content"] for e in events if e["type"] == "assistant" and e["step"] == "verdict"]
if not verdicts or verdicts[-1].strip() != "PASS":
    raise SystemExit(f"Expected a final PASS verdict, got {verdicts!r}")
if events[-1]["type"] != "cost":
    raise SystemExit("Missing final cost event")
print(f"Accepted after {len(verdicts)} evaluation(s)")
PY
```

## 變化做法

- **要求整個回答的判定。** 把邊的樣式換成 `\APASS\s*\z`，在 TOML 字面字串中寫成 `'\APASS\s*\z'`。Rust 正規表示式的絕對錨點可防止嵌在其他文字中的 `PASS` 行被比對。
- **允許一次修正循環。** 把 `max_transitions` 設為 `6`：三個節點用於首次，三個用於一次修正。第六個節點仍導向另一次修正時工作流程失敗。
- **使用你儲存庫的檢查。** 一起修改角色、請求和審查者提示詞，包括允許的編輯範圍和確切測試指令。審查者的檔案存取與編輯者的工具保持分開。

## 疑難排解

**伺服器無法啟動。** 在啟動工作流程的終端機重新匯出 `TUTORIAL_OCTOFS_BIN`，用 `test -x "$TUTORIAL_OCTOFS_BIN"` 檢查。`{{ENV:TUTORIAL_OCTOFS_BIN}}` 預留位置必須解析為非空的可執行路徑。

**圖達到上限。** 請先閱讀儲存下來的判定，修好重複出現的問題，再重新執行。提高上限可以讓它做更多工作，但不代表會有進展。失敗之前寫出的檔案仍會留在目錄中。

**圖接受了含 PASS 的拒絕。** 用整個回答的正規表示式變化做法並檢視完整判定。比對是文字性的；無法推斷周圍文字與比對行矛盾。

**代理說測試通過但你的檢查失敗。** 把本機測試指令當作可觀察的結果。檢視 `slug.py` 和工具輸出；不要把模型判定或工作流程成功結束等同於測試執行。

## 另請參閱

- [工作流程](../usage/09-workflows.zh-tw.md)
- [角色](../usage/06-roles.zh-tw.md)
- [mcp 工具](../usage/07-mcp-tools.zh-tw.md)
- [結構化輸出](../usage/11-structured-output.zh-tw.md)
