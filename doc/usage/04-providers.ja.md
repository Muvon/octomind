# AIプロバイダー：複数LLMのルーティングとローカルモデル

`provider:model`でモデルを選び、認証します。このガイドでは、Octomind hub、直接のプロバイダー、ローカルエンドポイント、CLI経由のモデルを扱います。

## OctoHubで始める

同梱の設定は、既定でOctomind hub(`octohub:`のモデル)を使います。最短の手順は、ターミナルで`octomind`を実行して初回画面でhubを選ぶか、直接サインインすることです：

```bash
octomind login
octomind
```

`octomind login`はデバイス認可の流れを開始し、短いコードを表示して、ブラウザの承認ページを開きます。承認後、Octomindは`OCTOHUB_API_KEY`を`<data-dir>/config/.env`に、アカウントのセッションを`<data-dir>/config/auth.json`に保存します。hub経由で使うモデルに別の認証情報は不要です。

既定のモデルは`octohub:auto`です。hubが提供する別のモデルを1回のセッションだけ使うには、モデルの上書きを明示して渡します：

```bash
octomind run -m 'octohub:<model>'
```

`<model>`をhubが提供するモデル名に置き換えてください。Octomindは空でない名前ならそのまま送り、あなたのキーでそのモデルが使えるかはhubが判断します。

別のOctoHubゲートウェイを使う場合は、`OCTOHUB_API_URL`にそのベースURL、`OCTOHUB_API_KEY`にその環境が発行した認証情報を設定します。たとえばゲートウェイがローカルのポート8080で待ち受けている場合：

```bash
export OCTOHUB_API_URL="http://localhost:8080"
export OCTOHUB_API_KEY="your_key"
octomind run -m octohub:auto
```

### `octohub:auto`の用途別ルーティング

Octomindは各リクエストの用途を`X-Model-Purpose`ヘッダーで伝えるため、ゲートウェイは`octohub:auto`のモデルを用途別に選べます。送る値は次の2つのどちらかです：

| 用途 | Octomindのプロファイル |
|---------|------------------|
| `main` | `[model]` |
| `compression` | `[compression.model]` |

同梱の設定は両方に`octohub:auto`を使います。次は既存のプロファイルへの編集で、完全な置き換えの設定ではありません。他の項目は残してください：

```toml
[model]
name = "octohub:auto"

[compression.model]
name = "octohub:auto"
```

ヘッダーでは`supervisor`という値も予約されていますが、Octomindはもう送りません。その処理は現在Besydrプラグインが担当し、独自のリクエストと設定を使います。ルーティングとモデルの利用可否はゲートウェイが制御し、Octomindはルーティング方針を実装しません。

## 自分のキーを使う

hubは使わなくても構いません。最短の手順は対話形式の設定です：

```bash
octomind configure
```

プロバイダーを選び、尋ねられたらキーを入力し(非表示入力)、メインのモデルを選びます。次に、圧縮も同じモデルを使うか尋ねられます。安いモデルを選ぶには`n`と答えます。キーはユーザー単位の`<data-dir>/config/.env`(Unixでは所有者のみの権限)に保存され、`config.toml`には保存されません。設定がまだない状態で`octomind`を初めて対話起動しても、同じ画面が表示されます。

作業を確認するプログラムBesydrは独自のモデルを2つ使い、既定は`octohub:auto`で、hubが必要です。そのためBesydrがインストールされていると、プロバイダーを選んだ後に設定が`Set up Besydr's models now? [y/N]`と尋ねます。`y`で`besydr configure`が開きます。

手で設定する場合は、認証情報をexportします。たとえばOpenAIでは：

```bash
export OPENAI_API_KEY="your_key"
```

`your_key`を自分の認証情報に置き換えてください。生成された設定で、既存の2つのプロファイルの`name`を変え、他の設定は残します。メインモデルだけを上書きすると、同梱の圧縮プロファイルはOctomind hubのままです：

```toml
[model]
name = "openai:gpt-5.6-sol"

[compression.model]
name = "openai:gpt-5.6-sol"
```

次に検証して、セッションを開始します：

```bash
octomind config --validate
octomind run -m openai:gpt-5.6-sol
```

プロバイダーのアカウントで使えるモデルを選んでください。ロールに明示したモデルはメインの既定を上書きできます。違うモデルが表示される場合は[ロール](06-roles.ja.md)を確認してください。

### 環境ファイルの優先順位

プロバイダーのクライアントは環境から認証情報を読みます。`octomind config --api-key`はキーの保存を拒否します。認証情報は環境か`.env`ファイルに置くか、`octomind configure`にユーザーの`.env`を書かせてください。

Octomindは3つの場所から認証情報を読み込み、後のものが前のものを上書きします：

1. プロセスの環境
2. ユーザー単位の`<data-dir>/config/.env`
3. プロジェクト内の`./.env`

プロジェクトの`.env`で、ユーザーのファイルと異なる認証情報を選べます。たとえば、実際のキーを使ってこの行を`.env`に書き、ファイルはバージョン管理に含めないでください：

```bash
OPENAI_API_KEY="your_key"
```

exportした値を有効にしたい場合は、後のファイルの古い指定を削除してください。空の値の扱いはプロバイダーによって異なるため、認証情報のフォールバックに空の指定を使わないでください。`OCTOMIND_CONFIG_PATH`はユーザーの認証情報ディレクトリを変えません。

## ローカルエンドポイントのURL

`octomind configure`では、このコンピューターのモデルサーバーには`local`を選びます。`ollama`の行はOllama Cloudです。

`local:`の既定は`http://localhost:11434/v1/chat/completions`です。`ollama:`の既定は`https://ollama.com/v1/chat/completions`なので、ローカルのOllamaサーバーを使うにはエンドポイントを明示します：

```bash
export OLLAMA_API_URL="http://localhost:11434/v1/chat/completions"
octomind run -m ollama:glm-5.3
```

そのモデルが動作中のサーバーで利用できる必要があります。すべてのモデルリクエストをローカルに留めるには、圧縮も設定してください。Besydrのようなプラグインは独自のモデル設定を持ちます。`LOCAL_API_URL`と`OLLAMA_API_URL`にはエンドポイントの完全なパスを使います。`OCTOHUB_API_URL`はベースURLです。`openai:`アダプターはResponses APIを使います。ローカルのChat Completions互換エンドポイントには`local:`を使ってください。

## ローカルCLIを使うモデル

特別な`cli`メタプロバイダーは、ローカルのエージェントCLIを実行し、プロバイダーの認証情報の検証を省きます。形式は`cli:<backend>/<model>`です：

```toml
[model]
name = "cli:codex/gpt-5.6-sol"
```

インストール済みのバックエンドが受け付けるモデルを選び、既存の`[model]`テーブルを編集します。バックエンドは別途インストールして認証しておく必要があります。対応済みのアダプターは`codex`、`claude`、`cursor`、`gemini`で、他のバックエンド名は汎用アダプターを使います。実行ファイル名はバックエンド名が既定ですが、Cursorは`cursor-agent`が既定です。

| 変数の形式 | 効果 |
|------------------|--------|
| `CLI_<BACKEND>_COMMAND` | 実行ファイル名またはパス。変数内のバックエンド名は大文字 |
| `CLI_<BACKEND>_EXTRA_ARGS` | 空白で分割する追加引数。シェルの引用符は解釈しない |
| `CLI_<BACKEND>_MODEL_FLAG` | アダプターのモデル指定フラグを上書き |
| `CLI_<BACKEND>_PROMPT_FLAG` | アダプターのプロンプト指定フラグを上書き |

Codexバックエンドは次の互換変数も受け付けます：

```bash
export CODEX_COMMAND="codex"
export CODEX_REASONING_EFFORT="medium"  # low | medium | high
export CODEX_SKIP_GIT_CHECK="false"
octomind run -m cli:codex/gpt-5.6-sol
```

`CLI_CODEX_COMMAND`と`CLI_CODEX_REASONING_EFFORT`は、`CODEX_`の別名より優先されます。圧縮には、引き続き専用の動作するプロバイダーが必要です。

## モデルを切り替える

今回の実行だけを上書きします：

```bash
octomind run -m 'anthropic:claude-sonnet-4-6'
```

実行中のセッションを変更します：

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

または、永続の既定として`[model].name`を編集します。ロールと圧縮のプロファイルは、[設定](03-configuration.ja.md#モデルのプロファイルと用途)のとおりメインのプロファイルを上書きできます。

## プロバイダー設定を診断する

読み込まれた設定を確認し、小さなプロバイダーリクエストを送ります：

```bash
octomind config --show
printf '%s\n' 'Reply with OK.' | octomind run --format plain
```

`config --show`は、手動でexportしたゲートウェイキーとは別にOctomindのサインインを表示します。認証情報の行は不完全で、古いGoogle/AWSの変数名も含みます。実際の入力は下のプロバイダー一覧を使ってください。設定の検証は設定とモデル名を確認しますが、リモートの認証やアカウントへのアクセスは確認しません。

よくある失敗：

- `Invalid model format`：`provider:model`の両方を指定してください。
- `Unsupported provider`：下のプロバイダー一覧の接頭辞を使ってください。
- 認証情報がない：選んだ接頭辞の変数を設定するか、既定のOctomind hubなら`octomind login`を実行してください。
- OctoHubの認証が拒否される：新しいログインを強制して、マシンに保存したゲートウェイの認証情報を置き換えます：

```bash
octomind login --force
```

## プロバイダー一覧

表は`Cargo.lock`で固定された`octolib` 0.62.3の内容です。エンドポイントの変数は任意の上書きです。

| プロバイダー | 接頭辞 | 認証情報とルーティングの変数 | エンドポイントの上書き |
|----------|--------|----------------------------------|-------------------|
| ChatGPT | `chatgpt` | `octomind login chatgpt`でサインイン。自分のChatGPTプランを使用 | — |
| OpenRouter | `openrouter` | `OPENROUTER_API_KEY` | `OPENROUTER_API_URL` |
| OpenAI | `openai` | `OPENAI_API_KEY` | `OPENAI_API_URL` |
| Anthropic | `anthropic` | `ANTHROPIC_API_KEY` | `ANTHROPIC_API_URL` |
| Google Vertex AI | `google-vertex` | `GOOGLE_VERTEX_CREDENTIAL_FILE`または`GOOGLE_APPLICATION_CREDENTIALS`。任意で`GOOGLE_VERTEX_PROJECT_ID`、`GOOGLE_VERTEX_LOCATION` | `GOOGLE_VERTEX_API_URL` |
| Google AI Studio | `google-studio` | `GOOGLE_STUDIO_API_KEY` | `GOOGLE_STUDIO_API_URL` |
| Amazon Bedrock | `amazon` | `AWS_BEARER_TOKEN_BEDROCK`。任意で`AWS_BEDROCK_REGION` | `AWS_BEDROCK_API_URL` |
| Cloudflare Workers AI | `cloudflare` | `CLOUDFLARE_API_KEY`と`CLOUDFLARE_ACCOUNT_ID` | `CLOUDFLARE_API_URL` |
| DeepSeek | `deepseek` | `DEEPSEEK_API_KEY` | `DEEPSEEK_API_URL` |
| Cerebras | `cerebras` | `CEREBRAS_API_KEY` | `CEREBRAS_API_URL` |
| Groq | `groq` | `GROQ_API_KEY` | `GROQ_API_URL` |
| Together | `together` | `TOGETHER_API_KEY` | `TOGETHER_API_URL` |
| Fireworks | `fireworks` | `FIREWORKS_API_KEY` | `FIREWORKS_API_URL` |
| NVIDIA | `nvidia` | `NVIDIA_API_KEY` | `NVIDIA_API_URL` |
| MiniMax | `minimax` | `MINIMAX_API_KEY` | `MINIMAX_API_URL` |
| Moonshot / Kimi | `moonshot`または`kimi` | `MOONSHOT_API_KEY` | `MOONSHOT_API_URL` |
| Z.AI | `zai` | `ZAI_API_KEY` | `ZAI_API_URL` |
| BytePlus | `byteplus` | `BYTEPLUS_API_KEY` | `BYTEPLUS_API_URL` |
| Alibaba Model Studio | `alibaba` | `ALIBABA_API_KEY`。任意で`ALIBABA_WORKSPACE_ID` | `ALIBABA_API_URL` |
| Featherless | `featherless` | `FEATHERLESS_API_KEY` | `FEATHERLESS_API_URL` |
| Hetzner | `hetzner` | `HETZNER_API_KEY` | `HETZNER_API_URL` |
| Meta | `meta` | `META_API_KEY`。ない場合は`MODEL_API_KEY` | `META_API_URL` |
| OpenCode Zen | `opencode-zen` | `OPENCODE_API_KEY` | `OPENCODE_ZEN_API_URL` |
| OpenCode Go | `opencode-go` | `OPENCODE_API_KEY` | `OPENCODE_GO_API_URL` |
| xAI | `xai` | `XAI_API_KEY` | `XAI_API_URL` |
| Inception Labs | `inception` | `INCEPTION_API_KEY` | `INCEPTION_API_URL` |
| Tinker | `tinker` | `TINKER_API_KEY` | `TINKER_API_URL` |
| Isoquant | `isoquant` | `ISOQUANT_API_KEY` | `ISOQUANT_API_URL` |
| Reflection | `reflection` | `REFLECTION_API_KEY` | `REFLECTION_API_URL` |
| Xiaomi MiMo | `xiaomi` | `XIAOMI_API_KEY` | `XIAOMI_API_URL` |
| OctoHub | `octohub` | 必要な場合は`OCTOHUB_API_KEY` | `OCTOHUB_API_URL` |
| WebWright | `webwright` | `WEBWRIGHT_API_KEY` | `WEBWRIGHT_API_URL` |
| Ollama | `ollama` | `OLLAMA_API_KEY`は任意 | `OLLAMA_API_URL` |
| ローカルのOpenAI互換エンドポイント | `local` | `LOCAL_API_KEY`は任意 | `LOCAL_API_URL` |

以前の`google:`接頭辞は現在のプロバイダーファクトリーでは受け付けません。`google-vertex:`か`google-studio:`を使ってください。`kimi:`接頭辞は`moonshot:`の別名で、`MOONSHOT_API_KEY`を使います。

他の接頭辞も、対応する変数とモデルで、上と同じexportとプロファイルの手順に従います。OpenRouterの帰属表示は、変数がない場合に限り`Octomind`と`https://octomind.run`が既定です：

```bash
export OPENROUTER_APP_TITLE="My terminal assistant"
export OPENROUTER_HTTP_REFERER="https://example.com"
```

## 関連項目

- [設定](03-configuration.ja.md) — モデルのプロファイルと優先順位
- [環境変数](../reference/04-environment-variables.ja.md) — 実行時変数の広い一覧
- [圧縮](08-compression.ja.md) — 圧縮プロファイルの動作
