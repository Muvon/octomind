# CLI 레퍼런스: Octomind 명령, 플래그, 옵션

셸에서 세션을 실행하고, Octomind를 설정하고, 워크플로를 자동화합니다. 이 레퍼런스는 숨겨진 것을 포함한 모든 명령,
플래그, 인수를 다룹니다.

## 개요

```bash
octomind [COMMAND]
octomind COMMAND --help
```

대부분의 옵션은 하위 명령 뒤에 둡니다. 전역 `-c/--config` 옵션은 하위 명령 앞이나 뒤에 올 수 있습니다.
별도 설명이 없으면 불리언 스위치의 기본값은 `false`, 선택적 값은 미설정, 반복 가능 옵션은 빈 목록입니다.

하위 명령은 선택 사항입니다. 인수 없는 `octomind`는 설정한 기본 태그의 `octomind run`처럼 동작합니다.

| 명령 | 용도 |
|---------|---------|
| `run` | 대화형 또는 비대화형 AI 세션 시작(주 명령). |
| `login` | Octomind 계정이나 ChatGPT 구독에 로그인. |
| `configure` | 제공업체, 자격 증명, 메인·압축 모델을 대화형으로 선택. |
| `server` | 원격 세션용 WebSocket 서버 시작. [WebSocket 서버](../integration/01-websocket-server.ko.md) 참고. |
| `acp` | 편집기 연동을 위해 stdio의 Agent Client Protocol 에이전트로 실행. [ACP 프로토콜](../integration/02-acp-protocol.ko.md) 참고. |
| `config` | 설정 생성, 검증, 표시, 업그레이드. [설정 레퍼런스](03-config-reference.ko.md) 참고. |
| `tap` | 레지스트리 tap(에이전트 출처) 추가, 활성 tap 나열, `tap init`으로 새 tap 생성. |
| `untap` | 이전에 추가한 tap 제거. |
| `vars` | 자리표시자 변수와 해석된 값 표시. |
| `send` | 실행 중인 이름 있는 세션에 메시지 주입. |
| `workflow` | tap 워크플로를 나열하거나 이름/로컬 TOML 파일로 실행. [워크플로](../usage/09-workflows.ko.md) 참고. |
| `completion` | 셸 자동 완성 스크립트 생성. |
| `complete` | 숨김: 캐시된 완성 후보 출력. |
| `help [COMMAND]...` | Clap이 생성한 도움말. `help tap init` 같은 중첩 명령 포함. |

### 전역 설정 재정의

한 번의 실행에서 기존 설정값을 재정의하려면 `-c/--config KEY=VALUE`를 사용하십시오. `KEY`는 점 경로이며 옵션은
반복할 수 있습니다. 값은 가능하면 TOML 값으로 파싱하고, 아니면 문자열로 취급합니다. 알 수 없는 키와 배열을 지나는
경로는 오류입니다. 배열 색인은 지원하지 않습니다. 재정의는 설정 파일에 저장하지 않으며 `config`나 `configure`
하위 명령과 함께 쓸 수 없습니다.

```bash
octomind -c max_identical_rounds=0 run
octomind run -c max_identical_rounds=0 -c log_level=debug
```

전역 설정 파일은 macOS와 Linux의 `~/.local/share/octomind/config/config.toml`
(Windows는 `%LOCALAPPDATA%\octomind\config\config.toml`)에 있습니다. `OCTOMIND_CONFIG_PATH`로 로드 경로를
재정의하거나 `OCTOMIND_DATA_DIR`로 데이터 트리를 옮기십시오. 로드와 저장이 이 경로를 어떻게 쓰는지는
[환경 변수](04-environment-variables.ko.md)를 참고하십시오.

### 설정 다시 로드 (Unix)

Unix에서는 실행 중인 프로세스가 Octomind 0.80.2 이상인지 확인하십시오. 이전 버전은 SIGHUP에 종료될 수 있습니다.
설정을 저장한 뒤 실행 중인 `octomind run`, `octomind acp`, `octomind server`에 `kill -HUP <pid>`를 사용합니다.
같은 프로세스가 계속되며 진행 중인 턴은 설정을 유지합니다. 수락된 변경은 새 세션과 다음 턴에 적용되고, 거부된 변경은
마지막으로 수락한 설정을 유지합니다. Windows는 이 신호를 지원하지 않습니다. 재시작이 필요한 설정은
[설정 다시 로드](../usage/03-configuration.ko.md#실행-중인-프로세스-다시-로드unix)를 참고하십시오.

### TAG 해석

`run`, `server`, `acp`는 선택적 `TAG`를 받습니다.

- **역할 이름** — 설정의 `[[roles]]`와 대조합니다. tap 에이전트와 같은 이름의 역할은 tap 에이전트보다 우선합니다.
- **tap 에이전트 이름**(예: `developer`) — 설치한 [tap](../integration/04-tap-system.ko.md)으로 해석합니다. 네임스페이스 `<name>`의 기본 에이전트는 tap의 `agents/<name>/default.toml` 파일입니다. `acp`와 `/role` 명령도 같습니다. `tap` 도구의 `role` 매개변수는 tap 에이전트에만 도달하므로 설정 역할이 우선하는 일이 없습니다.
- **변형** `<namespace>:<variant>`(예: `acme:reviewer`) — 비공개 tap의 `agents/<namespace>/<variant>.toml` 파일입니다. `<namespace>:default`는 기본 에이전트 `<namespace>`입니다. 어느 tap에도 없는 변형은 네임스페이스의 에이전트를 나열하는 오류입니다. 변형은 예외이며 전문 분야는 스킬입니다([스킬 또는 변형](../integration/04-tap-system.ko.md#스킬-또는-변형)).
- 생략 — 설정의 `default` 태그를 사용합니다.

모델 해석 우선순위(높은 것부터): 명시적 런타임 재정의 > 역할 프로필 > tap 이름 매핑 > 필수
메인 `[model]`.

`--format`은 `run`과 `workflow`만 받습니다. 둘 다 `plain`이나 `jsonl`만 받으며 다른 값은 clap이 거부합니다.

## `octomind configure`

화면 하나에 Octomind 허브(권장)를 먼저, 그다음 지원하는 모든 제공업체, "Skip for now"를 나열합니다. 입력해
필터링하고 Enter로 선택하며 Esc는 Skip처럼 동작합니다. 허브 설정은 `octomind login`을 재사용하고 메인 모델과 압축 모델
모두 `octohub:auto`로 설정합니다. 키가 이미 있는 제공업체를 먼저 나열합니다. 직접 제공업체는 키와 누락된 필수 변수를
숨김 입력으로 묻고(빈 입력이면 다시 묻기), 모델 ID를 직접 입력하는 "other" 행이 있는 필터 가능 모델 목록을 제공합니다.
OpenRouter와 Ollama Cloud의 목록은 공개 모델 카탈로그에서 가져오며, 실패하면 ID를 직접 입력합니다. 메인 모델 다음에
`Use <model> for compression too? It shortens long conversations; a cheaper model often fits. [Y/n]`를 묻습니다. Enter는 둘 다에 유지하고, `n`은 압축 모델 선택기를 엽니다.

```bash
octomind configure
```

선택한 설정 파일에서는 `[model].name`과 `[compression.model].name`만 바뀌며
주석과 다른 설정은 보존합니다. 새 설정은 내장 템플릿을 사용합니다. 자격 증명은 사용자 범위의
`<data-dir>/config/.env`에 Unix에서 소유자 전용 권한으로 저장하며 `config.toml`에는 절대 넣지 않습니다.
Skip은 기존 설정을 그대로 두고, 첫 실행에서는 기본 템플릿을 씁니다. 마지막 요약은 각 모델, 제공업체, 키 존재 여부를
보여 줍니다.

에이전트의 작업을 확인하는 프로그램인 Besydr는 자체 모델 두 개를 쓰며 기본값은 `octohub:auto`이고 허브가 필요합니다.
직접 제공업체를 고르고 Besydr가 설치되어 있을 때만, 설정은 Besydr를 설명하고 `besydr config --check`의 줄을 보여 준 뒤
`Set up Besydr's models now? [y/N]`를 묻습니다. `y`는 `besydr configure`를 실행하고 Enter는 건너뜁니다. 허브와 Skip은
아무것도 묻지 않습니다. 설정에 활성화된 `besydr` 플러그인이 있으면 요약에 `besydr` 행이 추가됩니다. 모델이 붙은 `on`,
이유가 붙은 `off`, `not installed yet`, 또는 확인이 실패하면 `unknown`입니다.
다시 `octomind configure`를 쓰거나, 한 세션에는 `/model provider:model`, 또는 표시된 설정 경로를 편집하십시오.

이 화면은 대화형 `octomind`나 `octomind run` 첫 실행에서 설정이 없을 때 만들기 전에도 실행됩니다.
stdin과 stdout이 모두 터미널이고 `--format`과 `--daemon`이 없어야 합니다. 다른 명령과 비대화형 실행은 묻지 않고
기존 기본 설정 동작을 유지합니다. 명시적 `configure`는 두 터미널이 필요하며, 자동화에는
`octomind config --model provider:model`을 사용하고 `config.toml`을 편집하십시오.

## `octomind login`

Octomind 허브에 로그인합니다. 브라우저에서 코드를 확인하면 Octomind가 허브 키를 `.env` 파일에 저장합니다.

| 플래그 | 설명 |
|------|-------------|
| `--force` | 현재 머신에 계정 세션이 있어도 다시 로그인. |
| `--no-browser` | 브라우저를 열지 않고 확인 URL을 출력. |

```bash
octomind login
octomind login --force --no-browser
```

ChatGPT 계정으로 로그인하려면 `octomind login chatgpt`를 사용하십시오. `chatgpt:` 접두사 모델은 로그인한 계정의
ChatGPT 요금제를 사용합니다.

```bash
octomind login chatgpt
octomind run -m 'chatgpt:<model>'
```

다시 로그인하려면 `--force`, 인증 URL을 열지 않고 출력하려면 `--no-browser`를 추가하십시오. `chatgpt:` 접두사는
[제공업체 레퍼런스](../usage/04-providers.ko.md#제공업체-레퍼런스)를 참고하십시오.

## `octomind config [OPTIONS]`

설정을 생성, 검증, 표시, 업그레이드합니다. 플래그가 없으면 설정이 없을 때 기본 설정을 만들고, 있으면 명령 자체는 아무것도
바꾸지 않습니다.

Octomind는 하위 명령을 실행하기 전에 설정을 로드하므로 `--show`나 `--validate`도 설정을 만들거나 마이그레이션할 수 있습니다.

**변경 플래그**(변경을 적용한 뒤 로드한 설정 경로에 저장):

| 플래그 | 설명 |
|------|-------------|
| `--model MODEL` | 루트 수준 모델 설정(`provider:model` 형식). |
| `--log-level <none\|info\|debug>` | 로그 수준 설정(대소문자 구분 없음). 다른 값은 오류. |
| `--mcp-providers <a,b,c>` | MCP 서버 목록을 **대체**: 설정한 모든 서버를 지우고 지정한 각 서버를 `builtin` 서버(제한 시간 30초)로 추가. |
| `--mcp-server <name,key=value,...>` | MCP 서버 하나를 추가하거나 갱신. 아래 [`--mcp-server` 형식](01-cli-reference.ko.md)을 참고. |
| `--system TEXT` | 레거시 루트 `system` 필드 쓰기/초기화. 현재 세션 프롬프트는 `[[roles]].system`에서 오므로 역할을 편집하는 것이 좋습니다. |
| `--markdown-enable BOOL` | 마크다운 렌더링 켜기/끄기. |
| `--markdown-theme THEME` | 마크다운 테마 설정(`--list-themes`의 테마여야 함). |

**확인/유지보수 플래그:**

| 플래그 | 설명 |
|------|-------------|
| `--show` | 전체 TOML 덤프가 아니라 선택한 요약(모델, 로깅, 렌더링, 역할, 자격 증명, MCP) 표시. |
| `--validate` | 변경 없이 설정 검증. |
| `--list-themes` | 사용 가능한 마크다운 테마 나열. |
| `--upgrade` | 마이그레이션이 필요하면 표준 설정 파일을 업그레이드해 다시 씀. |

**`--api-key` 참고:** 파서는 `--api-key provider:key` 인수를 받지만 변경 경로가 런타임에 거부합니다. 보안상 API 키는
설정 파일에 저장할 수 없습니다. 대신 [환경 변수](04-environment-variables.ko.md)에 자격 증명
변수 목록과 예제가 있습니다.

`--list-themes`, `--show`, `--validate`, `--upgrade`는 단독으로 실행합니다. 서로 또는 변경 플래그(`--api-key`
포함)와 함께 쓰면 사용 오류로 거부합니다. 값 옵션은 값 하나를 받습니다. `--markdown-enable`은 `true`나 `false`가
필요하고, `--system default`는 레거시 프롬프트를 지웁니다.

```bash
octomind config --model octohub:auto --log-level debug
octomind config --markdown-enable true --markdown-theme dark
octomind config --system default
octomind config --mcp-providers core,runtime,orchestration
octomind config --upgrade
```

`--api-key PROVIDER:KEY`는 짧은 플래그가 없고 문자열 하나를 받습니다. 대신 환경 자격 증명을 사용하십시오.

### `--mcp-server` 형식

`--mcp-server name,key=value,...` — 쉼표로 나눈 첫 토큰이 서버 이름이고 나머지는 `key=value` 쌍입니다.

| 키 | 의미 |
|-----|---------|
| `type` | `http`, `stdio`, `builtin` (기본값 `http`). |
| `url` | 엔드포인트 URL — `http`에 **필수**. |
| `command` | 실행할 파일 — `stdio`에 **필수**. |
| `args` | `stdio` 명령의 공백 구분 인수. |
| `timeout` / `timeout_seconds` | 작업당 제한 시간(초, 기본값 `30`). 도구 호출 진행 상황이 유휴 기한을 재설정하며, 사용자가 MCP elicitation에 답하는 동안 유지됩니다. |

이름은 비어 있으면 안 되고 모든 옵션에 `=`가 있어야 합니다. 첫 `=`에서만 키와 값을 나누므로 `url=http://localhost:9000/mcp?mode=read`와 `args=--mode=read`는 값이 그대로 유지됩니다. 잘못된 입력은 보고하고 아무것도 저장하지 않습니다.

```bash
# HTTP server
octomind config --mcp-server "search,url=http://localhost:9000,timeout=60"

# stdio server
octomind config --mcp-server "files,type=stdio,command=octofs"
```

**예제:**

```bash
# Create a default config (only if none exists; otherwise reports
# the current state with no changes — it does NOT regenerate).
octomind config

# Show current settings
octomind config --show

# Validate config
octomind config --validate

# List themes
octomind config --list-themes
```

## `octomind run [TAG]`

대화형 또는 비대화형 AI 세션을 시작합니다.

| 플래그 | 짧은 형식 | 설명 |
|------|-------|-------------|
| `TAG` | | 역할 이름이나 tap 에이전트 태그(예: `developer`, 비공개 tap의 변형은 `acme:reviewer`). 생략하면 설정의 `default`(`assistant`). |
| `--name NAME` | `-n` | 이름 있는 세션 생성, 이미 있으면 재개. |
| `--resume [SESSION]` | `-r` | 이름으로 재개. 대화형 TTY에서 인수 없는 `--resume`은 최근 세션 선택기를 엶 |
| `--resume-recent` | | 현재 디렉터리의 가장 최근 세션 재개 |
| `--format FORMAT` | | 출력 모드: `plain`이나 `jsonl`만. 다른 값은 거부. 기본 미설정이며 `plain`으로 해석. |
| `--model MODEL` | `-m` | 모델 재정의(`provider:model` 형식) |
| `--readonly` | | 읽기 전용 세션 시작: MCP `readOnlyHint` 주석이 true인 도구만 제공하고 실행합니다. 힌트 없는 도구는 변경 가능으로 간주하며, 셸 실행기는 `readOnlyHint: false`를 선언하므로 셸이 없습니다. 세션은 위임할 수 없고 `/run`과 `/workflow`는 거부됩니다. 모드는 세션 전체에 지속되며 플래그 유무와 관계없이 재개 시 복원됩니다. 쓰기 가능한 세션을 `--readonly`로 재개하면 이후 읽기 전용이 됩니다. 코드 모드에서 도구 카탈로그는 읽기 전용 도구만 나열합니다. 이는 모델이 호출할 수 있는 도구를 제한하며, 직접 설정한 스크립트(스킬 `validate` 스크립트, 가드레일 스크립트, 훅)는 계속 실행됩니다. |
| `--daemon` | | 주입 메시지를 위해 세션 유지. 헤드리스에는 `--format jsonl`과 함께. TTY에서는 대화형 유지. |
| `--sandbox` | | 파일 시스템 쓰기를 작업 디렉터리로 제한. [샌드박스](#샌드박스) 참고. |
| `--hook NAME` | | 이름으로 웹훅 훅 활성화(`[[hooks]]` 설정에 정의). 반복 가능. [데몬과 훅](../integration/03-daemon-and-hooks.ko.md) 참고. |
| `--schema PATH` | | JSON Schema **객체** 파일 경로. 모델 출력을 이에 맞게 제한(구조화 출력). 해석된 모델이 구조화 출력을 지원하지 않으면 바로 실패. 아래 참고. |

**대화형 여부와 `--format`:** `--format`은 기본적으로 미설정입니다. 생략하고 stdin이 TTY면 세션은
**대화형**입니다. `--format`(`plain`이나 `jsonl`)을 주거나 stdin을 파이프하면 stdin에서 입력을 읽는
**비대화형**입니다. 내부적으로 미설정 형식은 `plain`으로 해석합니다.

`run`에는 메시지 인수가 없고 위치 인수는 `TAG`뿐입니다. `--format`을 준 비데몬 실행은 비어 있지 않은 파이프 stdin이
필요하며 TTY면 오류입니다. 태그를 명시하지 않고 재개하면 저장된 역할을 복원합니다.

**데몬 모드:** `--daemon`은 턴 뒤에도 세션을 유지합니다. 헤드리스 이벤트 스트림에는 `--format jsonl`과 함께 사용하십시오.
`--format` 없이 TTY에 연결되면 빈 초기 입력으로 시작해 터미널은 대화형을 유지합니다. 이후 메시지는
[`octomind send --name <name>`](#octomind-send)으로 주입합니다.

**구조화 출력(`--schema`):** JSON Schema **객체** 파일 경로를 전달해 모델 출력을 제한합니다. 스키마는 세션 수명 동안(여러
턴의 세션, 재개, 데몬 모드 포함) 모든 assistant 답에 적용되며 도구 호출은 아래에서 평소처럼 흐릅니다. 해석된 모델이
구조화 출력을 지원하지 않으면 제공업체 요청 전에 실행이 실패합니다. 스키마는 런타임 전용 재정의라 저장되지 않으므로
재개할 때 다시 전달하십시오. `--format jsonl`과 함께일 때 가장 유용합니다. 바로 쓸 수 있는 예제가
[`config-templates/todos.schema.json`](../../config-templates/todos.schema.json)에 있습니다.

**예제:**

```bash
# Interactive session with the default tap agent
octomind run

# Tap agent
octomind run developer

# Read-only session
octomind run developer --readonly

# Non-interactive: pipe message via stdin
echo "Explain the auth module" | octomind run --format plain

# Named session
octomind run --name feature-auth

# Resume session
octomind run --resume feature-auth
octomind run --resume-recent

# Daemon mode with webhook
echo "Wait for build events" | octomind run --name ci-watcher --daemon --format jsonl --hook github-push

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6

# Structured output — constrain replies to a JSON Schema (structured-output models only)
echo "List the top 3 TODOs" | octomind run developer --format jsonl --schema config-templates/todos.schema.json
```

## `octomind server [TAG]`

원격 AI 세션용 WebSocket 서버를 시작합니다.

| 플래그 | 짧은 형식 | 설명 |
|------|-------|-------------|
| `TAG` | | 역할 이름이나 tap 에이전트 이름 |
| `--host HOST` | | 바인드 주소(기본값: `127.0.0.1`) |
| `--port PORT` | `-p` | 포트(기본값: `8080`) |
| `--sandbox` | | 파일 시스템 쓰기를 작업 디렉터리로 제한. [샌드박스](#샌드박스) 참고. |
| `--allow-origin ORIGIN` | | 브라우저 `Origin` 헤더 허용. 반복 가능. 목록에 없는 origin은 거부하며, `Origin` 없는 네이티브 클라이언트는 항목이 필요 없습니다. |

**예제:**

```bash
octomind server
octomind server --host 0.0.0.0 --port 9090
octomind server developer --sandbox
octomind server --allow-origin http://localhost:3000
```

## `octomind acp [TAG]`

편집기 연동을 위해 stdio의 Agent Client Protocol 에이전트로 실행합니다.

| 플래그 | 짧은 형식 | 설명 |
|------|-------|-------------|
| `TAG` | | 역할 이름이나 tap 에이전트 이름 |
| `--readonly` | | `octomind run --readonly`와 같음: MCP `readOnlyHint` 주석이 true인 도구만 제공·실행하며 세션은 위임할 수 없습니다. |
| `--name NAME` | `-n` | 세션 이름(클라이언트가 세션을 만들 때 사용) |
| `--resume SESSION` | `-r` | 이름으로 특정 세션 재개 |
| `--resume-recent` | | 가장 최근 세션 재개 |
| `--model MODEL` | `-m` | 모델 재정의(`provider:model` 형식) |
| `--effort LEVEL` | | 추론 effort 재정의: `none`, `low`, `medium`, `high`, `xhigh`, `max`. 없으면 역할의 설정 수준을 사용합니다. 플래그 없이 재개한 세션은 시작할 때의 수준을 유지합니다. |
| `--sandbox` | | 파일 시스템 쓰기를 작업 디렉터리로 제한. [샌드박스](#샌드박스) 참고. |

**예제:**

```bash
octomind acp
octomind acp developer --sandbox
octomind acp -m openai:gpt-5.6-luna
```

## `octomind tap [TAP] [PATH]`

레지스트리 tap(Homebrew 방식 에이전트 출처)을 추가하거나 나열합니다. 아래의 `myorg/my-tap`과 로컬 경로는 자신의
tap으로 바꾸십시오. `myorg/my-tap`은 저장소 `myorg/octomind-my-tap`으로 해석합니다.

| 인수 | 설명 |
|----------|-------------|
| `TAP` | tap 식별자(`user/repo` 형식). 생략하면 모든 tap 나열. |
| `PATH` | 선택적 로컬 경로. 주면 GitHub 클론 대신 심볼릭 링크. |

**예제:**

```bash
# List all taps
octomind tap

# Add tap from GitHub
octomind tap myorg/my-tap

# Add local tap (symlink)
octomind tap myorg/my-tap /path/to/local/tap
```

## `octomind tap init <TAP>`

기본 tap의 스캐폴드([muvon/octomind-tap](https://github.com/muvon/octomind-tap)의 `scaffolds/tap/`)로 새 tap
저장소를 만듭니다. 템플릿을 렌더링하고 검증한 뒤 `git init`을 실행하고 디렉터리를 로컬 tap으로 등록하므로 시작
에이전트를 바로 실행할 수 있습니다.

| 인수 | 설명 |
|----------|-------------|
| `TAP` | 새 tap 식별자(`user/repo` 형식). |
| `--agent NAME` | 시작 에이전트 이름: 영문 소문자, 숫자, 하이픈, `:` 없음. `agents/<name>/default.toml`에 씁니다. 기본값은 저장소 이름. |
| `--dir DIR` | 대상 디렉터리. 기본값 `./octomind-<repo>`. |

**예제:**

```bash
# Scaffold ./octomind-team, validate, git init, register as local tap
octomind tap init acme/team --agent team

# Then run the starter agent (team)
octomind run team

# Custom starter agent and destination
octomind tap init acme/team --agent legal --dir ~/work/acme-tap
```

대상은 없거나 빈 디렉터리여야 합니다. 스캐폴드 토큰이 해석되지 않고 남거나 설치된 스캐폴드가 선언한 검증 명령이
실패하면 렌더링이 실패합니다.

## `octomind untap <TAP>`

이전에 추가한 tap을 제거합니다. `TAP`은 필수이며 `octomind tap`이 나열한 식별자를 사용합니다.

```bash
octomind untap myorg/my-tap
```

## `octomind vars`

모든 자리표시자 변수와 현재 값을 표시합니다.

| 플래그 | 짧은 형식 | 설명 |
|------|-------|-------------|
| `--preview` | `-p` | 각 자리표시자 값의 짧은 미리보기(최대 3줄) |
| `--expand` | `-e` | 자리표시자의 확장된 전체 값 표시 |

플래그가 없으면 `vars`는 **목록** 모드(이름과 설명)로 실행합니다. `--preview`와 `--expand`는 함께 쓸 수 없습니다.

```bash
octomind vars
octomind vars --preview
octomind vars --expand
```

`octomind vars`가 보고하는 자리표시자 집합을 표시합니다: `{{DATE}}`, `{{SHELL}}`, `{{OS}}`, `{{BINARIES}}`,
`{{CWD}}`, `{{HOME}}`, `{{SYSTEM}}`(전체 시스템 정보), `{{CONTEXT}}`(README + git status + git tree),
`{{GIT_STATUS}}`, `{{GIT_TREE}}`, `{{README}}`. (`{{ROLE}}`은 역할 프롬프트에서 치환되지만 `vars`가 나열하는
값에는 **없습니다**.)

## `octomind send`

실행 중인 이름 있는 세션에 메시지를 주입합니다.

주입 리스너를 시작한 실행 중인 모든 세션에 작동합니다(보통 `--daemon`으로 시작한 세션이지만 그것만은 아님). 메시지는
OS별 전송으로 세션에 도달합니다.

- **Unix:** `<run_dir>/<stem>.sock`의 Unix 도메인 소켓(긴 이름은 줄이고 SHA-256 해시 앞 8자리를 붙임)(run dir는 `$XDG_RUNTIME_DIR/octomind/`, 그 변수가 없으면 `<system tmp>/octomind-<uid>/`).
- **Windows:** 명명된 파이프 `\\.\pipe\octomind-<name>`.

세션은 전달에 성공하면 `ok`로 답하며, 다른 답은 오류로 처리해 보고합니다.

| 플래그 | 짧은 형식 | 설명 |
|------|-------|-------------|
| `--name NAME` | `-n` | 보낼 실행 중 세션의 이름(필수) |
| `MESSAGE` | | 메시지 텍스트. 생략하면 stdin에서 읽음. |

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Check build status"
```

## `octomind workflow [NAME|FILE]`

TOML 파일에 정의한 여러 단계 워크플로를 실행합니다.

| 플래그 | 짧은 형식 | 설명 |
|------|-------|-------------|
| `NAME|FILE` | | tap 워크플로 이름이나 로컬 TOML 경로. 생략하면 사용 가능한 tap 워크플로 나열. |
| `--dry-run` | | 단계를 실행하지 않고 검증하고 실행 계획 출력 |
| `--format <FORMAT>` | | `plain`이나 `jsonl`만. 다른 값은 거부. `jsonl`은 단계마다 `assistant` 이벤트 하나와 마지막에 합산 `cost` 이벤트를 stdout에 스트리밍 |

워크플로 실행은 stdin에서 입력을 읽으며, 워크플로 나열과 `--dry-run`은 읽지 않습니다. 공개 tap 워크플로는 공개 tap 역할만
참조할 수 있고, 로컬 파일에는 그 제한이 없습니다. 단계별 assistant 응답, 진행 상황, 비용, 토큰 통계는 **stderr**에
씁니다. 대상을 실행할 때 **stdout**은 `--dry-run`(실행 계획)이나 `jsonl`일 때만 출력합니다. 대상 없이 나열해도
stdout에 출력합니다. `--format jsonl`에서 stdout은 **각 단계가 끝날 때마다**
`{"type":"assistant","content":...,"step":"<name>","session_id":""}` 한 줄(최종 결과는 마지막 줄)을, 이어 토큰/비용을
합산한 `{"type":"cost",...}` 한 줄을 스트리밍합니다. `octomind run --format jsonl`이 내보내는 것과 같은 이벤트
형태이며, 어느 단계에서 나왔는지 알려 주는 `step` 필드가 추가됩니다(`run` 출력에는 없음). 워크플로는 재개할 단일 세션이 없으므로
`session_id`는 비어 있습니다. [워크플로](../usage/09-workflows.ko.md)를 참고하십시오.

작업 디렉터리에 실행 가능한 한 단계 정의 `myflow.toml`을 만듭니다.

```toml
name = "refine"

[[steps]]
name = "refine"
role = "task_refiner"
prompt = "{{input}}"
```

```bash
octomind workflow
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
octomind workflow myflow.toml --dry-run
```

## `octomind completion <SHELL>`

셸 자동 완성 스크립트를 생성합니다.

| 인수 | 설명 |
|----------|-------------|
| `SHELL` | 대상 셸: `bash`, `zsh`, `fish`, `powershell`, `elvish` |

| 셸 | 명령 |
|-------|---------|
| Bash | `octomind completion bash > ~/.local/share/bash-completion/completions/octomind` |
| Zsh | `octomind completion zsh > ~/.zfunc/_octomind` |
| Fish | `octomind completion fish > ~/.config/fish/completions/octomind.fish` |
| PowerShell | `octomind completion powershell > octomind.ps1` |
| Elvish | `octomind completion elvish > octomind.elv` |

출력을 리디렉션하기 전에 대상 디렉터리를 만드십시오. Zsh의 경우:

```bash
mkdir -p ~/.zfunc
octomind completion zsh > ~/.zfunc/_octomind
```

셸 설정에서 `compinit` 전에 `~/.zfunc`를 Zsh의 `fpath`에 추가하십시오.

**bash**, **zsh**, **fish**, **PowerShell** 스크립트는 `octomind run <TAB>`의 에이전트 태그와 역할 이름, `octomind workflow <TAB>`의 tap 워크플로,
`octomind untap <TAB>`의 설치한 tap을 완성합니다. 이름은 숨겨진 `complete` 명령에서 가져옵니다. Elvish
스크립트는 이 이름들을 완성하지 않습니다.

## 숨겨진 내부 명령

일반 도움말에는 나오지 않지만 호출할 수는 있습니다. Octomind와 셸이 대신 실행합니다. `complete`는 캐시된 tap
데이터를 읽으며 알 수 없는 하위 명령은 아무것도 출력하지 않습니다.

| 명령 / 인수 | 필수 / 기본값 | 의미 |
|---|---|---|
| `complete SUBCOMMAND` | 필수 | `run`은 에이전트 태그와 설정 역할, `workflow`는 공개 워크플로, `untap`은 설치한 tap을 나열. |
| `compact --fold PATH --session-file PATH` | 둘 다 필수 | 일회성 `run`이 종료할 때 시작해 대기 중인 압축을 백그라운드에서 마칩니다. |
| `engine-tools` | 인수 없음. `server`를 포함한 빌드에만 있음 | 외부 엔진이 자기 세션의 도구에 접근하려고 시작합니다. |
| `acp --copy` | 꺼짐 | 자기 사본을 시작하는 세션이 설정합니다. 사본은 더 이상 사본을 시작할 수 없습니다. |
| `acp --bound-tap` | 꺼짐, `TAG`와 `--name` 필요 | tap 실행이 해당 실행에 고정한 매니페스트를 그대로 로드하려고 설정합니다. |

```bash
octomind complete run
octomind complete workflow
```

## 샌드박스

켜면 샌드박스는 Linux에서는 Landlock, macOS에서는 Seatbelt로 쓰기를 제한하되 각 백엔드가 정의한 상태/임시 예외는
유지합니다. 설정 `sandbox`나 `--sandbox` 플래그 **중 하나라도** 설정하면 활성이며 `run`, `server`, `acp`에만
적용됩니다. 다른 하위 명령은 둘 다 무시합니다. 그 밖의 플랫폼은 샌드박스를 지원하지 않는다고 로그에 남깁니다.

```bash
octomind run developer --sandbox
```

## 종료 코드

| 코드 | 의미 |
|------|---------|
| `0` | 성공. |
| `1` | 명령 실패. 오류를 stderr에 출력. 비데몬 `run`도 제공업체 호출이 실패하면 `1`로 종료. |
| `2` | 잘못된 명령줄 인수(실행 전에 인수 파서가 보고). |
| `75` | 비대화형 `run`이 지출 임계값(`max_request_spending_threshold` 또는 `max_session_spending_threshold`)에서 멈춤. stderr는 `Stopped: request spending threshold reached` 또는 `Stopped: session spending threshold reached`로 끝납니다. 세션은 저장되므로 재개할 수 있습니다(`EX_TEMPFAIL`). |
| `130` | `run` 세션이 강제 중지됨: 두 번째 Ctrl+C 또는 Unix의 SIGTERM. 첫 Ctrl+C는 현재 작업만 취소합니다. `server`도 두 번째 중지 요청이 종료 절차를 중간에 끊으면 `130`으로 종료합니다. |

대화형 TTY에서는 세션 지출 임계값에서 `75`로 프로세스를 멈추는 대신 `Do you want to continue? (y/N)`을 묻습니다.

## 자주 묻는 질문

- **`--format`이 왜 시작을 거부하나요?** 비어 있지 않은 프롬프트를 파이프하십시오. 리디렉션한 빈 stdin은 데몬 모드에서도 실패합니다.
- **스크립트에서 인수 없는 `--resume`이 왜 실패하나요?** 세션 이름을 주십시오. 선택기는 대화형 TTY가 필요합니다.
- **`send`가 왜 실패하나요?** 받는 세션이 주입 리스너가 활성인 채 실행 중이어야 합니다. 저장된 세션만으로는
  메시지를 받을 수 없습니다.
- **훅이 왜 실패하나요?** `--hook` 이름이 `[[hooks]]`에 있어야 합니다. 완전한 훅 설정은
  [데몬과 훅](../integration/03-daemon-and-hooks.ko.md)을 참고하십시오.

## 도움말과 버전

| 플래그 | 짧은 형식 | 설명 |
|------|-------|-------------|
| `--help` | `-h` | 루트 또는 하위 명령 도움말. |
| `--version` | `-V` | 루트 버전 플래그. 하위 명령에 상속되지 않음. |

```bash
octomind --version
octomind help tap init
octomind run --help
```

## 소스 맵

CLI 등록: [main.rs](../../src/main.rs). 인수 구조체와 동작: [run.rs](../../src/commands/run.rs),
[config.rs](../../src/commands/config.rs), [server.rs](../../src/commands/server.rs),
[acp.rs](../../src/commands/acp.rs), [tap.rs](../../src/commands/tap.rs), [untap.rs](../../src/commands/untap.rs),
[login.rs](../../src/commands/login.rs), [send.rs](../../src/commands/send.rs),
[vars.rs](../../src/commands/vars.rs),
[workflow.rs](../../src/commands/workflow.rs), [complete.rs](../../src/commands/complete.rs). 워크플로 파일 스키마: [schema.rs](../../src/workflow/schema.rs).
상태 경로: [directories.rs](../../src/directories.rs).

## 함께 보기

- [세션 명령](02-session-commands.ko.md)
- [설정 레퍼런스](03-config-reference.ko.md)
- [환경 변수](04-environment-variables.ko.md)
- [워크플로](../usage/09-workflows.ko.md)
