# 에이전트 스킬: 자동 활성화 스킬과 검증기

스킬로 재사용 지침과 지원 리소스를 Octomind 에이전트 세션에 로드하고, 활성화 규칙과 선택적 검증기를 씁니다. 스킬 사용법과
메타데이터 작성을 다룹니다.

## 시작하기

프로젝트 루트에서 프로젝트 스킬을 만든 뒤, 자동 활성화 풀에 포함되도록 새 세션을 시작합니다.

```bash
mkdir -p .agents/skills/project-review
cat > .agents/skills/project-review/SKILL.md <<'EOF'
---
name: project-review
description: Review project changes with explicit evidence and validation limits.
domains: developer
rules:
  - content(review)
---
Report each finding with its file path, the observed behavior, and the smallest correction.
Separate source inspection from checks you actually ran. Do not claim a test passed without its result.
EOF
octomind run developer
```

수동으로 활성화하거나 `Review the current changes and report concrete findings.` 같은 새 요청을 보내십시오.

```text
/skill
/skill project-review
```

`/skill project-review`를 다시 입력하면 꺼집니다. 이 프로젝트 스킬의 `domains:`와 `rules:`는 수동 활성화를 제한하지
않습니다. 다른 에이전트의 tap 스킬 지침을 로드하려면 한정 참조 `namespace/name`을 사용하십시오.

## 스킬의 작동 방식

스킬은 `SKILL.md` 파일(frontmatter 메타데이터 + 지침 본문)이 있는 디렉터리입니다. 활성화하면 지침 본문을 세션 컨텍스트에
주입해 AI에 도메인 지식을 줍니다.

> tap이 처음이십니까? 스킬은 주로 tap으로 배포합니다. tap 스킬을 사용할 수 있게 되기 전에 추가하는 방법(예: 로컬 tap을 `octomind tap myorg/my-skills ./my-skills`로 등록)은 [Tap 시스템](../integration/04-tap-system.ko.md)을 참고하십시오.

### 스킬 위치

단순 이름은 다음 순서로 검색하며 frontmatter `name` 기준으로 **먼저 온 것이 우선**합니다.

1. **Tap**(최우선) — 현재 세션 네임스페이스의 `<tap>/agents/<namespace>/skills/<name>/SKILL.md`
2. **프로젝트 공용 디렉터리** — `<workdir>/.agents/skills/<name>/SKILL.md`
3. **전역 공용 디렉터리** — `~/.agents/skills/<name>/SKILL.md`
4. **Agent plugin** — 검색한 플러그인 루트 아래 스킬(`plugins/<plugin>/skills/<name>/SKILL.md`)
5. **플러그인이 등록하는 스킬** — 예: Besydr 플러그인이 과거 세션에서 생성하는 스킬. 항상 최하위 우선순위

Octomind는 시작할 때 `~/.config/agents/skills/`에 아직 남아 있는 스킬을 `~/.agents/skills/`로 옮기며, 같은 이름이 이미 있는
스킬은 이전 폴더에 남기고 충돌을 로그합니다.

에이전트를 특화하려면 새 에이전트가 아니라 스킬을 추가하십시오. 변형은 예외입니다([스킬 또는 변형](../integration/04-tap-system.ko.md#스킬-또는-변형) 참고).
네임스페이스는 tap의 디렉터리 `agents/<namespace>/`입니다. 기본 에이전트의 태그는 `<namespace>`, 변형은
`<namespace>:<variant>`입니다. [Tap 시스템](../integration/04-tap-system.ko.md#tap-구성)을 참고하십시오. 수동 목록은 설치한
모든 에이전트 네임스페이스의 tap 스킬을 보여 줍니다. 현재 네임스페이스 스킬은 단순 이름, 다른 네임스페이스는
`namespace/name`을 사용하십시오. 네임스페이스 간 로드는 지침만 주입합니다. 스킬의 기능을 활성화하지 않고, 번들 리소스를
노출하지 않으며, 검증기를 실행하지 않습니다. 작업에 그 도구가 필요하면 소유자를 실행하거나 위임하십시오. 네임스페이스를
전환하면 네임스페이스 간 로드는 지워집니다. 레거시 최상위 `<tap>/skills/` 디렉터리는 검색하지 않으므로, 그 스킬을 소유자
네임스페이스 아래로 옮기고 `domains:`를 제거하십시오.

공용 디렉터리의 스킬 팩은 tap 없이 작동합니다. 플러그인 스킬은 나열과 수동/환경 로드를 지원하지만, 자동 활성화 풀은 현재
tap, 공용 디렉터리, 플러그인이 등록한 스킬만 검색합니다. [Skills over MCP](07-mcp-tools.ko.md#skill--tap의-스킬-관리)는
`skill` 도구가 별도로 검색하며 로드에 대화형 승인이 필요합니다. tap 네임스페이스 소유권은 로컬, 플러그인, MCP 스킬에
적용하지 않습니다.

## 설정

기본 제공 템플릿에는 다음 `[skills]` 섹션이 있습니다. `activation_advice`를 뺀 모든 필드가 필수입니다. 전체 설정을 부분
조각으로 바꾸지 말고 기존 섹션을 편집하십시오.

```toml
[skills]
auto_activation = true       # enable/disable auto-activation via declarative rules
activation_advice = true     # suggest relevant skills when none activated and the model can use the skill tool
auto_validation = false      # enable/disable auto-validation via validate scripts (default: false)
activation_timeout = 3       # reserved (rules are in-process, no timeout needed)
validation_timeout = 60      # seconds per script; 0 uses a one-hour timeout
max_retries = 3              # per-skill failure cap; 0 disables the cap
```

## 스킬 활성화

**1. 환경 변수** — 세션 시작 시 스킬 사전 로드:
```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

**2. 자동 활성화** — frontmatter의 선언적 `rules:`가 프로젝트와 메시지 컨텍스트를 매칭합니다(예: `Cargo.toml`이 있고
사용자가 Rust를 언급). tap 스킬은 소유자 디렉터리가 그 규칙을 네임스페이스로 한정합니다. 프로젝트나 전역 스킬이 자동 활성화
풀에 들어가려면 일치하는 `domains:` 항목이나 `"*"`가 필요합니다. 사용자 입력 자동 활성화는 이미 활성인 스킬을 건너뛰며,
런타임 기능 의도 경로도 스킬 규칙을 평가할 수 있습니다.

**3. 수동** — `/skill` 명령이나 `skill` MCP 도구:
```text
/skill project-review
```

AI용 `skill` MCP 도구의 수동 활성화 인수 객체:

```json
{"action":"use","name":"project-review"}
```

**4. 워크플로 단계** — `role = "developer"`인 단계에 `skills = ["spec-authoring"]`을 설정해 그 네임스페이스의 tap
스킬을 사전 로드합니다. 워크플로 단계는 다른 네임스페이스의 tap 스킬을 로드할 수 없습니다.

### 스킬 디렉터리 구조

```text
<name>/
  SKILL.md      # Required: metadata (frontmatter) + instructions (body)
  validate      # Optional: validation script (exit 0 = valid, stderr = error)
  scripts/      # Optional: executable scripts the skill references
  references/   # Optional: supplementary documentation
  assets/       # Optional: templates, config files, resources
```

스킬을 활성화하면 `scripts/`, `references/`, `assets/`의 바로 아래 파일(중첩 하위 제외)을 절대 경로와 함께 주입 스킬
블록에 덧붙인 `## Skill Resources` 섹션에 나열하므로, AI가 필요할 때 `shell`/`view`로 열 수 있습니다.

## SKILL.md 형식

### Frontmatter

이 예는 프로젝트나 전역 `.agents/skills/` 디렉터리의 스킬용입니다. tap 스킬은 `domains:`를 생략하십시오.

```yaml
---
name: project-rust
description: "Rust conventions, idiomatic patterns, and cargo tooling. Auto-activates in Rust projects."
license: Apache-2.0
compatibility: "Requires cargo and rustc."
domains: developer
allowed-tools: shell text_edit
rules:
  - file(Cargo.toml)
  - content(rust)
  - content(rust) file(Cargo.toml)
---
```

Octomind 파서는 정확히 다음 키를 읽습니다: `name`, `description`, `compatibility`, `license`, `allowed-tools`,
`capabilities`, `domains`, `rules`. 다른 키(AgentSkills 사양의 `title` 포함)는 조용히 무시하므로 추가해도 아무 일도
없습니다. **`name`과 `description`이 모두 있을 때만** 스킬을 로드하며, 하나라도 없으면 스킬 전체를 건너뜁니다.

| 필드 | 필수 | 설명 |
|-------|----------|-------------|
| `name` | 예 | 관례상 소문자 하이픈 이름. 스킬 식별자. 이름으로 활성화하려면 디렉터리 이름과 같아야 함(`use`/`forget`/자동 활성화는 `skills/<name>/`를 찾고 frontmatter `name` 일치를 확인). tap 스킬은 `/skill`과 `skill` 목록에 나오려면 일치해야 함. |
| `description` | 예 | 스킬이 하는 일과 쓰는 때. |
| `capabilities` | 아니요 | 스킬 활성화 시 자동 로드할 기능. 공백 구분 또는 `["git", "memory"]`. |
| `domains` | 아니요 | 프로젝트/전역 자동 활성화의 네임스페이스: `:<variant>` 없는 에이전트 태그. tap 스킬은 이 필드를 무시하며 소유자 디렉터리가 기준. |
| `allowed-tools` | 아니요 | 권한 부여가 아니라 기대 도구 이름(공백 구분). MCP `skill` list/use 결과는 없는 도구를 경고. 슬래시 명령 목록은 그 호환 경고를 표시하지 않음. |
| `license` | 아니요 | 라이선스 이름(예: `Apache-2.0`). |
| `compatibility` | 아니요 | 자유 텍스트 환경 요구 사항(MCP 스킬 목록에 표시). |
| `rules` | 아니요 | 선언적 활성화 규칙. 각 `- ` 줄은 OR 그룹, 줄 안의 공백 구분 검사는 AND. 비면 선언적 일치 없음. |

파서는 일반 YAML 로더가 아니라 작은 줄 단위 frontmatter 리더입니다. 메타데이터는 한 줄에 두고 `domains`와
`capabilities`는 공백 구분 값이나 인라인 배열을 쓰십시오. 값의 인라인 주석은 피하십시오. `domains:
developer # review`는 추가 도메인 토큰을 포함합니다. 알 수 없는 키는 무시하며, 이름/설명 길이와 명명 규칙은 검증하지
않습니다.

### 본문

frontmatter 뒤 본문은 위의 완전한 `project-review` 예처럼 지침입니다. 행동은 구체적으로 두고, 긴 지원 자료는 에이전트가
필요할 때 읽도록 `references/`에 두십시오.

## 선언적 활성화 규칙

SKILL.md frontmatter의 `rules:` 필드는 스킬이 자동 활성화되는 때를 정합니다. 충분한 의도가 있는 새 사용자 메시지마다
규칙을 인프로세스로(스크립트 생성 없이) 평가합니다(아래 [활성화 게이트](#활성화-게이트) 참고).

### 논리

- 각 `- ` 줄은 **OR 그룹**이며, **어느** 그룹이든 일치하면 활성화합니다.
- 줄 안의 공백 구분 검사는 **AND**이며 **모두** 일치해야 그룹이 활성화합니다.
- 비거나 생략한 `rules:`는 선언적 일치가 없다는 뜻입니다.

```yaml
rules:
  - content(rust) file(Cargo.toml)
  - content(cargo) bin(cargo)
```

### 검사 유형

| 검사 | 문법 | 설명 |
|-------|--------|-------------|
| `file` | `file(pattern)` | 작업 디렉터리에 파일이나 glob이 존재. 예: `file(Cargo.toml)`, `file(*.go)` |
| `content` | `content(word)` | 사용자 메시지에 대해 대소문자 무시 단어 경계 일치. 예: `content(rust)`는 "rust"와 일치하지만 "thrust"는 아님 |
| `grep` | `grep(pattern)` 또는 `grep(pattern, glob)` | 작업 디렉터리 파일 내용 검색(.gitignore 존중). `/`가 있는 glob은 작업 디렉터리 기준 경로에, 없으면 파일 이름에 일치. 예: `grep(fn main)`, `grep(fn main, *.rs)`, `grep(fn main, src/**/*.rs)` |
| `env` | `env(VAR)` 또는 `env(VAR=val)` | 환경 변수가 설정되고 비어 있지 않거나 특정 값과 같음. 예: `env(CI)`, `env(CI=true)` |
| `match` | `match(regex)` | 사용자 메시지 내용에 대한 정규식 일치. 예: `match(\brust\b)` |
| `bin` | `bin(name)` | 플랫폼 조회 규칙으로 PATH에서 실행 파일을 찾음. 예: `bin(cargo)`, `bin(node)` |
| `session` | `session(pattern)` | 현재 세션 이름의 대소문자 무시 부분 문자열 일치. 예: `session(octomind)`는 "260421-octomind-a1b2"와 일치 |
| `workdir` | `workdir(pattern)` | 작업 디렉터리 경로의 대소문자 무시 부분 문자열 일치. 예: `workdir(rust)`는 "/home/dev/rust-project"와 일치 |
| `semantic` | `semantic(phrase)` 또는 `semantic(phrase, threshold)` | `phrase`와 사용자 메시지의 로컬 임베딩 코사인 일치(`muvon/octomind-embed`). 코사인 ≥ 임계값(기본 `0.68`)이면 발동. 예: `semantic(deploying to production)`는 계산 점수가 임계값에 도달하면 다른 표현도 일치 |

### 평가 컨텍스트

- **`file`**, **`grep`**, **`workdir`** — 프로젝트 작업 디렉터리에 대해 평가.
- **`content`**, **`match`**, **`semantic`** — 사용자 메시지 텍스트에 대해 평가.
- **`env`** — 환경 변수에 대해 평가.
- **`bin`** — 시스템 PATH에 대해 평가.
- **`session`** — 현재 세션 이름에 대해 평가.
- 이미 활성인 스킬은 건너뜁니다.

### 활성화 게이트

자동 활성화는 일부 메시지를 건너뛰어, 지나가는 단어 하나가 필요 없는 MCP 서버를 시작하지 않게 합니다.

- **의도 게이트** — 사용자 메시지에는 (XML 제거 후) **공백이 아닌 문자 8자 이상**이 필요합니다. `try`, `ok`, `do it`,
  `fix bug` 같은 짧은 응답은 스킬(이나 기능) 자동 활성화를 일으키지 않습니다.
- **XML 블록 제거** — `<tag>...</tag>` 블록(주입한 `<skill>` 내용, `<validation>` 피드백, 로그 붙여넣기, 시스템 태그)은
  `content`/`match`/`semantic` 평가 전에 메시지에서 제거하므로, 주입 컨텍스트가 오탐을 일으키지 않습니다.
- **의미 검사가 근소할 때 활성화 보류** — 일치한 모든 규칙 그룹에 `semantic(...)` 검사가 있으면, 활성화 풀의 차순위 의미 후보보다 코사인
  **0.05** 여유로 앞서야 합니다. 두 스킬이 거의 동점이면 **둘 다** 활성화하지 않습니다. 의미 검사가 없는 일치 그룹은 이 여유
  게이트를 우회하며, 의미 그룹에 `file(...)`를 추가해도 우회하지 않습니다. 임베딩 모델이 준비되지 않으면 `semantic`
  검사는 `false`입니다.

### 도메인 범위

프로젝트와 전역 스킬은 `domains:`로 어떤 네임스페이스가 규칙을 평가할지 제한합니다.

```yaml
domains: developer devops
```

- 일치에는 역할 태그의 네임스페이스를 씁니다. `developer`와 `developer:acme`는 모두 `domains: developer`와
  일치합니다. `domains: "*"`는 모든 네임스페이스와 일치합니다.
- `domains:`를 생략하면 프로젝트나 전역 스킬은 자동 활성화 풀에서 빠지지만 수동 활성화나 명시적 사전 로드는 막지 않습니다.
- tap 스킬은 `agents/<namespace>/skills/`에서 자동 활성화와 사전 로드 범위를 유도합니다. tap 스킬의 `domains:` 필드는
  그 범위를 바꾸지 않습니다. 한정 네임스페이스 간 참조는 수동 로드 전용입니다.

## 환경 변수: OCTOMIND_SKILLS

세션 시작 시 스킬을 사전 로드합니다. 값은 쉼표 구분 정확한 스킬 이름입니다.

```bash
export OCTOMIND_SKILLS=project-review
octomind run developer
```

- 시작 시 로드해 env-loaded로 표시합니다. 성공한 `/done` 압축은 주입 블록을 빼고, 자동 압축은 활성 스킬 블록을 보존합니다
- env-loaded 스킬은 선언적 규칙을 평가하지 않습니다
- 단순 이름을 사용하십시오. tap 스킬은 현재 네임스페이스만 대상입니다. 프로젝트, 전역, 기타 비 tap 출처는 평소 조회
  우선순위를 유지합니다.
- 알 수 없는 스킬 이름은 경고와 함께 건너뜁니다
- `OCTOMIND_SKILLS`에는 별칭, 부분 문자열, glob, 의미 조회를 적용하지 않습니다
- 이미 활성인 스킬은 다시 주입하지 않습니다

## Validate 스크립트

스킬 자체 디렉터리의 선택적 실행 스크립트 `validate`(tap 스킬은 `<tap>/agents/<namespace>/skills/<name>/validate`)가
assistant 응답을 검사합니다. 자동 검증은 현재 tap 디렉터리만 검색합니다. 공용 디렉터리나 플러그인의 검증기는 이 경로가
실행하지 않으며, 수동 네임스페이스 간 로드는 검증기를 등록하지 않습니다. 사용하려면 `[skills].auto_validation`을 켜십시오.

**프로토콜:**

- 최종 assistant 메시지(턴 종료)에서만 실행
- Unix에서는 스크립트가 실행 가능해야 함. Windows는 Git Bash로 라우팅
- `argv[1]` = `"assistant"`(항상 — 스크립트는 assistant 응답을 받음)
- `stdin` = assistant 메시지 내용
- 프로젝트 작업 디렉터리에서 실행
- **exit 0** = 출력이 유효(스킬별 재시도 카운터도 초기화)
- **실패(재시도 + LLM 피드백)** 는 **0이 아닌 종료와 비어 있지 않은 캡처 출력**이 필요합니다. 캡처 출력은 stderr이며
  stderr가 비면 stdout입니다. stderr/stdout 출력 없는 0이 아닌 종료는 **피드백 없음**이며 재시도 카운터를 올리지 **않습니다**.
  그러므로 조용한 `exit 1`로 모델이 교정되기를 기대하지 마십시오.

예를 들어 앞의 `project-review` 스킬을 로컬 tap의 `developer` 네임스페이스에 복사하고 이 검증기를 추가합니다. 응답이 검증
한계를 밝히는지 확인하고, 실패 시 바로 조치할 수 있는 피드백을 냅니다.

```bash
mkdir -p my-skills/agents/developer/skills/project-review
sed '/^domains:/d' .agents/skills/project-review/SKILL.md > my-skills/agents/developer/skills/project-review/SKILL.md
cat > my-skills/agents/developer/skills/project-review/validate <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
if grep -qi 'validation' ; then
  exit 0
fi
printf '%s\n' 'Include a validation statement saying what you inspected or ran.' >&2
exit 1
EOF
chmod +x my-skills/agents/developer/skills/project-review/validate
octomind tap myorg/my-skills ./my-skills
```

기존 설정에서 검증을 켜고 새 세션을 시작합니다.

```toml
[skills]
auto_validation = true
```

```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

모델은 문제를 고칠 턴을 한 번 더 받습니다. 재시도는 `[skills]` 설정의 `max_retries`로 제한합니다.

## 기능 자동 로드

스킬이 설치한 tap의 기능 이름을 선언하면, 예:

```yaml
capabilities: git memory
```

활성화는 다음을 합니다.

1. tap에서 지정 기능과 선택 제공업체 파일을 해석합니다.
2. 필수 환경 변수가 없는 기능은 건너뛰고 스킬 본문은 여전히 활성화합니다.
3. `capability enable`처럼 서버 대신 명령을 가져오는 기능의 설치 스크립트를 실행합니다. 실패하면 스킬은 그 기능 없이
   활성화하고 결과가 알립니다.
4. 각 기능이 허용하는 도구만으로 기반 서버를 켜고, 스킬이 로드한 서버를 나중 해제를 위해 기록합니다. 두 기능이 공유하는
   서버는 노출 도구를 유지하고 다음 것이 허용하는 것을 더합니다.
5. 역할이 이미 실행하는 서버에서는, 역할 자체 도구 목록이 숨기더라도 스킬이 활성인 동안 기능이 허용하는 도구를 사용 가능하게
   합니다. 매니페스트가 정확한 `server:tool` 쌍을 부여하는 역할에는 아무것도 추가하지 않습니다.

스킬을 잊으면 서버 참조를 줄이고, 다른 활성 기능이나 스킬이 여전히 부여하는 것을 제외하고 역할 서버에 부여한 도구를
제거합니다. 공유 서버는 마지막 추적 참조가 해제될 때 끄거나 제거합니다. 이는 기능 도구의 직접 모드 LRU와 별개이며 도메인
게이트를 실행하지 않습니다. 플러그인 스킬은 플러그인의 `mcp.json` 서버도 로드할 수 있습니다.

이 제공업체 파일이 있는 설치 기능 `memory`/`codesearch`는 설정에서 제공업체를 재정의합니다.

```toml
[capabilities]
memory = "octobrain"
codesearch = "octocode"
```

기능 메타데이터, 의미 라우팅, tap 한정 참조, `OCTOMIND_CAPABILITIES`는 [토큰 효율](16-token-efficiency.ko.md)을
참고하십시오.

## /skill 명령

세션 중 스킬을 대화형으로 나열하거나 전환합니다.

| 명령 | 효과 |
|---------|--------|
| `/skill` | 활성 스킬 먼저, 그다음 알파벳순. 페이지당 15개 |
| `/skill 2` | 있으면 2페이지 |
| `/skill *review*` | 대소문자 무시 `*` 패턴으로 이름/설명 필터 |
| `/skill *review* 2` | 필터 목록의 2페이지 |
| `/skill project-review` | 정확한 스킬 이름 전환 |
| `/skill developer/spec-authoring` | `developer` 밖에서 그 tap 스킬 지침 전환 |

```text
/skill
/skill *review*
/skill *review* 2
/skill project-review
```

`/skill ` 뒤 Tab 완성은 단순 이름과 한정 tap 참조를 제안합니다.

### `skill` MCP 도구

AI용 `skill` 도구는 `list`, `use`, `forget` 세 action을 노출합니다. `list`는 페이지용 선택 매개변수
`pattern`(이름/설명 부분 문자열 필터), `offset`, `limit`(기본 `20`)를 받습니다. 다음 인수 객체 중 하나를 `skill`
도구에 넘기십시오.

```json
{"action":"list","pattern":"review","offset":0,"limit":20}
```

```json
{"action":"forget","name":"project-review"}
```

## 작성 점검 목록

제공하는 lint 도구는 없습니다. 스킬을 작성하면 직접 확인하십시오.

- `SKILL.md`에 `name`과 `description`이 모두 있는 유효한 frontmatter가 있음(하나라도 없으면 스킬이 조용히 빠짐).
- frontmatter `name`이 스킬 디렉터리 이름과 일치(`use`/`forget`/자동 활성화에 필수).
- `validate` 스크립트를 제공한다면 실행 가능하게 만듦(`chmod +x`). 실행할 수 없는 스크립트는 턴 종료 시 실행에 실패함.
- 모델을 교정해야 하는 `validate` 스크립트는 0이 아닌 코드로 종료**하고** stderr/stdout에 써야 함. 조용한 `exit 1`은
  피드백이 없음.

## 자주 묻는 질문

**규칙이 왜 활성화하지 않았나요?** 스킬이 지원하는 자동 위치에 있고 이름이 디렉터리와 일치하는지 확인하십시오. tap 스킬은
`agents/<namespace>/skills/`를 세션 네임스페이스와 대조하십시오. 프로젝트나 전역 스킬은 `domains:`에 네임스페이스나
`*`가 있는지 확인하십시오. 스킬을 추가한 뒤 재시작하고, 공백 아닌 문자 8자 이상의 요청을 보내십시오. 수동 로드는
`/skill project-review`로 따로 시험하십시오.

**검증이 왜 실행되지 않았나요?** 기본 비활성이며 실행기는 tap만 검색합니다. Unix에서는 실행 비트를 확인하십시오.
`validation_timeout = 0`은 현재 구현에서 무제한이 아니라 한 시간입니다. 시간 초과와 생성 오류는 디버그 로그만 하며 모델
수정 피드백을 만들지 않습니다.

```text
/loglevel debug
/skill
Review the current changes and include a validation statement.
/loglevel info
```

**활성화 후 도구가 왜 없나요?** `allowed-tools`는 도구를 설치하거나 승인하지 않습니다. 기능 로드는 실패하거나, 필수 환경
변수가 없으면 건너뛰면서 스킬 본문은 여전히 활성화할 수 있습니다. AI용 `skill` list/use 결과와 설치 기능 설정을
확인하십시오.

## 소스 참고

| 영역 | 소스 |
|---------|--------|
| 메타데이터, 검색, 도구 action | [src/mcp/runtime/skill.rs](../../src/mcp/runtime/skill.rs) |
| 활성화, 환경 로드, 검증기 | [src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) |
| 슬래시 명령 | [src/session/chat/session/commands/skill.rs](../../src/session/chat/session/commands/skill.rs) |
| 기본값과 설정 | [config-templates/default.toml](../../config-templates/default.toml), [src/config/mod.rs](../../src/config/mod.rs) |
| 압축 경계 | [src/session/chat/conversation_compression/mod.rs](../../src/session/chat/conversation_compression/mod.rs) |

## 함께 보기

- [Tap 시스템](../integration/04-tap-system.ko.md)
- [MCP 도구](07-mcp-tools.ko.md)
- [세션 간 학습](13-learning.ko.md)
- [토큰 효율](16-token-efficiency.ko.md)
- [설정 레퍼런스](../reference/03-config-reference.ko.md)
