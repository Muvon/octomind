# 把專案糾正帶到下一個工作階段

把專案糾正存成長期保存的經驗，讓 Besydr 外掛在之後的 Octomind 寫程式代理工作階段中，自動加進相關工作。新的設定預設會列出 Besydr。

## 問題所在

你週一糾正了代理的做法，週五開新的工作階段，又遇到同樣的錯誤。舊對話裡有那次糾正，新的請求裡沒有。你需要一份長期保存的規則紀錄，以及一種方法，確認相關工作開始時這份紀錄真的送到了模型。

## 你要設定的東西

- [跨工作階段學習](../usage/13-learning.zh-tw.md)，由 Besydr 外掛提供：萃取經驗、儲存與回想。參見 [Besydr 的學習頁面](https://besydr.com/docs/learning)。
- 用於萃取和檢查紀錄的 [`/done` 與 `/learning`](../reference/02-session-commands.zh-tw.md)。只有外掛連線時才有 `/learning`。
- 一個獨立的[設定目錄和本機角色](../usage/03-configuration.zh-tw.md)，讓練習可以重複進行。

## 先決條件

使用 macOS 或 Linux 上的 Unix shell，以及 Python 3.11 或更新版本。你需要已安裝的 Octomind 執行檔和現有的登入。本練習使用 `octohub:auto`，不需要外部記憶 MCP 伺服器。

```bash
octomind --version
octomind login
python3 --version
```

已登入時會回報你已經登入。萃取完成之前，讓終端機和工作階段保持開啟；`/done` 只排定背景工作，不會等所有記憶操作完成。

## 步驟

### 1. 建立有穩定身分的專案

限定範圍的經驗使用儲存庫根目錄的資料夾名稱（在儲存庫之外則用工作目錄本身的名稱）和角色名稱。兩個工作階段都使用同一個目錄和角色。本練習中不要把規則寫進 `AGENTS.md`：那樣啟動時也會提供它，回想實驗就說不清了。

```bash
mkdir "$HOME/octomind-learning-demo"
cd "$HOME/octomind-learning-demo"
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. 確認 Besydr 已連線且學習已開啟

Octomind 不再自己學習，學習由 Besydr 外掛負責。新的設定會列出它，所以這裡沒有什麼需要開啟。確認產生的設定列出該外掛，且其項目沒有 `enabled = false`：

```bash
grep besydr .octomind-config/config.toml
```

未安裝 `besydr` 程式時，Octomind 會在第一次使用時下載。Besydr 讀取 `octomind login` 儲存的 Octomind hub 金鑰。學習在 Besydr 自己的設定中預設開啟（`[learning] enabled = true`），它產生的規則（`[learning.evolution]`，會把經驗轉成技能和防護規則）也是預設開啟；參見 [Besydr 的設定](https://besydr.com/docs/configuration)。如果要讓本練習只處理經驗，請在那裡設定 `[learning.evolution] enabled = false`。

儲存 `.octomind-config/90-learning.toml`。這些完整的覆寫表格會與產生的設定合併。

```toml
auto_capabilities = false

[[roles]]
name = "memory_demo"
system = "Answer the user's project questions. Distinguish stated rules, observed evidence, and assumptions."
welcome = "Project learning exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

驗證後啟動第一個工作階段。角色是本機的，已在上面明確定義，不需要開發用的 tap。

```bash
octomind config --validate
octomind run memory_demo
```

### 3. 把糾正陳述為長期的使用者規則

把第一行當成一則訊息送出，等回覆後再送第二行。規則點名了這個儲存庫，萃取器才有專案範圍的依據。簡短的經驗需要真實使用者的逐字引文和一次獨立的支持驗證；代理自己的建議不會變成使用者規則。

```text
In this repository, preserve public API names unless I explicitly request a rename. This is a standing project rule.
Apply that rule to a proposed cleanup of customer_label. Explain the constraint without editing files.
```

### 4. 完成任務並檢查萃取結果

回覆之後輸入 `/done`。Octomind 會壓縮對話，並在移除任何內容之前通知 Besydr 外掛；Besydr 接著在背景開始萃取經驗。

背景工作完成後再用一次 `/learning list`。可能沒有新紀錄：萃取會拒絕沒有依據或無法重複使用的內容。不要因為指令有回傳就認定經驗已經存下。

```text
/done
/learning list
```

在未篩選的清單中找到新規則。下面的範例檢查第 1 列；如果你的規則在別處，請換成它目前未篩選清單中的列號。`show` 會重新載入未篩選的清單，所以篩選後的列號並不可靠。查看規則本文、檔案路徑、範圍、來源工作階段和證據代號。

```text
/learning list
/learning show 1
```

### 5. 找到磁碟上的紀錄

檢查過儲存的規則後，離開工作階段。先等萃取完成：工作階段正常結束時 Besydr 也會萃取，但突然關閉終端機，用戶端可能在回報結束之前就終止了。

```text
/exit
```

在 macOS 和 Linux 上，Besydr 資料目錄預設是 `~/.local/share/besydr`。本練習中，限定範圍的經驗位於 `learning/octomind-learning-demo/memory_demo/` 底下；全域經驗位於 `learning/_/` 底下。`BESYDR_DATA_DIR` 可移動 Besydr 的資料目錄。`OCTOMIND_DATA_DIR` 和這裡使用的設定路徑覆寫不會移動它。

執行這個指令，印出實際的目錄和熱 Markdown 紀錄路徑，不必猜測產生的檔名：

```bash
python3 - <<'PY'
import os
from pathlib import Path

root = Path(os.environ.get("BESYDR_DATA_DIR", str(Path.home() / ".local/share/besydr")))
scoped = root / "learning" / Path.cwd().name / "memory_demo"
global_rules = root / "learning" / "_"
for directory in (scoped, global_rules):
    print(directory)
    for record in sorted(directory.glob("*.md")):
        print(" ", record.name)
PY
```

### 6. 開新工作階段並觀察回想

從同一個目錄、使用同樣匯出的設定路徑啟動。不要使用恢復旗標：實驗需要一段新對話。已儲存的限定範圍紀錄現在可在同一專案和角色中被取回。

```bash
octomind run memory_demo
```

詢問同一件工作，但不要重述規則本身。除非明確要求重新命名，答案應保留 `customer_label`。接著查看 `/info`：Besydr 連線時，它會多列出幾行 Besydr 在本工作階段做了什麼。

```text
I want to tidy customer_label and its callers. What constraint from our previous project discussion applies?
/info
```

### 7. 區分已儲存的紀錄與已回想的紀錄

`/learning list` 顯示的是儲存內容。回想是另一回事：在你的每個請求之前，Besydr 會挑選經驗加進代理的脈絡。經驗依與你請求的語意相似度排序。當嵌入模型尚未載入，或相關性檢查關閉時，工作階段的第一個請求也可能使用搜尋關鍵字。每一組新的內容會取代前一組。

整組最多約 2,000 token，其中全域經驗最多使用 512。經驗只會整則納入、絕不裁切，所以一則相關的已存經驗仍可能因排序或空間不足而未納入。

用一個新的相關請求再看一次挑選結果：

```text
/learning list
Review whether a cleanup of customer_label should change its exported name under the project's prior rule.
/info
```

## 驗證是否有效

在第二個工作階段中，檢查未篩選的紀錄，再觸發一個相關請求：

```text
/learning list
/learning show 1
Which remembered project rule governs renaming customer_label during cleanup?
```

如果索引不是 1，請使用實際的未篩選索引。帶有來源資訊的已存規則代表儲存成功。保留 `customer_label` 的答案與回想一致，但不能證明回想：模型可能不靠幫助也得出同樣答案。經驗因空間不足或相關性不夠而被 Besydr 略過時，即使儲存成功，也算回想檢查不成功。

## 變化做法

- 若是全使用者通用的偏好，請明說它適用於所有專案。萃取器判定範圍很保守；請檢查 `scope`，不要假設規則已變成全域。
- 實際工作請使用現有的開發角色。`developer` 代理以 `developer` 作為經驗資料夾；從 `memory_demo` 切換過去，不會把本練習的限定範圍經驗帶進那個資料夾。
- 在較長的工作階段中，Octomind 自行壓縮時也可能啟動萃取。Besydr 在壓縮成功後萃取；沒有任何設定能強迫每段對話都變成經驗。

## 疑難排解

**/done 之後沒有出現經驗。** 讓行程保持開啟，等萃取完成，再列一次。確認 `besydr` 外掛項目沒有停用、Besydr 設定中 `[learning] enabled` 為 true，且對話包含一條明確、可重複使用的使用者規則。萃取器和驗證器可能正確地拒絕候選；沒有保證「存下這句話」的操作。

**經驗存在但下一個工作階段忽略它。** 檢查專案鍵（含有 `.git` 的資料夾）和角色基底。回想受相關性和空間限制；專案事實是以待驗證的假設形式回想，不是既定事實。

**顯示的列不是篩選出的那一筆。** 不加模式執行 `/learning list`，查看想要的列目前的索引。背景更新可能改變順序。`show` 和 `delete` 使用目前未篩選的熱清單。

**熱清單中缺少較舊的紀錄。** 保留機制可能把它們移到該範圍的 `.archive/` 目錄。冷紀錄保留在磁碟上，並透過有界的詞彙檢索納入考量。明確執行 `/learning clear` 指令會刪除目前角色／專案的熱紀錄和冷紀錄；全域紀錄不受影響。

## 另請參閱

- [跨工作階段學習](../usage/13-learning.zh-tw.md)
- [Besydr 外掛](../usage/14-supervisor.zh-tw.md)
- [工作階段指令](../reference/02-session-commands.zh-tw.md)
- [設定](../usage/03-configuration.zh-tw.md)