# リモートAIエージェントセッションのWebSocketサーバー

OctomindのWebSocketサーバーで、Webクライアント、ボット、自動化ツールから、JSONフレームを通じてリモートのAIエージェントセッションを実行します。このガイドは、サーバーの設定、クライアントの例、トラブルシューティングを扱います。

## クイックスタート

```bash
# Start server
octomind server --host 127.0.0.1 --port 8080

# Connect with websocat
websocat ws://127.0.0.1:8080
```

接続すると、サーバーは歓迎の`status`フレームを送ります。セッションを作成か再開し、そのセッションの状態を待ってからプロンプトを送ります。`websocat`では、これらのJSONオブジェクトを別々の行に入力します：

```json
{"type":"session","request_id":"create-1","session_id":"my-session"}
```

`Session created: my-session`か`Session resumed: my-session`の後：

```json
{"type":"message","request_id":"message-1","session_id":"my-session","content":"Explain src/main.rs"}
```

`session`フレームはセッションを準備し、予約や委任の結果を届けるバックグラウンドタスクを開始します。`message`と`command`でも既存のセッションを直接読み込めますが、ないセッションを作ることはありません。

## サーバーを起動する

```bash
octomind server --host 127.0.0.1 --port 8080 --sandbox
```

| フラグ | 既定 | 説明 |
|------|---------|-------------|
| `TAG` | `default`(`assistant`) | エージェント名(例：`developer`)かローカルのロール名 |
| `--host` | `127.0.0.1` | バインドアドレス |
| `--port`、`-p` | `8080` | ポート。`0`は空きポートを選び、起動の行`WebSocket server started on ws://<addr>`がバインドしたアドレスを表示する |
| `--sandbox` | 設定の`sandbox`(`false`) | ファイルシステムの書き込みを現在の作業ディレクトリと、`~/.local/share`、`~/.npm`、一時フォルダーなどの一部のパスに制限 |
| `--allow-origin` | なし | 接続を許可するブラウザのorigin。繰り返し可 |

| 環境変数 | 説明 |
|-------------|-------------|
| `OCTOMIND_SERVER_TOKEN` | すべてのハンドシェイクが`Authorization: Bearer <token>`として提示する共有シークレット。未設定は認証なし。環境だけなので`ps`に出ない |
| `OCTOMIND_MEDIA_ROOT` | `message`の添付の読み込み元(既定`/home/octo/.octomind/media`) |

Unixでは、実行中のプロセスがOctomind 0.80.2以降であることを確認してください。古いバージョンはSIGHUPで終了することがあります。
設定を保存した後、サーバープロセスに`kill -HUP <pid>`を送ります。接続は開いたままで、実行中のターンは設定を保ち、新しいセッションと以降のターンは受け付けた変更を使います。待ち受けアドレス、許可origin、接続トークンは再起動が必要です。[設定の再読み込み](../usage/03-configuration.ja.md#実行中のプロセスを再読み込みするunix)を参照してください。

## 認証

自分用にサーバーを起動する組み込み側(デスクトップアプリ、エディター)は、`OCTOMIND_SERVER_TOKEN`に実行ごとのランダムなシークレットを設定し、すべての接続で送ってください：

```bash
OCTOMIND_SERVER_TOKEN="$(openssl rand -hex 16)" octomind server --port 0
```

```
GET / HTTP/1.1
Authorization: Bearer <OCTOMIND_SERVER_TOKEN>
```

正しいトークンのないハンドシェイクは、歓迎フレームの前に`HTTP 401`で拒否します。下の`Origin`の確認が先に実行されます。originが`--allow-origin`にないブラウザのページは何を送っても`403`で拒否し、許可originでもトークンがなければ`401`になります。

## ブラウザのorigin

ループバックで待ち受けるだけでは、ブラウザで開いたWebページからの接続を防げないため、サーバーはハンドシェイクの際にブラウザのoriginを確認します。受け付けた接続は、設定したツール一式を使い、セッションの応答を読めます。

そのためサーバーは、`--allow-origin`にない`Origin`ヘッダーを持つハンドシェイクを、歓迎フレームの前に`HTTP 403`で拒否します：

```bash
octomind server --allow-origin http://localhost:3000 --allow-origin https://dashboard.example.com
```

originはブラウザが送るとおりに完全一致で照合します(スキーム、ホスト、ポート。末尾スラッシュなし)。ネイティブのクライアント(`websocat`、下のPythonの例、Originヘッダーなしで設定したクライアント)は`Origin`ヘッダーを送らず、設定なしで接続します。

## プロセスごとに1つの主体

サーバーにはユーザーの概念がありません。1つのプロセスは1つのアイデンティティで動きます。設定、MCPサーバープロセス、OAuthトークンはプロセス全体で共有し、すべてのセッションで共有するので、どのセッションのツール呼び出しも同じ認証情報で出ます。`session_id`はただの名前でパスワードではないため、どの接続もどのセッションでも再開できます。

複数のユーザーに提供するには、ユーザーごとに1プロセスを実行し、各プロセスに別の`OCTOMIND_DATA_DIR`を与えます。これで、対応するすべてのプラットフォームで設定、OAuthの状態、セッション、ログ、キャッシュが分かれます。メディアは別のルートを使うので、ホストを共有する場合は`OCTOMIND_MEDIA_ROOT`も設定してください。ファイルシステムの分離が必要なら別々のOSアカウントかコンテナを使ってください。実行時のソケットディレクトリは`OCTOMIND_DATA_DIR`ではなくOSユーザーがキーです。

```bash
OCTOMIND_DATA_DIR="$HOME/.octomind-alice" OCTOMIND_MEDIA_ROOT="$HOME/.octomind-alice/media" \
  octomind server --port 8081
```

## ログ

ログは`OCTOMIND_DATA_DIR`下の`logs/websocket-debug.log`に書きます。上書きがなければデータルートはmacOS/Linuxで`~/.local/share/octomind`、Windowsで`%LOCALAPPDATA%/octomind`です。ファイルは起動時に開きます。設定の`log_level`の既定は`"info"`で、`RUST_LOG`がトレースのフィルターを上書きします。現在のトレースフィルターは、設定の`"none"`を含む認識できない値を`info`に対応づけるので、トレースを切るには`RUST_LOG=off`を使ってください。

```bash
RUST_LOG=debug octomind server
```

debugログを永続的に設定するには、データルート下の`config/config.toml`にこの最上位キーを設定します：

```toml
log_level = "debug"
```

## プロトコル

通信はWebSocket上のJSONメッセージです。

### クライアントからサーバーへ

**セッション作成**(自動命名)：

```json
{
  "type": "session",
  "request_id": "req-003"
}
```

**セッション作成**(名前指定か再開)：

```json
{
  "type": "session",
  "request_id": "req-004",
  "session_id": "my-session",
  "cwd": "/home/me/projects/app",
  "role": "developer",
  "capabilities": ["elicitation_v1"]
}
```

`session_id`は任意です。省くと自動命名のセッションを作ります。名前を渡すと、サーバーはデータディレクトリの`sessions/<session_id>.jsonl.zst`があればそのディスク上のセッションを再開し、なければその名前で新しいセッションを作ります。`status`の返答が2つを区別します。`"Session created: <id>"`か`"Session resumed: <id>"`です(`session`メッセージがAI呼び出しをすることはありません)。

`cwd`は任意で、セッションが動く既存の絶対パスのディレクトリです。octomindが作業ディレクトリから解決するものはすべてこれに従います。`AGENTS.md`、`.agents/`(ガードレール、スキル、ツール)、MCPサーバーが状態の範囲に使うプロジェクトIDです。セッションには保存しないので、バインドのたびに送ってください。1つのサーバーは多くのディレクトリのセッションを同時に持てます。`--sandbox`では書き込みはサーバー自身の起動ディレクトリ(と通常のデータと一時のパス)に限られるので、セッションのディレクトリはその下に置いてください。

`role`は任意で、このバインドで**作成**するセッションが、サーバーのロールの代わりに使うエージェントのタグかロール名です。タグはこのセッションのためだけに解決(MCPサーバーも起動)して固定し、後の再開でも保ちます。再開するセッションは、バインドの指定に関係なくすでに使うロールを保ちます。切り替えるには`role`コマンドを使います。解決に失敗したロールは`error`を返し、何も作りません。

`engine`は任意です。このバインドで**作成する**セッションを動かす、サーバーのマシンにある別のコーディングプログラムを`claude`のように指定します。[外部エンジン](#外部エンジン)を参照してください。

`resume`は任意で、このセッションの出力を読んでいて接続を失ったクライアントからの`{"stream": "<id>", "after": <stream_seq>}`です。[ストリームの位置と再開](#ストリームの位置と再開)を参照してください。

`max_cost`は省略可能です。ターンごとに適用するUSDの費用の上限で、`0`より大きい値です。上限を超えると、ターンは次のモデルへのリクエストの前に止まり、`cost`フレームに`end_reason`が入ります。次の`message`には新しい上限で応答します。このセッションでは`max_request_spending_threshold`の代わりになります。バインドのたびに送ってください。指定のないバインドは上限を外します。委任したエージェントの実行を含め、実行中のリクエストは中断しません。

`skills`は省略可能です。最初のメッセージから有効にするスキル名です。同じ名前で再びバインドしても有効のままです。読み込めない名前があると、バインドは`Skill <name> not found`で拒否されます。

実行中のターンに接続するバインドは、`max_cost`もスキルも変えません。外部のプログラム(`engine`項目)が実行するセッションは、両方の項目を拒否します。

`capabilities`は任意で、このクライアントが実装する機能です。バインドのたびに送ってください。

- `elicitation_v1`：クライアントがMCPサーバーの質問に答えます(下の[MCPのelicitation](#mcpのelicitation)を参照)。ない場合、セッションは断ります。セッションの出力を持つ接続のものです。
- `commands_v1`：バインドのackが、セッションで実行できるスラッシュコマンドを`commands`に列挙します(下を参照)。

`resume`つきのバインドはセッションの出力を引き継ぎます。以降、セッションが出すすべてのフレームは、別の接続が始めたターンの残りを含め、この接続に届きます。`resume`のないバインドは、稼働中の接続が持っていない(持ち主が切断した)場合にだけ引き継ぎます。そうでなければ、この接続が`message`か`command`を送ってそのターンを読むまで、出力はそのままです。

**キャンセル** — セッションの実行中のターンを止めます：

```json
{"type": "cancel", "request_id": "req-005", "session_id": "my-session"}
```

サーバーはターンの実行中でも、どの接続からの`cancel`フレームも読み、すぐにackします。ターンはCtrl+Cと同じように止まり、`"cancelled": true`を持つ通常の`cost`フレームで終わります(`error`フレームはない)。セッションが自分で始めたターン(予約、委任の結果)も止めます。実行中のターンがなければ、返るのはackだけです。

**終了** — サーバーのメモリからセッションを降ろします：

```json
{"type": "close", "request_id": "req-006", "session_id": "my-session"}
```

**elicitationの応答** — MCPサーバーの質問に答えます([MCPのelicitation](#mcpのelicitation)を参照)：

```json
{"type": "elicitation_response", "request_id": "req-007", "session_id": "my-session", "id": "e1", "result": {"action": "accept", "content": {"size": "L"}}}
```

長時間動くサーバーは、バインドしたすべてのセッションをメモリに保持します。`close`はセッションとそのセッション範囲の状態すべて(予約とバックグラウンド作業を含む)を捨て、`data`が`{"command_type": "close", "was_loaded": true|false}`の`status`で返します。セッションのログはディスクに残り、後の`session`バインドで再開します。セッションがターンを実行中は、busyの`error`で拒否します。

`message`と`command`のフレームには確立したセッションが必要です。メモリにもディスクにもない`session_id`に送ると：

```json
{
  "type": "error",
  "message": "Session not found: my-session. Send a \"session\" message first to create or resume a session."
}
```

サーバーは`message`/`command`フレームからセッションを自動で作ることはありません。

**メッセージ** — ユーザーの入力を送ります：

```json
{
  "type": "message",
  "request_id": "req-001",
  "session_id": "my-session",
  "content": "Explain the auth module"
}
```

**コマンドメッセージ** — セッションコマンドを実行します：

```json
{
  "type": "command",
  "request_id": "req-002",
  "session_id": "my-session",
  "command": "mcp",
  "args": ["list"]
}
```

`request_id`はすべてのクライアントフレームで任意です。ある場合、サーバーは即時の`ack`フレームと検証エラーで返すため、クライアントは順序だけに頼らず受け付けと拒否を対応づけられます。

**添付つきメッセージ** — 帯域外でアップロードし、不透明なIDで参照するメディア：

```json
{
  "type": "message",
  "session_id": "my-session",
  "content": "What is wrong with this screenshot?",
  "attachments": [
    {"id": "AbCdEf0123456789GhIjKlMn", "kind": "image", "media_type": "image/png", "name": "screenshot.png", "size": 1234}
  ]
}
```

`attachments`は任意です。添付が1つ以上あれば`content`は空でもかまいません。`kind`は`image`、`video`、`audio`です。`id`はASCII英数字ちょうど24文字で、パスとは解釈しません。サーバーはメディアルート(`OCTOMIND_MEDIA_ROOT`、既定`/home/octo/.octomind/media`)で名前が`<id>.`で始まるファイルを探します。書き込み側はファイルを`<id>.<ext>`として保存する必要があります。拡張子は、形式の検出とFiles UIで閲覧できるようにするために必須です。そうしたファイルはちょうど1つで、0件や複数はエラーです。ファイルは通常ファイルである必要があります(シンボリックリンクは拒否)。ファイルを開く前に、セッションのモデルが要求されたモダリティに対応するか(`image`は視覚、`video`は動画)を確認し、対応しなければメッセージ全体を`error`フレームで拒否します。`audio`の添付は読めることだけを検証し、まだモデルには転送しません。

画像の例を用意するには、現在のディレクトリに`screenshot.png`という名前の実際のPNGを置き、自分が管理するメディアルートで開始します(上のJSONの`size`は説明用のメタデータで、サーバーは実際のファイルを読みます)：

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/AbCdEf0123456789GhIjKlMn.png"
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" octomind server
```

`command`は先頭の`/`**なし**のスラッシュコマンド名です(全一覧は[セッションコマンド](../reference/02-session-commands.ja.md)を参照)。`args`は任意です。コマンドの経路は認識するコマンドだけを受け付けます。未知のコマンドは`error`フレームを返し、自由記述のAI入力とは**扱いません**。それには`message`フレームを使ってください。

`done`コマンド(`/done`)は会話を圧縮し、データを持つ`status`フレーム(`"Conversation compressed"`か`"Nothing to compress"`)で返します。引数があれば、次に結合した文章を後続のユーザーメッセージとして処理します：

```json
{"type":"command","session_id":"my-session","command":"done","args":["Summarize the remaining work"]}
```

**観察** — 接続をサーバーの全セッションの読み取り専用の観察者にします([観察者の接続](#観察者の接続)を参照)：

```json
{"type": "observe", "sessions": [{"session_id": "my-session", "stream": "3f9a0c6e2b7d41e8a5c09d6f1b2e7a34", "after": 41}]}
```

`sessions`は任意で、以前の観察者の接続がどこまで読んだかをセッションごとに示す印です。`observe`には`ack`ではなく`observing`フレームで答えます。

### 並行性

1つの接続は一度に1つのクライアントフレームを処理し、実行中に送ったフレームは待って順に実行します。例外は`cancel`、`run_log`、`elicitation_response`、`oauth_response`、`oauth_start`で、実行中のフレームの間でもすぐ処理します。
`run_log`は親セッションのロックを取りません。
接続をまたいでは、セッションごとのロックが、セッションが別のリクエストやinboxの作業を処理中の`message`や`command`を拒否します：

```json
{
  "type": "error",
  "message": "Session 'my-session' is busy processing another request. Please wait.",
  "request_id": "req-001"
}
```

busyのエラーは拒否したフレームの`request_id`を返します(フレームになければ省略)。

サーバー全体で処理中のリクエストが多すぎる場合([通信の上限](#通信の上限)を参照)、メッセージは`WebSocket server is busy processing another request. Please wait.`になり、エラーは`"code": "server_busy"`を持ちます。拒否されたフレームは実行されていないので、後でもう一度送ってください。

次のリクエストを送る前に完了を待ってください。AIのターンは`cost`で終わり、失敗した場合(先に`error`フレーム)や停止した場合も同じです。コマンドは`data`を持つ`status`か`error`で終わります。引数つきの`done`は後続のAIターンの前にコマンドの状態を送るので、そのターンの`cost`も待ってください。ターンの開始前に拒否した`message`(未知や使用中のセッション、読めない添付)は、`request_id`を持つ`error`で終わり、costフレームはありません。別のセッションの並行作業には別の接続を使ってください。

ターンは開始した接続に依存しません。そのクライアントが切断しても、ターンは動き続け、フレームはセッションの次のバインドのために保持します([ストリームの位置と再開](#ストリームの位置と再開)を参照)。終わるまで、そのセッションの他のフレームはbusyエラーになります。セッションの出力を持つ接続は一度に1つです。現在のターンを始めた`message`や`command`の接続で、後のバインドが引き継いだ場合を除きます(上の`resume`を参照)。バックグラウンドのターン(予約、委任の結果)はその持ち主にストリームし、持ち主がなければ保持するだけです。

### サーバーからクライアントへ

サーバーは、検証したJSONフレームを処理する前に汎用の`ack`を送ります。例外は次のとおりです。`session`はバインドの成否の後にackするのでストリームの位置を報告でき、`observe`には`observing`が返り、`oauth_response`と`oauth_start`は汎用の`ack`なしですぐ処理します。`ack`は受信の確認で、実行の成功ではありません：

```json
{
  "type": "ack",
  "request_id": "req-001",
  "message_type": "message",
  "session_id": "my-session",
  "status": "received"
}
```

入力に含まれなかった`request_id`と`session_id`は省きます。不正なJSONと検証の失敗は`ack`を出さず、代わりに`error`フレームを出します。ただし復号した`run_log`リクエストの検証失敗は、`error`項目を持つ`run_log`の返答を使います。復号したフレームがプロトコル検証に失敗すると、エラーは`request_id`を返します。`message`フレームのエラーも返し、未知のコマンドのエラーを含む一部のコマンドのエラーは省きます。応答のストリームはリクエストIDを返しませんが、`message`のターンを閉じる`cost`フレームは返します(費用の追跡を参照)。

`session`フレームの`ack`はさらに`capabilities`を持ち、他のackにはありません：

- `message_attachments_v1` — `message`フレームに`attachments`を含められる。
- `session_control_v1` — サーバーは`cancel`と`close`フレーム、バインドの`role`を受け付け、ターンを閉じるcostフレームにリクエストの`request_id`を返す。
- `run_events_v1` — 委任した`tap`実行は独自のライブイベントストリームと`run_log`の再生を持つ。
- `stream_resume_v1` — セッションの出力は`stream_seq`を持ち、バインドは`resume`できる(下)。
- `elicitation_v1` — MCPサーバーはツール呼び出しの途中でユーザーに入力を求められる(下)。クライアントは`session`バインドで`"capabilities": ["elicitation_v1"]`を列挙して参加する。ない場合、セッションはすべてのelicitationを断る。
- `commands_v1` — `session`バインドで列挙するクライアントは、そのバインドのackで`commands`を受け取る。セッションが実行できるスラッシュコマンドを`/help`の順に、各々`{"name", "description", "hint"?}`で。`name`は先頭の`/`がなく`command`フレームが運ぶもの(独自コマンドは`run <name>`と列挙)。`hint`は`[provider:model]`のような引数の形で、引数を取らない場合にだけない。CLI自身のターミナルに作用するコマンド(`copy`、`reply`、`clear`、`new`、`image`、`video`、`analyze`、`exit`)は除く。一覧はセッションが使う設定に従うので、バインドのたびにackから読む。この機能がなければackに`commands`はない。
- `observe_v1` — サーバーは`observe`フレームを受け付け、その接続を読み取り専用の観察者にする([観察者の接続](#観察者の接続)を参照)。`observing`フレームにも列挙する。
- `engine_<id>_v1` — このマシンにインストール済みの[外部エンジン](#外部エンジン)ごとに1つ(例: `engine_claude_v1`)。`observing`フレームにも列挙する。

```json
{"type":"ack","message_type":"session","session_id":"my-session","status":"received","capabilities":["…","commands_v1"],"commands":[{"name":"help","description":"Show this help message"},{"name":"model","description":"View or change current AI model","hint":"[provider:model]"}],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":0}
```

#### プロバイダーの再試行

`retry`フレームは、ターンが再試行を待つ間、失敗したモデルリクエストを示します。`purpose`は`main`か`compression`(圧縮の判断と要約)です。`provider`と`model`はOctomindが送ったリクエストを示し、`octohub:auto`などのプロキシの別名は上流で解決します。`attempt`は再試行を1から数え、`max_retries`は最初のリクエストを含みません。`reason`は`HTTP 503`、`connection error`、汎用の`request failed`などの短い原因で、応答本文や認証情報は含みません。
クライアントは`message`をそのまま表示できます。retryフレームはターンを終えません。

```json
{"type":"retry","purpose":"compression","provider":"octohub","model":"auto","attempt":1,"max_retries":1,"delay_ms":30000,"reason":"request failed","message":"Model request failed [compression, octohub:auto] (request failed) — retrying in 30s, retry 1/1","session_id":"my-session","stream_seq":7}
```

#### ストリームの位置と再開

サーバープロセスに読み込んだセッションは、1つの出力**ストリーム**を持ちます。不透明な16進IDで識別し、プロセスの再起動やセッションの終了と再読み込みで変わります。セッションが出すすべてのフレーム(`assistant`、`thinking`、`tool_use`、`tool_result`、`cost`、`status`、`error`、`mcp_notification`、`skill`、`evolution`、`injected`、`retry`、`elicitation`)は、最上位の`stream_seq`を持ちます。ストリームごとに1、2、3…と欠番なしで、接続がバインドされていない間に出したフレームも含みます。その接続の1つのクライアントフレームだけに答えるフレーム(`ack`、`run_log`、バインド自身の`status`、`close`の返答、ターン開始前に拒否するエラー(busy、`Session not found`、不正な添付、`Internal error`、不正な入力))は持ちません。
`run_event`は実行ごとの独自の`seq`を保ちます。

```json
{"type":"assistant","content":"The auth module validates credentials.","session_id":"my-session","stream_seq":7}
```

成功したバインドのackは、ストリームと、これまでに割り当てた最大の`stream_seq`(なければ0)を報告します：

```json
{"type":"ack","request_id":"bind-2","message_type":"session","session_id":"my-session","status":"received","capabilities":["message_attachments_v1","session_control_v1","run_events_v1","stream_resume_v1","elicitation_v1","commands_v1","observe_v1"],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":7,"resumed":true}
```

失敗したバインドのackは`stream`や`stream_seq`を持ちません。サーバーは各ストリームの新しいフレームを、ストリームごとに最大2 MiBと4096フレーム保持します(古いものから捨て、最新のフレームは大きくても必ず保つ)。接続を失ったクライアントは`"resume": {"stream": "<id>", "after": <last stream_seq it received>}`で再びバインドします。ストリームが一致し、その位置より後のすべてのフレームがまだ保持され、それらが1回の再生(8 MiBと4096フレーム。接続の送信上限の半分なので、それより大きい1つの保持フレームは再生しない)に収まる場合、ackは`"resumed": true`を持ち、フレームがすぐ順に、最初の送信とバイト単位で同じ形で続き、バインドの`status`や新しいフレームより先に届きます。その後、実行中のターンの残りを含めてストリームが続きます。そうでなければackは`"resumed": false`で何も再生せず、クライアントは自分の保存から状態を読み直します。`resumed`はバインドが再開を求めた場合にだけあります。

成功したAIのターンはフレームの**ストリーム**として届きます。0個以上の`thinking`、`tool_use`、`tool_result`、`assistant`フレームで、ターンの終わりを示す最後の`cost`フレームで終わります。

`code`呼び出し(コードモード。[MCPツール](../usage/07-mcp-tools.ja.md#スクリプトから外部ツールを呼ぶcodeツール)を参照)には、スクリプトの各ツール呼び出しの`tool_use`と`tool_result`フレームが続き、呼び出しの開始と終了のたびに送ります。`tool_id`は`<code tool_id>:<n>`で、`n`はスクリプトが開始した順の番号です。

**アシスタントの応答：**

```json
{
  "type": "assistant",
  "content": "The auth module validates credentials and creates sessions.",
  "session_id": "my-session"
}
```

`step`は、外部ワークフローのJSONL出力が使う任意のassistantの項目で、通常のWebSocketのセッション応答では省きます。

**思考の内容**(拡張思考のモデル)：

```json
{
  "type": "thinking",
  "content": "I will inspect the available tools first.",
  "session_id": "my-session"
}
```

**委任したエージェントの実行(`run_events_v1`)：**

`session`フレームで親をバインドすると、そこにバインドしたすべての接続が`tap(action="run")`のエージェントの`run_event`フレームを受け取ります。親のターン中もターンの間も(`pending_work: true`の`cost`の後を含め)すぐに届きます。切断したクライアントがあっても記録は止まりません。再接続し、バインドして、再生を要求してください。
tapの子の思考、文章、ツールは、素の親の`thinking`、`assistant`、`tool_use`、`tool_result`フレームとしては届かなくなりました。親自身の出力と、子エージェントの最終的なinboxへの返却は、従来の形を保ちます。
CLI、JSONL、ACPのtap出力は変わりません。

```json
{"type":"run_event","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","seq":17,"event":{"kind":"assistant","content":"Checking the implementation…"}}
```

`seq`は実行IDごとに1から始まり、出したイベントごとに増えます。同じ実行IDの再開は続きから数えます。`event`は次のいずれかの形です：

```json
{"kind":"prompt","content":"Review the implementation"}
{"kind":"assistant","content":"Response chunk"}
{"kind":"thinking","content":"Reasoning chunk"}
{"kind":"tool_use","tool":"read","tool_id":"call-1","params":{"path":"src/main.rs"}}
{"kind":"tool_result","tool_id":"call-1","content":"File contents","success":true}
{"kind":"usage","cost":0.12,"input_tokens":1200,"output_tokens":300}
{"kind":"status","status":"running"}
{"kind":"status","status":"failed","error":"Failure details"}
```

状態は起動時が`running`で、終了時が`done`、`failed`、`cancelled`です。`error`は任意です。promptイベントは、初回と再開の各ターンで子に送ったタスクを持ちます。ツール結果は終端の更新だけを含みます。
Usageは子の累積の`octomind.usage`メタデータを反映します。実行イベントに対応づけられない更新は記録して飛ばし、実行は止めず、以降のイベントのストリームも妨げません。

親のターンの終了を待たずに再生を要求します：

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","request_id":"log-1"}
```

有効なリクエストは通常の`ack`を受け、その後：

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","status":"running","source":"live","seq":3,"truncated":false,"events":[{"kind":"status","status":"running"},{"kind":"prompt","content":"Review the implementation"},{"kind":"assistant","content":"Checking…"}],"request_id":"log-1"}
```

この親のレジストリで実行が動いている間、`source`は`live`です。連続するassistantやthinkingのチャンクはスナップショットでまとめます。バッファは実行ごとに内容4 MiBか4096イベントが上限で、必要なら古いイベントを捨てて`truncated`が`true`になります。終端イベントはライブのバッファを解放し、再開はそのターン用の新しいバッファを始めます。

ライブのスナップショットとその`seq`は、イベントの発行と不可分に取得します。再生を待つ間は、その実行の受信`run_event`フレームをバッファしてください。スナップショットを適用し、返答の`seq`以下の`seq`を持つバッファ済みやライブのフレームを捨て、大きい番号のフレームを順に適用します。これでイベントが返答より先に届いても、欠けや重複チャンクを防げます。`truncated: true`の場合、スナップショットは古い内容を明示的に省いています。

そうでなければ`source`は`disk`です。既存のセッションローダーが`<sessions dir>/<run_id>.jsonl.zst`を読みます。保存したuser、assistant、thinking、ツール呼び出し、ツール結果のメッセージが対応するイベントになり、システムメッセージと印は飛ばします。ディスクの再生は、ローダーが復元した会話(圧縮と復元の境界を含む)を反映し、ライブのスナップショットと同じ内容とイベントの上限があります。上限に達した返答は`truncated: true`です。
保存したツールメッセージには現在successの項目がないため、ディスクの`tool_result`イベントは`success`を省きます。クライアントは不在を成功と解釈してはいけません。状態は分かれば親のレジストリから、なければ`unknown`で、`role`は不明なら省きます。`seq`は保持する実行記録の最後に観測した順番で、なければ0です。渡した`request_id`は返します。セッションが使用量を記録していれば、最後の`usage`イベントが合計を持ちます(費用は実行自身の下位の委任を含む)。使用量の記録がないセッションは出しません。

`"summary":true`では返答の項目は同じですが、`events`は最新の`usage`イベントだけ(分からなければ空)で、`truncated`は`false`です。この項目より前のサーバーは無視して全ログを送ります。

実行IDは、生成される`tap-<role-slug>-<6 lowercase hex digits>`の形に一致する必要があります。検証と再生の失敗は、ターンレベルの`error`フレームではなく、`error`項目を持つ`run_log`の返答を使います。不正なIDは`ack`なしで拒否し、有効なリクエストは再生の前に`ack`を受けます。失敗の返答はセッションID、実行ID、任意のリクエストIDを返し、`role`を省き、次の形です：

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-missing-000000","status":"unknown","source":"disk","seq":0,"truncated":false,"events":[],"error":"run not found: tap-missing-000000","request_id":"log-1"}
```

成功の返答は`error`を省きます。ライブのデータもセッションファイルもない場合、エラーメッセージは`run not found: <id>`です。再生の失敗は、開いている親のターンを失敗にしません。

**ツールの実行：**

```json
{
  "type": "tool_use",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "params": {"action": "list"},
  "session_id": "my-session"
}
```

**ツールの結果：**

```json
{
  "type": "tool_result",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "content": "No capabilities installed in any tap.",
  "success": true,
  "session_id": "my-session"
}
```

**費用の追跡** — すべてのカウンターと費用は、このリクエストだけでなくセッションの累積です：

```json
{
  "type": "cost",
  "session_tokens": 9500,
  "session_cost": 0.0,
  "input_tokens": 5000,
  "output_tokens": 1000,
  "cache_read_tokens": 3000,
  "cache_write_tokens": 500,
  "reasoning_tokens": 0,
  "session_id": "my-session"
}
```

`session_cost`は常に数値です。価格が不明なリクエストは`0`として数え、そのときイベントには`unpriced: true`が入ります。

`end_reason`は、バインドの`max_cost`で止まったターンにだけ現れます。値は`cost_limit`です。

`pending_work: true`はターンが残した作業が自分で後続のターンをストリームすることを示し、`cancelled: true`は`cancel`フレームがターンを止めたことを示します。どちらもfalseなら省きます。

`request_id`は、このcostが閉じるターンのクライアントフレームのIDを返します。セッションが自分で実行するターン(`message`の前に処理する注入作業や、バックグラウンドのinboxのターン)のcostは持たないので、クライアントはcostフレームを数えず、自分のリクエストの終わりを正確に対応づけられます。すべてのターンは自分のcostで閉じます。失敗したターンは先に`error`フレームを送り、`cancel`で止めたターンは`error`フレームを送りません。

**状態：**

```json
{
  "type": "status",
  "message": "Command '/mcp list' executed successfully",
  "session_id": "my-session",
  "data": { "command_type": "mcp" }
}
```

`session_id`と`data`はどちらも任意です。接続時の歓迎のstatusは`session_id`を省きます。コマンド完了のstatusは常に`data`を含み、コマンドのメタデータ(単純に処理したコマンド)か、コマンドの構造化JSON結果(`mcp list`、`info`など)です。これによりクライアントは、コマンドの完了と接続やセッションの状態フレームを区別できます。

**エラー：**

```json
{
  "type": "error",
  "message": "session_id cannot be empty",
  "request_id": "req-001"
}
```

`request_id`は、サーバーがエラーをクライアントが渡したIDに対応づけられる場合にだけ現れます。

**MCPの通知：**

```json
{
  "type": "mcp_notification",
  "server": "filesystem",
  "method": "notifications/tools/list_changed",
  "params": {},
  "tool_id": "call_123"
}
```

`tool_id`は任意で、MCPの進捗トークンをツール呼び出しに対応づけられる場合に現れます。

**スキルのライフサイクル：**

```json
{
  "type": "skill",
  "action": "activate",
  "name": "programming-rust",
  "trigger": "file(Cargo.toml)",
  "session_id": "my-session"
}
```

**根拠のある行動進化のライフサイクル**(フレームは定義されたままだが、現在のoctomindのコードは生成しない)：

```json
{
  "type": "evolution",
  "action": "promoted",
  "id": "evo-schema-check-a1b2c3d4",
  "name": "evolved-schema-check-a1b2c3",
  "kind": "validator",
  "state": "active",
  "scope": { "project": "octomind", "domain": "developer" },
  "session_id": "my-session"
}
```

進化は`data`つきの`status`ではなく専用のイベントです。既存のクライアントはデータを持つstatusをコマンドの完了と扱うためです。

**注入されたメッセージ** — ユーザー以外がセッションに追加したメッセージで、AIが処理する直前に出します：

```json
{
  "type": "injected",
  "source_kind": "schedule",
  "source_label": "schedule abc12345",
  "content": "Run the test suite",
  "session_id": "my-session"
}
```

`source_kind`は次のいずれかです：`schedule`、`monitor`、`background_job`、`tap_run`、`skill`、`skill_validator`、`inject`、`webhook`、`guardrail_hook`、`guardrail_validator`。

セッションを読み込むと(バインドか、ディスク上のセッションへの`message`や`command`で)、サーバーはセッションを降ろすまで(`close`、`/exit`)、そのセッションのバックグラウンド監視を1つ実行します。セッションのinbox(予約、バックグラウンドのエージェント、webhook、委任の結果)を監視します。これらは**ユーザーのプロンプトなしに非同期で**発火し、`injected`フレームの後に通常の`thinking`/`tool_use`/`tool_result`/`assistant`/`cost`のストリームが続きます。監視は接続ではなくセッションに属します。時刻指定やアイドルの予約、全クライアントが切断した後に届いた委任の結果も実行し、フレームはセッションのストリームに載ります。後で`resume`でバインドするクライアントはそれを読み、[観察者](#観察者の接続)は即時に受け取ります。クライアントは、`message`への直接の応答だけでなく、いつ届くサーバーフレームも扱ってください。

#### MCPのelicitation

MCPサーバーが`elicitation/create`を送ると、`elicitation_v1`でバインドしたクライアントは`elicitation`フレームを受け取ります。`params`はMCPのリクエストそのまま(`message`と`requestedSchema`を持つ`"mode":"form"`か、URLモード)です。質問が既知のツール呼び出しに属する場合は`tool_id`があります。

```json
{"type":"elicitation","session_id":"my-session","id":"e1","server":"forms","tool_id":"call-1","params":{"mode":"form","message":"Pick a size","requestedSchema":{"type":"object","properties":{"size":{"type":"string"}}}}}
```

同じ`id`とMCPの結果(`action`は`accept`、`decline`、`cancel`。`content`は`accept`に付く)を持つ`elicitation_response`で答えます：

```json
{"type":"elicitation_response","session_id":"my-session","id":"e1","result":{"action":"accept","content":{"size":"L"}}}
```

応答は、セッションのターンが実行中でもすぐにackして適用します。保留中の質問のない`id`(回答済み、またはツール呼び出しが終了)には、応答の`request_id`を返し`"code": "elicitation_gone"`を持つ`error`フレームが返ります。プロキシがエラー文を書き換えることがあるので、codeで判定してください：

```json
{"type":"error","message":"no pending elicitation 'e1'","request_id":"req-007","code":"elicitation_gone"}
```

質問は、セッションの出力を持つ接続(上の`resume`を参照)の直近のバインドが`elicitation_v1`を列挙した場合に、その接続が答えます。そうでなければセッションは断ります。対応する接続が出力を引き継ぐと、サーバーはバインドのackと再開フレームの後に未回答の`elicitation`フレームをすべて再送するので、クライアントは`id`で重複を除いてください。質問は、ツール呼び出しの終了、出力を持つ稼働接続がなくなった場合、セッションの終了で、`cancel`として終わります。クライアントはターンの`cost`フレームが届いたら、開いたフォームを閉じてください。

#### MCPのブラウザOAuth

信頼するAPIは、セッションのバインドで持ち主のWebSocket接続を参加させます：

```json
{"type":"session","session_id":"my-session","capabilities":["oauth_v1"],"oauth_redirect_uri":"https://octomind.run/oauth/callback"}
```

実際のブラウザのコールバックを渡します。HTTPSか、ローカル開発用のループバックのHTTPです。認証情報、クエリ、フラグメントは使えません。信頼できないブラウザが選んだリダイレクトは使わないでください。読み込み済みセッションの再バインドでも変えないでください。機能がなければ従来のサインインの動作は変わりません。

入れ子のtapからを含め、リクエストは、メインセッションを`oauth_v1`付きでバインドしたすべての接続に送ります。出力の持ち主がどれかは問わず、どの接続からも返答できます。`url`はそのまま開いてください。`via`は任意で、分かる場合は発生元のtap実行を示します。

```json
{"type":"oauth_request","session_id":"my-session","id":"opaque-id","server":"calendar","resource":"https://calendar.example/mcp","url":"https://provider.example/authorize?...","via":"tap-run-id"}
```

起動中か実行中のターンの間に、返されたstateと、`code`と`error`のちょうど一方で返答します。飛ばすには`"error":"access_denied"`とリクエストURLのstateを送ります。尋ねる相手がいないときは`"error":"interaction_required"`を送ります。作業はそのサーバーなしで続き、試行は`cancelled`で終わります。

```json
{"type":"oauth_response","session_id":"my-session","id":"opaque-id","state":"provider-state","code":"provider-code"}
{"type":"oauth_result","session_id":"my-session","id":"opaque-id","server":"calendar","status":"connected"}
```

結果の状態は`connected`、`cancelled`、`failed`、`expired`です。試行は最長5分待ちます。
不正、無効、state違い、使用済み、期限切れのOAuth応答には、返答したソケットに`oauth_gone`コードの非公開の`error`が返り、保留中のリクエストは消費しません。
その`request_id`はターンIDではなく応答のOAuthの`id`です。IDがASCIIの英字、数字、ドット、アンダースコア、ハイフンの1〜128文字でなければ省きます。
切断中も認可は交渉したブラウザ経路を使い、対応できる持ち主を待ちます。
再びバインドした持ち主は、未回答のリクエストと直近60秒の最大32件の結果を受け取ります。
`id`で重複を除いてください。再送する結果はセッション、リクエストID、サーバー名、状態だけです。これらの非公開フレームは、ストリーム再生、チャットやtapのログ、観察者への送信に含まれません。PKCEとトークン交換は発生元の試行内に残り、トークンはこのプロトコルを通りません。

ユーザーは、ターンが動いていないときに後からサインインすることもできます。リクエストの`server`と`resource`(MCPサーバーのアドレス、任意)を保存し、バインドのackが`oauth_start_v1`を列挙していれば、自分で決めた`id`と一緒に送ります：

```json
{"type":"oauth_start","session_id":"my-session","id":"client-id","server":"calendar","resource":"https://calendar.example/mcp"}
```

モデルは呼び出しません。サーバーは、その`id`の`oauth_request`、続いて`oauth_result`を返します。有効なトークンがすでにあれば、結果だけが届きます。同じサーバーへのリクエストがまだ待機中なら、代わりにそのリクエストを元の`id`で再送します。サーバーのツールは、セッションの次のターンから使えます。コードが`oauth_unavailable`で`request_id`があなたの`id`の`error`は、ここではサインインを始められないことを示します。フレームが不正か、セッションが読み込まれていないか、この接続がセッションを`oauth_v1`付きでバインドしていません。

#### 外部エンジン

セッションは、octomind自身の代わりに別のコーディングプログラムで動かせます。そのプログラムは、自分のサインイン、自分のモデル、自分のツールで作業します。[外部エンジン](06-outside-engines.ja.md)には、完全なクライアント、各プログラムのサインイン、プログラムごとの違いがあります。セッションを作成するときに`engine`でプログラムを指定します。

```json
{"type":"session","session_id":"my-session","engine":"claude","cwd":"/home/me/projects/app","role":"developer"}
```

| `engine` | プログラム | `PATH`に必要なコマンド |
|----------|---------|--------------------------------|
| `octomind`(省略時も同じ) | octomind自身 | なし |
| `claude` | Claude Code | `claude` |
| `codex` | Codex | `codex-acp` |
| `antigravity` | Antigravity | `agy` |
| `opencode` | OpenCode | `opencode` |
| `pi` | Pi(Windowsを除く) | `pi-acp`と`pi` |

セッションのエンジンと`cwd`は、作成後に変わりません。毎回のバインドで同じ`engine`を送ってください。省略したバインドや別のエンジンを指定したバインドは拒否されます。プログラムはマシンへの完全なアクセスを持ち、許可を求めることはありません。octomindは、プログラムの指示にロールの`system`テキストを加え、ロールのMCPサーバーのツールを渡します。octomind自身のツールは渡しません。

フレームは上で説明したものと同じで、違いは次のとおりです。

- `cost`にはプログラムが報告したトークン数が入ります。利用者はプログラムの提供元に支払うため、`session_cost`は常に`0`です。
- バックグラウンドのコマンドが終わった後など、プログラムが自分でターンを始めたときは、`source_kind`が`background_job`の`injected`フレームで始まります。
- ターンの実行中は、プログラムが何も出さなくても、`data`のない`status`が1分ごとに届きます。
- プログラムから利用者への質問は`elicitation`フレームで届きます。
- 使えるコマンドは`model`と`effort`だけです。応答の`new_model`はプログラム自身のモデルIDで、プログラムが既定のモデルを使っている間は空です。ターンの`cost`の後、応答したモデルが前と違う場合は`model`のstatusで知らせます。

プログラムは最初のメッセージで起動します。マシンのメモリにこれ以上の余裕がないとき、サーバーは最も長く待機しているプログラムを終了します。`cancel`に5秒以内に反応しないプログラムも終了します。次のメッセージは、プログラム自身のファイルから会話を続けます。

このようなセッションのエラーには`code`が付きます。ターン中のエラーの後には、通常どおりそのターンの`cost`が届きます。

| `code` | 意味 |
|--------|---------|
| `engine_unavailable` | octomindがこのエンジンを知らない、またはプログラムがインストールされていない |
| `engine_sign_in` | 利用者がプログラムにサインインするか、キーを渡す必要がある |
| `engine_limit` | プログラムの提供元にある利用者自身のアカウントの枠を使い切った |
| `engine_session_lost` | プログラムにこの会話がもうない |
| `engine_failed` | それ以外のすべて。プログラム自身の言葉で伝える |

#### 観察者の接続

観察者は、どのセッションも操作せず、サーバーのセッションの動きを記録します。1つの観察者接続は、クライアントがバインドしていない間に動くターンを含め、すべてのセッションの出力を見ます。接続がセッションをバインドする前に`observe`を一度送ります(バインドの後は、`observe must come before any session bind on a connection`で拒否します。セッションの出力を持つか質問に答える接続はやめられないためです)。接続はその生存中ずっと観察者です。他のクライアントフレーム(`session`、`message`、`cancel`、2回目の`observe`など)には`{"type":"error","message":"observer connections are read-only"}`で答え、接続は開いたままです。観察者はセッションの出力を持たず、elicitationに答えず、バインドしたクライアントにも数えません。観察者は何人でも接続でき、各々がすべてを受け取ります。

サーバーが観察者に送るフレーム：

1. 常に最初に`observing`。バインドのackが列挙するのと同じ`capabilities`(`observe_v1`を含む)を持つ：

   ```json
   {"type":"observing","capabilities":["message_attachments_v1","…","observe_v1"]}
   ```

2. サーバーで開いている各ストリームについて、`stream_open`、次にそのストリームの再生。後で開くストリーム(セッションの読み込み)は、最初のフレームの前に`last_seq` 0と`gap` falseの`stream_open`を送る：

   ```json
   {"type":"stream_open","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","last_seq":41,"gap":false}
   ```

3. セッションのストリームが番号を振る各フレームについて、再生か即時で`observed`。`frame`は`stream_seq`を含む、バインドしたクライアントが読むフレームそのもの：

   ```json
   {"type":"observed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","frame":{"type":"assistant","content":"Done.","session_id":"my-session","stream_seq":42}}
   ```

4. セッションを降ろすと(`close`、`/exit`)`stream_closed`。再び読み込むと新しいストリームを開く：

   ```json
   {"type":"stream_closed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34"}
   ```

1つのセッションのフレームは順に届き、再生は即時のフレームに欠けも重複もなくつながります。再生は`resume`バインドが使うのと同じ2 MiBの保持から来ます：

- **同じ**`stream`を持つセッションの印は、`after`より大きい`stream_seq`の保持フレームを再生します。最も古い保持フレームの番号が`after + 1`より大きければ`gap`は`true`です。保持が観察者の見ていないフレームを捨てたので、`after`と最初の再生`stream_seq`の間の出力は失われたと記録してください。
- 印がないか、`stream`が異なる印(セッションの再読み込みかサーバーの再起動)は、すべての保持フレームを再生します。最も古い保持の`stream_seq`が1より大きければ`gap`は`true`です。

1回の`observe`が再生するのは全体で最大8 MiBと4096フレーム(接続の送信上限の半分)なので、再生は常に収まります。フレームが収まらないストリームは新しいものだけを再生して`gap`を`true`にします(何も受け取らないストリームも同じ)。省いたフレームは後で再生しないので、保持が捨てたフレームと同じく、その範囲は失われたと記録してください。予算全体より大きい1つの保持フレームは、観察者には再生しません。

観察者の送信上限は他の接続と同じです。追いつけない観察者は切断され、印を持って再接続します。1つのクライアントフレームに答えるフレーム(`ack`、`run_log`、バインドのstatus)は、リクエストを送った接続のもので、観察されません。

## クライアントの例

### JavaScript/TypeScript

```typescript
// Start the server with --allow-origin matching your page's origin.
const ws = new WebSocket('ws://127.0.0.1:8080');
let sessionId = '';
let promptSent = false;

ws.onopen = () => {
  ws.send(JSON.stringify({
    type: 'session',
    request_id: 'create-1',
    session_id: 'my-session'
  }));
};

ws.onmessage = (event) => {
  const msg = JSON.parse(event.data);
  switch (msg.type) {
    case 'status':
      if (msg.session_id && !promptSent) {
        sessionId = msg.session_id;
        promptSent = true;
        ws.send(JSON.stringify({
          type: 'message',
          request_id: 'message-1',
          session_id: sessionId,
          content: 'Explain the auth module'
        }));
      }
      break;
    case 'assistant':
      console.log('AI:', msg.content);
      break;
    case 'tool_use':
      console.log('Tool:', msg.tool, msg.params);
      break;
    case 'cost':
      console.log('Turn complete; session tokens:', msg.session_tokens);
      break;
    case 'error':
      console.error('Error:', msg.message);
      break;
  }
};
```

### Python

まずクライアントの依存をインストールします：

```bash
python3 -m pip install websockets
```

```python
import asyncio
import json
import websockets

async def main():
    async with websockets.connect('ws://127.0.0.1:8080') as ws:
        # Create session
        await ws.send(json.dumps({
            'type': 'session',
            'session_id': 'my-session'
        }))

        while True:
            msg = json.loads(await ws.recv())
            if msg['type'] == 'error':
                raise RuntimeError(msg['message'])
            if msg['type'] == 'status' and msg.get('session_id'):
                session_id = msg['session_id']
                break

        # Send message
        await ws.send(json.dumps({
            'type': 'message',
            'session_id': session_id,
            'content': 'Explain the auth module'
        }))

        # Process responses
        async for message in ws:
            msg = json.loads(message)
            if msg['type'] == 'assistant':
                print(f"AI: {msg['content']}")
            elif msg['type'] == 'cost':
                break
            elif msg['type'] == 'error':
                raise RuntimeError(msg['message'])

asyncio.run(main())
```

## よくある質問

| 症状 | 確認すること |
|---------|---------------|
| ブラウザのハンドシェイクが403を返す | 上のとおり、ページの正確なoriginに一致する`--allow-origin`で起動する。 |
| `ack`は届くがアシスタントの文章がない | コマンドは`status.data`で完了する。終端の`error`フレームも処理する。 |
| セッションがbusy | 他の接続の完了か、バックグラウンド作業の終了を待つ。 |
| 添付がないか未対応 | 設定したメディアルート、一意のIDのファイル名、モデルのモダリティ対応を確認する。 |
| UIがアイドルなのにイベントが届く | inboxの作業が求めていないストリームを作る。フレームの受信を続ける。 |
| MCPツールの質問が断られる | `"capabilities": ["elicitation_v1"]`でバインドし、`elicitation`フレームに答える。 |
| バイナリのアップロードが拒否される | JSONのテキストフレームを送る。メディアは帯域外に保存し、添付の参照を送る。 |

サーバーにTLSはありません。`OCTOMIND_SERVER_TOKEN`がすべてのクライアントを認証し、ない場合はどのローカルプロセスも接続できます。リモートデプロイでは認証つきのTLSプロキシと、アイデンティティごとのプロセス境界を使ってください。

## 検証

- `message.session_id`と`command.session_id`は空でない文字列が必要。`session.session_id`は任意で、ある場合はセッションの準備に渡す
- `session_id`は素の名前である必要がある。`/`や`\`を含むもの、`.`と`..`という名前は拒否する

- メッセージに添付が1つ以上ない限り、`content`は空でない
- `request_id`は任意だが、渡す場合は空でなく256バイト以下
- メッセージの`content`は10MBまで
- 添付の`id`はASCII英数字ちょうど24文字
- コマンドは空でない文字列(先頭の`/`なし)
- コマンドの`args`は任意
- `session.cwd`がある場合は、存在するディレクトリの絶対パス
- `session.role`がある場合は空でない
- `session.resume`がある場合は、空でない`stream`と数値の`after`が必要
- `cancel.session_id`、`close.session_id`、`run_log.session_id`は空でない
- `elicitation_response.session_id`と`elicitation_response.id`は空でない。`result.action`は`accept`、`decline`、`cancel`
- `run_log.run_id`は生成されたtap実行ID

不正なJSONフレームは`Invalid JSON:`で始まるメッセージの`error`を返し、接続は**開いたまま**です。検証の失敗も同じなので、クライアントは回復して送り続けられます。

### 通信の上限

内容の検証とは別に、通信の層が次を強制します：

- **最大フレームとメッセージサイズ：10MB。** 大きいフレームやメッセージはWebSocket層が拒否する。
- **保留入力：接続ごとに256フレームか10 MiB。** 超過した入力は、渡した`request_id`つきのエラーを受ける。すでに待ち行列に入ったフレームは順序を保ち、キャンセルとelicitationの応答は引き続き使える。
- **送信の待ち行列：接続ごとに8192のバッファ済みフレームか16 MiB**。バイト上限は書き込み中のフレームも含む。どちらかを超えるクライアントは切断し、実行中のターンは続き、ストリーム再開のために出力を保持する。
- **開いている接続は64まで**、ハンドシェイクの締め切りは10秒。追加の接続は空きを待つ。ターンの途中で閉じた接続は、ターンの終了を待たずに枠を空ける。
- **処理中のリクエストは64まで。** 実行中のメッセージ、コマンド、セッションの準備は、クライアントが切断しても終わるまで数える。上限に達すると、新しいリクエストは`server_busy`で拒否する。読み込み済みのセッションへのバインドは引き続きできるが、そのセッションで初めて`oauth_redirect_uri`を付けるバインドは除く。
- **読み込みセッションは128。** 上限でも既存のセッションは再接続できる。別のセッションの読み込みには、アイドルのセッションの`close`フレームが必要。切断だけではセッションの状態とバックグラウンドの返却は残る。
- **マスクのないフレームは拒否する。** 仕様上クライアントのフレームはマスクが必要で、標準のクライアントは自動で行う。
- **Ping/Pong：** サーバーは接続を保つためクライアントの`Ping`に`Pong`で答える。ターンの実行中も同じ。
- **Close：** クライアントの`Close`フレームには、ソケットが終わる前にサーバー自身のcloseフレームで答える。

同じOSの実行時ディレクトリを使うWebSocketとACPのエージェントプロセスは、1つの埋め込みモデルの所有者を共有します。他のプロセスは重みを読み込まず所有者に接続します。各プロセスのベクトルキャッシュは最大8192ベクトル、サービスは16の同時クライアントを受け付け、プロトコルの行は8 MiBに制限し、リクエストは256テキストのまとまりに分割します。
所有者が終了すると、クライアントは通信の失敗で再選出し、読み取り専用の推論を一度再送します。

## 関連項目

- [ACPプロトコル](02-acp-protocol.ja.md) — 別のstdio通信。
- [プロトコルのソース](../../src/protocol.rs)と[サーバーのソース](../../src/websocket/server.rs)。
- [CLIフラグ](../../src/commands/server.rs)、[パス](../../src/directories.rs)、[ログのフィルター](../../src/logging/tracing_setup.rs)。

- [構造化出力](../usage/11-structured-output.ja.md) — JSONL出力モードはこの同じ`ServerMessage`スキーマを共有する。
- [セッションコマンド](../reference/02-session-commands.ja.md) — `command`の経路で使えるコマンド。
