# 安裝 Octomind：開源 AI 程式設計代理 CLI

安裝 Octomind（在終端機中使用的開源 AI 程式設計代理），登入 Octomind hub（預設的模型服務），並設定 shell 自動補全。

## 開始使用

### 1. 安裝執行檔

```bash
curl -fsSL https://octomind.run/install.sh | bash
```

安裝程式偵測目前的作業系統和架構，下載相符的 GitHub 發布版本，預設把 `octomind` 安裝到 `~/.local/bin`。如果該目錄不在 `PATH` 上，腳本會印出要加到 shell 設定檔的確切 export。

在 Windows 上，改在 PowerShell 中執行：

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

`install.ps1` 可在 Windows PowerShell 5.1 和 PowerShell 7 中執行，不需要系統管理員權限，把 `octomind.exe` 安裝到 `%LOCALAPPDATA%\octomind\bin`，並把該目錄加到你的使用者 `PATH`。如果其他 shell 還找不到 `octomind`，請開新的終端機。

Windows 版本需要 Microsoft Visual C++ Redistributable，大多數系統已經有了；若 `octomind` 無法啟動，安裝程式會指引你下載。

### 2. 登入

```bash
octomind login
```

這個指令會顯示一組核准代碼，在瀏覽器中開啟核准頁面，然後等待你確認。如果無法開啟瀏覽器，它會改為印出網址。登入完成後，`OCTOHUB_API_KEY` 會儲存在 `<data-dir>/config/.env`，因此透過 hub 使用的模型不需要另外設定憑證。

### 3. 啟動 Octomind

```bash
octomind
```

不帶子指令執行 `octomind`，會啟動和 `octomind run` 相同的互動式工作階段。預設情況下，工作階段和壓縮（把長對話縮短）都使用 `octohub:auto`。如果還沒有設定檔，而且 stdin 和 stdout 都是終端機，啟動時會先開啟模型設定畫面，之後才建立設定檔。你可以選擇使用 hub、改用自己的供應商，或跳過這一步以保留預設值。之後想重新設定時，執行 `octomind configure` 即可；詳見 [CLI 參考](../reference/01-cli-reference.zh-tw.md#octomind-configure)。非互動執行時不會詢問，直接以預設值建立設定。新的設定檔也會列出 Besydr 外掛，octomind 會在第一次使用時下載它，之後絕不會自行更新；詳見 [Besydr 外掛](14-supervisor.zh-tw.md)。Besydr 使用自己的兩個模型，預設是 `octohub:auto`，需要登入 hub。如果使用自己的供應商，請在第一個工作階段之後再執行一次 `octomind configure` 來設定它們。

## 安裝程式需求與目標平台

安裝腳本需要 Unix 風格的 shell 和 `curl`；另外，解開 Unix 壓縮檔需要 `tar`，解開 Windows 壓縮檔需要 `unzip`。在 Windows 上，請從 PowerShell 使用 `install.ps1`，它會依照系統架構選擇 x86_64 或 ARM64 版本。`install.sh` 也仍然可以在 Git Bash 或 MSYS2 中執行。這些腳本支援以下目標平台，而且你選擇的發布版本必須包含對應的檔案：

| 平台 | 目標 |
|----------|--------|
| Linux x86_64 | `x86_64-unknown-linux-musl` |
| Linux ARM64 | `aarch64-unknown-linux-musl` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| Windows x86_64 | `x86_64-pc-windows-msvc` |
| Windows ARM64 | `aarch64-pc-windows-msvc` |

如果想安裝到其他位置，請設定 `OCTOMIND_INSTALL_DIR`：

```bash
export OCTOMIND_INSTALL_DIR="$HOME/bin"
curl -fsSL https://octomind.run/install.sh | bash
```

## 使用自己的 API 金鑰

登入並不是必要步驟。如果要直接使用供應商的憑證，以及設定主模型和壓縮模型，請參閱 [AI 供應商](04-providers.zh-tw.md#使用你自己的金鑰)。

## 其他安裝方式

### Homebrew（macOS）

```bash
brew install muvon/tap/octomind
```

[Muvon tap](https://github.com/muvon/homebrew-tap) 提供適用於 Apple Silicon Mac 的發布版執行檔。安裝完成後，請依照上面的步驟登入並啟動。

### Scoop（Windows）

```powershell
scoop bucket add muvon https://github.com/Muvon/scoop-bucket
scoop install muvon/octomind
```

[Muvon bucket](https://github.com/Muvon/scoop-bucket) 提供 x86_64 和 ARM64 的發布執行檔，每次發布都會更新。`scoop update octomind` 可升級。

### GitHub 發布壓縮檔

從 [GitHub Releases](https://github.com/muvon/octomind/releases) 下載你目標平台的壓縮檔。發布資產使用以下命名方式：

```text
octomind-<version>-<target>.tar.gz
octomind-<version>-<target>.zip
```

Unix 壓縮檔裡是 `octomind`，Windows 壓縮檔裡是 `octomind.exe`。請解壓縮出執行檔，再把它移到 `PATH` 中的某個目錄。

如果是 Unix 壓縮檔，請把 `OCTOMIND_ARCHIVE` 設為下載檔案的路徑，然後執行：

```bash
tar -xzf "$OCTOMIND_ARCHIVE" octomind
mkdir -p ~/.local/bin
install -m 755 octomind ~/.local/bin/octomind
```

如果是 Windows 的 ZIP 檔，請在 PowerShell 中執行：

```powershell
$env:OCTOMIND_ARCHIVE = "$HOME\Downloads\octomind-<version>-x86_64-pc-windows-msvc.zip"
Expand-Archive $env:OCTOMIND_ARCHIVE -DestinationPath "$env:LOCALAPPDATA\octomind\bin" -Force
```

接著把該目錄加到你的使用者 `PATH`。

### 不含終端機介面的版本

每次發布都為每個目標平台提供三種版本。安裝程式、Homebrew 和 Scoop 安裝的是完整版本；另外兩種是給伺服器、容器和 CI 使用的，這些環境沒有人在終端機前打字：

| 壓縮檔 | 執行檔能做什麼 |
|---------|------------------------|
| `octomind-<version>-<target>` | 全部：互動式工作階段、`run --format`、工作流程、ACP 和 `octomind server` |
| `octomind-headless-<version>-<target>` | `run --format plain` 或 `--format jsonl`、工作流程和 ACP；沒有互動式工作階段、沒有 WebSocket 伺服器 |
| `octomind-server-<version>-<target>` | headless 版本加上 `octomind server` |

headless 版本和 server 版本不包含行編輯器、markdown 與程式碼的語法醒目標示、圖片預覽和剪貼簿存取功能。如果在終端機中啟動它們而沒有指定 `--format`，程式會直接結束，並要求你加上這個旗標。版本中未包含的子指令（例如 headless 版本中的 `server`）會被當成未知指令而拒絕。每個壓縮檔裡的執行檔都叫做 `octomind`。

### Cargo

```bash
cargo install octomind
```

這個指令會從原始碼建置 Octomind，需要 Rust 1.95 或更新版本。儲存庫的開發環境設定請見[從原始碼建置](../dev/01-building-from-source.zh-tw.md)。

要從原始碼建置 headless 或 server 版本：

```bash
cargo install octomind --no-default-features                    # headless
cargo install octomind --no-default-features --features server  # server
```

## 自動化安裝

兩個安裝程式都接受以下環境變數：

| 變數 | 用途 |
|----------|---------|
| `GITHUB_TOKEN` | 驗證 GitHub API 請求 |
| `GH_TOKEN` | 另一個可用的 GitHub 權杖變數 |
| `OCTOMIND_INSTALL_DIR` | 覆寫目的目錄 |
| `OCTOMIND_VERSION` | 安裝指定的發布版本 |

如果在用管線執行腳本時傳入旗標，旗標的值會覆寫對應的環境變數：

```bash
curl -fsSL https://octomind.run/install.sh | \
  bash -s -- --target aarch64-apple-darwin --install-dir "$HOME/.local/bin"
```

如果要固定安裝某個版本，請把 `OCTOMIND_VERSION` 設為該版本確切的發布標籤，然後執行：

```bash
curl -fsSL https://octomind.run/install.sh | bash -s -- --version "$OCTOMIND_VERSION"
```

`install.ps1` 不接受旗標，請在執行它之前先在 PowerShell 中設定變數：

```powershell
$env:OCTOMIND_VERSION = "<tag>"
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

## shell 自動補全

為支援的 shell 產生補全腳本：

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

如果使用 Zsh，請在 shell 設定檔中把 `~/.zfunc` 加到 `fpath`，並初始化自動補全：

```bash
fpath=(~/.zfunc $fpath)
autoload -Uz compinit && compinit
```

## 驗證安裝

```bash
octomind --version
octomind config --show
```

## 疑難排解

如果 shell 找不到安裝在預設位置的程式，請把該目錄加到目前 shell 的 `PATH`：

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

在沒有瀏覽器的機器上，可以要求指令直接印出核准網址。如果要取代既有的登入，請加上 `--force`：

```bash
octomind login --no-browser
octomind login --force --no-browser
```

## 另請參閱

- [快速入門](02-quickstart.zh-tw.md)
- [設定](03-configuration.zh-tw.md)
- [ai 供應商](04-providers.zh-tw.md)
