# 엔진 추가: 다른 코딩 프로그램을 Octomind에 연결하기

코딩 프로그램을 연결하면 `octomind server`의 모든 클라이언트가 그 프로그램에서 세션을 실행할 수 있습니다. Agent Client Protocol을 지원하는 프로그램은 Rust 파일 하나, 표의 한 행, 기록한 대화, 테스트만 필요하며 클라이언트는 바꿀 필요가 없습니다.

**엔진**이란 세션에 응답하는 프로그램입니다. Octomind도 하나의 엔진이며, Claude Code, Codex, Antigravity, OpenCode, Pi 다섯 가지 외부 엔진을 구동합니다. 클라이언트가 이들에게서 보는 것은 [외부 엔진](../integration/06-outside-engines.ko.md)에 있습니다.

**Agent Client Protocol (ACP)**은 프로그램의 입력과 출력으로 주고받는 JSON-RPC입니다. 여기서는 Octomind가 클라이언트이고 프로그램이 에이전트입니다. 편집기가 `octomind acp`를 실행할 때는 반대이며, 그 코드는 `src/acp/`에 있고 이 페이지와는 관계가 없습니다.

## 각 부분의 연결

```mermaid
flowchart LR
    client["App"] <-->|"WebSocket frames"| session["Session<br/>engine_session.rs"]
    session <-->|"requests, events"| driver["Driver<br/>acp/ or claude.rs"]
    driver <-->|"the program's own protocol<br/>over stdin and stdout"| program["Coding program"]
    session --> translate["Translator<br/>translate.rs"]
    program -->|"starts"| pipe["octomind engine-tools"]
    pipe <-->|"local socket"| tools["Tool server<br/>tools.rs"]
```

| 부분 | 파일 | 알고 있는 것 |
|------|------|---------------|
| 엔진 표 | `src/engine/mod.rs` | 각 엔진의 id, 이름, 프로그램, 그리고 어떤 드라이버가 실행하는지. 세션과 드라이버 사이에 오가는 `Launch`, `Request`, `Event`도 정의 |
| 프로세스 | `src/engine/process.rs` | 프로그램의 시작과 종료, 환경, 오류 출력의 마지막 줄 |
| ACP 드라이버 | `src/engine/acp/mod.rs` | 모든 ACP 프로그램이 공유하는 프로토콜 |
| 방언 | `src/engine/acp/<id>.rs` | ACP 프로그램 하나가 자기 방식대로 하는 것 |
| Claude Code 드라이버 | `src/engine/claude.rs` | Claude Code 고유의 JSON 줄 스트림 |
| 변환기 | `src/engine/translate.rs` | 이벤트를 클라이언트가 아는 프레임으로 변환. 텍스트를 잇고 긴 단계를 줄임 |
| 도구 서버 | `src/engine/tools.rs` | 세션의 MCP 서버 도구를 프로그램에 제공 |
| 세션 | `src/websocket/engine_session.rs` | 턴, 중지, 재개, 쉬는 프로그램, 디스크의 기록 |

어떤 프로그램이 실행 중인지는 드라이버나 방언만 알 수 있습니다. 새 프로그램 때문에 변환기나 세션을 바꿔야 할 것처럼 보이면, 보고하는 이벤트가 잘못되었을 가능성이 큽니다.

턴은 다음과 같이 진행됩니다.

1. 세션이 `Launch`로 프로그램을 시작합니다. 폴더, 지침, 도구 서버, 모델, 추론 강도, 그리고 이어 갈 대화가 있으면 그 id를 담습니다.
2. `Request::Prompt`를 보냅니다.
3. 드라이버가 `Event`를 보고합니다. `Text`, `Thought`, `Step`, `Question`입니다. `Step`는 항상 지금 상태 그대로 전체를 보냅니다.
4. `Event::TurnEnded`가 결과와 토큰을 담아 턴을 닫습니다. 세션이 `cost` 프레임을 보냅니다.

드라이버는 프로그램이 대화를 디스크에 저장하면 `Event::Conversation`을 보냅니다. 그때부터 세션은 언제든 프로그램을 끝내고 나중에 그 id로 이어 갈 수 있습니다.

도구는 모든 프로그램에 같은 방식으로 전달됩니다. 프로그램은 `octomind engine-tools`를 로컬 MCP 서버로 시작합니다. 이 명령은 실행 중인 서버에 바이트를 전달할 뿐이며, 호출은 서버가 합니다. 서버의 주소와 비밀 토큰은 이 명령의 환경에 있습니다.

## 프로그램이 할 수 있어야 하는 것

| 요구 사항 | 이유 |
|-------------|-----|
| 여러 턴에 걸쳐 stdin으로 메시지를 받고 stdout으로 답하기 | 프로그램 하나가 쉬고 있고 그 메모리가 필요해질 때까지 대화 하나를 담당합니다 |
| 플래그, 설정, 모드로 허락을 묻지 않고 작업하기 | 답할 사람이 없을 수 있습니다. 그래도 물으면 사용자에게 질문이 전달됩니다 |
| 시작할 때 로컬 MCP 서버와 추가 지침 받기 | 둘 다 세션에 속합니다. 사용자 자신의 설정에 써서는 안 됩니다 |
| 턴이 끝나면 알리기 | 모든 클라이언트가 `cost` 프레임을 기다립니다 |
| 5초 안에 턴 중지하기 | 그 뒤에는 Octomind가 프로그램을 끝냅니다 |
| 새 프로세스에서 id로 대화 이어 가기 | 쉬는 프로그램은 끝내며 서버는 다시 시작됩니다 |
| 로그인 누락과 한도를 다 쓴 계정을 다른 오류와 구별해 알리기 | 클라이언트는 각각 다른 해결 방법을 제시합니다 |
| 120초 안에 첫 메시지를 받을 준비하기 | 그 뒤에는 턴이 실패합니다 |
| stdin이 닫히면 종료하기 | 3초를 주고, 이후 프로세스를 끝냅니다 |

이 중 하나가 없는 프로그램도 옵션이나 작은 어댑터로 보완하면 동작할 수 있습니다. Pi는 ACP로 도구와 지침을 받을 방법이 없으므로, `acp/pi.rs`는 이를 추가하는 실행 스크립트를 통해 Pi를 시작합니다.

## ACP를 지원하는 프로그램의 단계

### 1. 방언 작성

`Dialect`를 구현하는 타입이 있는 `src/engine/acp/<id>.rs`를 만들고, `src/engine/acp/mod.rs` 맨 위에 모듈을 선언합니다. `opencode.rs`가 가장 짧아 출발점으로 좋습니다. 다음 네 가지 메서드에는 기본값이 없습니다.

| 메서드 | 반환할 것 |
|--------|----------------|
| `prepare` | 명령에 인수, 환경, 파일을 추가합니다. 실행 중에 파일이 필요하면 `TempPath`를 반환합니다. 파일은 프로그램이 끝나면 삭제됩니다. `src/engine/mod.rs`의 `instructions_file`은 지침을 파일에 씁니다 |
| `effort_option` | 추론 강도에 대한 프로그램 설정의 id |
| `describe` | 단계의 이름, MCP 서버, 인수. 우리 도구는 서버로 `octo`(`SERVER_NAME`)를 반환해 클라이언트가 실제 서버를 보게 합니다 |
| `failure_kind` | 프로그램이 보고하는 오류에 대해 `SignIn`, `Limit`, `SessionLost` 또는 `None` |

클라이언트는 아는 이름에 자체 라벨을 보여 줄 수 있습니다. 그래서 Codex와 Antigravity는 해당하는 것을 `shell`, `view`, `edit`, `agent`로 보고하고, Claude Code, OpenCode, Pi는 자체 도구 이름을 유지합니다.

나머지는 기록에서 기본값이 틀렸다고 확인된 경우에만 재정의합니다.

| 메서드 | 프로그램이 다음과 같을 때 재정의 |
|--------|------------------------------|
| `takes_system_prompt` | 대화를 여는 요청에서 지침을 받음 |
| `session_meta` | 그 요청의 `_meta`에 자체 내용을 원함 |
| `sign_in` | 환경의 키를 쓰라고 알려 줘야 함 |
| `startup_text` | 첫 답변 전에 자기 자신을 소개하는 텍스트를 보냄 |
| `can_resume` | `session/load`는 있지만 `session/resume`이 없음 |
| `full_access_mode` | 세션 모드로 전체 접근 권한을 얻음 |
| `output_meta`, `raw_output` | 단계의 출력을 내용이 아닌 다른 곳에 넣음 |
| `exit_code` | 실패한 명령을 완료로 보고함 |
| `was_stopped` | 중지된 명령을 완료로 보고함 |
| `failure_in_text` | 오류를 답변의 일부로 보고함 |
| `output_includes_thought` | 생각을 출력 토큰으로 셈 |
| `turn_running` | 스스로 시작한 턴의 시작과 끝을 알림 |
| `own_turn_silence` | 그런 턴을 알리지 않고 시작함 |
| `outlives_turn` | 단계가 계속되는 동안 턴을 끝냄 |
| `unnamed_text_is_remark` | 어댑터의 말을 메시지 id 없는 텍스트로 보냄 |

각 재정의에는 이유를 주석으로 적으세요. 프로그램의 다음 버전에서는 필요 없게 될 수 있습니다.

### 2. 행 추가

`src/engine/mod.rs`의 `ENGINES`에 엔진을 추가합니다.

```rust
Engine {
	id: "opencode",
	name: "OpenCode",
	programs: &["opencode"],
	driver: Driver::Acp(&acp::opencode::OpenCode),
},
```

`id`는 통신과 세션 기록에 들어가므로 나중에 바꿀 수 없습니다. `name`은 사람이 오류에서 읽는 이름입니다. `programs`의 첫 항목이 시작되며, 엔진이 설치된 것으로 간주되려면 모두 `PATH`에 있어야 합니다. 기능 `engine_<id>_v1`, `session`에서의 확인, 오류는 이 행에서 따라옵니다.

### 3. 대화 기록

테스트는 프로그램과의 대화를 재생합니다. 프로그램에서 직접 기록하세요. 어댑터가 보내는 것은 문서와 다른 경우가 많습니다.

다음을 `record.mjs`로 저장합니다. 프로그램을 실행하고 양방향의 모든 줄을 기록합니다.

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

전용 폴더에 프로그램 이름의 스크립트(예: `/tmp/record/codex-acp`)를 넣고 실행 가능하게 만듭니다.

```sh
#!/bin/sh
exec node /tmp/record.mjs /tmp/codex-shell.jsonl /usr/local/bin/codex-acp "$@"
```

그 폴더를 `PATH` 맨 앞에 두고 서버를 시작한 뒤, [통합 가이드의 클라이언트](../integration/06-outside-engines.ko.md#a-complete-client)로 메시지를 보냅니다.

```bash
PATH="/tmp/record:$PATH" octomind server
```

결과에서 `>`는 Octomind가 보낸 줄, `<`는 돌아온 줄입니다.

```text
> {"jsonrpc":"2.0","id":"…","method":"session/prompt","params":{"sessionId":"…","prompt":[{"type":"text","text":"steps"}]}}
< {"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"…","update":{"sessionUpdate":"tool_call",…}}}
```

기록을 `tests/fixtures/engines/`에 추가하기 전에 한 줄씩 읽으세요. 키, 토큰, 계정 이름, 컴퓨터의 경로를 제거하고 모델 목록 같은 긴 목록은 줄입니다. 테스트에 필요한 줄은 바꾸지 않고 순서대로 둡니다.

`src/engine/acp/mod_tests.rs`의 공용 테스트는 모든 프로그램에 다음 파일을 요구합니다.

| 파일 | 요청한 내용 |
|------|----------------|
| `<id>-shell.jsonl` | `echo out-line; echo err-line >&2; pwd` 실행 |
| `<id>-fail.jsonl` | `boom`을 쓰고 코드 3으로 끝나는 명령 실행 |
| `<id>-edit.jsonl` | `one`, `two`, `three` 줄이 있는 `notes.txt`를 쓰고, 읽고, 한 줄 바꾸기 |
| `<id>-mcp.jsonl` | `spike`라는 MCP 서버의 도구 `spike_echo`를 `{"text":"hello mcp"}`로 호출 |
| `<id>-quota.jsonl` | 한도를 다 쓴 계정으로 아무 메시지 |

프로그램이 할 수 있는 다른 것도 기록하세요. 질문, 중지된 턴, 거부된 키, 생각, 턴 뒤에도 계속되는 명령 등입니다. 거부된 키나 빈 계정을 원하는 대로 만들려면, 프로그램이 제작사 API처럼 답하는 작은 로컬 서버를 가리키게 하세요.

### 4. 테스트 추가

- `src/engine/acp/mod_tests.rs`의 `PROGRAMS`에 프로그램을 추가합니다. 위의 다섯 가지 기록이 이 프로그램에도 실행됩니다.
- 재정의한 메서드마다, 그것이 필요했던 기록으로 테스트를 추가합니다.
- `src/engine/mod_tests.rs`의 id 목록을 갱신합니다.

```bash
cargo test engine
```

`src/websocket/engine_session_tests.rs`의 세션 자체 테스트는 `claude`와 `codex-acp`의 대역 스크립트인 `tests/fixtures/engine_stub.py`를 씁니다. 새 ACP 프로그램은 거기에 추가할 것이 없습니다.

### 5. 프로그램 시험

직접 빌드한 서버를 실제 프로그램과 클라이언트로 실행합니다. 메시지를 보내고, 파일을 바꾸게 하고, 명령 도중에 중지하고, 서버를 다시 시작해 같은 세션에 다른 메시지를 보내고, MCP 서버의 도구를 호출하고, 로그인 없이도 한 번 시작해 보세요. 기록에는 타이밍도, 재시작이 하는 일도 나타나지 않습니다.

## 자체 드라이버

ACP를 쓸 수 없거나 허용되지 않으면 프로그램에 자체 드라이버가 필요합니다. 지금까지는 Claude Code가 유일한 경우입니다. 그 ACP 어댑터는 Anthropic의 Agent SDK 위에 만들어졌고, Anthropic은 다른 제품이 승인 없이 [그 SDK](https://code.claude.com/docs/en/agent-sdk/overview)를 통해 Claude 요금제 로그인을 제공하는 것을 허용하지 않습니다. 그래서 Octomind는 Claude Code를 스트리밍 모드로 직접 실행합니다.

이런 드라이버는 `claude.rs` 옆의 모듈로, 두 함수, `Driver`의 변형 하나, `Engine::run`의 각 분기를 가집니다.

- `prepare`는 명령에 인수, 환경, 파일을 추가합니다.
- `converse`는 요청과 프로그램 출력 중 하나가 끝날 때까지 읽고 이벤트를 보냅니다.

이벤트는 ACP와 같습니다. 드라이버는 다음도 해야 합니다.

- 프로그램이 준비되지 않으면 `START_TIMEOUT`으로 실패하기.
- 각 `Request::SetModel`과 `Request::SetEffort`에 한 번씩 답하기.
- 아무도 요청하지 않은 턴의 이벤트보다 먼저 `Event::TurnStarted` 보고하기.
- 프로그램이 출력을 닫으면 `Ended::Silent` 반환하기. 그러면 세션이 오류 출력의 마지막 줄을 보여 줍니다.

다른 클라이언트도 쓸 수 있다면 대신 ACP 어댑터를 작성하세요.

## 체크리스트

- [ ] 프로그램 이름을 언급하는 코드는 방언이나 드라이버뿐입니다.
- [ ] 대화를 이어 갈 때를 포함해 시작할 때마다 전체 접근 권한을 설정합니다.
- [ ] 사용자 자신의 설정에는 아무것도 쓰지 않으며, 도구 서버의 토큰을 명령 인수에 넣지 않습니다. 인수는 컴퓨터의 모든 사용자가 읽을 수 있습니다.
- [ ] 로그인 누락, 한도를 다 쓴 계정, 잃어버린 대화는 각각 자체 코드를 반환합니다.
- [ ] 실패한 명령은 종료 코드가 있는 실패한 단계가 됩니다.
- [ ] 중지하면 5초 안에 턴이 끝나고, 다음 메시지가 동작합니다.
- [ ] 우리 도구 호출은 몇 분이 걸릴 수 있습니다. 프로그램에 제한이 있으면 늘립니다.
- [ ] 턴 후 프로그램의 메모리를 측정했습니다. 640 MiB보다 크면 `src/websocket/engine_session.rs`의 `ENGINE_MEMORY_KIB`를 늘립니다.
- [ ] 다섯 가지 기록과 테스트가 들어 있고 비공개 데이터는 없습니다.
- [ ] [WebSocket 서버](../integration/01-websocket-server.ko.md#outside-engines)와 [외부 엔진](../integration/06-outside-engines.ko.md)의 표에 프로그램이 있습니다.

## 함께 보기

- [아키텍처](02-architecture.ko.md): 소스 트리에서 엔진의 위치.
- [소스에서 빌드하기](01-building-from-source.ko.md): 빌드, 테스트, 검사.
- [WebSocket 서버](../integration/01-websocket-server.ko.md): 변환기가 만드는 프레임.
- [Agent Client Protocol](https://agentclientprotocol.com): 프로토콜 자체의 사이트.
