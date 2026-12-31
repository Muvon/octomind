# 설정: TOML의 모델, 역할, MCP 설정

Octomind의 모델, 역할, 도구, 런타임 한도를 TOML로 설정합니다. 파일 위치, 병합 순서, 재정의도 다룹니다. 직접 TOML 설정을
관리하는 사용자를 위한 가이드입니다.

## 설정 만들기와 확인

TOML 설정이 없으면 Octomind가 기본 설정을 자동으로 만듭니다. 명시적으로 만들거나 확인할 수도 있습니다.

```bash
octomind config             # create config.toml when absent
octomind config --show      # display key effective settings
octomind config --validate  # validate the merged configuration
octomind config --upgrade   # run the current migration explicitly
octomind configure          # interactive provider, credentials, and model setup
```

설정이 없는 상태에서 처음 대화형 `octomind`나 `octomind run`을 실행하면, 템플릿을 쓰기 전에 초기 설정 과정에서 Octomind 허브, 자신의 제공업체, 건너뛰기 중 하나를 고를 수 있습니다. `octomind configure`는 주석과 다른 설정을 보존하면서 메인과 압축 모델 이름만
편집하며, 자격 증명은 사용자 `.env`에 따로 저장합니다. 직접 제공업체를 고르면, 에이전트의 작업을 확인하는 프로그램인 Besydr가 설치되어 있을 때 그 모델 설정도 제안합니다.

기본 템플릿은 `config-templates/default.toml`에서 바이너리에 내장됩니다. 이전 설정은 로드 중 자동으로 업그레이드하며,
마이그레이션은 교체하기 전에 원본 옆에 버전이 붙은 백업을 씁니다.

## 파일 위치

| 플랫폼 | 데이터 디렉터리 | 메인 설정 파일 |
|----------|----------------|------------------|
| macOS | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Linux | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Windows | `%LOCALAPPDATA%/octomind/` | `%LOCALAPPDATA%/octomind/config/config.toml` |

데이터 디렉터리에는 저장한 세션, 로그, 캐시 데이터, tap도 있습니다. 환경 변수 두 개가 설정과 상태를 옮깁니다.

| 변수 | 효과 |
|----------|--------|
| `OCTOMIND_DATA_DIR` | 설정과 기타 영속 상태의 플랫폼 데이터 디렉터리를 대체 |
| `OCTOMIND_CONFIG_PATH` | 특정 메인 설정 파일을 선택. 그 부모가 다중 파일 병합 디렉터리가 됨 |

별도의 영속 설정은 Octomind 시작 전에 데이터 디렉터리를 설정하십시오.

```bash
OCTOMIND_DATA_DIR="$HOME/.local/share/octomind-demo" octomind config --show
```

기존 대체 설정을 로드하려면 절대 경로를 사용하십시오. 옆의 모든 TOML 파일도 로드합니다.

```bash
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

`OCTOMIND_CONFIG_PATH`는 자격 증명을 옮기지 않습니다. 사용자 `.env`는 `<data-dir>/config/` 아래에 남습니다. 호스트 로컬
소켓과 PID 파일은 `OCTOMIND_DATA_DIR`이 아니라 시스템 런타임/임시 디렉터리를 사용합니다.

커스텀 설정 경로에서는 `config --show`가 여전히 표준 설정 경로로 출력에 라벨을 달고, `config --upgrade`는 그 표준
경로를 대상으로 합니다. 일반 로드는 선택한 커스텀 파일을 자동으로 마이그레이션합니다.

## 핵심 설정

기본 제공 루트 설정은 다음으로 시작합니다. 이 기존 키는 TOML 테이블 헤더보다 앞에서 편집하고 `[model]` 아래에 덧붙이지
마십시오. `version`은 마이그레이션 시스템에 맡기십시오.

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"

mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false

enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
auto_capabilities = true
```

`default` 값은 `octomind run`이 태그를 받지 않을 때 쓰는 태그입니다. `assistant`는 내장 `muvon/tap`의 전역 assistant
에이전트입니다. tap 에이전트와 같은 이름의 `[[roles]]` 로컬 역할이 우선합니다.

테마를 나열하고 선택합니다.

```bash
octomind config --list-themes
octomind config --markdown-theme dark
```

모든 루트 필드와 검증 규칙은 [설정 레퍼런스](../reference/03-config-reference.ko.md)를 참고하십시오.

## 모델 프로필과 용도

Octomind 자체가 모델을 호출하는 용도는 두 가지입니다.

| 용도 | 설정 | 사용처 |
|---------|---------------|----------|
| `main` | `[model]` | 활성 세션 대화와 캐시 keepalive |
| `compression` | `[compression.model]` | 대화 압축 결정과 요약 |

`[model]`은 모든 필드를 설정하며, 다른 프로필은 여기에서 출발합니다.

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

`[compression.model]`과 `[roles.model]`은 같은 필드를 부분 재정의로 받으며, 생략한 값은 `[model]`에서 상속합니다. 제공
템플릿은 압축에 이름이 `octohub:auto`인 자체 완전 프로필을 줍니다. Besydr 같은 플러그인은 여기가 아니라 자체 설정에서
모델을 고릅니다. Besydr의 모델 두 개는 기본값이 `octohub:auto`이고 허브 로그인이 필요합니다. 직접 제공업체를 고르면 `octomind configure`가 그 설정을 제안합니다.

모델 이름은 `provider:model`을 써야 합니다. 대화형 CLI의 모델 이름 우선순위:

```text
runtime override > active role profile > tap model mapping > main [model]
```

예를 들어 제공업체 자격 증명을 설정한 뒤:

```bash
octomind run -m 'openai:gpt-5.6-sol'
```

이는 세션 모델 이름을 바꿉니다. 압축은 자체 모델 프로필을 유지하므로 Octomind 허브에서 벗어날 때는 그것도 설정하십시오.
[AI 제공업체](04-providers.ko.md#자신의-키-사용)를 참고하십시오.

## 역할과 태그

이름은 로컬 `[[roles]]` 항목을, 없으면 그 이름의 tap 에이전트를 선택합니다. tap 에이전트 태그는 네임스페이스의 기본
에이전트 `<namespace>`(`developer`) 또는 비공개 tap의 변형 `<namespace>:<variant>`(`acme:reviewer`)이며,
`<namespace>:default`는 기본 에이전트입니다. 완전한 예, 프로필 상속, 도구 권한은 [역할](06-roles.ko.md)을 참고하십시오.

## MCP 서버

기본 레지스트리는 내장 MCP 서버 세 개를 선언합니다.

| 서버 | 도구 그룹 |
|--------|------------|
| `core` | 압축 어텐션이나 거버넌스를 켜면 `recall` |
| `orchestration` | tap, schedule, monitor 도구 |
| `runtime` | MCP, 스킬, 기능 관리 |

외부 서버는 `http`나 `stdio`를 사용합니다. stdio는 `PROJECT_MCP_COMMAND`를 설치한 MCP 서버 실행 파일의 절대 경로로
설정하십시오. 이 예는 인수 없이 stdio로 MCP를 지원한다고 가정합니다. 필요하면 `args`에 필수 인수를 추가하십시오. Octomind를
실행할 셸에서 경로를 export하십시오(사용자가 제공하는 경로로 바꾸십시오).

```bash
export PROJECT_MCP_COMMAND="/path/to/installed/mcp-server"
```

이 정의를 설정 디렉터리의 `mcp-project.toml`로 저장합니다.

```toml
[[mcp.servers]]
name = "project_tools"
type = "stdio"
command = "{{ENV:PROJECT_MCP_COMMAND}}"
args = []
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

그런 다음 해당 역할을 시작하고 서버를 확인합니다.

```bash
octomind run developer
```

```text
/mcp
```

`auto_bind`는 정확한 역할 이름과 일치합니다. 새로 추가한 참조에는 역할의 허용 목록이 비어 있지 않으면
`project_tools:*` 허가도 추가합니다. 등록만으로는 서버가 켜지지 않으므로 `auto_bind`나 역할의 `server_refs`를
사용하십시오. HTTP 헤더 값은 `{{ENV:KEY}}`를 지원하며, 명시적 `Authorization` 헤더가 없으면 HTTP 클라이언트가 MCP
인증 검색을 쓸 수 있습니다. HTTP 설정은 [MCP 도구](07-mcp-tools.ko.md)와
[설정 레퍼런스](../reference/03-config-reference.ko.md#mcp)를 참고하십시오.

## 다중 파일 설정

Octomind는 선택한 설정 디렉터리의 모든 `*.toml` 파일을 병합합니다.

1. `config.toml`을 먼저 로드합니다.
2. 다른 일반 TOML 파일을 알파벳순으로 로드합니다.
3. 이름이 `mcp-*.toml`인 파일을 마지막에 로드합니다. `mcp.toml`은 일반 파일입니다.
4. 테이블은 재귀 병합하며 뒤의 스칼라 값이 앞의 값을 대체합니다.
5. 테이블 배열은 이어 붙이고, 같은 `name` 항목은 마지막 항목만 남깁니다.
6. 다른 배열은 뒤의 값으로 대체합니다.

따라서 `mcp-project.toml` 같은 파일은 앞서 선언한 같은 이름 서버의 명시적 재정의가 됩니다. 마지막 같은 이름 배열
항목이 항목 전체를 대체하므로 필요한 서버나 역할 필드를 모두 반복하십시오. `OCTOMIND_CONFIG_PATH`를 설정해도 파일
이름이 정확히 `config.toml`인 것만 첫 우선순위를 받습니다.

예를 들어 이 부분 재정의를 `config.toml` 옆의 `settings.toml`에 넣고 병합 결과를 검증합니다.

```toml
log_level = "debug"

[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## 실행 중인 프로세스 다시 로드(Unix)

SIGHUP을 보내기 전에 실행 중인 프로세스가 Octomind 0.80.2 이상인지 확인하십시오. 이전 버전은 SIGHUP에서 종료될 수
있습니다. 실행 중 버전을 확인할 수 없으면 신호를 보내지 마십시오.

설정 파일을 저장한 뒤 Octomind 프로세스에 SIGHUP을 보냅니다.

```bash
kill -HUP <pid>
```

SIGHUP을 받으면 대화형·데몬 `octomind run`, `octomind acp`, `octomind server`는 원래 설정 디렉터리를 일반 병합 순서로, 원래
`-c` 재정의와 함께 읽습니다. 다시 로드는 파일을 만들거나 마이그레이션하지 않으며 `.env`를 다시 읽지 않습니다.
프로세스가 다시 로드를 거부하면 stderr나 서비스 로그에 이유를 보고하고 마지막으로 받아들인 설정을 유지합니다. 파일을
고치고 다시 신호를 보내십시오.
바뀐 기본 모델과 설정한 역할 모델, 새로 추가하거나 바꾼 `[taps]` 모델 재정의, 새로 추가하거나 바꾼 명시적 압축 모델
(`[compression.model]` `name`)은 새 세션과 같은 로컬 자격 증명 확인을 통과해야 합니다. tap이나 명시적 압축 모델
재정의를 제거하면 대체되는 모델이 시작 시 로드한 에이전트 정의에 달려 있을 수 있으므로 재시작이 필요합니다.
바뀌지 않은 선택은 설정을 반영할 때 다시 확인하지 않으며 제공업체에 연락하지 않습니다. 설정 파일을 나눴다면 모두 쓴 뒤 신호를
보내십시오.

같은 프로세스가 계속 실행되며 기존 세션과 WebSocket 연결은 열린 상태를 유지합니다. 새 세션과 다음 요청이나 inbox 턴은
모델 기본값, 요청 한도, 설정 명령 같은 받아들인 변경을 사용합니다. 진행 중인 턴은 자기 설정을 유지합니다.

기존 세션은 신호가 도착할 때가 아니라 다시 로드를 적용할 때 알림을 표시합니다. CLI는 stderr에 쓰고, JSONL과 WebSocket은
`status` 프레임을 보내며, ACP는 에이전트 thought 업데이트를 보냅니다. 알림은 모델이 바뀌었으면 새 모델을, 세션이
전환할 수 없었으면 유지한 모델과 이유를 알립니다. CLI에서 색상이 켜져 있으면 그 경고를 노란색으로 강조합니다.

기존 대화록은 처음의 system과 welcome 메시지를 유지합니다. 명시적 세션 모델 선택(`--model`, `/model` 포함)과
디스크에서 복원한 모델, WebSocket `/loglevel` 재정의(역할 전환을 포함), WebSocket·ACP 구조화 출력 모드는 보존합니다.
새 프로필이 기존 세션의 JSON 스키마를 강제할 수 없거나 대체 모델이 제공업체 자격 증명 검증에 실패하면, 그 세션은 이전
모델과 요청 설정을 유지하면서 다른 다시 로드 가능한 설정만 적용합니다. 이후 호환되는 다시 로드가 프로필을 갱신할 수
있습니다. `commands_v1`을 쓰는 WebSocket 클라이언트는 신호가 도착할 때가 아니라 다음 세션 바인드에서 갱신된 명령
메뉴를 받습니다.

역할 구성원이나 기본 역할, MCP 서버 항목(URL, 명령, 도구, 제한 시간 포함), 역할/전역 도구 권한, code mode, 기능 매핑이나
자동 허가, 도구에 영향을 주는 attention/governance 스위치를 바꾸려면 재시작하십시오. 샌드박스, 플러그인 정의,
텔레메트리, 내장 tap 출처, WebSocket 리스너 주소, 허용 origin, 연결 토큰은 시작 설정입니다.
`skills.auto_activation`, 웹훅 정의(`[[hooks]]`), `max_session_tokens_threshold` 변경도 재시작이 필요하며, 이 중
하나라도 포함한 다시 로드는 전체를 거부합니다. 다시 로드는 기존 MCP 연결을 재시작하거나 도구 맵을 다시 만들지 않습니다.
Windows는 이 신호를 지원하지 않습니다.

## Tap과 기능 재정의

`[capabilities]`는 tap 안의 제공업체 파일을 선택합니다. 기능에 재정의가 없으면 제공업체 이름은 `default`입니다.

```toml
[capabilities]
codesearch = "octocode"
```

`[taps]`는 tap 에이전트의 모델 이름만 바꾸며, 활성 역할 프로필이 재정의하기 전까지 나머지 메인 모델 프로필은
상속합니다.

```toml
[taps]
"developer" = "ollama:glm-5.3"
```

이 예에는 tap에 선택한 기능 제공업체 파일이, Ollama에 선택한 모델이 필요합니다. 둘 중 하나를 기존 테이블에 적용한 뒤
실행합니다.

```bash
octomind run developer
```

내장 tap과 서비스할 리비전은 `[registry] tap`과 `ref`로 설정합니다. [설정 레퍼런스](../reference/03-config-reference.ko.md)를
참고하십시오.

## 프로젝트 지침과 템플릿 변수

작업 디렉터리에 `AGENTS.md`가 있으면 Octomind가 비어 있지 않은 내용을 새 세션에 프로젝트 지침으로 로드하고, 역할
`system`과 `welcome` 텍스트와 같은 자리표시자를 확장합니다.

예를 들어 프로젝트의 `AGENTS.md`에 다음을 넣습니다.

```text
Working directory: {{CWD}}
Explain your proposed changes before editing files. Preserve unrelated changes.
```

| 자리표시자 | 값 |
|-------------|-------|
| `{{CWD}}` | 현재 작업 디렉터리 |
| `{{ROLE}}` | 활성 역할. 확장에 역할이 주어지지 않으면 `unknown` |
| `{{DATE}}` | 현재 날짜와 시간대 |
| `{{SHELL}}` | 현재 셸 정보 |
| `{{OS}}` | 운영 체제 정보 |
| `{{BINARIES}}` | 감지한 개발 도구 |
| `{{GIT_STATUS}}` | Git 상태. 사용할 수 없으면 빈 문자열 |
| `{{GIT_TREE}}` | 프로젝트 파일 트리. 사용할 수 없으면 빈 문자열 |
| `{{README}}` | 루트 README 내용. 사용할 수 없으면 빈 문자열 |
| `{{SYSTEM}}` | 셸, OS, 디렉터리, 도구 정보를 합친 것 |
| `{{CONTEXT}}` | README, Git 상태, 파일 트리 컨텍스트를 합친 것 |

컨텍스트 값 확인:

```bash
octomind vars            # list names
octomind vars --preview  # preview values (-p)
octomind vars --expand   # print full values (-e)
```

`octomind vars`는 `{{HOME}}`도 보고하지만, `{{HOME}}`은 역할 프롬프트나 `AGENTS.md`에서 확장하지 않습니다. 반대로
역할 프롬프트 확장은 `{{ROLE}}`을 지원하지만, 독립 `vars` 명령에는 나열할 활성 역할 값이 없습니다.

## 문제 해결

**설정 편집이 왜 무시되나요?** 병합 디렉터리의 뒤 파일을 확인하고, 키가 올바른 테이블 헤더 아래에 있는지 확인하십시오.
편집 후 검증합니다.

```bash
octomind config --validate
octomind config --show
```

**export한 자격 증명이 왜 다른 값에 밀리나요?** 로드 순서는 셸 환경, 사용자 `<data-dir>/config/.env`, 작업 디렉터리
`.env`이며 뒤 파일이 앞의 값을 덮어씁니다. 예는 [AI 제공업체](04-providers.ko.md#환경-파일-우선순위)를
참고하십시오.

## 함께 보기

- [설정 레퍼런스](../reference/03-config-reference.ko.md) — 전체 필드 레퍼런스
- [환경 변수](../reference/04-environment-variables.ko.md) — 런타임과 자격 증명 변수
- [AI 제공업체](04-providers.ko.md) — 모델 게이트웨이와 제공업체 설정
- [압축](08-compression.ko.md) — 압축 동작과 설정
- [Besydr 플러그인](14-supervisor.ko.md) — `plugins` 목록과 Besydr가 octomind에 하는 일
- [워크플로](09-workflows.ko.md) — 외부 워크플로 설정
