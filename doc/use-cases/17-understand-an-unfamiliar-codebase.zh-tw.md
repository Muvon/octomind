# 為陌生的程式碼庫建立一張有原始碼佐證的地圖

為一個你不熟悉的程式碼庫建立一張有原始碼佐證的地圖：從進入點和狀態的歸屬，一直到測試和一條完整的執行路徑。

## 問題

你加入了一個團隊，接手一個老舊的儲存庫，在還不清楚它怎麼組合起來之前就得動手修改。README 描述了這個產品，卻沒有告訴你請求從哪裡進來、哪段程式碼掌管狀態、又有哪些測試是重要的。你可以用一段持續保存的對話，從檔案樹一路走到一條具體的執行路徑，同時把原始碼證據和猜測分開。

## 你要建立的東西

- `AGENTS.md` 裡的[專案指示與樣板變數](../usage/03-configuration.zh-tw.md)。
- 用 `octomind vars` 做[變數檢查](../reference/01-cli-reference.zh-tw.md)。
- 一個配有[本機檔案讀取工具](../usage/17-local-tools.zh-tw.md)的[自訂角色](../usage/06-roles.zh-tw.md)。
- 用 `/context` 和 `/info` 做[脈絡與模型檢查](../reference/02-session-commands.zh-tw.md)。
- 一個在熟悉專案期間可以隨時續接的[具名工作階段](../usage/05-sessions.zh-tw.md)。

## 先決條件

請在 macOS 或 Linux 上使用 Bash，並且位於你想了解的儲存庫根目錄。這個儲存庫必須已經有受版本控制追蹤的原始碼檔案和一份 `README.md`。先檢查工具和登入狀態：

```bash
octomind --version
octomind login
git --version
bash --version
command -v cat chmod
```

開始之前先確認工作目錄和 README。`git ls-files` 應該會印出原始碼路徑：

```bash
git status --short
git ls-files
test -s README.md
```

你必須有權限把這個儲存庫的內容傳送給設定好的供應商。如果想使用本機的供應商設定，請先閱讀[讓私有程式碼留在本機模型的工作階段裡](18-private-code-with-local-models.zh-tw.md)。下面的教學使用你現有的 Octomind 設定和憑證。

## 步驟

### 1. 檢查 Octomind 能收集到哪些脈絡

請在儲存庫根目錄執行變數相關的指令。`{{README}}` 來自工作目錄裡的 `README.md`。`{{GIT_TREE}}` 是根據 Git 追蹤的檔案清單產生的，它不包含未追蹤的原始碼檔案，也不包含檔案內容。

展開後的畫面應該包含你的 README 文字和你認得出來的受追蹤路徑。如果目錄錯了或 README 是空的，請先解決再繼續。

```bash
octomind vars
octomind vars --expand
```

### 2. 儲存熟悉專案用的指示

把下面這段內容存進 `<repository-root>/AGENTS.md`。如果檔案已經存在，就用編輯器把這段附加在後面，並保留團隊原有的指示。請在開啟新工作階段之前先存檔。

Octomind 會在工作階段開始時把 `AGENTS.md` 當成一則指示訊息載入，並展開其中的變數。把目標和證據規則寫在這裡，就不必在每個問題裡重複一次。這些指示是用來引導模型的，並不會強制建立檔案系統的權限邊界。

```markdown
Onboarding instructions:

Explain this repository to a developer who has not worked on it before.
Do not edit files or run builds, tests, migrations, or deployment commands.
Use read_project_file to inspect tracked text files when you need source evidence.
Cite the path and line number for implementation claims.
Separate README claims, source observations, and unverified behavior.
If you cannot establish a fact, say what file or runtime check would settle it.
Explain unfamiliar project terms when you first use them.

Tracked project files:
{{GIT_TREE}}

Project overview:
{{README}}
```

### 3. 讓角色能夠讀取原始碼

建立 `<repository-root>/.agents/tools/read_project_file`。這個包裝腳本會先確認路徑是受追蹤的，然後才讀取，並加上行號供引用。它唯一的參數是相對於專案根目錄的路徑。

請只用這個工具讀取原始碼文字。龐大的產生檔或二進位檔對熟悉專案沒有什麼幫助。這個包裝腳本是一個方便的讀取器，不是安全沙箱；受追蹤的符號連結仍然可能指向別處。

```bash
mkdir -p .agents/tools
cat > .agents/tools/read_project_file <<'EOF'
#!/usr/bin/env bash
# @description Read a tracked text file with line numbers to support repository explanations.
# @param *path string Path of a tracked text file relative to the repository root.

set -euo pipefail
path="${OCTOMIND_PARAM_PATH:?path is required}"
git ls-files --error-unmatch -- "$path" >/dev/null
cat -n "$OCTOMIND_WORKDIR/$path"
EOF
chmod +x .agents/tools/read_project_file
```

### 4. 儲存一個以證據為基礎做說明的角色

先找出目前生效的設定目錄。下面的指令同時處理預設資料目錄和明確指定的 `OCTOMIND_CONFIG_PATH`。請在你接下來要用的同一個 shell 裡執行：

```bash
tutorial_config_file="${OCTOMIND_CONFIG_PATH:-${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config/config.toml}"
tutorial_config_dir="$(dirname "$tutorial_config_file")"
printf '%s\n' "$tutorial_config_dir/onboarding.toml"
```

把下面的完整角色宣告存到剛才印出的 `onboarding.toml` 路徑。請使用新檔案；如果已經有同名檔案，就在同一個目錄裡另外選一個沒用過的 `.toml` 檔名。Octomind 會把這些檔案和主設定合併。`core` 是內建於 Octomind 的伺服器。角色至少需要一個 MCP 伺服器，否則 Octomind 不會為它列出任何工具，包括你的本機工具。

```toml
[[roles]]
name = "onboarding"
system = """
Help a new teammate understand the current repository.
Read source before explaining implementation details.
Use short explanations and cite file paths with line numbers.
Follow the project onboarding instructions.
"""
welcome = "Ask about one execution path. Working directory: {{CWD}}"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 5. 開啟具名工作階段並檢查初始脈絡

先驗證合併後的設定，再啟動工作階段。第一次走完這份教學時，請使用一個新的名稱：

```bash
octomind config --validate
octomind run onboarding --name legacy-map
```

### 6. 確認代理實際收到了什麼

請一條一條分開輸入指令。`/info` 會顯示 `onboarding` 角色、模型和工作階段名稱。`/context user` 應該包含展開後的指示，也就是 README 內容和受追蹤的檔案樹。`/mcp full` 應該包含 `read_project_file`，而且有一個必填的字串參數 `path`。

`/context` 顯示工作階段已經保存的訊息。它不會讀取任何檔案。

```text
/info
/context user
/mcp full
```

### 7. 請它給出最小但有用的儲存庫地圖

先從大方向開始，不要一上來就要求代理解釋每一個檔案。送出下面這則訊息並等待回答。你想要得到三個接下來可以查看的路徑，而且它要清楚區分哪些是 README 的說法、哪些是原始碼能證明的事。

```text
I am new to this repository. From the README and tracked tree, explain its purpose in five sentences.
Then identify three files worth reading first and explain why. Label filename-based guesses as guesses.
Use read_project_file to inspect the most likely entry point before describing how execution begins.
```

### 8. 追蹤一條執行路徑並質疑它的說明

一次只送一個問題，每次都等回答出來。第一個問題縮小範圍；第二個問題檢查總覽常常漏掉的分支；第三個問題把說明和測試連起來。

答案會取決於你的儲存庫。不要接受憑空捏造的檔名，也不要接受「測試通過了」這種說法，因為這個工作階段只讀過測試的原始碼，並沒有執行它們。

```text
Choose one common operation shown by the entry point. Read its implementation and follow it to its result.
Explain the callers, state changes, and return value. Cite path:line for every link in the chain.
What happens when that operation receives invalid input? Read the relevant branch before answering.
Which tracked tests cover this operation? Read their assertions and distinguish coverage from a passing test run.
```

### 9. 記下停下來的位置，之後再續接

請它在對話裡整理一份簡短的交接紀錄，然後離開。請等交接內容出現之後再輸入 `/exit`：

```text
Summarize the execution path we established, the source files we read, and three unresolved questions.
Suggest the next file to read. Do not modify files or execute tests.
/exit
```

之後在同一個儲存庫根目錄續接。續接時不指定角色，就會沿用這個工作階段儲存的角色：

```bash
octomind run --resume legacy-map
```

## 確認它運作正常

在續接的工作階段裡，檢查它的身分資訊和已記錄的工具結果：

```text
/info
/context tool
```

你應該會看到工作階段 `legacy-map`、角色 `onboarding`，以及先前討論時讀取檔案的結果。針對選定的執行路徑追問一個問題，先前的交接紀錄應該仍然在對話裡。在根據這份說明動手修改之前，請用你的編輯器對照實際檔案，確認其中一行引用是否正確。

## 變化做法

- **換一個子系統。** 執行 `octomind run onboarding --name billing-map`，聚焦在另一項操作上。如果用了已經存在的名稱，會續接那段對話，而不是開一段空白的新對話。
- **縮短啟動時的脈絡。** 如果受追蹤的檔案樹太大，就在 `AGENTS.md` 裡保留 README、移除 `{{GIT_TREE}}`，然後在第一個問題裡提供少量相關路徑。
- **回到最近的工作。** 在同一個工作目錄執行 `octomind run --resume-recent`，或單獨執行 `octomind run --resume` 開啟互動式選單。

## 疑難排解

**檔案樹是空的，或少了某個檔案。** `{{GIT_TREE}}` 使用的是 `git ls-files`。請確認你位於正確的工作目錄，而且該檔案是受追蹤的。未追蹤的檔案需要另外提供；讀取工具同樣要求路徑必須受追蹤。

**新的指示沒有出現。** 把 `AGENTS.md` 存在工作階段工作目錄的根層，然後開一個全新的具名工作階段。不要以為修改檔案就會改寫既有的對話。用 `/context user` 確認實際載入的文字。

**代理讀不到原始碼。** 查看 `/mcp full`，確認包裝腳本有執行權限，並確認 `onboarding` 角色仍然參照內建的 `core` 伺服器。「工具根本沒被呼叫」和「工具呼叫了但因為路徑未受追蹤而失敗」是兩回事。

**說明聽起來很篤定，卻沒有證據。** 要求代理實際讀取它引用的檔案，並引述相關的行。README 描述的是預期行為，測試本體描述的是一項斷言；兩者都不能證明目前執行時的結果。沒有根據的結論，就留在交接紀錄的未解問題裡。

## 另請參閱

- [設定](../usage/03-configuration.zh-tw.md)
- [CLI 參考](../reference/01-cli-reference.zh-tw.md)
- [角色](../usage/06-roles.zh-tw.md)
- [本機工具](../usage/17-local-tools.zh-tw.md)
- [工作階段指令](../reference/02-session-commands.zh-tw.md)
- [工作階段](../usage/05-sessions.zh-tw.md)
