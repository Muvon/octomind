# 設定：TOMLのモデル、ロール、MCP設定

ファイルの場所、マージの順序、上書きを含め、Octomindのモデル、ロール、ツール、実行時の上限をTOMLで設定します。このガイドは、自分のTOML設定を保守するユーザー向けです。

## 設定を作成して確認する

TOMLの設定がなければ、Octomindは既定の設定を自動で作ります。明示的に作成や確認もできます：

```bash
octomind config             # create config.toml when absent
octomind config --show      # display key effective settings
octomind config --validate  # validate the merged configuration
octomind config --upgrade   # run the current migration explicitly
octomind configure          # interactive provider, credentials, and model setup
```

設定がない状態で`octomind`か`octomind run`を初めて対話起動すると、テンプレートを書き出す前に、Octomind hub、自分のプロバイダー、スキップを選べます。`octomind configure`はメインと圧縮のモデル名だけを編集し、コメントと他の設定は保ちます。認証情報はユーザーの`.env`に別に保存します。自分のプロバイダーを選び、Besydr(作業を確認するプログラム)がインストールされている場合は、Besydrのモデルの設定も提案します。

既定のテンプレートは`config-templates/default.toml`からバイナリに組み込まれます。古い設定は読み込み時に自動でアップグレードします。移行は、置き換える前に元の隣にバージョン付きのバックアップを書きます。

## ファイルの場所

| プラットフォーム | データディレクトリ | メインの設定ファイル |
|----------|----------------|------------------|
| macOS | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Linux | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Windows | `%LOCALAPPDATA%/octomind/` | `%LOCALAPPDATA%/octomind/config/config.toml` |

データディレクトリには、保存したセッション、ログ、キャッシュ、tapも入ります。2つの環境変数で設定と状態の場所を移せます：

| 変数 | 効果 |
|----------|--------|
| `OCTOMIND_DATA_DIR` | 設定やその他の永続状態のためのプラットフォームのデータディレクトリを置き換える |
| `OCTOMIND_CONFIG_PATH` | 特定のメイン設定ファイルを選び、その親が複数ファイルをマージするディレクトリになる |

別の永続設定にするには、Octomindを起動する前にデータディレクトリを設定します：

```bash
OCTOMIND_DATA_DIR="$HOME/.local/share/octomind-demo" octomind config --show
```

既存の別の設定を読み込むには、絶対パスを使います。隣のすべてのTOMLファイルも読み込みます：

```bash
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

`OCTOMIND_CONFIG_PATH`は認証情報の場所を移しません。ユーザーの`.env`は`<data-dir>/config/`に残ります。ホスト内のソケットとPIDファイルは、`OCTOMIND_DATA_DIR`ではなくシステムの実行時・一時ディレクトリを使います。

独自の設定パスでも、`config --show`の出力は標準の設定パスを表示し、`config --upgrade`は標準のパスを対象にします。通常の読み込みは、選んだ独自ファイルを自動で移行します。

## 中心の設定

同梱のルート設定は次で始まります。TOMLのテーブル見出しより前にある、これらの既存のキーを編集してください。`[model]`の下に追加しないでください。`version`は移行の仕組みに任せます。

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"

mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false

enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
auto_capabilities = true
```

`default`の値は、`octomind run`にタグがないときに使うタグです。`assistant`は組み込みの`muvon/tap`のグローバルなアシスタントエージェントです。tapエージェントと同名の`[[roles]]`のローカルロールは、そちらより優先されます。

テーマを一覧して選ぶには：

```bash
octomind config --list-themes
octomind config --markdown-theme dark
```

すべてのルート項目と検証ルールは[設定リファレンス](../reference/03-config-reference.ja.md)を参照してください。

## モデルのプロファイルと用途

Octomind自身がモデルを呼び出すのは、次の2つの用途です：

| 用途 | 設定 | 使われる場面 |
|---------|---------------|----------|
| `main` | `[model]` | 現在のセッションの会話とキャッシュのkeepalive |
| `compression` | `[compression.model]` | 会話の圧縮の判断と要約 |

`[model]`はすべての項目を設定し、他のプロファイルはこれを出発点にします：

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

`[compression.model]`と`[roles.model]`は同じ項目を部分的な上書きとして受け付け、省略した値は`[model]`から継承します。同梱のテンプレートは圧縮に`octohub:auto`という完全な独自プロファイルを与えます。Besydrのようなプラグインは、ここではなく自身の設定でモデルを選びます。Besydrの2つのモデルは既定で`octohub:auto`で、hubへのログインが必要です。自分のプロバイダーを選ぶと、`octomind configure`がその設定を提案します。

モデル名は`provider:model`の形式にします。対話CLIでのモデル名の優先順位は次のとおりです：

```text
runtime override > active role profile > tap model mapping > main [model]
```

たとえば、プロバイダーの認証情報を設定した後：

```bash
octomind run -m 'openai:gpt-5.6-sol'
```

これはセッションのモデル名を変えます。圧縮は独自のモデルプロファイルを保つので、Octomind hubから移る場合はそちらも設定してください。[AIプロバイダー](04-providers.ja.md#自分のキーを使う)を参照してください。

## ロールとタグ

名前はローカルの`[[roles]]`項目を選び、なければその名前のtapエージェントを選びます。tapエージェントのタグは、namespaceの基本エージェントなら`<namespace>`(`developer`)、非公開tapのバリアントなら`<namespace>:<variant>`(`acme:reviewer`)です。`<namespace>:default`は基本エージェントです。完全な例、プロファイルの継承、ツール権限は[ロール](06-roles.ja.md)を参照してください。

## MCPサーバー

既定のレジストリは3つの組み込みMCPサーバーを宣言します：

| サーバー | ツールグループ |
|--------|------------|
| `core` | 圧縮のattentionかそのガバナンスが有効な場合の`recall` |
| `orchestration` | tap、schedule、monitorのツール |
| `runtime` | MCP、スキル、機能の管理 |

外部サーバーは`http`か`stdio`を使います。stdioでは、`PROJECT_MCP_COMMAND`にインストール済みのMCPサーバー実行ファイルの絶対パスを設定します。この例は引数なしでstdioのMCPを話すことを想定します。必要な引数があれば`args`に追加します。Octomindを起動するシェルでパスをexportします(ユーザー指定のパスに置き換え)：

```bash
export PROJECT_MCP_COMMAND="/path/to/installed/mcp-server"
```

この定義を設定ディレクトリの`mcp-project.toml`に保存します：

```toml
[[mcp.servers]]
name = "project_tools"
type = "stdio"
command = "{{ENV:PROJECT_MCP_COMMAND}}"
args = []
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

次に対応するロールで起動してサーバーを確認します：

```bash
octomind run developer
```

```text
/mcp
```

`auto_bind`は正確なロール名に一致します。新しく追加する参照では、ロールの許可リストが空でなければ`project_tools:*`の付与も追加します。登録だけではサーバーは有効になりません。`auto_bind`かロールの`server_refs`を使ってください。HTTPヘッダーの値は`{{ENV:KEY}}`に対応します。明示的な`Authorization`ヘッダーがなければ、HTTPクライアントはMCPの認可検出を使えます。HTTPの設定は[MCPツール](07-mcp-tools.ja.md)と[設定リファレンス](../reference/03-config-reference.ja.md#mcp)を参照してください。

## 複数ファイルの設定

Octomindは選んだ設定ディレクトリのすべての`*.toml`ファイルをマージします：

1. 最初に`config.toml`を読み込みます。
2. 他の通常のTOMLファイルをアルファベット順に読み込みます。
3. `mcp-*.toml`という名前のファイルは最後に読み込みます。`mcp.toml`は通常のファイルです。
4. テーブルは再帰的にマージし、後のスカラー値が前の値を置き換えます。
5. テーブルの配列は連結し、同じ`name`の項目は最後のものを残して重複排除します。
6. その他の配列は後の値に置き換えます。

これにより、`mcp-project.toml`のようなファイルは、先に宣言された同名サーバーの明示的な上書きになります。同名の配列項目は最後のものが項目全体を置き換えるので、必須のサーバーやロールの項目はすべて繰り返してください。`OCTOMIND_CONFIG_PATH`を設定しても、最優先になるのは文字どおりのファイル名`config.toml`だけです。

たとえば、この部分的な上書きを`config.toml`の隣の`settings.toml`に置き、マージ結果を検証します：

```toml
log_level = "debug"

[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## 実行中のプロセスを再読み込みする(Unix)

SIGHUPを送る前に、実行中のプロセスがOctomind 0.80.2以降であることを確認してください。それより古いバージョンはSIGHUPで終了することがあります。実行中のバージョンを確認できない場合は、シグナルを送らないでください。

設定ファイルを保存した後、OctomindのプロセスにSIGHUPを送ります：

```bash
kill -HUP <pid>
```

SIGHUPを受けると、対話とデーモンの`octomind run`、`octomind acp`、`octomind server`は、元の`-c`上書きを付けて、通常のマージ順で元の設定ディレクトリを読み直します。再読み込みはファイルの作成や移行、`.env`の再読み込みを行いません。
プロセスが再読み込みを拒否した場合は、理由をstderrかサービスのログに報告し、最後に受け付けた設定を有効に保ちます。ファイルを直してもう一度シグナルを送ります。
変更した既定と設定済みロールのモデル、新規または変更した`[taps]`のモデル上書き、新規または変更した明示的な圧縮モデル(`[compression.model]`の`name`)は、新しいセッションと同じローカルの認証情報の確認を通る必要があります。tapや明示的な圧縮モデルの上書きを削除すると、フォールバック先のモデルが起動時に読み込んだエージェント定義に依存することがあるため、再起動が必要です。
変更のない選択は公開時に再確認せず、プロバイダーにも接続しません。設定ファイルを分割している場合は、すべて書き終えてからシグナルを送ってください。

同じプロセスが動き続け、既存のセッションとWebSocketの接続は開いたままです。新しいセッションと次のリクエストやinboxのターンは、モデルの既定、リクエストの上限、設定したコマンドなど受け付けた変更を使います。実行中のターンは設定を保ちます。

既存のセッションは、シグナルの到着時ではなく、再読み込みを適用する時に通知します。CLIはstderrに書き、JSONLとWebSocketは`status`フレームを送り、ACPはエージェントのthoughtの更新を送ります。通知は、変わった場合は新しいモデル名、切り替えられなかった場合は保ったモデルと理由を示します。CLIでは、色が有効ならその警告が黄色で強調されます。

既存の会話記録は最初のsystemとwelcomeのメッセージを保ちます。明示的なセッションのモデル選択(`--model`と`/model`を含む)と、ディスクから復元したモデルは保たれ、WebSocketの`/loglevel`の上書き(ロール切り替え後を含む)と、WebSocketとACPの構造化出力モードも保たれます。新しいプロファイルが既存セッションのJSONスキーマを強制できない、または置き換えモデルがプロバイダーの認証情報の検証に失敗する場合、そのセッションは他の再読み込み可能な設定を取り入れつつ、以前のモデルとリクエスト設定を保ちます。後の互換な再読み込みでプロファイルを更新できます。`commands_v1`を使うWebSocketクライアントは、シグナル到着時ではなく次のセッションのバインドで更新されたコマンドメニューを受け取ります。

ロールの所属や既定のロール、MCPサーバーの項目(URL、コマンド、ツール、タイムアウトを含む)、ロールやグローバルのツール権限、コードモード、機能の対応や自動付与、ツールに影響するattentionやガバナンスのスイッチを変えるには再起動します。サンドボックス、プラグイン定義、テレメトリー、組み込みtapの取得元、WebSocketの待ち受けアドレス、許可するorigin、接続トークンは起動時の設定です。`skills.auto_activation`、webhook定義(`[[hooks]]`)、`max_session_tokens_threshold`の変更も再起動が必要です。これらの変更を含む再読み込みは全体が拒否されます。再読み込みは既存のMCP接続を再起動せず、ツールマップも作り直しません。Windowsはこのシグナルに対応していません。

## tapと機能の上書き

`[capabilities]`はtap内のプロバイダーファイルを選びます。上書きがない機能のプロバイダー名は`default`です：

```toml
[capabilities]
codesearch = "octocode"
```

`[taps]`はtapエージェントのモデル名だけを変えます。メインのモデルプロファイルの他の部分は、有効なロールのプロファイルが上書きするまで継承されます：

```toml
[taps]
"developer" = "ollama:glm-5.3"
```

これらの例には、tap内の選んだ機能プロバイダーのファイルと、Ollamaの選んだモデルが必要です。既存のテーブルにどちらかの上書きを適用してから実行します：

```bash
octomind run developer
```

組み込みのtapとその提供リビジョンは、`[registry] tap`と`ref`で設定します。[設定リファレンス](../reference/03-config-reference.ja.md)を参照してください。

## プロジェクトの指示とテンプレート変数

作業ディレクトリに`AGENTS.md`があると、Octomindはその空でない内容を新しいセッションのプロジェクト指示として読み込み、ロールの`system`と`welcome`の文章と同じプレースホルダーを展開します。

たとえば、プロジェクトの`AGENTS.md`に次の文章を置きます：

```text
Working directory: {{CWD}}
Explain your proposed changes before editing files. Preserve unrelated changes.
```

| プレースホルダー | 値 |
|-------------|-------|
| `{{CWD}}` | 現在の作業ディレクトリ |
| `{{ROLE}}` | 有効なロール。展開時にロールがなければ`unknown` |
| `{{DATE}}` | 現在の日付とタイムゾーン |
| `{{SHELL}}` | 現在のシェルの情報 |
| `{{OS}}` | OSの情報 |
| `{{BINARIES}}` | 検出した開発ツール |
| `{{GIT_STATUS}}` | Gitの状態。取得できなければ空文字列 |
| `{{GIT_TREE}}` | プロジェクトのファイルツリー。取得できなければ空文字列 |
| `{{README}}` | ルートのREADMEの内容。取得できなければ空文字列 |
| `{{SYSTEM}}` | シェル、OS、ディレクトリ、ツールの情報をまとめたもの |
| `{{CONTEXT}}` | README、Gitの状態、ファイルツリーのコンテキストをまとめたもの |

コンテキストの値を確認するには：

```bash
octomind vars            # list names
octomind vars --preview  # preview values (-p)
octomind vars --expand   # print full values (-e)
```

`octomind vars`はさらに`{{HOME}}`も表示しますが、`{{HOME}}`はロールのプロンプトや`AGENTS.md`では展開しません。逆に、ロールのプロンプトの展開は`{{ROLE}}`に対応しますが、単独の`vars`コマンドには一覧する有効なロールの値がありません。

## トラブルシューティング

**設定の編集が無視されるのはなぜですか。** マージディレクトリの後のファイルを確認し、キーが正しいテーブル見出しの下にあるかを確認してください。編集後に検証します：

```bash
octomind config --validate
octomind config --show
```

**exportした認証情報が別の値に負けるのはなぜですか。** 読み込み順は、シェルの環境、ユーザーの`<data-dir>/config/.env`、作業ディレクトリの`.env`で、後のファイルが前の値を上書きします。例は[AIプロバイダー](04-providers.ja.md#環境ファイルの優先順位)を参照してください。

## 関連項目

- [設定リファレンス](../reference/03-config-reference.ja.md) — すべての項目のリファレンス
- [環境変数](../reference/04-environment-variables.ja.md) — 実行時と認証情報の変数
- [AIプロバイダー](04-providers.ja.md) — モデルのゲートウェイとプロバイダーの設定
- [圧縮](08-compression.ja.md) — 圧縮の動作と設定
- [Besydrプラグイン](14-supervisor.ja.md) — `plugins`の一覧とBesydrがoctomindに行うこと
- [ワークフロー](09-workflows.ja.md) — 外部ワークフローの設定
