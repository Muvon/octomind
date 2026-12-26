# ACPプロトコル：OctomindをAgent Client Protocolのエージェントとして実行する

Agent Client Protocol(ACP)により、Octomindはエディター連携とエージェント間の委任向けに、stdio経由のJSON-RPCのサブエージェントとして動きます。

このページでは、Octomindは別のプログラムに動かされるエージェントです。逆方向、つまりOctomindがあなたのアプリのためにClaude Code、Codexなどのプログラムを動かす場合は、[外部エンジン](06-outside-engines.ja.md)を参照してください。

ACPが提供するもの：

- stdio経由のJSON-RPC通信
- 結果をストリームするツール実行
- スラッシュコマンド対応(通知した集合)と、プログラムから呼ぶ[拡張コマンド](#拡張コマンド)メソッド
- ホストからのMCPサーバー注入(Stdio/HTTP)
- セッションのライフサイクル管理
- `_meta`による帯域外の[費用とトークン使用量](#費用とトークン使用量の帯域外経路)の報告

## ACPエージェントを起動する

```bash
octomind acp --name editor-session
```

| フラグ | 説明 |
|------|-------------|
| `TAG` | エージェント名かロール名。省くと`default`(同梱の値は`assistant`)。 |
| `--readonly` | MCPの`readOnlyHint`注釈がtrueのツールだけを提供して実行する。hintのないツールは変更可能と扱う。読み取り専用セッションは委任できない。モードはセッションで固定し、再開で復元する。 |
| `--name`、`-n` | 次の`new_session`で使う希望のセッション名 |
| `--resume`、`-r` | `new_session`で名前の特定のセッションを再開 |
| `--resume-recent` | `new_session`でCWDの直近のセッションを再開 |
| `--model`、`-m` | すべてのセッションのモデルを上書き |
| `--effort` | すべてのセッションの推論の強さを上書き：`none`、`low`、`medium`、`high`、`xhigh`、`max` |
| `--sandbox` | ファイルシステムの書き込みを現在の作業ディレクトリと、`~/.local/share`、`~/.npm`、一時フォルダーなどの一部のパスに制限 |

エージェントはstdinからJSON-RPCメッセージを読み、応答をstdoutに書きます。初期化したACPランタイムは、診断をデータディレクトリ下のファイルに送ります：

| ファイル | 内容 |
|------|----------|
| `acp-debug.log` | ACPセッションのトレース出力(`RUST_LOG` / 設定の`log_level`で制御) |
| `acp-errors.jsonl` | プロトコルエラーをプログラムで解析するための構造化JSONLのエラー出力先 |
| `acp-init-errors.log` | ログが立ち上がる*前*の失敗(トレースやエラー出力先の初期化)に備えた予備の出力先。整形せず直接書く。 |

データディレクトリは`OCTOMIND_DATA_DIR`、またはmacOS/Linuxでは`~/.local/share/octomind`、Windowsでは`%LOCALAPPDATA%/octomind`で、上のファイルはその`logs/`ディレクトリにあります。stdoutはJSON-RPC専用にしてください。CLIや起動時の失敗はACPのログが始まる前にstderrに書くことがあるので、別に取得してください。

```bash
RUST_LOG=debug octomind acp --name editor-session 2>acp-startup.log
```

Unixでは、実行中のプロセスがOctomind 0.80.2以降であることを確認してください。古いバージョンはSIGHUPで終了することがあります。
設定を保存した後、ACPプロセスに`kill -HUP <pid>`を送ります。stdio接続は開いたままで、実行中の作業は続きます。新しいセッションと次のターンは受け付けた変更を使います。既存のセッションは[再読み込み](../usage/03-configuration.ja.md#実行中のプロセスを再読み込みするunix)を適用すると、エージェントの思考の更新を受け取ります。拒否された再読み込みはACPのログを確認してください。

> WebSocketサーバーとACPエージェントは同じ内部イベントを出発点にするため、ツール呼び出しはどちらでも同じ情報を持ちます。ACPはそれを`session/update`通知として送ります。イベントについては[WebSocketサーバー](01-websocket-server.ja.md)を参照してください。

たとえば、名前つきセッションを再開してモデルを上書きします：

```bash
octomind acp assistant --resume editor-session --model octohub:auto
```

または、ホストが渡すディレクトリの直近のセッションを再開します：

```bash
octomind acp --resume-recent --sandbox
```

## MCPサーバーの注入

ホストはセッションの作成時(`session/new`や`session/load`)に追加のMCPサーバーを注入できます。注入したサーバーは設定済みサーバーと並んでそのセッションで使え、エディターがプロジェクト固有のツール(言語サーバー、プロジェクトのデータベースなど)をAIに提供できます。

注入の意味：

- **通信方式**：`Stdio`と`HTTP`のサーバーを受け付けます(タイムアウトは30秒固定、サーバーごとのツールフィルターは空。ロールのツールフィルターは引き続き適用)。`SSE`と未知の通信方式はログを1行残して黙って飛ばします。

- **セッションごと**：注入は設定ファイルや基本設定を変えません。MCPのプロセスとツールのレジストリはエージェントプロセス内で共有のままなので、認証情報やプロセスは分離されません。

- **名前で重複除去**：同名のサーバーがすでにあれば再追加しません。
- **無視する項目**：注入したStdioの`env`とHTTPの`headers`はOctomindのサーバー設定にコピーしません。認証情報はエージェントの環境か設定済みMCPサーバーで用意してください。

ローカルで待ち受ける既存のHTTP MCPサーバーの場合、作成のペイロードは次のとおりです：

```json
{"jsonrpc":"2.0","id":9,"method":"session/new","params":{"cwd":"/tmp","mcpServers":[{"type":"http","name":"project-tools","url":"http://127.0.0.1:9000/mcp","headers":[]}]}}
```

## プロトコルの流れ

各手順には、誰が動くかを付けています。**(ホスト)** = エディターや親クライアント、**(エージェント)** = Octomind。

1. **(ホスト)** `octomind acp [TAG]`をサブプロセスで起動する。
2. **(ホスト → エージェント)** `initialize`：ホストは機能を送り、エージェントは`ProtocolVersion::LATEST`、自分の機能、エージェントの身元、`octomind.dev`拡張の印で応答する([エージェントの機能](#エージェントの機能)を参照)。

3. **(ホスト → エージェント)** `authenticate`：プロンプトが`auth_required`(`-32000`)で失敗した場合にだけ必要。セッションのモデルが`octohub:*`で、`OCTOHUB_API_KEY`が未設定、`OCTOHUB_API_URL`がセルフホストのhubを指していないときに起きる。サインアウト中でもセッションは開け、スラッシュコマンドも動き、モデル宛てのプロンプトだけを拒否する。`initialize`は`octomind-login`という1つの方法を通知し、それで`authenticate`すると`octomind login`のデバイスフロー用のブラウザを開き、コードが確認されると戻る。他のプロバイダーはエージェントの環境や設定から認証情報を取る。

4. **(ホスト → エージェント)** セッション作成：`session/new`は新しいセッションを始め、`session/load`は特定のセッションIDをディスクから再開する。動作の違いは[セッション作成の詳細](02-acp-protocol.ja.md)を参照。

5. **(ホスト ↔ エージェント)** メッセージのやり取り：ホストは`session/prompt`を送り、エージェントは`session/update`の通知で応答をストリームする。

6. **(エージェント → ホスト)** ツール実行：エージェントは`ToolCall`の更新でツール呼び出しを知らせ、`ToolCallUpdate`の結果をストリームする。

7. **(ホスト → エージェント)** キャンセル：ホストが`session/cancel`を送ると、実行中のプロンプトは`StopReason::Cancelled`を返す。
8. **(ホスト)** 終了：最後のリクエストを送ったらstdinを閉じる。エージェントは有限のバックグラウンド作業と、その結果のinboxのターンを待ってから、stdoutを閉じて戻る。EOFまでstdoutを読み続けること。専用の終了RPCはない。

### メッセージのやり取りの例

このPythonクライアントをプロジェクトのディレクトリで使います。エージェントを起動し、各応答を待ち、更新を表示し、返されたセッションIDを使います。1行にUTF-8のJSONオブジェクトを1つ運びます。保留中の応答が届くまでstdinは開いたままにします。

```python
import json
import os
import subprocess

agent = subprocess.Popen(
    ["octomind", "acp", "--name", "editor-session"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8", bufsize=1,
)

def request(number, method, params):
    agent.stdin.write(json.dumps({
        "jsonrpc": "2.0", "id": number, "method": method, "params": params
    }) + "\n")
    agent.stdin.flush()
    for line in agent.stdout:
        message = json.loads(line)
        if message.get("id") == number:
            if "error" in message:
                raise RuntimeError(message["error"])
            return message["result"]
        print(json.dumps(message))
    raise RuntimeError("ACP closed before replying")

try:
    request(1, "initialize", {"protocolVersion": 1, "clientCapabilities": {}})
    session = request(2, "session/new", {"cwd": os.getcwd(), "mcpServers": []})
    session_id = session["sessionId"]
    print(request(3, "session/prompt", {
        "sessionId": session_id,
        "prompt": [{"type": "text", "text": "Explain src/main.rs"}],
    }))
finally:
    agent.stdin.close()
    for line in agent.stdout:
        print(line, end="")
    agent.wait()
```

以降のペイロードの例では、`editor-session`をホストの作成リクエストが返す`sessionId`に置き換えてください。保存したセッションを再開するには、次を送ります：

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"editor-session","cwd":"/tmp","mcpServers":[]}}
```

`cwd`には、セッションで使いたいプロジェクトの絶対パスを設定します。

### 費用とトークン使用量の帯域外経路

標準のACPの`UsageUpdate`は使いません。代わりに、トークンと費用の使用量は、通知の`_meta`に`octomind.usage`オブジェクトを持つ`SessionInfoUpdate`通知として帯域外で届けます：

```json
{"jsonrpc":"2.0","method":"session/update",
 "params":{"sessionId":"editor-session",
   "update":{"sessionUpdate":"session_info_update"},
   "_meta":{"octomind.usage":{
     "session_tokens": 12000,
     "session_cost": 0.0,
     "input_tokens": 9000,
     "output_tokens": 3000,
     "cache_read_tokens": 0,
     "cache_write_tokens": 0,
     "reasoning_tokens": 0,
     "unpriced": false
   }}}}
```

`session_cost`は価格が分かるリクエストの合計です。価格が不明なリクエストがあるときは`"unpriced": true`も入り、親エージェントは金額が不完全だと分かります。

通常のAIプロンプトの後、エージェントは通知のメタデータも出します：

```json
{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"editor-session","update":{"sessionUpdate":"session_info_update"},"_meta":{"octomind.verified":false,"octomind.pending_work":false}}}
```

`octomind.verified`は、プラグインが直近のターンの終わりに作業を検証済みと報告した場合にだけtrueです。プラグインがなければfalseで、判定を出さないプラグインしかなければ省きます。すべてのタスク要件に合格した証明ではありません。`octomind.pending_work`は残っている非同期作業を示し、成功したプロンプト結果の`_meta`にも入ります。`end_turn`だけではバックグラウンド作業の完了を意味しません。inboxの監視は作業を処理し終えた後にもこの項目を出すので、入力を開いたままのクライアントは、バックグラウンド作業が終わる時点を観察できます。

ACPの`_meta`を保つクライアントはこの拡張を読めます。`_meta`を捨てるクライアントは通常のセッション更新は受け取りますが、この使用量のペイロードは受け取りません。

根拠のある行動のライフサイクル変更用の`octomind.evolution` `_meta`オブジェクトは、action/id/name/kind/state/scopeの項目とともに定義されたままですが、現在のoctomindのコードはこれらのイベントを生成しません。

### セッションの作成：`new_session`と`load_session`

どちらの呼び出しもセッションを`websocket`出力モードで実行し、クライアントが注入したMCPサーバーをマージし([MCPサーバーの注入](#mcpサーバーの注入)を参照)、[バックグラウンドのinbox監視](#バックグラウンドのinbox監視)を起動します。違いはセッションの選び方です：

- **`session/new`** は新しいセッションを作り、**初回**の呼び出しで1回限りのCLI上書き`--name` / `--resume` / `--resume-recent`を消費します。初回の後、それらの上書きは既定に戻り、以降の`session/new`は無視します。

- **`session/load`** は、クライアントが渡した特定のセッションIDをディスクから読んで常に再開します。1回限りの上書きには触れません。

`--model`の値は、エージェントの生存中に作成や読み込みをする**すべて**のセッションに適用します。

### プロンプトの内容

`session/prompt`のコンテンツブロックは次のように対応します：

- **テキスト**ブロックとリソースの文章は、元の順序で改行でつなぎます。
- **埋め込みテキストリソース**(エディターで@メンションしたファイルを含む)は、URIをラベルにしたフェンスブロックになります。
- ローカルの`file://` URIの**リソースリンク**は、正規パスがセッションの作業ディレクトリ内にある場合にだけUTF-8の文章として読みます。ディレクトリ外へのtraversalとシンボリックリンクは拒否します。未対応のURI、存在しないファイル、ディレクトリ、不正なUTF-8は、黙って捨てず、短い注記をプロンプトに入れます。
- **画像**ブロックはすべて、インラインbase64の画像添付として付けます(各ブロックの`mimeType`を使う)。
- `video/*`のMIMEタイプのblobリソースを持つ**リソース**ブロックは、動画として添付します(ACPにはネイティブの動画ブロックがない)。動画は順序どおりすべて保持します。音声と他のblobリソースは無視します。

埋め込みとリンクの文章は、プロンプトごとの1つの予算を共有します。`mcp_response_tokens_threshold`で、すべてのツール結果と同じトークン上限です(既定`20000`、`0`は無効)。予算を超える文章は通知つきで切り、ファイルの読み取りは残りの予算で止めます。通常のテキストブロックとメディア添付は切り詰めません。

実際のローカルの画像や動画を添付するには、このコードをPythonクライアントの`try`ブロック内の`finally`の前に字下げして入れます(その方式に対応するモデルを選びます)：

```python
import base64
from pathlib import Path

image_data = base64.b64encode(Path("screenshot.png").read_bytes()).decode("ascii")
print(request(6, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Describe this screenshot"},
        {"type": "image", "mimeType": "image/png", "data": image_data},
    ],
}))
video_data = base64.b64encode(Path("clip.mp4").read_bytes()).decode("ascii")
print(request(7, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Summarize this clip"},
        {"type": "resource", "resource": {
            "uri": "file:///tmp/clip.mp4", "mimeType": "video/mp4", "blob": video_data,
        }},
    ],
}))
```

リソースだけのプロンプトは通常どおり処理します。対応する内容がないプロンプトは、エージェントがすぐ`StopReason::EndTurn`を返します。

## 用途

### エディター連携

エディターの起動設定は[エディター連携](../usage/12-editor-integration.ja.md)を参照してください。

> 互換性の注記：使用量と拡張のデータはACPの`_meta`で届けます。`_meta`を転送するクライアントには見え、取り除くクライアントも動きますが、その項目は表示しません。

### エージェントの委任

tap実行では、Octomindが**ACPクライアント**になります：

1. 選んだマニフェストを新しい実行IDに固定し、その束縛でACPエージェントを起動する。ローカル設定のロールは、選んだマニフェストを置き換えられない。
2. `initialize`(`protocolVersion: 1`つき)を送る。`authenticate`は**呼ばない**。
3. 空の`mcpServers`の一覧で`session/new`を送る。
4. タスクを1つのテキストブロックにした`session/prompt`を送る。
5. すべての`agent_message_chunk`の文章を結果に蓄積し、途中の`session/update`イベント(思考、ツール呼び出し、ツール結果)を親の通知先に転送するので、ユーザーはサブエージェントの進捗をリアルタイムに見られる。

6. `octomind.pending_work`がtrueなら残りの非同期作業を待ち、蓄積した文章を返す(空文字列ではなく`session/prompt`のエラーを表に出す)。

`initialize`のタイムアウトは30秒で、エージェントはロールが分かり次第回答します。`session/new`に固定の上限はありません。ロールのMCPサーバーを起動し、各々が独自の`timeout_seconds`を持つためです。待ちは、エージェントが回答、終了、または実行がキャンセルされると終わります。独自のACPバイナリは、タスクを受ける前に両方のリクエストに返答する必要があります。

tap実行のエージェントと、`command`が`octomind acp <role>`の`[[commands]]`項目のエージェントは、セッション自身のプロセス内で動きます。専用のスレッドで、stdioではなくメモリ内のパイプで同じACPメッセージを送ります。
プロセスは起動せず、セッションがすでに動かしているMCPサーバーは再利用します。セッションのプロセスから見えないものが子に見える場合は、引き続き子プロセスを起動します：

- コマンドが別のプログラムか、別のファイル名のoctomindバイナリを指す
- エージェントがサンドボックス(`--sandbox`、または設定の`sandbox = true`)か、`--resume-recent`で起動する
- `workdir`がセッションのプロセスのディレクトリではなく、別の`.env`を読み込む
- ロールが、セッションのプロセスで同じ名前ですでに動くMCPサーバーを、別のコマンド、URL、環境で設定している
- 同じセッション名で別のエージェントがすでにセッションのプロセスで提供されている

このように提供するエージェントは、エージェントプロセスと同じく`acp-debug.log`にログを書き、ターミナルで尋ねることはありません。足りない`{{INPUT:KEY}}`の値は、キー名を示して実行を失敗させます。子プロセスとの違いは2つです。エージェントが起動したMCPサーバーはセッションのプロセスが終わるまで動き続けるので、後の実行が再利用します。また、リリースビルドはpanicで中止するため、エージェント内のpanicはセッションのプロセスも終わらせます。

tapのエージェント実行では、`tap(action="send", session="RUN_ID", prompt="...")`が、既存の子接続に通常の`session/prompt`をもう1つ待ち行列に入れます。プロンプトは同じ子セッションで順に実行します。親はプロンプトやバックグラウンド作業の間は入力を開いたままにし、受け付けたプロンプトを処理してから入力を閉じ、まとめた返答を返します。`send`の結果は待ち行列への投入を示し、完了ではありません。

## バックグラウンドのinbox監視

ACPセッションは、予約と、予約作業、バックグラウンドのエージェント、tap実行、スキル、monitor、切り離しジョブ、ガードレールのフィードバックなど、内部で待ち行列に入ったメッセージ用のセッションのinboxを監視するバックグラウンドタスクを自動で起動します。
ACPは、`octomind run`が使う`octomind send`やwebhookの待ち受けは起動しません。メッセージが届くと：

1. 監視はセッションを取得する(セッションごとの排他ロックを使い、並行するユーザーのプロンプトと競合しない)。
2. 注入されたメッセージを、発生元のラベルを付けた`UserMessageChunk`としてクライアントに示す(例：`[schedule abc12345] run the test suite`)。

3. メッセージをAIの処理全体(ツール呼び出し、ストリームなど)で処理する。
4. 応答をACPクライアントにストリームで返す。
5. セッションをプールに戻す。

プロンプトの経路も、新しいユーザープロンプトの前に、待ち行列のinbox作業を発生元ラベル付きのユーザーチャンクとして示します。

監視はポーリングしません。期限が来た予約とアイドル時の予約をキューに入れ、次の予約タイマーか新しいinboxメッセージを待ちます。セッションが破棄されると終了します。

## MCPのelicitation

MCPサーバーがツール呼び出しの途中でユーザーに入力を求めると、Octomindはそれを起こしたセッションとツール呼び出しの範囲で、ACPの`elicitation/create`リクエストとしてクライアントに転送します。クライアントが`initialize`で`clientCapabilities.elicitation`を通知する必要があります。`form`機能があればフォームのリクエストを転送し、URLのリクエストには`url`機能も必要です。機能がなければelicitationは断ります。クライアントの`accept`(内容つき)、`decline`、`cancel`の回答はそのままMCPサーバーに戻ります。

## 拡張コマンド

プロンプトとして送るスラッシュコマンドのほかに、ホストは`octomind/command`というACP拡張メソッドでセッションコマンドをプログラムから呼べます。

> 先頭の`_`は、通信上のメソッド名の一部です。エージェントは`_octomind/command`で照合します。

通信上は、先頭のアンダースコアと、コマンドの先頭のスラッシュを含めます(WebSocketのコマンドとは異なります)：

```json
{"jsonrpc":"2.0","id":8,"method":"_octomind/command","params":{"session_id":"editor-session","command":"/mcp","args":["list"]}}
```

**リクエスト**(`CommandRequest`)：

| 項目 | 型 | 備考 |
|-------|------|-------|
| `session_id` | string | コマンドを実行するセッション |
| `command` | string | 実行するコマンド。例：`/info` |
| `args` | string[] | 任意の引数(既定`[]`) |

**応答**(`CommandResponse`)：

| 項目 | 型 | 備考 |
|-------|------|-------|
| `success` | bool | コマンドが成功したか |
| `output` | JSON \| null | 構造化されたコマンドの出力(あれば) |
| `error` | string \| null | `success`がfalseの場合のエラーメッセージ |

たとえば、処理されたコマンドは次を返せます：

```json
{"jsonrpc":"2.0","id":8,"result":{"success":true,"output":null,"error":null}}
```

コマンドの結果は、次のように応答に対応します：

| コマンド結果 | 応答 |
|----------------|----------|
| 処理済み | `success: true`、`output: null`、`error: null` |
| 出力つきの処理済み | `success: true`、`output`はコマンドのJSON |
| 終了、または`/new`などのセッション切り替え | `success: true`、`output`は`{ "action": "exit" }` |
| ユーザー入力扱い(未知のコマンド) | `success: false`、`error`は`"Unknown command: <command>"` |

拡張メソッドの`/done`は圧縮だけを行い、後ろの`args`は無視します。後ろの指示を処理したい場合は`session/prompt`で`/done`を送ってください。`/status`など他のセッションコマンドは、どちらの経路でも動きます：

```json
{"jsonrpc":"2.0","id":10,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/status agents"}]}}
```

## キャンセル

`session/cancel`の通知は、対象セッションに実行中の操作を止めるよう伝えます。保留中のプロンプトは`StopReason::EndTurn`ではなく`StopReason::Cancelled`を返します。エージェントは単一スレッドで動くため、停止が効くのは、実行中の操作が次に待ちに入ったとき(たとえばネットワーク待ち)です。

プロンプトの実行中は、JSON-RPCのリクエストIDなしでキャンセルを送ります：

```json
{"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":"editor-session"}}
```

同じセッションのプロンプトと拡張コマンドは同じ排他ロックを待ちます。キャンセルは実行中の操作に伝えます。APIの失敗は、成功したキャンセル結果ではなくJSON-RPCエラーを返すことがあります。

## よくある質問

| 症状 | 確認すること |
|---------|---------------|
| コマンドがエディターに出るが、そちらでは何も起きない | `/clear`と`/copy`はエージェントのマシンに作用する。`/new`は終了要求を報告するだけ。 |
| `/exit`の後もホストが待ち続ける | `/exit`は終了の意図を伝えるだけ。ACPを終えるにはサブプロセスのstdinを閉じる。 |
| webhookがリクエストを受け取らない | ACPには`--hook`フラグがなくHTTP待ち受けを起動しない。runのデーモンを使う。 |
| 拡張メソッドが見つからない | 通信では`_octomind/command`と`/info`などスラッシュ付きのコマンドを送る。 |
| 使用量や検証のデータがない | 通知の`params._meta`と結果の`result._meta`を保つ。 |
| 起動の応答がない | 上の3つのログファイルと、取得した起動時のstderrを確認する。 |

## エージェントの機能

`initialize`の応答は次を通知します：

- **プロトコルバージョン**：`ProtocolVersion::LATEST`(同梱の`agent_client_protocol` crateが対応する最新版)。

- **エージェントの身元**：`agentInfo` = `{ name: "octomind", version: <crate version> }`。
- **セッション管理**：`loadSession: true`。`session/new`と`session/load`(セッションIDで再開)の両方に対応。

- **プロンプト**：`image: true`(インラインbase64画像)と`embeddedContext: true`(埋め込みテキストリソースと動画。[プロンプトの内容](#プロンプトの内容)を参照)。

- **MCP**：`http: true`。HTTP通信を通知するので、クライアントはHTTP MCPサーバーを提供します。SSEは**未対応**で、そのサーバーは黙って飛ばします。

- **キャンセル**：実行中のプロンプトはキャンセルできます。
- **拡張コマンド**：`_meta["octomind.dev"] = { commands: true }`が`octomind/command`拡張メソッドの対応を示します([拡張コマンド](#拡張コマンド)を参照)。

## 通知するスラッシュコマンド

セッションの作成後、エージェントはクライアントが提供できるスラッシュコマンドを列挙した`AvailableCommandsUpdate`を送ります。名前は先頭の`/`**なし**で送ります(表示のためクライアントが付ける)。これはACPで通知する集合で、対話CLIのコマンド全体とは異なります：

| コマンド | 入力のヒント | 説明 |
|---------|-----------|-------------|
| `help` | — | 使えるコマンドを表示 |
| `role` | `<role_name>` | 現在のロールの表示や変更 |
| `model` | `<provider:model>` | 現在のAIモデルの表示や変更 |
| `done` | — | 会話のコンテキストを強制圧縮。セッションから学ぶプラグインがあれば教訓の抽出もバックグラウンドで開始 |
| `info` | — | このセッションのトークンと費用の内訳を表示 |
| `clear` | — | 画面を消す |
| `copy` | `[last\|assistant\|user\|all]` | 直近の応答をクリップボードにコピー |
| `context` | `[all\|assistant\|user\|tool\|large]` | セッションのコンテキストを表示 |
| `list` | `[page]` | 使える全セッションを一覧 |
| `new` | `[title]` | 終了要求を報告するだけ。セッションは`session/new`で作成する |
| `rename` | `[title]` | セッションの表示タイトルを設定(タイトルなしで解除) |
| `reply` | `[N\|words]` | 以前の返答を引用した文章として返す |
| `run` | `<command_name>` | コマンドレイヤーを実行 |
| `workflow` | `<workflow_name> [input]` | tapのワークフローを一覧表示、または実行 |
| `mcp` | `[info\|list\|full\|health\|dump\|validate]` | MCPサーバーの管理 |
| `plan` | — | 現在の計画を表示 |
| `prompt` | `[template_name]` | プロンプトテンプレートの管理 |
| `image` | `<path>` | 次のメッセージに画像を添付 |
| `video` | `<path>` | 次のメッセージに動画を添付 |
| `loglevel` | `[none\|info\|debug]` | ログレベルを設定 |
| `report` | `[day\|week\|month] [here]` | このセッションの詳細な使用量レポート。`day`、`week`、`month`は対話CLIセッションを日とプロジェクトごとに、`here`は現在のプロジェクトだけ |
| `skill` | `[name\|pattern\|page]` | スキルを一覧、絞り込み、切り替え |
| `effort` | `[none\|low\|medium\|high\|xhigh\|max]` | 推論の強さの表示や変更 |
| `schedule` | `[list\|add\|remove\|edit] [<id>] [when=...] [message=...] [every=...]` | 後の時刻に注入するメッセージを予約 |
| `status` | `[agents\|monitors\|jobs]` | 実行中のエージェント、MCPジョブ、コマンドmonitorを表示 |
| `share` | — | セッションをアップロードして共有URLを表示 |
| `analyze` | — | セッションのWebビューアーのURLを表示(エージェントのマシンでのみ開ける) |
| `usage` | — | サインイン中のOctomindアカウントの利用額と割り当てを表示 |
| `login` | — | Octomindアカウントのサインインを開始 |
| `exit` | — | 終了要求を報告。サブプロセスの終了はホストの担当 |

スラッシュコマンドは、ACPの仕様どおり通常の`session/prompt`の文章として送ります。エージェントは`/`で始まるプロンプトをAIの処理の*前に*捕まえ、セッションコマンドのハンドラーで実行し、結果を`agent_message_chunk`としてストリームで返します。`/done`(後ろの指示つきも可。例：`/done now write tests`)は先に捕まえます。会話を圧縮し、状態のチャンクを報告し、後ろの指示があれば通常のプロンプトとして処理します。

たとえば、プロンプトの経路でMCPの情報を求めます：

```json
{"jsonrpc":"2.0","id":5,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/mcp list"}]}}
```

引数の例は[セッションコマンド](../reference/02-session-commands.ja.md)のリファレンスを参照してください。プラグインは独自のコマンドを一覧に追加できます。`/done`は会話を圧縮し、セッションから学習するプラグインがあれば教訓の抽出も始まります。`clear`と`copy`はエージェントのマシンで実行され、エディターの画面を消したり、エディター側のクリップボードにコピーしたりはしません。`/reply`は引用した返答をJSONの文章で返します。エディターの入力欄は埋められません。

## 下流のMCPサーバーに渡すセッションのコンテキスト

これはホストとのACPのハンドシェイクの一部では**ありません**。OctomindがMCPサーバーに下流で送るクライアント情報です。新しいMCPリクエストはリクエストごとに運びます(接続を共有していても各ツール呼び出しが自分のセッションを示す)。古い方式へのフォールバックでは`initialize`で一度運びます。どちらも`capabilities.experimental.session`は次の形です：

```json
{
  "capabilities": {
    "experimental": {
      "session": {
        "role": "developer",
        "spec": "general",
        "project": "3f9a2c71d04b8e65",
        "session_id": "editor-session",
        "workdir": "/home/me/my-project",
        "git": true,
        "shell": true,
        "context_epoch": 1760697600000000000
      }
    }
  }
}
```

`project`は`workdir`の`octolib::utils::path_to_id`のハッシュ、`workdir`はセッションの基準ディレクトリ、`git`は`workdir`自体がgitリポジトリのルートか、`shell`はセッションがそのサーバーの`shell`ツールを呼べるか、`context_epoch`(新しいリクエストのみ)はモデルが提供されたツール結果を失うたびに変わります。項目の詳細とサーバーが従うルールは[MCPサーバー開発](../dev/03-mcp-server-development.ja.md#外部サーバー向けのセッションのコンテキスト)にあります。

## 関連項目

- [ACPの実装](../../src/acp/agent.rs)、[拡張の振り分け](../../src/acp/commands.rs)、[CLIフラグ](../../src/commands/acp.rs)。

- [共有のコマンドハンドラー](../../src/session/chat/session/commands/mod.rs)と[ACPサブプロセスのクライアント](../../src/acp/driver.rs)。

- [WebSocketサーバー](01-websocket-server.ja.md) — JSONフレームの通信とイベントの共通の形。
- [デーモンモードとwebhookフック](03-daemon-and-hooks.ja.md) — `run`での外部注入。
- [エディター連携](../usage/12-editor-integration.ja.md) — エディターの設定。
- [セッションコマンド](../reference/02-session-commands.ja.md) — コマンドの引数と例。
