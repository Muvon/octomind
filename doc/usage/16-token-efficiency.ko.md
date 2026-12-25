# 토큰 효율: LLM 토큰 사용량과 비용 줄이기

필요 시 기능으로 도구 스키마를 집중시키고 세션이 보내는 컨텍스트를 확인해 LLM 토큰 사용량을 줄이는 가이드입니다. 런타임
활성화, 도구 축출(도구를 다시 언로드하기), 그 장치의 한계를 다룹니다.

## 시작하기

런타임 도구가 있는 역할로 시작해 지금 쓸 수 있는 도구를 확인한 뒤, 필요한 기능을 요청하십시오.

```bash
octomind run developer
```

```text
/mcp full
Use the capability tool to list the database tools available to this role.
```

기능은 설치한 tap의 번들입니다. 선택 번들을 적게 로드하면 도구 스키마 컨텍스트를 줄일 수 있으며, 절약량은 실제 스키마에
달려 있습니다. 정적 역할 서버는 런타임 축출 대상이 아닙니다.

## 활성화 설정

루트 수준 설정이며 기존 설정의 모든 TOML 테이블보다 앞에 두십시오.

```toml
auto_capabilities = true
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
```

| 설정 | 기본 제공값 | 용도 |
|---------|----------------:|-----|
| `auto_capabilities` | `true` | 요청 전에 새 사용자 의도를 기능 트리거와 매칭 |
| `mcp_response_tokens_threshold` | `20000` | 개별 도구 결과 컨텍스트 제한 |
| `max_session_tokens_threshold` | `300000` | 설정 세션 컨텍스트 상한. 모델 용량으로도 제한 |

기록 압축은 [압축](08-compression.ko.md)을 참고하십시오. 너무 큰 도구 결과의 응축은 Octomind가 아니라 Besydr 플러그인이
합니다. [Besydr 플러그인](14-supervisor.ko.md)과 [Besydr mechanics](https://besydr.com/docs/mechanics)를 참고하십시오.
기능 축출은 이전 대화 텍스트를 줄이지 않습니다.

### 기능의 구조

각 기능은 두 종류의 파일입니다.

- **`config.toml`** — 모든 제공업체가 공유하는 기능 수준 메타데이터. **필수** `triggers = [...]` 배열(자동 활성화와
  `discover`를 이끄는 문구)과 **선택** `domains = [...]` 배열(로드할 수 있는 네임스페이스. 네임스페이스는
  `:<variant>` 없는 에이전트 태그)을 담습니다. `config.toml`이 없거나 비어 있지 않은 문자열 `triggers` 배열이 없으면
  기능 해석에 실패합니다.
- **`<provider>.toml`** — 제공업체별 MCP 연결: `[[mcp.servers]]`, `server_refs`, `allowed_tools`, `[deps]`.
  제공업체 이름은 `[capabilities]` 설정 맵(`<name> = "<provider>"`)에서 오며 기본은 리터럴 `default`이므로 대체 파일은
  `default.toml`입니다.

트리거는 `config.toml`에 있으며 제공업체 파일에는 없습니다. 예를 들어 소유한 로컬 tap에
`project-tools/capabilities/project-read/config.toml`을 만듭니다. 먼저 디렉터리를 만듭니다.

```bash
mkdir -p project-tools/capabilities/project-read
```

```toml
triggers = ["read project files", "inspect repository contents", "find the source file"]
domains = ["developer"]
```

PATH에 설치한 `octofs` 실행 파일이 있으면 `project-tools/capabilities/project-read/default.toml`은 다음을 담을 수
있습니다.

```toml
[roles.mcp]
server_refs = ["project-files"]
allowed_tools = ["project-files:view"]

[[mcp.servers]]
name = "project-files"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
```

여기의 `[roles.mcp]`는 기능 제공업체 파일 스키마이며 사용자 설정의 역할 선언이 아닙니다. 그 파일이 있는 tap 디렉터리를
등록한 뒤 새 세션을 시작합니다.

```bash
octomind tap myorg/project-tools ./project-tools
octomind run developer
```

이름 참조는 단순(`project-read`), 기준 tap 고정(`octomind/memory-read`), 연결 tap 조직 고정
(`myorg/project-read`)일 수 있습니다. 그 조직의 첫 연결 tap이 우선합니다. `[capabilities]`의 제공업체 재정의는 고정
참조라도 단순 이름을 씁니다. 예의 `default.toml` 제공업체를 명시적으로 고르려면:

```toml
[capabilities]
project-read = "default"
```

## `capability` 도구

내장 `runtime` MCP 도구입니다. `runtime` 서버는 `mcp`, `skill`, `capability`를, `orchestration`은
`tap`, `schedule`, `monitor`를 호스팅하고, `core`는 조건부로 `recall`을 노출합니다. 계획은 도구가 아니라 플러그인이
소유합니다([Besydr 플러그인](14-supervisor.ko.md) 참고).

| Action | 설명 |
|--------|-------------|
| `list` | (현재 도메인의) 설치된 모든 기능 표시. 활성 항목 표시. |
| `discover` | 의미 검색: `intent="read project files"`가 트리거 유사도로 기능을 점수화하고, 코사인 0.2 잡음 하한 이하를 버리고, 상위 5개까지 반환. |
| `enable` | 기능의 MCP 서버 등록·연결. 이후 모델 요청에서 도구 사용 가능. |
| `disable` | 런타임 활성화와 도구 기여 제거. 공유/정적 서버는 켜진 상태 유지. |

`capability` MCP 도구에는 호출마다 인수 객체 하나를 넘깁니다. enable/disable 예는 위의 로컬 `project-read` 기능을
사용합니다.

```json
{"action":"list"}
```

```json
{"action":"discover","intent":"read the project source files"}
```

```json
{"action":"enable","name":"project-read"}
```

```json
{"action":"disable","name":"project-read"}
```

`enable`과 `disable`은 멱등입니다. 자동 활성화와 환경 사전 로드는 이 런타임 레지스트리를 씁니다. 스킬이 선언한 기능은 별도
서버 로드/참조 수 경로를 씁니다. 직접 모드(`mcp.code_mode = false`, [LRU 축출](#lru-축출) 참고)의 활성 기능 4개 제한은
이들을 관리하지 않습니다. LRU는 가장 오래전에 사용한 항목(least recently used)을 뜻합니다.

**도메인.** 나열, 검색, 새 이름 활성화는 현재 세션의 *도메인*, 즉 `:<variant>` 없는 활성 역할 태그 이름(예:
`developer:acme`는 `developer`)으로 한정합니다. `domains` 목록이 비어 있지 않은 기능은 그 도메인의 역할에만 보이며,
빈 목록은 범용입니다. `list`와 `discover`는 도메인 밖 기능을 조용히 빼고, `enable`은 그것에 대해 **확실히 실패**합니다
(실행해야 할 역할을 지목하는 오류 반환). 아래 [도메인 게이트](#도메인-게이트)를 참고하십시오.

### "Activate"가 실제로 하는 일

해석한 기능의 `<provider>.toml`의 각 `[[mcp.servers]]` 블록에 대해:

1. 기능의 `allowed_tools`에서 서버별 도구 필터를 계산합니다. 네임스페이스 접두사(`playwright:*`)는 단순 이름(`*`)으로
  벗기고, 다른 서버 범위의 패턴은 버립니다.
2. 서버가 이미 역할의 **정적** 설정에 있는지로 분기합니다.
   - **이미 정적**(에이전트 매니페스트의 `capabilities = [...]`가 부팅 시 가져옴): 서버가 이미 실행 중이므로 다시 등록하지
     않습니다. 대신 `runtime_overlay::set_capability_extras`로 역할의 서버별 유효 필터를 확장하고, 이 기능의 지정 도구를
     전역 도구 맵에 등록해 디스패치가 라우팅하게 합니다. 서버가 역할 소유이므로 축출은 종료하지 않고, 이 기능이 오버레이로
     추가한 도구만 제거합니다.
   - **완전 동적**(기능이 런타임에 서버를 가져옴): 동적 레지스트리에 등록하고 `dynamic::enable_server`가 연결하고, 도구
     목록을 가져오고, 필터를 적용해, 결과 도구를 등록합니다.
3. 기능은 `(server, tools)` 기록과 함께 활성 집합에 기록합니다. 직접 모드만 `last_used`를 기록합니다.

`[[mcp.servers]]` 블록이 없고 비어 있지 않은 `[deps].require` 목록이 있는 기능은 툴체인 기능(예:
`programming-nodejs`)입니다. 활성화는 의존성 설치 프로그램을 실행하며 그것이 곧 활성화입니다. 빈 서버 목록으로 활성
레지스트리에서 추적합니다.

## 결정적 자동 활성화

매 턴 전에 모델에 "데이터베이스 도구가 필요하니?"라고 물으면 메시지마다 라우팅 턴을 하나씩 낭비합니다. 대신 Octomind는 사용자
메시지를 임베딩해 각 기능 `config.toml`의 직접 작성한 트리거와 매칭합니다. 라우팅 루프에 LLM이 없습니다.

### 실행 시점

요청 준비 중 `prepare_for_api_call` 안에서 실행합니다(활성화에는 새 사용자 의도가 필요).

```text
user message arrives
  → skill activation
  → optional input pipe
  → prepare_for_api_call
       ├─ compression check
       ├─ if config.auto_capabilities:    ← master toggle (default true)
       │     auto_activate_capabilities   ← here
       └─ system message caching
  → API call
```

`default.toml`의 `auto_capabilities = true`가 이 전체 경로의 마스터 스위치입니다. `false`로 설정하면 요청 전 자동 경로를
끕니다. 이름 enable 호출, 환경 사전 로드, 스킬 선언 기능, 명시적 `tap` 기능 의도 action은 별도 활성화 경로입니다. 마지막
것은 `tap` MCP 도구에서 이 인수 객체를 받아 제공한 프롬프트의 스킬/기능을 평가합니다.

```json
{"action":"capability","prompt":"read the project source files"}
```

다음 경우에는 조용히 아무것도 하지 않습니다.

- `config.auto_capabilities`가 `false`(전체 호출이 마스터 스위치에 달림).
- 세션의 마지막 메시지가 새 사용자 메시지가 아님(예: 도구 루프 중).
- 정리한 사용자 메시지가 `MIN_INTENT_NON_WS_CHARS`(8) 미만의 공백 아닌 문자. `ok`, `do it` 같은 짧은 확인은 무관한
  트리거와 우연히 임계값을 넘는 잡음 임베딩을 만들기 때문에 억제합니다.
- 로컬 임베딩 모델(`muvon/octomind-embed`)이 아직 준비 안 됨(첫 실행에 다운로드 중).
- 트리거가 있고 필수 환경 변수가 모두 있는 적격 비활성 기능이 없음.
- 게이트를 넘는 점수가 없음.

### 결정 방식

```text
1. Strip XML blocks (skill injections, <log> pastes, <instructions>, etc.)
   from the user message so pasted content does not drive matches.

2. Bail if the cleaned intent has < 8 non-whitespace chars.

3. Drop out-of-domain capabilities (current role's domain), then keep
   only inactive ones whose required environment variables are set.

4. Embed the (cleaned) intent once.

5. For each remaining capability:
     - Embed its triggers (cached by content hash; free after first turn).
     - Score = mean of top-3 cosines between intent and trigger vectors.

6. Margin gate:
     activate iff   top1 >= 0.68   AND   top1 - top2 >= 0.05.

7. On a hit, register + enable the capability's MCP servers directly.
   Subsequent model requests receive the changed tool surface.
```

| 상수 | 값 | 용도 |
|----------|-------|---------|
| `AUTO_ACTIVATE_THRESHOLD` | `0.68` | 자동 활성화에 필요한 상위 3개 코사인 평균 최소값. |
| `AUTO_ACTIVATE_MARGIN` | `0.05` | 1위와 2위 사이 필수 간격. 거의 동점인 경쟁자를 켜지 않게 함. |
| `AUTO_ACTIVATE_TOP_K` | `3` | 기능당 평균하는 트리거 수. 상위 K 평균이 잡음 트리거 하나를 완화하면서 작성자에 맞는 트리거는 보상. |

`src/mcp/runtime/capability.rs`의 컴파일 시점 상수이며, 라우팅 픽스처는
`src/mcp/runtime/capability_inline_tests.rs`에 있습니다.

### 여유가 중요한 이유

데이터베이스 기능 두 개가 임계값을 넘으면서도 확신 있게 고르기엔 너무 가까울 수 있습니다. 여유 게이트는 그런 경우 시스템이
**기권**하게 합니다. 사용자(또는 이후 턴에 `capability(action="discover")`를 쓰는 에이전트)가 구분 신호를 줍니다.

### 설명이 아니라 트리거인 이유

설명은 사람용이라 추상적 도메인 언어("PostgreSQL adapter for relational queries")를 쓰는 경향이 있습니다. 사용자 메시지는
구체적이고 말투입니다("I want to look at the slow query in our Postgres prod"). 수작업 예시 트리거("query a postgres
database", "EXPLAIN ANALYZE a slow postgres query", "look at the postgres schema")에 대한 상위 K 코사인 평균을 쓰는 것은,
이런 문장이 사용자가 입력하는 말처럼 들려 더 잘 일치하기 때문입니다.

## 도메인 게이트

기능은 `config.toml`에 선택적 `domains = [...]`를 선언할 수 있습니다. **세션 도메인**은 활성 역할 태그의 네임스페이스이며,
`developer` 에이전트와 그 변형은 `developer` 도메인에서 실행합니다. 게이트 규칙은 단순합니다.

- **빈 `domains`** → 범용. 모든 역할에서 사용 가능(파일 시스템류 유틸리티에 일반적).
- **비어 있지 않은 `domains`** → 세션 도메인이 목록에 있을 때만 사용 가능.

capability 도구는 다음 경로에서 도메인 필터를 적용합니다. 스킬 선언 서버 로드는 별도 경로입니다.

- `capability(action="list")`와 `capability(action="discover")`는 도메인 밖 기능을 조용히 뺍니다.
- 자동 활성화는 트리거를 임베딩하기 *전에* 도메인 밖 기능을 거르므로, `developer` 메시지가 `medical` 도메인 기능을 실수로
  켤 수 없습니다.
- `capability(action="enable")`은 도메인 밖 기능에 `Capability 'X' is bound to
  domains ["medical"]; current domain is 'developer'. Run the matching role (e.g. octomind run doctor) to
  access it.` 같은 오류로 **확실히 실패**합니다.
- 아래의 `OCTOMIND_CAPABILITIES` 부팅 로드는 같은 `enable` 경로를 거치므로 역시 제한됩니다.

도메인이 전혀 설정되지 않으면(초기화 초반, 세션 밖 도구 호출) 범용 기능만 남습니다. "도메인 제한 기능에는 알려진 도메인
컨텍스트가 필요하다"의 엄격한 해석입니다.

## LRU 축출

`mcp.code_mode = true`(기본)에서는 외부 도구가 끄거나 세션이 끝날 때까지 스크립트 카탈로그에 남습니다. 긴 도구 색인은
`search_tools`가 있는 서버 목록으로 접히며, 다른 기능 활성화가 축출하지 않습니다.

`mcp.code_mode = false`에서는 외부 도구를 직접 정의로 보냅니다. 활성 집합은 런타임 기능 4개의 소프트 상한이 있으며, 다섯
번째 활성화는 **가장 오래 쓰지 않은** 것을 끕니다. 유휴 타이머는 없습니다.

### 공유·정적 서버

기능은 서로 겹치지 않는 도구 필터로 서버를 공유할 수 있습니다. 하나를 끄면 기록한 도구 이름을 제거하고 참조 중인 서버는 켜
둡니다. 겹치는 도구 이름은 별도의 도구별 소유 보장이 아닙니다.

각 `CapState`는 `server_tools: Vec<(String, Vec<String>)>`, 즉 *이* 기능이 각 기반 서버에 등록한 단순 도구 이름의
정확한 목록을 기록합니다. 축출(과 명시적 `disable`)은 활성 집합의 참조 수를 계산합니다.

- **disable server = true** → 서버가 역할의 정적 설정에 *없고* 다른 활성 기능도 참조하지 않음. 서버를 비활성 표시하고,
  함수 캐시를 지우고, 기록한 도구를 등록 해제합니다. 이 경로는 즉시 프로세스 종료를 보장하지 않습니다.
- **disable server = false** → 다른 활성 기능이 여전히 참조하거나, 서버가 역할의 정적 설정에 선언됨. **이 기능의** 도구만
  `TOOL_MAP`에서 제거하고 서버는 켜 두며 프로세스는 계속 실행합니다.

따라서 역할 정적 설정의 서버는 축출이나 `disable`이 **종료하지 않습니다**(`kill = !static_owned
&& refcount == 0`). 기능은 역할이 이미 소유한 서버에 오버레이 필터와 도구 맵 항목 일부를 기여했을 뿐이며, 오버레이 추가
도구만 제거하고 서버는 켜 둡니다.

결정은 (기능, 서버) 쌍별이며 참조 수가 부분 상태를 보지 않도록 레지스트리 쓰기 잠금 하나 아래에서 원자적으로 계산합니다.
그래서 tap 작성자는 덩치 큰 기능을 집중된 하위 기능(`filesystem` + `filesystem-edit`, `memory` + `memory-knowledge`,
`codesearch` + `codesearch-structural` + `codesearch-graph`)으로 나눠도, 모두 같은 MCP 서버 바이너리를 가리킬 때조차
다른 번들이 참조하는 서버를 유지할 수 있습니다.

### "최근 사용"의 의미

직접 모드에서는 디스패치가 활성화 후 최신성을 갱신합니다.

- 바깥 디스패처 결과가 `Ok(McpToolResult)`인 모든 실행은 도구가 동적 서버 기반 기능에서 왔는지 확인합니다.
- 그렇다면 첫 일치 기능 항목의 `last_used`를 `Instant::now()`로 올립니다.
- 도구 수준 오류도 `Ok(McpToolResult { is_error: true, ... })`이므로 최신성을 갱신합니다. 바깥 라우팅/실행 `Err`만 갱신을
  건너뜁니다.

갱신은 세션 활성 레지스트리의 스캔입니다. 공유 서버 사용은 첫 일치 항목을 갱신하며 그 서버의 모든 기능은 아닙니다. 정적
전용 디스패치는 이 동적 서버 훅을 갱신하지 않습니다.

### 축출 순서

소프트 상한에서 새 런타임 활성화가 오면, 레지스트리가 가장 오래 쓰지 않은 항목 하나를 제거하고, 정적 서버 오버레이를 지우고,
기록한 도구를 끕니다. 그런 다음 새 활성화를 진행합니다. 의존성 전용 활성화도 같은 축출 단계를 씁니다. 도구를 꺼도 의존성
패키지는 제거하지 않습니다.

### 한계

- **상한 아래에서 멱등.** `MAX_ACTIVE_CAPS` 슬롯이 모두 찰 때까지 비용이 거의 없는 무동작.
- **활성화당 축출 하나.** 호출 패턴에 맞음(새 활성화마다 자기 자리를 마련)이라 루프가 필요 없음.
- **필요할 때만 동작.** 백그라운드 타이머나 유휴 정리가 없음. 4/4에서 쓰지 않는 기능은 5번째 활성화가 LRU를 밀어낼 때까지 영원히
  활성.
- **실패 허용.** 서버 하나를 못 끄면 로그하지만 새 활성화를 막지 않음. 최악: 기능은 활성 집합에서 제거되고 서버 하나는 켜진
  채 남음. 활성화 거부보다 낫습니다.
- **정적 서버 보호.** 역할 정적 설정에 선언한 서버는 참조 수 0이어도 축출이나 `disable`이 죽이지 않음. 기능의 오버레이 추가
  도구만 `TOOL_MAP`에서 제거.
- **사전 로드 부팅 기능은 추적 안 함.** 부팅 시 에이전트 매니페스트에서 해석한 것은 역할 유효 설정에 병합되어 일반 MCP
  서버로 동작. LRU 레지스트리는 런타임 활성 기능만 관리.

## 운영 참고

- **로그.** 자동 활성화는 `info`(`· capability auto-activated: 'X' (score 0.NN) — servers: [...]`), 축출은
  `info`(`capability LRU evicted: 'X' (N server-tool-group(s) processed)`)로 로그합니다. 임베딩 모델 워밍업과 조용한
  건너뛰기(의도 너무 짧음과 도메인 건너뛰기 포함)는 `debug`입니다.
- **설치 항목 확인.** `capability(action="list")`는 현재 도메인의 모든 항목을 활성 표시와 함께 보여 줍니다.
  `capability(action="discover", intent="read project files")`는 도메인 내 기능을 트리거 유사도로 순위 매기고, 0.2 잡음
  하한 이하를 버리고, 5개까지 반환합니다. `discover`는 임베딩 전용이며 키워드 대체가 없어 임베딩 모델 다운로드 중에는 오류를
  냅니다.
- **스킬도 기능을 끌어옵니다.** 스킬 선언 기능은 런타임 LRU 밖의 자체 참조 수 경로로 서버를 로드합니다.
  [스킬](15-skills.ko.md#기능-자동-로드)을 참고하십시오.
- **부팅 시 강제 로드.** `OCTOMIND_CAPABILITIES=project-read octomind run developer`는 세션 시작 시 나열한 기능을 강제
  활성화합니다. 쉼표 구분 각 항목은 설치된 기능 이름이나 지원하는 tap 한정 참조여야 하며, 퍼지·도구 이름·제공업체 이름 해석은
  없습니다. 활성화는 환경/도메인 검사와 직접 모드의 LRU를 거치며 실패는 로그하고 건너뜁니다.
- **마스터 스위치.** `auto_capabilities = true`(`default.toml` 기본)가 자동 활성화 경로 전체를 제어합니다. 요청 전 경로를
  끄려면 `false`로 설정하십시오.
- **`MAX_ACTIVE_CAPS = 4`** 는 `src/mcp/runtime/capability.rs`의 컴파일 시점 상수입니다. 직접 모드의 런타임 활성 기능만
  제한하며, 노출 도구의 정확한 수는 각 살아 있는 서버 스키마에 달려 있습니다.
- **다음 일치에서 재활성화.** 축출한 기능은 다음 사용자 메시지나 `enable` 호출이 요구하면 즉시 다시 활성화할 수 있습니다.
  축출은 활성화/도구 상태를 제거하고 트리거 임베딩은 캐시에 남습니다.

## 토큰 비용 감각

직접 모드에서는 매 턴이 활성 도구 정의를 담습니다. code mode에서는 외부 도구가 도구별 정의를 더하는 대신 `code` 색인에
기여합니다.

세션 중에 쓸 수 있는 도구와 사용량을 비교하십시오.

```text
/mcp full
/usage
/info
```

이는 사용 가능 도구와 측정 사용량을 보여 줄 뿐 기능의 고정 토큰 절약을 예측하지 않습니다. 항목 4개의 소프트 상한은 직접
모드에서 세션의 런타임 활성 기능에 적용되며 모든 도구가 아닙니다. 정적 서버와 스킬 로드 서버는 추가 도구를 노출할 수
있습니다.

## 자주 묻는 질문

**왜 아무것도 활성화되지 않았나요?** 구체적으로 요청하고, debug 점수를 확인하고, 도메인과 필수 환경 변수를 확인하십시오.
거의 동점인 일치는 기권하므로, 알려진 기능 이름을 지정해 명시적으로 켜십시오. `discover`는 임베딩이 필요하고, `list`와 이름
`enable`은 유사도 점수가 필요 없습니다.

```text
/loglevel debug
Read the project source files using the project-read capability.
/mcp full
/loglevel info
```

**예제 기능을 어떻게 사전 로드하나요?** 위의 tap을 등록한 뒤:

```bash
OCTOMIND_CAPABILITIES=project-read octomind run developer
```

환경 변수로 로드한 기능은 직접 모드에서만 런타임 LRU에 포함됩니다. 에이전트 매니페스트 기능은 정적 역할 서버가 됩니다.

## 찾아볼 위치(코드 맵)

| 관심사 | 파일 |
|---------|------|
| 활성 레지스트리, 축출, 점수, 자동 활성화 | [src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) |
| 도구 디스패치의 갱신 훅 | [src/mcp/mod.rs](../../src/mcp/mod.rs)(`try_execute_tool_call` 위치 근처) |
| 자동 활성화 호출 위치 | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs) → `prepare_for_api_call` |
| 서버 enable / disable / 등록 해제 | [src/mcp/runtime/dynamic.rs](../../src/mcp/runtime/dynamic.rs) |
| 정적 서버 필터 확장 | [src/config/runtime_overlay.rs](../../src/config/runtime_overlay.rs) → `set_capability_extras` |
| 도메인 게이트 | [src/agent/registry.rs](../../src/agent/registry.rs) → `cap_available_in_domain`; [src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) → `filter_caps_by_domain` |
| 임베딩 모델 | [src/embeddings/mod.rs](../../src/embeddings/mod.rs)(`muvon/octomind-embed`, octolib을 통한 내부 로컬 모델) |
| 기능 TOML 파싱(`config.toml` + `<provider>.toml`) | [src/agent/registry.rs](../../src/agent/registry.rs) → `read_capability_config`, `parse_capability_toml`, `list_all_capabilities` |
| 마스터 스위치 / 의도 게이트 | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs); [src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) → `MIN_INTENT_NON_WS_CHARS` |
| Tap 배치(capabilities 디렉터리) | [doc/integration/04-tap-system.md](../../doc/integration/04-tap-system.ko.md) |

## 함께 보기

- [MCP 도구 레퍼런스](07-mcp-tools.ko.md) — 내장 도구 전체 레퍼런스.
- [스킬](15-skills.ko.md) — 스킬은 자동 로드할 기능을 선언할 수 있습니다.
- [Tap 시스템](../integration/04-tap-system.ko.md) — 기능이 디스크에 있는 위치.
- [역할](06-roles.ko.md) — 런타임 활성화 전 각 역할의 기본 도구 구성.
