# 세션: 에이전트 대화 재개와 유지

터미널에서 Octomind AI 에이전트 대화를 시작하고, 재개하고, 살펴보며, 여러 실행에 걸쳐 유지합니다. 파이프 실행,
백그라운드 작동, 저장 설정, ACP와 WebSocket 클라이언트의 진입점도 다룹니다.

## 세션 시작

```bash
# Default agent (assistant)
octomind run

# A tap agent from the registry
octomind run developer

# Read-only session: only tools marked read-only run
octomind run developer --readonly

# Named session
octomind run --name feature-auth

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6
```

인수가 없으면 `octomind run`은 설정한 `default`(`assistant`)를 사용합니다. 이름은 설정의 역할을, 없으면 그 이름의 tap
에이전트를 가리킵니다. `developer`는 `developer` 에이전트를 시작합니다. tap 에이전트와 같은 이름의 설정 역할이
우선합니다. 태그는 네임스페이스의 기본 에이전트 `<namespace>`(`developer`) 또는 비공개 tap의 변형
`<namespace>:<variant>`(`acme:reviewer`)이며, `<namespace>:default`는 기본 에이전트입니다.

## 읽기 전용 세션

`octomind run <name> --readonly`(와 `octomind acp <name> --readonly`)는 MCP `readOnlyHint` 주석이 true인 도구만
제공하고 실행할 수 있는 세션을 시작합니다. 힌트가 없는 도구는 변경 가능으로 간주하며, 셸 실행기는
`readOnlyHint: false`를 선언하므로 이 세션에는 셸이 없습니다. 위임할 수 없고 `/run`과 `/workflow`는 거부합니다. 직접
설정한 스크립트(가드레일 훅, 검증기, 파이프, 스킬 `validate` 스크립트, 플러그인)는 여전히 실행합니다. 이 모드는 모델이 호출할 수 있는 도구를
제한할 뿐 그 스크립트는 제한하지 않습니다. code mode에서는 카탈로그에 읽기 전용 도구만 있습니다.

모드는 세션 수명 동안 고정되며, 플래그 유무와 관계없이 재개할 때 복원합니다. 쓰기 가능한 세션을 재개하면서
`--readonly`를 넘기면 그때부터 읽기 전용이 됩니다.

## 세션 재개

```bash
# Resume by name
octomind run --resume feature-auth

# Resume most recent
octomind run --resume-recent

# Pick a recent session interactively
octomind run --resume
```

선택기에서 Enter를 누르면 선택한 세션을 재개합니다. Esc를 누르면 세션을 시작하지 않고 정상 종료합니다. 세션 로그를
만들거나 모델에 요청을 보내지도 않습니다. 저장된 세션이 없으면 `--resume`은 바로 새 세션을 시작합니다.

`--name feature-auth`는 세션이 이미 있으면 재개합니다. 태그를 명시하지 않으면 재개한 세션은 저장된 역할을 유지하고,
명시한 태그는 다른 역할을 선택합니다. `--resume-recent`는 현재 작업 디렉터리의 세션을 검색합니다. 인수 없는
`--resume`에는 대화형 터미널이 필요하며 스크립트는 세션 이름을 제공해야 합니다.

저장한 세션을 페이지당 15개씩 나열합니다.

```text
/list
/list 2
```

대화 중에 새 세션을 시작합니다.

```text
/new
/new Auth Refactor
```

`/new Auth Refactor`는 새 세션에 표시 제목을 붙입니다. `--resume`이나 `send`가 쓰는 이름을 바꾸지 않고 현재 세션의
제목을 바꾸려면 `/rename`을 사용하십시오. 인수가 없으면 제목을 지웁니다.

```text
/rename Auth Refactor
/rename
```

## 출력 형식

| 모드 | 동작 |
|------|----------|
| 대화형(`--format` 없음, TTY) | 색상, 마크다운, 애니메이션이 있는 터미널 세션 |
| `--format plain` | stdin에서 프롬프트를 읽어 비대화형 실행. 파이프 stdin은 비대화형 렌더링 선택 |
| `--format jsonl` | TTY와 관계없이 비대화형으로 실행하고 항상 구조화 JSON Lines를 내보냄. 자동화에 적합. |

위치 인수로 넘기지 말고 비어 있지 않은 프롬프트를 파이프하십시오.

```bash
printf '%s\n' 'Explain the authentication module.' | octomind run developer --format plain
printf '%s\n' 'List the project entry points.' | octomind run --format jsonl > session-events.jsonl
```

파이프 stdin은 `--format` 없이도 비대화형 작동을 선택합니다. JSONL은 단일 JSON 결과가 아니라 이벤트 스트림입니다. plain
모드의 터미널 감지는 stdin을 사용하며 무조건 색상을 제거하는 플래그가 아닙니다.

스키마로 제한한 최종 응답은 [구조화 출력](11-structured-output.ko.md)의 `--schema` 예를 참고하십시오.

## 데몬 모드

세션을 백그라운드에 살려 두어 다른 프로세스가 메시지를 주입할 수 있게 합니다.

```bash
printf '%s\n' 'Wait for further instructions.' | \
  octomind run --name ci-watcher --daemon --format jsonl > ci-watcher.jsonl 2> ci-watcher.err &
```

`octomind send`로 메시지를 보냅니다.

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Summarize your progress."
```

셸의 `&`가 이 프로세스를 백그라운드로 보내고, `--daemon`은 턴 후에도 수신을 유지합니다. 보내기 전에 시작이 끝날 때까지
기다리십시오. 성공한 `send`는 메시지 전달을 확인할 뿐 모델 작업의 완료가 아닙니다. 데몬 모드에서도 비 TTY stdin에는
프롬프트가 있어야 하며, `/dev/null`은 빈 입력 오류를 냅니다.

터미널 stdin에서는 `--daemon --format jsonl`이 초기 프롬프트 없이 시작할 수 있습니다. 터미널에서 `--format` 없는
`--daemon`은 대화형 입력 경로로 들어갑니다. 무인 사용에는 위의 명시적 파이프 예를 권장합니다.

웹훅 연동은 [데몬과 훅](../integration/03-daemon-and-hooks.ko.md)을 참고하십시오.

## 세션 명령

Octomind는 아는 슬래시 명령을 실행합니다. `/done`, `/run`, `/prompt` 같은 일부는 모델을 호출할 수 있습니다.
CLI에서 알 수 없는 명령은 일반 입력으로 모델에 전달됩니다. 각 명령의 인수는
[세션 명령 레퍼런스](../reference/02-session-commands.ko.md)를 참고하십시오.

| 영역 | 명령과 구체적 예 |
|---------|--------------------------------|
| 수명 주기 | `/help`, `/exit`, `/quit`, `/clear`, `/list 2`, `/new Auth Refactor`, `/rename Auth Refactor` |
| 모니터링 | `/status`, `/info`, `/report`, `/loglevel debug` |
| 모델과 동작 | `/model octohub:auto`, `/role assistant`, `/effort high`, `/prompt` |
| 컨텍스트와 압축 | `/done`, `/context tool`, `/context large` |
| 답장 | `/reply`, `/reply 2`, `/reply parser fix`, 프롬프트 줄 시작의 `>` |
| 미디어와 클립보드 | `/image screenshot.png`, `/video demo.mp4`, `/copy all` |
| 도구와 계획 | `/mcp`, `/run`, `/plan`, `/skill`, `/schedule` |
| 계정, 학습, 보기 | `/usage`, `/login`, `/share`, `/analyze`. Besydr 플러그인이 있으면 `/learning list`도 |

`/?`는 `/help`의 별칭입니다.

`/status`는 활동 대시보드입니다. 기본 보기는 에이전트, MCP 백그라운드 작업, 명령 모니터 중 활성 항목만 간결하게
보여 줍니다. 전체 범주 보기는 `/status agents`, `/status monitors`, `/status jobs`를 사용하십시오. 상태는 현재
프로세스와 세션 범위입니다.

예를 들어 사용 가능한 도구, 현재 계획, 백그라운드 활동을 확인합니다.

```text
/mcp
/plan
/status agents
/status monitors
/status jobs
```

인수 없는 `/run`, `/prompt`, `/skill`, `/schedule`은 사용 가능한 항목을 나열합니다. `/plan`은 계획을 보여 주며, 계획은
플러그인만 바꿀 수 있습니다. `/share`는 링크로 볼 수 있게 로그를 업로드합니다. `/analyze`는 localhost에서 브라우저
뷰어로 로그를 제공하므로 아무것도 업로드하지 않습니다.

`/workflow`는 tap 워크플로를 나열하고, `/workflow <name> <input>`은 하나를 실행합니다. 입력을 stdin으로 넣어
`octomind workflow <name> --format jsonl`을 셸로 실행하고 마지막 단계의 출력을 반환합니다. 파일 형식과 CLI 예는
[워크플로](09-workflows.ko.md)를 참고하십시오.

## 답변의 일부에 답하기

`/reply`로 이전 assistant 답변에 항목별로 답합니다. 그 답변을 마크다운 인용으로 넣고 다음 프롬프트를 시작합니다.
필요 없는 줄을 지우고 아래에 답을 입력하십시오.

```text
/reply
```

프롬프트는 예를 들어 정리 후 다음과 같습니다.

```text
> Fixed the parser and added a regression test.
> Should I also update the CLI docs?

Yes, update the docs too.
```

`/reply 2`는 최신 앞의 답변을, `/reply parser fix`는 그 단어를 포함한 최신 답변을 인용합니다. `/reply ` 뒤에 Tab을
누르면 메뉴에서 고를 수 있습니다. 각 행은 답변을 보낸 시각, 길이, 시작 부분을 보여 주므로 번호가 아니라 내용으로
고릅니다.

답변 전체가 아니라 한 줄씩 인용하려면 프롬프트 줄 시작에 `>`를 입력하십시오. 메뉴가 최근 답변의 줄을 최신순으로
나열합니다. 단어를 입력해 좁히고 Enter로 강조한 줄을 넣습니다. 다음 줄은 `>`를 다시 입력한 뒤 답을 작성하십시오. Esc는
메뉴를 닫습니다. 전체 동작은 [`/reply`](../reference/02-session-commands.ko.md#reply-nwords)를 참고하십시오.

## 비용 모니터링

토큰 사용과 지출을 추적합니다.

```text
/info
/report
```

`/info`가 보여 주는 것:

- 토큰 수(입력, 출력, 캐시, 추론)
- 누적 세션 비용. `/report`가 상세 사용 내역을 제공
- 지난 24시간, 지난 7일, 이번 달(달력 기준)에 세션이 쓴 비용과 토큰
- 추정 캐시 절약
- 도구별, 응답별, 요청(입력)별, 압축별 토큰 평균(각각 0이 아닐 때만 표시)
- 캐시 마커 통계(system / tool / content 마커, 캐시되지 않은 토큰)
- 압축 통계(압축이 일어난 경우)
- 요청/턴 시간, 그리고 상태 요청에 응답한 플러그인마다 한 블록의 행

플러그인의 자체 모델 호출 내역도 세션 비용 기록의 `supervisor_accounting`에 저장합니다.

USD 임계값을 설정하려면 테이블 헤더보다 앞에서 이 루트 키를 편집하십시오(둘 다 기본 `0.0`, 비활성).

```toml
max_session_spending_threshold = 5.0
max_request_spending_threshold = 1.0
```

세션 임계값은 터미널 사용자에게 계속할지 묻고, 수락하면 체크포인트를 초기화합니다. 파이프 입력과 ACP/WebSocket은
자동으로 거절합니다. 요청 임계값은 현재 요청의 추가 작업을 멈춥니다. 이 검사는 기록된 지출을 사용하므로, 다음 검사 전에
제공업체 호출이 임계값을 넘을 수 있습니다.

## 인간 시간과 에너지

`/report`는 세션이 *당신*에게 든 비용, 즉 근무표에서 차지한 시간과 소모한 정신 에너지도 추정합니다.
`/report day`, `/report week`, `/report month`는 현지 자정, 월요일, 매월 1일 이후의 대화형 CLI 세션을 일별·
프로젝트별로 합산합니다. 현재 프로젝트만 세려면 `here`를 붙이십시오.

```text
/report
/report day
/report week here
/report month
```

요청별로 `human`은 요청이 당신을 차지한 시간, `DHE`는 딥 워크 시간 환산 에너지(1 DHE는 AI 이전의 집중 코딩 한
시간. 하루 예산은 4 DHE), `lines`는 실행이 바꾼 줄 수, `read`는 다음 메시지를 보내기 전에 그 읽기 시간 중 쓴 비율입니다.
마지막 답은 `unread`입니다. 표 아래 줄은 시간을 코드 리뷰, 대화/동작 확인, 대기로 나누고 경고 플래그를 나열합니다.

### 숫자가 두 개인 이유

에이전트가 코드를 쓰면 당신의 일은 작성에서 지정과 리뷰로 옮겨 가고, 시간은 노력의 좋은 대리 지표가 아니게 됩니다.
에이전트 출력 리뷰 한 시간은 직접 코딩 한 시간보다 더 소모하고, 에이전트를 기다리는 한 시간은 훨씬 덜 소모합니다.
근무표에는 시간(**time**)이, 업무량 한도에는 소모(**energy**)가 필요합니다. 하루에 8시간이 기록돼도 에너지는 정오에
일일 예산에 도달할 수 있습니다.

여기서 자기 보고는 믿기 어렵습니다. 무작위 시험의 개발자들은 AI를 쓰며 19% 느려졌는데도 20% 빨라졌다고
믿었습니다(METR 2025). 그래서 두 숫자는 묻는 대신 세션 로그에서 계산합니다.

### 시간 추정 방법

실제 사용자 메시지마다 턴이 시작됩니다. 에이전트 실행은 다음 입력 전의 마지막 assistant나 도구 메시지까지 지속됩니다.
슬래시 명령과 주입된 system 메시지는 턴이 아닙니다.

1. **턴 추정.** 이전 실행의 보이는 텍스트를 분당 238단어로 읽고(Brysbaert 2019), 바뀐 줄을 분당 6.7줄(시간당 약
   400줄, Cohen 2006)로 리뷰하고, 입력을 분당 52단어로 타이핑하는(Dhakal et al. 2018) 시간에 `think_overhead_min`을
   더합니다.
2. 입력 전 **활성 시간**은 이전 실행이 끝난 후의 간격이며 `deliberation_factor` × 추정으로 제한합니다. 더 긴 간격은
   자리를 비웠거나 다른 일을 했다는 뜻이고, 짧은 간격(붙여넣은 입력)은 짧게 남습니다. 세션의 첫 입력은 세션을 연
   시점부터 잽니다. 마지막 실행 뒤에는 텍스트 읽기 시간을 더합니다. 답 직후 `/report`를 실행할 때 이미 포함되며,
   바뀐 줄은 다음 메시지까지 `unread`로 남습니다.
3. **겹침.** 주의력은 단일 스레드입니다. 병렬 세션의 활성 구간이 겹치면 그 분은 세션 사이에 똑같이 나눕니다.
4. **대기.** 실행이 진행 중인데 어디에도 활성 구간이 없는 시간은 대기로 세지만, 그 세션에 대한 마지막 입력 후
   `attention_window_min` 동안만입니다. 긴 자율 실행은 시작과 리뷰만큼의 비용이며 전체 지속 시간이 아닙니다. 둘 다
   없는 시간은 유휴이며 세지 않습니다.

세션의 시간은 활성 분과 대기 분의 합이며, 하루 합계는 같은 분을 두 번 세지 않습니다. 에너지 예산과 플래그가
일 단위이므로 기간은 날짜별로 계산합니다. 프로젝트는 세션 이름(`YYMMDD-<project>-HHMM-<id>`)의 디렉터리 이름이며,
커스텀 `--name`으로 시작한 세션은 그 자체가 프로젝트입니다.

### 코드 리뷰인지 동작 확인인지

무엇을 읽었는지는 가정하지 않고 측정합니다. 다음 메시지 전 시간은 먼저 에이전트 텍스트 읽기, 결정, 타이핑(
`deliberation_factor` 여유 포함)에 쓰이고, 남는 시간만 바뀐 코드를 읽은 것으로 셉니다(시간당 400줄 속도까지). 큰 변경
뒤의 짧은 답장은 **동작 확인**(결과를 믿거나, 실행해 보거나, 요약만 읽음)이며 낮은 `read`를 보이고, 긴 것은
**코드 리뷰**이며 최대 100%를 보입니다. 어느 쪽이었는지는 당신이 압니다. 보고서는 두 부분을 나란히 보여 주며, 동작
확인을 택했다고 플래그를 달지 않습니다.

### 에너지 추정 방법

코드 읽기 분은 `review_weight`, 대화·사양 작성·동작 확인은 1, 지켜보며 대기는 `wait_weight` 가중치입니다.
10분 휴식 없이 병렬 세션을 전환할 때마다 `switch_cost_dhe`가 듭니다.

리뷰가 작성보다 무거운 이유는 출력 검증이 경계 작업이기 때문입니다. 15–30분 안에 탐지력이 떨어지고, 수동적이 아니라
힘들고 스트레스가 큽니다(Mackworth 1948; Warm, Parasuraman & Matthews 2008). 자동화 시스템 감시는 직접 하는 것보다
어려운 경우가 많습니다(Bainbridge 1983). 생성형 AI는 노력을 생산에서 검증으로 옮기고(Lee et al. 2025), AI 코딩
어시스턴트 작업에서 쌓이는 스트레스와 피로를 검증 부하가 일부 설명하며(When Help Hurts, CHI 2026), 역량을 넘는 AI
도구 감독은 별도의 정신 피로("AI brain fry", Bedard et al. 2026)를 낳습니다.

4 DHE 예산은 최상위 수행자가 의도적 연습에서 하루 약 4시간을 유지한다는 결과를 따릅니다(Ericsson, Krampe &
Tesch-Römer 1993). 기본 가중치에서는 사양 작성 1.5시간과 리뷰 1.25시간이면 도달합니다.

### 플래그

| 플래그 | 표시 조건 | 근거 |
|------|------------|-------|
| `rubber-stamp`(행) | 실행이 50줄 이상 바꿨고 다음 메시지가 에이전트 텍스트를 읽고 답하는 데 드는 시간의 30% 미만에 옴 | 작업이 진행될수록 에이전트 출력에 대한 관여가 줄어듦(Catalan et al. 2026) |
| 깊은 블록 | 10분 휴식 없이 이어진 활성 구간이 90분 초과 | 60–90분 리뷰 세션(Cohen 2006). 10분 휴식이 쌓인 스트레스를 초기화(Microsoft WorkLab 2021) |
| 예산 초과 | 에너지가 4 DHE 초과 | Ericsson, Krampe & Tesch-Römer 1993 |

rubber-stamp는 동작 확인이 아닙니다. 요약조차 읽기 전에 큰 변경을 승인했다는 뜻이며, 피로가 버그를 내보내는 때입니다.

### 보정

읽기·리뷰·타이핑 속도와 플래그 임계값은 고정 연구값입니다. 여섯 개의 `[timing]` 키([설정
레퍼런스](../reference/03-config-reference.ko.md#timing) 참고)는 사람별로 맞추도록 한 출발 추측입니다.

1. 5–10 근무일 동안 작업이 바뀔 때마다 타이머를 전환해 작업별 시간을 손으로 기록하고, 하루 끝 피로 점수(NASA-TLX
   또는 1–10 평가)를 남기십시오.
2. `/report day`의 세션 시간이 기록과 맞을 때까지 `think_overhead_min`, `deliberation_factor`,
   `attention_window_min`을 맞추십시오. 작업별 오차 중앙값 15% 이내를 목표로 합니다.
3. 대화와 사양 가중치는 1로 두고 `review_weight`, `wait_weight`, `switch_cost_dhe`를 피로 점수에 맞추십시오.

### 한계

- 세션 밖의 일(문서 읽기, IDE 리뷰, 회의)은 보이지 않습니다.
- 바뀐 줄은 줄 ID 편집기(octofs `text_edit`, `batch_edit`)가 보고하는 에이전트 자체 편집의 행입니다. 셸의
  `git diff`처럼 에이전트가 읽기만 한 diff는 세지 않고, `shell`로 쓰거나 통째로 만든 파일은 보이지 않습니다.
- 읽기·타이핑 속도는 모집단 평균이며, 복잡한 코드는 시간당 400줄보다 느리게 읽힙니다.
- `/report day`는 사람이 대화형 CLI로 조작한 세션만 셉니다. tap 실행, 워크플로 단계, 일회성 `octomind run`
  프롬프트, ACP/WebSocket 세션은 프롬프트가 다른 에이전트에서 오는 경우가 많아 제외합니다. 그래서 ACP 편집기에
  타이핑하는 사람도 빠집니다. 이 표시가 생기기 전에 마지막으로 사용한 세션도 제외합니다.
- 에너지 가중치는 측정이 아니라 가설이며, 하나의 숫자가 집행 기능 부하(리뷰, 사양)를 다른 종류의 피로와 합칩니다.
- 추정은 자기 보고와 팀 규범용입니다. 분 단위 감시에 쓰면 행동이 바뀌고 측정한다고 주장하는 것을 더는 측정하지
  못합니다.

### 참고 문헌

- Bainbridge, L. (1983). Ironies of automation. *Automatica*, 19(6), 775–779.
- Bedard, J., Kropp, M., Hsu, M., Karaman, O. T., Hawes, J., & Kellerman, G. R. (2026, March). When using AI leads to
  "brain fry". *Harvard Business Review*. <https://hbr.org/2026/03/when-using-ai-leads-to-brain-fry>
- Brysbaert, M. (2019). How many words do we read per minute? A review and meta-analysis of reading rate. *Journal of
  Memory and Language*, 109, 104047.
- Catalan, C. R., Dizon, L. M., Monderin, P. N., & Kuang, E. (2026). "I'm not reading all of that": Understanding
  software engineers' level of cognitive engagement with agentic coding assistants. CHI 2026 Workshop on Tools for
  Thought. <https://arxiv.org/abs/2603.14225>
- Cohen, J. (2006). *Best Kept Secrets of Peer Code Review*. SmartBear Software (Cisco case study).
- Dhakal, V., Feit, A. M., Kristensson, P. O., & Oulasvirta, A. (2018). Observations on typing from 136 million
  keystrokes. *CHI 2018*.
- Ericsson, K. A., Krampe, R. T., & Tesch-Römer, C. (1993). The role of deliberate practice in the acquisition of expert
  performance. *Psychological Review*, 100(3), 363–406.
- Lee, H.-P., et al. (2025). The impact of generative AI on critical thinking: Self-reported reductions in cognitive
  effort and confidence effects from a survey of knowledge workers. *CHI 2025*.
- Mackworth, N. H. (1948). The breakdown of vigilance during prolonged visual search. *Quarterly Journal of Experimental
  Psychology*, 1(1), 6–21.
- METR (2025). Measuring the impact of early-2025 AI on experienced open-source developer productivity.
  <https://arxiv.org/abs/2507.09089>
- Microsoft WorkLab (2021). Research proves your brain needs breaks.
- Warm, J. S., Parasuraman, R., & Matthews, G. (2008). Vigilance requires hard mental work and is stressful. *Human
  Factors*, 50(3), 433–441.
- When help hurts: Verification load and fatigue with AI coding assistants (2026). *CHI 2026*.
  <https://doi.org/10.1145/3772318.3791176>

## 모델과 동작 조정

몇 가지 명령은 전역 설정을 건드리지 않고 런타임 설정을 바꿉니다.

- `/model <provider:model>`은 활성 모델을 바꾸고 **세션 파일에 저장**하므로 재개할 때 복원합니다. 전역 설정은 바꾸지
  않습니다.
- `/effort <level>`은 세션의 추론 강도(`none`, `low`, `medium`, `high`, `xhigh`, `max`)를 설정하고 세션 파일에도 저장합니다.
  설정 필드 `reasoning_effort`에 해당하며 thinking이 없는 모델은 무시합니다. [설정](03-configuration.ko.md)을
  참고하십시오.
- `/loglevel <none|info|debug>`는 실행 중 세션의 로그 상세도만 바꿉니다. 세션 파일이나 전역 설정에는 **저장하지
  않습니다**.

```text
/model octohub:auto
/effort high
/loglevel debug
```

## 멀티모달(비전)

AI 분석용 이미지를 첨부합니다.

```text
/image screenshot.png
Explain the error shown in this screenshot.
```

존재하는 이미지 경로를 사용하십시오. 시스템 클립보드에 이미지를 복사했다면 경로 없이 첨부합니다.

```text
/image
Describe this image.
```

지원 이미지 형식: PNG, JPEG, GIF, WebP. 5 MiB를 넘는 이미지는 거부하며, 이미지는 1568x1568 안에 맞게 자동으로 크기를
조정합니다.

동영상 첨부:

```text
/video demo.mp4
Summarize the actions in this video.
```

존재하는 동영상 경로를 사용하십시오. `/video`에는 경로가 필요하며, 인수가 없으면 모델 기능 확인 후 아무것도 첨부하지
않습니다. 지원 동영상 형식: mp4, mov, avi, webm, mkv, m4v, 3gp. 100 MiB를 넘는 동영상은 거부합니다. 대화형
`Ctrl+V`는 복사한 동영상 파일이나 클립보드 이미지도 첨부할 수 있습니다.

첨부는 즉시 보내지 않고 **다음** 메시지에 대기시키며, 비전/동영상 지원은 활성 모델에 달려 있습니다. `/model`로 비전
가능 모델인지 확인하거나 전환하십시오.

## 컨텍스트 관리

세션이 커지면 비용을 제어하도록 컨텍스트를 관리하십시오.

| 명령 | 효과 |
|---------|--------|
| `/done` | 컨텍스트 압축 강제. Besydr 플러그인이 있으면 교훈 추출도 시작 |
| `/context` | 현재 컨텍스트 보기(`/context all`과 같음) |
| `/context all` | 모든 메시지 표시 |
| `/context assistant` | assistant 메시지만 표시 |
| `/context user` | user 메시지만 표시 |
| `/context tool` | tool 메시지만 표시 |
| `/context large` | 내용이 UTF-8 1000바이트를 넘는 메시지 표시 |

인식하지 못한 필터는 유효한 필터를 나열하는 오류를 반환합니다.

세션이 커지면 자동 압축도 실행됩니다. [압축](08-compression.ko.md)을 참고하십시오.

```text
/context large
/done
/learning list    # only with the Besydr plugin
```

`/done`은 자동 압축 임계값을 우회하고 세션을 열어 둡니다. Besydr 플러그인이 있으면 교훈 추출은 압축 전 대화록에서
비동기로 실행되며, 학습 목록이 즉시 갱신되지 않을 수 있습니다.

## 프로젝트 지침

`AGENTS.md` 로더와 프로젝트 지침 예는 [설정](03-configuration.ko.md#프로젝트-지침과-템플릿-변수)을
참고하십시오.

## ACP 또는 WebSocket 클라이언트 연결

ACP 클라이언트가 stdio로 이 명령을 실행하도록 설정합니다.

```bash
octomind acp developer --name editor-session
```

ACP는 클라이언트가 요청할 때 세션을 만듭니다. 클라이언트 수명 주기는
[ACP 프로토콜](../integration/02-acp-protocol.ko.md)을 참고하십시오. 클라이언트용 WebSocket 서버를 시작하려면:

```bash
octomind server developer --host 127.0.0.1 --port 8080
```

브라우저 클라이언트는 정확한 origin을 허용해야 합니다. 예:

```bash
octomind server --allow-origin http://localhost:3000
```

세션과 메시지 JSON 페이로드는 [WebSocket 서버](../integration/01-websocket-server.ko.md)를 참고하십시오. 명령 사용 가능
여부와 수명 주기 효과는 전송 계층에 달려 있으며, 이 가이드의 대화형 예는 CLI 대상입니다.

## 세션 저장

세션은 `~/.local/share/octomind/sessions/`(Windows는 `%LOCALAPPDATA%\octomind\sessions\`)에 저장합니다. 각 세션은
추가 전용의 zstd 압축 JSONL 로그 파일 `<session_name>.jsonl.zst`입니다. 각 줄은 대화 메시지, 도구 호출, 비용과 토큰
스냅샷, 압축 마커를 기록하는 독립 zstd 프레임이므로, 파일은 다시 쓰지 않고 세션이 이어질수록 커집니다.

`OCTOMIND_DATA_DIR`은 상위 데이터 디렉터리를 바꿉니다. 런타임 프로세스, 모니터, MCP 연결은 재시작 때 다시 초기화해야
하며, 대화 저장이 실행 중 프로세스를 보존하지는 않습니다.

`octomind run`과 `/new`는 `YYMMDD-<basename>-HHMM-<word>-<word>` 형식으로 `261226-project-1539-red-power` 같은 이름을
생성합니다. `basename`은 작업 디렉터리 이름입니다. 이름을 직접 지정하려면 `--name`을 사용하십시오. 스크립트에서는
반환된 `session_id`를 `--resume`에 전달할 수 있습니다. 이전 형식의 이름도 그대로 사용할 수 있습니다.

세션을 백업하거나 옮길 때는 `sessions/handles/`(할당 카운터)와 `sessions/archive/`(보관 메시지, 색인, 블록 이름
맵)도 포함하십시오. 이는 일회용 캐시가 아니라 영속 상태입니다.

저장한 세션을 살펴보려면 재개한 뒤 로컬 뷰어를 여십시오.

```bash
octomind run --resume feature-auth
```

```text
/analyze
```

`zstd`가 설치되어 있으면 로그를 압축 해제해 텍스트 도구에 넘기십시오(Unix 기본 경로).

```bash
zstd -dc ~/.local/share/octomind/sessions/feature-auth.jsonl.zst
```

## 문제 해결

**응답이 왜 멈췄나요?** `/info`로 기록된 지출, `/status`로 활성 작업을 확인하십시오. 현재 작업을 취소하려면
`Ctrl+C`, 대화형 입력을 종료하려면 `/exit`나 `Ctrl+D`를 사용하십시오.

**`send`가 왜 실행 중인 세션이 없다고 하나요?** 저장된 세션 파일만으로는 부족합니다. 먼저 이름 있는 세션을 시작하거나
재개하고, 초기화를 기다린 뒤 같은 머신/사용자 런타임 환경에서 보내십시오.

**첨부가 왜 거부되나요?** 경로, 크기, 활성 모델의 이미지/동영상 지원을 확인하십시오. 먼저 첨부한 뒤 텍스트를 보내십시오.
첨부만으로는 답을 요청하지 않습니다.

## 함께 보기

- [역할](06-roles.ko.md)
- [세션 명령 레퍼런스](../reference/02-session-commands.ko.md)
- [압축](08-compression.ko.md)
- [데몬과 훅](../integration/03-daemon-and-hooks.ko.md)
