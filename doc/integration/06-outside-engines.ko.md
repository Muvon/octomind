# 외부 엔진: Claude Code, Codex 등을 하나의 클라이언트로

클라이언트 하나만 작성하면 앱이나 봇이 Claude Code와 Codex부터 Octomind 자체까지 여섯 가지 코딩 프로그램과 같은 JSON 메시지로 대화합니다. `octomind server`는 세션을 Octomind 또는 Claude Code, Codex, Antigravity, OpenCode, Pi에서 실행하며, 클라이언트는 차이를 알 필요가 없습니다.

**엔진**이란 세션에서 생각하고 작업을 하는 프로그램입니다. **외부 엔진**은 Octomind가 아닌 다섯 가지를 말합니다. 이 페이지는 클라이언트를 만드는 사람을 위한 것입니다. 메시지 자체는 [WebSocket 서버](01-websocket-server.ko.md#outside-engines)에 있고, 다른 프로그램을 추가하려면 [엔진 추가](../dev/06-adding-an-engine.ko.md)를 읽으세요.

## 클라이언트가 받는 것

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

어느 엔진에서든 클라이언트는 다음을 할 수 있습니다.

- 메시지를 보내고, 작성되는 대로 답변(`assistant`), 프로그램의 생각(`thinking`), 각 명령, 파일 변경, 도구 호출과 그 결과(`tool_use`, `tool_result`)를 읽기.
- 턴을 중지하기(`cancel`). **턴**은 메시지부터 이를 끝내는 `cost` 프레임까지의 모든 것입니다.
- 프로그램의 질문을 사용자에게 보여 주고 답을 돌려보내기(`elicitation`, `elicitation_response`).
- 메시지와 함께 사진 보내기(`attachments`).
- 같은 `session_id`를 사용해, 서버를 다시 시작한 뒤에도 나중에 대화를 이어 가기.
- 모델과 추론 강도를 읽거나 바꾸기(`model` 또는 `effort`를 지정한 `command`).
- 직접 만든 도구를 프로그램에 제공하기([직접 만든 도구와 지침](#your-own-tools-and-instructions) 참고).

프로그램은 제작사의 것 그대로이며 수정하지 않습니다. 자체 모델, 자체 도구, 자체 파일을 사용합니다. Octomind는 프로그램을 시작하고, 메시지를 전달하고, 프로그램의 말을 변환합니다.

## 설치

`octomind server`를 실행하는 컴퓨터에, 같은 사용자용으로 원하는 프로그램을 설치하세요. 서버는 `PATH`에서 프로그램을 찾고 연결할 때마다 다시 확인하므로, 새로 설치한 프로그램은 다시 시작할 필요가 없습니다.

| 엔진 | 설치 | 테스트를 기록한 버전 |
|--------|---------|--------------------------------------|
| `claude` | `npm install -g @anthropic-ai/claude-code` | 2.1.358 |
| `codex` | `npm install -g @agentclientprotocol/codex-acp` | 2.18.0 |
| `antigravity` | [Antigravity CLI](https://antigravity.google/docs/cli/acp), `agy`로 설치 | 1.6.4 |
| `opencode` | `npm install -g opencode-ai` | 1.19.6 |
| `pi` | `npm install -g @earendil-works/pi-coding-agent pi-acp` | 1.11.0, `pi-acp` 0.0.36 포함 |

`codex-acp`와 `pi-acp`는 어댑터입니다. Codex와 Pi에 다른 프로그램이 말할 수 있는 프로토콜을 제공하는 작은 프로그램입니다. `codex-acp`에는 자체 Codex 사본이 들어 있습니다. 로그인에 `codex` 명령을 쓰려면 `@openai/codex`도 설치하세요. Pi는 Windows에서 엔진으로 동작하지 않습니다.

## 로그인과 결제

프로그램을 쓰는 사람이 요금제 또는 API 키로 제작사에 비용을 냅니다. Octomind는 그 청구에 아무것도 더하지 않고 금액을 볼 수도 없습니다. `session_cost`는 항상 `0`입니다.

해당 컴퓨터의 터미널에서 서버를 실행하는 사용자로 한 번 로그인하세요. 그러면 서버의 모든 세션이 이 로그인을 사용합니다. 또는 `octomind server`의 환경에 키를 넣고 서버를 다시 시작하세요.

| 엔진 | 터미널에서 로그인 | 환경에 넣는 키 |
|--------|-----------------------|------------------------|
| `claude` | `claude auth login` | `ANTHROPIC_API_KEY` |
| `codex` | `codex login` | `CODEX_API_KEY` 또는 `OPENAI_API_KEY` |
| `antigravity` | `agy login --no-browser` | `GEMINI_API_KEY` |
| `opencode` | `opencode auth login` | 사용하는 모델 제공업체의 변수 |
| `pi` | `pi auth login <provider>` | 사용하는 모델 제공업체의 변수 |

Codex의 키는 시작할 때마다 전달되며, Codex는 이를 로그인 파일에 저장합니다. 변수가 없어지면 Octomind는 Codex를 다시 로그아웃하지만, 사용자가 직접 한 로그인은 그대로 둡니다.

제작사에는 자사 프로그램으로 만든 제품에 대한 규칙이 있습니다. 출시하기 전에 읽으세요. 2026년 12월 25일 기준은 다음과 같습니다.

- Anthropic은 각 최종 사용자가 자신의 키나 요금제로 로그인할 것을, 그리고 Claude 사용료를 대신 내거나 재판매하지 않을 것을 요구합니다([Claude Code 법률 페이지](https://code.claude.com/docs/en/legal-and-compliance)).
- OpenAI는 `codex-acp`가 실행하는 Codex app server를 통한 로그인이 상업용 서비스나 호스팅 서비스에서 허용된 적이 없다고 밝힙니다([Codex app server](https://learn.chatgpt.com/docs/app-server)).
- Google은 수정하지 않은 Antigravity를 지원되는 인터페이스로 실행하는 것을 허용하고, 한 사람의 접근 권한을 여러 사용자가 공유하는 것을 금지합니다([Antigravity 약관](https://antigravity.google/terms)).

## 완전한 클라이언트

이 클라이언트에는 Node.js 22 이상만 필요하고 패키지는 필요 없습니다. 설치된 엔진을 나열하고, 지정한 엔진으로 세션을 열고, 메시지를 보내고, 텍스트와 단계를 출력하고, 프로그램의 질문을 사용자에게 묻고, Ctrl+C를 누르면 턴을 중지합니다.

`engine-client.mjs`로 저장하세요.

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

서버를 시작한 다음, 프로그램이 작업할 폴더에서 클라이언트를 실행합니다.

```bash
octomind server --port 8080
```

```bash
node engine-client.mjs
node engine-client.mjs claude "Which files are in this folder?"
```

첫 번째 명령은 설치된 엔진을 출력합니다.

```text
usage: node engine-client.mjs <engine> "<message>"
installed: claude, codex, opencode, pi
```

단계가 하나인 턴은 다음과 같습니다. 텍스트는 모델 대역을 사용한 테스트에서 가져온 것입니다.

```text
I will run it.
> Bash {"command":"echo out-line; echo err-line >&2; pwd","description":"Run a test command"}
  done: out-line
err-line
/tmp/work
It ran.
turn over, tokens so far: 13084
```

이 클라이언트에는 틀리기 쉬운 점이 네 가지 있습니다.

- **엔진 목록은 `observe`에서 옵니다**. `observing` 프레임은 설치된 엔진마다 `engine_<id>_v1`을 나열합니다. `session` 프레임의 응답에도 나열되지만, 그 프레임은 세션을 만듭니다.
- **턴을 끝내는 것은 마지막 텍스트가 아니라 `cost` 프레임입니다**. 실패한 턴은 `error`를 먼저 보내고 `cost`를 보냅니다. 턴이 시작되기 전에 거부된 요청만 `cost`가 없습니다. 그런 `error`에는 `stream_seq`가 없습니다.
- **질문은 턴보다 오래 남을 수 있습니다**. Codex는 답 없이 계속 진행해 턴을 끝낼 수 있습니다. 나중에 보낸 답은 또 다른 턴을 시작하며, 그 턴은 `injected` 프레임으로 열리고 `request_id` 없는 `cost` 프레임으로 끝납니다.
- **`thinking`은 바꾸고 `assistant`는 덧붙입니다**. 외부 엔진의 각 `thinking` 프레임은 지금까지의 현재 생각을 담으며, 마지막 2 KB만 남깁니다. 이 클라이언트는 생각을 생략합니다.

이 클라이언트는 웹 페이지를 열라는 요청처럼 양식이 없는 질문은 거절합니다. 연결이 끊어지면 종료됩니다. 앱은 다시 연결해 `resume`를 보내야 합니다. [스트림 위치와 재개](01-websocket-server.ko.md#stream-position-and-resume)를 참고하세요.

서버에 토큰(`OCTOMIND_SERVER_TOKEN`)이 있으면 연결할 때 전달하세요. 이 두 번째 인수는 Node.js에서 동작하며 브라우저에는 없습니다.

```js
new WebSocket(server, { headers: { Authorization: `Bearer ${token}` } });
```

## 직접 만든 도구와 지침

`session` 프레임의 `role` 필드에 [역할](../usage/06-roles.ko.md)을 지정하세요. 프로그램은 역할에서 두 가지를 받습니다. 프로그램 자체의 지침에 더해지는 역할의 `system` 텍스트와, 역할의 MCP 서버 도구입니다. **MCP**는 Model Context Protocol로, 모델에 도구를 제공하는 공통 방식입니다.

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

호출은 Octomind가 직접 하며, MCP 서버 설정을 프로그램에 넘기지 않습니다. `tool_use`에서 이런 호출에는 도구 이름이 담기고 `server`에 여러분의 서버 이름이 담깁니다. 프로그램 자체 도구의 호출은 거기에 엔진의 id가 담깁니다. Octomind의 내장 도구는 외부 엔진에 제공되지 않습니다.

## 엔진 간 차이

| | Claude Code | Codex | Antigravity | OpenCode | Pi |
|---|---|---|---|---|---|
| `tool`의 이름 | 자체 이름, 예: `Bash` | `shell`, `view`, `edit`, `agent` | `shell`, `view`, `edit`, `agent`, `update_plan` | 자체 이름, 예: `bash` | 자체 이름, 예: `bash` |
| 사용자에게 하는 질문 | 턴이 기다림 | 턴보다 오래 남을 수 있음 | 턴이 기다림 | 테스트에서 없었음 | 테스트에서 없었음 |
| 스스로 시작하는 턴 | 백그라운드 작업 후 | 늦은 답변 후 | 실행해 둔 서버가 끝난 후 | 보고되지 않음 | 보고되지 않음 |
| `cost`의 토큰 수 | 있음 | 있음 | 있음 | 있음 | 테스트에서 항상 0 |
| 직접 만든 도구 한 번 호출의 최대 시간 | 설정된 제한 없음 | 15분 | 3분 | 15분 | 15분 |
| 짧은 턴 한 번 후의 메모리 | 140~145 MB | 250~300 MB | 약 270 MB | 420~620 MB | 116~132 MB |

- Codex와 Antigravity는 단계를 자기 방식으로 설명하므로, Octomind는 흔한 단계에 짧은 이름을 붙입니다. 목록에 없는 단계는 프로그램의 이름을 그대로 둡니다.
- Claude Code에서는 서브에이전트가 아직 작업 중이면 `cost`에 `"pending_work": true`가 붙습니다. 이어서 다른 턴이 옵니다.
- 직접 만든 도구에는 MCP 서버의 `timeout_seconds`도 적용됩니다. Antigravity의 3분은 사용자의 설정으로만 늘릴 수 있습니다.
- `/model`과 `/effort`는 프로그램이 제공하는 값을 받고 나머지는 이름을 밝혀 거부합니다. 어떤 추론 강도가 있는지는 모델에 따라 다릅니다.
- 메모리는 2026년 12월 25일에 Linux에서 측정했습니다.

## 오류

| 오류 | 앱이 해야 할 일 |
|-------|-------------------------|
| `engine_unavailable` | 아무것도 만들어지지 않았습니다. 어떤 프로그램이 없는지 알리거나 다른 엔진을 제안하세요. |
| `engine_sign_in` | 사용자에게 해당 컴퓨터에서 로그인하도록 요청한 다음 메시지를 다시 보내세요. 다음 메시지는 프로그램을 새로 시작해 새 로그인을 읽습니다. 키를 바꿨다면 서버를 다시 시작해야 합니다. |
| `engine_limit` | 메시지를 보여 주고 스스로 재시도하지 마세요. 사용자 자신의 계정 한도가 다 되었습니다. |
| `engine_session_lost` | 새 `session_id`로 새 세션을 시작하세요. 프로그램이 대화를 삭제했으므로 이 세션에 보내는 이후 메시지도 모두 같은 방식으로 실패합니다. |
| `engine_failed` | 프로그램 자체의 말이 담긴 메시지를 보여 주세요. 세션은 계속 쓸 수 있습니다. |
| `elicitation_gone` | 양식을 닫으세요. 이 답을 기다리는 쪽이 더 이상 없습니다. |
| `code` 없음, "is busy processing another request" | 기다렸다가 다시 보내세요. 중지에 반응하지 않은 프로그램을 끝내는 동안, 중지 후 몇 초 동안에도 발생합니다. |

`code`가 없는 오류는 첨부 파일이 없는 경우처럼 요청 자체에 관한 것일 수도 있습니다.

## 제한

- **전체 접근 권한**. 프로그램은 서버 사용자의 권한으로 묻지 않고 명령을 실행하고 파일을 바꿉니다. `OCTOHUB_API_KEY`, `OCTOHUB_API_URL`, `OCTOMIND_SERVER_TOKEN`을 제외한 서버의 환경도 받습니다. 연결할 수 있는 누구나 사용할 수 있습니다. `OCTOMIND_SERVER_TOKEN`을 설정하고 사람마다 서버를 하나씩 실행하며, 컴퓨터에 다른 것이 있으면 컨테이너에서 실행하세요. [프로세스당 주체 하나](01-websocket-server.ko.md#single-principal-per-process)를 참고하세요.
- **세션당 엔진 하나와 폴더 하나**. 둘 다 세션을 만들 때 정해집니다. 모든 `session` 프레임에 같은 `engine`을 보내세요. 어느 하나를 바꾸려면 새 세션을 시작하세요.
- **동영상은 불가**. 사진은 모든 엔진에서 동작하며, 동영상이 있는 메시지는 거부됩니다.
- **실행 중인 프로그램**. 열린 대화마다 자체 프로그램이 있습니다. Octomind는 컴퓨터 메모리의 절반을 이들에게 허용하고 하나당 640 MiB로 계산하므로, 4 GiB 컴퓨터는 세 개를 실행합니다. 메모리를 읽을 수 없는 곳(macOS와 Windows)에서는 한도가 네 개입니다. 한도에 이르면 가장 오래 쉬고 있는 프로그램을 끝내며, 그 대화는 다음 메시지로 이어집니다. 작업 중인 프로그램은 한도를 넘어도 이 때문에 끝내지 않습니다.
- **시작**. 120초 안에 준비되지 않는 프로그램은 턴이 `engine_failed`로 실패합니다.
- **긴 단계**. 단계의 64 KiB보다 긴 텍스트는 앞과 뒤를 남기고, 얼마나 생략했는지 표시합니다.
- **적용되지 않는 Octomind 기능**. 압축, 플러그인, 스킬, 일정, 지출 한도는 Octomind 자체 엔진의 기능입니다. 외부 엔진은 자체에 있는 것을 씁니다.

## 함께 보기

- [WebSocket 서버](01-websocket-server.ko.md): 모든 메시지, 토큰, 재개와 관찰.
- [엔진 추가](../dev/06-adding-an-engine.ko.md): 다른 프로그램을 연결하는 방법.
- [ACP 프로토콜](02-acp-protocol.ko.md): 반대 방향, 편집기나 다른 에이전트가 Octomind를 실행합니다.
- [역할](../usage/06-roles.ko.md)과 [MCP 도구](../usage/07-mcp-tools.ko.md): 세션을 위한 지침과 도구.
