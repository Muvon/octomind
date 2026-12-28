# 설정 레퍼런스: Octomind TOML 설정 필드와 기본값

Octomind의 TOML 설정을 편집하거나 로드 오류를 진단할 때 모든 필드와 기본값을 확인하는 레퍼런스입니다. 기본 제공 템플릿
전체, 선택적으로 파싱하는 필드, 모델·역할·도구·플러그인 설정을 다룹니다.

## 시작하기

```bash
octomind config
octomind config --show
octomind config --validate
```

기본 경로는 macOS/Linux의 `~/.local/share/octomind/config/config.toml`, Windows의
`%LOCALAPPDATA%\octomind\config\config.toml`입니다. 경로와 자격 증명 재정의는
[환경 변수](04-environment-variables.ko.md)를 참고하십시오. `--show`는 완전한 TOML 덤프가 아니라 선택한 설정을 표시합니다.
확인 명령에서도 시작 시 설정을 만들거나 마이그레이션할 수 있습니다. 완전한 시작 파일은
[default.toml](../../config-templates/default.toml)을 사용하십시오.

아래 표는 템플릿 순서를 따릅니다. “기본값”은 그 기본 제공 템플릿의 값이며 필수 키를 생략해도 된다는 뜻이 아닙니다. 예제는
그 완전한 파일에 병합할 조각입니다. 기존 테이블을 두 번 선언하지 말고 교체하십시오. 이름 있는 항목의 배열은 이름을
재정의할 때 전체를 교체해야 합니다.

## 여러 파일 설정

Octomind는 분할 파일 설정을 지원합니다. 설정 디렉터리의 모든 `*.toml` 파일을 병합합니다.

1. `config.toml`을 먼저 로드
2. 그 밖의 `*.toml` 파일을 알파벳순으로 로드
3. 테이블은 깊게 병합, 테이블 배열은 이어 붙임, `allowed_tools` 같은 스칼라 배열은 대체
4. 같은 `name`의 배열 항목은 중복 제거(마지막 항목 전체가 우선하며 필드 단위 패치가 아님)
5. 스칼라 값은 뒤의 파일이 덮어씀

그래서 관심사별로 설정을 정리할 수 있습니다(예: `mcp-github.toml`, `commands-custom.toml`).

**특수 사례: `mcp-*.toml` 재정의 파일**

`mcp-*.toml` 패턴의 파일은 알파벳 위치와 관계없이 다른 모든 `*.toml` 파일 **뒤에** 로드합니다. 그래서 `mcp.toml` 같은
앞선 파일에 정의한 같은 이름의 MCP 서버를 확실히 덮어쓸 수 있습니다.

이 처리가 없으면 `mcp.toml`이 사전순으로 `mcp-github.toml` 뒤에 정렬되어 서버 재정의를 조용히 덮어씁니다.

이 메커니즘은 모델이 호출할 수 있는 `mcp` 도구의 `persist` 동작이 사용합니다. 활성화하면
`auto_bind = ["<role>"]`가 있는 `<config_dir>/mcp-<name>.toml`에 씁니다. 비활성 서버를 저장하면 `auto_bind`를
생략합니다. 정의는 남지만 다음 시작 시 자동 활성화되지 않습니다.

선택한 `OCTOMIND_CONFIG_PATH`는 병합할 디렉터리와 주 마이그레이션/저장 경로를 정하며, 로드를 파일 하나로 제한하지
않습니다. 이름이 정확히 `config.toml`인 파일은 여전히 먼저 정렬됩니다. 일반 변경은 로드한 경로에 저장하고,
`config --upgrade`와 표시되는 경로 라벨은 표준 `<data>/config/config.toml`을 사용합니다. TOML이 없으면 로드 시 내장
기본 설정을 만듭니다. 기존 파일은 모두 합쳐 필수 필드를 제공해야 하며 템플릿이 자동으로 덧씌워지지 않습니다.

분할 설정에서는 `config.toml` 옆의 `model-local.toml`에 다음을 넣습니다.

```toml
[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## 루트 수준 설정

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `version` | u32 | `41` | 설정 버전. 수정하지 마십시오. 자동 업그레이드에 사용합니다. |
| `log_level` | string | `"info"` | 로깅 상세도: `"none"`, `"info"`, `"debug"` |
| `default` | string | `"assistant"` | 인수 없는 `run`, `acp`, `server`의 기본 에이전트. 아래 참고. |
| `sandbox` | bool | `false` | `run`, `acp`, `server`의 쓰기 제한. 이 명령은 `--sandbox`도 받습니다. |
| `telemetry` | bool | `true` | 사용 텔레메트리. Octomind 허브에 로그인하지 않았으면 익명. 실행마다 `OCTOMIND_TELEMETRY`로, 그보다 먼저 `DO_NOT_TRACK=1`로 재정의됩니다. 정확한 필드 목록은 [텔레메트리](04-environment-variables.ko.md#텔레메트리) 참고. |
| `commit_attribution` | string | `"Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"` | 사용자가 귀속에 대해 달리 말하지 않는 한 에이전트가 작성하는 커밋에 붙이는 Git 트레일러. `""`이면 트레일러도 시스템 프롬프트 지시도 없음. |

> **`default` 값에 대해:** `"assistant"`는 내장 기본 tap `muvon/tap`(GitHub 저장소 `github.com/muvon/octomind-tap`으로 해석)이 제공하는 **tap 에이전트**이며 이 설정 파일의 역할이 *아닙니다*. 전역 어시스턴트입니다. 이름은 먼저 로컬 `[[roles]]`에서 해석하므로 tap 에이전트와 같은 이름의 로컬 역할이 우선하며, 아니면 그 이름의 tap 에이전트를 시작합니다. 값은 태그입니다. 네임스페이스의 기본 에이전트는 `<namespace>`, 비공개 tap의 변형은 `<namespace>:<variant>`이고, `<namespace>:default`는 기본 에이전트입니다.

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"
```

## 성능과 한도

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `mcp_response_tokens_threshold` | usize | `20000` | MCP 응답 토큰의 강한 한도. 넘으면 응답을 자릅니다. ACP 임베디드 텍스트 리소스와 파일 링크의 프롬프트당 공유 예산이기도 합니다. `0` = 무제한. |
| `max_session_tokens_threshold` | usize | `300000` | 전체 컨텍스트 안전 한도이며 모델 윈도우에서 출력 예약을 뺀 값으로 더 제한됩니다. `0`은 이 설정 한도만 없애며, 모델 상한은 그대로 적용됩니다. 최대 `2,000,000`. 복구할 수 없는 초과는 제공업체 요청 전에 오류입니다. |
| `cache_keepalive_enabled` | bool | `false` | 세션이 답이나 긴 도구 실행을 기다리는 동안 핑으로 프롬프트 캐시를 따뜻하게 유지합니다. 간격은 최신 캐시 마커 TTL의 0.9배(5분 대화 캐시는 270초). 각 핑은 캐시 예열(`max_tokens: 0`, 캐시 읽기만, 출력 없음)입니다. 대기당 핑 수는 모델 요금과 세션 자체의 대기(답, 백그라운드 작업, 도구 실행을 따로 학습)로 값을 매기며, `(cache_write − cache_read) / cache_read × tail share`개, 한 종류의 대기가 세 번 측정되기 전에는 두 개, 그리고 그 종류에서 본 가장 긴 대기로 제한합니다. 알려진 예약 깨우기는 감당할 수 있으면 이어 줍니다. 다음 요청이 어차피 대화를 압축하거나 정리하면 핑을 보내지 않고, 캐시를 놓치거나 속도 제한된 핑은 keepalive를 멈춥니다. `/info`가 보낸 핑, 비용, 마지막 예산을 보고합니다. keepalive 정책이 있는 제공업체만 핑합니다. `octohub:`(>= 0.16.3)를 통하면 허브는 대화를 서비스한 레인의 제공업체에 정책이 있을 때 그 레인만 예열합니다. |

```toml
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false
```

## 사용자 인터페이스

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `enable_markdown_rendering` | bool | `true` | AI 응답을 마크다운 렌더링으로 보기 좋게 출력. |
| `markdown_theme` | string | `"default"` | 테마: `"default"`, `"dark"`, `"light"`, `"ocean"`, `"solarized"`, `"monokai"` |
| `max_session_spending_threshold` | f64 | `0.0` | 마지막으로 수락한 점검 지점 이후 지출한 USD. 대화형 CLI는 계속할지 묻고, 파이프/ACP/WebSocket은 거절합니다. `0.0` = 무제한. |
| `max_request_spending_threshold` | f64 | `0.0` | 요청 지출 한도. 넘으면 실행을 중지. `0.0` = 무제한. |
| `max_identical_rounds` | usize | `10` | 폭주하는 도구 루프의 강제 중지: 마지막 새 결과 이후 이미 본 호출과 결과를 반복하는 도구 라운드(직전 라운드, 또는 몇 개의 순환)가 이만큼 연속되면 다른 모델 요청 대신 알림과 함께 턴을 끝냅니다. `0` = 끔. 파일에 필수이며 버전 32 업그레이드가 이전 `supervisor.max_identical_rounds` 값을 가져와 추가합니다. |

```toml
enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
```

## 기능 자동 활성화

| 필드 | 타입 | 기본값 | 설명 |
|---|---|---|---|
| `auto_capabilities` | bool | `true` | 사용자 메시지에 대한 자동 기능 활성화를 켭니다. 끄면 수동 `capability(action="enable")` 호출이 필요합니다. |

```toml
# Root keys must precede the first table header.
auto_capabilities = true
```

## `plugins`

플러그인은 에이전트 루프에 참여하는 별도 프로그램입니다. Octomind는 정해진 지점(세션 시작, 각 프롬프트, 도구 호출 전후,
턴 종료 등)에서 이벤트를 보내고 답으로 온 효과를 적용합니다. 목록은 선택 사항이며, 없거나 비어 있으면 일반 에이전트
루프입니다. octomind가 플러그인을 시작하고 감독하는 방법은 [플러그인](../usage/14-supervisor.ko.md)을 참고하십시오.

기본 제공 `config-templates/default.toml`은 `plugins = []`입니다. 첫 실행이나 `octomind config`로 만든 **새** 설정은
항목 하나, Besydr를 나열합니다(루트 키는 첫 테이블 헤더보다 앞에 와야 하므로 인라인 배열).

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

`besydr`가 설치되어 있지 않으면 octomind는 처음 사용할 때 항목이 지정한 서명된 릴리스에서 내려받으며 스스로
업데이트하지 않습니다. 없이 실행하려면 항목에 `enabled = false`를 설정하거나 항목을 제거하십시오. 항목은 분할 설정
파일 등에서 `[[plugins]]` 테이블로 쓸 수도 있습니다.

| 필드 | 타입 | 기본값 | 설명 |
|---|---|---|---|
| `name` | string | 필수 | 고유 이름이며 알림과 로그에 씁니다. 중복 이름은 검증 오류입니다. |
| `type` | enum | 필수 | `"stdio"`(octomind가 프로그램을 시작하고 표준 입출력으로 대화), `"socket"`(로컬 unix 소켓, Windows 미지원), `"http"`(각 메시지를 URL에 게시). |
| `command` | string | 없음 | 시작할 프로그램. `stdio`에 필수. `socket`은 `path`에 응답이 없을 때만 시작. |
| `args` | string array | `[]` | `command`의 인수. |
| `path` | string | 없음 | 소켓 경로. `socket`에 필수. |
| `url` | string | 없음 | `http://`나 `https://`로 시작하는 엔드포인트. `http`에 필수. |
| `headers` | string map | `{}` | `http`의 추가 요청 헤더. 값은 `{{ENV:KEY}}`를 지원. |
| `enabled` | bool | `true` | `false`면 항목은 유지하되 플러그인을 시작하지 않음. |
| `roles` | string array | `[]` | 플러그인을 적용할 역할. 비어 있으면 모든 역할. 항목은 실행 중인 에이전트 태그와 정확히 일치하거나 네임스페이스를 지정하므로 `developer`는 `developer:acme`도 포함. |
| `timeout_seconds` | u64 | 없음 | 플러그인의 소식 없이 octomind가 이벤트 하나의 답을 기다리는 상한(초), `1`~`3600`. 플러그인은 이벤트별 시간을 선언하며(선언 없는 이벤트와 핸드셰이크는 30초), 이 값이 있으면 더 작은 값이 적용됩니다. |
| `install_manifest` | string | 없음 | 서명된 릴리스 매니페스트의 `https://` URL. `command`가 설치되어 있지 않으면 거기서 이 머신용 프로그램을 내려받습니다. `stdio`와 `socket`만. `command`와 `install_key` 필요. |
| `install_key` | string | 없음 | 매니페스트 서명에 써야 하는 Ed25519 공개 키(32바이트의 base64). `install_manifest` 필요. 둘 중 하나만 있으면 무효. |

항목의 알 수 없는 키는 거부합니다. 플러그인을 시작할 수 없거나 답하지 않으면 octomind는 없이 계속하고 알림을 표시합니다.
연속 3번 실패하거나 답이 없으면 플러그인을 30초 일시중지한 뒤 다시 시도합니다. 다시 실패할 때마다 일시중지 시간은
두 배가 되며 최대 10분입니다
([실패](../integration/05-plugins.ko.md#실패) 참고). Besydr 자체 설정은 여기가 아니라 Besydr의 설정 파일에
있습니다. [Besydr 설정](https://besydr.com/docs/configuration)을 참고하십시오.

## `[model]`

완전한 메인 모델 프로필이며 상속의 기준입니다. 영속 역할과 압축 프로필은 같은 필드를 사용하고, 이름만 재정의하는
tap/워크플로는 상속한 매개변수를 유지합니다.

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `name` | string | `"octohub:auto"` | 제공업체를 붙인 모델 식별자 |
| `reasoning_effort` | enum | `"medium"` | `"none"`, `"low"`, `"medium"`, `"high"`, `"xhigh"`, `"max"`. `"none"`은 추론을 요청하지 않으며 스위치가 있는 제공업체(Alibaba, DeepSeek, Z.AI, OpenRouter, OpenAI)에서 thinking을 끕니다. 출력이 결정이 아닌 요약인 `[compression.model]`의 기본값 |
| `max_tokens` | u32 | `32768` | 최대 출력 토큰. `0`은 제공업체 동작 사용 |
| `max_retries` | u32 | `1` | 제공업체 재시도 횟수 |
| `retry_timeout` | u64 | `30` | 지수 백오프 기준(초) |
| `request_timeout_seconds` | u64 | `300` | HTTP/WebSocket 요청 시도당 총 기한. `0`은 비활성 |
| `stream_timeout_seconds` | u64 | `0` | SSE/WebSocket 응답 비활동 한도. `0`은 비활성. 총 기한을 연장하지 않음 |
| `request_transport` | enum | `"websocket"` | `"websocket"` 또는 `"http"`. `octohub:`와 `chatgpt:` 모델에만 적용하며 다른 제공업체는 무시. 파일에 필수이며 v26 마이그레이션이 `"websocket"`으로 추가 |

`request_transport`는 상속하는 압축 호출을 포함해 모든 `octohub:`와 `chatgpt:` 모델 호출에 적용합니다. 쓰지 않으려면
`request_transport = "http"`를 설정하십시오. WebSocket 오류는 조용히 HTTP로 대체하거나 요청을 재전송하지 않습니다.
라이브러리는 기존 Octohub HTTP(S) 기본 URL에서 Octohub WebSocket URL을 도출해 비공개 호스트와 포트를 유지하므로 별도
엔드포인트 설정은 필요 없습니다.

ChatGPT WebSocket 호출: 받은 응답 이벤트나 ping/pong마다 비활동 타이머를 재설정하며, 세션 연결을 기다리는 시간은
소비하지 않습니다. 연결 설정에는 별도 기한이 있습니다.

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
stream_timeout_seconds = 0
request_transport = "websocket"
```

## `[capabilities]`

기능 이름에서 제공업체 재정의로의 맵. tap 에이전트가 특정 기능을 다른 제공업체로 라우팅할 때 사용합니다.

```toml
[capabilities]
codesearch = "octocode"  # uses capabilities/codesearch/octocode.toml
```

타입: 문자열에서 문자열로의 맵. 기본값 `{}`. 각 키는 tap의 `capabilities/` 디렉터리 안의 제공업체 TOML 파일에
대응합니다.

## `[taps]`

tap 에이전트 태그에서 모델 이름으로의 문자열-문자열 맵, 기본값 `{}`. 키는 태그(`"acme:reviewer"`)나
네임스페이스(`"acme"`, 기본 에이전트와 자체 키 없는 모든 변형)이며, 정확한 태그가 네임스페이스보다 우선합니다. `name`만
바꾸고 다른 모든 매개변수는 독립 역할 재정의 전에 메인 프로필에서 옵니다.

```toml
[taps]
"developer" = "ollama:glm-5.3"
"assistant" = "openai:gpt-5.6-luna"
```

**우선순위(높은 것 우선):** 명시적 런타임 재정의 > 활성 역할의 `[roles.model]` > tap 이름 매핑 >
`[model]`.

1. `--model` CLI 플래그(주어진 경우)
2. 에이전트의 역할/매니페스트가 선언한 `model`(`developer`는 매니페스트의 역할 모델)
3. 메인 `[model]` 프로필. 일치하는 tap 매핑이 있으면 `name`을 교체

`[taps]`는 tap 에이전트에만 적용합니다. 일반 역할은 `[roles.model]`을 `[model]`에 직접 해석합니다.

## `[[roles]]`

tap이 제공하는 에이전트를 재정의하거나 확장하는 커스텀 역할을 정의합니다.

| 필드 | 타입 | 필수 | 설명 |
|-------|------|----------|-------------|
| `name` | string | 예 | 역할 식별자(예: `"developer"`, `"assistant"`) |
| `system` | string | 예 | 시스템 프롬프트. 템플릿 변수 지원. |
| `welcome` | string | 예 | 세션 시작 시 환영 메시지. 템플릿 변수 지원. 배너가 없으면 `""`. |

기본 제공 역할 항목은 아래와 같고, 전체 기본 `system` 문자열은 연결한 템플릿에 있습니다. 이 세 항목은 모델 재정의를
선언하지 않습니다. `system`과 `welcome`은 필수 문자열이며 새 역할에 일반 기본값은 없습니다.

| 이름 | 기본 system 목적 / welcome | 기본 `server_refs` | 기본 `allowed_tools` |
|---|---|---|---|
| `task_refiner` | 실제 사용자 요청을 다듬음. welcome은 `""`. | `[]` | `[]` |
| `task_researcher` | 집중된 컨텍스트 수집. welcome은 `""`. | `["filesystem"]` | `["view"]` |
| `reduce` | 아키텍처 이력 유지. welcome은 `""`. | `[]` | `[]` |

### `[roles.model]`

역할의 선택적 부분 모델 프로필입니다. 생략한 필드는 `[model]` 값을 상속합니다. 아래 예는 이름과 effort만 바꿉니다.

### `[roles.mcp]`

역할의 MCP 설정입니다. 테이블 전체를 생략하면 빈 목록이 되고, 테이블이 있으면 두 목록 모두 필수입니다. 기본 제공 값은 위처럼
역할마다 다릅니다.

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `server_refs` | string[] | `[]` | 이 역할에서 활성화할 MCP 서버 이름 |
| `allowed_tools` | string[] | `[]` | 도구 접근 패턴. 비어 있으면 모든 도구. 와일드카드 지원: `"core:*"`, `"filesystem:view"` |

```toml
[[roles]]
name = "assistant"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Ready to code. Working in {{CWD}} (Role: {{ROLE}})"

[roles.model]
name = "openai:gpt-5.6-sol"
reasoning_effort = "high"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

## `[mcp]`

전역 MCP(Model Context Protocol) 설정입니다.

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `allowed_tools` | string[] | `[]` | 모든 역할과 세션 중 활성화하는 모든 서버에 적용되는 도구의 바깥 한계. 허용된 도구가 없는 서버는 시작하지 않습니다. 비어 있으면 제한이 없습니다. |
| `code_mode` | bool | `true` | 켜면 외부 MCP 도구(stdio/http)를 도구 정의로 모델에 보내지 않고, 내장 `code` 도구가 시그니처로 나열하며 모델이 스크립트에서 호출합니다(역할 허용과 관계없이 모든 세션). 끄면 모든 도구를 도구 정의로 보내고 `code` 도구가 없습니다. |
| `async_yield_seconds` | integer | `0` | MCP 서버, 프로젝트 도구, `code` 호출이 이 시간(초)을 넘겨 실행되면, 해당 라운드는 그 호출 없이 응답합니다. 호출은 세션의 작업으로 계속되며 끝나면 결과가 모델에 도달합니다. `0` = 끔: 호출은 반환할 때까지 턴을 잡고, 세션의 호출이 반환한 서버 태스크는 어느 쪽이든 백그라운드 작업으로 실행됩니다. [장시간 도구 호출](../usage/07-mcp-tools.ko.md#장시간-도구-호출) 참고. |
| `async_max_wait_seconds` | integer | `600` | `wait` 호출 하나가 실행 중 호출의 결과를 기다리는 최장 초(1~86400). `async_yield_seconds`가 `0`이 아닐 때만 읽습니다. |

### `[[mcp.servers]]`

MCP 서버 정의. 지원 유형은 `builtin`, `http`, `stdio` 세 가지입니다.

**내장 서버**(템플릿에 선언. 역할 참조나 정확한 `auto_bind`로 활성화하며 외부 프로세스 없음):

| 서버 | 도구 | 설명 |
|--------|-------|-------------|
| `core` | `recall`(어텐션이나 거버넌스를 켠 경우) | 세션 메모리 검색. 거버넌스는 기본 켜짐 |
| `orchestration` | `tap`, `schedule`, `monitor` | 위임, 예약 메시지, 이벤트 스트림 모니터링 |
| `runtime` | `mcp`, `skill`, `capability` | 세션 중 서버, 스킬, capability 변경 |

> **`filesystem`은 여기 선언되어 있지 않습니다.** octofs가 뒷받침하는 외부 `stdio` 서버이며 tap 기능으로 제공됩니다. 도구 가용성은 설치한 외부 서버에서 옵니다. 설치한 서버의 기준 스키마는 `/mcp full`로 확인합니다.

### 서버 공통 필드

| 필드 | 타입 | 필수 | 설명 |
|-------|------|----------|-------------|
| `name` | string | 예 | 고유 서버 식별자 |
| `type` | string | 예 | `"builtin"`, `"http"`, `"stdio"` |
| `timeout_seconds` | u64 | 예 | 작업당 제한 시간. 도구 호출 진행이 이 유휴 기한을 재설정하며 사용자가 MCP elicitation에 답하는 동안 유지됨(템플릿: 30) |
| `tools` | string[] | 예 | 도구 필터. 비어 있으면 모든 도구. `"github_*"` 같은 와일드카드 지원. |
| `auto_bind` | string[] | 아니오(없음) | 이 서버를 자동 포함할 정확한 역할 이름. |

### HTTP 서버 필드

| 필드 | 타입 | 필수 | 설명 |
|-------|------|----------|-------------|
| `url` | string | 예 | 서버 엔드포인트 URL |
| `headers` | string map | 아니오(`{}`) | 모든 요청에 보내는 헤더. 값은 `{{ENV:KEY}}` 자리표시자 지원. `Authorization` 헤더를 설정하면 OAuth 검색이 비활성화됩니다. |

> **인증:** bearer 토큰이나 API 키는 정적 `Authorization` 헤더를 설정하십시오. 없으면 Octomind가 MCP Authorization Discovery(RFC 9728)를 사용해 CIMD/DCR로 등록하고 PKCE로 인증합니다.

### Stdio 서버 필드

| 필드 | 타입 | 필수 | 설명 |
|-------|------|----------|-------------|
| `command` | string | 예 | 실행할 파일 |
| `args` | string[] | 예 | 명령 인수. 없으면 `[]` |
| `env` | string map | 아니오(`{}`) | 자식 환경 항목. 값은 `{{ENV:KEY}}` 자리표시자 지원 |
| `cwd` | string | 아니오(없음) | 자식 작업 디렉터리. 생략하면 Octomind의 작업 디렉터리를 상속(플러그인은 자체 루트 설정 가능) |

템플릿은 `core`, `runtime`, `orchestration`을 각각 `type = "builtin"`, `timeout_seconds =
30`, `tools = []`로 선언합니다. HTTP/stdio 항목은 활성 기본값이 아니라 주석 처리한 예제입니다. 제한 시간은
1~3600초여야 합니다. 자동 바인드한 서버는 병합한 역할에 `server_refs`와, 제한된 경우 `server:*` 허용도 얻습니다.
`.agents/tools/`의 실행 파일도 도구가 되며, 이를 위한 서버는 선언하지 않습니다.

```toml
[mcp]
allowed_tools = []
code_mode = true

[[mcp.servers]]
name = "search"
type = "http"
url = "http://localhost:9000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]

[[mcp.servers]]
name = "files"
type = "stdio"
command = "octofs"
args = []
env = { PROJECT_LABEL = "demo" }
cwd = "."
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

HTTP 예제는 실행 중인 엔드포인트와 `MY_MCP_TOKEN`이, stdio 예제는 `octofs` 설치가 필요합니다. 실제로 활성화된 도구는 세션 안에서 확인합니다.

```text
/mcp full
```

## `[[hooks]]`

페이로드를 스크립트로 넘기고 출력을 세션에 주입하는 웹훅 HTTP 리스너입니다.

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `name` | string | 필수 | 고유 훅 식별자 |
| `bind` | string | 필수 | HTTP 서버 주소(예: `"0.0.0.0:9876"`) |
| `script` | string | 필수 | 실행 스크립트 경로 |
| `timeout` | u64 | `30` | 스크립트 제한 시간(초, 1~3600) |

```toml
[[hooks]]
name = "github-push"
bind = "0.0.0.0:9876"
script = "/tmp/octomind-hook.sh"
timeout = 30
```

템플릿에는 활성 훅이 없습니다. 예제를 시험하려면 스크립트를 만들고 위 TOML을 추가한 뒤 실행해 페이로드를 보내십시오
(마지막 명령은 다른 터미널에서).

```bash
printf '#!/bin/sh\ncat\n' > /tmp/octomind-hook.sh
chmod +x /tmp/octomind-hook.sh
echo "Wait for webhook messages" | octomind run --name hooks-demo --daemon --format jsonl --hook github-push
curl --data 'Summarize the current task status' http://127.0.0.1:9876/
```

## `[[commands]]`

`/run <name>`으로 실행하는 커스텀 세션 명령입니다. 각 항목은 ACP로 역할에 위임합니다. 실제 모델, 시스템 프롬프트, MCP
설정은 여기가 아니라 `[[roles]]`에 있습니다. `name`은 `/run` 뒤에 입력하는 토큰입니다. 필수 `input_mode` /
`output_mode` / `output_role` 필드를 포함한 아래 필드 표를 참고하십시오.

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

템플릿은 위의 `reduce` 명령만 제공합니다. 기존 세션 안에서 실행합니다.

```text
/run reduce
```

> **여러 단계 AI 워크플로**는 더 이상 이 설정에 정의하지 않습니다. 외부 CLI `octomind workflow <file.toml>`을 사용하십시오. [doc/usage/09-workflows.md](../usage/09-workflows.ko.md) 참고.

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `name` | string | 필수 | `/run` 뒤에 입력하는 명령 이름 |
| `description` | string | 필수 | 사람이 읽는 설명(도움말, MCP에 사용) |
| `command` | string | 필수 | 실행할 ACP 명령: `"octomind acp <role_name>"`(세션 프로세스 안에서 서비스) 또는 stdio에서 ACP를 지원하는 다른 프로그램(자식 프로세스로 시작) |
| `workdir` | string | `"."` | 작업 디렉터리(세션 workdir 기준). 유일한 선택 필드. |
| `input_mode` | string | **필수** | 입력 전달 방식: `"last"`, `"all"`, `"summary"` |
| `output_mode` | string | **필수** | 출력이 세션에 미치는 영향: `"none"`, `"append"`, `"replace"`, `"last"`, `"restart"` |
| `output_role` | string | **필수** | 출력 메시지의 역할: `"assistant"`, `"user"` |

> `input_mode`, `output_mode`, `output_role`에는 **기본값이 없습니다**. 하나라도 빠지면 설정 로드가 실패합니다. `workdir`만 선택 사항입니다.

## 레거시 에이전트 마이그레이션

버전 36은 기본 `[[agents]]` 예제를 제거합니다. 커스텀 ACP 명령과 동기 도구 반환에는 자동 대응이 없습니다. 명령과
workdir을 보존하고 호출자를 옮긴 뒤 항목을 제거하십시오. tap 권한은 자동으로 추가되지 않습니다. 역할 기반 위임은
[tap 역할](../use-cases/05-multi-agent-delegation.ko.md)을 참고하십시오.

## `[[prompts]]`

`/prompt <name>`으로 쓰는 재사용 프롬프트 템플릿입니다.

| 필드 | 타입 | 필수 | 설명 |
|-------|------|----------|-------------|
| `name` | string | 예 | 프롬프트 식별자 |
| `description` | string | 아니오 | `/prompt` 목록에 표시하는 선택 텍스트 |
| `prompt` | string | 예 | 세션에 주입하는 프롬프트 텍스트 |

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""
```

템플릿은 `review`, `explain`, `optimize`, `test`, `debug`를 각각의 설명과 프롬프트 텍스트와 함께
[default.toml](../../config-templates/default.toml)에 제공합니다. `name`이나 `prompt`에는 일반 기본값이 없고,
`description`은 생략하면 없습니다. 텍스트는 변수 치환 없이 그대로 주입합니다.

```text
/prompt review
```

## `[skills]`

자동 스킬 활성화와 검증입니다.

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `auto_activation` | bool | `true` | 선언적 규칙 기반 활성화(모든 사용자 메시지에서 확인) |
| `activation_advice` | bool | `true` | 활성화된 스킬이 없고 모델이 `skill` 도구를 쓸 수 있을 때 관련 스킬 제안 |
| `auto_validation` | bool | `false` | assistant 턴 끝에서 validate 스크립트 실행 |
| `activation_timeout` | u64 | `3` | 예약됨. 규칙은 프로세스 안에서 평가(제한 시간 불필요) |
| `validation_timeout` | u64 | `60` | validate 스크립트당 초. `0` = 무제한 |
| `max_retries` | u32 | `3` | 포기하기 전 스킬당 최대 검증 재시도 |

```toml
[skills]
auto_activation = true
activation_advice = true
auto_validation = false
activation_timeout = 3
validation_timeout = 60
max_retries = 3
```

> **`auto_validation` 범위:** 이 플래그는 `SKILL.md` 파일에 선언한 `validate` 스크립트만 제어합니다. `.agents/guardrails.toml`의 별도 가드레일 `[[validator]]` 시스템은 제어하지 **않으며**, 그 턴 종료 검증기는 이 설정과 관계없이 항상 실행됩니다.

## `[timing]`

`/report`의 인간 시간·에너지 추정을 사람별로 보정합니다. 기본값은 출발점이 되는 추측입니다. 모델, 출처, 보정 절차는
[인간 시간과 에너지](../usage/05-sessions.ko.md#인간-시간과-에너지)를 참고하십시오. 읽기·리뷰·타이핑 속도와 플래그
임계값은 설정이 아니라 [timing.rs](../../src/session/timing.rs)의 고정 연구값입니다.

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `think_overhead_min` | f64 | `1.5` | 모든 턴의 읽기 + 타이핑 추정에 더하는 생각 시간(분) |
| `deliberation_factor` | f64 | `2.0` | 입력 전 활성 시간의 상한(턴 추정의 배수) |
| `attention_window_min` | f64 | `30.0` | 마지막 입력 후 에이전트 실행을 대기 시간으로 인정하는 시간(분) |
| `review_weight` | f64 | `2.0` | 대화, 사양 작성, 동작 확인(가중치 1) 대비 코드 읽기 분당 에너지 |
| `wait_weight` | f64 | `0.25` | 지켜보며 기다리는 분당 에너지 |
| `switch_cost_dhe` | f64 | `0.05` | 병렬 세션 간 전환 한 번의 에너지 비용(DHE) |

```toml
[timing]
think_overhead_min = 1.5
deliberation_factor = 2.0
attention_window_min = 30.0
review_weight = 2.0
wait_weight = 0.25
switch_cost_dhe = 0.05
```

스키마 버전 20 이전의 설정은 업그레이드 때 이 섹션을 얻으며, 이미 있는 값은 유지합니다.

## `[compression]`

자동 컨텍스트 압축 시스템입니다.

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `knowledge_retention` | usize | `25` | 압축을 거쳐 유지하는 최대 중요 지식 항목 수 |
| `analysis_findings_max_tokens` | usize | `6000` | 유지하는 분석 결과의 강한 토큰 예산. `0`은 유지 비활성 |
| `threshold` | usize | `120000` | 자동 압축 발동의 기준 토큰. `0`은 자동 검사를 끄지만 `/done`은 여전히 강제 압축 가능 |
| `idle` | bool | `true` | 제공업체의 프롬프트 캐시가 만료된 뒤 메시지를 보내면, 비용 계산상 이득일 때 먼저 압축 |
| `plan` | bool | `true` | 플러그인이 작업 완료를 확인하고 다른 계획 작업이 남으면, 일반 비용·안전 검사 아래 조기 압축 한 번을 고려 |

발동선은 긴 턴 안에서 적응합니다. 압축할 때마다 사용 가능한 상한 아래에서 기준을 기하급수적으로 올리고, 다음 메시지를
보내면 초기화됩니다. 따라서 압축은 `threshold`를 넘어서까지 기다릴 수 있습니다.

> **깊이는 설정이 아니라 계산입니다.** 압축이 가능해지면 각 압축의 깊이는 측정한 세션 증가율과 컨텍스트 상한(`max_session_tokens_threshold`(성능과 한도 참고)와 세션 모델의 사용 가능 윈도우 중 작은 값)에서 주기마다 도출합니다. 도출 비율은 항상 [2.0, 16.0]에 들어갑니다.

### `[compression.attention]`

압축을 둘러싼 선택적 PACT 방식 기록 관리입니다. 각 증거가 어디서 왔는지 기록하고 현재 작업의 상태를 보호합니다.

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `enabled` | bool | `false` | 출처 라벨이 있는 인과 증거 선택과 렌더링 활성화 |
| `validator` | bool | `true` | 압축한 단위의 귀속이 잘못된 선택적 압축을 거부 |
| `telemetry` | bool | `true` | 내용 없는 압축 결정 기록을 무손실 아카이브 옆에 저장 |

### `[compression.attention.governance]`

| 필드 | 타입 | 기본값 | 설명 |
|---|---|---|---|
| `enabled` | bool | `true` | 압축 전후에 런타임 소유 작업 핀과 활성 프런티어를 보존. |
| `verify_hash` | bool | `true` | 압축을 확정하기 전에 거버넌스 해시를 확인. |

```toml
[compression.attention]
enabled = false
validator = true
telemetry = true

[compression.attention.governance]
enabled = true
verify_hash = true
```

스칼라 `[compression]` 키는 중첩 헤더 `[compression.attention]`, `[compression.model]`보다 앞에 두십시오. TOML은 뒤의
스칼라를 가장 최근 중첩 테이블에 할당합니다.

### `[compression.model]`

압축 결정과 요약 생성에 쓰는 모델입니다.

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `name` | string | `"octohub:auto"` | 압축 모델 이름 |
| `reasoning_effort` | enum | `"none"` | thinking effort 재정의. 압축은 결정이 아니라 요약을 만들므로 기본 제공값은 지원되는 곳에서 추론을 끕니다 |
| `max_tokens` | u32 | `32000` | 결정 + 요약의 최대 토큰 |
| `max_retries` | u32 | `1` | 재시도 횟수 |
| `retry_timeout` | u64 | `30` | 재시도 백오프 기준(초) |
| `request_timeout_seconds` | u64 | `300` | HTTP/WebSocket 요청 시도당 총 기한. `0`은 비활성 |
| `stream_timeout_seconds` | u64 | `0` | SSE/WebSocket 응답 비활동 한도. `0`은 비활성. 총 기한을 연장하지 않음 |
| `request_transport` | enum | `"websocket"` | `"websocket"` 또는 `"http"`(octohub와 chatgpt만) |

```toml
[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
idle = true
plan = true

[compression.model]
name = "octohub:auto"
reasoning_effort = "none"
max_tokens = 32000
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

## 활성 템플릿 설정에 없는 파싱 필드

다음 필드는 템플릿에는 설정되어 있지 않지만 Octomind가 읽습니다. `role_map`, `runtime_output_mode`,
`working_directory`, `config_path`는 실행 중에 Octomind가 직접 채우며 TOML에서 설정할 수 없습니다.

| 경로 | 타입 | 생략 시 동작 | 의미 |
|---|---|---|---|
| 루트 `system` | 선택 string | 없음 | 레거시 직렬화 프롬프트. 세션 프롬프트는 여전히 역할에서 옵니다. 템플릿 주석에만 언급되며 테이블보다 앞에 두십시오. |
| `roles.model` | 부분 프로필 또는 모델 문자열 | 메인 프로필 상속 | `[model]`의 모든 필드를 받음. 템플릿 역할은 생략. |
| `mcp.servers.auto_bind` | 선택 string 배열 | 자동 바인딩 없음 | 정확 일치 역할/태그 활성화. |
| Stdio `mcp.servers.env` | string 맵 | `{}` | 자식 환경 재정의. |
| Stdio `mcp.servers.cwd` | 선택 string | 작업 디렉터리 상속 | 자식 프로세스 디렉터리. |
| `commands.workdir` | string | `"."` | 세션 workdir 기준 실행 디렉터리. |
| 레거시 `compression.decision` | 부분 프로필 | `compression.model`이 없을 때만 사용 | 로드 정규화가 `[compression.model]`로 매핑. 중첩 `model` 문자열은 `name`이 됨. |
| 루트/역할의 레거시 평면 모델 필드 | `[model]`과 같은 타입 | 중첩 프로필의 빈 곳 채움 | `reasoning_effort`, `max_tokens`, `max_retries`, `retry_timeout`, `request_timeout_seconds`, `stream_timeout_seconds`, `request_transport`. |
| `registry.cache_ttl_hours` | u64 | `24` | 매니페스트 새로 고침 간격(아래 설명). |
| `registry.tap`, `registry.ref` | string | 필수. 템플릿이 설정 | 내장 tap과 서비스할 리비전(아래 설명). |

루트 `model` 문자열과 과거 평면 모델 매개변수는 마이그레이션/정규화 입력이며 버전 12 출력 형식이 아닙니다. `[model]`을
사용하십시오. `src/config/providers.rs`의 `ProvidersConfig`/`OpenRouterConfig` 호환 타입은 로드한 `Config`의 필드가
아니며 TOML 자격 증명 저장을 가능하게 하지 않습니다.

`temperature`, `top_p`, `top_k`는 설정 버전 34부터 지원 종료 예정(deprecated)입니다. 로드 시 무시하고 지원 종료로
보고합니다. `octomind config --upgrade`가 제거하며, 이후 릴리스에서 삭제됩니다.

## `[registry]`

tap에서 가져온 에이전트 매니페스트의 캐싱을 제어합니다. 레지스트리 출처 자체는 `octomind tap
<user/repo> [path]`와 `octomind untap <user/repo>`로 관리합니다.

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `cache_ttl_hours` | u64 | `24` | 가져온 tap 매니페스트를 다시 확인하기 전 캐시하는 시간. |
| `tap` | string | 없음. 필수이며 템플릿이 `"muvon/tap"`로 설정 | 내장 tap(`user/repo` 형식). `octomind tap`으로 추가한 tap 다음에 항상 로드하며 그 명령으로 추가·제거할 수 없음. |
| `ref` | string | 없음. 필수이며 설정 템플릿이 설정 | 서비스할 내장 tap의 브랜치, 태그, 커밋. 직접 추가한 tap은 기본 브랜치를 따름. 두 키에는 내장 대체값이 없으며 설정 업그레이드가 씀. |

가져온 매니페스트는 `<data>/agents/<tag>.<source>.toml`에 캐시하며 변형 태그의 `:`는 `_`로 쓰고, `<source>`는
tap이며 내장 tap은 `ref`도 포함합니다. TTL 안에서는 캐시한 매니페스트를 즉시 제공합니다. TTL보다 오래되면 캐시 사본을 그대로 쓰면서
백그라운드에서 최신 버전을 가져옵니다. 레지스트리 동작은
[Tap 시스템](../integration/04-tap-system.ko.md)을 참고하십시오.

```toml
[registry]
cache_ttl_hours = 24
tap = "muvon/tap"
ref = "<branch|tag|commit>"
```

## 가드레일(`.agents/guardrails.toml`)

이 별도 프로젝트 파일은 `src/config/guardrails.rs`가 파싱하며 어느 키도 메인 설정에 속하지 않습니다. 각 테이블은 선택적
배열이며 기본값은 비어 있습니다. 완전한 운영 가이드와 스크립트 예제는 [가드레일](../usage/18-guardrails.ko.md)에
있습니다.

| 테이블 | 필수 키(string) | 선택 키(타입. 기본값) | 의미 |
|---|---|---|---|
| `[[pipe]]` | `name`, `command` | `match`(정규식 문자열. 없음), `when`(`first`/`any`. `any`), `roles`(string 배열. `[]`) | 모델 전에 입력 변환. |
| `[[guard]]` | `match`, `message` | `has`(string 또는 string 배열. `[]`), `when`(string 배열. `[]`) | 기능/이력 조건에 따라 일치하는 도구 호출 거부. |
| `[[hook]]` | `script` | `match`(대상 문자열. 없음), `result`(정규식 문자열. 없음), `on`(`success`/`error`/`any`. `any`) | 도구 결과 처리. |
| `[[validator]]` | `name`, `script` | `match`(최종 메시지 정규식 문자열. 없음), `when`(string 배열. `[]`), `roles`(string 배열. `[]`) | assistant 턴 검증. |

가드/검증기의 `when` 조건은 `+target`(사용함)이나 `-target`(사용 안 함)을 씁니다. 여기의 역할 필터는 실행 중인 에이전트
태그와 정확히 일치하거나 네임스페이스를 지정합니다(`developer`는 `developer:acme`를 포함). 메인 설정의 MCP
`auto_bind`는 정확 일치만 유지합니다. 프로젝트 `[[hook]]`은 메인 설정의 HTTP 리스너 `[[hooks]]`와 다릅니다.

```toml
# .agents/guardrails.toml
[[guard]]
match = 'shell(command=^rm\s+-rf)'
message = "Recursive force deletion is blocked in this project."
```

## 템플릿 변수

다음 변수는 프롬프트 확장 시 역할의 `system`과 `welcome` 필드에서 치환합니다.

| 변수 | 설명 |
|----------|-------------|
| `{{CWD}}` | 현재 작업 디렉터리 |
| `{{ROLE}}` | 활성 역할 이름 |
| `{{DATE}}` | 현재 날짜 |
| `{{SHELL}}` | 사용자의 셸 |
| `{{OS}}` | 운영 체제 |
| `{{BINARIES}}` | 사용 가능한 바이너리 도구 |
| `{{GIT_STATUS}}` | Git 저장소 상태 |
| `{{GIT_TREE}}` | 프로젝트 파일 트리 |
| `{{README}}` | 프로젝트 루트 README.md의 내용 |
| `{{CONTEXT}}` | 프로젝트 컨텍스트 묶음(README, Git 상태, 추적 트리) |
| `{{SYSTEM}}` | 현재 시스템 정보(셸, OS, 작업 디렉터리, 바이너리) |

> **`{{HOME}}`은 여기서 치환되지 않습니다.** `octomind vars` 명령 목록에서만 해석하며 `system`/`welcome` 프롬프트에서는 아닙니다. 역할 프롬프트에 `{{HOME}}`을 쓰면 리터럴 텍스트가 그대로 남습니다. 대신 절대 경로나 `{{CWD}}`를 쓰십시오.

```bash
octomind vars --preview
```

```toml
[[roles]]
name = "brief"
system = "Answer briefly. Working directory: {{CWD}}. Role: {{ROLE}}."
welcome = "Ready in {{CWD}}"

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind run brief
```

## 자주 묻는 질문

- **재정의했더니 왜 필드가 사라졌나요?** 같은 이름의 배열 항목은 앞 항목 전체를 대체합니다. 바꾸기 전에 완전한
  역할/서버/명령을 복사하십시오. `[model]` 같은 스칼라 테이블은 대신 깊게 병합합니다.
- **왜 도구가 없나요?** 역할의 `server_refs`, 정확한 `auto_bind` 태그, 서버 `tools`, 역할 `allowed_tools`를 확인한
  뒤 `/mcp full`을 보십시오. 템플릿 역할 참조가 외부 서버를 설치해 주지는 않습니다.
- **압축 설정이 왜 무시되나요?** 루트 압축 키는 중첩 테이블 헤더보다 앞에 있어야 합니다. `[compression.model]`을
  사용하십시오. `[compression.decision]`은 현재 테이블이 없을 때의 레거시 로드 별칭일 뿐입니다.
- **짧은 설정이 왜 검증에서 거부되나요?** 기존 설정은 엄격하며 내장 기본값 위의 성긴 오버레이가 아닙니다. 완전한
  템플릿에서 시작한 뒤 필요하면 나누십시오.

## 소스 맵

기본값과 긴 프롬프트 문자열: [default.toml](../../config-templates/default.toml). 로드와 병합:
[loading.rs](../../src/config/loading.rs), [merge.rs](../../src/config/merge.rs). 스키마:
[config/mod.rs](../../src/config/mod.rs), [model.rs](../../src/config/model.rs), [roles.rs](../../src/config/roles.rs),
[mcp.rs](../../src/config/mcp.rs), [plugins.rs](../../src/config/plugins.rs),
[layer_trait.rs](../../src/session/layers/layer_trait.rs).

## 함께 보기

- [CLI 레퍼런스](01-cli-reference.ko.md)
- [세션 명령](02-session-commands.ko.md)
- [환경 변수](04-environment-variables.ko.md)
- [설정 가이드](../usage/03-configuration.ko.md)
