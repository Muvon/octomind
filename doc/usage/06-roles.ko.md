# AI 에이전트의 역할과 도구 권한

AI 에이전트의 시스템 프롬프트, 모델 설정, 도구 허가를 고르고 실제 적용되는 도구 권한을 확인하도록 역할을 설정합니다.
로컬 역할을 만들거나 tap 에이전트의 적용 권한을 살펴보는 사용자를 위한 가이드입니다.

## 역할의 작동 방식

모든 세션은 역할과 함께 실행됩니다. 역할이 정하는 것:

- **시스템 프롬프트** — AI에 주는 지침
- **MCP 서버 접근** — 사용할 수 있는 도구 서버
- **도구 권한** — 사용할 수 있는 특정 도구
- **모델 프로필** — `[model]`에서 상속하는 선택적 `[roles.model]` 재정의

> **역할과 tap 에이전트.** **역할**은 설정의 일반 `[[roles]]` 항목이며 이름으로 지정합니다(예: `helper`).
> **tap 에이전트**는 tap(에이전트 레지스트리)에 게시된 기성 매니페스트이며 이름으로 지정합니다(예: `developer`). 설정에
> 일치하는 역할이 없는 이름은 레지스트리로 해석해, 매니페스트를 가져와 설정 위에 병합합니다. tap 에이전트와 같은 이름의
> 설정 역할은 tap 에이전트보다 우선합니다. tap 에이전트 태그는 `<namespace>`(`developer` 같은 네임스페이스의 기본
> 에이전트) 또는 `<namespace>:<variant>`(`acme:reviewer` 같은 비공개 tap의 변형. 전문성은 스킬입니다.
> [스킬 또는 변형](../integration/04-tap-system.ko.md#스킬-또는-변형) 참고)입니다. 자세한 내용은
> [Tap 시스템](../integration/04-tap-system.ko.md)을 참고하십시오.

## 기본 제공 설정 역할과 tap 에이전트

처음부터 무엇이 있는지 알아 두면 좋습니다. 기본 설정은 일반 역할 세 개를 제공하고, 기본 tap(`muvon/tap`, GitHub
저장소 `github.com/muvon/octomind-tap`으로 해석)은 이름으로 지정하는 tap 에이전트를 제공합니다.

| 종류 | 식별자 | 내용 |
|------|------------|------------|
| 설정 역할 | `task_refiner` | 명시적 서버 참조 없는 질의 다듬기 |
| 설정 역할 | `task_researcher` | `filesystem`이 해석되면 `view`를 명시적으로 허용하는 조사 도우미 |
| 설정 역할 | `reduce` | 명시적 서버 참조 없는 요약/축약 |
| Tap 에이전트 | `assistant` | 설정의 `default`. 프롬프트와 도구는 해석한 매니페스트에서 옴 |
| Tap 에이전트 | `developer` | 개발 에이전트 예. 프롬프트와 도구는 해석한 매니페스트에서 옴 |

```bash
octomind run                       # The config default, the tap agent assistant
octomind run developer             # Tap agent developer
octomind run task_refiner          # Plain config role
```

정확한 에이전트 이름을 넘기십시오. 와일드카드는 동작하지 않습니다. 시작 후 세션에 어떤 도구가 있는지
확인합니다.

```text
/role
/mcp list
```

## 커스텀 역할 정의

생성된 `config.toml` 옆의 `roles.toml`에 이 완전한 역할 항목을 추가합니다. 역할 이름의 테이블이 아니라 `name`이 있는
`[[roles]]`를 사용하십시오. 고유한 일반 이름을 고르고, 충돌은 [역할 우선순위](#역할-우선순위)를 참고하십시오.

```toml
[[roles]]
name = "helper"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Working in {{CWD}} (Role: {{ROLE}})"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

```bash
octomind config --validate
octomind run helper
```

### 역할 필드

`name`, `system`, `welcome`이 역할을 정의합니다. `[roles.model]`은 선택이며 그 안의 각 필드는 생략하면
`[model]`에서 상속합니다.

| 필드 | 타입 | 필수 | 설명 |
|-------|------|----------|-------------|
| `name` | string | 예 | 역할 식별자 |
| `system` | string | 예 | 시스템 프롬프트([템플릿 변수](../reference/04-environment-variables.ko.md#템플릿-변수) 지원) |
| `welcome` | string | 예 | 세션 시작 시 환영 메시지 |
| `model` | table | 아니요 | 부분 모델 프로필. 생략 필드는 `[model]`에서 상속 |
| `mcp` | table | 아니요 | 있으면 `server_refs`와 `allowed_tools`를 모두 포함. 없으면 둘 다 비어 시작 |

`[roles.model]`은 메인 `[model]` 테이블의 모든 필드를 받습니다.

**모델 해석 우선순위.** 둘 이상의 출처가 모델을 설정하면 Octomind는 다음 순서에서 처음 나오는 것을 사용합니다.

```text
runtime override  >  role model profile  >  tap name mapping  >  [model]
```

역할의 `[roles.model]`은 완전 프로필의 어느 부분이든 재정의할 수 있습니다. 빠진 필드는 체인을 따라 상속하고, 블록을
생략하면 상속한 프로필을 그대로 씁니다. 전체 모델 선택 설명은 [제공업체](04-providers.ko.md)를 참고하십시오.

세션 밖의 여러 단계 실행은 [워크플로](09-workflows.ko.md)를 참고하십시오.

## 도구 권한

### 서버 참조

`server_refs`는 명시적 서버 허가를 나열합니다. 예를 들어 `helper` 역할의 MCP 테이블을 다음으로 바꿉니다.

```toml
[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

빈 `server_refs`는 명시적 허가를 없애지만, 정확히 일치하는 `auto_bind` 서버는 여전히 역할에 합류합니다. 대화형 CLI
세션은 역할에 서버 참조가 없어도 `orchestration`의 `schedule`과 `monitor`를 받습니다. 이 대화형 추가가 `tap`을
허용하지는 않습니다.

전역 레지스트리에 없는 서버를 지목한 `server_refs` 항목은 **조용히 버립니다**(디버그 로그만 남김:
`referenced by role but not found in global registry`). 아래 `filesystem` 안내를 참고하십시오.

### 허용 도구

`allowed_tools`는 명시적으로 참조한 서버 안의 도구를 제어합니다. 다음 대체 테이블은 기본 템플릿에 선언한 서버만
사용합니다.

```toml
[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = [
  "core:*",              # recall, when attention or governance is enabled
  "orchestration:*",     # tap, schedule, monitor
  "runtime:mcp",         # only mcp from runtime (schedule belongs to orchestration)
]
```

내장 서버 네 개와 도구 그룹은 [설정](03-configuration.ko.md#mcp-서버)을 참고하십시오.

`filesystem`은 기본 서버 레지스트리에 선언되어 있지 않습니다. 아래 예를 쓰기 전에 외부 MCP 설정이나 tap 기능으로
공급하십시오. 도구 이름은 그 외부 서버의 스키마에 속하므로, 필터를 고르기 전에 확인하십시오.

```text
/mcp list
/mcp full
```

**패턴 문법:**

- `"server:*"` — 서버의 모든 도구
- `"server:prefix_*"` — 서버 안의 접두사 일치(예: `filesystem:sh*`는 `shell`과 일치)
- `"server:tool_name"` — 특정 도구 하나
- `"tool_name"`(콜론 없음) — 하위 호환 형식. 참조한 **모든** 서버에서 그 도구 이름과 일치
- 빈 배열 `[]` — 역할 수준 필터 없음. 등록된 각 서버의 `tools` 필터는 여전히 적용

비어 있지 않은 역할 허용 목록에 일치 패턴이 없으면 명시적으로 참조한 서버가 빠집니다. 역할 필터는 그 서버의 `tools`
필터를 대체하므로, `server:*`는 레지스트리 항목에 더 좁은 필터가 있어도 모든 도구를 노출합니다.

### 적용 권한

역할은 전역 허용 목록으로 대체되지 않습니다. `[roles.mcp]`를 넣으면 두 필드를 모두 지정하십시오.

```toml
[roles.mcp]
server_refs = []
allowed_tools = []
```

도구 허가는 OS 샌드박스가 아닙니다. 대화형 `monitor`는 명령을 실행할 수 있고, 런타임 도구와 자동 기능 활성화가 도구를
추가할 수 있습니다. 세션에 MCP 서버가 있으면 `.agents/tools/` 아래의 프로젝트 실행 파일도 역할 허용 목록과 무관하게
추가됩니다. 활성화나 역할 변경 후 `/mcp list`를 확인하십시오.

자동 기능 활성화를 끄려면 모든 테이블 헤더보다 앞에서 이 루트 키를 편집합니다.

```toml
auto_capabilities = false
```

이는 대화형 세션 도구나 프로젝트 로컬 도구를 제거하지 않습니다. 런타임 도구 구성은 [MCP 도구](07-mcp-tools.ko.md)를
참고하십시오.

## 자동 바인드 서버

MCP 서버는 특정 역할에 자동으로 붙을 수 있습니다. 예를 들어 설정 디렉터리의 `mcp-core.toml`에 다음을 저장해 기존
`core` 서버 정의를 대체하고 정확한 에이전트 이름에 바인드합니다.

```toml
[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`auto_bind`는 역할 이름을 **정확한** 문자열로 일치시킵니다.

바인드한 서버는 명시하지 않아도 역할의 `server_refs`에 자동 추가됩니다. 놓치기 쉬운 동작이 하나 더 있습니다.

- 새로 추가한 서버 참조에서 역할이 **제한된** `allowed_tools`(비어 있지 않은 목록)를 쓰면, auto-bind는
  `"<server>:*"`도 `allowed_tools`에 덧붙여 이후 처리 단계가 추가된 서버와 어긋나지 않게 합니다.
- `allowed_tools`가 **비어 있으면**(제한 없음) 덧붙일 필요가 없습니다. 바인드한 서버의 모든 것이 이미 허용됩니다.

명시 참조가 역할 필터에서 제외됐다면 auto-bind가 그 서버를 다시 추가할 수 있습니다. 서버 자체의 `tools` 필터는 자동
바인드한 정의에도 적용됩니다. 결과를 확인합니다.

```bash
octomind run developer
```

```text
/mcp list
```

## 역할 예제

다음 항목을 `roles.toml`에 추가합니다. `view`와 `text_edit`를 노출하는 `filesystem` 서버를 등록했다고 가정하며,
그 서버 이름과 설치한 실행 파일로 [외부 서버 설정](03-configuration.ko.md#mcp-서버)을 사용하십시오. 서버 허가를
보여 주는 예이며 완전한 샌드박스는 아닙니다.

### 전체 개발자 접근

```toml
[[roles]]
name = "developer"
system = """
You are an expert software developer.
Working directory: {{CWD}}
Git status: {{GIT_STATUS}}
"""
welcome = "Developer role ready in {{CWD}}"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

### `view`만 허용한 분석가

```toml
[[roles]]
name = "analyst"
system = "You analyze code and provide insights. Do not modify files."
welcome = "Analyst role ready."

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view"]
```

### 문서 작성자

```toml
[[roles]]
name = "docs"
system = "You write clear documentation."
welcome = "Docs role ready."

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view", "filesystem:text_edit"]
```


## 커스텀 역할 사용

예를 추가하고 파일 시스템 서버를 설정한 뒤 각각을 로컬 이름으로 시작합니다.

```bash
octomind run developer
octomind run analyst
octomind run docs
```

`docs` 예에는 OpenAI 자격 증명이 필요합니다. 기본 제공 설정에는 일반 `developer` 역할이 없으며 위의 예가 만듭니다. 로컬
역할은 같은 이름의 tap 에이전트보다 우선합니다. 그 역할이 없으면 `octomind run developer`는 tap 에이전트
`developer`를 시작합니다.

### 세션 중 역할 전환

다음 이름은 위 예의 로컬 `[[roles]]` 항목을 명시적으로 가리킵니다.

```text
/role
/role analyst
```

성공한 `/role` 전환은 시스템 프롬프트를 다시 만들고, MCP를 다시 초기화하고, 새 역할의 해석된 모델 프로필을 적용하고,
역할을 세션에 저장합니다. 전역 설정은 바꾸지 않습니다. 프로필 적용은 앞선 `/model`이나 `/effort` 선택을 대체할 수
있으므로, 필요하면 전환 후 그 명령을 다시 적용하십시오.

### 역할 우선순위

서로 다른 두 경우를 혼동하지 마십시오.

1. **매니페스트와 설정의 이름 충돌.** tap 매니페스트의 `[[roles]]` 항목 `name`이 기본 설정에 이미 정의한 역할과
   중복되면 **기본(설정) 역할이 우선하고** 매니페스트의 같은 이름 역할은 건너뜁니다(매니페스트 병합은 이름으로 중복을
   제거하며 기본이 우선).
2. **tap 에이전트와 같은 이름의 로컬 역할이 우선합니다.** 그러면 `octomind run developer`는 tap 에이전트가 아니라 로컬
   `developer` 역할을 시작합니다. 둘 다 쓰려면 어떤 tap 에이전트에도 없는 이름을 쓰십시오.

> **알 수 없는 일반 역할 이름은 거부합니다.** 사용자가 준 이름은 `developer` 같은 tap 에이전트 이름이 아닌 한 세션 설정이나 `/role` 전환 전에 검증합니다(같은 이름의 로컬 역할이 우선). 어느 tap에도 없는 `:` 태그는 그 네임스페이스의 변형을 나열하거나 설치한 tap에 없다고 알리는 오류로 실패합니다. 로컬 역할 이름은 정확히 쓰십시오.

## 문제 해결

**왜 도구가 없나요?** 서버가 등록되고, 참조되거나 자동 바인드되고, 허용 목록과 일치하는지 확인하십시오. 그런 다음 연결
상태와 스키마를 확인합니다.

```text
/mcp health
/mcp full
```

**`server_refs`가 비었는데 왜 도구가 있나요?** auto-bind, 대화형 `schedule`/`monitor` 추가, 자동 기능, 프로젝트 로컬
도구를 확인하십시오. 빈 명시적 허가가 런타임 전체를 나타내지는 않습니다.

**역할을 편집했더니 왜 이전 설정이 사라지나요?** 여러 설정 파일이 같은 이름의 역할을 정의하면 마지막 항목이 앞의
것을 통째로 대체합니다. 필수 필드를 반복하십시오. tap 매니페스트는 반대로, 같은 이름의 역할이나 MCP 서버가 설정에 이미 있으면 그것을 유지합니다. 편집 후
검증합니다.

```bash
octomind config --validate
```

## 함께 보기

- [설정](03-configuration.ko.md)
- [AI 제공업체](04-providers.ko.md)
- [세션](05-sessions.ko.md)
- [MCP 도구](07-mcp-tools.ko.md)
- [Tap 시스템](../integration/04-tap-system.ko.md)
