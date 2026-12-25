# 일반 문제와 문제 해결

Octomind의 설치, 인증, 설정, MCP 도구, 세션이 예상대로 작동하지 않을 때 사용하는 점검입니다. 샌드박스 제한과
ACP/WebSocket 시작 문제도 다룹니다.

## 설치

### 바이너리를 찾을 수 없음

```text
octomind: command not found
```

바이너리가 PATH에 있는지 확인하십시오.

```bash
command -v octomind
# If you installed the binary in ~/.local/bin:
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

### 권한 거부

`~/.local/bin`에 내려받은 바이너리는 실행 권한을 주십시오.

```bash
chmod +x "$HOME/.local/bin/octomind"
```

### 잘못된 아키텍처

플랫폼에 맞는 바이너리를 내려받으십시오. Linux/macOS에서는 아키텍처를 확인합니다.

```bash
uname -m
```

- `x86_64` / `amd64` — Intel/AMD
- `arm64` / `aarch64` — Apple Silicon / ARM

## API 키

### 기본 OctoHub 로그인

기본 제공 메인 모델과 압축 모델 프로필의 기본값은 모두
`octohub:auto`(Octomind 허브의 모델)입니다. 허브에 로그인합니다.

```bash
octomind login
```

로그인에 성공하면 Octomind 허브 키를 Octomind의 사용자 범위 `.env`에
`OCTOHUB_API_KEY`로 저장합니다. 기존 로그인을 바꾸려면 `octomind login --force`를 사용하십시오. 브라우저가 없는
머신에서는 확인 URL을 출력합니다.

```bash
octomind login --force --no-browser
```

### 키를 찾을 수 없음

제공업체 인증 오류가 나면 기본 제공 설정에 있는 변수를 확인하십시오.

| 제공업체 | 자격 증명 변수 |
|---|---|
| OctoHub | `OCTOHUB_API_KEY`(`octomind login`이 씀) |
| OpenRouter | `OPENROUTER_API_KEY` |
| OpenAI | `OPENAI_API_KEY` |
| Anthropic | `ANTHROPIC_API_KEY` |
| DeepSeek | `DEEPSEEK_API_KEY` |
| Google | `GOOGLE_APPLICATION_CREDENTIALS`(자격 증명 JSON 경로) |
| Amazon | `AWS_ACCESS_KEY_ID` |
| Cloudflare | `CLOUDFLARE_API_KEY` |

예를 들어 제공업체가 발급한 키로 바꿔 넣습니다.

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

제공업체별 설정은 [환경 변수](../reference/04-environment-variables.ko.md)를 참고하십시오.
로드 순서는 프로세스 환경 → `<data-root>/config/.env` → 실행 디렉터리 `.env`이며 뒤의 값이 우선합니다.
`OCTOMIND_CONFIG_PATH`는 사용자 범위 `.env`를 옮기지 않습니다. 새로 로그인했는데도 효과가 없어 보이면
프로젝트 `.env`가 `OCTOHUB_API_KEY`를 덮어쓰는지 확인하십시오.

현재 설정 확인:

```bash
octomind config --show
```

### 잘못된 모델 형식

제공업체 접두사 없이 모델을 설정하면 거부합니다. 예:

```text
model must be in provider:model format
```

모델을 설정할 때 제공업체를 붙인 이름을 사용하십시오.

```bash
octomind config --model octohub:auto
```

현재 TOML 프로필 형태와 상속 규칙은
[모델 프로필과 제공업체 형식](02-migration-guide.ko.md#모델-프로필과-제공업체-형식)을 참고하십시오.

## 설정

### 설정 검증 실패

```bash
octomind config --validate
```

흔한 원인은 필수 필드 누락, 잘못된 TOML, 범위를 벗어난 값입니다. 파일을
[기본 템플릿](../../config-templates/default.toml)과 비교하십시오. 검증에는 다음이 포함됩니다.

| 필드 | 허용 값 |
|---|---|
| 해석된 모든 모델 프로필의 `name` | 제공업체 팩토리가 받아들이는 이름 |
| `max_session_tokens_threshold` | 최대 `2000000`. `0`은 설정 한도 비활성 |
| MCP 서버 `timeout_seconds` | `1`–`3600`초 |
| 웹훅 `timeout` | `1`–`3600`초 |

### 설정이 로드되지 않음

로드한 설정을 확인합니다.

```bash
octomind config --show
```

Linux/macOS의 기본값은 `~/.local/share/octomind/config/config.toml`입니다.
Windows와 데이터 루트 재정의는 [경로와 로그](#경로와-로그)를 참고하십시오.
`config --show`의 경로 제목은 항상 데이터 루트 기본값을 보여 주므로 커스텀
`OCTOMIND_CONFIG_PATH`를 확인해 주지 않습니다. 커스텀 선택을 확인하려면 아래처럼 검증할 때 경로를 명시하십시오.

Octomind는 `config.toml`을 같은 디렉터리의 다른 모든 `*.toml` 파일과 병합합니다. `config.toml`이 먼저, 다른
파일이 알파벳순, 그다음 `mcp-*.toml` 재정의가 알파벳순입니다. 따라서 남은 `.toml` 백업이 로드 설정을 바꿀 수
있습니다. 역할과 서버처럼 이름이 같은 배열 항목은 필드별 병합이 아니라 마지막 항목으로 대체됩니다.

설정 파일 경로를 재정의합니다(디렉터리가 아니라 `.toml` 파일의 전체 경로이며, 그 부모 디렉터리의 다른
`*.toml` 파일을 병합합니다).

```bash
OCTOMIND_CONFIG_PATH="$HOME/.local/share/octomind/config/config.toml" octomind config --validate
```

이전 설정은 검증 전에 시작 중 업그레이드합니다. 백업, 수동 업그레이드, 로드 실패 시 복구는
[마이그레이션 가이드](02-migration-guide.ko.md)를 따르십시오.

## MCP 도구

### 도구를 찾을 수 없음

정적 서버는 `server_refs`나 정확한 `auto_bind` 일치로 선택합니다.
대화형 CLI 세션은 `schedule`과 `monitor`도 받으며, 이 암묵적 허가는 `tap`을 추가하지 않습니다.
런타임 MCP 도구와 기능은 세션 중에 도구를 추가할 수 있습니다. 기본 제공 설정은 내장 서버 세 개,
`core`, `orchestration`, `runtime`을 선언합니다. `filesystem`은 내장이 아니라 외부 동반 서버이며 역할
참조만으로는 설정되지 않습니다. 실제로 구성된 도구를 확인합니다.

```text
/mcp list
/mcp full
```

`octocode`를 설치했다면 설정 디렉터리에 둔 다른 파일 `reviewer.toml`에 이 서버와 커스텀 역할을 추가합니다.

```toml
# Define the server (this stdio example is from default.toml)
[[mcp.servers]]
name = "octocode"
type = "stdio"
command = "octocode"
args = ["mcp", "--path=."]
timeout_seconds = 240
tools = []

# Reference it from a complete custom role
[[roles]]
name = "octocode-reviewer"
system = "Use the configured tools to inspect and review this project."
welcome = ""
[roles.mcp]
server_refs = ["octocode"]
allowed_tools = ["octocode:*"]
```

커스텀 역할을 시작합니다.

```bash
octomind run octocode-reviewer
```

또는 서버 블록 안에 `auto_bind = ["developer"]`를 추가해 정확히 그 역할 이름에 붙이십시오. 역할의 허용 목록이 비어 있지
않으면 자동 바인드한 서버는 서버 와일드카드를 받습니다.

`server_refs`는 역할이 볼 수 있는 정적 서버를 제어합니다. 빈 `allowed_tools` 목록은 제한이 없으며, 목록이 비어 있지
않으면 원하는 각 도구나 해당 서버 와일드카드도 허용해야 합니다.

### 서버가 응답하지 않음

MCP 계층을 확인합니다.

| 명령 | 용도 |
|---|---|
| `/mcp` 또는 `/mcp info` | 서버 개요 |
| `/mcp list` | 도구 이름 |
| `/mcp full` | 도구 세부 정보와 스키마 |
| `/mcp health` | 서버 상태 확인 |
| `/mcp dump` | 확인용 도구 정의 |
| `/mcp validate` | 도구 매개변수 스키마 검증 |

```text
/mcp health
/mcp list
/mcp validate
```

시작/핸드셰이크 오류에는 세션을 재시작하기 전에 [디버그 로깅](#디버그-모드)을 켜십시오.

stdio 서버는 명령이 PATH에 있는지 확인합니다(자신의 서버 바이너리로 바꾸십시오).

```bash
which octocode
```

### 도구 권한 거부

역할 설정의 `allowed_tools`를 확인하십시오.

| 패턴 | 의미 |
|---|---|
| `"core:*"` | `core`의 사용 가능한 모든 도구 |
| `"filesystem:view"` | 설정한 `filesystem` 서버의 `view`만 |
| `[]` | 선택한 서버에 허용 목록 필터 없음 |

`octocode:*`를 허용하려면 위의 커스텀 역할 예제를 사용하십시오. 실제로 세션에 도달한 스키마를 확인하려면:

```text
/mcp full
```

## Tap과 에이전트

### 에이전트를 찾을 수 없음

tap 에이전트는 태그로 지정합니다. 네임스페이스 `developer`의 기본 에이전트 `developer`, 또는 네임스페이스 `acme`의
변형 `acme:reviewer`입니다. 태그를 찾을 수 없으면 활성 tap을 나열하고 에이전트 파일
`agents/<name>/default.toml`(변형은 `agents/<namespace>/<variant>.toml`)이 있는지 확인하십시오. `agents/` 바로 아래의
`agents/<name>.toml` 파일은 에이전트가 아니며 오류가 있어야 할 경로를 알려 줍니다. 알 수 없는 변형은 네임스페이스의
에이전트를 나열합니다.

```bash
octomind tap            # list active taps (no URL = list mode)
```

내장 기본 tap(`muvon/tap`)은 항상 마지막 대체로 존재하지만, 태그를 해석하려면 여전히 매니페스트와 의존성을 사용할 수
있어야 합니다. 자신의 저장소는 실제 소유자와 tap 이름으로 바꾸십시오.

```bash
octomind tap myorg/my-agents     # clones github.com/myorg/octomind-my-agents
octomind untap myorg/my-agents   # remove a tap
```

### 매니페스트 자리표시자 프롬프트

tap 에이전트를 처음 실행하면 매니페스트가 `{{INPUT:KEY}}` 값을 물을 수 있습니다. 답은
`<data-root>/inputs.toml`에 저장해 재사용합니다. 매니페스트의 `{{ENV:KEY}}`는 환경을 읽으며, 설정되지 않았으면 묻고
실행 디렉터리 `.env`에 답을 저장합니다. 명시적 빈 환경 값은 허용합니다. 나열한 기능은 묻지 않습니다. 연결 설정이 참조하는 키가 설정되지 않았거나 비어 있는 동안 octomind는 건너뛰고 에이전트는 그 도구 없이 실행합니다. 키를 설정하고 새 세션을
시작하면 로드합니다. `{{CWD}}`는 런타임 작업 디렉터리입니다.

위임 실행이 입력 누락을 보고하면 그 역할을 대화형으로 한 번 실행해 매니페스트 값을 제공하십시오.

```bash
octomind run developer
```

오류가 다른 역할을 지목하면 그 정확한 태그를 사용하십시오.

## 세션

### 세션이 재개되지 않음

세션은 `<data-root>/sessions/`에 저장합니다. 대화형 세션에서 확인합니다.

```text
/list
```

이름으로 재개:

```bash
octomind run --resume my-session
```

이름이 기억나지 않으면 현재 작업 디렉터리의 가장 최근 세션을 재개합니다.

```bash
octomind run --resume-recent
```

인수 없는 `--resume`은 터미널에서 세션 선택기를 열며, 파이프 실행은 세션 이름이 필요합니다.
역할 태그를 명시하지 않으면 재개는 저장된 역할을 복원합니다.

```bash
octomind run --resume
```

### 파이프 입력 실패

`run`은 메시지 인수가 아니라 선택적 역할/태그를 받습니다. 프롬프트를 파이프하십시오. `--format`은 `plain`이나
`jsonl`을 받습니다.

```bash
printf '%s\n' 'Explain the project structure.' | octomind run --format plain
```

빈 파이프는 `No input provided via stdin`으로 실패합니다. 터미널 stdin에서는 `--daemon`도 쓰지 않는 한
`--format`에 파이프 입력이 필요합니다.

### 높은 토큰 사용량

다음으로 확인합니다.

```text
/info
```

작업 경계에서 강제 압축하려면 `/done`을 사용하십시오. 기본 제공 `/run reduce` 명령은 세션 기록을 그 ACP 역할의
출력으로 대체하는 대안입니다.

```text
/done
```

```text
/run reduce
```

자동 압축은 템플릿에서 이미 켜져 있습니다. 기본 발동값을 복원하려면 `[compression.model]` 같은 중첩 테이블 앞의
기존 `[compression]` 테이블에 이 키를 설정하십시오.

```toml
[compression]
threshold = 120000
```

`0`은 자동 압축을 끄지만 `/done`은 여전히 임계값/쿨다운 보호를 우회합니다. 자동 검사는 API 호출과 도구 결과 경계에서
실행되며, 발동 기준에 도달해도 압축이 바로 실행된다는 보장은 없습니다. 전체 동작은 [압축](../usage/08-compression.ko.md)을 참고하십시오.

### 실행 중인 세션에 보낼 수 없음

`send`에는 저장된 세션 파일이 아니라 살아 있는 세션이 필요합니다. 터미널에서 이름 있는 데몬을 시작합니다.

```bash
octomind run --daemon --format jsonl -n my-daemon
```

그런 다음 같은 호스트의 다른 터미널에서:

```bash
octomind send -n my-daemon "Summarize your current status."
```

stdin이 터미널이면 `--daemon`만으로는 대화형이 유지됩니다. 파이프 stdin에서는 `--format`이 선택 사항이지만 초기
프롬프트는 비어 있으면 안 됩니다.

```bash
printf '%s\n' 'Wait for my next request.' | octomind run --daemon --format jsonl -n my-daemon
```

대화형 CLI 세션도 메시지 리스너를 시작합니다. 소켓이 없거나 연결이 실패하면 세션 이름, 프로세스 실행 여부, 두 터미널이
같은 런타임 디렉터리를 쓰는지 확인하십시오. Unix에서 소켓은 `$XDG_RUNTIME_DIR/octomind`(비어 있지 않으면) 또는
`<system tmp>/octomind-<uid>`에 있습니다. 긴 세션 이름은 소켓 경로 한도에 맞게 줄이고 해시하므로 경로를 직접 만들지
말고 `send`를 사용하십시오. Windows는 `\\.\pipe\octomind-<name>`을 사용합니다.

## 전송 계층

### 브라우저 WebSocket 연결이 403 반환

`Origin` 헤더가 있는 핸드셰이크는 허용 origin과 정확히 일치해야 합니다. 그 헤더가 없는 네이티브 클라이언트는
예외입니다. `http://localhost:3000`에서 제공하는 브라우저 앱의 경우:

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin http://localhost:3000
```

추가 origin은 `--allow-origin`을 반복하십시오. 클라이언트 프로토콜은
[WebSocket 서버](../integration/01-websocket-server.ko.md)를 참고하십시오.

### ACP가 대화형 프롬프트를 보여 주지 않음

ACP는 stdio로 클라이언트 프로토콜을 제공합니다. 대신 `run`으로 대화형 CLI 세션을 시작하십시오. ACP 클라이언트에는 다음
실행 호출을 설정합니다.

```bash
octomind acp
```

클라이언트 초기화가 실패하면 실행 전에 디버그 로깅을 켜고 아래의 ACP 로그 파일을 확인하십시오.
프로토콜 메시지는 [ACP 프로토콜](../integration/02-acp-protocol.ko.md)을 참고하십시오.

## 플랫폼과 샌드박스 문제 해결

샌드박스(`--sandbox` 또는 루트 `sandbox = true`)는 `run`, `server`, `acp`에 적용합니다.

```bash
octomind run --sandbox
```

수정하려는 프로젝트 디렉터리에서 실행하십시오.

| 플랫폼 | 파일 시스템 정책 |
|---|---|
| Linux (Landlock) | 읽기는 제한 없음. 쓰기는 cwd, run dir(주입 소켓, PID 파일), 그리고 있으면 `~/.local/share`, `<config_dir>/octolib`, `~/.npm`, `/tmp`, `$TMPDIR`, `/dev/null`, `/dev/zero`, `/dev/full`, `/dev/tty`, `/dev/pts`에 허용. |
| macOS (Seatbelt) | 쓰기: cwd, `~/.local/share`, `<config_dir>/octolib`, run dir, `~/.npm`, `/dev`, `/tmp`, `/private/tmp`, `/private/var/folders`. |
| Windows | 샌드박스 요청은 경고를 로그하고 OS 쓰기 제한 없이 계속. |

macOS는 `~/.ssh`, `~/.gnupg`, `~/.aws`, `~/.kube`, `~/.config/gcloud`, `~/.azure`, `~/.config/op` 읽기도
거부합니다. Linux에서는 이 경로가 허용 디렉터리 밖에 있을 때만 쓰기 보호됩니다. 홈 디렉터리에서 실행하면 그 디렉터리
전체에 쓰기를 허용합니다. 허용 경로 밖의 커스텀 `OCTOMIND_DATA_DIR`은 자동으로 쓰기 허가를 받지 않습니다.

### Linux: 샌드박스가 작동하지 않음

Landlock은 커널 5.13+가 필요합니다.

```bash
uname -r  # Check kernel version
```

이전 커널에서도 Octomind는 실패하지 않습니다. 일부 제한만 적용해 실행하며, 커널이 Landlock을 강제하지 않으면 아무 제한
없이 실행합니다. 어느 쪽인지는 info 로그에 나옵니다.

### macOS: 샌드박스 권한

Seatbelt가 일부 작업(위에 나열한 자격 증명 디렉터리 읽기 포함)을 막을 수 있습니다. 설정한 파일 경로를 확인하고 쓰기
가능한 프로젝트 출력은 cwd 아래로 옮기십시오. 위의 샌드박스 호출은 자식 MCP 프로세스에도 같은 제한을 재현합니다.

### Windows: 경로 문제

기본 데이터 루트는 Windows Local AppData에서 오며 `%USERPROFILE%\AppData\Local\octomind`로 대체됩니다. TOML 경로의
백슬래시는 이스케이프하거나 리터럴 문자열을 사용하십시오. 예를 들어 기존 stdio MCP 서버 블록 안에서:

```toml
command = 'C:\Tools\octocode.exe'
```

## 디버그 모드

상세 로깅을 켭니다.

```text
/loglevel debug
```

시작 진단에는 CLI, ACP 클라이언트, 서버를 재시작하기 전에 기존 설정의 루트 필드를 설정하십시오.

```toml
log_level = "debug"
```

### 경로와 로그

`<data-root>`는 Linux/macOS의 `~/.local/share/octomind`, Windows의 Local AppData `octomind` 디렉터리입니다.
`OCTOMIND_DATA_DIR`은 이 루트를 재정의합니다. 런타임 소켓은 호스트 런타임/임시 디렉터리에 남습니다.

| 상태 | 위치 |
|---|---|
| 설정 | `<data-root>/config/config.toml`. `OCTOMIND_CONFIG_PATH`는 다른 파일과 그 파일이 있는 디렉터리를 선택 |
| 공유 자격 증명 | `<data-root>/config/.env` |
| 세션 | `<data-root>/sessions/` |
| 매니페스트 입력 | `<data-root>/inputs.toml` |
| CLI 로그 | 터미널 출력 |
| WebSocket 로그 | `<data-root>/logs/websocket-debug.log` |
| ACP 로그 | `<data-root>/logs/acp-debug.log` |
| ACP 오류 | `<data-root>/logs/acp-errors.jsonl` |

별도 데이터 루트는 Octomind 실행 전에 설정합니다.

```bash
export OCTOMIND_DATA_DIR="$HOME/octomind-state"
octomind config --show
```

Linux/macOS에서 ACP 로그 읽기:

```bash
tail -n 100 "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/logs/acp-debug.log"
```

## 함께 보기

- [환경 변수](../reference/04-environment-variables.ko.md) — 제공업체별 API 키 전체 목록
- [MCP 도구](../usage/07-mcp-tools.ko.md) — MCP 서버와 도구 설정
- [로컬 도구](../usage/17-local-tools.ko.md) — `.agents/tools/`의 실행 가능한 프로젝트 도구
- [압축](../usage/08-compression.ko.md) — 자동 컨텍스트 압축 작동 방식
- [마이그레이션 가이드](02-migration-guide.ko.md) — 업그레이드, 백업, 복구
