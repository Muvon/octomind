# 从源码构建 Octomind（Rust）

用 Rust 从源码构建 Octomind，并准备贡献改动时使用的本地检查，包括针对各平台的构建。
本指南面向需要开发版二进制文件的贡献者。

## 前置条件

- **Rust** 1.95+（[rustup.rs](https://rustup.rs)）
- **Git**
- **C/C++ 工具链**（用于原生依赖）
  - Linux：`build-essential` / `gcc`
  - macOS：Xcode Command Line Tools（`xcode-select --install`）
- 构建需要 PATH 上有 **Protocol Buffers 编译器（`protoc`）**
- 会启动 **ripgrep（`rg`）** 和 **ast-grep** 命令的测试要求它们在 PATH 上

`Cargo.toml` 声明的最低版本是 Rust 1.95。构建之前先检查你的工具：

```bash
rustc --version
cargo --version
protoc --version
rg --version
ast-grep --version
```

原生测试库的配置见[常见构建问题](#常见构建问题)。

## 构建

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

两个默认开启的 Cargo feature 会加入需要额外依赖的代码：

| Feature | 加入的内容 |
|---------|------|
| `tui` | 交互式终端会话：行编辑器、markdown 和代码高亮、图片预览、剪贴板 |
| `server` | WebSocket 服务器（`octomind server`） |

发布构建有 `cargo build --release`（完整版）、`--no-default-features`（无界面版）和
`--no-default-features --features server`（服务器版）；`.github/scripts/build-release-variants.sh` 为一个目标平台构建全部三种。
每种构建都保留 `run`、`workflow`、`acp` 和 `compact`，因为会话会把它们作为该二进制文件的子进程启动。
CI 对每个 feature 组合运行 clippy，所以请检查你的改动涉及的那一组：

```bash
cargo clippy --all-targets --no-default-features -- -D warnings
cargo clippy --all-targets --no-default-features --features server -- -D warnings
cargo clippy --all-targets --no-default-features --features tui -- -D warnings
```

## 代码风格

按 `rustfmt.toml` 和 `.editorconfig` 配置你的编辑器。格式化和空白字符钩子会强制执行这套规范的一部分；
下列钩子不校验版权头，也不校验编辑器的每一项设置。

- **用制表符，不用空格** — `rustfmt.toml` 设置了 `hard_tabs = true`。
- **LF 换行、UTF-8、文件末尾换行、120 列上限** — 在 `.editorconfig` 中定义。
- **Apache 2.0 版权头** — 每个新的 `.rs` 文件都必须以标准的 Apache License 头开头
  （确切内容见 `CONTRIBUTING.md`）。

提交前运行 `cargo fmt --all` 即可自动处理格式。按 `AGENTS.md` 的要求，单元测试主体放在同级的
`*_tests.rs` 文件中。

## 开发工作流

使用 `.pre-commit-config.yaml` 中声明的参数。`--all-targets --all-features` 参数让 clippy 和 check
覆盖测试、示例和受 feature 控制的代码——不带它们，你做的检查就比钩子弱。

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

### Make 目标

`Makefile` 封装了这些命令，并加入了跨平台构建辅助。它还导出 `RUSTFLAGS=-C
target-feature=+crt-static`，所以 Make 构建可能与直接用 Cargo 构建不同。从源码构建时最有用的目标：

| 目标 | 操作 |
|--------|--------|
| `make build` | 当前平台的发布构建（`cargo build --release`） |
| `make quick` | 调试构建（`cargo build`） |
| `make fmt` | 格式化代码（`cargo fmt --all`） |
| `make fmt-check` | 只检查格式，不修改文件 |
| `make clippy` | `cargo clippy --all-targets --all-features -- -D warnings` |
| `make test` | 运行测试（`cargo test --release`） |
| `make dev` | 推送前的关卡：`fmt-check`、`check`、对全部四个 feature 组合运行 Clippy 以及调试测试。不改动任何文件 |
| `make pre-commit` | 对所有文件运行全部 pre-commit 钩子 |
| `make pre-commit-install` | 安装 pre-commit Git 钩子 |
| `make install` | 构建发布版并把二进制文件复制到 `/usr/local/bin`（使用 `sudo`） |
| `make install-completions` | 安装 shell 补全 |
| `make audit` | 运行 `cargo audit`（需要 `cargo-audit`） |

```bash
make help
make quick
make fmt-check
```

## Pre-commit 钩子

Pre-commit 钩子在每次提交前把关质量。安装是**必需的**，而且每个克隆都要装一次：钩子没有提交到仓库里，
所以在你安装之前 `.git/hooks/pre-commit` 并不存在。`git clone` 之后钩子不会开箱即用。

```bash
# Install pre-commit (if not installed)
pip install pre-commit

# Install hooks (or: make pre-commit-install)
pre-commit install
```

### 执行的检查

| 检查 | 说明 |
|-------|-------------|
| `cargo fmt` | Rust 格式化（`--all`） |
| `cargo clippy` | 静态检查，警告视为错误（`--all-targets --all-features -- -D warnings`） |
| `cargo check` | 编译（`--all-targets --all-features`） |
| `check-merge-conflict` | 没有合并冲突标记 |
| `check-toml` | TOML 文件合法 |
| `check-yaml` | YAML 文件合法 |
| `check-added-large-files` | 没有超过 1000 KB（约 1 MB）的文件 |
| `trailing-whitespace` | 没有行尾空白 |
| `end-of-file-fixer` | 文件以换行结尾 |

### 手动执行

```bash
# Run all hooks
make pre-commit

# Or directly
pre-commit run --all-files
```

## 交叉编译

`Makefile` 定义了六个构建目标，并借助
[`cross`](https://github.com/cross-rs/cross) 请求静态链接 CRT：

- `x86_64-unknown-linux-gnu`、`x86_64-unknown-linux-musl`
- `aarch64-unknown-linux-gnu`、`aarch64-unknown-linux-musl`
- `x86_64-pc-windows-gnu`
- `aarch64-apple-darwin`（仅在 macOS 主机上原生构建）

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

Linux 和 Windows 目标在 `cross` 容器内构建（Docker 或 Podman，通过 `CROSS_CONTAINER_ENGINE` 设置）。macOS
目标原生编译，需要 macOS 主机。

## 常见构建问题

### 测试链接 ONNX Runtime 失败

Linux x86-64 的 CI 任务会下载 ONNX Runtime 1.24.2，并让 `ORT_LIB_LOCATION` 指向它的静态库。要在 Bash
shell 中复现这套配置：

```bash
ort_workdir=$(mktemp -d)
ort_asset=onnxruntime-linux-x64-static_lib-1.24.2-glibc2_17
curl -fL "https://github.com/csukuangfj/onnxruntime-libs/releases/download/v1.24.2/${ort_asset}.zip" \
  -o "$ort_workdir/ort.zip"
unzip -q "$ort_workdir/ort.zip" -d "$ort_workdir"
export ORT_LIB_LOCATION="$ort_workdir/$ort_asset/lib"
cargo test --verbose
```

对于 Windows MSVC，CI 使用动态 CRT 参数，以匹配下载到的 ONNX 库。请在装有 MSVC 工具链的 Bash 中运行下面的命令；
这些参数与 Makefile 的 Windows GNU 目标不同：

```bash
RUSTFLAGS='-C target-feature=-crt-static' CXXFLAGS_x86_64_pc_windows_msvc=-MD cargo test --verbose
```

未设置 `ORT_LIB_LOCATION` 时，Windows 和 macOS 可以使用 ONNX Runtime 预编译库。Linux musl 构建既不能用
这些预编译库，也不能用上面的 glibc 归档：[CI 的 musl 任务](../../.github/workflows/ci.yml)和
[发布工作流](../../.github/workflows/release.yml)在 Alpine 中链接一个 musl 专用的静态归档。
[Debian 基准测试](../../bench/README.md)则使用 glibc 构建。

嵌入冒烟测试首次使用时可能下载 `muvon/octomind-embed`（约 130 MB）。CI 工作流把这些权重与 `target/`
分开缓存；各平台的缓存路径见 [ci.yml](../../.github/workflows/ci.yml)。

### 我用的是哪个二进制文件、哪套配置？

使用二进制文件的明确路径，以免用到之前安装的旧版本。`OCTOMIND_DATA_DIR` 选择一个独立的数据根目录，
其中包含配置、会话和学习记录：

```bash
./target/debug/octomind --version
OCTOMIND_DATA_DIR="$PWD/target/octomind-dev-data" ./target/debug/octomind config --show
```

## 发布构建优化

`Cargo.toml` 中的 `[profile.release]` 节适用于上面的 `cargo build --release`：

- 启用 LTO（链接时优化）
- 单个代码生成单元（`codegen-units = 1`）
- `opt-level = "s"`（优化体积，同时保留向量化）
- `panic = "abort"`（二进制文件更小）
- 去除符号（`strip = true`）
- `overflow-checks = false`（发布版中关闭）

## 平台参考

- **Linux**：支持 Landlock 沙箱（内核 5.13+）；能否强制执行取决于内核支持情况
- **macOS**：支持 Seatbelt 沙箱
- **Windows**：默认数据目录是 `%LOCALAPPDATA%/octomind`

`--sandbox` 会启用 Linux 或 macOS 沙箱，例如：

```bash
./target/debug/octomind run --sandbox
```

## 另请参阅

- [架构](02-architecture.zh-cn.md)
- [MCP 服务器开发](03-mcp-server-development.zh-cn.md)
- [参与贡献](../../CONTRIBUTING.md)
- [配置参考](../reference/03-config-reference.zh-cn.md)
