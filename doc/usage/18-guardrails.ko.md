# 가드레일: 안전한 AI 에이전트 정책, 훅, 검증기

`.agents/guardrails.toml`로 AI 에이전트 가드레일을 설정합니다. 세션 입력 변환, 일치하는 도구 호출 거부, 피드백 스크립트
실행입니다. 이 규칙을 설정하고 실행 경계를 확인하는 프로젝트 작성자를 위한 가이드입니다.

사용자 요청에 대한 의미 검사는 Besydr 플러그인의 도구 허가 검사(기본 켜짐)가 담당합니다. 도구 실행 전에 동작합니다.
[Besydr 플러그인](14-supervisor.ko.md)과 [Besydr mechanics](https://besydr.com/docs/mechanics)를 참고하십시오.

## 시작하기

프로젝트 루트에서 입력 변환 스크립트를 만듭니다.

```bash
mkdir -p .agents scripts
cat > scripts/prepare-input.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' 'Project rule: distinguish observed results from assumptions.'
cat
EOF
chmod +x scripts/prepare-input.sh
```

`.agents/guardrails.toml`에 이 항목을 추가합니다(파일이 없으면 만듭니다).

```toml
[[pipe]]
name = "prepare"
command = "./scripts/prepare-input.sh"
roles = ["developer"]
```

로드하려면 새 세션을 시작합니다.

```bash
printf '%s\n' 'Explain the project rule added to this request.' | octomind run developer --format jsonl
```

파이프가 입력 앞에 규칙을 붙입니다. 아래 예는 그 파일의 대안이거나 추가입니다. 메시지는 최대 하나와 일치할 수 있으므로 여러
catch-all pipe를 결합하지 마십시오. 스크립트 예는 Unix와 명시한 인터프리터 설치를 가정하며, 저장 후 각 파일을 실행
가능하게 하십시오. `command`와 `script`는 인수가 있는 셸 명령 문자열이 아니라 실행 파일 경로입니다.

## 개요

| 섹션 | 단계 | 하는 일 | 부수 효과 |
|---|---|---|---|
| `[[pipe]]` | 모델 전 | 모델이 보기 전에 사용자 입력 변환/검증 | 0이 아닌 종료 → 강제 중지. stdout이 사용자 메시지 대체 |
| `[[guard]]` | 호출 전 | 도구 실행 차단 | 합성 오류 결과를 모델에 반환 |
| `[[hook]]` | 결과 후 | 도구 결과에 스크립트 실행 | 0이 아닌 종료 → 스크립트 stdout을 세션 inbox에 넣음(이후 요청에 시스템 관리 피드백으로 전달) |
| `[[validator]]` | 턴 종료 | assistant 최종 메시지 후 스크립트 실행 | 0이 아닌 종료 → `<validation>`으로 감싼 stdout을 세션 inbox에 넣음 |

넷 모두 같은 파일에 있습니다. 필수는 없으며, 파일이 없으면 직접 작성한 규칙이 없습니다. 플러그인은 세션에 추가 규칙을 등록할 수
있고, Octomind는 직접 작성한 규칙 뒤에 덧붙입니다([자주 묻는 질문](#자주-묻는-질문) 참고).

**멈출 수 있는 것과 유도만 하는 것:** `[[pipe]]`와 `[[guard]]`만 *차단*할 수 있습니다. 파이프는 모델이 보기 전에 메시지를,
guard는 실행 전에 도구 호출을 멈춥니다. `[[hook]]`과 `[[validator]]`는 *유도*만 합니다. 피드백이 도구 결과를 되돌리지
않으며, 모델이 다음 턴에 읽는 메시지를 inbox에 넣습니다.

## 파일 위치

`<workdir>/.agents/guardrails.toml` — 세션 시작 시 새로 로드합니다. 파싱 오류는 stderr에 출력하고 직접 작성한 규칙 없음으로
취급하며, 깨진 파일이 대화형 세션을 중단시키지 않습니다. 아무도 답할 수 없는 실행(파이프 입력이나 `--format`,
`--daemon` 유무 무관)은 대신 파싱 오류와 0이 아닌 종료로 시작에 실패하므로, 강제하려던 규칙 없이 실행하는 일이
없습니다.

규칙과 런타임 기록은 세션 범위입니다. 편집은 핫 리로드하지 않습니다. 규칙을 다시 로드하고 기록을 초기화하려면 새 세션을
시작하십시오.

규칙이 실행하는 스크립트는 규칙과 함께 스냅샷합니다. 규칙 로드 시 내용을 읽고, 실행마다 작업 디렉터리의 파일이 아니라
Octomind 데이터 디렉터리의 비공개 사본(`<data>/guardrails/`)을 실행합니다. 따라서 세션 중 파이프, 훅, validator
스크립트를 편집해도 규칙은 그대로 실행하며 편집은 다음 리로드에 적용합니다. 에이전트가 스크립트를 다시 써서 규칙을 바꾸거나
끄는 것도 막습니다. 규칙 로드 시 없던 스크립트는 세션 중에 나타나도 가져오지 않습니다.

`$0`이 비공개 사본을 가리키므로, 자기 옆의 파일을 로드하는 스크립트는 `dirname "$0"` 대신
`$OCTOMIND_SCRIPT_DIR`(원본 스크립트 디렉터리)를 사용해야 합니다. 작업 디렉터리 상대 경로는 계속 작동합니다. `cwd`는
여전히 세션 작업 디렉터리입니다.

## 매칭 DSL

`match`(guard, 훅)와 `when` 항목(guard, validator) 안에서 씁니다.

```text
capability                       # any call to that capability
capability(regex)                # regex matched against full args JSON
capability(arg_name=regex)       # regex matched against a specific arg
```

- **capability** = tap 매니페스트나 런타임 오버레이에서 해석한 정확한 MCP 기능 이름(예: `shell`, `filesystem-read`,
  `filesystem-write`). 접두사나 퍼지가 아니라 동등 비교이며, 도구 이름이나 MCP 서버 이름은 해석한 기능의 정확한 이름이기도
  할 때만 작동합니다. 소유 기능이 없는 도구는 일치하지 않습니다.
- **전체 args JSON 정규식** = 호출의 params 객체를 JSON으로 직렬화해 일치. 임의 인수 패턴에 사용.
- **인수 지정** = 그 인수 값에만 정규식 일치. 문자열 인수는 그대로(따옴표 없이), 배열/객체/숫자는 JSON 형태에 일치. 예:
  `paths=secret`은 haystack이 `["a","b/secret.env"]`가 되므로 `paths=["a","b/secret.env"]`와 일치합니다.

> **단어 하나, 네임스페이스 둘.** "capability"라는 단어는 **서로 다른 두 의미**로 세 곳에 나오므로 주의하십시오.
> - `match` / `when` 대상과 훅 페이로드(`capability` 필드 / `OCTOMIND_CAPABILITY` 환경 변수)에서는 **기능 이름**, 즉 도구를 소유한 해석된 tap 기능(예: `shell`, `filesystem-read`)입니다.
> - `[[guard]] has`에서는 **MCP 서버 이름**, 즉 역할에서 활성인 설정 `[[mcp.servers]]` 항목 이름(예: `core`, `runtime`, `orchestration`, `filesystem`)입니다. 기능 이름이 *아니므로* `has = "filesystem-read"`는 실제 설정 서버 이름이기도 할 때만 작동합니다.

### 도구 호출이 기능으로 해석되는 방식

`match` / `when` 대상과 훅의 `capability`/`OCTOMIND_CAPABILITY` 값은 모두 **기능 이름**을 씁니다. Octomind는
호출의 `(server, tool)` 쌍을 다음과 같이 이름으로 해석합니다.

1. **정적 tap 매니페스트 먼저** — 설치한 모든 기능의 `allowed_tools`에서 `(server, tool) → capability` 맵을 만듭니다.
  기능은 `allowed_tools`가 `server:tool`(정확)이나 `server:*`(와일드카드)를 나열할 때 도구를 "소유"합니다. 정확
  `(server, tool)` 항목이 `server:*`보다 우선하며, 각 맵에서 처음 발견한 소유자가 우선합니다.
2. **런타임 오버레이 대체** — 런타임 기능 활성화가 기여한 정적 서버의 추가 도구를 정확한 도구 이름으로 다음에 확인합니다.
3. **소유자 없음 → 일치 없음.** 두 조회 항목이 없는 도구는 기능으로 해석되지 않아 DSL 대상과 일치할 수 없습니다. 직접
  설정한 도구도 설치 기능이 그 `(server, tool)` 쌍을 선언하면 소유자가 있을 수 있습니다.

따라서 예를 들어 `view` 도구의 기능 이름은 서버 이름 `filesystem`이 아니라, `allowed_tools`에
`filesystem:view`(또는 `filesystem:*`)를 나열한 tap 기능입니다. `/mcp full`은 서버/도구 이름을 보여 줄 뿐 해석한 기능
소유 맵은 아닙니다. 설치한 기능 제공업체 파일을 확인하고, 실시간 관찰에는 훅 페이로드의 `capability` 값을 보십시오. 아래
훅은 `match` 필터 없이 작동하며 기능 소유자 없는 로컬 도구도 포함합니다.

```toml
[[hook]]
on = "any"
script = ".agents/hooks/show-owner"
```

```bash
mkdir -p .agents/hooks
cat > .agents/hooks/show-owner <<'EOF'
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
print(json.dumps({key: payload[key] for key in ("tool", "capability")}), file=sys.stderr)
sys.exit(1)
EOF
chmod +x .agents/hooks/show-owner
```

`/loglevel debug`로 실행하고 도구를 호출하십시오. 이 진단 스크립트는 훅 실행기가 stderr를 로그하도록 1로 종료하며,
stdout이 비어 inbox 피드백이 없습니다. 끝나면 진단 훅을 제거하십시오.

```text
/loglevel debug
Use an available read-only tool to inspect the project directory.
/loglevel info
```

## `when` 조건(부호 목록)

`[[guard]]`(세션 전체 기록)와 `[[validator]]`(마지막 실행 이후 기록)가 씁니다. 각 항목은 부호 접두사가 있는 DSL 대상
하나입니다.

```toml
when = [
  "+filesystem-write",                  # was used
  "-shell(command=cargo test)",         # was NOT used
]
```

- `+target` = 관련 기록 창에 일치 호출이 하나 이상 있음.
- `-target` = 관련 기록 창에 일치 호출이 없음.

모든 `when` 항목은 AND입니다. 기록은 허용한 호출의 세션 호출 로그이며 실행 전에 기록합니다. 차단한 호출은 들어가지 않고,
이후 도구 오류가 허용한 호출을 지우지 않습니다.

## `pipe` 가드레일: 모델 전 입력 변환

**모델이 보기 전에** 원시 사용자 입력에 일치하는 스크립트를 실행합니다. 스크립트는 사용자 메시지를 stdin으로 받고, stdout이
모델에 보내는 메시지를 대체합니다. 0이 아닌 종료는 강제 중지입니다. 메시지를 모델에 보내지 않고 오류를 표시합니다.

사용자 메시지당 `[[pipe]]`는 최대 하나만 일치할 수 있으며, 여러 일치는 오류입니다.

```toml
[[pipe]]
name    = "prepare"                        # required: identifier
command = "./scripts/prepare-input.sh"       # required: path relative to workdir
match   = ".*"                              # optional: regex on user message text
when    = "any"                             # optional: "first" | "any" (default)
roles   = ["developer"]                    # optional: role filter
```

### 동작 방식

- 필터 대상인 모든 사용자 메시지에서 평가합니다.
- 필터 평가 순서(비용이 적은 것부터): `roles` → `when` → `match`.
- 메시지당 파이프는 최대 하나만 일치. 둘 이상이면 오류를 표시하고 메시지를 모델에 보내지 않습니다.
- 파이프는 세션 작업 디렉터리에서 실행합니다.
- 출력 대기 제한: 300초(훅·검증기와 동일). stdin은 동시에 씁니다.

### 필드

| 필드 | 타입 | 필수 | 참고 |
|---|---|---|---|
| `name` | string | 예 | 식별자. 오류 메시지와 `PIPE_NAME` 환경 변수에 사용 |
| `command` | path | 예 | 스크립트 경로. 작업 디렉터리 상대(또는 절대) |
| `match` | regex | 아니요 | 사용자 메시지 텍스트 정규식. 비면 모든 메시지 |
| `when` | enum | 아니요 | `"first"`(첫 메시지만) 또는 `"any"`(기본, 모든 메시지) |
| `roles` | string 목록 | 아니요 | 역할 필터. 항목은 실행 에이전트 태그와 정확히 일치하거나 네임스페이스(`:` 앞)를 지정. `developer`는 `developer`와 `developer:acme`와 일치, `developer:acme`는 그 변형만, `developer:default`는 `developer` |

### 스크립트 규약

| 채널 | 용도 |
|---|---|
| **cwd** | 세션 작업 디렉터리 |
| **stdin** | 원시 사용자 메시지 텍스트 |
| **env** | `OCTOMIND_ROLE`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR`, `PIPE_NAME`, `PIPE_RUN_COUNT`, `SESSION_MESSAGE_COUNT` |
| **stdout** | 사용자 메시지 대체(다듬지 않고 그대로) |
| **stderr** | debug 수준 로그. 0이 아닌 종료의 거부 오류에 사용 |
| **exit 0** | stdout이 새 사용자 메시지 |
| **exit ≠ 0** | 강제 중지 — 오류 표시, 메시지를 모델에 안 보냄 |
| **timeout** | 300 s. 종료 → 강제 중지 |

### 환경 변수

| 변수 | 설명 |
|---|---|
| `OCTOMIND_ROLE` | 현재 세션 역할(예: `developer`) |
| `OCTOMIND_WORKDIR` | 세션 작업 디렉터리 경로 |
| `OCTOMIND_SCRIPT_DIR` | 원본 스크립트 디렉터리(`$0`은 세션 스냅샷 사본) |
| `PIPE_NAME` | `[[pipe]]` 항목의 `name` 필드 |
| `PIPE_RUN_COUNT` | 이 세션에서 이 파이프를 호출한 횟수(`1`부터) |
| `SESSION_MESSAGE_COUNT` | 파이프 처리 경로를 거친 항목 수. 현재 시도 포함이며 파이프가 일치하지 않거나 거부돼도 셉니다. 슬래시 명령 수가 아님 |

### 예: 입력 형식 검증

```toml
[[pipe]]
name    = "validate"
command = "./scripts/validate-input.sh"
```

`scripts/validate-input.sh`로 저장하고 `chmod +x scripts/validate-input.sh`를 실행합니다.

```bash
#!/usr/bin/env bash
set -euo pipefail
input=$(cat)
if [[ "$input" != Task:* ]]; then
  printf '%s\n' 'Start the request with Task: followed by the work to do.' >&2
  exit 1
fi
printf '%s\n' "$input"
```

이 파이프가 빠른 시작 파이프를 대신하면 다음을 시도합니다.

```bash
printf '%s\n' 'Task: Explain the project layout.' | octomind run developer --format jsonl
```

알려진 슬래시 명령은 따로 디스패치합니다. 파이프는 `/exit`나 `/done`을 금지하는 수단이 아닙니다.

### 예: 첫 메시지에 컨텍스트 보강

catch-all 항목 대신 이 파이프와 빠른 시작 스크립트를 재사용합니다.

```toml
[[pipe]]
name    = "context-enricher"
command = "./scripts/prepare-input.sh"
when    = "first"
roles   = ["developer"]
```
---

## `[[guard]]` — 호출 전 거부 규칙

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"   # required: DSL target on the call
has     = "filesystem"                   # optional: MCP server must be in merged config
when    = ["-filesystem-read"]           # optional: history filter
message = "rm -rf blocked."              # required: shown to the model
```

### 동작 방식

- 선언 순서로 평가하며 **첫 일치가 우선**합니다.
- 모든 조건은 AND. 다음일 때만 발동:
  - `match` 대상이 현재 호출과 일치하고,
  - 모든 `has` 항목이 병합 역할 설정의 MCP **서버** 이름이며,
  - 모든 `when` 항목이 세션 호출 로그에 대해 충족.
- **`has`는 기능 이름이 아니라 MCP 서버 이름입니다.** 현재 역할에서 활성인 설정 `[[mcp.servers]]` 항목 집합(예:
  `core`, `runtime`, `orchestration`, `filesystem`)에 대해 확인하며, `match`/`when`의 기능 어휘가 *아닙니다*. 병합 설정의
  서버 이름을 읽을 뿐 살아 있는 연결을 검증하거나 동적 등록 서버를 모두 포함하지 않습니다.
- 규칙이 발동하면 실행기 전에 호출을 **차단**합니다. 모델은 합성 도구 오류 `[guardrail] <message>`를 받습니다.

### 필드

| 필드 | 타입 | 필수 | 참고 |
|---|---|---|---|
| `match` | DSL 대상 | 예 | 일치할 호출 |
| `has` | string 또는 목록 | 아니요 | 설정 MCP **서버** 이름 필터(예: `core`, `filesystem`). 비면 필터 없음. 기능 이름이 아님. |
| `when` | `+/-target` 목록 | 아니요 | 기록 필터. 비면 필터 없음 |
| `message` | string | 예 | 모델이 보는 텍스트 |

### 예: 단계별 셸 정책

이 예에는 설치한 기능 소유 이름 `shell`과 `filesystem-read`, 그리고 `has`를 쓰는 곳에는 설정 서버 `filesystem`이
필요합니다. 셸 의미가 아니라 리터럴 인수 텍스트에 일치하므로, 동등한 모든 파괴 명령을 포괄하지 않습니다.

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?\\s+/)"
message = "Refusing rm -rf on root paths."

[[guard]]
match   = 'shell(command=git push.*(?:--force(?:\s|$)|-f(?:\s|$)))'
message = "Force push blocked. Use --force-with-lease and ask first."

[[guard]]
match   = "shell(command=^ls\\b)"
has     = "filesystem"
when    = ["-filesystem-read"]
message = "Use the available file-listing tool instead of ls."
```

`has = "filesystem"`은 `filesystem` MCP 서버가 병합 역할 설정에 있는지 확인하고, `when = ["-filesystem-read"]`는
`filesystem-read` *기능*이 이 세션에서 아직 사용되지 않았는지 확인합니다. 두 네임스페이스가 함께 작동합니다.

### 성능

guard는 **배치로, 도착 순서대로, 도구 생성 전에** 평가합니다. 허용한 호출은 앞 호출이 실행되거나 성공하기 전에도 같은
배치의 다음 호출이 `when`으로 볼 수 있도록 세션 로그에 기록합니다. 차단한 호출은 실행기에 도달하지 않아 시간 낭비가
없습니다.

---

## `[[hook]]` — 결과 후 스크립트

```toml
[[hook]]
match  = "shell(command=^cargo build)"   # optional: filter on the call
result = "error\\[E\\d+\\]"              # optional: regex on result text
on     = "any"                           # optional: "success" | "error" | "any"
script = ".agents/hooks/cargo-summary.sh"   # required: path relative to workdir
```

### 동작 방식

- 일반 도구 배치 완료 후, 자르기/응축과 모델 전달 전에, 각 도구 결과가 도착한 뒤 발동합니다.
- 일치하는 모든 훅이 발동합니다(첫 일치 우선 없음). 여러 훅을 조합합니다.
- 가드레일이 차단한 도구는 건너뜁니다. 합성 결과는 실제 결과가 아닙니다.
- 스크립트는 도구 컨텍스트를 stdin과 환경으로 받아 실행합니다. exit 0 = 무동작, exit ≠ 0 = stdout을 세션 inbox에 넣음(이후
  요청에 시스템 관리 피드백으로 전달). stdout은 먼저 다듬으며, 다듬은 뒤 비면 0이 아닌 종료여도 넣지 않습니다.

### 필드

| 필드 | 타입 | 필수 | 참고 |
|---|---|---|---|
| `match` | DSL 대상 | 아니요 | 호출 필터. 비거나 공백 = 모든 도구(필터 없음으로 건너뜀) |
| `result` | regex | 아니요 | 결과 텍스트 정규식. `result = ""`는 모두 일치 정규식으로 컴파일(`match`와 달리 빈 값을 건너뛰지 않음)하므로 빈 결과를 포함한 모든 결과와 일치 |
| `on` | enum | 아니요 | `success`, `error`, `any`(기본) |
| `script` | path | 예 | 작업 디렉터리 상대 또는 절대 |

### 스크립트 규약

| 채널 | 용도 |
|---|---|
| **cwd** | 세션 작업 디렉터리 |
| **stdin** | JSON `{capability, tool, tool_id, params, result, success}`(`capability` = 해석한 기능 이름, 도구를 소유한 기능이 없으면 `null`) |
| **env** | `OCTOMIND_CAPABILITY`, `OCTOMIND_TOOL`, `OCTOMIND_SUCCESS=1\|0`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR` |
| **stdout** | exit ≠ 0이면 세션 inbox에 넣음. 먼저 다듬음 |
| **stderr** | 0이 아닌 종료에서 debug 로그, 주입 안 함. exit 0의 stderr는 로그 안 함 |
| **exit 0** | 무동작 |
| **exit ≠ 0** | 다듬은 stdout → inbox. 다듬은 뒤 비면 아무것도 안 넣음 |
| **timeout** | 300 s. 종료 → 주입 없음 |

### 예: 빌드마다 cargo 오류 파싱

```toml
[[hook]]
match  = "shell(command=cargo (build|test|check))"
result = "error\\["
script = ".agents/hooks/cargo-summary.sh"
```

`.agents/hooks/cargo-summary.sh`로 저장(`jq` 필요)하고 실행 가능하게 합니다.

```bash
#!/usr/bin/env bash
set -euo pipefail
payload=$(cat)
errors=$(printf '%s' "$payload" | jq -r '.result' | grep -oE 'error\[E[0-9]+\]' | sort -u || true)
[ -z "$errors" ] && exit 0
printf '%s\n' "Build emitted: $errors. Inspect the diagnostics before continuing."
exit 1
```

```bash
chmod +x .agents/hooks/cargo-summary.sh
printf '%s' '{"capability":"shell","tool":"shell","tool_id":"build-1","params":{"command":"cargo check"},"result":"error[E0308]: mismatched types","success":false}' | .agents/hooks/cargo-summary.sh
```

이 직접 호출은 진단 메시지를 출력하고 1로 종료해야 합니다. Cargo를 실행하지는 않습니다.

---

## `[[validator]]` — 턴 종료 스크립트

```toml
[[validator]]
name   = "test-before-done"
match  = "(?i)\\b(done|finished|completed)\\b"   # optional: regex on assistant message
when   = [                                        # optional: tool-history filter
  "+filesystem-write",
  "-shell(command=cargo test)",
]
roles  = ["developer"]                            # optional: role filter
script = ".agents/validators/remind-tests.sh"
```

### 동작 방식

- assistant 턴 끝에(모델이 추가 도구 호출 없이 최종 메시지를 낸 후) 한 번 발동합니다.
- 검증기별 세션 호출 로그 커서. `when`은 `call_log[cursor..]`, 즉 **이 검증기가 마지막으로 실행된 이후의 호출**에 대해
  평가합니다. 실행하면 커서가 `call_log.len()`으로 이동합니다.
- 모든 필터는 AND. 아무것도 없으면 매 턴 발동(스킬과 유사).
- 가드레일 검증기는 **모든** assistant 턴 끝에 실행합니다(`roles`/`when`/`match` 필터만 적용). 스킬 `SKILL.md`
  validate 스크립트와 별개 시스템이며 `[skills].auto_validation` 설정 플래그가 제어하지 **않습니다**. 그 플래그는 스킬
  검증기만 제어합니다.
- exit ≠ 0이면 stdout을 다듬은 뒤 `<validation validator="<name>">…</validation>`으로 감싸 세션 inbox에 넣습니다.
  다듬은 stdout이 비면 0이 아닌 종료여도 넣지 않습니다.

### 필드

| 필드 | 타입 | 필수 | 참고 |
|---|---|---|---|
| `name` | string | 예 | 고유 식별자. 커서와 XML 태그에 사용 |
| `match` | regex | 아니요 | assistant 최종 메시지 텍스트에 일치 |
| `when` | `+/-target` 목록 | 아니요 | 마지막 실행 이후 구간에 대한 기록 검사 |
| `roles` | string 목록 | 아니요 | 역할 필터. 항목은 실행 에이전트 태그와 정확히 일치하거나 네임스페이스(`:` 앞)를 지정. `developer`는 `developer`와 `developer:acme`와 일치, `developer:acme`는 그 변형만, `developer:default`는 `developer` |
| `script` | path | 예 | 작업 디렉터리 상대 또는 절대 |

### 필터 조기 종료 순서(비용이 적은 것부터)

1. **역할 필터** — 목록의 어느 항목도 현재 세션 역할과 일치하지 않으면 검증기를 완전히 건너뜁니다.
2. **`when` 필터** — 이 검증기 커서부터 호출 로그를 잘라 `+used / -unused` 검사를 합니다.
3. **`match` 정규식** — assistant 최종 메시지 텍스트에 정규식을 실행합니다.

세 필터를 모두 통과한 검증기만 스크립트를 생성합니다. 커서는 OS 프로세스 생성 성공을 알기 전, **비동기 실행 작업을 예약할
때** 전진합니다. 생성 실패, 시간 초과, 0이 아닌 종료도 그 기록 창을 소비합니다.

### 스크립트 규약

| 채널 | 용도 |
|---|---|
| **cwd** | 세션 작업 디렉터리 |
| **stdin** | JSON `{validator, role, assistant_text, triggered_by:[{capability,params}, …]}` |
| **env** | `OCTOMIND_VALIDATOR`, `OCTOMIND_ROLE`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR` |
| **stdout** | 다듬은 뒤, exit ≠ 0이면 감싸 inbox에 넣음 |
| **stderr** | 0이 아닌 종료에서 debug 로그. exit 0의 stderr는 로그 안 함 |
| **exit 0** | 무동작 |
| **exit ≠ 0** | `<validation validator="<name>">stdout</validation>` → inbox. 다듬은 stdout이 비면 아무것도 안 넣음 |
| **timeout** | 300 s |

`triggered_by`는 마지막 실행 이후 구간에서 `+used` 대상과 일치한 호출을 나열합니다. `+used` 대상이 없는 검증기는 대신 그
구간의 **모든** 호출, 즉 마지막 실행 이후 일어난 모든 것을 담으므로, 항상 켜진 검증기도 활동 창 전체를 봅니다.

### 예: 편집 후 확인 유도

기록은 테스트 통과를 증명하지 못합니다. 아래의 부정 셸 조건은 성공한 실행이 없다는 뜻이 아니라 일치 호출 시도가 없다는
뜻입니다. 스크립트는 모델이 사용자의 검증 지침을 지키도록 요청합니다.

```toml
[[validator]]
name   = "test-after-edit"
when   = ["+filesystem-write", "-shell(command=cargo test)"]
script = ".agents/validators/remind-tests.sh"
```

`.agents/validators/remind-tests.sh`로 저장하고 실행 가능하게 합니다.
```bash
#!/usr/bin/env bash
printf '%s\n' "Edits were attempted without a recorded cargo test call. Follow the user’s verification instructions and report validation limits."
exit 1
```

```bash
mkdir -p .agents/validators
# Save remind-tests.sh above in this directory before running chmod.
chmod +x .agents/validators/remind-tests.sh
```

### 예: 항상 켜진 응답 확인

```toml
[[validator]]
name   = "validation-statement"
script = ".agents/validators/validation-statement"
```

필터가 없으면 공유 응답 경로를 거쳐 매 턴 끝에 실행합니다. 이 완전한 스크립트를
`.agents/validators/validation-statement`로 저장합니다.

```python
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
if "validation" not in payload["assistant_text"].lower():
    print("Include a validation statement describing what you checked and what remains unverified.")
    sys.exit(1)
```

```bash
chmod +x .agents/validators/validation-statement
printf '%s' '{"validator":"validation-statement","role":"developer","assistant_text":"Changed the docs.","triggered_by":[]}' | .agents/validators/validation-statement
```

이 직접 확인은 피드백을 내고 1로 종료합니다. exit 0을 얻으려면 검증 문장을 넣으십시오. 가드레일 검증기에는
`[skills].max_retries` 상한이 없으므로, 문제가 해결되면 피드백을 멈추도록 스크립트를 설계하십시오.

---

## 기록의 작동 방식(호출 로그)

일반 도구 배치에서 세션은 순서 있는 호출 로그 `Vec<(capability, params)>` 하나를 유지합니다. **허용한** 모든 도구 호출은
실행 전에 덧붙이므로, 외부 도구가 이후 오류를 반환해도 호출은 기록에 남습니다. 차단한 호출은 실행하지 않으므로 기록하지
않습니다.

- `[[guard]]`의 `when`은 로그 전체(세션 전체 기록)를 읽습니다.
- `[[validator]]`의 `when`은 `log[cursor..]`를 읽으며 커서는 검증기별입니다.
- `[[hook]]`은 `when`을 쓰지 않습니다. 결과별 반응입니다.

이 조건은 결과가 아니라 시도한 호출을 추적합니다. `+shell(command=cargo test)` 조건은 실패한 테스트나 같은 배치의 앞선
허용 호출로도 충족될 수 있습니다. 성공 여부는 실제 스크립트 확인이나 도구 결과로 판단하십시오.

메인 세션의 단일 호출 `tap` action `capability`는 인라인으로 실행합니다. `[[guard]]` 규칙이 적용되고 호출 로그에도
기록되지만 `[[hook]]` 스크립트는 실행되지 않습니다. 가드레일은 완전한 프로세스·파일 시스템 샌드박스가 아닙니다.

---

## 실행 순서

```text
User sends message
  ├── run_pipe (pre-model):
  │     evaluate [[pipe]] rules (roles → when → match)
  │     at most one pipe may match; multiple = error
  │     if matched → spawn script, stdin = user message
  │       exit 0 → stdout replaces user message
  │       exit ≠ 0 → hard stop, error displayed
  │     if no match → pass through unchanged
LLM receives (possibly transformed) user message
LLM emits tool calls [t0, t1, …]
  ├── check_batch (pre-call):
  │     for each ti in arrival order:
  │       resolve capability
  │       evaluate [[guard]] rules
  │       if blocked → don't spawn, return synthetic error
  │       if allowed → record in call log; execute after batch checks
  ├── join_all (parallel tool execution)
  ├── run_hooks (post-result):
  │     for each (call, real result):
  │       evaluate [[hook]] rules
  │       spawn matching scripts in parallel
  │       non-zero exits with non-empty (trimmed) stdout → inbox push
  ├── truncate large plain-text outputs (a plugin may also condense them)
  ├── return results to the LLM
LLM produces final assistant message (no more tool calls)
  ├── run_turn_validators:
  │     for each [[validator]] in declaration order:
  │       role filter → when filter → match filter
  │       survivors spawn scripts; advance their cursors immediately
  │         (cursor moves regardless of exit code — "the validator ran")
  │       collect outputs; non-zero exits → wrap + inbox push
Inbox feedback flows into a subsequent API request as system-managed user-role content
```

---

## Inbox 라우팅

훅과 검증기 주입은 **세션 inbox**에 들어갑니다. 스킬 검증기, 예약 메시지, 웹훅 등과 같은 대기열입니다. 세션 루프는 다음
API 요청 전에 inbox를 비웁니다. 다듬은 stdout이 비어 있지 않은 0이 아닌 종료 스크립트마다 inbox 항목 하나가 생기며, 대기열
순서대로 내보냅니다.

가드레일이 내는 inbox 출처 종류(JSONL/WebSocket 출력의 `source_kind` 필드):

| 출처 | 시점 |
|---|---|
| `guardrail_hook` | `[[hook]]` 스크립트가 0이 아닌 코드로 종료(다듬은 stdout이 비어 있지 않음) |
| `guardrail_validator` | `[[validator]]` 스크립트가 0이 아닌 코드로 종료(다듬은 stdout이 비어 있지 않음) |

이 두 값으로 같은 대기열을 쓰는 다른 inbox 출처(`skill_validator`, `schedule`, `monitor`, `background_job`, `webhook`,
`tap_run`, `skill`, `inject`)와 가드레일 주입을 구분합니다. 가드레일 출력만 거르려면 JSONL/WebSocket 스트림을
`source_kind`로 grep하십시오. 전체 구조화 출력 스키마는 [WebSocket 서버](../integration/01-websocket-server.ko.md)를
참고하십시오.

---

## 작성 팁

- **느슨하게 시작해 점차 조이십시오.** 잘못된 `[[guard]]`는 실제 작업을 막고, 잘못된 `[[validator]]`는 잔소리만 합니다.
  규칙을 다듬는 동안에는 검증기를 먼저 쓰십시오.
- **조건 규칙에는 별도 `[[guard]]`가 아니라 `+used / -unused`를 쓰십시오.** 기록 없는 규칙 셋보다 `when`으로 규칙 둘을
  조합하는 것이 분명합니다.
- **스크립트를 빠르게 유지하십시오.** 훅과 검증기 스크립트는 턴 경계에서 동기 실행하므로, 30초 스크립트는 30초
  정지입니다. 300초 제한은 목표가 아니라 안전망입니다.
- **stdout = 메시지, stderr = 디버깅.** 잡음을 주입하면 모델 컨텍스트를 소비하고 응답을 또 일으킬 수 있습니다. 피드백은 새
  사용자 지시가 아니라 시스템 관리입니다. 정확하게 쓰십시오.
- **스크립트 동작을 먼저 확인하십시오.** 위의 직접 stdin 예를 쓴 뒤 실제 세션 주입을 관찰하십시오. 예를 들어
  validation-statement 검증기를 설치한 상태에서:

```bash
printf '%s\n' 'Reply with the single word Hello.' | octomind run developer --format jsonl \
  | jq 'select(.type == "injected") | select(.source_kind == "guardrail_validator")'
```

이는 피드백 이벤트를 확인하며 guard가 도구를 거부했는지는 아닙니다. guard는 주입 훅/검증기 이벤트가 아니라 도구 오류를
반환하며, 모델의 도구 선택은 달라질 수 있습니다.

---

## 스킬과의 차이

| | 스킬 검증기(`programming-rust` 등) | 가드레일(`[[validator]]`) |
|---|---|---|
| 출처 | `<tap>/agents/<namespace>/skills/<name>/validate` | `.agents/guardrails.toml`(프로젝트) |
| 발동 | 활성 스킬 + 검증 켜짐 | 가드레일 파일에 선언 |
| 상태 | 스킬 자동 활성화 | 호출 로그의 검증기별 커서 |
| 필터 | 스킬이 활성이면 항상 | `roles` + `when` + `match` |
| `[skills].auto_validation` 제어 | 예 — 플래그가 스킬 validate 스크립트를 켜고 끔 | 아니요 — 가드레일 검증기는 턴 끝에 항상 실행 |
| 감싸기 | `<validation skill="…">` | `<validation validator="…">` |

inbox 경로와 실패로 활성화하는 패턴을 공유하지만 계층이 다릅니다. 스킬은 프로젝트 간 재사용이고 가드레일은 프로젝트 로컬
정책입니다.

## 자주 묻는 질문

**규칙이 왜 로드되지 않았나요?** 대화형 세션에서 파싱 오류는 직접 작성한 파일 전체를 끕니다(비대화형 실행은 대신 시작을
거부합니다). TOML 문법, 정규식 이스케이프, 부호 있는 `when` 항목, 고유한 pipe/validator 이름을 확인하십시오. 새 세션을
시작해 debug 출력을 확인합니다.

```bash
octomind config --log-level debug
octomind run developer
```

**거부 규칙이 왜 일치하지 않나요?** 대상은 도구 이름이 아니라 해석한 기능 이름입니다. 위의 소유 훅을 사용하십시오. 소유자
없는 도구에는 필터 없는 훅이나 다른 강제 수단이 필요합니다. `has`는 설정 서버 소속을 확인하고, `roles` 필터는 에이전트
태그나 네임스페이스에 일치합니다.

**스크립트 피드백이 왜 없나요?** 훅/검증기는 0이 아닌 종료에서 비어 있지 않은 stdout만 주입합니다. 시간 초과나 생성
실패는 수정 피드백을 주입하지 않습니다. 실행 권한과 스크립트 경로를 확인하십시오. 시간 초과 시 직접 자식은 종료하며, 후손
프로세스 정리는 보장하지 않습니다.

**생성 규칙이 이 파일을 덮어쓰나요?** 아닙니다. 플러그인은 세션에 규칙을 등록할 수 있고, Octomind는 직접 작성한 규칙 뒤에
덧붙입니다. Besydr 플러그인은 생성 규칙(기본 켜짐)에 이를 사용하며, `/learning evolution` 명령으로 관리합니다.
[학습](13-learning.ko.md)을 참고하십시오.

## 소스 참고

| 영역 | 소스 |
|---------|--------|
| 파일 스키마와 매칭 | [src/config/guardrails.rs](../../src/config/guardrails.rs) |
| 세션 상태, 소유, 기록 | [src/session/guardrails.rs](../../src/session/guardrails.rs) |
| 파이프 실행 | [src/session/pipe.rs](../../src/session/pipe.rs) |
| 훅과 검증기 | [src/session/hooks.rs](../../src/session/hooks.rs) |
| 배치 순서와 inbox 라우팅 | [src/session/chat/response/tool_execution.rs](../../src/session/chat/response/tool_execution.rs), [src/session/inbox.rs](../../src/session/inbox.rs) |
| 플러그인이 등록한 규칙 | [src/session/guardrails.rs](../../src/session/guardrails.rs)(`sync_plugin_rules`) |

## 함께 보기

- [스킬](15-skills.ko.md)
- [로컬 도구](17-local-tools.ko.md)
- [토큰 효율](16-token-efficiency.ko.md)
- [세션 간 학습](13-learning.ko.md)
- [WebSocket 서버](../integration/01-websocket-server.ko.md)
- [설정 레퍼런스](../reference/03-config-reference.ko.md)
