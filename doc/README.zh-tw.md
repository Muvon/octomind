# Octomind 文件：開源 AI 寫程式代理 CLI

Octomind 是終端機裡的開源 AI 寫程式代理和代理執行環境。它是單一 Rust 執行檔，可搭配你選的模型，工具則來自 MCP 伺服器。這些指南說明如何安裝、設定和執行它，以及如何參與它的 Rust 程式碼開發。先從終端機工作階段開始，再看自動化、整合和開發的指南。

## 從這裡開始

安裝執行檔並登入你的 Octomind 帳號。預設設定會從 Octomind hub 取得模型：

```bash
curl -fsSL https://octomind.run/install.sh | bash
octomind login
octomind
```

`octomind login` 會請你在瀏覽器和 CLI 中確認代碼，然後把 hub 金鑰存在 Octomind 自己的 `config/.env`，你的帳號憑證存在 `config/auth.json`。它不會改變你的模型選擇。新設定以 `assistant` 為預設代理、`octohub:auto` 為模型名稱。完整設定見[安裝](usage/01-installation.zh-tw.md)和[快速入門](usage/02-quickstart.zh-tw.md)。

## 設定

新增角色或工具之前，先看一下你的設定並檢查有沒有錯誤：

```bash
octomind config --show
octomind config --validate
```

預設設定在 Linux/macOS 上位於 `~/.local/share/octomind/config/`，Windows 上位於 `%LOCALAPPDATA%/octomind/config/`。設定 `OCTOMIND_DATA_DIR` 可以把 Octomind 的所有資料放到另一個資料夾：

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind config --show
```

檔案合併和覆寫見[設定](usage/03-configuration.zh-tw.md)，要自行提供供應商憑證見 [AI 供應商](usage/04-providers.zh-tw.md#使用你自己的金鑰)。

## 操作

建立或續接具名的互動工作階段：

```bash
octomind run --name project-review
# After exiting, continue the same session:
octomind run --resume project-review
```

在工作階段內列出指令，看看哪些工具正在啟用：

```text
/help
/mcp
/exit
```

自動化時，把提示詞透過 stdin 傳入，並選擇 `plain` 或 `jsonl` 輸出：

```bash
printf '%s\n' 'Summarize the responsibilities of an MCP server in three sentences.' | octomind run --format plain
```

`octomind run` 的參數是要啟動的代理，所以訊息要透過 stdin 傳入。常駐工作者見 [常駐程式與掛鉤](integration/03-daemon-and-hooks.zh-tw.md)，多步驟執行見[工作流程](usage/09-workflows.zh-tw.md)。

## 使用指南

| 文件 | 說明 |
|----------|-------------|
| [安裝](usage/01-installation.zh-tw.md) | 建議設定、其他安裝方式和 shell 自動完成 |
| [快速入門](usage/02-quickstart.zh-tw.md) | 首次工作階段、常用指令和非互動使用 |
| [設定](usage/03-configuration.zh-tw.md) | 設定位置、合併、模型、角色和 MCP 伺服器 |
| [供應商](usage/04-providers.zh-tw.md) | Octomind hub、供應商憑證、模型選擇和本機 CLI 後端 |
| [工作階段](usage/05-sessions.zh-tw.md) | 互動工作階段、持久化和多模態輸入 |
| [角色](usage/06-roles.zh-tw.md) | 角色、提示詞、權限和工具存取 |
| [MCP 工具](usage/07-mcp-tools.zh-tw.md) | 內建工具和執行期工具管理 |
| [壓縮](usage/08-compression.zh-tw.md) | 自動脈絡壓縮 |
| [工作流程](usage/09-workflows.zh-tw.md) | 多步驟 AI 處理流程 |
| [指令與代理](usage/10-commands-and-layers.zh-tw.md) | 自訂指令、代理和提示詞 |
| [結構化輸出](usage/11-structured-output.zh-tw.md) | 自動化用的 JSON Schema 輸出 |
| [編輯器整合](usage/12-editor-integration.zh-tw.md) | Neovim、Zed 和 JetBrains 設定 |
| [學習](usage/13-learning.zh-tw.md) | 由 Besydr 外掛提供的過往工作階段經驗 |
| [Besydr 外掛](usage/14-supervisor.zh-tw.md) | 由 Besydr 外掛提供的完成檢查、計畫和縮短後的工具結果 |
| [技能](usage/15-skills.zh-tw.md) | 自動啟用的技能和驗證器 |
| [Token 效率](usage/16-token-efficiency.zh-tw.md) | Octomind 如何讓脈絡保持精簡，以及你能調整什麼 |
| [本機工具](usage/17-local-tools.zh-tw.md) | 以 MCP 工具公開的專案本機腳本 |
| [防護規則](usage/18-guardrails.zh-tw.md) | 阻擋工具呼叫的專案規則，以及檢查結果的腳本 |

## 整合指南

| 文件 | 說明 |
|----------|-------------|
| [WebSocket 伺服器](integration/01-websocket-server.zh-tw.md) | 透過 WebSocket 的遠端工作階段 |
| [ACP 協定](integration/02-acp-protocol.zh-tw.md) | Agent Client Protocol 整合 |
| [常駐程式與掛鉤](integration/03-daemon-and-hooks.zh-tw.md) | 長時間工作階段和 webhook 監聽器 |
| [Tap 系統](integration/04-tap-system.zh-tw.md) | 代理、技能、能力和工作流程登錄庫 |
| [外掛](integration/05-plugins.zh-tw.md) | 撰寫外掛的參考：事件、效果和設定 |
| [外部引擎](integration/06-outside-engines.zh-tw.md) | 一個用戶端同時支援 Claude Code、Codex、Antigravity、OpenCode 和 Pi |
| [使用 Octomind 登入](integration/07-login-with-octomind.zh-tw.md) | 讓使用者用 Octomind 帳戶登入你的網站 |

## 使用案例

| 文件 | 說明 |
|----------|-------------|
| [CI/CD 程式碼審查](use-cases/01-ci-cd-code-review.zh-tw.md) | 以結構化輸出做自動審查 |
| [事件驅動代理](use-cases/02-event-driven-agent.zh-tw.md) | 由 webhook 驅動的常駐程式工作階段 |
| [自訂工作流程](use-cases/03-custom-development-workflow.zh-tw.md) | 多階段開發流程 |
| [網頁儀表板](use-cases/04-web-dashboard-integration.zh-tw.md) | 透過 WebSocket 嵌入工作階段 |
| [多代理委派](use-cases/05-multi-agent-delegation.zh-tw.md) | 把工作委派給專門代理 |
| [動態 MCP 伺服器](use-cases/06-dynamic-mcp-servers.zh-tw.md) | 執行期的工具伺服器設定 |
| [排程任務](use-cases/07-scheduled-tasks.zh-tw.md) | 定時訊息和週期性工作 |
| [長時間開發](use-cases/08-long-running-development.zh-tw.md) | 具名工作階段和續接流程 |
| [自訂掛鉤](use-cases/09-custom-hooks.zh-tw.md) | 以腳本支撐的 webhook 整合 |
| [安全代理：沙箱與防護規則](use-cases/10-safe-agent-sandbox-and-guardrails.zh-tw.md) | 封鎖破壞性指令並驗證代理的工作 |
| [可預測的 AI 花費](use-cases/11-keep-ai-spend-predictable.zh-tw.md) | 花費檢查點、按角色的模型和用量報告 |
| [讓「完成」真的完成](use-cases/12-make-done-mean-done.zh-tw.md) | 完成檢查、計畫檢查和測試驗證器 |
| [以技能傳達專案慣例](use-cases/13-teach-project-conventions-with-skills.zh-tw.md) | 自動啟用的技能和慣例驗證器 |
| [從過往工作階段學習](use-cases/14-learn-from-past-sessions.zh-tw.md) | 把修正帶到下一個工作階段 |
| [把專案腳本變成工具](use-cases/15-expose-project-scripts-as-tools.zh-tw.md) | 讓代理透過本機工具跑你的檢查 |
| [打造並分享代理](use-cases/16-build-and-share-an-agent.zh-tw.md) | 建立、發布並安裝 tap 代理 |
| [理解程式碼庫](use-cases/17-understand-an-unfamiliar-codebase.zh-tw.md) | 以原始碼為依據上手陌生儲存庫 |
| [私有程式碼、本機模型](use-cases/18-private-code-with-local-models.zh-tw.md) | 私有角色導向 Ollama，其他導向雲端 |
| [以分支取得第二意見](use-cases/19-compare-models-with-parallel-fanout.zh-tw.md) | 平行分支和評判步驟 |
| [用動態分支做研究](use-cases/20-research-a-topic-with-dynamic-fanout.zh-tw.md) | 由規劃器驅動的平行調查 |
| [實作、審查、修正迴圈](use-cases/21-implement-review-fix-loop.zh-tw.md) | 有上限的圖狀流程直到審查通過 |
| [從 Git 歷史產生版本說明](use-cases/22-release-notes-from-git-history.zh-tw.md) | 純文字草稿和經 schema 驗證的發行資料 |

## 開發指南

| 文件 | 說明 |
|----------|-------------|
| [從原始碼建置](dev/01-building-from-source.zh-tw.md) | Rust 設定和開發建置 |
| [架構](dev/02-architecture.zh-tw.md) | 原始碼模組和內部流程 |
| [MCP 伺服器開發](dev/03-mcp-server-development.zh-tw.md) | 為 Octomind 打造 MCP 伺服器 |
| [學習基準測試](dev/05-learning-benchmark.zh-tw.md) | 由 Besydr 負責學習之後，學習基準測試去了哪裡 |
| [新增引擎](dev/06-adding-an-engine.zh-tw.md) | 接上另一個可以執行工作階段的程式開發工具 |

## 常見問題

若預設安裝後 shell 找不到執行檔，把安裝目錄加入目前 shell 的路徑：

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

若登入無法開啟本機瀏覽器，改印出網址：

```bash
octomind login --no-browser
```

若管線指令卡住，確認產生端有關閉 stdin；Octomind 要讀完整個提示詞才開始。設定和憑證錯誤請先執行上面的 `octomind config --validate`，再看下面的指南。

## 疑難排解與參考

| 文件 | 說明 |
|----------|-------------|
| [常見問題](troubleshooting/01-common-issues.zh-tw.md) | 安裝、設定、供應商和工作階段問題 |
| [遷移指南](troubleshooting/02-migration-guide.zh-tw.md) | 升級舊版設定 |
| [CLI 參考](reference/01-cli-reference.zh-tw.md) | CLI 子指令和旗標 |
| [工作階段指令](reference/02-session-commands.zh-tw.md) | 互動式斜線指令 |
| [設定參考](reference/03-config-reference.zh-tw.md) | 設定欄位和預設值 |
| [環境變數](reference/04-environment-variables.zh-tw.md) | 憑證、覆寫和執行期變數 |

## 另請參閱

- [架構](dev/02-architecture.zh-tw.md)
- [CLI 參考](reference/01-cli-reference.zh-tw.md)
- [常見問題](troubleshooting/01-common-issues.zh-tw.md)
- [GitHub 儲存庫](https://github.com/muvon/octomind)
- [Issues](https://github.com/muvon/octomind/issues)
- [Discussions](https://github.com/muvon/octomind/discussions)
- [供應商函式庫](https://github.com/muvon/octolib)
- [OctoHub 閘道](https://github.com/Muvon/octohub)
