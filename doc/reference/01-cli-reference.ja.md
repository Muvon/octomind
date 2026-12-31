# CLIリファレンス：Octomindのコマンド、フラグ、オプション

シェルからセッションを起動し、Octomindを設定し、ワークフローを自動化します。このリファレンスは、隠しのものも含め、すべてのコマンド、フラグ、引数を扱います。

## 書式

```bash
octomind [COMMAND]
octomind COMMAND --help
```

ほとんどのオプションはサブコマンドの後に置きます。グローバルの`-c/--config`オプションはサブコマンドの前後どちらにも置けます。
特に断りがなければ、真偽値の切り替えの既定は`false`、任意の値は未設定、繰り返せるオプションは空の一覧です。

サブコマンドは任意です。引数なしの`octomind`は、設定した既定のタグで`octomind run`と同じ動作をします。

| コマンド | 用途 |
|---------|---------|
| `run` | 対話か非対話のAIセッションを開始(主要なコマンド)。 |
| `login` | OctomindのアカウントかChatGPTのサブスクリプションにサインイン。 |
| `configure` | プロバイダー、認証情報、メインと圧縮のモデルを対話で選ぶ。 |
| `server` | リモートセッション用のWebSocketサーバーを起動。[WebSocketサーバー](../integration/01-websocket-server.ja.md)を参照。 |
| `acp` | エディター連携用にstdioでAgent Client Protocolのエージェントとして実行。[ACPプロトコル](../integration/02-acp-protocol.ja.md)を参照。 |
| `config` | 設定の作成、検証、表示、アップグレード。[設定リファレンス](03-config-reference.ja.md)を参照。 |
| `tap` | レジストリのtap(エージェントの供給元)の追加、有効なtapの一覧、`tap init`での新規tapの雛形作成。 |
| `untap` | 追加したtapを削除。 |
| `vars` | プレースホルダー変数と解決した値を表示。 |
| `send` | 実行中の名前つきセッションにメッセージを注入。 |
| `workflow` | tapのワークフローを一覧するか、名前かローカルのTOMLファイルで実行。[ワークフロー](../usage/09-workflows.ja.md)を参照。 |
| `completion` | シェル補完スクリプトを生成。 |
| `complete` | 隠し：キャッシュした補完候補を表示。 |
| `help [COMMAND]...` | `help tap init`のような入れ子のコマンドを含む、Clap生成のヘルプ。 |

### グローバルの設定の上書き

`-c/--config KEY=VALUE`は、1回の呼び出しで既存の設定値を上書きします。`KEY`はドット区切りのパスで、オプションは繰り返せます。値は可能ならTOMLの値として、そうでなければ文字列として解析します。未知のキーと配列を通るパスはエラーです。配列の添字は使えません。上書きは設定ファイルに保存せず、`config`や`configure`のサブコマンドと併用できません。

```bash
octomind -c max_identical_rounds=0 run
octomind run -c max_identical_rounds=0 -c log_level=debug
```

グローバル設定ファイルは、macOSとLinuxでは`~/.local/share/octomind/config/config.toml`(Windowsは`%LOCALAPPDATA%\octomind\config\config.toml`)にあります。読み込みパスは`OCTOMIND_CONFIG_PATH`で上書きし、データディレクトリ全体は`OCTOMIND_DATA_DIR`で移せます。読み込みと保存でこれらのパスがどう使われるかは、[環境変数](04-environment-variables.ja.md)を参照してください。

### 設定の再読み込み(Unix)

Unixでは、実行中のプロセスがOctomind 0.80.2以降であることを確認してください。古いバージョンはSIGHUPで終了することがあります。
設定を保存した後、実行中の`octomind run`、`octomind acp`、`octomind server`に`kill -HUP <pid>`を使います。同じプロセスが継続し、実行中のターンは設定を保ちます。受け付けた変更は新しいセッションと次のターンに適用し、拒否した変更は最後に受け付けた設定を有効なまま残します。Windowsはこのシグナルに対応しません。再起動が必要な設定は[設定の再読み込み](../usage/03-configuration.ja.md#実行中のプロセスを再読み込みするunix)を参照してください。

### TAGの解決

`run`、`server`、`acp`は任意の`TAG`を受け取ります：

- **ロール名** — 設定の`[[roles]]`と照合します。tapエージェントと同名のロールはtapエージェントより優先します。
- **tapエージェント名**(例：`developer`) — インストール済みの[tap](../integration/04-tap-system.ja.md)で解決します。namespace `<name>`の基本エージェントはtapの`agents/<name>/default.toml`ファイルです。`acp`と`/role`コマンドも同じです。`tap`ツールの`role`パラメーターはtapエージェントにだけ届くので、設定のロールが優先することはありません。
- **バリアント** `<namespace>:<variant>`(例：`acme:reviewer`) — 非公開tapの`agents/<namespace>/<variant>.toml`ファイル。`<namespace>:default`は基本エージェント`<namespace>`です。どのtapにもないバリアントは、そのnamespaceのエージェントを列挙するエラーになります。バリアントは例外で、専門性はスキルです([スキルかバリアントか](../integration/04-tap-system.ja.md#スキルかバリアントか))。
- 省略 — 設定の`default`タグを使います。

モデル解決の優先順位は高い順に、明示的な実行時の上書き > ロールのプロファイル > tap名の対応 > 必須のメイン`[model]`です。

`--format`を受け付けるのは`run`と`workflow`だけです。どちらも`plain`か`jsonl`だけを受け付け、clapは他の値を拒否します。

## `octomind configure`

1つの画面に、最初にOctomind hub(推奨)、次に対応する全プロバイダー、次に「Skip for now」を並べます。入力で絞り込み、Enterで選び、EscはSkipと同じです。hubの設定は`octomind login`を再利用し、メインと圧縮の両方のモデルを`octohub:auto`にします。キーがすでにあるプロバイダーは先頭に並びます。直接のプロバイダーでは、キーと他の不足する必須変数を隠し入力で尋ね(空の入力は再度尋ねる)、次にモデルIDを入力する「other」の行がある絞り込み可能なモデル一覧を出します。OpenRouterとOllama Cloudの一覧は公開モデルカタログから取得し、失敗したらIDを入力します。メインモデルの後、`Use <model> for compression too? It shortens long conversations; a cheaper model often fits. [Y/n]`と尋ねます。Enterは両方に使い、`n`は圧縮モデルの選択画面を開きます。

```bash
octomind configure
```

選んだ設定ファイルで変わるのは`[model].name`と`[compression.model].name`だけで、コメントと他の設定は保ちます。新しい設定は埋め込みテンプレートを使います。認証情報はユーザースコープの`<data-dir>/config/.env`に(Unixでは所有者だけの権限で)入り、`config.toml`には入りません。
Skipは既存の設定を変えず、初回は既定のテンプレートを書きます。最後の要約は、各モデル、プロバイダー、キーの有無を示します。

作業を確認するプログラムBesydrは独自のモデルを2つ使い、既定は`octohub:auto`で、hubが必要です。自分のプロバイダーを選び、かつBesydrがインストールされている場合にだけ、設定はBesydrを説明し、`besydr config --check`の行を表示して`Set up Besydr's models now? [y/N]`と尋ねます。`y`で`besydr configure`を実行し、Enterで飛ばします。hubとSkipでは何も尋ねません。設定に有効な`besydr`プラグインがある場合、要約に`besydr`の行が加わります。モデル付きの`on`、理由付きの`off`、`not installed yet`、または確認が失敗したときの`unknown`です。
変えるには`octomind configure`を再実行するか、1セッションには`/model provider:model`を使うか、表示された設定のパスを編集します。

この画面は、初回の対話の`octomind`や`octomind run`の起動で、足りない設定を作る前にも出ます。stdinとstdoutの両方がターミナルで、`--format`も`--daemon`もない必要があります。他のコマンドと非対話の実行は、尋ねずに従来の既定設定の動作を保ちます。明示的な`configure`は両方のターミナルが必要です。自動化では`octomind config --model provider:model`を使って`config.toml`を編集してください。

## `octomind login`

Octomindのhubにサインインします。ブラウザでコードを確認すると、Octomindがhubキーを自分の`.env`ファイルに保存します。

| フラグ | 説明 |
|------|-------------|
| `--force` | このマシンにすでにアカウントのセッションがあっても、再度サインインする。 |
| `--no-browser` | 開こうとせず、確認URLを表示する。 |

```bash
octomind login
octomind login --force --no-browser
```

ChatGPTアカウントでサインインするには`octomind login chatgpt`を使います。`chatgpt:`接頭辞のモデルは、サインインしたアカウントのChatGPTプランを使います：

```bash
octomind login chatgpt
octomind run -m 'chatgpt:<model>'
```

再度サインインするには`--force`を、認可URLを開かず表示するには`--no-browser`を付けます。`chatgpt:`接頭辞は[プロバイダーのリファレンス](../usage/04-providers.ja.md#プロバイダー一覧)を参照してください。

## `octomind config [OPTIONS]`

設定の作成、検証、表示、アップグレードをします。フラグなしの場合は、設定がなければ既定の設定を作成し、あればコマンド自体は何も変更しません。

Octomindはサブコマンドを実行する前に設定を読み込むため、`--show`や`--validate`でも設定の作成や移行が起こることがあります。

**変更するフラグ**(変更を適用し、読み込んだ設定のパスに保存)：

| フラグ | 説明 |
|------|-------------|
| `--model MODEL` | ルートのモデルを設定(`provider:model`形式)。 |
| `--log-level <none\|info\|debug>` | ログレベルを設定(大文字小文字を区別しない)。他の値はエラー。 |
| `--mcp-providers <a,b,c>` | MCPサーバーの一覧を**置き換える**。設定済みの全サーバーを消し、指定した各々を`builtin`サーバー(タイムアウト30秒)として追加する。 |
| `--mcp-server <name,key=value,...>` | MCPサーバーを1つ追加か更新する。下の[`--mcp-server`の形式の詳細](01-cli-reference.ja.md)を参照。 |
| `--system TEXT` | 古いルートの`system`項目を書くかリセットする。現在のセッションのプロンプトは`[[roles]].system`から来るので、ロールを編集するほうがよい。 |
| `--markdown-enable BOOL` | markdown描画を有効か無効にする。 |
| `--markdown-theme THEME` | markdownのテーマを設定する(`--list-themes`のテーマのいずれか)。 |

**確認と保守のフラグ：**

| フラグ | 説明 |
|------|-------------|
| `--show` | 選んだ要約(モデル、ログ、描画、ロール、認証情報、MCP)を表示。TOML全体の出力ではない。 |
| `--validate` | 変更せず設定を検証する。 |
| `--list-themes` | 使えるmarkdownのテーマを一覧。 |
| `--upgrade` | 移行が必要な場合に標準の設定ファイルをアップグレードして書き直す。 |

**`--api-key`の注記：** パーサーは`--api-key provider:key`引数を受け付けますが、変更の経路は実行時に拒否します。APIキーはセキュリティ上、設定ファイルに保存できません。代わりにプロバイダーの環境変数を設定してください。認証情報の変数の一覧と例は[環境変数](04-environment-variables.ja.md)にあります。

`--list-themes`、`--show`、`--validate`、`--upgrade`は単独で実行します。互いや変更フラグ(`--api-key`を含む)との併用は使い方のエラーとして拒否します。値のオプションは値を1つ取ります。`--markdown-enable`は`true`か`false`が必要で、`--system default`は古いプロンプトを消します。

```bash
octomind config --model octohub:auto --log-level debug
octomind config --markdown-enable true --markdown-theme dark
octomind config --system default
octomind config --mcp-providers core,runtime,orchestration
octomind config --upgrade
```

`--api-key PROVIDER:KEY`は短いフラグがなく、文字列を1つ取ります。代わりに環境の認証情報を使ってください。

### `--mcp-server`の形式

`--mcp-server name,key=value,...` — カンマ区切りの最初のトークンがサーバー名で、残りは`key=value`の組です：

| キー | 意味 |
|-----|---------|
| `type` | `http`、`stdio`、`builtin`(既定`http`)。 |
| `url` | エンドポイントURL。`http`では**必須**。 |
| `command` | 起動する実行ファイル。`stdio`では**必須**。 |
| `args` | `stdio`コマンドの空白区切りの引数。 |
| `timeout` / `timeout_seconds` | 操作ごとのタイムアウト秒(既定`30`)。ツール呼び出しの進捗がアイドルの締め切りをリセットし、ユーザーがMCPのelicitationに回答する間は保たれる。 |

名前は空にできず、すべてのオプションに`=`が必要です。キーと値は最初の`=`だけで分けるため、`url=http://localhost:9000/mcp?mode=read`や`args=--mode=read`の値はそのままです。不正な入力は報告し、何も保存しません。

```bash
# HTTP server
octomind config --mcp-server "search,url=http://localhost:9000,timeout=60"

# stdio server
octomind config --mcp-server "files,type=stdio,command=octofs"
```

**例：**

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

対話か非対話のAIセッションを開始します。

| フラグ | 短縮 | 説明 |
|------|-------|-------------|
| `TAG` | | ロール名かtapエージェントのタグ(例：`developer`、非公開tapのバリアントは`acme:reviewer`)。省くと設定の`default`(`assistant`)。 |
| `--name NAME` | `-n` | 名前つきセッションを作成し、すでにあれば再開する。 |
| `--resume [SESSION]` | `-r` | 名前で再開。対話TTYでは引数なしの`--resume`が直近セッションの選択画面を開く |
| `--resume-recent` | | 現在のディレクトリの直近のセッションを再開 |
| `--format FORMAT` | | 出力モード：`plain`か`jsonl`だけ。他の値は拒否。既定は未設定で`plain`に解決。 |
| `--model MODEL` | `-m` | モデルを上書き(`provider:model`形式) |
| `--readonly` | | 読み取り専用セッションを開始。MCPの`readOnlyHint`注釈がtrueのツールだけが提供され実行できる。hintのないツールは変更可能と扱い、シェル実行は`readOnlyHint: false`を宣言するのでシェルはない。委任できず、`/run`と`/workflow`は拒否。モードはセッション全体で続き、フラグの有無に関係なく再開で復元する。書き込み可能なセッションを`--readonly`で再開すると、それ以降は読み取り専用。コードモードではツールカタログは読み取り専用ツールだけ。モデルが呼べるツールを制限するもので、自分で設定したスクリプト(スキルの`validate`スクリプト、ガードレールのスクリプト、フック)は実行される。 |
| `--daemon` | | 注入メッセージのためにセッションを生かす。画面なしで使うには`--format jsonl`と併用する。TTYでは対話も可能。 |
| `--sandbox` | | ファイルシステムの書き込みを作業ディレクトリに制限。[サンドボックス](#サンドボックス)を参照。 |
| `--hook NAME` | | 名前でwebhookフックを有効化(`[[hooks]]`設定で定義)。繰り返し可。[デーモンとフック](../integration/03-daemon-and-hooks.ja.md)を参照。 |
| `--schema PATH` | | JSON Schemaの**オブジェクト**ファイルのパス。モデルの出力をそれに合わせる(構造化出力)。解決したモデルが構造化出力に対応していないと、実行はすぐ失敗する。下の注記を参照。 |

**対話性と`--format`：** `--format`は既定で未設定です。省略してstdinがTTYなら、セッションは**対話**で実行します。`--format`(`plain`か`jsonl`)を指定する**か**、stdinがパイプなら、**非対話**でstdinから入力を読みます。内部では未設定の形式は`plain`になります。

`run`にメッセージ引数はなく、位置引数は`TAG`だけです。`--format`を指定した非デーモンの実行は、空でないパイプのstdinが必要で、TTYはエラーになります。明示的なタグなしの再開は保存されたロールを復元します。

**デーモンモード：** `--daemon`はターンの後もセッションを生かします。画面なしのイベントストリームには`--format jsonl`と併用します。`--format`なしでTTYに接続すると、空の初期入力で起動し、ターミナルは対話のままです。追加のメッセージは[`octomind send --name <name>`](#octomind-send)で注入します。

**構造化出力(`--schema`)：** JSON Schemaの**オブジェクト**ファイルのパスを渡してモデルの出力を制約します。スキーマは、複数ターン、再開、デーモンモードを通じてセッションの寿命の間すべてのアシスタントの返答に適用し、ツール呼び出しは下で通常どおり流れます。解決したモデルが構造化出力の非対応を報告すると、プロバイダーへのリクエストの前に実行が失敗します。スキーマは実行時だけの上書きで保存しないので、再開時は再度渡してください。`--format jsonl`との併用が特に便利です。すぐ使える例は[`config-templates/todos.schema.json`](../../config-templates/todos.schema.json)にあります。

**例：**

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

リモートのAIセッション用のWebSocketサーバーを起動します。

| フラグ | 短縮 | 説明 |
|------|-------|-------------|
| `TAG` | | ロール名かtapエージェント名 |
| `--host HOST` | | バインドアドレス(既定`127.0.0.1`) |
| `--port PORT` | `-p` | ポート(既定`8080`) |
| `--sandbox` | | ファイルシステムの書き込みを作業ディレクトリに制限。[サンドボックス](#サンドボックス)を参照。 |
| `--allow-origin ORIGIN` | | ブラウザの`Origin`ヘッダーを許可。繰り返し可。列挙しないoriginは拒否し、`Origin`のないネイティブクライアントには不要。 |

**例：**

```bash
octomind server
octomind server --host 0.0.0.0 --port 9090
octomind server developer --sandbox
octomind server --allow-origin http://localhost:3000
```

## `octomind acp [TAG]`

stdioでAgent Client Protocolのエージェントとして実行します(エディター連携用)。

| フラグ | 短縮 | 説明 |
|------|-------|-------------|
| `TAG` | | ロール名かtapエージェント名 |
| `--readonly` | | `octomind run --readonly`と同じ。MCPの`readOnlyHint`注釈がtrueのツールだけが提供され実行でき、セッションは委任できない。 |
| `--name NAME` | `-n` | セッション名(クライアントがセッションを作るときに使う) |
| `--resume SESSION` | `-r` | 名前で特定のセッションを再開 |
| `--resume-recent` | | 直近のセッションを再開 |
| `--model MODEL` | `-m` | モデルを上書き(`provider:model`形式) |
| `--effort LEVEL` | | 推論の強さを上書き：`none`、`low`、`medium`、`high`、`xhigh`、`max`。指定しないとロールの設定レベルを使う。フラグなしで再開したセッションは開始時のレベルを保つ。 |
| `--sandbox` | | ファイルシステムの書き込みを作業ディレクトリに制限。[サンドボックス](#サンドボックス)を参照。 |

**例：**

```bash
octomind acp
octomind acp developer --sandbox
octomind acp -m openai:gpt-5.6-luna
```

## `octomind tap [TAP] [PATH]`

レジストリのtap(Homebrew式のエージェント供給元)を追加か一覧します。`myorg/my-tap`と下のローカルパスは自分のtapに置き換えてください。`myorg/my-tap`はリポジトリ`myorg/octomind-my-tap`に解決されます。

| 引数 | 説明 |
|----------|-------------|
| `TAP` | tapの識別子(`user/repo`形式)。省くと全tapを一覧。 |
| `PATH` | 任意のローカルパス。指定すると、GitHubからのcloneではなくシンボリックリンクする。 |

**例：**

```bash
# List all taps
octomind tap

# Add tap from GitHub
octomind tap myorg/my-tap

# Add local tap (symlink)
octomind tap myorg/my-tap /path/to/local/tap
```

## `octomind tap init <TAP>`

既定tapの雛形([muvon/octomind-tap](https://github.com/muvon/octomind-tap)の`scaffolds/tap/`)から新しいtapのリポジトリを作ります。テンプレートを描画して検証し、`git init`を実行して、ディレクトリをローカルtapとして登録します。最初のエージェントはすぐ実行できます。

| 引数 | 説明 |
|----------|-------------|
| `TAP` | 新しいtapの識別子(`user/repo`形式)。 |
| `--agent NAME` | 最初のエージェント名：小文字の英字、数字、ハイフン、`:`は不可。`agents/<name>/default.toml`に書く。既定はリポジトリ名。 |
| `--dir DIR` | 出力先ディレクトリ。既定は`./octomind-<repo>`。 |

**例：**

```bash
# Scaffold ./octomind-team, validate, git init, register as local tap
octomind tap init acme/team --agent team

# Then run the starter agent (team)
octomind run team

# Custom starter agent and destination
octomind tap init acme/team --agent legal --dir ~/work/acme-tap
```

出力先は存在しないか空のディレクトリである必要があります。雛形のトークンが未解決のまま残るか、インストールした雛形が宣言する検証コマンドが失敗すると、描画は失敗します。

## `octomind untap <TAP>`

追加したtapを削除します。`TAP`は必須で、`octomind tap`が一覧する識別子を使います。

```bash
octomind untap myorg/my-tap
```

## `octomind vars`

すべてのプレースホルダー変数と現在の値を表示します。

| フラグ | 短縮 | 説明 |
|------|-------|-------------|
| `--preview` | `-p` | 各プレースホルダー値の短いプレビュー(最大3行)を表示 |
| `--expand` | `-e` | プレースホルダーの展開値の全体を表示 |

フラグがなければ`vars`は**一覧**モード(名前と説明)で動きます。`--preview`と`--expand`は併用できません。

```bash
octomind vars
octomind vars --preview
octomind vars --expand
```

`octomind vars`が報告するプレースホルダーの集合を表示します：`{{DATE}}`、`{{SHELL}}`、`{{OS}}`、`{{BINARIES}}`、`{{CWD}}`、`{{HOME}}`、`{{SYSTEM}}`(システム情報全体)、`{{CONTEXT}}`(README + git status + git tree)、`{{GIT_STATUS}}`、`{{GIT_TREE}}`、`{{README}}`。(`{{ROLE}}`はロールのプロンプトで置換しますが、`vars`が列挙する値には**含まれません**。)

## `octomind send`

実行中の名前つきセッションにメッセージを注入します。

注入の待ち受けを開始した実行中の任意のセッションに使えます(通常は`--daemon`で起動したものですが、それだけではありません)。メッセージはOSごとの経路でセッションに届きます：

- **Unix：** `<run_dir>/<stem>.sock`のUnixドメインソケット(長い名前は短縮して8桁のSHA-256接頭辞を付ける)(実行ディレクトリは`$XDG_RUNTIME_DIR/octomind/`、変数が未設定なら`<system tmp>/octomind-<uid>/`)。
- **Windows：** 名前つきパイプ`\\.\pipe\octomind-<name>`。

セッションは配信成功で`ok`を返し、他の返答はエラーとして報告します。

| フラグ | 短縮 | 説明 |
|------|-------|-------------|
| `--name NAME` | `-n` | 送り先の実行中セッション名(必須) |
| `MESSAGE` | | メッセージ文。省くとstdinから読む。 |

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Check build status"
```

## `octomind workflow [NAME|FILE]`

TOMLファイルで定義した多段階のワークフローを実行します。

| フラグ | 短縮 | 説明 |
|------|-------|-------------|
| `NAME|FILE` | | tapのワークフロー名かローカルTOMLのパス。省くと使えるtapのワークフローを一覧。 |
| `--dry-run` | | ステップを実行せず、実行計画を検証して表示 |
| `--format <FORMAT>` | | `plain`か`jsonl`だけ。他の値は拒否。`jsonl`はステップごとに`assistant`イベント1つと最後の集計`cost`イベントをstdoutに流す |

ワークフローの実行はstdinから入力を読みます。一覧と`--dry-run`は読みません。公開tapのワークフローは公開tapのロールだけを参照できます。ローカルファイルはこの制限を受けません。ステップごとのアシスタントの応答、進捗、費用、トークン統計は**stderr**に書きます。対象を実行する場合、**stdout**に出力があるのは`--dry-run`(実行計画)か`jsonl`だけです。対象なしの一覧もstdoutに表示します。`--format jsonl`ではstdoutに、**各ステップの完了時に**`{"type":"assistant","content":...,"step":"<name>","session_id":""}`の行を1つ(最後のものが最終結果)、続けて集計のトークンと費用の`{"type":"cost",...}`の行を1つ流します。これは`octomind run --format jsonl`が出すのと同じイベントの形で、発生元のステップを示す追加の`step`項目があります(`run`の出力では省略)。ワークフローには再開できる単一のセッションがないので`session_id`は空です。[ワークフロー](../usage/09-workflows.ja.md)を参照してください。

作業ディレクトリに、この実行可能な1ステップの定義で`myflow.toml`を作ります：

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

シェル補完スクリプトを生成します。

| 引数 | 説明 |
|----------|-------------|
| `SHELL` | 対象シェル：`bash`、`zsh`、`fish`、`powershell`、`elvish` |

| シェル | コマンド |
|-------|---------|
| Bash | `octomind completion bash > ~/.local/share/bash-completion/completions/octomind` |
| Zsh | `octomind completion zsh > ~/.zfunc/_octomind` |
| Fish | `octomind completion fish > ~/.config/fish/completions/octomind.fish` |
| PowerShell | `octomind completion powershell > octomind.ps1` |
| Elvish | `octomind completion elvish > octomind.elv` |

出力をリダイレクトする前に出力先のディレクトリを作ってください。Zshの場合：

```bash
mkdir -p ~/.zfunc
octomind completion zsh > ~/.zfunc/_octomind
```

シェル設定の`compinit`より前で、`~/.zfunc`をZshの`fpath`に追加します。

`octomind run <TAB>`でのエージェントタグとロール名、`octomind workflow <TAB>`でのtapワークフロー、`octomind untap <TAB>`でのインストール済みtapを補完するのは、**bash**、**zsh**、**fish**、**PowerShell**のスクリプトです。名前は隠しコマンド`complete`から取得します。Elvishのスクリプトは、これらの名前を補完しません。

## 隠しの内部コマンド

通常のヘルプには出ませんが、呼び出すことはできます。Octomindやシェルが代わりに実行します。`complete`はキャッシュしたtapのデータを読み、未知のサブコマンドは何も出力しません。

| コマンド / 引数 | 必須 / 既定 | 意味 |
|---|---|---|
| `complete SUBCOMMAND` | 必須 | `run`はエージェントのタグと設定済みロールを一覧し、`workflow`は公開ワークフローを一覧し、`untap`はインストール済みのtapを一覧する。 |
| `compact --fold PATH --session-file PATH` | 両方必須 | ワンショットの`run`が終了時に起動し、保留中の圧縮をバックグラウンドで終える。 |
| `engine-tools` | 引数なし。`server`を含むビルドのみ | 外部エンジンが、自分のセッションのツールを使うために起動する。 |
| `acp --copy` | オフ | 自分のコピーを起動するセッションが設定する。コピーはさらにコピーを起動できない。 |
| `acp --bound-tap` | オフ。`TAG`と`--name`が必要 | tap実行が、その実行に固定したマニフェストをそのまま読み込むために設定する。 |

```bash
octomind complete run
octomind complete workflow
```

## サンドボックス

有効にすると、サンドボックスはLinuxではLandlock、macOSではSeatbeltで書き込みを制限し、各バックエンドが定める状態と一時の例外は残します。設定の`sandbox`設定**か**`--sandbox`フラグの**どちらか**が設定されると有効で、`run`、`server`、`acp`にだけ適用します。他のサブコマンドは両方を無視します。他のプラットフォームはサンドボックス未対応を記録します。

```bash
octomind run developer --sandbox
```

## 終了コード

| コード | 意味 |
|------|---------|
| `0` | 成功。 |
| `1` | コマンドが失敗し、エラーをstderrに表示。非デーモンの`run`はプロバイダー呼び出しの失敗でも`1`で終了。 |
| `2` | 不正なコマンドライン引数(何かを実行する前に引数パーサーが報告)。 |
| `75` | 非対話の`run`が利用額の閾値(`max_request_spending_threshold`か`max_session_spending_threshold`)で停止した。stderrは`Stopped: request spending threshold reached`か`Stopped: session spending threshold reached`で終わる。セッションは保存されるので、実行を再開できる(`EX_TEMPFAIL`)。 |
| `130` | `run`セッションが強制停止された(2回目のCtrl+C、UnixのSIGTERM)。最初のCtrl+Cは現在の操作をキャンセルするだけ。`server`も、2回目の停止要求でシャットダウンが途中で打ち切られると`130`で終了する。 |

対話TTYでは、セッションの利用額の閾値はプロセスを`75`で止めず、`Do you want to continue? (y/N)`と尋ねます。

## よくある質問

- **`--format`で起動が拒否されるのはなぜですか。** 空でないプロンプトをパイプしてください。デーモンモードでも、空のリダイレクトstdinは失敗します。
- **スクリプトで引数なしの`--resume`が失敗するのはなぜですか。** セッション名を指定してください。選択画面は対話TTYが必要です。
- **`send`が失敗するのはなぜですか。** 受け取るセッションが、注入の待ち受けを有効にして稼働中である必要があります。保存されたセッションだけではメッセージを受け取れません。
- **フックが失敗するのはなぜですか。** `--hook`の名前は`[[hooks]]`に存在する必要があります。完全なフック設定は[デーモンとフック](../integration/03-daemon-and-hooks.ja.md)を参照してください。

## ヘルプとバージョン

| フラグ | 短縮 | 説明 |
|------|-------|-------------|
| `--help` | `-h` | ルートかサブコマンドのヘルプ。 |
| `--version` | `-V` | ルートのバージョンフラグ。サブコマンドは継承しない。 |

```bash
octomind --version
octomind help tap init
octomind run --help
```

## ソースの対応

CLIの登録：[main.rs](../../src/main.rs)。引数の構造体と動作：[run.rs](../../src/commands/run.rs)、
[config.rs](../../src/commands/config.rs)、[server.rs](../../src/commands/server.rs)、
[acp.rs](../../src/commands/acp.rs)、[tap.rs](../../src/commands/tap.rs)、[untap.rs](../../src/commands/untap.rs)、
[login.rs](../../src/commands/login.rs)、[send.rs](../../src/commands/send.rs)、
[vars.rs](../../src/commands/vars.rs)、
[workflow.rs](../../src/commands/workflow.rs)、[complete.rs](../../src/commands/complete.rs)。ワークフローファイルのスキーマ：[schema.rs](../../src/workflow/schema.rs)。
状態のパス：[directories.rs](../../src/directories.rs)。

## 関連項目

- [セッションコマンド](02-session-commands.ja.md)
- [設定リファレンス](03-config-reference.ja.md)
- [環境変数](04-environment-variables.ja.md)
- [ワークフロー](../usage/09-workflows.ja.md)
