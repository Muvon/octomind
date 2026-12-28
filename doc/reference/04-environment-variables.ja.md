# 環境変数リファレンス

このリファレンスは、認証情報の設定、状態の移動、起動やスクリプトの動作の診断に環境変数を使うときに参照します。Octomind自身が(`src/`で)読む変数、モデルライブラリが読む変数、ビルドとテストだけで使う変数を一覧します。

## はじめに

```bash
octomind login
octomind run
```

自分で管理するプロバイダーのキーは、実際の値を環境か`.env`に保存してから、対応するモデルを選びます。`octomind config`はキーを表示せず、認証情報の有無と出どころを示します。

## .envファイルの対応

Octomindは、シェルで変数をexportする代わりに、起動時に`.env`ファイルを自動で読み込みます。APIキーに便利です：

```bash
# .env
OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
```

2つの`.env`の場所を、優先順(後が勝つ)に読み込みます：

1. **ユーザースコープ** — 共有の設定ディレクトリ内の`<config_dir>/.env`(`OCTOMIND_DATA_DIR`か標準のデータルートの下で、`OCTOMIND_CONFIG_PATH`とは無関係)。全プロジェクトで共有。
2. **プロジェクト内** — 現在の作業ディレクトリの`./.env`。ユーザースコープのファイルを上書き。

システムの環境変数が基準で、両方の`.env`ファイルがそれを上書きします。

主な動作：

- **`.env`はシステム環境を上書きする。** 両方で定義された変数は`.env`の値が勝ちます。
- **プロジェクト内の`.env`はユーザースコープの`.env`を上書きする。** 作業ディレクトリで設定したキーは、共有の設定ディレクトリの同じキーに勝ちます。
- **空の値は「未設定」と扱う。** 値が空(か空白だけ)の変数は、APIキーの出どころ検出で`NotFound`と報告しますが、前の値は上書きします。個々のプロバイダーは空文字列を不在と扱うとは限りません。
- **出どころの追跡。** `octomind config`の認証情報の状態行は、各変数がシステム環境(`System`)と`.env`ファイル(`DotEnv`)のどちらから来たかを示します。Octomindは`.env`の読み込み前後の値を比べるので、
  同じ`.env`の値は元の環境の出どころと報告します。

`YOUR_PROVIDER_KEY`はそのプロバイダーから取得する認証情報です。`.env`の解析はCLIや設定の読み込みの前に行い、解析エラーは警告を表示して残りのdotenvの手順を止めます。ユーザースコープの`.env`の場所を選びたい場合は、起動環境で`OCTOMIND_DATA_DIR`を設定してください。

## APIキー

セキュリティのため、APIキーはすべて環境変数から読みます。**APIキーを設定ファイルに入れないでください。** `octomind config --api-key provider:key`コマンドは実行時に意図的に拒否し("API keys can no longer be set in config file for security reasons")、対応する環境変数をexportするよう案内します。

プロバイダーの変数は、Octomindが使うモデルライブラリoctolib(バージョン0.62.3、[providers.rs](../../src/providers.rs)経由)が読みます。下の名前はプロバイダーごとに明示的に決まっていて、大文字の接頭辞の汎用ルールではありません。キーはプロバイダーの認証情報の確認とリクエストの時に読みます。URLの上書きはリクエストの組み立て時に読みますが、CLIバックエンドの設定はバックエンドの構築時に取得します。

### プロバイダーの認証情報

行に別の記載がなければ必須です。未設定の認証情報は別のプロバイダーから継承しません。

| 変数 | モデルの接頭辞 | 読む時期と効果 |
|---|---|---|
| `OPENROUTER_API_KEY` | `openrouter` | OpenRouterの認証情報。 |
| `OPENAI_API_KEY` | `openai` | OpenAIの認証情報。下のOAuthの注意を参照。 |
| `ANTHROPIC_API_KEY` | `anthropic` | Anthropicの認証情報。下のOAuthの注意を参照。 |
| `DEEPSEEK_API_KEY` | `deepseek` | DeepSeekの認証情報。 |
| `GOOGLE_STUDIO_API_KEY` | `google-studio` | Google AI Studioの認証情報。 |
| `GOOGLE_VERTEX_CREDENTIAL_FILE` | `google-vertex` | 空でないサービスアカウントJSONのパス。標準のGoogle変数より優先。 |
| `GOOGLE_APPLICATION_CREDENTIALS` | `google-vertex` | フォールバックのサービスアカウントJSONのパス。Octomindの設定確認にも表示。 |
| `AWS_BEARER_TOKEN_BEDROCK` | `amazon` | 空でないBedrockのbearerトークン。このアダプターはSigV4のアクセスキーを使わない。 |
| `AWS_ACCESS_KEY_ID` | 確認のみ | `octomind config`の状態行が読む。設定しても現在のBedrockアダプターは認証しない。 |
| `CLOUDFLARE_API_KEY` | `cloudflare` | Workers AIのトークン。 |
| `CLOUDFLARE_ACCOUNT_ID` | `cloudflare` | リクエストを作るときに必要なアカウント識別子。 |
| `CEREBRAS_API_KEY` | `cerebras` | Cerebrasの認証情報。 |
| `GROQ_API_KEY` | `groq` | Groqの認証情報。 |
| `TOGETHER_API_KEY` | `together` | Togetherの認証情報。 |
| `FIREWORKS_API_KEY` | `fireworks` | Fireworksの認証情報。 |
| `NVIDIA_API_KEY` | `nvidia` | NVIDIAの認証情報。 |
| `MINIMAX_API_KEY` | `minimax` | MiniMaxの認証情報。 |
| `MOONSHOT_API_KEY` | `moonshot`、`kimi` | 正規の接頭辞と別名で共有する認証情報。 |
| `XAI_API_KEY` | `xai` | xAIの認証情報。 |
| `ZAI_API_KEY` | `zai` | Z.AIの認証情報。 |
| `BYTEPLUS_API_KEY` | `byteplus` | BytePlusの認証情報。 |
| `ALIBABA_API_KEY` | `alibaba` | Alibabaの認証情報。 |
| `FEATHERLESS_API_KEY` | `featherless` | Featherlessの認証情報。 |
| `HETZNER_API_KEY` | `hetzner` | Hetznerの認証情報。 |
| `OPENCODE_API_KEY` | `opencode-zen`、`opencode-go` | 2つのOpenCodeアダプターで共有する認証情報。 |
| `INCEPTION_API_KEY` | `inception` | Inception Labsの認証情報。 |
| `META_API_KEY` | `meta` | Meta Model APIの認証情報。ない場合は`MODEL_API_KEY`にフォールバックする。 |
| `TINKER_API_KEY` | `tinker` | Tinkerの認証情報。 |
| `WEBWRIGHT_API_KEY` | `webwright` | WebWrightの認証情報。 |
| `ISOQUANT_API_KEY` | `isoquant` | Isoquantの認証情報。 |
| `REFLECTION_API_KEY` | `reflection` | Reflectionの認証情報。 |
| `XIAOMI_API_KEY` | `xiaomi` | Xiaomi MiMoの認証情報。 |
| `OCTOHUB_API_KEY` | `octohub` | ゲートウェイの認証情報。`octomind login`が共有の`.env`と現在のプロセスに書く。アカウント参照も旧形式からの移行のために読む。 |
| `OLLAMA_API_KEY` | `ollama` | 任意。省略は空の認証情報。 |
| `LOCAL_API_KEY` | `local` | 任意。省略は空の認証情報。 |

```bash
export OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
echo "Explain this project" | octomind run --model openrouter:anthropic/claude-sonnet-4 --format plain
```

### OAuthの変数

| 変数 | 読む時期と効果 |
|---|---|
| `OPENAI_OAUTH_ACCESS_TOKEN` | octolibのOpenAI OAuthリクエスト経路がAPIキー認証より優先。 |
| `OPENAI_OAUTH_ACCOUNT_ID` | OpenAIのOAuthトークンとともにそのリクエスト経路で必要。 |
| `ANTHROPIC_OAUTH_ACCESS_TOKEN` | octolibのAnthropic OAuthリクエスト経路がAPIキー認証より優先。 |

CLIセッションの開始前に、OctomindはAPIキーを確認します。OAuthアクセストークン変数のどちらかが設定されていると、この確認は失敗します。そのため、プロバイダーがOAuthに対応していても、OAuthだけの構成では`octomind run`を起動できません。APIキーを使うには、競合するトークンを`.env`と起動環境の両方から削除してください：

```bash
unset OPENAI_OAUTH_ACCESS_TOKEN ANTHROPIC_OAUTH_ACCESS_TOKEN
octomind config
```

### プロバイダーのルーティングとエンドポイントの上書き

各URL変数は、行に「ベースURL」とあるものを除き、アダプターの既定のリクエストURLを置き換えます。組み込みのエンドポイントを使うには未設定にします。汎用の`GOOGLE_API_URL`や、共通の`<PREFIX>_API_URL`へのフォールバックはありません。

| 変数 | 読む時期と効果 |
|---|---|
| `GOOGLE_VERTEX_PROJECT_ID` | 空でない値は、既定のVertex URL用にサービスアカウントJSONの`project_id`を上書き。 |
| `GOOGLE_VERTEX_LOCATION` | 既定のVertex URLのリージョン。未設定や空は`us-central1`。 |
| `AWS_BEDROCK_REGION` | 既定のBedrock URLのリージョン。未設定は`us-east-1`。 |
| `OPENROUTER_API_URL` | OpenRouterのリクエストエンドポイント。 |
| `OPENAI_API_URL` | OpenAIのリクエストエンドポイント。 |
| `ANTHROPIC_API_URL` | Anthropicのリクエストエンドポイント。 |
| `GOOGLE_VERTEX_API_URL` | Vertexの完全なエンドポイント。project/locationのURL組み立てを飛ばす。 |
| `GOOGLE_STUDIO_API_URL` | Google AI Studioのエンドポイント。 |
| `AWS_BEDROCK_API_URL` | Bedrockのエンドポイント。リージョンのURL組み立てを上書き。 |
| `CLOUDFLARE_API_URL` | Workers AIの完全なエンドポイントの上書き。既定URLは`CLOUDFLARE_ACCOUNT_ID`から作る。 |
| `CEREBRAS_API_URL` | Cerebrasのエンドポイント。 |
| `GROQ_API_URL` | Groqのエンドポイント。 |
| `FIREWORKS_API_URL` | Fireworksのエンドポイント。 |
| `NVIDIA_API_URL` | NVIDIAのエンドポイント。 |
| `MINIMAX_API_URL` | MiniMaxのエンドポイント。 |
| `ZAI_API_URL` | Z.AIのエンドポイント。 |
| `BYTEPLUS_API_URL` | BytePlusのエンドポイント。 |
| `ALIBABA_API_URL` | Alibabaのエンドポイント。 |
| `FEATHERLESS_API_URL` | Featherlessのエンドポイント。 |
| `HETZNER_API_URL` | Hetznerのエンドポイント。 |
| `OPENCODE_ZEN_API_URL` | OpenCode Zenのエンドポイント。 |
| `OPENCODE_GO_API_URL` | OpenCode Goのエンドポイント。 |
| `XAI_API_URL` | xAIのResponsesエンドポイント。 |
| `OCTOHUB_API_URL` | OctoHubのベースURL。 |
| `OLLAMA_API_URL` | OllamaのOpenAI互換チャットエンドポイント。 |
| `LOCAL_API_URL` | セルフホストのOpenAI互換チャットエンドポイント。 |
| `INCEPTION_API_URL` | Inception Labsのリクエストエンドポイント。 |
| `META_API_URL` | Meta Model APIのリクエストエンドポイント。 |
| `TINKER_API_URL` | Tinkerのリクエストエンドポイント。 |
| `WEBWRIGHT_API_URL` | WebWrightのリクエストエンドポイント。 |
| `DEEPSEEK_API_URL` | DeepSeekのエンドポイント。 |
| `MOONSHOT_API_URL` | Moonshotのエンドポイント。 |
| `TOGETHER_API_URL` | Togetherのエンドポイント。 |
| `ISOQUANT_API_URL` | Isoquantのエンドポイント。 |
| `REFLECTION_API_URL` | Reflectionのエンドポイント。 |
| `XIAOMI_API_URL` | Xiaomi MiMoのエンドポイント。 |
| `ALIBABA_WORKSPACE_ID` | Alibabaのワークスペース。`ALIBABA_API_URL`がなく、`ALIBABA_API_MODE=openai`でもなければ、そのワークスペースのAnthropic Messagesエンドポイントを選ぶ。 |
| `<PREFIX>_API_MODE` | 使うプロトコル`anthropic`か`openai`。ほかの値は拒否する。`alibaba`、`deepseek`、`isoquant`、`local`、`minimax`、`moonshot`、`tinker`、`xiaomi`、`zai`で読む。 |
| `LOCAL_ANTHROPIC_MODELS` | 常にAnthropic Messagesプロトコルを使う`local:`のモデルIDのカンマ区切り。 |

稼働中のローカルサービスには(モデルは提供しているものに置き換える)：

```bash
export LOCAL_API_URL="http://127.0.0.1:8080/v1/chat/completions"
octomind run --model local:my-model
```

### CLIメタプロバイダーのバックエンド変数

`cli:BACKEND/MODEL`はインストール済みの実行ファイルを実行します。Octomindは`cli`の認証情報を確認せず、外部プログラムが自分で認証を管理します。正規化したバックエンド名を大文字にして変数名に使います。

| 変数 | バックエンド構築時の既定と上書きの動作 |
|---|---|
| `CLI_<BACKEND>_COMMAND` | 実行ファイル。通常はバックエンド名(`cursor`は`cursor-agent`)。 |
| `CODEX_COMMAND` | `CLI_CODEX_COMMAND`の次に使う旧Codex実行ファイルの指定。既定`codex`。 |
| `CLI_<BACKEND>_EXTRA_ARGS` | 空。追加の引数は空白で分割し、シェルの引用符は解析しない。 |
| `CLI_<BACKEND>_MODEL_FLAG` | `-m`。汎用バックエンドのモデル引数フラグ。 |
| `CLI_<BACKEND>_PROMPT_FLAG` | `-p`。汎用バックエンドのプロンプト引数フラグ。 |
| `CLI_CODEX_REASONING_EFFORT`、`CODEX_REASONING_EFFORT` | 最初の変数が優先。`low`、`medium`、`high`。未設定や不正は`high`。 |
| `CLI_CODEX_SKIP_GIT_CHECK`、`CODEX_SKIP_GIT_CHECK` | どちらかが真値ならGitチェックを省略。既定false。真値：`1`、`true`、`yes`、`on`(大文字小文字を区別しない)。 |

```bash
export CLI_CODEX_COMMAND="codex"
export CLI_CODEX_REASONING_EFFORT="high"
octomind run --model cli:codex/gpt-5
```

## Octomindの設定

| 変数 | 説明 |
|----------|-------------|
| `OCTOMIND_DATA_DIR` | Octomindの永続状態(設定、セッション、ログ、キャッシュ)を置くディレクトリを上書きする。ホスト内の実行ソケットと依存が持つモデルキャッシュは別。データパスを解決するたびに読む。既定：`~/.local/share/octomind`(Linux/macOS)か`%LOCALAPPDATA%\octomind`(Windows)。Windowsでは`HOME`の変更は効かないので、使い捨ての状態ディレクトリで動かす移植性のある方法はこれ。 |
| `OCTOMIND_CONFIG_PATH` | 起動時に読み、主な設定の読み込み・移行・保存のパスを選ぶ。値は主な設定TOMLのパスで、親ディレクトリが複数ファイルのマージの設定ディレクトリになる(そこのすべての`*.toml`をマージ)。既定ファイル：`~/.local/share/octomind/config/config.toml`(Linux/macOS)か`%LOCALAPPDATA%\octomind\config\config.toml`(Windows)。 |
| `OCTOMIND_SKILLS` | セッション開始時に事前読み込みする、カンマ区切りの**正確なスキル名**。別名、glob、意味検索はない。未知の名前は個別に失敗する。 ワークフローのステップやWebSocketのバインドで指定したスキルは、代わりに`Skill <name> not found`で失敗します。 |
| `OCTOMIND_CAPABILITIES` | セッション開始時に強制有効化する、カンマ区切りの**インストール済みの正確な機能名**。プロバイダーやツールの別名、あいまい一致はない。ドメインと必須環境変数の制限は引き続き適用。 |
| `OCTOMIND_RUN_LEDGER` | `octomind workflow`がステップ向けに設定します。実行の非公開の費用台帳のパスです。子プロセスは引き継ぎ、モデルの応答ごとの費用を追記します。自分で設定するものではありません。 |
| `OCTOMIND_RUN_STEP` | `OCTOMIND_RUN_LEDGER`と一緒に設定します。プロセスがどのワークフローステップのために動くかを示し、実行がステップごとの費用を報告できるようにします。 |
| `OCTOMIND_SERVER_TOKEN` | すべてのWebSocketハンドシェイクが`Authorization: Bearer <token>`として提示する共有シークレット。環境だけなので`ps`に出ない。未設定は認証を無効化。[WebSocketサーバー](../integration/01-websocket-server.ja.md)を参照。 |
| `OCTOMIND_API_URL` | アカウントやデバイスログイン、テレメトリーの呼び出し時に読む。既定`https://api.octomind.run`。コントロールプレーンのベースURLを上書きするもので、モデルのルーティングではない。 |
| `OCTOMIND_PANEL_URL` | ログインリンクの組み立て時に読む。`/app`より前の接頭辞を設定したパネルURLに置き換える。未設定や`/app`のないURLは変わらない。 |
| `OCTOMIND_MEDIA_ROOT` | 添付の解決ごとに読む。WebSocketサーバーが、名前が`<id>.`で始まる添付ファイル1つを探すディレクトリ。既定`/home/octo/.octomind/media`。[WebSocketサーバー](../integration/01-websocket-server.ja.md)を参照。 |
| `OCTOMIND_SHARE_URL` | 共有と解析の時に読む。`/share`(アップロード先)と`/analyze`(ビューアーのリンク)が使うWebビューアーのベースURL。既定`https://octomind.run`。セルフホストのインスタンスかローカル開発サーバーを指すときだけ上書き。 |
| `OCTOMIND_TELEMETRY` | テレメトリー初期化時に読む。`0`/`false`/`off`/`no`はこの実行の利用テレメトリーを無効化、`log`は送らずペイロードをstderrに表示、他の値は設定に関係なく強制オン。未設定は設定の`telemetry`に従う(既定オン)。[テレメトリー](#テレメトリー)を参照。 |
| `DO_NOT_TRACK` | ツール横断のオプトアウト標準([consoledonottrack.com](https://consoledonottrack.com))。テレメトリー初期化時に読む。空、`0`、`false`(`false`は大文字小文字を区別しない)以外の値(前後の空白を除く)はテレメトリーを無効化し、`OCTOMIND_TELEMETRY`と設定より**先に**尊重する。 |
| `RUST_LOG` | トレースのフィルター(標準の`tracing`/`env_logger`構文。例：`RUST_LOG=debug`や`RUST_LOG=octomind=debug`)。CLIモード(`run --daemon`を含む)のログ初期化時に設定すると、stderrのtracing subscriberをオンにする(未設定は色付きのログマクロだけで、tracingは出さない)。ACP/WebSocketモードでは、モードごとのdebugログファイルの`log_level`由来のフィルターを上書き。 |

```bash
OCTOMIND_DATA_DIR=/tmp/octomind-demo octomind config
OCTOMIND_CONFIG_PATH=./octomind-config/config.toml octomind config --validate
RUST_LOG=octomind=debug octomind run
OCTOMIND_API_URL=http://127.0.0.1:8000 OCTOMIND_PANEL_URL=http://127.0.0.1:5173 octomind login --no-browser
OCTOMIND_MEDIA_ROOT=/srv/octomind/media octomind server
OCTOMIND_SHARE_URL=http://127.0.0.1:5173 octomind run
```

事前読み込みには、セッションの`/skill`と機能の発見で、実際にインストール済みの名前を選びます。たとえば`code-review`と`filesystem`がインストール済みで対象の場合：

```bash
OCTOMIND_SKILLS=code-review OCTOMIND_CAPABILITIES=filesystem octomind run developer
```

## テレメトリー

Octomindは、CLIの何を改善するか判断できるよう、利用状況を報告します。Octomind hubにサインインしていなければ、報告は匿名です。サインインしている場合は、アカウントに紐づきます。テレメトリーは**既定でオン**です。`DO_NOT_TRACK=1`、`OCTOMIND_TELEMETRY=0`、設定の`telemetry = false`で切れます。
オプトアウトはローカルで即時です。通知のリクエストは送らず、何も蓄積しません。

stderrがターミナルの初回の実行は、3行の通知を一度表示します。何を送るか、切り方、ペイロードの見方です。設定ディレクトリの`telemetry-notice`というファイルが表示したことを記録します。

送る内容を正確に見るには、`OCTOMIND_TELEMETRY=log`で任意のコマンドを実行します。JSONペイロードは終了時にstderrに表示し、リクエストは送りません。`DO_NOT_TRACK=1`は引き続き優先し、設定すると記録も表示もしません。

**送るもの** — 呼び出しごとの`start`行、セッションやワークフローの終了時の`session`行、コマンドの失敗やプログラムのpanic時の`error`行です：

- サブコマンド名と使った長いフラグの**名前**(値は送らない)
- CLIのバージョン、OS、アーキテクチャ、インストール元(brew/cargo/docker/source/binary)、リリースのバリアント
  (`full`、`tui`、`server`、`headless`)、WSL内で動くか、設定が有効にするプラグイン数
- 実行が対話か、CIか、サインイン済みか、初回か
- セッションの形：エージェントのタグ、プロバイダーとモデルのID、所要時間、ターン数、ツール呼び出し数、トークン数(入力、出力、キャッシュ読み取り、キャッシュ書き込み、推論、圧縮で節約)、費用、圧縮回数、MCPサーバー数、resume/sandbox/read-onlyのフラグ、Ctrl+Cで中断した回数
- セッションの終わり方：`ok`、利用額の閾値で終わった`stopped`、固定の種類(下のプロバイダーの種類か`io`、`parse`、`other`)つきの`error`。`error`として記録するのはパイプ実行とワークフローだけ。
  対話、ACP、WebSocketのセッションは失敗したターンの後も続き、代わりにプロバイダーの失敗に数える
- モデルを待った時間、ツールの実行時間、あなたが始めたターンの数と合計時間
- セッションが起動したサブエージェント実行の数
- 固定の名前でのセッション内の次のイベントの**回数**：このプロセスで提供したか子プロセスで起動したサブエージェント、起動に失敗したMCPサーバー、ガードレールが拒否したツール呼び出し、出力がモデルに届いたガードレールのhookか検証器、失敗したスキルの検証スクリプト、有効化したスキルや機能、同一ラウンドの上限で終えたターン、もう一度尋ねた空のモデル返答
- ツールごとの呼び出し**回数**と失敗**回数**、スラッシュコマンドごとの**回数**。組み込みのツール名はそのまま送り、他の(MCP)ツールはすべて`ext:github`のような固定の分類に減らす。MCPツール名はあなたの設定から来るため
- 固定の種類ごとのプロバイダーの失敗**回数**(`rate_limit`、`overloaded`、`auth`、`context_length`、`server`、`timeout`、`network`)。回数だけで、プロバイダーのメッセージは送らない
- `octomind workflow`では、ワークフローが宣言した`name`(ファイル内のラベルで、読み込んだパスではない)、ステップ数、合計、失敗したか
- panicでは、Octomind自身のソースの発生箇所を`src/acp/hosted.rs:332`のようなファイルと行で(依存なら`tokio-1.54.1/src/runtime/park.rs:7`)、サブコマンドと開始からの時間とともに送る。panicのメッセージは送らない
- マシン上で生成し、個人の身元に紐づかないランダムなローカルのインストールID。サインインしていれば、イベントはアカウントに帰属する。

**決して送らないもの** — コード、プロンプト、モデルの応答、ファイルパス、ツール引数、シェルコマンド、環境の値、リポジトリ名やremote、エラーメッセージです。失敗は固定のスラッグ(`network`、`timeout`、`io`、`parse`、`panic`、`other`)だけで報告し、panicは上のソースの場所を加えます。

正確なワイヤーキーは次のとおりです：

| オブジェクト | キー |
|---|---|
| バッチ | `v`、`machine_id`、`version`、`os`、`arch`、`install`、`events` |
| イベントの識別 | `name`、`ts`、`command`、`flags`、`kind`、`agent`、`provider`、`model`、`outcome`、`error_kind`、`location` |
| イベントの計測 | `duration_ms`、`turns`、`tool_calls`、`tokens_in`、`tokens_out`、`tokens_cached`、`tokens_reasoning`、`cost_micro`、`compressions`、`mcp_servers`、`api_ms`、`tool_ms`、`user_turns`、`turn_ms`、`tokens_cache_write`、`tokens_saved`、`agent_runs`、`plugins`、`cancels` |
| イベントの回数 | `tools`、`tool_errors`、`commands`、`api_errors`、`counts` |
| イベントの状態 | `build`、`wsl`、`readonly`、`resumed`、`sandbox`、`tty`、`ci`、`signed_in`、`first_run` |

`counts`のキーは`agent_hosted`、`agent_process`、`mcp_start_failed`、`guardrail_block`、`hook_note`、`validator_note`、`skill_validation_failed`、`skill`、`capability`、`stop_identical_rounds`、`empty_retry`です。

空や既定の任意項目は省きます。費用は整数のマイクロUSDです。

送るものはすべて`src/telemetry.rs`の構造体の名前つき項目で、宣言されたエージェント、モデル、ワークフローの識別子は文字列です。ローカルの会計はそのワイヤーのスキーマに含まれません。イベントはメモリに蓄積し、2秒のタイムアウトで終了時に一度送ります。送出は終了にその時間を加えることがあり、失敗はdebugログだけに残します。

panicは何も送る前にプログラムを終わらせるので、その行はデータディレクトリの`telemetry-crashes.jsonl`に書き、次の実行が送ります。そこで待つのは最大で直近10件です。テレメトリーを切った実行は何も送らず、ファイルを削除します。

`complete`と`compact`はテレメトリーの初期化を飛ばします。ツール、コマンド、イベントの回数はセッションごとに持つため、複数のセッションを提供するプロセス(WebSocketサーバー、ACPエージェント、別のセッションのプロセスに載るエージェント、`/new`の後の対話実行)は、各セッション自身の回数と、そのセッションを読み込んでからの時間を報告します。WebSocketサーバーは、クライアントがセッションを閉じるかコマンドで終了すると、セッションの行を記録してすぐ送ります。Ctrl+CかSIGTERMでは、保持するすべてのセッションの行を記録し、MCPサーバーを閉じ、蓄積分を送ってから終了コード0で終わります。2回目のCtrl+CかSIGTERMは終了コード130ですぐ終わらせます。その時点でターン中のセッションは報告せず、サーバー起動時に失敗したMCPサーバーのようなセッション外の回数も報告しません。開始の行は`CI`(`DO_NOT_TRACK`と同じルールの真値)と`GITHUB_ACTIONS`(空を含む任意のUnicode値)も読みます。これらは`ci`項目を設定し、セッションの動作は変えません。

```bash
DO_NOT_TRACK=1 octomind run
OCTOMIND_TELEMETRY=0 octomind run
OCTOMIND_TELEMETRY=log octomind run   # print the payload, send nothing
```

## インストールスクリプト

自動化やCI環境で`install.sh`が使う変数です。

| 変数 | 説明 |
|----------|-------------|
| `GITHUB_TOKEN` | 認証つきインストールのリクエスト用のGitHub APIトークン |
| `GH_TOKEN` | 別のトークン変数(GitHub CLIの慣習) |
| `OCTOMIND_INSTALL_DIR` | インストール先ディレクトリを上書き(既定`~/.local/bin/`) |
| `OCTOMIND_VERSION` | 最新ではなく特定のバージョンをインストール |

```bash
OCTOMIND_INSTALL_DIR="$HOME/.local/bin" bash install.sh
```

ソースのチェックアウトから実行します。`GITHUB_TOKEN`、`GH_TOKEN`、`OCTOMIND_VERSION`は必要なときにユーザーが与える値です。これらはインストーラーの入力で、Rustの実行時が読むものではありません。

## OpenRouter固有

これらの帰属ヘッダーは、OpenRouterがアプリを識別して順位づけする方法を制御します。

| 変数 | 既定 | 説明 |
|----------|---------|-------------|
| `OPENROUTER_APP_TITLE` | `"Octomind"` | OpenRouterに送るアプリのタイトル |
| `OPENROUTER_HTTP_REFERER` | `"https://octomind.run"` | OpenRouterに送るHTTPのreferer |
| `OPENROUTER_APP_CATEGORIES` | `"cli-agent"` | カンマ区切りのOpenRouterのアプリ分類(`X-OpenRouter-Categories`) |

通常は自分で設定しません。Octomindは起動時(`.env`がなくても無条件に実行する`.env`読み込みの手順中)に、**まだ定義されていない場合にだけ**上の既定値を自動設定します。既定を上書きするには自分の値をexportしてください。

```bash
OPENROUTER_APP_TITLE="My Octomind setup" OPENROUTER_HTTP_REFERER="https://example.org" octomind run
```

## テンプレート変数

ロールのプロンプトのプレースホルダーと`octomind vars`は[設定リファレンス](03-config-reference.ja.md#テンプレート変数)にあります。プロセスの環境変数ではありません。

## webhookフックの環境変数

受信したwebhookを処理するフックスクリプトで使えます。

| 変数 | 説明 |
|----------|-------------|
| `HOOK_NAME` | 起動したフックの名前 |
| `HOOK_METHOD` | HTTPメソッド。他のメソッドはスクリプト実行前に拒否するので常に`POST` |
| `HOOK_PATH` | リクエストのパス |
| `HOOK_QUERY` | クエリ文字列 |
| `HOOK_CONTENT_TYPE` | Content-Typeヘッダーの値 |
| `HOOK_SESSION` | フックを付けたセッション名 |
| `HOOK_HEADER_*` | 各HTTPヘッダーを`HOOK_HEADER_<NAME>`として(大文字にし、ハイフンはアンダースコア) |

webhookの処理スクリプトでは、生の本文がstdinです。この実行可能な本体は注入するメッセージを出力します：

```bash
#!/bin/sh
printf 'Webhook %s received at %s\n' "$HOOK_NAME" "$HOOK_PATH"
cat
```

そのパスは`[[hooks]].script`で設定します。実行できる設定は[設定リファレンス](03-config-reference.ja.md#hooks)を参照してください。

## ローカルツールとガードレールスクリプトの変数

これらはOctomindが設定する子プロセスの取り決めで、起動設定ではありません：

| 変数 | スクリプトの場面 |
|----------|----------------|
| `OCTOMIND_TOOL_NAME` | プロジェクト内ツールの名前 |
| `OCTOMIND_PARAM_<NAME>` | ローカルツールのパラメーター1つ。名前は大文字で、複雑な値はJSON文字列 |
| `OCTOMIND_WORKDIR` | ローカルツール、pipe、hook、検証器、monitor。現在のセッションの作業ディレクトリ |
| `OCTOMIND_SCRIPT_DIR` | ガードレールのpipe、hook、検証器。`$0`はセッションのスナップショットのコピーなので、元のスクリプトのディレクトリ |
| `OCTOMIND_ROLE` | ガードレールのpipeと検証器。現在のロール |
| `PIPE_NAME`、`PIPE_RUN_COUNT`、`SESSION_MESSAGE_COUNT` | ガードレールの`[[pipe]]`の識別とセッションごとのカウンター |
| `OCTOMIND_CAPABILITY`、`OCTOMIND_TOOL`、`OCTOMIND_SUCCESS` | ガードレールの`[[hook]]`の呼び出しメタデータ。successは`1`か`0` |
| `OCTOMIND_VALIDATOR` | ガードレールの`[[validator]]`の名前 |
| `OCTOMIND_MONITOR_ID` | 組み込みmonitorコマンドの識別子 |

対応するスクリプト内で、exportしたメタデータを使います。たとえばローカルツール：

```bash
#!/bin/sh
printf 'Tool %s in %s\n' "$OCTOMIND_TOOL_NAME" "$OCTOMIND_WORKDIR"
```

MCPのstdioの子はプロセスの環境を継承し、サーバーの明示的な`env`項目が継承値を上書きします。[MCPツール](../usage/07-mcp-tools.ja.md)を参照してください。

## 動的な環境名

| 対象 | 読む時期と上書きの動作 |
|---|---|
| Tapの`{{ENV:KEY}}`プレースホルダー | エージェントの解決中に指定の変数を読む。未設定の値は対話で尋ねて起動ディレクトリの`./.env`に追記し、プロセスに保持することがある。明示的な空の値は受け付ける。 |
| `{{ENV:KEY}}`を含むMCP stdioの`command`、`args`、`env`やHTTPの`headers` | 起動や接続の前に親の環境から解決する。不足や空の依存は機能の有効化を止める。子の明示項目は継承値を上書き。 |
| スキルの`env(KEY)` / `env(KEY=value)`ルール述語 | ルール照合中に、指定の変数を指定の正確な値と比べるか、値がなければ空でない存在を要求。 |
| 認証情報の出どころの確認 | `octomind config`は`.env`の読み込み前にすべてのUnicode環境変数を記録し、状態表示に必要なキーを読む。ほかの設定は定義しない。 |

```toml
[[mcp.servers]]
name = "private-api"
type = "http"
url = "http://127.0.0.1:9000/mcp"
headers = { Authorization = "Bearer {{ENV:PRIVATE_API_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

接続の前に`PRIVATE_API_TOKEN`にサーバーの認証情報を設定します。キー名はこの設定が決めます。

## 実行時とプラットフォームの変数

| 変数 | 効果 |
|----------|--------|
| `XDG_RUNTIME_DIR` | Unixでは、セッションのソケットとPIDファイルを`$XDG_RUNTIME_DIR/octomind`に置く。そうでなければユーザーごとのシステム一時ディレクトリを使う。 |
| `KITTY_WINDOW_ID` | インライン画像表示のKittyグラフィックス対応を示す。 |
| `TERM` | `kitty`を含む値はKittyのインライン画像プロトコルも選ぶ。 |
| `TERM_PROGRAM` | `ghostty`/`WezTerm`はKittyグラフィックス、`iTerm.app`/`Tabby`/`vscode`はiTerm2の画像プロトコルを選ぶ。 |
| `SHELL` | プロンプトのシステム情報に読む。未設定は`unknown`。tapの依存の実行器は選ばない。 |
| `ProgramFiles`、`ProgramFiles(x86)` | Windowsの依存スクリプトの起動は、PATHの`bash`にフォールバックする前に、これらの下の`Git/bin/bash.exe`を探す。 |
| `HOME`、`LOCALAPPDATA` | 既定のデータ/ホームパスの、ディレクトリライブラリのプラットフォーム入力。`HOME`はスキルのテストでも直接保存と復元をする。 |
| `TMPDIR` | macOS/Unixのプラットフォームの一時ディレクトリ入力。`std::env::temp_dir()`を通じて実行時ファイルと展開のスナップショットに影響。 |
| `PATH` | 子プロセスや依存の実行ファイルの検索。ソースのテストが直接保存と復元をし、CLIプロバイダーが読む。 |
| `CODEX_API_KEY`、`OPENAI_API_KEY`、`GEMINI_API_KEY` | `codex`と`antigravity`エンジンのAPIキー。ない場合、エンジンは自身のサインインを使う。[外部エンジン](../integration/06-outside-engines.ja.md)を参照。 |
| `WSL_DISTRO_NAME` | 存在すれば、テレメトリーの行をWSLからのものとして記録する。 |

これらの入力は、ディレクトリ、実行ファイル、プロンプト、画像プロトコルを解決するときに読むもので、TOMLの上書きではありません。`KITTY_WINDOW_ID`の存在は`TERM`より優先し、`TERM`は`TERM_PROGRAM`より優先します。`src/`はOctomindの`HF_HUB_CACHE`や`HF_HOME`を読みません。固定版のoctolibのHugging Faceローダーが`HF_HOME`を共有モデルキャッシュに設定します。Octomindの埋め込みの重みを移すために、古い文書のこれらの名前に頼らないでください。モデルのダウンロードは`OCTOMIND_DATA_DIR/cache/embeddings`のベクトルキャッシュとは別です。

```bash
XDG_RUNTIME_DIR=/tmp octomind run --name runtime-demo
```

Unixでは、非公開ディレクトリの所有者と権限の確認つきで`/tmp/octomind`を使います。

## ビルドとテスト専用の変数

これらは`src/`にありますが、本番のCLI設定ではありません。設定してもベンチマークやテストは実行しません。

| 変数 | 読む時期、既定、用途 |
|---|---|
| `CARGO_PKG_VERSION` | コンパイル時の`env!`。CLIのバージョン、ブランド、ACP/MCPの実装情報、アカウントのクライアント情報、テレメトリーに埋め込む。Cargoが供給。 |
| `CARGO_MANIFEST_DIR` | テストのコンパイル時の`env!`。リポジトリのフィクスチャを探す。 |
| `OCTOMIND_ACP_TEST_FIXTURE` | 空でない印は子プロセスのACPフィクスチャを選ぶ。通常はない。 |
| `OCTOMIND_RESOLVER_PROBE` | 一時的な解決テストの印。依存の分離の確認のため保存と復元をする。 |
| `GIT_DIR`、`GIT_WORK_TREE` | Gitの確認を分離するため、プラグインのテストで保存と復元をする。Octomindの設定の上書きではない。 |

テストの環境ガードは、上の実行時やプロバイダーの変数を含む任意のテスト指定の名前も読み、保存し、復元します。それらのフィクスチャの名前や値は本番の設定の選択肢を増やしません。

## よくある質問

- **exportしたキーが使われないのはなぜですか。** 両方の`.env`ファイルはexportを上書きします。プロジェクトのファイルは最後に確認してください。空の代入でも前の値を隠します。
- **独自の設定パスの`.env`が読み込まれないのはなぜですか。** ユーザーのdotenvの読み込みは、常にデータルートの下の標準の共有設定ディレクトリを使います。`OCTOMIND_CONFIG_PATH`はTOMLの読み込みと保存の動作だけを選びます。
- **設定にAWSが設定済みと出るのにBedrockがキーがないと言うのはなぜですか。** 状態行は`AWS_ACCESS_KEY_ID`を確認しますが、プロバイダーは`AWS_BEARER_TOKEN_BEDROCK`が必要です。
- **OAuthが最初のリクエストの前に失敗するのはなぜですか。** Octomindはセッションの開始前にAPIキーを必要とします。OAuthの注意を参照してください。
- **テレメトリーを切ってもローカルファイルが残るのはなぜですか。** テレメトリーのオプトアウトは、セッションのログ、ローカルの会計、圧縮のアーカイブを無効にしません。

## ソースの対応

直接の読み取り：[env_source.rs](../../src/config/env_source.rs)、[loading.rs](../../src/config/loading.rs)、[directories.rs](../../src/directories.rs)、[account.rs](../../src/account.rs)、[telemetry.rs](../../src/telemetry.rs)、[client.rs](../../src/mcp/client.rs)、[skill_auto.rs](../../src/mcp/runtime/skill_auto.rs)(`OCTOMIND_SKILLS`)、[skill.rs](../../src/mcp/runtime/skill.rs)(スキルの`env(KEY)`述語)、[capability.rs](../../src/mcp/runtime/capability.rs)。プロバイダーの委任と事前確認：[providers.rs](../../src/providers.rs)、[setup.rs](../../src/session/chat/session/setup.rs)。プロバイダー名と変数は固定版の`octolib 0.62.3`のソース、`src/llm/factory.rs`と`src/llm/providers/*.rs`(`cli/mod.rs`を含む)で確認しました。モデルキャッシュの動作は`src/embedding/provider/huggingface/mod.rs`と`src/storage.rs`にあります。

## 関連項目

- [CLIリファレンス](01-cli-reference.ja.md)
- [セッションコマンド](02-session-commands.ja.md)
- [設定リファレンス](03-config-reference.ja.md)
- [プロバイダーガイド](../usage/04-providers.ja.md)
