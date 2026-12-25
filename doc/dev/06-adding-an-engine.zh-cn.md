# 添加引擎：把另一个编程程序接入 Octomind

接入一个编程程序，让 `octomind server` 的所有客户端都能在它上面运行会话。支持 Agent Client Protocol 的程序
只需要一个 Rust 文件、表中的一行、录制的对话和测试；客户端无需任何改动。

**引擎**是在会话中作答的程序。Octomind 本身是一个引擎，它还驱动五个外部引擎：Claude Code、Codex、Antigravity、
OpenCode 和 Pi。客户端看到的内容见[外部引擎](../integration/06-outside-engines.zh-cn.md)。

**Agent Client Protocol**（ACP）是通过程序的输入和输出传输的 JSON-RPC。这里 Octomind 是客户端，程序是智能体。
当编辑器运行 `octomind acp` 时方向相反；那部分代码在 `src/acp/` 中，与本页无关。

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

| 部分 | 文件 | 它知道什么 |
|------|------|---------------|
| 引擎表 | `src/engine/mod.rs` | 每个引擎的 id、名称和程序，以及由哪个驱动运行它。还定义了会话和驱动之间传递的内容：`Launch`、`Request` 和 `Event` |
| 进程 | `src/engine/process.rs` | 启动和结束程序、它的环境变量、错误输出的最后一行 |
| ACP 驱动 | `src/engine/acp/mod.rs` | 所有 ACP 程序共用的协议 |
| 方言 | `src/engine/acp/<id>.rs` | 某个 ACP 程序特有的做法 |
| Claude Code 驱动 | `src/engine/claude.rs` | Claude Code 自己的 JSON 行流 |
| 翻译器 | `src/engine/translate.rs` | 把事件转换成客户端认识的帧。拼接文本并缩短长步骤 |
| 工具服务器 | `src/engine/tools.rs` | 向程序提供会话中 MCP 服务器的工具 |
| 会话 | `src/websocket/engine_session.rs` | 回合、停止、恢复、空闲程序、磁盘上的记录 |

只有驱动或方言可以知道正在运行的是哪个程序。如果某个新程序看起来需要改动翻译器或会话，那它上报的事件很可能就是错的。

一个回合的流程如下：

1. 会话用一个 `Launch` 启动程序：文件夹、指令、工具服务器、模型、推理强度，以及要继续的对话 id（如果有）。
2. 它发送 `Request::Prompt`。
3. 驱动上报 `Event`：`Text`、`Thought`、`Step`、`Question`。`Step` 总是按当前状态整体发送。
4. `Event::TurnEnded` 带着结果和令牌数结束回合。会话发送 `cost` 帧。

当程序已把对话写入磁盘后，驱动发送 `Event::Conversation`。从那时起，会话可以随时结束该程序，
之后再用这个 id 继续。

所有程序以同样的方式访问工具。程序把 `octomind engine-tools` 作为本地 MCP 服务器启动。这个命令只是把字节
转发给正在运行的服务器，由服务器执行调用。它的地址和一个秘密令牌放在它的环境变量中。

## 程序必须能做到什么

| 要求 | 原因 |
|-------------|-----|
| 从 stdin 接收消息、向 stdout 回答，并支持多个回合 | 一个程序服务一段对话，直到它空闲且内存需要腾出 |
| 通过参数、设置或模式实现无需请求许可即可工作 | 可能没有人在场回答。如果它仍然询问，用户会收到这个问题 |
| 启动时接受本地 MCP 服务器和额外指令 | 两者都属于会话，不得写入用户自己的设置 |
| 告知回合何时结束 | 每个客户端都在等 `cost` 帧 |
| 在 5 秒内停止一个回合 | 超时后 Octomind 会结束该程序 |
| 在新进程中按 id 继续对话 | 空闲程序会被结束，服务器也会重启 |
| 能把未登录和账户额度用尽与其他错误区分开 | 客户端对每种情况给出不同的解决办法 |
| 在 120 秒内准备好接收第一条消息 | 超时后回合失败 |
| stdin 关闭时退出 | 它有 3 秒时间，之后它的进程会被结束 |

缺少其中某一项的程序，如果能用某个选项或一个小适配器补上，仍然可以使用。Pi 无法通过 ACP 接收工具和指令，
所以 `acp/pi.rs` 通过一个添加这些内容的启动脚本来启动它。

## 支持 ACP 的程序的接入步骤

### 1. 编写方言

创建 `src/engine/acp/<id>.rs`，其中的类型实现 `Dialect`，并在 `src/engine/acp/mod.rs` 顶部声明该模块。
从最短的 `opencode.rs` 开始即可。有四个方法没有默认实现：

| 方法 | 应返回什么 |
|--------|----------------|
| `prepare` | 向命令添加参数、环境变量和文件。如果程序运行时需要某个文件，返回它的 `TempPath`：程序结束时该文件会被删除。`src/engine/mod.rs` 中的 `instructions_file` 把我们的指令写入这样的文件 |
| `effort_option` | 程序中推理强度设置的 id |
| `describe` | 步骤的名称、MCP 服务器和参数。对我们自己的工具，把 `octo`（`SERVER_NAME`）作为服务器返回，让客户端看到真实的服务器 |
| `failure_kind` | 对程序上报的错误返回 `SignIn`、`Limit` 或 `SessionLost`，否则返回 `None` |

客户端可能会为它认识的名称显示自己的标签。因此 Codex 和 Antigravity 对属于这几类的操作上报 `shell`、`view`、
`edit` 和 `agent`；Claude Code、OpenCode 和 Pi 保留自己的工具名。

只有当录制内容表明默认行为不对时，才覆盖其他方法：

| 方法 | 在程序出现以下情况时覆盖 |
|--------|------------------------------|
| `takes_system_prompt` | 在打开对话的请求中接受指令 |
| `session_meta` | 需要在该请求的 `_meta` 中放入自己的内容 |
| `sign_in` | 需要明确告诉它使用环境变量中的密钥 |
| `startup_text` | 在第一次回答之前先发送一段关于自身的文字 |
| `can_resume` | 有 `session/load` 但没有 `session/resume` |
| `full_access_mode` | 通过会话模式获得完全访问权限 |
| `output_meta`、`raw_output` | 把步骤的输出放在内容之外的地方 |
| `exit_code` | 把失败的命令上报为已完成 |
| `was_stopped` | 把被停止的命令上报为已完成 |
| `failure_in_text` | 把错误作为回答的一部分上报 |
| `output_includes_thought` | 把思考计入输出令牌 |
| `turn_running` | 会告知它自行开启的回合何时开始和结束 |
| `own_turn_silence` | 开启这类回合时不作任何告知 |
| `outlives_turn` | 在某个步骤仍在进行时结束回合 |
| `unnamed_text_is_remark` | 把适配器的备注作为不带消息 id 的文本发送 |

每个覆盖处都用注释说明原因。程序的下一个版本可能让它不再需要。

### 2. 添加表行

在 `src/engine/mod.rs` 的 `ENGINES` 中添加引擎：

```rust
Engine {
	id: "opencode",
	name: "OpenCode",
	programs: &["opencode"],
	driver: Driver::Acp(&acp::opencode::OpenCode),
},
```

`id` 会通过协议传输并写入会话记录，因此之后不能更改。`name` 是用户在错误信息中看到的名字。`programs` 的第一项
是被启动的程序；所有项都必须在 `PATH` 上，该引擎才算已安装。能力 `engine_<id>_v1`、`session` 时的检查以及错误
都由这一行推导出来。

### 3. 录制对话

测试会回放与程序的对话。请从程序本身录制：适配器实际发送的内容常常与它的文档不一致。

把下面的内容保存为 `record.mjs`。它运行一个程序，并记录双向的每一行：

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

在单独的文件夹中放一个以程序名命名的脚本，例如 `/tmp/record/codex-acp`，并赋予可执行权限：

```sh
#!/bin/sh
exec node /tmp/record.mjs /tmp/codex-shell.jsonl /usr/local/bin/codex-acp "$@"
```

启动服务器时把该文件夹放在它 `PATH` 的最前面，并用
[集成指南中的客户端](../integration/06-outside-engines.zh-cn.md#a-complete-client)发送消息：

```bash
PATH="/tmp/record:$PATH" octomind server
```

结果中，`>` 表示 Octomind 发出的行，`<` 表示返回的行：

```text
> {"jsonrpc":"2.0","id":"…","method":"session/prompt","params":{"sessionId":"…","prompt":[{"type":"text","text":"steps"}]}}
< {"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"…","update":{"sessionUpdate":"tool_call",…}}}
```

把录制内容加入 `tests/fixtures/engines/` 之前，请逐行阅读。删除密钥、令牌、账户名和你机器上的路径，
缩减模型列表之类的长列表。测试需要的行要保持原样、顺序不变。

`src/engine/acp/mod_tests.rs` 中的通用测试要求每个程序都提供这些文件：

| 文件 | 请求的内容 |
|------|----------------|
| `<id>-shell.jsonl` | 运行 `echo out-line; echo err-line >&2; pwd` |
| `<id>-fail.jsonl` | 运行一个输出 `boom` 并以代码 3 退出的命令 |
| `<id>-edit.jsonl` | 写入包含 `one`、`two`、`three` 三行的 `notes.txt`，读取它，再改动一行 |
| `<id>-mcp.jsonl` | 用 `{"text":"hello mcp"}` 调用名为 `spike` 的 MCP 服务器中的工具 `spike_echo` |
| `<id>-quota.jsonl` | 任意消息，使用一个额度已用尽的账户 |

程序能做的其他事情也要录下来：一个提问、一个被停止的回合、一个被拒绝的密钥、一段思考、一个在回合结束后仍继续的命令。
要随时制造被拒绝的密钥或空账户，可以把程序指向一个像厂商 API 那样应答的本地小服务器。

### 4. 添加测试

- 把程序添加到 `src/engine/acp/mod_tests.rs` 的 `PROGRAMS` 中。上面五个录制现在会针对它运行。
- 为你覆盖的每个方法添加一个测试，并附上让它成为必要的录制。
- 更新 `src/engine/mod_tests.rs` 中的 id 列表。

```bash
cargo test engine
```

`src/websocket/engine_session_tests.rs` 中针对会话本身的测试使用 `tests/fixtures/engine_stub.py`，它是一个充当
`claude` 和 `codex-acp` 的脚本。新的 ACP 程序在这里不需要任何改动。

### 5. 试用程序

用你构建的服务器配合真实程序和客户端运行。发送一条消息，让它修改一个文件，在命令执行中途停止它，
重启服务器后向同一会话再发一条消息，调用某个 MCP 服务器的工具，再在未登录状态下启动一次。
录制内容体现不出任何时序，也体现不出重启带来的影响。

## 专用驱动

当 ACP 不可用或不被允许时，程序需要自己的驱动。目前只有 Claude Code 是这种情况。它的 ACP 适配器基于 Anthropic 的
Agent SDK 构建，而 Anthropic 不允许其他产品未经批准就通过[该 SDK](https://code.claude.com/docs/en/agent-sdk/overview)
提供 Claude 套餐登录。因此 Octomind 直接以流式模式运行 Claude Code 本身。

这样的驱动是与 `claude.rs` 并列的一个模块，包含两个函数、`Driver` 的一个变体，以及在 `Engine::run` 中为每个函数各加一个分支：

- `prepare` 向命令添加参数、环境变量和文件。
- `converse` 读取请求和程序的输出，直到其中一方结束，并发送事件。

事件与 ACP 相同。驱动还必须：

- 如果程序未能就绪，以 `START_TIMEOUT` 失败；
- 对每个 `Request::SetModel` 和 `Request::SetEffort` 应答一次；
- 在无人请求的回合的事件之前上报 `Event::TurnStarted`；
- 当程序关闭其输出时返回 `Ended::Silent`。会话随后会显示其错误输出的最后一行。

如果其他客户端也能使用它，请改为编写一个 ACP 适配器。

## 检查清单

- [ ] 只有方言或驱动的代码会提到这个程序的名字。
- [ ] 每次启动都设置完全访问权限，继续对话时也一样。
- [ ] 没有向用户自己的设置写入任何内容，工具服务器的令牌不出现在命令的参数里：机器上的每个用户都能读到参数。
- [ ] 未登录、账户额度用尽和对话丢失各自给出独立的 code。
- [ ] 失败的命令是一个失败的步骤，并带有退出代码。
- [ ] 停止操作在 5 秒内结束回合，且下一条消息能正常工作。
- [ ] 调用我们的工具可能耗时数分钟。如果程序有时间上限，请调高。
- [ ] 已测量程序在一个回合后的内存占用。如果超过 640 MiB，请调高 `src/websocket/engine_session.rs` 中的
      `ENGINE_MEMORY_KIB`。
- [ ] 五个录制和测试已提交，且不含隐私数据。
- [ ] [WebSocket 服务器](../integration/01-websocket-server.zh-cn.md#outside-engines)和
      [外部引擎](../integration/06-outside-engines.zh-cn.md)中的表格包含了该程序。

## 另请参阅

- [架构](02-architecture.zh-cn.md)：引擎在源码树中的位置。
- [从源码构建](01-building-from-source.zh-cn.md)：构建、测试和检查。
- [WebSocket 服务器](../integration/01-websocket-server.zh-cn.md)：翻译器生成的帧。
- [Agent Client Protocol](https://agentclientprotocol.com)：该协议的官方网站。
