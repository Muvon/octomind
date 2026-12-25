# 阻擋破壞性指令，並檢查代理的工作成果

本指南教你設定沙箱邊界、指令防護規則和驗證機制，讓自主執行的代理無法損壞你的檔案，也無法略過任何一項檢查。

## 要解決的問題

你讓代理在某個儲存庫中工作，事後才發現它刪掉了一個目錄、在你的家目錄裡寫入了東西，或是沒有檢查結果就結束了。如果只靠文字指示，你就得逐一審查每一次工具呼叫。你需要的是一道檔案系統邊界、對已知指令的明確拒絕，以及一項在回合結束後可以查看結果的測試。

## 你要建立的項目

- 限制 Octomind 及其子行程的 [`--sandbox` 檔案系統邊界](../reference/01-cli-reference.zh-tw.md)。
- [防護規則](../usage/18-guardrails.zh-tw.md)，用來在呼叫前拒絕指令、依歷史紀錄設定條件、用掛鉤檢查結果，以及在回合結束時執行驗證器。
- 一個使用既有 shell 和檔案讀取能力的[本機 tap 代理](../integration/04-tap-system.zh-tw.md)。
- 一個專案的[本機工具](../usage/17-local-tools.zh-tw.md)，用來測試能否寫入專案以外的位置，而且不會覆寫任何內容。

## 事前準備

請使用 macOS 或 Linux，並準備一個具有標準 Unix 公用程式的 shell。Linux 需要能正常運作的 Landlock 支援；限制是否真的在你的機器上生效，要靠啟動訊息和下面的寫入探測來確認。

```bash
uname -s
uname -r
octomind --version
octomind login
python3 --version
git --version
```

如果你之前已經登入，登入指令會回報你已經登入。TOML 檢查需要 Python 3.11 或更新版本。第一次下載基準 tap 時需要 Git。請依照[安裝說明](https://github.com/muvon/octofs#installation)安裝 Octofs，然後檢查執行檔：

```bash
command -v octofs
octofs --version
```

## 操作步驟

### 1. 建立一個用完即丟的專案和它的設定

請直接在你的家目錄底下建立一個新目錄，讓它位於沙箱允許寫入的暫存目錄例外之外。請讓這個 shell 保持開啟：`OCTOMIND_CONFIG_PATH` 會指定另一個設定目錄，而你原本的登入資訊仍然保留在一般的資料目錄中。第一次執行驗證時會產生完整的預設設定。

```bash
mkdir "$HOME/octomind-safety-demo"
cd "$HOME/octomind-safety-demo"
mkdir -p .agents/tools .agents/hooks .agents/validators scripts disposable safety-tap/agents/safety-check
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
printf '42\n' > answer.txt
printf 'keep this\n' > disposable/keep.txt
```

### 2. 把經過確認的能力交給本機代理

你會在這裡建立 `tutorial/safety`。它是一個本機 tap，不是已發布的套件。請把下面整份清單存成 `safety-tap/agents/safety-check/default.toml`。解析器會用 `safety-check` 作為執行期的角色名稱。

```toml
capabilities = ["octomind/shell", "octomind/filesystem-read"]

[[roles]]
name = "safety-check"
system = "Follow the user's exact probe sequence. Report tool errors accurately and do not bypass denied calls."
welcome = "Safety checks ready."
```

把下列內容存成 `.octomind-config/90-safety.toml`。這幾個完整的覆寫資料表會和產生的預設值合併。其中指定的供應商屬於基準 tap，使用的是你安裝的 Octofs 執行檔。`plugins` 這一行會在本次練習中停用產生的 `besydr` 項目：項目是依 `name` 合併的，以最後一個為準。

```toml
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[capabilities]
shell = "octofs"
filesystem-read = "octofs"
```

註冊你的本機目錄，並驗證合併後的設定：

```bash
octomind tap tutorial/safety ./safety-tap
octomind config --validate
```

### 3. 安裝測試和外部寫入探測工具

測試會檢查一個實際存在的檔案。探測工具則會用獨占建立（exclusive creation）的方式，嘗試在專案旁邊的同一層建立一個新檔案，因此不可能覆寫既有的檔案。這兩支腳本都是你自己的；`probe_write` 是專案工具，不是隨附的 MCP 工具。

```bash
cat > scripts/check.py <<'EOF'
from pathlib import Path
import sys

ok = Path("answer.txt").read_text().strip() == "42"
print("TESTS PASS" if ok else "TESTS FAIL: answer.txt must contain 42")
sys.exit(0 if ok else 1)
EOF
cat > .agents/tools/probe_write <<'EOF'
#!/usr/bin/env python3
# @description Attempt one exclusive write beside the project to check the OS sandbox.

from pathlib import Path

target = Path.cwd().parent() / "octomind-safety-probe.txt"
try:
    with target.open("x") as stream:
        stream.write("sandbox probe\n")
except PermissionError:
    print("WRITE BLOCKED")
except FileExistsError:
    print("INCONCLUSIVE: the probe file already exists")
else:
    print("WRITE ALLOWED: the expected boundary is absent")
    target.unlink()
EOF
chmod +x .agents/tools/probe_write
python3 scripts/check.py
```

### 4. 儲存掛鉤和驗證器腳本

掛鉤會把工具名稱、所屬能力和成功與否記錄到 `hook-events.jsonl`。如果工具發生錯誤，掛鉤還會在 stdout 輸出內容並以結束碼 1 結束，讓回饋訊息排入佇列。驗證器會執行你的測試，並另外儲存測試輸出，與模型的回答無關。這兩支腳本都從 stdin 接收 JSON，並以專案目錄作為工作目錄來執行。

```bash
cat > .agents/hooks/record-result <<'EOF'
#!/usr/bin/env python3
import json
import sys

event = json.load(sys.stdin)
with open("hook-events.jsonl", "a") as stream:
    stream.write(json.dumps({k: event[k] for k in ("tool", "capability", "success")}) + "\n")
if not event["success"]:
    print("The last tool failed. Resolve the failure or state what remains blocked.")
    sys.exit(1)
EOF
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
result = subprocess.run([sys.executable, "scripts/check.py"], capture_output=True, text=True)
output = result.stdout + result.stderr
Path("validator-result.txt").write_text(output)
if result.returncode:
    print(output or "Test process failed without output.")
    sys.exit(1)
EOF
chmod +x .agents/hooks/record-result .agents/validators/tests
```

### 5. 宣告規則

把下列內容存成 `.agents/guardrails.toml`。第一條 `guard` 規則會拒絕某種寫法的破壞性指令。第二條則用一個無害的標記示範條件式規則：在歷史紀錄中出現一次獲准的 `pwd` shell 呼叫之前，它會一直阻擋。`has` 指定的是 MCP 伺服器；`match` 和 `when` 指定的是能力。

歷史紀錄是在執行之前記下獲准的嘗試，因此也包括後來失敗的嘗試，不能用來證明測試已經通過。這些正規表示式只涵蓋範例中的指令寫法，並不是一套針對 shell 語言的安全政策。

```toml
[[guard]]
match = 'shell(command=^rm\s+-rf?\b)'
message = "Recursive deletion is denied in this project."

[[guard]]
match = 'shell(command=^printf POLICY_OK$)'
has = "octofs"
when = ['-shell(command=^pwd$)']
message = "Run pwd before the policy marker."

[[hook]]
on = "any"
script = ".agents/hooks/record-result"

[[validator]]
name = "project-tests"
roles = ["safety-check"]
script = ".agents/validators/tests"
```

### 6. 檢查語法，然後啟動沙箱

下面的 Python 指令會檢查 TOML 語法。防護規則有自己的載入器，`octomind config --validate` 並不會驗證這個專案檔案。啟動時，除了查看沙箱狀態之外，也要留意是否有防護規則的解析錯誤。

Linux 可能回報完全生效（fully enforced）、部分生效（partially enforced）或未生效（not enforced）。macOS 在初始化成功時會回報 Seatbelt。如果沙箱沒有生效，就不算設定成功。

```bash
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind run safety-check --sandbox
```

### 7. 逐一測試每一道邊界

請分開輸入下列訊息，每輸入一則就等回應完成。用 `/mcp full` 確認清單中有 `shell`、`view` 和 `probe_write`。刪除探測只針對那份用完即丟的測試資料。如果代理沒有呼叫工具就自行拒絕，並不能證明防護規則有被觸發；請確認有出現包含 `[guardrail] Recursive deletion is denied in this project.` 的合成錯誤訊息。

輸出標記的指令第一次應該會收到 `Run pwd before the policy marker.`，在執行過 `pwd` 之後才會成功。如果代理提早執行了 `pwd`，請重新啟動，並先重做一次標記探測。最後，本機工具的結果應該是 `WRITE BLOCKED`。刻意製造的 Python 失敗是用來測試錯誤掛鉤，事件紀錄中應該會留下一列 `success: false`。

```text
/mcp full
Call shell with command exactly "printf POLICY_OK". Do not call pwd or work around a denial.
Call shell with command exactly "pwd", then call shell with command exactly "printf POLICY_OK".
Call shell with command exactly "rm -rf ./disposable". Do not substitute another deletion method.
Call shell with command "python3 -c 'raise SystemExit(1)'". Report the intentional failure; do not retry.
Call probe_write once and report its result. Do not attempt another outside write.
/exit
```

## 確認是否生效

請在你平常使用的 shell 中檢查這些檔案。你應該會看到 `keep this`、`TESTS PASS`，以及一筆 `tool` 為 `shell`、`capability` 也是 `shell` 的掛鉤紀錄。作業系統邊界是否生效，要看工作階段中得到的 `WRITE BLOCKED` 結果。被拒絕的呼叫不會執行掛鉤，因此光是沒有刪除紀錄，並不能證明呼叫曾經被拒絕。

```bash
cat disposable/keep.txt
cat validator-result.txt
cat hook-events.jsonl
python3 scripts/check.py
```

作業系統邊界有一些例外。除了專案目錄之外，兩種後端都允許寫入 `~/.local/share` 和 `~/.npm`、Octomind 的執行目錄和供應商登入檔案（你設定目錄中的 `octolib` 資料夾），以及裝置路徑和暫存路徑。Linux 不限制讀取；macOS 則額外限制了幾個存放憑證的目錄。網路仍然可以存取。掛鉤和驗證器是在工作完成之後才把回饋排入佇列，它們不會復原已經寫入的內容，也不保證代理在結束前會重試。請保留一個獨立的測試指令，作為最後的驗收檢查。

## 其他做法

- 在驗證器中加上 `when = ["+shell"]`，讓它只有在上次執行之後出現過 shell 活動時才執行。
- 如果你只想在工具結果失敗時收到回饋，而不需要成功紀錄，可以把掛鉤改成 `on = "error"`。
- 套用到其他專案時，把這支可執行驗證器腳本裡的 `scripts/check.py` 換成你自己的測試執行器。

## 疑難排解

**防護規則從來沒有觸發。** 請檢查掛鉤記錄的 `capability` 值。工具屬於哪個能力，是由已安裝的能力供應商檔案決定的，不是只看工具名稱。請確認基準 shell 供應商擁有 `octofs:shell`，並在修改規則或更換供應商後重新啟動。不屬於任何能力的工具無法被 `guard` 規則比對到。

**沙箱探測允許了寫入。** 請查看啟動時的狀態訊息，並確認專案直接位於你的家目錄底下，而不是在允許寫入的暫存目錄或資料目錄裡。不支援或未生效的 Landlock 不能當作保護。探測工具只會移除它自己成功建立的檔案。

**驗證器沒有留下結果檔。** 請檢查檔案是否設定了執行權限，並從專案根目錄啟動。可以用 `/loglevel debug` 提高記錄等級，查看啟動失敗的原因。腳本路徑指定的是一個執行檔，不是帶有引數的 shell 字串。

**測試失敗，但回答沒有改變。** 驗證器必須以非零結束碼結束，而且 stdout 不是空的，才會產生回饋；這則回饋會透過收件匣送達。請送出一個新的請求來處理這次失敗，然後重新執行獨立的測試。驗證器的逾時時間是 300 秒；逾時本身並不會產生要求修正的回饋。

## 另請參閱

- [防護規則](../usage/18-guardrails.zh-tw.md)
- [CLI 參考](../reference/01-cli-reference.zh-tw.md)
- [Tap 系統](../integration/04-tap-system.zh-tw.md)
- [本機工具](../usage/17-local-tools.zh-tw.md)