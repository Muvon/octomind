# 예약 AI 에이전트 작업과 시간 지정 메시지

실행 중 세션의 알림, 주기 점검, 후속 작업에는 내장 `schedule` 도구나 `/schedule` 명령을 사용합니다. 대화형 예약, 데몬
운영, 저장한 예약 재개를 다룹니다.

## 시작하기

대화형 세션을 시작하고 알림을 바로 추가합니다.

```bash
octomind run --name project-monitor
```

```text
/schedule add when="in 5m" message="Remind me to check the build" description="Build reminder"
/schedule
```

대화형 CLI 세션에서는 역할을 `tap create`로 만들었거나 전역 `mcp.allowed_tools`가 이 도구를 제외하는 경우가 아니면 `orchestration` 서버의 `schedule`과 `monitor` 도구를
받습니다. 비대화형, ACP, WebSocket 세션은 역할이 허용한 것만 제공하며, 기본 `assistant` tap 에이전트에는 orchestration이
포함됩니다. `/schedule`은 AI가 도구를 호출할 필요 없이 스케줄러에 바로 디스패치합니다.

AI 도구에서 `command="add"`는 `message`가 필요합니다. `when`과 `every`를 모두 빼면 다음 유휴 때 일회성이 기본입니다.
`"10m"` 같은 시간 `every`도 첫 발동을 지정하는 `when`이 필요합니다.

## 후속 작업 예약

다음 기록은 리터럴 셸 명령이 아니라 프롬프트와 AI 도구 인수를 보여 줍니다. 예약 메시지는 세션 inbox(대기 중인 메시지 큐)에 들어가 응답 루프가
처리할 수 있을 때 처리하며, 진행 중 모델 응답을 끊지 않습니다. schedule 출처 메타데이터를 유지하며 활성 사람 작업을 대체하지
않습니다.

### 기본: 다음 유휴에 발동(기본값)

가장 단순한 예약은 시간이 없습니다. 세션이 유휴가 되는 즉시(실행 중 tap이나 분리 셸 job 없음)
발동합니다.

```text
> When you're done with the current work, summarize everything we did today

AI calls: schedule(command="add",
          message="Summarize all changes made in this session today",
          description="Daily summary")

# 'when'/'every' omitted -> defaults to when="idle"
# Fires once the session becomes idle, then is removed
```

### 기본: 시간 알림

```text
> Schedule a reminder in 30 minutes to check the CI build

AI calls: schedule(command="add", when="in 30m",
          message="Check the CI build status and report any failures",
          description="CI build check")

# 30 minutes later, the message fires automatically
# AI processes it: reads CI status, reports results
```

### 시각 지정 예약

```text
> At 3pm, summarize everything we've done today

AI calls: schedule(command="add", when="3:00pm",
          message="Summarize all changes made in this session today",
          description="Daily summary")
```

오늘 그 시각이 이미 지났으면 내일 발동합니다.

### 절대 날짜 시각

```text
> On March 30th at 10am, remind me to deploy the release

AI calls: schedule(command="add", when="2030-03-30 10:00",
          message="Time to deploy the release. Run the deployment checklist.",
          description="Release deployment")
```

### 유휴마다 반복

첫 번째만이 아니라 **모든** 유휴에 발동하려면 `every="idle"`을 씁니다.

```text
AI calls: schedule(command="add", every="idle",
          message="Remind me to commit; remove this schedule once I have committed.",
          description="Commit nudge")
# Re-fires each time the session returns to idle, until removed
```

유휴 예약은 시계 시각과 결합할 수 없습니다. 시간 기반 `when`(예: `"in 5m"`)과 `every="idle"`을 함께 주거나, 시간 기반
`every`와 `when="idle"`을 함께 주면 오류로 거부합니다. 두 필드 모두 idle 키워드를 쓰거나 필요 없는 쪽을 빼십시오.

### 반복 점검

발동마다 모델에게 새 일회성을 만들게 하지 말고 네이티브 반복인 `every`를 쓰십시오.

```json
{
  "command": "add",
  "when": "in 10m",
  "every": "10m",
  "message": "Check the CI build status. Report failures. If the build is finished, list schedules and remove the entry described as CI watch.",
  "description": "CI watch"
}
```

역할에는 CI 서비스를 확인할 수 있는 도구가 필요합니다. 예약은 후속 메시지를 줄 뿐 그 도구를 주지 않습니다. 반복은 안정
ID를 유지하며 삭제하거나 일회성으로 바꿀 때까지 계속합니다. 처리가 밀리면 다음 발동은 놓친 간격을 한꺼번에 몰아 실행하지 않고
건너뜁니다. 모든 반복 작업에 중지 조건을 넣으십시오.

라이브 프로세스 출력에는 타이머 대신 `monitor` 도구를 쓰십시오. [이벤트 기반 에이전트](02-event-driven-agent.ko.md)를
참고하십시오. 분리 셸 job은 이미 inbox로 완료를 전달합니다.

## 예약 관리

`list`가 반환한 ID를 쓰십시오. 이 기록의 ID는 자신의 것으로 바꿀 예시입니다.

```text
> What's scheduled?

AI calls: schedule(command="list")
# Shows all pending entries with IDs, trigger times, and countdown

> Cancel the deployment reminder

AI calls: schedule(command="remove", id="abc12345")

> Push the build check back to 20 minutes

AI calls: schedule(command="edit", id="def67890", when="in 20m")

> Stop the daily standup reminder from repeating, but keep its next firing

AI calls: schedule(command="edit", id="ghi13579", every="none")
# every="none" (or every="off") clears the interval, turning a recurring entry into a one-shot
```

### 직접 제어: `/schedule` 슬래시 명령

같은 작업을 세션 명령으로도 할 수 있어, AI를 거치지 않고 예약을 나열·추가·편집·삭제할 수 있습니다.

```text
/schedule
/schedule add message="summarize what we just did"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup" every="24h" description="daily"
/schedule add every="idle" message="Remind me to commit; remove this schedule once I have committed."
/schedule edit abc12345 when="in 1h"
/schedule edit abc12345 every="none"
/schedule remove abc12345
```

여러 단어 값은 따옴표가 필요합니다(`when="in 1h 30m"`, `message='hello world'`). 전체 레퍼런스는
[세션 명령](../reference/02-session-commands.ko.md)을 참고하십시오.

## 데몬 계속 실행

장시간 자동 워크플로에는 데몬 모드와 결합하십시오. 빠른 시작을 따라 했다면 이름을 재사용하기 전에 대화형 세션을 종료합니다.

```text
/exit
```

```bash
# Keep this process running; send follow-up messages from another terminal.
printf '%s\n' 'Wait for my monitoring instructions.' | \
  octomind run assistant --name project-monitor --daemon --format jsonl
```

그런 다음 `octomind send`로 세션 소켓에 설정 메시지를 보냅니다.

```bash
octomind send --name project-monitor \
  'Schedule a reminder in 30 minutes, repeating every 30 minutes, to review project progress. Stop when I ask.'
```

AI는 `when="in 30m"`, `every="30m"` 항목을 추가할 수 있습니다. `--daemon` 세션은 예약 대기열과 무관하게 살아 있으므로
항목을 무기한 발동합니다. `octomind send`가 실행 중 세션에 도달하는 방식은
[데몬과 훅](../integration/03-daemon-and-hooks.ko.md)을 참고하십시오.

## 영속성과 자주 묻는 질문

**Octomind를 닫은 뒤에도 예약이 실행되나요?** 아닙니다. 예약 변경과 발동은 세션의 압축 `.jsonl.zst` 로그에 가능한 범위에서(실패할 수 있음)
`SCHEDULE_SNAPSHOT`을 씁니다. 재개하면 읽을 수 있는 최신 스냅샷을 복원하지만, 프로세스가 멈춰 있는 동안 작업은 실행되지
않습니다. 이름으로 재개합니다.

```bash
octomind run --resume project-monitor
```

**파이프 실행이 왜 종료되지 않나요?** `--daemon` 없이 비대화형 실행은 예약, 모니터, tap 실행, 분리 셸
job이 남아 있는 동안 기다립니다. 따라서 반복 예약은 무기한 살려 둘 수 있습니다. 대화형 세션과 데몬 실행은 예약 대기열과 무관하게
살아 있습니다. `/schedule`이나 `schedule(command="list")`의 ID로 원치 않는 반복을 제거하십시오.

**`every="10m"`이 왜 거부되나요?** 첫 발동을 위해 `when="in 10m"`을 추가하십시오. 시계 시각을 `every="idle"`과, 또는
`when="idle"`을 시간 간격과 결합하지 마십시오. 하루는 `24h`를 쓰십시오. `1d`, `1w`, `10min`은 유효하지 않습니다.

**유휴 반복이 왜 계속 프롬프트를 보내나요?** 자신의 응답이 정리된 뒤 다시 발동할 수 있습니다. 타이머가 아니라 자율 루프입니다.
제거하거나 `edit ... every="none"`으로 다음 유휴 발동만 남기십시오.

**시간 항목을 유휴 항목으로 바꿀 수 있나요?** 네, `edit`는 `when="idle"`을 받습니다. 항목이 타이머로 반복된다면
`every="idle"`이나 `every="none"`도 함께 넘기십시오.

```text
/schedule edit abc12345 when="idle"
/schedule edit def67890 when="idle" every="idle"
```

**어느 시간대를 쓰나요?** 실행 프로세스의 로컬 시간대입니다. 지난 시각(time-of-day)은 내일로 넘어가고, 지난 절대 날짜 시각은
이미 실행 시점이 지난 것으로 봅니다. 유일하게 해석할 수 없는 로컬 시각은 거부합니다.

ACP와 WebSocket에도 시간·유휴 항목을 전달하는 schedule/inbox 모니터가 있습니다. 세션 연결/프로세스를 살려 두십시오. 예약은
외부 cron 서비스가 아닙니다.

## 시간 형식 레퍼런스

| 형식 | 예 | 설명 |
|--------|---------|-------------|
| 유휴 | `idle` | 세션이 다음에 유휴일 때 발동(실행 중 tap이나 셸 job 없음) |
| 즉시 | `now` | 다음 스케줄러 틱에 발동 |
| 상대 | `in 5m` | 지금부터 분 |
| 상대 | `in 2h` | 지금부터 시간 |
| 상대 | `in 1h30m` | 시와 분 결합 |
| 상대 | `in 90s` | 지금부터 초 |
| 상대 | `in 2h 30m 10s` | 전체 조합(공백 선택) |
| 오늘 시각 | `9am` | 시만, 12시간 형식(분/초 기본 0) |
| 오늘 시각 | `15:30` | 24시간 형식(지났으면 내일) |
| 오늘 시각 | `3:30pm` | 12시간 형식(지났으면 내일) |
| 절대 | `2030-03-30 15:30` | 정확한 날짜와 시각 |

상대 기간은 **h**(시), **m**(분), **s**(초)만 임의 조합으로 받습니다(`90s`, `10m`, `1h30m`,
`2h 30m 10s`). 일이나 주 단위는 없으며 `1d`는 유효하지 않습니다.

반복 항목의 `every` 필드도 같은 `h`/`m`/`s` 기간 문법을 씁니다(예: `every="10m"`, `every="1h30m"`). `when`에 먼저
발동하고 그 간격으로 반복합니다. `every="idle"`은 대신 유휴마다 반복합니다.

구현: [예약 명령과 전달](../../src/mcp/orchestration/schedule/core.rs),
[시간 파싱과 반복](../../src/mcp/orchestration/schedule/storage.rs),
[슬래시 명령 파싱](../../src/session/chat/session/commands/schedule.rs).

## 함께 보기

- [세션 명령](../reference/02-session-commands.ko.md)
- [데몬과 훅](../integration/03-daemon-and-hooks.ko.md)
- [이벤트 기반 에이전트](02-event-driven-agent.ko.md)
- [장시간 개발](08-long-running-development.ko.md)
