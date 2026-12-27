# 구조화 출력: LLM 응답용 JSON Schema와 JSONL

Octomind 세션 활동을 JSONL로 소비하고, JSON Schema 형태의 모델 답을 기계 판독 형식으로 요청하는 가이드입니다. 스크립트와
클라이언트용입니다.

두 옵션은 하는 일이 다릅니다. `--format jsonl`은 세션이 하는 일을 JSON 이벤트로 출력하고, `--schema`는 모델에게 지정한
JSON Schema 형태로 답해 달라고 요청합니다. WebSocket과 ACP는 자체 프로토콜로 활동을 노출합니다.

## JSONL 시작하기

`run` 명령은 두 값을 받는 `--format` 플래그가 있습니다.

- `plain` — 사람용 터미널 출력(기본).
- `jsonl` — stdout에 한 줄당 JSON 객체 하나(JSON Lines).

다른 값은 세션 시작 전에 인수 파서가 거부합니다.

`--format jsonl`을 설정하면 Octomind가 비대화형 모드로 전환해 **stdin**에서 프롬프트를 읽고 세션을 JSONL로
스트리밍합니다.

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

태그를 생략하면 설정 기본값(`assistant`로 제공)을 씁니다.

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

참고:

- 세션을 제공하는 하위 명령 중 `--format`은 `run`의 것이며, `server`와 `acp`는 자체 프로토콜을 씁니다. 별도
  `workflow` 명령도 `--format`을 받으며 `jsonl`만 stdout 이벤트를 냅니다.
- 일반 일회성 실행에서 `--format`은 파이프 stdin이 필요합니다. `--format` 없이 리디렉션 stdin도 plain 출력의 비대화형
  실행을 시작합니다. 빈 파이프는 거부합니다. stdin이 터미널이면 `--format jsonl --daemon`은 초기 프롬프트 없이 시작할 수
  있습니다.
- 기본값은 `assistant`(내장 기본 tap `muvon/tap`의 tap 에이전트)이며, 기본 설정은 로컬 역할 `task_refiner`,
  `task_researcher`, `reduce`도 제공합니다. (전체 플래그는 [CLI 레퍼런스](../reference/01-cli-reference.ko.md), 이름은
  [역할](06-roles.ko.md) 참고.)

## JSONL 스트림의 내용

각 줄은 JSON 객체 하나입니다. 세션 이벤트는 `type`으로 구분합니다. 파이프로 전달한 슬래시 명령의 결과에는 `type` 대신
최상위에 `command_type`이 있을 수 있습니다. 다음 표는 세션 이벤트 목록입니다.

| `type` | 의미 | 주요 필드 |
|--------|---------|-----------|
| `assistant` | assistant 응답 텍스트 | `content`, `session_id` |
| `thinking` | 모델 추론/thinking 내용(답과 별개) | `content`, `session_id` |
| `tool_use` | 에이전트가 도구를 호출하기 직전 | `tool`, `tool_id`, `server`, `params`, `session_id` |
| `tool_result` | 도구 호출 결과 | `tool`, `tool_id`, `server`, `content`, `success`, `session_id` |
| `cost` | 토큰/비용 회계 | `session_tokens`, `session_cost`, `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`, `session_id` |
| `status` | 중요하지 않은 상태나 정보 | `message`, `session_id?`, `data?` |
| `error` | 오류 메시지 | `message`, `request_id?` |
| `retry` | 실패한 모델 호출을 곧 재시도함. 턴은 끝나지 않음 | `purpose`, `provider`, `model`, `attempt`, `max_retries`, `delay_ms`, `reason`, `message`, `session_id?` |
| `mcp_notification` | MCP 서버에서 전달한 알림 | `server`, `method`, `params`, `tool_id?` |
| `skill` | 스킬 수명 주기 이벤트(`activate` / `use` / `forget`) | `action`, `name`, `trigger?`, `session_id` |
| `evolution` | 생성 동작 수명 주기 이벤트 | `action`, `id`, `name`, `kind`, `state`, `scope`, `session_id` |
| `injected` | 루프에 주입한 사용자 아닌 메시지(schedule, monitor, 백그라운드 에이전트/job, tap 실행, 스킬, 웹훅, guardrail, …) | `source_kind`, `source_label`, `content`, `session_id` |

`session_cost`는 항상 숫자입니다. 가격을 모르는 요청은 `0`으로 계산하며, 그때 이벤트에 `unpriced: true`가 담깁니다.

WebSocket 전송은 유효한 클라이언트 프레임에 요청 상관관계와 세션 식별자를 담은 `ack`도 보냅니다. 파이프
`run --format jsonl`에는 확인할 WebSocket 입력 프레임이 없습니다.

`jsonl` 실행의 예시 이벤트(물리적 줄당 객체 하나):

```jsonl
{"type":"status","message":"Session created: my-session","session_id":"my-session"}
{"type":"tool_use","tool":"mcp","tool_id":"call_abc","server":"runtime","params":{"action":"list"},"session_id":"my-session"}
{"type":"tool_result","tool":"mcp","tool_id":"call_abc","server":"runtime","content":"No MCP servers configured or registered.","success":true,"session_id":"my-session"}
{"type":"assistant","content":"No additional MCP servers were found.","session_id":"my-session"}
{"type":"cost","session_tokens":1234,"session_cost":0.0,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":30,"cache_write_tokens":4,"reasoning_tokens":0,"session_id":"my-session"}
```

모든 assistant 메시지를 스트리밍하려면 `jq`로 거릅니다(`jq`는 별도 설치).

```bash
echo "Summarize recent changes" | octomind run --format jsonl \
  | jq -r 'select(.type == "assistant") | .content'
```

완료한 일회성 실행의 마지막 assistant 메시지만 원하면 이벤트를 모아 마지막을 고릅니다.

```bash
printf '%s\n' 'Summarize recent changes' | octomind run --format jsonl \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content // empty'
```

이는 EOF를 기다리므로 데몬 세션에는 스트리밍 필터를 쓰십시오. 앞 단계 명령(생산자)의 종료 상태와 `error` 이벤트를 모두 확인하십시오.
세션 초기화 전 실패는 stderr에 나타날 수 있습니다.

### 파이프로 전달한 슬래시 명령

두 필드를 모두 확인해 각 줄을 구분합니다. 새 세션 `notes`에서 모델에 한 번 요청하면 이 예제는 `assistant`, `cost`,
`cost`에 이어 `list`, `effort`를 출력합니다.

```bash
echo 'hello' | octomind run --format jsonl --name notes > notes.jsonl
jq -r '.type // .command_type' notes.jsonl
echo '/list' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
echo '/effort' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
```

두 명령 모두 결과를 출력하고 종료하므로 뒤따르는 `cost` 이벤트를 기다리지 마십시오. WebSocket은 명령 결과를
`status.data`에 담습니다. 다음은 CLI 결과에서 일부 필드만 추린 예입니다.

```jsonl
{"command_type":"list","sessions":[{"name":"notes"}],"total_sessions":1}
{"command_type":"effort","new_effort":"medium","changed":false}
```

### 세션 누적 비용 읽기

일회성 실행은 종료 시 `cost` 이벤트를 한 번 더 보낼 수 있습니다. 파일을 끝까지 읽고 각 `session_id`의 마지막
`session_cost`를 사용하십시오. 누적값이므로 서로 더하지 마십시오. 위 예제처럼 세션이 하나라면 다음 필터를
사용하십시오.

```bash
jq -s 'map(select(.type == "cost")) | last.session_cost // empty' notes.jsonl
```

요청 비용이 0.01달러라면 `0.01`이 두 번 나와도 합계는 0.01달러입니다.
`--resume`으로 재개한 뒤에는 이전 누적 비용을 빼면 이번 턴의 비용을 추정할 수 있습니다(`0.02 - 0.01 = 0.01` USD).

## 스키마 강제(`--schema`)

이 스키마를 `todos.schema.json`으로 저장합니다.

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["todos"],
  "properties": {
    "todos": {"type": "array", "items": {"type": "string"}}
  }
}
```

파일을 `octomind run`에 넘겨 그 형태의 답을 요청합니다.

```bash
printf '%s\n' 'List three follow-up tasks for a completed deployment' | octomind run --format jsonl --schema todos.schema.json
```

- 스키마는 도구 뒤 후속과 데몬 턴을 포함해 이 프로세스의 모델 요청 전체에 첨부됩니다. 활동 이벤트의 바깥 형태는 그대로이며,
  `assistant.content` 문자열에 모델의 답이 담깁니다.
- 모델의 제공업체가 구조화 출력 지원을 보고해야 하며 아니면 시작 시 실행이 실패합니다. 그 보고는 Octomind를 빌드할 때
  사용한 제공업체 라이브러리에서 오며, 모든 경로가 스키마를 강제한다고 보장하지는 않습니다.
- `--model`처럼 스키마는 **런타임 재정의**입니다. 세션에 저장하지 않으므로 재개할 때 다시 넘기십시오.
- 파일은 JSON으로 파싱되고 루트가 객체여야 합니다. Octomind는 로드 시 전체 스키마를 컴파일하지 않습니다. 바로 쓰는 예는
  [`config-templates/todos.schema.json`](../../config-templates/todos.schema.json)에 있습니다.
- `--schema`는 `octomind run`에만 있습니다. WebSocket과 ACP 세션 초기화 메시지는 스키마를 받지 않습니다.

스키마 형태의 성공한 답도 이벤트로 감쌉니다.

```json
{"type":"assistant","content":"{\"todos\":[\"Check logs\",\"Verify health\",\"Record the release\"]}","session_id":"deployment"}
```

답은 이벤트 봉투와 따로 디코드합니다.

```bash
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content | fromjson'
```

재개할 때 스키마를 다시 넘깁니다.

```bash
printf '%s\n' 'List remaining tasks' | octomind run --name deployment --format jsonl --schema todos.schema.json
```

답은 자신의 애플리케이션에서 스키마에 대해 검증하십시오. 시작 시 확인과 JSON 파싱은 모든 답이 스키마를 만족한다고
보장하지 않습니다.

압축은 이를 따로 확인합니다. 제공업체가 해당 모델에 스키마를 강제한다고 알리면 압축은 strict JSON 스키마를 보내고,
아니면 XML을 요청해 로컬에서 파싱합니다. 설정은 [컨텍스트 압축](08-compression.ko.md)을 참고하십시오.

## 양방향 클라이언트

추가 턴을 보내야 하는 클라이언트에는 서버 모드를 시작합니다.

```bash
octomind server --host 127.0.0.1 --port 8080
```

또는 ACP 클라이언트가 실행하게 합니다.

```bash
octomind acp
```

WebSocket은 JSONL과 같은 이벤트 계열을 씁니다. session 프레임을 보내고 status를 기다린 뒤 user 메시지를 보냅니다.

```jsonl
{"type":"session","request_id":"create-1","session_id":"deployment"}
{"type":"message","request_id":"turn-1","session_id":"deployment","content":"Summarize the deployment status"}
```

`ack`는 유효한 프레임의 접수를 확인할 뿐 작업 완료가 아닙니다. 확인/오류 상관에는 `request_id`를, 세션 이벤트에는
`session_id`를 쓰십시오. 브라우저 연결에는 일치하는 `--allow-origin`이 필요합니다.

```bash
octomind server --allow-origin http://localhost:3000
```

ACP는 활동을 네이티브 세션 업데이트로 매핑하고 `_octomind/command` 요청을 지원합니다. 완전한 명령 페이로드는
[편집기 연동](12-editor-integration.ko.md)을 참고하십시오. 두 전송 모두 세션 생성 시 스키마를 받지 않습니다.

## 자주 묻는 질문

**답이 왜 여전히 문자열인가요?** `--schema`는 `assistant.content` 안의 답 형태를 정합니다. 그 문자열을 JSON으로
파싱하십시오. 이벤트 봉투는 그대로입니다.

**시작에서 왜 스키마를 거부하나요?** 파일이 읽히고, 유효한 JSON이며, 최상위가 객체인지 확인하십시오. 모델이 구조화 출력을
지원하지 않는다고 보고하면 `--model`로 호환 모델을 고르십시오.

**Octomind가 실패했는데 파이프라인이 왜 성공해 보였나요?** Bash에서는 `pipefail`을 켜서 뒤쪽 필터가 앞 명령의 실패를 가리지 않게 하십시오.

```bash
set -o pipefail
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -c 'select(.type == "assistant")'
```

## 소스 참고

- [CLI와 stdin](../../src/commands/run.rs)
- [이벤트 페이로드](../../src/protocol.rs)
- [스키마 로드와 기능 게이트](../../src/session/completion.rs)
- [압축 JSON/XML 선택](../../src/session/chat/conversation_compression/ai.rs)

## 함께 보기

- [CLI 레퍼런스](../reference/01-cli-reference.ko.md)
- [워크플로](09-workflows.ko.md)
- [컨텍스트 압축](08-compression.ko.md)
- [편집기 연동](12-editor-integration.ko.md)
- [WebSocket 서버](../integration/01-websocket-server.ko.md)
