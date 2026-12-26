# 워크플로: 멀티 에이전트·다단계 AI 에이전트 워크플로

AI 에이전트 워크플로로 로컬 TOML 파일이나 설치한 tap의 반복 가능한 여러 단계 작업을 터미널에서 직접 실행합니다. CLI
자동화를 위한 순차, 병렬, 루프, 조건, 그래프 실행을 다룹니다.

## 시작하기

다음을 `myflow.toml`로 저장합니다. `assistant`는 기본 에이전트이며 기본 제공 tap에 들어 있습니다.

```toml
name = "summarize"

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize this in one sentence:\n{{input}}"
```

```bash
octomind workflow myflow.toml --dry-run
printf '%s\n' 'The deployment succeeded. Two checks remain.' | octomind workflow myflow.toml --format jsonl
```

실제 실행은 stderr에 진행과 응답을 보여 줍니다. stdout으로 구조화된 출력을 받으려면 `--format jsonl`을 쓰십시오. 없으면 stdout은
비어 있습니다. `--dry-run`은 stdin을 읽거나 단계를 생성하지 않고 계획을 출력합니다.

세션 안의 입력 전처리는 [가드레일](18-guardrails.ko.md#pipe-가드레일-모델-전-입력-변환)을 참고하십시오.

## 개념

```text
stdin ─► octomind workflow NAME|file.toml
                    │
                    ├── step "spec"      → octomind run (subprocess)
                    ├── step "developer" → octomind run (subprocess)  ─┐
                    └── step "tester"    → octomind run (subprocess)  ─┘  loop
                    │
                    ▼
        stderr: per-step responses + progress, cost, tokens, totals (human)
        stdout: empty by default · --format jsonl → per-step + cost events · --dry-run → plan
```

워크플로 파일은 이식 가능한 TOML 문서입니다. 메인 설정에는 아무것도 추가하지 않습니다. 역할과 필수 도구는 이미 해석
가능해야 합니다. 각 단계는 `octomind run --format jsonl`을 호출하고, JSONL 이벤트 로그를 스트리밍하고, assistant
텍스트와 비용/토큰 합계를 누적한 뒤, 캡처한 출력을 다음 단계에 넘깁니다.

## 워크플로 선택

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml

# If research appears in the list, run that installed tap workflow
echo "research this topic" | octomind workflow research

# List public tap workflows
octomind workflow

# Validate + print execution plan without spawning anything
octomind workflow myflow.toml --dry-run
```

- 선택한 로컬 파일이나 가져온 tap 워크플로는 stdin을 읽기 전에 TOML 파싱과 검증을 합니다. 따라서 `--dry-run`은
  stdin을 읽지 않습니다. tap 워크플로는 추가로 공개 tap 역할만 쓸 수 있지만, 로컬 파일에는 이 제한이 없습니다.
- 실제 실행에는 stdin이 필요합니다(`--dry-run`은 아님). 터미널 stdin(파이프 없음)과 빈 파이프 stdin(공백 제거 후 빔)은
  같은 오류 `workflow requires input via stdin`으로 실패합니다.
- stderr는 각 단계의 assistant 메시지(`enable_markdown_rendering`이 켜지면 마크다운 렌더), 진행 줄, 단계별 통계, 경고,
  최종 합계를 받습니다. 사람용 보기입니다. **stdout은 기본적으로 비어** 있으며, 기계 판독 결과는 `--format jsonl`(단계별
  `assistant` + 최종 `cost` 이벤트 — [기계 판독 출력](#기계-판독-출력-jsonl-형식) 참고), 계획 출력은
  `--dry-run`을 넘기십시오.

## 파일 형식

다음 완전한 예를 `my-workflow.toml`로 저장합니다. 단계 `role`은 에이전트 이름이며 예는 `developer`를 쓰지만 로컬
`[[roles]]` 이름으로 바꿀 수 있습니다. 전문성이 필요한 단계는 사전 로드할 스킬을 나열합니다(예:
`skills = ["spec-authoring"]`). 표시한 모델 이름은 제공되는 기본값이 아니라 명시적 재정의이며, 설정한 제공업체에서 사용 가능해야
합니다.

```toml
name        = "my-workflow"
description = "Specify, implement, review, and score a requested change"

# ── Sequential step (the default) ─────────────────────────────────────
[[steps]]
name    = "spec"
role    = "developer"   # any installed role or tap agent name
prompt  = """
User request:
{{input}}

Write a tight implementation spec.
"""
session = "fresh"               # "fresh" (default) | "continue"
timeout = 0                     # seconds; 0 = no timeout (default)
retries = 0                     # extra attempts on failure (default 0)
# model = "anthropic:claude-sonnet-4-6"   # optional main-purpose name override
# skills = ["code-review"]              # use an exact installed skill name
# capabilities = ["cron", "docker"]      # exact capability names, forwarded through OCTOMIND_CAPABILITIES

# ── Parallel block — sub-steps run concurrently ───────────────────────
[[steps]]
name     = "review"
parallel = true

  [[steps.run]]
  name   = "security"
  role   = "developer"
  prompt = "Security review of:\n{{spec}}"

  [[steps.run]]
  name   = "performance"
  role   = "developer"
  prompt = "Performance review of:\n{{spec}}"

# ── Loop block — generator/evaluator refine pattern ───────────────────
[[steps]]
name           = "refine"
loop           = true
max_iterations = 3                                       # default 10
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"            # see "Session modes" below
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nCode:\n{{developer}}\nReply NO ISSUES only when verification passes."

# ── Conditional block — branch on a pattern match ─────────────────────
[[steps]]
name        = "route"
conditional = true
condition   = { output = "spec", contains = "security" }
on_match    = ["deep-dive"]
on_no_match = ["quick-summary"]

  [[steps.run]]
  name   = "deep-dive"
  role   = "developer"
  prompt = "Deep analysis:\n{{spec}}"

  [[steps.run]]
  name   = "quick-summary"
  role   = "developer"
  prompt = "One-line summary:\n{{spec}}"

# ── Final step ────────────────────────────────────────────────────────
[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score 1-10:
{{developer}}

SCORE: <n>/10
"""
```

저장한 뒤 그 파일을 실행합니다.

```bash
octomind workflow my-workflow.toml --dry-run
printf '%s\n' 'Build a JSON-to-CSV CLI in Rust' | octomind workflow my-workflow.toml
```

## 그래프 라우팅

순서 워크플로가 여전히 기본입니다. 같은 단계 유형을 제한된 제어 흐름 그래프로 연결하려면 `entry`,
`max_transitions`, 순서가 있는 `[[edges]]`를 선언합니다.

```toml
name            = "review-cycle"
entry           = "implement"
max_transitions = 12

[[steps]]
name   = "implement"
role   = "developer"
prompt = "Implement:\n{{input}}"

[[steps]]
name    = "review"
role    = "developer"
session = "continue"
prompt  = "Review the implementation. Reply PASS when complete."

[[steps]]
name    = "fix"
role    = "developer"
session = "continue"
prompt  = "Apply this review:\n{{review}}"

[[edges]]
from = "implement"
to   = "review"

[[edges]]
from = "review"
to   = "$end"
when = { contains = "PASS" }

[[edges]]
from = "review"
to   = "fix"       # required unconditional route, declared last

[[edges]]
from = "fix"
to   = "review"
```

노드의 간선은 선언 순서로 검사합니다. 조건 간선은 `when.output`이 다른 출력을 지목하지 않는 한 방금 끝난 노드의
출력을 검사합니다. 모든 노드에는 무조건 간선이 정확히 하나 필요하며 마지막에 선언해야 합니다. `$end`는 예약 종료
대상입니다. 순환은 허용하고,
`max_transitions`가 총 노드 실행을 엄격히 제한합니다.

기존 모든 단계 종류가 그래프 노드이므로 조합에 재귀 문법이 필요 없습니다. 병렬 블록은 루프, 조건 블록, 다른 병렬 블록,
이전 노드로 다시 갈 수 있습니다. `entry`와 `[[edges]]`가 모두 없으면 선언 순서 동작은 그대로입니다. 바로 실행할 수
있는 병렬 리뷰/수정 순환은
[`config-templates/workflow-graph.toml`](../../config-templates/workflow-graph.toml)에 있습니다.

## 변수 치환

모든 단계 프롬프트는 **세 번의 패스**로 확장합니다.

**패스 1 — 워크플로 변수.** 프롬프트 어디서든 `{{name}}`을 다음으로 치환합니다.

| 변수           | 값                                                                  |
|--------------------|------------------------------------------------------------------------|
| `{{input}}`        | 원시 stdin 내용(공백 제거)                                        |
| `{{step_name}}`    | 이전에 완료한 단계의 전체 텍스트 출력(이름으로)          |
| `{{parallel_step}}`| 병렬 **블록** 이름 → 모든 하위 단계 출력 결합. 확장한 하위 단계 이름 → 모든 복제 출력 결합([병렬](#parallel-모드-true가-동시-실행을-켭니다) 참고). **동적 병렬 블록**(`match` 있음)에서 블록 이름은 템플릿 안의 항목별 루프 변수이며, 팬아웃 완료 후 결합 블록 출력이 됨([동적 팬아웃](#동적-팬아웃match) 참고). |

알 수 없는 `{{var}}`는 다음 패스가 내장으로 처리하도록 이 패스에서 **그대로** 둡니다.

**패스 2 — 내장 자리표시자.** 다음으로 채팅에서처럼 아래 내장을 확장합니다(따옴표 없이 프롬프트에 그대로).

| 자리표시자      | 확장 결과                                              |
|------------------|---------------------------------------------------------|
| `{{DATE}}`       | 현재 날짜/시간                                       |
| `{{CWD}}`        | 프로젝트 작업 디렉터리                               |
| `{{SHELL}}`      | 감지한 셸                                          |
| `{{OS}}`         | 운영 체제                                        |
| `{{BINARIES}}`   | PATH의 사용 가능한 개발 바이너리                    |
| `{{ROLE}}`       | 해석한 역할 이름                                  |
| `{{SYSTEM}}`     | 시스템 정보 요약                                     |
| `{{CONTEXT}}`    | 프로젝트 컨텍스트 묶음                                  |
| `{{GIT_STATUS}}` | 작업 디렉터리의 `git status`                   |
| `{{GIT_TREE}}`   | Git 추적 파일 트리                                   |
| `{{README}}`     | 프로젝트 README 내용                                 |

> 첫 단계 전에 실행하는 검사는 위의 내장을 허용합니다. `{{input}}`, 선언한 단계 이름, 이 내장 중 어느 것도 아닌 `{{var}}`는 어떤 단계도 실행하기 전에 *unknown variable*로 거부합니다.

**패스 3 — 컨텍스트 파일 인라인.** `<context>path</context>`나 `<context>path:start:end</context>` 블록은 지정 파일
내용을 XML로 렌더한 것으로 대체합니다(채팅과 같은 방식). 줄 범위만 인라인하려면
`path:start:end`를 씁니다. 모든 단계 프롬프트에 실행하므로, 단계가 *자기* 응답에 `<context>src/main.rs</context>`
블록을 내면 `{{that_step}}`을 보간하는 다음 단계가 파일을 인라인해 받습니다.

순서 워크플로에서 전방 참조(이전 단계의 `{{later}}`)는 실행 전에 거부합니다. 그래프 워크플로는 선언 출력을 어떤 파일
순서로도 허용하지만, 선택 경로가 아직 만들지 않았으면 런타임에 실패합니다. 단계 이름은 모든 하위 단계를 포함해 파일
전체에서 고유해야 합니다. `<context>` 블록은 `{{ }}`가 아니라 꺾쇠괄호를 쓰므로 변수 참조로 취급하지 않습니다.

예를 들어 `spec` 뒤에 출력과 소스 파일을 모두 넣는 순차 단계를 추가합니다.

```toml
[[steps]]
name = "source-review"
role = "developer"
prompt = "Review in {{CWD}}:\n{{spec}}\n<context>src/main.rs:1:40</context>"
```

## 단계 유형

### 순차(기본)

해석한 프롬프트로 `octomind run`을 한 번 실행합니다. 플래그가 필요 없으며
`parallel`/`loop`/`conditional = true`가 없는 `[[steps]]` 테이블은 순차입니다.

순차 단계(병렬/루프/조건 블록 안의 하위 단계 포함)의 선택 필드:

| 필드 | 기본값 | 설명 |
|-------|---------|-------------|
| `session` | `"fresh"` | 세션 재사용 정책([세션 모드](#세션-모드) 참고) |
| `timeout` | `0` | 하위 프로세스를 종료하기 전 초. 0 = 제한 없음 |
| `retries` | `0` | 0이 아닌 종료나 빈 출력 시 추가 시도 |
| `model` | _(역할 기본)_ | 이 단계의 메인 용도 모델 재정의. `provider:model` 형식(예: `anthropic:claude-sonnet-4-6`). 하위 프로세스에 `--model`로 전달. 지정하면 비면 안 됨. |
| `workdir` | _(오케스트레이터 cwd)_ | 자식 작업 디렉터리. 상대 경로는 오케스트레이터 cwd 기준. 실행 시 존재하는 디렉터리여야 함. |
| `skills` | _(상속 환경)_ | 하위 프로세스가 첫 턴 전에 강제 로드할 스킬 이름 목록. 대화형 세션과 같은 환경 로딩 메커니즘인 `OCTOMIND_SKILLS`(쉼표 결합)로 전달. 불러올 수 없는 스킬이 있으면 단계가 `Skill <name> not found`로 실패합니다. |
| `capabilities` | _(상속 환경)_ | 첫 턴 전에 강제 로드할 정확한 설치 기능 이름. `OCTOMIND_CAPABILITIES`(쉼표 결합)로 전달. 별칭·퍼지 매칭 없음. |
| `readonly` | `false` | 단계 에이전트를 `--readonly`로 시작: MCP `readOnlyHint` 주석이 true인 도구만 제공·실행하므로 셸이 없고 위임 불가. `true`나 `false`여야 함. |

### `parallel` 모드: true가 동시 실행을 켭니다

하위 단계는 동시에 실행하고 블록 완료 전에 합류합니다. 다음 최상위 단계는 모든 하위 단계가 끝난 뒤에 시작합니다. 하위
단계는 서로 참조할 수 없고 바깥 범위만 참조합니다.

병렬 하위 단계의 `session = "continue"` 필드는 **조용히 무시**합니다. 병렬 하위 단계는 항상 새 세션으로 실행합니다.
연속 세션 재사용은 루프 반복과 그래프 반복 방문을 포함한 순차 실행에 적용합니다.

**블록 필드**(`parallel = true`인 `[[steps]]` 테이블):

| 필드 | 기본값 | 설명 |
|-------|---------|-------------|
| `min_success` | _(전부)_ | 블록이 통과하려면 성공해야 하는 최소 복제 수(`count` 확장 후 블록 전체 기준). 팬아웃이 불안정한 가지를 견딤. 범위 밖 → 사전 오류. |
| `max_parallel` | _(무제한)_ | 동시 실행 복제 상한(세마포어 제한). 생략하면 모두 한 번에 시작. 1 이상. |

**다른 모델 / 다른 프롬프트**는 이름 있는 일반 하위 단계이며 각자 `model`과 `prompt`를 가집니다. 별도의 "모델 스윕"
필드는 없으므로 가지마다 `[[steps.run]]` 블록을 복사하십시오(이름이 고유해 각 가지를 참조 가능). 유일한 팬아웃 필드는
동일 하위 단계를 반복하는 `count`입니다.

| 필드 | 기본값 | 설명 |
|-------|---------|-------------|
| `count` | _(1)_ | 이 하위 단계를 **변경 없이** N번 실행(같은 `role`, `model`, `prompt`). 샘플링이 다른 출력을 낼 수 있고 집계자가 가장 좋은 것을 고르거나 병합(best-of-N 샘플링). 같은 블록 N번 복사의 축약. 2 이상. 병렬 하위 단계에서**만** 유효하며 다른 곳에서는 거부. |

```toml
name = "parallel-candidates"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2          # two successes out of five replicas are enough
# max_parallel = 4       # optional concurrency cap

  # Same task on two different models → two named sub-steps.
  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve:\n{{input}}"

  # Best-of-3 with one model + prompt → use count instead of copy-pasting.
  [[steps.run]]
  name   = "sampler"
  role   = "developer"
  prompt = "Solve:\n{{input}}"
  count  = 3
```

**집계 변수.** 병렬 블록 완료 후 이후 단계에서 두 종류의 `{{var}}`를 쓸 수 있습니다.

- `{{<sub-step-name>}}` — `count`가 있는 하위 단계는 **모든 복제 출력**을 `── <name> #N ──` 제목 아래에 결합합니다.
  일반 하위 단계는 이전과 같이 원시 출력 하나입니다.
- `{{<parallel-step-name>}}` — **모든 하위 단계의 (집계) 출력을 결합**하므로, 집계자가 가지를 나열하지 않고 블록 전체를
  참조할 수 있습니다.

실패한 복제(`min_success` 내)는 두 결합 모두에서 건너뜁니다.

### 동적 팬아웃(`match`)

위의 모든 것은 **정적**이며 가지는 파일에 고정됩니다. **런타임에 정하는** 수의 가지로 팬아웃하려면(예: 계획 단계가 목록을
내고 항목마다 가지 하나), 병렬 블록에 `match` 정규식을 추가합니다. 있으면 블록이 **동적** 모드가 됩니다.

- `match`는 명시한 `source` 출력에 적용하는 정규식입니다. 일치마다 가지 하나입니다.
- 블록에는 하위 단계가 **정확히 하나**(항목별 템플릿) 있습니다.
- 블록 자체 이름이 **루프 변수**입니다. 템플릿 안에서 `{{<block-name>}}`은 *이 가지의 일치 항목*(작업 하나)입니다. 각
  가지 출력은 **하위 단계 이름** 아래에 쌓이므로, 이후 단계는 `{{<sub-step-name>}}`으로 *모든 가지 결합*을 읽습니다.
- 항목 텍스트 = 정규식의 **캡처 그룹 1**(정규식이 정의해야 함). 공백 제거, 빈 일치 제외.
- 분기 수는 런타임까지 알 수 없습니다. `max_parallel`이 동시성을 제한하고, `max_cost`는 분기가 실행되는 동안에도 적용됩니다(비용 예산 참고).
  `min_success`는 절대 개수입니다.

```toml
name = "dynamic-research"

[[steps]]
name   = "plan"
role   = "developer"
prompt = "Break this into independent research tasks, each wrapped in <task>…</task>:\n{{input}}"

[[steps]]
name         = "research"
parallel     = true
source       = "plan"
match        = "(?s)<task>(.*?)</task>"   # one branch per <task> block
max_parallel = 4
min_success  = 1
  [[steps.run]]
  name   = "researcher"
  role   = "developer"
  prompt = "Research this task thoroughly:\n{{research}}"     # {{research}} = THIS branch's one task

[[steps]]
name   = "summary"
role   = "developer"
prompt = "Synthesize all findings:\n\n{{researcher}}"         # {{researcher}} = every branch's output joined
```

`(?s)`는 작업 본문이 여러 줄에 걸치게 하고, `(.*?)`는 비탐욕이라 `<task>…</task>`마다 별도 항목입니다. 두 이름은 팬아웃
중 역할이 다릅니다. `{{research}}`(블록)는 가지당 일치 작업 하나인 루프 변수이고, `{{researcher}}`(하위 단계)는 모든
가지 출력을 누적합니다. 블록 완료 후 `{{researcher}}`와 블록 자체 출력 `{{research}}`는 모두 결합 결과입니다. 바로 실행
가능한 사본은 [`config-templates/workflow-research.toml`](../../config-templates/workflow-research.toml)에 있습니다.

### 루프(`loop = true`)

하위 단계는 반복마다 순서대로 실행합니다. 반복 사이에 `exit_when`을 지정 단계의 출력에 대해 확인합니다.

- `exit_when = { output = "tester", contains = "NO ISSUES" }` — 부분 문자열 일치
- `exit_when = { output = "tester", matches = "^PASS" }` — Rust 정규식 일치
- `output`을 생략하면 가장 최근 단계 출력을 검사

종료 없이 `max_iterations`에 도달하면, 마지막 반복 출력과 stderr 경고로 루프를 빠져나갑니다(워크플로는 실패하지
**않음**).

### 조건(`conditional = true`)

`condition`은 이전 단계 출력을 검사합니다(`exit_when`과 같은 형태). 일치하면 `on_match`의 이름을 실행하고 아니면
`on_no_match`를 실행합니다. 건너뛴 하위 단계 이름은 이후 치환에서 빈 문자열입니다.

`condition`에서 `output`을 생략하면 가장 최근 완료 단계를 검사합니다. 아직 완료한 단계가 **없으면**(조건이 첫 단계),
`conditional step '<name>': no prior step output to test`로 워크플로가 실패합니다.

## 세션 모드

| 모드                          | 동작                                                              |
|-------------------------------|------------------------------------------------------------------------|
| `session = "fresh"`(기본) | 호출마다 새 세션. 이전 세션 기록은 재사용 안 함. 세션 파일과 도구 부수 효과는 남을 수 있음.                 |
| `session = "continue"`        | 첫 실행: 새 세션, ID 기억. 성공한 실행 뒤의 이후 실행(루프 2회 이상이나 재시도)은 `/done` 전송을 시도한 뒤 같은 세션을 재사용. 성공한 실행이 없는 상태의 재시도는 새 세션 시작. 자동 재사용은 이 워크플로 호출에 한정. |

**연속 세션 프롬프트 규칙:** 연속 세션의 *첫* 실행에는 템플릿 프롬프트를 보냅니다. 이전 호출이 성공한 후의 실행에서는
템플릿 프롬프트를 가장 최근 이전 단계의 원시 출력으로 **대체**합니다. 세션이 이미 전체 컨텍스트를 가지므로 반응할 최신
신호만 필요합니다. 그래서 반복마다 전체 사양을 다시 보내지 않고도 생성/테스트 루프를 돌릴 수 있습니다.

각 단계는 자체 세션 ID를 가집니다. 루프에서 `developer`와 `tester`는 독립 기록을 쌓습니다. 생성 세션 이름은
`wf-<sanitized-workflow-name>-<step-name>-runN` 형식입니다(워크플로와 단계 이름은 ASCII 영숫자와 `-`로 정리하며, N은 공유
세션 디렉터리에서 예약). 워크플로는 이 이름을 이번 호출에만 기억하고 이후 실행에서 재사용하지 않습니다. 저장된 세션 파일을
삭제하거나 파일 시스템 변경을 되돌리지는 않습니다.

## 비용 예산(`max_cost`)

`max_cost`는 워크플로 한 번의 실행이 쓰는 금액에 대한 USD 기준의 엄격한 한도입니다. 실행 비용이 한도에 이르면 어떤 단계도 모델 요청을 더
보내지 않습니다. 순차·병렬 단계, 재시도, 루프, 그리고 단계가 시작하는 모든 것(위임 에이전트, 기록 압축, 중첩 워크플로)이 포함됩니다. 이미
실행 중인 요청은 끝까지 진행되므로, 초과분은 그 시점에 실행 중인 프로세스마다 최대 요청 한 번입니다.

`[[steps]]` 테이블보다 앞에 양수 USD 금액을 설정합니다. 예:

```toml
name = "budgeted-summary"
max_cost = 1.0

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize:\n{{input}}"
```

`max_cost`를 생략하면 한도가 없습니다. `--dry-run`은 설정한 금액을 보여 줍니다.

중단된 실행은 0이 아닌 코드로 종료합니다. 한도로 중단된 단계는 재시도하지 않습니다. 마지막 요청이 정확히 한도에 닿은 실행은 정상 종료합니다.

가격을 모르는 모델에 보낸 요청은 `0`으로 계산하므로 실행이 한도에 가까워지지 않습니다. 그때 실행 보고서에 `unpriced: true`가 담깁니다.

프로세스 전체의 지출을 세기 위해 워크플로는 장부를 둡니다. 임시 디렉터리의 비공개 파일이며 실행이 끝나면 삭제됩니다. 각 단계 프로세스는 모델
응답마다 한 줄을 추가합니다. 플러그인이 보고한 비용도 합산하지만, 플러그인 자체의 요청은 한도로 중단되지 않습니다. 장부를 단계에 전달하는
변수는 [환경 변수](../reference/04-environment-variables.ko.md), 세션 지출 필드는 [설정 레퍼런스](../reference/03-config-reference.ko.md)를
참고하세요.

## 재시도와 시간 제한

- `retries = N` — 실패 시 추가 시도 최대 N번(기본 0 ≙ 한 번 시도).
- 하위 프로세스가 0이 아닌 코드로 종료하**거나** assistant 출력이 없으면 단계 "실패"입니다.
- `timeout = S` — 하위 프로세스를 종료하기 전 초(기본 0 ≙ 제한 없음). 시간 초과는 재시도 로직에서 실패로 셉니다.
- 재시도를 모두 쓰면 `step '<name>' failed after <N> attempts: <reason>`으로 0이 아닌 코드로 종료합니다. `<reason>`은
  마지막 시도의 실패입니다. 예: `failed exit code Some(1) (attempt N/N)`, `timed out after Ss (attempt
  N/N)`, `produced no assistant output (attempt N/N)`, 실패한 실행 파일을 지목한 spawn 오류.

시도마다 제한하려면 다음 테이블 전의 순차 단계에 이 필드를 설정합니다(기존 값 교체).

```toml
timeout = 300
retries = 1
workdir = "."
```

프롬프트 자리표시자와 `<context>` 확장은 자식 시작 전에 오케스트레이터에서 실행합니다. `workdir` 설정은 자식 프로세스
디렉터리를 바꾸며 초기 확장의 기준 디렉터리는 바꾸지 않습니다.

## 종단 간 예

이 generator/tester 루프를 `gan.toml`로 저장합니다. 만들고, 리뷰하고, 점수를 매깁니다.

```toml
name   = "gan"

[[steps]]
name   = "spec"
role   = "developer"
prompt = "User request:\n{{input}}\n\nWrite an implementation spec."

[[steps]]
name           = "refine"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nImplementation:\n{{developer}}\nReply NO ISSUES only when verification passes."

[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score this 1-10:
Spec: {{spec}}
Code: {{developer}}
Verdict: {{tester}}

SCORE: <n>/10
VERDICT: <PASS|FAIL>
"""
```

실행:

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow gan.toml
```

### 팬아웃 → 집계(모델 간)

`fanout.toml`로 저장하면 같은 작업을 세 모델에서 병렬 실행하고, 실패 하나를 허용한 뒤, 집계자가 가장 좋은 답을 골라
종합합니다. 각 가지는 자체 `model`의 이름 있는 일반 하위 단계입니다. 바로 실행 가능한 사본은
[`config-templates/workflow-fanout.toml`](../../config-templates/workflow-fanout.toml)에 있습니다.

```toml
name        = "fan-out-aggregate"
description = "Same task on three models in parallel, one judge synthesizes"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2                     # one model may fail; two is enough

  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gemini"
  role   = "developer"
  model  = "google:gemini-3-pro"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

[[steps]]
name   = "judge"
role   = "developer"
prompt = """
Independent solutions to the same task, one per model:

{{candidates}}

Pick the strongest, fix any flaws, and produce one final answer.
"""
```

`{{candidates}}`(블록 이름)는 세 가지 출력을 `── opus ──`, `── gpt ──`, `── gemini
──` 제목 아래 결합합니다. 또는 `{{opus}}` / `{{gpt}}` / `{{gemini}}`로 각 가지를 직접 참조합니다. 실행:

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow fanout.toml
```

## 진행 출력(stderr)

모든 진행은 **stderr**로 갑니다. 정확한 렌더링은 stderr가 터미널인지에 달려 있습니다.

- **대화형(stderr가 TTY):** 각 단계는 `╭ <name>` 상자를 열고, 실행 중에는 실시간 스피너가 최신 스트림 이벤트와 흐린
  누적 집계(경과 · 비용 · ⚒tools)를 보여 줍니다. 단계가 끝나면 스피너가 지워지고 상자가 `╰ ✓ <name>  …stats`로
  닫힙니다.
- **파이프 / 리디렉션:** 스피너 없음. 이벤트를 도착하는 대로 `│ ` 레일 뒤에 출력합니다. `ToolUse`(`▸ tool · server`와
  매개변수), `Skill`, `Status`, `McpNotification`, `Retry`, `Error`가 보입니다. assistant 텍스트, thinking, cost 이벤트는
  여기에 출력하지 않으며, 실패한 도구 호출은 단계별·합계 통계의 `⚒N ✗F` 개수에 나타납니다.

색상과 회계 열을 생략한 요약 실행:

```text
workflow · my-workflow

╭ spec
│ ▸ shell · octofs
╰ ✓ spec  2.1s  · 1240 tok  · ⚒3

╭ developer  [1/3] refine
╰ ✓ developer  8.4s  · 3208 tok  · ⚒12

╭ tester  [1/3] refine
╰ ✓ tester  3.2s  · 1450 tok  · ⚒2
· loop 'refine' exit at iteration 1

╭ evaluator
╰ ✓ evaluator  1.8s  · 890 tok  · ⚒0

total · 15.5s  · 6788 tok  · ⚒17
```

- 병렬 하위 단계는 실시간 이벤트를 표시하지 않으며, 블록이 끝나면 각각 결과 한 줄을 출력합니다.
- 헤더는 `workflow · <name>`이며, 실제 바닥글에는 지속 시간, 합산 회계, 토큰, 도구 수가 있습니다.
- 루프 안에서 상자 제목은 `[i/max] <loop-name>` 접미사를 가집니다.
- 실패한 시도는 `╰ ✓ …` 대신 `╰ ✗ <name>  <reason>`으로 닫힙니다.
- `⚒N` 기호는 도구 호출 수이며, 실패 시 `⚒N ✗F`(F = 실패 도구 호출)가 됩니다.

**숫자의 출처.** 통계는 `octomind run --format jsonl`이 내보내는 JSONL 스트림에서 옵니다. 비용, 토큰 합계, 이벤트별
도구 추적입니다. 단계별 `cost`, `input_tokens`, `output_tokens`는 `cost` 이벤트 페이로드에서 오며, **표시하는 토큰
합계는** `input + output`이 *아니라* 실행이 보고한 세션 전체 합계인 `session_tokens`입니다. 도구 수는 실시간 집계하여
`ToolUse` 이벤트마다 `⚒N`, 실패 `ToolResult`마다 `✗F`가 늘어납니다. 지속 시간은 하위 프로세스의 벽시계 시간입니다.
바닥글은 모든 단계의 지속 시간, 비용, 토큰, 도구 수를 합산합니다.

> **연속 세션 단계는 호출별 증분을 보고합니다.** `session = "continue"` 단계의 하위 프로세스는 재개할 때마다(루프 반복이나 재시도) *누적* 세션 비용/토큰을 보고합니다. Octomind는 해당 단계의 세션이 이미 보고한 만큼을 빼서 단계 줄과 바닥글 합계가 이전에 보고한 세션 지출을 다시 세지 않게 합니다. 그렇지 않으면 N회 반복 루프가 비용을 약 N배(복리로) 과다 계산합니다. 새 단계와 병렬 단계는 호출마다 새 세션이며 그대로 보고합니다.

## 기계 판독 출력: JSONL 형식

일반 실행은 stdout에 아무것도 쓰지 않으며 stderr에서 지켜보도록 되어 있습니다. 워크플로 결과를 프로그램으로 소비하려면
`--format jsonl`을 넘깁니다.

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
```

그러면 stdout에 줄바꿈 구분 JSON이 나옵니다.

- 순차 단계는 완료 시 `assistant` 이벤트 하나를 냅니다:
  `{"type":"assistant","content":"…","step":"<step-name>","session_id":""}`. 순차 마지막 단계의 `assistant` 이벤트가
  최종 결과입니다. 실행이 병렬 블록에서 끝나면 마지막 이벤트에는 마지막 하위 단계 출력만 있으므로, 결합 결과 하나가
  필요하면 순차 집계 단계를 추가하십시오. 모든 병렬 가지가 합류한 뒤 하위 단계마다(하위 단계 이름 키) 누적 출력의 이벤트를
  하나씩 냅니다. 블록 수준 집계와 동적 `match` 블록의 루프 변수는 내지 않습니다.
- 워크플로 성공 완료 시, 합산 합계(`session_tokens`, `session_cost`, 입력/출력/캐시/추론 토큰 내역)의 마지막 `cost`
  이벤트 하나를 냅니다. `session_id`는 비어 있습니다. 워크플로에는 재개 가능한 단일 세션이 없습니다.
- `workflow_report` 이벤트는 같은 합계와, 모델을 실행하는 단계마다 파일 순서대로 `{"name", "cost", "tokens", "result"}` 항목을 담습니다.
  단계가 시작되거나 끝날 때, 지출이 늘어나는 동안 5초마다, 그리고 실행이 어떻게 끝나든 마지막에 한 번 출력합니다. 마지막 이벤트는 종료
  이유도 알립니다(`end_reason`: `finished`, `failed`, `cost_limit`, `canceled`). `result`는 `pending`, `running`, `ok`, `failed`, `canceled`,
  `cost_limit`, `skipped` 중 하나입니다. 여러 번 실행한 단계는 실패한 시도까지 합산합니다. 비용은 항상 숫자입니다. 가격을 모르는 요청은
  `0`으로 계산하며, 그때 이벤트와 단계에 `unpriced: true`가 담깁니다.

SIGTERM이나 SIGINT를 받으면 워크플로는 단계를 멈추고 `workflow_report` 이벤트를 출력한 뒤 그 시그널로 종료합니다. 단계가 멈출 때 실행 중이던 요청은 세지
않습니다. 잘못된 파일처럼 시작 전에 실패한 워크플로는 이벤트를 출력하지 않습니다.

두 모드 모두 단계 진행은 stderr로 갑니다. 실제 실행에서는 `jsonl`만 stdout에 결과 이벤트를 냅니다. `--format`은
`plain`(기본값)과 `jsonl`만 받습니다.

## 세션 안에서 실행

세션에서 tap 워크플로를 시작하는 방법은 두 가지입니다. 둘 다 입력을 stdin으로, 세션 환경과 함께
`octomind workflow <name> --format jsonl`을 실행하고 마지막 단계의 `assistant` 텍스트를 반환합니다.

- `/workflow`는 설치한 tap 워크플로를 나열하고, `/workflow <name>`은 해당 정의를 보여 줍니다. `/workflow <name> <input…>`은
  실행하며, 끝날 때까지 명령이 반환되지 않습니다. 이름 뒤의 모든 것이 그대로 입력입니다.
- `tap` 도구: `tap(action="workflow", name="<name>", input="…")`은 백그라운드 tap 실행으로 돌리고 결과를 에이전트
  답처럼 세션 inbox에 주입합니다. 이름 없는 `tap(action="workflow")`는 나열하고, `tap(action="stop", session=<id>)`는
  실행 중인 것을 종료합니다. [MCP 도구](07-mcp-tools.ko.md#tap-도구-tap의-에이전트-실행)를 참고하십시오.

여기서는 tap 워크플로만 이름으로 해석합니다. 로컬 TOML 경로는 CLI 전용 기능입니다.

## 실행 계획 확인

`octomind workflow myflow.toml --dry-run`은 파일을 검증하고, 실행 그래프를 해석해, 계획을 **stdout**에 출력합니다. (그
계획이 *기본* 실행이 내는 유일한 stdout이며, `--format jsonl`은 추가로 단계별 `assistant` + `cost` 이벤트를
스트리밍합니다. 위 참고.) `octomind run` 프로세스를 생성하지 않고 stdin을 읽지 않습니다(검증은 stdin 단계 전에 실행하고
`--dry-run`은 직후 반환). 토큰 비용을 내기 전에 워크플로를 점검하는 데 사용하십시오.

```bash
octomind workflow myflow.toml --dry-run
```

## 모범 사례

1. **프롬프트는 한 가지에 집중하십시오.** 각 단계는 자체 세션이므로 여러 단계 작업을 한 단계에 몰아넣지 마십시오.
2. **refine 루프에는 `session = "continue"`를 쓰십시오.** 프롬프트를 이전 단계 출력으로 대체하기 때문에 생성/테스트
   루프가 동작합니다.
3. **`max_iterations`를 설정**해 루프 반복을 제한하고, `max_cost`와 단계별 시간 제한을 추가 통제로 쓰십시오.
4. 단계가 외부 의존성에서 멈출 수 있으면 **`timeout`을 설정**하십시오.
5. **변경 전마다 `--dry-run`** 으로 해석 안 된 변수와 오타를 잡으십시오.
6. 워크플로 단계가 해석 역할을 재정의해야 할 때만 `model`을 설정해 **단계 모델을 의도적으로 고르십시오**.
7. **합계를 지켜보십시오.** 워크플로 비용이 예상보다 크면 stderr의 단계별 통계에서 어느 단계인지 확인할 수 있습니다.
8. **그래프 노드는 최상위에 두십시오.** 깊은 중첩 문법 대신 기존 병렬, 루프, 조건 블록을 간선으로 조합하십시오.

## 범위 밖

의도적으로 지원하지 않습니다(셸 조합을 쓰거나 `octomind run`을 직접 호출하십시오).

- `--var key=value` CLI 변수 주입(stdin이 유일한 입력)
- `default.toml` 안의 워크플로 정의(외부 파일만)
- 워크플로 세션 이름의 호출 간 자동 재사용
- 전용 워크플로 아티팩트 필드(단계는 여전히 도구로 파일을 쓸 수 있음)

## 자주 묻는 질문

**stdout이 왜 비어 있나요?** `--format jsonl`을 쓰십시오. 두 채널을 따로 캡처하려면:

```bash
printf '%s\n' 'Summarize the deployment status' | octomind workflow myflow.toml --format jsonl > result.jsonl 2> progress.log
```

**그래프에서 변수가 왜 실패하나요?** 생산자가 선택 경로에서 소비자보다 먼저 실행해야 합니다. 그래프 모드에서는 파일 순서만으로
사용 가능 여부가 정해지지 않습니다.

**루프가 왜 성공 없이 멈췄나요?** `max_iterations`에 도달하면 경고를 내고 최신 출력을 유지합니다. 평가자 프롬프트에 종료
표시를 명시하고 판정을 확인하십시오.

**dry-run은 통과했는데 실행은 왜 실패했나요?** dry-run은 구조를 검사할 뿐 역할을 실행하거나, 자격 증명을 확인하거나, 단계의
`workdir` 존재를 검증하지 않습니다. 이름 있는 tap 워크플로를 해석하기 위해 가져올 수는 있습니다.

## 검증

사전 검사(모두 단계 실행 전에 확실히 실패):

- 파일이 존재하고 TOML이 유효.
- 단계 이름이 파일 전체에서 고유.
- `'input'`은 예약(단계 이름을 `input`으로 할 수 없음).
- 모든 `{{var}}`는 `input`, 내장 자리표시자(`{{DATE}}`, `{{CWD}}`, `{{CONTEXT}}`, `{{GIT_STATUS}}`,
  …), 선언한 출력 중 하나를 참조. 순서 워크플로는 생산자가 선언 순서상 앞에 있어야 하며, 그래프 워크플로는 선택 경로가
  생산자 실행 전에 소비자에 도달하면 런타임에 실패.
- 정적 `parallel` 단계는 하위 단계 2개 이상. `loop`은 하위 단계 1개 이상 + `exit_when`. `conditional`은
  `condition`과 `on_match` / `on_no_match` 중 하나 이상.
- `matches`의 정규식 패턴이 컴파일됨.
- 단계에 지정한 `model`은 빈 문자열이 아니어야 함.
- `max_cost`를 설정하면 양의 유한 수.
- 그래프 모드에는 `entry`, `max_transitions >= 1`, 간선 하나 이상이 필요. 모든 간선 대상은 존재하거나 `$end`. 모든
  노드는 도달 가능하고 마지막 무조건 경로가 정확히 하나. `$end`로 가는 경로가 하나 이상 도달 가능해야 함.
- `count`는 병렬 하위 단계에만 있고 2 이상.
- `min_success`를 설정하면 1과 블록 총 복제 수 사이. `max_parallel`을 설정하면 1 이상.
- `max_iterations`는 1 이상.
- `match`가 있는 병렬 블록(동적): `source`가 사용 가능한 출력을 지목하고, 정규식이 컴파일되고, 하위 단계가 **정확히
  하나**이며, 템플릿에 `count`를 쓰지 않음. `min_success`(설정 시)는 1 이상.

## 소스 참고

- [CLI](../../src/commands/workflow.rs)
- [워크플로 TOML 필드](../../src/workflow/schema.rs)
- [검증](../../src/workflow/validate.rs)
- [라우팅, 세션, 회계](../../src/workflow/run.rs)
- [자식 프로세스와 환경](../../src/workflow/proc.rs)

## 함께 보기

- [명령과 에이전트](10-commands-and-layers.ko.md)
- [구조화 출력](11-structured-output.ko.md)
- [가드레일](18-guardrails.ko.md)
- [Tap 시스템](../integration/04-tap-system.ko.md)
