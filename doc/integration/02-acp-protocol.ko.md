# ACP 프로토콜: Octomind를 Agent Client Protocol 에이전트로 실행

Agent Client Protocol(ACP)을 사용하면 Octomind를 stdio 위의 JSON-RPC 서브에이전트로 실행해 편집기 연동과
에이전트 간 위임에 사용할 수 있습니다.

이 페이지에서 Octomind는 다른 프로그램이 실행하는 에이전트입니다. 반대 방향, 즉 Octomind가 앱을 위해 Claude Code, Codex 등의 프로그램을 실행하는 경우는 [외부 엔진](06-outside-engines.ko.md)을 참고하세요.

ACP가 제공하는 것:

- stdio를 통한 JSON-RPC 통신
- 결과를 스트리밍하는 도구 실행
- 슬래시 명령 지원(알리는 목록에 있는 명령)과 프로그래밍 방식의 [확장 명령](#확장-명령) 메서드
- 호스트의 MCP 서버 주입(Stdio/HTTP)
- 세션 수명 주기 관리
- `_meta`를 통한 대역 외 [비용/토큰 사용량](#비용과-토큰-사용량-사이드-채널) 보고

## ACP 에이전트 시작

```bash
octomind acp --name editor-session
```

| 플래그 | 설명 |
|------|-------------|
| `TAG` | 에이전트 이름이나 역할 이름. 생략하면 `default`(기본 제공값 `assistant`). |
| `--readonly` | MCP `readOnlyHint` 주석이 true인 도구만 제공하고 실행합니다. 힌트가 없는 도구는 변경 가능한 것으로 간주합니다. 읽기 전용 세션은 위임할 수 없습니다. 모드는 세션 동안 고정되며 재개 시 복원됩니다. |
| `--name`, `-n` | 다음 `new_session`에 사용할 선호 세션 이름 |
| `--resume`, `-r` | `new_session`에서 이름으로 특정 세션 재개 |
| `--resume-recent` | `new_session`에서 CWD의 가장 최근 세션 재개 |
| `--model`, `-m` | 모든 세션의 모델 재정의 |
| `--effort` | 모든 세션의 추론 effort 재정의: `none`, `low`, `medium`, `high`, `xhigh`, `max` 중 하나 |
| `--sandbox` | 파일 시스템 쓰기를 현재 작업 디렉터리와 `~/.local/share`, `~/.npm`, 임시 폴더 같은 몇몇 다른 경로로 제한 |

에이전트는 stdin에서 JSON-RPC 메시지를 읽고 stdout에 응답을 씁니다. 초기화된 ACP 런타임은 진단을 데이터 디렉터리의
파일로 보냅니다.

| 파일 | 내용 |
|------|----------|
| `acp-debug.log` | ACP 세션의 트레이싱 출력(`RUST_LOG` / 설정 `log_level`로 제어) |
| `acp-errors.jsonl` | 프로토콜 오류를 프로그램으로 분석하기 위한 구조화 JSONL 오류 싱크 |
| `acp-init-errors.log` | 로깅이 시작되기 *전에* 발생한 실패의 대체 경로(트레이싱 / 오류 싱크 초기화). 서식 없이 직접 씁니다. |

데이터 디렉터리는 `OCTOMIND_DATA_DIR`, 없으면 macOS/Linux의 `~/.local/share/octomind`, Windows의
`%LOCALAPPDATA%/octomind`이며, 위 파일은 그 `logs/` 디렉터리에 있습니다. stdout은 JSON-RPC 전용으로 유지하십시오.
ACP 로깅이 시작되기 전의 CLI/부트스트랩 실패는 stderr에 쓸 수 있으므로 stderr를 따로 캡처하십시오.

```bash
RUST_LOG=debug octomind acp --name editor-session 2>acp-startup.log
```

Unix에서는 실행 중인 프로세스가 Octomind 0.80.2 이상인지 확인하십시오. 이전 버전은 SIGHUP에 종료될 수 있습니다.
그런 다음 설정을 저장한 뒤 ACP 프로세스에 `kill -HUP <pid>`를 보냅니다. stdio 연결은 유지되고 진행 중인 작업은
계속됩니다. 새 세션과 다음 턴은 수락된 변경을 사용합니다. 기존 세션은 [다시
로드](../usage/03-configuration.ko.md#실행-중인-프로세스-다시-로드unix)를 적용할 때 에이전트 thought 업데이트를 받습니다.
거부된 다시 로드는 ACP 로그에서 확인하십시오.

> WebSocket 서버와 ACP 에이전트는 같은 내부 이벤트에서 출발하므로 도구 호출이 같은 정보를 담습니다. ACP는 이를
> `session/update` 알림으로 보냅니다. 이벤트는 [WebSocket 서버](01-websocket-server.ko.md)를 참고하십시오.

예를 들어 이름 있는 세션을 재개하고 모델을 재정의합니다.

```bash
octomind acp assistant --resume editor-session --model octohub:auto
```

또는 호스트가 준 디렉터리의 가장 최근 세션을 재개합니다.

```bash
octomind acp --resume-recent --sandbox
```

## MCP 서버 주입

호스트는 세션을 만들 때(`session/new` 또는 `session/load`) 추가 MCP 서버를 주입할 수 있습니다. 주입한 서버는 설정한
서버와 함께 그 세션에서 사용할 수 있어, 편집기가 프로젝트 전용 도구(언어 서버, 프로젝트 데이터베이스 등)를 AI에
제공할 수 있습니다.

주입 규칙:

- **전송**: `Stdio`와 `HTTP` 서버를 받습니다(제한 시간은 30초로 고정, 서버별 도구 필터는 비어 있음; 역할 도구 필터는
  그대로 적용). `SSE`와 알 수 없는 전송은 로그 한 줄만 남기고 건너뜁니다.

- **세션별**: 주입은 설정 파일이나 기본 설정을 바꾸지 않습니다. MCP 프로세스와 도구 레지스트리는 여전히 에이전트 프로세스
  안에서 공유되므로, 자격 증명이나 프로세스가 분리되지는 않습니다.

- **이름으로 중복 제거**: 같은 이름의 서버가 이미 있으면 다시 추가하지 않습니다.
- **무시하는 필드**: 주입한 Stdio `env`와 HTTP `headers`는 Octomind의 서버 설정에 복사하지 않습니다. 대신 에이전트
  환경이나 설정한 MCP 서버에 자격 증명을 두십시오.

로컬에서 수신 중인 기존 HTTP MCP 서버의 생성 페이로드:

```json
{"jsonrpc":"2.0","id":9,"method":"session/new","params":{"cwd":"/tmp","mcpServers":[{"type":"http","name":"project-tools","url":"http://127.0.0.1:9000/mcp","headers":[]}]}}
```

## 프로토콜 흐름

각 단계에는 행위자를 표시합니다. **(host)** 는 편집기/부모 클라이언트, **(agent)** 는 Octomind입니다.

1. **(host)** `octomind acp [TAG]`를 하위 프로세스로 시작합니다.
2. **(host → agent)** `initialize`: 호스트가 capability를 보내면 에이전트는 `ProtocolVersion::LATEST`, capability,
  에이전트 신원, `octomind.dev` 확장 표시로 응답합니다([에이전트 기능(capability)](#에이전트-기능capability) 참고).

3. **(host → agent)** `authenticate`: 프롬프트가 `auth_required`(`-32000`)로 실패할 때만 필요합니다. 세션 모델이
  `octohub:*`이고 `OCTOHUB_API_KEY`가 설정되지 않았으며 `OCTOHUB_API_URL`이 셀프 호스팅 허브를 가리키지 않을 때
  발생합니다. 로그아웃 상태에서도 세션은 열리고 슬래시 명령은 실행되며, 모델이 필요한 프롬프트만 거부됩니다.
  `initialize`는 메서드 `octomind-login` 하나를 알립니다. 그것으로 `authenticate`하면 `octomind login` 기기
  흐름을 위해 브라우저를 열고 코드가 확인되면 반환합니다. 다른 제공업체는 에이전트 환경/설정에서 자격 증명을
  가져옵니다.

4. **(host → agent)** 세션 생성: `session/new`는 새 세션을 시작하고, `session/load`는 특정 세션 ID를 디스크에서
  재개합니다. 동작 차이는 [세션 생성 세부 사항](02-acp-protocol.ko.md)을 참고하십시오.

5. **(host ↔ agent)** 메시지 교환: 호스트가 `session/prompt`를 보내고, 에이전트는 응답을 `session/update` 알림으로
  스트리밍합니다.

6. **(agent → host)** 도구 실행: 에이전트는 도구 호출을 `ToolCall` 업데이트로 알리고 `ToolCallUpdate` 결과를
  스트리밍합니다.

7. **(host → agent)** 취소: 호스트가 `session/cancel`을 보내면 진행 중인 프롬프트는 `StopReason::Cancelled`를
  반환합니다.
8. **(host)** 종료: 마지막 요청을 보낸 뒤 stdin을 닫습니다. 에이전트는 stdout을 닫고 반환하기 전에 유한한 백그라운드
  작업과 그에 따른 inbox 턴을 기다립니다. EOF까지 stdout을 계속 읽으십시오. 전용 종료 RPC는 없습니다.

### 메시지 교환 예

프로젝트 디렉터리에서 이 Python 클라이언트를 사용하십시오. 에이전트를 시작하고, 응답을 하나씩 기다리고, 업데이트를
출력하며, 반환된 세션 ID를 사용합니다. 한 줄에 UTF-8 JSON 객체 하나를 담습니다. 대기 중인 응답이 도착할 때까지
stdin을 열어 두십시오.

```python
import json
import os
import subprocess

agent = subprocess.Popen(
    ["octomind", "acp", "--name", "editor-session"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8", bufsize=1,
)

def request(number, method, params):
    agent.stdin.write(json.dumps({
        "jsonrpc": "2.0", "id": number, "method": method, "params": params
    }) + "\n")
    agent.stdin.flush()
    for line in agent.stdout:
        message = json.loads(line)
        if message.get("id") == number:
            if "error" in message:
                raise RuntimeError(message["error"])
            return message["result"]
        print(json.dumps(message))
    raise RuntimeError("ACP closed before replying")

try:
    request(1, "initialize", {"protocolVersion": 1, "clientCapabilities": {}})
    session = request(2, "session/new", {"cwd": os.getcwd(), "mcpServers": []})
    session_id = session["sessionId"]
    print(request(3, "session/prompt", {
        "sessionId": session_id,
        "prompt": [{"type": "text", "text": "Explain src/main.rs"}],
    }))
finally:
    agent.stdin.close()
    for line in agent.stdout:
        print(line, end="")
    agent.wait()
```

이후 페이로드 예제에서는 `editor-session`을 호스트의 생성 요청이 반환한 `sessionId`로 바꾸십시오. 저장된 세션을
재개하려면 다음을 보냅니다.

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"editor-session","cwd":"/tmp","mcpServers":[]}}
```

`cwd`는 세션이 사용할 프로젝트 디렉터리의 절대 경로로 설정하십시오.

### 비용과 토큰 사용량 사이드 채널

표준 ACP `UsageUpdate` 변형은 사용하지 않습니다. 대신 토큰과 비용 사용량은 알림 `_meta`에 `octomind.usage` 객체를
담은 `SessionInfoUpdate` 알림으로 대역 외 전달합니다.

```json
{"jsonrpc":"2.0","method":"session/update",
 "params":{"sessionId":"editor-session",
   "update":{"sessionUpdate":"session_info_update"},
   "_meta":{"octomind.usage":{
     "session_tokens": 12000,
     "session_cost": 0.0,
     "input_tokens": 9000,
     "output_tokens": 3000,
     "cache_read_tokens": 0,
     "cache_write_tokens": 0,
     "reasoning_tokens": 0,
     "unpriced": false
   }}}}
```

`session_cost`는 가격을 아는 요청만 합산합니다. 가격을 모르는 요청이 있으면 객체에 `"unpriced": true`도 담겨, 상위 에이전트가 금액이 불완전함을
알 수 있습니다.

일반 AI 프롬프트 뒤에는 알림 메타데이터도 방출합니다.

```json
{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"editor-session","update":{"sessionUpdate":"session_info_update"},"_meta":{"octomind.verified":false,"octomind.pending_work":false}}}
```

`octomind.verified`는 플러그인이 마지막 턴 끝에 작업이 검증되었다고 보고했을 때만 true입니다. 플러그인이 없으면
false이고, 판정을 주지 않은 플러그인이 있으면 생략합니다. 모든 작업 요구 사항을 통과했다는 증거는 아닙니다.
`octomind.pending_work`는 남은 비동기 작업을 나타내며 성공한 prompt 결과의 `_meta`에도 나타납니다. `end_turn`만으로
백그라운드 작업이 끝났다는 뜻은 아닙니다. inbox 모니터도 작업을 비운 뒤 이 필드를 방출하므로, 입력을 열어 둔
클라이언트는 백그라운드 작업이 유휴가 되는 시점을 알 수 있습니다.

ACP `_meta`를 보존하는 클라이언트는 이 확장을 읽을 수 있습니다. `_meta`를 버리는 클라이언트도 일반 세션 업데이트는
받지만 이 사용량 페이로드는 받지 못합니다.

`octomind.evolution` `_meta` 객체는 근거 기반 동작 수명 주기 변경용으로 action/id/name/kind/state/scope 필드를 담아
정의가 남아 있지만, 현재 octomind 코드는 이 이벤트를 생성하지 않습니다.

### 세션 생성: `new_session`과 `load_session`

두 호출 모두 세션을 `websocket` 출력 모드로 실행하고, 클라이언트가 주입한 MCP 서버를 병합하며([MCP 서버
주입](#mcp-서버-주입) 참고), [백그라운드 inbox 모니터](#백그라운드-inbox-모니터)를 생성합니다. 세션을 고르는
방식이 다릅니다.

- **`session/new`** 는 새 세션을 만들며, **첫** 호출에서 일회성 CLI 재정의 `--name` /
  `--resume` / `--resume-recent`를 소비합니다. 첫 호출 뒤에는 그 재정의가 기본값으로 돌아가며, 이후 `session/new`
  호출은 무시합니다.

- **`session/load`** 는 항상 클라이언트가 준 특정 세션 ID를 디스크에서 읽어 재개합니다. 일회성 재정의는 건드리지
  않습니다.

`--model` 값은 에이전트 수명 동안 생성하거나 로드한 **모든** 세션에 적용됩니다.

### 프롬프트 콘텐츠

`session/prompt` 콘텐츠 블록은 다음과 같이 매핑됩니다.

- **Text** 블록과 리소스 텍스트는 원래 순서대로 개행으로 연결합니다.
- **임베디드 텍스트 리소스**(편집기의 @ 언급 파일 포함)는 URI를 표시한 펜스 블록이 됩니다.
- 로컬 `file://` URI의 **리소스 링크**는 표준 경로가 세션 작업 디렉터리 안일 때만 UTF-8 텍스트로 읽습니다. 그
  디렉터리를 벗어나는 순회와 심볼릭 링크는 거부합니다. 지원하지 않는 URI, 없는 파일, 디렉터리, 잘못된 UTF-8은 조용히
  버리지 않고 프롬프트에 짧은 메모를 만듭니다.
- **Image** 블록은 모두 (각 블록의 `mimeType`을 사용해) 인라인 base64 이미지 첨부로 붙입니다.
- MIME 유형이 `video/*`인 blob 리소스를 담은 **Resource** 블록은 영상으로 첨부합니다(ACP에는 네이티브 영상 블록이
  없습니다). 모든 영상을 순서대로 유지합니다. 오디오와 다른 blob 리소스는 무시합니다.

임베디드 텍스트와 링크 텍스트는 프롬프트당 예산 하나를 공유합니다. 모든 도구 결과에 적용하는 것과 같은 토큰 상한
`mcp_response_tokens_threshold`입니다(기본값 `20000`; `0`이면 비활성). 예산을 넘는 텍스트는 안내와 함께 잘리고, 파일
읽기는 남은 예산에서 멈춥니다. 일반 텍스트 블록과 미디어 첨부는 자르지 않습니다.

실제 로컬 이미지나 영상을 첨부하려면 다음 코드를 Python 클라이언트의 `try` 블록 안, `finally` 앞에 들여써 넣으십시오
(해당 모달리티를 지원하는 모델을 고르십시오).

```python
import base64
from pathlib import Path

image_data = base64.b64encode(Path("screenshot.png").read_bytes()).decode("ascii")
print(request(6, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Describe this screenshot"},
        {"type": "image", "mimeType": "image/png", "data": image_data},
    ],
}))
video_data = base64.b64encode(Path("clip.mp4").read_bytes()).decode("ascii")
print(request(7, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Summarize this clip"},
        {"type": "resource", "resource": {
            "uri": "file:///tmp/clip.mp4", "mimeType": "video/mp4", "blob": video_data,
        }},
    ],
}))
```

리소스만 있는 프롬프트도 정상 처리합니다. 지원하는 콘텐츠가 없으면 에이전트는 즉시
`StopReason::EndTurn`을 반환합니다.

## 사용 사례

### 편집기 연동

편집기 실행 설정은 [편집기 연동](../usage/12-editor-integration.ko.md)을 참고하십시오.

> 호환성 참고: 사용량과 확장 데이터는 ACP `_meta`로 전달합니다. `_meta`를 전달하는 클라이언트는 볼 수 있고,
> `_meta`를 제거하는 클라이언트도 작동하지만 해당 필드는 표시되지 않습니다.

### 에이전트 위임

tap 실행에서 Octomind는 **ACP 클라이언트** 역할을 합니다.

1. 선택한 매니페스트를 새 실행 ID에 고정하고 그 바인딩으로 ACP 에이전트를 시작합니다. 로컬 설정 역할은 선택한 매니페스트를 대체할 수 없습니다.
2. `initialize`를 보냅니다(`protocolVersion: 1`). `authenticate`는 호출하지 **않습니다**.
3. 빈 `mcpServers` 목록으로 `session/new`를 보냅니다.
4. 작업을 텍스트 블록 하나로 담은 `session/prompt`를 보냅니다.
5. 모든 `agent_message_chunk` 텍스트를 결과에 누적하고, 중간 `session/update` 이벤트(thinking, 도구 호출, 도구
  결과)는 부모의 알림 싱크로 전달해 사용자가 서브에이전트의 진행을 실시간으로 볼 수 있게 합니다.

6. `octomind.pending_work`가 true이면 남은 비동기 작업을 기다린 뒤 누적 텍스트를 반환합니다(빈 문자열 대신
  `session/prompt` 오류를 드러냄).

`initialize`의 제한 시간은 30초입니다. 에이전트는 자신의 역할을 아는 즉시 응답합니다. `session/new`에는 고정 한도가
없습니다. 역할의 MCP 서버를 시작하고 각 서버에 자체 `timeout_seconds`가 있기 때문입니다. 에이전트가 응답하거나
종료하거나 실행이 취소되면 대기가 끝납니다. 커스텀 ACP 바이너리는 작업을 받기 전에 두 요청에 모두 답해야 합니다.

tap 실행의 에이전트와 `command`가 `octomind acp <role>`인 `[[commands]]` 항목의 에이전트는 세션 자체 프로세스
안에서 실행됩니다. 자체 스레드에서, stdio 대신 메모리 파이프로 같은 ACP 메시지를 주고받습니다. 프로세스를 시작하지
않으며, 세션이 이미 실행하는 MCP 서버를 재사용합니다. 세션 프로세스가 볼 수 없는 것을 보게 될 때는 여전히 자식
프로세스를 시작합니다.

- 명령이 다른 프로그램이나 다른 파일 이름의 octomind 바이너리를 가리킴
- 에이전트가 샌드박스됨(`--sandbox`, 또는 설정의 `sandbox = true`)이거나 `--resume-recent`로 시작됨
- `workdir`이 세션 프로세스의 실행 디렉터리가 아니어서 다른 `.env`를 로드함
- 역할이, 세션 프로세스에서 같은 이름으로 이미 실행 중인 MCP 서버를 다른 명령, URL, 환경으로 설정함
- 같은 세션 이름으로 다른 에이전트가 이미 세션 프로세스에서 서비스 중

이렇게 서비스하는 에이전트는 에이전트 프로세스처럼 `acp-debug.log`에 로그를 쓰며 터미널에서 절대 묻지 않습니다.
`{{INPUT:KEY}}` 값이 없으면 키 이름과 함께 실행이 실패합니다. 자식 프로세스와 다른 점이 두 가지 있습니다. 에이전트가
시작한 MCP 서버는 세션 프로세스가 종료할 때까지 계속 실행되어 이후 실행이 재사용합니다. 그리고 릴리스 빌드는 패닉 시
abort하므로 에이전트 안의 패닉은 세션 프로세스도 끝냅니다.

tap 에이전트 실행에서 `tap(action="send", session="RUN_ID", prompt="...")`는 기존 자식 연결에 일반
`session/prompt`를 하나 더 대기열에 넣습니다. 프롬프트는 같은 자식 세션에서 순차 실행됩니다. 부모는 프롬프트나
백그라운드 작업이 활성인 동안 입력을 열어 두고, 수락한 프롬프트를 모두 처리한 뒤 입력을 닫고 결합한 답을 반환합니다.
`send` 결과는 완료가 아니라 대기열 등록을 확인합니다.

## 백그라운드 Inbox 모니터

ACP 세션은 스케줄과 세션 inbox에서 내부적으로 대기열에 들어온 메시지(예약 작업, 백그라운드 에이전트, tap 실행, 스킬,
모니터, 분리 작업, 가드레일 피드백 등)를 감시하는 백그라운드 태스크를 자동 생성합니다. ACP는 `octomind run`이
사용하는 `octomind send`나 웹훅 리스너를 시작하지 않습니다. 메시지가 도착하면:

1. 모니터가 세션을 획득합니다(세션별 배타 잠금을 사용하므로 동시 사용자 프롬프트와 경쟁하지 않음).
2. 주입 메시지를 출처 라벨을 앞에 붙인 `UserMessageChunk`로 클라이언트에 보여 줍니다. 예: `[schedule
  abc12345] run the test suite`.

3. 메시지를 전체 AI 파이프라인(도구 호출, 스트리밍 등)으로 처리합니다.
4. 응답을 ACP 클라이언트로 다시 스트리밍합니다.
5. 세션을 풀에 반환합니다.

프롬프트 경로도 새 사용자 프롬프트 전에 대기 중인 inbox 작업을 출처 라벨이 붙은 사용자 청크로 보여 줍니다.

모니터는 폴링하지 않습니다. 기한이 되었거나 유휴 상태인 스케줄 항목을 큐에 넣은 뒤, 다음 스케줄 타이머나 새 inbox
메시지를 기다립니다. 세션이 파기되면 종료합니다.

## MCP Elicitation

MCP 서버가 도구 호출 중에 사용자에게 입력을 요청하면, Octomind는 이를 유발한 세션과 도구 호출 범위의 ACP
`elicitation/create` 요청으로 클라이언트에 전달합니다. 클라이언트가 `initialize`에서
`clientCapabilities.elicitation`을 알려야 합니다. `form` capability가 있으면 폼 요청을 전달하고, URL 요청에는
`url` capability도 필요합니다. capability가 없으면 elicitation을 거절합니다. 클라이언트의
`accept`(content 포함), `decline`, `cancel` 답은 MCP 서버에 그대로 돌아갑니다.

## 확장 명령

프롬프트로 보내는 슬래시 명령 외에, 호스트는 `octomind/command` ACP 확장 메서드로 세션 명령을 프로그래밍 방식으로
호출할 수 있습니다.

> 앞의 `_`는 전송되는 메서드 이름의 일부입니다. 에이전트는 `_octomind/command`와 일치시킵니다.

전송 형식에는 앞 밑줄과 명령의 앞 슬래시를 포함합니다(WebSocket 명령과 다름).

```json
{"jsonrpc":"2.0","id":8,"method":"_octomind/command","params":{"session_id":"editor-session","command":"/mcp","args":["list"]}}
```

**요청**(`CommandRequest`):

| 필드 | 타입 | 비고 |
|-------|------|-------|
| `session_id` | string | 명령을 실행할 세션 |
| `command` | string | 실행할 명령, 예: `/info` |
| `args` | string[] | 선택적 인수(기본값 `[]`) |

**응답**(`CommandResponse`):

| 필드 | 타입 | 비고 |
|-------|------|-------|
| `success` | bool | 명령이 성공했는지 |
| `output` | JSON \| null | 구조화 명령 출력(있을 때) |
| `error` | string \| null | `success`가 false일 때 오류 메시지 |

예를 들어 처리한 명령은 다음을 반환할 수 있습니다.

```json
{"jsonrpc":"2.0","id":8,"result":{"success":true,"output":null,"error":null}}
```

명령 결과는 다음과 같이 응답에 매핑됩니다.

| 명령 결과 | 응답 |
|----------------|----------|
| Handled | `success: true`, `output: null`, `error: null` |
| Handled with output | `success: true`, `output` = 명령의 JSON |
| Exit, 또는 `/new` 같은 세션 전환 | `success: true`, `output` = `{ "action": "exit" }` |
| 사용자 입력으로 취급(알 수 없는 명령) | `success: false`, `error` = `"Unknown command: <command>"` |

확장 메서드의 `/done`은 압축만 하며 뒤의 `args`는 무시합니다. 뒤의 지시를 처리하려면 `session/prompt`에서 `/done`을
보내십시오. `/status` 같은 다른 세션 명령은 두 채널 모두에서 동작합니다.

```json
{"jsonrpc":"2.0","id":10,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/status agents"}]}}
```

## 취소

`session/cancel` 알림은 대상 세션에 진행 중인 작업을 멈추라고 알립니다. 그러면 대기 중인 프롬프트는
`StopReason::EndTurn` 대신 `StopReason::Cancelled`를 반환합니다. 에이전트는 스레드 하나에서 실행되므로, 중지는 실행 중인
작업이 다음에 대기할 때(예: 네트워크 응답)에야 효력이 있습니다.

프롬프트 실행 중에 JSON-RPC 요청 ID 없이 취소를 보냅니다.

```json
{"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":"editor-session"}}
```

같은 세션의 프롬프트와 확장 명령은 같은 배타 잠금을 기다립니다. 취소는 활성 작업에 신호를 보내며, API 실패는 성공한
취소 결과가 아니라 JSON-RPC 오류를 반환할 수 있습니다.

## 자주 묻는 질문

| 증상 | 확인할 것 |
|---------|---------------|
| 편집기에 명령이 나오지만 거기서는 아무 일도 안 함 | `/clear`와 `/copy`는 에이전트 머신에서 동작합니다. `/new`는 종료 요청을 알리기만 합니다. |
| `/exit` 후 호스트가 계속 기다림 | `/exit`는 의도만 알립니다. ACP를 끝내려면 하위 프로세스 stdin을 닫으십시오. |
| 웹훅이 요청을 받지 못함 | ACP에는 `--hook` 플래그가 없고 HTTP 리스너를 시작하지 않습니다. run 데몬을 사용하십시오. |
| 확장 메서드를 찾을 수 없음 | 전송에는 `_octomind/command`를, 명령은 `/info` 등 슬래시 접두 명령을 보내십시오. |
| 사용량이나 검증 데이터가 없음 | 알림의 `params._meta`와 결과의 `result._meta`를 보존하십시오. |
| 시작 응답이 없음 | 위의 로그 파일 세 개와 캡처한 부트스트랩 stderr를 확인하십시오. |

## 에이전트 기능(capability)

`initialize` 응답은 다음을 알립니다.

- **프로토콜 버전**: `ProtocolVersion::LATEST`(번들 `agent_client_protocol` 크레이트가 지원하는 최신 버전).

- **에이전트 신원**: `agentInfo` = `{ name: "octomind", version: <crate version> }`.
- **세션 관리**: `loadSession: true` — `session/new`와 `session/load`(세션 ID로 재개)를 모두 지원합니다.

- **프롬프트**: `image: true`(인라인 base64 이미지)와 `embeddedContext: true`(임베디드 텍스트 리소스와 영상.
  [프롬프트 콘텐츠](#프롬프트-콘텐츠) 참고).

- **MCP**: `http: true` — 클라이언트가 HTTP MCP 서버를 제공하도록 HTTP 전송을 알립니다. SSE는 지원하지
  **않으며** 그런 서버는 조용히 건너뜁니다.

- **취소**: 진행 중인 프롬프트를 취소할 수 있습니다.
- **확장 명령**: `_meta["octomind.dev"] = { commands: true }`는 `octomind/command` 확장 메서드 지원을
  알립니다([확장 명령](#확장-명령) 참고).

## 알리는 슬래시 명령

세션이 생성되면 에이전트는 클라이언트가 제공할 수 있는 슬래시 명령을 나열한 `AvailableCommandsUpdate`를 보냅니다.
이름은 앞의 `/`를 **빼고** 보냅니다(표시할 때 클라이언트가 붙임). 이는 ACP가 알리는 집합이며 대화형 CLI의 전체
명령 집합과 다릅니다.

| 명령 | 입력 힌트 | 설명 |
|---------|-----------|-------------|
| `help` | — | 사용 가능한 명령 표시 |
| `role` | `<role_name>` | 현재 역할 확인 또는 변경 |
| `model` | `<provider:model>` | 현재 AI 모델 확인 또는 변경 |
| `done` | — | 대화 컨텍스트 강제 압축. 세션에서 학습하는 플러그인이 있으면 백그라운드에서 교훈 추출도 시작 |
| `info` | — | 이 세션의 토큰·비용 내역 표시 |
| `clear` | — | 화면 지우기 |
| `copy` | `[last\|assistant\|user\|all]` | 마지막 응답을 클립보드에 복사 |
| `context` | `[all\|assistant\|user\|tool\|large]` | 세션 컨텍스트 표시 |
| `list` | `[page]` | 사용 가능한 모든 세션 나열 |
| `new` | `[title]` | 종료 요청을 알리기만 함. 세션은 `session/new`로 만드십시오 |
| `rename` | `[title]` | 세션 표시 제목 설정(제목이 없으면 지움) |
| `reply` | `[N\|words]` | 이전 답변을 인용 텍스트로 반환 |
| `run` | `<command_name>` | 명령 레이어 실행 |
| `workflow` | `<workflow_name> [input]` | tap 워크플로 목록을 보거나 하나를 실행 |
| `mcp` | `[info\|list\|full\|health\|dump\|validate]` | MCP 서버 관리 |
| `plan` | — | 현재 계획 표시 |
| `prompt` | `[template_name]` | 프롬프트 템플릿 관리 |
| `image` | `<path>` | 다음 메시지에 이미지 첨부 |
| `video` | `<path>` | 다음 메시지에 영상 첨부 |
| `loglevel` | `[none\|info\|debug]` | 로깅 수준 설정 |
| `report` | `[day\|week\|month] [here]` | 이 세션의 상세 사용 보고서 생성. `day`, `week`, `month`는 대화형 CLI 세션을 일·프로젝트별로, `here`는 현재 프로젝트만 |
| `skill` | `[name\|pattern\|page]` | 스킬 목록, 필터, 전환 |
| `effort` | `[none\|low\|medium\|high\|xhigh\|max]` | 추론 effort 수준 확인 또는 변경 |
| `schedule` | `[list\|add\|remove\|edit] [<id>] [when=...] [message=...] [every=...]` | 미래 시점에 주입할 메시지 예약 |
| `status` | `[agents\|monitors\|jobs]` | 활성 에이전트, MCP 작업, 명령 모니터 표시 |
| `share` | — | 세션을 업로드하고 공유 URL 출력 |
| `analyze` | — | 세션의 웹 뷰어 URL 출력. 에이전트 머신에서만 동작 |
| `usage` | — | 로그인한 Octomind 계정의 지출과 할당량 표시 |
| `login` | — | Octomind 계정 로그인 흐름 시작 |
| `exit` | — | 종료 요청을 알림. 하위 프로세스 종료는 호스트가 담당 |

슬래시 명령은 ACP 사양대로 일반 `session/prompt` 텍스트로 보냅니다. 에이전트는 `/`로 시작하는 프롬프트를 AI
파이프라인 *전에* 가로채 세션 명령 핸들러로 실행하고 결과를 `agent_message_chunk`로 스트리밍합니다. `/done`(뒤에
지시를 붙일 수 있음, 예: `/done now write tests`)은 가장 먼저 가로챕니다. 대화를 압축하고 status 청크를 보고한 뒤,
뒤의 지시가 있으면 일반 프롬프트로 이어서 처리합니다.

예를 들어 프롬프트 채널로 MCP 정보를 요청합니다.

```json
{"jsonrpc":"2.0","id":5,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/mcp list"}]}}
```

인수 예제는 [세션 명령](../reference/02-session-commands.ko.md) 레퍼런스를 참고하십시오. 플러그인은 목록에 자체 명령을 추가할
수 있습니다. `/done`은 대화를 압축하며, 세션에서 학습하는 플러그인은 교훈 추출도 시작합니다. `clear`와 `copy`는 에이전트
머신에서 실행되므로 편집기를 지우거나 편집기 클립보드에 복사하지 않습니다. `/reply`는 인용한 답을 JSON 텍스트로
반환하며 편집기 입력란을 채울 수는 없습니다.

## 하위 MCP 서버에 전달하는 세션 컨텍스트

이는 호스트와의 ACP 핸드셰이크 일부가 **아닙니다**. Octomind가 MCP 서버에 내려보내는 클라이언트 정보입니다. 최신 MCP
요청은 요청마다 담고(공유 연결에서도 각 도구 호출이 자기 세션을 명시), 레거시 대체는 `initialize`에 담습니다. 두 경우
모두 `capabilities.experimental.session`은 다음 형태입니다.

```json
{
  "capabilities": {
    "experimental": {
      "session": {
        "role": "developer",
        "spec": "general",
        "project": "3f9a2c71d04b8e65",
        "session_id": "editor-session",
        "workdir": "/home/me/my-project",
        "git": true,
        "shell": true,
        "context_epoch": 1760697600000000000
      }
    }
  }
}
```

`project`는 `workdir`의 `octolib::utils::path_to_id` 해시, `workdir`은 세션의 기준 디렉터리,
`git`은 `workdir` 자체가 git 저장소 루트인지, `shell`은 세션이 그 서버의 `shell` 도구를 호출할 수 있는지,
`context_epoch`(최신 요청만)는 모델이 제공받은 도구 결과를 잃을 때마다 바뀌는 값입니다. 필드 세부와 서버가 따르는
규칙은 [MCP 서버 개발](../dev/03-mcp-server-development.ko.md#외부-서버의-세션-컨텍스트)에 있습니다.

## 함께 보기

- [ACP 구현](../../src/acp/agent.rs), [확장 디스패치](../../src/acp/commands.rs), [CLI
  플래그](../../src/commands/acp.rs).

- [공유 명령 핸들러](../../src/session/chat/session/commands/mod.rs)와 [ACP 하위 프로세스
  클라이언트](../../src/acp/driver.rs).

- [WebSocket 서버](01-websocket-server.ko.md) — JSON 프레임 전송과 공유 이벤트 형태.
- [데몬 모드와 웹훅 훅](03-daemon-and-hooks.ko.md) — `run`을 통한 외부 주입.
- [편집기 연동](../usage/12-editor-integration.ko.md) — 편집기 설정.
- [세션 명령](../reference/02-session-commands.ko.md) — 명령 인수와 예제.
