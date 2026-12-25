# 接受「完成」之前先檢查結果

設定完成審查和可實際執行的檢查，讓你在接受代理的結果之前，能確定它說的「完成」代表你要求的變更確實可以運作。

## 問題所在

你請代理修一個錯誤，收到完成訊息，自己跑測試才發現錯誤還在。任務越長越棘手：代理會忘掉需求，或在龐大的記錄中忽略失敗。你需要與你的請求綁定的完成審查，以及檢查實際檔案的測試執行器。

## 你要設定的東西

- Besydr 外掛提供的完成檢查、計畫管理員和過大純文字工具結果的濃縮。新設定預設列出該外掛；請見 [Besydr 外掛](../usage/14-supervisor.zh-tw.md)和 [Besydr 的運作機制](https://besydr.com/docs/mechanics)。
- 執行測試套件的[回合後防護規則驗證器](../usage/18-guardrails.zh-tw.md)。
- 明確設定了 [MCP 伺服器](../usage/07-mcp-tools.zh-tw.md)的[本機角色](../usage/06-roles.zh-tw.md)。

## 先決條件

使用 macOS 或 Linux、Unix shell，以及 Python 3.11 或更新版本。檢查已安裝的執行檔、登入和 Python：

```bash
octomind --version
octomind login
python3 --version
```

依照 Octofs [自己的安裝說明](https://github.com/muvon/octofs#installation)安裝。它提供這裡使用的 `shell` 和 `view` 工具。檢查執行檔，並把找到的路徑保留在環境中；MCP 設定使用 `{{ENV:TUTORIAL_OCTOFS}}` 讀取這個使用者提供的值。

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

## 步驟

### 1. 建立一個會失敗的專案

應用程式應以一個空格連接名和姓。它最初的實作漏掉了那個空格。測試套件包含全名案例和單一名字案例。你會授權代理修改應用程式，同時保留這些斷言。

```bash
mkdir "$HOME/octomind-done-demo"
cd "$HOME/octomind-done-demo"
mkdir -p .agents/validators
cat > names.py <<'EOF'
def full_name(first, last):
    return first + last
EOF
cat > test_names.py <<'EOF'
import unittest
from names import full_name

class NameTests(unittest.TestCase):
    def test_full_name(self):
        self.assertEqual(full_name("Ada", "Lovelace"), "Ada Lovelace")

    def test_single_name(self):
        self.assertEqual(full_name("Ada", ""), "Ada")

if __name__ == "__main__":
    unittest.main()
EOF
python3 -m unittest -v
```

### 2. 檢查 Besydr 已連接

Octomind 已沒有內建的監督器：完成檢查、計畫管理員和濃縮都由 Besydr 外掛處理。新設定會列出它，所以這裡不需要開啟任何東西。產生獨立設定（保留你一般的登入），並檢查它列出了該外掛：

```bash
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
grep besydr .octomind-config/config.toml
```

`besydr` 項目不可有 `enabled = false`。未安裝 `besydr` 程式時，Octomind 會在首次使用時下載。Besydr 讀取 `octomind login` 儲存的 Octomind hub 金鑰，因此你不必設定金鑰。

在 Besydr 自己的設定檔中，完成檢查（`[gate]`）、計畫管理員（`[plan]`）和濃縮（`[condense]`）預設開啟；請見 [Besydr 的設定](https://besydr.com/docs/configuration)。Besydr 預設也會保留工作階段的經驗；如果不想讓本練習進入你的經驗庫，請在那裡設定 `[learning] enabled = false`。

儲存 `.octomind-config/90-completion.toml`。以下完整表格會與產生的預設值合併。這個角色只明確使用已安裝的 Octofs 伺服器；不需要開發 tap 或額外安裝伺服器。

```toml
auto_capabilities = false

[[roles]]
name = "completion"
system = "Complete the requested change and report observed verification. Preserve test assertions."
welcome = "Completion exercise ready."

[roles.mcp]
server_refs = ["octofs"]
allowed_tools = ["octofs:shell", "octofs:view"]

[[mcp.servers]]
name = "octofs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS}}"
args = ["mcp"]
timeout_seconds = 300
tools = []
```

### 3. 加入獨立的回合後測試執行器

驗證器接收 JSON 承載資料，執行實際的測試套件，並儲存結束代碼和輸出。失敗時它回傳非空的 stdout 並以非零結束，讓 Octomind 能把 `<validation>` 訊息排入佇列。無條件的驗證器可避免把「嘗試過的 shell 呼叫」誤認為成功的測試執行。

```bash
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
run = subprocess.run([sys.executable, "-m", "unittest", "-v"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("validation.json").write_text(json.dumps({"exit_code": run.returncode, "output": output}, indent=2))
if run.returncode:
    print("The project test suite failed. Fix names.py without weakening test_names.py.")
    print(output or "The test process returned no output.")
    sys.exit(1)
EOF
chmod +x .agents/validators/tests
```

儲存 `.agents/guardrails.toml`。這個驗證器獨立於 `[skills].auto_validation`，對名稱完全為 `completion` 的角色，在每個助理回合後執行。

```toml
[[validator]]
name = "name-tests"
roles = ["completion"]
script = ".agents/validators/tests"
```

### 4. 證明驗證器能抓到最初的錯誤

直接呼叫執行檔並傳入空的 JSON 物件；這支腳本不需要任何承載資料欄位。它應印出失敗回饋並回傳狀態 1。儲存的 JSON 應包含非零的 `exit_code`。

```bash
printf '{}\n' | .agents/validators/tests
cat validation.json
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind config --validate
```

### 5. 給代理一份可觀察的完成約定

啟動設定好的角色，然後檢視工具介面。Besydr 的完成檢查會把符合資格的完成宣告與你的請求和記錄下的證據比對。它可以附上缺口清單把代理打回去，或讓該回合保持未驗證。它不保證模型寫出的每句完成宣告都代表測試套件通過。

```bash
octomind run completion
```

把下面三行文字作為一個請求送出。shell 工具可以編輯這個檔案；不需要編輯工具。回應後用 `/plan` 查看 Besydr 保留的計畫，用 `/info` 查看 Besydr 的列。小型修復沒有計畫也很正常。`/plan` 只顯示計畫，不會建立計畫。

```text
/mcp full
Fix names.py so full_name joins nonempty names with one space. Preserve every assertion in test_names.py.
You may edit names.py and run python3 -m unittest -v. Run that command after the final edit.
Report its exit status and the two tested cases. Do not claim success from source inspection alone.
/plan
/info
```

### 6. 接受完成前檢查儲存的結果

等回合結束。防護規則驗證器在最後的助理訊息之後執行，並為後續請求排入失敗回饋；它不會同步地把完成檢查的判定轉為測試套件判定。如果儲存的結果失敗，請明確要求代理處理。

完成檢查的品質取決於它的模型，而且不是程式碼審查。本練習中更強的執行期要求，來自你明確的測試需求和驗證器。

```text
Read validation.json with view. If its exit_code is nonzero, fix names.py and rerun python3 -m unittest -v.
Report the observed result and leave any remaining failure explicit.
/exit
```

### 7. 試試較大的診斷結果

建立一份含有重複狀態行和一個失敗標記的記錄。這份測試資料遠超過 Besydr 預設的濃縮門檻（估計 5,000 個 token），但仍低於預設的工具結果硬上限。

```bash
python3 - <<'PY'
from pathlib import Path
lines = [f"status {i}: unrelated background item completed" for i in range(1000)]
lines.insert(300, "FAILURE MARKER: worker-17 missed its deadline")
Path("diagnostic.log").write_text("\n".join(lines) + "\n")
PY
octomind run completion
```

要求完整輸出，讓 Besydr 有可濃縮的候選。濃縮需要能讀檔的代理（本角色有 `view`）：Besydr 會先儲存完整原文，並在縮短的結果中指出它的路徑。需要的行會逐字保留。它也可能全部保留；成為候選不保證輸出會縮短。

```text
/loglevel debug
Use shell to run cat diagnostic.log. Identify the failure marker and report its worker name.
If the result is condensed and you need omitted context, use view on the supplied spill-file path.
/info
/loglevel info
/exit
```

## 驗證是否有效

自己執行測試套件，並檢查驗證器的獨立結果。預期兩個測試都通過，儲存的 `exit_code` 等於 `0`。診斷請求的正確答案會指出 `worker-17`。

```bash
python3 -m unittest -v
python3 -c 'import json; r=json.load(open("validation.json")); print(r["exit_code"]); print(r["output"])'
```

## 變化做法

- 對有相依性的工作，分別以獨立的驗收條件要求實作、相容性更新和驗證。是否需要計畫由 Besydr 決定；可在請求之間用 `/plan` 查看。
- 在 Besydr 的設定檔中修改 `condense.tokens_threshold` 或 `condense.adaptive`，然後重新啟動 Besydr 的伺服器讓它讀取檔案。
- 在 CI 中，把修復提示詞用管線送進 `octomind run completion --format plain`，然後把 `python3 -m unittest -v` 作為下一個 CI 步驟。以測試行程的結束代碼作為驗收訊號。

## 疑難排解

**代理說完成了但驗證失敗。** 讀 `validation.json`，把失敗內容作為下一個請求送回。完成檢查的重試次數有限（每回合最多 3 次檢查），回合後回饋也不會收回已顯示的回答。請保留獨立的測試。

**沒有出現計畫。** 規劃是特例，且由 Besydr 掌管。兩個測試的修復可以不需要計畫。請檢查 `/info` 中 Besydr 的列以及其設定中的 `[plan] enabled`，而不是自己發明建立計畫的斜線指令。

**沒有任何東西被濃縮。** 檢查 Besydr 設定中的 `condense.tokens_threshold`（預設 `5000`）、實際結果大小，以及 `view` 是否可用。只有符合資格的純文字結果會被縮減。濃縮呼叫失敗或決定保留整份結果時，原文保持不變。

**驗證器從未執行。** 確認角色名稱、專案工作目錄和執行位元。啟動錯誤用 `/loglevel debug` 查看。防護規則解析失敗會捨棄撰寫的規則；主設定驗證成功並不代表 `.agents/guardrails.toml` 有效。

## 另請參閱

- [Besydr 外掛](../usage/14-supervisor.zh-tw.md)
- [Besydr 運作機制](https://besydr.com/docs/mechanics)
- [防護規則](../usage/18-guardrails.zh-tw.md)
- [角色](../usage/06-roles.zh-tw.md)
- [MCP 工具](../usage/07-mcp-tools.zh-tw.md)