# Octomind AI 에이전트 런타임의 아키텍처

이 기여자 가이드로 CLI 설정에서 세션, MCP 도구, 플러그인까지 Octomind 런타임의 요청 흐름을 추적하십시오. 코드를 바꿀 때
지켜야 할 런타임 경계를 정리합니다.

## 진입점과 세션 설정

`src/main.rs`는 clap 하위 명령을 파싱하고 `Config`를 로드한 뒤 `src/commands/`로 디스패치합니다. 인수 없는 `octomind`는
기본 `run` 인수를 사용합니다.

| 모드 | 명령 핸들러 | 세션 설정 |
|------|-----------------|---------------|
| 대화형 또는 파이프 CLI | `src/commands/run.rs` | `src/session/chat/session/main_loop.rs` |
| WebSocket | `src/commands/server.rs` | `src/websocket/server.rs` |
| ACP stdio | `src/commands/acp.rs` | `src/acp/agent.rs` |
| 외부 워크플로 | `src/commands/workflow.rs` | `src/workflow/proc.rs`가 구동하는 자식 `octomind run --format jsonl` 프로세스 |

모든 전송 계층은 역할과 `SessionMode`를 `with_session_id` 안에서 `src/session/context.rs`의 `init_session_services`에
전달합니다. 호출자는 CLI `init_session_runtime`(대화형과 파이프), ACP `new_session`과
`load_session`(`initialize`는 아님), WebSocket 바인드와 디스크에서 다시 로드하는 경로입니다. 세션 키 상태는 그곳에 추가하고
단일 전송이 아니라 `cleanup_session`에서 해제하십시오. 생성한 세션 작업도 `with_session_id`에 들어가야 합니다.

MCP elicitation은 예외입니다. 각 전송은 사용자가 응답하는 방식에 따라 answerer를 설정합니다. 대화형 CLI는 세션을
전환할 때 다시 설정합니다. answerer 소유권, 라우팅, 정리는 [MCP elicitation](03-mcp-server-development.ko.md#elicitation)을
참고하십시오.

CLI `run` 경로는 `octomind send` IPC 리스너와 설정한 웹훅 리스너를 소유합니다. ACP와 WebSocket은 자체 전송을
사용하며 비동기 스케줄·작업 이벤트를 위한 inbox 모니터를 생성합니다.

다음 진입점으로 세션을 시작하거나 전송을 선택합니다(각각 따로 실행).

```bash
octomind login
octomind run --name architecture-notes
printf '%s\n' 'Explain the session initialization contract.' | octomind run --format jsonl
octomind acp
octomind server --host 127.0.0.1 --port 8080
```

`run`은 메시지 인수가 아니라 역할/태그 위치 인수를 받습니다. 파이프 프롬프트는 stdin에서 옵니다. `--format plain`과
`--format jsonl`은 비대화형 출력을 명시적으로 선택합니다. ACP는 stdio 프로토콜로 통신하는 클라이언트를 기대하고,
WebSocket 명령은 터미널 프롬프트를 읽지 않고 클라이언트를 기다립니다. 워크플로 정의는
[워크플로](../usage/09-workflows.ko.md)를 참고하십시오.

### 호스팅 ACP와 답장 없는 실행

tap 실행이나 `[[commands]]`의 ACP 항목은 `src/acp/driver.rs`의 `run_acp_command`를 거칩니다. 그 `open_peer`는
`src/acp/hosted.rs`의 `AcpCommand::parse`와 `Agent::start`를 사용해, 같은 환경을 보게 되는 경우 이 바이너리의
ACP 명령을 메모리 파이프 위의 다른 스레드에서 서비스합니다. 같은 드라이버는 다른 실행 파일, 샌드박싱,
`--resume-recent`, 다른 작업 디렉터리, 이미 호스팅된 에이전트 ID, 이름이 같은 연결된 MCP 서버의 충돌하는 실행 설정
(`runs_with_other_launch`)에는 자식 프로세스를 시작합니다.

호스팅 에이전트는 세션이 아니라 프로세스를 공유합니다. 세션 로컬 도구 맵과 served-session 텔레메트리를 사용합니다.
ACP의 프로세스 전역 플래그 쓰기는 호스트에 넣지 마십시오. `initialize`는 `on_agent_thread()`를 확인하며,
`is_hosted()`는 그 스레드 밖의 세션 태스크도 인식합니다. 호스팅 진단은 `acp-debug.log`에 기록됩니다. 릴리스 모드에서
호스팅 에이전트의 패닉은 전체 프로세스를 중단시키며, MCP 연결은 프로세스가 종료할 때까지 열려 있습니다.

`src/session/prompt.rs`의 `no_reply_section`은 호스팅·tap 에이전트를 포함해 Octomind가 구동하는 에이전트에는
`<delegated_run>`을, 워크플로 단계를 포함한 그 밖의 비대화형·JSONL 실행에는 `<autonomy>`를 주입합니다.
대화형 CLI, WebSocket, 일반 IDE ACP 세션은 둘 다 받지 않습니다. delegated 플래그는 `initialize`의 ACP 클라이언트
신원이나 `is_hosted()`에서 옵니다(`src/agent/inputs.rs`의 `is_delegated` 참고).
두 섹션은 `NO_REPLY_RULES`를 공유합니다. 이 규칙은 tap 프롬프트, 스킬, 워크플로 단계가 아니라 런타임에서 여러
모델에 걸쳐 바꾸고 테스트하십시오. 그쪽에는 명시적 승인이 필요한 동작과, 승인을 요청할 수 없을 때의 분야별 기본값만
지정해야 합니다.

## 설정과 역할

`src/config/loading.rs`의 `Config::load`는 설정 경로를 고르고 필요하면 파일을 업그레이드한 뒤, 디렉터리의 모든 TOML
파일을 병합합니다. `config.toml`을 먼저, 일반 파일을 알파벳순으로, `mcp-*.toml` 파일을 마지막에 로드합니다.
테이블은 깊게 병합하고, 테이블 배열은 이어 붙인 뒤 각 `name`의 마지막 전체 항목을 남기며, 스칼라 배열은 이전 배열을
대체합니다. 그 뒤에 역직렬화, 역할 맵 구성, 검증을 합니다. `OCTOMIND_CONFIG_PATH`는 파일과 해당 파일이 있는 디렉터리를
선택하며, 파일 하나만 격리해 로드하는 것이 아닙니다.

`src/config/merge.rs`의 `Config::get_merged_config_for_role`은 역할이 참조하거나 정확한 문자열 `auto_bind`로 일치한
서버를 선택합니다. 비어 있지 않은 역할 `allowed_tools` 목록은 명시적 `server_refs`를 필터링합니다. `auto_bind`로
추가한 서버에는 해석 과정에서 `"<server>:*"`를 그 목록에 덧붙일 수 있지만, 서버 자체의 `tools` 필터나 전역
`[mcp].allowed_tools` 허용 목록을 우회하지는 않습니다. 병합에서도 전역 필터는 분리해 유지하십시오.
필터가 도구를 하나도 허용하지 않는 서버는 버립니다. 서버의 빈 `tools` 목록은 *없음*이 아니라 *전부*입니다.

대화형 CLI 역할에는 보통 `schedule`과 `monitor` 오버레이가 붙고, 파이프, ACP, WebSocket 경로는 일반 역할 병합을
유지합니다. 직접 작성한 역할에 변경 불가능한 도구-서버 허가 맵이 있으면 auto-bind, 재병합, 오버레이 어느 것도 그 허가를
넓힐 수 없습니다.

예를 들어 설정 디렉터리에 둔 다른 파일 `roles.toml`에 이 역할을 추가합니다. 같은 이름의 항목을 대체할 때는 전체 역할 정의가
필요하며 이름은 정확히 일치해야 합니다.

```toml
[[roles]]
name = "architecture_reader"
system = "Explain the supplied architecture text. State what the text does not establish."
welcome = "Paste the source or question to inspect."

[roles.model]
max_tokens = 8192

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind config --validate
octomind run architecture_reader
```

### 모델 용도

Octomind는 두 용도로 모델 요청을 하며, `src/providers.rs`의 `ModelPurpose`로 표현합니다. enum에는 Octomind 허브와의
계약의 일부인 `Supervisor` 변형이 아직 있지만, 지금 octomind 코드는 이를 보내지 않습니다.

| 용도 | 설정 소유자 | 일반적인 호출자 |
|---------|---------------------|-----------------|
| Main | `[model]`, 역할 프로필과 런타임 이름 재정의 | 일반 세션과 워크플로 단계 요청 |
| Compression | `[compression.model]` | 대화 압축 |

전체 `[model]` 프로필이 상속의 기준입니다. 역할과 `[compression.model]` 테이블은 부분 재정의입니다. 두 용도의
기본값은 위처럼 `octomind login`으로 인증하는 `octohub:auto`입니다. `src/config/model.rs`는 빠진 재정의 필드를
메인 프로필에서 채우며, 명시적 압축 기본값은 `config-templates/default.toml`에서 옵니다. Besydr 같은 플러그인은 자체
모델 설정을 사용합니다.

## MCP 활성화와 도구 라우팅

런타임은 다음 내장 서버를 라우팅합니다.

| 서버 | 제공 도구 |
|--------|--------------|
| `core` | 코드 모드(`code`와 카탈로그 검색); 어텐션이나 어텐션 거버넌스를 켜면 `recall`; 위임된 세션에서는 `context` |
| `orchestration` | `tap`, `schedule`, `monitor` |
| `runtime` | `mcp`, `skill`, `capability` 관리 |
| `local` | `<workdir>/.agents/tools/` 아래의 실행 가능한 프로젝트 도구 |

`initialize_servers_for_role_with_callback`이 설정한 stdio·HTTP 서버를 시작하고 진행 상황을 보고합니다.
그런 다음 `tool_map::initialize_tool_map`이 보이는 도구 이름마다 서버 설정에 매핑합니다. 호출은
`execute_tool_call`과 `try_execute_tool_call`을 거칩니다. 내장 호출은 `route_builtin_tool`에 도달하고, 외부 호출은
`mcp::server::execute_tool_call`로 전달됩니다.

두 개의 목록이 있습니다. `get_available_functions`는 호출 가능한 모든 도구를 반환해 라우팅과 표시에 씁니다.
`get_model_functions`는 모델에 보내는 것을 반환합니다. `[mcp] code_mode`가 켜져 있으면(기본값) 내장 도구와, 세션에
외부 도구가 있으면 `code`입니다. 외부 도구 이름은 `code` 설명의 카탈로그가 됩니다. 그 카탈로그가
`mcp_response_tokens_threshold` 토큰(기본값 20000, `0`이면 제한 없음)보다 길면 `src/mcp/code/mod.rs`는 대신
서버 목록을 보내고 `search_tools` 도구를 추가합니다. 스크립트는
`help("server")`로 서버를 조회할 수도 있습니다. 스크립트의 도구 호출은 다시 `execute_tool_call`을 거치므로
가드레일과 `tool.before` 검사가 각각에 적용됩니다.

동적 MCP 서버는 런타임에 도구 맵을 갱신합니다. 세션 컨텍스트가 활성일 때 그 레지스트리는 세션 키를 가지며, 실행
검사는 다른 세션이 소유한 동적 도구를 거부합니다. `<workdir>/.agents/tools/`의 프로젝트 로컬 실행 도구는 합성
`local` 서버를 사용하며 현재 workdir에 대해 다시 검증됩니다.

## 세션 컨텍스트와 비동기 입력

`src/session/context.rs`는 inbox, tap 실행 상태, 스킬, 스케줄, 비공개 tap 역할, 동적 MCP 서버, 그 밖의 런타임
서비스를 세션 ID로 구분합니다. 그 덕분에 기반 MCP 연결을 공유하더라도 동시 ACP·WebSocket 세션이 논리 큐를 공유하지
않습니다. `src/mcp/tool_map.rs`의 `target_tool_map`은 설정이 일치하면 프로세스 맵을 공유할 수 있고, 호스팅 세션과
도구 설정이 다른 세션은 자체 맵을 사용합니다.

비동기 외부 입력은 schedule, monitor, 백그라운드 에이전트/작업, tap 실행, 스킬, inject, 웹훅, 가드레일 훅, 검증기
같은 타입 있는 출처의 `InboxMessage`로 `src/session/inbox.rs`에 들어옵니다. 플러그인 노트는 별도 경로를 사용하며
모두가 inbox 메시지는 아닙니다. CLI 데몬, ACP, WebSocket 루프가 큐를 비우고 주입한 턴마다 같은 AI 응답
파이프라인을 실행합니다.

CLI 데몬은 첫 명령을 실행한 채 다른 터미널에서 보냅니다.

```bash
printf '%s\n' 'Wait for the next request.' | octomind run --name architecture-demo --daemon --format jsonl
```

```bash
octomind send --name architecture-demo 'Explain which session services are initialized.'
```

Unix IPC 소켓은 `$XDG_RUNTIME_DIR/octomind`이나 UID 접미사가 붙은 시스템 임시 디렉터리에 있고, Windows는 명명된
파이프를 사용합니다. 영속 데이터를 공유하더라도 이들은 호스트 로컬입니다(`src/directories.rs`,
`src/commands/send.rs`).

### 사용자 턴과 비동기 도구 호출

턴은 먼저 슬래시 명령을 처리한 뒤, 프롬프트가 가드레일, 파이프, 워크플로, 레이어에 닿기 전에 사용자 입력에 대한
스킬 활성화를 실행합니다. `run_activation`은 두 CLI 루프, ACP `prompt`, WebSocket `handle_user_message`,
`add_inbox_batch`의 inbox 사용자 턴에 모두 유지하십시오. 인라인 tap 기능도 스킬을 활성화합니다. 모델 요청은
`src/session/chat/session/api_executor.rs`에서, 응답 처리와 도구 루프, `run_validators`는
`src/session/chat/response.rs`에서 시작하십시오.

`mcp.async_yield_seconds`보다 오래 걸리는 적격 도구 호출은 백그라운드 작업으로 계속될 수 있습니다(기본값 `0`이면
이 기능은 꺼져 있습니다).
yield, 인계, 실행 중 알림, `wait` 로직은 `src/session/chat/response/async_calls.rs`에 있습니다.
결과는 `src/session/background_jobs.rs`에 저장되고 `src/session/chat/response/tool_execution.rs`의
`add_late_tool_results`를 통해 대화 기록에 다시 합류합니다. `src/providers.rs`의 `project_async_results`는 네이티브
비동기 지원 유무에 맞춰 제공업체용으로 가공합니다.

### 출력 대상

`src/session/output.rs`의 출력 싱크는 `server` feature와 무관한 core `src/protocol.rs`의 `ServerMessage`를
사용합니다.

- `SilentSink`는 CLI 렌더링이 따로 이루어지므로 구조화 이벤트를 버립니다.
- `JsonlSink`는 stdout 한 줄에 서버 메시지 하나를 직렬화합니다.
- `WebSocketSink`는 채널로 서버 메시지를 전달합니다.

ACP는 stdout에 WebSocket JSON을 직렬화하지 않고, 같은 내부 이벤트를 ACP `session/update` 알림과 확장 메타데이터로
변환합니다.

## 지속성과 압축

각 세션은 `src/session/logger.rs`가 결정하는 추가 전용 zstd 압축 JSONL 로그를 사용합니다.
`src/session/persistence.rs`는 요약, 메시지, 명령 기록, 압축/복원 지점, 보관 지식을 다시 재생합니다. 계획과 스케줄
모듈은 같은 로그에서 각자의 스냅샷을 따로 복원합니다.

압축 오케스트레이터는 `src/session/chat/conversation_compression/`의 `check_and_compress_conversation`입니다.
자동 실행은 보통 컨텍스트가 Octomind가 조정하는 토큰 수준(발동선)을 넘을 때까지 기다립니다. 계획 작업이 끝나거나, 새 메시지를
보낼 때 프롬프트 캐시가 만료되어 있으면 더 일찍 시작할 수 있습니다. 쿨다운 때문에 늦춰질 수 있지만 컨텍스트 한도를 넘기면서까지
늦춰지지는 않습니다. `/done`은 `CompressionTrigger::Done`으로 같은 엔진을 사용합니다.
압축에 성공하면 `COMPRESSION_POINT`를 쓰고 새 상태를 저장하며, 제한된 양의 중요 지식을 유지하고
보통 요약에서 빠진 내용을 무손실 아카이브에 보관합니다. PACT는 `compression.attention.enabled`나
`compression.attention.governance.enabled`를 켜면 동작하는 압축 모드입니다(후자는 기본으로 켜져 있음). `conversation_compression/apply.rs`에서 선택적 PACT 압축은
아카이브 검증이 실패하면 중단합니다. 강제 압축은 저장 실패 후에도 계속할 수 있지만 해당 주기에는 정확한 recall이 없습니다.

위의 대화형 `architecture-notes` 세션에서 작업을 마치고 대화를 압축한 뒤 종료합니다.

```text
/done
/exit
```

```bash
octomind run --resume architecture-notes
```

`/done`에는 CLI/ACP 프롬프트 가로채기와, ACP 확장과 WebSocket 명령 메시지용 공유 명령 핸들러가 모두 있습니다.
사용자에게 보이는 동작은 [압축](../usage/08-compression.ko.md)을 참고하십시오.

### 플러그인과 관측성

supervisor와 학습은 octomind의 일부가 아닙니다. 플러그인은 octomind가 이벤트(세션 시작, 각 프롬프트, 도구 호출 전후, 턴
종료)를 보내고 그 답을 적용하는 별도 프로그램입니다. 호스트는 `src/plugins/`, 설정 항목은 `src/config/plugins.rs`입니다.
새 설정에는 플러그인 Besydr 하나가 있습니다. octomind가 예전 내장 supervisor에서 남긴 부분은
`src/session/accounting/`, `src/session/self_report.rs`, `src/session/recite.rs`, `src/session/notice.rs`,
`src/session/repeat_guard.rs`, `src/mcp/tool_shape.rs`, `src/acp/handback.rs`, `src/plugins/workdir.rs`입니다.
사용자 측면은 [Besydr 플러그인](../usage/14-supervisor.ko.md)과 [학습](../usage/13-learning.ko.md)을 참고하십시오.

Octomind는 `max_identical_rounds` 강제 중지, 가드레일, 압축, 계획 상태(`/plan`으로 표시)를 유지합니다.
한 관측 싱크의 내용으로 다른 싱크를 추정하지 마십시오.

- **Accounting:** `src/session/accounting/`은 플러그인과 백그라운드 압축이 세션을 대신해 쓴 지출을 추적하며,
  `/info`와 비용 기록의 `supervisor_accounting` 섹션에 표시합니다.
- **Persistence:** `src/session/mod.rs`의 `SessionInfo`가 영속 세션 기록입니다. 재시작 후에도 남아야 하는 지표만
  여기에 추가하고, `#[serde(default)]`를 사용하며 resume을 검증하십시오. 일시 상태는 세션 키로 둘 수 있습니다.
- **Telemetry:** `src/telemetry.rs`의 `Event`가 익명 전송 스키마를 정의합니다. 사용자 설정의 문자열이 아니라 고정된
  `Count` 변형과 `record_count`를 사용하십시오. `SessionScope::Served` 행은 `record_session`에서 자기 태스크 로컬
  세션의 횟수를 가져가고, `Process` 행은 나머지를 가져갑니다. 새 전송 필드는
  `../octomind-api/app/src/Telemetry/EventModel.php`에서 생산자와 수신자의 필드 허용 목록을 확인하십시오. CLI 종료와
  세션 전환, ACP 연결 해제, WebSocket 닫기·종료·서버 종료, 워크플로 텔레메트리(`record_workflow`)를 점검하십시오.
  패닉 훅은 `error_kind = "panic"`과 소스 전용 `location`을 가진 오류 행을 다음 실행이 보내도록
  `telemetry-crashes.jsonl`에 씁니다. 그곳에 사용자 경로를 기록하지 마십시오.

```text
/info
```

## 문제 해결과 오류 경계

- 명령·설정 계층은 컨텍스트가 있는 오류와 함께 `anyhow::Result`를 사용합니다.
- MCP 매개변수와 도구 실패는 모델이 복구 가능한 도구 오류를 받도록 `Ok(McpToolResult::error(...))`를 반환합니다.
- 중앙 라우팅/취소는 강한 `Err`를 반환할 수 있으며, 응답 파이프라인이 전송 경계에서 드러냅니다.
- ACP는 stdout과 stderr를 프로토콜 트래픽용으로 예약합니다. 트레이싱과 구조화 프로토콜 오류는 Octomind 로그
  디렉터리의 파일로 갑니다.

도구가 없으면 역할의 `server_refs`, 정확한 `auto_bind` 태그, `allowed_tools`를 확인한 뒤 `src/mcp/tool_map.rs`의
매핑을 확인하십시오. 세션 안에서는 다음부터 시작합니다.

```text
/mcp
/loglevel debug
```

세션 상태를 추가할 때는 편집 전에 모든 초기화·정리 경로를 찾으십시오.

```bash
rg -n 'init_session_services|cleanup_session' src/session src/acp src/websocket
```

## 소스 구성

```text
src/
  main.rs                         CLI parsing and subcommand dispatch
  commands/                       run, login, server, acp, tap, send, workflow
  config/                         TOML loading, merge, validation, migrations, roles
  agent/                          tap registry, manifests, capabilities, dependencies
  acp/                            ACP stdio agent and extension commands
  protocol.rs                     shared JSONL, WebSocket and ACP event frames
  websocket/                      WebSocket transport and server
  engine/                         outside coding programs that can run a WebSocket session
  workflow/                       external workflow schema, validation, execution
  mcp/
    mod.rs                        initialization and builtin/external tool routing
    tool_map.rs                   process and per-session tool-to-server maps
    process.rs                    external process state and notification bridges
    server.rs                     stdio and HTTP MCP clients
    core/                         recall and local project tools
    code/                         code mode and catalog search
    orchestration/                tap, schedule, monitor
    runtime/                      mcp, skill, capability management
    oauth/                        OAuth discovery, PKCE, callback, token storage
  session/
    context.rs                    session-keyed service registries
    persistence.rs                session replay and listing
    logger.rs                     compressed JSONL event log
    inbox.rs                      injected-message queue and source labels
    inject_listener.rs            octomind send IPC endpoint
    webhook_listener.rs           HTTP POST → script → inbox
    output.rs                     silent, JSONL, and WebSocket sinks
    chat/
      response.rs                 response and tool-call processing
      conversation_compression/   compression gate, summary, archive, knowledge
      session/                     setup, loops, commands, API preparation/execution
  plugins/                        plugin host: protocol, transports, install, per-session state
  sandbox/                        Linux Landlock and macOS Seatbelt policies
  logging/                        CLI/ACP/WebSocket tracing and ACP error sink
  providers.rs                    octolib adapter and model-purpose tagging
  directories.rs                 data, config, session, log, and runtime paths
```

테스트는 보통 같은 디렉터리의 `*_tests.rs` 파일에 있고 명시적 `#[path = "..."]` 모듈 선언으로 연결됩니다.

## 주요 의존성

- `octolib`: 제공업체 구현, 모델 메타데이터, 로컬 임베딩
- `rmcp`: MCP 클라이언트와 프로토콜 타입
- `agent-client-protocol`: ACP 타입과 stdio 연결 루프
- `tokio`: 비동기 런타임, 태스크, 프로세스, 네트워킹, 채널
- `clap`: CLI 파싱
- `serde`, `serde_json`, `toml`: 설정과 프로토콜 직렬화
- `hyper`: 웹훅 HTTP 서버
- `tokio-tungstenite`: WebSocket 전송
- `crossterm`: 대화형 터미널 입력 상자(원시 키, bracketed paste, 라이브 줄 다시 그리기)

## 함께 보기

- [소스에서 빌드](01-building-from-source.ko.md)
- [MCP 서버 개발](03-mcp-server-development.ko.md)
- [엔진 추가](06-adding-an-engine.ko.md)
- [설정 레퍼런스](../reference/03-config-reference.ko.md)
- [ACP 연동](../integration/02-acp-protocol.ko.md)
- [WebSocket 서버](../integration/01-websocket-server.ko.md)
