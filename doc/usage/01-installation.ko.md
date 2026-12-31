# Octomind 설치: 오픈 소스 AI 코딩 에이전트 CLI

터미널용 오픈 소스 AI 코딩 에이전트 Octomind를 설치하고, 기본 모델 서비스인 Octomind 허브에 로그인하고, 셸 자동 완성을
설정합니다.

## 시작하기

### 1. 바이너리 설치

```bash
curl -fsSL https://octomind.run/install.sh | bash
```

설치 프로그램은 현재 OS와 아키텍처를 감지해 맞는 GitHub 릴리스를 내려받고, 기본적으로 `~/.local/bin`에 `octomind`를
설치합니다. 그 디렉터리가 `PATH`에 없으면 스크립트가 셸 프로필에 추가할 정확한 export 문을 출력합니다.

Windows에서는 대신 PowerShell에서 다음을 실행하십시오.

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

`install.ps1`은 Windows PowerShell 5.1과 PowerShell 7에서 작동하고, 관리자 권한이 필요 없으며,
`octomind.exe`를 `%LOCALAPPDATA%\octomind\bin`에 설치하고 그 디렉터리를 사용자 `PATH`에 추가합니다. 다른 셸에서 아직
`octomind`를 찾지 못하면 새 터미널을 여십시오.

Windows 빌드에는 Microsoft Visual C++ Redistributable이 필요하며 대부분의 시스템에 이미 있습니다. `octomind`가 시작에
실패하면 설치 프로그램이 다운로드 위치를 알려 줍니다.

### 2. 로그인

```bash
octomind login
```

명령은 승인 코드를 표시하고 브라우저에서 승인 페이지를 연 뒤 확인을 기다립니다. 브라우저를 열 수 없으면 대신 URL을
출력합니다. 완료된 로그인은 `OCTOHUB_API_KEY`를 `<data-dir>/config/.env`에 저장하므로, 허브를 통해 쓰는 모델에는
별도 자격 증명이 필요 없습니다.

### 3. Octomind 시작

```bash
octomind
```

하위 명령 없이 `octomind`를 실행하면 `octomind run`과 같은 대화형 세션이 시작됩니다. 기본적으로 세션과
압축(긴 대화를 줄이는 기능) 모두 `octohub:auto`를 사용합니다.
설정이 없고 stdin과 stdout이 터미널이면, 시작 시 설정을 만들기 전에 모델 설정을 엽니다. 허브를 선택하거나, 자신의
제공업체를 쓰거나, 건너뛰어 기본값을 유지하십시오. 나중에 다시 설정하려면 `octomind configure`를 실행하십시오.
[CLI 레퍼런스](../reference/01-cli-reference.ko.md#octomind-configure)를 참고하십시오. 비대화형 실행은 묻지 않고 기본값을
만듭니다.
새 설정에는 Besydr 플러그인도 나열되며, octomind가 처음 사용할 때 내려받고 스스로 업데이트하지 않습니다.
[Besydr 플러그인](14-supervisor.ko.md)을 참고하십시오. Besydr는 자체 모델 두 개를 쓰며 기본값은 `octohub:auto`이고 허브 로그인이
필요합니다. 직접 제공업체를 쓴다면 첫 세션 뒤에 `octomind configure`를 다시 실행해 설정하십시오.

## 설치 프로그램 요구 사항과 대상

설치 스크립트에는 Unix 방식 셸과 `curl`, 그리고 Unix 아카이브용 `tar`나 Windows 아카이브용 `unzip`이 필요합니다.
Windows에서는 PowerShell에서 `install.ps1`을 사용하십시오. 시스템 아키텍처에 따라 x86_64나 ARM64 빌드를 고릅니다.
`install.sh`는 Git Bash나 MSYS2에서도 여전히 실행됩니다. 스크립트는 다음 대상을 인식하며, 선택한 릴리스에 맞는 자산이
있어야 합니다.

| 플랫폼 | 대상 |
|----------|--------|
| Linux x86_64 | `x86_64-unknown-linux-musl` |
| Linux ARM64 | `aarch64-unknown-linux-musl` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| Windows x86_64 | `x86_64-pc-windows-msvc` |
| Windows ARM64 | `aarch64-pc-windows-msvc` |

다른 대상 위치를 고르려면 `OCTOMIND_INSTALL_DIR`을 설정하십시오.

```bash
export OCTOMIND_INSTALL_DIR="$HOME/bin"
curl -fsSL https://octomind.run/install.sh | bash
```

## 자신의 API 키 사용

로그인은 선택 사항입니다. 직접 제공업체 자격 증명과 메인·압축 모델 설정은
[AI 제공업체](04-providers.ko.md#자신의-키-사용)를 참고하십시오.

## 다른 설치 방법

### Homebrew (macOS)

```bash
brew install muvon/tap/octomind
```

[Muvon tap](https://github.com/muvon/homebrew-tap)은 Apple Silicon Mac용 릴리스 바이너리를 제공합니다.
설치 후 위의 로그인과 시작 단계를 따르십시오.

### Scoop (Windows)

```powershell
scoop bucket add muvon https://github.com/Muvon/scoop-bucket
scoop install muvon/octomind
```

[Muvon bucket](https://github.com/Muvon/scoop-bucket)은 x86_64와 ARM64용 릴리스 바이너리를 제공하며 릴리스마다
업데이트됩니다. `scoop update octomind`로 업그레이드합니다.

### GitHub 릴리스 아카이브

[GitHub Releases](https://github.com/muvon/octomind/releases)에서 대상에 맞는 아카이브를 내려받으십시오. 릴리스 자산은
다음 이름 규칙을 씁니다.

```text
octomind-<version>-<target>.tar.gz
octomind-<version>-<target>.zip
```

Unix 아카이브에는 `octomind`, Windows 아카이브에는 `octomind.exe`가 있습니다. 바이너리를 추출해 `PATH`에 있는
디렉터리로 옮기십시오.

Unix 아카이브는 내려받은 파일 경로를 `OCTOMIND_ARCHIVE`에 설정한 뒤 실행합니다.

```bash
tar -xzf "$OCTOMIND_ARCHIVE" octomind
mkdir -p ~/.local/bin
install -m 755 octomind ~/.local/bin/octomind
```

PowerShell에서 Windows ZIP:

```powershell
$env:OCTOMIND_ARCHIVE = "$HOME\Downloads\octomind-<version>-x86_64-pc-windows-msvc.zip"
Expand-Archive $env:OCTOMIND_ARCHIVE -DestinationPath "$env:LOCALAPPDATA\octomind\bin" -Force
```

그런 다음 그 디렉터리를 사용자 `PATH`에 추가하십시오.

### 터미널 UI 없는 빌드

각 릴리스는 모든 대상에 세 가지 빌드를 제공합니다. 설치 프로그램, Homebrew, Scoop은 전체 빌드를 설치하며, 다른 둘은
터미널에서 아무도 타이핑하지 않는 서버, 컨테이너, CI용입니다.

| 아카이브 | 바이너리가 할 수 있는 일 |
|---------|------------------------|
| `octomind-<version>-<target>` | 전부: 대화형 세션, `run --format`, 워크플로, ACP, `octomind server` |
| `octomind-headless-<version>-<target>` | `run --format plain` 또는 `--format jsonl`, 워크플로, ACP. 대화형 세션과 WebSocket 서버 없음 |
| `octomind-server-<version>-<target>` | 헤드리스 빌드 + `octomind server` |

헤드리스와 server 빌드는 줄 편집기, 마크다운·코드 하이라이트, 이미지 미리보기, 클립보드 접근을 제외합니다. 터미널에서
`--format` 없이 시작하면 종료하며 지정을 요청합니다. 헤드리스 빌드의 `server`처럼 빌드에 없는 하위 명령은 알 수 없는
명령으로 거부합니다. 모든 아카이브에는 이름이 `octomind`인 바이너리가 있습니다.

### Cargo

```bash
cargo install octomind
```

Octomind를 소스에서 빌드하며 Rust 1.95 이상이 필요합니다. 저장소 개발 설정은
[소스에서 빌드](../dev/01-building-from-source.ko.md)를 참고하십시오.

헤드리스나 server 변형을 소스에서 빌드하려면:

```bash
cargo install octomind --no-default-features                    # headless
cargo install octomind --no-default-features --features server  # server
```

## 자동화 설치

두 설치 프로그램 모두 다음 환경 변수를 받습니다.

| 변수 | 용도 |
|----------|---------|
| `GITHUB_TOKEN` | GitHub API 요청 인증 |
| `GH_TOKEN` | 대체 GitHub 토큰 변수 |
| `OCTOMIND_INSTALL_DIR` | 대상 디렉터리 재정의 |
| `OCTOMIND_VERSION` | 특정 릴리스 버전 설치 |

파이프한 스크립트에 넘긴 플래그는 해당 환경 값을 덮어씁니다.

```bash
curl -fsSL https://octomind.run/install.sh | \
  bash -s -- --target aarch64-apple-darwin --install-dir "$HOME/.local/bin"
```

릴리스를 고정하려면 `OCTOMIND_VERSION`에 정확한 릴리스 태그를 설정하고 실행하십시오.

```bash
curl -fsSL https://octomind.run/install.sh | bash -s -- --version "$OCTOMIND_VERSION"
```

`install.ps1`은 플래그를 받지 않으므로 실행 전에 PowerShell에서 변수를 설정하십시오.

```powershell
$env:OCTOMIND_VERSION = "<tag>"
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

## 셸 자동 완성

지원 셸용 자동 완성 스크립트를 생성합니다.

```bash
# Bash
mkdir -p ~/.local/share/bash-completion/completions
octomind completion bash > ~/.local/share/bash-completion/completions/octomind

# Zsh
mkdir -p ~/.zfunc
octomind completion zsh > ~/.zfunc/_octomind

# Fish
mkdir -p ~/.config/fish/completions
octomind completion fish > ~/.config/fish/completions/octomind.fish

# PowerShell
octomind completion powershell > octomind.ps1

# Elvish
mkdir -p ~/.config/elvish/lib
octomind completion elvish > ~/.config/elvish/lib/octomind.elv
```

Zsh는 셸 설정에서 `~/.zfunc`를 `fpath`에 추가하고 자동 완성을 초기화하십시오.

```bash
fpath=(~/.zfunc $fpath)
autoload -Uz compinit && compinit
```

## 설치 확인

```bash
octomind --version
octomind config --show
```

## 문제 해결

셸이 기본 설치를 찾지 못하면 현재 셸의 경로에 추가하십시오.

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

브라우저가 없는 머신에서는 승인 URL을 명시적으로 출력합니다. 기존 로그인을 바꾸려면 `--force`를 사용하십시오.

```bash
octomind login --no-browser
octomind login --force --no-browser
```

## 함께 보기

- [빠른 시작](02-quickstart.ko.md)
- [설정](03-configuration.ko.md)
- [AI 제공업체](04-providers.ko.md)
