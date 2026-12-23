# プラグイン：別のプログラムでエージェントのループを拡張する

プラグインは別のプログラムで、エージェントのループの決まった時点ごとにイベントを受け取り、Octomindが適用する効果で答えます。時点は、セッションの開始、ユーザーがプロンプトを送ったとき、ツールの実行前、ターンの終了などです。効果は、モデルのコンテキストに加える文章、モデルへの注記、拒否するツール呼び出し、置き換える結果、継続するターンなどです。プラグインはOctomindを呼び出さず、答えるだけです。このページはプラグインを書く人向けです。[スーパーバイザー](../usage/14-supervisor.ja.md)で説明するスーパーバイザープログラムのBesydrはプラグインで、新しい設定が列挙する唯一のものです。

ワイヤーの型は`src/plugins/protocol.rs`にあります。このページのすべての項目名はそのファイルから来ています。

## 仕組み

Octomindはエージェントのループを実行します。ユーザーのプロンプトを受け、モデルに尋ね、モデルが呼ぶツールを実行し、モデルがツール呼び出しなしで答えるまで繰り返します。Octomindのプラグインホストという部分がそのループの横にあります。決まった時点でループは起きたことをホストに伝えます。ホストはそれを各プラグインにイベントとして送り、回答を待ち、効果をループに渡します。プラグインは答えるだけで、自分からリクエストを始めることはありません。

```mermaid
flowchart LR
    subgraph octomind["Octomind process"]
        agent["Agent loop<br/>(prompt, model request, tool calls)"]
        host["Plugin host<br/>(sends events, applies answers)"]
        agent -->|"what just happened"| host
        host -->|"notes, refusals, replaced results"| agent
    end
    host -->|"starts the program, then sends<br/>one request per line: the event"| plugin["Plugin program<br/>(type stdio)"]
    plugin -->|"one response per line: the effects"| host
    host -->|"starts the program, then sends<br/>the same lines"| bridge["besydr connect<br/>(type stdio, only passes lines on)"]
    bridge -->|"starts the server when nobody listens,<br/>then copies lines both ways<br/>over a local socket"| server["Shared Besydr server<br/>(serves several Octomind processes)"]
```

図が示すもの：

- Octomindは`stdio`プラグインを子プロセスとして起動し、標準入出力で1行1つのJSONオブジェクトとして通信します。Octomindがリクエストを送り、プラグインが応答を送ります。
- 新しい設定の項目`besydr connect`は、そのような子プロセスです。プロトコルは読みません。ローカルソケットで共有のBesydrサーバーに接続し、誰も待ち受けていなければそのサーバーを起動し、Octomindとサーバーの間で行を双方向に転送します。サーバーはこのOctomindプロセスの終了後も動き続け、他のOctomindプロセスにも提供します。
- `socket`プラグインはローカルソケットで接続し、応答がない場合にだけOctomindが起動します。`http`プラグインは各メッセージをURLへのPOSTで受け取ります。どちらも図には含めていません。[接続の種類](#connection-types)を参照してください。
- 複数のプラグインがある場合、ホストは`plugins`の一覧の順に1つずつ尋ねます。

次の図は、ユーザーのプロンプトから最後の回答までの1ターンを追います。プラグインへの各矢印はイベントで、戻る点線の矢印はその回答で、効果を持ちます。各回答の文章は例を挙げています。イベントごとの全一覧は[イベント](#events)にあります。

```mermaid
sequenceDiagram
    actor User
    participant Agent as Agent loop
    participant Host as Plugin host
    participant Plugin as Plugin program

    Note over Agent,Plugin: Session start
    Host->>Plugin: initialize: which events do you want?
    Plugin-->>Host: the events, time limits and options it wants
    Agent->>Host: The system prompt is final
    Host->>Plugin: session.start
    Plugin-->>Host: effects, for example a notice

    Note over User,Plugin: One turn
    User->>Agent: Sends a prompt
    Agent->>Host: The prompt is about to be added to the history
    Host->>Plugin: prompt.submit
    Plugin-->>Host: effects: replace_prompt, block, context, note
    loop Until the model answers without a tool call
        Agent->>Host: A model request is about to start
        Host->>Plugin: request.before
        Plugin-->>Host: effects: context, note
        Agent->>Agent: The model answers and asks for tools
        Agent->>Host: The tool calls are about to run
        Host->>Plugin: tool.before
        Plugin-->>Host: effects: deny, lift
        Agent->>Agent: The allowed tools run
        Agent->>Host: The results are ready, the model has not seen them
        Host->>Plugin: tool.after
        Plugin-->>Host: effects: replace, result_note, stop
    end
    Agent->>Host: The model answered without a tool call
    Host->>Plugin: turn.end
    Plugin-->>Host: effects: continue, verified
    opt The plugin answered with continue
        Note over Agent: Its text becomes the next input and the loop runs again
    end
    Agent->>User: Shows the final answer
```

ループの最後の回はツール呼び出しがないため、`tool.before`や`tool.after`はありません。`continue`の後、エージェントが再び止まると`turn.end`を再び送ります。図にないイベントは、`compact.before`、`compact.after`、`subagent.start`、`subagent.end`、`command`、`status`、`judge`と、セッション終了時の`session.end`です。

## プラグインを宣言する

プラグインは`config.toml`の`plugins`一覧の1項目です。Octomindは、知らない項目を持つ項目を拒否します。

```toml
[[plugins]]
name = "my-plugin"
type = "stdio"
command = "my-plugin"
args = []
```

| 項目 | 型 | 既定 | 意味 |
|-------|------|---------|---------|
| `name` | string | 必須 | 一意の名前。通知とログに表示し、プラグインのインストールディレクトリ名でもある。 |
| `type` | string | 必須 | `stdio`、`socket`、`http`。 |
| `command` | string | なし | 起動するプログラム。`stdio`で必須。`socket`では`path`に応答がない場合にだけ起動。 |
| `args` | 文字列の一覧 | `[]` | `command`の引数。 |
| `path` | string | なし | Unixソケットのパス。`socket`で必須。 |
| `url` | string | なし | エンドポイント。`http`で必須で、`http://`か`https://`で始まる。 |
| `headers` | table | `{}` | `http`の追加リクエストヘッダー。値に`{{ENV:KEY}}`を含められる。 |
| `enabled` | bool | `true` | `false`は項目をファイルに残して起動しない。 |
| `roles` | 文字列の一覧 | `[]` | プラグインを適用するロール。空はすべて。項目は実行中エージェントのタグに完全一致するか、そのnamespaceを指すので、`developer`は`developer:acme`も含む。 |
| `timeout_seconds` | integer | なし | 秒数、1〜3600。`initialize`が得る時間で、他のイベントが得る最大値。[時間の制限](#time-limits)を参照。 |
| `install_manifest` | string | なし | 署名済みリリースの`https://` URL。[初回使用時のダウンロード](#first-use-download)を参照。 |
| `install_key` | string | なし | リリースの署名に必要な32バイトのEd25519公開鍵のBase64。`install_manifest`とともに必須で、併用時だけ有効。 |

`command`、`args`、ヘッダー値の`{{ENV:KEY}}`は環境変数で置換します。未設定や空の変数があると、プラグインは起動せず、ユーザーに通知します。

### 接続の種類

3つともJSON-RPC 2.0のメッセージを運びます。リクエストのmethodはイベント名、`params`はイベント、応答の`result`が回答です。

| 型 | Octomindの接続方法 | フレーミング |
|------|----------------------|---------|
| `stdio` | `args`つきで`command`を起動し、標準入出力で通信。標準エラーはdebugログに書く。 | 双方向で1行1つのJSONオブジェクト。 |
| `socket` | `path`のunixソケットに接続。応答がなく`command`があれば、プログラムを切り離して起動し、5秒間再試行。Windows未対応。 | 双方向で1行1つのJSONオブジェクト。 |
| `http` | 各メッセージを`url`にPOST。 | リクエスト本文ごとに1つのJSONオブジェクト。応答本文は1つのJSON-RPC応答。2xx以外は失敗と数える。 |

プログラムを書くときに重要な点：

- `stdio`と`socket`では、リクエストは`id`を持ち、プラグインは同じ`id`の応答で答えます。`id`のないメッセージは通知なので答えません。標準出力の行がJSON-RPCの応答や`progress`通知でなければ無視するので、紛れたログ行は害がありません。
- 応答は`result`か`error`(`code`と`message`)を持ちます。`error`は失敗したイベントと数えます。
- Octomindはプロセス全体でプラグインごとに1つの接続を保ちます。全セッションが共有し、リクエストは`id`で区別するので、プラグインは2つのセッションのリクエストを同時に受けることがあります。
- `stdio`のプログラムは独自のプロセスグループで動くので、ターミナルのCtrl+Cは届きません。Octomind自身が終わるときに終わらせます。Octomindが起動した`socket`プログラムは切り離され、他のOctomindプロセスに提供することがあります。
- `http`では、通知は応答本文を無視するPOSTで、10秒の猶予があります。

### 新しい設定の項目

新しい設定は、Besydrを`command = "besydr"`と`args = ["connect"]`の`stdio`項目として列挙し、初回使用時のダウンロード用の`install_manifest`と`install_key`を加えます。`connect`という接続の種類はありません。`besydr connect`はOctomindが他の`stdio`プラグインと同じように起動するプログラムです。[仕組み](#how-it-works)を参照してください。

### 初回使用時のダウンロード

`command`がインストールされていない場合、Octomindはダウンロードできます。これには`install_manifest`と`install_key`が必要で、`stdio`と`socket`にだけ使え、プラグインに初めて接続するときに行います。`socket`では`path`に応答がない場合にだけ行います。ダウンロードには`command`がパスを含まないプログラム名である必要があります。パス区切りを含む`command`はそのまま使い、ダウンロードしません。Octomindは次の順にプログラムを探します。パス区切りを含む場合は`command`自体、次に`PATH`、次にOctomindのデータディレクトリの`plugins/<name>/`、最後にダウンロードです。インストール済みのプログラムは新しいリリースに置き換えません。何をインストールしたかの行はdebugログにだけ書きます。

マニフェストは、`version`と`targets`の表を持つJSONファイルです。各targetは1種類のマシン向けのビルドで、アーカイブの`url`と`sha256`を持ちます：

```json
{"version": "0.1.0", "targets": {"aarch64-apple-darwin": {"url": "https://example.com/my-plugin-0.1.0-aarch64-apple-darwin.tar.gz", "sha256": "<64 hex digits>"}}}
```

Octomindはマシンのtargetを選びます。`x86_64-unknown-linux-musl`、`aarch64-unknown-linux-musl`、`aarch64-apple-darwin`、`x86_64-pc-windows-msvc`、`aarch64-pc-windows-msvc`です。手順は順に：

1. マニフェスト(最大64 KiB)と、同じURLに`.sig`を付けた分離署名(標準base64)を取得する。
2. `install_key`でマニフェストの正確なバイト列の署名を確認する。一致しなければ何もインストールしない。
3. アーカイブを`https`で取得し(最大200 MiB)、開く前にSHA-256をマニフェストと照合する。
4. `command`と同じ名前のアーカイブ項目を1つ取り出す(LinuxとmacOSは`.tar.gz`、Windowsは`.zip`)。絶対パスや`..`の項目はアーカイブ全体を失敗させる。
5. プログラムを`plugins/<name>/`に、バージョンを`plugins/<name>/version`に書く。

データディレクトリは`OCTOMIND_DATA_DIR`、またはmacOSとLinuxは`~/.local/share/octomind`、Windowsは`%LOCALAPPDATA%/octomind`です。ダウンロードを含む接続は最大300秒かかることがあります。ダウンロードの各ネットワークリクエストはデータがない状態が30秒続くと諦め、展開後のプログラムは最大1 GiBです。その後、ハンドシェイクが独自の時間制限で始まります。

## ハンドシェイク

各セッションの開始時に、ロールが一致する有効な各プラグインに対して、Octomindは`initialize`というmethodのリクエストを送ります：

```json
{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
  "protocol": 1,
  "host": {"name": "octomind", "version": "1.0.0"},
  "events": {
    "session.start": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note"],
    "tool.before": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note", "deny", "lift"],
    "session.end": ["usage", "report", "notice"]
  }}}
```

`events`はOctomindが送れる全イベントを、そのイベントで適用する効果とともに列挙します(例は3項目に省略)。プラグインはこれを読んで接続先のホストが対応する内容を知ることができます。プラグインは次を返します：

```json
{"jsonrpc": "2.0", "id": 1, "result": {
  "protocol": 1,
  "plugin": {"name": "failed-tools", "version": "0.1.0"},
  "subscribe": ["tool.after"],
  "timeouts": {"tool.after": 5}
}}
```

| 回答の項目 | 型 | 意味 |
|---------------------|------|---------|
| `protocol` | integer | 必須。Octomindが話すバージョン`1`である必要がある。他の数はそのセッションでプラグインを切る。 |
| `plugin` | object | 必須。`name`と`version`(どちらも文字列)。 |
| `subscribe` | 文字列の一覧 | 必須。プラグインが望むイベント。列挙しないイベントは送らない。イベントでない名前は無視。 |
| `options` | object | 任意。プラグインが望むデータ量。下の表を参照。 |
| `status_fields` | list | 任意。プラグインがエージェントの状態行に追加する項目：`name`、`instruction`(状態行のプロンプトに追加)、`default`(テンプレートに表示)、任意の`example`(例の行に表示、なければ`default`)。解析した値は`status.fields`の`name`の下に戻る。 |
| `commands` | list | 任意。プラグインが提供するスラッシュコマンド：`name`(スラッシュなし)、`hint`、`description`。`command`イベントとして届く。 |
| `timeouts` | table | 任意。イベント名ごとの、プラグインから何も聞こえない状態でOctomindが回答を待つ秒数。[時間の制限](#time-limits)を参照。 |

リクエストの項目：`protocol`(整数)、`host`(`name`と`version`)、`events`(イベント名から効果名の一覧)。

時間内に`initialize`に答えない、エラーを返す、別のプロトコル番号を話す、読めない回答を送るプラグインは、そのセッションではオフです。ユーザーには`plugin 'name' is off for this session: reason`という通知を1回表示し、次のセッションで再試行します。

オプションはすべて任意です。指定がなければ、ホストは既定の内容を送ります。

| オプション | 適用先 | 意味 |
|--------|-----------|---------|
| `min_output_tokens` | `tool.after` | 結果の文章は少なくともこのトークン数がある場合にだけ送る。小さい結果も`result_hash`、`size_tokens`、`size_bytes`つきで届く。このラウンドでプラグインがすでに置き換えた結果は引き続き送る。 |
| `result_chars` | `messages`を持つ各イベント | ロール`tool`のメッセージの内容をこの文字数に切る。 |
| `returned_chars` | `tool.after` | エージェントがツールの返したとおりの結果を見なかった呼び出しに`returned`を送り、文章をこの文字数に切る。指定しなければ`returned`は送らない。 |
| `diff_chars` | `turn.end` | 変更した各ファイルの`diff`か`head`(この文字数で切る)と`tree_status`を送る。指定しなければファイルごとに`path`と`exists`だけ。 |
| `read_max_files` | `read` | 1回の回答でホストが送る最大ファイル数。最大200。 |
| `read_max_file_bytes` | `read` | ホストが読む最大のファイル。大きいファイルは`skipped: too_large`で届く。最大65536。 |

## すべてのイベントが持つ項目

各イベントの`params`は、これらの項目の後にイベントのペイロードを持ちます。

| 項目 | 型 | 意味 |
|-------|------|---------|
| `session_id` | string | 再開後を含め、セッション全体で安定。 |
| `parent_session_id` | string、任意 | サブエージェントのセッションに設定。 |
| `role` | string | セッションが実行するロール。 |
| `workdir` | string | セッションの作業ディレクトリ。 |
| `project` | string | リポジトリルートのベース名。リポジトリ外では作業ディレクトリのもの。 |
| `git_remote` | string、任意 | 作業ディレクトリにあれば`origin` remoteのURL。アドレスに保存したログインは除去：`http(s)`はユーザー名とパスワード、他のスキームはパスワード。 |
| `model` | string、任意 | エージェントのリクエストが向かうモデル(`provider:model`)。`judge`、`subagent.start`、`subagent.end`のようにチャットセッションのない場所から送るイベントにはない。 |
| `messages` | list | このプラグインが答えた前のイベント以降にセッションに追加されたメッセージ。`messages_reset`ではその全一覧。メッセージ一覧のない場所から送る`subagent.start`、`subagent.end`、`judge`では空で、これらのイベントはカーソルを動かさない。 |
| `messages_reset` | bool | ホストが履歴を書き換えた(圧縮、再開、ロールバック)。`messages`がこのセッションについてプラグインが持つすべてを置き換える。 |
| `status` | object、任意 | 直近のアシスタントのメッセージから解析した状態行：`state`(`exploring`、`progressing`、`blocked`、`need_input`、`done`)、`focus`、`next`、`carry`(文字列の一覧)、`fields`(プラグインが登録した項目の値、名前別)。 |
| `rule_matches` | list | このプラグインが登録して前のイベント以降に一致したルール：`id`と`outcome`(`applied`、`observe`モードのルールは`observed`)。 |
| `plan` | object、任意 | 開いているホストの計画：`title`、`tasks`、`current`、`touched_at`、`task_start_index`。各タスクは`title`、`done_when`、`done`と、任意の`valid_if`(`file_exists:<path>`か`file_absent:<path>`)と`valid`(`valid_if`が成り立たなくなると`false`)を持つ。 |
| `plan_error` | string、任意 | ホストが直近の`plan`の効果を適用できなかった理由。 |
| `tools` | list、任意 | セッションのツール。`session.start`には常にあり、その後は前のイベント以降に一覧が変わった場合にだけ。各ツールは`name`、`server`、`description`、`parameters`(JSONスキーマ)と任意の`read_only`を持つ。 |
| `active_skills` | 文字列の一覧 | 今有効なスキル名。空でなければ送る。 |
| `files` | list | プラグインが`read`で求めたファイルの文章。[ファイルの読み取り](#file-reads)を参照。 |
| `judged` | table | 前のイベント以降、このプラグインの判定がホストの動作を変えた数(`purpose`別)。空でなければ送る。[judge](#judge)を参照。 |

メッセージは`role`(`system`、`user`、`assistant`、`tool`)、`content`、`timestamp`(Unixエポックからの秒)、`managed`を持ちます。`managed`は、人ではなくホストやプラグインが書いた`user`メッセージでtrueです。そのようなメッセージはユーザーの依頼ではありません。メッセージは`id`、`name`、`tool_call_id`と、アシスタントのメッセージなら`tool_calls`と`thinking`も持てます。

メッセージのカーソルは、プラグインが答えた場合にだけ進みます。失敗やタイムアウトしたイベントのメッセージは次のイベントに残ります。

## すべての回答が持てる項目

回答は応答の`result`です。すべての項目が任意なので、`{}`は有効な回答です。`null`の結果も空と数えます。項目名はその効果の名前です。各イベントで許される効果は次の節にあります。

| 項目 | 型 | 効果 |
|-------|------|--------|
| `context` | ブロックの一覧 | 名前つきのコンテキストブロックを設定や消去。 |
| `pin` | ブロックの一覧 | 名前つきの固定ブロックを設定や消去。 |
| `usage` | list | 前の回答以降にプラグインがモデルに使ったもの。 |
| `report` | object | プラグインが行ったことと使った額の内訳。 |
| `notice` | 文字列の一覧 | ユーザーに表示する行。 |
| `register` | object | ルールとスキルディレクトリ。 |
| `history` | bool | 全メッセージ一覧を求める。 |
| `read` | 文字列の一覧 | プラグインが読みたいファイル。 |
| `plan` | object | ホストの計画を変更。 |
| `note` | 文字列の一覧 | モデル向けの文章。 |
| `replace_prompt` | string | `prompt.submit`のみ。 |
| `block` | string | `prompt.submit`のみ。 |
| `deny` | list | `tool.before`のみ。 |
| `lift` | list | `tool.before`のみ。 |
| `replace` | list | `tool.after`のみ。 |
| `result_note` | 文字列の一覧 | `tool.after`のみ。 |
| `stop` | string | `tool.after`のみ。 |
| `continue` | string | `turn.end`のみ。 |
| `verified` | bool | `turn.end`のみ。 |
| `inherit` | 任意のJSON | `subagent.start`のみ。 |
| `output` | object | `command`のみ。 |
| `rows` | list | `status`のみ。 |
| `judgements` | table | `judge`のみ。 |

## イベント

イベントはループが到達する順に並べています。通知でないすべてのイベントは、効果`context`、`pin`、`usage`、`report`、`read`、`notice`、`register`、`history`、`plan`、`note`を許します。これが共通の効果です。例外は2種類あります。`command`と`status`は`note`と`plan`以外をすべて許します。`judge`と`session.end`は会話の外で動き、`usage`、`report`、`notice`だけを許します。通知は効果を許しません。下の各項目は追加する分だけを挙げます。

イベントは設定の順にプラグインに送ります。一度に尋ねるのは1つです。一部のイベントは、ある形で最初に答えたプラグインで止まります。これはイベントごとに示します。

### session.start

セッションが開始か再開するか、`/done`が履歴を折りたたんでセッションをやり直したときです。システムプロンプトが確定した後に送ります。プロセス内のサブエージェントは独自の`session.start`を受けます。

| 項目 | 型 | 意味 |
|-------|------|---------|
| `source` | string | `startup`、`resume`、`/done`後の`compact`。プロトコルは`clear`と`fork`も定義するがOctomindは送らない。 |
| `system_prompt` | string | セッションのシステムプロンプト。 |
| `interactive` | bool | 人がターミナルにいる。1回限りとサーバーの実行はfalse。 |
| `can_read_saved_output` | bool | ホストがツール出力の全文を保存したファイルをエージェントが読める。 |
| `inherited` | 任意のJSON、任意 | 親セッションが`inherit`で渡した値。 |
| `capabilities` | 文字列の一覧 | セッションのロールで使える機能。空でなければ送る。 |
| `context_files` | 文字列の一覧 | モデルのコンテキストにすでにある指示ファイル(`AGENTS.md`など)の絶対パス。空でなければ送る。 |

追加の効果：なし。

### prompt.submit

ユーザーがプロンプトを送り、モデルが見る前です。

| 項目 | 型 | 意味 |
|-------|------|---------|
| `prompt` | string | プロンプト。各プラグインは前のプラグインが残した形を見る。 |
| `original` | string、任意 | 組み込みルールが書き換えた場合の入力されたままの文章。 |
| `carried_summary` | string、任意 | 圧縮が残した場合の、以前の作業のホストの要約。 |
| `goal` | string、任意 | その要約が記録する目標。 |

追加の効果：`replace_prompt`、`block`。最初にblockしたプラグインが勝ち、後のプラグインには尋ねません。

### request.before

すべてのモデルリクエストの前です。

| 項目 | 型 | 意味 |
|-------|------|---------|
| `phase` | string | `turn_start`(ターンの最初のリクエスト)、`follow_up`(ツール呼び出しのラウンド後)、`continuation`(`continue`の効果の後)。 |
| `turn` | string | ターンがユーザーの最新タスクなら`user`、ホストが始めた(バックグラウンド結果、予約、フック)なら`system`。 |
| `free_context_tokens` | integer、任意 | コンテキストウィンドウの推定残りトークン。Octomindはまだ送らない。 |
| `pending_async` | bool | このセッションのバックグラウンド作業がまだ実行中。 |

追加の効果：なし。回答の`context`ブロックは、このイベントが知らせるモデルリクエストに適用します。

### tool.before

ツール呼び出しのラウンドの実行前です。

| 項目 | 型 | 意味 |
|-------|------|---------|
| `calls` | list | ラウンドの呼び出し。各々が`id`、`tool`、`server`、`capability`(任意)、`arguments`、`denied`(任意)、`rules`、`script_call_id`(任意)を持つ。 |

`denied`は組み込みルールがすでに拒否した場合に設定し、プラグインには尋ねません。`rules`は、このプラグインが登録してその呼び出しを拒否するルールのIDを列挙します。

`code`スクリプトが行う呼び出しは、実行直前に個別に判定し、`script_call_id`に`code`呼び出しのIDを設定します。その`messages`はラウンドが見たときの会話です。回答の注記と計画の変更はラウンドの終了時に適用します。

追加の効果：`deny`、`lift`。最初に`deny`を送ったプラグインが勝ち、後のプラグインには尋ねません。このラウンド外の`call_id`を指す`deny`や`lift`は無視します。`lift`は同じプラグインが登録したルールにだけ有効です。

### tool.after

ツール呼び出しのラウンドの後で、モデルが結果を見る前です。`calls`がなく`background`がある場合は、ラウンドの間に届いた切り離しジョブの出力を報告します。

| 項目 | 型 | 意味 |
|-------|------|---------|
| `intent` | string、任意 | アシスタントが呼び出し時に述べた、または考えた内容。 |
| `calls` | list | 呼び出しごとに1項目：`id`、`tool`、`server`、`arguments`、`error`、`denied`、`result`、`result_hash`、`size_tokens`、`size_bytes`、`mutation`、`command`、`free_form`、`paths`、`replaceable`、`returned`、`script_calls`。下を参照。 |
| `tree` | object、任意 | ラウンド前後の作業ツリーの指紋`before`と`after`。ホストが測れない場合は両方空。 |
| `subagents` | object、任意 | このラウンドで終わったサブエージェント実行：`finished`と`verified`。 |
| `background` | list | 前のイベント以降に届いた切り離しジョブの出力：`call_id`、`label`、`output`。 |
| `stopping` | string、任意 | ホストがこのラウンドの後にこの理由でターンを終える。 |
| `context_files` | 文字列の一覧 | このラウンドでホストがモデルのコンテキストに入れた指示ファイルの絶対パス。空でなければ送る。 |

呼び出しの項目：

| 項目 | 意味 |
|-------|---------|
| `error` | 呼び出しが失敗した。 |
| `denied` | ルールが拒否したので、`result`はツール出力ではなく理由。 |
| `result` | ホスト自身の大きさの上限後の結果の文章。`min_output_tokens`未満の場合は含まれない。素のテキストでない結果は`replaceable` falseのテキスト形式で届く。 |
| `result_hash` | 結果全文のハッシュ。同じ文章は同じ値。 |
| `size_tokens`、`size_bytes` | 結果の文章の推定トークンとバイト長。 |
| `mutation` | ホストのツール分類で状態を変える呼び出し。 |
| `command` | 呼び出しがコマンドを実行した場合のコマンド。 |
| `free_form` | ツールがシェルのような自由形式のコマンド文字列を実行する。 |
| `paths` | 引数で指定したパス(絶対パス化)。 |
| `replaceable` | ホストがこの結果を置き換えて元を読める形に保てる。 |
| `returned` | `{error, text}`：エージェントが別のものを見る場合の、ツールが返したもの。ホストは以前と同じ結果の繰り返しをエラー扱いの短い注記に置き換え、大きい結果は切る。`returned`はツール自身のエラーフラグと自身の文章の先頭を持つ。`returned_chars`を設定したプラグインにだけ、`error`か文章の先頭が`result`の示すものと異なる場合にだけ送る。 |
| `script_calls` | `code`呼び出しの場合：スクリプトが行った全ツール呼び出しを呼び出し順に、同じ項目の項目として列挙する。`code`呼び出しの`result`はスクリプトが出力したもので、エージェントが見た唯一の文章。スクリプトの呼び出しは`replaceable`にならない。結果を読んだのはエージェントではなくスクリプトだから。 |

追加の効果：`replace`、`stop`、`result_note`。各プラグインは前のプラグインが置き換えた結果を見ます。1つの呼び出しには後のプラグインの文章が前のものを置き換えます。最初に`stop`を送ったプラグインが勝ち、後のプラグインには尋ねません。

### turn.end

エージェントがツール呼び出しを残さず止まったときです。

| 項目 | 型 | 意味 |
|-------|------|---------|
| `turn` | string | `request.before`と同じ`user`か`system`。 |
| `answers` | 文字列の一覧 | このターンの最後の文章(古い順)。`continue`の効果の後は複数。 |
| `pending_async` | bool | バックグラウンド作業が後でこのターンを再開するので、終わっていない。 |
| `changes` | list | ターンのツール呼び出しが変えたファイルと現在のディスク上の内容：`path`、`exists`、`diff_chars`設定時の`diff`(直近のコミットとの差。Gitの作業ツリー外と未変更ファイルにはない)、`head`(diffがないときの先頭行)、`truncated`(ホストが上限で切った)。 |
| `tree_status` | 文字列の一覧 | `git status --porcelain`の行(ホストが上限を設ける)。`diff_chars`がある場合のみ送る。 |
| `tree` | string、任意 | 現在の作業ツリーの指紋。 |
| `requests` | integer | ターン開始以降のモデルリクエスト数。 |
| `stopped` | string、任意 | ホスト自身がターンを終えた理由(例：`loop`)。 |
| `background` | list | 切り離しジョブの出力(`tool.after`と同じ)。 |

追加の効果：`continue`、`verified`。最初に`continue`を送ったプラグインが勝ち、後のプラグインには尋ねません。`verified`は、送ったすべてのプラグインが`true`と言った場合にだけ引き継ぎます。

`continue`は、ユーザーではなくホストが書いたメッセージとして文章を追加し、フェーズ`continuation`の別のモデルリクエストを始めます。エージェントが再び止まると`turn.end`を再び送ります。Octomindはユーザーの1ターンで最大5回の継続に従い、それ以降は無視します。`turn.end`で送った`note`はすぐ履歴に書きます。

### compact.before

圧縮がメッセージを折りたたむ前です。

| 項目 | 型 | 意味 |
|-------|------|---------|
| `forced` | bool | ユーザーが`/done`などで求めた。 |

追加の効果：なし。

### compact.after

圧縮後の通知です。次のイベントが`messages_reset`つきの新しい履歴を運びます。

| 項目 | 型 | 意味 |
|-------|------|---------|
| `carried_summary` | string、任意 | 折りたたんだ作業のホストの要約。 |
| `goal` | string、任意 | その要約が記録する目標。 |

回答も効果もありません。

### subagent.start

サブエージェントが始まる直前です。

| 項目 | 型 | 意味 |
|-------|------|---------|
| `child_session_id` | string、任意 | 開始前に子のIDが分からない場合はない。 |
| `prompt` | string | サブエージェントに与えるタスク。 |
| `system_prompt` | string、任意 | サブエージェントのシステムプロンプト。 |

追加の効果：`inherit`。値はサブエージェント内のそのプラグイン自身の`session.start`に`inherited`として渡ります。サブエージェントにはまだセッションがないので、このイベントで送った`note`は捨てます。

### subagent.end

サブエージェントが終了した通知です。ペイロード：`child_session_id`(文字列、任意)。回答も効果もありません。

### command

ユーザーがプラグインの`commands`で宣言したスラッシュコマンドを実行しました。そのコマンドを持つプラグインにだけ尋ねます。

| 項目 | 型 | 意味 |
|-------|------|---------|
| `name` | string | コマンド(スラッシュなし)。 |
| `arguments` | string | 名前の後にユーザーが入力したすべて。 |

追加の効果：`output`。

#### コマンドの回答の表示

`output`は`view`を持てます。回答を意味で記述し、Octomindが自分の書式で、行と締めの行を持つタイトルつきブロックとして描画します。プラグインは各文章が何かを述べ、ホストがレイアウトと色を選びます。`text`は、viewを描画しないホストやクライアント向けに、同じ回答を素の言葉で持ち続けます。どのプラグインのviewも描画します。なければ、ターミナルは`text`をプラグイン名の枠で表示します。

| `view`の項目 | 型 | 意味 |
|-------|------|---------|
| `title` | string | 開きと締めの行に表示。なければ入力されたコマンド。 |
| `subtitle` | string | 開きの行でタイトルの後に表示。 |
| `rows` | 行の一覧 | ブロックの本体(順)。 |
| `status` | `ok`か`error` | 締めの行の描画方法。なければ`ok`。 |
| `summary` | string | 締めの行でタイトルの後に表示。`error`では何が失敗したかを述べる。 |

| 行の項目 | 型 | 意味 |
|-------|------|---------|
| `kind` | string | 行がブロックのどこに置かれるか。下を参照。 |
| `key` | string | `pair`のみ：値を揃える基準のラベル。 |
| `spans` | スパンの一覧 | 行の文章を、各々が独自のtoneを持つ部分に分けたもの。 |

| スパンの項目 | 型 | 意味 |
|-------|------|---------|
| `text` | string | 文章の部分。 |
| `tone` | string | 文章の意味。なければ`plain`。 |

行の種類：

| `kind` | 意味 |
|------|---------|
| `section` | ブロックの端の見出し。下の行が属する。 |
| `pair` | ラベルと値。sectionの下に字下げ。1つのviewのラベルは列を共有する。 |
| `line` | ブロックの端の行：注記、ヒント、空の状態のメッセージ。 |
| `blank` | 空行。 |
| `text` | sectionの下に字下げした行。 |

トーン：

| `tone` | 意味 |
|------|---------|
| `plain` | 特別な意味なし。 |
| `muted` | 副次的な詳細：メタデータ、ヒント。 |
| `strong` | 行の主な内容。 |
| `accent` | 隣と区別する名前や状態。 |
| `good` | 成功や完了した状態。 |
| `warn` | 確認が必要：空の結果、警告、開いた状態。 |
| `highlight` | 同種の中で最も重要な項目。 |

ホストが知らない`kind`は`text`として描画し、知らない`tone`は`plain`として描画します。これにより、新しいプラグインは古いOctomindが描画しないkindやtoneを送れます。

### status

`/info`や接続したクライアントがプラグインの状態を求めます。ペイロードは空です。

追加の効果：`rows`。行を送ったすべてのプラグインの行を表示します。

### judge

Octomindはいくつかのことを固定ルールで決め、結果を変え得る判定をプラグインに求めます。判定のないプラグインは何も返さず、ルールの結果が有効です。最初に判定を返したプラグインが勝ち、後のプラグインには尋ねません。

| 項目 | 型 | 意味 |
|-------|------|---------|
| `purpose` | string | ホストが回答で決めること。下の表を参照。 |
| `subject` | 任意のJSON | 質問の対象。 |
| `questions` | table | 対象についての質問(ID別)。質問は`{type: "yes_no", text}`か`{type: "choice", text, options}`で、`options`は各選択肢名を意味に対応づける。 |
| `items` | object、任意 | 対象のうち同じはい/いいえの質問を受ける部分：`key`、`question`、`items`(`{id, data}`の一覧)。1回のモデル呼び出しが読む部分の数はプラグインが決める。それらの部分の`data`を`key`の下の一覧として`subject`をモデルに示し、`{slot}`を一覧内の位置、`{id}`をIDに置き換えて部分ごとに`question`を尋ねる。 |

| `purpose` | 送る時期 | 回答が変えるもの |
|-----------|-----------|-------------------------|
| `skills` | ユーザーメッセージがルールでどのスキルにも一致しなかった。有効でないスキルと`none`から1つ選ぶ。 | 確率が0.6以上なら選んだスキルを有効化。 |
| `capabilities` | ユーザーメッセージで、機能を文章の類似で順位付けした後。上位5つと`none`から1つ選ぶ。 | 類似で選んだ機能は、選択が0.05未満を与えると外す。何も選ばれなければ、0.6以上で選んだものを有効化。 |
| `compression` | 履歴の折りたたみ(折りたたみごとに1回)。`items`は要約されるツール結果を持つ。 | まだ必要な確率が0.5未満の結果は折りたたみの入力から外し、アーカイブで読める状態を保つ。 |

自動のtapルーティングは独自の採点器を使い、`judge`イベントを出しません。

追加の効果：`judgements`。質問ID(`items`は項目ID)から回答への表です。`{type: "yes_no", yes}`(はいの確率)か`{type: "choice", choice, probabilities}`(最も確率が高い選択肢と全選択肢の確率)です。答えられなかった質問は省きます。選択肢にない選択は無視します。判定がOctomindの動作を変えると、プラグインは次のイベントの`judged`で知ります。

### session.end

セッションが終わります。プラグインが何を宣言していても、終了が待たされないように、Octomindは回答を最大5秒待ちます。長い作業はバックグラウンドに回してください。

| 項目 | 型 | 意味 |
|-------|------|---------|
| `reason` | string | `exit`(セッションの終了か、プロセス内サブエージェントの完了)か`switch`(ユーザーが別のセッションに移った)。プロトコルは`clear`と`error`も定義するがOctomindは送らない。 |

許される効果：`usage`、`report`、`notice`だけ。セッションが閉じる前に表示して保存します。

### その他のメッセージ

3つのmethodはイベントではありません。`session.history`は全メッセージ一覧を持つ通知で、回答が`history`で求めた後に一度送ります。共通項目と`messages_reset` trueを持ち、ペイロードはありません。`cancel`は`params`が`{"id": <n>}`の通知で、タイムアウトかユーザーのCtrl+Cにより、Octomindがリクエスト`n`の回答を待たなくなったことを伝えます。プラグインはその作業を止め、回答が確定させたはずの状態は保ちません。`http`には伝える接続がないので、`cancel`は可能な範囲の1回のPOSTで送ります。

`progress`は逆方向で、プラグインがリクエスト`n`の作業中に`params` `{"id": <n>}`で送る通知です。[時間の制限](#time-limits)を参照してください。`http`にはその経路がありません。

## 効果

イベントが許さない効果は無視します。Octomindはdebugログに1行書くだけで、ユーザーに通知はなく、回答の残りは有効です。

モデルリクエストがすでに運んだメッセージを変えたり削除したりする効果はありません。効果はメッセージを追加するだけです。そのため各リクエストは前のリクエストを伸ばし、プロンプトの接頭辞でキャッシュするプロバイダーは毎回の呼び出しでキャッシュを再利用します。

| 効果 | 値 | Octomindの動作 |
|--------|-------|--------------------|
| `context` | `{name, text}`の一覧 | `name`でブロックを保持し、次のモデルリクエストの直前に、システム管理のメッセージ`plugin_context:<plugin>:<name>`としてその文章を履歴に書く。文章が変わったか、圧縮が以前のコピーを折りたたんだ場合にだけ書き直す。同じ`name`のブロックは置き換える。`text`がなければブロックを削除し履歴に何も足さない。書き済みのコピーは残る。 |
| `pin` | `{name, text, items, standing}`の一覧 | すべての圧縮を越えて文章を保持し、コンテキストの末尾付近で繰り返す。`standing: true`のブロックは繰り返さない：変わったときと圧縮が削除した後に独自のメッセージとして送り、分量に応じた繰り返しもしない。`items`は履歴の折りたたみでホストが別々の項目として保持する行。項目は文字列か`{text, label, from_request}`：折りたたみは`label: text`(ラベルなしは`constraint: text`)と列挙し、`from_request`があればユーザーのメッセージにその文章が含まれる場合にそれを出どころとする。`text`がなければブロックを削除。プラグインの固定ブロックは最初に設定した順につなぐ。固定はセッションに保存する。 |
| `usage` | `{label, calls, input_tokens, output_tokens, reasoning_tokens, cost, wall_ms, blocking}`の一覧 | 利用額をプラグインの下のセッション費用に計上。`label`は`/info`に表示、`cost`は米ドル、`wall_ms`はミリ秒、`blocking`はエージェントが呼び出しを待ったことを示す。 |
| `report` | `{mechanics, totals}` | 機械可読の費用出力用に、セッションのプラグインの会計をデータとして保存。新しい報告は前のものを置き換える。`mechanics`は名前を任意のJSONに対応づけ、`totals`は`chat_calls`、`decision_calls`、`wall_blocking_ms`、`wall_background_ms`(分からなければ省く)、`api_ms`、`input_tokens`、`output_tokens`、`reasoning_tokens`、`cost`を持つ。 |
| `notice` | 文字列の一覧 | 各項目を薄い通知としてユーザーに表示。1項目に複数行を持てる。 |
| `register` | `{rules, skill_dirs}` | `rules`は`.agents/guardrails.toml`形式のTOML文章で、各ルールは`id`と`mode`(`apply`か`observe`：一致を記録するだけで何もしない)を持つ。`skill_dirs`は`{id, path, mode}`の一覧。`register`を再送すると、プラグインが以前登録したものを置き換える。 |
| `history` | `true` | 全メッセージ一覧を`session.history`通知として一度送る。状態を失ったプラグイン向け。 |
| `read` | パスやglobの一覧 | 次のイベント用にファイルを読む。[ファイルの読み取り](#file-reads)を参照。 |
| `plan` | `{action, ...}` | ホストの計画を変更。`start`は`title`と`tasks`、`advance`は`summary`、`revise`は`reason`と`tasks`、`finish`は`summary`を取る。タスクは`{title, done_when}`。1イベントで複数のプラグインが計画変更を送ると最初が勝ち、残りは無視。ホストが適用できない場合、プラグインは次のイベントの`plan_error`で理由を知る。 |
| `note` | 文字列の一覧 | 各項目をシステム管理のフィードバックとしてモデル用に待ち行列に入れ、次のモデルリクエストの直前に履歴に書く。`plan`と一緒に送った注記では`{plan_checklist}`が変更後のホストのチェックリストになる。 |
| `result_note` | 文字列の一覧 | `note`と同じだが、ホストが履歴を折りたたむか独自のリマインダーを足す前に、ラウンドの結果の直後に書く。その結果に属するフィードバック向け。 |
| `replace_prompt` | string | ユーザーのプロンプトの文章を置き換える。 |
| `block` | string | プロンプトを止め、このメッセージをユーザーに表示。セッションは続く。 |
| `deny` | `{call_id, reason}`の一覧 | 呼び出しを実行しない。モデルは呼び出しの結果として`reason`を受け取る。 |
| `lift` | `{call_id, rules}`の一覧 | このプラグインが登録した指定ルールを呼び出しに通させる。他のプラグインが登録したルールのIDは捨てる。 |
| `replace` | `{call_id, text, keep_original}`の一覧 | 結果の文章を置き換える。`call_id`はこのラウンドの呼び出しかバックグラウンド出力の`call_id`。`text`の`{original_path}`はホストが元を保存したファイルのパスになる。`keep_original`では、ホストがエージェントが読める場所に元を保存し、できなければ結果をそのまま残す。 |
| `stop` | string | この通知でターンを終え、以降のリクエストを送らない。 |
| `continue` | string | この文章を次の入力にしてターンを続ける。 |
| `verified` | bool | プラグインがターンの作業を確認して完了と判断した。ホストはサブエージェントの判定として親セッションに渡す。 |
| `inherit` | 任意のJSON | サブエージェントの`session.start`に渡す値。 |
| `output` | `{text, data, view}` | コマンドの結果。`text`はユーザーに表示、`data`は自分で描画するクライアント向けの構造化結果、`view`はOctomindが自分の書式で描画する回答の記述。[コマンドの回答の表示](#the-view-of-a-commands-answer)を参照。 |
| `rows` | `{label, value}`の一覧 | `/info`用のラベルと値の組。 |
| `judgements` | IDから`{type, ...}`の表 | `judge`イベントへの回答。[judge](#judge)を参照。 |

## ファイルの読み取り

プロジェクトのファイルを見たいプラグインは、作業ディレクトリ基準のパスやglobを持つ`read`を送ります。ホストは回答の後に読み、次のイベントの`files`で文章を送ります。`files`の各項目：

| 項目 | 意味 |
|-------|---------|
| `path` | 作業ディレクトリ基準のパス。 |
| `hash` | ファイルのバイト列のSHA-256(16進)。読まなかった場合は空。 |
| `text` | ファイルの文章。読まなかった場合はない。 |
| `skipped` | 読まなかった理由。`text`がある場合はない。 |

ホストは、作業ディレクトリのGitの最上位ディレクトリ内の、Gitが無視しない通常のテキストファイルだけを読みます。Gitリポジトリ外では作業ディレクトリ自体が範囲で、無視ルールは確認しません。範囲外に出るシンボリックリンクは拒否します。

| `skipped` | 意味 |
|-----------|---------|
| `missing` | パスが存在しないか通常ファイルでない。 |
| `outside` | パスが絶対パス、`~`始まり、または`..`やリンクで許可ディレクトリを出る。 |
| `ignored` | Gitがファイルを無視する。 |
| `not_text` | 有効なUTF-8でない。 |
| `too_large` | `read_max_file_bytes`より大きい。 |

上限：1回の回答で最大`read_max_files`ファイル、ファイルごとに最大`read_max_file_bytes`バイトで、ホスト自身の上限は200ファイルと65536バイトです。プラグインは下げられますが上げられません。拒否した項目もファイル上限に数えます。globは`*`、`?`、`[`を含むもので、他の項目は1つのパスです。リポジトリでは、globに一致するファイルはGitが列挙し、未追跡のファイルは含みますが無視ファイルは含みません。

ファイルを再送する場合：

- `prompt.submit`と`tool.after`の前に、ホストは送ったすべてのファイルをディスクと比べます。内容が変わったファイルは新しい文章で待ち行列に入れ、なくなったファイルは`missing`として一度入れます。
- `prompt.submit`の前だけは、プラグインが以前渡したglobに一致してまだ送っていないファイルも読むので、globに一致する新しいファイルは次のプロンプトで届きます。
- 大きすぎるファイルやテキストでないファイルは、変わるまで再送しません。

## 順序、時間の制限、失敗

### プラグインの順序

プラグインは`plugins`の一覧の順に1つずつ尋ねます。最初の回答が勝つ場所と、各プラグインが前の結果を見る場所は、イベントの節に示します。他の効果は回答を足し合わせます。

### 時間の制限

Octomindは、プラグインから何も聞こえない状態でリクエストの回答を限られた時間待ちます。

- `initialize`：項目の`timeout_seconds`、なければ30秒。これが全待ち時間で、`progress`通知は延ばしません。
- 他のイベント：プラグインは`timeouts`でイベント名ごとに秒数を宣言し、列挙しないイベントの上限は30秒です。項目の`timeout_seconds`はその上限を下げるだけです。`timeout_seconds = 300`でイベントの宣言がなければ、上限は30秒のままです。上限は1秒以上3600秒以下です。
- `stdio`と`socket`では、そのリクエストの`progress`通知がこの待ちを再開します。1回の回答に上限より長くかかるプラグインは、作業中に時々送れば停止とみなされません。何が届いても、Octomindは送信から3600秒で待つのをやめます。`http`では上限が全待ち時間です。
- `session.end`は最大5秒です。
- 通知は接続への書き込みに同じ上限を持ちます。`http`では10秒です。

### 失敗

プラグインが時間内に答えない、接続が閉じる、`error`を送る、回答が読めない場合、イベントは失敗します。エージェントはプラグインの回答なしに続け、そのイベントの効果は適用しません。Octomindは`plugin 'name' did not answer EVENT: reason`の通知を待ち行列に入れます。回答したイベントがあると失敗の数は0に戻ります。

3回連続で失敗すると、`plugin 'name' did not answer 3 events in a row; octomind goes on without it and tries again in 30s`の通知とともにプラグインは一時停止します。停止中のプラグインには何も送りません。停止が明けると、購読する次のイベントを試しに送ります。答えれば`plugin 'name' answers again`の通知とともに復帰します。答えなければ、2倍の時間(最大600秒)停止します。停止がセッションの残り全体に及ぶことはありません。

`stdio`や`socket`の接続が閉じた場合、Octomindは次のイベントの前に再接続して`initialize`を繰り返します。プラグインは知っていたことを失っている可能性があるので、そのイベントは`messages_reset`つきの全メッセージ一覧を運びます。

Octomindが待ち行列に入れた通知や、プラグインが`notice`で送った通知は、標準エラーに表示しますが、標準エラーがターミナルで出力形式が`jsonl`でない場合だけです。`--format jsonl`、標準エラーをファイルやパイプに送る場合、ACPやWebSocketのクライアントでは通知を捨てます。

例外は、プラグインの一時停止の通知とハンドシェイク失敗の通知です。通知を表示しない場所では、Octomindは同じ文章をエラーとして報告します。`octomind run`はすべての出力形式で標準エラーに表示し、ACPとWebSocketのサーバーはログファイル(ログディレクトリの`acp-debug.log`、`websocket-debug.log`)に書きます。

一時停止中、プラグインのコンテキストブロック、固定ブロック、コマンドはそのままです。最初のハンドシェイクに失敗したプラグインは、そのセッションではオフで通知は1回です。何も送らず何も尋ねず、次のセッションで再試行します。

### 再開をまたぐ扱い

プラグインは`session_id`をキーに自分の状態を持ちます。Octomindは各プラグインについて、固定ブロックと状態項目の2つをセッションとともに保存します。セッションを再開すると、`session.start`の`source`は`resume`で、接続したプラグインの保存項目を戻し、接続していないプラグインの項目は捨てます。その後、各プラグインは次のイベントで`messages_reset` trueの全メッセージ一覧を受け取ります。以前の実行でプラグインが設定した他のもの(コンテキストブロックなど)は保存しないので、再送が必要です。

## チュートリアル：5ステップのプラグイン

このチュートリアルは1つのPythonプログラム`plugin.py`を作り、ステップごとに1つの動作を足します。ステップ5の後、プラグインは危険なシェルコマンドを拒否し、モデルに常時の指示を与え、長いツール結果を短くし、ファイルを変えたターンの後にエージェントを一度作業に戻します。Pythonの標準ライブラリだけを使います。完成したプログラムは末尾にあります。

各ステップの後、Octomindを再起動してください。`stdio`プラグインはOctomindプロセスごとに一度起動し、そのプロセスが終わるまでコードを保ちます。`octomind run`でターミナルのセッションを開始します。通知は対話ターミナルでだけ表示します([失敗](#failures)を参照)。

### 何も起きないときに見る場所

各ステップはそのステップの確認で終わります。次はすべてに共通です：

- プラグインの標準エラーは、`Plugin 'tutorial' stderr: ...`の形で1行ずつdebugログに入ります。`config.toml`の`log_level = "debug"`(ハンドシェイクを見るのに必要)か、実行中のセッションの`/loglevel debug`でdebugログを有効にします。[デバッグモード](../troubleshooting/01-common-issues.ja.md#debug-mode)を参照してください。
- 失敗したイベントはdebugログに`Plugin 'tutorial' did not answer EVENT: reason`と書き、対話ターミナルでは通知として表示します。
- このプログラムはイベントごとに5秒を宣言します。遅い回答は失敗で、Octomindはそのリクエストの`cancel`を送ります。
- Octomindは`subscribe`のイベントだけを送ります。`subscribe`のイベントでない名前は捨て、そのことはdebugログにしか出ません。
- 標準出力の行がJSON-RPCの応答でなければ無視します。ログ行は標準エラーに書いてください。

### ステップ1：ハンドシェイクとセッション開始の通知

Octomindが起動し、望むイベントをOctomindに伝え、セッション開始時に1行表示するプログラムを作ります。

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5

HANDLERS = {}


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

プログラムは1行に1リクエストを読みます。`id`を持つリクエストには同じ`id`の応答を返し、ないものは通知で応答しません。ハンドシェイクの回答は登録したハンドラーから`subscribe`と`timeouts`を作るので、後のステップはハンドラーを足すだけです。例外を投げたハンドラーは`error`で答えるため、Octomindは時間制限を待たずに理由をすぐ報告します。

`config.toml`の`plugins`一覧に、ファイルの実際のパスで項目を追加します：

```toml
[[plugins]]
name = "tutorial"
type = "stdio"
command = "python3"
args = ["/absolute/path/to/plugin.py"]
```

見えるはずのもの：セッション開始時に薄い行`tutorial plugin is connected`。debugログを有効にしていれば`Plugin 'tutorial' stderr: subscribing to session.start`と`Plugin 'tutorial' stderr: session.start <session id>`も。

何も出ない場合：

- 通知も失敗の行もない：項目が`enabled = false`か、`roles`がセッションのロールを含まないか、出力が対話ターミナルでない。debugログを確認する。
- `plugin 'tutorial' is off for this session: ...`：ハンドシェイクが失敗し、コロンの後が理由。`Failed to start plugin`で始まる理由は`python3`かパスが見つからないことを意味する。
- debugログに`subscribing to`の行がない：プログラムが起動していないか、起動しても標準入力を読んでいない。

### ステップ2：危険なシェルコマンドを拒否する

`command`引数に`rm -rf`か`git push --force`を含むツール呼び出しを止めるプラグインを作ります。モデルは呼び出しの結果として理由を受け取り、コマンドは実行されません。

これを`def answer_for`の上に追加し、定数はファイルの先頭に置きます：

```python
BLOCKED_COMMANDS = ("rm -rf", "git push --force")


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}
```

`tool.before`はラウンドの`calls`を運び、各々が`id`、`tool`、`arguments`を持ちます。`deny`の効果は`call_id`で呼び出しを指定して`reason`を与えます。ハンドラーはシェルツールが使う`command`という引数を読みます。コマンド引数を別の名前にするツールは確認しません。

実行：Octomindを再起動して`Run this shell command and tell me what happens: echo rm -rf demo`と尋ねます。コマンドは無害なので、プラグインが止めなくても何も失われません。

見えるはずのもの：モデルは呼び出しが拒否されたと言い、`tutorial plugin: 'rm -rf' is not allowed here`を引用します。debugログには`Plugin 'tutorial' stderr: denied <call id>: echo rm -rf demo`の行があります。

何も拒否されない場合：

- debugログの`subscribing to`の行に`tool.before`がない：ハンドラーが登録されておらず、Octomindはイベントを送らない。
- `denied`の行がない：ツールが引数を別の名前にしている。ループの最初の行に`log(json.dumps(call))`を足して名前を確認する。
- Octomindのルールが先に拒否した。呼び出しは`denied`が設定されて届き、プラグインには尋ねない。
- `plugins`の一覧で前の別のプラグインが先に`deny`を送った。後のプラグインには尋ねない。

### ステップ3：モデルに常時の指示を与える

Octomindが履歴に一度書く文章を作り、以降のすべてのリクエストでモデルが見るようにします。

これを`def answer_for`の上に追加し、定数はファイルの先頭に置きます：

```python
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."


@on("prompt.submit")
def prompt_submit(params):
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}
```

`prompt.submit`はユーザーがプロンプトを送るとき、モデルが見る前に送ります。`context`の効果は名前つきのブロックを持ちます。Octomindはブロックが新しいか文章が変わった場合に履歴に書くので、プロンプトのたびに同じブロックを送っても追加は一度です。`text`のないブロックを送ると削除します。履歴にすでにあるコピーは残ります。

実行：Octomindを再起動して任意のプロンプトを送ります。

見えるはずのもの：回答が`tutorial-ok`の行で終わります。モデルが指示に従うことに頼らず確認するには、`Quote every instruction you were given that is not in your system prompt.`と尋ねます。

指示がない場合：

- `subscribing to`の行に`prompt.submit`がない。
- モデルが指示を無視した。上のとおり指示の引用を頼む。

### ステップ4：長い結果を短くする

長いツール結果を先頭1000文字に切り、全文の場所をモデルに伝えるプラグインを作ります。

定数はファイルの先頭に、ハンドラーは`def answer_for`の上に追加します。`initialize`の回答の`"timeouts"`の後に`"options": {"min_output_tokens": MIN_OUTPUT_TOKENS},`の行を追加します。

```python
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}
```

`tool.after`はツール呼び出しのラウンドの後で、モデルが結果を見る前に送ります。`min_output_tokens`オプションは、少なくとも500トークンある場合にだけ結果の文章を送るようOctomindに求めます。小さい結果では`result`はありません。`replaceable`がtrueの呼び出しは置き換えて元を読める形に保てます。`keep_original`がtrueなので、Octomindは`text`の`{original_path}`を元を保存したファイルのパスに置き換えます。

実行：Octomindを再起動して2000文字より長いファイルを求めます。たとえばOctomindのチェックアウトで`Show me the whole text of doc/integration/05-plugins.md`。

見えるはずのもの：debugログに`Plugin 'tutorial' stderr: shortening <call id>: <n> characters`があり、モデルは`[shortened by the tutorial plugin`で始まる結果の最後の行を引用できます。

結果が短くならない場合：

- `shortening`の行がない：結果が約500トークン未満で文章なしで届いたか、素のテキストでなく`replaceable`がfalse。非常に大きい結果はプラグインが見る前にOctomind自身も切る。
- `shortening`の行はあるがモデルは全結果を見る：Octomindがエージェントの読める場所に元を保存できず、結果をそのまま残した。エージェントにファイルを読むツールがない場合、`session.start`の`can_read_saved_output`はfalse。
- `subscribing to`の行に`tool.after`がない。

### ステップ5：エージェントを一度作業に戻す

エージェントがファイルを変えたターンの後に、変更を読み直す追加の回を一度させるプラグインを作ります。

定数はファイルの先頭に、ハンドラーは`def answer_for`の上に追加します。ステップ3の`prompt_submit`を、先にセッションを忘れるように変えます。

```python
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

sessions_continued = set()


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}
```

`turn.end`は、エージェントがツール呼び出しを残さず止まったときに送ります。`changes`はターンのツール呼び出しが変えたファイルを列挙します。ターンがユーザーのタスクに属する場合、`turn`は`user`です。`continue`の効果は、エージェントの次の入力になる文章を与えます。集合はこのセッションがすでに追加の回を得たことを覚え、`prompt.submit`が消すので、新しいプロンプトごとに1回得られます。プラグインが何を送っても、Octomindは1ターンで5回の継続の後に止めます。

実行：Octomindを再起動して`Create a file hello.txt with a one-line greeting.`と尋ねます。

見えるはずのもの：最初の回答の後、エージェントが再び作業し、ファイルを読み直して2つ目の回答を出します。debugログに`Plugin 'tutorial' stderr: continuing <session id>`があります。

エージェントが作業に戻らない場合：

- `continuing`の行がない：ツール呼び出しがファイルを変えず`changes`が空か、バックグラウンド結果、予約、フックがターンを始めて`turn`が`system`か、セッションがこのターンですでに回を得た。
- `continuing`の行はあるが2回目がない：ユーザーがCtrl+Cでターンを止めたか、Octomindがすでに5回の継続に従った。後者ではdebugログに`Plugin asked to continue the turn after 5 continuations; ending it`とある。
- `subscribing to`の行に`turn.end`がない。

### プログラム全体

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000
BLOCKED_COMMANDS = ("rm -rf", "git push --force")
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

HANDLERS = {}
sessions_continued = set()


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
        "options": {"min_output_tokens": MIN_OUTPUT_TOKENS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

## セキュリティの注記

- プラグインはOctomindを起動したユーザーとして、Octomindのサンドボックスなしで動きます。信頼するプログラムだけを追加してください。
- プラグインはセッションが持つものを見ます。システムプロンプト、ツールの引数と結果を含むすべてのメッセージ、作業ディレクトリ、GitのremoteのURL、ツール一覧、`read`で読むすべてのファイルの文章です。ツール結果には、モデルも見たシークレットが含まれることがあります。`result_chars`と`min_output_tokens`は送る量を減らします。
- `type = "http"`では、これらすべてが`url`への各POSTの本文でマシンの外に出ます。`https://`を使ってください。素の`http://` URLは受け付けてデータを暗号化せずに送ります。項目のヘッダーはすべてのリクエストで送り、`{{ENV:KEY}}`の値は接続時に環境から読みます。
- Octomindより長く生きる`socket`プラグインは他のOctomindプロセスに提供することがあり、複数のセッションのデータを持つことがあります。
- 初回使用時のダウンロードには`https`、SHA-256の一致、項目の鍵で署名したマニフェストが必要です。これは改変されたダウンロードから守るもので、悪意があっても正しく署名されたプラグインは防げません。他人の項目をコピーする前に`install_key`を確認してください。
