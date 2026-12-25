# 소스에서 Octomind 빌드하기 (Rust)

Octomind를 Rust 소스에서 빌드하고, 플랫폼별 빌드를 포함해 기여 시 사용하는 로컬 점검을 준비합니다.
개발용 바이너리가 필요한 기여자를 위한 가이드입니다.

## 전제 조건

- **Rust** 1.95+ ([rustup.rs](https://rustup.rs))
- **Git**
- **C/C++ 툴체인**(네이티브 의존성용)
  - Linux: `build-essential` / `gcc`
  - macOS: Xcode Command Line Tools (`xcode-select --install`)
- 빌드를 위해 PATH에 있는 **Protocol Buffers 컴파일러(`protoc`)**
- 이 명령들을 실행하는 테스트를 위해 PATH에 있는 **ripgrep(`rg`)** 과 **ast-grep**

`Cargo.toml`은 최소 버전으로 Rust 1.95를 선언합니다. 빌드 전에 도구를 확인하십시오.

```bash
rustc --version
cargo --version
protoc --version
rg --version
ast-grep --version
```

네이티브 테스트 라이브러리 설정은 [자주 발생하는 빌드 문제](#자주-발생하는-빌드-문제)를 참고하십시오.

## 빌드

```bash
git clone https://github.com/muvon/octomind.git
cd octomind

# Debug build
cargo build

# Release build (optimized)
cargo build --release

# Binary location
./target/release/octomind --version
```

기본으로 켜져 있는 두 Cargo feature는 별도 의존성이 필요한 코드를 추가합니다.

| Feature | 추가하는 것 |
|---------|------|
| `tui` | 대화형 터미널 세션: 줄 편집기, 마크다운과 코드 강조, 이미지 미리보기, 클립보드 |
| `server` | WebSocket 서버(`octomind server`) |

릴리스 빌드는 `cargo build --release`(전체), `--no-default-features`(헤드리스),
`--no-default-features --features server`(서버)입니다. `.github/scripts/build-release-variants.sh`가 한 타깃에 대해 셋 모두를 빌드합니다.
모든 빌드는 `run`, `workflow`, `acp`, `compact`를 유지합니다. 세션이 이를 바이너리의 자식 프로세스로 시작하기 때문입니다.
CI는 각 feature 조합에 clippy를 실행하므로 변경이 닿는 조합을 확인하십시오.

```bash
cargo clippy --all-targets --no-default-features -- -D warnings
cargo clippy --all-targets --no-default-features --features server -- -D warnings
cargo clippy --all-targets --no-default-features --features tui -- -D warnings
```

## 코드 스타일

`rustfmt.toml`과 `.editorconfig`에 맞춰 편집기를 설정하십시오. 서식·공백 훅이 이 정책의 일부를 강제하지만,
나열된 훅은 저작권 헤더나 모든 편집기 설정을 검증하지는 않습니다.

- **스페이스가 아닌 탭** — `rustfmt.toml`에 `hard_tabs = true`가 설정되어 있습니다.
- **LF 줄 끝, UTF-8, 마지막 개행, 120열 제한** — `.editorconfig`에 정의되어 있습니다.
- **Apache 2.0 저작권 헤더** — 새 `.rs` 파일은 표준 Apache License 헤더로 시작해야 합니다
  (정확한 블록은 `CONTRIBUTING.md` 참고).

커밋 전에 `cargo fmt --all`을 실행하면 서식이 자동으로 처리됩니다. `AGENTS.md`에서 요구하는 대로 단위 테스트 본문은
같은 위치의 별도 `*_tests.rs` 파일에 두십시오.

## 개발 워크플로

`.pre-commit-config.yaml`에 선언된 플래그를 사용하십시오. `--all-targets --all-features` 플래그가 있어야 clippy와 check가
테스트, 예제, feature로 분기된 코드까지 다룹니다. 없으면 훅보다 약한 점검이 됩니다.

```bash
# Check compilation (matches the hook)
cargo check --all-targets --all-features

# Run clippy (linting; warnings treated as errors)
cargo clippy --all-targets --all-features -- -D warnings

# Format code (matches the fmt hook args)
cargo fmt --all

# Run tests
cargo test

# Run a specific test
cargo test directories::tests::test_config_file_path
```

### Make 타깃

`Makefile`은 이 명령들을 감싸고 크로스 플랫폼 빌드 도우미를 더합니다. 또한 `RUSTFLAGS=-C
target-feature=+crt-static`을 export하므로 Make 빌드는 직접 Cargo 빌드와 다를 수 있습니다. 소스 빌드에 가장 유용한 타깃은 다음과 같습니다.

| 타깃 | 동작 |
|--------|--------|
| `make build` | 현재 플랫폼용 릴리스 빌드(`cargo build --release`) |
| `make quick` | 디버그 빌드(`cargo build`) |
| `make fmt` | 코드 서식(`cargo fmt --all`) |
| `make fmt-check` | 파일을 바꾸지 않고 서식 확인 |
| `make clippy` | `cargo clippy --all-targets --all-features -- -D warnings` |
| `make test` | 테스트 실행(`cargo test --release`) |
| `make dev` | 푸시 전 점검: `fmt-check`, `check`, 네 가지 feature 조합 모두의 Clippy와 디버그 테스트. 파일을 바꾸지 않음 |
| `make pre-commit` | 모든 파일에 pre-commit 훅 전체 실행 |
| `make pre-commit-install` | pre-commit Git 훅 설치 |
| `make install` | 릴리스를 빌드해 바이너리를 `/usr/local/bin`에 복사(`sudo` 사용) |
| `make install-completions` | 셸 자동 완성 설치 |
| `make audit` | `cargo audit` 실행(`cargo-audit` 필요) |

```bash
make help
make quick
make fmt-check
```

## Pre-commit 훅

pre-commit 훅은 커밋마다 품질을 강제합니다. 설치는 **필수**이며 클론마다 해야 합니다. 훅은 저장소에 커밋되지 않으므로
설치하기 전에는 `.git/hooks/pre-commit`이 없습니다. `git clone` 직후에는 훅이 실행되지 않습니다.

```bash
# Install pre-commit (if not installed)
pip install pre-commit

# Install hooks (or: make pre-commit-install)
pre-commit install
```

### 수행하는 점검

| 점검 | 설명 |
|-------|-------------|
| `cargo fmt` | Rust 서식(`--all`) |
| `cargo clippy` | 린트, 경고를 오류로 처리(`--all-targets --all-features -- -D warnings`) |
| `cargo check` | 컴파일(`--all-targets --all-features`) |
| `check-merge-conflict` | 병합 충돌 표시 없음 |
| `check-toml` | 유효한 TOML 파일 |
| `check-yaml` | 유효한 YAML 파일 |
| `check-added-large-files` | 1000 KB(약 1 MB)를 넘는 파일 없음 |
| `trailing-whitespace` | 줄 끝 공백 없음 |
| `end-of-file-fixer` | 파일이 개행으로 끝남 |

### 수동 실행

```bash
# Run all hooks
make pre-commit

# Or directly
pre-commit run --all-files
```

## 크로스 컴파일

`Makefile`은 빌드 타깃 6개를 정의하고 [`cross`](https://github.com/cross-rs/cross)를 사용한 정적 CRT 링크를 요청합니다.

- `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`
- `aarch64-unknown-linux-gnu`, `aarch64-unknown-linux-musl`
- `x86_64-pc-windows-gnu`
- `aarch64-apple-darwin`(macOS 호스트에서만 네이티브 빌드)

```bash
# Install Rust targets, cross, and audit tooling
make setup

# Generate Cross.toml (cross-compilation config)
make cross-config

# Build everything (Linux + Windows + macOS-on-macOS)
make build-all

# Or build a single platform group
make build-linux
make build-windows
make build-macos      # macOS host only

# Package release archives into dist/
make dist
```

Linux와 Windows 타깃은 `cross` 컨테이너(`CROSS_CONTAINER_ENGINE`으로 설정하는 Docker 또는 Podman) 안에서 빌드합니다. macOS
타깃은 네이티브로 컴파일하며 macOS 호스트가 필요합니다.

## 자주 발생하는 빌드 문제

### 테스트에서 ONNX Runtime 링크 실패

Linux x86-64 CI 작업은 ONNX Runtime 1.24.2를 내려받고 `ORT_LIB_LOCATION`을 그 정적 라이브러리로 지정합니다. Bash 셸에서
같은 설정을 재현하려면:

```bash
ort_workdir=$(mktemp -d)
ort_asset=onnxruntime-linux-x64-static_lib-1.24.2-glibc2_17
curl -fL "https://github.com/csukuangfj/onnxruntime-libs/releases/download/v1.24.2/${ort_asset}.zip" \
  -o "$ort_workdir/ort.zip"
unzip -q "$ort_workdir/ort.zip" -d "$ort_workdir"
export ORT_LIB_LOCATION="$ort_workdir/$ort_asset/lib"
cargo test --verbose
```

Windows MSVC에서 CI는 내려받은 ONNX 라이브러리에 맞춰 동적 CRT 플래그를 사용합니다. MSVC 툴체인이 있는 Bash에서
다음을 실행하십시오. 이는 Makefile의 Windows GNU 타깃과 다릅니다.

```bash
RUSTFLAGS='-C target-feature=-crt-static' CXXFLAGS_x86_64_pc_windows_msvc=-MD cargo test --verbose
```

Windows와 macOS는 `ORT_LIB_LOCATION`이 설정되지 않으면 ONNX Runtime 프리빌트를 쓸 수 있습니다. Linux musl 빌드는
그 프리빌트나 위의 glibc 아카이브를 쓸 수 없습니다. [CI musl 작업](../../.github/workflows/ci.yml)과
[릴리스 워크플로](../../.github/workflows/release.yml)는 Alpine에서 musl 전용 정적 아카이브를 링크합니다. 대신
[Debian 벤치마크](../../bench/README.md)는 glibc 빌드를 사용합니다.

임베딩 스모크 테스트는 처음 사용할 때 `muvon/octomind-embed`(약 130 MB)를 내려받을 수 있습니다. CI 워크플로는
이 가중치를 `target/`과 별도로 캐시합니다. 플랫폼별 캐시 경로는 [ci.yml](../../.github/workflows/ci.yml)을 참고하십시오.

### 어떤 바이너리나 설정을 쓰고 있는가?

이전에 설치한 릴리스를 피하려면 바이너리 경로를 명시하십시오. `OCTOMIND_DATA_DIR`은 설정, 세션, 학습 기록을 포함한
별도의 데이터 루트를 선택합니다.

```bash
./target/debug/octomind --version
OCTOMIND_DATA_DIR="$PWD/target/octomind-dev-data" ./target/debug/octomind config --show
```

## 릴리스 빌드 최적화

`Cargo.toml`의 `[profile.release]` 섹션은 위의 `cargo build --release`에 적용됩니다.

- LTO 활성화(링크 시간 최적화)
- 단일 codegen 단위(`codegen-units = 1`)
- `opt-level = "s"`(벡터화를 유지하며 크기 최적화)
- `panic = "abort"`(더 작은 바이너리)
- 심볼 제거(`strip = true`)
- `overflow-checks = false`(릴리스에서 비활성화)

## 플랫폼 참고

- **Linux**: Landlock 샌드박스 지원(커널 5.13+). 적용 여부는 커널 지원에 달려 있습니다
- **macOS**: Seatbelt 샌드박스 지원
- **Windows**: `%LOCALAPPDATA%/octomind`가 기본 데이터 디렉터리입니다

`--sandbox`는 Linux 또는 macOS 샌드박스를 켭니다. 예:

```bash
./target/debug/octomind run --sandbox
```

## 함께 보기

- [아키텍처](02-architecture.ko.md)
- [MCP 서버 개발](03-mcp-server-development.ko.md)
- [기여하기](../../CONTRIBUTING.md)
- [설정 레퍼런스](../reference/03-config-reference.ko.md)
