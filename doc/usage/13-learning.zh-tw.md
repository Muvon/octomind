# 跨工作階段學習：讓代理記得過去的修正

跨工作階段學習會把你給代理的修正和規則儲存成經驗，並在之後的請求中，把相關的經驗加入代理的脈絡。Octomind 本身已經不再負責這項功能，現在改由 Besydr 外掛提供。本頁說明如何取得這項功能、如何關閉它，以及原本的設定移到哪裡。

## 功能來源

Besydr 是一個獨立的程式，由 Octomind 以外掛的方式執行。新建立的設定會在根層級的鍵 `plugins` 中列出它；如果電腦上還沒有安裝，Octomind 會在第一次使用時下載。Octomind 如何列出和啟動外掛，以及外掛失敗時會發生什麼事，請見 [Besydr 外掛](14-supervisor.zh-tw.md)。

Besydr 的學習功能預設是開啟的。儲存哪些內容、經驗如何萃取、回想和淘汰，以及如何檢視這些經驗，都在 Besydr 自己的頁面中說明：

- [學習](https://besydr.com/docs/learning)：經驗的種類、適用範圍、儲存、回想、保留期限，以及產生的規則。
- [設定](https://besydr.com/docs/configuration)：`[learning]` 和 `[learning.evolution]` 設定。

## 指令

連接 Besydr 之後，這個外掛會在工作階段中註冊 `/learning` 指令，它的子指令有 `list`、`show`、`delete`、`clear` 和 `evolution`，說明列在上面的 Besydr 頁面中。如果沒有安裝這個外掛，Octomind 就沒有 `/learning` 指令；原本隱藏的 `octomind distill` 指令也已經移除。

經驗的萃取仍然配合你的工作階段進行：當你執行 `/done` 要求 Octomind 壓縮對話時，Octomind 會在移除任何內容之前先通知外掛。

## 關閉學習功能

如果只想關閉學習功能，請在 Besydr 的設定檔中設定 `[learning] enabled = false`。如果要整個關閉 Besydr，請在 `config.toml` 中把它的 `plugins` 項目設為 `enabled = false`，或直接移除該項目。沒有任何外掛時，Octomind 本身不會跨工作階段保留任何內容。

## 原有設定的去向

從設定版本 32 開始，`config.toml` 中不再有 `[supervisor.learning]` 表格。Octomind 升級設定時，會把移除的表格原封不動地存到 `config.toml` 所在資料夾中的 `besydr-carry/supervisor.toml`。Besydr 第一次執行時會讀取這個檔案一次，把對應的設定移到它自己的設定檔中。

Octomind 先前學到的經驗，會由 Besydr 在第一次執行時匯入。此後，這些經驗都存放在 Besydr 的資料目錄中。

## 另請參閱

- [Besydr 外掛](14-supervisor.zh-tw.md)
- [技能](15-skills.zh-tw.md)
- [防護規則](18-guardrails.zh-tw.md)
- [工作階段指令](../reference/02-session-commands.zh-tw.md)
- [設定參考](../reference/03-config-reference.zh-tw.md)