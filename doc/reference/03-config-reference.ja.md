# 設定リファレンス：OctomindのTOML設定の項目と既定値

OctomindのTOML設定を編集するときや読み込みエラーを調べるときに、このリファレンスを使ってください。すべての項目とその既定値を掲載しています。同梱テンプレート全体、解析する任意の項目、モデル、ロール、ツール、プラグインの設定を扱います。

## 始める

```bash
octomind config
octomind config --show
octomind config --validate
```

既定のパスは、macOS/Linuxでは`~/.local/share/octomind/config/config.toml`、Windowsでは`%LOCALAPPDATA%\octomind\config\config.toml`です。パスと認証情報の上書きは[環境変数](04-environment-variables.ja.md)を参照してください。`--show`は選んだ設定を表示するもので、TOML全体の出力ではありません。確認用のコマンドでも、起動時に設定が作成または移行されることがあります。完全な出発点のファイルには[default.toml](../../config-templates/default.toml)を使ってください。

以下の表はテンプレートの順です。「既定」はそのテンプレートで同梱する値で、必須のキーを省いてよいという意味ではありません。例はその完全なファイルにマージする断片で、二重に宣言せず既存のテーブルを置き換えてください。名前つき項目の配列は、同じ名前を上書きする場合は完全な置き換えが必要です。

## 複数ファイルの設定

Octomindは分割ファイルの設定に対応します。設定ディレクトリのすべての`*.toml`ファイルをマージします：

1. `config.toml`を最初に読み込む
2. 他の`*.toml`ファイルをアルファベット順に読み込む
3. テーブルは深くマージし、テーブルの配列は連結し、`allowed_tools`などのスカラー配列は置き換える
4. 同じ`name`の配列項目は重複を除く(最後の項目が全体として採用される。項目ごとのパッチではない)
5. スカラー値は後のファイルが上書きする

これにより、関心ごとに設定を整理できます(例：`mcp-github.toml`、`commands-custom.toml`)。

**特別な場合：`mcp-*.toml`上書きファイル**

`mcp-*.toml`のパターンに一致するファイルは、アルファベット順の位置に関係なく、他のすべての`*.toml`の**後**に読み込みます。これにより、`mcp.toml`など前のファイルで定義した同名のMCPサーバーを確実に上書きできます。

この特別扱いがないと、`mcp.toml`は辞書順で`mcp-github.toml`より後になり、サーバーの上書きを黙って消してしまいます。

この仕組みは、モデルが呼べる`mcp`ツールの`persist`アクションが使います。有効な場合は`auto_bind = ["<role>"]`つきで`<config_dir>/mcp-<name>.toml`に書きます。無効なサーバーの保存は`auto_bind`を省くので、定義は残りますが次の起動で自動有効化しません。

選んだ`OCTOMIND_CONFIG_PATH`は、マージするディレクトリと、主な移行・保存のパスを決めます。読み込みを1ファイルに制限するものではありません。文字どおり`config.toml`という名前のファイルは引き続き最初になります。通常の変更は読み込んだパスに保存し、`config --upgrade`と表示するパスのラベルは標準の`<data>/config/config.toml`を使います。TOMLがなければ、読み込みは埋め込みの既定設定を作ります。既存のファイルは全体で必須項目を供給する必要があり、テンプレートに自動で重ねません。

分割設定には、次を`config.toml`の隣の`model-local.toml`に置きます：

```toml
[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## ルートの設定

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `version` | u32 | `41` | 設定のバージョン。変更しない。自動アップグレードに使う。 |
| `log_level` | string | `"info"` | ログの詳しさ：`"none"`、`"info"`、`"debug"` |
| `default` | string | `"assistant"` | 引数なしの`run`、`acp`、`server`の既定エージェント。下の注記を参照。 |
| `sandbox` | bool | `false` | `run`、`acp`、`server`の書き込みを制限。これらのコマンドは`--sandbox`も受ける。 |
| `telemetry` | bool | `true` | 利用テレメトリー。Octomind hubにサインインしていなければ匿名。実行ごとに`OCTOMIND_TELEMETRY`で上書きし、それより前に`DO_NOT_TRACK=1`が優先。正確な項目一覧は[テレメトリー](04-environment-variables.ja.md#テレメトリー)を参照。 |
| `commit_attribution` | string | `"Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"` | ユーザーが帰属について別に指示しない限り、エージェントが書くコミットに付けるGitのtrailer。`""`はtrailerもシステムプロンプトの指示もなし。 |

> **`default`の値について：** `"assistant"`は組み込みの既定tap `muvon/tap`(GitHubのリポジトリ`github.com/muvon/octomind-tap`に解決)が提供する**tapエージェント**で、この設定ファイルで定義するロールでは*ありません*。グローバルのアシスタントです。名前はまずローカルの`[[roles]]`で解決するため、tapエージェントと同名のローカルロールが優先します。そうでなければその名前のtapエージェントを起動します。値はタグで、namespaceの基本エージェントは`<namespace>`、非公開tapのバリアントは`<namespace>:<variant>`です。`<namespace>:default`は基本エージェントです。

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"
```

## 性能と上限

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `mcp_response_tokens_threshold` | usize | `20000` | MCP応答トークンの厳密な上限。超えると応答を切り詰める。ACPの埋め込みテキストリソースとファイルリンクの、プロンプトごとの共有予算でもある。`0`は無制限。 |
| `max_session_tokens_threshold` | usize | `300000` | 全コンテキストの安全上限。モデルのコンテキストウィンドウから出力の予約を引いた値でさらに制限する。`0`はこの設定上限をなくすが、モデルの上限は残る。最大`2,000,000`。回復できない超過はプロバイダーへのリクエストの前にエラー。 |
| `cache_keepalive_enabled` | bool | `false` | セッションが返答や長いツール実行を待つ間、pingでプロンプトキャッシュを温める。間隔は最新のキャッシュマーカーのTTLの0.9倍(5分の会話キャッシュでは270秒)。各pingはキャッシュの事前ウォーム(`max_tokens: 0`、キャッシュ読み取りのみ、出力なし)。待ちごとのping数は、モデルの価格と、セッション自身の待ち(返答、バックグラウンド作業、ツール実行を別々に学習)をもとに算出する。上限は`(cache_write − cache_read) / cache_read × 末尾の割合`回で、ある種類の待ちを3回計測するまでは2回まで、さらにその種類で観測した最長の待ち時間も超えない。分かっている予定の起床は費用に見合えば橋渡しする。次のリクエストが会話を圧縮や切り詰める場合はpingを送らず、キャッシュにヒットしなかったpingや、レート制限されたpingがあると、keepaliveは停止する。`/info`が送ったpingの数、費用、直近の予算を報告する。keepaliveの方針があるプロバイダーだけがpingされる。`octohub:`(>= 0.16.3)経由では、hubは会話を提供したレーンのプロバイダーに方針がある場合にだけ、そのレーンを事前ウォームする。 |

```toml
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false
```

## ユーザーインターフェース

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `enable_markdown_rendering` | bool | `true` | AIの応答をmarkdown描画で整形して表示。 |
| `markdown_theme` | string | `"default"` | テーマ：`"default"`、`"dark"`、`"light"`、`"ocean"`、`"solarized"`、`"monokai"` |
| `max_session_spending_threshold` | f64 | `0.0` | 前回承認したチェックポイント以降に使ったUSD。対話CLIは続けるかを尋ね、パイプ/ACP/WebSocketは拒否する。`0.0`は無制限。 |
| `max_request_spending_threshold` | f64 | `0.0` | リクエストの利用額の上限。超えると実行を止める。`0.0`は無制限。 |
| `max_identical_rounds` | usize | `10` | 暴走するツールループの強制停止：新しい結果が最後に出て以降、すでに見た呼び出しと結果を繰り返すツールラウンド(直前のラウンドの再現か、数個の循環)がこの回数連続すると、次のモデルリクエストの代わりに通知でターンを終える。`0`は無効。ファイルで必須。バージョン32のアップグレードが、以前の`supervisor.max_identical_rounds`の値で追加する。 |

```toml
enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
```

## 機能の自動有効化

| 項目 | 型 | 既定 | 説明 |
|---|---|---|---|
| `auto_capabilities` | bool | `true` | ユーザーメッセージでの機能の自動有効化を有効にする。無効にすると手動の`capability(action="enable")`呼び出しが必要。 |

```toml
# Root keys must precede the first table header.
auto_capabilities = true
```

## `plugins`

プラグインは、エージェントのループに参加する別のプログラムです。Octomindは決まった時点(セッション開始、各プロンプト、ツール呼び出しの前後、ターン終了など)でイベントを送り、返された効果を適用します。一覧は任意で、ないか空なら単純なエージェントのループです。起動とスーパーバイザーの方法は[プラグイン](../usage/14-supervisor.ja.md)を参照してください。

同梱の`config-templates/default.toml`は`plugins = []`です。**新しい**設定(初回の実行か`octomind config`で作成)は、Besydrの1項目を列挙します(ルートキーは最初のテーブル見出しより前が必要なのでインライン配列)：

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

`besydr`がインストールされていない場合、octomindは初回の使用時に項目が指定する署名済みリリースからダウンロードし、自動では更新しません。使わずに動かすには、項目に`enabled = false`を設定するか削除してください。分割設定ファイルなどでは、項目を`[[plugins]]`テーブルとしても書けます。

| 項目 | 型 | 既定 | 説明 |
|---|---|---|---|
| `name` | string | 必須 | 通知とログで使う一意の名前。重複は検証エラー。 |
| `type` | enum | 必須 | `"stdio"`(octomindがプログラムを起動し標準入出力で通信)、`"socket"`(ローカルのunixソケット。Windows未対応)、`"http"`(octomindが各メッセージをURLにPOST)。 |
| `command` | string | なし | 起動するプログラム。`stdio`で必須。`socket`では`path`に応答がないときだけ起動。 |
| `args` | string array | `[]` | `command`の引数。 |
| `path` | string | なし | ソケットのパス。`socket`で必須。 |
| `url` | string | なし | `http://`か`https://`で始まるエンドポイント。`http`で必須。 |
| `headers` | string map | `{}` | `http`の追加リクエストヘッダー。値は`{{ENV:KEY}}`に対応。 |
| `enabled` | bool | `true` | `false`にすると項目を残してプラグインを起動しない。 |
| `roles` | string array | `[]` | プラグインを適用するロール。空はすべて。項目は実行中エージェントのタグに完全一致するか、そのnamespaceを指すので、`developer`は`developer:acme`も含む。 |
| `timeout_seconds` | u64 | なし | プラグインから何も聞こえない状態でイベントの回答を待つ上限秒、`1`〜`3600`。プラグインはイベントごとにその時間を宣言する(宣言しないイベントとハンドシェイクは30秒)。これを設定すると小さい方を適用。 |
| `install_manifest` | string | なし | 署名済みリリースマニフェストの`https://` URL。`command`が未インストールのとき、octomindはそこからこのマシン用のプログラムをダウンロード。`stdio`と`socket`のみで、`command`と`install_key`が必要。 |
| `install_key` | string | なし | マニフェストの署名に必要なEd25519公開鍵(32バイトのbase64)。`install_manifest`が必要で、片方だけは無効。 |

項目の未知のキーは拒否します。プラグインが起動できないか応答しないとき、octomindはそれなしで続けて通知します。失敗または応答なしのイベントが3回連続すると、プラグインを30秒停止してから再試行します。再試行に失敗するたびに停止時間は倍になり、最長10分です([失敗](../integration/05-plugins.ja.md#失敗)を参照)。Besydr自身の設定はここではなくBesydrの設定ファイルにあります。[Besydrの設定](https://besydr.com/docs/configuration)を参照してください。

## `[model]`

完全なメインモデルのプロファイルと継承の基準です。永続のロールと圧縮のプロファイルは同じ項目を使い、名前だけのtapやワークフローの上書きは継承したパラメーターを保ちます。

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `name` | string | `"octohub:auto"` | プロバイダー修飾のモデル識別子 |
| `reasoning_effort` | enum | `"medium"` | `"none"`、`"low"`、`"medium"`、`"high"`、`"xhigh"`、`"max"`。`"none"`は推論を求めず、切り替えのあるプロバイダー(Alibaba、DeepSeek、Z.AI、OpenRouter、OpenAI)では思考を切る。出力が判断ではなく要約の`[compression.model]`の既定 |
| `max_tokens` | u32 | `32768` | 最大出力トークン。`0`はプロバイダーの動作 |
| `max_retries` | u32 | `1` | プロバイダーの再試行回数 |
| `retry_timeout` | u64 | `30` | 指数バックオフの基準秒 |
| `request_timeout_seconds` | u64 | `300` | HTTP/WebSocketのリクエスト試行ごとの総締め切り。`0`は無効 |
| `stream_timeout_seconds` | u64 | `0` | SSE/WebSocket応答の無活動の上限。`0`は無効。総締め切りは延ばさない |
| `request_transport` | enum | `"websocket"` | `"websocket"`か`"http"`。`octohub:`と`chatgpt:`のモデルにだけ適用し、他は無視。ファイルで必須。v26の移行が`"websocket"`として追加 |

`request_transport`は、それを継承する圧縮の呼び出しを含め、すべての`octohub:`と`chatgpt:`のモデル呼び出しに適用します。使わないには`request_transport = "http"`を設定します。WebSocketのエラーは黙ってHTTPに戻ったりリクエストを再送したりしません。ライブラリは既存のOctohub HTTP(S)ベースURLからOctohubのWebSocket URLを導き、非公開のホストとポートを保つので、別のエンドポイント設定は不要です。

ChatGPTのWebSocket呼び出し：受け取った各応答イベントやping/pongは無活動タイマーをリセットし、セッションの接続を待つ時間は消費しません。接続の確立には別の締め切りがあります。

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
stream_timeout_seconds = 0
request_transport = "websocket"
```

## `[capabilities]`

機能名からプロバイダー上書きへの対応です。tapエージェントが特定の機能を別のプロバイダーに向けるのに使います。

```toml
[capabilities]
codesearch = "octocode"  # uses capabilities/codesearch/octocode.toml
```

型：文字列から文字列への対応、既定`{}`。各キーはtapの`capabilities/`ディレクトリ内のプロバイダーTOMLファイルに対応します。

## `[taps]`

tapエージェントのタグからモデル名への、文字列同士の対応で、既定`{}`です。キーはタグ(`"acme:reviewer"`)かnamespace(`"acme"`。基本エージェントと、独自キーのないすべてのバリアント)で、完全なタグがnamespaceより優先します。`name`だけを変え、他のパラメーターは独立したロールの上書きの前にメインプロファイルから来ます。

```toml
[taps]
"developer" = "ollama:glm-5.3"
"assistant" = "openai:gpt-5.6-luna"
```

**優先順位(上ほど優先)：** 明示的な実行時の上書き > 有効なロールの`[roles.model]` > tap名の対応 > `[model]`。

1. `--model` CLIフラグ(指定時)
2. エージェントのロール/マニフェストが宣言する`model`(`developer`ならマニフェストのロールモデル)
3. メインの`[model]`プロファイル。一致するtapの対応があれば`name`を置き換える

`[taps]`はtapエージェントにだけ適用します。単純なロールは`[roles.model]`を`[model]`に直接解決します。

## `[[roles]]`

tapが提供するエージェントを上書きや拡張する独自ロールを定義します。

| 項目 | 型 | 必須 | 説明 |
|-------|------|----------|-------------|
| `name` | string | はい | ロールの識別子(例：`"developer"`、`"assistant"`) |
| `system` | string | はい | システムプロンプト。テンプレート変数に対応。 |
| `welcome` | string | はい | セッション開始時の歓迎メッセージ。テンプレート変数に対応。バナーなしは`""`。 |

同梱のロール項目は下のとおりです。既定の`system`の全文はリンク先のテンプレートにあります。この3項目はどれもモデルの上書きを宣言しません。`system`と`welcome`は必須の文字列で、新しいロールの汎用の既定はありません。

| 名前 | 既定のsystemの目的 / welcome | 既定の`server_refs` | 既定の`allowed_tools` |
|---|---|---|---|
| `task_refiner` | ユーザーの実際の依頼を洗練する。welcomeは`""`。 | `[]` | `[]` |
| `task_researcher` | 焦点を絞ったコンテキストを集める。welcomeは`""`。 | `["filesystem"]` | `["view"]` |
| `reduce` | 設計の経緯を保つ。welcomeは`""`。 | `[]` | `[]` |

### `[roles.model]`

ロールの任意の部分的なモデルプロファイルです。省いた項目はすべて`[model]`の値を継承します。下の例は名前とeffortだけを変えます。

### `[roles.mcp]`

ロールのMCP設定です。テーブル全体を省くと空の一覧になり、テーブルがある場合は両方の一覧が必須です。同梱の値は上のとおりロールによって異なります。

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `server_refs` | string[] | `[]` | このロールで有効にするMCPサーバー名 |
| `allowed_tools` | string[] | `[]` | ツールアクセスのパターン。空はすべて。ワイルドカード対応：`"core:*"`、`"filesystem:view"` |

```toml
[[roles]]
name = "assistant"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Ready to code. Working in {{CWD}} (Role: {{ROLE}})"

[roles.model]
name = "openai:gpt-5.6-sol"
reasoning_effort = "high"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

## `[mcp]`

グローバルのMCP(Model Context Protocol)設定です。

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `allowed_tools` | string[] | `[]` | すべてのロールと、セッション中に有効にするすべてのサーバーに対する、ツールの外側の上限。許可されたツールがないサーバーは起動しない。空は制限なし。 |
| `code_mode` | bool | `true` | オン：外部MCPツール(stdio/http)はツール定義としてモデルに送らない。組み込みの`code`ツールがシグネチャで一覧し、ロールの権限に関係なくすべてのセッションで、モデルがスクリプトから呼ぶ。オフ：すべてのツールをツール定義として送り、`code`ツールはない。 |
| `async_yield_seconds` | integer | `0` | MCPサーバー、プロジェクトのツール、`code`の呼び出しを、完了を待たずにそのラウンドへ応答するまで実行させておく秒数。呼び出しはセッションのジョブとして続き、結果は終了時にモデルに届く。`0`は無効：呼び出しは返るまでターンを保ち、セッションの呼び出しが返すサーバータスクはどちらでもバックグラウンドジョブとして実行する。[長時間のツール呼び出し](../usage/07-mcp-tools.ja.md#長時間のツール呼び出し)を参照。 |
| `async_max_wait_seconds` | integer | `600` | 1回の`wait`呼び出しが実行中の呼び出しの結果を待つ最長の秒数(1〜86400)。`async_yield_seconds`が`0`でないときだけ読む。 |

### `[[mcp.servers]]`

MCPサーバーの定義です。`builtin`、`http`、`stdio`の3種類に対応します。

**組み込みサーバー**(テンプレートで宣言。ロールの参照か正確な`auto_bind`で有効化し、外部プロセスはない)：

| サーバー | ツール | 説明 |
|--------|-------|-------------|
| `core` | `recall`(attentionかガバナンスが有効な場合) | セッション記憶の取得。ガバナンスは既定でオン |
| `orchestration` | `tap`、`schedule`、`monitor` | 委任、予約メッセージ、イベントストリームの監視 |
| `runtime` | `mcp`、`skill`、`capability` | セッション中のサーバー、スキル、機能の変更 |

> **`filesystem`はここで宣言しません。** octofsを使う外部の`stdio`サーバーで、tapの機能が提供します。ツールの可否はインストール済みの外部サーバー次第です。`/mcp full`がインストール済みサーバーの正式なスキーマを表示します。

### サーバー共通の項目

| 項目 | 型 | 必須 | 説明 |
|-------|------|----------|-------------|
| `name` | string | はい | 一意のサーバー識別子 |
| `type` | string | はい | `"builtin"`、`"http"`、`"stdio"` |
| `timeout_seconds` | u64 | はい | 操作ごとのタイムアウト。ツール呼び出しの進捗がこのアイドルの締め切りをリセットし、ユーザーがMCPのelicitationに回答する間は保たれる(テンプレート：30) |
| `tools` | string[] | はい | ツールフィルター。空はすべて。`"github_*"`などのワイルドカード対応。 |
| `auto_bind` | string[] | いいえ。なし | このサーバーを自動で含める正確なロール名。 |

### HTTPサーバーの項目

| 項目 | 型 | 必須 | 説明 |
|-------|------|----------|-------------|
| `url` | string | はい | サーバーのエンドポイントURL |
| `headers` | string map | いいえ。`{}` | すべてのリクエストで送るヘッダー。値は`{{ENV:KEY}}`プレースホルダーに対応。`Authorization`ヘッダーを設定するとOAuth検出を無効化。 |

> **認証：** bearerトークンやAPIキーには静的な`Authorization`ヘッダーを設定します。ない場合、OctomindはMCP Authorization Discovery(RFC 9728)を使い、CIMD/DCRで登録してPKCEで認証します。

### Stdioサーバーの項目

| 項目 | 型 | 必須 | 説明 |
|-------|------|----------|-------------|
| `command` | string | はい | 実行するファイル |
| `args` | string[] | はい | コマンドの引数。なければ`[]` |
| `env` | string map | いいえ。`{}` | 子の環境の項目。値は`{{ENV:KEY}}`プレースホルダーに対応 |
| `cwd` | string | いいえ。なし | 子の作業ディレクトリ。省くとOctomindの作業ディレクトリを継承(プラグインはルートを設定できる) |

テンプレートは`core`、`runtime`、`orchestration`を宣言し、各々`type = "builtin"`、`timeout_seconds = 30`、`tools = []`です。HTTP/stdioの項目はコメントの例で、有効な既定ではありません。タイムアウトは1〜3600秒です。自動バインドされたサーバーは、マージしたロールで`server_refs`と、制限がある場合は`server:*`の許可も得ます。`.agents/tools/`の実行ファイルもツールになります。そのためのサーバーを宣言する必要はありません。

```toml
[mcp]
allowed_tools = []
code_mode = true

[[mcp.servers]]
name = "search"
type = "http"
url = "http://localhost:9000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]

[[mcp.servers]]
name = "files"
type = "stdio"
command = "octofs"
args = []
env = { PROJECT_LABEL = "demo" }
cwd = "."
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

HTTPの例は稼働中のエンドポイントと`MY_MCP_TOKEN`が、stdioの例は`octofs`のインストールが必要です。実際に有効になっているツールは、セッション内で確認します：

```text
/mcp full
```

## `[[hooks]]`

ペイロードをスクリプトに渡し、出力をセッションに注入するwebhookのHTTP待ち受けです。

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `name` | string | 必須 | 一意のフック識別子 |
| `bind` | string | 必須 | HTTPサーバーのアドレス(例：`"0.0.0.0:9876"`) |
| `script` | string | 必須 | 実行可能スクリプトのパス |
| `timeout` | u64 | `30` | スクリプトのタイムアウト秒(1〜3600) |

```toml
[[hooks]]
name = "github-push"
bind = "0.0.0.0:9876"
script = "/tmp/octomind-hook.sh"
timeout = 30
```

テンプレートで有効なフックはありません。例を試すには、スクリプトを作り、上のTOMLを追加してから起動してペイロードを送ります(最後のコマンドは別のターミナル)：

```bash
printf '#!/bin/sh\ncat\n' > /tmp/octomind-hook.sh
chmod +x /tmp/octomind-hook.sh
echo "Wait for webhook messages" | octomind run --name hooks-demo --daemon --format jsonl --hook github-push
curl --data 'Summarize the current task status' http://127.0.0.1:9876/
```

## `[[commands]]`

`/run <name>`で起動する独自のセッションコマンドです。各項目はACPでロールに委任します。実際のモデル、システムプロンプト、MCPの設定はここではなく`[[roles]]`にあります。`name`は`/run`の後に入力する語です。必須の`input_mode` / `output_mode` / `output_role`を含む項目は下の表を参照してください。

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

テンプレートは上の`reduce`コマンドだけを同梱します。既存のセッション内で実行します：

```text
/run reduce
```

> **多段階のAIワークフロー**は、この設定では定義しなくなりました。外部CLIの`octomind workflow <file.toml>`を使います。[doc/usage/09-workflows.md](../usage/09-workflows.ja.md)を参照してください。

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `name` | string | 必須 | コマンド名。`/run`の後に入力 |
| `description` | string | 必須 | 人が読む説明(helpとMCPで使う) |
| `command` | string | 必須 | 実行するACPコマンド：`"octomind acp <role_name>"`(セッションのプロセス内で提供)か、stdioでACPを話す別のプログラム(子プロセスで起動) |
| `workdir` | string | `"."` | 作業ディレクトリ(セッションの作業ディレクトリ基準)。唯一の任意項目。 |
| `input_mode` | string | **必須** | 入力の渡し方：`"last"`、`"all"`、`"summary"` |
| `output_mode` | string | **必須** | 出力がセッションに与える影響：`"none"`、`"append"`、`"replace"`、`"last"`、`"restart"` |
| `output_role` | string | **必須** | 出力メッセージのロール：`"assistant"`、`"user"` |

> `input_mode`、`output_mode`、`output_role`には**既定がなく**、どれかを省くと設定の読み込みが失敗します。任意は`workdir`だけです。

## 古いエージェントの移行

バージョン36は標準の`[[agents]]`の例を削除します。独自のACPコマンドと同期のツール返却には自動の対応がありません。コマンドと作業ディレクトリを残し、呼び出し側を移行してから項目を削除してください。tapの権限は自動で追加されません。ロールによる委任は[tapロール](../use-cases/05-multi-agent-delegation.ja.md)を参照してください。

## `[[prompts]]`

`/prompt <name>`で使う再利用可能なプロンプトテンプレートです。

| 項目 | 型 | 必須 | 説明 |
|-------|------|----------|-------------|
| `name` | string | はい | プロンプトの識別子 |
| `description` | string | いいえ | `/prompt`の一覧に出る任意の説明 |
| `prompt` | string | はい | セッションに注入する文章 |

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""
```

テンプレートは`review`、`explain`、`optimize`、`test`、`debug`を同梱し、各々の説明とプロンプト文は[default.toml](../../config-templates/default.toml)にあります。`name`と`prompt`に汎用の既定はありません。`description`は省くとなしです。文章は変数置換なしでそのまま注入します。

```text
/prompt review
```

## `[skills]`

スキルの自動有効化と検証です。

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `auto_activation` | bool | `true` | 宣言型のルールによる有効化(ユーザーメッセージごとに確認) |
| `activation_advice` | bool | `true` | 何も有効化されず、モデルが`skill`ツールを使える場合に、関連するスキルを提案する |
| `auto_validation` | bool | `false` | アシスタントのターン終了でvalidateスクリプトを実行 |
| `activation_timeout` | u64 | `3` | 予約。ルールはプロセス内で評価(タイムアウト不要) |
| `validation_timeout` | u64 | `60` | validateスクリプトごとの秒数。`0`は無制限 |
| `max_retries` | u32 | `3` | 諦めるまでのスキルごとの検証の最大再試行 |

```toml
[skills]
auto_activation = true
activation_advice = true
auto_validation = false
activation_timeout = 3
validation_timeout = 60
max_retries = 3
```

> **`auto_validation`の範囲：** このフラグは`SKILL.md`ファイル内で宣言した`validate`スクリプトだけを制御します。`.agents/guardrails.toml`の別のガードレール`[[validator]]`の仕組みは制御**しません**。そのターン終了の検証器は、この設定に関係なく実行します。

## `[timing]`

`/report`の人の時間と労力の推定の個人ごとの調整です。既定は出発点の推測で、モデル、その出どころ、調整手順は[人の時間と労力](../usage/05-sessions.ja.md#人の時間と労力)を参照してください。読む、レビューする、入力する速度と、フラグの閾値は設定ではなく[timing.rs](../../src/session/timing.rs)の固定の研究値です。

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `think_overhead_min` | f64 | `1.5` | 各ターンの読む時間と入力時間の推定に足す思考時間(分) |
| `deliberation_factor` | f64 | `2.0` | 入力前の実働時間の上限。ターンの推定の倍数 |
| `attention_window_min` | f64 | `30.0` | 最後の入力後、エージェントの実行が待ち時間に数えられる分数 |
| `review_weight` | f64 | `2.0` | コードを読む1分あたりの労力。対話、仕様作成、動作確認(重み1)に対する値 |
| `wait_weight` | f64 | `0.25` | 付き添いの待ち1分あたりの労力 |
| `switch_cost_dhe` | f64 | `0.05` | 並行セッションの切り替え1回の労力(DHE) |

```toml
[timing]
think_overhead_min = 1.5
deliberation_factor = 2.0
attention_window_min = 30.0
review_weight = 2.0
wait_weight = 0.25
switch_cost_dhe = 0.05
```

スキーマバージョン20より前の設定は、アップグレードでこの節を得ます。すでにある値は保ちます。

## `[compression]`

自動コンテキスト圧縮の仕組みです。

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `knowledge_retention` | usize | `25` | 圧縮をまたいで保持する重要な知識の最大項目数 |
| `analysis_findings_max_tokens` | usize | `6000` | 保持する分析結果の厳密なトークン予算。`0`は保持を無効化 |
| `threshold` | usize | `120000` | 自動圧縮の基準の発火点(トークン)。`0`は自動の確認を無効にし、`/done`は引き続き強制圧縮できる |
| `idle` | bool | `true` | プロバイダーのプロンプトキャッシュの期限が切れた後にメッセージを送ると、費用計算で得になる場合は先に圧縮する |
| `plan` | bool | `true` | プラグインがタスクの完了を確認し、別の計画タスクが残っていれば、通常の費用と安全の確認の下で早めの折りたたみを1回検討 |

発火点は長いターンの中で適応します。圧縮するたびに幾何学的に上がり(使える上限の下で制限)、次のユーザーのメッセージでリセットされます。そのため圧縮は`threshold`を超えても待つことがあります。

> **深さは設定ではなく計算します。** 圧縮が対象になると、各圧縮の深さは、実測のセッションの増加率とコンテキスト上限(`max_session_tokens_threshold`(性能と上限を参照)とセッションのモデルの使えるコンテキストウィンドウの小さい方)から周期ごとに導きます。導かれる比は常に[2.0, 16.0]です。

### `[compression.attention]`

圧縮に関する任意のPACT式の記録管理です。各証拠の出どころを記録し、現在のタスクの状態を保護します。

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `enabled` | bool | `false` | 由来のラベル付き因果の証拠の選択と描画を有効化 |
| `validator` | bool | `true` | 折りたたんだ単位の帰属が不正な任意の圧縮を拒否 |
| `telemetry` | bool | `true` | 内容を含まない圧縮の判断記録を可逆アーカイブの隣に保存 |

### `[compression.attention.governance]`

| 項目 | 型 | 既定 | 説明 |
|---|---|---|---|
| `enabled` | bool | `true` | ランタイムが持つタスクの固定と有効な最前線を圧縮の前後で保持。 |
| `verify_hash` | bool | `true` | 圧縮の確定前にガバナンスのハッシュを確認。 |

```toml
[compression.attention]
enabled = false
validator = true
telemetry = true

[compression.attention.governance]
enabled = true
verify_hash = true
```

スカラーの`[compression]`キーは、入れ子の`[compression.attention]`と`[compression.model]`の見出しより前に置いてください。TOMLは後のスカラーを直近の入れ子テーブルに割り当てます。

### `[compression.model]`

圧縮の判断と要約の生成に使うモデルです。

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `name` | string | `"octohub:auto"` | 圧縮のモデル名 |
| `reasoning_effort` | enum | `"none"` | 思考の強さの上書き。圧縮は判断ではなく要約を作るため、同梱の既定は対応する場合に推論を無効化 |
| `max_tokens` | u32 | `32000` | 判断+要約の最大トークン |
| `max_retries` | u32 | `1` | 再試行回数 |
| `retry_timeout` | u64 | `30` | 再試行の待ちの基準(秒) |
| `request_timeout_seconds` | u64 | `300` | HTTP/WebSocketのリクエスト試行ごとの総締め切り。`0`は無効 |
| `stream_timeout_seconds` | u64 | `0` | SSE/WebSocket応答の無活動の上限。`0`は無効。総締め切りは延ばさない |
| `request_transport` | enum | `"websocket"` | `"websocket"`か`"http"`(octohubとchatgptのみ) |

```toml
[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
idle = true
plan = true

[compression.model]
name = "octohub:auto"
reasoning_effort = "none"
max_tokens = 32000
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

## テンプレートの有効な設定にない解析項目

テンプレートでは設定していませんが、Octomindは下の項目も読み込みます。`role_map`、`runtime_output_mode`、`working_directory`、`config_path`は実行中にOctomind自身が埋めるもので、TOMLでは設定できません。

| パス | 型 | 省いた場合 | 意味 |
|---|---|---|---|
| ルートの`system` | 任意の文字列 | なし | 古いシリアル化したプロンプト。セッションのプロンプトは引き続きロールから来る。テンプレートのコメントにだけ記載。テーブルより前に置く。 |
| `roles.model` | 部分プロファイルかモデル文字列 | メインのプロファイルを継承 | すべての`[model]`項目を受け付ける。テンプレートのロールは省略。 |
| `mcp.servers.auto_bind` | 任意の文字列配列 | 自動バインドなし | 完全一致のロール/タグでの有効化。 |
| Stdioの`mcp.servers.env` | string map | `{}` | 子の環境の上書き。 |
| Stdioの`mcp.servers.cwd` | 任意の文字列 | 作業ディレクトリを継承 | 子プロセスのディレクトリ。 |
| `commands.workdir` | string | `"."` | セッションの作業ディレクトリ基準の実行ディレクトリ。 |
| 古い`compression.decision` | 部分プロファイル | `compression.model`がない場合だけ使う | 読み込みの正規化が`[compression.model]`に対応付け、入れ子の`model`文字列は`name`になる。 |
| ルート/ロールの古い平らなモデル項目 | `[model]`と同じパラメーター型 | 入れ子プロファイルの穴を埋める | `reasoning_effort`、`max_tokens`、`max_retries`、`retry_timeout`、`request_timeout_seconds`、`stream_timeout_seconds`、`request_transport`。 |
| `registry.cache_ttl_hours` | u64 | `24` | マニフェストの更新間隔。下で説明。 |
| `registry.tap`、`registry.ref` | string | 必須。テンプレートが設定 | 組み込みtapと提供するそのリビジョン。下で説明。 |

ルートの`model`文字列と歴史的な平らなモデルパラメーターは、移行と正規化の入力で、バージョン12の出力形式ではありません。`[model]`を使ってください。`src/config/providers.rs`の`ProvidersConfig`/`OpenRouterConfig`互換型は、読み込む`Config`の項目ではなく、TOMLの認証情報の保存を有効にしません。

`temperature`、`top_p`、`top_k`は設定バージョン34から非推奨です。読み込み時に無視して非推奨と報告します。`octomind config --upgrade`が削除し、後のリリースで廃止します。

## `[registry]`

tapから取得したエージェントマニフェストのキャッシュを制御します。レジストリの供給元自体は`octomind tap <user/repo> [path]`と`octomind untap <user/repo>`で管理します。

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `cache_ttl_hours` | u64 | `24` | 取得したtapマニフェストを再確認せずキャッシュする時間。 |
| `tap` | string | なし。必須。テンプレートは`"muvon/tap"`を設定 | 組み込みtap(`user/repo`形式)。`octomind tap`で追加したtapの後に常に読み込み、そのコマンドで追加や削除はできない。 |
| `ref` | string | なし。必須。設定テンプレートが設定 | 提供する組み込みtapのブランチ、タグ、コミット。自分で追加したtapは既定ブランチに従う。Octomindはどちらのキーにも組み込みの予備を持たず、設定のアップグレードが書く。 |

取得したマニフェストは`<data>/agents/<tag>.<source>.toml`にキャッシュします。バリアントのタグの`:`は`_`と書き、`<source>`はtapで、組み込みtapは`ref`も含みます。TTL内はキャッシュしたマニフェストをすぐ提供します。TTLを過ぎた後もキャッシュを使い、最新版はバックグラウンドで取得します。レジストリの動作は[Tapシステム](../integration/04-tap-system.ja.md)を参照してください。

```toml
[registry]
cache_ttl_hours = 24
tap = "muvon/tap"
ref = "<branch|tag|commit>"
```

## ガードレール(`.agents/guardrails.toml`)

この別のプロジェクトファイルは`src/config/guardrails.rs`が解析し、これらのキーはメイン設定には属しません。各テーブルは任意の配列で、既定は空です。完全な運用ガイドとスクリプトの例は[ガードレール](../usage/18-guardrails.ja.md)にあります。

| テーブル | 必須キー(string) | 任意キー(型、既定) | 意味 |
|---|---|---|---|
| `[[pipe]]` | `name`、`command` | `match`(正規表現文字列、なし)、`when`(`first`/`any`、`any`)、`roles`(文字列配列、`[]`) | モデル前に入力を変換。 |
| `[[guard]]` | `match`、`message` | `has`(文字列か文字列配列、`[]`)、`when`(文字列配列、`[]`) | 機能/履歴の条件に従い一致するツール呼び出しを拒否。 |
| `[[hook]]` | `script` | `match`(対象文字列、なし)、`result`(正規表現文字列、なし)、`on`(`success`/`error`/`any`、`any`) | ツール結果を処理。 |
| `[[validator]]` | `name`、`script` | `match`(最後のメッセージの正規表現文字列、なし)、`when`(文字列配列、`[]`)、`roles`(文字列配列、`[]`) | アシスタントのターンを検証。 |

guardと検証器の`when`条件は`+target`(使われた)か`-target`(使われていない)を使います。ここでのロールフィルターは実行中エージェントのタグに完全一致するか、そのnamespaceを指します(`developer`は`developer:acme`を含む)。メイン設定のMCPの`auto_bind`は完全一致だけです。プロジェクトの`[[hook]]`は、メイン設定のHTTP待ち受けの`[[hooks]]`とは別です。

```toml
# .agents/guardrails.toml
[[guard]]
match = 'shell(command=^rm\s+-rf)'
message = "Recursive force deletion is blocked in this project."
```

## テンプレート変数

これらの変数は、プロンプトの展開時にロールの`system`と`welcome`の項目で置換します：

| 変数 | 説明 |
|----------|-------------|
| `{{CWD}}` | 現在の作業ディレクトリ |
| `{{ROLE}}` | 有効なロール名 |
| `{{DATE}}` | 現在の日付 |
| `{{SHELL}}` | ユーザーのシェル |
| `{{OS}}` | OS |
| `{{BINARIES}}` | 使えるバイナリツール |
| `{{GIT_STATUS}}` | Gitリポジトリの状態 |
| `{{GIT_TREE}}` | プロジェクトのファイルツリー |
| `{{README}}` | プロジェクトルートのREADME.mdの内容 |
| `{{CONTEXT}}` | プロジェクトのコンテキストのまとまり(README、Gitの状態、追跡ツリー) |
| `{{SYSTEM}}` | 現在のシステム情報(シェル、OS、作業ディレクトリ、バイナリ) |

> **`{{HOME}}`はここで置換しません。** `system`/`welcome`のプロンプトではなく、`octomind vars`コマンドの一覧でだけ解決します。ロールのプロンプトで`{{HOME}}`を使うと文字がそのまま残るので、絶対パスか`{{CWD}}`を使ってください。

```bash
octomind vars --preview
```

```toml
[[roles]]
name = "brief"
system = "Answer briefly. Working directory: {{CWD}}. Role: {{ROLE}}."
welcome = "Ready in {{CWD}}"

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind run brief
```

## よくある質問

- **上書きで項目が失われたのはなぜですか。** 同名の配列項目は前の項目全体を置き換えます。変更前にロール、サーバー、コマンド全体をコピーしてください。`[model]`などのスカラーテーブルは深くマージします。
- **ツールがないのはなぜですか。** ロールの`server_refs`、正確な`auto_bind`タグ、サーバーの`tools`、ロールの`allowed_tools`を確認してから`/mcp full`を調べます。テンプレートのロールの参照は外部サーバーをインストールしません。
- **圧縮の設定が無視されるのはなぜですか。** ルートの圧縮キーは入れ子テーブルの見出しより前が必要です。`[compression.model]`を使ってください。`[compression.decision]`は、現在のテーブルがない場合の古い読み込みの別名だけです。
- **短い設定が検証で拒否されたのはなぜですか。** 既存の設定は厳密で、組み込み既定への疎な重ね合わせではありません。完全なテンプレートから始め、必要なら分割してください。

## ソースの対応

既定値と長いプロンプト文：[default.toml](../../config-templates/default.toml)。読み込みとマージ：[loading.rs](../../src/config/loading.rs)、[merge.rs](../../src/config/merge.rs)。スキーマ：[config/mod.rs](../../src/config/mod.rs)、[model.rs](../../src/config/model.rs)、[roles.rs](../../src/config/roles.rs)、[mcp.rs](../../src/config/mcp.rs)、[plugins.rs](../../src/config/plugins.rs)、[layer_trait.rs](../../src/session/layers/layer_trait.rs)。

## 関連項目

- [CLIリファレンス](01-cli-reference.ja.md)
- [セッションコマンド](02-session-commands.ja.md)
- [環境変数](04-environment-variables.ja.md)
- [設定ガイド](../usage/03-configuration.ja.md)
