# 移行ガイド：Octomindと設定をアップグレードする

このガイドは、既存のOctomindをアップグレードするか、手書きの設定を現在の設定スキーマ(バージョン32)に移すときに使います。モデルとツールの設定の変更と、アップグレードが読み込めない場合の復旧を扱います。

## バックアップしてアップグレードする

設定の読み込みは、`config --show`や`config --validate`を含め、どのコマンドの処理より前に選んだファイルをアップグレードすることがあります。隣のファイルも含めるため、まず設定ディレクトリ全体をバックアップします。
Linux/macOSで標準の設定場所の場合：

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
cp -R "$migration_config_dir" "${migration_config_dir}.before-upgrade"
octomind config --upgrade
octomind config --validate
```

`.before-upgrade`がすでにある場合は、使われていないバックアップ先を選んでください。登録された一連の移行処理は、古いファイルをスキーマ`35`にアップグレードします。バージョンがなければ`0`と扱います。選んだファイルを原子的に置き換える前にバックアップを作り、そのパスを表示します。各移行手順は、それぞれが担当する項目だけを変換します。バージョン番号が更新されても、古い設定が現在の必須項目をすべて持つ証明にはなりません。

移行を強制したり飛ばしたりするために`version`を編集しないでください。すでに最新のファイルは`--upgrade`で修復しません。

### 設定ファイルの場所

| 設定 | 何を選ぶか |
|---|---|
| Linux/macOSの既定 | `~/.local/share/octomind/config/config.toml` |
| Windowsの既定 | Local AppDataの`octomind\config\config.toml` |
| `OCTOMIND_DATA_DIR` | 設定、セッション、認証情報、ログ、その他の永続状態のデータルート |
| `OCTOMIND_CONFIG_PATH` | 読み込んで自動アップグレードする設定ファイル。その親が隣のTOMLファイルを供給する |

古い設定の場所は探しません。別の場所にあるファイルを移行するには、完全なパスを設定します。たとえば古いファイルが`~/.config/octomind/config.toml`なら：

```bash
cp -R "$HOME/.config/octomind" "$HOME/.config/octomind.before-upgrade"
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

この起動は、マージした設定を検証する前に選んだファイルを自動アップグレードします。明示的な`config --upgrade`は、`OCTOMIND_CONFIG_PATH`が別のファイルを選んでいても`<data-root>/config/config.toml`が対象です。独自のパスには上の検証コマンドを使ってください。ユーザー範囲の`.env`は`<data-root>/config/`に残ります。

### 1つの大きな設定を分割する

ローダーは`config.toml`を最初に、他の`*.toml`ファイルをアルファベット順に、`mcp-*.toml`ファイルをアルファベット順に最後にマージします。テーブルは再帰的にマージします。`[[roles]]`や`[[mcp.servers]]`などの配列の同名の項目は、最後の項目に丸ごと置き換わります。`server_refs`などのスカラー配列は置き換わります。

バックアップはそのディレクトリの外か、`.toml`以外の接尾辞で保管してください。完全なサーバー項目を隣の`mcp-servers.toml`に移します。例：

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []
```

これは以前の`runtime`項目を置き換えます。バージョンの一連の移行処理は、隣のすべてのファイルではなく選んだ設定ファイルで実行します。上書きファイルの古いキー、重複するロール、サーバーの型も確認してください。

## モデルプロファイルとプロバイダーの形式

バージョン`12`は、ルートの古いモデル文字列と平らな生成設定を`[model]`に移します。
この完全な例は、明示的なプロバイダーとモデルの選択を保ちます：

```toml
[model]
name = "openrouter:anthropic/claude-sonnet-4-6"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

すべてのモデル名は`provider:model`の形式が必要です。Octomindは自分の2つの用途、メインの会話と圧縮にリクエストを出し、ロールはメインのプロファイルを上書きできます：

| プロファイル | 用途と継承 |
|---|---|
| `[model]` | 必須の完全なメインの基準 |
| `[roles.model]` | そのロールのメインのリクエストへの部分的な上書き。省いた項目はメインを継承 |
| `[compression.model]` | 圧縮の判断と要約。省いた項目はメインを継承 |

バージョン`12`の移行は、`[compression.decision]`を`[compression.model]`に、その`model`キーを`name`に改名します。
`[supervisor.model]`に入れ子にしていたスーパーバイザーのモデル設定は、バージョン32でスーパーバイザーとともになくなりました。[バージョン32のリファレンス](#version-32-supervisor-moved-to-a-plugin)を参照してください。移行した圧縮のブロックは、足りないパラメーターをテンプレートから埋めます。メインのプロファイルの変更に追従させたかった場合は、これらの明示値を確認してください。

メインの設定を共有し、圧縮のモデル名だけを上書きするには、既存のブロックを次に置き換えます：

```toml
[compression.model]
name = "octohub:auto"
```

tapの対応とワークフローのステップの`model`項目は、プロファイルのテーブルではなく文字列のままです。設定のtapの上書きは次のようになります：

```toml
[taps]
"developer" = "octohub:auto"
```

同梱のメインと圧縮のプロファイルは`octohub:auto`を使います。移行は、意図して選んだモデルをその既定に置き換える必要はありません。既定は次で認証します：

```bash
octomind login
```

プロバイダーごとの認証情報は[プロバイダー](../usage/04-providers.ja.md)を参照してください。

### APIキーは環境だけ

プロバイダーの認証情報は環境から読みます。認証情報を環境に移した後、`api_key`を持つ古いプロバイダーのブロックは削除します。`octomind login`は`OCTOHUB_API_KEY`をユーザー範囲の`.env`に保存します。`config --api-key`は、設定ファイルのキーが未対応と報告するだけです。別のプロバイダーには、発行されたキーを代入します：

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

プロジェクトの`.env`の値はユーザー範囲の`.env`の値を上書きし、後者はプロセスの環境を上書きします。古いキーが優先され続ける場合は[よくある問題](01-common-issues.ja.md#key-not-found)を参照してください。

## ロールの設定

古い名前つきロールのテーブルは、完全な`[[roles]]`項目に置き換えます。組み込みサーバーを使うローカルロールの場合：

```toml
[[roles]]
name = "developer"
system = "You are the project developer. Work in {{CWD}}."
welcome = ""

[roles.model]
name = "openrouter:anthropic/claude-sonnet-4-6"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*"]
```

| 古い設定 | 現在の対応 |
|---|---|
| `[developer]`などの名前つきテーブル | `name`、`system`、`welcome`を持つ`[[roles]]`を使う |
| ロールの`enabled` | 削除する。定義したロールは選べる |
| ロールの`enable_layers`か`workflow` | 削除する。多段階のオーケストレーションは外部のワークフローCLIを使う |
| 平らなロールのモデル設定 | 対応する上書きを`[roles.model]`に置く |
| MCPの`enabled` | `[roles.mcp].server_refs`でサーバーを選び、`allowed_tools`でツールを許可する |

上のローカルロールは次で開始します：

```bash
octomind run developer
```

ルートの`default`はテンプレートでは`assistant`で、`run`、`acp`、`server`がタグを受け取らないときに適用されます。新しく定義したローカルロールを既定にするには、どのテーブル見出しよりも前に設定します：

```toml
default = "developer"
```

## MCPの設定

古い`[mcp].enabled`や`providers`の一覧ではなく、明示的なサーバー項目を使います：

```toml
[mcp]
allowed_tools = []

[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
```

各サーバーは独自の型、タイムアウト、ツール一覧を持ちます。静的サーバーは`server_refs`か正確な`auto_bind`の一致で選びます。ロールの`allowed_tools`が空なら許可一覧の絞り込みはなく、空でない一覧には一致する許可が必要です。

### 実行時の名前空間の移動

現在の組み込みツールは3つのサーバーに分かれています：

| サーバー | 現在のツール |
|---|---|
| `core` | 圧縮のattentionかそのガバナンスが有効な場合に公開する`recall` |
| `runtime` | `mcp`、`skill`、`capability` |
| `orchestration` | `tap`、`schedule`、`monitor` |

`plan` MCPツールはありません。プラグインが計画を設定し、`/plan`が表示します。
手書きの設定に足りないサーバーのブロックを追加します(テンプレートにはすでにあります)：

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []

[[mcp.servers]]
name = "orchestration"
type = "builtin"
timeout_seconds = 30
tools = []
```

上のローカルロールの例はこれらのサーバーを許可します。不要なサーバーの参照と許可は削除してください。委任するには`orchestration:tap`を明示的に許可します。設定v36は標準のACPラッパーを削除するため、独自の`[[agents]]`項目はtapロールへの手動の移行が必要です。新しいセッションでツールを確認します：

```text
/mcp list
/plan
```

### ファイルシステムは外部、プロセスのサーバーは`stdio`

`filesystem`は組み込みではありません。既定の設定にはそのサーバー項目がなく、tapや機能の設定が外部サーバーを供給できます。ロールの`server_refs`だけではそのサーバーは作られません。

設定が`filesystem`を`type = "builtin"`として宣言していて、選んだtapがサーバーを供給する場合は、そのブロックを削除します。サーバー設定を自分で持ち、`octofs`がインストール済みなら、次に置き換えます：

```toml
[[mcp.servers]]
name = "filesystem"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`auto_bind`には正確なロール名を使います。上のローカルロールでは`["developer"]`に変えてください。
自動バインドされたサーバーは、ロールの許可一覧が空でない場合にワイルドカードの許可も受け取ります。

TOMLのサーバー型は`"stdio"`で、`"stdin"`ではありません。移行処理はサーバー型を書き換えず、組み込みのfilesystem宣言も置き換えません。静的なロールとの紐づけは[よくある問題](01-common-issues.ja.md#tool-not-found)を参照してください。

## コマンドの設定

ユーザーが呼ぶコマンドは`[[commands]]`に置きます。これは同梱の`reduce`項目です。同名の別項目を追加せず、古い項目を置き換えてください：

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

`[[layers]]`はもうありません。古い項目は削除してください。`octomind config --validate`は未知のキーとして報告し、終了コード1で終わります。
`command`はACPのプロセスとロールを選びます。モデル、システムプロンプト、MCPの設定はそのロールが持ちます。
テンプレートには上で使う`reduce`ロールがあります。

| 項目 | 要件 |
|---|---|
| `name`、`description`、`command` | 必須の文字列 |
| `input_mode`、`output_mode`、`output_role` | 必須。ここでは全履歴をアシスタントの出力に置き換える |
| `workdir` | 任意。既定は`"."` |

古い`builtin`、`enabled`、`enable_tools`、`model`、`max_tokens`の項目は削除します。セッション内で次のようにコマンドを実行します：

```text
/run reduce
```

### ワークフロー設定の移行

メイン設定の`[[workflows]]`とロールの`workflow`項目は、現在のワークフローのスキーマではありません。
古いワークフローの定義は、[ワークフロー](../usage/09-workflows.ja.md)を使って独立したファイルに移します。
シェルからは`octomind workflow <file.toml>`でファイルを実行し、tapのワークフローにはセッション内の`/workflow <name> <input>`を使います。独立したファイルをプロジェクトに`workflow.toml`として保存したら：

```bash
octomind workflow workflow.toml --dry-run
printf '%s\n' 'Review the project and summarize the findings.' | octomind workflow workflow.toml --format jsonl
```

`--dry-run`はステップを実行せず、定義を検証して計画を表示します。実行には空でないstdinが必要です。`--format jsonl`はステップの結果と集計の費用をstdoutに出します。ワークフローのファイルは設定ディレクトリの外に置いてください。内側ではすべての`.toml`が設定として扱われます。

## CLIとセッションのコマンド

`octomind run`は任意のタグを受け取り、メッセージ引数は受け取りません。1回限りの呼び出しを移すには、プロンプトをパイプします：

```bash
printf '%s\n' 'Explain this project.' | octomind run --format plain
```

| 対象 | 現在の動作 |
|---|---|
| `/save` | 未対応。セッションは通常のCLI終了時を含め自動で保存する |
| `/skill` | スキルを一覧する。数字はページ、`*`は絞り込み、正確な名前は有効と無効を切り替える |
| `/plan` | プラグインが設定した計画の読み取り専用の表示。プラグインがなければ計画はない |
| `/done` | 明示的なタスクの区切りで圧縮を強制する |
| `/help` | セッションコマンドの一覧を表示する |

発見と確認には：

```text
/help
/skill
/skill 2
/skill *review*
/plan
```

スキルを切り替えるには、`NAME`を`/skill`が返す正確な名前に置き換えます：

```text
/skill NAME
```

コマンドの全体は[セッションコマンド](../reference/02-session-commands.ja.md)を参照してください。

## アップグレードのよくある質問

### `--upgrade`が実行される前に検証が失敗するのはなぜですか

CLIはコマンドの振り分け前に設定を読み込んで検証します。不正なTOMLや互換性のない隣のファイルがそこで止めることがあります。エラーが示すファイルを直し、必須項目を[テンプレート](../../config-templates/default.toml)と比べてから再試行します：

```bash
octomind config --validate
```

すでにバージョン`35`と記録されたファイルは再び移行しません。足りない項目の修復のためにバージョンを下げないでください。テンプレートから足りない項目を適切なテーブルに戻します。特に、スカラーの圧縮キーは、入れ子の`[compression.attention]`や`[compression.model]`の見出しより前に置いてください。

### ロールやサーバーの設定が失われたのはなぜですか

後の同名の配列項目が、前の項目全体を置き換えます。隣のすべての`.toml`ファイル、特に`mcp-*.toml`を確認し、採用されるロールやサーバーの項目を、完全な形で残してください。その後、読み込まれた設定と新しいセッションを確認します：

```bash
octomind config --show
octomind run
```

```text
/mcp full
```

### 以前の設定はどう復元しますか

アップグレード前に作ったディレクトリのコピーを使います。Linux/macOSでは、設定を保存し得るセッションを止めた後、アップグレード後のディレクトリを脇に移し、バックアップを戻します(使われていない`.after-upgrade`の移動先を選びます)：

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
mv "$migration_config_dir" "${migration_config_dir}.after-upgrade"
cp -R "${migration_config_dir}.before-upgrade" "$migration_config_dir"
```

独自の場所の場合は、バックアップしたディレクトリを使ってください。現在のバイナリを復元した古い設定で起動すると、再びアップグレードします。バイナリが対応するスキーマより新しい設定は拒否されます。バージョン番号を変えず、対応するバイナリか一致するバックアップを使ってください。

## 圧縮とスーパーバイザーの移行リファレンス

これらは登録された一連の移行処理が行う変換です。対応する古いプライマリ設定に手で適用する必要はありません：

| 目標バージョン | 変換 |
|---|---|
| `3` | 足りなければ`compression.analysis_findings_max_tokens`とattentionの設定を追加 |
| `4` | `compression.pressure_levels`を`threshold`に置き換え |
| `5` | 足りないスーパーバイザーのgateと計画の設定を追加 |
| `6` | 廃止された圧縮のヒント設定を削除 |
| `7` | 廃止されたスーパーバイザーの判定器、委任のgate、検出器の調整値、gateと計画の予算設定を削除 |
| `8` | `compression.decision.ignore_cost`を削除 |
| `9` | `supervisor.condense.adaptive`を追加(テンプレートの既定`false`) |
| `10` | 学習の`backend`、`store`、`retrieve`を削除。スーパーバイザーの学習はファイルを使う |
| `11` | `supervisor.learning.evolution.enabled`を追加(テンプレートの既定`false`) |
| `12` | モデルプロファイルを入れ子にし、スーパーバイザーのサブシステム別のモデル設定を削除 |
| `18` | `supervisor.learning.evolution`のシャドー制御の閾値(`min_samples`、`noise_margin`、`cost_allowance`、`cost_per_gain`、`max_trial_uses`)を追加 |
| `14`–`17`、`19` | 廃止された評価テーブルの挿入手順。既存の古い値はバージョン22が変換する |
| `20` | 時間の調整の節を追加 |
| `21` | 任意のhindsightの節を追加 |
| `22` | 評価のルーティングを`[decision]`に移し、古いスーパーバイザーの6つの切り替えをORして`decision.supervisor`にする |
| `27` | 任意のadviseの節を追加 |
| `32` | `[supervisor]`と`[decision]`を削除し、`max_identical_rounds`をルートに移し、Besydrプラグインの項目を追加。下を参照 |
| `35` | 廃止されたコミュニティtapのタグを現在のエージェントに書き換える(例：`content:editor`を`writer`に)。`config.toml`と隣の他の`.toml`の`default`、`[taps]`のキー、プラグインの`roles`、MCPの`auto_bind`が対象。`acme:reviewer`のような非公開tapのバリアントを含む他のタグはそのまま。書き換えたタグごとに1行表示する。古いテンプレートが同梱していたものと同じローカルの`assistant`ロールも削除し(変更したものは残り、tapエージェントを隠す旨を通知)、テンプレートから`registry.tap`と`registry.ref`を追加する |

バージョン`22`は、古いモデル、recall、skills、capabilities、圧縮の値とコメントを保ちます。
古いauthorizer、condense、distill、plan、gate、evolutionの切り替えは1つの`supervisor`フラグになります。どれかがtrueなら、対象のスーパーバイザーの判断と進化の採点が有効になります。足りない必須フラグはテンプレートから来ます。不正な値や、古いテーブルと新しいテーブルの衝突は、書き込みの前にアップグレードを中止します。単一ファイル、ディレクトリの上書き、エージェントマニフェストの境界にある未移行の古いテーブルは拒否します。空や欠けた`decision.model`はルーティングを無効にします。5つの真偽値はすべて必須で、未知のdecisionキーは拒否します。

バージョン`4`は既存の閾値を保ちます。なければ古い圧力レベルの最小の閾値を、古い閾値がなければテンプレートの値を使います。

同梱の圧縮の発火点は`120000`トークンです。現在の圧縮設定に戻すには、既存のテーブルのこのキーを更新します。これは断片で、完全な設定ではありません：

```toml
[compression]
threshold = 120000
```

### バージョン32：スーパーバイザーはプラグインに移動

バージョン32より前のoctomindには組み込みのスーパーバイザーがありました。完了確認、ツールの許可、セッションから学んだ教訓、長いツール出力の要約、計画の管理、生成されたスキルとルールです。そのコードはoctomindからなくなりました。別のプログラムの[Besydr](https://besydr.com/docs)がこの仕事をプラグインとして行います。バージョン32へのアップグレードは`config.toml`に次を行います：

| 変更 | 詳細 |
|---|---|
| `[supervisor]`、すべての`[supervisor.*]`テーブル、`[decision]`を削除 | Octomindはもう読みません。 |
| 削除したテーブルは保存される | 変更せずコメントも含め、設定ディレクトリの`config.toml`の隣の`besydr-carry/supervisor.toml`に保存します。Besydrは初回の実行で一度そのファイルを読み、設定を自分の設定ファイルに引き継ぎます。ファイルは古い設定に2つのテーブルのどちらかがあった場合にだけ書きます。アップグレード中にパスつきのメッセージを表示します。 |
| `max_identical_rounds`はルートに移る | `supervisor.max_identical_rounds`の値は保ちます。繰り返しのツールラウンドは引き続きoctomindが止めます。 |
| `besydr`という名の`plugins`項目を追加 | その名前のプラグインがすでに列挙されていれば追加しません。`supervisor.enabled = false`だった場合、項目は`enabled = false`になります。 |

Besydrは初回の使用時に自分でインストールします。`besydr`プログラムがない場合、octomindは項目が指定する署名済みリリースからダウンロードし、自動では更新しません。octomindが以前に学んだ教訓は、Besydrが初回の実行で取り込みます。`/learning`コマンドは今はプラグインが提供し、隠しの`octomind distill`コマンドはなくなりました。
`octomind evaluate`コマンドは削除されました。Octomind自身には評価モデルがなく、判定はBesydrが答えます。

octomindを単純なエージェントのループとして動かし続けるには、`besydr`項目に`enabled = false`を設定するか削除します。[プラグイン](../usage/14-supervisor.ja.md)と[設定リファレンス](../reference/03-config-reference.ja.md#plugins)を参照してください。

## 関連項目

- [よくある問題](01-common-issues.ja.md) — 認証情報、MCP、セッション、通信のトラブルシューティング
- [設定](../usage/03-configuration.ja.md) — 設定の配置とマージ
- [設定リファレンス](../reference/03-config-reference.ja.md) — 現在の項目と既定値
- [MCPツール](../usage/07-mcp-tools.ja.md) — サーバーとツールアクセスの設定
- [ワークフロー](../usage/09-workflows.ja.md) — 独立したワークフローの定義
