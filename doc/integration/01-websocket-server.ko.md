# 원격 AI 에이전트 세션용 WebSocket 서버

Octomind의 WebSocket 서버를 사용해 웹 클라이언트, 봇, 자동화 도구에서 JSON 프레임으로 원격 AI 에이전트 세션을
실행합니다. 서버 설정, 클라이언트 예제, 문제 해결을 다룹니다.

## 빠른 시작

```bash
# Start server
octomind server --host 127.0.0.1 --port 8080

# Connect with websocat
websocat ws://127.0.0.1:8080
```

연결하면 서버가 환영 `status` 프레임을 보냅니다. 세션을 만들거나 재개하고 세션 status를 기다린 뒤 프롬프트를
보냅니다. `websocat`에서는 다음 JSON 객체를 각각 별도의 줄로 입력하십시오.

```json
{"type":"session","request_id":"create-1","session_id":"my-session"}
```

`Session created: my-session` 또는 `Session resumed: my-session` 이후:

```json
{"type":"message","request_id":"message-1","session_id":"my-session","content":"Explain src/main.rs"}
```

`session` 프레임은 세션을 준비하고, 예약 결과와 위임 결과를 전달하는 백그라운드 작업을 시작합니다. `message`와
`command`로 기존 세션을 직접 로드할 수도 있지만, 없는 세션을 만들지는 않습니다.

## 서버 시작

```bash
octomind server --host 127.0.0.1 --port 8080 --sandbox
```

| 플래그 | 기본값 | 설명 |
|------|---------|-------------|
| `TAG` | `default` (`assistant`) | 에이전트 이름(예: `developer`) 또는 로컬 역할 이름 |
| `--host` | `127.0.0.1` | 바인드 주소 |
| `--port`, `-p` | `8080` | 포트. `0`은 빈 포트를 선택하며, 시작 줄 `WebSocket server started on ws://<addr>`에 바인드된 주소가 출력됩니다 |
| `--sandbox` | 설정 `sandbox` (`false`) | 파일 시스템 쓰기를 현재 작업 디렉터리와 `~/.local/share`, `~/.npm`, 임시 폴더 같은 몇몇 다른 경로로 제한 |
| `--allow-origin` | 없음 | 연결을 허용할 브라우저 origin. 반복 가능 |

| 환경 변수 | 설명 |
|-------------|-------------|
| `OCTOMIND_SERVER_TOKEN` | 모든 핸드셰이크가 `Authorization: Bearer <token>`으로 제시해야 하는 공유 비밀. 설정하지 않으면 인증 없음. 환경 변수로만 지정하므로 `ps`에 나타나지 않습니다 |
| `OCTOMIND_MEDIA_ROOT` | `message` 첨부 파일을 읽는 위치(기본값 `/home/octo/.octomind/media`) |

Unix에서는 실행 중인 프로세스가 Octomind 0.80.2 이상인지 확인하십시오. 이전 버전은 SIGHUP에 종료될 수 있습니다.
그런 다음 설정을 저장한 뒤 서버 프로세스에 `kill -HUP <pid>`를 보냅니다. 연결은 유지되고 진행 중인 턴은 기존 설정을
유지하며, 새 세션과 이후 턴은 수락된 변경을 사용합니다. 리스너 주소, 허용 origin, 연결 토큰은 여전히 재시작이
필요합니다. [설정 다시 로드](../usage/03-configuration.ko.md#실행-중인-프로세스-다시-로드unix)를 참고하십시오.

## 인증

자신을 위해 서버를 생성하는 임베더(데스크톱 앱, 편집기)는 `OCTOMIND_SERVER_TOKEN`을 실행마다 다른 무작위 비밀로
설정하고 모든 연결에서 보내야 합니다.

```bash
OCTOMIND_SERVER_TOKEN="$(openssl rand -hex 16)" octomind server --port 0
```

```
GET / HTTP/1.1
Authorization: Bearer <OCTOMIND_SERVER_TOKEN>
```

올바른 토큰이 없는 핸드셰이크는 환영 프레임 전에 `HTTP 401`로 거부됩니다. 아래의 `Origin` 확인이 먼저
실행됩니다. origin이 `--allow-origin`에 없는 브라우저 페이지는 무엇을 보내든 `403`으로 거부되며, 허용 목록의
origin도 토큰이 필요하고 없으면 `401`을 받습니다.

## 브라우저 origin

루프백에서 수신하는 것만으로는 브라우저의 웹 페이지가 연결하는 것을 막지 못하므로, 서버는 핸드셰이크 중에 브라우저
origin을 확인합니다. 수락된 연결은 설정한 도구를 사용하고 세션 응답을 읽을 수 있습니다.

따라서 서버는 `--allow-origin`에 없는 `Origin` 헤더가 있는 핸드셰이크를 환영 프레임 전에 `HTTP
403`으로 거부합니다.

```bash
octomind server --allow-origin http://localhost:3000 --allow-origin https://dashboard.example.com
```

origin은 브라우저가 보낸 그대로(스킴, 호스트, 포트, 끝 슬래시 없음) 정확히 일치해야 합니다. 네이티브 클라이언트
(`websocat`, 아래의 Python 예제, Origin 헤더 없이 설정한 클라이언트)는 `Origin` 헤더를 보내지 않으며 설정 없이
연결됩니다.

## 프로세스당 주체 하나

서버에는 사용자 개념이 없습니다. 프로세스 하나는 신원 하나를 담당합니다. 설정, MCP 서버 프로세스, OAuth 토큰은
프로세스 전역이며 모든 세션이 공유하므로, 모든 세션의 모든 도구 호출이 같은 자격 증명으로 나갑니다.
`session_id`는 암호가 아니라 이름일 뿐입니다. 어떤 연결이든 어떤 세션이든 재개할 수 있습니다.

여러 사용자를 서비스하려면 사용자마다 프로세스 하나를 실행하고 프로세스마다 별도의 `OCTOMIND_DATA_DIR`을
주십시오. 지원하는 모든 플랫폼에서 설정, OAuth 상태, 세션, 로그, 캐시가 분리됩니다. 미디어는 별도의 루트를
사용하므로 호스트를 공유할 때는 `OCTOMIND_MEDIA_ROOT`도 설정하십시오. 파일 시스템 격리가 필요하면 별도의 OS
신원이나 컨테이너를 사용하십시오. 런타임 소켓 디렉터리는 `OCTOMIND_DATA_DIR`이 아니라 OS 사용자 기준입니다.

```bash
OCTOMIND_DATA_DIR="$HOME/.octomind-alice" OCTOMIND_MEDIA_ROOT="$HOME/.octomind-alice/media" \
  octomind server --port 8081
```

## 로깅

로그는 `OCTOMIND_DATA_DIR` 아래 `logs/websocket-debug.log`에 기록됩니다. 재정의가 없으면 데이터 루트는
macOS/Linux에서 `~/.local/share/octomind`, Windows에서 `%LOCALAPPDATA%/octomind`입니다. 파일은 시작 시 엽니다.
설정 `log_level`의 기본값은 `"info"`이며 `RUST_LOG`가 트레이싱 필터를 재정의합니다. 트레이싱 필터는 현재 설정의
`"none"`을 포함해 인식하지 못하는 값을 `info`로 매핑합니다. 트레이싱을 끄려면 `RUST_LOG=off`를 사용하십시오.

```bash
RUST_LOG=debug octomind server
```

디버그 로깅을 계속 켜 두려면 데이터 루트의 `config/config.toml`에 다음 최상위 키를 설정합니다.

```toml
log_level = "debug"
```

## 프로토콜

통신은 WebSocket을 통한 JSON 메시지를 사용합니다.

### 클라이언트에서 서버로

**세션 생성**(자동 이름):

```json
{
  "type": "session",
  "request_id": "req-003"
}
```

**세션 생성**(이름 지정 또는 재개):

```json
{
  "type": "session",
  "request_id": "req-004",
  "session_id": "my-session",
  "cwd": "/home/me/projects/app",
  "role": "developer",
  "capabilities": ["elicitation_v1"]
}
```

`session_id`는 선택 사항입니다. 생략하면 자동 이름 세션을 만듭니다. 이름을 주면 서버는 데이터 디렉터리의
`sessions/<session_id>.jsonl.zst`가 있으면 그 디스크 세션을 재개하고, 없으면 그 이름으로 새 세션을 만듭니다.
`status` 응답이 둘을 구분합니다. `"Session created: <id>"`와 `"Session resumed: <id>"`입니다(`session` 메시지는
AI 호출을 하지 않습니다).

`cwd`는 선택 사항이며 세션이 실행되는 기존 절대 디렉터리입니다. octomind가 작업 디렉터리에서 해석하는 모든 것
(`AGENTS.md`, `.agents/`(가드레일, 스킬, 도구), MCP 서버가 상태 범위를 정하는 프로젝트 ID)이 이를 따릅니다. 세션에
저장되지 않으므로 바인드마다 보내십시오. 서버 하나가 여러 디렉터리의 세션을 동시에 호스팅할 수 있습니다.
`--sandbox`에서는 쓰기가 서버 자체의 실행 디렉터리(와 일반 데이터·임시 경로)로 제한되므로 세션 디렉터리를 그 아래에
두십시오.

`role`은 선택 사항입니다. 이 바인드가 **만드는** 세션이 서버 역할 대신 사용할 에이전트 태그나 역할 이름입니다.
태그는 이 세션에 대해서만 해석하고(해당 MCP 서버를 시작) 고정되며, 나중에 재개해도 유지됩니다. 재개한 세션은 바인드
내용과 관계없이 원래 역할을 유지합니다. `role` 명령으로 바꾸십시오. 해석에 실패한 역할은 `error`를 반환하고 아무것도
만들지 않습니다.

`engine`은 선택 사항입니다. 이 바인드로 **만드는** 세션을 실행할, 서버 컴퓨터에 있는 다른 코딩 프로그램을 `claude`처럼
지정합니다. [외부 엔진](#외부-엔진)을 참고하세요.

`resume`은 선택 사항입니다. 이 세션의 출력을 읽다가 연결이 끊긴 클라이언트가 보내는
`{"stream": "<id>", "after": <stream_seq>}`입니다. [스트림 위치와 재개](#스트림-위치와-재개)를 참고하십시오.

`max_cost`는 선택 사항입니다. 턴마다 따로 적용하는 USD 지출 한도이며 `0`보다 커야 합니다. 한도를 넘으면 턴은 다음 모델 요청 전에 멈추고
`cost` 프레임에 `end_reason`이 담깁니다. 다음 `message`는 새 한도로 응답합니다. 이 세션에서는 `max_request_spending_threshold`를 대신합니다.
바인드할 때마다 보내세요. 값이 없는 바인드는 한도를 해제합니다. 위임 에이전트 실행을 포함해 이미 진행 중인 요청은 중단하지 않습니다.

`skills`는 선택 사항입니다. 첫 메시지부터 활성화할 스킬 이름입니다. 같은 이름으로 다시 바인드해도 계속 활성 상태입니다. 불러올 수 없는 이름이
있으면 바인드가 `Skill <name> not found`로 거부됩니다.

실행 중인 턴에 붙는 바인드는 `max_cost`와 스킬을 바꾸지 않습니다. 외부 프로그램(`engine` 필드)이 실행하는 세션은 두 필드를 모두 거부합니다.

`capabilities`는 선택 사항이며 이 클라이언트가 구현한 기능을 알립니다. 바인드마다 보내십시오.

- `elicitation_v1`: 클라이언트가 MCP 서버의 질문에 답합니다(아래 [MCP elicitation](#mcp-elicitation) 참고). 없으면
  세션이 질문을 거절합니다. 세션 출력을 소유한 연결에 속합니다.
- `commands_v1`: 바인드 ack에 세션이 실행할 수 있는 슬래시 명령을 `commands`에 나열합니다(아래 참고).

`resume`이 있는 바인드는 세션 출력을 가져갑니다. 이후 세션이 만드는 모든 프레임은 다른 연결이 시작한 턴의 나머지를
포함해 이 연결로 갑니다. `resume`이 없는 바인드는 살아 있는 연결이 출력을 소유하지 않을 때만(소유자 연결 해제)
가져갑니다. 그렇지 않으면 이 연결이 `message`나 `command`를 보낼 때까지 출력은 그대로이며, 그 뒤 해당 턴을
읽습니다.

**Cancel** — 세션의 실행 중인 턴을 중지합니다.

```json
{"type": "cancel", "request_id": "req-005", "session_id": "my-session"}
```

서버는 어떤 연결에서든 턴이 실행되는 동안 `cancel` 프레임을 읽고 즉시 확인 응답합니다. 턴은 Ctrl+C처럼 멈추고 평소의
`cost` 프레임으로 끝나며 `"cancelled": true`가 담깁니다(`error` 프레임 없음). 세션이 스스로 시작한 턴(스케줄, 위임
결과)도 멈춥니다. 실행 중인 턴이 없으면 ack가 유일한 응답입니다.

**Close** — 서버 메모리에서 세션을 내립니다.

```json
{"type": "close", "request_id": "req-006", "session_id": "my-session"}
```

**Elicitation response** — MCP 서버의 질문에 답합니다([MCP elicitation](#mcp-elicitation) 참고).

```json
{"type": "elicitation_response", "request_id": "req-007", "session_id": "my-session", "id": "e1", "result": {"action": "accept", "content": {"size": "L"}}}
```

장시간 실행하는 서버는 바인드한 모든 세션을 메모리에 유지합니다. `close`는 세션과 모든 세션 범위 상태(스케줄과
백그라운드 작업 포함)를 버리고, `data`가 `{"command_type": "close", "was_loaded": true|false}`인 `status`로
응답합니다. 세션 로그는 디스크에 남으므로 나중의 `session` 바인드가 재개합니다. 세션이 턴을 실행하는 동안에는 busy
`error`로 거부합니다.

`message`와 `command` 프레임에는 확립된 세션이 필요합니다. 메모리에도 디스크에도 없는 `session_id`로 보내면 다음을
반환합니다.

```json
{
  "type": "error",
  "message": "Session not found: my-session. Send a \"session\" message first to create or resume a session."
}
```

서버는 `message`/`command` 프레임으로 세션을 자동 생성하지 않습니다.

**Message** — 사용자 입력을 보냅니다.

```json
{
  "type": "message",
  "request_id": "req-001",
  "session_id": "my-session",
  "content": "Explain the auth module"
}
```

**Command message** — 세션 명령을 실행합니다.

```json
{
  "type": "command",
  "request_id": "req-002",
  "session_id": "my-session",
  "command": "mcp",
  "args": ["list"]
}
```

`request_id`는 모든 클라이언트 프레임에서 선택 사항입니다. 있으면 서버가 즉시 `ack` 프레임과 검증 오류에 그대로
돌려주므로, 클라이언트는 순서에만 의존하지 않고 수락/거부된 입력을 연결할 수 있습니다.

**첨부 파일이 있는 메시지** — 미디어를 별도로 업로드하고 불투명 ID로 참조합니다.

```json
{
  "type": "message",
  "session_id": "my-session",
  "content": "What is wrong with this screenshot?",
  "attachments": [
    {"id": "AbCdEf0123456789GhIjKlMn", "kind": "image", "media_type": "image/png", "name": "screenshot.png", "size": 1234}
  ]
}
```

`attachments`는 선택 사항입니다. 첨부가 하나라도 있으면 `content`는 비어 있을 수 있습니다. `kind`는 `image`,
`video`, `audio`입니다. `id`는 정확히 24자의 ASCII 영숫자이며 경로로 해석하지 않습니다. 서버는 미디어 루트
(`OCTOMIND_MEDIA_ROOT`, 기본값 `/home/octo/.octomind/media`)에서 이름이 `<id>.`로 시작하는 파일을 찾습니다.
작성자는 파일을 `<id>.<ext>`로 저장해야 합니다. 형식 감지와 Files UI에서의 탐색에 확장자가 필요하며, 그런 파일이
정확히 하나여야 합니다. 일치하는 것이 없거나 여럿이면 오류입니다. 파일은 일반 파일이어야 합니다(심볼릭 링크는
거부). 파일을 열기 전에 서버는 세션 모델이 요청한 모달리티(`image`는 비전, `video`는 영상)를 지원하는지 확인하고,
아니면 메시지 전체를 `error` 프레임으로 거부합니다. `audio` 첨부는 읽기 가능 여부만 검증하며 아직 모델에 전달하지
않습니다.

이미지 예제를 준비하려면 `screenshot.png`라는 실제 PNG를 현재 디렉터리에 두고, 직접 관리하는 미디어 루트로
시작합니다(위 JSON의 `size`는 설명용 메타데이터이며 서버는 실제 파일을 읽습니다).

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/AbCdEf0123456789GhIjKlMn.png"
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" octomind server
```

`command`는 앞의 `/`를 **뺀** 슬래시 명령 이름입니다(전체 목록은 [세션
명령](../reference/02-session-commands.ko.md)). `args`는 선택 사항입니다. 명령 채널은 인식하는 명령만 받습니다. 알 수 없는
명령은 `error` 프레임을 반환하며 자유 텍스트 AI 입력으로 취급하지 **않습니다**. 그럴 때는 `message` 프레임을
사용하십시오.

`done` 명령(`/done`)은 대화를 압축하고 데이터를 담은 `status` 프레임(`"Conversation
compressed"` 또는 `"Nothing to compress"`)으로 응답합니다. 인수가 있으면 이어 붙인 텍스트를 후속 사용자 메시지로
처리합니다.

```json
{"type":"command","session_id":"my-session","command":"done","args":["Summarize the remaining work"]}
```

**Observe** — 연결을 서버의 모든 세션에 대한 읽기 전용 관찰자로 만듭니다([관찰자 연결](#관찰자-연결) 참고).

```json
{"type": "observe", "sessions": [{"session_id": "my-session", "stream": "3f9a0c6e2b7d41e8a5c09d6f1b2e7a34", "after": 41}]}
```

`sessions`는 선택 사항입니다. 이전 관찰자 연결이 읽기를 멈춘 위치를 세션별 표시 하나로 알립니다. `observe`에는
`ack`가 아니라 `observing` 프레임으로 응답합니다.

### 동시성

연결 하나는 클라이언트 프레임을 한 번에 하나씩 처리합니다. 실행 중에 보낸 프레임은 기다렸다가 순서대로 실행됩니다.
예외는 `cancel`, `run_log`, `elicitation_response`, `oauth_response`, `oauth_start`로, 프레임 실행 중에도 즉시 처리합니다.
`run_log`는 부모 세션 잠금을 잡지 않습니다.
연결 간에는, 세션이 다른 요청이나 inbox 작업을 처리하는 동안 세션별 잠금이 `message`나 `command`를 거부합니다.

```json
{
  "type": "error",
  "message": "Session 'my-session' is busy processing another request. Please wait.",
  "request_id": "req-001"
}
```

busy 오류는 거부한 프레임의 `request_id`를 돌려줍니다(프레임에 없었으면 생략).

서버 전체에서 처리 중인 요청이 너무 많으면([전송 한도](#전송-한도) 참고) 메시지는
`WebSocket server is busy processing another request. Please wait.`이고 오류에 `"code": "server_busy"`가
있습니다. 거부된 프레임은 실행되지 않았으니 나중에 다시 보내십시오.

다음 요청을 보내기 전에 완료를 기다리십시오. AI 턴은 실패하거나(먼저 `error` 프레임) 중지되어도 `cost`로 끝납니다.
명령은 `data`를 담은 `status`나 `error`로 끝납니다. 인수가 있는 `done`은 후속 AI 턴 전에 명령 status를 보내므로 그
턴의 `cost`도 기다리십시오. 턴이 시작되기 전에 거부된 `message`(알 수 없거나 바쁜 세션, 읽을 수 없는 첨부)는
`request_id`를 담은 `error`로 끝나며 cost 프레임이 없습니다. 서로 다른 세션의 동시 작업에는 별도의 연결을
사용하십시오.

턴은 시작한 연결에 의존하지 않습니다. 그 클라이언트가 연결을 끊어도 턴은 계속 실행되고, 프레임은 세션의 다음 바인드를
위해 보관됩니다([스트림 위치와 재개](#스트림-위치와-재개) 참고). 끝날 때까지 세션의 다른 프레임은 busy 오류를
받습니다. 한 번에 한 연결이 세션 출력을 소유합니다. 이후 바인드가 가져가지 않는 한(위의 `resume` 참고), 현재 턴을
시작한 `message`나 `command`의 연결입니다. 백그라운드 턴(스케줄, 위임 결과)은 그 소유자에게 스트리밍되며, 출력을
소유한 연결이 없으면 보관만 됩니다.

### 서버에서 클라이언트로

서버는 검증된 JSON 프레임을 디스패치하기 전에 일반 `ack`를 보냅니다. 예외는 다음과 같습니다. `session`은 바인드가
성공하거나 실패한 뒤에 확인 응답하므로 ack가 스트림 위치를 알릴 수 있고, `observe`는 `observing`을 받으며,
`oauth_response`와 `oauth_start`는 일반 `ack` 없이 즉시 처리합니다. `ack`는 성공한 실행이 아니라 수신을 확인합니다.

```json
{
  "type": "ack",
  "request_id": "req-001",
  "message_type": "message",
  "session_id": "my-session",
  "status": "received"
}
```

입력에 `request_id`와 `session_id`가 없었으면 생략합니다. 잘못된 JSON과 검증 실패는 `ack`를 만들지 않고 `error`
프레임을 만듭니다. 다만 디코딩된 `run_log` 요청의 검증 실패는 `error` 필드가 있는 `run_log` 응답을 사용합니다.
디코딩된 프레임이 프로토콜 검증에 실패하면 오류가 `request_id`를 돌려줍니다. `message` 프레임의 오류도 돌려줍니다.
알 수 없는 명령 오류를 포함한 일부 명령 오류는 생략합니다. 응답 스트림은 요청 ID를 돌려주지 않지만, `message` 턴을
닫는 `cost` 프레임은 돌려줍니다(비용 추적 참고).

`session` 프레임의 `ack`는 추가로 `capabilities`를 담으며, 다른 ack에는 없습니다.

- `message_attachments_v1` — `message` 프레임에 `attachments`를 넣을 수 있습니다.
- `session_control_v1` — 서버가 `cancel`과 `close` 프레임, 바인드 `role`을 받고, 턴을 닫는 cost 프레임에 요청의
  `request_id`를 돌려줍니다.
- `run_events_v1` — 위임한 `tap` 실행에 자체 실시간 이벤트 스트림과 `run_log` 재생이 있습니다.
- `stream_resume_v1` — 세션 출력에 `stream_seq`가 있고 바인드가 `resume`할 수 있습니다(아래).
- `elicitation_v1` — MCP 서버가 도구 호출 중에 사용자에게 입력을 요청할 수 있습니다(아래). 클라이언트는 `session`
  바인드에 `"capabilities": ["elicitation_v1"]`을 나열해 참여합니다. 없으면 세션이 모든 elicitation을 거절합니다.
- `commands_v1` — `session` 바인드에 이를 나열한 클라이언트는 그 바인드의 ack에서 `commands`를 받습니다. 세션이
  실행할 수 있는 슬래시 명령이 `/help` 순서로 `{"name", "description", "hint"?}` 형태입니다. `name`은 앞의 `/`가 없고
  `command` 프레임에 담는 값입니다(커스텀 명령은 `run <name>`으로 나열). `hint`는 `[provider:model]` 같은 인수
  형태이며 명령이 인수를 받지 않을 때만 없습니다. CLI 자체 터미널에 작용하는 명령
  (`copy`, `reply`, `clear`, `new`, `image`, `video`, `analyze`, `exit`)은 제외합니다. 목록은 세션이 실행하는 설정을
  따르므로 바인드의 ack마다 읽으십시오. capability가 없으면 ack에 `commands`가 없습니다.
- `observe_v1` — 서버가 `observe` 프레임을 받아 그 연결을 읽기 전용 관찰자로 바꿉니다([관찰자
  연결](#관찰자-연결) 참고). `observing` 프레임에도 나열됩니다.
- `engine_<id>_v1` — 이 컴퓨터에 설치된 [외부 엔진](#외부-엔진)마다 하나씩 나열됩니다. 예: `engine_claude_v1`.
  `observing` 프레임에도 나열됩니다.

```json
{"type":"ack","message_type":"session","session_id":"my-session","status":"received","capabilities":["…","commands_v1"],"commands":[{"name":"help","description":"Show this help message"},{"name":"model","description":"View or change current AI model","hint":"[provider:model]"}],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":0}
```

#### 제공업체 재시도

`retry` 프레임은 턴이 다시 시도하기를 기다리는 동안 실패한 모델 요청을 알립니다. `purpose`는 `main` 또는
`compression`(압축 결정과 요약)입니다. `provider`와 `model`은 Octomind가 보낸 요청을 식별하며, `octohub:auto` 같은
프록시 별칭은 상류에서 해석됩니다. `attempt`는 1부터 시작하는 재시도 횟수이고 `max_retries`는 원래 요청을
제외합니다. `reason`은 `HTTP 503`, `connection error`, 일반 `request failed` 같은 짧은 원인이며 응답 본문이나 자격
증명을 담지 않습니다. 클라이언트는 `message`를 그대로 표시할 수 있습니다. retry 프레임은 턴을 끝내지 않습니다.

```json
{"type":"retry","purpose":"compression","provider":"octohub","model":"auto","attempt":1,"max_retries":1,"delay_ms":30000,"reason":"request failed","message":"Model request failed [compression, octohub:auto] (request failed) — retrying in 30s, retry 1/1","session_id":"my-session","stream_seq":7}
```

#### 스트림 위치와 재개

서버 프로세스에 로드된 세션은 출력 **스트림** 하나를 소유합니다. 불투명한 16진수 ID로 식별하며, 프로세스가 재시작하거나
세션을 닫고 다시 로드하면 바뀝니다. 세션이 만드는 모든 프레임(`assistant`, `thinking`, `tool_use`, `tool_result`,
`cost`, `status`, `error`, `mcp_notification`, `skill`, `evolution`, `injected`, `retry`, `elicitation`)은
연결이 바인드되지 않은 동안 만든 것을 포함해, 스트림마다 빠짐없는 1, 2, 3 … 의 최상위 `stream_seq`를 가집니다. 클라이언트 프레임
하나에 대해 해당 연결에만 답하는 프레임(`ack`, `run_log`, 바인드 자체의 `status`, `close` 응답, 턴 시작
전에 프레임을 거부하는 오류(busy, `Session not found`, 잘못된 첨부, `Internal error`, 형식이 틀리거나 유효하지 않은
입력))에는 없습니다.
`run_event`는 실행별 자체 `seq`를 유지합니다.

```json
{"type":"assistant","content":"The auth module validates credentials.","session_id":"my-session","stream_seq":7}
```

성공한 바인드의 ack는 스트림과 지금까지 부여한 가장 큰 `stream_seq`(없으면 0)를 알립니다.

```json
{"type":"ack","request_id":"bind-2","message_type":"session","session_id":"my-session","status":"received","capabilities":["message_attachments_v1","session_control_v1","run_events_v1","stream_resume_v1","elicitation_v1","commands_v1","observe_v1"],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":7,"resumed":true}
```

실패한 바인드의 ack에는 `stream`이나 `stream_seq`가 없습니다. 서버는 스트림마다 최신 프레임을 최대 2 MiB와 4096
프레임까지 보관합니다(가장 오래된 것부터 버리며, 아무리 커도 최신 프레임은 항상 유지). 연결을 잃은 클라이언트는
`"resume": {"stream": "<id>", "after": <마지막으로 받은 stream_seq>}`로 다시 바인드합니다. 스트림이 일치하고 그 지점
이후의 모든 프레임이 아직 보관되어 있으며 그 프레임이 한 번의 재생에 들어가면(8 MiB와 4096 프레임, 연결의 아웃바운드
한도의 절반이므로 그보다 큰 보관 프레임 하나는 재생하지 않음) ack는 `"resumed": true`를 담고, 바인드의 `status`와 새
프레임보다 먼저 그 프레임들이 순서대로 최초 전송과 바이트까지 같게 바로 이어집니다. 그런 다음 실행 중이던 턴의 나머지를
포함해 스트림이 실시간으로 계속됩니다. 그렇지 않으면 ack는 `"resumed": false`를 담고 아무것도 재생하지 않으며
클라이언트는 자체 저장소에서 상태를 다시 로드합니다. `resumed`는 바인드가 재개를 요청했을 때만 있습니다.

성공한 AI 턴은 프레임 **스트림**으로 도착합니다. 0개 이상의 `thinking`, `tool_use`, `tool_result`, `assistant`
프레임이 이어지고, 턴의 끝을 표시하는 마지막 `cost` 프레임으로 끝납니다.

`code` 호출(코드 모드, [MCP 도구](../usage/07-mcp-tools.ko.md#스크립트에서-외부-도구-호출code-도구) 참고) 뒤에는
스크립트가 하는 도구 호출마다 `tool_use`와 `tool_result` 프레임이 각 호출의 시작과 끝에 전송됩니다. 그 `tool_id`는
`<code tool_id>:<n>`이며 `n`은 스크립트가 시작한 순서의 호출 번호입니다.

**Assistant 응답:**

```json
{
  "type": "assistant",
  "content": "The auth module validates credentials and creates sessions.",
  "session_id": "my-session"
}
```

`step`은 외부 워크플로 JSONL 출력이 쓰는 선택적 assistant 필드이며 일반 WebSocket 세션 응답에는 없습니다.

**Thinking 콘텐츠**(확장 추론 모델):

```json
{
  "type": "thinking",
  "content": "I will inspect the available tools first.",
  "session_id": "my-session"
}
```

**위임한 에이전트 실행(`run_events_v1`):**

`session` 프레임으로 부모를 바인드한 뒤에는, 바인드한 모든 연결이 `tap(action="run")` 에이전트의 `run_event`
프레임을 받습니다. 부모 턴 중과 턴 사이(`pending_work: true`인 `cost` 뒤 포함)에 즉시 도착합니다. 연결이 끊긴
클라이언트가 있어도 기록은 멈추지 않으며, 다시 연결해 바인드하고 재생을 요청하십시오.
Tap 자식의 thinking, 텍스트, 도구는 더 이상 평범한 부모 `thinking`, `assistant`, `tool_use`, `tool_result` 프레임으로
오지 않습니다. 부모 자체 출력과 자식 에이전트의 최종 inbox 인계는 기존 형태를 유지합니다.
CLI, JSONL, ACP의 tap 출력은 변하지 않습니다.

```json
{"type":"run_event","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","seq":17,"event":{"kind":"assistant","content":"Checking the implementation…"}}
```

`seq`는 실행 ID마다 1에서 시작해 방출한 이벤트마다 증가합니다. 같은 실행 ID를 재개하면 순번을 이어갑니다. `event`는
다음 형태 중 하나입니다.

```json
{"kind":"prompt","content":"Review the implementation"}
{"kind":"assistant","content":"Response chunk"}
{"kind":"thinking","content":"Reasoning chunk"}
{"kind":"tool_use","tool":"read","tool_id":"call-1","params":{"path":"src/main.rs"}}
{"kind":"tool_result","tool_id":"call-1","content":"File contents","success":true}
{"kind":"usage","cost":0.12,"input_tokens":1200,"output_tokens":300}
{"kind":"status","status":"running"}
{"kind":"status","status":"failed","error":"Failure details"}
```

status는 시작 시 `running`, 종료 시 `done`, `failed`, `cancelled`입니다. `error`는 선택 사항입니다. prompt 이벤트는
첫 턴과 재개한 모든 턴에서 자식에게 보낸 작업을 담습니다. 도구 결과에는 최종 업데이트만 포함합니다. usage는 자식의
누적 `octomind.usage` 메타데이터를 반영합니다. 실행 이벤트로 매핑할 수 없는 업데이트는 로그에 남기고 건너뛰며, 실행을
멈추거나 이후 이벤트의 스트리밍을 막지 않습니다.

부모 턴이 끝나기를 기다리지 않고 재생을 요청합니다.

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","request_id":"log-1"}
```

유효한 요청은 평소의 `ack`를 받은 뒤:

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","status":"running","source":"live","seq":3,"truncated":false,"events":[{"kind":"status","status":"running"},{"kind":"prompt","content":"Review the implementation"},{"kind":"assistant","content":"Checking…"}],"request_id":"log-1"}
```

이 부모의 레지스트리에서 실행 중이면 `source`는 `live`입니다. 연속된 assistant나 thinking 청크는 스냅샷에서
합칩니다. 버퍼는 실행당 콘텐츠 4 MiB 또는 이벤트 4096개로 제한하며, 필요하면 오래된 이벤트를 버리고 `truncated`가
`true`가 됩니다. 종료 이벤트는 실시간 버퍼를 해제합니다. 재개하면 그 턴의 새 버퍼를 시작합니다.

실시간 스냅샷과 `seq`는 이벤트 방출과 원자적으로 캡처합니다. 재생을 기다리는 동안 그 실행의 들어오는 `run_event`
프레임을 버퍼에 담으십시오. 스냅샷을 적용하고, `seq <=` 응답의 `seq`인 버퍼/실시간 프레임을 버린 뒤, 더 큰 순번의
프레임을 순서대로 적용합니다. 이벤트가 응답보다 먼저 도착해도 누락과 중복 청크가 없습니다. `truncated: true`면
스냅샷이 이전 콘텐츠를 명시적으로 생략합니다.

그렇지 않으면 `source`는 `disk`입니다. 기존 세션 로더가 `<sessions dir>/<run_id>.jsonl.zst`를 읽습니다. 저장된
사용자, assistant, thinking, 도구 호출, 도구 결과 메시지는 해당 이벤트에 대응하며, 시스템 메시지와 마커는
건너뜁니다. 디스크 재생은 로더가 복원한 대화(압축/복원 경계 포함)를 반영하며 콘텐츠·이벤트 한도는 실시간 스냅샷과
같습니다. 한도에 걸린 응답은 `truncated: true`를 설정합니다.
저장된 도구 메시지에는 현재 성공 필드가 없으므로 디스크 `tool_result` 이벤트는 `success`를 생략합니다. 클라이언트는
없음을 성공으로 해석하면 안 됩니다. status는 알려져 있으면 부모 레지스트리에서 오고, 아니면
`unknown`입니다. 알 수 없는 `role`은 생략합니다. `seq`는 보관된 실행 기록의 마지막 관찰 순번이고, 없으면 0입니다.
`request_id`는 제공하면 돌려줍니다. 세션이 usage를 기록했으면 마지막 `usage` 이벤트가 합계를 담습니다(비용에는 실행
자체의 하위 위임 포함). 기록이 없는 세션은 내지 않습니다.

`"summary":true`를 주면 응답 필드는 같지만 `events`에는 최신 `usage` 이벤트만 담기고(알 수 없으면 비어 있음)
`truncated`는 `false`입니다. 이 필드 이전의 서버는 무시하고 전체 로그를 보냅니다.

실행 ID는 생성 형식 `tap-<role-slug>-<소문자 16진수 6자>`와 일치해야 합니다. 검증·재생 실패는 턴 수준 `error` 프레임이
아니라 `error` 필드가 있는 `run_log` 응답을 사용합니다. 잘못된 ID는 `ack` 없이 거부하고, 유효한 요청은 재생 전에
`ack`를 받습니다. 실패 응답은 세션 ID, 실행 ID, 선택적 요청 ID를 돌려주고 `role`을 생략하며 다음 형태입니다.

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-missing-000000","status":"unknown","source":"disk","seq":0,"truncated":false,"events":[],"error":"run not found: tap-missing-000000","request_id":"log-1"}
```

성공 응답은 `error`를 생략합니다. 실시간 데이터도 세션 파일도 없으면 오류 메시지는
`run not found: <id>`입니다. 재생 실패는 열린 부모 턴을 실패로 표시하지 않습니다.

**도구 실행:**

```json
{
  "type": "tool_use",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "params": {"action": "list"},
  "session_id": "my-session"
}
```

**도구 결과:**

```json
{
  "type": "tool_result",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "content": "No capabilities installed in any tap.",
  "success": true,
  "session_id": "my-session"
}
```

**비용 추적** — 모든 카운터와 비용은 이 요청만이 아니라 세션 누적입니다.

```json
{
  "type": "cost",
  "session_tokens": 9500,
  "session_cost": 0.0,
  "input_tokens": 5000,
  "output_tokens": 1000,
  "cache_read_tokens": 3000,
  "cache_write_tokens": 500,
  "reasoning_tokens": 0,
  "session_id": "my-session"
}
```

`session_cost`는 항상 숫자입니다. 가격을 모르는 요청은 `0`으로 계산하며, 그때 이벤트에 `unpriced: true`가 담깁니다.

`end_reason`은 바인드의 `max_cost`로 멈춘 턴에만 나타납니다. 값은 `cost_limit`입니다.

`pending_work: true`는 턴이 스스로 후속 턴을 스트리밍할 작업을 남겼다는 뜻이고, `cancelled: true`는 `cancel`
프레임이 턴을 멈췄다는 뜻입니다. 둘 다 false면 생략합니다.

`request_id`는 이 cost가 닫는 턴의 클라이언트 프레임 ID를 돌려줍니다. 세션이 스스로 실행하는 턴(`message` 앞에 비운
주입 작업이나 백그라운드 inbox 턴)의 cost에는 없으므로, 클라이언트는 cost 프레임을 세지 않고 자기 요청의 끝을 정확히
맞춥니다. 모든 턴은 자기 cost로 닫힙니다. 실패한 턴은 먼저 `error` 프레임을 보내고, `cancel`로 멈춘 턴은 `error`
프레임을 보내지 않습니다.

**Status:**

```json
{
  "type": "status",
  "message": "Command '/mcp list' executed successfully",
  "session_id": "my-session",
  "data": { "command_type": "mcp" }
}
```

`session_id`와 `data`는 모두 선택 사항입니다. 연결 시 환영 status는 `session_id`를 생략합니다. 명령 완료 status는
항상 `data`를 담으며, 명령 메타데이터(단순 처리 명령) 또는 명령의 구조화 JSON 결과(예: `mcp list`, `info`)입니다.
클라이언트는 이로써 명령 완료를 연결/세션 status 프레임과 구분합니다.

**Error:**

```json
{
  "type": "error",
  "message": "session_id cannot be empty",
  "request_id": "req-001"
}
```

`request_id`는 서버가 오류를 클라이언트가 준 ID와 연결할 수 있을 때만 나타납니다.

**MCP 알림:**

```json
{
  "type": "mcp_notification",
  "server": "filesystem",
  "method": "notifications/tools/list_changed",
  "params": {},
  "tool_id": "call_123"
}
```

`tool_id`는 선택 사항이며 MCP 진행 토큰을 도구 호출과 연결할 수 있을 때 나타납니다.

**스킬 수명 주기:**

```json
{
  "type": "skill",
  "action": "activate",
  "name": "programming-rust",
  "trigger": "file(Cargo.toml)",
  "session_id": "my-session"
}
```

**근거 기반 동작 진화 수명 주기**(프레임 정의는 남아 있지만 현재 octomind 코드는 생성하지 않습니다):

```json
{
  "type": "evolution",
  "action": "promoted",
  "id": "evo-schema-check-a1b2c3d4",
  "name": "evolved-schema-check-a1b2c3",
  "kind": "validator",
  "state": "active",
  "scope": { "project": "octomind", "domain": "developer" },
  "session_id": "my-session"
}
```

evolution은 `data`가 있는 `status`가 아니라 전용 이벤트입니다. 기존 클라이언트가 데이터가 담긴 status를 명령 완료로
취급하기 때문입니다.

**주입 메시지** — 사용자가 아닌 것이 세션에 추가한 메시지이며, AI가 처리하기 직전에 방출합니다.

```json
{
  "type": "injected",
  "source_kind": "schedule",
  "source_label": "schedule abc12345",
  "content": "Run the test suite",
  "session_id": "my-session"
}
```

`source_kind`는 다음 중 하나입니다: `schedule`, `monitor`, `background_job`, `tap_run`, `skill`,
`skill_validator`, `inject`, `webhook`, `guardrail_hook`, `guardrail_validator`.

세션이 로드되면(바인드, 또는 디스크 세션에 대한 `message`나 `command`) 서버는 세션이 내려갈 때(`close`, `/exit`)까지
백그라운드 모니터 하나를 실행합니다. 세션 inbox(스케줄, 백그라운드 에이전트, 웹훅, 위임 결과)를 감시합니다. 이들은
**사용자 프롬프트 없이 비동기로** 발동하며, `injected` 프레임 뒤에 평소의
`thinking`/`tool_use`/`tool_result`/`assistant`/`cost` 스트림을 만듭니다. 모니터는 연결이 아니라 세션에 속합니다.
시간 지정·유휴 스케줄이나 모든 클라이언트가 연결을 끊은 뒤 도착한 위임 결과도 실행되고, 그 프레임은 세션 스트림에
실립니다. 나중에 `resume`으로 바인드한 클라이언트가 읽고, [관찰자](#관찰자-연결)는 실시간으로 받습니다.
클라이언트는 `message`에 대한 직접 응답뿐 아니라 언제든 도착하는 서버 프레임을 처리해야 합니다.

#### MCP elicitation

MCP 서버가 `elicitation/create`를 보내면 `elicitation_v1`로 바인드한 클라이언트는 `elicitation` 프레임을 받습니다.
`params`는 MCP 자체의 요청 그대로입니다(`message`와 `requestedSchema`가 있는 `"mode":"form"`, 또는 URL 모드).
`tool_id`는 질문이 알려진 도구 호출에 속할 때 있습니다.

```json
{"type":"elicitation","session_id":"my-session","id":"e1","server":"forms","tool_id":"call-1","params":{"mode":"form","message":"Pick a size","requestedSchema":{"type":"object","properties":{"size":{"type":"string"}}}}}
```

같은 `id`와 MCP 자체 결과(`action`은 `accept`, `decline`, `cancel`; `content`는 `accept`와 함께)를 담은
`elicitation_response`로 답합니다.

```json
{"type":"elicitation_response","session_id":"my-session","id":"e1","result":{"action":"accept","content":{"size":"L"}}}
```

응답은 세션 턴이 실행 중이어도 즉시 확인 응답하고 적용합니다. 대기 중인 질문이 없는 `id`(이미 답했거나 도구 호출이
끝남)는 응답의 `request_id`를 돌려주고 `"code": "elicitation_gone"`이 있는 `error` 프레임을 받습니다. 프록시가 오류
텍스트를 바꿀 수 있으므로 코드로 판별하십시오.

```json
{"type":"error","message":"no pending elicitation 'e1'","request_id":"req-007","code":"elicitation_gone"}
```

질문에는 최신 바인드에 `elicitation_v1`을 나열한, 세션 출력을 소유한 연결(위의 `resume` 참고)이 답하며, 그렇지
않으면 세션이 거절합니다. 지원하는 연결이 출력을 가져가면 서버는 바인드 ack와 재개 프레임 뒤에 답하지 않은 모든
`elicitation` 프레임을 다시 보내므로 클라이언트는 `id`로 중복을 제거합니다. 도구 호출이 끝나거나, 살아 있는 연결이 더
이상 출력을 소유하지 않거나, 세션이 닫히면 질문은 `cancel`로 답한 것으로 끝납니다. 클라이언트는 턴의 `cost` 프레임이
오면 열린 폼을 닫아야 합니다.

#### MCP 브라우저 OAuth

신뢰하는 API는 세션 바인드에서 소유 WebSocket 연결에 대해 이 기능을 켭니다.

```json
{"type":"session","session_id":"my-session","capabilities":["oauth_v1"],"oauth_redirect_uri":"https://octomind.run/oauth/callback"}
```

실제 브라우저 콜백을 전달하십시오. HTTPS, 또는 로컬 개발용 루프백의 HTTP입니다. 자격 증명, 쿼리, 프래그먼트는
허용하지 않습니다. 신뢰할 수 없는 브라우저가 고른 리디렉션을 쓰지 마십시오. 로드된 세션을 다시 바인드할 때도 바꾸지
마십시오. capability가 없으면 기존 로그인 동작은 그대로입니다.

중첩 tap의 요청을 포함한 요청은 메인 세션을 `oauth_v1`로 바인드한 모든 연결에 보냅니다. 출력을 어느 연결이 소유하든 상관없으며, 그중 어느 연결이든 응답할 수 있습니다. `url`을 받은 그대로 여십시오.
`via`는 선택 사항이며 알려진 경우 이 메시지가 나온 tap 실행을 식별합니다.

```json
{"type":"oauth_request","session_id":"my-session","id":"opaque-id","server":"calendar","resource":"https://calendar.example/mcp","url":"https://provider.example/authorize?...","via":"tap-run-id"}
```

시작 중이나 활성 턴 중에 반환받은 state와 `code`, `error` 중 정확히 하나로 응답합니다. 건너뛰려면
`"error":"access_denied"`와 요청 URL의 state를 보내십시오. 물어볼 사람이 없으면
`"error":"interaction_required"`를 보내십시오. 작업은 그 서버 없이 계속되고 시도는 `cancelled`로 끝납니다.

```json
{"type":"oauth_response","session_id":"my-session","id":"opaque-id","state":"provider-state","code":"provider-code"}
{"type":"oauth_result","session_id":"my-session","id":"opaque-id","server":"calendar","status":"connected"}
```

결과 status는 `connected`, `cancelled`, `failed`, `expired`입니다. 시도는 최대 5분 기다립니다.
형식이 틀리거나, 유효하지 않거나, state가 다르거나, 이미 사용했거나, 만료된 OAuth 응답은 대기 중인 요청을
소비하지 않고 응답한 소켓에만 코드 `oauth_gone`의 비공개 `error`를 받습니다.
그 `request_id`는 턴 ID가 아니라 응답의 OAuth `id`입니다. ID가 1–128자의 ASCII 영문자, 숫자, 점, 밑줄, 하이픈이
아니면 생략합니다.
연결이 끊긴 동안에도 인증은 협상한 브라우저 경로를 사용하며 지원하는 소유자를 기다립니다.
다시 바인드한 지원 소유자는 답하지 않은 요청과 지난 60초의 결과를 최대 32개 받습니다.
`id`로 중복을 제거하십시오. 다시 보낸 결과에는 세션, 요청 ID, 서버 이름, status만 있습니다. 이 비공개 프레임은 스트림 재생에
없고, 채팅이나 tap 로그에 기록되지 않으며, 관찰자에게 보내지 않습니다. PKCE와 토큰 교환은 원래 시도 안에 남으며
토큰은 이 프로토콜을 절대 지나지 않습니다.

사용자는 실행 중인 턴이 없을 때 나중에 로그인할 수도 있습니다. 요청의 `server`와 `resource`(MCP 서버 주소, 선택 사항)를
보관했다가, 바인드 ack에 `oauth_start_v1`이 있으면 직접 정한 `id`와 함께 보내십시오.

```json
{"type":"oauth_start","session_id":"my-session","id":"client-id","server":"calendar","resource":"https://calendar.example/mcp"}
```

모델은 호출하지 않습니다. 서버는 그 `id`의 `oauth_request`와 이어서 `oauth_result`로 응답합니다. 유효한 토큰이 이미 있으면
결과만 옵니다. 같은 서버에 대한 요청이 아직 기다리고 있으면 그 요청을 원래 `id`로 다시 보냅니다. 서버의 도구는 세션의 다음
턴부터 쓸 수 있습니다. 코드가 `oauth_unavailable`이고 `request_id`가 보낸 `id`인 `error`는 여기서 로그인을 시작할 수 없다는
뜻입니다. 프레임이 잘못되었거나, 세션이 로드되지 않았거나, 이 연결이 세션을 `oauth_v1`로 바인드하지 않은
경우입니다.

#### 외부 엔진

세션은 octomind 자신 대신 다른 코딩 프로그램이 실행할 수 있습니다. 그 프로그램은 자체 로그인, 자체 모델, 자체 도구로
작업합니다. [외부 엔진](06-outside-engines.ko.md)에는 완전한 클라이언트, 프로그램별 로그인 방법, 프로그램 간 차이가 있습니다. 세션을 만들 때 `engine`에 프로그램을 지정하세요.

```json
{"type":"session","session_id":"my-session","engine":"claude","cwd":"/home/me/projects/app","role":"developer"}
```

| `engine` | 프로그램 | `PATH`에 있어야 하는 명령 |
|----------|---------|--------------------------------|
| `octomind` (생략해도 같음) | octomind 자신 | 없음 |
| `claude` | Claude Code | `claude` |
| `codex` | Codex | `codex-acp` |
| `antigravity` | Antigravity | `agy` |
| `opencode` | OpenCode | `opencode` |
| `pi` | Pi, Windows 제외 | `pi-acp`와 `pi` |

세션의 엔진과 `cwd`는 만든 뒤에 바뀌지 않습니다. 바인드할 때마다 같은 `engine`을 보내세요. 이를 빼거나 다른 엔진을 지정한
바인드는 거부됩니다. 프로그램은 컴퓨터 전체에 접근할 수 있고 허락을 묻지 않습니다. octomind는 프로그램의 지침에 역할의
`system` 텍스트를 더하고 역할의 MCP 서버 도구를 제공하지만, octomind 자체 도구는 제공하지 않습니다.

프레임은 위에서 설명한 것과 같고, 다음 점이 다릅니다.

- `cost`에는 프로그램이 보고한 토큰 수가 담깁니다. 사용자는 프로그램 제작사에 비용을 내므로 `session_cost`는 항상
  `0`입니다.
- 백그라운드 명령이 끝난 뒤처럼 프로그램이 스스로 턴을 시작하면, `source_kind`가 `background_job`인 `injected` 프레임이 그 턴을
  엽니다.
- 턴이 실행되는 동안에는 프로그램이 조용해도 `data` 없는 `status`가 1분마다 옵니다.
- 프로그램이 사용자에게 하는 질문은 `elicitation` 프레임입니다.
- 쓸 수 있는 명령은 `model`과 `effort`뿐입니다. 응답의 `new_model`은 프로그램 자체의 모델 ID이고, 프로그램이 기본 모델을 쓰는
  동안에는 비어 있습니다. 턴의 `cost` 다음에, 응답한 모델이 이전과 다르면 `model` status가 알려 줍니다.

프로그램은 첫 메시지와 함께 시작됩니다. 컴퓨터 메모리에 더 여유가 없으면 서버는 가장 오래 쉬고 있는 프로그램을 끝냅니다.
`cancel`에 5초 안에 반응하지 않는 프로그램도 끝냅니다. 다음 메시지는 프로그램 자체의 파일에서 대화를 이어 갑니다.

이런 세션의 오류에는 `code`가 있습니다. 턴 도중의 오류 다음에는 평소처럼 그 턴의 `cost`가 옵니다.

| `code` | 의미 |
|--------|---------|
| `engine_unavailable` | octomind가 이 엔진을 모르거나 프로그램이 설치되어 있지 않음 |
| `engine_sign_in` | 사용자가 프로그램에 로그인하거나 키를 넣어야 함 |
| `engine_limit` | 프로그램 제작사에 있는 사용자 계정의 한도를 다 씀 |
| `engine_session_lost` | 프로그램에 이 대화가 더 이상 없음 |
| `engine_failed` | 그 밖의 모든 것, 프로그램 자체의 말로 전달 |

#### 관찰자 연결

관찰자는 어떤 세션도 구동하지 않고 서버 세션이 하는 일을 기록합니다. 관찰자 연결 하나가 클라이언트가 바인드되지 않은
동안 실행되는 턴을 포함해 모든 세션의 출력을 봅니다. 연결이 어떤 세션을 바인드하기 전에 `observe`를 한 번
보내십시오(바인드 뒤에는 `observe must come before any session bind on a connection`으로 거부합니다. 세션 출력을
소유하거나 질문에 답하는 연결은 그만둘 수 없기 때문입니다). 그 연결은 수명 동안 관찰자입니다. 그 연결의 다른
클라이언트 프레임(`session`, `message`, `cancel`, 두 번째 `observe` 등)에는
`{"type":"error","message":"observer connections are read-only"}`로 응답하며 연결은 유지됩니다. 관찰자는 세션 출력을
소유하지 않고, elicitation에 답하지 않으며, 바인드한 클라이언트로 세지 않습니다. 관찰자는 몇 개든 연결할 수 있고 각각
모든 것을 받습니다.

서버가 관찰자에게 보내는 프레임:

1. `observing`, 항상 첫 번째이며 바인드 ack가 나열하는 것과 같은 `capabilities`(`observe_v1` 포함):

   ```json
   {"type":"observing","capabilities":["message_attachments_v1","…","observe_v1"]}
   ```

2. 서버에 열린 모든 스트림에 대해 `stream_open`, 그다음 그 스트림의 재생. 나중에 열리는 스트림(세션이 로드됨)은 첫
   프레임 전에 `last_seq` 0, `gap` false인 `stream_open`을 보냅니다.

   ```json
   {"type":"stream_open","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","last_seq":41,"gap":false}
   ```

3. `observed`, 세션 스트림이 번호를 매기는 모든 프레임(재생 또는 실시간). `frame`은 바인드한 클라이언트가 읽는
   `stream_seq`를 포함한 정확한 프레임입니다.

   ```json
   {"type":"observed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","frame":{"type":"assistant","content":"Done.","session_id":"my-session","stream_seq":42}}
   ```

4. `stream_closed`, 세션이 내려갈 때(`close`, `/exit`). 다시 로드하면 새 스트림이 열립니다.

   ```json
   {"type":"stream_closed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34"}
   ```

한 세션의 프레임은 순서대로 도착하며, 재생은 실시간 프레임과 누락·중복 없이 이어집니다. 재생은 `resume` 바인드가 쓰는
것과 같은 2 MiB 보관분에서 옵니다.

- **같은** `stream`의 세션 표시는 `after`보다 큰 `stream_seq`의 보관 프레임을 재생합니다. 가장 오래된 보관 프레임의
  번호가 `after + 1`보다 크면 `gap`은 `true`입니다. 관찰자가 보지 못한 프레임을 보관분이 버린 것이므로, `after`와
  처음 재생된 `stream_seq` 사이의 출력을 잃었다고 기록하십시오.
- 표시가 없거나 `stream`이 다른 표시(세션을 다시 로드했거나 서버가 재시작함)는 보관된 모든 프레임을 재생합니다. 가장
  오래된 보관 `stream_seq`가 1보다 크면 `gap`은 `true`입니다.

`observe` 하나는 연결의 아웃바운드 한도의 절반인 최대 8 MiB와 4096 프레임을 재생하므로 재생은 항상 들어갑니다. 프레임이
들어가지 않는 스트림은 최신 것만 재생하고 `gap`을 `true`로 설정합니다(하나도 받지 못하는 스트림도 같음). 빠진
프레임은 나중에 재생하지 않으므로, 보관분이 버린 프레임과 똑같이 해당 범위를 유실로 기록하십시오. 따라서 전체 예산보다
큰 보관 프레임 하나는 관찰자에게 재생되지 않습니다.

관찰자의 아웃바운드 한도는 다른 연결과 같습니다. 따라가지 못하는 관찰자는 연결이 끊기며, 표시를 가지고 다시
연결합니다. 클라이언트 프레임 하나에 답하는 프레임(`ack`, `run_log`, 바인드 status)은 요청한 연결에 속하며 관찰되지
않습니다.

## 클라이언트 예제

### JavaScript/TypeScript

```typescript
// Start the server with --allow-origin matching your page's origin.
const ws = new WebSocket('ws://127.0.0.1:8080');
let sessionId = '';
let promptSent = false;

ws.onopen = () => {
  ws.send(JSON.stringify({
    type: 'session',
    request_id: 'create-1',
    session_id: 'my-session'
  }));
};

ws.onmessage = (event) => {
  const msg = JSON.parse(event.data);
  switch (msg.type) {
    case 'status':
      if (msg.session_id && !promptSent) {
        sessionId = msg.session_id;
        promptSent = true;
        ws.send(JSON.stringify({
          type: 'message',
          request_id: 'message-1',
          session_id: sessionId,
          content: 'Explain the auth module'
        }));
      }
      break;
    case 'assistant':
      console.log('AI:', msg.content);
      break;
    case 'tool_use':
      console.log('Tool:', msg.tool, msg.params);
      break;
    case 'cost':
      console.log('Turn complete; session tokens:', msg.session_tokens);
      break;
    case 'error':
      console.error('Error:', msg.message);
      break;
  }
};
```

### Python

먼저 클라이언트 의존성을 설치합니다.

```bash
python3 -m pip install websockets
```

```python
import asyncio
import json
import websockets

async def main():
    async with websockets.connect('ws://127.0.0.1:8080') as ws:
        # Create session
        await ws.send(json.dumps({
            'type': 'session',
            'session_id': 'my-session'
        }))

        while True:
            msg = json.loads(await ws.recv())
            if msg['type'] == 'error':
                raise RuntimeError(msg['message'])
            if msg['type'] == 'status' and msg.get('session_id'):
                session_id = msg['session_id']
                break

        # Send message
        await ws.send(json.dumps({
            'type': 'message',
            'session_id': session_id,
            'content': 'Explain the auth module'
        }))

        # Process responses
        async for message in ws:
            msg = json.loads(message)
            if msg['type'] == 'assistant':
                print(f"AI: {msg['content']}")
            elif msg['type'] == 'cost':
                break
            elif msg['type'] == 'error':
                raise RuntimeError(msg['message'])

asyncio.run(main())
```

## 자주 묻는 질문

| 증상 | 확인할 것 |
|---------|---------------|
| 브라우저 핸드셰이크가 403 | 위처럼 페이지의 정확한 origin과 일치하는 `--allow-origin`으로 시작하십시오. |
| `ack`는 오지만 assistant 텍스트가 없음 | 명령은 `status.data`로 완료됩니다. 턴을 끝내는 `error` 프레임도 처리하십시오. |
| 세션이 바쁨 | 다른 연결의 완료나 백그라운드 작업이 끝나기를 기다리십시오. |
| 첨부가 없거나 지원되지 않음 | 설정한 미디어 루트, 고유 ID 파일 이름, 모델의 모달리티 지원을 확인하십시오. |
| UI가 유휴 상태일 때 이벤트가 도착 | inbox 작업은 요청하지 않은 스트림을 만듭니다. 프레임을 계속 받으십시오. |
| MCP 도구의 질문이 거절됨 | `"capabilities": ["elicitation_v1"]`으로 바인드하고 `elicitation` 프레임에 답하십시오. |
| 바이너리 업로드가 거부됨 | JSON 텍스트 프레임을 보내고 미디어는 별도로 저장한 뒤 첨부 참조를 보내십시오. |

서버에는 TLS가 없습니다. `OCTOMIND_SERVER_TOKEN`이 모든 클라이언트를 인증하며, 없으면 모든 로컬 프로세스가 연결할 수
있습니다. 원격 배포에는 인증하는 TLS 프록시를, 신원마다 프로세스 경계를 사용하십시오.

## 검증

- `message.session_id`와 `command.session_id`는 비어 있지 않은 문자열이어야 합니다. `session.session_id`는 선택
  사항이며 있으면 세션 설정에 전달합니다
- `session_id`는 단순한 이름이어야 합니다. `/`나 `\`가 있는 값과 `.`, `..`은 거부합니다

- 첨부가 하나 이상 없으면 `content`는 비어 있으면 안 됩니다
- `request_id`는 선택 사항이지만, 있으면 비어 있지 않고 256바이트 이하여야 합니다
- 메시지 `content`는 10MB로 제한합니다
- 첨부 `id`는 정확히 24자의 ASCII 영숫자여야 합니다
- 명령은 비어 있지 않은 문자열이어야 합니다(앞의 `/` 없음)
- 명령 `args`는 선택 사항입니다
- `session.cwd`는 있으면 기존 디렉터리의 절대 경로여야 합니다
- `session.role`은 있으면 비어 있으면 안 됩니다
- `session.resume`은 있으면 비어 있지 않은 `stream`과 숫자 `after`가 필요합니다
- `cancel.session_id`, `close.session_id`, `run_log.session_id`는 비어 있으면 안 됩니다
- `elicitation_response.session_id`와 `elicitation_response.id`는 비어 있으면 안 됩니다. `result.action`은 `accept`,
  `decline`, `cancel`입니다
- `run_log.run_id`는 생성된 tap 실행 ID여야 합니다

형식이 틀린 JSON 프레임은 `Invalid JSON:`으로 시작하는 메시지의 `error`를 반환하며 연결은 **유지됩니다**. 검증
실패도 마찬가지이므로 클라이언트는 복구해 계속 보낼 수 있습니다.

### 전송 한도

콘텐츠 검증과 별개로 전송 계층이 다음을 적용합니다.

- **최대 프레임과 메시지 크기: 10MB.** 더 큰 프레임/메시지는 WebSocket 계층이 거부합니다.
- **대기 입력: 연결당 256 프레임 또는 10 MiB.** 초과 입력은 있으면 그 `request_id`를 담은 오류를 받습니다. 이미
  대기 중인 프레임은 순서를 유지하며, 취소와 elicitation 응답은 계속 가능합니다.
- **발신 큐: 연결당 버퍼 8192 프레임 또는 16 MiB.** 바이트 한도는 쓰는 중인 프레임도 포함합니다. 둘 중 하나를 넘는
  클라이언트는 연결이 끊기며, 실행 중인 턴은 계속되고 출력은 스트림 재개를 위해 보관합니다.
- **열린 연결 64개**, 핸드셰이크 기한 10초. 추가 연결은 용량을 기다립니다. 턴 도중에 닫힌 연결은 턴이 끝나기 전에
  자리를 비웁니다.
- **처리 중인 요청 64개.** 실행 중인 메시지, 명령, 세션 준비는 클라이언트가 연결을 끊어도 끝날 때까지 셉니다. 한도에
  이르면 새 요청은 `server_busy`로 거부합니다. 이미 로드된 세션은 계속 바인드할 수 있지만, 그 세션에서 처음으로
  `oauth_redirect_uri`를 넣은 바인드는 예외입니다.
- **로드된 세션 128개.** 용량이 차도 기존 세션은 다시 연결할 수 있습니다. 새로 로드하려면 유휴 세션에 `close`
  프레임이 필요하며, 연결 해제만으로는 세션 상태와 백그라운드 인계가 유지됩니다.
- **마스킹되지 않은 프레임은 거부합니다.** 사양에 따라 클라이언트 프레임은 마스킹해야 하며 표준 클라이언트는 자동으로
  합니다.
- **Ping/Pong:** 턴 실행 중에도 서버는 연결을 유지하기 위해 클라이언트 `Ping` 프레임에 `Pong`으로 응답합니다.
- **Close:** 클라이언트의 `Close` 프레임에는 소켓이 끝나기 전에 서버 자체의 close 프레임으로 응답합니다.

같은 OS 런타임 디렉터리를 쓰는 WebSocket과 ACP 에이전트 프로세스는 임베딩 모델 소유자 하나를 공유합니다. 다른
프로세스는 가중치를 로드하지 않고 그 소유자에 연결합니다. 프로세스마다 벡터 캐시는 최대 8192개이고, 서비스는 동시
클라이언트 16개를 받으며, 프로토콜 줄을 8 MiB로 제한하고 요청을 256개 텍스트 배치로 나눕니다.
소유자가 종료하면 클라이언트는 전송 실패 시 다시 선출하고 읽기 전용 추론을 한 번 다시 제출합니다.

## 함께 보기

- [ACP 프로토콜](02-acp-protocol.ko.md) — 대체 stdio 전송.
- [프로토콜 소스](../../src/protocol.rs)와 [서버 소스](../../src/websocket/server.rs).
- [CLI 플래그](../../src/commands/server.rs), [경로](../../src/directories.rs), [로깅
  필터](../../src/logging/tracing_setup.rs).

- [구조화 출력](../usage/11-structured-output.ko.md) — JSONL 출력 모드는 같은 `ServerMessage` 스키마를 공유합니다.
- [세션 명령](../reference/02-session-commands.ko.md) — `command` 채널에서 쓸 수 있는 명령.
