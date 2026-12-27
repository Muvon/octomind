<div align="center">
  <a href="https://octomind.run">
    <img src="assets/logo.svg" width="560" alt="Octomind：開源寫程式代理框架" />
  </a>

  <h3>終端機裡的開源寫程式代理，模型由你選擇。</h3>

  [![CI](https://github.com/Muvon/octomind/actions/workflows/ci.yml/badge.svg)](https://github.com/Muvon/octomind/actions/workflows/ci.yml)
  [![Crates.io](https://img.shields.io/crates/v/octomind?style=flat-square&color=7c3aed)](https://crates.io/crates/octomind)
  [![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmuvon%2Foctomind%2Fbadges%2Fcoverage.json&style=flat-square)](https://github.com/muvon/octomind/actions/workflows/ci.yml)
  [![License](https://img.shields.io/badge/license-Apache%202.0-7c3aed?style=flat-square)](LICENSE)
  [![Stars](https://img.shields.io/github/stars/muvon/octomind?style=flat-square&color=7c3aed)](https://github.com/muvon/octomind/stargazers)

  [官網](https://octomind.run) · [文件](https://octomind.run/docs/) · [Tap 儲存庫](https://github.com/muvon/octomind-tap) · [基準測試](#基準測試) · [Issues](https://github.com/muvon/octomind/issues)

  <a href="README.md">English</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.pt-br.md">Português (Brasil)</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.zh-cn.md">简体中文</a> |
  <a href="README.zh-tw.md">繁體中文</a>
</div>

---

Octomind 能讀取並修改你的程式碼、執行指令、搜尋你的儲存庫。它支援 OpenAI、Anthropic、OpenRouter、DeepSeek、Ollama 等供應商。它不會要求你逐一核准工具呼叫：你把它不可以做的事寫成檔案裡的[規則](#護欄以程式碼定義策略)，同一個代理就能在無人看管的 CI 中執行。預設沒有這個檔案，它可以使用角色允許的所有工具。

在 macOS（Apple Silicon）或 Linux 上安裝，然後在你的專案裡啟動。第一次執行時它會詢問要使用哪個模型供應商。[Windows、Homebrew 與其他方式](#安裝)。

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
cd ~/your/project
octomind run developer
```

與 Codex CLI 使用同一個模型時，Octomind 在 gpt-6.1-sol 上每解出一項任務少用約三分之一的 token，在 gpt-6.2-astra 上少用一半。與微軟的單工具代理 [Freehand](https://github.com/microsoft/FreeHand) 在 gpt-6.3-astra 上比較，它解出的單次任務一樣多，每解出一項所用的 token 也差不多：

<p align="center">
  <a href="https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gold--13-one-shots--2-long-run-sequences">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/bench-tokens-dark.svg">
      <img src="assets/bench-tokens-light.svg" width="100%" alt="Octomind 與 Codex CLI、Freehand、Pi 在同一模型上的比較，octobench GOLD 測試集，每個客戶端 5 輪。gpt-6.1-sol：兩者的單次任務執行都在 65 次中解出 38 次，每解出一項的 token 為 Codex CLI 3.4M、Octomind 2.2M，每解出一項的成本為 $0.59 與 $0.45。gpt-6.2-astra：Codex CLI 在 65 次中解出 56 次，Octomind 53 次，每解出一項的 token 為 3.0M 與 1.5M，每解出一項的成本為 $1.85 與 $1.15。gpt-6.3-astra：Freehand 和 Octomind 都在 65 次中解出 54 次，兩者每解出一項的 token 都是 1.7M，每解出一項的成本為 Freehand $1.45、Octomind $1.37。gpt-6.3-astra 上另一組：Pi 在 65 次中解出 56 次，Codex CLI 53 次，每解出一項的 token 為 3.1M 與 2.9M，每解出一項的成本為 $1.88 與 $1.81">
    </picture>
  </a>
</p>

單次任務的解出率在 gpt-6.1-sol 上相同，在 gpt-6.3-astra 上與 Freehand 相同，在 gpt-6.2-astra 上沒有明顯差異（65 次中 Codex CLI 56 次，Octomind 53 次）。Pi 和 Codex CLI 以單獨一組執行 gpt-6.3-astra，在 65 次中分別解出 56 次和 53 次。[具體數字與每輪紀錄](#同一模型上的-octomind-對比-codex-clifreehand-與-pi)。

<p align="center">
  <a href="examples/fix-a-bug">
    <img src="examples/fix-a-bug/demo.gif" width="720" alt="Octomind 修好巢狀範圍的 bug，通過全部七個測試，而且沒有改動測試檔">
  </a>
</p>

[錄製的修 bug 示範](examples/fix-a-bug)：兩個失敗的測試、代理的修正，以及一次獨立的測試重跑。

Octomind 以 Apache 2.0 授權開源。預設安裝還會下載 [Besydr](#besydr)，一個免費、閉源的外掛，負責規劃工作、檢查結果並從中學習。改一行設定即可關閉。

## 運作方式

這張圖跟著一個回合走一遍，從你的訊息到回答：模型能看到什麼、它怎麼執行工具、回合何時可以結束，以及下一個工作階段會記得什麼。左邊的 Octomind 執行這個迴圈。右邊的 [Besydr](https://besydr.com) 會在其中五個節點被呼叫。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-it-works-dark.svg">
  <img src="assets/how-it-works-light.svg" width="100%" alt="兩條泳道。Octomind（開源）執行代理迴圈：提示詞、組裝脈絡（AGENTS.md 和技能、壓縮）、模型、工具迴圈（guard、MCP 工具、hook、重複時停止）、回合結束、validator、回覆。Besydr（閉源，隨 Octomind 免費，besydr.com）回應該迴圈中的五類事件：每次收到提示詞時加入符合的經驗和常設規則；呼叫工具前可能拒絕某次呼叫；呼叫工具後壓縮過大的結果並加上迴圈提示；模型表示完成時執行完成檢查；在 /done 或離開時提煉經驗，供之後的工作階段取用">
</picture>

- **模型看到的內容**依每則使用者訊息組裝一次，而不是每輪工具呼叫都組裝：`AGENTS.md`、規則符合目前提示詞的技能（標準 `SKILL.md` 資料夾），以及這些技能需要的工具包（依需要啟動各自的 MCP 伺服器）。Besydr 再加入少量符合的過往經驗和你的常設規則。[技能](doc/usage/15-skills.zh-tw.md) · [學習](doc/usage/13-learning.zh-tw.md)
- **壓縮**在對話變長時，用摘要取代較早的回合。原始訊息保存在工作階段的封存中，摘要會註明每一部分來自封存的哪個區塊。代理可以用 `recall` 工具把任一區塊一字不差地取回。取回的內容是一般的工具結果，所以之前的訊息不會變動，提示詞快取保持有效。[壓縮](doc/usage/08-compression.zh-tw.md)
- **Guard、hook、validator** 是寫在 `.agents/guardrails.toml` 裡的規則，以及它們呼叫的腳本。是否套用不由任何模型決定，而且它們在 Besydr 的檢查之前執行。[護欄](doc/usage/18-guardrails.zh-tw.md)
- **重複的工具呼叫輪次**：當完全相同的輪次連續出現 `max_identical_rounds` 次（預設 10）後，回合會結束並顯示提示。這是 Octomind 自己做的，有沒有 Besydr 都一樣。

### Besydr

[Besydr](https://besydr.com) 負責規劃工作、檢查結果並從中學習。它是一個獨立的閉源程式，目前隨 Octomind 免費提供。Octomind 本身是開源的（Apache 2.0），執行代理迴圈、工具和護欄。

Octomind 以外掛方式執行 Besydr。在迴圈的固定節點上，Octomind 向它送出事件、等待回應並照做：

| 時機 | Besydr 做什麼 |
|---|---|
| 每次收到提示詞 | 把少量符合的過往經驗和你的常設規則加進模型看到的內容 |
| 呼叫工具之前 | 檢查這一輪呼叫，只有確認有衝突時才拒絕某次呼叫 |
| 呼叫工具之後 | 把過大的結果裁成任務需要的行，並在輪次重複或沒有新資訊時加上提示 |
| 模型表示已經完成 | 依照從你的請求建立的清單檢查工作；有缺口就讓代理回去繼續做 |
| `/done` 或工作階段結束 | 用你自己的話從工作階段中提煉經驗；之後的工作階段會取用符合的項目 |

`/plan` 顯示的計畫也由 Besydr 建立與推進。新設定會列出 Besydr，Octomind 在第一次使用時下載它；之後由一個 Besydr 伺服器服務你所有的工作階段。在它的設定項目上設 `enabled = false`，就能執行不帶它的單純代理迴圈。[Octomind 如何執行 Besydr](doc/usage/14-supervisor.zh-tw.md) · [外掛協定](doc/integration/05-plugins.zh-tw.md) · [學習](doc/usage/13-learning.zh-tw.md) · [Besydr 文件](https://besydr.com/docs)

## 為什麼選 Octomind？

Octomind 是為長時間任務和無人看管的執行而打造的：

- **用檔案裡的規則取代核准提示。** [護欄](doc/usage/18-guardrails.zh-tw.md)是 TOML 規則和腳本：guard 在工具呼叫前執行，hook 在取得結果後執行，validator 在回合結束後執行。不需要任何人點選，所以在 CI、常駐程式和排程執行中一樣有效。
- **公開的基準測試。** 任務、每輪紀錄和重現指南都可以從[基準測試](#基準測試)一節找到。
- **現成的代理。** `octomind run developer` 從 [tap](doc/integration/04-tap-system.zh-tw.md) 拉取打包好的代理（提示詞、模型、MCP 伺服器、工具權限）。一個代理就是一個檔案 `agents/<name>/default.toml`，它的專長是技能，在你的請求符合時載入；私有 tap 可以加入 `acme:reviewer` 這類變體。用一個儲存庫就能發布你自己的。
- **長工作階段。** [壓縮](doc/usage/08-compression.zh-tw.md)會縮短長對話中較舊的部分，保留任務和你最近的幾則訊息。
- **邊工作邊認識專案。** 透過 [Besydr](https://besydr.com)，你提出的糾正和規則會變成經驗，引用你的原話，限定在對應的專案和角色內，並在之後的工作階段中再次出現。[學習](doc/usage/13-learning.zh-tw.md)
- **任何模型，任何預算。** 使用 Octomind hub 或你自己的金鑰（OpenRouter、Anthropic、OpenAI、DeepSeek、Ollama 等），按角色選模型，並限制每個請求和每個工作階段的花費。達到工作階段上限時，終端機工作階段會詢問 y/N；達到請求上限時，它會停止該請求。非互動執行在任一上限時都以結束代碼 75 停止。
- **純 TOML 設定。** 模型、工具、角色、護欄和預算都在 TOML 檔案中設定，不用寫程式。

```bash
# 互動模式
octomind run developer

# 非互動模式：CI、腳本、自動化
echo "Explain the auth module" | octomind run developer --format plain

# 常駐程式：讓它持續執行，從另一個終端機跟它對話
echo "watch the build" | octomind run --name watcher --daemon --format jsonl
octomind send --name watcher "run the test suite"
```

## 快速開始

**1. 安裝**（macOS、Linux）：

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
```

在 Windows 上，於 PowerShell 中：

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

在 macOS 上也可以用 Homebrew 安裝：

```bash
brew install muvon/tap/octomind
```

**2. 選擇模型來源。** 在終端機啟動一次 octomind：

```bash
octomind
```

第一次互動執行在寫入設定之前，會詢問要從哪裡取得模型：

- **Octomind hub**（建議）：在瀏覽器登入一次，`auto` 為每項工作挑選模型，用你購買的額度付費。
- **你自己的供應商**：OpenRouter、OpenAI、Anthropic、DeepSeek、Ollama Cloud，以及 octomind 支援的所有其他供應商。Octomind 以隱藏輸入的方式詢問金鑰，存到它自己的 `.env`（只有你能讀），並列出該供應商的模型供你挑選。可以用一個模型同時負責主代理和壓縮，也可以分開選。
- **在這台電腦上**：對你執行的任何模型伺服器選 `local`。它不需要金鑰，並列出該伺服器上的模型。預設位址是 `localhost:11434`，也就是 Ollama 使用的位址；其他伺服器請設定 `LOCAL_API_URL`。Besydr 有自己的模型設定。
- **略過**：保留出廠預設值（`octohub:auto`）。

之後執行 `octomind configure` 即可更改。腳本、管線輸入和帶 `--format` 的執行永遠不會看到這個畫面；它們使用預設設定。

**3. 在你的專案中執行代理**：

```bash
cd ~/your/project
octomind run developer
```

現在你已進入與 `developer` 代理的工作階段。它會自己讀程式碼、執行指令。介面是帶 Markdown 排版的一般命令列提示字元：沒有要學的 TUI，因此在 SSH、`tmux` 和 CI 紀錄中都能用。第一次執行某個代理時，它可能會安裝所需工具並向你索取憑證。

> `developer` 來自預設 tap [`muvon/tap`](https://github.com/muvon/octomind-tap)，而不是你的本機設定。直接執行 `octomind run` 會啟動設定中的 `default`，也就是全域助理 `assistant`。如果你設定中的某個角色與 tap 代理同名，該角色優先於 tap 代理。

## 基準測試

測量使用 [octobench](https://github.com/Muvon/octobench)，一套用開源專案已合併的 pull request 建立的基準測試。每個代理在修正前的儲存庫中工作；由合併的修正中保留下來的測試決定通過與否。這些是已公布的結果，並非對目前這份程式碼簽出的測量。

### 同一模型上的 Octomind 對比 Codex CLI、Freehand 與 Pi

octobench 的 GOLD 測試集包含 13 個單次任務和兩段 15 回合、超出模型脈絡視窗的序列。針對每個模型，Octomind 和另一個客戶端在 2026 年 11 月 8 日至 12 月 23 日之間，以相同的推理強度和脈絡視窗把整套測試各跑五次。隨後，Pi 和 Codex CLI 作為第二組，於 12 月 23 日至 27 日在 gpt-6.3-astra 上同樣各跑五次。一次「解出」指通過一個單次任務或通過一個序列回合。

| 模型 | 客戶端 | 解出的單次任務執行 | 通過的序列回合 | 每解出一項的 token | 每解出一項的成本 |
|---|---|---|---|---|---|
| gpt-6.1-sol | Codex CLI | 38/65 | 140/140 | 3.4M | $0.59 |
| | Octomind | 38/65 | 140/140 | 2.2M | $0.45 |
| gpt-6.2-astra | Codex CLI | 56/65 | 136/140 | 3.0M | $1.85 |
| | Octomind | 53/65 | 134/140 | 1.5M | $1.15 |
| gpt-6.3-astra | Freehand | 54/65 | 140/140 | 1.7M | $1.45 |
| | Octomind | 54/65 | 137/140 | 1.7M | $1.37 |
| gpt-6.3-astra，第二組 | Pi | 56/65 | 140/140 | 3.1M | $1.88 |
| | Codex CLI | 53/65 | 140/140 | 2.9M | $1.81 |

- **解出數相同，token 比 Codex CLI 少。** 在 gpt-6.1-sol 上，兩個客戶端都在 65 次單次任務執行中解出 38 次，並通過全部 140 個計分序列回合。一輪中 Octomind 用了 76.6M token，Codex CLI 用了 122.4M。
- **gpt-6.2-astra 上的解出數差距並非明顯差異。** Codex CLI 解出 56 次單次任務執行，Octomind 53 次；octobench 的配對檢定得出 p=0.45。一輪中 Octomind 用了 54.5M token，Codex CLI 用了 114.8M。
- **在 gpt-6.3-astra 上與 Freehand 接近。** 兩者都在 65 次單次任務執行中解出 54 次。一輪的成本 Octomind 為 $52.47，Freehand 為 $56.05：token 總量接近，但 Freehand 有更多 token 按輸入全價計費，輸出也更多（[成本為何不同](https://octomind.run/blog/octomind-vs-freehand)）。Octomind 漏掉三個序列回合，Freehand 一個也沒漏；這三次失誤都出在原始提示詞沒有提到的檢查上（[協定修訂](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/PROTOCOL.md#amendments)）。
- **最長的序列上 Octomind 用的 token 較少，其他多數項目上 Freehand 較少。** DuckDB 序列的 token 中位數 Octomind 為 16.3M，Freehand 為 29.9M。在 ESLint 序列（2.4M 對 5.6M）和 13 個單次任務中的 12 個上，Freehand 用的 token 較少。在兩者都解出的工作上逐項比較，Freehand 也較便宜（相對成本指數 0.82 對 1.09），它的各輪所花的代理時間也較短（2.8 小時對 3.6 小時）。
- **Pi 和 Codex CLI 以單獨一組執行 gpt-6.3-astra。** 65 次單次任務執行中，[Pi](https://www.npmjs.com/package/@earendil-works/pi-coding-agent) 解出 56 次，Codex CLI 53 次，並非明顯差異；兩者都通過全部 140 個計分序列回合。一輪中 Pi 用了 120.9M token，Codex CLI 用了 110.8M，幾乎全是快取讀取；代理時間分別為 4.3 小時和 3.1 小時。第一組的一輪中，Octomind 用了 63.2M token，Freehand 用了 64.8M。兩組的執行日期不同，其中一條 ESLint 提示詞的措辭也不同（[協定修訂](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/PROTOCOL.md#amendments)），因此跨組的數字只反映量級，不是受控比較。
- **每一輪都公開。** 計分卡：[gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gpt-61-sol) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gpt-62-astra) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/BENCHMARK.md#gpt-63-astra)。每輪紀錄：Codex CLI [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/codex-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/codex-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/docs/gold/results/codex-gpt-6.3-astra.md)，Freehand [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/freehand-gpt-6.3-astra.md)，Pi [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/docs/gold/results/pi-gpt-6.3-astra.md)，Octomind [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.3-astra.md)。測試集如何挑選：[GOLD.md](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/GOLD.md)。

### 四個代理跑 25 個任務

2026 年 7 月 30 日的執行：**從已合併的 pull request 收集的 25 個任務**，涵蓋 Python、PHP、Rust、C++ 和 JavaScript，四個代理。Claude Code、Codex 和 opencode 執行時沒有調校。Octomind 使用針對 glm-5.2 調整過的設定，所用版本還多了一項檢查：代理太早停下時，會讓它回去繼續做。

| | 解出數 | 評審總分 / 2500 | 成本 | 實際耗時 |
|---|---|---|---|---|
| **octomind + glm-5.2** | **24/25** | **2264** | $63.43 | 3.6h |
| claude code + claude-opus-5 | 23/25 | 2262 | $81.79 | 6.7h |
| codex + gpt-5.6-sol | 21/25 | 2127 | $14.86 | 1.0h |
| opencode + glm-5.2 | 19/25 | 2093 | $129.54 | 3.3h |

- **框架很重要。** opencode 使用相同的模型和端點；octomind 解出 24 個對 19 個，成本約為一半。這裡比較的是整個框架（包含 octomind 調整過的設定），而不是個別功能。
- **glm-5.2 沒有提示詞快取。** 它付的是完整的輸入價格，而 Opus 約 97% 的脈絡重讀以快取價計費。octomind 在解出數、成本和實際耗時上仍然勝過 claude code。codex 更便宜也更快，但解出的任務較少。
- **可重現。** 逐案例表格、產出物和重現指南：[BENCHMARK.md](https://github.com/Muvon/octobench/blob/8aa39684ff6103782aacb1bd79ea98e96e50d6cf/BENCHMARK.md)。背景：[部落格文章](https://octomind.run/blog/coding-agent-benchmark-real-prs)。

## 護欄：以程式碼定義策略

在你的儲存庫放一個 `.agents/guardrails.toml`，Octomind 就會把其中的規則套用到你在那裡啟動的每個工作階段。沒有要編譯的程式碼，也沒有要安裝的外掛。

```toml
# 呼叫前拒絕：在一類呼叫執行前擋下
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"
message = "rm -rf blocked."

# 條件規則：只有當代理在本工作階段執行過 git status 後才觸發
[[guard]]
match   = "shell(command=git push)"
when    = ["+shell(command=git status)"]
message = "Review changes before pushing."
```

| 層 | 何時執行 | 做什麼 |
|---|---|---|
| **Guards** | 工具呼叫之前 | 依能力（工具的種類，例如 `shell`）、參數（正規表示式）和工作階段中已執行過的內容阻擋呼叫。代理收到的是你的訊息，而不是結果。 |
| **Hooks** | 工具回傳結果之後 | 執行你的腳本。如果以非零結束，代理會收到它的 stdout 訊息，可以在同一回合修正 lint 或格式錯誤。 |
| **Validators** | 回合結束之後 | 代理結束時執行你的腳本。如果以非零結束，代理會收到它的 stdout 並開始另一個回合，因此不需要有人手動核准變更。 |

如果你熟悉 Claude Code 的 hook：guard 是用 TOML 宣告的 `PreToolUse` 拒絕，hook 是 `PostToolUse`，validator 是 `Stop`。常見情況不需要寫腳本。

Hook 和 validator 的腳本範例：[護欄指南](doc/usage/18-guardrails.zh-tw.md)。

## 一個框架，五種使用方式

你的角色、工具和護欄在這五種方式中的運作都相同。

| 使用方式 | 用途 | 文件 |
|---|---|---|
| 互動式 CLI | 日常工作，任何領域 | [工作階段](doc/usage/05-sessions.zh-tw.md) |
| 非互動（`--format plain` / `jsonl`） | CI、腳本、排程工作 | [CLI 參考](doc/reference/01-cli-reference.zh-tw.md) |
| 常駐程式 + `send` | 背景代理、持續監控 | [常駐程式與 hook](doc/integration/03-daemon-and-hooks.zh-tw.md) |
| WebSocket（`octomind server`） | IDE 外掛、儀表板、整合 | [WebSocket 伺服器](doc/integration/01-websocket-server.zh-tw.md) |
| ACP（`octomind acp`） | 在 Zed、JetBrains、VS Code、Neovim 或任何 ACP 編輯器中使用代理 | [ACP 協定](doc/integration/02-acp-protocol.zh-tw.md) |

需要機器可讀的結果？傳入 `--schema schema.json`，把最終回覆限制為符合某個 JSON Schema（需要模型支援結構化輸出）。參見[結構化輸出](doc/usage/11-structured-output.zh-tw.md)。

## 功能

| 功能 | 你能得到什麼 | 進一步了解 |
|---|---|---|
| **代理與 tap** | 打包好的代理，附模型、提示詞、MCP 伺服器和權限；第一次使用時安裝其工具相依套件 | [Tap 系統](doc/integration/04-tap-system.zh-tw.md) |
| **角色** | 按角色設定模型、系統提示詞和工具 | [角色](doc/usage/06-roles.zh-tw.md) |
| **工作流程** | 多步驟管線，每一步有自己的模型和工具組 | [工作流程](doc/usage/09-workflows.zh-tw.md) |
| **MCP 客戶端** | 支援 OAuth 的 stdio 和 Streamable HTTP 伺服器；可在工作階段中途啟用或停用 | [MCP 工具](doc/usage/07-mcp-tools.zh-tw.md) |
| **Agent Skills** | 標準 `SKILL.md` 技能，依序來自工作階段的 tap 命名空間、專案的 `.agents/skills/` 和 `~/.agents/skills/`。依需要啟用，因此脈絡保持精簡 | [技能](doc/usage/15-skills.zh-tw.md) |
| **專案本機工具** | `.agents/tools/` 中的可執行腳本自動註冊為工具 | [本機工具](doc/usage/17-local-tools.zh-tw.md) |
| **外掛與 `AGENTS.md`** | 來自 tap、`.agents/plugins/` 或 `~/.config/agents/plugins/` 的 Agent Plugins（`plugin.json` + 技能 + `mcp.json`）；專案的 `AGENTS.md` 在工作階段開始時載入 | [設定](doc/usage/03-configuration.zh-tw.md) |
| **Besydr** | 規劃工作、檢查是否完成、縮短過長的工具輸出，並按專案和角色保存經驗。它是一個獨立的閉源程式，目前隨 Octomind 免費，由 Octomind 以外掛方式執行；`enabled = false` 可將它關閉 | [besydr.com](https://besydr.com)、[Octomind 如何執行它](doc/usage/14-supervisor.zh-tw.md)、[學習](doc/usage/13-learning.zh-tw.md) |
| **沙箱** | `--sandbox` 阻擋工作目錄以外的寫入，但 `~/.local/share` 和暫存資料夾等少數路徑除外。它使用 Landlock（Linux）或 Seatbelt（macOS），所有 shell、MCP 伺服器和子代理都繼承此限制 | [設定參考](doc/reference/03-config-reference.zh-tw.md) |
| **Token 效率** | 以提示詞快取價格計算的成本，以及在預期省下的多於花費時才執行的壓縮 | [Token 效率](doc/usage/16-token-efficiency.zh-tw.md) |

### 代理

```bash
octomind run developer            # 工程工作
octomind run doctor               # 健康問題
octomind run lawyer               # 法律問題；各司法管轄區的程序是技能
OCTOMIND_SKILLS=doctor-blood-tests octomind run doctor   # 預先載入一個專長技能
octomind run developer --readonly # 只有標記為唯讀的工具可以執行
```

執行代理時，會從 tap 儲存庫取得它的清單、安裝需要的執行檔、解析憑證、啟動對應的 MCP 伺服器，然後開啟工作階段。

建立並註冊你自己的：

```bash
octomind tap init yourteam/my-tap   # 產生骨架、驗證、git 初始化並在本機註冊
octomind tap yourteam/my-tap        # 發布到 GitHub 後，在另一台機器上執行
```

`octomind-` 前綴會自動加上：`yourteam/my-tap` 對應到儲存庫
`yourteam/octomind-my-tap`。

## 安裝

| 方式 | 指令 |
|---|---|
| **安裝腳本**（建議） | `curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh \| bash` |
| **安裝腳本**（Windows PowerShell） | `irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 \| iex` |
| **Homebrew**（macOS） | `brew install muvon/tap/octomind` |
| **Scoop**（Windows） | 先 `scoop bucket add muvon https://github.com/Muvon/scoop-bucket`，再 `scoop install muvon/octomind` |
| **Cargo**（Rust 1.95+） | `cargo install octomind` |
| **Docker** | `docker run --rm ghcr.io/muvon/octomind --help` |
| **從原始碼建置** | `git clone https://github.com/muvon/octomind.git && cd octomind && cargo build --release` |

安裝腳本會偵測你的作業系統和架構（x86_64/aarch64 上的 Linux、Apple Silicon 上的 macOS），並安裝到 `~/.local/bin/`。傳入 `--install-dir <DIR>` 或設定 `OCTOMIND_INSTALL_DIR` 可改變位置。在 Windows（x86_64/aarch64）上，`install.ps1` 安裝到 `%LOCALAPPDATA%\octomind\bin` 並把它加入你的使用者 `PATH`；它同樣遵循 `OCTOMIND_INSTALL_DIR` 和 `OCTOMIND_VERSION`。`install.sh` 在 Git Bash 或 MSYS2 中仍然可用。

**找不到指令？** 把安裝目錄加入你的 `PATH`：

```bash
export PATH="$HOME/.local/bin:$PATH"
```

從原始碼建置需要 `protoc`；各作業系統的先決條件見[從原始碼建置](doc/dev/01-building-from-source.zh-tw.md)。

驗證：

```bash
octomind --version
octomind config      # 產生預設設定
octomind run         # 開始第一個工作階段
```

Shell 自動補全：`octomind completion <bash|zsh|fish|elvish|powershell>`。

### 模型存取

隨時執行 `octomind configure` 可在 hub 和你自己的供應商之間切換。它只改兩個模型名稱（主模型、壓縮模型），保留設定的其餘部分和註解。

**Octomind hub**：在 `octomind configure` 中選 hub，或執行 `octomind login`（你在瀏覽器中確認代碼，類似 `gh auth login`）。兩種方式都會把 hub 金鑰儲存在你的電腦上。預設設定已經使用 `octohub:auto`。[進一步了解](https://octomind.run/hub)。

**自備金鑰**：在 `octomind configure` 中選你的供應商。若要手動設定，請設定該供應商的環境變數（`OPENROUTER_API_KEY`、`OPENAI_API_KEY`、`ANTHROPIC_API_KEY`、`DEEPSEEK_API_KEY` 等），並讓模型設定表指向它。壓縮設定預設也是 `octohub:auto`，所以兩處都要改：

```toml
[model]
name = "anthropic:claude-sonnet-5-5"

[compression.model]
name = "anthropic:claude-haiku-5-5"
```

供應商細節與按角色覆寫：[供應商與模型](doc/usage/04-providers.zh-tw.md)。

## 設定

設定檔在 macOS 和 Linux 上位於 `~/.local/share/octomind/config/config.toml`，在 Windows 上位於 `%LOCALAPPDATA%/octomind/config/` 之下。設定 `OCTOMIND_DATA_DIR` 可改變資料根目錄。

```bash
octomind config --show       # 檢視目前設定
octomind config --validate   # 驗證設定
```

用 `-c` 為單次執行覆寫任何值：

```bash
octomind run -c max_identical_rounds=0
```

在 Unix 上，請先確認正在執行的程序是 Octomind 0.80.2 或更新版本；較舊版本收到 SIGHUP 時可能直接終止。
接著對正在執行的 `octomind run`、`octomind acp` 或 `octomind server` 送出 `kill -HUP <pid>`，即可
[不重新啟動而重新載入設定](doc/usage/03-configuration.zh-tw.md#重新載入執行中的行程unix)。

完整參考：[設定參考](doc/reference/03-config-reference.zh-tw.md) · [環境變數](doc/reference/04-environment-variables.zh-tw.md)。

### 工作階段指令

| 指令 | 說明 |
|---|---|
| `/help` | 顯示所有指令 |
| `/info` | token 用量與成本 |
| `/model anthropic:claude-sonnet-5-5` | 工作階段中途切換模型 |
| `/role developer` | 切換到已設定的角色或 tap 代理 |
| `/new Review auth` | 開始新的工作階段（標題可省略） |
| `/done` | 強制壓縮脈絡（裝有 Besydr 外掛時，同時開始提煉經驗） |
| `/exit` | 離開工作階段 |

完整清單：[工作階段指令](doc/reference/02-session-commands.zh-tw.md)。

### 遙測

Octomind 會回報匿名使用資料：用了哪些指令、工具和模型，以及耗時、token 數、錯誤類型，還有觸發 panic 時 Octomind 中的原始檔和行號。它從不傳送你的程式碼、提示詞、檔案路徑、工具參數或環境變數值。第一次在終端機執行時會提示一次遙測已開啟，`OCTOMIND_TELEMETRY=log` 則把要傳送的內容印出來而不傳送。以下三種方式任選一種即可關閉：

```bash
export DO_NOT_TRACK=1          # 跨工具的通用標準，優先套用
export OCTOMIND_TELEMETRY=0    # 對此 shell 之後的指令生效
# 或在 config.toml 中設定 `telemetry = false`
```

確切的欄位清單：[遙測](doc/reference/04-environment-variables.zh-tw.md#遙測)。

## 文件

| 從這裡開始 | 深入了解 | 整合 | 參考 |
|---|---|---|---|
| [安裝](doc/usage/01-installation.zh-tw.md) | [角色](doc/usage/06-roles.zh-tw.md) | [WebSocket 伺服器](doc/integration/01-websocket-server.zh-tw.md) | [CLI](doc/reference/01-cli-reference.zh-tw.md) |
| [快速開始](doc/usage/02-quickstart.zh-tw.md) | [工作流程](doc/usage/09-workflows.zh-tw.md) | [ACP 協定](doc/integration/02-acp-protocol.zh-tw.md) | [設定](doc/reference/03-config-reference.zh-tw.md) |
| [設定](doc/usage/03-configuration.zh-tw.md) | [壓縮](doc/usage/08-compression.zh-tw.md) | [常駐程式與 hook](doc/integration/03-daemon-and-hooks.zh-tw.md) | [工作階段指令](doc/reference/02-session-commands.zh-tw.md) |
| [供應商與模型](doc/usage/04-providers.zh-tw.md) | [護欄](doc/usage/18-guardrails.zh-tw.md) | [編輯器整合](doc/usage/12-editor-integration.zh-tw.md) | [環境變數](doc/reference/04-environment-variables.zh-tw.md) |

完整索引：[doc/README.md](doc/README.zh-tw.md) · 線上版：[octomind.run/docs](https://octomind.run/docs/)。

## 參與貢獻

最有幫助的是**代理和技能**。心臟科醫師可以發布 `doctor-medication-info` 技能，稅務律師可以發布 `lawyer-us-law`，安全研究員可以發布 `security-code-review`。只要一個 `SKILL.md` 檔案，所有遇到同類問題的人就能得到一個懂這個領域的代理。

- [如何撰寫 tap 代理](https://github.com/muvon/octomind-tap)
- [待處理的 issue](https://github.com/muvon/octomind/issues)

也歡迎程式碼貢獻。推送之前請設好 hook 並跑一遍檢查：

```bash
pip install pre-commit && pre-commit install
make dev    # 格式檢查、check、在 4 組 feature 上執行 Clippy、除錯版測試
```

提交訊息遵循 [Conventional Commits](https://www.conventionalcommits.org)。完整指南、架構總覽和程式碼慣例：[CONTRIBUTING.md](CONTRIBUTING.md) · 內部實作：[架構](doc/dev/02-architecture.zh-tw.md)。

社群參與遵循我們的[行為準則](CODE_OF_CONDUCT.md)。請依照[安全政策](SECURITY.md)私下回報漏洞。

## 授權

Apache License 2.0，見 [LICENSE](LICENSE)。

---

<div align="center">
  <strong>Octomind</strong> 由 <a href="https://muvon.io">Muvon</a> 出品 · <a href="https://octomind.run">官網</a> · <a href="https://octomind.run/docs/">文件</a>
</div>
