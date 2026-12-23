# 세션 명령 레퍼런스: 세션 안의 슬래시 명령

CLI 세션을 운영하거나 ACP/WebSocket 클라이언트를 만들 때 참고하는 레퍼런스입니다. 모든 슬래시 명령, 인수와 출력, 전송
계층별 차이를 다룹니다.

## 시작하기

```bash
octomind run
```

입력 하나에 명령 하나를 입력합니다. 대부분의 명령은 공백으로 나누며, `/schedule`은 따옴표로 묶은 `key=value` 인수를
별도로 지원합니다. 슬래시 명령 뒤에 셸 주석을 붙여 넣지 마십시오. 인수가 됩니다.

```text
/help
/model
/role
/info
```

대화형 CLI에서 `!`를 입력하면 **Shell** 라벨과 제안이 나타납니다. 계속 입력하고 Enter를 누르면 입력한 명령 그대로
실행합니다. 예: `!git status`.
Tab은 완성 선택기를 엽니다(Enter는 선택, Esc는 닫기). 경로는 로컬에서 완성하며, 명령 이름은 설치되어 있으면 사용자
플러그인 없이 로컬 zsh에서 가져옵니다.
실행은 역할에서 활성화한 MCP `shell` 도구를 사용하며 기능이 허용한 것도 포함합니다. 서버를 하드코딩하지 않고 `!`를
입력해도 셸 권한이 부여되지 않습니다.
명령과 도구 결과는 다음 모델 요청을 위해 세션 컨텍스트에 남으며, Enter가 모델에 답을 요청하지는 않습니다.
들여쓰지 않은 다른 입력처럼 명령은 CLI 기록에 저장됩니다. 터미널 편집기가 아니라 비대화형 명령을 사용하십시오.
리터럴 `!`를 채팅으로 보내려면 앞에 공백을 넣으십시오. 여러 줄 텍스트, 마크다운 이미지, Ctrl+G는 명령을 실행하지
않습니다.

## 명령 요약

| 명령 | 용도 |
|---------|---------|
| `/?` | `/help`의 별칭 |
| `/help` | 터미널 도움말 목록과 커스텀 `/run` 명령 표시 |
| `/exit` (`/quit`) | 세션 종료 |
| `/clear` | 터미널 화면 지우기 |
| `/list [PAGE]` | 저장된 세션 나열 |
| `/new [TITLE]` | 통합 이름 규칙의 새 세션 시작(제목 선택) |
| `/rename [TITLE]` | 현재 세션 제목 설정 또는 지우기 |
| `/info` | 세션 통계 표시(토큰, 비용, 캐시, 압축) |
| `/status [agents [ID]\|monitors\|jobs]` | 이 세션의 현재 프로세스 활동 표시 |
| `/report` | 요청별 상세 사용 보고서 |
| `/usage` | Octomind 계정 사용량, 할당량, 잔액 표시 |
| `/login` | Octomind 계정에 로그인 |
| `/share` | 세션 로그를 업로드하고 반환된 공유 URL 출력 |
| `/analyze` | 업로드 없이 로컬에서 웹 뷰어로 세션 열기 |
| `/copy [SCOPE]` | 마지막 응답 또는 범위 복사: `last`, `assistant`, `user`, `all` |
| `/model [MODEL]` | 모델 표시 또는 전환(런타임 + 세션 파일) |
| `/role [ROLE]` | 역할 표시 또는 전환 |
| `/effort [LEVEL]` | 추론 effort 표시 또는 설정(런타임 + 세션 파일) |
| `/loglevel [LEVEL]` | 로그 수준 설정(런타임만) |
| `/context [FILTER]` | 대화 컨텍스트 확인 |
| `/reply [N\|WORDS]` | 이전 assistant 답을 인용해 다음 프롬프트를 시작하고 항목별로 답함 |
| `/done [INSTRUCTIONS]` | 컨텍스트 강제 압축 |
| `/image [PATH]` | 이미지 첨부(경로 또는 클립보드) |
| `/video [PATH]` | 영상 첨부 |
| `/mcp [ACTION]` | MCP 서버와 도구 확인 |
| `/run [COMMAND] [INPUT...]` | `[[commands]]` 설정의 커스텀 명령 실행 |
| `/prompt [NAME]` | `[[prompts]]` 설정의 프롬프트 템플릿 주입 |
| `/plan [show]` | 현재 구조화 계획 표시 |
| `/skill [NAME\|PAGE\|PATTERN]` | 스킬 나열 또는 전환 |
| `/schedule [SUBCOMMAND]` | 미래/반복 주입 메시지 예약 |
| `/workflow [NAME [INPUT...]]` | tap 워크플로를 나열하거나, 이름만 주면 정의를 보여 주거나, 나머지 줄을 입력으로 실행 |

[플러그인](../usage/14-supervisor.ko.md)이 등록하는 명령(예: Besydr의 `/learning`)은 이 표 뒤에 설명합니다.
[플러그인의 명령](#commands-from-plugins)을 참고하십시오.

## 전송 계층 지원

요약의 모든 명령은 CLI 입력, ACP 프롬프트나 `_octomind/command`, WebSocket `type: "command"` 메시지를 통해 공유
디스패처에 도달합니다. 아래 표는 동일 동작의 예외입니다. 나머지 명령은 서버에서 공유 핸들러를 실행하고 타입이 있는
출력을 반환합니다. CLI는 터미널 텍스트로 렌더링합니다. ACP 프롬프트는 agent 메시지의 JSON 텍스트로 보내고, ACP 확장은
`success`, `output`, `error`를 반환합니다. WebSocket은 `command_type`이 있는 `status.data`를 반환합니다. 처리한 출력
자체에 오류나 `success: false`가 있을 수 있으므로 전송 봉투만이 아니라 내용을 확인하십시오.

| 명령 | CLI | ACP | WebSocket 명령 |
|---|---|---|---|
| `/exit`, `/quit` | 루프 종료. | 종료 요청 텍스트 / `{ "action": "exit" }`. 세션은 등록 상태 유지. | 저장 후 세션 제거. 연결은 유지. |
| `/new [TITLE]` | 새 세션으로 다시 초기화. | 새 이름을 설정하고 종료 요청 반환. 새 대화에는 ACP 세션 생성을 사용. | 새 이름 설정, 저장, 세션 제거. 계속하려면 다른 세션 생성. |
| `/clear` | 렌더러가 터미널을 지움. | 성공 반환. UI를 지우는 방법은 클라이언트가 결정. | 성공 반환. UI를 지우는 방법은 클라이언트가 결정. |
| `/copy`, `/image`, `/video` | 로컬 클립보드/파일 사용. | 클라이언트 파일이 아닌 에이전트 호스트의 클립보드/파일 사용. | 브라우저 파일이 아닌 서버 호스트의 클립보드/파일 사용. |
| `/reply [N\|WORDS]` | 인용으로 다음 프롬프트 시작. | 인용을 JSON 텍스트 / `output`으로 반환. | `status.data`에 인용 반환. |
| `/done [INSTRUCTIONS]` | 압축 후, 지시가 있으면 처리. | 프롬프트 경로는 지시를 이어 처리. 확장은 압축만 하고 출력 없음. | 압축 status 후 이어 붙인 인수를 메시지로 처리. |
| `/analyze` | 루프백 브리지 URL 출력. | URL은 에이전트 호스트 루프백을 가리킴. | URL은 서버 호스트 루프백을 가리킴. |

ACP 검색은 디스패처가 라우팅하는 명령과 정확히 같은 것을 알립니다(`build_available_commands()`를
`acp/agent_tests.rs`의 `COMMANDS`와 대조). 따라서 클라이언트는 `/reply`, `/new`, `/rename`, `/status`, `/share`,
`/analyze`, `/workflow`를 포함해 알리는 목록을 신뢰할 수 있습니다. 연결된 플러그인의 명령도 핸드셰이크에 답한 뒤
알립니다.

ID가 `demo`인 기존 세션의 완전한 명령 봉투:

```json
{"jsonrpc":"2.0","id":1,"method":"_octomind/command","params":{"session_id":"demo","command":"/context","args":["tool"]}}
```

```json
{"type":"command","session_id":"demo","command":"context","args":["tool"]}
```

`demo`를 세션 생성이 반환한 ID로 바꾸십시오. ACP는 슬래시를 포함하고 WebSocket은 붙여 줍니다. 연결과 세션 생성은 [ACP
프로토콜](../integration/02-acp-protocol.ko.md)과 [WebSocket 서버](../integration/01-websocket-server.ko.md)를
참고하십시오.

## 현재 세션 설정

### `/model [MODEL]`

현재 모델을 표시하거나 바꿉니다. 인수가 없으면 현재 모델을 표시합니다. 인수가 있으면 `provider:model` 형식의 지정
모델로 전환합니다. 변경은 **런타임과 세션 파일에 저장**되며 전역 설정은 바꾸지 않습니다.

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

### `/role [ROLE]`

현재 역할을 표시하거나 바꿉니다. 인수가 없으면 현재 역할을 표시합니다.

인수는 다음 중 하나입니다.

- 설정의 `[[roles]]`에 정의한 **역할 이름**(미리 검증하며 알 수 없는 이름은 `Invalid role`로 거부) 또는
- **tap 에이전트 이름**(예: `developer`). 매니페스트, INPUT/ENV 자리표시자, 의존성 스크립트를 해석합니다. 설정에 같은 이름의 역할이 있으면 그것이 우선합니다.

성공하면 세션을 저장하고, 실패하면 이전 역할과 해석된 모델 프로필 전체를 복원합니다.

```text
/role developer
/role assistant
```

> 기본 설정은 `task_refiner`, `task_researcher`, `reduce` 역할을 제공합니다. 위의 `developer`와 `assistant`는 tap 에이전트입니다.

### `/effort [LEVEL]`

추론 effort 수준을 표시하거나 바꿉니다. 인수가 없으면 현재 수준을 표시합니다. 인수가 있으면 `low`, `medium`, `high`,
`xhigh`, `max` 중 하나로 설정합니다. 변경은 **세션 파일에 저장**되며(전역 설정 아님) thinking이 없는 모델은
무시합니다.

```text
/effort high
/effort max
```

### `/loglevel [LEVEL]`

인수가 없으면 현재 수준과 유효한 옵션을 보여 줍니다. 인수가 있으면 로그 수준을 바꿉니다. 옵션: `none`,
`info`, `debug`. **런타임 전용**이며 디스크에 쓰지 않습니다.

```text
/loglevel debug
```

디버그 출력은 제공업체 응답, 사용량 업데이트, 도구 디스패치마다 간결한 이벤트 하나를 우선합니다. 도구 매개변수는 한 줄로
직렬화해 200 토큰에서 자르며, 일상적인 애니메이션 전환과 원시 제공업체 응답 전체는 출력하지 않습니다.

## 세션 관리

### `/help`

설명이 있는 내장 명령 30개, 커스텀 `/run` 명령, 연결된 플러그인의 명령을 자체 `plugin` 섹션에 표시합니다.

```text
/help
```

### `/exit` / `/quit`

현재 세션을 종료합니다. `/quit`은 `/exit`의 별칭입니다.

```text
/quit
```

### `/list [PAGE]`

저장된 세션 이름, 제목, 생성 시각, 모델, 토큰 합계, 비용, 현재 세션 표시를 나열합니다. 페이지당 15개 세션이며 기본은
1입니다. 0, 잘못된 값, 범위 밖 페이지는 오류를 반환합니다.

```text
/list 1
```

### `/new [TITLE]`

- `/new`(인수 없음)는 `octomind run`과 같은 형식 `YYMMDD-basename-HHMM-sessionN`의 생성 이름으로 **새** 세션을 만듭니다.
- `/new <title...>`은 새 세션을 만들고 주어진 제목을 설정합니다(`/rename`과 같음). 제목에 공백을 넣을 수 있습니다(모든 인수를 이어 붙임).

이 명령은 현재 세션 정보를 표시하지 **않습니다**. [`/info`](#info)를 사용하십시오.

```text
/new Authentication review
```

### `/rename [TITLE]`

현재 세션의 표시 제목을 설정합니다. 인수는 공백으로 이어 붙입니다. 제목 없이 `/rename`을 실행하면 지웁니다. 기반 세션
이름과 로그 파일 이름은 바뀌지 않습니다.

```text
/rename Authentication review
/rename
```

### `/clear`

터미널 화면을 지웁니다.

```text
/clear
```

## 정보와 모니터링

### `/status [agents [ID]|monitors|jobs]`

현재 세션의 프로세스 활동을 보는 단일 창구입니다. 예전의 `/agents`와 `/monitor` 명령은 제거되었습니다.

| 사용법 | 설명 |
|-------|-------------|
| `/status` | 에이전트, MCP 백그라운드 작업, 명령 모니터의 활성 항목만 간결히 보기 |
| `/status agents` | 에이전트 전체 보기: 실행 중 작업과 저장된 완료·실패·취소·미연결 tap 실행. 가능하면 모델, 토큰, 캐시, 비용 데이터 유지 |
| `/status agents <id>` | tap 실행 하나의 상세 카드 |
| `/status monitors` | 활성 명령 모니터의 전체 설정과 경과 시간 |
| `/status jobs` | 활성 MCP 리소스 기반 작업의 전체 실시간 상태와 제한된 출력 |

tap 실행에는 실시간 또는 저장된 사용량 회계가 있습니다. `jobs`는 MCP 서버 전반에 공통입니다. 도구는 표준
`resources.subscribe` 기능을 알리는 서버에서 표준 `ResourceLink`를 반환해야 합니다. 그런 서버만 작업 종료를
알릴 수 있기 때문입니다. 다른 서버의 링크는 단순 참조이며 추적하지 않습니다. Octomind는 원래 서버를 유지하고 URI를
불투명하게 취급합니다. 전체 jobs 보기는 활성 리소스마다 제한된 `resources/read` 호출 하나를 합니다. 완료는
`resources/updated`를 통한 이벤트 기반이며 자동 주입됩니다.

모든 status 상태는 프로세스 로컬이고 세션 범위입니다. 재개한 프로세스는 이전 프로세스의 작업에 다시 연결할 수 없습니다.

```text
/status
/status agents
/status monitors
/status jobs
```

### `/info`

종합 세션 통계를 표시합니다.

- 토큰 사용량(입력, 출력, 캐시, 추론)
- 총비용과 메인 모델 비용(따로 기록하며 재개 시 유지)
- 지난 24시간, 지난 7일, 현재 달력 월(로컬 시간)에 이 세션이 사용한 총비용과 메인 모델 비용, 메인 모델 토큰(세션
  로그의 사용량 스냅샷에서 읽음). 터미널은 비용, 입력·출력·캐시 읽기 토큰을 보여 줍니다. 다른 클라이언트는 `last_24h`,
  `last_7d`, `this_month`가 있는 `usage_windows`를 받으며, 각각 미국 달러의 `cost`와 `main_cost`(알 수 없으면
  `main_cost`는 `null`), `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`,
  `reasoning_tokens`를 담습니다
- 저장된 tap 에이전트 기록과 보고된 사용량. 실시간 핸들이 없는 과거 실행은 미연결로 표시
- 캐시 절감(토큰과 회계상 추정)
- 압축 통계(압축이 발생한 경우)
- 연결된 플러그인마다 플러그인이 보고하는 라벨·값 행의 블록. Besydr는 검사, 교훈, 비용을 표시합니다.
  [Besydr 문서](https://besydr.com/docs)를 참고하십시오.
- 플러그인이 보고하면, 플러그인 자체 비용 내역이 있는 `supervisor` 블록
- 모델 정보

```text
/info
```

별도의 메인 모델 비용을 기록한 적 없는 이전 세션은 알 수 없음으로 표시합니다.
구조화 tap 영수증은 컨텍스트 압축 후에도 과거 실행 ID를 복구하며, 사용 가능한 자식 세션 파일이 사용량을 제공합니다.
에이전트 기록을 로드하거나 보는 것은 그 비용을 세션 합계에 다시 더하지 않습니다.

### `/report`

요청별 내역(비용, 도구 호출, 작업/AI/도구 시간, 요청마다 사용자에게 든 추정 인간 시간(`human`)과
에너지(`DHE`))이 있는 세션 사용 보고서를 생성합니다. 읽을 수 있는 속도보다 빠르게 큰 diff를 승인한 행은
`⚠ rubber-stamp`로 표시합니다. 요약 줄은 타임시트 시간, 일일 4 DHE 예산 대비 에너지, 경고 플래그를 보여 줍니다.

`/report day`, `/report week`, `/report month`는 로컬 자정, 월요일, 이달 1일부터의 대화형 CLI 세션의 인간 시간과
에너지를 프로젝트별 합계와 함께 합산합니다. `day`는 세션별, `week`와 `month`는 날짜별로 프로젝트를 나열하며 에너지
예산을 넘은 날을 표시합니다. 겹치는 세션은 두 번 세지 않고 나눕니다. `here`를 붙이면 현재 프로젝트만 셉니다.

```text
/report
/report day
/report week here
/report month
```

추정 방식과 보정 방법은 [인간 시간과 에너지](../usage/05-sessions.ko.md#human-time-and-energy)를 참고하십시오.

### `/usage`

로그인한 Octomind 계정의 지출 기간, 저장 공간, 네트워크 사용량을 표시합니다. 이는 계정 수준 정보이며, `/info`는 현재
세션의 로컬 회계입니다. 로그인하지 않으면 실패하지 않고 정상적인 미로그인 상태를 반환합니다.

```text
/usage
```

### `/login`

Octomind 브라우저 확인 로그인 흐름을 시작합니다. ACP 방식 클라이언트에서는 백그라운드에서 폴링하면서 확인 URL과 코드를
즉시 반환합니다. 이미 로그인한 프로세스는 새 흐름을 시작하지 않고 계정을 보고합니다. 완료되면 `octohub:auto`가
사용하는 저장된 OctoHub 자격 증명이 갱신됩니다.

```text
/login
```

### `/share`

현재 세션의 JSONL 로그를 공유 엔드포인트에 업로드하고 웹 뷰어를 가리키는 반환 공유 URL
(`octomind.run/r/<id>`)을 출력합니다. 업로드 내용은 저장된 JSONL 로그로, 기록된 메시지, 도구 활동, 회계를 포함합니다.

CLI는 URL을 자동으로 **열지 않습니다**. 클릭은 사용자의 선택입니다.

```text
/share
```

출력에는 서버가 반환한 `url`과 공유 `id`가 있으며 값은 공유 서비스가 할당합니다.

환경 재정의:

- `OCTOMIND_SHARE_URL` — `/share`와 `/analyze`를 다른 호스트로 지정합니다(기본값 `https://octomind.run`). 셀프 호스팅 인스턴스나 로컬 개발 서버를 가리킬 때만 사용하십시오.

### `/analyze`

**아무것도 업로드하지 않고** 현재 세션을 웹 뷰어에서 엽니다. 작은 HTTP 서버가 `127.0.0.1`의 임의 포트에 바인드되고,
출력 URL은 브라우저가 컴퓨터에서 JSONL을 직접 가져오도록
`octomind.run/analyze?b=127.0.0.1:<port>&t=<token>`을 가리킵니다.

브리지는:

- 루프백에서만 수신하므로 다른 컴퓨터에서 접근할 수 없습니다,
- 세션 데이터 요청을 호출마다의 24자 토큰(브리지가 살아 있는 동안 재사용 가능)을 `X-Bridge-Token` 헤더로 보내야 허용합니다,
- `/analyze`를 다시 호출하면 이전 브리지를 중단합니다(매번 새 포트와 새 토큰),
- `octomind` 프로세스와 함께 종료합니다. 영속 상태도 업로드도 없습니다.

```text
/analyze
```

출력에는 뷰어 `url`, 임의 루프백 `port`, 구조화 출력의 토큰이 있습니다. 출력된 URL은 Octomind와 같은 컴퓨터에서
여십시오.

진행 중 세션을 일시적·비공개로 검토할 때는 `/analyze`를, 다른 사람에게 보낼 공유 링크가 필요하면 `/share`를
사용하십시오.

## 컨텍스트 관리

### `/context [FILTER]`

세션 컨텍스트(메시지 기록)를 봅니다. 필터:

- `all` — 모든 메시지 표시
- `assistant` — assistant 메시지만
- `user` — user 메시지만
- `tool` — 역할이 `tool`인 메시지만. assistant의 도구 호출 메시지는 `assistant`나 `all`이 필요
- `large` — 내용이 1000바이트를 넘는 메시지만

인식할 수 없는 필터 값은 유효한 필터를 나열하는 오류를 반환합니다.

```text
/context
/context tool
/context large
```

### `/reply [N|WORDS]`

이전 assistant 답을 인용해 항목별로 답합니다. 답은 도구를 호출한 메시지의 글을 포함해 비어 있지 않은 모든 assistant
메시지입니다. 도구 호출과 도구 출력은 인용하지 않습니다. 답은 최신부터 번호를 매깁니다.

| 형식 | 인용 대상 |
|------|--------|
| `/reply` | 최신 답(기본) |
| `/reply N` | N번째 최신 답. `1`이 최신 |
| `/reply WORDS` | 대소문자·순서와 관계없이 모든 단어를 포함한 최신 답 |

CLI는 답을 마크다운 인용문(모든 줄 앞에 `> `, 빈 줄은 `>`만)과 그 아래 빈 줄로 다음 프롬프트를 시작합니다. 필요 없는
인용 줄을 지우고 아래에 답을 입력한 뒤 Enter를 누르십시오. Ctrl+C는 초안을 버립니다. 없는 번호나 어떤 답에도 없는
단어는 오류를 반환합니다. 다른 클라이언트는 `number`, `timestamp`(Unix 초), `lines`, `quote` 텍스트가 있는
`command_type: "reply"`를 받으며 미리 채워지는 것은 없습니다.

CLI에서 고르기:

- `/reply ` 뒤에 Tab을 누르면 최신부터의 답 메뉴가 열립니다. 각 행은 보낸 시각, 길이, 첫 문장을 한 줄로 보여 줍니다.
  예: `4m ago    14 lines  You're right — I can launch…`. 입력한 단어는 내용으로, 숫자는 답 번호로 필터링합니다. 행을
  고르면 프롬프트에 `/reply N`이 남고 Enter로 인용합니다.
- 프롬프트의 어느 줄 맨 앞에서 `>`를 입력하면 대신 한 줄씩 인용합니다. 메뉴는 모든 답의 서로 다른 줄을 최신부터,
  각각 답의 경과 시간을 앞에 붙여 나열하며, 입력한 단어로 좁히고 처음 50개를 보여 줍니다. 빈 줄과 코드 펜스 줄은
  제외합니다. 줄을 고르면 `> line`을 넣고 새 줄로 이동하므로 다시 `>`로 다음 줄을 인용합니다. `->`나 `a > b`처럼 줄
  중간에 입력한 `>`는 일반 텍스트입니다.
- 메뉴에 일치 항목이 있으면 Enter는 강조된 항목을 선택합니다. Esc는 메뉴를 닫습니다.

인용한 줄은 프롬프트와 제출한 메시지에서 흐리게 표시됩니다.

```text
/reply
/reply 3
/reply parser fix
```

### `/done [INSTRUCTIONS]`

**모든 자동 임계값, 쿨다운, 비용 안전장치를 우회해** 대화 컨텍스트를 강제 압축한 뒤, 연결된 플러그인에 세션이 다시
시작된다고 알립니다. 작업 단위를 마친 뒤 컨텍스트를 수동으로 회수할 때 사용합니다.

- 강제 압축은 환경 변수로 로드한 것을 포함해 주입한 스킬을 보존하지 않습니다.
- 압축 전에 octomind는 연결된 플러그인에 알림을 보내고, 성공하면 플러그인의 세션을 다시 시작합니다. Octomind 자체는 더 이상 교훈을 추출하지 않습니다. [학습](../usage/13-learning.ko.md)을 참고하십시오.
- 활성 계획은 건드리지 **않으며** 자동 커밋도 하지 않습니다.

```text
/done
/done Now review the error handling.
```

## 미디어

### `/image [PATH]`

AI 분석용 이미지를 첨부합니다. 경로가 있으면 그 이미지 파일을, 없으면 클립보드의 이미지를 첨부합니다(클립보드에 이미지가
없으면 아무것도 하지 않음). 비전 지원 모델이 필요합니다.

```text
/image screenshot.png
/image /path/to/diagram.jpg
/image
```

### `/video [PATH]`

AI 분석용 영상을 첨부합니다. 영상 지원 모델이 필요합니다. 경로가 없으면 모델 지원을 확인한 뒤 미첨부 상태를 반환합니다.
두 미디어 명령 모두 첨부 상태, 경로, 오류를 보고하며 첨부는 다음 메시지와 함께 전송됩니다.

```text
/video demo.mp4
```

### `/copy [SCOPE]`

세션 텍스트를 클립보드에 복사합니다. 인수가 없으면 마지막 assistant 응답을 그대로 복사합니다. 범위를 주면 더 많은 세션을
고르고 세션 순서의 마크다운 라벨 블록으로 렌더링합니다.

| 범위 | 복사 대상 |
|-------|--------|
| `last` | 마지막 assistant 응답(기본) |
| `assistant` | 모든 assistant 메시지 |
| `user` | 모든 user 메시지 |
| `all` | user와 assistant 메시지(섞어서) |

도구 호출, 도구 결과, 시스템이 관리하는 주입은 복사하지 않습니다. 성공 여부와 바이트 길이를 반환하며, 범위에 해당하는 것이
없거나 호스트 클립보드를 쓸 수 없으면 `copied: false`입니다. 알 수 없는 범위는 유효한 범위를 나열하는 오류를 반환합니다.

```text
/copy
/copy all
```

## MCP와 도구

### `/mcp [ACTION]`

MCP 서버와 도구를 확인합니다. 세션의 `/mcp` 명령은 서버를 추가, 활성화, 비활성화, 제거할 수 없으며 하위 명령은 정확히
다음 여섯 개입니다.

| 동작 | 설명 |
|--------|-------------|
| `/mcp` 또는 `/mcp info` | 기본: 서버 상태와 짧은 설명의 도구 |
| `/mcp list` | 서버별 도구 이름 |
| `/mcp full` | 매개변수를 포함한 도구 전체 세부 정보 |
| `/mcp health` | 활성 역할의 모든 외부 서버를 지금 확인합니다. 백그라운드 모니터와 같은 쿨다운·실패 한도로, 죽은 stdio 서버를 재시작하고 실시간 연결이 없는 HTTP 서버를 다시 연결합니다 |
| `/mcp dump` | 모든 도구의 이름, 설명, 매개변수 스키마 덤프 |
| `/mcp validate` | 도구 매개변수 스키마 검증 |

그 밖의 하위 명령은 `Invalid MCP subcommand`를 반환합니다.

> 런타임 서버 관리(추가, 활성화, 비활성화, 제거)는 이 슬래시 명령이 아니라 모델이 호출할 수 있는 `mcp` **MCP 도구**로 합니다.

```text
/mcp full
/mcp health
/mcp validate
```

## 명령

### `/run [COMMAND] [INPUT...]`

`[[commands]]` 설정 섹션에 정의한 커스텀 명령을 실행합니다. 인수가 없으면 현재 역할에서 사용할 수 있는 명령을 나열합니다.
뒤의 선택적 텍스트가 입력이며, 없으면 가장 최근의 실제 사용자 작업 메시지를 사용합니다. 명령 이름, 실행 상태, 명령 결과를
반환합니다.

실행 전에 `/run`은 세션·요청 지출 검사를 합니다. 대화형 세션 한도 검사는 계속할지 물을 수 있으며, 거절하거나 요청 한도를
넘거나 검사 오류가 나면 실행하지 않습니다.

```text
/run reduce
/run reduce Summarize the current implementation decisions
```

> **여러 단계 워크플로**는 셸에서 `octomind workflow <file.toml>`로, 세션 안에서는 tap 워크플로를 `/workflow <name> <input>`으로 사용할 수 있습니다. 두 진입점은 [워크플로](../usage/09-workflows.ko.md)를 참고하십시오.

### `/prompt [NAME]`

`[[prompts]]` 설정 섹션의 프롬프트 템플릿을 세션 inbox에 주입합니다. 다음 루프 반복에서 user 메시지로 **그대로**
전달됩니다. 인수가 없으면 사용 가능한 프롬프트를 나열합니다. 현재 템플릿 변수 치환은 없습니다.

```text
/prompt review
/prompt explain
```

### `/plan [ACTION]`

런타임이 소유하는 구조화 작업 계획을 표시합니다.

| 사용법 | 설명 |
|-------|-------------|
| `/plan` 또는 `/plan show` | 진행 상황과 압축에서 유지한 중요 지식이 있는 현재 계획 표시 |

**참고**: `/plan`은 표시 전용입니다. 모델에는 계획 도구가 없습니다. 계획은 플러그인이 만들고 진행·수정·완료할 때만
존재하며, 플러그인이 없으면 `/plan`은 계획이 없다고 알립니다.

```text
/plan
```

### `/skill [NAME|PAGE|PATTERN [PAGE]]`

설치한 모든 tap 에이전트의 스킬을 수동으로 둘러봅니다. 다른 네임스페이스의 tap 스킬은 나열된 `namespace/name`으로
전환하며 지시만 로드합니다. 자동 활성화와 시작 시 사전 로드는 소유자 범위를 유지합니다. [스킬](../usage/15-skills.ko.md)을
참고하십시오.

| 사용법 | 설명 |
|-------|-------------|
| `/skill` | 모든 스킬 나열(활성 먼저, 그다음 알파벳순), 페이지당 15개 |
| `/skill <name>` | 나열된 이름으로 스킬 전환. 알 수 없는 이름은 `Skill not found`를 반환. |
| `/skill <namespace>/<name>` | 다른 네임스페이스의 tap 스킬을 지시 전용 모드로 전환. |
| `/skill <page>` | 스킬 목록의 N페이지 표시 |
| `/skill *pattern*` | glob 패턴으로 스킬 필터 |
| `/skill *pattern* <page>` | 필터한 목록의 N페이지 표시 |

```text
/skill
/skill 1
/skill *review*
/skill *review* 2
```

정확히 나열된 스킬 이름으로 전환합니다. 예:

```text
/skill code-review
```

이 예제는 스킬 목록에 `code-review`가 있어야 합니다.

### `/schedule [SUBCOMMAND] [ARGS]`

내장 `schedule` MCP 도구를 직접 제어합니다. 미래 시점이나 다음 유휴 상태에 user 메시지로 주입할 메시지를 예약합니다.
MCP 도구와 같은 작업을 채팅 입력에서 수행합니다. 넓은 사용 사례는 [예약 작업](../use-cases/07-scheduled-tasks.ko.md)을
참고하십시오.

| 사용법 | 설명 |
|-------|-------------|
| `/schedule` 또는 `/schedule list` | ID, 실행 시각, 남은 시간이 있는 대기 항목 나열 |
| `/schedule remove <id>` | 예약 항목 취소(별칭: `rm`, `delete`, `del`) |
| `/schedule add message="<text>"` | 다음 유휴에 일회성 예약(기본 `when="idle"`) |
| `/schedule add when="<when>" message="<text>" [every="<interval>"] [description="<label>"]` | 새 항목 예약 |
| `/schedule edit <id> [when="..."] [message="..."] [every="..."] [description="..."]` | 기존 항목 수정(반복 해제는 `every="none"`) |
| `/schedule help` 또는 `/schedule ?` | 인라인 사용법 표시 |
| `/schedule message="Check progress"` | `add`의 축약. 처음부터 `key=value`면 추가로 간주. |

Key=value 토큰은 셸 방식 따옴표를 받으므로 여러 단어 값도 됩니다: `when="in 1h 30m"`, `message='hello world'`.
지원하는 `when` 형식: `idle`(실행 중 tap이나 백그라운드 작업이 없는 다음 유휴에 실행), `now`(즉시), 상대 시간(`in 5m`,
`in 1h30m`, `in 90s`), 시각(`15:30`, `3:30pm`, `9am`. 지났으면 내일), 절대 시각(`2030-03-30 15:30`).
`every`는 `idle`(유휴마다 실행)이나 상대 `when`과 같은 기간 문법(`10m`, `1h`, `1h30m`)을 받습니다. `add`에서
`when`과 `every`를 모두 생략하면 `when`은 `idle`입니다.

예제:

```text
/schedule add message="summarize what we just did"
/schedule add when="idle" message="run lint and report results"
/schedule add every="idle" message="remind me to commit"
/schedule add when="now" message="say the date" every="5m"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup reminder" every="1h" description="daily"
/schedule edit abc12345 when="in 1h"
/schedule remove abc12345
```

`abc12345`를 `/schedule list`가 반환한 ID로 바꾸십시오. 각 작업의 schedule 응답에는 ID나 오류 메시지가 있으며,
항목은 현재 프로세스/세션에 존재합니다.

## 플러그인의 명령

플러그인은 연결할 때 슬래시 명령을 등록할 수 있습니다. `/help`의 `plugin` 섹션과 ACP 클라이언트가 받는 명령 목록에
나타납니다. 내장 명령과 같은 이름이면 플러그인 명령이 우선합니다. Octomind는 인수를 플러그인에 보내고 플러그인이 답한
텍스트를 보여 줍니다. 명령이 무엇을 하는지는 플러그인에 달려 있습니다.

기본 Besydr 플러그인에서 `/learning`은 Besydr가 저장한 교훈을 나열, 표시, 삭제하고, 생성한 규칙과 스킬을
관리합니다(`/learning evolution`). Octomind에는 더 이상 내장 `/learning`이 없습니다. 하위 명령과 효과는 Besydr가
문서화합니다: [Learning](https://besydr.com/docs/learning). 플러그인이 연결되지 않으면 명령은 없습니다.

Besydr는 프로젝트의 공유 보드를 보여 주는 `/board`도 등록합니다. `/board`는 보드를 나열하고, `/board <board>`는
항목을 나열하며(이후 페이지는 `page <n>`), `/board <board> <id>`는 항목 전체를 출력합니다.

## 자주 묻는 질문

- **왜 `/learning`이 없나요?** 이 명령은 Besydr 플러그인이 제공하므로 Besydr가 세션에 연결된 동안에만 있습니다.
  [학습](../usage/13-learning.ko.md)을 참고하십시오.
- **미디어가 왜 아직 전송되지 않나요?** 첨부는 다음 user 메시지를 위해 대기합니다. 첨부한 뒤 텍스트를 보내십시오.
- **copy나 analyze가 원격에서 왜 실패하나요?** 클립보드와 루프백 접근은 Octomind 호스트의 것입니다. 클라이언트의
  첨부/클립보드 UI를 쓰거나, 로그 업로드가 의도라면 `/share`를 사용하십시오.
- **`/plan show`가 왜 작업을 바꾸지 않나요?** 계획 인수는 무시합니다. 이 명령은 런타임 상태만 표시합니다.
- **Enter가 왜 내 `>` 텍스트 대신 답 줄을 넣었나요?** `>` 메뉴에 일치 항목이 있으면 Enter는 강조된 줄을 선택합니다.
  먼저 Esc로 메뉴를 닫은 뒤 Enter를 눌러 메시지를 보내십시오.
- **`/reply`가 왜 내 편집기 입력란을 채우지 않나요?** CLI 프롬프트만 미리 채웁니다. ACP와 WebSocket 클라이언트는
  인용을 데이터로 받아 처리 방법을 정합니다.

## 소스 맵

목록: [commands.rs](../../src/session/chat/commands.rs). 디스패치와 출력 변형:
[commands/mod.rs](../../src/session/chat/session/commands/mod.rs). 개별 핸들러는 그 옆에 있습니다. 전송
어댑터: [main_loop.rs](../../src/session/chat/session/main_loop.rs), [acp/commands.rs](../../src/acp/commands.rs),
[acp/agent.rs](../../src/acp/agent.rs), [websocket/server.rs](../../src/websocket/server.rs).

## 함께 보기

- [CLI 레퍼런스](01-cli-reference.ko.md)
- [설정 레퍼런스](03-config-reference.ko.md)
- [환경 변수](04-environment-variables.ko.md)
- [학습 가이드](../usage/13-learning.ko.md)
