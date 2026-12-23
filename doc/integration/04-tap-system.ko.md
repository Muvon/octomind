# Tap 시스템: 재사용 가능한 AI 에이전트 공유와 설치

공유 가능한 에이전트 패키지 시스템인 tap으로 재사용 가능한 Octomind 에이전트, 스킬, 기능, 워크플로, 플러그인을
설치하고 작성합니다. 이 가이드는 tap 관리, 매니페스트 설정, tap을 개발할 때 필요한 캐시 동작을 다룹니다.

## Tap 관리

### Tap 목록

```bash
octomind tap
```

### Tap 추가

```bash
# From GitHub
octomind tap myorg/my-agents

# From local directory (symlink)
octomind tap myorg/my-agents ./octomind-my-agents
```

로컬 디렉터리는 이미 있어야 합니다. 심볼릭 링크 대상이 올바르게 해석되도록 `./`나 절대 경로를 사용하십시오.

### Tap 제거

```bash
octomind untap myorg/my-agents
```

로컬 tap을 제거하면 등록과 심볼릭 링크를 삭제하고 소스 디렉터리는 보존합니다. GitHub tap을 제거하면 클론은 디스크에
남습니다. 어느 작업도 별도의 에이전트 매니페스트 캐시를 지우지 않습니다.

### 새 Tap 만들기

```bash
octomind tap init myorg/my-agents --agent my-agents
```

기본 tap의 스캐폴드(로컬에 내려받은 내장 tap의 `scaffolds/tap/`)로 바로 쓸 수 있는 tap을 만듭니다.
명령 하나로:

1. 파일 경로와 내용의 `__TOKEN__` 자리표시자(시작 에이전트 이름인 `__AGENT_NAME__` 등)를 치환해 스캐폴드를
  `./octomind-my-agents/`에 렌더링합니다(`--dir`로 변경). 토큰이 하나라도 해석되지 않으면 렌더링이 실패하며, 비어
  있지 않은 대상은 거부합니다.

2. `scaffold.toml`의 `[post_create] validate`에 설정한 선택적 명령을 `sh -c`로 실행합니다.
3. Git 저장소를 초기화합니다.
4. 디렉터리를 로컬 tap으로 등록합니다.

`--agent`는 시작 에이전트의 이름이며 기본값은 저장소 이름입니다. 이름은 영문 소문자, 숫자, 하이픈이고 글자로
시작하므로 `:`가 없습니다. 시작 에이전트는 `agents/<name>/default.toml`에 쓰며 태그는 `<name>`입니다.
그 이름으로 시작합니다.

```bash
octomind run my-agents
```

출력 디렉터리와 시작 에이전트를 함께 고르려면:

```bash
octomind tap init myorg/review-tools --dir ./review-tools --agent review-tools
```

게시할 때는 자신의 GitHub 계정 아래 tap ID를 사용하십시오. 원격 설치는 `octomind-<repo>`라는 저장소를 기대합니다.
`myorg/my-agents`라면 `myorg/octomind-my-agents`입니다.

### 내장 Tap

기본 tap `muvon/tap`은 항상 **우선순위가 가장 낮은 대체**로 존재합니다. 처음 사용할 때 자동으로 클론하며,
추가(`tap muvon/tap`은 거부)하거나 제거(`untap muvon/tap`은 거부)할 수 없습니다.

설정의 `[registry]` 섹션이 이름과 서비스할 리비전을 지정합니다.

```toml
# In config.toml
[registry]
tap = "muvon/tap"   # built-in tap, in user/repo form
ref = "<branch|tag|commit>"   # revision of the built-in tap to serve
```

두 키 모두 설정에서 옵니다. Octomind에는 내장 대체값이 없습니다. 설정 업그레이드가 템플릿에서 써 넣습니다.
`octomind tap`으로 추가한 tap은 기본 브랜치를 따릅니다.

## Tap 우선순위

캐시되지 않은 매니페스트 조회의 우선순위:

1. 사용자가 추가한 tap(추가한 순서)
2. 내장 기본 tap(`muvon/tap`)

둘 이상의 tap이 같은 에이전트 이름을 제공하면 **먼저 나열된 tap이 우선**하며 debug 수준 로그 한 줄을
남깁니다(`'…' found in multiple taps — using first match`). 스킬도 먼저 찾은 것이 우선입니다. 매니페스트의 단순
기능 참조는 에이전트 자신의 tap을 먼저 시도하며, 고정 참조와 제공업체 재정의는 아래 설명처럼 기능 조회를 더 제한합니다.

## Tap 구성

tap은 다음을 담은 Git 저장소(또는 로컬 디렉터리)입니다.

```text
agents/
  namespace/
    default.toml         # Base agent (tag = namespace)
    variant.toml         # Variant (tag = namespace:variant)
    skills/
      skill-name/
        SKILL.md         # Owned skill, applies to the whole namespace
        scripts/         # Executable scripts
        references/      # Documentation files
        assets/          # Static files
deps/
  org/
    tool.sh              # Dependency install script (idempotent)
capabilities/
  capability-name/
    config.toml          # REQUIRED: triggers = [...] (drives auto-activation); optional domains = [...]
    default.toml         # Provider wiring (deps / server_refs / allowed_tools / mcp.servers)
    local.toml           # Alternate provider, selected via [capabilities] override
workflows/
  review.toml            # Public external workflow definition
plugins/
  plugin-name/           # Agent Plugin package discovered from the tap
```

`agents/` 아래의 각 디렉터리는 **네임스페이스**입니다. 그 `default.toml`은 태그가 `<namespace>`인 네임스페이스의
**기본 에이전트**입니다. 다른 모든 `<variant>.toml`은 태그가 `<namespace>:<variant>`인 **변형**입니다. 태그
`<namespace>:default`는 기본 에이전트이며 표준 형식은 `<namespace>`입니다. 네임스페이스에는 `default.toml` 없이
변형만 있을 수 있습니다. `agents/<namespace>/skills/` 아래 스킬은 그 네임스페이스에 속합니다. [스킬](#skills)을
참고하십시오.

> tap을 다룰 때는 서로 다른 두 파일이 관련됩니다. **디스크의 tap 저장소**(위 트리: `agents/`,
> `deps/`, `capabilities/`, `workflows/`, `plugins/`)와 **자신의 `config.toml`**(`[taps]`,
> `[capabilities]`, `[registry]`가 있는 곳)입니다. 아래의 각 TOML 조각에는 어느 파일에 속하는지 적혀 있습니다.

## 에이전트 매니페스트

에이전트 매니페스트는 `agents/<namespace>/default.toml`(기본 에이전트)과
`agents/<namespace>/<variant>.toml`(변형)의 TOML 파일입니다. 네임스페이스와 변형 이름은 각각 영문 소문자, 숫자,
하이픈이며 글자로 시작합니다. `agents/<namespace>/` 아래의 심볼릭 링크는 에이전트로 나열하지 않지만, 같은
디렉터리의 매니페스트를 단순 파일 이름으로 가리키는 링크(`chief.toml -> default.toml`)는 **별칭**입니다. tap은 이
방식으로 이전 에이전트 이름을 계속 쓰게 합니다. 그러면 `<namespace>:chief`가 링크 뒤의 에이전트를 시작하고, 이전
이름으로 저장한 세션은 그 에이전트로 재개되며, info 수준 로그에 `` `<tag>` is an alias of `<target>`; using `<target>` ``이
남습니다. 태그 완성과 에이전트 목록은 별칭을 제외합니다. 디렉터리 밖을 가리키는 링크는 별칭이 아니며, 같은 이름의 실제
매니페스트는 독립된 에이전트이고 절대 리디렉션하지 않습니다. `agents/` 바로 아래의 `agents/<name>.toml` 파일은
있어야 할 경로 `agents/<name>/default.toml`을 알려 주는 오류입니다. 변형은 완전한 자체 매니페스트이며 기본
에이전트에서 아무것도 상속하지 않습니다. 검색을 위해 `# Title:`과 `# Description:` 헤더 주석이 필요하며, 이는
`tap` 도구의 에이전트 매칭(임베딩 코퍼스)에 쓰입니다. `octomind run` 셸 자동 완성은 이를 **쓰지 않고** 파일 이름에서만
태그를 도출합니다.

```toml
# agents/developer/default.toml
# Agent: developer
# Title: Developer
# Description: Review source code and explain implementation choices.

[[roles]]
name = "developer"
system = "Review source code and explain implementation choices. Working directory: {{CWD}}."
welcome = ""

[roles.mcp]
server_refs = ["core", "runtime", "orchestration"]
allowed_tools = ["core:*", "runtime:*", "orchestration:*"]
```

역할의 `name`은 **항상 태그에서 강제 주입**합니다. 에이전트 이름을 첫 `[[roles]]` 항목의 `name`에 써 넣어 거기에
선언한 값을 덮어씁니다. 가독성을 위해 `name`을 선언하되 파일 이름 태그가 기준이라고 여기십시오. 매니페스트에는 역할,
명령, MCP 서버 등 모든 설정 섹션을 넣을 수 있습니다.

`octomind run <tag>`는 그 에이전트를 시작합니다. `octomind run developer`는 `agents/developer/default.toml`을,
`octomind run acme:reviewer`는 비공개 tap의 `agents/acme/reviewer.toml`을 시작합니다. 알 수 없는 변형은 네임스페이스의
에이전트를 나열하는 오류입니다. 에이전트의 전문 분야는 스킬이고 변형은 예외입니다. [스킬 또는 변형](#skill-or-variant)을
참고하십시오.

역할이 설정을 관리할 도구(`mcp` / `skill` / `capability`)가 필요하면 `server_refs`에 `"runtime"`을 넣으십시오.
`tap`, `schedule`, `monitor`에는 `"orchestration"`을 넣으십시오. 계획은 도구가 아니라 플러그인이 수행하며,
`core`는 압축 어텐션이나 거버넌스를 켠 경우의 조건부 `recall`에만 필요합니다.

## 스킬 또는 변형

에이전트는 한 작업 분야 전체를 다루며 일을 직접 합니다. 분야 안의 전문 분야(절차, 형식, 관할, 플랫폼)는 에이전트
네임스페이스의 스킬입니다. 이것이 기본이며 커뮤니티 tap `muvon/tap`이 이렇게 만들어져 있습니다. 기본 에이전트 34개,
네임스페이스 소유 스킬 수백 개, 변형은 없습니다.

변형(`<namespace>:<variant>`)은 예외입니다. 비공개 tap용이며 스킬로는 일을 할 수 없을 때만 씁니다.
다음 순서로 물어 고르십시오.

1. 에이전트에 절차, 형식, 관할, 플랫폼을 위한 추가 지시가 필요한가? 스킬을 작성하십시오.
2. 기본 에이전트 외에 추가 도구가 필요한가? frontmatter의 `capabilities:`로 도구를 가져오는 스킬을 작성하십시오.
3. 자체 시스템 프롬프트와 정체성, 자체 기능 집합(더 적거나 다른 도구), 자체 모델, 자체 안전 규칙이 필요한가?
   변형을 작성하십시오.

변형은 완전한 자체 매니페스트이므로 기본 에이전트에서 반복한 것은 모두 직접 맞춰 유지해야 합니다.

## 스킬

각 tap 스킬은 `agents/<namespace>/skills/<skill>/SKILL.md`에 있습니다. 소유 네임스페이스는 이 경로에서 정해지며
기본 에이전트와 모든 변형을 포함합니다. Octomind는 레거시 최상위 tap `skills/` 디렉터리와 tap 스킬 frontmatter의
`domains:`를 무시합니다. 레거시 스킬은 각각 소유 네임스페이스 아래로 옮기고 그 필드를 제거하십시오. 별도의 기능
`domains` 게이트는 그대로입니다.

규칙, 워크플로 단계, `OCTOMIND_SKILLS`, 단순 이름 로드는 tap 스킬을 소유 네임스페이스에서만 활성화할 수 있습니다.
수동 목록에는 설치한 모든 tap 네임스페이스가 포함됩니다. `/skill <namespace>/<name>`이나 같은 참조의 `skill` 도구로
기능이나 검증기를 활성화하지 않고 다른 네임스페이스의 지시를 빌려 오십시오.
그 도구가 필요한 작업에는 해당 전문가를 실행하거나 위임하십시오. [스킬](../usage/15-skills.ko.md)을 참고하십시오.

스킬은 **tap 전용이 아닙니다**. tap, `<workdir>/.agents/skills/`, `~/.agents/skills/` 순서로 해석합니다(먼저 찾은 것
우선, 이름으로 중복 제거). 그다음 Agent Plugin 스킬을 찾고, Besydr 같은 플러그인이 생성한 스킬이 뒤따릅니다. 뒤의
출처는 이름으로 이미 찾은 직접 작성한 스킬을 가릴 수 없습니다. tap 소유 규칙은 이 출처를 바꾸지 않습니다.
[MCP를 통한 스킬](../usage/07-mcp-tools.ko.md#skill--skill-management-from-taps)은 별개의 메커니즘입니다. `skill` 도구가
tap 디렉터리가 아니라 연결된 서버에서 로드합니다.

스킬은 frontmatter에 `capabilities: [...]`를 선언할 수 있습니다. 전체 활성화는 해당 서버를 로드하며, 네임스페이스를
넘는 수동 로드는 하지 않습니다. 스킬을 잊으면 보유한 서버 참조를 해제합니다. 이전에 주입한 콘텐츠는 다음 압축에서
정리됩니다.

### 스킬 구조

```text
agents/developer/skills/code-review/
  SKILL.md              # Instructions (injected into context)
  validate              # Optional: validation script
  scripts/
    lint.sh             # Executable scripts
    test.sh
  references/
    style-guide.md      # Documentation for AI to read
    patterns.md
  assets/
    config.json         # Static files
```

### 세션에서 스킬 사용

MCP `skill` 호출은 다음 JSON 인수를 사용합니다. 먼저 스킬을 나열한 뒤 설치된 정확한 이름(여기서는 `code-review`)을
사용합니다.

```json
{"action":"list"}
```

```json
{"action":"use","name":"code-review"}
```

```json
{"action":"forget","name":"code-review"}
```

작성 방법과 완전한 `SKILL.md` 예제는 [스킬](../usage/15-skills.ko.md)을 참고하십시오.

활성화하면 스킬 지시와 스크립트·참고 자료·에셋의 리소스 카탈로그가 컨텍스트에 주입됩니다. 리소스 경로는 절대
경로입니다.

## 매니페스트 자리표시자

INPUT과 ENV 자리표시자는 [해석 파이프라인](#from-the-cli) 중, 의존성 스크립트와 MCP 초기화 전에 해석합니다. CWD는
나중에 프롬프트를 렌더링할 때 해석합니다. 치환하지 않을 리터럴은 중괄호를 두 번 써서
이스케이프하십시오(`{{{{INPUT:KEY}}}}`).

- **`{{INPUT:KEY}}`** — 영속 값 저장소. 사용자에게 **한 번** 묻고 데이터 루트의 `inputs.toml`에 저장해 이후 모든
  실행에서 재사용합니다. 한 번만 입력하고 싶은 자격 증명/ID에 사용하십시오. (비대화형 해석 범위는 값이 없으면
  실패합니다. 세션 프로세스 안에서 서비스되는 tap 실행은 이 범위이고, 단독으로 시작한 `octomind acp` 프로세스는
  아닙니다. 무인 실행 전에 값을 채워 두십시오.)

- **`{{ENV:KEY}}`** — 환경 변수. `KEY`가 설정되어 있으면(빈 문자열 포함) 그대로 사용합니다. 아니면 사용자에게 묻고
  값을 현재 디렉터리의 `./.env`에 덧붙이며(다음 실행에서 자동 로드) 현재 프로세스에도 설정합니다.

- **`{{CWD}}`** — 런타임의 현재 작업 디렉터리(역할 `system` 프롬프트 안 등 프롬프트 자리표시자 계층이 해석).

에이전트가 `tap(action="run", prompt=…)`를 호출하면, 런타임은 그 호출자가 도달할 수 있는 에이전트 중에서 대상
에이전트를 고릅니다.

- `orchestration` 기능이 있는 기본 에이전트는 헤더 없이 자기 네임스페이스의 변형에 도달합니다.
- 기본 에이전트의 `# Uses:` 헤더는 에이전트를 추가합니다. 쉼표로 구분한 목록이며 항목은 `<namespace>`,
  `<namespace>:<variant>`, 또는 변형을 포함한 다른 모든 에이전트를 뜻하는 `*`입니다. 이 헤더가 있는 에이전트는
  `orchestration` 기능을 선언합니다. 빈 항목, 에이전트 자신의 이름, 존재하지 않는 에이전트는 에이전트를 로드할 때
  오류입니다.
- 변형은 `# Uses:` 헤더가 없으며(런타임이 읽지 않음) 자신의 사본에만 도달합니다.
- 로컬 설정의 역할처럼 tap 에이전트가 아닌 호출자는 설치된 모든 에이전트에 도달합니다.

```toml
# agents/assistant/default.toml
# Uses: *
```

커뮤니티 tap에서 `# Uses: *`를 가진 에이전트는 `assistant`뿐입니다. `orchestration`이 있는 다른 에이전트는 자기
업무의 일부를 맡는 에이전트를 나열합니다. tap 체크아웃에서 `grep -H '^# Uses:' agents/*/default.toml`을 실행하면
현재 인계를 볼 수 있습니다. 다른 에이전트에 도달하지 못하는 에이전트도 `tap`으로 자신의 사본을 시작할 수
있습니다([세션 안에서](#from-within-a-session--the-tap-orchestration-tool) 참고).

예를 들어 매니페스트에서 저장한 프로젝트 라벨과 환경 변수의 서비스 URL을 사용합니다.

```toml
# agents/service/default.toml
# Title: Service Reviewer
# Description: Review the service identified by your configured project label and URL.
[[roles]]
name = "service"
system = "Project {{INPUT:PROJECT_LABEL}} at {{ENV:SERVICE_URL}}. Working directory: {{CWD}}."
welcome = ""
```

`PROJECT_LABEL`에 답하도록 한 번 대화형으로 실행하십시오. 기존 `.env`는 CLI 시작 시 로드되어 프로세스 환경 값을
덮어쓰므로, 그 `SERVICE_URL`을 의도한 값과 일치시키십시오.

```bash
SERVICE_URL=http://127.0.0.1:9000 octomind run service
```

## 의존성(`[deps]`)

에이전트 매니페스트(와 기능 제공업체 파일)는 외부 도구 의존성을 `[deps] require`에 선언합니다.

```toml
# In an agent manifest or capability provider .toml (in the tap repo)
[deps]
require = ["local/git"]
```

각 항목은 `<tap_root>/deps/<org>/<tool>.sh` 스크립트에 대응하는 `org/tool` 문자열입니다(예: `local/git`은
`deps/local/git.sh`). 평면 이름은 문법상 거부하지 않으며 `deps/<name>.sh`로 직접 해석하므로 그 파일이 있을 때만
작동합니다. 스크립트는:

- 첫 실행뿐 아니라 에이전트 태그를 **해석할 때마다** `bash`로 순서대로 실행합니다. 따라서 **멱등**이어야 합니다.
  도구가 이미 설치되어 있으면 즉시 `0`으로 종료하고, 중단하려면 0이 아닌 값을 냅니다.
- `{{INPUT}}`/`{{ENV}}` 자리표시자 해석 **후**, MCP 초기화 **전**에 실행합니다.
- 실행 계약: stdin은 null, stdout은 억제(Octomind용 예약), stderr는 캡처해 실패 시 오류 메시지에 보고합니다. 종료
  `0`은 정상, 0이 아니면 오류로 중단합니다.

`deps/local/git.sh`의 의존성 확인 스크립트는 전제 조건이 없을 때 명확하게 실패할 수 있습니다.

```bash
#!/bin/bash
if command -v git >/dev/null 2>&1; then
  exit 0
fi
printf '%s\n' 'Install Git and rerun the agent.' >&2
exit 1
```

## 기능(capability)

런타임에서 검색 가능한 기능에는 메타데이터와 하나 이상의 제공업체 파일이 필요합니다.

```text
capabilities/
  git-tools/
    config.toml      # REQUIRED: triggers = [...]; optional domains = [...]
    default.toml     # default provider wiring
    local.toml       # alternate provider
```

`config.toml`은 모든 제공업체 파일이 공유하는 메타데이터를 담습니다.

| 키 | 요구 사항 | 동작 |
|-----|-------------|----------|
| `triggers` | 비어 있지 않은 배열 | 의미 기반 자동 활성화에 쓰는 구절. 런타임 로드는 없거나 빈 triggers를 거부합니다. |
| `domains` | 선택적 네임스페이스 배열. 비어 있으면 범용 | 런타임 활성화는 실행 중인 에이전트의 네임스페이스가 나열되어야 합니다. 예: `developer`와 `developer:acme`에 대한 `developer`. |

도메인 게이트는 런타임 자동 활성화, `capability list`/`discover`/`enable`, `OCTOMIND_CAPABILITIES`에 적용합니다.
에이전트 매니페스트의 정적 `capabilities = [...]` 확장은 제공업체 연결 설정을 직접 읽으며 이 메타데이터 게이트를 적용하지
않습니다. 각 제공업체 파일은 `[deps]`, `[roles.mcp]` 참조와 도구 필터, 선택적 `[[mcp.servers]]` 정의를 담습니다.

`capabilities/git-tools/config.toml`:

```toml
triggers = ["inspect git history", "check repository changes"]
domains = ["developer"]
```

앞에서 만든 `octomind-my-agents` tap에 기능 파일을 저장하고, 의존성 예제의 `deps/local/git.sh` 스크립트를
유지하십시오. 이 메타데이터 키는 최상위 Octomind 설정이 아니라 레지스트리가 파싱합니다. 기본 제공업체를 만듭니다.

```toml
# capabilities/git-tools/default.toml
[deps]
require = ["local/git"]
```

이것은 의존성만 있는 기능입니다. 활성화하면 Git 설치를 확인하고 추가 MCP 도구는 노출하지 않습니다.
제공업체는 정적 매니페스트 확장을 위해 기존에 설정한 서버를 연결할 수도 있습니다.

```toml
# capabilities/runtime-control/default.toml
[roles.mcp]
server_refs = ["runtime"]
allowed_tools = ["runtime:*"]
```

여기의 `[roles.mcp]`는 역할 선언이 아니라 매니페스트 확장이 소비하는 제공업체 조각입니다. 에이전트 매니페스트에는
명시적 `name`이 있는 `[[roles]]`를 유지하십시오. 런타임 기능 활성화에는 구체적인 `[[mcp.servers]]` 연결 설정이나 설치할
의존성이 필요하며, 참조만 있는 조각은 정적 매니페스트 확장용입니다.

### 기능 참조

기능 참조(에이전트 매니페스트의 `capabilities = [...]`, 스킬 frontmatter의 `capabilities: [...]`,
`capability(action="enable", name="git-tools")`, `OCTOMIND_CAPABILITIES`)는 같은 세 가지 형식을 받습니다.

- `git-tools` — tap을 순서대로 검색하며 처음 찾은 것 우선(에이전트 매니페스트는 자신의 tap을 먼저 시도).
- `octomind/git-tools` — 내장 기준 tap만 봅니다. 그 기능을 제공하지 않으면 실패합니다.
- `myorg/git-tools` — 소유자가 `myorg`인 첫 번째 연결 tap에 고정.

타사 tap이 기준 기능과 같은 이름의 기능을 제공하면 고정이 중요합니다. 단순 참조는 먼저 나열된 tap으로 해석합니다. 고정한
기능의 `[deps]` 스크립트는 참조하는 에이전트가 아니라 자신의 tap에서 실행합니다. 제공업체 재정의(아래)와 활성 기능
레지스트리는 단순 이름이 키이므로, 로드된 뒤에는 `myorg/git-tools`와 `git-tools`는 같은 기능입니다.

예를 들어 로컬 tap의 이전 `agents/developer/default.toml`을 이 매니페스트로 바꿉니다. 기능 참조는 테이블 헤더보다
앞의 최상위에 두십시오.

```toml
# agents/developer/default.toml
# Title: Developer
# Description: Review source code after checking that Git is installed.
capabilities = ["myorg/git-tools"]

[[roles]]
name = "developer"
system = "Review source code and explain your findings."
welcome = ""
```

런타임 활성화에서는 먼저 사용 가능한 기능을 나열하고 정확한 이름을 고릅니다.

```json
{"action":"list"}
```

```json
{"action":"enable","name":"myorg/git-tools"}
```

developer 도메인 역할에서 시작 시 요청하려면:

```bash
OCTOMIND_CAPABILITIES=myorg/git-tools octomind run developer
```

### 제공업체 재정의

다른 제공업체를 고르려면 먼저 그 파일을 만드십시오. 이 예제는 같은 의존성 확인을 사용합니다.

```toml
# capabilities/git-tools/local.toml
[deps]
require = ["local/git"]
```

그런 다음 `config/config.toml`에서 그 제공업체를 선택합니다.

```toml
# In config.toml
[capabilities]
git-tools = "local"
```

이는 tap 안의 `capabilities/git-tools/local.toml`을 선택합니다. 재정의가 없으면 파일 이름은 `default.toml`입니다.

## 모델 재정의

설정에서 특정 tap 에이전트의 선호 모델을 지정합니다.

```toml
# In config.toml
[taps]
"my-agents" = "octohub:auto"
```

키는 태그나 네임스페이스입니다. `"acme:reviewer"`는 그 변형에, `"acme"`는 기본 에이전트와 자체 키가 없는 모든 변형에
적용하며, 정확한 태그가 네임스페이스보다 우선합니다. 에이전트 별칭으로 쓴 키는 정확한 태그 다음, 네임스페이스 앞에
적용합니다.

이는 `octomind run my-agents`의 메인 모델 이름만 바꿉니다. 다른 매개변수는 역할이 재정의하지 않으면 `[model]`에서
상속합니다. 명시적 런타임 필드가 우선이고, 그다음 매니페스트 역할 프로필, tap 이름 매핑, `[model]` 순서입니다.

## Tap 에이전트 사용

### CLI에서

이름으로 tap 에이전트를 실행합니다.

```bash
octomind run my-agents
```

위에서 만든 시작 에이전트를 사용합니다. 컴퓨터에 설치된 태그는 다음으로 확인합니다.

```bash
octomind complete run
```

인수 없는 `octomind run`은 설정의 `default`인 `assistant`를 시작합니다. 설정에 tap 에이전트와 같은 이름의 역할이
있으면 그 역할이 tap 에이전트보다 우선합니다. `octomind acp`와 `/role` 명령도 같습니다. `tap(action="run")`의
`role` 매개변수는 설치되었거나 세션 비공개인 tap 역할을 선택하며 로컬 설정 역할은 선택하지 않습니다. 어느 tap에도 없는
`:` 태그는 오류입니다. 네임스페이스의 에이전트를 나열하거나 설치된 tap에 없다고 알립니다.

세션 비공개 전문가를 정의하려면 `tap(action="create")`를 호출한 뒤 반환된 역할 태그를 실행합니다. 전문가는 명시적으로
허용하지 않는 한 도구가 없습니다. `tap(action="persist")`는 승인 프롬프트 없이 개인 tap에 저장하고,
`tap(action="unpersist")`는 삭제합니다. [위임 예제](../use-cases/05-multi-agent-delegation.ko.md)를 참고하십시오.

에이전트를 읽기 전용 세션으로 시작하려면(가드레일 훅 같은 사용자 설정 스크립트는 계속 실행, `/run`과 `/workflow`는
거부) `--readonly`를 추가하십시오. [읽기 전용 세션](../usage/05-sessions.ko.md#read-only-sessions)을 참고하십시오.

이름이 tap 에이전트로 해석되면 Octomind는 전체 해석 파이프라인을 실행합니다.

1. tap에서 일치하는 에이전트 매니페스트를 **가져옵니다**(먼저 찾은 것 우선, 로컬 캐시. [매니페스트
  캐싱](#manifest-caching) 참고)

2. **기능 확장** — 매니페스트에 선언한 `capabilities = [...]`를 해석해 병합합니다([기능
  참조](#referencing-capabilities) 참고). 연결 설정이 되지 않았거나 빈 `{{ENV:KEY}}`를 참조하는 기능은 의존성·서버와
  함께 건너뜁니다. 자동 활성화에 적용하는 것과 같은 게이트이므로, 에이전트는 키를 묻는 대신 그 도구 없이 시작합니다.

3. **자리표시자 해석** — `{{INPUT:KEY}}`(한 번 묻고 캐시)와 `{{ENV:KEY}}`(명시적 빈 문자열을 포함한 환경 값, 또는
  `.env` 프롬프트 대체)를 치환합니다([매니페스트 자리표시자](#manifest-placeholders) 참고)

4. **의존성 스크립트 실행** — `[deps] require = [...]` 스크립트를 MCP 초기화 전에 실행합니다([의존성](#dependencies-deps)
  참고)

5. 태그를 역할 이름으로 **주입**합니다(에이전트 이름이 역할의 `name`이 됨)
6. 매니페스트를 설정에 **병합**하고 세션을 시작합니다

매니페스트에 빠진 값이 필요하면 세션 시작 전에 stderr로 물을 수 있습니다. ACP 에이전트와 tap 실행을 자동화하기 전에
자격 증명을 제공하십시오. 대화형 자격 증명 입력에 그들의 stdin을 쓸 수 있으리라 기대하지 마십시오.

### 세션 안에서 — `tap` 오케스트레이션 도구

실행 중인 세션에서 모델은 `orchestration` 내장 서버의 `tap` 도구로 다른 에이전트에 작업을 넘길 수 있습니다.
런타임이 프롬프트를 에이전트에 매칭합니다. 모델은 `role`(에이전트 이름)로 지정할 수도 있습니다. 에이전트는 이 방식으로
자신의 사본을 시작할 수 있고(`role`을 자신의 이름으로, 또는 다른 에이전트에 도달하지 못할 때 `role` 생략),
`readonly: true`는 읽기 전용 사본을 시작합니다.

시작된 에이전트는 다른 에이전트에게 보고한다는 것을 압니다. octomind가 시스템 프롬프트에 `<delegated_run>` 섹션을
추가하기 때문입니다. 실행 중에 답할 사람이 없으므로 묻지 않고, 브리프를 가장 합리적으로 해석해 끝내고 가정을
밝힙니다. 사용자의 명시적 승인이 필요한 단계(삭제, 배포, 전송, 게시, 결제)는 브리프가 그 정확한 단계를 지정하지 않으면
실행하지 않고 마지막 메시지에 보고합니다. 마지막 메시지는 결과로 시작합니다. 따라서 브리프에는 작업, 근거, 수용 확인만
담으면 되고 "묻지 마"나 "전체 결과를 반환해" 같은 줄은 필요 없습니다. 워크플로 단계를 포함한 파이프·JSONL 실행도
`<autonomy>` 섹션에서 같은 규칙을 받습니다.

다음은 별도 MCP 호출의 JSON 인수 객체입니다.

```json
{"action": "run", "prompt": "Summarize the project instructions", "workdir": "/tmp"}
```

```json
{"action": "list"}
```

아래의 예시 ID 대신 `run`이 반환한 실제 `id`를 사용하십시오.

```json
{"action": "stop", "session": "tap-my-agents-red-door"}
```

실행이 중지되거나 끝난 뒤 같은 부모 세션 안에서 재개합니다.

```json
{"action": "run", "session": "tap-my-agents-red-door", "prompt": "Summarize your conclusions"}
```

`model`은 선택 사항이며 역할을 바꾸지 않고 자식 모델을 재정의합니다. 생략하면 새 실행은 설정한 모델을, 재개한 실행은
저장된 모델을 유지합니다.

`effort`는 선택 사항이며 자식의 추론 effort(`none`, `low`, `medium`, `high`, `xhigh`, `max`)를 재정의합니다.
생략하면 새 실행은 역할의 설정 수준을, 재개한 실행은 시작할 때의 수준을 유지합니다.

`workdir`의 기본값은 부모 세션의 디렉터리입니다. 재개는 원래 역할과 workdir을 재사용하며 이미 실행 중인 작업은
거부합니다. 작업은 부모 세션에서 추적하므로 `list`는 설치된 역할 카탈로그가 아니라 실행 목록입니다.

현재 세션에서 의도에 맞는 기능을 활성화하려면 추가 `capability` 액션을 사용합니다.

```json
{"action": "capability", "prompt": "Search the codebase for authentication handlers"}
```

각 `run`은 `tap-<role-with-dashes>-<word>-<word>` 형식의 실행 ID를 반환합니다(예: `my-agents`는
`tap-my-agents-red-door`). 두 실행은 같은 단어 쌍을 받지 않으며 이웃한 실행은 어느 단어도 공유하지 않습니다. 그 ID로
실행을 `stop`하거나 재개하십시오(이후 `run`의 `session`으로 다시 전달).

`role` 없이 `run`은 [브리프를 매칭](../usage/07-mcp-tools.ko.md#agent-matching)하는데, 먼저 도달 가능한 에이전트 헤더와,
그다음 카탈로그 전체의 헤더와 소유 스킬 메타데이터의 혼합과 비교합니다. 도달 가능한 에이전트만 이길 수 있습니다. 플러그인의
판단은 점수기를 뒤집을 수 없습니다. 두 단계 모두 일치하지 않으면 `run`은 아무것도 시작하지 않고
`No agent was matched to this task.`로 시작하는 오류를 가장 가까운 도달 가능 헤더와 함께 반환합니다. 명시한 도달 가능
`role`은 매칭을 건너뜁니다. 매칭에는 로컬 임베딩 모델이 필요합니다. 실행은 항상 백그라운드에서 하며, 답은 다음 턴의
사용자 메시지로 도착합니다. 전체 스키마는 [MCP 도구 —
`tap`](../usage/07-mcp-tools.ko.md#tap-tool-run-agents-from-taps)을 참고하십시오.

## 자주 묻는 질문

| 증상 | 확인할 것 |
|---------|---------------|
| GitHub 클론 실패 | tap `user/repo`는 `user/octomind-repo`에 대응합니다. 그 저장소와 Git 자격 증명을 확인하십시오. |
| 로컬 편집이 반영되지 않음 | 심볼릭 링크는 실시간이지만 신선한 매니페스트 캐시가 우선합니다. 태그의 캐시 파일을 확인하십시오. |
| 제거한 tap의 에이전트가 여전히 해석됨 | tap 제거는 캐시된 매니페스트를 삭제하지 않습니다. |
| 메타데이터 때문에 검색 실패 | 첫 TOML 테이블 앞에 비어 있지 않은 `# Title:`과 `# Description:` 헤더 주석을 추가하십시오. |
| 백그라운드 실행이 초기화 전에 대기 | ACP를 쓰기 전에 INPUT 값과 ENV 값을 대화형으로 미리 채우십시오. |
| 기능을 사용할 수 없음 | 선택한 제공업체 파일, 정확한 이름/접두어, 런타임 도메인 게이트를 확인하십시오. |
| 모델 재정의가 무시되는 듯함 | 역할의 명시적 모델 이름과 런타임 재정의가 `[taps]`보다 우선합니다. |

짧은 수명의 캐시 실험에는 `config/config.toml`에 다음을 사용합니다.

```toml
[registry]
cache_ttl_hours = 0
```

백그라운드 새로 고침 전에는 기존 파일을 여전히 반환합니다. 로컬에서 편집한 매니페스트 하나를 동기로 다시 읽게 하려면
해당 캐시 사본만 삭제하십시오.

```bash
# macOS/Linux default; set OCTOMIND_DATA_DIR here if you use another data root.
rm -f "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}"/agents/developer.*.toml
octomind run developer
```

## 저장 위치

아래의 모든 경로는 데이터 루트 기준입니다. `OCTOMIND_DATA_DIR`이 설정되어 있으면 그것, 아니면 macOS/Linux의
`~/.local/share/octomind`, Windows의 `%LOCALAPPDATA%/octomind`입니다. tap 등록은 `taps.toml`에 저장합니다.
`config/config.toml`의 `[taps]`는 레지스트리 출처 목록이 아니라 모델 재정의를 담습니다. tap은 `taps/`에 있습니다.
`user/repo`라는 tap은 `taps/<user>/octomind-<repo>/`에 있습니다. 첫 경로 세그먼트는 사용자 이름이고 모든 저장소
디렉터리에는 `octomind-` 접두어가 붙습니다.

```text
taps/
  myorg/
    octomind-my-agents/   # git clone or symlink (tap myorg/my-agents)
  muvon/
    octomind-tap/         # built-in default (muvon/tap)
```

GitHub tap은 `github.com/<user>/octomind-<repo>`(저장소 이름의 `octomind-` 접두어에 유의)에서 클론하며, 전체 tap
로드 중에 최대 15분마다, 그리고 새 octomind 버전의 첫 실행에서는 즉시 동기화합니다. 핫 패스 검색은 동기화 없이 로컬
tap 데이터를 사용합니다. 로컬 tap은 실시간 심볼릭 링크지만 에이전트 해석은 아래의 별도 매니페스트 캐시를 사용합니다. 기본
`muvon/tap`은 처음 사용할 때 자동 클론합니다.

GitHub tap의 클론은 읽기 전용 미러입니다. 동기화할 때마다 상류 기본 브랜치(내장 tap은 `[registry] ref`)로 재설정하며
로컬 편집, 로컬 커밋, 새 파일을 버립니다. 내장 tap 동기화가 실패하면 Octomind는 stderr에 한 줄(`Could not update tap
…; the previous checkout is still in use`)을 출력하고 다음 시작 때 다시 시도합니다. 에이전트를 커스터마이징하려면 로컬
tap을 사용하거나 tap 저장소에 푸시하십시오.

동기화는 백그라운드에서 실행합니다. 클론에 아직 없는 에이전트 이름은 그 실행이 시작한 동기화를 최대 30초 기다린 뒤 한 번
더 조회하므로, 마지막 동기화 이후 게시한 에이전트도 첫 시도에서 해석됩니다.

### 매니페스트 캐싱

가져온 에이전트 매니페스트는 tap 저장소와 별도로 다음 위치에 캐시합니다.

```text
agents/<tag>.<source>.toml
```

변형 태그의 `:`는 `_`로 쓰므로 `acme:reviewer`는 `agents/acme_reviewer.<source>.toml`로 캐시합니다. `<source>`는
매니페스트가 온 tap이며, 내장 tap의 경우 `[registry] ref`도 담고 영문자, 숫자, `-`, `.` 외의 문자는 `_`로 씁니다. 다른
tap이나 ref에서 캐시한 매니페스트는 다른 파일이므로, `[registry] tap`이나 `ref`를 바꿔도 이전 것을 제공하지 않습니다.

캐시 수명은 설정의 `[registry] cache_ttl_hours`(기본값 `24`)로 제어합니다.

```toml
# In config.toml
[registry]
cache_ttl_hours = 24
```

캐시된 매니페스트가 **신선하면** 바로 사용합니다. **오래됐지만 있으면** 캐시 사본을 즉시 반환하고 백그라운드에서
갱신하므로, 만료되고 백그라운드 갱신이 성공할 때까지 편집이 보이지 않을 수 있습니다. tap 우선순위를 바꾸거나 tap을
제거해도 이 태그 키 캐시는 무효화되지 않습니다. 캐시가 없으면 tap에서 동기로 가져와(먼저 찾은 것 우선) 캐시에 씁니다.

영속 저장한 `{{INPUT:KEY}}` 답은 데이터 루트의 `inputs.toml`에 캐시와 나란히 있습니다.

> `<name>@version` 태그는 받지만(`@version` 세그먼트를 파싱) 현재는 쓰지 않습니다. 버전 고정은 아직
> 적용되지 않습니다.

## 함께 보기

- [Tap 관리](../../src/agent/taps.rs), [스캐폴딩](../../src/agent/tap_scaffold.rs), [매니페스트
  해석](../../src/agent/resolver.rs).

- [레지스트리·기능 파싱](../../src/agent/registry.rs), [입력 치환](../../src/agent/inputs.rs),
  [의존성 스크립트](../../src/agent/deps.rs), [tap 도구](../../src/mcp/orchestration/tap.rs).

- [MCP 도구](../usage/07-mcp-tools.ko.md) — tap, runtime, agent 도구 인수.
- [스킬](../usage/15-skills.ko.md) — 스킬 작성과 활성화 규칙.
- [워크플로](../usage/09-workflows.ko.md) — tap 워크플로 파일과 CLI 실행.
- [설정 레퍼런스](../reference/03-config-reference.ko.md) — 역할과 모델 설정.
- [ACP 프로토콜](02-acp-protocol.ko.md) — 세션 프로세스 안 또는 자식 stdio로 실행하는 tap 실행이 사용하는 프로토콜.
