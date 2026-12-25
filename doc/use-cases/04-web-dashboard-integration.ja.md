# Webダッシュボード連携：WebSocketでAIエージェントを組み込む

このガイドでは、ブラウザのダッシュボードをOctomindのWebSocketサーバーに接続し、WebフロントエンドにAIエージェントを組み込みます。フロントエンド開発者向けに、セッションの準備、リクエストの完了、メディアの参照、デプロイの境界を扱います。

## サーバーを起動する

プロバイダーの認証情報を設定したうえで、アシスタントに作業させるチェックアウトから実行します。

```bash
octomind server --host 127.0.0.1 --port 8080
```

`--host`の既定は`127.0.0.1`、`--port`(短縮`-p`)の既定は`8080`なので、引数なしの`octomind server`は`ws://127.0.0.1:8080`で待ち受けます。任意の位置引数`TAG`は`assistant`や`developer`などのtapエージェントを選びます。省略するとルートの`default`を使います。単純な名前は、ローカルの`[[roles]]`で明示的に定義されている場合にだけ解決します。不明なローカルロールや存在しないtapエージェントは、解決かセッション初期化に失敗します。

```bash
octomind server -p 8080
```

ダッシュボードはブラウザから接続するため、ページのoriginを許可リストに入れる必要があります。サーバーは一覧にない`Origin`ヘッダーを持つハンドシェイクを拒否します：

```bash
octomind server -p 8080 --allow-origin http://localhost:3000
```

originごとに`--allow-origin`を1回指定します。省略できない理由は[ブラウザのorigin](../integration/01-websocket-server.ja.md#ブラウザのorigin)を参照してください。

`https://ai.yourcompany.com`を同じホストで提供する本番プロキシでは、バックエンドはloopbackのままにします：

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin https://ai.yourcompany.com
```

> サーバーはブラウザのoriginの許可リストを厳密に適用しますが、ユーザーの認証、認可、TLSは提供しません。ソケットに到達できる許可済みのクライアントは、プロセスが共有する認証情報でセッションを操作できます。ローカル以外にデプロイする場合は、TLSと認証を提供するリバースプロキシの背後に置いてください。

## 本番プロキシを設定する

このnginxの例は、証明書、パスワードファイル、フロントエンドのビルドが示したパスにあることが前提です。ドメインとパスは自分の環境の値に置き換えてください。ページは上で許可した同じoriginから提供します。ブラウザは`wss://ai.yourcompany.com/ws`に接続します。

```nginx
# /etc/nginx/sites-available/octomind
server {
    listen 443 ssl;
    server_name ai.yourcompany.com;

    ssl_certificate /etc/letsencrypt/live/ai.yourcompany.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/ai.yourcompany.com/privkey.pem;

    auth_basic "Octomind";
    auth_basic_user_file /etc/nginx/octomind.htpasswd;

    # WebSocket proxy
    location /ws {
        proxy_pass http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host $host;
        proxy_read_timeout 3600s;
        proxy_send_timeout 3600s;
    }

    # Static frontend
    location / {
        root /var/www/dashboard;
        try_files $uri /index.html;
    }
}
```

## JavaScriptから接続する

許可したoriginから提供されるページで実行します。保存済みの名前を渡さない限り、呼び出しごとに新しいセッションを作ります。接続ごとに前面のリクエストを1つ扱います。バックグラウンドの作業を予約や委任するセッションでは、長時間動くイベント受信側を保ってください。ソケットを閉じることはプロトコル上のキャンセル要求ではありません。

```javascript
function askOctomind(url, question, requestedSession) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    let activeSession = '';
    let promptSent = false;
    let settled = false;
    const parts = [];
    const timer = setTimeout(() => finish(new Error('Timed out waiting for the server')), 600000);

    function finish(error) {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      ws.close();
      if (error) reject(error);
      else resolve({ sessionId: activeSession, answer: parts.join('\n') });
    }

    ws.onopen = () => ws.send(JSON.stringify({
      type: 'session', request_id: 'session-1', session_id: requestedSession,
    }));

    ws.onmessage = (event) => {
      try {
        const msg = JSON.parse(event.data);
        if (msg.type === 'error') {
          finish(new Error(msg.message));
          return;
        }
        // The welcome has no session_id; ack is receipt, not completed setup.
        if (msg.type === 'status' && msg.session_id && !msg.data && !promptSent) {
          activeSession = msg.session_id;
          promptSent = true;
          ws.send(JSON.stringify({
            type: 'message', request_id: 'question-1',
            session_id: activeSession, content: question,
          }));
        } else if (msg.session_id === activeSession) {
          if (msg.type === 'assistant') parts.push(msg.content);
          if (msg.type === 'tool_use') console.log('tool:', msg.tool, msg.params);
          if (msg.type === 'injected') console.log('inbox:', msg.source_label, msg.content);
          if (msg.type === 'cost' && promptSent) finish();
        }
      } catch (error) {
        finish(error);
      }
    };
    ws.onerror = () => finish(new Error('WebSocket connection failed'));
    ws.onclose = () => finish(new Error('Connection closed before completion'));
  });
}

askOctomind('ws://127.0.0.1:8080', 'Explain how authentication works')
  .then(console.log)
  .catch(console.error);
```

## セッションコマンドを実行する

確立した接続で、`/`を付けないコマンド名を送ります。`dev-session`として確立したセッションでは：

```json
{"type":"command","request_id":"info-1","session_id":"dev-session","command":"info","args":[]}
```

`info`などのコマンドの完了は、`data`を持つ`status`を待ちます。コマンドは通常`cost`を出しません。メッセージのターンは`cost`で終わり、失敗した場合はその前に`error`が届きます。ターンが始まる前に拒否されたメッセージには`error`だけが返ります。`request_id`は確認、一部のエラー、ターンを終える`cost`フレームに付きますが、`assistant`やコマンドの`status`イベントには付きません。接続ごとに未完了の操作は1つだけ追跡し、すべてのエラーに対応付けIDがあると考えないでください。

## メディアの参照を送る

`session`の確認は`message_attachments_v1`を通知します。テキストと添付の参照をまとめた1つの`message`を送る前に、自分のバックエンドでメディアをアップロードしてください。このサーバーにアップロードのエンドポイントはありません。メディアのルートは`OCTOMIND_MEDIA_ROOT`(既定`/home/octo/.octomind/media`)で、`OCTOMIND_DATA_DIR`とは独立しています。

ローカルの画像で試すには、既存の`screenshot.png`(最大5 MiB)を使います。先のサーバーを停止し、同じメディアルートで再起動します：

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/ABCDEFGHIJKLMNOPQRSTUVWX.png"
wc -c < screenshot.png
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" \
  octomind server --allow-origin http://localhost:3000
```

`dev-session`を確立したら、`size`をファイルのバイト数に置き換えて次のフレームを送ります：

```json
{
  "type": "message",
  "request_id": "image-1",
  "session_id": "dev-session",
  "content": "Explain this screenshot.",
  "attachments": [{
    "id": "ABCDEFGHIJKLMNOPQRSTUVWX",
    "kind": "image",
    "media_type": "image/png",
    "name": "screenshot.png",
    "size": 1024
  }]
}
```

IDはASCIIの英数字ちょうど24文字で、`ID.extension`という名前の、シンボリックリンクでない通常ファイル1つだけに一致する必要があります。画像にはモデルの視覚対応、動画には動画対応が必要です。音声の参照は読めるかを確認しますが、モデルには転送しません。ペイロードの詳細は[添付の取り決め](../integration/01-websocket-server.ja.md#クライアントからサーバーへ)を参照してください。

## 複数のセッションを扱う

前面の作業を並行するには接続を分けます。接続のループは、次を読む前に各リクエストの完了を待ちます。上の補助関数は呼び出しごとに接続を1つ開き、別々のセッションになるようセッション名を省きます：

```javascript
Promise.all([
  askOctomind('ws://127.0.0.1:8080', 'Review the auth module'),
  askOctomind('ws://127.0.0.1:8080', 'Suggest tests for the API'),
]).then(console.log).catch(console.error);
```

接続をまたいで、セッションがロック中のメッセージやコマンドにはbusyエラーが返ります。同じセッションの次の操作は完了を待ってください。切断してもセッションの履歴は削除されません。返された`sessionId`を補助関数の第3引数に渡すと再開できます。セッションIDはユーザーの認可の境界ではありません。すべてのクライアントは、サーバープロセスの認証情報、ファイルシステムへのアクセス、設定されたツールを共有します。

## よくある質問

- **ブラウザのハンドシェイクが403になるのはなぜですか。** スキームとポートを含めたページの正確なoriginを許可してください。`Origin`ヘッダーのないネイティブクライアントはこの確認を通ります。許可リストは認証ではありません。
- **失敗の前にackが届いたのはなぜですか。** ackは、解析と検証を通った入力を受け取ったという意味で、セッションの存在、ロックの取得、実行の成功を示すものではありません。不正なJSONや意味の検証エラーにはackは返りません。
- **返答が不完全なのはなぜですか。** `error`、ソケットの早期切断、クライアントのタイムアウトを処理してください。`assistant`イベントは返答の1ブロックで、1トークンとは限りません。バックグラウンド作業を実行するセッションでは、イベントを読み続けてください。
- **大きなペイロードで切断されたのはなぜですか。** フレームとメッセージの上限と内容の検証はどちらも10 MiBです。シリアル化した外枠も通信の上限に含まれ、大きすぎるフレームはアプリケーションのエラーなしに接続を閉じることがあります。

## プロトコルのメッセージ

| 方向 | 型 | 用途 |
|-----------|------|---------|
| Client -> Server | `session` | セッションの作成か再開(AI呼び出しなし)。`session_id`がなければ自動命名のセッションを作成。`session_id`があれば、ディスクに存在する場合は再開し、なければその名前で作成。任意の`resume`(`stream`、`after`)は、切れた接続で受け取れなかった出力を再送し、セッションの出力を引き継ぐ。 |
| Client -> Server | `message` | ユーザーの入力を送信(項目`content`、最大10 MiB。任意で`attachments`) |
| Client -> Server | `command` | セッションコマンドを実行(項目`command`は先頭の`/`なしの名前。任意で`args`配列) |
| Server -> Client | `ack` | 解析と検証を通った入力を読んだ時の受領確認(`message_type`、任意の`request_id`、任意の`session_id`、`status = "received"`。session のackは`capabilities`も通知し、バインド後は`stream`と`stream_seq`、再開を求めた場合は`resumed`も含む)。不正な入力には代わりに`error`を返す。 |
| Server -> Client | `assistant` | AIの応答テキスト(`content`) |
| Server -> Client | `thinking` | 拡張思考(`content`。モデルが対応する場合) |
| Server -> Client | `tool_use` | 呼び出し中のツール(`tool`、`tool_id`、`server`、`params`) |
| Server -> Client | `tool_result` | ツールの実行結果(`tool`、`tool_id`、`server`、`content`、`success`) |
| Server -> Client | `cost` | セッションの累計使用量と費用。メッセージのターン(失敗やキャンセルを含む)と、セッションが自分で始めた各ターンの終わりに出力 |
| Server -> Client | `status` | `message`の自由形式の状態テキスト(接続の歓迎、`Session created: <id>` / `Session resumed: <id>`、コマンド実行の通知、`Session ended`、`Conversation compressed`など)。コマンド完了のstatusは`data`を持つ。メッセージのターンは`cost`で終わる。任意の`session_id`を持つことがある。 |
| Server -> Client | `error` | `message`のエラーテキスト。一部の失敗経路では`request_id`が付くが、保証はない |
| Server -> Client | `mcp_notification` | MCPサーバーから転送された通知(`server`、`method`、`params`、任意の`tool_id`) |
| Server -> Client | `skill` | スキルのライフサイクルイベント(`action` = activate/use/forget、`name`、任意の`trigger`) |
| Server -> Client | `evolution` | 根拠のある振る舞いのライフサイクルイベント(`action`、`id`、`name`、`kind`、`state`、`scope`)。定義されているが、現在は送信されない |
| Server -> Client | `injected` | 会話に追加中のinbox入力(`source_kind` = schedule/monitor/background_job/tap_run/skill/skill_validator/inject/webhook/guardrail_hook/guardrail_validator、`source_label`、`content`)。UIがきっかけを表示できるよう、AIが応答する直前に送る |

セッションが生成するすべてのフレームには`stream_seq`(ストリームごとに1、2、3 …)も付くため、再接続するダッシュボードは`resume`でバインドし、受け取れなかった分だけを描画できます。

すべての項目は[WebSocketリファレンス](../integration/01-websocket-server.ja.md)を参照してください。

## 関連項目

- [WebSocketサーバーリファレンス](../integration/01-websocket-server.ja.md)
- [セッションコマンド](../reference/02-session-commands.ja.md)
- [イベント駆動のwebhook](02-event-driven-agent.ja.md)
