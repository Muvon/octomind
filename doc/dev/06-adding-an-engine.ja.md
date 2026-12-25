# エンジンの追加：別のコーディングプログラムをOctomindに接続する

コーディングプログラムを接続すると、`octomind server`のすべてのクライアントがそのプログラムでセッションを実行できます。Agent Client Protocolに対応したプログラムに必要なのは、Rustファイル1つ、表の1行、記録した会話、テストだけです。クライアントの変更は要りません。

**エンジン**とは、セッションに応答するプログラムです。Octomindもその1つで、Claude Code、Codex、Antigravity、OpenCode、Piの5つの外部エンジンを動かします。クライアントから何が見えるかは[外部エンジン](../integration/06-outside-engines.ja.md)にあります。

**Agent Client Protocol (ACP)**は、プログラムの入力と出力を通るJSON-RPCです。ここではOctomindがクライアントで、プログラムがエージェントです。エディターが`octomind acp`を実行する場合は役割が逆になります。そのコードは`src/acp/`にあり、このページとは関係ありません。

## 各部の組み合わせ

```mermaid
flowchart LR
    client["App"] <-->|"WebSocket frames"| session["Session<br/>engine_session.rs"]
    session <-->|"requests, events"| driver["Driver<br/>acp/ or claude.rs"]
    driver <-->|"the program's own protocol<br/>over stdin and stdout"| program["Coding program"]
    session --> translate["Translator<br/>translate.rs"]
    program -->|"starts"| pipe["octomind engine-tools"]
    pipe <-->|"local socket"| tools["Tool server<br/>tools.rs"]
```

| 部分 | ファイル | 知っていること |
|------|------|---------------|
| エンジンの表 | `src/engine/mod.rs` | 各エンジンのid、名前、プログラムと、どのドライバーが動かすか。セッションとドライバーの間でやり取りする`Launch`、`Request`、`Event`も定義する |
| プロセス | `src/engine/process.rs` | プログラムの起動と終了、環境、エラー出力の最後の行 |
| ACPドライバー | `src/engine/acp/mod.rs` | すべてのACPプログラムに共通のプロトコル |
| 方言 | `src/engine/acp/<id>.rs` | 1つのACPプログラムが独自のやり方をする点 |
| Claude Codeドライバー | `src/engine/claude.rs` | Claude Code独自のJSON行のストリーム |
| 変換器 | `src/engine/translate.rs` | イベントをクライアントが知るフレームに変換する。テキストをつなぎ、長い手順を短くする |
| ツールサーバー | `src/engine/tools.rs` | セッションのMCPサーバーのツールをプログラムに提供する |
| セッション | `src/websocket/engine_session.rs` | ターン、停止、再開、待機中のプログラム、ディスク上の記録 |

どのプログラムが動いているかを知ってよいのは、ドライバーか方言だけです。新しいプログラムで変換器やセッションの変更が必要に見える場合、報告しているイベントがおそらく間違っています。

ターンは次のように進みます。

1. セッションが`Launch`でプログラムを起動します。内容はフォルダー、指示、ツールサーバー、モデル、推論の深さ、続ける会話があればそのidです。
2. `Request::Prompt`を送ります。
3. ドライバーが`Event`を報告します。`Text`、`Thought`、`Step`、`Question`です。`Step`は常に、その時点の全体を送ります。
4. `Event::TurnEnded`が結果とトークン数を持ってターンを閉じます。セッションが`cost`フレームを送ります。

ドライバーは、プログラムが会話をディスクに保存した時点で`Event::Conversation`を送ります。それ以降、セッションはいつでもプログラムを終了し、後からそのidで続けられます。

ツールはどのプログラムにも同じ方法で届きます。プログラムは`octomind engine-tools`をローカルのMCPサーバーとして起動します。このコマンドは、実行中のサーバーにバイトを渡すだけで、呼び出しはサーバーが行います。サーバーのアドレスと秘密のトークンは、このコマンドの環境にあります。

## プログラムに必要な条件

| 条件 | 理由 |
|-------------|-----|
| 複数のターンにわたって、stdinでメッセージを受け取りstdoutで答える | 1つのプログラムは、待機状態になってメモリが必要になるまで1つの会話を担当します |
| フラグ、設定、モードのいずれかで、許可を求めずに作業する | 答える人がいないことがあります。それでも求めた場合は、利用者に質問が届きます |
| 起動時にローカルのMCPサーバーと追加の指示を受け取る | どちらもセッションのものです。利用者自身の設定に書き込んではいけません |
| ターンの終了を知らせる | すべてのクライアントが`cost`フレームを待ちます |
| 5秒以内にターンを止める | それを過ぎるとOctomindがプログラムを終了します |
| 新しいプロセスで、idを指定して会話を続ける | 待機中のプログラムは終了され、サーバーは再起動します |
| サインインの欠如と使い切ったアカウントを、他のエラーと区別して知らせる | クライアントはそれぞれに異なる対処を示します |
| 120秒以内に最初のメッセージを受け付けられる | それを過ぎるとターンが失敗します |
| stdinが閉じたら終了する | 3秒の猶予の後、プロセスが終了されます |

どれかを欠くプログラムでも、オプションや小さなアダプターで補えれば動かせます。PiはACPでツールと指示を受け取れないので、`acp/pi.rs`は、それらを追加するランチャースクリプト経由でPiを起動します。

## ACP対応プログラムの手順

### 1. 方言を書く

`Dialect`を実装する型を持つ`src/engine/acp/<id>.rs`を作成し、`src/engine/acp/mod.rs`の先頭でモジュールを宣言します。`opencode.rs`が最も短く、出発点に向いています。次の4つのメソッドにはデフォルトがありません。

| メソッド | 返すもの |
|--------|----------------|
| `prepare` | コマンドに引数、環境、ファイルを追加する。実行中にファイルが必要な場合は`TempPath`を返す。ファイルはプログラムの終了時に削除される。`src/engine/mod.rs`の`instructions_file`は指示をファイルに書き出す |
| `effort_option` | 推論の深さに関するプログラムの設定のid |
| `describe` | 手順の名前、MCPサーバー、引数。自分たちのツールではサーバーとして`octo`(`SERVER_NAME`)を返し、クライアントには実際のサーバーが見えるようにする |
| `failure_kind` | プログラムが報告するエラーに対して`SignIn`、`Limit`、`SessionLost`、または`None` |

クライアントは、知っている名前には独自の表示名を使うことがあります。そのためCodexとAntigravityは、該当するものを`shell`、`view`、`edit`、`agent`として報告します。Claude Code、OpenCode、Piは独自のツール名のままです。

それ以外は、記録でデフォルトが誤っていると分かった場合だけ上書きします。

| メソッド | 上書きするのはプログラムが次の場合 |
|--------|------------------------------|
| `takes_system_prompt` | 会話を開くリクエストで指示を受け付ける |
| `session_meta` | そのリクエストの`_meta`に独自の内容を求める |
| `sign_in` | 環境のキーを使うよう指示する必要がある |
| `startup_text` | 最初の回答の前に、自分自身についての文章を表示する |
| `can_resume` | `session/load`はあるが`session/resume`がない |
| `full_access_mode` | セッションのモードで完全なアクセス権を得る |
| `output_meta`、`raw_output` | 手順の出力を内容以外の場所に置く |
| `exit_code` | 失敗したコマンドを完了として報告する |
| `was_stopped` | 停止したコマンドを完了として報告する |
| `failure_in_text` | エラーを回答の一部として報告する |
| `output_includes_thought` | 思考を出力トークンに数える |
| `turn_running` | 自分で始めたターンの開始と終了を知らせる |
| `own_turn_silence` | そのようなターンを知らせずに始める |
| `outlives_turn` | 手順が続いている間にターンを終える |
| `unnamed_text_is_remark` | アダプターのコメントをメッセージidのないテキストとして送る |

上書きする箇所には、理由をコメントで書いてください。プログラムの次のバージョンで不要になるかもしれません。

### 2. 行を追加する

`src/engine/mod.rs`の`ENGINES`にエンジンを追加します。

```rust
Engine {
	id: "opencode",
	name: "OpenCode",
	programs: &["opencode"],
	driver: Driver::Acp(&acp::opencode::OpenCode),
},
```

`id`は通信とセッションの記録に使われるので、後から変えられません。`name`はエラーで利用者が読む名前です。`programs`の最初の項目が起動されます。エンジンがインストール済みとみなされるには、すべてが`PATH`にある必要があります。capability `engine_<id>_v1`、`session`での確認、エラーは、この行から決まります。

### 3. 会話を記録する

テストはプログラムとの会話を再生します。プログラム自体から記録してください。アダプターが送る内容は、ドキュメントと違うことがよくあります。

次を`record.mjs`として保存します。プログラムを実行し、両方向のすべての行を書き出します。

```js
// record.mjs: node record.mjs <transcript> <program> [arguments]
import { spawn } from 'node:child_process';
import { createWriteStream } from 'node:fs';
import { createInterface } from 'node:readline';

const [file, program, ...args] = process.argv.slice(2);
const transcript = createWriteStream(file, { flags: 'a' });
const child = spawn(program, args, { stdio: ['pipe', 'pipe', 'inherit'] });

function pass(from, to, direction) {
  const lines = createInterface({ input: from });
  lines.on('line', (line) => {
    transcript.write(`${direction} ${line}\n`);
    to.write(`${line}\n`);
  });
  lines.on('close', () => to.end());
}
pass(process.stdin, child.stdin, '>');
pass(child.stdout, process.stdout, '<');
child.on('exit', (code) => { process.exitCode = code ?? 1; });
```

専用のフォルダーにプログラムと同じ名前のスクリプト(例：`/tmp/record/codex-acp`)を置き、実行可能にします。

```sh
#!/bin/sh
exec node /tmp/record.mjs /tmp/codex-shell.jsonl /usr/local/bin/codex-acp "$@"
```

そのフォルダーを`PATH`の先頭にしてサーバーを起動し、[統合ガイドのクライアント](../integration/06-outside-engines.ja.md#a-complete-client)でメッセージを送ります。

```bash
PATH="/tmp/record:$PATH" octomind server
```

結果では、`>`がOctomindの送った行、`<`が返ってきた行です。

```text
> {"jsonrpc":"2.0","id":"…","method":"session/prompt","params":{"sessionId":"…","prompt":[{"type":"text","text":"steps"}]}}
< {"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"…","update":{"sessionUpdate":"tool_call",…}}}
```

記録を`tests/fixtures/engines/`に追加する前に、1行ずつ読んでください。キー、トークン、アカウント名、自分のマシンのパスを取り除き、モデル一覧などの長いリストは短くします。テストに必要な行は、内容と順序を変えずに残します。

`src/engine/acp/mod_tests.rs`の共通テストは、すべてのプログラムに次のファイルを期待します。

| ファイル | 依頼した内容 |
|------|----------------|
| `<id>-shell.jsonl` | `echo out-line; echo err-line >&2; pwd`を実行する |
| `<id>-fail.jsonl` | `boom`を書き出してコード3で終了するコマンドを実行する |
| `<id>-edit.jsonl` | `one`、`two`、`three`の行を持つ`notes.txt`を書き、読み、1行を変更する |
| `<id>-mcp.jsonl` | `spike`という名前のMCPサーバーのツール`spike_echo`を`{"text":"hello mcp"}`で呼び出す |
| `<id>-quota.jsonl` | 使い切ったアカウントで、任意のメッセージ |

プログラムがほかにできることも記録してください。質問、止めたターン、拒否されたキー、思考、ターンの後も続くコマンドなどです。拒否されたキーや空のアカウントを意図的に再現するには、提供元のAPIのように応答する小さなローカルサーバーにプログラムを向けます。

### 4. テストを追加する

- `src/engine/acp/mod_tests.rs`の`PROGRAMS`にプログラムを追加します。上の5つの記録がそのプログラムでも実行されます。
- 上書きした各メソッドについて、その必要性を示した記録を使うテストを追加します。
- `src/engine/mod_tests.rs`のidの一覧を更新します。

```bash
cargo test engine
```

`src/websocket/engine_session_tests.rs`のセッション自体のテストは、`claude`と`codex-acp`の代役を務めるスクリプト`tests/fixtures/engine_stub.py`を使います。新しいACPプログラムにはそこへの追加は不要です。

### 5. プログラムを試す

自分でビルドしたサーバーを、実際のプログラムとクライアントで動かします。メッセージを送り、ファイルを変更させ、コマンドの途中で止め、サーバーを再起動して同じセッションにもう一度メッセージを送り、MCPサーバーのツールを呼び出し、サインインなしでも一度起動してください。記録では、タイミングも再起動の挙動も分かりません。

## 専用のドライバー

ACPが使えないか、使うことが許されない場合は、そのプログラム専用のドライバーが必要です。今のところ該当するのはClaude Codeだけです。そのACPアダプターはAnthropicのAgent SDKの上に作られており、Anthropicは、他の製品が承認なしに[そのSDK](https://code.claude.com/docs/en/agent-sdk/overview)経由でClaudeのプランでのサインインを提供することを認めていません。そのためOctomindは、Claude Codeをストリーミングモードで直接実行します。

このようなドライバーは、`claude.rs`と並ぶモジュールで、2つの関数、`Driver`の列挙値、`Engine::run`のそれぞれの分岐を持ちます。

- `prepare`は、コマンドに引数、環境、ファイルを追加します。
- `converse`は、リクエストとプログラムの出力を、どちらかが終わるまで読み、イベントを送ります。

イベントはACPと同じです。ドライバーは次のことも行う必要があります。

- プログラムの準備ができない場合は`START_TIMEOUT`で失敗する。
- 各`Request::SetModel`と`Request::SetEffort`に一度ずつ応答する。
- 誰も依頼していないターンのイベントより前に、`Event::TurnStarted`を報告する。
- プログラムが出力を閉じたら、`Ended::Silent`を返す。セッションは、エラー出力の最後の行を表示します。

他のクライアントでも使えるなら、代わりにACPへのアダプターを書いてください。

## チェックリスト

- [ ] プログラム名が出てくるコードは、方言かドライバーだけです。
- [ ] 会話を続けるときも含め、毎回の起動で完全なアクセス権を設定しています。
- [ ] 利用者自身の設定には何も書き込まず、ツールサーバーのトークンをコマンドの引数に入れていません。引数はマシンのすべてのユーザーが読めます。
- [ ] サインインの欠如、使い切ったアカウント、失われた会話は、それぞれ専用のコードを返します。
- [ ] 失敗したコマンドは、終了コード付きの失敗した手順になります。
- [ ] 停止は5秒以内にターンを終え、次のメッセージも動作します。
- [ ] 私たちのツールの呼び出しは数分かかることがあります。プログラムに上限があれば引き上げます。
- [ ] ターン後のプログラムのメモリを測定しています。640 MiBを超える場合は、`src/websocket/engine_session.rs`の`ENGINE_MEMORY_KIB`を引き上げます。
- [ ] 5つの記録とテストが入っており、非公開データは含まれていません。
- [ ] [WebSocketサーバー](../integration/01-websocket-server.ja.md#outside-engines)と[外部エンジン](../integration/06-outside-engines.ja.md)の表にプログラムがあります。

## 関連項目

- [アーキテクチャ](02-architecture.ja.md)：ソースツリー内でエンジンがある場所。
- [ソースからのビルド](01-building-from-source.ja.md)：ビルド、テスト、チェック。
- [WebSocketサーバー](../integration/01-websocket-server.ja.md)：変換器が生成するフレーム。
- [Agent Client Protocol](https://agentclientprotocol.com)：プロトコル自体のサイト。
