# トークン効率：LLMのトークン使用量と費用を減らす

このガイドでは、必要時に読み込む機能でツールのスキーマを絞り、セッションが送るコンテキストを確認して、LLMのトークン使用量を減らします。実行時の有効化、ツールの追い出し(読み込んだツールを再び外すこと)、これらの仕組みの限界を扱います。

## はじめに

ランタイムのツールを持つロールで開始し、現在の状態を確認してから、必要な機能を頼みます：

```bash
octomind run developer
```

```text
/mcp full
Use the capability tool to list the database tools available to this role.
```

機能はインストール済みのtapのまとまりです。任意のまとまりを読み込む数を減らすと、ツールのスキーマのコンテキストを減らせます。削減量は実際のスキーマによります。ロールの静的サーバーは実行時の追い出しの対象外です。

## 有効化を設定する

これらはルートレベルの設定です。既存の設定のどのTOMLテーブルよりも前に置いてください：

```toml
auto_capabilities = true
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
```

| 設定 | 同梱の既定 | 用途 |
|---------|----------------:|-----|
| `auto_capabilities` | `true` | リクエスト前に新しいユーザーの意図を機能のトリガーと照合 |
| `mcp_response_tokens_threshold` | `20000` | 個々のツール結果のコンテキストを制限 |
| `max_session_tokens_threshold` | `300000` | 設定上のセッションのコンテキスト上限。モデルの容量でも制限 |

履歴の圧縮は[圧縮](08-compression.ja.md)を参照してください。大きすぎるツール結果の要約はoctomindではなくBesydrプラグインが行います。[Besydrプラグイン](14-supervisor.ja.md)と[Besydrの仕組み](https://besydr.com/docs/mechanics)を参照してください。機能の追い出しは、以前の会話の文章を減らしません。

### 機能の構成

各機能は2種類のファイルです：

- **`config.toml`** — すべてのプロバイダーで共有する機能単位のメタデータ。**必須の**`triggers = [...]`配列(自動有効化と`discover`を動かす言い回し)と、**任意の**`domains = [...]`配列(読み込めるnamespace。namespaceは`:<variant>`を除いたエージェントタグ)を持ちます。`config.toml`がないか、空でない文字列の`triggers`配列がないと、機能は解決に失敗します。
- **`<provider>.toml`** — プロバイダー固有のMCPの配線：`[[mcp.servers]]`、`server_refs`、`allowed_tools`、`[deps]`。プロバイダー名は`[capabilities]`の設定マップ(`<name> = "<provider>"`)から取り、既定は文字列`default`なので、フォールバックのファイルは`default.toml`です。

トリガーは`config.toml`にあり、プロバイダーのファイルにはありません。たとえば自分のローカルtapで`project-tools/capabilities/project-read/config.toml`を作ります。まずディレクトリを作ります：

```bash
mkdir -p project-tools/capabilities/project-read
```

```toml
triggers = ["read project files", "inspect repository contents", "find the source file"]
domains = ["developer"]
```

PATH上にインストール済みの`octofs`実行ファイルでは、`project-tools/capabilities/project-read/default.toml`に次を書けます：

```toml
[roles.mcp]
server_refs = ["project-files"]
allowed_tools = ["project-files:view"]

[[mcp.servers]]
name = "project-files"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
```

ここの`[roles.mcp]`は機能のプロバイダーファイルのスキーマで、ユーザーの設定のロール宣言ではありません。これらのファイルを含むtapのディレクトリを登録してから、新しいセッションを開始します：

```bash
octomind tap myorg/project-tools ./project-tools
octomind run developer
```

名前の参照は、修飾なしの名前(`project-read`)、基本tapに固定(`octomind/memory-read`)、接続したtapの組織に固定(`myorg/project-read`)のいずれかです。その組織で最初に接続したtapが勝ちます。`[capabilities]`のプロバイダー上書きは、固定した参照でも修飾なしの名前を使います。例の`default.toml`プロバイダーを明示的に選ぶには：

```toml
[capabilities]
project-read = "default"
```

## `capability`ツール

組み込みの`runtime` MCPツールです。`runtime`サーバーは`mcp`、`skill`、`capability`を、`orchestration`は`tap`、`schedule`、`monitor`を持ちます。`core`は条件付きで`recall`を公開します。計画はツールではなくプラグインが持ちます([Besydrプラグイン](14-supervisor.ja.md)を参照)。

| アクション | 説明 |
|--------|-------------|
| `list` | インストール済みの全機能(現在のドメイン内)を表示。有効なものは印を付ける。 |
| `discover` | 意味検索：`intent="read project files"`はトリガーの類似度で機能を採点し、cosine 0.2の雑音の下限以下を除き、上位5件まで返す。 |
| `enable` | 機能のMCPサーバーを登録して接続する。以降のモデルリクエストでツールが使える。 |
| `disable` | 実行時の有効化とそのツールの追加を取り除く。共有と静的のサーバーは有効のまま。 |

`capability` MCPツールには呼び出しごとに引数オブジェクトを1つ渡します。enableとdisableの例は上のローカルの`project-read`機能を使います：

```json
{"action":"list"}
```

```json
{"action":"discover","intent":"read the project source files"}
```

```json
{"action":"enable","name":"project-read"}
```

```json
{"action":"disable","name":"project-read"}
```

`enable`と`disable`は冪等です。自動有効化と環境変数の事前読み込みはこの実行時レジストリを使います。スキルが宣言した機能は別のサーバー読み込みと参照カウントの経路を使い、directモード(`mcp.code_mode = false`、[LRUの追い出し](#lruの追い出し)を参照)の「有効な機能は4つまで」という上限は適用されません。LRUは、最も長く使っていないものから外す方式です。

**ドメイン。** 一覧、検出、新しい名前指定の有効化は、現在のセッションの*ドメイン*、つまり有効なロールのタグから`:<variant>`を除いた名前(例：`developer:acme`なら`developer`)に限定されます。`domains`が空でない機能は、そのドメインのロールにだけ見えます。空の一覧は汎用です。`list`と`discover`はドメイン外の機能を黙って除き、`enable`はそうした機能の有効化に**失敗します**(実行すべきロールを示すエラーを返します)。下の[ドメインの制限](#ドメインの制限)を参照してください。

### 「有効化」が実際に行うこと

解決した機能の`<provider>.toml`の各`[[mcp.servers]]`ブロックについて：

1. 機能の`allowed_tools`からサーバーごとのツールフィルターを計算します。namespaceの接頭辞(`playwright:*`)は取り除いて修飾なしの名前(`*`)にし、他のサーバー向けのパターンは捨てます。
2. サーバーがロールの**静的な**設定にすでにあるかで分岐します：
   - **すでに静的**(エージェントマニフェストの`capabilities = [...]`が起動時に持ち込んだ)：サーバーは動いているので再登録しません。代わりに`runtime_overlay::set_capability_extras`でロールのサーバーごとの有効フィルターを広げ、この機能が指定するツールをグローバルのツールマップに登録して振り分けられるようにします。サーバーはロールのものなので、追い出しで停止することはなく、この機能がオーバーレイで追加したツールだけを外します。
   - **完全に動的**(機能が実行時にサーバーを持ち込んだ)：動的レジストリに登録し、`dynamic::enable_server`が接続してツール一覧を取得し、フィルターを適用して結果のツールを登録します。
3. 機能は、`(server, tools)`の記録とともに有効な集合に記録します。`last_used`を記録するのはdirectモードだけです。

`[[mcp.servers]]`ブロックがなく、空でない`[deps].require`一覧を持つ機能はツールチェーンの機能です(例：`programming-nodejs`)。有効化は依存のインストーラーを実行することで、それ**が**有効化です。空のサーバー一覧で有効レジストリに追跡します。

## 決定論的な自動有効化

各ターンの前にモデルに「データベースツールは必要ですか」と尋ねると、メッセージごとに振り分けのターンを消費します。代わりにOctomindはユーザーのメッセージを埋め込み、各機能の`config.toml`の手書きのトリガーと照合します。振り分けのループにLLMはありません。

### 実行するとき

`prepare_for_api_call`内の、リクエスト準備中です(有効化自体には新しいユーザーの意図が必要です)：

```text
user message arrives
  → skill activation
  → optional input pipe
  → prepare_for_api_call
       ├─ compression check
       ├─ if config.auto_capabilities:    ← master toggle (default true)
       │     auto_activate_capabilities   ← here
       └─ system message caching
  → API call
```

`default.toml`の`auto_capabilities = true`がこの経路全体の主スイッチです。`false`にするとリクエスト前の自動の経路を無効にします。名前指定のenable、環境変数の事前読み込み、スキルが宣言した機能、明示的な`tap`の機能意図アクションは、別の有効化の経路のままです。最後のものは`tap` MCPツールでこの引数オブジェクトを受け付け、渡されたプロンプトに対してスキルと機能を評価します：

```json
{"action":"capability","prompt":"read the project source files"}
```

次の場合は何もせず黙って終わります：

- `config.auto_capabilities`が`false`(呼び出し全体が主スイッチで制御される)。
- セッションの最後のメッセージが新しいユーザーメッセージでない(ツールループの途中など)。
- 整えたユーザーメッセージの空白以外の文字が`MIN_INTENT_NON_WS_CHARS`(8)未満。`ok`や`do it`のような短い返事は、雑音の多い埋め込みになり、偶然に無関係なトリガーの閾値を超えうるため抑制します。
- ローカル埋め込みモデル(`muvon/octomind-embed`)がまだ準備できていない(初回はダウンロード中)。
- トリガーと必須の環境変数がそろう、対象の未有効な機能がない。
- ゲート条件を満たすスコアがない。

### 判断の方法

```text
1. Strip XML blocks (skill injections, <log> pastes, <instructions>, etc.)
   from the user message so pasted content does not drive matches.

2. Bail if the cleaned intent has < 8 non-whitespace chars.

3. Drop out-of-domain capabilities (current role's domain), then keep
   only inactive ones whose required environment variables are set.

4. Embed the (cleaned) intent once.

5. For each remaining capability:
     - Embed its triggers (cached by content hash; free after first turn).
     - Score = mean of top-3 cosines between intent and trigger vectors.

6. Margin gate:
     activate iff   top1 >= 0.68   AND   top1 - top2 >= 0.05.

7. On a hit, register + enable the capability's MCP servers directly.
   Subsequent model requests receive the changed tool surface.
```

| 定数 | 値 | 用途 |
|----------|-------|---------|
| `AUTO_ACTIVATE_THRESHOLD` | `0.68` | 自動有効化に必要な上位3件平均のcosineの最小値。 |
| `AUTO_ACTIVATE_MARGIN` | `0.05` | 1位と2位に必要な差。僅差の競合を誤って有効にしない。 |
| `AUTO_ACTIVATE_TOP_K` | `3` | 機能ごとに平均するトリガー数。上位K件の平均は1つの雑音を平滑化しつつ、作者の意図に沿うトリガーを評価する。 |

これらは`src/mcp/runtime/capability.rs`のコンパイル時定数で、振り分けの試験データは`src/mcp/runtime/capability_inline_tests.rs`にあります。

### 差が重要な理由

2つのデータベース機能がどちらも閾値を超えても、自信を持って選ぶには近すぎることがあります。差のゲートはその場合にシステムを**見送り**にします。区別する手がかりはユーザー(または後のターンで`capability(action="discover")`を使うエージェント)が与えます。

### 説明ではなくトリガーを使う理由

説明は人向けに書かれ、抽象的な分野の言葉になりがちです(「関係クエリ用のPostgreSQLアダプター」)。ユーザーのメッセージは具体的で動作的です(「本番のPostgresの遅いクエリを見たい」)。手書きの例のトリガー(「postgresデータベースを照会する」「遅いpostgresクエリをEXPLAIN ANALYZEする」「postgresのスキーマを見る」)はユーザーが入力する文に近いため、それらに対する上位K件平均のcosineのほうが、メッセージによく一致します。

## ドメインの制限

機能は`config.toml`で任意の`domains = [...]`を宣言できます。**セッションのドメイン**は有効なロールのタグのnamespaceで、`developer`エージェントとそのバリアントは`developer`ドメインで動きます。ルールは単純です：

- **空の`domains`** → 汎用。すべてのロールで使える(ファイルシステム系のユーティリティが典型)。
- **空でない`domains`** → セッションのドメインが一覧にある場合にだけ使える。

機能ツールはこれらの経路でドメインの絞り込みを適用します。スキルが宣言するサーバー読み込みは別の経路です：

- `capability(action="list")`と`capability(action="discover")`は、ドメイン外の機能を黙って除きます。
- 自動有効化は、トリガーを埋め込む*前*にドメイン外の機能を除くので、`developer`のメッセージが`medical`ドメインの機能を誤って有効にすることはありません。
- `capability(action="enable")`は、ドメイン外の機能に対して`Capability 'X' is bound to domains ["medical"]; current domain is 'developer'. Run the matching role (e.g. octomind run doctor) to access it.`のようなエラーで**失敗します**。
- `OCTOMIND_CAPABILITIES`の起動時読み込み(下記)も同じ`enable`の経路なので、同様に制限されます。

ドメインがまったく設定されていない場合(初期化の早い段階、セッション外のツール呼び出し)は、汎用の機能だけが残ります。「ドメイン制限のある機能には、既知のドメインの文脈が必要」という厳密な解釈です。

## LRUの追い出し

`mcp.code_mode = true`(既定)では、外部ツールは無効化かセッション終了までスクリプトのカタログに残ります。長いツール索引は`search_tools`つきのサーバー一覧にまとまり、別の機能を有効にしても追い出しません。

`mcp.code_mode = false`では、外部ツールは直接の定義として送ります。有効な集合の実行時機能の緩い上限は4つで、5つ目を有効にすると**最も長く使われていない**ものを無効にします。アイドルのタイマーはありません。

### 共有と静的のサーバー

機能は、重ならないツールフィルターでサーバーを共有できます。1つを無効にすると、その記録されたツール名を取り除き、参照されるサーバーは有効のまま残します。重なるツール名は、ツール単位の所有権の保証ではありません。

各`CapState`は`server_tools: Vec<(String, Vec<String>)>`を記録します。これは*この*機能が各背後のサーバーに登録した修飾なしのツール名の正確な一覧です。追い出し(と明示的な`disable`)は、有効な集合全体の参照カウントを計算します：

- **サーバーを無効化 = true** → ロールの静的な設定に*なく*、**かつ**他の有効な機能も参照していない。サーバーに無効の印を付け、関数キャッシュを消去し、記録したツールの登録を解除します。この経路はプロセスの即時終了を保証しません。
- **サーバーを無効化 = false** → 別の有効な機能がまだ参照している、**または**ロールの静的な設定で宣言されている。`TOOL_MAP`から**この機能の**ツールだけを外し、サーバーは有効のままでプロセスは動き続けます。

そのためロールの静的な設定にあるサーバーは、追い出しや`disable`で**停止されることはありません**(`kill = !static_owned && refcount == 0`)。機能は、ロールがすでに持つサーバーにオーバーレイのフィルターとツールマップの項目を加えただけで、その追加分が外れ、サーバーは有効のままです。

判断は(機能、サーバー)の組ごとで、1つのレジストリ書き込みロックの下で原子的に計算するため、参照カウントが中途半端な状態を見ることはありません。tapの作者は、大きな機能を焦点を絞った下位の機能(`filesystem` + `filesystem-edit`、`memory` + `memory-knowledge`、`codesearch` + `codesearch-structural` + `codesearch-graph`)に分けても、同じMCPサーバーのバイナリを指していて他のまとまりが参照するサーバーを保てます。

### 「最近使った」の意味

directモードでは、有効化後の振り分けで新しさを更新します：

- 外側の振り分け結果が`Ok(McpToolResult)`のすべての実行で、ツールが動的サーバーを持つ機能由来かを確認します。
- そうなら、最初に一致した機能項目の`last_used`を`Instant::now()`に更新します。
- ツールレベルのエラーも`Ok(McpToolResult { is_error: true, ... })`なので新しさは更新されます。外側のルーティングや実行の`Err`だけが更新を飛ばします。

更新はセッションの有効レジストリの走査です。共有サーバーの使用は最初に一致した項目を更新し、そのサーバーのすべての機能とは限りません。静的だけの振り分けは、この動的サーバーのフックを更新しません。

### 追い出しの順序

緩い上限で新しい実行時の有効化が来ると、レジストリは最も長く使われていない項目を1つ除き、静的サーバーのオーバーレイを消し、記録されたツールを無効にします。その後に新しい有効化が進みます。依存だけの有効化も同じ追い出しを使います。ツールの無効化は依存パッケージをアンインストールしません。

### 限界

- **上限未満では冪等。** `MAX_ACTIVE_CAPS`の枠がすべて埋まるまで、軽い無操作です。
- **1回の有効化で追い出しは1件。** 呼び出しの形(新しい有効化が自分の枠を作る)に合い、ループは不要です。
- **要求があるときだけ。** バックグラウンドのタイマーもアイドルの掃除もありません。4/4で使われずにいる機能は、5つ目の有効化がLRUを押し出すまで有効のままです。
- **失敗に耐える。** 1つのサーバーの無効化の失敗はログに記録しますが、新しい有効化を妨げません。最悪の場合、サーバーが有効のまま機能が有効な集合から外れます。有効化を拒否するよりも望ましい動作です。
- **静的サーバーは保護される。** ロールの静的設定で宣言されたサーバーは、参照カウント0でも追い出しや`disable`で終了させません。機能がオーバーレイで追加したツールだけを`TOOL_MAP`から外します。
- **起動時に読み込んだ機能は追跡しない。** 起動時にエージェントマニフェストから解決したものは、ロールの有効な設定にマージされ、通常のMCPサーバーとして動きます。LRUレジストリは実行時に有効化した機能だけを扱います。

## 運用の補足

- **ログ。** 自動有効化は`info`で記録します(`· capability auto-activated: 'X' (score 0.NN) — servers: [...]`)。追い出しは`info`で記録します(`capability LRU evicted: 'X' (N server-tool-group(s) processed)`)。埋め込みモデルの準備と黙った見送り(意図が短い、ドメイン外を含む)は`debug`で記録します。
- **インストール済みの確認。** `capability(action="list")`は現在のドメインで使えるものをすべて有効の印つきで表示します。`capability(action="discover", intent="read project files")`はドメイン内の機能をトリガーの類似度で順位付けし、0.2の雑音の下限以下を除いて5件まで返します。`discover`は埋め込みだけで、キーワードのフォールバックはないため、埋め込みモデルがまだダウンロード中ならエラーになります。
- **スキルは機能を引き込める。** スキルが宣言した機能は、実行時LRUの外の独自の参照カウントの経路でサーバーを読み込みます。[スキル](15-skills.ja.md#機能の自動読み込み)を参照。
- **起動時の強制読み込み。** `OCTOMIND_CAPABILITIES=project-read octomind run developer`は、指定した機能をセッション開始時に強制的に有効にします。カンマ区切りの各項目は、インストール済みの機能名か対応するtap修飾の参照である必要があります。あいまい、ツール名、プロバイダー名の解決はありません。有効化は環境とドメインの確認を通り、directモードではLRUも通ります。失敗は記録して飛ばします。
- **主スイッチ。** `auto_capabilities = true`(`default.toml`の既定)が自動有効化の経路全体を制御します。`false`にするとリクエスト前のその経路を無効にします。
- **`MAX_ACTIVE_CAPS = 4`** は`src/mcp/runtime/capability.rs`のコンパイル時定数です。directモードの実行時有効化の機能だけを制限し、公開するツールの正確な数は各サーバーの稼働中のスキーマによります。
- **次の一致で再有効化。** 追い出された機能は、次のユーザーメッセージや`enable`が求めればすぐ再有効化できます。追い出しは有効化とツールの状態を除くだけで、トリガーの埋め込みはキャッシュに残ります。

## トークン費用の感覚

directモードでは、各ターンが有効なツールの定義を運びます。コードモードでは、外部ツールはツールごとの定義を足すのではなく`code`の索引に入ります。

セッション中に状態と使用量を比べます：

```text
/mcp full
/usage
/info
```

これらは使えるツールと実測の使用量を示すもので、機能ごとの固定の節約量は予測しません。4件の緩い上限は、directモードでのセッションの実行時有効化の機能が対象で、すべてのツールではありません。静的サーバーとスキルが読み込んだサーバーは追加のツールを公開できます。

## よくある質問

**何も有効にならなかったのはなぜですか。** 具体的な依頼を使い、debugのスコアを確認し、ドメインと必須の環境変数を確認してください。僅差の一致は見送ります。既知の機能名を指定して明示的に有効にします。`discover`には埋め込みが必要ですが、`list`と名前指定の`enable`には類似度のスコアは不要です。

```text
/loglevel debug
Read the project source files using the project-read capability.
/mcp full
/loglevel info
```

**例の機能を事前に読み込むには。** 上のtapを登録した後：

```bash
OCTOMIND_CAPABILITIES=project-read octomind run developer
```

環境変数で読み込んだ機能が実行時LRUに数えられるのはdirectモードだけです。エージェントマニフェストの機能はロールの静的サーバーになります。

## 参照先(コードの対応表)

| 対象 | ファイル |
|---------|------|
| 有効レジストリ、追い出し、採点、自動有効化 | [src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) |
| ツール振り分けの更新フック | [src/mcp/mod.rs](../../src/mcp/mod.rs)(`try_execute_tool_call`の箇所) |
| 自動有効化の呼び出し箇所 | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs)の`prepare_for_api_call` |
| サーバーの有効化・無効化・登録解除 | [src/mcp/runtime/dynamic.rs](../../src/mcp/runtime/dynamic.rs) |
| 静的サーバーのフィルター拡張 | [src/config/runtime_overlay.rs](../../src/config/runtime_overlay.rs)の`set_capability_extras` |
| ドメインのゲート | [src/agent/registry.rs](../../src/agent/registry.rs)の`cap_available_in_domain`、[src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs)の`filter_caps_by_domain` |
| 埋め込みモデル | [src/embeddings/mod.rs](../../src/embeddings/mod.rs)(`muvon/octomind-embed`。octolib経由の内部ローカルモデル) |
| 機能のTOML解析(`config.toml` + `<provider>.toml`) | [src/agent/registry.rs](../../src/agent/registry.rs)の`read_capability_config`、`parse_capability_toml`、`list_all_capabilities` |
| 主スイッチと意図のゲート | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs)、[src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs)の`MIN_INTENT_NON_WS_CHARS` |
| tapの構成(capabilitiesディレクトリ) | [doc/integration/04-tap-system.md](../../doc/integration/04-tap-system.ja.md) |

## 関連項目

- [MCPツールのリファレンス](07-mcp-tools.ja.md) — 組み込みツールの完全なリファレンス。
- [スキル](15-skills.ja.md) — スキルは自動で読み込む機能を宣言できます。
- [Tapシステム](../integration/04-tap-system.ja.md) — 機能がディスク上のどこにあるか。
- [ロール](06-roles.ja.md) — 実行時の有効化の前の、各ロールの基本のツール。
