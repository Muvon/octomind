# MCP 도구 레퍼런스: CLI 에이전트에 MCP 서버 추가

MCP 클라이언트인 Octomind에 MCP 서버를 추가하고, CLI 에이전트 세션에서 사용할 수 있는 도구를 확인하는 레퍼런스입니다.
내장 제어, tap 기능, 외부 MCP 서버, 프로젝트 로컬 도구를 다룹니다.

## 시작하기

세션을 시작한 뒤 실제로 쓸 수 있는 도구를 확인합니다.

```bash
octomind run
```

```text
/mcp list
/mcp full
```

`/mcp full`은 켜진 서버가 제공하는 스키마를 보여 줍니다. 아래 JSON 예는 슬래시 명령이 아니라 지정한 MCP 도구의
인수입니다. 객체가 여러 개면 객체마다 도구 호출 한 번을 하십시오.

## 아키텍처

Octomind는 내장 MCP 서버 세 개(`core`, `orchestration`, `runtime`)와 프로젝트 스크립트용 자동 검색 `local` 서버를
제공합니다.

| 서버 | 타입 | 설명 |
|--------|------|-------------|
| `core` | builtin | 세션 메모리 조회(어텐션이나 거버넌스를 켜면 `recall`, `tap`으로 시작한 에이전트에는 `context`)와 `code`(외부 도구를 호출하는 스크립트. [아래](#스크립트에서-외부-도구-호출code-도구) 참고) |
| `orchestration` | builtin | 위임(`tap`), 예약 메시지/도구 호출(`schedule`), 이벤트 스트림(`monitor`) |
| `runtime` | builtin | 실행 중인 세션 변경: MCP 서버 추가(`mcp`), 스킬 로드(`skill`), capability 켜기(`capability`) |
| `local` | builtin | `<workdir>/.agents/tools/`에서 자동 검색하는 프로젝트 로컬 shebang 스크립트 도구. [로컬 도구](17-local-tools.ko.md) 참고. |

파일 시스템 도구는 `octofs` 같은 외부 서버에서 오며 Octomind가 구현하지 않습니다. 켜려면 설치한 capability(tap이 제공하는
MCP 서버 묶음에 이름을 붙인 것)를 사용하거나 서버를 직접 설정하십시오.

계획은 MCP 도구가 아니라 플러그인(설치·활성화했다면 Besydr)이 담당합니다. Octomind는 플러그인이 쓴 계획 상태를 보관하고
`/plan`으로 보여 줍니다. [Besydr 플러그인](14-supervisor.ko.md)을 참고하십시오.

추가 서버는 `[[mcp.servers]]` 설정에 `http`나 `stdio` 타입으로 넣을 수 있습니다.

## 외부 MCP 서버 설정

### HTTP 서버 추가

Octomind를 시작하기 전에 엔드포인트를 서버 URL로 바꾸고 `CUSTOM_API_TOKEN`에 발급받은 토큰을 설정하십시오. 보이게
하려면 `auto_bind`를 추가하거나 역할에서 서버를 참조하십시오.

```toml
[[mcp.servers]]
name = "custom_api"
type = "http"
url = "https://api.example.com/mcp"
headers = { Authorization = "Bearer {{ENV:CUSTOM_API_TOKEN}}" }  # optional
timeout_seconds = 30
tools = []
```

`headers`는 모든 요청에 보냅니다. 값에는 `{{ENV:KEY}}` 자리표시자를 쓸 수 있습니다. 설정되지 않았거나 빈 환경 변수를
참조하는 서버는 연결할 수 없으며 시작 오류로 로그합니다. `Authorization` 헤더를 설정하면 그대로 쓰고 그 서버의 OAuth
검색은 끕니다. 없으면 Octomind가 MCP Authorization Discovery(RFC 9728)를 실행하고 서버가 요구하면 OAuth 인증을
시도합니다.

실행 전에 서버가 발급한 토큰을 환경에 설정하십시오.

```bash
export CUSTOM_API_TOKEN='token-issued-by-your-server'
octomind run
```

### Stdio 서버 추가

이 예에는 Python MCP 모듈 `my_mcp_server`가 설치되어 있어야 합니다. `env`는 자식에게 값을 넘기고 `cwd`는 작업
디렉터리를 정합니다. 배포별 값은 자신의 서버 설정으로 바꾸십시오.

```toml
[[mcp.servers]]
name = "custom_tools"
type = "stdio"
command = "python"
args = ["-m", "my_mcp_server"]
env = { API_TOKEN = "{{ENV:CUSTOM_API_TOKEN}}" }
cwd = "."
timeout_seconds = 30
tools = []
```

도구 호출에서 `timeout_seconds`는 총 실행 한도가 아니라 유휴 기한입니다. MCP 진행 알림마다 초기화합니다. 호출은 여전히
이 값의 20배인 절대 상한에 묶입니다. 호출에 대한 서버의 질문([서버 질문](#서버-질문elicitation) 참고)에 답하는
동안에는 두 기한이 모두 유지됩니다. 질문이 닫히면 유휴 기한이 다시 시작하고, 절대 상한은 열려 있던 시간만큼 뒤로
밀립니다. 시간 초과 후에는 완료 여부와 부수 효과를 알 수 없을 수 있으므로 재시도 전에 상태를 확인하십시오. 본질적으로
오래 걸리는 작업에는 더 좁은 작업, 백그라운드/monitor 워크플로, MCP task를 권장합니다.

### 서버 질문(Elicitation)

MCP 서버는 도구 호출 중에 입력을 요청할 수 있습니다. 환불 확인, 환경 선택, 빠진 정보 입력, 로그인 페이지 열기 등이며,
이것이 MCP elicitation입니다. Octomind는 사람이 있는 곳이면 어디서든 답을 받습니다.

| 세션 실행 위치 | 답하는 방법 |
|---|---|
| 대화형 CLI(`octomind run`) | 터미널 프롬프트: 필드당 한 줄, 타입 확인, 그다음 `Send? [Y/n]`. Ctrl+C로 취소. URL 질문은 전체 URL과 도메인을 보여 주고 확인 후에만 엽니다. |
| WebSocket 클라이언트(`octomind server`) | `elicitation_v1` 기능으로 바인드한 클라이언트는 `elicitation` 프레임을 받아 답합니다([WebSocket 서버](../integration/01-websocket-server.ko.md)). |
| ACP 클라이언트(`octomind acp`) | 클라이언트가 `clientCapabilities.elicitation`을 알렸으면 ACP `elicitation/create`로 전달합니다([ACP 프로토콜](../integration/02-acp-protocol.ko.md)). |

아무도 답할 수 없으면 묻지 않고 질문을 **거절**합니다. 파이프와 `--format` 실행, 서브에이전트와 백그라운드 작업,
opt-in하지 않은 클라이언트, Octomind가 한 세션에 귀속시킬 수 없는 호출(아래 참고)입니다. 답(값과 함께 수락, 거절, 취소)은
그대로 서버에 돌려보냅니다. 열린 질문은 도구 호출이 끝나거나, 세션이 닫히거나, 답하던 WebSocket 클라이언트가 다른
클라이언트의 인계 없이 끊기면 `cancel`로 끝납니다.

MCP 2026-07-28 서버는 질문을 도구 호출 결과의 일부로 반환하므로 항상 올바른 세션에 도달합니다. 이전 서버는 호출 실행
중에 푸시합니다. HTTP에서는 속한 호출을 함께 전달하지만 stdio에서는 그렇지 않으므로, 둘 이상 세션의 도구 호출이 같은
stdio 서버를 기다리면(여러 클라이언트를 서비스하는 데몬) 추측하지 않고 질문을 거절합니다. Octomind는 이전 서버에 URL
질문이 처음 생긴 프로토콜 2025-11-25를 제시합니다.

### 역할에 자동 바인드

정확한 역할 태그를 사용하십시오. 이 예는 나열한 두 역할 중 어느 쪽이든 서버를 활성화합니다.

```toml
[[mcp.servers]]
name = "my_server"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = []
auto_bind = ["developer", "assistant"]
```

### 도구 필터링

서버가 제공하는 이름을 사용하십시오. 아래 `search`와 `get_record`는 서버별 이름의 예입니다.

```toml
# Only expose specific tools
[[mcp.servers]]
name = "local_api"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = ["search", "get_record"]

# Alternative wildcard filter: tools = ["get_*"]
```

### 재정의 파일(mcp-*.toml)

이름이 `mcp-*.toml`인 파일은 특별한 로드 순서를 가집니다. 알파벳순과 관계없이 다른 모든 `*.toml` 파일 **뒤에**
로드합니다. 그래서 같은 이름의 서버를 안정적으로 재정의할 수 있습니다.

**용례: 동적 서버 영속화**

`mcp(action="persist", name="my_server")`를 쓰면 Octomind가 다음을 씁니다.

- 파일: `<config_dir>/mcp-my_server.toml`
- 내용: 전체 서버 설정. 켜진 서버는 `auto_bind = ["<current_role>"]`를 받고 꺼진 서버는 지웁니다

다음 시작에서 이 파일은 다른 모든 설정 파일 뒤에 로드되므로:

1. 이름이 `my_server`인 기존 서버를 덮어씁니다(같은 이름 항목은 마지막이 우선)
2. 영속화할 때 서버가 켜져 있었으면 영속화한 역할에 자동 바인드합니다

**영속화한 재정의 파일 예:**

```toml
[[mcp.servers]]
name = "my_server"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

이 서버는 다음 시작에서 tap 에이전트 `developer`에 자동으로 사용 가능해집니다.

## Core 서버 도구

### 플러그인이 맡는 계획

모델이 호출할 수 있는 `plan` MCP 도구는 없습니다. 집중된 작업은 바로 실행합니다. 계획은 Besydr 같은 플러그인에서 오며,
플러그인이 octomind가 세션에 보관하는 계획을 바꿉니다. 현재 체크리스트를 확인하려면 이 세션 명령을 사용하십시오.

```text
/plan
```

### `recall` — 보관된 압축 블록 조회

`recall`은 압축 어텐션이나 거버넌스 계층을 켠 때에만 제공합니다. 압축된 `<folded_state>` 단위가 인용한 `block17`(또는
레거시 `b:<hex>` ID) 같은 세션 핸들 1~2개의 배열 `ids`를 받아, 현재 세션의 사이드카 레지스트리와 대조해 역할 라벨과
원문(주변 공백 제거)을 반환합니다. 알 수 없는 ID와 아카이브 없는 세션은 오류를 반환하며, 더 큰 recall은 다시 호출해야
합니다. 요약의 실제 ID를 이 페이로드에 넣으십시오.

```json
{"ids": ["block17"]}
```

표시한 ID는 형식 예시이므로 자신의 세션에서 인용한 블록 ID로 바꿔야 합니다.

## Orchestration 서버 도구

### `context` — 위임 뒤의 대화 검색

같은 워크스페이스에서 `tap run`으로 시작한 에이전트는 상위 에이전트가 본 것, 즉 이전 사용자 결정, assistant 논의, 선택한
증거를 검색할 수 있습니다. `query`와 선택적으로 `scope`(`ancestors`, `parent`, `root`)와 `limit`(기본 5, 최대 12)를 넘기십시오.
결과에는 출처 라벨, 조상 깊이, 참조, 정확한 발췌가 있습니다. 빈 결과를 결론으로 보기 전에 어휘·의미 범위 플래그를
확인하십시오.

검색은 각 조상의 대화를 그 조상이 해당 실행을 디스패치한 시점까지만 봅니다. 실행을 재개해도 그 기준 시점은 유지됩니다.
실행 중 에이전트에게 새 지시는 `tap send`로 보내십시오. 현재 세션의 정확한 보관 자료는 압축 블록 ID로 `recall`하십시오.

부모가 취소해 턴을 제거하면, 기존 허가를 포함해 조상 검색에서 제외합니다.

### `tap` 도구: tap의 에이전트 실행

tap으로 설치한 에이전트(예: `developer`)에게 작업을 위임합니다. 에이전트마다 자체 시스템 프롬프트, 모델 선호, MCP 도구
모음을 가집니다. `tap`으로 집중 작업을 넘기고, 실행 중인 것을 감시하고, 실행을 중지합니다. 런타임이 프롬프트를
에이전트에 매칭하며, 호출자는 `role`로 지정할 수도 있습니다.

`orchestration` 기능을 선언한 에이전트는 자신의 사본도 시작할 수 있습니다. `role`에 자기 이름을 넣거나, 다른
에이전트에 도달할 수 없으면 `role` 없이 합니다. 각 사본은 같은 에이전트의 새 세션이며 호출자 대화의 기억이 없습니다.
쓰기 가능한 사본 여러 개가 각자 파일에서 독립 부분을 동시에 실행할 수 있습니다. 사본은 추가 사본을 시작할 수 없으며, 그
`run`은 자기 몫을 직접 하라는 오류를 반환합니다.

**매개변수:**

| 매개변수 | 타입 / 요구 | 의미 |
|-----------|--------------------|---------|
| `action` | string, 필수 | `run`, `create`, `persist`, `unpersist`, `list`, `stop`, `send`, `capability`, `workflow` |
| `prompt` | string | `run`의 작업(런타임이 에이전트에 매칭), `send`의 사용자 메시지, `capability`의 기능 의도. 해당 action에 필수. |
| `role` | string | 새 `run`에서 매칭 없이 시작할 에이전트: 호출자가 도달할 수 있는 에이전트 이름(`developer`). 선택. `session`으로 재개할 때는 무시. `persist`와 `unpersist`는 `create`가 반환한 태그. |
| `readonly` | boolean | `run`에서 `true`면 자식을 읽기 전용 세션으로 시작: MCP `readOnlyHint` 주석이 true인 도구만 제공·실행하므로 자식은 셸이 없고 위임할 수 없음. 선택, 기본 `false`. 실행은 시작 모드를 유지하며, 쓰기 가능으로 시작한 실행에 `session`과 `true`를 함께 주면 오류. |
| `session` | string | 실행 ID(예: `tap-developer-red-door`). `stop`과 `send`에 필수. `run`에서는 새 실행 대신 기존 실행을 재개할 때 제공. |
| `workdir` | string | 역할이 작동하는 작업 디렉터리. 선택 — 기본은 부모 세션의 현재 cwd. |
| `name` | string | `create`의 역할 이름인 소문자 슬러그. `workflow`의 워크플로 이름. |
| `description`, `system` | string | `create`에 필수: 한 줄 설명과 시스템 프롬프트. |
| `model` | string | 선택. `create`에서는 역할의 기본 모델이며 생략하면 설정 모델 상속. `run`에서는 역할을 바꾸지 않고 새/재개 자식 세션의 모델을 재정의. 재개 시 생략하면 저장된 모델 유지. |
| `effort` | string | 선택, `run` 전용: `none`, `low`, `medium`, `high`, `xhigh`, `max`. 새/재개 자식 세션의 추론 강도 재정의. 생략하면 역할의 설정 수준. 재개 실행은 시작 수준 유지. |
| `tools` | string 배열 | `create`의 선택 도구 이름. 생략하면 도구 없음. 각 이름은 생성자가 지금 호출할 수 있는 도구여야 함. orchestration, runtime, local 서버 도구와 `code`, `search_tools`, `context`는 부여 불가. |
| `input` | string | `workflow`의 입력 텍스트(`name`과 함께 필수). |

| Action | 설명 |
|--------|-------------|
| `create` | 현재 세션의 비공개 전문가를 정의하고 태그 `<namespace>:<name>`을 반환. 기본 tap 역할은 자기 네임스페이스에, 로컬 설정 역할은 `personal` 네임스페이스에 만듦. 변형, 사본, 읽기 전용 실행은 역할을 만들거나 저장·삭제할 수 없음. 세션에서 같은 이름을 다시 만들면 정의를 대체. |
| `persist` | 이 세션에서 만든 역할을 승인 프롬프트 없이 personal tap에 저장(`mcp persist`와 동일). `create`가 반환한 태그를 `role`로 넘김. 다시 저장하면 이전 저장을 덮어씀. 이후 세션은 저장한 역할을 찾아 `run`이 매칭하고 `role`로 지정 가능. 다른 tap이 그 태그를 제공하거나, 태그가 별칭이거나, personal tap에 직접 둔 파일이 그 이름이면 거부. |
| `unpersist` | `persist`로 저장한 역할을 personal tap에서 삭제. 태그를 `role`로 넘김. 호출자 네임스페이스의 역할만 삭제할 수 있고, 직접 둔 파일은 그대로. |
| `run` | `prompt`를 에이전트에 매칭해 백그라운드로 시작(또는 `session`으로 실행 재개, 매칭 없이 원래 역할 재사용). `role`이 있으면 매칭 없이 그 에이전트 시작. `{id, role, title, workdir, message}`를 즉시 반환하고 답은 나중에 주입. 매칭이 없으면 아무것도 시작하지 않고 가장 가까운 것을 나열하는 오류 반환. [에이전트 매칭](#에이전트-매칭) 참고. 이전 턴을 실행 중인 실행 재개는 busy 오류로 거부하며, 실행 중 후속은 `send`로 대기열에 넣음. |
| `send` | 이 세션이 소유한 실행 중 에이전트에 사용자 프롬프트를 대기열에 넣음. 즉시 반환. 자식은 대화와 현재 작업을 유지하며 이후 턴에 순서대로 처리. 비어 있지 않은 `session`과 `prompt` 필요. 끝난 실행은 `run`으로 재개해야 하고 워크플로는 프롬프트를 받지 않음. 대기열이 가득 찼거나 실행이 입력을 닫는 중이면 오류. |
| `list` | 이 세션의 모든 실행 표시: id, role, workdir, 상태(`running` / `done` / `failed` / `cancelled`), 시작 시각. |
| `stop` | 실행 중 역할을 id로 취소. 실행은 다음 체크포인트에서 멈춤. |
| `capability` | 자신의 메시지에 자동으로 일어나는 것처럼, 프롬프트에 맞는 capability(도구 묶음)를 켬. |
| `workflow` | 설치한 tap 워크플로(`name` + `input`)를 백그라운드 실행. 마지막 단계 출력은 나중에 주입. `name`이 없으면 설치된 워크플로 나열. 반환 id로 `stop`하면 취소. |

```jsonl
{"action": "run", "prompt": "Review src/main.rs and report concrete bugs."}
{"action": "run", "prompt": "Audit this auth module", "role": "developer"}
{"action": "list"}
{"action": "send", "session": "tap-developer-red-door", "prompt": "Also check cancellation before you finish."}
{"action": "stop", "session": "tap-developer-red-door"}
{"action": "run", "session": "tap-developer-red-door", "prompt": "Check the error handling too."}
```

예시 세션 ID는 `run`이나 `list`가 반환한 ID로 바꾸십시오.

#### 에이전트 매칭

후보는 호출자가 도달할 수 있는 에이전트입니다. `orchestration` 기능을 가진 기본 에이전트는 자기 네임스페이스의 변형에
도달합니다. `# Uses:` 헤더는 에이전트를 추가합니다. `<namespace>`, `<namespace>:<variant>`, 또는 변형을 포함한 다른
모든 에이전트인 `*`의 쉼표 구분 목록입니다. 헤더는 기본 에이전트에서만 읽으며, 변형은 자기 사본에만 도달합니다. 헤더가
있는 에이전트는 `orchestration` 기능을 선언합니다. 커뮤니티 tap의 `assistant`는 `# Uses: *`이며 다른 에이전트는 자기
일의 일부를 맡는 에이전트를 나열합니다. 현재 인계 대상은 호출자의 `# Uses:` 헤더를 읽으십시오. 헤더가 있는 에이전트는
`role`에 자기 이름을 넣어야만 자신의 사본을 시작하며, `role` 없는 run은 호출자를 고르지 않습니다. 로컬 설정 역할처럼
tap 에이전트가 아닌 호출자는 설치한 모든 에이전트에 도달합니다.
자동 매칭은 로컬 임베딩 모델의 코사인 유사도를 사용합니다.

1. 도달 가능한 각 에이전트의 제목과 설명에 점수를 매깁니다. 승자는 점수 0.70 이상이고 도달 가능한 2위보다 0.08 이상
   앞서야 합니다.
2. 헤더로 승자가 없으면 모든 카탈로그 에이전트를 다시 점수화합니다. 헤더 점수 30%와, 소유한 스킬의 제목·설명에 대한 최고
   일치 70%입니다. 소유 스킬이 없는 에이전트는 헤더 점수를 유지합니다. 도달 가능하고, 점수가 0.62 이상이며, 도달할 수 없는
   것을 포함한 다른 모든 카탈로그 에이전트보다 0.06 이상 앞서는 에이전트만 시작합니다. 플러그인은 결과를 바꾸거나 기권을
   뒤집을 수 없습니다.

라우팅은 메타데이터만 비교하며 스킬을 로드하지 않습니다. 일치가 없으면 `run`은 아무것도 시작하지 않고, 진단용으로 가장
가까운 도달 가능한 헤더를 최대 다섯 개 나열합니다. 사용자나 호출자 지침이 정확한 역할을 지정하면 일치가 없던 뒤에도
직접 넘기십시오. 이름이 제안에 있을 필요는 없으며 Tap이 도달 가능 여부를 확인합니다. 인계를 강제하려고 역할을 추측하지
마십시오. 호출자 범위 밖의 `role`은 대신 넘길 수 있는 이름을 나열하는 오류로 거부합니다. 도달하는 에이전트가 없는
호출자는 `No agent matches this task. Do it with the tools you have, or report that it is
outside what you can do.`를 받습니다.

**수명 주기.** Tap 실행은 부모 세션 동안 유지됩니다. 부모 세션이 종료되면 진행 중인 모든 실행을 취소합니다. 디스크의
역할 매니페스트는 영향을 받지 않습니다.

**비대화형.** Tap 실행은 비대화형 모드이므로, 보통 stdin에 묻는 `{{INPUT:KEY}}` / `{{ENV:KEY}}` 자리표시자는 대신
구조화된 오류를 반환합니다. 위임 전에 대화형 자리표시자를 해결하고 필요한 환경 변수를 제공하십시오.

```bash
octomind run developer
```

다른 orchestration 도구는 [`schedule`](#schedule-도구-예약-메시지와-도구-호출)과 `monitor`입니다.
`monitor`는 이벤트 스트림 명령을 실행하고, 출력 주입을 제한·병합하며, `/status monitors`로 확인합니다.

예약(`schedule1-2`), 모니터(`monitor2`), 승인한 스킬 매니페스트(`manifest3`)는 세션 안에서 이름을 갖습니다. 저장된
세션은 열 때 예약 네임스페이스를 잡으므로 두 번째 예약이 `schedule1-2`일 수 있습니다. 재개는 기존 예약 ID를 유지하고
새 항목용 새 네임스페이스를 시작합니다. `job1-2` 같은 네이티브 백그라운드 MCP task는 프로세스 번호와 작업 번호를 쓰며,
시작한 세션에서 중지하십시오. 서버가 제공한 resource 링크는 원래 URI를 유지합니다.

### `schedule` 도구: 예약 메시지와 도구 호출

에이전트의 MCP `schedule` 도구는 현재 세션에 나중에 주입할 메시지나 직접 MCP 도구 호출을, 특정 시각이나 다음 유휴에
예약합니다. 사용자용 [`/schedule`](../reference/02-session-commands.ko.md#schedule-subcommand-args) 슬래시 명령은
메시지 전용입니다.

**매개변수:**

| 매개변수 | 타입 / 요구 | 의미 |
|-----------|--------------------|---------|
| `command` | string, 필수 | `"add"`, `"list"`, `"remove"`, `"edit"` |
| `message` | string, `add`에는 페이로드 정확히 하나 | 항목이 발동할 때 user 메시지로 주입할 정확한 텍스트. `tool_call`과 동시 사용 불가 |
| `tool_call` | object, `add`에는 페이로드 정확히 하나 | `{"name":"tool_name","arguments":{...}}`. 부모 모델 턴 없이 켜진 MCP 도구를 직접 실행 |
| `when` | string, `add`에 선택 | 발동 시각. `when`과 `every`를 모두 생략하면 기본 `"idle"`. |
| `every` | string, 선택 | 반복 간격 — 제거할 때까지 발동마다 다시 예약 |

**`when` 형식**(현지 시간대):

- `"idle"` — 다음에 세션이 유휴가 될 때 발동(실행 중 tap과 백그라운드 작업 없음)
- `"now"`(다음 스케줄러 틱에 즉시 발동)
- 상대: `"in 5m"`, `"in 2h"`, `"in 1h30m"`, `"in 90s"`
- 오늘 시각: `"15:30"`, `"3:30pm"`, `"9am"`(지난 시각은 내일 발동)
- 정확: `"2030-03-22 15:30"`

**`every` 형식**(일회성은 생략):

- `"idle"` — 유휴 전환마다 발동(`when="idle"` 또는 생략과 함께)
- `in` 접두사 없는 상대 `when` 문법 — `"10m"`, `"1h"`, `"1h30m"`
- 기존 간격을 지우려면 `edit`에 `"none"`(또는 `"off"`)을 넘김

| 명령 | 필수 매개변수 | 설명 |
|---------|----------------|-------------|
| `add` | `message`나 `tool_call` 중 정확히 하나 | 메시지나 도구 호출 예약. `when` 기본 `"idle"`. `description`과 `every`는 선택. |
| `list` | -- | 대기 항목과 페이로드, 남은 시간 표시 |
| `remove` | `id` | ID로 이후 발동 취소(이미 시작한 작업은 아님) |
| `edit` | `id` | `when`, `description`, `every` 갱신. `message`나 `tool_call`을 주면 페이로드 전체 대체(인수 병합 없음). 페이로드는 최대 하나. `when`을 변경하면 ID를 유지한 채 시간 기반 실행과 유휴 상태 진입 시 실행을 전환할 수 있습니다. |

- 일회성 타이머를 다음 유휴 상태 진입 시 실행하도록 변경 — `/schedule edit <id> when="idle"`
- 반복 타이머를 유휴 상태에 진입할 때마다 실행하도록 변경 — `/schedule edit <id> when="idle" every="idle"`
- 유휴 상태에 진입할 때마다 실행하던 알림을 10분마다 실행하도록 변경 — `/schedule edit <id> when="in 10m" every="10m"`

반복 항목의 모드를 전환할 때는 `every`를 새 모드에 맞추거나 `every="none"`으로 반복을 해제하세요. 간격이 모드와 맞지 않으면 기존 항목은 변경되지 않습니다.

일회성 항목은 한 번 발동 후 제거되고, 반복 항목(`every` 설정)은 발동마다 자동으로 다시 예약합니다. 유휴 항목은 응답
루프가 유휴이고 tap 실행이나 분리된 셸 작업이 없을 때만 발동하므로 진행 중 작업을 방해하지 않습니다. 예약은 세션 로그에
저장하고 그 세션을 재개할 때 복원합니다. 프로세스가 멈춰 있는 동안에는 발동하지 않습니다.

직접 도구 호출은 예약할 때와 발동할 때 모두 세션에서 사용 가능해야 합니다. 예약은 일반 권한이나 가드레일을 우회하지
않으며 발동 시 적용합니다. 도구 호출은 예약할 때 캡처한 작업 디렉터리를 쓰고, 결과와 오류는 세션 inbox에 도착합니다.
예약은 시스템 cron이 아니라 세션에 묶입니다. 반복 도구 호출은 같은 예약이 바쁜 동안 겹치거나 대기열에 쌓지 않고 틱을
건너뜁니다. 시작한 `tap` 실행은 끝날 때까지 바쁜 것으로 셉니다. 예약 제거는 이후 발동만 멈춥니다. 이미 시작한 실행은
`tap(action="stop", session="<run-id>")`로 취소하십시오.

반복 타이머에는 `when`과 `every`를 모두 주십시오. 시간 간격만 있으면 거부합니다. 반복 메시지에는 중지 조건을 넣으십시오.
`schedule` 호출:

```jsonl
{"command": "add", "when": "in 10m", "every": "10m", "message": "Check the deployment status. If complete, remove this schedule using its ID from schedule list."}
{"command": "list"}
```

`tap`이 켜져 있으면 일반 `tap` 인수를 `tool_call.arguments` 아래에 넣어 에이전트 실행을 직접 예약합니다. tap 전용
예약 필드는 없습니다.

```json
{"command":"add","when":"in 5m","tool_call":{"name":"tap","arguments":{"action":"run","prompt":"Review auth"}}}
```

부모 에이전트가 도구를 고르기 전에 대화 컨텍스트로 작업을 해석해야 하면 대신 `message`를 사용하십시오.

### `monitor` — 장시간 실행 이벤트 스트림

orchestration `monitor` 도구에는 `start`, `list`, `stop` action이 있습니다. `start`에는 인라인 `command`가
필요하며, 선택적으로 `description`, `working_directory`, `flush_interval_seconds`, `max_batch_bytes`,
`timeout_ms`, `persistent`를 받습니다. 명령은 `sh -c`로 한 번 실행하고, stdout은 제한·병합한 배치로 세션 inbox에
전달하며, stderr는 진단용이고, 예상치 못한 종료는 한 번 주입합니다. 모니터는 세션 소유이며 자동 재시작하지 않고, 명시적
`stop`이나 세션 정리에서 멈춥니다.

| 모니터 옵션 | 기본값 | 허용 범위 / 의미 |
|----------------|---------|--------------------------|
| `flush_interval_seconds` | `30` | 전달 간격 `5`–`3600`초 |
| `max_batch_bytes` | `65536` | 배치당 보관 `1024`–`1048576` 바이트 |
| `timeout_ms` | `600000` | 수명 `1000`–`86400000` ms |
| `persistent` | `false` | 중지나 세션 정리까지 기한 무시 |

모니터의 기본 수명은 600000 ms입니다. `persistent = true`는 기한을 없애지만 세션 정리는 여전히 중지합니다. 기존 로그
파일에는 `monitor`를 호출합니다(`sh`와 `tail` 필요).

```jsonl
{"action": "start", "command": "tail -n 0 -f /tmp/service.log", "flush_interval_seconds": 30, "persistent": true}
{"action": "list"}
```

반환된 ID로 중지합니다.

```json
{"action": "stop", "id": "monitor-id-from-list"}
```

```text
/status monitors
```

## Runtime 서버 도구

세션 중에 서버를 추가하거나 스킬과 기능을 활성화할 때 사용합니다.

### `mcp` — 동적 MCP 서버 관리

설정 편집 없이 런타임에 MCP 서버를 관리합니다.

**매개변수:**

| 매개변수 | 타입 / 요구 | 의미 |
|-----------|--------------------|---------|
| `action` | string, 필수 | `"list"`, `"add"`, `"enable"`, `"disable"`, `"remove"`, `"persist"`, `"unpersist"` |

| Action | 설명 |
|--------|-------------|
| `list` | 모든 서버의 상태와 영속 정보 표시 |
| `add` | 새 서버 등록(아직 연결 안 함) |
| `enable` | 등록한 서버를 연결하고 도구 활성화. 활성화별 필터인 선택 `tools` 배열을 받음(등록 필터를 대체. 비었거나 생략 = 서버가 제공하는 모든 도구). 이미 활성화한 서버라면 새로 일치한 도구를 노출 중인 도구에 추가. |
| `disable` | 서버 도구 비활성화(설정은 유지) |
| `remove` | 등록 완전 해제 |
| `persist` | 서버 설정을 설정 디렉터리에 저장. 켜져 있으면 현재 역할에 자동 바인드, 꺼져 있으면 `auto_bind` 지움(파일은 남지만 자동 로드 안 함). |
| `unpersist` | 영속화한 설정 파일 삭제 |

**Add 매개변수:**

| 매개변수 | 타입 / 요구 | 의미 |
|-----------|--------------------|---------|
| `name` | string | 고유 서버 이름 |
| `server_type` | string | `"stdio"` 또는 `"http"` |
| `command` | string | 실행 파일(stdio) |
| `args` | array | 인수(stdio) |
| `url` | string | 엔드포인트(http) |
| `timeout_seconds` | number | 작업별 제한 시간. 도구 호출 진행이 이 유휴 기한을 초기화하며, 서버 질문에 답하는 동안 유지(기본 30) |
| `tools` | array | 도구 필터(비어 있으면 전체, `"github_*"` 같은 와일드카드 지원). `enable`도 활성화별 필터로 받음. |

이 엔드포인트에서 이미 수신 중인 로컬 HTTP MCP 서버는 `mcp`를 순서대로 호출합니다.

```jsonl
{"action": "add", "name": "local_api", "server_type": "http", "url": "http://localhost:3000/mcp"}
{"action": "enable", "name": "local_api"}
{"action": "persist", "name": "local_api"}
{"action": "disable", "name": "local_api"}
{"action": "unpersist", "name": "local_api"}
{"action": "remove", "name": "local_api"}
```

### `skill` — tap의 스킬 관리

로컬, tap, Agent Plugin, MCP 스킬을 관리합니다. 수동 카탈로그에는 설치한 모든 에이전트 네임스페이스의 tap 스킬이
포함됩니다. 다른 네임스페이스의 스킬은 나열된 `namespace/name`을 사용하십시오. 지침만 로드하며 기능, 번들 리소스,
검증기는 없습니다. 자동 활성화와 시작 사전 로드는 소유자 범위를 유지합니다.

**매개변수:**

| 매개변수 | 타입 / 요구 | 의미 |
|-----------|--------------------|---------|
| `action` | string, 필수 | `"list"`, `"use"`, `"forget"` |
| `name` | string | 단순 스킬 이름, 네임스페이스 간 tap 참조(`namespace/name`), 서버 한정 MCP 스킬 참조(`use`와 로컬/tap 스킬 forget에 필수) |
| `resource` | string | MCP 스킬 `use`의 지원 파일 URI |
| `manifest` | string | MCP 스킬 `use`의 매니페스트 식별자. 지원 파일에 필수 |
| `pattern` | string | 부분 문자열 필터(`list`) |
| `offset` | integer | 페이지 오프셋(기본 0) |
| `limit` | integer | 최대 결과(기본 20) |

`skill`을 호출해 설치한 스킬을 나열하고, 활성화한 뒤 잊습니다. 예를 들어 `developer` 밖에서:

```jsonl
{"action": "list", "pattern": "spec-authoring"}
{"action": "use", "name": "developer/spec-authoring"}
{"action": "forget", "name": "developer/spec-authoring"}
```

활성화는 지침을 주입하고, forget은 활성 항목을 제거해 다음 자동 압축이 이전 내용을 정리하게 합니다.

Skills over MCP(SEP-2640)에서 `list`는 세션에 켜진 연결 서버의 스킬을 포함합니다. 서버 한정 참조(예:
`docs:skill://release/SKILL.md`)를 `use`에 넘기십시오. Octomind는 사용자에게 스킬 승인을 요청하고 검증한 지침을 도구
출력으로 반환합니다. 지원 파일을 읽으려면 같은 `name`, `resource`에 파일 URI, 반환된 `manifest` 식별자로 `use`를
호출하십시오. MCP 스킬에는 정적 매니페스트와 elicitation에 답할 수 있는 세션이 필요합니다. 기존 세션 도구 권한이
적용됩니다.

**스킬 리소스:** 스킬은 `scripts/`, `references/`, `assets/` 하위 디렉터리를 포함할 수 있습니다. 로컬·소유자
네임스페이스 활성화에는 절대 경로가 있는 리소스 카탈로그를 제공합니다.

> **참고:** `/skill` 명령과 시작 시 사전 로드는 모델의 도구 호출 없이 스킬을 로드합니다.

세션 시작 시 설치한 스킬을 강제 로드하려면 정확한 이름을 사용하십시오.

```bash
OCTOMIND_SKILLS=code-review octomind run
```

`code-review`를 설치한 이름으로 바꾸십시오. 여러 이름은 쉼표로 구분합니다.

### `capability` — 도메인 번들 검색과 활성화

필요할 때 MCP 서버 번들("기능")을 활성화합니다. 기능은 tap으로 배포하는 MCP 서버와 도구 필터의 TOML 정의 그룹입니다
(`<tap>/capabilities/<name>/<provider>.toml`).

**매개변수:**

| 매개변수 | 타입 / 요구 | 의미 |
|-----------|--------------------|---------|
| `action` | string, 필수 | `"list"`, `"discover"`, `"enable"`, `"disable"` |
| `name` | string | 기능 이름(`enable`과 `disable`에 필수) |
| `intent` | string | `discover`의 자유 텍스트 의도(예: `"I need to query a database"`) |

| Action | 설명 |
|--------|-------------|
| `list` | 설치한 모든 기능과 활성 표시 |
| `discover` | 의도 기반 의미 검색 — 코사인 0.2 초과 기능, 상위 5개 반환 |
| `enable` | 기능의 MCP 서버 등록·연결(도메인 제한 — 아래 참고) |
| `disable` | 기능의 도구 연결 해제(참조 수 인식 — 아래 참고) |

`database-postgres` 대신 `list`가 반환한 설치 이름을 사용하십시오.

```jsonl
{"action": "list"}
{"action": "discover", "intent": "I need to query a Postgres database"}
{"action": "enable", "name": "database-postgres"}
{"action": "disable", "name": "database-postgres"}
```

**`discover`에는 임베딩 모델이 필요합니다.** 의미 검색은 로컬 임베딩 모델(muvon/octomind-embed)로 의도를 임베딩합니다.
모델이 아직 초기화되지 않았으면 `discover`는 품질을 낮추지 않고 오류를 반환하므로, 시작 후 잠시 기다렸다 다시
시도하십시오. 결과는 코사인 점수 > 0.2로 거르고 상위 5개로 제한합니다.

**`enable`은 도메인 제한입니다.** 매니페스트가 특정 도메인에 묶은 기능은 세션의 현재 도메인이 일치할 때만 켤 수 있으며,
다른 도메인에 묶인 기능 활성화는 오류로 거부합니다. `domains` 목록이 없는 기능은 범용이라 어디서든 켭니다.

**`disable`은 참조 수를 인식합니다.** 여러 활성 기능(또는 역할의 정적 설정)이 같은 MCP 서버를 참조하면, 한 기능을 끄면
*그* 기능의 도구만 제거하고 서버는 다른 소비자를 위해 계속 실행합니다. 마지막 참조자이고 정적 역할 설정이 소유하지 않을
때만 서버 프로세스를 완전히 종료합니다.

**자동 활성화.** 사용자 메시지가 기능의 직접 작성한 트리거와 강하게 일치하면 각 API 호출 전에 기능이 자동 활성화됩니다(로컬
임베딩 의미 일치, 루프에 LLM 없음). 유사도 임계값 0.68, 동점 기권 여유 0.05를 쓰고 상위 3개 트리거 점수를 고려하며,
`mcp.code_mode = false`일 때만 LRU 축출 정책(소프트 상한 4)으로 활성 집합을 제한합니다. 전체 알고리즘은
[토큰 효율](16-token-efficiency.ko.md#결정적-자동-활성화)을 참고하십시오. code mode에서는 일치한 기능의
도구를 역할의 설정 외부 서버에서 이미 호출할 수 있으면 활성화를 건너뜁니다. 스크립트에서 그 도구를 호출하십시오. 비활성
기능 표시는 도구를 쓸 수 없다는 뜻이 아닙니다.

**부팅 시 강제.** `OCTOMIND_CAPABILITIES`로 시작 시 쉼표 구분 기능 목록을 강제 활성화합니다. 각 값은 설치 기능
디렉터리/이름과 정확히 같아야 하며, 이 경로는 의미 검색, 별칭 확장, 퍼지 매칭을 하지 않습니다. 강제 기능도 도메인과
환경 제한을 받습니다. 설치 기능 `database-postgres`의 경우:

```bash
OCTOMIND_CAPABILITIES=database-postgres octomind run
```

## 스크립트에서 외부 도구 호출(`code` 도구)

단계마다 JSON 도구 호출 하나 대신, 모델은 외부 MCP 서버(`stdio` 또는 `http`, `mcp` 도구나 기능으로 런타임에 추가한
서버 포함)의 도구를 호출하는 짧은 스크립트 하나를 쓸 수 있습니다. `code` 도구가 스크립트를 실행하고 스크립트가
출력하거나 반환한 것만 돌려줍니다. `code` 도구는 내장 서버 `core`의 일부입니다.

**모델이 받는 것.** 내장 도구(`recall`, `tap`, `mcp`, ...)는 평소대로 보내고 `code`를 더합니다. 외부 도구는 도구
정의로 보내지 않습니다. `code` 설명이 각각을 한 줄로 나열합니다. 호출 방법 `server.tool({arg: type, ...})`와 중첩 객체와
목록 항목의 필드를 풀어 쓰고, 설명의 첫 문장들을 붙입니다. 설명에는 스크립트 하나에 여러 호출을 담아야 하는 이유도
있습니다. `code` 호출마다 대화를 다시 보내기 때문입니다. 스크립트 안에서 `help("server")`와 `help("server.tool")`는
전체 설명을 필요할 때 출력합니다. 나열된 외부 도구가 없으면(연결된 것이 없거나 모두 정의로 유지) `code`를 보내지
않습니다.

목록이 도구 결과 하나의 허용 크기(`mcp_response_tokens_threshold`, 기본 20,000 토큰)보다 길면 모든 요청에 보내지
않습니다. 그러면 `code` 설명은 서버마다 도구 수를 알리고, 두 번째 내장 도구 `search_tools`를 함께 보냅니다. 도구가 할
일을 모델 자신의 말이나 이름으로 주면, 가장 잘 맞는 도구 다섯 개를 다음 스크립트에서 바로 호출할 수 있게 출력합니다.
스크립트 안의 `help("server")`도 서버 도구를 나열합니다. 일치는 두 순위를 reciprocal rank fusion으로 합칩니다. 모델이
입력한 정확한 단어를 찾는, 도구의 서버·이름·설명·인수 이름에 대한 BM25와, 다른 말로 설명한 도구를 찾는 octomind 로컬
임베딩 모델의 코사인 유사도입니다(`delete_path`를 "파일 삭제"로). 역할 자신의 도구만 나열하고 검색합니다. `code`처럼
`search_tools`는 역할 허가와 관계없이 code mode에 따라오며, 전체 목록이 들어가는 동안에는 보내지 않습니다.

나열된 도구의 모든 호출은 스크립트를 거칩니다. 모델이 그런 호출을 나열 이름(`server.tool`)이나 도구 이름의 자체
도구처럼 써도, octomind는 표시하거나 실행하기 전에 의미하는 `code` 호출 `return await server.tool({...})`로 바꿉니다.
숫자, 불리언, null, 목록, 객체를 적은 텍스트는 모델이 스키마 없이 썼으므로 먼저 도구 스키마 타입대로 읽고, 여전히 맞지
않는 것은 타입 검사가 답합니다. 도구 대신 서버를 지목한 호출은 서버 도구를 나열하는 `help("server")`가 됩니다. 도구를
이 방식으로 처음 호출하면 모델에게 도구 전체 설명도 주고, 압축이 제거한 뒤에는 다시 줍니다.

**예.** 파일 두 개를 병렬로 읽은 뒤, 스크립트에 쓴 여러 줄 텍스트로 설정 파일을 교체합니다.

```ts
const [a, b] = await Promise.all([
  files.read({ path: "src/a.rs" }),
  files.read({ path: "src/b.rs" }),
]);
print(`a: ${a.split("\n").length} lines, b: ${b.split("\n").length} lines`);
await files.write({ path: "notes.txt", content: `first line
second line` });
```

`files` 서버와 그 도구는 사용자 서버가 노출하는 것을 뜻합니다. `code` 호출은 매개변수 `script` 하나만 받으며 텍스트용
두 번째 매개변수는 없습니다.

**스크립트 규칙.**
- TypeScript이며 일반 JavaScript도 유효합니다. 최상위 `await`와 `return`이 작동합니다.
- 스크립트에 필요한 모든 것은 안에 씁니다. 긴 텍스트나 여러 줄 텍스트(파일 내용, 패치)는 TypeScript 리터럴처럼 안의
  백틱과 `${`를 이스케이프한 템플릿 리터럴 `` `...` ``입니다.
- `await server.tool({...})`는 도구의 텍스트 출력을 돌려줍니다. MCP `outputSchema`를 선언한 도구는 대신 그
  스키마 타입의 구조화 결과를 돌려주며 목록은 `->` 뒤에 타입을 보여 줍니다. 실패한 도구는 `Error`를 던지고, 출력
  스키마를 선언했는데 구조화 결과를 반환하지 않는 도구도 그렇습니다. 서버가 아직 백그라운드에서 실행 중인 그런 도구의
  호출은 값이 없으므로 job을 지목하는 오류를 던집니다([장시간 도구 호출](#장시간-도구-호출) 참고). `help`는 스키마가
  설명하는 결과 필드를 나열합니다.
- 마지막 식이나 `return`의 값이 결과입니다. `print(...)`는 줄을 추가합니다. 텍스트는 그대로, 다른 값은 JSON으로
  보여 주되 예외가 하나 있습니다. 하나 이상이 여러 줄인 텍스트 목록(`Promise.all`이 읽은 파일)은 `── 2 of 5 ──`처럼
  위치를 알리는 줄 아래에 텍스트별로 보여 줍니다.
- `Promise.all`은 호출을 동시에 실행합니다. `sleep(ms)`는 기다립니다.
- import, 파일, 네트워크, 프로세스 접근이 없습니다. 도구가 유일한 통로입니다.
- 한도: 스크립트 메모리 256 MB, 출력·반환 텍스트 1 MB, 총 한 시간. 도구 호출, sleep, 종료 없이 10초 계산하는 스크립트는
  중지합니다.

**스크립트 실행 전 검사.** 스크립트는 TypeScript 컴파일러(버전 6.0.3)의 strict 모드로 타입 검사합니다. 컴파일러는
Octomind 바이너리에 내장되어 내장 QuickJS 엔진에서 실행하므로 Node.js가 필요 없습니다. 알 수 없는 도구, 틀리거나 빠진
인수, 빠진 `await`, 목록처럼 쓴 텍스트 결과는 스크립트 전체를 거부하며 도구를 호출하지 않습니다. 각 호출 직전에 인수를
도구 JSON 스키마와 다시 대조합니다. `any` 타입 값과 integer 대 number를 잡아냅니다.

스크립트의 각 호출은 직접 호출과 같은 가드레일과 `tool.before` 플러그인 검사를 거칩니다. 스크립트는 그 검사가 있는 세션
안에서만 실행합니다. 스크립트가 중간에 실패하면 오류가 어떤 도구 호출이 실행됐는지 알립니다. 플러그인에는 라운드 시작
시점의 대화를 보여 주고 그런 호출에 `code` 호출 ID인 `script_call_id`를 표시합니다. 그런 호출에 반환한 메모나 계획
변경은 라운드가 끝날 때 적용합니다.

**세션의 다른 부분이 스크립트에서 보는 것.** `code` 결과는 스크립트의 모든 호출 기록을 보관합니다. 도구, 인수, 실패·거부
여부, 출력입니다. 읽기 출력은 스크립트가 출력했을 때만 보관합니다. 모델이 나머지를 보지 않았기 때문입니다. 이로써:
- 터미널은 `code` 호출 아래에 호출당 한 줄을 보여 줍니다(`▸ server.tool(arguments) ✓`).
- 압축은 스크립트가 읽어 출력하거나 편집한 파일을 모델이 직접 읽거나 편집한 파일처럼 취급합니다.
- `tool.after` 플러그인 이벤트는 `script_calls`에 `code` 호출 아래의 각 호출을 나열합니다. 플러그인은 `code` 호출의
  출력만 대체할 수 있습니다. 각 호출 결과를 읽은 것은 모델이 아니라 스크립트이기 때문입니다.

WebSocket, JSONL, ACP 클라이언트는 호출이 일어나는 대로 받습니다. 직접 호출처럼 스크립트가 시작할 때 `tool_use`
프레임, 끝날 때 전체 출력의 `tool_result` 프레임입니다. `tool_id`는 `<code call id>:<n>`이며 `n`은 스크립트가 시작한
순서를 세므로 클라이언트가 `code` 호출 아래에 표시할 수 있습니다.

서버에는 스크립트가 어떤 호출을 하는지 알립니다. octomind는 그런 호출의 세션 컨텍스트에 `script: true`를 보냅니다
(클라이언트 capabilities의 `experimental.session`). 그 결과는 스크립트로 가고 모델은 스크립트가 출력한 것만 봅니다.
`octofs`가 이를 사용합니다. 스크립트가 본 파일은 모델이 본 것으로 세지 않으므로 모델의 이후 보기는 완전합니다. 그 밖은
스크립트도 동일하며, 셸 출력(`grep -n`, `nl -ba`)의 번호 붙은 파일 줄에 `octofs`가 붙이는 줄 ID도 포함합니다. 그런
줄을 출력하는 스크립트는 모델이 편집에 쓸 수 있는 ID를 넘깁니다.

**code mode 끄기(`code_mode`).** `[mcp] code_mode`(기본 `true`)는 모든 세션, 즉 메인, 에이전트, 레이어, 워크플로에
적용됩니다. 켜면 모든 외부 도구를 스크립트로 접근하며, 역할의 서버와 `allowed_tools`와 관계없이 세션에 외부 도구가
있으면 `code`가 있습니다. `allowed_tools`는 여전히 목록에 보일 외부 도구를 정합니다. 한 서버의 두 도구가 스크립트
이름이 충돌하면 두 번째에 번호를 붙입니다(`get_item_2`). 끄면 모든 도구를 일반 도구 정의로 모델에 보내며 `code`
도구는 없습니다.

```toml
[mcp]
code_mode = false
```

**알려진 한계.**
- 프로세스의 첫 스크립트는 컴파일러가 로드되는 동안 약 1초 기다립니다. 요청이 `code` 도구를 제공하자마자 백그라운드에서
  로드를 시작합니다.

내장 컴파일러는 `assets/typescript/vendor.sh`(버전 고정, 체크섬 검증)로 다시 만들며, 파일을 그 옆에 씁니다.

## 장시간 도구 호출

MCP 서버, 프로젝트 도구, `code` 호출은 라운드가 기다려야 할 시간보다 오래 걸릴 수 있습니다. `[mcp]`
`async_yield_seconds`(기본 `0`, 꺼짐)는 호출 없이 라운드에 답하기 전까지 호출이 실행될 수 있는 시간입니다. 호출은
재시작하거나 끊지 않습니다. 세션의 job으로 그 자리에서 계속되며, `/status`에 나열되고 다른 job처럼 `monitor`로
중지합니다. 결과는 끝나면 모델에 도달합니다.

job에는 시간 제한이 없습니다. 실행 중에는 약 3, 9, 21, 45분 뒤(각 간격은 두 배) 모델이 최신 출력과 짧은 상태 확인을
받아, job이 아직 의미 있는지 결정합니다. 가까이 몰린 job은 확인 하나를 공유합니다.

호출은 이 인계 전후로 턴의 순서 위치를 유지합니다. 나중 쓰기는 인계한 쓰기를 기다리고, 읽기는 그것을 관찰하지 않습니다.

인계 자체는 모든 제공업체에서 같고 실행 중 호출에 대해 모델에 알리는 내용만 다릅니다. 설정은 기본적으로 꺼져 있으며
켜려면:

```toml
[mcp]
# Hand a call off after 10 s (the shipped default is 0: off)
async_yield_seconds = 10
```

서버는 완료된 결과 대신 task(서버가 계속 실행하는 작업)로 답할 수도 있습니다. 그런 task는 `async_yield_seconds`가
`0`이어도 같은 방식으로 세션 job으로 실행합니다. 호출 결과는 job을 지목하고, task 결과는 끝나면 모델에 도달합니다.

모델이 듣는 내용은 제공업체에 따라 다릅니다.

**비동기 도구 결과를 네이티브로 받는 모델.** 해당 엔드포인트에서 모델이 가능하다고 보고하는 제공업체(Anthropic 자체
API가 Models API로 보고)만 Anthropic의
[Make tool calls async](https://platform.claude.com/docs/en/agents-and-tools/tool-use/make-tool-calls-async)가 정의한
방식으로 답합니다.

- 호출의 첫 결과는 짧게 아직 실행 중이라고 알리며 `tool_result_status: "running"`으로 보냅니다. 요청이 도구도 제공하고
  `wait`라는 도구가 없을 때만 `wait` 도구를 제공합니다. API가 둘을 함께 거부하므로 서버 자체의 `wait` 도구가 이름을
  유지합니다.
- `wait`는 호출이 실행 중인 동안, 결과 도착, 사용자 메시지, 턴 취소, `timeout_seconds` 경과 중 먼저 오는 것까지
  보류합니다. 보류는 `[mcp] async_max_wait_seconds`(기본 `600`)를 넘지 않습니다. 응답에서 혼자가 아닌 `wait` 호출이나
  실행 중인 것이 없는 호출은 즉시 답합니다.
- 호출이 끝나면 결과를 같은 호출의 두 번째 결과로 `completed`나 `failed`와 함께 보냅니다. 내용은 도구가 반환한 것이며
  다른 도구 결과처럼 제한합니다.

**그 밖의 모델**은 job을 지목하고 출력이 다음 메시지로 온다고 알리는 일반 결과를 받습니다. 실제로 job의 전달로 텍스트로
한 번 도착합니다.

인계는 `code` 호출 전체를 한 단위로 다룹니다. octomind는 스크립트 안의 호출을 인계하지 않습니다. 그런 호출에 반환된 서버
task는 직접 호출처럼 세션 job으로 실행합니다. 호출은 job을 지목하는 텍스트를 돌려주고, 스크립트는 계속되며, task
결과는 끝나면 모델에 도달합니다. `code` 결과는 스크립트가 알림을 출력했는지와 관계없이 남긴 각 job을 지목합니다. 출력
스키마를 선언한 도구는 그때 구조화 결과가 없으므로 호출이 오류를 던집니다.

## 외부 파일 시스템 도구

Octomind는 연결 시 외부 도구 스키마를 로드합니다. 이 저장소는 `octofs`나 다른 동반 서버의 매개변수 규약을 정의하지
않으므로, 도구를 호출하기 전에 설치한 서버를 확인하십시오.

```text
/mcp full
/status jobs
```

`/status jobs`는 MCP resource 링크로 발견한 분리된 셸 job도 보여 줍니다. 자체 프로젝트 스크립트를 노출하려면
[로컬 도구](17-local-tools.ko.md)를 참고하십시오.

## 상태 모니터링

MCP 서버는 자동으로 감시합니다.

- 외부 서버(HTTP + stdio)는 120초마다 상태 확인
- 내장 서버는 항상 정상으로 간주
- 재시작 가능한 로컬 프로세스(stdio 서버)만 자동 재시작. HTTP 엔드포인트는 확인하지만 Octomind가 재시작할 수 없음(HTTP
  설정에 실행 명령이 없음).
- 재시작이 세 번 연속 실패하면 서버를 failed로 표시. 시도 간격은 30초 쿨다운
- 최종 `Failed` 상태는 모니터가 그대로 둠. 자동으로 다시 탐침하거나 재시작하지 않음
- 활성 역할의 외부 서버를 즉시 확인하려면 `/mcp health`를 사용하십시오. 읽기 전용이 아닙니다. 백그라운드 모니터와 같은
  규칙을 적용하므로, 죽은 stdio 서버는 재시작하고(위의 쿨다운과 실패 한도 적용), 살아 있는 연결이 없는 HTTP 서버는 다시
  연결하며, `Failed` 서버는 건너뜁니다

## 자주 묻는 질문

**설정한 도구가 왜 없나요?** 활성 역할, 정확한 `auto_bind` 태그, `server_refs`, 도구 필터를 확인하십시오. 설치한
서버가 반드시 켜진 것은 아닙니다. 실행:

```text
/role
/mcp list
/mcp full
/mcp health
```

**검색이 왜 실패했나요?** 로컬 임베딩 모델 초기화를 기다린 뒤 `discover`를 다시 시도하십시오. `list`는 의미 일치가 필요
없습니다. 기능 활성화가 거부되면 빠진 환경 변수를 확인하십시오.

**영속화한 서버는 어디에 있나요?** 데이터 디렉터리의 `config/` 하위 디렉터리에 있습니다. macOS/Linux 기본은
`~/.local/share/octomind/config/`, Windows는 `%LOCALAPPDATA%/octomind/config/`입니다. `OCTOMIND_DATA_DIR`은 그
데이터 트리를 옮깁니다. `auto_bind`에는 정확한 역할 이름이 중요합니다.

## 소스 참고

- [내장 도구와 라우팅](../../src/mcp/tool_map.rs)
- [MCP 설정과 기본값](../../src/config/mcp.rs)
- [런타임 도구](../../src/mcp/runtime/mod.rs)
- [예약과 모니터](../../src/mcp/orchestration/mod.rs)
- [외부 서버 수명 주기](../../src/mcp/health_monitor.rs)
- [장시간 도구 호출](../../src/session/chat/response/async_calls.rs)

## 함께 보기

- [설정 레퍼런스](../reference/03-config-reference.ko.md)
- [세션 명령](../reference/02-session-commands.ko.md)
- [Tap 시스템](../integration/04-tap-system.ko.md)
- [로컬 도구](17-local-tools.ko.md)
