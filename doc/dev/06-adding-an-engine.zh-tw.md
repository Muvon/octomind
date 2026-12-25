# 新增引擎：把另一個程式開發工具接上 Octomind

接上一個程式開發工具，讓 `octomind server` 的所有用戶端都能用它執行工作階段。支援 Agent Client Protocol 的程式
只需要一個 Rust 檔案、表格中的一列、錄製的對話和測試；用戶端不需要任何改動。

**引擎**是在工作階段中負責回答的程式。Octomind 本身是一個引擎，它另外驅動五個外部引擎：Claude Code、Codex、
Antigravity、OpenCode 和 Pi。用戶端看到的內容請參閱[外部引擎](../integration/06-outside-engines.zh-tw.md)。

**Agent Client Protocol**（ACP）是透過程式的輸入和輸出傳送的 JSON-RPC。這裡 Octomind 是用戶端，程式是代理。
當編輯器執行 `octomind acp` 時方向相反；那部分程式碼在 `src/acp/` 中，和本頁無關。

## 各部分如何配合

```mermaid
flowchart LR
    client["App"] <-->|"WebSocket frames"| session["Session<br/>engine_session.rs"]
    session <-->|"requests, events"| driver["Driver<br/>acp/ or claude.rs"]
    driver <-->|"the program's own protocol<br/>over stdin and stdout"| program["Coding program"]
    session --> translate["Translator<br/>translate.rs"]
    program -->|"starts"| pipe["octomind engine-tools"]
    pipe <-->|"local socket"| tools["Tool server<br/>tools.rs"]
```

| 部分 | 檔案 | 它知道什麼 |
|------|------|---------------|
| 引擎表 | `src/engine/mod.rs` | 每個引擎的 id、名稱和程式，以及由哪個驅動程式執行它。也定義了工作階段和驅動程式之間傳遞的內容：`Launch`、`Request` 和 `Event` |
| 行程 | `src/engine/process.rs` | 啟動和結束程式、它的環境變數、錯誤輸出的最後一行 |
| ACP 驅動程式 | `src/engine/acp/mod.rs` | 所有 ACP 程式共用的通訊協定 |
| 方言 | `src/engine/acp/<id>.rs` | 某個 ACP 程式特有的做法 |
| Claude Code 驅動程式 | `src/engine/claude.rs` | Claude Code 自己的 JSON 行串流 |
| 轉譯器 | `src/engine/translate.rs` | 把事件轉成用戶端認得的框架。合併文字並縮短長步驟 |
| 工具伺服器 | `src/engine/tools.rs` | 把工作階段中 MCP 伺服器的工具提供給程式 |
| 工作階段 | `src/websocket/engine_session.rs` | 回合、停止、續接、閒置的程式、磁碟上的紀錄 |

只有驅動程式或方言可以知道正在執行的是哪個程式。如果某個新程式看起來需要改動轉譯器或工作階段，那它回報的事件多半是錯的。

一個回合的流程如下：

1. 工作階段用一個 `Launch` 啟動程式：資料夾、指示、工具伺服器、模型、推理強度，以及要繼續的對話 id（如果有）。
2. 它送出 `Request::Prompt`。
3. 驅動程式回報 `Event`：`Text`、`Thought`、`Step`、`Question`。`Step` 一律依目前狀態整個送出。
4. `Event::TurnEnded` 帶著結果和權杖數結束回合。工作階段送出 `cost` 框架。

當程式已把對話寫入磁碟後，驅動程式送出 `Event::Conversation`。從那時起，工作階段可以隨時結束該程式，
之後再用這個 id 繼續。

所有程式取得工具的方式都相同。程式把 `octomind engine-tools` 當作本機 MCP 伺服器啟動。這個指令只是把位元組
轉送給執行中的伺服器，由伺服器執行呼叫。它的位址和一組秘密權杖放在它的環境變數中。

## 程式必須做得到什麼

| 需求 | 原因 |
|-------------|-----|
| 從 stdin 接收訊息、向 stdout 回答，並支援多個回合 | 一個程式服務一段對話，直到它閒置且記憶體需要釋出 |
| 透過旗標、設定或模式做到不必請求許可就能工作 | 可能沒有人在場回答。如果它仍然詢問，使用者會收到這個問題 |
| 啟動時接受本機 MCP 伺服器和額外指示 | 兩者都屬於工作階段，不得寫入使用者自己的設定 |
| 告知回合何時結束 | 每個用戶端都在等 `cost` 框架 |
| 在 5 秒內停止一個回合 | 超過時間後 Octomind 會結束該程式 |
| 在新的行程中依 id 繼續對話 | 閒置的程式會被結束，伺服器也會重新啟動 |
| 能把未登入和帳戶額度用完與其他錯誤區分開來 | 用戶端會針對每一種情況提供不同的解決方式 |
| 在 120 秒內準備好接收第一則訊息 | 超過時間後回合失敗 |
| stdin 關閉時結束 | 它有 3 秒時間，之後它的行程會被結束 |

缺少其中某一項的程式，如果能用某個選項或一個小轉接器補上，仍然可以使用。Pi 無法透過 ACP 接收工具和指示，
所以 `acp/pi.rs` 透過一個加入這些內容的啟動腳本來啟動它。

## 支援 ACP 的程式的接入步驟

### 1. 撰寫方言

建立 `src/engine/acp/<id>.rs`，其中的型別實作 `Dialect`，並在 `src/engine/acp/mod.rs` 頂端宣告這個模組。
從最短的 `opencode.rs` 開始即可。有四個方法沒有預設實作：

| 方法 | 應回傳什麼 |
|--------|----------------|
| `prepare` | 為指令加入引數、環境變數和檔案。如果程式執行時需要某個檔案，回傳它的 `TempPath`：程式結束時該檔案會被刪除。`src/engine/mod.rs` 中的 `instructions_file` 把我們的指示寫入這樣的檔案 |
| `effort_option` | 程式中推理強度設定的 id |
| `describe` | 步驟的名稱、MCP 伺服器和引數。對我們自己的工具，請回傳 `octo`（`SERVER_NAME`）作為伺服器，讓用戶端看到真正的伺服器 |
| `failure_kind` | 針對程式回報的錯誤回傳 `SignIn`、`Limit` 或 `SessionLost`，否則回傳 `None` |

用戶端可能會為它認得的名稱顯示自己的標籤。因此 Codex 和 Antigravity 對屬於這幾類的操作回報 `shell`、`view`、
`edit` 和 `agent`；Claude Code、OpenCode 和 Pi 保留自己的工具名稱。

只有當錄製內容顯示預設行為不對時，才覆寫其他方法：

| 方法 | 當程式有以下情形時覆寫 |
|--------|------------------------------|
| `takes_system_prompt` | 在開啟對話的請求中接受指示 |
| `session_meta` | 需要在該請求的 `_meta` 中放入自己的內容 |
| `sign_in` | 需要明確告訴它使用環境變數中的金鑰 |
| `startup_text` | 在第一次回答之前先送出一段關於自身的文字 |
| `can_resume` | 有 `session/load` 但沒有 `session/resume` |
| `full_access_mode` | 透過工作階段模式取得完整存取權 |
| `output_meta`、`raw_output` | 把步驟的輸出放在內容以外的地方 |
| `exit_code` | 把失敗的指令回報為已完成 |
| `was_stopped` | 把被停止的指令回報為已完成 |
| `failure_in_text` | 把錯誤當成回答的一部分回報 |
| `output_includes_thought` | 把思考計入輸出權杖 |
| `turn_running` | 會告知它自行開始的回合何時開始和結束 |
| `own_turn_silence` | 開始這類回合時不作任何告知 |
| `outlives_turn` | 在某個步驟仍在進行時結束回合 |
| `unnamed_text_is_remark` | 把轉接器的附註當成不帶訊息 id 的文字送出 |

每個覆寫處都以註解說明原因。程式的下一個版本可能讓它不再需要。

### 2. 新增表格列

在 `src/engine/mod.rs` 的 `ENGINES` 中加入引擎：

```rust
Engine {
	id: "opencode",
	name: "OpenCode",
	programs: &["opencode"],
	driver: Driver::Acp(&acp::opencode::OpenCode),
},
```

`id` 會透過通訊協定傳送並寫入工作階段紀錄，因此之後不能更改。`name` 是使用者在錯誤訊息中看到的名稱。`programs` 的第一項
是被啟動的程式；所有項目都必須在 `PATH` 上，這個引擎才算已安裝。能力 `engine_<id>_v1`、`session` 時的檢查和錯誤
都由這一列推導而來。

### 3. 錄製對話

測試會重播和程式的對話。請直接從程式本身錄製：轉接器實際送出的內容常常和它的文件不同。

把以下內容存成 `record.mjs`。它會執行一個程式，並記下雙向的每一行：

```js
// record.mjs: node record.mjs <transcript> <program> [arguments]
import { spawn } from 'node:child_process';
import { createWriteStream } from 'node:fs';
import { createInterface } from 'node:readline';

const [file, program, ...args] = process.argv.slice(2);
const transcript = createWriteStream(file, { flags: 'a' });
const child = spawn(program, args, { stdio: ['pipe', 'pipe', 'inherit'] });

function pass(from, to, direction) {
  const lines = createInterface({ input: from });
  lines.on('line', (line) => {
    transcript.write(`${direction} ${line}\n`);
    to.write(`${line}\n`);
  });
  lines.on('close', () => to.end());
}
pass(process.stdin, child.stdin, '>');
pass(child.stdout, process.stdout, '<');
child.on('exit', (code) => { process.exitCode = code ?? 1; });
```

在獨立的資料夾中放一個以程式名稱命名的腳本，例如 `/tmp/record/codex-acp`，並讓它可以執行：

```sh
#!/bin/sh
exec node /tmp/record.mjs /tmp/codex-shell.jsonl /usr/local/bin/codex-acp "$@"
```

啟動伺服器時把該資料夾放在它 `PATH` 的最前面，再用
[整合指南中的用戶端](../integration/06-outside-engines.zh-tw.md#a-complete-client)傳送訊息：

```bash
PATH="/tmp/record:$PATH" octomind server
```

結果中，`>` 表示 Octomind 送出的行，`<` 表示傳回的行：

```text
> {"jsonrpc":"2.0","id":"…","method":"session/prompt","params":{"sessionId":"…","prompt":[{"type":"text","text":"steps"}]}}
< {"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"…","update":{"sessionUpdate":"tool_call",…}}}
```

把錄製內容加入 `tests/fixtures/engines/` 之前，請逐行閱讀。刪除金鑰、權杖、帳戶名稱和你機器上的路徑，
並縮減模型清單之類的長清單。測試需要的行要保持原樣、順序不變。

`src/engine/acp/mod_tests.rs` 中的共用測試要求每個程式都提供這些檔案：

| 檔案 | 要求的內容 |
|------|----------------|
| `<id>-shell.jsonl` | 執行 `echo out-line; echo err-line >&2; pwd` |
| `<id>-fail.jsonl` | 執行一個輸出 `boom` 並以代碼 3 結束的指令 |
| `<id>-edit.jsonl` | 寫入含 `one`、`two`、`three` 三行的 `notes.txt`，讀取它，再改一行 |
| `<id>-mcp.jsonl` | 以 `{"text":"hello mcp"}` 呼叫名為 `spike` 的 MCP 伺服器的工具 `spike_echo` |
| `<id>-quota.jsonl` | 任意訊息，使用額度已用完的帳戶 |

程式能做的其他事也要錄下來：一個提問、一個被停止的回合、一組被拒絕的金鑰、一段思考、一個在回合結束後仍繼續的指令。
如果想隨時製造被拒絕的金鑰或空帳戶，請把程式指向一個像廠商 API 那樣回應的本機小伺服器。

### 4. 新增測試

- 把程式加入 `src/engine/acp/mod_tests.rs` 的 `PROGRAMS`。上面五個錄製現在會對它執行。
- 為你覆寫的每個方法新增一個測試，並附上讓它成為必要的錄製。
- 更新 `src/engine/mod_tests.rs` 中的 id 清單。

```bash
cargo test engine
```

`src/websocket/engine_session_tests.rs` 中針對工作階段本身的測試使用 `tests/fixtures/engine_stub.py`，它是一個代替
`claude` 和 `codex-acp` 的腳本。新的 ACP 程式在這裡不需要任何東西。

### 5. 試用程式

用你建置的伺服器搭配真正的程式和用戶端執行。傳送一則訊息、讓它修改一個檔案、在指令執行中途停止它、
重新啟動伺服器後對同一個工作階段再傳一則訊息、呼叫某個 MCP 伺服器的工具，再在未登入的狀態下啟動一次。
錄製內容看不出任何時序，也看不出重新啟動會造成什麼影響。

## 專屬的驅動程式

當 ACP 不可用或不允許使用時，程式需要自己的驅動程式。目前只有 Claude Code 屬於這種情況。它的 ACP 轉接器建構在 Anthropic 的
Agent SDK 上，而 Anthropic 不允許其他產品未經核准就透過[該 SDK](https://code.claude.com/docs/en/agent-sdk/overview)
提供 Claude 方案登入。因此 Octomind 直接以串流模式執行 Claude Code 本身。

這樣的驅動程式是和 `claude.rs` 並列的模組，包含兩個函式、`Driver` 的一個變體，以及在 `Engine::run` 中為每個函式各加一個分支：

- `prepare` 為指令加入引數、環境變數和檔案。
- `converse` 讀取請求和程式的輸出，直到其中一方結束，並送出事件。

事件和 ACP 相同。驅動程式還必須：

- 如果程式沒能就緒，以 `START_TIMEOUT` 失敗；
- 對每個 `Request::SetModel` 和 `Request::SetEffort` 回應一次；
- 在沒有人要求的回合的事件之前，回報 `Event::TurnStarted`；
- 當程式關閉它的輸出時回傳 `Ended::Silent`。工作階段接著會顯示它錯誤輸出的最後一行。

如果其他用戶端也用得上，請改為撰寫 ACP 轉接器。

## 檢查清單

- [ ] 只有方言或驅動程式的程式碼會提到這個程式的名稱。
- [ ] 每次啟動都設定完整存取權，繼續對話時也一樣。
- [ ] 沒有在使用者自己的設定中寫入任何內容，工具伺服器的權杖也不在指令的引數中：機器上的每個使用者都能讀到引數。
- [ ] 未登入、帳戶額度用完和對話遺失各自給出自己的 code。
- [ ] 失敗的指令是一個失敗的步驟，並帶有結束代碼。
- [ ] 停止會在 5 秒內結束回合，下一則訊息也能正常運作。
- [ ] 呼叫我們的工具可能需要幾分鐘。如果程式有時間上限，請調高。
- [ ] 已量測程式在一個回合後的記憶體用量。如果超過 640 MiB，請調高 `src/websocket/engine_session.rs` 中的
      `ENGINE_MEMORY_KIB`。
- [ ] 五個錄製和測試都已加入，且不含私人資料。
- [ ] [WebSocket 伺服器](../integration/01-websocket-server.zh-tw.md#outside-engines)和
      [外部引擎](../integration/06-outside-engines.zh-tw.md)中的表格都列出了這個程式。

## 另請參閱

- [架構](02-architecture.zh-tw.md)：引擎在原始碼樹中的位置。
- [從原始碼建置](01-building-from-source.zh-tw.md)：建置、測試和檢查。
- [WebSocket 伺服器](../integration/01-websocket-server.zh-tw.md)：轉譯器產生的框架。
- [Agent Client Protocol](https://agentclientprotocol.com)：該通訊協定的官方網站。
