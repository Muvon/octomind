# デーモンモードとwebhookフック：バックグラウンドのAIエージェントを動かす

Octomindを外部イベントに反応する常駐のデーモンセッションとして実行し、`octomind send`かHTTPのwebhookフックで作業を待ち行列に入れます。このガイドは、自動化を作成する方を対象としています。

## デーモンモード

ターミナルから、処理後も生き続けて注入メッセージを受けるセッションを開始します：

```bash
octomind run --name ci-watcher --daemon --format jsonl
```

| フラグ | 用途 |
|------|---------|
| `--name` | 任意。ないとセッションは自動生成の名前になる。`octomind send`でメッセージを注入するなら安定した名前を指定する。 |
| `--daemon` | 最初のターンの後もセッションを生かし、注入メッセージを待つ。 |
| `--format <plain\|jsonl>` | stdinがターミナルのとき非対話の出力を選ぶ。プログラムで使うなら`jsonl`を推奨。`plain`も使える。 |
| `--hook <NAME>` | 設定済みのwebhookの待ち受けを有効にする。複数指定可。 |

`--daemon`は非対話のループで効きます。セッションは`--format`の値を渡すか、stdinがTTYでないと非対話になります。そのためターミナルからは`--format plain`か`--format jsonl`を渡してください。stdinがパイプなら`--format`は任意です。

パイプライン、サービス、バックグラウンドのシェルジョブでは、空でない初期プロンプトを渡します。プロセスは待ち受け開始の前にstdinをEOFまで読みます。`--daemon`でも`/dev/null`と空のパイプは失敗します。`--daemon`はプロセスを生かしますが、ターミナルから切り離しはしません：

```bash
printf '%s\n' 'Wait for CI events and summarize each event.' | \
  octomind run --name ci-watcher --daemon --format jsonl >ci-watcher.jsonl 2>ci-watcher.log &
ci_watcher_pid=$!
```

そのバックグラウンドプロセスを終えるときは、同じシェルから停止します：

```bash
kill -TERM "$ci_watcher_pid"
```

Unixでは、SIGTERMはMCPサーバーを後片付けして終了コード130で終了します。これはプロセスの終了で、現在のAIのターンを終える要求ではありません。IPCファイルが残り、次のバインドで片付けることがあります。

`--daemon`がない非対話の実行でも、保留中の予約、タイムアウトのあるmonitor、切り離しシェルジョブ、tap実行を待ち、それらが終わると終了します。永続monitorは待ちません。`--daemon`がある場合、モデル呼び出しの失敗は報告してデーモンは待ち受けを続けますが、起動時のエラーなど一部のエラーではプロセスが終了します。

### 他の長時間のバックグラウンドセッション

長時間の入口は`octomind run --daemon`だけではありません。`octomind server`(WebSocket)と`octomind acp`も常駐セッションを実行します。ただし届き方が異なります：

- **`octomind server`** — WebSocketサーバー([WebSocketサーバー](01-websocket-server.ja.md)を参照)。クライアントはWebSocket接続でメッセージを送る。注入用ソケットも`--hook`の対応もない。

- **`octomind acp`** — Agent Client Protocolの橋渡し。ACPクライアントがstdioでセッションを操作する。`octomind acp`には`--hook`フラグがなく、`octomind send`のソケットもない。

すべての入口は同じ内部のメッセージキューを使いますが、下で説明する外部の`octomind send`と`--hook`のwebhook待ち受けをバインドするのは`octomind run`だけです。

Unixでは、実行中のプロセスがOctomind 0.80.2以降であることを確認してください。古いバージョンはSIGHUPで終了することがあります。
設定を保存した後、デーモンプロセスに`kill -HUP <pid>`を送ります。デーモンと実行中のターンは継続し、次のinboxのターンは受け付けた変更を使います。拒否された再読み込みは最後に受け付けた設定を保ち、webhook定義(`[[hooks]]`)の変更には再起動が必要です。[設定の再読み込み](../usage/03-configuration.ja.md#実行中のプロセスを再読み込みするunix)を参照してください。

### メッセージを送る

実行中のセッションに名前でメッセージを注入します。引数で渡すか、stdinでパイプします：

```bash
# As an argument
octomind send --name ci-watcher "Check the build status"

# Or piped from stdin
echo "Check the build status" | octomind send --name ci-watcher
```

送信の成功は、メッセージが待ち行列に入ったという意味で、AIが回答したという意味ではありません。応答はデーモンの出力を読んでください。待ち受けは成功で`ok\n`、失敗で`error: ...\n`を返し、`send`はエラーの場合に0以外で終了します。その名前のセッションがなければ`send`はすぐ失敗します。エラーのエンドポイントは、実行時ディレクトリとユーザーIDによります：

```text
no running session named 'ci-watcher' (socket not found at "/tmp/octomind-1000/ci-watcher.sock")
```

### IPCのエンドポイント

実行中の各セッションは、`octomind send`が接続する名前ごとのIPCエンドポイントを1つ公開します：

| プラットフォーム | エンドポイント | 補足 |
|----------|----------|-------|
| Unix (macOS/Linux) | `$XDG_RUNTIME_DIR/octomind/<name>.sock`のUnixソケット(フォールバック：`<system tmp>/octomind-<uid>/<name>.sock`) | PIDを`<name>.pid`に書く |
| Windows | 名前つきパイプ`\\.\pipe\octomind-<name>` | — |

長いUnixソケット名は、プラットフォームのパス長の上限に収まるよう短縮してハッシュを付けます。`send`も同じファイル名を導きます。送信は同じOSユーザー、同じ実行環境で実行してください。`OCTOMIND_DATA_DIR`はこれらのホスト内のエンドポイントを移しません。同じセッション名の`run`プロセスを2つ同時に動かさないでください。

これらのファイルはセッション開始時に作り、終了時に自動で片付けます(クラッシュで残ったソケットは次のバインドで削除)。注入メッセージは前後の空白を除き、空のメッセージは`error: empty message`で拒否します。

## webhookフック

フックはHTTPの待ち受けです。各リクエストの本文をスクリプトに渡し、スクリプトの出力をメッセージとしてセッションに追加します。

### 設定

次のBashの例は`jq`が必要で、ローカルに実行可能なスクリプトを作ります。デーモンを起動するディレクトリで実行してください：

```bash
mkdir -p hooks
cat >hooks/process-github-push.sh <<'SH'
#!/bin/bash
set -euo pipefail
jq -er '"New push to \(.repository.full_name) (\(.ref | sub("^refs/heads/"; ""))) by \(.pusher.name): \(.commits | length) commit(s). Please review the changes."'
SH
chmod +x hooks/process-github-push.sh
```

この項目をOctomindのデータディレクトリ(`OCTOMIND_DATA_DIR`、macOS/Linuxは`~/.local/share/octomind`、Windowsは`%LOCALAPPDATA%/octomind`)の`config/config.toml`に追加します。相対のスクリプトパスはプロセスの起動ディレクトリから解決します。サービスのデプロイでは絶対パスを使ってください。

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/process-github-push.sh"
timeout = 30
```

| 項目 | 型 | 既定 | 説明 |
|-------|------|---------|-------------|
| `name` | string | 必須 | 一意のフック識別子(`--hook`が参照)。`[[hooks]]`内で一意。 |
| `bind` | string | 必須 | HTTP待ち受けの`address:port`。ソケットアドレスとして解析でき、`[[hooks]]`内で一意である必要がある。 |
| `script` | string | 必須 | 実行可能スクリプトのパス |
| `timeout` | u64 | 30 | スクリプトのタイムアウト秒(0より大きく、最大3600) |

> **起動時の検証。** 設定の検証は、重複するフック名、重複するバインドアドレス、空や不正なバインドアドレス、`1..=3600`外のタイムアウトを拒否します。フックを有効にすると、バインドの前に再度検証します。バインドアドレスが解析でき、スクリプトが存在する通常ファイルで、Unixでは実行可能(`chmod +x`)である必要があります。失敗するとセッションの開始を中止するため、`chmod +x`の忘れは黙って無効になるのではなく起動エラーになります。

### フックを有効にする

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push
```

2つの待ち受けを有効にするには、先に一意の名前とバインドアドレスの設定項目をもう1つ追加します：

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/process-github-push.sh"
timeout = 30
```

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push --hook github-push-secondary
```

これらの起動例はターミナルのstdinを前提にします。バックグラウンドのサービスには、上の空でないパイプラインを使ってください。これらの待ち受けを起動するのは`run`だけです。上の通信方式の比較を参照してください。

### スクリプトのインターフェース

スクリプトを呼び出すのは**POST**リクエストだけです。POST以外はスクリプトを起動する*前に*`405`で拒否するため、`HOOK_METHOD`(下を参照)は実質常に`POST`です。

POSTが届くと：

| 経路 | 内容 |
|---------|---------|
| **stdin** | HTTPリクエストの生の本文 |
| **stdout** | セッションに注入するメッセージ(終了コード0の場合) |
| **stderr** | エラー情報(0以外の終了で記録) |

**終了コード：**

- `0` — 成功。stdoutは**前後の空白を除いて**ユーザーメッセージとして注入します。**除いて空なら何も注入せず**、終了コード0でも待ち受けは`204`を返します。

- 0以外 — 失敗。stderrを記録し、待ち受けは`500`を返します。

### HTTP応答の取り決め

外部の送信側(GitHub、Slackなど)は、これらのステータスコードを解釈できます：

| ステータス | 意味 |
|--------|---------|
| `200 ok` | スクリプトは成功し、空白を除いたstdoutをセッションに注入した |
| `204` | スクリプトは成功したが出力が空で、何も注入していない |
| `400` | リクエスト本文の読み取りに失敗 |
| `413` | リクエスト本文が10 MiBを超える(スクリプトは未実行) |
| `405` | POST以外のリクエストを拒否(スクリプトは未実行) |
| `500` | スクリプトの起動失敗、I/Oエラー、0以外の終了 |
| `504` | スクリプトが`timeout`秒を超えて終了させられた |

> **「メッセージが注入されないのはなぜか」の調べ方。** 送信側に`204`が記録されていれば、スクリプトは正常に動いたが(空白除去後に)何も出力していません。実際にメッセージをechoしているか確認してください。`405`はリクエストが待ち受けに届いたがPOSTではなかったことを意味します。

### 環境変数

フックのスクリプトで使えるもの：

| 変数 | 説明 |
|----------|-------------|
| `HOOK_NAME` | フックの識別子 |
| `HOOK_METHOD` | HTTPメソッド。常に`POST`(POST以外はスクリプトに届かない) |
| `HOOK_PATH` | リクエストのパス |
| `HOOK_QUERY` | クエリ文字列 |
| `HOOK_CONTENT_TYPE` | Content-Typeヘッダー |
| `HOOK_SESSION` | セッション名 |
| `HOOK_HEADER_*` | 各HTTPヘッダー(大文字にし、ハイフンはアンダースコア) |

### GitHubのpushペイロードを試す

デーモンの実行中に、別のターミナルからローカルのテストイベントを送ります：

```bash
curl -i 'http://127.0.0.1:9876/push?source=local' \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' \
  --data '{"repository":{"full_name":"example/demo"},"ref":"refs/heads/main","pusher":{"name":"alice"},"commits":[{"id":"abc123"}]}'
```

HTTP `200`と`ok`の後に、デーモンの出力に注入されたターンが現れます。スクリプトは独自ヘッダーを`HOOK_HEADER_X_GITHUB_EVENT`、パスを`HOOK_PATH=/push`、クエリを`HOOK_QUERY=source=local`で読めます。すべてのパスがPOSTを受け付け、設定するルートの絞り込みはありません。待ち受けはwebhookの署名を検証せず、TLSや認証も提供しません。このローカル例は署名の検証をしません。リモートのイベントを受け付ける前に、スクリプトかプロキシで追加してください。フックの`200`は、メッセージが待ち行列に入ったという意味で、AIの作業が終わったという意味ではありません。

## 統合inbox

注入されるメッセージはすべてinboxに入ります。inboxはセッションごとに1つある待ち行列です。新しいメッセージが届くと、アイドル中のセッションが動き出します。

**メッセージの発生元：**

- **Schedule** — `schedule`ツールの予約メッセージ
- **Monitor** — `monitor`ツールの上限つき出力のまとまり
- **BackgroundJob** — 完了した切り離しシェルジョブ
- **TapRun** — 完了したtap実行ジョブ
- **Skill** — 内容の注入が必要なスキルの有効化
- **SkillValidator** — スキルの検証結果
- **Inject** — `octomind send`による外部注入
- **Webhook** — HTTPのwebhookリクエスト
- **GuardrailHook** — ガードレールの結果後`[[hook]]`スクリプトの出力([ガードレール](../usage/18-guardrails.ja.md)を参照)

- **GuardValidator** — ガードレールのターン終了`[[validator]]`の出力([ガードレール](../usage/18-guardrails.ja.md)を参照)

ターンとターンの間に、Octomindは待ち行列の先頭からメッセージを取り出します。続けて並んだバックグラウンド作業の結果は1つのAIのターンにまとめることがあり、`send`やwebhookのメッセージはそれぞれ別のターンになります。ターンの実行中には、待ち行列の後ろにあるバックグラウンドの結果を先に取り込み、新しいメッセージを待たせておくことがあります。同じmonitorの未処理の出力はまとめられ、サイズに上限があります。そのため、1イベントにつき1ターンになることや、届いた順に処理されることは当てにしないでください。

## よくある質問

| 症状 | 確認すること |
|---------|---------------|
| `No input provided via stdin` | 空でない初期プロンプトをパイプする。デーモンでも空のstdinは拒否される。 |
| `send`がセッションを見つけられない | 稼働中の`run`セッション、正確な名前、同じOSユーザーと実行時ディレクトリを使う。 |
| 起動時にフックが失敗する | 一意のname/bind、存在する実行可能スクリプト、空いたポートを確認する。 |
| HTTP `204` | スクリプトが空白だけかstdoutなし。注入したいメッセージを出力する。 |
| HTTP `405` | 上の`curl --data`の例のようにPOSTで送る。 |
| HTTP `500`か`504` | スクリプトのstderrとタイムアウトを確認する。タイムアウトはスクリプトのI/Oが対象で、リクエスト本文のアップロードは含まない。 |
| HTTP `200`だがAIの回答がまだ | メッセージは待ち行列にある。デーモンのストリームと現在の作業を確認する。 |

## 関連項目

- [runのフラグ](../../src/commands/run.rs)、[待ち受けの起動](../../src/session/chat/session/main_loop.rs)、[sendコマンド](../../src/commands/send.rs)。

- [HTTPフックの実装](../../src/session/webhook_listener.rs)、[フックの検証](../../src/config/validation.rs)、[inboxのまとめ](../../src/session/inbox.rs)。

- [独自フック](../use-cases/09-custom-hooks.ja.md) — フックのスクリプトの追加例。
- [WebSocketサーバー](01-websocket-server.ja.md) — WebSocket経由のリモートセッション。
- [ACPプロトコル](02-acp-protocol.ja.md) — stdioセッションとバックグラウンドのinbox更新。
- [ガードレール](../usage/18-guardrails.ja.md) — ガードレールのスクリプト(HTTPの`[[hooks]]`とは別)。
