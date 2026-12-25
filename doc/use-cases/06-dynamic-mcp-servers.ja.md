# 動的MCPサーバー：実行中にMCPサーバーを追加する

作業の途中で追加のツールが必要なとき、組み込みの`mcp`ツールで、実行中のセッションにMCPツールサーバーを接続して管理します。このガイドは、どの接続を今後のセッションに残すかを決めたいユーザー向けです。

## 始める

`mcp`ツールは`runtime`組み込みMCPサーバーにあります。ロールにこのサーバーを含め、`runtime:mcp`か`runtime:*`を許可する必要があります。組み込みのtapでは`octomind`エージェントがこれを持ち、既定の`assistant`エージェントは持ちません。

```bash
octomind run octomind
```

サーバーを追加する前に、AIに現在のサーバーを確認させます：

```text
List your MCP servers and tell me which are enabled.
```

AIは次のJSON引数で`mcp`を呼びます。以下のJSONの例はツールの引数で、シェルやスラッシュコマンドではありません。

```json
{
  "action": "list"
}
```

結果は`Configured servers:`と`Dynamic servers:`に分かれます。設定済みの行にはサーバーの種類と`active`の表示があり、動的な行は有効・無効の状態を示します。どちらにも、保存されたツールフィルターと、永続化されているかを示すマークがあります。設定の`active`表示は稼働の確認ではありません。接続の診断には`/mcp health`を使います。実際のツール一覧はロール、tap、設定によって異なります。

## サーバーを接続する

`add`は接続せずにサーバーを登録し、`enable`は接続してツールを検出し、AIに公開します。動的な登録は現在のセッションに属します。

### stdioサーバー(ローカルのツール)

`octocode`がインストールされ、OctomindプロセスのPATHで使える状態で、次のように頼みます：

```text
Add a stdio MCP server named octocode using command octocode, args ["mcp", "--path=."],
and timeout_seconds 240. Then enable it and report the tool names returned by the server.
```

対応する`mcp`呼び出しは次のとおりです：

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240
}
```

```json
{
  "action": "enable",
  "name": "octocode"
}
```

これは既定の設定テンプレートに示すOctocodeの起動引数です。ツールの数や集合が固定だと考えず、`enable`が返す名前を使うか`/mcp list`を確認してください。

`timeout_seconds`は任意で、既定は**30**です。ツール呼び出しでは無通信の期限で、MCPの進捗があるとリセットされます。サーバーが進捗を報告できず、範囲の限られた長時間作業のためのタスクを返せない場合にだけ、値を上げてください。

### HTTPサーバー

`http://localhost:3000/mcp`ですでに動かしているMCPサーバーには、次の引数を使います。URLは実際のMCPエンドポイントに置き換えてください。通常のREST APIのURLでは足りません。

```json
{
  "action": "add",
  "name": "my_http_server",
  "server_type": "http",
  "url": "http://localhost:3000/mcp"
}
```

```json
{
  "action": "enable",
  "name": "my_http_server"
}
```

動的ツールは`headers`、`env`、`cwd`を受け付けません。これらに独自の値が必要なサーバーはTOMLで定義します。たとえば設定ディレクトリの`.toml`ファイルに次を書き、対応するロールで再起動します。Octomindを起動する前に、環境に`MY_MCP_TOKEN`を設定してください。

```toml
[[mcp.servers]]
name = "my_http_server"
type = "http"
url = "http://localhost:3000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["assistant"]
```

`auto_bind`はロール名の全体と完全一致で照合します。静的なサーバー設定は[設定リファレンス](../reference/03-config-reference.ja.md)を参照してください。

### ツールのフィルター

サーバーのツール一覧にある実際の名前を使って、フィルターを`enable`に渡します。たとえばサーバーが`semantic_search`を報告する場合、次はそのツールだけを公開します：

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_search"
  ]
}
```

末尾の`*`は名前の前方一致です。`tools: []`はすべてのツールを公開します。`enable`のたびに公開中のツールに追加されるので、絞り込むにはまずサーバーを`disable`してください：

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_*"
  ]
}
```

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": []
}
```

現在の動的接続の経路は、`enable`に渡したフィルターを適用します。`add`に渡した`tools`はサーバー設定に保存されますが、動的な`enable`だけでは適用されません。また`enable`のフィルターは保存された設定に書き戻されません。`persist`が保存するのは登録した設定で、一時的なフィルターではありません。恒久的に制限するには、サーバーを最初に登録するときに`tools`を含め、同じフィルターを`enable`にも渡します。たとえば上の制限なしの`add`の代わりに次を使います：

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240,
  "tools": [
    "semantic_search"
  ]
}
```

永続化した後は、次のセッションでツール一覧を確認してください。

## サーバーを永続化または切断する

サーバーが役立つと分かったら、永続化します：

```json
{
  "action": "persist",
  "name": "octocode"
}
```

これはOctomindの設定ディレクトリに`mcp-octocode.toml`を書きます。設定から読み込んだサーバーにも使えます。

| 永続化時の状態 | 保存される`auto_bind` |
|---|---|
| 有効で、現在のロールがある | 現在のロール名そのもの |
| 無効 | 消去。ロールの明示的な`server_refs`でサーバーを選ぶことは引き続き可能 |

設定ディレクトリは、macOS/Linuxでは`~/.local/share/octomind/config`、Windowsでは`%LOCALAPPDATA%/octomind/config`です。`OCTOMIND_DATA_DIR`が設定されていれば`$OCTOMIND_DATA_DIR/config`です。`OCTOMIND_CONFIG_PATH`で起動時に別のディレクトリを読み込む場合でも、`persist`は常にここに書きます。永続化を試すときは通常のデータディレクトリを使ってください：

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run octomind
```

永続化した`mcp-*.toml`は通常の設定ファイルの後に読み込まれ、同名のサーバーを上書きします。サーバーを無効にしても影響するのは実行中のツールだけで、保存した設定は書き換えません：

```json
{
  "action": "disable",
  "name": "octocode"
}
```

サーバーの使用をやめて保存した上書きを消すには、次を別々に呼びます：

```json
{
  "action": "unpersist",
  "name": "octocode"
}
```

```json
{
  "action": "remove",
  "name": "octocode"
}
```

`unpersist`は`mcp-octocode.toml`だけを削除します。実行中のサーバーを切断せず、他の設定ファイルの宣言も削除しません。`remove`は動的な項目の登録を解除してプロセスを片付けますが、保存したTOMLは削除しません。

## よくある質問

**`/mcp add`と入力できないのはなぜですか。** サーバーを管理するのは`mcp`ツールです。人が使う`/mcp`コマンドは確認用で、`info`(既定)、`list`、`full`、`health`、`dump`、`validate`だけに対応します：

```text
/mcp
/mcp list
/mcp full
/mcp health
/mcp dump
/mcp validate
```

**有効化に失敗する、またはツールが出ないのはなぜですか。** stdioは実行ファイルと引数を、HTTPは実際のMCPエンドポイントと認証を確認してください。`/mcp health`と`/mcp full`を使い、フィルターの文字列を返されたツール名と比べます。`mcp`自体がない場合は、ロールの`server_refs`と`allowed_tools`で`runtime`へのアクセスを確認してください。tapエージェントには`runtime`機能が必要です。

**次のセッションでサーバーが戻ったのはなぜですか。** `disable`と`remove`は保存した設定を変えません。`unpersist`で保存した上書きを消し、他の宣言や明示的なロール参照も確認してください。

## MCP管理リファレンス

| アクション | `action`以外の引数 | 効果 |
|---|---|---|
| `list` | なし | 設定済みと動的のサーバーを状態つきで表示 |
| `add` | `name`、`server_type`。stdioは`command`、HTTPは`url` | 接続せずに登録。任意で`args`、`tools`、`timeout_seconds` |
| `enable` | `name`、任意で`tools` | 接続し、指定したフィルターで検出したツールを有効化 |
| `disable` | `name` | 登録を残してツールを無効化 |
| `remove` | `name` | 動的な登録を削除。設定ファイルは編集しない |
| `persist` | `name` | 登録した設定を保存し、`auto_bind`を設定または消去 |
| `unpersist` | `name` | 対応する`mcp-<name>.toml`の上書きを削除 |

セッション中にエージェントを作るには、`tap`を`action="create"`で使います。準備と実行は[複数エージェントへの委任](05-multi-agent-delegation.ja.md)を参照してください。

実装：[ランタイムのサーバー管理](../../src/mcp/runtime/dynamic.rs)、[ツール一覧とフィルター](../../src/mcp/server.rs)、[ロールとサーバーの選択](../../src/config/mcp.rs)。

## 関連項目

- [設定リファレンス](../reference/03-config-reference.ja.md)
- [セッションコマンド](../reference/02-session-commands.ja.md)
- [複数エージェントへの委任](05-multi-agent-delegation.ja.md)
