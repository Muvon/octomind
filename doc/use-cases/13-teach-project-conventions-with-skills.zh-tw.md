# 套用專案慣例，不必每個工作階段重講一次

把專案慣例整理成常設指示、可重複使用的技能和可執行的檢查，讓這些慣例能夠套用到每一個相關的工作階段之中。

## 問題所在

你總是在修正同樣的問題：輔助函式的命名風格不對、領域程式碼匯入了傳輸層的函式庫，而代理只要寫出看似合理的實作，就認為工作完成了。在每次的提示詞中重述規則很花時間，而且仍然會有遺漏。你需要的是常設的專案指示、在相關工作中自動啟用的技能，以及可以實際執行的檢查。

## 你要設定的項目

- 工作階段啟動時載入的[專案 `AGENTS.md` 指示](../usage/03-configuration.zh-tw.md)。
- 一個[由命名空間擁有、依內容規則啟用的技能](../usage/15-skills.zh-tw.md)。
- 一個[本機 tap](../integration/04-tap-system.zh-tw.md)（Octomind 會載入的代理與技能資料夾），裡面放該技能和它的驗證器，也就是檢查結果的腳本。
- [`/skill` 檢視與切換](../reference/02-session-commands.zh-tw.md)。
- 明確設定、用於讀檔和執行指令的 [mcp 伺服器](../usage/07-mcp-tools.zh-tw.md)。

## 先決條件

使用 macOS 或 Linux、Unix shell，以及 Python 3.11 或更新版本：

```bash
octomind --version
octomind login
python3 --version
```

依照 Octofs 的[安裝說明](https://github.com/muvon/octofs#installation)安裝。檢查執行檔，並把找到的路徑匯出給 `{{ENV:TUTORIAL_OCTOFS}}` 設定值：

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

不需要任何遠端的技能套件。下面的步驟會讓你自己撰寫本機 tap 和其中的技能。

## 步驟

### 1. 建立專案及其常設指示

範例專案中有一個產生客戶標籤的函式，它錯誤地保留了前後空白。這個專案的界線很簡單：`domain.py` 只能包含純函式，而且名稱要使用 snake_case。

```bash
mkdir "$HOME/octomind-conventions-demo"
cd "$HOME/octomind-conventions-demo"
mkdir -p project-tap/agents/conventions/skills/customer-domain
cat > domain.py <<'EOF'
def customer_label(customer_name):
    return customer_name
EOF
cat > AGENTS.md <<'EOF'
Keep domain.py independent of transport, database, and filesystem code.
Preserve the public customer_label(customer_name) function.
Change only domain.py for this exercise. Do not weaken check_conventions.py.
Run python3 check_conventions.py after your final edit and report its result.
EOF
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. 把慣例寫成可執行的定義

這項檢查會查看每一個函式名稱和參數，拒絕領域模組中的任何 import，並驗證客戶標籤函式的行為。它檢查的是最後產生的檔案，因此光是寫出一段漂亮的最終回答，並不能通過檢查。

第一次執行必須失敗，因為 `customer_label("  Ada  ")` 會回傳前後空白。

```bash
cat > check_conventions.py <<'EOF'
import ast
from pathlib import Path
import re
import runpy
import sys

def check():
    tree = ast.parse(Path("domain.py").read_text())
    for node in ast.walk(tree):
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            raise ValueError("domain.py must remain import-free")
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.name):
                raise ValueError("function names must use snake_case")
        if isinstance(node, ast.arg):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.arg):
                raise ValueError("parameter names must use snake_case")
    namespace = runpy.run_path("domain.py")
    label = namespace["customer_label"]
    if label("  Ada  ") != "Ada":
        raise ValueError("customer_label must strip surrounding whitespace")
    if label(customer_name="Ada Lovelace") != "Ada Lovelace":
        raise ValueError("customer_label must preserve internal spaces")

try:
    check()
except Exception as error:
    print(f"CONVENTIONS FAIL: {error}")
    sys.exit(1)
print("CONVENTIONS PASS")
EOF
python3 check_conventions.py
```

### 3. 撰寫技能和它的啟用規則

把以下確切內容存成 `project-tap/agents/conventions/skills/customer-domain/SKILL.md`。目錄名稱和 frontmatter 中的名稱必須一致。`name` 和 `description` 都是必填。

技能所在的路徑會把它綁定到 `conventions` 命名空間，這和你稍後要建立的本機角色同名。tap 中的技能要省略 `domains:`。同一行規則中的兩個檢查是 AND 關係：`domain.py` 必須存在，而且新的使用者請求必須包含 `customer` 這個字。分成多行的規則則是 OR 關係。

```markdown
---
name: customer-domain
description: Implement customer domain functions with the project's naming and dependency conventions.
rules:
  - file(domain.py) content(customer)
---
Keep domain.py import-free. Put transport and persistence work outside this module.
Use snake_case for every function name and parameter.
Preserve customer_label(customer_name); strip surrounding whitespace and keep internal spaces.
Read the current implementation before editing it.
Run python3 check_conventions.py after the final edit.
Report the observed result. Do not claim a check passed from reading its source.
```

確認你已經把非空的檔案儲存到系統會搜尋的路徑：

```bash
test -s project-tap/agents/conventions/skills/customer-domain/SKILL.md
```

### 4. 在 tap 內加入技能驗證器

請用下面的指令儲存腳本。技能驗證器收到的第一個引數是 `assistant`，並從 stdin 取得助理最後的回覆文字。這個驗證器讀完文字之後，會檢查實際的專案內容。

當它以非零狀態結束，並把錯誤印到 stderr（如果 stderr 是空的，則印到 stdout）時，Octomind 會把那段文字送回給代理去修正。以 0 結束會重設這個技能的失敗計數器。`skill-validation.json` 會顯示執行了哪一項檢查。

```bash
cat > project-tap/agents/conventions/skills/customer-domain/validate <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

sys.stdin.read()
run = subprocess.run([sys.executable, "check_conventions.py"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("skill-validation.json").write_text(
    json.dumps({"exit_code": run.returncode, "output": output}, indent=2)
)
if run.returncode:
    print(output or "The convention check failed without output.", file=sys.stderr)
    sys.exit(1)
EOF
chmod +x project-tap/agents/conventions/skills/customer-domain/validate
printf 'Proposed change.\n' | project-tap/agents/conventions/skills/customer-domain/validate assistant
```

### 5. 啟用自動啟用與驗證

儲存 `.octomind-config/90-conventions.toml`。這份完整的 `[skills]` 表格同時啟用兩種機制，把腳本逾時設為 60 秒，並規定每個技能最多失敗三次。啟用逾時（`activation_timeout`）目前是保留欄位；這裡使用的檔案與內容規則是直接在行程內判斷的。

```toml
auto_capabilities = false

[skills]
auto_activation = true
auto_validation = true
activation_timeout = 3
validation_timeout = 60
max_retries = 3

[[roles]]
name = "conventions"
system = "Follow project instructions and active skills. Make the requested change and verify the result."
welcome = "Convention exercise ready."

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

把 `project-tap` 以 `tutorial/conventions` 這個名稱註冊為本機 tap。Octomind 目前只會執行 tap 中技能的驗證器。同一支腳本放在 `.agents/skills` 底下不會執行。

```bash
octomind tap tutorial/conventions ./project-tap
octomind config --validate
octomind run conventions
```

### 6. 檢查自動啟用並進行修復

把請求當作一則訊息送出。自動啟用需要至少八個非空白字元，而這條規則還需要出現 `customer` 這個字。技能啟用時，它的指示會加入模型的脈絡。

收到回應後，`/skill` 應該顯示 `customer-domain` 處於啟用狀態。請找出慣例檢查工具的輸出，再依照「驗證是否有效」一節檢視儲存下來的驗證結果。

```text
/mcp full
Fix the customer label function so it strips surrounding whitespace and preserves internal spaces.
/skill
/exit
```

### 7. 在新工作階段中檢查手動啟用

重新啟動這個角色。專案的 `AGENTS.md` 指示會照常載入，和技能是否啟用無關。

```bash
octomind run conventions
```

在送出任務之前，先把指定的技能切換為啟用，再列出清單。手動啟用不會判斷啟用規則。在 `conventions` 工作階段中，直接用技能的名稱（不加命名空間）啟用它，它的驗證器也會一併生效。再次輸入完全相同的切換指令，就會把它關閉。單純用 `/skill` 列出清單不會切換任何技能。

```text
/skill customer-domain
/skill
Explain the active naming and dependency rules, then run python3 check_conventions.py without editing files.
/exit
```

## 驗證是否有效

執行獨立的檢查，並查看技能驗證器寫下的紀錄。你應該會看到 `CONVENTIONS PASS`，而且儲存的 `exit_code` 是 `0`。`/skill` 中顯示的啟用項目證明技能已經載入，JSON 檔案則證明腳本確實執行過。

```bash
python3 check_conventions.py
python3 -c 'import json; r=json.load(open("skill-validation.json")); print(r["exit_code"]); print(r["output"])'
```

## 變化做法

- 如果技能只需要提供指示，請使用 `.agents/skills/customer-domain/SKILL.md`，並省略驗證器。專案層級的技能只要在 frontmatter 中設定 `domains: conventions`，就能自動啟用；不過要自動找到驗證器，仍然需要使用 tap。
- 用 `OCTOMIND_SKILLS=customer-domain octomind run conventions` 可以預先載入已註冊的技能。這個做法會略過啟用規則，並以逗號分隔的確切技能名稱指定要載入哪些技能。
- 如果希望在提出審查請求時啟用，請把內容檢查換成 `content(review)`；也可以新增第二行規則，作為另一個觸發條件。tap 中的技能要放在角色的命名空間下（也就是標籤中 `:` 之前的部分）。

## 疑難排解

**技能出現在清單中，卻從未啟用。** 請檢查它所屬的目錄、啟用規則，以及目錄名稱和 frontmatter 中的名稱是否一致。新增技能之後要重新啟動。自動啟用會略過少於八個非空白字元的訊息，例如「ok」。

**驗證器從未執行。** 請確認 `validate` 位於已註冊的 tap 中、已啟用 `auto_validation`，而且腳本具有執行權限。`/loglevel debug` 會顯示啟動失敗和逾時的錯誤；這些錯誤本身不會產生要求修正的回饋。

**代理不再收到修正要求。** 累計三次失敗後，本範例的技能驗證器就不再重試。請先修正根本問題，再開啟新的工作階段。如果驗證器以非零狀態結束，卻沒有擷取到任何輸出，也不會產生回饋。

**載入的是另一個技能的內文。** 系統依 frontmatter 中的名稱比對技能，而 tap 中的技能優先於專案和全域技能目錄。請使用不重複的技能名稱，並讓它和目錄名稱一致。`allowed-tools` 中繼資料不會授予 MCP 工具權限。

## 另請參閱

- [設定與專案指示](../usage/03-configuration.zh-tw.md)
- [技能](../usage/15-skills.zh-tw.md)
- [Tap 系統](../integration/04-tap-system.zh-tw.md)
- [工作階段指令](../reference/02-session-commands.zh-tw.md)
- [mcp 工具](../usage/07-mcp-tools.zh-tw.md)
