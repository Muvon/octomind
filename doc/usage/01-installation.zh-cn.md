# 安装 Octomind：开源 AI 编程智能体 CLI

安装面向终端的开源 AI 编程智能体 Octomind，登录 Octomind hub（默认的模型服务），并设置 shell 补全。

## 开始使用

### 1. 安装二进制

```bash
curl -fsSL https://octomind.run/install.sh | bash
```

安装脚本会检测当前的操作系统和架构，下载匹配的 GitHub 发布版本，并默认把 `octomind` 安装到 `~/.local/bin`。如果该目录不在 `PATH` 中，脚本会打印出需要添加到 shell 配置文件里的 export 语句原文。

如果使用 Windows，请改为在 PowerShell 中运行：

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

`install.ps1` 可以在 Windows PowerShell 5.1 和 PowerShell 7 中运行，不需要管理员权限。它把 `octomind.exe` 安装到 `%LOCALAPPDATA%\octomind\bin`，并把该目录添加到用户 `PATH`。如果其他 shell 暂时找不到 `octomind`，请打开一个新终端。

Windows 版本需要 Microsoft Visual C++ Redistributable，大多数系统已经装有它；如果 `octomind` 无法启动，安装脚本会指引你到下载地址。

### 2. 登录

```bash
octomind login
```

该命令会显示一个批准代码，在浏览器中打开批准页面，然后等待你确认。如果浏览器无法打开，它会改为打印 URL。登录完成后，`OCTOHUB_API_KEY` 会保存到 `<data-dir>/config/.env`，因此通过 hub 使用模型时不需要另外的凭据。

### 3. 启动 Octomind

```bash
octomind
```

不带子命令运行 `octomind`，启动的是与 `octomind run` 相同的交互式会话。默认情况下，会话本身和压缩（缩短很长的对话）都使用 `octohub:auto`。
如果还没有配置文件，并且 stdin 和 stdout 都是终端，启动时会先打开模型设置界面，然后再创建配置。你可以选择 hub、使用自己的提供商，或者跳过以保留默认值。以后想重新设置，可以运行 `octomind configure`；见 [CLI 参考](../reference/01-cli-reference.zh-cn.md#octomind-configure)。非交互运行不会提示，而是直接创建默认配置。
新配置还会列出 Besydr 插件，octomind 会在首次使用时下载它，并且从不自行更新它；见 [Besydr 插件](14-supervisor.zh-cn.md)。Besydr 使用自己的两个模型，默认是 `octohub:auto`，需要登录 hub。使用自己的提供商时，请在第一次会话之后再运行一次 `octomind configure` 来设置它们。

## 安装脚本要求和目标平台

安装脚本需要 Unix 风格的 shell 和 `curl`，此外解压 Unix 归档需要 `tar`，解压 Windows 归档需要 `unzip`。在 Windows 上，请在 PowerShell 中运行 `install.ps1`；它会根据系统架构选择 x86_64 或 ARM64 版本。`install.sh` 也仍然可以在 Git Bash 或 MSYS2 中运行。脚本能识别下列目标平台，所选的发布版本必须包含对应的资产文件：

| 平台 | 目标 |
|----------|--------|
| Linux x86_64 | `x86_64-unknown-linux-musl` |
| Linux ARM64 | `aarch64-unknown-linux-musl` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| Windows x86_64 | `x86_64-pc-windows-msvc` |
| Windows ARM64 | `aarch64-pc-windows-msvc` |

如需安装到其他目录，请设置 `OCTOMIND_INSTALL_DIR`：

```bash
export OCTOMIND_INSTALL_DIR="$HOME/bin"
curl -fsSL https://octomind.run/install.sh | bash
```

## 自带 API 密钥

登录是可选的。如何配置直连提供商的凭据以及主模型和压缩模型，见 [AI 提供商](04-providers.zh-cn.md#自带密钥)。

## 其他安装方式

### Homebrew（macOS）

```bash
brew install muvon/tap/octomind
```

[Muvon tap](https://github.com/muvon/homebrew-tap) 提供适用于 Apple Silicon Mac 的预编译二进制文件。安装完成后，请按上面的步骤登录并启动。

### Scoop（Windows）

```powershell
scoop bucket add muvon https://github.com/Muvon/scoop-bucket
scoop install muvon/octomind
```

[Muvon bucket](https://github.com/Muvon/scoop-bucket) 提供 x86_64 和 ARM64 的预编译二进制文件，每次发布新版本时都会更新。可以用 `scoop update octomind` 升级。

### GitHub 发布归档

从 [GitHub Releases](https://github.com/muvon/octomind/releases) 下载适用于你目标平台的归档。发布资产按以下方式命名：

```text
octomind-<version>-<target>.tar.gz
octomind-<version>-<target>.zip
```

Unix 归档含 `octomind`；Windows 归档含 `octomind.exe`。解压出二进制文件后，把它移到 `PATH` 中的某个目录。

对于 Unix 归档，先把 `OCTOMIND_ARCHIVE` 设为下载文件的路径，然后运行：

```bash
tar -xzf "$OCTOMIND_ARCHIVE" octomind
mkdir -p ~/.local/bin
install -m 755 octomind ~/.local/bin/octomind
```

对于 Windows ZIP，在 PowerShell 中运行：

```powershell
$env:OCTOMIND_ARCHIVE = "$HOME\Downloads\octomind-<version>-x86_64-pc-windows-msvc.zip"
Expand-Archive $env:OCTOMIND_ARCHIVE -DestinationPath "$env:LOCALAPPDATA\octomind\bin" -Force
```

然后把该目录加入用户 `PATH`。

### 不含终端 UI 的构建

每个版本都为每个目标平台发布三种构建。安装脚本、Homebrew 和 Scoop 安装的是完整构建；另外两种用于无人在终端输入的场景，例如服务器、容器和 CI：

| 归档 | 二进制能做什么 |
|---------|------------------------|
| `octomind-<version>-<target>` | 全部：交互会话、`run --format`、工作流、ACP 和 `octomind server` |
| `octomind-headless-<version>-<target>` | `run --format plain` 或 `--format jsonl`、工作流和 ACP；无交互会话、无 WebSocket 服务器 |
| `octomind-server-<version>-<target>` | headless 构建加 `octomind server` |

headless 和 server 构建不包含行编辑器、markdown 与代码高亮、图片预览和剪贴板访问。如果在终端中启动它们却不带 `--format`，它们会退出并要求你指定该参数。构建中没有包含的子命令（例如 headless 构建中的 `server`）会被当作未知命令拒绝。每个归档里的二进制文件都名为 `octomind`。

### Cargo

```bash
cargo install octomind
```

这会从源码构建 Octomind，需要 Rust 1.95 或更高版本。如何配置仓库开发环境见 [从源码构建](../dev/01-building-from-source.zh-cn.md)。

从源码构建 headless 或 server 变体：

```bash
cargo install octomind --no-default-features                    # headless
cargo install octomind --no-default-features --features server  # server
```

## 自动化安装

两个安装脚本都接受这些环境变量：

| 变量 | 用途 |
|----------|---------|
| `GITHUB_TOKEN` | 认证 GitHub API 请求 |
| `GH_TOKEN` | 备选的 GitHub 令牌变量 |
| `OCTOMIND_INSTALL_DIR` | 覆盖目标目录 |
| `OCTOMIND_VERSION` | 安装指定版本 |

传给经管道执行的脚本的参数，会覆盖对应的环境变量：

```bash
curl -fsSL https://octomind.run/install.sh | \
  bash -s -- --target aarch64-apple-darwin --install-dir "$HOME/.local/bin"
```

如需固定安装某个版本，请把 `OCTOMIND_VERSION` 设为该版本确切的发布标签，然后运行：

```bash
curl -fsSL https://octomind.run/install.sh | bash -s -- --version "$OCTOMIND_VERSION"
```

`install.ps1` 不接受参数；运行前在 PowerShell 中设置变量：

```powershell
$env:OCTOMIND_VERSION = "<tag>"
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

## Shell 补全

为支持的 shell 生成补全脚本：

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

对于 Zsh，请把 `~/.zfunc` 加入 `fpath` 并在 shell 配置中初始化补全：

```bash
fpath=(~/.zfunc $fpath)
autoload -Uz compinit && compinit
```

## 验证安装

```bash
octomind --version
octomind config --show
```

## 故障排查

如果 shell 找不到安装在默认位置的程序，请把该目录添加到当前 shell 的路径：

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

在没有浏览器的机器上，可以让命令直接打印批准 URL。如果要替换现有登录，请使用 `--force`：

```bash
octomind login --no-browser
octomind login --force --no-browser
```

## 另请参阅

- [快速上手](02-quickstart.zh-cn.md)
- [配置](03-configuration.zh-cn.md)
- [AI 提供商](04-providers.zh-cn.md)
