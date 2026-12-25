# 從原始碼建置 Octomind（Rust）

用 Rust 從原始碼建置 Octomind，並準備貢獻變更時使用的本機檢查，包括各平台建置。本指南適合需要開發版執行檔的貢獻者。

## 前置需求

- **Rust** 1.95+（[rustup.rs](https://rustup.rs)）
- **Git**
- **C/C++ 工具鏈**（原生依賴需要）
  - Linux：`build-essential` / `gcc`
  - macOS：Xcode Command Line Tools（`xcode-select --install`）
- 建置時 PATH 上要有 **Protocol Buffers 編譯器（`protoc`）**
- 會啟動這些指令的測試需要 PATH 上有 **ripgrep（`rg`）** 和 **ast-grep**

`Cargo.toml` 宣告最低版本為 Rust 1.95。建置前檢查工具：

```bash
rustc --version
cargo --version
protoc --version
rg --version
ast-grep --version
```

原生測試函式庫的設定見[常見建置問題](#常見建置問題)。

## 建置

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

有兩個 Cargo feature 預設啟用，它們加入的程式碼需要各自的額外依賴套件：

| Feature | 加入 |
|---------|------|
| `tui` | 互動終端機工作階段：行編輯器、markdown 和程式碼高亮、圖片預覽、剪貼簿 |
| `server` | WebSocket 伺服器（`octomind server`） |

發行版的建置有三種：`cargo build --release`（完整）、`--no-default-features`（無介面）和 `--no-default-features --features server`（伺服器）；`.github/scripts/build-release-variants.sh` 為一個目標建置全部三種。每種建置都保留 `run`、`workflow`、`acp` 和 `compact`，因為工作階段會以執行檔的子行程啟動它們。CI 對每組 feature 執行 clippy，所以檢查你變更影響到的那組：

```bash
cargo clippy --all-targets --no-default-features -- -D warnings
cargo clippy --all-targets --no-default-features --features server -- -D warnings
cargo clippy --all-targets --no-default-features --features tui -- -D warnings
```

## 程式風格

用 `rustfmt.toml` 和 `.editorconfig` 設定編輯器。格式化和空白掛鉤會強制部分政策；列出的掛鉤不驗證著作權標頭或每個編輯器設定。

- **用 tab，不用空格**：`rustfmt.toml` 設 `hard_tabs = true`。
- **LF 行尾、UTF-8、結尾換行、120 欄上限**：定義於 `.editorconfig`。
- **Apache 2.0 著作權標頭**：每個新的 `.rs` 檔必須以標準 Apache License 標頭開頭（確切區塊見 `CONTRIBUTING.md`）。

提交前執行 `cargo fmt --all` 會自動處理格式。依 `AGENTS.md` 要求，單元測試本體放在同層的 `*_tests.rs` 檔。

## 開發流程

使用 `.pre-commit-config.yaml` 宣告的旗標。`--all-targets --all-features` 讓 clippy 和 check 涵蓋測試、範例和 feature 閘控的程式碼，少了它們你跑的檢查就比掛鉤弱。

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

### Make 目標

`Makefile` 包裝這些指令並加上跨平台建置輔助。它也匯出 `RUSTFLAGS=-C
target-feature=+crt-static`，所以 Make 建置可能和直接用 Cargo 建置不同。從原始碼建置最有用的目標：

| 目標 | 動作 |
|--------|--------|
| `make build` | 目前平台的發行建置（`cargo build --release`） |
| `make quick` | 除錯建置（`cargo build`） |
| `make fmt` | 格式化程式碼（`cargo fmt --all`） |
| `make fmt-check` | 檢查格式但不改檔 |
| `make clippy` | `cargo clippy --all-targets --all-features -- -D warnings` |
| `make test` | 執行測試（`cargo test --release`） |
| `make dev` | push 前的關卡：`fmt-check`、`check`、四組 feature 的 Clippy 和除錯測試。不改任何檔案 |
| `make pre-commit` | 對所有檔案執行全部 pre-commit 掛鉤 |
| `make pre-commit-install` | 安裝 pre-commit Git 掛鉤 |
| `make install` | 建置發行版並把執行檔複製到 `/usr/local/bin`（用 `sudo`） |
| `make install-completions` | 安裝 shell 自動完成 |
| `make audit` | 執行 `cargo audit`（需要 `cargo-audit`） |

```bash
make help
make quick
make fmt-check
```

## Pre-commit 掛鉤

pre-commit 掛鉤在每次提交前把關品質。**必須**安裝，且每個 clone 各自安裝：掛鉤沒有提交到儲存庫，所以安裝前 `.git/hooks/pre-commit` 不存在。`git clone` 之後掛鉤不會自動生效。

```bash
# Install pre-commit (if not installed)
pip install pre-commit

# Install hooks (or: make pre-commit-install)
pre-commit install
```

### 執行的檢查

| 檢查 | 說明 |
|-------|-------------|
| `cargo fmt` | Rust 格式化（`--all`） |
| `cargo clippy` | lint，警告視為錯誤（`--all-targets --all-features -- -D warnings`） |
| `cargo check` | 編譯（`--all-targets --all-features`） |
| `check-merge-conflict` | 沒有合併衝突標記 |
| `check-toml` | TOML 檔有效 |
| `check-yaml` | YAML 檔有效 |
| `check-added-large-files` | 沒有超過 1000 KB（約 1 MB）的檔案 |
| `trailing-whitespace` | 沒有行尾空白 |
| `end-of-file-fixer` | 檔案以換行結尾 |

### 手動執行

```bash
# Run all hooks
make pre-commit

# Or directly
pre-commit run --all-files
```

## 交叉編譯

`Makefile` 定義六個建置目標，並用 [`cross`](https://github.com/cross-rs/cross) 要求靜態連結 CRT：

- `x86_64-unknown-linux-gnu`、`x86_64-unknown-linux-musl`
- `aarch64-unknown-linux-gnu`、`aarch64-unknown-linux-musl`
- `x86_64-pc-windows-gnu`
- `aarch64-apple-darwin`（只在 macOS 主機上原生建置）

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

Linux 和 Windows 目標在 `cross` 容器中建置（Docker 或 Podman，用 `CROSS_CONTAINER_ENGINE` 設定）。macOS 目標原生編譯，需要 macOS 主機。

## 常見建置問題

### 測試連結 ONNX Runtime 失敗

Linux x86-64 的 CI 工作下載 ONNX Runtime 1.24.2，並把 `ORT_LIB_LOCATION` 指向其靜態函式庫。要在 Bash shell 重現該設定：

```bash
ort_workdir=$(mktemp -d)
ort_asset=onnxruntime-linux-x64-static_lib-1.24.2-glibc2_17
curl -fL "https://github.com/csukuangfj/onnxruntime-libs/releases/download/v1.24.2/${ort_asset}.zip" \
  -o "$ort_workdir/ort.zip"
unzip -q "$ort_workdir/ort.zip" -d "$ort_workdir"
export ORT_LIB_LOCATION="$ort_workdir/$ort_asset/lib"
cargo test --verbose
```

Windows MSVC 上 CI 使用動態 CRT 旗標以配合下載的 ONNX 函式庫。用 MSVC 工具鏈在 Bash 中執行以下指令；這與 Makefile 的 Windows GNU 目標不同：

```bash
RUSTFLAGS='-C target-feature=-crt-static' CXXFLAGS_x86_64_pc_windows_msvc=-MD cargo test --verbose
```

`ORT_LIB_LOCATION` 未設定時，Windows 和 macOS 可用 ONNX Runtime 預建版。Linux musl 建置不能用那些預建版或上面的 glibc 封存：[CI musl 工作](../../.github/workflows/ci.yml)和[發行流程](../../.github/workflows/release.yml)在 Alpine 中連結 musl 專用的靜態封存。[Debian 基準測試](../../bench/README.md)改用 glibc 建置。

嵌入冒煙測試首次使用可能下載 `muvon/octomind-embed`（約 130 MB）。CI 流程把這些權重與 `target/` 分開快取；各平台快取路徑見 [ci.yml](../../.github/workflows/ci.yml)。

### 我用的是哪個執行檔或設定？

用明確的執行檔路徑避開較舊的已安裝版本。`OCTOMIND_DATA_DIR` 選擇獨立的資料根目錄，包含設定、工作階段和學習紀錄：

```bash
./target/debug/octomind --version
OCTOMIND_DATA_DIR="$PWD/target/octomind-dev-data" ./target/debug/octomind config --show
```

## 發行建置最佳化

`Cargo.toml` 的 `[profile.release]` 區段套用於上面的 `cargo build --release`：

- 啟用 LTO（連結期最佳化）
- 單一 codegen unit（`codegen-units = 1`）
- `opt-level = "s"`（最佳化大小，同時保留向量化）
- `panic = "abort"`（執行檔較小）
- 去除符號（`strip = true`）
- `overflow-checks = false`（發行版中停用）

## 平台參考

- **Linux**：支援 Landlock 沙箱（核心 5.13+）；強制效果取決於核心支援
- **macOS**：支援 Seatbelt 沙箱
- **Windows**：`%LOCALAPPDATA%/octomind` 是預設資料目錄

`--sandbox` 會啟用 Linux 或 macOS 沙箱，例如：

```bash
./target/debug/octomind run --sandbox
```

## 另請參閱

- [架構](02-architecture.zh-tw.md)
- [MCP 伺服器開發](03-mcp-server-development.zh-tw.md)
- [貢獻指南](../../CONTRIBUTING.md)
- [設定參考](../reference/03-config-reference.zh-tw.md)
