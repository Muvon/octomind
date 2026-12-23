# 커스텀 AI 개발 워크플로

요청을 다듬고, 체크아웃을 조사하고, 수정을 구현하는 커스텀 개발 워크플로를 만드는 가이드입니다. 로컬 워크플로 TOML을 작성하는
사용자를 위한 순차 단계와 제한된 리뷰 루프를 다룹니다.

## 시작하기

외부 `octomind workflow <file.toml>` CLI로 독립 `octomind run` 호출 여러 개를 연결합니다. 각 단계는 자체 역할, 모델,
도구를 가진 자체 세션입니다. 출력은 `{{step_name}}` 치환을 통해 단계 간에 전달됩니다.

독립 워크플로 파일은 셸에서 `workflow` 하위 명령으로 실행합니다. 세션 안에서 `/workflow <name> <input>`은 tap 워크플로를
실행합니다. 두 진입점은 [워크플로](../usage/09-workflows.ko.md)를 참고하십시오. 예를 실행하기 전에 Octomind를 설치하고
인증하십시오.

```bash
octomind login
```

> 이 사용 사례는 **순차** 단계와 **루프** 단계를 다룹니다. 워크플로는 **병렬**과 **조건** 단계, **그래프 라우팅**(`entry`와 `max_transitions`가 있는 제한된 `[[edges]]` 제어 흐름 그래프)도 지원합니다. 그것과 `retries`, `timeout`, `model`, 변수 치환 전체 레퍼런스는 [워크플로](../usage/09-workflows.ko.md)를 참고하십시오.

### 아키텍처

```text
echo "fix the login bug" | octomind workflow dev.toml
    |
    v
[refine]        Clarify the request and identify likely files
    |
    v
[research]      Read code, search patterns, gather context
    |
    v
[execute]       Produce the fix with full understanding
    |
    v
stderr (each step's response + per-step stats + totals)
```

## 워크플로 설정

체크아웃에 `dev.toml`로 저장합니다. 컨텍스트 블록은 `AGENTS.md`를 읽으며, 필요하면 프로젝트 지침 파일 경로로 바꾸십시오.
역할 태그는 설정한 tap에서 해석하며 `muvon/tap`이 내장 대체입니다(처음 사용 시 클론, 이후 해석 때 업데이트 시도). 설치한
태그나 명시적으로 정의한 로컬 `[[roles]]`로 바꿀 수 있습니다. execute 단계는 Anthropic 모델 재정의를 보여 주며
`ANTHROPIC_API_KEY`와 그 모델 접근이 필요합니다. 해석 역할의 모델을 쓰려면 `model` 줄을 빼십시오.

```toml
name   = "dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = """
Refine this request into a clear, actionable task. Guess which files might
be relevant, labeling guesses. Do not edit files. If already clear, return unchanged. Respond ONLY with the
refined task.

Request:
{{input}}
"""

[[steps]]
name    = "research"
role    = "developer"
session = "fresh"
workdir = "."                          # relative to the directory running the workflow
timeout = 300                          # seconds; 0 = no timeout (default)
prompt  = """
Gather the key context for this task. Search relevant files, read
implementations needed to verify behavior, and note conventions. Do not edit files. Output:
- Starting Points: key files/functions
- Patterns: code conventions
- Context: dependencies / related components

Task:
{{refine}}

Working directory: {{CWD}}
Project instructions:
<context>AGENTS.md</context>
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
model   = "anthropic:claude-sonnet-4-6"     # main model name override
retries = 1                                # one extra attempt on failure
prompt  = """
Implement the task using the gathered context.

Task:
{{refine}}

Context:
{{research}}
"""
```

예는 다음 선택적 순차 단계 필드를 사용합니다(기본값은 전역 설정이 아니라 `src/workflow/schema.rs`에서 옵니다).

| 필드 | 기본값 | 하는 일 |
|-------|---------|--------------|
| `session` | `"fresh"` | `"fresh"` = 새 세션, `"continue"` = 루프 반복에 같은 세션 재개 |
| `model` | _(역할 기본)_ | `--model`로 전달하는 `provider:model` 재정의. 설정하면 비면 안 됨 |
| `timeout` | `0` | 하위 프로세스를 종료하기 전 초. `0` = 제한 없음. 시간 초과는 실패 |
| `retries` | `0` | 단계 실패 시 추가 시도(총 시도 = `retries + 1`) |
| `workdir` | 워크플로 cwd 상속 | 하위 프로세스 디렉터리. 상대 경로는 TOML 파일이 아니라 워크플로 프로세스 기준 |

`octomind run` 하위 프로세스가 0이 아닌 코드로 종료하거나, assistant 출력이 없거나, `timeout`에 걸리면 단계는
**실패**합니다. 모든 시도를 쓰면 워크플로 전체가 멈추고 `step '<name>' failed after <N>
attempts: <reason>`으로 0이 아닌 코드로 종료합니다.

## 실행과 결과 확인

```bash
octomind workflow dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow dev.toml
```

각 단계의 누적 assistant 텍스트를 시간, 비용, 토큰과 함께 stderr에 렌더합니다. 하위 프로세스의 assistant 이벤트가 여러
개면 줄바꿈으로 잇습니다. 일반 워크플로 실행은 stdout을 비워 둡니다. 기계 판독 출력을 캡처하려면 실행합니다.

```bash
printf 'Fix the login bug: valid credentials return 401.\n' \
  | octomind workflow dev.toml --format jsonl > results.jsonl 2> progress.log &&
  jq -ers '.[] | select(.type == "assistant" and .step == "execute") | .content' results.jsonl
```

`execute`가 실패해도 `results.jsonl`에 `research` 응답이 있을 수 있습니다. `&&`를 쓰면 워크플로가 성공해야 `jq`를
실행합니다. 필터는 `execute` 응답을 고릅니다.

워크플로 JSONL은 완료 단계 응답을 `step` 이름과 함께 내고, 마지막에 합산 `cost` 이벤트를 냅니다. `--dry-run`은 stdin을
읽거나 세션을 생성하지 않고 검증해 계획을 출력합니다. 제공업체 접근이나 작업 성공은 확인하지 않습니다.

> **워크플로 단계 프롬프트는 `{{var}}` 세 종류를 해석합니다.** `{{input}}`(stdin), 이전 `{{step_name}}` 출력, 내장 자리표시자(`{{DATE}}`, `{{CWD}}`, `{{GIT_STATUS}}`, …)입니다. 사전 검증(`src/workflow/validate.rs`, `--dry-run`에서도 실행)은 그 **밖의** `{{var}}`를 워크플로 실행 전에 거부합니다. `<context>path</context>` / `<context>path:start:end</context>` 블록으로 파일을 인라인할 수도 있습니다. [워크플로 → 변수 치환](../usage/09-workflows.ko.md#variable-substitution)을 참고하십시오.

## 제한된 검증 루프 추가

researcher/tester 순환을 추가하려면 이 대안을 `validated-dev.toml`로 저장합니다. 두 하위 단계 모두
`session = "continue"`로 연속 세션을 유지해, 반복마다 새로 시작하지 않고 직전 결과를 이어받습니다.

```toml
name   = "validated_dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = "Refine: {{input}}"

[[steps]]
name           = "verify"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", matches = '^\s*READY\s*$' }

  [[steps.run]]
  name    = "research"
  role    = "developer"
  session = "continue"
  prompt  = "Gather context for: {{refine}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = """
Is the gathered context sufficient to proceed?
- Yes  → reply READY
- No   → state what's missing

Context:
{{research}}
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
prompt  = "Implement: {{refine}}\n\nContext:\n{{research}}"
```

실행:

```bash
octomind workflow validated-dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow validated-dev.toml
```

연속 세션 동작:

- **반복 1**은 템플릿 프롬프트(`Gather context for: <refined task>`)로 `research`를, 이어 템플릿 프롬프트로
  `tester`를 실행합니다.
- **반복 2 이상**: 연속 세션 단계마다 `octomind`가 먼저 이전 컨텍스트를 압축하는 `/done`을 가능한 범위에서 시도한 뒤(실패할 수 있음),
  **템플릿 프롬프트를 가장 최근 이전 단계의 원시 출력으로 대체**합니다. 그래서 2라운드의 `research`는
  `Gather context for: …`를 다시 받지 않고 `tester`의 마지막 판정을 받아 반응합니다. 마찬가지로 `tester`는 새
  `research` 출력에 반응합니다. 세션이 이미 전체 작업을 가지므로 라운드마다 최신 신호만 넣습니다.
- 반복마다 `exit_when`을 검사합니다. `tester` 출력이 (주변 공백 허용) `READY`가 되면 루프가 멈춥니다. 앵커 정규식이
  `NOT READY` 일치를 피합니다.

연속 세션 이름 재사용은 **`octomind workflow` 호출 하나에 한정**됩니다. 생성 세션 이름(`wf-<workflow>-<step>-<uuid>`)은
실행마다 새로 만들며, 저장 기록은 자동 삭제하지 않습니다. 이 동작의 전체 레퍼런스는
[워크플로 → 세션 모드](../usage/09-workflows.ko.md#session-modes)를 참고하십시오.

일치 없이 `max_iterations`에 도달하면 경고한 뒤, 마지막 출력을 가지고 `execute` 단계로 넘어갑니다. 필수 승인 게이트가 아니라 제한된
다듬기 루프입니다. 구현이 판정에 달려야 하면 [조건 또는 그래프 라우팅](../usage/09-workflows.ko.md#step-types)을 쓰십시오.

## 자주 묻는 질문

- **stdout이 왜 비었나요?** 일반 워크플로는 stderr에 렌더합니다. 단계 출력을 모으려면 위의 JSONL 명령을 쓰십시오.
- **researcher가 왜 tester 답을 받았나요?** 재사용 시 연속 단계는 원래 템플릿 대신 가장 최근 이전 단계 출력을 받습니다. 이름
  있는 각 단계는 자체 대화를 유지하며 단계끼리 공유하지 않습니다.
- **단계가 파일 변경을 왜 반복했나요?** 재시도는 실패한 단계를 다시 실행하며 파일 시스템 효과를 되돌리지 않습니다. 예는
  `execute`에 재시도 한 번을 허용하므로, 부분 작업 반복이 괜찮을 때만 쓰십시오.
- **변수가 왜 거부되나요?** 순차 프롬프트는 `input`, 완료한 출력, 내장 자리표시자를 참조할 수 있습니다. `--dry-run`이
  사용할 수 없는 전방 참조와 잘못된 루프 조건을 작업 시작 전에 잡습니다.

## 모델 용도와 재정의

Octomind에는 모델 용도가 **main**과 **compression** 두 가지입니다. 워크플로 단계는 일반 `octomind run` 하위 프로세스라서,
단계의 선택적 `model`은 그 하위 프로세스의 main 용도 모델만 바꾸며 세 번째 용도를 만들지 않습니다. 제공되는 기본값은
`octomind login`을 통한 OctoHub이며 두 용도 모두 `octohub:auto`입니다. 위 워크플로는 대신 구체적 main 용도 재정의를
의도적으로 보여 줍니다.

워크플로 단계의 main 용도 모델 이름은 다음 우선순위(높은 것 우선)로 고릅니다.

1. **단계별 `model = "provider:model"`** — 위에서 본 가장 단순하고 직접적인 수단. 이름만 재정의하고 해석한 매개변수는 모두
   보존합니다.
2. 단계의 역할/tap 에이전트 정의가 선언한 모델(일반 `[[roles]]` 항목이나 tap 에이전트 매니페스트 역할).
3. 에이전트 태그를 키로 한 스칼라 `[taps]` 모델 이름 매핑.
4. 필수 `[model]` 기준.

## 함께 보기

- [워크플로 레퍼런스](../usage/09-workflows.ko.md)
- [CI/CD 코드 리뷰](01-ci-cd-code-review.ko.md)
- [멀티 에이전트 위임](05-multi-agent-delegation.ko.md)
