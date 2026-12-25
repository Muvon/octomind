# 外部引擎：一個用戶端同時支援 Claude Code、Codex 等

只要寫一個用戶端，你的應用程式或聊天機器人就能用相同的 JSON 訊息，和六個程式開發工具溝通，從 Claude Code、Codex 到 Octomind
本身。`octomind server` 可以用 Octomind 或 Claude Code、Codex、Antigravity、OpenCode、Pi
執行工作階段，你的用戶端不需要知道其中的差異。

**引擎**是在工作階段中負責思考和做事的程式。**外部引擎**是其中不屬於 Octomind 的五個。本頁是寫給開發用戶端的人。
訊息本身的說明在 [WebSocket 伺服器](01-websocket-server.zh-tw.md#outside-engines)；要接上另一個程式，請閱讀
[新增引擎](../dev/06-adding-an-engine.zh-tw.md)。

## 你的用戶端能得到什麼

```mermaid
flowchart LR
    client["Your app or bot"] <-->|"JSON messages<br/>over WebSocket"| server["octomind server"]
    server --> own["Octomind's own engine"]
    server <--> claude["Claude Code"]
    server <--> codex["Codex"]
    server <--> antigravity["Antigravity"]
    server <--> opencode["OpenCode"]
    server <--> pi["Pi"]
```

不論使用哪個引擎，你的用戶端都可以：

- 傳送訊息，並在回答產生時即時讀取它（`assistant`）、程式的思考內容（`thinking`），以及每一個指令、
  檔案變更或工具呼叫和它的結果（`tool_use`、`tool_result`）；
- 停止一個回合（`cancel`）。**回合**是指從一則訊息到結束它的 `cost` 框架之間的所有內容；
- 把程式提出的問題顯示給使用者，再把回答送回去（`elicitation`、`elicitation_response`）；
- 隨訊息傳送圖片（`attachments`）；
- 使用相同的 `session_id`，之後繼續對話，伺服器重新啟動後也可以；
- 讀取或變更模型和推理強度（`command` 搭配 `model` 或 `effort`）；
- 把你自己的工具提供給程式（見[你自己的工具和指示](#your-own-tools-and-instructions)）。

這個程式是廠商原版，沒有任何修改。它使用自己的模型、自己的工具和自己的檔案。Octomind 啟動它、傳遞訊息，並轉譯它說的內容。

## 安裝

在執行 `octomind server` 的機器上，為同一個使用者安裝你想要的程式。伺服器會在它的 `PATH` 中尋找這些程式，
每次有連線時都重新尋找一次，所以新安裝的程式不需要重新啟動伺服器。

| 引擎 | 安裝方式 | 我們錄製測試時使用的版本 |
|--------|---------|--------------------------------------|
| `claude` | `npm install -g @anthropic-ai/claude-code` | 2.1.358 |
| `codex` | `npm install -g @agentclientprotocol/codex-acp` | 2.18.0 |
| `antigravity` | [Antigravity CLI](https://antigravity.google/docs/cli/acp)，指令名稱為 `agy` | 1.6.4 |
| `opencode` | `npm install -g opencode-ai` | 1.19.6 |
| `pi` | `npm install -g @earendil-works/pi-coding-agent pi-acp` | 1.11.0，搭配 `pi-acp` 0.0.36 |

`codex-acp` 和 `pi-acp` 是轉接器：它們是小程式，讓 Codex 和 Pi 能用另一個程式聽得懂的通訊協定溝通。
`codex-acp` 自帶一份 Codex。如果還想用 `codex` 指令登入，請另外安裝 `@openai/codex`。Pi 在 Windows 上不能當作引擎使用。

## 登入與付費

使用程式的人直接付費給程式的廠商，方式是訂閱方案或 API 金鑰。Octomind 不在這筆帳單上加收任何費用，也看不到帳單內容：
`session_cost` 一律是 `0`。

在該機器的終端機中，以執行伺服器的使用者身分登入一次。之後伺服器的每個工作階段都使用這份登入。
或者把金鑰放進 `octomind server` 的環境變數，然後重新啟動它。

| 引擎 | 在終端機登入 | 環境變數中的金鑰 |
|--------|-----------------------|------------------------|
| `claude` | `claude auth login` | `ANTHROPIC_API_KEY` |
| `codex` | `codex login` | `CODEX_API_KEY` 或 `OPENAI_API_KEY` |
| `antigravity` | `agy login --no-browser` | `GEMINI_API_KEY` |
| `opencode` | `opencode auth login` | 你所用模型供應商的變數 |
| `pi` | `pi auth login <provider>` | 你所用模型供應商的變數 |

Codex 的金鑰在每次啟動時都會傳入，Codex 會把它存進自己的登入檔案。當這個變數消失後，Octomind 會讓 Codex 登出，
但使用者自己做的登入則保留不動。

各家廠商對建構在其程式上的產品訂有規則，發布產品前請先閱讀。以下內容以 2026 年 12 月 25 日為準：

- Anthropic 要求每位終端使用者用自己的金鑰或方案登入，而且你不得代他們支付或轉售 Claude 的用量
  （[Claude Code 法律頁面](https://code.claude.com/docs/en/legal-and-compliance)）。
- OpenAI 表示，透過 Codex app server（`codex-acp` 執行的就是它）登入 "has never been permitted for
  commercial or hosted services"（從未允許用於商業或代管服務）（[Codex app server](https://learn.chatgpt.com/docs/app-server)）。
- Google 允許透過支援的介面執行未經修改的 Antigravity，並禁止多位使用者共用一個人的存取權
  （[Antigravity 條款](https://antigravity.google/terms)）。

## 一個完整的用戶端

這個用戶端需要 Node.js 22 或更新版本，不需要任何套件。它會列出已安裝的引擎、在你指定的引擎上開啟工作階段、
傳送訊息、印出文字和步驟、向你提出程式的問題，並在按下 Ctrl+C 時停止回合。

把它存成 `engine-client.mjs`：

```js
// engine-client.mjs: talk to any coding program that octomind server can run.
import { createInterface } from 'node:readline/promises';

const server = process.env.OCTOMIND_URL ?? 'ws://127.0.0.1:8080';
const [engine, content] = process.argv.slice(2);

// An observer connection learns what is installed without creating a session.
const installed = await new Promise((resolve, reject) => {
  const ws = new WebSocket(server);
  ws.onerror = () => reject(new Error(`no octomind server at ${server}`));
  ws.onopen = () => ws.send(JSON.stringify({ type: 'observe' }));
  ws.onmessage = ({ data }) => {
    const { type, capabilities } = JSON.parse(data);
    if (type !== 'observing') return;
    ws.close();
    resolve(capabilities.flatMap((name) => name.match(/^engine_(.+)_v1$/)?.[1] ?? []));
  };
});
if (!content || !installed.includes(engine)) {
  console.log('usage: node engine-client.mjs <engine> "<message>"\ninstalled:', installed.join(', ') || 'none');
  process.exit(1);
}

const session_id = `example-${engine}`; // the same id continues the same conversation
const terminal = createInterface({ input: process.stdin, output: process.stdout });
const ws = new WebSocket(server);
const send = (frame) => ws.send(JSON.stringify({ session_id, ...frame }));
let running = false; // a turn is open
let answered = false; // our message has its answer
let questions = 0; // forms the person has not filled in yet
let exitCode = 0;
const leaveWhenDone = () => { if (answered && !running && !questions) process.exit(exitCode); };
const stop = () => (running ? send({ type: 'cancel' }) : process.exit(exitCode));
terminal.on('SIGINT', stop); // Ctrl+C while the terminal reads a line
process.on('SIGINT', stop);

async function ask({ id, params }) {
  questions += 1;
  console.log(`\n? ${params.message}`);
  const given = {};
  for (const [name, field] of Object.entries(params.requestedSchema?.properties ?? {})) {
    const choices = field.oneOf ?? field.items?.anyOf ?? [];
    choices.forEach((choice, index) => console.log(`  ${index + 1}. ${choice.title}`));
    const line = await terminal.question(`${field.title ?? name}: `);
    const pick = (text) => choices[text - 1]?.const ?? text.trim();
    if (line) given[name] = field.type === 'array' ? line.split(',').map(pick) : pick(line);
  }
  const accepted = Object.keys(given).length > 0;
  send({ type: 'elicitation_response', id, result: accepted ? { action: 'accept', content: given } : { action: 'decline' } });
  questions -= 1;
  // An answer given after the turn starts another one, whose cost frame ends the program.
  if (!accepted) leaveWhenDone();
}

ws.onopen = () => send({ type: 'session', engine, cwd: process.cwd(), capabilities: ['elicitation_v1'] });
ws.onclose = () => process.exit(1);
ws.onmessage = ({ data }) => {
  const frame = JSON.parse(data);
  if (frame.type === 'ack' && frame.stream) { // only a session that is open has a stream
    running = true;
    send({ type: 'message', request_id: 'turn-1', content });
  }
  if (frame.type === 'injected') running = true; // the program goes on by itself
  if (frame.type === 'assistant') process.stdout.write(frame.content);
  if (frame.type === 'tool_use') console.log(`\n> ${frame.tool} ${JSON.stringify(frame.params)}`);
  if (frame.type === 'tool_result') console.log(`  ${frame.success ? 'done' : 'failed'}: ${frame.content}`);
  if (frame.type === 'elicitation') ask(frame);
  if (frame.type === 'error') {
    exitCode = 1;
    console.error(`\n${frame.code ?? 'error'}: ${frame.message}`);
    // A refused request has no place in the stream, and no cost frame follows it.
    if (!frame.stream_seq && frame.code !== 'elicitation_gone') process.exit(exitCode);
  }
  if (frame.type === 'cost') {
    console.log(`\n${frame.cancelled ? 'stopped' : 'turn over'}, tokens so far: ${frame.session_tokens}`);
    running = false;
    answered ||= frame.request_id === 'turn-1';
    if (frame.cancelled) process.exit(exitCode);
    leaveWhenDone();
  }
};
```

先啟動伺服器，再到程式應該工作的資料夾啟動用戶端：

```bash
octomind server --port 8080
```

```bash
node engine-client.mjs
node engine-client.mjs claude "Which files are in this folder?"
```

第一個指令會印出已安裝的引擎：

```text
usage: node engine-client.mjs <engine> "<message>"
installed: claude, codex, opencode, pi
```

含一個步驟的回合看起來像這樣。文字來自使用模型替身的一次測試：

```text
I will run it.
> Bash {"command":"echo out-line; echo err-line >&2; pwd","description":"Run a test command"}
  done: out-line
err-line
/tmp/work
It ran.
turn over, tokens so far: 13084
```

這個用戶端有四件事很容易做錯：

- **引擎清單來自 `observe`**。`observing` 框架會為每個已安裝的引擎列出 `engine_<id>_v1`。
  對 `session` 框架的回應也會列出它們，但那個框架會建立工作階段。
- **結束回合的是 `cost` 框架，不是最後一段文字**。失敗的回合會先送出 `error`，再送出 `cost`。只有在回合開始前就被拒絕的請求
  沒有 `cost`，它的 `error` 不帶 `stream_seq`。
- **問題可能比它所在的回合活得更久**。Codex 可能不等回答就繼續並結束回合。之後送出的回答會開啟另一個回合，
  它以 `injected` 框架開始，以不帶 `request_id` 的 `cost` 框架結束。
- **`thinking` 是取代，`assistant` 是附加**。外部引擎的每個 `thinking` 框架都包含到目前為止的當下思考內容，
  只保留最後 2 KB。這個用戶端不顯示思考內容。

用戶端會拒絕不含表單的問題，例如開啟網頁的請求。連線中斷時它也會結束。應用程式應該重新連線並送出 `resume`；請參閱
[串流位置與續接](01-websocket-server.zh-tw.md#stream-position-and-resume)。

如果伺服器設有權杖（`OCTOMIND_SERVER_TOKEN`），連線時請一併送出。下面這個第二個參數在 Node.js 中可用，
瀏覽器沒有這個參數：

```js
new WebSocket(server, { headers: { Authorization: `Bearer ${token}` } });
```

## 你自己的工具和指示

在 `session` 框架的 `role` 欄位中指定一個[角色](../usage/06-roles.zh-tw.md)。程式會從中得到兩樣東西：角色的 `system` 文字
（附加在程式自己的指示之後），以及該角色的 MCP 伺服器所提供的工具。**MCP** 是 Model Context Protocol，一種向模型提供工具的通用方式。

```toml
[[mcp.servers]]
name = "tickets"
type = "stdio"
command = "node"
args = ["/srv/app/tickets-mcp.mjs"]
timeout_seconds = 900
tools = []

[[roles]]
name = "support"
system = "Look up the ticket before you change code."
welcome = ""

[roles.mcp]
server_refs = ["tickets"]
allowed_tools = ["tickets:*"]
```

這些呼叫由 Octomind 自己執行，它不會把你的 MCP 伺服器設定交給程式。在 `tool_use` 中，這類呼叫帶有工具名稱，
`server` 中是你的伺服器名稱。程式自己工具的呼叫在這裡填的是引擎的 id。Octomind 的內建工具不會提供給外部引擎。

## 各引擎之間的差異

| | Claude Code | Codex | Antigravity | OpenCode | Pi |
|---|---|---|---|---|---|
| `tool` 中的名稱 | 它自己的，例如 `Bash` | `shell`、`view`、`edit`、`agent` | `shell`、`view`、`edit`、`agent`、`update_plan` | 它自己的，例如 `bash` | 它自己的，例如 `bash` |
| 向使用者提問 | 回合會等待 | 可能比回合活得更久 | 回合會等待 | 測試中未出現 | 測試中未出現 |
| 自行開始的回合 | 在背景工作之後 | 在遲來的回答之後 | 在它留著執行的伺服器結束之後 | 不回報 | 不回報 |
| `cost` 中的權杖數 | 有 | 有 | 有 | 有 | 測試中一律為 0 |
| 呼叫你某個工具的最長時間 | 未設限制 | 15 分鐘 | 3 分鐘 | 15 分鐘 | 15 分鐘 |
| 一個短回合後的記憶體用量 | 140 到 145 MB | 250 到 300 MB | 約 270 MB | 420 到 620 MB | 116 到 132 MB |

- Codex 和 Antigravity 用自己的方式描述步驟，所以 Octomind 為常見步驟取了簡短的名稱。未列出的步驟保留程式自己的名稱。
- 使用 Claude Code 時，只要子代理仍在工作，`cost` 就會帶有 `"pending_work": true`，之後還會有另一個回合。
- 對你的工具，MCP 伺服器的 `timeout_seconds` 同樣適用。Antigravity 的 3 分鐘只有使用者自己的設定才能調高。
- `/model` 和 `/effort` 接受程式提供的選項，其餘的會依名稱拒絕。有哪些推理強度取決於模型。
- 記憶體數據是我們在 2026 年 12 月 25 日於 Linux 上測得的。

## 錯誤

| 錯誤 | 你的應用程式應該怎麼做 |
|-------|-------------------------|
| `engine_unavailable` | 什麼都沒有建立。說明缺少哪個程式，或提供另一個引擎。 |
| `engine_sign_in` | 請使用者在該機器上登入，再重新傳送訊息。下一則訊息會重新啟動程式，它會讀取新的登入資訊。更換金鑰則需要重新啟動伺服器。 |
| `engine_limit` | 顯示這則訊息，不要自行重試：使用者自己的帳戶額度已用完。 |
| `engine_session_lost` | 以新的 `session_id` 開始新的工作階段。程式刪除了這段對話，之後在這裡傳送的每則訊息都會同樣失敗。 |
| `engine_failed` | 顯示這則訊息，內容是程式自己的原話。工作階段仍可使用。 |
| `elicitation_gone` | 關閉表單：已經沒有人在等這個回答了。 |
| 沒有 `code`，內容為 "is busy processing another request" | 稍候再傳送。停止之後的幾秒內也會出現這種情況，因為此時正在結束一個沒有反應的程式。 |

不帶 `code` 的錯誤也可能和請求本身有關，例如缺少附件。

## 限制

- **完整存取權**。程式執行指令和修改檔案時不會詢問，擁有伺服器使用者的權限。它也會取得伺服器的環境變數，
  但不包含 `OCTOHUB_API_KEY`、`OCTOHUB_API_URL` 和 `OCTOMIND_SERVER_TOKEN`。任何能連線的人都可以使用它。
  請設定 `OCTOMIND_SERVER_TOKEN`，並為每個人各執行一個伺服器，如果機器上還存放其他東西，請放在容器中執行。請參閱
  [一個行程只代表一個身分](01-websocket-server.zh-tw.md#single-principal-per-process)。
- **每個工作階段一個引擎和一個資料夾**。兩者在建立工作階段時就固定下來。每個 `session` 框架都要送出相同的 `engine`。
  要更換其中任何一項，請開始新的工作階段。
- **不支援影片**。所有引擎都可以使用圖片；含影片的訊息會被拒絕。
- **執行中的程式**。每個開啟的對話都有自己的程式。Octomind 允許它們使用機器記憶體的一半，每個以 640 MiB 計算，
  所以 4 GiB 記憶體的機器可以執行三個。在讀不到記憶體大小的系統上（macOS 和 Windows），上限是四個。超過之後，
  它會結束閒置最久的那一個；該對話會在下一則訊息時繼續。正在工作的程式絕不會因此被結束，即使超出上限。
- **啟動**。120 秒後仍未就緒的程式會使該回合以 `engine_failed` 失敗。
- **長步驟**。步驟中超過 64 KiB 的文字只保留開頭和結尾，並註明省略了多少。
- **不適用的 Octomind 功能**。壓縮、外掛、技能、排程和支出上限屬於 Octomind 自己的引擎。外部引擎使用它本身具備的功能。

## 另請參閱

- [WebSocket 伺服器](01-websocket-server.zh-tw.md)：所有訊息、權杖、續接和觀察。
- [新增引擎](../dev/06-adding-an-engine.zh-tw.md)：如何接上另一個程式。
- [ACP 通訊協定](02-acp-protocol.zh-tw.md)：反過來的方向，也就是由編輯器或另一個代理執行 Octomind。
- [角色](../usage/06-roles.zh-tw.md)和 [MCP 工具](../usage/07-mcp-tools.zh-tw.md)：工作階段的指示和工具。
