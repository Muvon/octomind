# よくある問題とトラブルシューティング

Octomindのインストール、認証、設定、MCPツール、セッションが期待どおりに動かないときに、このトラブルシューティングの確認を使います。このガイドは、サンドボックスの制限とACP/WebSocketの起動の問題も扱います。

## インストール

### バイナリが見つからない

```text
octomind: command not found
```

バイナリがPATHにあることを確認します：

```bash
command -v octomind
# If you installed the binary in ~/.local/bin:
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

### 権限がありません

`~/.local/bin`にダウンロードしたバイナリは実行可能にします：

```bash
chmod +x "$HOME/.local/bin/octomind"
```

### アーキテクチャが違う

プラットフォームに合うバイナリをダウンロードします。Linux/macOSでは、アーキテクチャを確認します：

```bash
uname -m
```

- `x86_64` / `amd64` — Intel/AMD
- `arm64` / `aarch64` — Apple Silicon / ARM

## APIキー

### 既定のOctoHubサインイン

同梱のメインと圧縮のモデルプロファイルは、どちらも既定で`octohub:auto`(Octomind hubのモデル)です。サインインします：

```bash
octomind login
```

ログインに成功すると、Octomind hubのキーをOctomindのユーザー範囲の`.env`に`OCTOHUB_API_KEY`として保存します。既存のサインインを置き換えるには`octomind login --force`を使います。ブラウザのないマシンでは、確認URLを表示します：

```bash
octomind login --force --no-browser
```

### キーが見つからない

プロバイダーの認証エラーでは、同梱の設定に挙げた変数を確認します：

| プロバイダー | 認証情報の変数 |
|---|---|
| OctoHub | `OCTOHUB_API_KEY`(`octomind login`が書く) |
| OpenRouter | `OPENROUTER_API_KEY` |
| OpenAI | `OPENAI_API_KEY` |
| Anthropic | `ANTHROPIC_API_KEY` |
| DeepSeek | `DEEPSEEK_API_KEY` |
| Google | `GOOGLE_APPLICATION_CREDENTIALS`(認証情報JSONのパス) |
| Amazon | `AWS_ACCESS_KEY_ID` |
| Cloudflare | `CLOUDFLARE_API_KEY` |

たとえば、プロバイダーが発行したキーを代入します：

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

プロバイダーごとの設定は[環境変数](../reference/04-environment-variables.ja.md)を参照してください。
読み込み順は、プロセスの環境 → `<data-root>/config/.env` → 起動ディレクトリの`.env`で、後の値が勝ちます。`OCTOMIND_CONFIG_PATH`はユーザー範囲の`.env`を移しません。新しくログインしても効かないように見える場合は、プロジェクトの`.env`が`OCTOHUB_API_KEY`を上書きしていないか確認してください。

現在の設定を確認します：

```bash
octomind config --show
```

### モデルの形式が無効

プロバイダーの接頭辞のないモデルを設定すると拒否されます。例：

```text
model must be in provider:model format
```

モデルを設定するときは、プロバイダー修飾の名前を使います：

```bash
octomind config --model octohub:auto
```

現在のTOMLプロファイルの形と継承のルールは[モデルプロファイルとプロバイダーの形式](02-migration-guide.ja.md#モデルプロファイルとプロバイダーの形式)を参照してください。

## 設定

### 設定の検証に失敗する

```bash
octomind config --validate
```

よくある原因は、必須項目の不足、不正なTOML、範囲外の値です。ファイルを[既定のテンプレート](../../config-templates/default.toml)と比べてください。検証の内容：

| 項目 | 受け付ける値 |
|---|---|
| 解決された各モデルプロファイルの`name` | プロバイダーファクトリが受け付ける名前 |
| `max_session_tokens_threshold` | 最大`2000000`。`0`は設定上限を無効化 |
| MCPサーバーの`timeout_seconds` | `1`〜`3600`秒 |
| webhookの`timeout` | `1`〜`3600`秒 |

### 設定が読み込まれない

読み込まれた設定を確認します：

```bash
octomind config --show
```

Linux/macOSの既定は`~/.local/share/octomind/config/config.toml`です。Windowsとデータルートの上書きは[パスとログ](#パスとログ)を参照してください。
`config --show`のパスの見出しは常にデータルートの既定を示すもので、独自の`OCTOMIND_CONFIG_PATH`を確認するものではありません。独自の指定を確認するには、下のように検証時にパスを明示してください。

Octomindは`config.toml`と同じディレクトリの他のすべての`*.toml`ファイルをマージします。まず`config.toml`、次に他のファイルをアルファベット順、その後`mcp-*.toml`の上書きをアルファベット順です。そのため、紛れ込んだ`.toml`のバックアップが読み込まれる設定を変えることがあります。ロールやサーバーなど同名の配列の項目は、項目ごとのマージではなく最後の項目に置き換わります。

設定ファイルのパスを上書きします(ディレクトリではなく`.toml`ファイルの完全なパス。その親ディレクトリで隣の`*.toml`ファイルをマージします)：

```bash
OCTOMIND_CONFIG_PATH="$HOME/.local/share/octomind/config/config.toml" octomind config --validate
```

古い設定は起動時の検証前にアップグレードします。バックアップ、手動のアップグレード、読み込み失敗時の復旧は[移行ガイド](02-migration-guide.ja.md)に従ってください。

## MCPツール

### ツールが見つからない

静的サーバーは`server_refs`か正確な`auto_bind`の一致で選びます。
対話CLIセッションは`schedule`と`monitor`も受け取ります。この暗黙の付与は`tap`を追加しません。
実行時のMCPツールと機能は、セッション中にツールを追加できます。同梱の設定は3つの組み込みサーバー(`core`、`orchestration`、`runtime`)を宣言します。`filesystem`は組み込みではなく外部の付随サーバーで、ロールの参照だけでは設定されません。解決されたツール設定を確認します：

```text
/mcp list
/mcp full
```

`octocode`がインストール済みなら、このサーバーと独自ロールを設定ディレクトリの隣の`reviewer.toml`に追加します：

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

独自ロールを開始します：

```bash
octomind run octocode-reviewer
```

または、サーバーのブロック内に`auto_bind = ["developer"]`を追加して、その正確なロール名に付けます。自動バインドされたサーバーは、ロールの許可一覧が空でない場合にサーバーのワイルドカードを受け取ります。

`server_refs`はロールから見える静的サーバーを制御します。空の`allowed_tools`の一覧は無制限です。空でない場合は、望む各ツールか一致するサーバーのワイルドカードも許可する必要があります。

### サーバーが応答しない

MCP層を確認します：

| コマンド | 用途 |
|---|---|
| `/mcp`か`/mcp info` | サーバーの概要 |
| `/mcp list` | ツール名 |
| `/mcp full` | ツールの詳細とスキーマ |
| `/mcp health` | サーバーのヘルス確認 |
| `/mcp dump` | 確認用のツール定義 |
| `/mcp validate` | ツールのパラメータースキーマの検証 |

```text
/mcp health
/mcp list
/mcp validate
```

起動やハンドシェイクのエラーには、セッションを再起動する前に[debugログ](#デバッグモード)を有効にします。

stdioサーバーでは、コマンドがPATHにあることを確認します(あなたのサーバーのバイナリに置き換えます)：

```bash
which octocode
```

### ツールの権限が拒否される

ロール設定の`allowed_tools`を確認します：

| パターン | 意味 |
|---|---|
| `"core:*"` | `core`の使えるすべてのツール |
| `"filesystem:view"` | 設定した`filesystem`サーバーの`view`だけ |
| `[]` | 選んだサーバーの許可一覧による絞り込みなし |

上の独自ロールの例で`octocode:*`を付与します。セッションに実際に届いたスキーマを確認するには：

```text
/mcp full
```

## Tapとエージェント

### エージェントが見つからない

tapエージェントはタグで指定します。`developer`はnamespace `developer`の基本エージェント、`acme:reviewer`はnamespace `acme`のバリアントです。タグが見つからない場合は、有効なtapを一覧し、エージェントのファイル`agents/<name>/default.toml`(バリアントは`agents/<namespace>/<variant>.toml`)があるか確認してください。`agents/`直下の`agents/<name>.toml`はエージェントではなく、エラーが必要なパスを示します。不明なバリアントは、そのnamespaceのエージェントを一覧します。

```bash
octomind tap            # list active taps (no URL = list mode)
```

組み込みの既定tap(`muvon/tap`)は常に最後のフォールバックとして存在しますが、タグの解決にはマニフェストと依存関係が必要です。自分が所有するリポジトリには、実際の所有者名とtap名を使ってください：

```bash
octomind tap myorg/my-agents     # clones github.com/myorg/octomind-my-agents
octomind untap myorg/my-agents   # remove a tap
```

### マニフェストのプレースホルダーの入力

tapエージェントを初めて実行すると、マニフェストが`{{INPUT:KEY}}`の値を尋ねることがあります。回答は`<data-root>/inputs.toml`に保存して再利用します。
マニフェスト内の`{{ENV:KEY}}`は環境を読みます。未設定なら尋ねて、回答を起動ディレクトリの`.env`に保存します。明示的に空の環境値は受け付けます。列挙された機能は尋ねません。配線が参照するキーが未設定か空の間、octomindはそれを飛ばし、エージェントはそのツールなしで動きます。キーを設定し、新しいセッションを始めて読み込んでください。`{{CWD}}`は実行時の作業ディレクトリです。

委任した実行が入力の不足を報告する場合は、そのロールを一度対話で実行してマニフェストの値を与えます：

```bash
octomind run developer
```

エラーが別のロール名を示す場合は、その正確なタグを使ってください。

## セッション

### セッションが再開できない

セッションは`<data-root>/sessions/`に保存します。対話セッションから確認します：

```text
/list
```

名前で再開します：

```bash
octomind run --resume my-session
```

名前を覚えていない場合は、現在の作業ディレクトリの直近のセッションを再開します：

```bash
octomind run --resume-recent
```

引数なしの`--resume`はターミナルでセッションの選択画面を開きます。パイプ実行にはセッション名が必要です。
明示的なロールタグがなければ、再開は保存されたロールを復元します：

```bash
octomind run --resume
```

### パイプ入力が失敗する

`run`は任意のロールやタグを受け取り、メッセージ引数は受け取りません。プロンプトをパイプします。`--format`は`plain`か`jsonl`を受け付けます：

```bash
printf '%s\n' 'Explain the project structure.' | octomind run --format plain
```

空のパイプは`No input provided via stdin`で失敗します。ターミナルのstdinでは、`--daemon`を併用しない限り`--format`にはパイプ入力が必要です。

### トークン使用量が多い

次で監視します：

```text
/info
```

`/done`はタスクの区切りで圧縮を強制します。同梱の`/run reduce`コマンドは代わりに、セッション履歴をACPロールの出力に置き換えます：

```text
/done
```

```text
/run reduce
```

テンプレートでは自動圧縮はすでに有効です。同梱の発火点に戻すには、既存の`[compression]`テーブル内の`[compression.model]`などの入れ子テーブルより前に、このキーを設定します：

```toml
[compression]
threshold = 120000
```

`0`は自動圧縮を無効にします。`/done`は引き続きその閾値とクールダウンの保護を飛ばします。自動の確認はAPI呼び出しとツール結果の境界で実行し、発火点に達してもすぐ圧縮されるとは限りません。詳しい動作は[圧縮](../usage/08-compression.ja.md)を参照してください。

### 実行中のセッションに送れない

`send`には保存されたセッションファイルだけでなく、稼働中のセッションが必要です。ターミナルから名前つきのデーモンを開始します：

```bash
octomind run --daemon --format jsonl -n my-daemon
```

次に、同じホストの別のターミナルで：

```bash
octomind send -n my-daemon "Summarize your current status."
```

`--daemon`だけでは、stdinがターミナルなら対話のままです。パイプのstdinでは`--format`は任意ですが、初期プロンプトは空にできません：

```bash
printf '%s\n' 'Wait for my next request.' | octomind run --daemon --format jsonl -n my-daemon
```

対話CLIセッションもメッセージの待ち受けを開始します。ソケットがないか接続に失敗する場合は、セッション名、プロセスが稼働中であること、両方のターミナルが同じ実行時ディレクトリを使うことを確認してください。
Unixのソケットは`$XDG_RUNTIME_DIR/octomind`(空でなければ)か`<system tmp>/octomind-<uid>`にあります。
長いセッション名はソケットパスの上限に収まるよう短縮してハッシュします。パスは組み立てず`send`を使ってください。
Windowsは`\\.\pipe\octomind-<name>`を使います。

## 通信方式

### ブラウザのWebSocket接続が403を返す

`Origin`ヘッダーのあるハンドシェイクは、許可originと完全一致する必要があります。そのヘッダーのないネイティブクライアントは対象外です。`http://localhost:3000`で提供するブラウザアプリの場合：

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin http://localhost:3000
```

originを追加するには`--allow-origin`を繰り返します。クライアントのプロトコルは[WebSocketサーバー](../integration/01-websocket-server.ja.md)を参照してください。

### ACPで対話プロンプトが出ない

ACPはstdioでクライアントプロトコルを提供します。代わりに`run`で対話CLIセッションを始めてください。ACPクライアントには、次の実行ファイルの呼び出しを設定します：

```bash
octomind acp
```

クライアントが初期化に失敗する場合は、起動前にdebugログを有効にして、下のACPログファイルを確認してください。プロトコルのメッセージは[ACPプロトコル](../integration/02-acp-protocol.ja.md)を参照してください。

## プラットフォームとサンドボックスのトラブルシューティング

サンドボックス(`--sandbox`かルートの`sandbox = true`)は`run`、`server`、`acp`に適用されます：

```bash
octomind run --sandbox
```

変更したいプロジェクトのディレクトリから実行してください。

| プラットフォーム | ファイルシステムの方針 |
|---|---|
| Linux (Landlock) | 読み取りは無制限。書き込みはcwd、実行ディレクトリ(注入ソケット、PIDファイル)、存在する場合は`~/.local/share`、`<config_dir>/octolib`、`~/.npm`、`/tmp`、`$TMPDIR`、`/dev/null`、`/dev/zero`、`/dev/full`、`/dev/tty`、`/dev/pts`に許可。 |
| macOS (Seatbelt) | 書き込み：cwd、`~/.local/share`、`<config_dir>/octolib`、実行ディレクトリ、`~/.npm`、`/dev`、`/tmp`、`/private/tmp`、`/private/var/folders`。 |
| Windows | サンドボックスの要求は警告を記録し、OSの書き込み制限なしで続行する。 |

macOSは`~/.ssh`、`~/.gnupg`、`~/.aws`、`~/.kube`、`~/.config/gcloud`、`~/.azure`、`~/.config/op`の読み取りも拒否します。Linuxでは、これらのパスは許可ディレクトリの外にある場合にだけ書き込み保護されます。ホームディレクトリから起動すると、そのディレクトリ全体への書き込みが許可されます。許可パス外の独自の`OCTOMIND_DATA_DIR`は、自動で書き込み許可を得ません。

### Linux：サンドボックスが動かない

Landlockにはカーネル5.13以上が必要です：

```bash
uname -r  # Check kernel version
```

古いカーネルでもOctomindは失敗しません。一部の制限だけで実行し、カーネルがLandlockを強制しない場合は制限なしで実行します。どちらになったかはinfoログでわかります。

### macOS：サンドボックスの権限

Seatbeltは特定の操作を妨げることがあります(上の認証情報ディレクトリの読み取りを含む)。設定したファイルのパスを確認し、書き込むプロジェクトの出力をcwdの下に移してください。
上のサンドボックスの呼び出しは、子のMCPプロセスにも同じ制限を再現します。

### Windows：パスの問題

既定のデータルートはWindowsのLocal AppDataから来て、取得できない場合は`%USERPROFILE%\AppData\Local\octomind`を使います。TOMLのパスのバックスラッシュはエスケープするか、リテラル文字列を使ってください。
たとえば、既存のstdio MCPサーバーのブロック内で：

```toml
command = 'C:\Tools\octocode.exe'
```

## デバッグモード

詳細なログを有効にします：

```text
/loglevel debug
```

起動の診断には、CLI、ACPクライアント、サーバーを再起動する前に、既存の設定のルート項目を設定します：

```toml
log_level = "debug"
```

### パスとログ

`<data-root>`はLinux/macOSでは`~/.local/share/octomind`、WindowsではLocal AppDataの`octomind`ディレクトリです。`OCTOMIND_DATA_DIR`はこのルートを上書きします。実行時のソケットはホストの実行時や一時ディレクトリに残ります。

| 状態 | 場所 |
|---|---|
| 設定 | `<data-root>/config/config.toml`。`OCTOMIND_CONFIG_PATH`は別のファイルとその隣のディレクトリを選ぶ |
| 共有の認証情報 | `<data-root>/config/.env` |
| セッション | `<data-root>/sessions/` |
| マニフェストの入力 | `<data-root>/inputs.toml` |
| CLIのログ | ターミナル出力 |
| WebSocketのログ | `<data-root>/logs/websocket-debug.log` |
| ACPのログ | `<data-root>/logs/acp-debug.log` |
| ACPのエラー | `<data-root>/logs/acp-errors.jsonl` |

データルートを分けるには、Octomindの起動前に設定します：

```bash
export OCTOMIND_DATA_DIR="$HOME/octomind-state"
octomind config --show
```

Linux/macOSでACPのログを読むには：

```bash
tail -n 100 "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/logs/acp-debug.log"
```

## 関連項目

- [環境変数](../reference/04-environment-variables.ja.md) — プロバイダーごとのAPIキーの全一覧
- [MCPツール](../usage/07-mcp-tools.ja.md) — MCPサーバーとツールの設定
- [ローカルツール](../usage/17-local-tools.ja.md) — `.agents/tools/`の実行可能なプロジェクトツール
- [圧縮](../usage/08-compression.ja.md) — 自動コンテキスト圧縮の仕組み
- [移行ガイド](02-migration-guide.ja.md) — アップグレード、バックアップ、復旧
