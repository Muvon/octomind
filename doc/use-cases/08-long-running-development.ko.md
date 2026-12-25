# 장시간 개발: 이름 있는 AI 에이전트 세션 재개

이름 있는 세션과 재개로, 작업을 저장하고 컨텍스트 증가를 제어하며 여러 번에 걸쳐 개발을 이어 갑니다. 재개 세션이 무엇을
복원할 수 있는지도 다룹니다.

## 작업 시작과 재개

Octomind는 이름 있는 세션을 디스크에 저장합니다. 작업을 이어 가려면 같은 세션을 재개하고, 독립 대화가 필요하면
다른 세션을 시작하십시오.

### 1일차: 작업 시작

```bash
octomind run --name auth-refactor
```

프로젝트에서 작업과 제약을 명시적으로 주십시오.

```text
Refactor the authentication module to support OAuth2. First inspect the current implementation,
identify the affected files, and propose a design. Wait for my approval before editing.
```

세션 명령으로 그날 작업을 끝냅니다.

```text
/exit
```

작업하는 동안 메시지와 상태 갱신을 로그하며, 정상 종료는 세션 메타데이터도 저장합니다. 터미널을 갑자기 닫아 백그라운드 작업이나
교훈 추출을 끝낼 것이라 기대하지 마십시오.

### 2일차: 저장 컨텍스트 재개

```bash
octomind run --resume auth-refactor
```

```text
Summarize the retained design decisions, inspect the current files for changes since our last sitting,
and continue with the implementation phase.
```

활성 대화는 압축 체크포인트와 유지 지식을 포함해 로그에서 복원합니다. 압축한 기록은 모델 컨텍스트에 원본 메시지 전부가 아니라
요약으로 돌아옵니다. 명시적 태그 없이 재개하면 저장한 역할을 복원하며, 태그를 주면 의도적으로 그 역할을 선택합니다.

### 3일차: 빠른 재개

정확한 세션 이름이 기억나지 않으면 `--resume-recent`를 쓰십시오.

```bash
octomind run --resume-recent
```

Octomind가 같은 basename의 디렉터리 이름을 따서 지은 세션 중 가장 최근에 수정한 것을 고릅니다. 예:
`<date>-myproject-<time>-<id>`. `auth-refactor` 같은 커스텀 이름은 일치하지 않으니 `--resume auth-refactor`를 쓰십시오.
basename이 같은 디렉터리는 이 일치를 함께 씁니다.

저장 세션 대화형 선택기는 인수 없는 `--resume`을 쓰십시오(터미널 필요).

```bash
octomind run --resume
```

또는 모든 세션을 나열합니다.

```bash
octomind run
```

```text
/list
# Lists saved sessions with metadata including name, date, model, tokens, and cost.
# Paginated 15 per page — use "/list 2" for the next page.
```

## 컨텍스트 관리 설정

기본 템플릿은 자동 압축을 켭니다. 템플릿에서 복사한 기본 제공 한도입니다. 루트 수준 필드는 설정 파일에서 모든 테이블 헤더보다 앞에
두십시오.

```toml
max_session_tokens_threshold = 300000

[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
```

| 필드 | 기본값 | 의미 |
|---|---|---|
| `max_session_tokens_threshold` | `300000` | 컨텍스트 상한. 모델 창에서 출력 예약을 뺀 값으로 더 제한. `0`이면 모델 한도만 |
| `compression.threshold` | `120000` | 절대 토큰 기준 자동 트리거. `0`이면 자동 대상 비활성 |
| `compression.knowledge_retention` | `25` | 유지하는 핵심 지식 항목. `0`이면 이 항목 자르기 비활성 |
| `compression.analysis_findings_max_tokens` | `6000` | 유지하는 분석 결과의 토큰 예산. `0`이면 유지 안 함 |

긴 자율 턴 동안 기본 트리거는 기하급수적으로 커지고, 실제 새 사용자 턴에 초기화합니다. 압축 깊이와 시점은 측정한 증가와 예상
절감도 고려합니다. 일반 압축은 에이전트가 작업하는 동안 백그라운드로 실행할 수 있으며 요약은 이후 라운드 경계에 적용합니다.
컨텍스트 상한에 가까워지면 압축을 강제하고 끝날 때까지 기다립니다. 남은 컨텍스트가 여전히 사용 가능한 상한을 넘으면 과대 프롬프트를 보내지
않고 요청이 실패합니다.

자동 압축은 진행 중인 대화와 활성 스킬 안내를 보존합니다. `/done`은 같은 압축 장치를 명시적 작업 경계로 사용합니다. 작업 전체를
압축할 수 있고 주입한 스킬은 보존하지 않습니다. 어느 경로도 모든 세부가 요약에서 살아남는다고 보장하지 않습니다. 압축 모델은
`[compression.model]`에서 따로 설정합니다. 전체 동작은 [컨텍스트 압축](../usage/08-compression.ko.md)을 참고하십시오.

## 긴 세션 운영

사용량과 현재 컨텍스트의 메시지를 확인합니다.

```text
/info
/context
/context large
```

`/context large`는 텍스트가 1000바이트를 넘는 메시지를 거릅니다. 전체 과거 로그가 아니라 활성 컨텍스트를 봅니다.

### 작업 완료 또는 다음 단계 시작

```text
/done
```

`/done`은 자동 임계값이나 비용 가드를 기다리지 않고 압축을 강제합니다. CLI 세션에서는 다음 요청을 덧붙이면 먼저 압축한 뒤 그
텍스트를 새 사용자 메시지로 처리합니다.

```text
/done focus on the API layer and the migration plan
```

뒤의 텍스트는 압축 요약을 조정하지 않습니다. 인수 없는 `/done`은 압축 후 돌아오며 세션을 종료하지 않습니다. ACP prompt
경로도 뒤 지시를 지원합니다. WebSocket 명령 메시지와 ACP 명령 확장 호출은 일반 처리기를 쓰므로 다음 프롬프트를 따로 보내야
합니다.

설정한 `reduce` 명령은 자동 압축과 독립된 별도 ACP 변환입니다.

```text
/run reduce
```

기본 템플릿처럼 `[[commands]]` 설정에 `reduce` 항목이 있을 때만 쓰십시오.

### 관련 작업은 별도 세션에

별도 세션으로 관련 작업을 병렬로 진행합니다.

```bash
# Main feature work
octomind run --name auth-refactor

# Bug found during refactoring
octomind run --name auth-bugfix-csrf

# Tests for the new feature
octomind run --name auth-tests
```

`/list`는 저장 세션을 조회할 뿐 대화를 전환하지 않습니다. 현재 세션을 종료하고 다른 세션을 재개하십시오.

```text
/exit
```

```bash
octomind run --resume auth-bugfix-csrf
```

대화형 세션 안에서 새로 시작하려면 `/new`가 선택적 **표시 제목**을 받고 새 세션 ID를 만듭니다. 제목은 재개 가능한 세션 이름이
아닙니다.

```text
/new Investigate the CSRF bug
```

각 세션은 독립 대화 상태를 가집니다. Git 브랜치를 만들거나 작업 트리 파일을 격리하지 않습니다.

### 에이전트와 결합

큰 작업은 메인 세션을 작업 기록으로 두고 집중 조사를 위임하십시오. 기본 `assistant` 에이전트처럼 역할에 `tap` 도구가
있다면 이렇게 요청합니다.

```text
Delegate this to another agent: inspect the authentication tests. Report what their assertions cover and identify
missing cases before we change the implementation.
```

에이전트 설정, 도구 인수, 실행 동작은 [멀티 에이전트 위임](05-multi-agent-delegation.ko.md)을 참고하십시오.

### 별도 세션 간 지식 전달

압축은 한 세션을 요약합니다. 새 설정이 기본으로 나열하는 Besydr 플러그인은 프로젝트·역할 기록과 전역 사용자 규칙을 포함해
선택한 근거 있는 교훈을 세션 간 나중에 검색하도록 저장합니다. Octomind 자체는 하지 않습니다. 플러그인이 없으면 학습이 없고,
설정은 `config.toml`이 아니라 Besydr 설정에 있습니다.

`/done`은 대화를 압축하기 전에 플러그인에 알려, 교훈 추출이 원본 메시지에서 시작할 수 있습니다. Besydr는 세션이 정상 종료할 때도
추출합니다. 터미널을 갑자기 닫으면 클라이언트가 세션 종료를 보고하기 전에 끝날 수 있고, 그러면 그 세션에서는 아무것도 추출하지
않습니다.

불러오기는 현재 요청의 컨텍스트에 제한된 수의 교훈을 더합니다. 다른 세션의 전체 기록을 새 세션에 복사하지 않으며, 모든 교훈이 불러와진다고 보장하지도 않습니다. 플러그인이 연결된 상태에서 추출 후 저장 교훈을 확인하십시오.

```text
/learning
/learning show 1
```

`/learning`이 반환한 색인을 쓰십시오. 교훈이 만들어지고 불러와지고 폐기되는 방식은
[세션 간 학습](../usage/13-learning.ko.md)과 [Besydr의 learning 페이지](https://besydr.com/docs/learning)를 참고하십시오.

## 재개와 압축 문제 해결

**왜 `/done`이 압축할 것이 없다고 하나요?** 후보 범위에 user/assistant 메시지가 최소 셋 필요합니다(일반 압축은 다섯).
이는 끝에 남기는 메시지가 아니라 최소 범위 크기입니다. 짧은 대화나 작업을 이미 압축한 뒤의 두 번째 `/done`은 대상 범위가 없을
수 있습니다.

**왜 세션을 찾지 못하나요?** `--resume NAME`에는 존재하는 읽을 수 있는 세션이 필요합니다. `/list`나 선택기의 정확한 ID,
같은 `OCTOMIND_DATA_DIR`, 커스텀 이름에는 명시적 `--resume`을 쓰십시오. 격리 데이터:

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --name auth-refactor
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --resume auth-refactor
```

**왜 어제의 도구나 job이 없나요?** 재개는 실행 중이던 하위 프로세스가 아니라 대화 상태를 복원합니다. 필요한 연결을 다시 세우고, 멈출
때 실행 중이던 작업을 다시 확인하십시오. 다음에 선택하려면 종료 전에 동적 MCP 설정을 persist하십시오.
[동적 MCP 서버](06-dynamic-mcp-servers.ko.md)를 참고하십시오.

**왜 AI가 파일을 다시 봐야 하나요?** 저장한 대화 상태와 압축 요약은 옛 체크아웃을 설명할 수 있습니다. 특히 세션 밖 변경 후에는
계속하기 전에 현재 파일을 확인하게 하십시오.

## 영속성 레퍼런스

세션은 Octomind의 `sessions` 디렉터리에 있는 append-only `.jsonl.zst` 파일(zstd 압축 JSON 줄)입니다.

| 플랫폼 또는 재정의 | 디렉터리 |
|---|---|
| macOS/Linux 기본 | `~/.local/share/octomind/sessions/` |
| Windows 기본 | `%LOCALAPPDATA%/octomind/sessions/` |
| `OCTOMIND_DATA_DIR` 설정 | `$OCTOMIND_DATA_DIR/sessions/` |

재개는 메시지 기록과 `SUMMARY`, `COMPRESSION_POINT`, `RESTORATION_POINT`, `KNOWLEDGE_ENTRY`, `COMMAND` 같은 마커를
재생합니다. plan과 schedule 스냅샷은 각 상태를 복원합니다.

| 저장 상태 | 재개 동작 |
|---|---|
| 메시지, 도구 호출, 결과 | 압축/복원 마커 후 활성 뷰를 재구성 |
| 토큰·비용 회계 | 저장 누적 메타데이터와 이후 사용 기록 복원 |
| 압축 지식 | 유지 지식 항목 재생. 요약이 압축 범위를 대체 |
| 예약 | 읽을 수 있는 최신 `SCHEDULE_SNAPSHOT` 복원 |
| 모델과 역할 | 저장 상태 복원. 명시적 시작 재정의 우선 |
| 이미지/동영상 첨부 | 메시지 기록과 함께 직렬화. 활성 컨텍스트 가용성은 메시지 유지에 따름 |

실행 중 job과 동적 서버 등록은 런타임 상태입니다. 대화 저장이 백그라운드 프로세스를 다시 시작하거나 중단한 워크플로 실행을
재개하지 않습니다.

구현: [세션 재생](../../src/session/persistence.rs),
[압축](../../src/session/chat/conversation_compression/mod.rs),
[압축 범위](../../src/session/chat/conversation_compression/range.rs),
[기본 설정](../../config-templates/default.toml).

## 함께 보기

- [세션](../usage/05-sessions.ko.md)
- [컨텍스트 압축](../usage/08-compression.ko.md)
- [적응형 학습](../usage/13-learning.ko.md)
- [동적 MCP 서버](06-dynamic-mcp-servers.ko.md)
- [멀티 에이전트 위임](05-multi-agent-delegation.ko.md)
