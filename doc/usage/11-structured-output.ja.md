# 構造化出力：LLM応答のJSON SchemaとJSONL

このガイドでは、OctomindのセッションのアクティビティをJSONLとして受け取り、JSON Schemaの形に沿ったモデルの回答を機械可読で要求する方法を説明します。スクリプトとクライアント向けです。

この2つのオプションは役割が違います。`--format jsonl`はセッションの動きをJSONイベントとして出力し、`--schema`はJSON Schemaの形で答えるようモデルに求めます。WebSocketとACPは独自のプロトコルでアクティビティを公開します。

## JSONLを始める

`run`コマンドの`--format`フラグは2つの値を受け付けます：

- `plain` — 人向けに整形したターミナル出力(既定)。
- `jsonl` — stdoutに1行1つのJSONオブジェクト(JSON Lines)。

それ以外の値は、セッション開始前に引数の解析で拒否されます。

`--format jsonl`を指定するとOctomindは非対話モードになり、**stdin**からプロンプトを読み、セッションをJSONLでストリーム出力します。

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

タグを省くと、設定された既定(同梱の値は`assistant`)を使います：

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

補足：

- セッションを提供するサブコマンドのうち、`--format`は`run`のものです。`server`と`acp`は代わりに自身のプロトコルを使います。別の`workflow`コマンドも`--format`を受け付けますが、stdoutのイベントを出すのは`jsonl`だけです。
- 通常の1回実行では、`--format`はstdinのパイプが必要です。`--format`がなくても、リダイレクトされたstdinはplain出力の非対話実行になります。空のパイプは拒否します。`--format jsonl --daemon`は、stdinがターミナルなら初期プロンプトなしで開始できます。
- 既定は`assistant`(組み込みの既定tap `muvon/tap`のtapエージェント)です。標準の設定にはローカルロール`task_refiner`、`task_researcher`、`reduce`もあります。(全フラグは[CLIリファレンス](../reference/01-cli-reference.ja.md)、名前は[ロール](06-roles.ja.md)を参照。)

## JSONLストリームの内容

各行は1つのJSONオブジェクトです。セッションイベントは`type`で識別します。パイプで渡したスラッシュコマンドの結果では、`type`の代わりに`command_type`が最上位に入ることがあります。次の表はセッションイベントの一覧です。

| `type` | 意味 | 主な項目 |
|--------|---------|-----------|
| `assistant` | アシスタントの応答テキスト | `content`、`session_id` |
| `thinking` | モデルの推論・思考の内容(回答とは別) | `content`、`session_id` |
| `tool_use` | エージェントがツールを呼び出す直前 | `tool`、`tool_id`、`server`、`params`、`session_id` |
| `tool_result` | ツール呼び出しの結果 | `tool`、`tool_id`、`server`、`content`、`success`、`session_id` |
| `cost` | トークンと費用の計算 | `session_tokens`、`session_cost`、`input_tokens`、`output_tokens`、`cache_read_tokens`、`cache_write_tokens`、`reasoning_tokens`、`session_id` |
| `status` | 重要度の低い状態や情報 | `message`、`session_id?`、`data?` |
| `error` | エラーメッセージ | `message`、`request_id?` |
| `retry` | 失敗したモデル呼び出しを再試行するところ。ターンはまだ終わっていない | `purpose`、`provider`、`model`、`attempt`、`max_retries`、`delay_ms`、`reason`、`message`、`session_id?` |
| `mcp_notification` | MCPサーバーから転送された通知 | `server`、`method`、`params`、`tool_id?` |
| `skill` | スキルのライフサイクルイベント(`activate` / `use` / `forget`) | `action`、`name`、`trigger?`、`session_id` |
| `evolution` | 生成された振る舞いのライフサイクルイベント | `action`、`id`、`name`、`kind`、`state`、`scope`、`session_id` |
| `injected` | ループに注入されたユーザー以外のメッセージ(schedule、monitor、バックグラウンドのエージェントやジョブ、tap実行、skill、webhook、guardrailなど) | `source_kind`、`source_label`、`content`、`session_id` |

`session_cost`は常に数値です。価格が不明なリクエストは`0`として数え、そのときイベントには`unpriced: true`が入ります。

WebSocketのトランスポートは、有効なクライアントのフレームに対して、リクエストの対応付けとセッション識別子を含む`ack`も送ります。パイプした`run --format jsonl`には、確認する受信WebSocketフレームはありません。

`jsonl`実行のイベント例(物理的な1行に1オブジェクト)：

```jsonl
{"type":"status","message":"Session created: my-session","session_id":"my-session"}
{"type":"tool_use","tool":"mcp","tool_id":"call_abc","server":"runtime","params":{"action":"list"},"session_id":"my-session"}
{"type":"tool_result","tool":"mcp","tool_id":"call_abc","server":"runtime","content":"No MCP servers configured or registered.","success":true,"session_id":"my-session"}
{"type":"assistant","content":"No additional MCP servers were found.","session_id":"my-session"}
{"type":"cost","session_tokens":1234,"session_cost":0.0,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":30,"cache_write_tokens":4,"reasoning_tokens":0,"session_id":"my-session"}
```

すべてのアシスタントメッセージをストリームで取り出すには`jq`で絞り込みます(`jq`は別途インストール)：

```bash
echo "Summarize recent changes" | octomind run --format jsonl \
  | jq -r 'select(.type == "assistant") | .content'
```

完了した1回実行の最後のアシスタントメッセージだけを得るには、イベントを集めて最後のものを選びます：

```bash
printf '%s\n' 'Summarize recent changes' | octomind run --format jsonl \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content // empty'
```

これはEOFを待つため、デーモンのセッションではストリーム版の絞り込みを使ってください。`error`イベントに加えて、生成側の終了ステータスも確認してください。セッション初期化前の失敗はstderrに出ることがあります。

### パイプで渡すスラッシュコマンド

行の判別には両方のフィールドを使います。新しいセッション`notes`でモデルへのリクエストが1回の場合、この例では`assistant`、`cost`、`cost`、続いて`list`、`effort`が出力されます。

```bash
echo 'hello' | octomind run --format jsonl --name notes > notes.jsonl
jq -r '.type // .command_type' notes.jsonl
echo '/list' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
echo '/effort' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
```

どちらのコマンドも結果を出力すると終了するため、後続の`cost`イベントを待つ必要はありません。WebSocketでは結果が`status.data`に入ります。以下はCLIの結果から一部のフィールドを抜き出したものです。

```jsonl
{"command_type":"list","sessions":[{"name":"notes"}],"total_sessions":1}
{"command_type":"effort","new_effort":"medium","changed":false}
```

### セッションの累計費用を読み取る

単発の実行では、終了時にもう一度`cost`イベントが出ることがあります。ファイルを最後まで読み、`session_id`ごとに最後の`session_cost`を使います。累計値なので足し合わせないでください。上の例はセッションが1つなので、次のフィルターを使えます。

```bash
jq -s 'map(select(.type == "cost")) | last.session_cost // empty' notes.jsonl
```

リクエストの費用が0.01米ドルなら、`0.01`が2回出ても合計は0.01米ドルのままです。`--resume`で再開した場合は、以前の累計額を引くと今回のターンの費用を見積もれます(`0.02 - 0.01 = 0.01`米ドル)。

## スキーマの適用(`--schema`)

このスキーマを`todos.schema.json`として保存します：

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["todos"],
  "properties": {
    "todos": {"type": "array", "items": {"type": "string"}}
  }
}
```

ファイルを`octomind run`に渡し、その形に合う回答を要求します：

```bash
printf '%s\n' 'List three follow-up tasks for a completed deployment' | octomind run --format jsonl --schema todos.schema.json
```

- スキーマは、ツール後の継続やデーモンのターンを含め、このプロセスのすべてのモデルリクエストに付きます。アクティビティのイベントは通常の外側の形のままで、`assistant.content`の文字列がモデルの回答を運びます。
- モデルのプロバイダーが構造化出力への対応を報告する必要があり、そうでないと起動時に実行は失敗します。この報告はOctomindに組み込まれたプロバイダーライブラリによるもので、すべての経路がスキーマを強制することを保証するものではありません。
- `--model`と同じく、スキーマは**実行時の上書き**です。セッションには保存されないので、再開時にもう一度渡してください。
- ファイルはJSONとして解析でき、ルートがオブジェクトである必要があります。Octomindは読み込み時にスキーマ全体をコンパイルしません。すぐ使える例は[`config-templates/todos.schema.json`](../../config-templates/todos.schema.json)にあります。
- `--schema`があるのは`octomind run`だけです。WebSocketとACPのセッション初期化メッセージはスキーマを受け付けません。

スキーマに沿った回答も、イベントに包まれます：

```json
{"type":"assistant","content":"{\"todos\":[\"Check logs\",\"Verify health\",\"Record the release\"]}","session_id":"deployment"}
```

回答はイベントの外枠とは別にデコードします：

```bash
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content | fromjson'
```

再開するときは、スキーマをもう一度指定します：

```bash
printf '%s\n' 'List remaining tasks' | octomind run --name deployment --format jsonl --schema todos.schema.json
```

回答は自分のアプリケーションでスキーマに照らして検証してください。起動時の確認とJSON解析は、すべての回答がスキーマを満たすことを保証しません。

圧縮はこれを別に確認します。プロバイダーがそのモデルでスキーマを強制すると報告する場合は厳密なJSONスキーマを送り、そうでなければXMLを求めてローカルで解析します。設定は[コンテキスト圧縮](08-compression.ja.md)を参照してください。

## 双方向のクライアント

追加のターンを送る必要があるクライアントには、どちらかのサーバーモードを起動します：

```bash
octomind server --host 127.0.0.1 --port 8080
```

または、ACPクライアントに起動させます：

```bash
octomind acp
```

WebSocketはJSONLと同じ系統のイベントを使います。セッションのフレームを送り、そのstatusを待ってから、ユーザーメッセージを送ります：

```jsonl
{"type":"session","request_id":"create-1","session_id":"deployment"}
{"type":"message","request_id":"turn-1","session_id":"deployment","content":"Summarize the deployment status"}
```

`ack`は有効なフレームを受け付けたことを示すもので、作業の完了ではありません。確認とエラーの対応付けには`request_id`、セッションのイベントには`session_id`を使います。ブラウザからの接続には、一致する`--allow-origin`が必要です：

```bash
octomind server --allow-origin http://localhost:3000
```

ACPはアクティビティをネイティブのセッション更新に対応づけ、`_octomind/command`リクエストに対応します。コマンドの完全なペイロードは[エディター連携](12-editor-integration.ja.md)を参照してください。どちらのトランスポートも、セッション作成時にスキーマを受け付けません。

## よくある質問

**回答がまだ文字列なのはなぜですか。** `--schema`が形を決めるのは`assistant.content`内の回答です。その文字列をJSONとして解析してください。イベントの外枠は変わりません。

**起動時にスキーマが拒否されるのはなぜですか。** ファイルが読め、正しいJSONで、最上位がオブジェクトであることを確認してください。モデルが構造化出力に対応していないと返す場合は、`--model`で対応するモデルを選びます。

**Octomindが失敗したのにパイプラインが成功に見えたのはなぜですか。** Bashでは`pipefail`を有効にして、後段のフィルターが生成側の失敗を隠さないようにします：

```bash
set -o pipefail
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -c 'select(.type == "assistant")'
```

## ソースの参照先

- [CLIとstdin](../../src/commands/run.rs)
- [イベントのペイロード](../../src/protocol.rs)
- [スキーマの読み込みと機能のゲート](../../src/session/completion.rs)
- [圧縮のJSON/XMLの選択](../../src/session/chat/conversation_compression/ai.rs)

## 関連項目

- [CLIリファレンス](../reference/01-cli-reference.ja.md)
- [ワークフロー](09-workflows.ja.md)
- [コンテキスト圧縮](08-compression.ja.md)
- [エディター連携](12-editor-integration.ja.md)
- [WebSocketサーバー](../integration/01-websocket-server.ja.md)
