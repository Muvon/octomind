# 讓代理正確執行你的專案檢查

把專案腳本開放成有型別的本機工具，讓 AI 程式設計代理在你的儲存庫中執行正確的建置、測試和發布指令。

## 問題所在

你的團隊已經有建置、測試和發布腳本，但新的代理工作階段不知道它們的名稱或引數。你不斷解釋同樣的指令，代理有時還用漏掉專案檢查的通用測試指令頂替。給你的腳本一段可被探索的說明和有型別的引數，讓代理能直接呼叫它。

## 你要設定的東西

- 從工作目錄的 `.agents/tools/` 探索到的[本機工具](../usage/17-local-tools.zh-tw.md)。
- 由腳本標頭產生的[工具說明和引數結構定義](../usage/17-local-tools.zh-tw.md)。
- 用 `/mcp list` 和 `/mcp full` 進行 [mcp 檢視](../reference/02-session-commands.zh-tw.md)。
- 用於從終端機重複相同檢查的[管線工作階段](../usage/05-sessions.zh-tw.md)。

## 先決條件

使用 macOS 或 Linux，搭配 Bash 和常見命令列公用程式。檢查執行檔和 shell：

```bash
octomind --version
bash --version
command -v mkdir cat chmod test printf
```

登入 Octomind hub，也就是預設設定使用的模型服務。如果你尚未登入，這個指令會啟動瀏覽器登入；否則它會回報你已經登入：

```bash
octomind login
```

你會使用內建 tap 的預設 `assistant` 代理和你設定的模型。建立檔案前先檢查設定：

```bash
octomind config --validate
```

尋找 `Configuration is valid.`。範例腳本不需要外部 MCP 伺服器或套件管理工具。

## 步驟

### 1. 建立含有真實檢查腳本的小型專案

在你放實驗的目錄中用 Bash 執行這些指令。使用新目錄，讓範例無法覆寫既有專案的腳本。檢查會確認專案 README 存在且有內容。

```bash
mkdir octomind-tools-lab
cd octomind-tools-lab
mkdir -p scripts .agents/tools
printf '%s\n' '# Tools lab' 'A project with a bespoke documentation check.' > README.md
cat > scripts/check.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail

suite="${1:?suite is required}"
verbose="${2:-false}"

if [[ "$suite" != "docs" ]]; then
  printf 'Unsupported suite: %s; choose docs\n' "$suite" >&2
  exit 2
fi

if [[ ! -s README.md ]]; then
  printf 'README.md is missing or empty\n' >&2
  exit 1
fi

if [[ "$verbose" == "true" ]]; then
  printf 'Checked README.md from the project root\n'
fi
printf 'PASS: docs\n'
EOF
bash scripts/check.sh docs true
```

### 2. 把腳本包裝成本機工具

把以下包裝腳本存到 `octomind-tools-lab/.agents/tools/project_check`。它的檔名就是工具名稱。使用字母、數字、底線或連字號；工具檔名不要加 `.sh` 副檔名。

連續的註解區塊提供結構定義。`*suite` 讓字串引數成為必填。`verbose` 是選用的布林值。腳本仍然會自行檢查輸入，因為結構定義無法取代腳本驗證。

```bash
cat > .agents/tools/project_check <<'EOF'
#!/usr/bin/env bash
# @description Run the project's documentation checks. Use suite docs; report the real exit result.
# @param *suite string Check suite to run. The supported value is docs.
# @param verbose boolean Include the names of checked files. Defaults to false.

set -euo pipefail
: "${OCTOMIND_PARAM_SUITE:?suite is required}"

exec bash scripts/check.sh \
  "$OCTOMIND_PARAM_SUITE" \
  "${OCTOMIND_PARAM_VERBOSE:-false}"
EOF
chmod +x .agents/tools/project_check
```

### 3. 請模型使用前先檢查包裝腳本

Octomind 以工作階段工作目錄作為目前目錄執行包裝腳本。引數同時以 stdin 上的 JSON 物件和 `OCTOMIND_PARAM_<UPPERCASE_NAME>` 環境變數傳入。這個包裝腳本使用環境變數形式。

成功的 stdout 成為工具結果。非零結束產生錯誤結果；stderr 會附 `[stderr]` 標記一併納入。直接用 shell 檢查時，預期有兩行：`Checked README.md from the project root`，接著 `PASS: docs`。

```bash
OCTOMIND_PARAM_SUITE=docs OCTOMIND_PARAM_VERBOSE=true ./.agents/tools/project_check
```

### 4. 檢視探索到的工具

從 `.agents/tools/` 所在的 `octomind-tools-lab` 啟動工作階段。位於其他工作目錄的腳本不會成為本工作階段的工具。

```bash
octomind run assistant
```

### 5. 讀取結構定義並呼叫檢查

在 Octomind 提示列分別輸入以下項目。`/mcp list` 應在 `local` 下包含 `project_check`。`/mcp full` 應顯示它的說明、必填字串 `suite` 和選用布林 `verbose`。

最後一項是你對模型的請求。措辭可能不同；腳本成功的輸出是 `PASS: docs`。接受代理的摘要前，請檢查實際的工具活動。

```text
/mcp list
/mcp full
Call project_check with suite "docs" and verbose true. Report its output and whether it succeeded.
```

### 6. 確認腳本失敗會傳到代理

要求一個不支援的 suite。你的包裝腳本把它轉給腳本，腳本在 stderr 寫出 `Unsupported suite: missing; choose docs` 並以狀態 2 結束。代理應回報檢查失敗，而不是宣稱 docs 通過。

回覆後用 `/exit` 回到 shell。

```text
Call project_check with suite "missing". Do not change any files; report the tool's error.
/exit
```

### 7. 不用互動式工作階段重複成功的呼叫

透過 stdin 管線送入提示詞。`run` 的位置引數是角色，不是訊息。這次呼叫使用相同工作目錄，探索到相同的包裝腳本。

```bash
printf '%s\n' 'Call project_check with suite "docs" and verbose true. Report the result.' | \
  octomind run assistant --format plain
```

## 驗證是否有效

在 `octomind-tools-lab` 中開另一個工作階段：

```bash
octomind run assistant
```

檢視結構定義並要求呼叫：

```text
/mcp full
Call project_check with suite "docs" and verbose false.
```

尋找 `project_check`、它的兩個參數，以及包含 `PASS: docs` 的成功工具結果。沒有工具呼叫就宣稱成功的句子，不能驗證探索或執行。

## 變化做法

- **既有測試腳本。** 把包裝腳本的 `exec bash scripts/check.sh` 呼叫換成團隊文件中的腳本和支援的引數。參數值保持加引號，並保留腳本的結束狀態。
- **建置或部署腳本。** 建立名稱和說明獨立的另一支可執行包裝腳本。如果部署腳本有文件記載的 dry-run 模式，請先明確開放該模式，再啟用真正的部署。
- **結構化引數。** 使用 `array` 或 `object` 標頭型別，並在腳本中解析 stdin 的 JSON。複雜值在對應的環境變數中也是 JSON 字串。
- **自動化。** 在已有 Octomind 憑證和專案簽出的工作中，使用步驟 7 的管線指令。使用端需要結構化工作階段事件時選 `--format jsonl`。

## 疑難排解

**工具沒出現在 `/mcp list`。** 檢查工作階段工作目錄、執行位元和檔名。標頭需要非空的 `@description`。所有標頭標籤要集中放在標頭開始後第一個空行或可執行敘述之上。只掃描前 80 行。預設的 `assistant` 代理有 MCP 伺服器；沒有 MCP 伺服器的自訂角色拿不到本機工具。

**腳本看到空引數。** 使用 `OCTOMIND_PARAM_SUITE`，不是 `SUITE`。選用參數可能不存在，請在包裝腳本中提供預設值。即使標頭把 `suite` 標為必填，仍要保留必填引數檢查。

**包裝腳本手動可用，但在工作階段中找不到專案檔案。** 相對路徑以工作階段工作目錄解析，不是 `.agents/tools/`。在專案根目錄啟動 Octomind，或在包裝腳本中使用提供的 `OCTOMIND_WORKDIR` 環境變數。

**長腳本逾時。** 本機工具執行有 300 秒逾時。把操作拆成有上限的檢查，或用你既有的工作系統處理較長的工作。腳本標頭中的 `timeout` 註解無法設定此上限。

## 另請參閱

- [本機工具](../usage/17-local-tools.zh-tw.md)
- [mcp 工具](../usage/07-mcp-tools.zh-tw.md)
- [工作階段指令](../reference/02-session-commands.zh-tw.md)
- [工作階段](../usage/05-sessions.zh-tw.md)