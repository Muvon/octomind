# AIエージェントのロールとツール権限

ロールを設定して、AIエージェントのシステムプロンプト、モデル設定、ツールの付与を選び、実際に有効なツール権限を確認します。このガイドは、ローカルのロールを作成するユーザーや、tapエージェントの有効な権限を調べるユーザー向けです。

## ロールの仕組み

すべてのセッションはロールを持って動きます。ロールが決めるのは次の項目です：

- **システムプロンプト** — AIへの指示
- **MCPサーバーのアクセス** — 使えるツールサーバー
- **ツール権限** — 使える個々のツール
- **モデルのプロファイル** — `[model]`を継承する任意の`[roles.model]`上書き

> **ロールとtapエージェント。** **ロール**は設定内の単純な`[[roles]]`項目で、名前(例：`helper`)で指定します。**tapエージェント**はtap(エージェントのレジストリ)で公開された出来合いのマニフェストで、名前(例：`developer`)で指定します。設定に一致するロールがない名前はレジストリで解決し、マニフェストを取得して設定の上にマージします。同名の設定ファイルのロールはtapエージェントより優先されます。tapエージェントのタグは`<namespace>`(`developer`のようなnamespaceの基本エージェント)か`<namespace>:<variant>`(`acme:reviewer`のような非公開tapのバリアント。専門性はスキルで表します。[スキルかバリアントか](../integration/04-tap-system.ja.md#skill-or-variant)を参照)です。詳しくは[Tapシステム](../integration/04-tap-system.ja.md)を参照してください。

## 同梱の設定ファイルのロールとtapエージェント

最初から何があるかを知っておくと役立ちます。既定の設定には単純なロールが3つあり、既定のtap(`muvon/tap`。GitHubリポジトリ`github.com/muvon/octomind-tap`に解決されます)は名前で指定するtapエージェントを提供します：

| 種類 | 識別子 | 内容 |
|------|------------|------------|
| 設定ファイルのロール | `task_refiner` | 明示的なサーバー参照のないクエリの推敲 |
| 設定ファイルのロール | `task_researcher` | `filesystem`が解決できるとき`view`を明示的に付与する調査補助 |
| 設定ファイルのロール | `reduce` | 明示的なサーバー参照のない要約・縮約 |
| tapエージェント | `assistant` | 設定の`default`。プロンプトとツールは解決したマニフェストから |
| tapエージェント | `developer` | 開発エージェントの例。プロンプトとツールは解決したマニフェストから |

```bash
octomind run                       # The config default, the tap agent assistant
octomind run developer             # Tap agent developer
octomind run task_refiner          # Plain config role
```

tapエージェントはワイルドカードの指定子ではありません。正確なエージェント名を渡してください。起動後に、実際に公開されているツールを確認します：

```text
/role
/mcp list
```

## 独自ロールを定義する

次の完全なロール項目を、生成された`config.toml`の隣の`roles.toml`に追加します。ロール名のテーブルではなく、`name`を持つ`[[roles]]`を使います。一意の単純な名前にしてください。衝突については[ロールの優先順位](#role-priority)を参照してください。

```toml
[[roles]]
name = "helper"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Working in {{CWD}} (Role: {{ROLE}})"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

```bash
octomind config --validate
octomind run helper
```

### ロールの項目

`name`、`system`、`welcome`がロールを定義します。`[roles.model]`は任意で、中の項目は省略すると`[model]`を継承します。

| 項目 | 型 | 必須 | 説明 |
|-------|------|----------|-------------|
| `name` | string | はい | ロールの識別子 |
| `system` | string | はい | システムプロンプト([テンプレート変数](../reference/04-environment-variables.ja.md#template-variables)に対応) |
| `welcome` | string | はい | セッション開始時の歓迎メッセージ |
| `model` | table | いいえ | 部分的なモデルプロファイル。省略した項目は`[model]`を継承 |
| `mcp` | table | いいえ | 指定する場合は`server_refs`と`allowed_tools`の両方を含める。なければ両方とも空で開始 |

`[roles.model]`はメインの`[model]`テーブルのすべての項目を受け付けます。

**モデル解決の優先順位。** 複数の指定元がモデルを設定する場合、実際のモデルは次の順に選びます(上ほど優先)：

```text
runtime override  >  role model profile  >  tap name mapping  >  [model]
```

ロールの`[roles.model]`は、完全なプロファイルの任意の一部を上書きできます。欠けた項目は継承元から順に補います。ブロックを省くと継承したプロファイルをそのまま使います。モデル選択の全体は[プロバイダー](04-providers.ja.md)を参照してください。

セッション外の複数ステップの実行は[ワークフロー](09-workflows.ja.md)を参照してください。

## ツール権限

### サーバーの参照

`server_refs`は明示的なサーバー付与を一覧します。たとえば`helper`ロールのMCPテーブルを次に置き換えます：

```toml
[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

`server_refs`が空なら明示的な付与はなくなりますが、完全一致の`auto_bind`サーバーは引き続きロールに加わります。対話CLIのセッションは、ロールにサーバー参照がなくても、`orchestration`の`schedule`と`monitor`も受け取ります。この対話時の追加だけでは`tap`は付与されません。

グローバルのレジストリにないサーバーを指す`server_refs`の項目は**警告なしに除外されます**(`referenced by role but not found in global registry`というデバッグログだけが出ます)。下の`filesystem`の注記を参照してください。

### 許可するツール

`allowed_tools`は、明示的に参照したサーバー内のツールを制御します。次の代替テーブルは、既定のテンプレートで宣言されたサーバーだけを使います：

```toml
[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = [
  "core:*",              # recall, when attention or governance is enabled
  "orchestration:*",     # tap, schedule, monitor
  "runtime:mcp",         # only mcp from runtime (schedule belongs to orchestration)
]
```

4つの組み込みサーバーとそのツールグループは[設定](03-configuration.ja.md#mcp-servers)を参照してください。

`filesystem`は既定のサーバーレジストリで宣言されていません。下の例を使う前に、外部MCP設定かtapの機能で用意してください。ツール名はその外部サーバーのスキーマに属するため、フィルターを選ぶ前に確認してください：

```text
/mcp list
/mcp full
```

**パターンの構文：**

- `"server:*"` — サーバーのすべてのツール
- `"server:prefix_*"` — サーバー内の前方一致(例：`filesystem:sh*`は`shell`に一致)
- `"server:tool_name"` — 特定の1つのツール
- `"tool_name"`(コロンなし) — 後方互換の形式。参照している**すべての**サーバーでそのツール名に一致
- 空の配列`[]` — ロール単位のフィルターなし。登録済みの各サーバーの`tools`フィルターは引き続き適用

空でないロールの許可リストに一致するパターンがない場合、明示的に参照したサーバーは外れます。ロールのフィルターはそのサーバーの`tools`フィルターを置き換えるため、レジストリの項目がより狭いフィルターでも`server:*`はすべてのツールを公開します。

### 有効な権限

ロールのマージ時にグローバル許可リストへのフォールバックはありません。`[roles.mcp]`を含めるときは両方の項目を指定してください：

```toml
[roles.mcp]
server_refs = []
allowed_tools = []
```

ツールの付与はOSのサンドボックスではありません。対話の`monitor`はコマンドを実行できます。ランタイムのツールと機能の自動有効化でツールが追加されることがあります。セッションにMCPサーバーがある場合、`.agents/tools/`のプロジェクトの実行ファイルも、ロールの許可リストと関係なく追加されます。有効化やロール変更の後は`/mcp list`を確認してください。

機能の自動有効化をオフにするには、すべてのテーブル見出しより前でこのルートキーを編集します：

```toml
auto_capabilities = false
```

これは対話セッションのツールやプロジェクト内のツールは取り除きません。ランタイムのツールは[MCPツール](07-mcp-tools.ja.md)を参照してください。

## サーバーの自動バインド

MCPサーバーは特定のロールに自動で接続できます。たとえば次を`mcp-core.toml`として設定ディレクトリに保存すると、既存の`core`サーバー定義を置き換え、正確なエージェント名にバインドします：

```toml
[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`auto_bind`はロール名と**完全一致**の文字列で照合します。

バインドされたサーバーは、明示的に一覧していなくても、ロールの`server_refs`に自動で追加されます。見落としやすい点がもう1つあります：

- 新しく追加されるサーバー参照について、ロールが**制限された**`allowed_tools`(空でない一覧)を使う場合、
  自動バインドは`allowed_tools`にも`"<server>:*"`を追加し、追加したサーバーと後段の処理が整合するようにします。
- `allowed_tools`が**空**(無制限)なら修正は不要で、バインドしたサーバーのすべてがすでに許可されています。

明示的な参照がロールのフィルターで除外されていた場合、自動バインドがそのサーバーを戻すことがあります。自動バインドした定義にも、サーバー自身の`tools`フィルターは適用されます。結果を確認してください：

```bash
octomind run developer
```

```text
/mcp list
```

## ロールの例

次の項目を`roles.toml`に追加します。`view`と`text_edit`を公開する`filesystem`サーバーを登録済みであることが前提です。そのサーバー名とインストール済みの実行ファイルで[外部サーバーの設定](03-configuration.ja.md#mcp-servers)を行ってください。これらはサーバーの付与を示すもので、完全なサンドボックスではありません。

### 開発者のフルアクセス

```toml
[[roles]]
name = "developer"
system = """
You are an expert software developer.
Working directory: {{CWD}}
Git status: {{GIT_STATUS}}
"""
welcome = "Developer role ready in {{CWD}}"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

### viewを付与した分析担当

```toml
[[roles]]
name = "analyst"
system = "You analyze code and provide insights. Do not modify files."
welcome = "Analyst role ready."

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view"]
```

### ドキュメント作成担当

```toml
[[roles]]
name = "docs"
system = "You write clear documentation."
welcome = "Docs role ready."

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view", "filesystem:text_edit"]
```


## 独自ロールを使う

例を追加しfilesystemサーバーを設定したら、ローカル名でそれぞれ起動します：

```bash
octomind run developer
octomind run analyst
octomind run docs
```

`docs`の例にはOpenAIの認証情報が必要です。同梱の設定に単純な`developer`ロールはありません。上の例がそれを作り、ローカルのロールは同名のtapエージェントより優先されます。そのロールがなければ、`octomind run developer`はtapエージェント`developer`を起動します。

### セッション中のロール切り替え

次の修飾なしの名前は、上の例のローカル`[[roles]]`項目を指します：

```text
/role
/role analyst
```

`/role`の切り替えに成功すると、システムプロンプトを作り直し、MCPを再初期化し、新しいロールで解決されるモデルプロファイルを適用して、ロールをセッションに保存します。グローバル設定は変わりません。プロファイルの適用で、以前の`/model`や`/effort`の選択が置き換わることがあります。必要なら切り替え後にそのコマンドを再実行してください。

### ロールの優先順位

2つの別の場合があるので混同しないでください：

1. **マニフェストと設定の名前の衝突。** tapのマニフェストの`[[roles]]`項目の`name`が基本設定で定義済みのロールと重なる場合、**基本(設定)のロールが優先され**、マニフェスト側の同名ロールは読み飛ばします(マニフェストのマージは名前で重複排除し、基本が優先)。
2. **tapエージェントと同名のローカルロールは優先されます。** この場合`octomind run developer`はtapエージェントではなくローカルの`developer`ロールを起動します。両方使いたいときは、どのtapエージェントにもない名前を使ってください。

> **不明な単純なロール名は拒否します。** ユーザーが指定した修飾なしの名前は、`developer`のようなtapエージェントの名前でない限り、セッションの準備や`/role`の切り替え前に検証します(同名のローカルロールが優先)。どのtapにもない`:`付きのタグは、そのnamespaceのバリアントを一覧するか、インストール済みのtapにないと示すエラーになります。ローカルのロール名は正確に指定してください。

## トラブルシューティング

**ツールがないのはなぜですか。** サーバーが登録され、参照または自動バインドされ、許可リストに一致することを確認してください。次に接続状態とスキーマを確認します：

```text
/mcp health
/mcp full
```

**`server_refs`が空なのにツールがあるのはなぜですか。** 自動バインド、対話の`schedule`/`monitor`の追加、機能の自動有効化、プロジェクト内のツールを確認してください。明示的な付与が空でも、ランタイム全体を表すわけではありません。

**ロールを編集すると古い設定が消えるのはなぜですか。** 複数ファイルの設定マージは、同名のロール項目の最後のもの全体を残します。必須項目を繰り返してください。tapのマージは基本の項目を保ちます。編集後に検証します：

```bash
octomind config --validate
```

## 関連項目

- [設定](03-configuration.ja.md)
- [AIプロバイダー](04-providers.ja.md)
- [セッション](05-sessions.ja.md)
- [MCPツール](07-mcp-tools.ja.md)
- [Tapシステム](../integration/04-tap-system.ja.md)
