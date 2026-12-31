# Octomindをインストール：オープンソースのAIコーディングエージェントCLI

ターミナル向けのオープンソースAIコーディングエージェントであるOctomindをインストールし、Octomind hub(既定のモデルサービス)にサインインして、シェル補完を設定します。

## はじめに

### 1. バイナリをインストールする

```bash
curl -fsSL https://octomind.run/install.sh | bash
```

インストーラーは現在のOSとアーキテクチャを判定し、対応するGitHubリリースをダウンロードして、既定で`~/.local/bin`に`octomind`をインストールします。このディレクトリが`PATH`にない場合、シェルのプロファイルに追加するexportをそのまま表示します。

Windowsでは、代わりにPowerShellで次を実行します：

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

`install.ps1`はWindows PowerShell 5.1とPowerShell 7で動き、管理者権限は不要です。`%LOCALAPPDATA%\octomind\bin`に`octomind.exe`をインストールし、そのディレクトリをユーザーの`PATH`に追加します。他のシェルで`octomind`が見つからない場合は、新しいターミナルを開いてください。

Windows版にはMicrosoft Visual C++ Redistributableが必要ですが、ほとんどのシステムにはすでに入っています。`octomind`が起動しない場合、インストーラーがダウンロード先を案内します。

### 2. サインインする

```bash
octomind login
```

このコマンドは承認コードを表示し、ブラウザで承認ページを開いて、確認を待ちます。ブラウザを開けない場合はURLを表示します。ログインが完了すると`<data-dir>/config/.env`に`OCTOHUB_API_KEY`が保存されるため、hub経由で使うモデルに別の認証情報は不要です。

### 3. Octomindを起動する

```bash
octomind
```

サブコマンドなしで`octomind`を実行すると、`octomind run`と同じ対話セッションが始まります。既定では、セッションと圧縮(長い会話を短くする処理)の両方で`octohub:auto`を使います。
設定がなく、stdinとstdoutがターミナルの場合、起動時に設定を作る前にモデルの設定が開きます。hubを選ぶか、自分のプロバイダーを使うか、スキップして既定のままにします。後で設定をやり直すには`octomind configure`を実行します。[CLIリファレンス](../reference/01-cli-reference.ja.md#octomind-configure)を参照してください。非対話の実行は、尋ねずに既定の設定を作ります。
新しい設定にはBesydrプラグインも含まれます。octomindは初回使用時にダウンロードし、自動では更新しません。[Besydrプラグイン](14-supervisor.ja.md)を参照してください。Besydrは独自のモデルを2つ使い、既定は`octohub:auto`で、hubへのログインが必要です。自分のプロバイダーを使う場合は、最初のセッションの後に`octomind configure`をもう一度実行して設定します。

## インストーラーの要件とターゲット

インストールスクリプトには、Unix系のシェルと`curl`に加え、Unixアーカイブには`tar`、Windowsアーカイブには`unzip`が必要です。WindowsではPowerShellから`install.ps1`を使います。システムのアーキテクチャからx86_64かARM64のビルドを選びます。`install.sh`はGit BashやMSYS2からも動きます。スクリプトは次のターゲットを認識し、選んだリリースに対応するアセットが必要です：

| プラットフォーム | ターゲット |
|----------|--------|
| Linux x86_64 | `x86_64-unknown-linux-musl` |
| Linux ARM64 | `aarch64-unknown-linux-musl` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| Windows x86_64 | `x86_64-pc-windows-msvc` |
| Windows ARM64 | `aarch64-pc-windows-msvc` |

別の場所に入れるには`OCTOMIND_INSTALL_DIR`を設定します：

```bash
export OCTOMIND_INSTALL_DIR="$HOME/bin"
curl -fsSL https://octomind.run/install.sh | bash
```

## 自分のAPIキーを使う

サインインは任意です。プロバイダーに直接接続する認証情報と、メインと圧縮のモデルの設定は[AIプロバイダー](04-providers.ja.md#自分のキーを使う)を参照してください。

## その他のインストール方法

### Homebrew(macOS)

```bash
brew install muvon/tap/octomind
```

[Muvon tap](https://github.com/muvon/homebrew-tap)は、Apple Silicon Mac向けのリリースバイナリを提供します。インストール後は、上のサインインと起動の手順に進んでください。

### Scoop(Windows)

```powershell
scoop bucket add muvon https://github.com/Muvon/scoop-bucket
scoop install muvon/octomind
```

[Muvon bucket](https://github.com/Muvon/scoop-bucket)は、x86_64とARM64向けのリリースバイナリを提供し、リリースのたびに更新されます。`scoop update octomind`でアップグレードします。

### GitHubのリリースアーカイブ

ターゲットに合うアーカイブを[GitHub Releases](https://github.com/muvon/octomind/releases)からダウンロードします。リリースアセットの命名は次のとおりです：

```text
octomind-<version>-<target>.tar.gz
octomind-<version>-<target>.zip
```

Unixのアーカイブには`octomind`、Windowsのアーカイブには`octomind.exe`が含まれます。バイナリを展開して`PATH`上のディレクトリに移してください。

Unixのアーカイブでは、`OCTOMIND_ARCHIVE`にダウンロードしたファイルのパスを設定してから実行します：

```bash
tar -xzf "$OCTOMIND_ARCHIVE" octomind
mkdir -p ~/.local/bin
install -m 755 octomind ~/.local/bin/octomind
```

PowerShellでのWindows ZIP：

```powershell
$env:OCTOMIND_ARCHIVE = "$HOME\Downloads\octomind-<version>-x86_64-pc-windows-msvc.zip"
Expand-Archive $env:OCTOMIND_ARCHIVE -DestinationPath "$env:LOCALAPPDATA\octomind\bin" -Force
```

続いて、そのディレクトリをユーザーの`PATH`に追加します。

### ターミナルUIのないビルド

各リリースは、ターゲットごとに3種類のビルドを配布します。インストーラー、Homebrew、Scoopは完全版を入れます。他の2つは、ターミナルで入力する人がいないサーバー、コンテナ、CI向けです：

| アーカイブ | バイナリでできること |
|---------|------------------------|
| `octomind-<version>-<target>` | すべて：対話セッション、`run --format`、ワークフロー、ACP、`octomind server` |
| `octomind-headless-<version>-<target>` | `run --format plain`または`--format jsonl`、ワークフロー、ACP。対話セッションとWebSocketサーバーはなし |
| `octomind-server-<version>-<target>` | headless版に`octomind server`を追加 |

headless版とserver版には、行エディター、markdownとコードの強調表示、画像プレビュー、クリップボードがありません。`--format`なしでターミナルから起動すると、指定を求めて終了します。ビルドに含まれないサブコマンド(headless版の`server`など)は不明として拒否されます。どのアーカイブにも`octomind`という名前のバイナリが入っています。

### Cargo

```bash
cargo install octomind
```

ソースからOctomindをビルドします。Rust 1.95以上が必要です。リポジトリの開発環境は[ソースからのビルド](../dev/01-building-from-source.ja.md)を参照してください。

headless版やserver版をソースからビルドするには：

```bash
cargo install octomind --no-default-features                    # headless
cargo install octomind --no-default-features --features server  # server
```

## 自動インストール

両方のインストーラーは次の環境変数を受け付けます：

| 変数 | 用途 |
|----------|---------|
| `GITHUB_TOKEN` | GitHub APIリクエストの認証 |
| `GH_TOKEN` | GitHubトークンの別の変数 |
| `OCTOMIND_INSTALL_DIR` | インストール先の上書き |
| `OCTOMIND_VERSION` | 特定のリリースバージョンをインストール |

パイプしたスクリプトに渡したフラグは、対応する環境変数より優先されます：

```bash
curl -fsSL https://octomind.run/install.sh | \
  bash -s -- --target aarch64-apple-darwin --install-dir "$HOME/.local/bin"
```

リリースを固定するには、`OCTOMIND_VERSION`に正確なリリースタグを設定して実行します：

```bash
curl -fsSL https://octomind.run/install.sh | bash -s -- --version "$OCTOMIND_VERSION"
```

`install.ps1`はフラグを受け付けません。実行前にPowerShellで変数を設定してください：

```powershell
$env:OCTOMIND_VERSION = "<tag>"
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

## シェル補完

対応するシェル向けの補完スクリプトを生成します：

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

Zshでは、`~/.zfunc`を`fpath`に追加し、シェルの設定で補完を初期化します：

```bash
fpath=(~/.zfunc $fpath)
autoload -Uz compinit && compinit
```

## インストールを確認する

```bash
octomind --version
octomind config --show
```

## トラブルシューティング

既定のインストール先をシェルが見つけられない場合は、現在のシェルのパスに追加します：

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

ブラウザのないマシンでは、承認URLを明示的に表示します。既存のログインを置き換えるには`--force`を使います：

```bash
octomind login --no-browser
octomind login --force --no-browser
```

## 関連項目

- [クイックスタート](02-quickstart.ja.md)
- [設定](03-configuration.ja.md)
- [AIプロバイダー](04-providers.ja.md)
