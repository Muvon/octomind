# 監督器：完成檢查、規劃和迴圈提醒現在由 Besydr 提供

Octomind 不再內建監督器（supervisor）。完成檢查、工具呼叫檢查、計畫、迴圈提醒和經驗，現在都由 Besydr 外掛提供。在設定版本 31 之前，這些工作以及長篇工具輸出的濃縮都是 Octomind 本身的功能。**Besydr** 是一個獨立的程式，Octomind 以外掛的形式執行它。本頁說明 Octomind 如何列出並啟動這個外掛、哪些事情仍然由 Octomind 自己處理，以及舊設定移到了哪裡。

## 什麼是外掛

外掛是一個接收 Octomind 事件（工作階段開始、每一則提示詞、工具呼叫前後、回合結束）的程式，Octomind 會套用它的回答。通訊協定記載於[外掛](../integration/05-plugins.zh-tw.md)，實作位於 `src/plugins/`。新建立的設定只列出 Besydr 這一個外掛。

## Besydr 負責什麼

Besydr 自己的文件說明了每個部分、對應的開關和限制：

- [運作機制](https://besydr.com/docs/mechanics)：完成檢查、工具准入檢查、大型工具輸出的濃縮、計畫管理員、迴圈與缺乏進展的提醒、常設規則，以及 `/info` 中額外顯示的資料列。
- [學習](https://besydr.com/docs/learning)：跨工作階段的經驗和 `/learning` 指令。另請參閱[跨工作階段學習](13-learning.zh-tw.md)。
- [設定](https://besydr.com/docs/configuration)：Besydr 的所有設定，包括它使用的模型。

搭配 Octomind 使用時，Besydr 是免費的，也不需要授權。

## Octomind 如何列出並啟動外掛

新建立的設定在根層鍵 `plugins` 中有一個項目。由於它是行內表格，這個鍵必須放在 `config.toml` 的第一個 `[table]` 標頭之前：

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

- `type = "stdio"` 表示 Octomind 會啟動 `besydr connect`，並透過標準輸入和標準輸出與它通訊。這個指令會加入你所有用戶端共用的 Besydr 伺服器；如果伺服器還沒有執行，就先把它啟動。
- 如果尚未安裝 `besydr` 程式，Octomind 會在第一次使用時，從 `install_manifest` 指定的簽章版本下載。該版本必須以 `install_key` 簽署，否則不會安裝任何東西。Octomind 絕不會自行更新這個程式。
- 供應商金鑰：Besydr 會讀取 `octomind login` 儲存的 Octomind hub 金鑰，因此已登入的使用者不需要做任何設定。
  如果沒有這個登入，它的兩個模型就需要其他供應商和金鑰：執行 `octomind configure`，選擇你的供應商，並在關於 Besydr 的問題回答 `y`。在此之前，Besydr 處於關閉狀態，不會送出任何模型請求，而每個工作階段開始時都會說明缺少什麼。

如果是版本 32 之前撰寫的設定，Octomind 在升級時會自動加上這個項目，除非其中已經列有名為 `besydr` 的外掛。

## 關閉外掛

在 `besydr` 項目中加上 `enabled = false`，或是直接移除該項目。這樣 Octomind 就會以單純的代理迴圈運作。`supervisor.enabled` 這個開關已經不存在。沒有列出的外掛，或是列出但設為 `enabled = false` 的外掛，不會收到任何事件。

如果只想關閉 Besydr 的某些部分（例如濃縮或學習），請修改 Besydr 自己的設定檔，而不是 Octomind 的設定檔。

## 沒有外掛時 Octomind 仍會做的事

不論有沒有外掛，Octomind 都仍然會執行下列功能：

- 代理迴圈、工具和 MCP 伺服器、工作階段，以及費用統計；
- 長對話的壓縮，包括 `/done`；
- `.agents/guardrails.toml` 中的規則（見[防護規則](18-guardrails.zh-tw.md)）；
- 計畫的儲存和顯示（`/plan`）。代理本身沒有修改計畫的工具，計畫是由外掛建立和推進的；
- 狀態行：代理會在每則回應的結尾附上一行隱藏的文字來回報自己的狀態，Octomind 讀取之後會先移除，再顯示回應；
- 強制停止失控的工具迴圈：如果連續 `max_identical_rounds` 個工具回合（預設為 `10`）所做的呼叫和得到的結果，都是上一次出現新結果之後已經看過的內容，這個回合就會結束，並顯示通知指出重複的是哪個呼叫。設為 `0` 可以關閉這項停止機制。它是 `config.toml` 的根層鍵，也可以用 `-c max_identical_rounds=0` 只針對單次執行設定；
- Octomind 自己的規則，用來決定一個請求會啟用哪個技能和哪個能力、委派的任務交給哪個代理，以及壓縮時要摘要哪些工具結果。

Octomind 可以針對技能啟用、能力啟用和壓縮向外掛詢問判斷。如果外掛沒有回答，就採用規則本身的結果。自動代理比對不會向外掛詢問判斷。詳見[外掛：judge](../integration/05-plugins.zh-tw.md#judge)。

如果沒有外掛，就不會有完成檢查、工具准入檢查、跨工作階段學習、工具輸出濃縮和計畫管理員。

## 外掛無法運作時

當外掛沒有回應某個事件時，Octomind 會在缺少該回答的情況下繼續執行，並把一則通知排入佇列。正在忙碌的外掛不會被視為已經失效：它在處理回答的期間會告訴 Octomind，Octomind 就會繼續等待，最長等一小時。如果連續三個事件都沒有得到回應，外掛會暫停 30 秒，之後在下一個事件發生時再試一次。每次重試失敗，暫停時間就加倍，最長為 10 分鐘；只要有一個事件得到回應，暫停就會解除，並顯示通知 `plugin 'besydr' answers again`。已經關閉的連線，會在下一個事件之前重新開啟。完全無法啟動的外掛，在該工作階段中會保持停用，下一個工作階段才會再次嘗試。

只有當標準錯誤是終端機，而且輸出格式不是 `jsonl` 時，Octomind 才會把這類通知印到標準錯誤。不過，外掛暫停或無法啟動的情況，在不顯示通知的環境中同樣會回報：`octomind run` 會把通知當作錯誤印到標準錯誤，即使使用了 `--format jsonl` 或把標準錯誤導向檔案也一樣；ACP 和 WebSocket 伺服器則會把同一行文字寫進記錄檔。在外掛重新回應之前，工作階段會在沒有外掛的情況下繼續運作。

## 舊設定移到哪裡

設定版本 32 從 `config.toml` 移除了 `[supervisor]`（包括它的所有子表格）和 `[decision]` 這兩個表格。這些設定現在位於 Besydr 的設定檔中，詳見 [Besydr 的設定頁面](https://besydr.com/docs/configuration)。

Octomind 升級設定時，會把移除的表格原封不動地存到 `besydr-carry/supervisor.toml`，位置在存放 `config.toml` 的資料夾中。Besydr 只會在第一次執行時讀取這個檔案一次，並把對應的設定移入自己的設定檔。同一次升級中，還有兩個值會搬移：

- `supervisor.max_identical_rounds` 變成根層鍵 `max_identical_rounds`。
- `supervisor.enabled = false` 變成 `besydr` 外掛項目中的 `enabled = false`。

像 `-c supervisor.gate.enabled=false` 這樣的命令列覆寫，已經不再對應任何 Octomind 設定。`[decision]` 模型同樣已經移除，`octomind evaluate` 指令也一併移除：Octomind 沒有自己的評估模型，判斷一律由 Besydr 回答。

Octomind 先前學到的經驗，Besydr 會在第一次執行時匯入。

## 另請參閱

- [跨工作階段學習](13-learning.zh-tw.md)
- [防護規則](18-guardrails.zh-tw.md)
- [token 效率](16-token-efficiency.zh-tw.md)
- [設定參考](../reference/03-config-reference.zh-tw.md)