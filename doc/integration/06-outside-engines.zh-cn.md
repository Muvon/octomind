# 外部引擎：一个客户端同时支持 Claude Code、Codex 等

只写一个客户端，你的应用或机器人就能用同样的 JSON 消息与六个编程程序对话，从 Claude Code、Codex 到 Octomind
自身。`octomind server` 可以在 Octomind 或 Claude Code、Codex、Antigravity、OpenCode、Pi
上运行会话，你的客户端无需了解它们之间的差异。

**引擎**是在会话中负责思考和干活的那个程序。**外部引擎**是其中不属于 Octomind 的五个。本页面向编写客户端的人。
消息本身的说明见 [WebSocket 服务器](01-websocket-server.zh-cn.md#outside-engines)；要接入另一个程序，请阅读
[添加引擎](../dev/06-adding-an-engine.zh-cn.md)。

## 你的客户端能得到什么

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

无论用哪个引擎，你的客户端都可以：

- 发送消息，并在回答生成的同时读取它（`assistant`）、程序的思考（`thinking`），以及每一条命令、
  文件改动或工具调用及其结果（`tool_use`、`tool_result`）；
- 停止一个回合（`cancel`）。**回合**指从一条消息到结束它的 `cost` 帧之间发生的一切；
- 把程序提出的问题展示给用户，并把回答送回去（`elicitation`、`elicitation_response`）；
- 随消息发送图片（`attachments`）；
- 用同一个 `session_id` 在之后继续对话，服务器重启后也可以；
- 读取或更改模型和推理强度（`command` 配合 `model` 或 `effort`）；
- 把你自己的工具交给程序使用（见[你自己的工具和指令](#your-own-tools-and-instructions)）。

这个程序是厂商原版，没有改动。它使用自己的模型、自己的工具和自己的文件。Octomind 启动它、传递消息，并翻译它说的内容。

## 安装

在运行 `octomind server` 的机器上，为同一个用户安装你需要的程序。服务器在它的 `PATH` 中查找这些程序，
每次有连接时都会重新查找，所以新安装的程序不需要重启服务器。

| 引擎 | 安装 | 我们录制测试时使用的版本 |
|--------|---------|--------------------------------------|
| `claude` | `npm install -g @anthropic-ai/claude-code` | 2.1.358 |
| `codex` | `npm install -g @agentclientprotocol/codex-acp` | 2.18.0 |
| `antigravity` | [Antigravity CLI](https://antigravity.google/docs/cli/acp)，命令名为 `agy` | 1.6.4 |
| `opencode` | `npm install -g opencode-ai` | 1.19.6 |
| `pi` | `npm install -g @earendil-works/pi-coding-agent pi-acp` | 1.11.0，搭配 `pi-acp` 0.0.36 |

`codex-acp` 和 `pi-acp` 是适配器：它们是让 Codex 和 Pi 说出另一个程序能听懂的协议的小程序。
`codex-acp` 自带一份 Codex。如果还想用 `codex` 命令来登录，请另外安装 `@openai/codex`。Pi 在 Windows 上不能作为引擎使用。

## 登录与付费

使用程序的人向它的厂商付费，方式是订阅套餐或 API 密钥。Octomind 不在这笔账单上加任何费用，也看不到它：
`session_cost` 始终是 `0`。

在那台机器的终端里，以运行服务器的用户身份登录一次。之后服务器的每个会话都使用这份登录。
或者把密钥放进 `octomind server` 的环境变量里，然后重启它。

| 引擎 | 在终端中登录 | 环境变量中的密钥 |
|--------|-----------------------|------------------------|
| `claude` | `claude auth login` | `ANTHROPIC_API_KEY` |
| `codex` | `codex login` | `CODEX_API_KEY` 或 `OPENAI_API_KEY` |
| `antigravity` | `agy login --no-browser` | `GEMINI_API_KEY` |
| `opencode` | `opencode auth login` | 你所用模型提供商的变量 |
| `pi` | `pi auth login <provider>` | 你所用模型提供商的变量 |

Codex 的密钥在每次启动时都会传入，Codex 会把它存进自己的登录文件。当这个变量消失后，Octomind 会让 Codex 登出，
但用户自己做的登录保持不变。

厂商对基于其程序构建的产品有各自的规定，发布前请先阅读。以下情况截至 2026 年 12 月 25 日：

- Anthropic 要求每个最终用户用自己的密钥或套餐登录，并且你不得代他们支付或转售 Claude 的用量
  （[Claude Code 法律页面](https://code.claude.com/docs/en/legal-and-compliance)）。
- OpenAI 表示，通过 Codex app server（`codex-acp` 运行的就是它）登录 "has never been permitted for
  commercial or hosted services"（从未允许用于商业或托管服务）（[Codex app server](https://learn.chatgpt.com/docs/app-server)）。
- Google 允许通过受支持的接口运行未经修改的 Antigravity，并禁止多个用户共享一个人的访问权限
  （[Antigravity 条款](https://antigravity.google/terms)）。

## 一个完整的客户端

这个客户端需要 Node.js 22 或更高版本，不需要任何依赖包。它列出已安装的引擎，在你指定的引擎上打开会话，
发送消息，打印文本和步骤，向你提出程序的问题，并在按下 Ctrl+C 时停止回合。

把它保存为 `engine-client.mjs`：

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

先启动服务器，再在程序应当工作的文件夹中启动客户端：

```bash
octomind server --port 8080
```

```bash
node engine-client.mjs
node engine-client.mjs claude "Which files are in this folder?"
```

第一条命令会打印已安装的引擎：

```text
usage: node engine-client.mjs <engine> "<message>"
installed: claude, codex, opencode, pi
```

带一个步骤的回合看起来是这样的。文本来自使用模型替身的一次测试：

```text
I will run it.
> Bash {"command":"echo out-line; echo err-line >&2; pwd","description":"Run a test command"}
  done: out-line
err-line
/tmp/work
It ran.
turn over, tokens so far: 13084
```

这个客户端里有四件事很容易做错：

- **引擎列表来自 `observe`**。`observing` 帧会为每个已安装的引擎列出 `engine_<id>_v1`。
  对 `session` 帧的应答也会列出它们，但那个帧会创建一个会话。
- **结束回合的是 `cost` 帧，而不是最后一段文本**。失败的回合先发送 `error`，再发送 `cost`。只有在回合开始前就被拒绝的请求
  才没有 `cost`，它的 `error` 不带 `stream_seq`。
- **问题可能比它所在的回合活得更久**。Codex 可能不等回答就继续并结束回合。之后发送的回答会开启另一个回合，
  它以 `injected` 帧开始，以不带 `request_id` 的 `cost` 帧结束。
- **`thinking` 是替换，`assistant` 是追加**。外部引擎的每个 `thinking` 帧都包含到目前为止的当前思考内容，
  并裁剪为最后 2 KB。这个客户端不显示思考内容。

客户端会拒绝不带表单的问题，例如打开网页的请求。连接断开时它也会退出。应用应当重新连接并发送 `resume`；见
[流位置与恢复](01-websocket-server.zh-cn.md#stream-position-and-resume)。

如果服务器设置了令牌（`OCTOMIND_SERVER_TOKEN`），连接时请带上它。下面这个第二个参数在 Node.js 中有效，
浏览器没有这个参数：

```js
new WebSocket(server, { headers: { Authorization: `Bearer ${token}` } });
```

## 你自己的工具和指令

在 `session` 帧的 `role` 字段中指定一个[角色](../usage/06-roles.zh-cn.md)。程序从中得到两样东西：角色的 `system` 文本
（添加到程序自己的指令之后），以及该角色的 MCP 服务器提供的工具。**MCP** 即 Model Context Protocol，是向模型提供工具的一种通用方式。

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

这些调用由 Octomind 自己执行，它不会把你的 MCP 服务器设置交给程序。在 `tool_use` 中，这类调用带有工具名，
`server` 中是你的服务器名。程序自带工具的调用在这里填的是引擎的 id。Octomind 的内置工具不会提供给外部引擎。

## 各引擎之间的差异

| | Claude Code | Codex | Antigravity | OpenCode | Pi |
|---|---|---|---|---|---|
| `tool` 中的名称 | 它自己的，如 `Bash` | `shell`、`view`、`edit`、`agent` | `shell`、`view`、`edit`、`agent`、`update_plan` | 它自己的，如 `bash` | 它自己的，如 `bash` |
| 向用户提问 | 回合会等待 | 可能比回合活得更久 | 回合会等待 | 测试中未出现 | 测试中未出现 |
| 自行开启的回合 | 在后台工作之后 | 在迟到的回答之后 | 在它留下运行的服务器结束之后 | 不上报 | 不上报 |
| `cost` 中的令牌数 | 有 | 有 | 有 | 有 | 测试中始终为 0 |
| 调用你某个工具的最长时间 | 未设限制 | 15 分钟 | 3 分钟 | 15 分钟 | 15 分钟 |
| 一个短回合后的内存占用 | 140 到 145 MB | 250 到 300 MB | 约 270 MB | 420 到 620 MB | 116 到 132 MB |

- Codex 和 Antigravity 用自己的方式描述步骤，所以 Octomind 给常见步骤起了简短的名称。未列出的步骤保留程序自己的名称。
- 使用 Claude Code 时，只要子智能体仍在工作，`cost` 就带有 `"pending_work": true`，之后还会有另一个回合。
- 对你的工具，MCP 服务器的 `timeout_seconds` 同样生效。Antigravity 的 3 分钟只有用户自己的设置才能调高。
- `/model` 和 `/effort` 接受程序提供的选项，其余的会按名称拒绝。有哪些推理强度取决于模型。
- 内存数据是我们在 2026 年 12 月 25 日于 Linux 上测得的。

## 错误

| 错误 | 你的应用应当怎么做 |
|-------|-------------------------|
| `engine_unavailable` | 什么都没有创建。说明缺少哪个程序，或提供另一个引擎。 |
| `engine_sign_in` | 请用户在那台机器上登录，然后重新发送消息。下一条消息会重新启动程序，它会读取新的登录信息。更换密钥则需要重启服务器。 |
| `engine_limit` | 显示这条消息，不要自行重试：用户自己的账户额度已用完。 |
| `engine_session_lost` | 用新的 `session_id` 开启新会话。程序删除了这段对话，之后在这里发送的每条消息都会同样失败。 |
| `engine_failed` | 显示这条消息，其中是程序自己的原话。会话仍然可用。 |
| `elicitation_gone` | 关闭表单：已经没有人在等这个回答了。 |
| 没有 `code`，内容为 "is busy processing another request" | 等一会儿再发送。停止之后的几秒内也会出现这种情况，因为此时正在结束一个没有响应的程序。 |

不带 `code` 的错误也可能与请求本身有关，例如缺少附件。

## 限制

- **完全访问权限**。程序运行命令和修改文件时不会询问，拥有服务器用户的权限。它还会拿到服务器的环境变量，
  但不包括 `OCTOHUB_API_KEY`、`OCTOHUB_API_URL` 和 `OCTOMIND_SERVER_TOKEN`。任何能连接上的人都可以使用它。
  请设置 `OCTOMIND_SERVER_TOKEN`，并为每个人单独运行一个服务器，如果机器上还存有其他东西，请放在容器里运行。见
  [每个进程只有一个主体](01-websocket-server.zh-cn.md#single-principal-per-process)。
- **每个会话一个引擎和一个文件夹**。两者在创建会话时就固定下来。每个 `session` 帧都要发送相同的 `engine`。
  要更换其中任何一项，请开启新会话。
- **不支持视频**。图片在所有引擎上都可用；带视频的消息会被拒绝。
- **运行中的程序**。每个打开的对话都有自己的程序。Octomind 允许它们使用机器内存的一半，每个按 640 MiB 计算，
  所以 4 GiB 内存的机器可以运行三个。在读不到内存大小的系统上（macOS 和 Windows），上限是四个。超过后，
  它会结束空闲时间最长的那个；该对话会在下一条消息时继续。正在工作的程序永远不会因此被结束，即使超出上限。
- **启动**。120 秒后仍未就绪的程序会使该回合以 `engine_failed` 失败。
- **长步骤**。步骤中超过 64 KiB 的文本只保留开头和结尾，并注明省略了多少。
- **不适用的 Octomind 功能**。压缩、插件、技能、定时任务和支出上限属于 Octomind 自己的引擎。外部引擎使用它自身具备的功能。

## 另请参阅

- [WebSocket 服务器](01-websocket-server.zh-cn.md)：所有消息、令牌、恢复和观察。
- [添加引擎](../dev/06-adding-an-engine.zh-cn.md)：如何接入另一个程序。
- [ACP 协议](02-acp-protocol.zh-cn.md)：反过来的方向，即由编辑器或另一个智能体运行 Octomind。
- [角色](../usage/06-roles.zh-cn.md)和 [MCP 工具](../usage/07-mcp-tools.zh-cn.md)：会话的指令和工具。
