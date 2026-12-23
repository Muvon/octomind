# 마이그레이션 가이드: Octomind와 설정 업그레이드

기존 Octomind 설치를 업그레이드하거나 직접 작성한 설정을 현재 설정 스키마(버전 32)로 옮길 때 사용하는 가이드입니다.
모델과 도구 설정의 변경, 업그레이드 후 설정을 로드할 수 없을 때의 복구를 다룹니다.

## 백업과 업그레이드

설정 로드는 `config --show`와 `config --validate`를 포함해 어떤 명령 핸들러가 실행되기 전에도 선택한 파일을
업그레이드할 수 있습니다. 같은 디렉터리의 다른 파일도 포함되도록 먼저 설정 디렉터리 전체를 백업하십시오.
표준 설정 위치의 Linux/macOS:

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
cp -R "$migration_config_dir" "${migration_config_dir}.before-upgrade"
octomind config --upgrade
octomind config --validate
```

`.before-upgrade`가 이미 있으면 사용하지 않는 백업 대상을 고르십시오. 등록된 마이그레이션 체인은 이전 파일을 스키마
`35`로 업그레이드하며, 버전이 없으면 `0`으로 취급합니다. 선택한 파일을 원자적으로 교체하기 전에 백업을 만들고 백업
경로를 출력합니다. 마이그레이션 단계가 소유한 필드만 변환하므로, 업그레이드된 버전 표시가 과거 설정에 현재 필수 필드가
모두 있음을 증명하지는 않습니다.

마이그레이션을 강제하거나 건너뛰려고 `version`을 편집하지 마십시오. 이미 최신인 파일은 `--upgrade`가 고치지 않습니다.

### 설정 파일 위치

| 설정 | 선택하는 것 |
|---|---|
| Linux/macOS 기본 | `~/.local/share/octomind/config/config.toml` |
| Windows 기본 | Local AppData `octomind\config\config.toml` |
| `OCTOMIND_DATA_DIR` | 설정, 세션, 자격 증명, 로그, 기타 영속 상태의 데이터 루트 |
| `OCTOMIND_CONFIG_PATH` | 로드/자동 업그레이드할 설정 파일. 상위 디렉터리의 다른 TOML 파일도 함께 읽음 |

이전 설정 위치를 검색하지 않습니다. 다른 곳에 저장한 파일을 마이그레이션하려면 전체 경로를 설정하십시오.
예를 들어 이전 파일이 `~/.config/octomind/config.toml`이라면:

```bash
cp -R "$HOME/.config/octomind" "$HOME/.config/octomind.before-upgrade"
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

이렇게 시작하면 병합 설정을 검증하기 전에 선택한 파일을 자동으로 업그레이드합니다. 명시적 `config --upgrade` 핸들러는
`OCTOMIND_CONFIG_PATH`가 다른 파일을 골라도 `<data-root>/config/config.toml`을 대상으로 하므로, 커스텀 경로에는 위의
검증 명령을 사용하십시오. 사용자 범위 `.env`는 `<data-root>/config/` 아래에 남습니다.

### 단일 설정 분할

로더는 `config.toml`을 먼저, 다른 `*.toml` 파일을 알파벳순, `mcp-*.toml` 파일을 알파벳순으로 마지막에 병합합니다.
테이블은 재귀 병합하고, `[[roles]]`와 `[[mcp.servers]]` 같은 배열의 같은 이름 항목은 마지막 항목 전체로 대체합니다.
`server_refs` 같은 스칼라 배열은 대체합니다.

백업은 그 디렉터리 밖이나 `.toml`이 아닌 접미사로 두십시오. 예를 들어 완전한 서버 항목을 같은 디렉터리의 `mcp-servers.toml`로 옮깁니다.

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []
```

이는 앞선 `runtime` 항목을 대체합니다. 버전 업그레이드 체인은 선택한 설정 파일에만 실행되고 다른 파일 전체에 실행되지는 않습니다. 오버레이에 오래된 키, 중복 역할, 서버 타입이 있는지도 검토하십시오.

## 모델 프로필과 제공업체 형식

버전 `12`는 이전 루트 모델 문자열과 평면 생성 설정을 `[model]`로 옮깁니다.
이 완전한 예는 명시적 제공업체/모델 선택을 유지합니다.

```toml
[model]
name = "openrouter:anthropic/claude-sonnet-4-6"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

모든 모델 이름은 `provider:model` 형식이 필요합니다. Octomind가 스스로 모델 요청을 보내는 용도는 메인 대화와 압축 두 가지이며, 역할은 메인 프로필을 재정의할 수 있습니다.

| 프로필 | 용도와 상속 |
|---|---|
| `[model]` | 필수 완전 메인 기준 |
| `[roles.model]` | 그 역할의 메인 요청에 대한 부분 재정의. 생략 필드는 메인 상속 |
| `[compression.model]` | 압축 결정과 요약. 생략 필드는 메인 상속 |

버전 `12` 마이그레이션은 `[compression.decision]`을 `[compression.model]`로, 그 `model` 키를 `name`으로
바꿉니다. `[supervisor.model]`에 중첩했던 supervisor 모델 설정은 버전 32에서 supervisor와 함께 사라졌습니다.
[버전 32 참고](#version-32-supervisor-moved-to-a-plugin)를 보십시오. 마이그레이션한 압축 블록은 빠진 매개변수를
템플릿에서 채우므로, 메인 프로필 변화를 따라가게 할 의도였다면 이 명시 값을 검토하십시오.

메인 설정을 공유하면서 압축 모델 이름만 재정의하려면 기존 블록을 다음으로 바꿉니다.

```toml
[compression.model]
name = "octohub:auto"
```

tap 매핑과 워크플로 단계의 `model` 필드는 프로필 테이블이 아니라 문자열로 남습니다. 설정의 tap 재정의는 다음과
같습니다.

```toml
[taps]
"developer" = "octohub:auto"
```

기본 제공 메인·압축 프로필은 `octohub:auto`를 사용합니다. 마이그레이션은 의도한 모델 선택을 그 기본값으로 바꿀 필요가
없습니다. 기본값은 다음으로 인증합니다.

```bash
octomind login
```

제공업체별 자격 증명은 [제공업체](../usage/04-providers.ko.md)를 참고하십시오.

### API 키는 환경 전용

제공업체 자격 증명은 환경에서 읽습니다. 자격 증명을 환경으로 옮긴 뒤 `api_key`를 담은 레거시 제공업체 블록을
제거하십시오. `octomind login`은 `OCTOHUB_API_KEY`를 사용자 범위 `.env`에 저장합니다. `config --api-key`는
설정 파일 키를 지원하지 않는다고 알릴 뿐입니다. 다른 제공업체에는 제공업체가 발급한 키로 바꿔 넣습니다.

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

프로젝트 `.env` 값이 사용자 범위 `.env` 값을, 그것이 프로세스 환경을 덮어씁니다. 이전 키가 계속 이기면
[일반 문제](01-common-issues.ko.md#key-not-found)를 참고하십시오.

## 역할 설정

레거시 이름 있는 역할 테이블을 완전한 `[[roles]]` 항목으로 바꿉니다. 내장 서버를 쓰는 로컬 역할:

```toml
[[roles]]
name = "developer"
system = "You are the project developer. Work in {{CWD}}."
welcome = ""

[roles.model]
name = "openrouter:anthropic/claude-sonnet-4-6"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*"]
```

| 레거시 설정 | 현재 조치 |
|---|---|
| `[developer]` 같은 이름 있는 테이블 | `name`, `system`, `welcome`이 있는 `[[roles]]` 사용 |
| 역할 `enabled` | 제거. 정의한 역할은 선택 가능 |
| 역할 `enable_layers`나 `workflow` | 제거. 여러 단계 오케스트레이션은 외부 워크플로 CLI 사용 |
| 평면 역할 모델 설정 | 지원하는 재정의를 `[roles.model]`에 |
| MCP `enabled` | `[roles.mcp].server_refs`로 서버를 선택하고 `allowed_tools`로 도구 허용 |

위의 로컬 역할은 다음으로 시작합니다.

```bash
octomind run developer
```

루트 `default`는 템플릿에서 `assistant`이며 `run`, `acp`, `server`가 태그를 받지 않을 때 적용합니다.
새 로컬 역할을 기본으로 하려면 테이블 헤더보다 앞에 설정합니다.

```toml
default = "developer"
```

## MCP 설정

레거시 `[mcp].enabled`나 `providers` 목록 대신 명시적 서버 항목을 사용합니다.

```toml
[mcp]
allowed_tools = []

[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
```

각 서버는 자체 타입, 제한 시간, 도구 목록을 가집니다. 정적 서버는 `server_refs`나 정확한 `auto_bind` 일치로
선택합니다. 빈 역할 `allowed_tools`는 허용 목록 필터가 없다는 뜻이고, 비어 있지 않으면 일치하는 허가가 필요합니다.

### 런타임 네임스페이스 이동

현재 내장 도구는 서버 세 개로 나뉩니다.

| 서버 | 현재 도구 |
|---|---|
| `core` | `recall`(압축 어텐션이나 거버넌스를 켜면 제공) |
| `runtime` | `mcp`, `skill`, `capability` |
| `orchestration` | `tap`, `schedule`, `monitor` |

`plan` MCP 도구는 없습니다. 플러그인이 계획을 설정하고 `/plan`이 표시합니다.
직접 작성한 설정에 빠진 서버 블록을 추가하십시오. 템플릿에는 이미 있습니다.

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []

[[mcp.servers]]
name = "orchestration"
type = "builtin"
timeout_seconds = 30
tools = []
```

위의 로컬 역할 예제가 이 서버를 허용합니다. 필요 없는 서버의 참조와 허가는 제거하십시오.
위임하려면 `orchestration:tap`을 명시적으로 허용합니다. 설정 v36은 기본 ACP 래퍼를 제거하며,
커스텀 `[[agents]]` 항목은 tap 역할로 수동 마이그레이션해야 합니다. 새 세션에서 도구를 확인합니다.

```text
/mcp list
/plan
```

### 파일 시스템은 외부, 프로세스 서버는 `stdio`

`filesystem`은 내장이 아닙니다. 기본 설정에는 서버 항목이 없고, tap/기능 설정이 외부 서버를 제공할 수 있습니다. 역할의
`server_refs`만으로는 서버가 생기지 않습니다.

설정이 `filesystem`을 `type = "builtin"`으로 선언하면, 선택한 tap이 서버를 제공하는 경우 그 블록을 제거하십시오.
서버 설정을 직접 소유하고 `octofs`를 설치했다면 다음으로 바꿉니다.

```toml
[[mcp.servers]]
name = "filesystem"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`auto_bind`에는 정확한 역할 이름을 사용합니다. 위의 로컬 역할에는 `["developer"]`로 바꿉니다.
역할의 허용 목록이 비어 있지 않으면 자동 바인드한 서버는 와일드카드 허가도 받습니다.

TOML 서버 타입은 `"stdio"`이며 `"stdin"`이 아닙니다. 업그레이드 체인은 서버 타입을 다시 쓰거나 내장 파일 시스템
선언을 바꾸지 않습니다. 정적 역할 연결은 [일반 문제](01-common-issues.ko.md#tool-not-found)를 참고하십시오.

## 명령 설정

사용자가 호출하는 명령은 `[[commands]]`에 둡니다. 다음은 기본 제공 `reduce` 항목입니다. 같은 이름을 하나 더 추가하지
말고 오래된 항목을 교체하십시오.

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

`[[layers]]`는 더 이상 없습니다. 이전 항목을 삭제하십시오. `octomind config --validate`가 알 수 없는 키로 보고하고
종료 코드 1을 냅니다.
`command`는 ACP 프로세스와 역할을 선택하며, 모델, 시스템 프롬프트, MCP 설정은 그 역할에 속합니다.
템플릿에는 위에서 사용한 `reduce` 역할이 있습니다.

| 필드 | 요구 사항 |
|---|---|
| `name`, `description`, `command` | 필수 문자열 |
| `input_mode`, `output_mode`, `output_role` | 필수. 여기서는 모든 기록을 assistant 출력으로 대체 |
| `workdir` | 선택. 기본 `"."` |

레거시 `builtin`, `enabled`, `enable_tools`, `model`, `max_tokens` 필드를 제거하십시오. 세션 안에서 명령을
실행합니다.

```text
/run reduce
```

### 워크플로 설정 마이그레이션

메인 설정의 `[[workflows]]`와 역할 `workflow` 필드는 현재 워크플로 스키마가 아닙니다.
레거시 워크플로 정의는 [워크플로](../usage/09-workflows.ko.md)를 사용해 독립 파일로 옮기십시오.
셸에서 `octomind workflow <file.toml>`로 파일을 실행하거나, tap 워크플로는 세션 안에서
`/workflow <name> <input>`을 사용합니다. 프로젝트에 독립 파일을 `workflow.toml`로 저장했다면:

```bash
octomind workflow workflow.toml --dry-run
printf '%s\n' 'Review the project and summarize the findings.' | octomind workflow workflow.toml --format jsonl
```

`--dry-run`은 단계를 실행하지 않고 정의를 검증해 계획을 출력합니다. 실행에는 비어 있지 않은 stdin이 필요하며,
`--format jsonl`은 단계 결과와 합산 비용을 stdout에 노출합니다. 워크플로 파일은 설정 디렉터리 밖에 두십시오. 그 안의
모든 `.toml`은 설정으로 취급됩니다.

## CLI와 세션 명령

`octomind run`은 메시지 인수가 아니라 선택적 태그를 받습니다. 일회성 호출을 옮기려면 프롬프트를 파이프합니다.

```bash
printf '%s\n' 'Explain this project.' | octomind run --format plain
```

| 명령 | 현재 동작 |
|---|---|
| `/save` | 지원하지 않음. 세션은 정상 CLI 종료를 포함해 자동 저장 |
| `/skill` | 스킬 나열. 숫자는 페이지, `*`는 필터, 정확한 이름은 활성화 전환 |
| `/plan` | 플러그인이 설정한 계획의 읽기 전용 표시. 플러그인이 없으면 계획 없음 |
| `/done` | 명시적 작업 경계에서 강제 압축 |
| `/help` | 세션 명령 목록 표시 |

검색과 확인:

```text
/help
/skill
/skill 2
/skill *review*
/plan
```

스킬을 전환하려면 `NAME`을 `/skill`이 반환한 정확한 이름으로 바꿉니다.

```text
/skill NAME
```

전체 명령 목록은 [세션 명령](../reference/02-session-commands.ko.md)을 참고하십시오.

## 자주 묻는 업그레이드 질문

### `--upgrade`가 실행되기 전에 검증이 왜 실패하나요?

CLI는 명령 디스패치 전에 설정을 로드하고 검증합니다. 잘못된 TOML이나 호환되지 않는 주변 파일이 그곳에서 멈출 수
있습니다. 오류에 나온 파일을 고치고, 필수 필드를 [템플릿](../../config-templates/default.toml)과 비교한 뒤 다시
시도하십시오.

```bash
octomind config --validate
```

이미 `35`가 찍힌 파일은 다시 마이그레이션하지 않습니다. 빠진 필드를 고치려고 버전을 낮추지 말고, 템플릿의 빠진 필드를
알맞은 테이블에 복원하십시오. 특히 스칼라 압축 키는 중첩 `[compression.attention]`이나 `[compression.model]` 헤더
앞에 두십시오.

### 역할이나 서버의 설정이 왜 사라졌나요?

뒤의 같은 이름 배열 항목이 앞 항목 전체를 대체합니다. 같은 디렉터리의 모든 `.toml` 파일, 특히 `mcp-*.toml`을 확인하고 우선하는
완전한 역할/서버 항목을 유지하십시오. 그런 다음 로드한 설정과 새 세션을 확인합니다.

```bash
octomind config --show
octomind run
```

```text
/mcp full
```

### 이전 설정은 어떻게 복구하나요?

업그레이드 전에 만든 디렉터리 사본을 사용하십시오. Linux/macOS에서는 설정을 저장할 수 있는 세션을 중지한 뒤,
업그레이드된 디렉터리를 옮겨 두고 백업을 제자리에 복사합니다(사용하지 않는 `.after-upgrade` 대상을 고르십시오).

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
mv "$migration_config_dir" "${migration_config_dir}.after-upgrade"
cp -R "${migration_config_dir}.before-upgrade" "$migration_config_dir"
```

커스텀 위치라면 백업한 디렉터리를 사용하십시오. 복원한 이전 설정으로 현재 바이너리를 시작하면 다시 업그레이드합니다.
바이너리가 지원하는 스키마보다 새로운 설정은 거부하므로, 버전 번호를 바꾸지 말고 호환 바이너리나 그에 맞는 백업을
사용하십시오.

## 압축과 Supervisor 마이그레이션 참고

다음은 등록된 체인이 구현한 변환이며, 지원하는 이전 주 설정에는 직접 적용할 필요가 없습니다.

| 대상 버전 | 변환 |
|---|---|
| `3` | 없으면 `compression.analysis_findings_max_tokens`와 attention 설정 추가 |
| `4` | `compression.pressure_levels`를 `threshold`로 대체 |
| `5` | 빠진 supervisor gate와 plan 설정 추가 |
| `6` | 쓰지 않는 압축 hint 설정 제거 |
| `7` | 쓰지 않는 supervisor judges, delegate gate, detector 옵션, gate/plan 예산 설정 제거 |
| `8` | `compression.decision.ignore_cost` 제거 |
| `9` | `supervisor.condense.adaptive` 추가(템플릿 기본 `false`) |
| `10` | 학습 `backend`, `store`, `retrieve` 제거. supervisor 학습은 파일 사용 |
| `11` | `supervisor.learning.evolution.enabled` 추가(템플릿 기본 `false`) |
| `12` | 모델 프로필을 중첩하고 별도 supervisor 하위 시스템 모델 설정 제거 |
| `18` | `supervisor.learning.evolution` shadow 제어 임계값(`min_samples`, `noise_margin`, `cost_allowance`, `cost_per_gain`, `max_trial_uses`) 추가 |
| `14`–`17`, `19` | 폐기된 평가 테이블 삽입 단계. 기존 레거시 값은 버전 22가 변환 |
| `20` | timing 보정 섹션 추가 |
| `21` | 선택적 hindsight 섹션 추가 |
| `22` | 평가 라우팅을 `[decision]`으로 이동. 레거시 supervisor 스위치 6개를 `decision.supervisor`로 OR |
| `27` | 선택적 advise 섹션 추가 |
| `32` | `[supervisor]`와 `[decision]` 제거, `max_identical_rounds`를 루트로 이동, Besydr 플러그인 항목 추가. 아래 참고 |
| `35` | `config.toml`과 옆의 다른 `.toml` 파일의 `default`, `[taps]` 키, 플러그인 `roles`, MCP `auto_bind`에서 폐기된 커뮤니티 tap 태그를 현재 에이전트로 다시 씀(예: `content:editor`를 `writer`로). 비공개 tap의 `acme:reviewer` 같은 변형을 포함한 다른 태그는 그대로. 다시 쓴 태그마다 한 줄 출력. 이전 템플릿이 제공한 것과 같은 로컬 `assistant` 역할도 제거(바꾼 역할은 tap 에이전트를 가린다는 알림과 함께 유지)하고, 템플릿의 `registry.tap`과 `registry.ref`를 추가 |

버전 `22`는 레거시 model, recall, 스킬, capabilities, compression 값과 주석을 보존합니다.
이전 authorizer, condense, distill, plan, gate, evolution 스위치는 `supervisor` 플래그 하나가 됩니다. 하나라도 true면
적격 supervisor 결정과 evolution 채점을 켭니다. 빠진 필수 플래그는 템플릿에서 오며, 형식이 틀린 값과 충돌하는 신/구
테이블은 쓰기 전에 업그레이드를 중단합니다. 단일 파일, 디렉터리 재정의, 에이전트 매니페스트 경계의 마이그레이션 안 된
레거시 테이블은 거부합니다. 비었거나 없는 `decision.model`은 라우팅을 끄며, 불리언 다섯 개는 모두 필수이고 알 수 없는
decision 키는 거부합니다.

버전 `4`는 기존 임계값을 보존하고, 없으면 가장 낮은 이전 pressure-level 임계값, 이전 임계값도 없으면 템플릿 값을
사용합니다.

기본 제공 압축 발동값은 `120000` 토큰입니다. 현재 압축 설정을 복원하려면 기존 테이블에서 이 키를 갱신하십시오. 다음은
완전한 설정이 아닌 조각입니다.

```toml
[compression]
threshold = 120000
```

### 버전 32: supervisor를 플러그인으로 이동

버전 32 이전의 octomind에는 내장 supervisor가 있었습니다. 완료 확인, 도구 승인, 세션에서 배운 교훈, 긴 도구 출력의
응축, 계획 관리자, 생성 스킬과 규칙입니다. 그 코드는 octomind에서 사라졌습니다. 별도 프로그램
[Besydr](https://besydr.com/docs)가 플러그인으로 이 일을 합니다. 버전 32 업그레이드는 `config.toml`에 다음을
합니다.

| 변경 | 세부 |
|---|---|
| `[supervisor]`, 모든 `[supervisor.*]` 테이블, `[decision]` 제거 | Octomind는 더 이상 읽지 않습니다. |
| 제거한 테이블 저장 | 주석을 포함해 그대로 설정 디렉터리의 `config.toml` 옆 `besydr-carry/supervisor.toml`에 저장합니다. Besydr는 첫 실행에서 그 파일을 한 번 읽어 자체 설정 파일로 가져갑니다. 이전 설정에 두 테이블 중 하나가 있었을 때만 파일을 씁니다. 업그레이드 중 경로가 담긴 메시지를 출력합니다. |
| `max_identical_rounds`를 루트로 이동 | `supervisor.max_identical_rounds` 값을 유지합니다. octomind는 여전히 반복 도구 라운드를 직접 멈춥니다. |
| 이름이 `besydr`인 `plugins` 항목 추가 | 그 이름의 플러그인이 이미 있지 않은 경우. `supervisor.enabled = false`였으면 항목에 `enabled = false`가 설정됩니다. |

Besydr는 처음 사용할 때 스스로 설치합니다. `besydr` 프로그램이 없으면 octomind가 항목이 지정한 서명 릴리스에서
내려받으며 스스로 업데이트하지 않습니다. octomind가 이전에 배운 교훈은 Besydr가 첫 실행에서 가져옵니다. `/learning`
명령은 이제 플러그인에서 오며, 숨겨진 `octomind distill` 명령은 사라졌습니다.
`octomind evaluate` 명령은 제거되었습니다. Octomind에는 자체 평가 모델이 없으며 판정은 Besydr가 맡습니다.

octomind를 일반 에이전트 루프로 계속 실행하려면 `besydr` 항목에 `enabled = false`를 설정하거나 삭제하십시오.
[플러그인](../usage/14-supervisor.ko.md)과 [설정 레퍼런스](../reference/03-config-reference.ko.md#plugins)를 참고하십시오.

## 함께 보기

- [일반 문제](01-common-issues.ko.md) — 자격 증명, MCP, 세션, 전송 문제 해결
- [설정](../usage/03-configuration.ko.md) — 설정 구성과 병합
- [설정 레퍼런스](../reference/03-config-reference.ko.md) — 현재 필드와 기본값
- [MCP 도구](../usage/07-mcp-tools.ko.md) — 서버와 도구 접근 설정
- [워크플로](../usage/09-workflows.ko.md) — 독립 워크플로 정의
