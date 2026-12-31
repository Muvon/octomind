# 快速入門：開始使用 Octomind CLI 代理

本頁帶你安裝 Octomind、選擇模型的來源，並啟動一個互動式工作階段。接著你會認識日常使用時需要的指令。

## 兩個指令就能開始

```bash
# Install
curl -fsSL https://octomind.run/install.sh | bash

# Start an interactive session in the current directory
octomind
```

第一個指令會安裝執行檔，第二個指令的效果等同於 `octomind run`。第一次以互動方式啟動時，由於還沒有任何設定檔，它會先詢問你要從哪裡取得模型：

| 選項 | 接下來會發生什麼 |
|--------|--------------|
| Octomind hub（建議） | 執行 `octomind login` 的瀏覽器登入流程，兩個模型都維持使用 `octohub:auto`。費用是用你預先購買的點數支付。 |
| 清單中的某個供應商 | 如果缺少金鑰，會請你以隱藏方式輸入，並存到使用者的 `.env`，然後讓你挑選模型。 |
| `local` | 使用這台電腦上的模型伺服器；除非設定了 `LOCAL_API_URL`，否則位址是 `localhost:11434`。它不會要求金鑰，而是列出該伺服器提供的模型。 |
| 暫時跳過 | 直接寫入未經更動的預設設定（`octohub:auto`）。 |

如果你的環境中已經有某些供應商的金鑰，這些供應商會列在最前面。選好主要模型之後，設定程式會詢問壓縮是否也使用同一個模型；如果想替壓縮選一個比較便宜的模型，就回答 `n`。在第一個畫面按 Esc，效果和選擇跳過相同。

檢查代理工作的程式 Besydr 使用自己的兩個模型，預設是 `octohub:auto`，需要 hub。Octomind 會在第一個工作階段開始時下載 Besydr。如果你選了自己的供應商，請在那之後再執行一次 `octomind configure`：這時它會詢問 `Set up Besydr's models now? [y/N]`，回答 `y` 會開啟 Besydr 的設定。

接著，啟動流程會從 tap（存放代理定義的儲存庫）載入預設代理 `assistant`。之後如果想更換供應商或模型，請執行 `octomind configure`。非互動式的執行（管線輸入、`--format`、`--daemon`）不會提示任何問題，而是直接建立預設設定。

第一次使用某個 tap 代理時，需要下載它的定義和相依套件，所以必須連上網路。提示列出現之後，你就可以請 Octomind 針對你啟動它時所在目錄中的專案進行檢視、解說、修改或驗證。

## 使用自己的金鑰

不一定要使用 hub。執行 `octomind configure`，選擇供應商、輸入金鑰，再挑選模型即可。如果想手動設定金鑰和模型，請參閱 [ai 供應商](04-providers.zh-tw.md#使用你自己的金鑰)。

## 試試第一個任務

在工作階段的提示列輸入你的請求：

```text
Explain how this project is structured and identify the best starting point for a new contributor.
```

Octomind 可以使用目前角色啟用的工具。在要求它編輯檔案、執行 shell 指令或委派工作之前，請先檢查目前有哪些工具；下載的代理定義決定了你能用哪些：

```text
/mcp
```

## 基本的工作階段指令

| 指令 | 用途 |
|---------|---------|
| `/help` | 列出工作階段指令 |
| `/info` | 顯示工作階段、token 和費用的詳細資訊 |
| `/status [agents\|monitors\|jobs]` | 顯示背景活動 |
| `/model <provider:model>` | 變更這個工作階段使用的模型 |
| `/image <path>` | 在下一則訊息附加圖片 |
| `/done` | 立即壓縮對話（如果使用 Besydr 外掛，也會開始萃取經驗） |
| `/clear` | 清除終端機畫面 |
| `/copy [scope]` | 複製上一則回應，或指定 `assistant`／`user`／`all` |
| `/reply [N]` | 把先前的回覆引用到提示列，方便你逐點回應；在行首輸入 `>` 可以挑選單一行 |
| `/exit` | 離開工作階段；在互動輸入時按 `Ctrl+D` 也可以離開 |

舉例來說，你可以先查看工作階段的用量、壓縮它，然後離開：

```text
/help
/info
/status
/done
/exit
```

切換模型和附加圖片的範例請參閱[工作階段](05-sessions.zh-tw.md)。

## 選擇角色或 tap 代理

`octomind run` 的位置引數是選用的，它代表一個標籤：

- 像 `developer` 這樣的名稱，會啟動已設定的 tap 中同名的 tap 代理；但如果本機有同名的 `[[roles]]` 項目，就會優先使用本機角色。
- `<namespace>:<variant>` 形式的標籤會啟動私有 tap 中的某個變體，例如 `acme:reviewer`。tap 以命名空間來分組代理：`developer` 是命名空間 `developer` 的基礎代理，`acme:default` 則是基礎代理 `acme`。如果指定的變體不存在，就會發生錯誤，錯誤訊息會列出該命名空間中的變體。要讓代理具備專長，通常是新增技能，而不是變體，詳見[技能或變體](../integration/04-tap-system.zh-tw.md#技能還是變體)。

```bash
# Configured default tag
octomind

# Registry agent
octomind run developer
```

名稱會優先選取已設定的本機角色，沒有的話才選取 tap 代理。完整的本機角色範例請參閱[角色](06-roles.zh-tw.md)，Octomind 如何查找名稱請參閱 [Tap 系統](../integration/04-tap-system.zh-tw.md)。

## 命名與接續工作階段

```bash
# Create a named session, or resume it when it already exists
octomind run --name my-feature

# Resume a named session
octomind run --resume my-feature

# Open the interactive recent-session picker
octomind run --resume

# Resume the most recent session for this working directory
octomind run --resume-recent
```

## 以非互動方式執行

加上 `--format` 之後，`octomind run` 會從 stdin 讀取提示詞，而不是開啟工作階段提示列。需要純文字輸出時用 `plain`，需要事件串流時用 `jsonl`。由於位置引數是代理標籤，提示詞必須透過管線從 stdin 傳入：

```bash
echo "Explain the authentication module" | \
  octomind run developer --format plain

echo "List TODO items" | \
  octomind run developer --format jsonl
```

即使沒有加 `--format`，只要 stdin 是管線輸入，同樣會以非互動方式執行，並使用純文字輸出。如果 stdin 是空的，就會回報錯誤。

## 常見問題

**為什麼啟動時需要網路？** Octomind 會從 tap 下載代理定義，也可能安裝它們的相依套件。模型請求同樣需要連到你的供應商。如果在沒有圖形介面的機器上無法登入，請使用下面的指令：

```bash
octomind login --no-browser
```

**為什麼指令回報沒有提供輸入？** 非互動式執行需要從 stdin 傳入非空的提示詞：

```bash
printf '%s\n' 'Summarize this project.' | octomind run --format plain
```

## 另請參閱

- [設定](03-configuration.zh-tw.md)：自訂模型、角色、工具和各種上限
- [ai 供應商](04-providers.zh-tw.md)：選用 Octomind hub，或設定供應商的憑證
- [工作階段](05-sessions.zh-tw.md)：管理互動式和持久保存的工作階段
- [mcp 工具](07-mcp-tools.zh-tw.md)：查看代理可以使用哪些工具
