# 外部エンジン：Claude CodeやCodexなどを1つのクライアントで使う

クライアントを1つ書けば、アプリやボットがClaude CodeやCodexからOctomind自身まで、6つのコーディングプログラムと同じJSONメッセージで会話できます。`octomind server`は、セッションをOctomindか、Claude Code、Codex、Antigravity、OpenCode、Piのいずれかで動かし、クライアントは違いを知る必要がありません。

**エンジン**とは、セッションで考えて作業をするプログラムです。**外部エンジン**とは、Octomind以外の5つを指します。このページはクライアントを作る人向けです。メッセージそのものは[WebSocketサーバー](01-websocket-server.ja.md#outside-engines)にあります。別のプログラムを追加するには、[エンジンの追加](../dev/06-adding-an-engine.ja.md)を読んでください。

## クライアントが受け取れるもの

```mermaid
flowchart LR
    client["Your app or bot"] <-->|"JSON messages<br/>over WebSocket"| server["octomind server"]
    server --> own["Octomind's own engine"]
    server <--> claude["Claude Code"]
    server <--> codex["Codex"]
    server <--> antigravity["Antigravity"]
    server <--> opencode["OpenCode"]
    server <--> pi["Pi"]
```

どのエンジンでも、クライアントは次のことができます。

- メッセージを送り、書かれていく回答(`assistant`)、プログラムの思考(`thinking`)、各コマンド、ファイル変更、ツール呼び出しとその結果(`tool_use`、`tool_result`)を読む。
- ターンを止める(`cancel`)。**ターン**とは、メッセージから、それを締めくくる`cost`フレームまでのすべてです。
- プログラムからの質問を利用者に見せ、回答を送り返す(`elicitation`、`elicitation_response`)。
- メッセージに画像を添付する(`attachments`)。
- 同じ`session_id`を使って、サーバーの再起動後でも後から会話を続ける。
- モデルと推論の深さを読み取る、または変える(`model`か`effort`を指定した`command`)。
- 自分のツールをプログラムに渡す([自分のツールと指示](#your-own-tools-and-instructions)を参照)。

プログラムは提供元のもので、手を加えていません。自分のモデル、自分のツール、自分のファイルを使います。Octomindはプログラムを起動し、メッセージを受け渡し、プログラムの出力を変換します。

## インストール

`octomind server`を動かすマシンに、同じユーザー向けに使いたいプログラムをインストールします。サーバーは`PATH`からプログラムを見つけ、接続のたびに探し直すので、新しくインストールしたプログラムに再起動は要りません。

| エンジン | インストール | テストの記録に使ったバージョン |
|--------|---------|--------------------------------------|
| `claude` | `npm install -g @anthropic-ai/claude-code` | 2.1.358 |
| `codex` | `npm install -g @agentclientprotocol/codex-acp` | 2.18.0 |
| `antigravity` | [Antigravity CLI](https://antigravity.google/docs/cli/acp)(`agy`として) | 1.6.4 |
| `opencode` | `npm install -g opencode-ai` | 1.19.6 |
| `pi` | `npm install -g @earendil-works/pi-coding-agent pi-acp` | 1.11.0(`pi-acp`は0.0.36) |

`codex-acp`と`pi-acp`はアダプターです。CodexとPiに、別のプログラムが話せるプロトコルを持たせる小さなプログラムです。`codex-acp`にはCodex本体が同梱されています。サインインに`codex`コマンドを使いたい場合は、`@openai/codex`もインストールしてください。PiはWindowsではエンジンとして動きません。

## サインインと支払い

プログラムを使う人が、プランかAPIキーで提供元に支払います。Octomindはその請求に何も上乗せせず、金額を知ることもできません。`session_cost`は常に`0`です。

そのマシンの端末で、サーバーを動かすユーザーとして一度サインインします。以後、サーバーのすべてのセッションがこのサインインを使います。または、`octomind server`の環境にキーを設定してサーバーを再起動します。

| エンジン | 端末でのサインイン | 環境に設定するキー |
|--------|-----------------------|------------------------|
| `claude` | `claude auth login` | `ANTHROPIC_API_KEY` |
| `codex` | `codex login` | `CODEX_API_KEY`か`OPENAI_API_KEY` |
| `antigravity` | `agy login --no-browser` | `GEMINI_API_KEY` |
| `opencode` | `opencode auth login` | 使うモデルプロバイダーの変数 |
| `pi` | `pi auth login <provider>` | 使うモデルプロバイダーの変数 |

Codexのキーは起動のたびに渡され、Codexはそれをログインファイルに保存します。変数がなくなると、OctomindはCodexをサインアウトさせますが、利用者自身が行ったサインインはそのまま残します。

提供元には、そのプログラムを使って作る製品についての規約があります。公開する前に読んでください。2026年12月25日時点の内容は次のとおりです。

- Anthropicは、エンドユーザーが各自のキーかプランでサインインすること、そしてClaudeの利用料を利用者の代わりに支払ったり再販したりしないことを求めています([Claude Codeの法的事項のページ](https://code.claude.com/docs/en/legal-and-compliance))。
- OpenAIは、`codex-acp`が動かすCodex app serverを通じたサインインは、商用サービスやホスティングされたサービスでは許可されたことがないと述べています([Codex app server](https://learn.chatgpt.com/docs/app-server))。
- Googleは、改変していないAntigravityをサポートされたインターフェース経由で動かすことを許可し、1人のアクセス権を複数の利用者で共有することを禁じています([Antigravityの利用規約](https://antigravity.google/terms))。

## 完全なクライアント

このクライアントに必要なのはNode.js 22以降だけで、パッケージは要りません。インストール済みのエンジンを一覧し、指定したエンジンでセッションを開き、メッセージを送り、本文と手順を表示し、プログラムの質問をあなたに尋ね、Ctrl+Cでターンを止めます。

`engine-client.mjs`という名前で保存します。

```js
// engine-client.mjs: talk to any coding program that octomind server can run.
import { createInterface } from 'node:readline/promises';

const server = process.env.OCTOMIND_URL ?? 'ws://127.0.0.1:8080';
const [engine, content] = process.argv.slice(2);

// An observer connection learns what is installed without creating a session.
const installed = await new Promise((resolve, reject) => {
  const ws = new WebSocket(server);
  ws.onerror = () => reject(new Error(`no octomind server at ${server}`));
  ws.onopen = () => ws.send(JSON.stringify({ type: 'observe' }));
  ws.onmessage = ({ data }) => {
    const { type, capabilities } = JSON.parse(data);
    if (type !== 'observing') return;
    ws.close();
    resolve(capabilities.flatMap((name) => name.match(/^engine_(.+)_v1$/)?.[1] ?? []));
  };
});
if (!content || !installed.includes(engine)) {
  console.log('usage: node engine-client.mjs <engine> "<message>"\ninstalled:', installed.join(', ') || 'none');
  process.exit(1);
}

const session_id = `example-${engine}`; // the same id continues the same conversation
const terminal = createInterface({ input: process.stdin, output: process.stdout });
const ws = new WebSocket(server);
const send = (frame) => ws.send(JSON.stringify({ session_id, ...frame }));
let running = false; // a turn is open
let answered = false; // our message has its answer
let questions = 0; // forms the person has not filled in yet
let exitCode = 0;
const leaveWhenDone = () => { if (answered && !running && !questions) process.exit(exitCode); };
const stop = () => (running ? send({ type: 'cancel' }) : process.exit(exitCode));
terminal.on('SIGINT', stop); // Ctrl+C while the terminal reads a line
process.on('SIGINT', stop);

async function ask({ id, params }) {
  questions += 1;
  console.log(`\n? ${params.message}`);
  const given = {};
  for (const [name, field] of Object.entries(params.requestedSchema?.properties ?? {})) {
    const choices = field.oneOf ?? field.items?.anyOf ?? [];
    choices.forEach((choice, index) => console.log(`  ${index + 1}. ${choice.title}`));
    const line = await terminal.question(`${field.title ?? name}: `);
    const pick = (text) => choices[text - 1]?.const ?? text.trim();
    if (line) given[name] = field.type === 'array' ? line.split(',').map(pick) : pick(line);
  }
  const accepted = Object.keys(given).length > 0;
  send({ type: 'elicitation_response', id, result: accepted ? { action: 'accept', content: given } : { action: 'decline' } });
  questions -= 1;
  // An answer given after the turn starts another one, whose cost frame ends the program.
  if (!accepted) leaveWhenDone();
}

ws.onopen = () => send({ type: 'session', engine, cwd: process.cwd(), capabilities: ['elicitation_v1'] });
ws.onclose = () => process.exit(1);
ws.onmessage = ({ data }) => {
  const frame = JSON.parse(data);
  if (frame.type === 'ack' && frame.stream) { // only a session that is open has a stream
    running = true;
    send({ type: 'message', request_id: 'turn-1', content });
  }
  if (frame.type === 'injected') running = true; // the program goes on by itself
  if (frame.type === 'assistant') process.stdout.write(frame.content);
  if (frame.type === 'tool_use') console.log(`\n> ${frame.tool} ${JSON.stringify(frame.params)}`);
  if (frame.type === 'tool_result') console.log(`  ${frame.success ? 'done' : 'failed'}: ${frame.content}`);
  if (frame.type === 'elicitation') ask(frame);
  if (frame.type === 'error') {
    exitCode = 1;
    console.error(`\n${frame.code ?? 'error'}: ${frame.message}`);
    // A refused request has no place in the stream, and no cost frame follows it.
    if (!frame.stream_seq && frame.code !== 'elicitation_gone') process.exit(exitCode);
  }
  if (frame.type === 'cost') {
    console.log(`\n${frame.cancelled ? 'stopped' : 'turn over'}, tokens so far: ${frame.session_tokens}`);
    running = false;
    answered ||= frame.request_id === 'turn-1';
    if (frame.cancelled) process.exit(exitCode);
    leaveWhenDone();
  }
};
```

サーバーを起動してから、プログラムに作業させたいフォルダーでクライアントを起動します。

```bash
octomind server --port 8080
```

```bash
node engine-client.mjs
node engine-client.mjs claude "Which files are in this folder?"
```

最初のコマンドは、インストール済みのエンジンを表示します。

```text
usage: node engine-client.mjs <engine> "<message>"
installed: claude, codex, opencode, pi
```

手順が1つのターンは次のようになります。本文はモデルの代役を使ったテストのものです。

```text
I will run it.
> Bash {"command":"echo out-line; echo err-line >&2; pwd","description":"Run a test command"}
  done: out-line
err-line
/tmp/work
It ran.
turn over, tokens so far: 13084
```

このクライアントには、間違えやすい点が4つあります。

- **エンジンの一覧は`observe`から得ます**。`observing`フレームは、インストール済みの各エンジンについて`engine_<id>_v1`を列挙します。`session`フレームへの応答にも含まれますが、そのフレームはセッションを作成します。
- **ターンを終えるのは`cost`フレームです**。最後のテキストではありません。失敗したターンは`error`、続いて`cost`を送ります。ターンが始まる前に拒否されたリクエストだけは`cost`がありません。その`error`には`stream_seq`がありません。
- **質問はターンより長く残ることがあります**。Codexは回答を待たずに進み、ターンを終えることがあります。後から回答を送ると別のターンが始まり、`injected`フレームで開いて、`request_id`のない`cost`フレームで終わります。
- **`thinking`は置き換え、`assistant`は追記です**。外部エンジンの`thinking`フレームは、その時点の思考の末尾2 KBを毎回持っています。このクライアントは思考を表示しません。

このクライアントは、Webページを開く要求のようにフォームのない質問は断ります。接続が切れると終了もします。アプリは接続し直して`resume`を送ってください。[ストリームの位置と再開](01-websocket-server.ja.md#stream-position-and-resume)を参照してください。

サーバーにトークン(`OCTOMIND_SERVER_TOKEN`)がある場合は、接続時に渡します。この第2引数はNode.jsで使えます。ブラウザーにはありません。

```js
new WebSocket(server, { headers: { Authorization: `Bearer ${token}` } });
```

## 自分のツールと指示

`session`フレームの`role`フィールドで[ロール](../usage/06-roles.ja.md)を指定します。プログラムはロールから2つを受け取ります。プログラム自身の指示に加えられるロールの`system`テキストと、ロールのMCPサーバーのツールです。**MCP**とはModel Context Protocolのことで、モデルにツールを提供する共通の方式です。

```toml
[[mcp.servers]]
name = "tickets"
type = "stdio"
command = "node"
args = ["/srv/app/tickets-mcp.mjs"]
timeout_seconds = 900
tools = []

[[roles]]
name = "support"
system = "Look up the ticket before you change code."
welcome = ""

[roles.mcp]
server_refs = ["tickets"]
allowed_tools = ["tickets:*"]
```

呼び出しはOctomindが自分で行い、MCPサーバーの設定をプログラムに渡しません。`tool_use`では、このような呼び出しにはツール名が入り、`server`にあなたのサーバー名が入ります。プログラム自身のツールの呼び出しでは、そこにエンジンのidが入ります。Octomindの組み込みツールは外部エンジンに提供されません。

## エンジンごとの違い

| | Claude Code | Codex | Antigravity | OpenCode | Pi |
|---|---|---|---|---|---|
| `tool`の名前 | 独自の名前(`Bash`など) | `shell`、`view`、`edit`、`agent` | `shell`、`view`、`edit`、`agent`、`update_plan` | 独自の名前(`bash`など) | 独自の名前(`bash`など) |
| 利用者への質問 | ターンは待つ | ターンより長く残ることがある | ターンは待つ | テストでは一度もなし | テストでは一度もなし |
| 自分で始めるターン | バックグラウンドの作業の後 | 遅れた回答の後 | 走らせたままのサーバーが終了した後 | 報告されない | 報告されない |
| `cost`のトークン数 | あり | あり | あり | あり | テストでは常に0 |
| あなたのツール1回の呼び出しの上限時間 | 上限の設定なし | 15分 | 3分 | 15分 | 15分 |
| 短いターン1回の後のメモリ | 140～145 MB | 250～300 MB | 約270 MB | 420～620 MB | 116～132 MB |

- CodexとAntigravityは手順を独自の方法で表すので、Octomindはよくあるものに短い名前を付けます。一覧にない手順はプログラム側の名前のままです。
- Claude Codeでは、サブエージェントがまだ作業している間、`cost`に`"pending_work": true`が付きます。続けて次のターンが来ます。
- あなたのツールには、MCPサーバーの`timeout_seconds`も適用されます。Antigravityの3分を延ばせるのは、利用者の設定だけです。
- `/model`と`/effort`は、プログラムが提供する値を受け付け、それ以外は名前を示して拒否します。使える推論の深さはモデルによって異なります。
- メモリは2026年12月25日にLinuxで測定しました。

## エラー

| エラー | アプリがすること |
|-------|-------------------------|
| `engine_unavailable` | 何も作成されていません。どのプログラムがないかを伝えるか、別のエンジンを勧めます。 |
| `engine_sign_in` | そのマシンでサインインするよう利用者に頼み、その後メッセージを送り直します。次のメッセージはプログラムを新しく起動し、新しいサインインを読み込みます。キーを変えた場合はサーバーの再起動が必要です。 |
| `engine_limit` | メッセージを表示し、自動で再試行しないでください。利用者自身のアカウントの枠を使い切っています。 |
| `engine_session_lost` | 新しい`session_id`で新しいセッションを始めます。プログラムが会話を削除したため、このセッションへの以後のメッセージも同じように失敗します。 |
| `engine_failed` | プログラム自身の言葉が入ったメッセージを表示します。セッションは引き続き使えます。 |
| `elicitation_gone` | フォームを閉じます。この回答を待っている相手はもういません。 |
| `code`なしの"is busy processing another request" | 少し待って送り直します。停止に反応しなかったプログラムを終了している間、停止後の数秒間にも起こります。 |

`code`のないエラーは、添付ファイルがないなど、リクエスト自体に関するものの場合もあります。

## 制限

- **完全なアクセス権**。プログラムは、サーバーのユーザーの権限で、確認せずにコマンドを実行しファイルを変更します。`OCTOHUB_API_KEY`、`OCTOHUB_API_URL`、`OCTOMIND_SERVER_TOKEN`を除く、サーバーの環境も受け取ります。接続できる人は誰でも使えます。`OCTOMIND_SERVER_TOKEN`を設定し、1人につき1サーバーを動かしてください。マシンに他のものがある場合はコンテナー内で動かしてください。[プロセスごとに1つの主体](01-websocket-server.ja.md#single-principal-per-process)を参照してください。
- **セッションごとにエンジン1つ、フォルダー1つ**。どちらもセッションの作成時に固定されます。すべての`session`フレームで同じ`engine`を送ってください。どちらかを変えるには、新しいセッションを始めます。
- **動画は非対応**。画像はすべてのエンジンで使えます。動画付きのメッセージは拒否されます。
- **実行中のプログラム**。開いている会話ごとに専用のプログラムがあります。Octomindはそれらにマシンのメモリの半分を割り当て、1つを640 MiBとして数えるので、4 GiBのマシンでは3つ動きます。メモリ量を読み取れない環境(macOSとWindows)では上限は4つです。上限に達すると最も長く待機しているプログラムを終了し、その会話は次のメッセージで続きます。作業中のプログラムは、上限を超えていてもこの理由では終了しません。
- **起動**。120秒以内に準備できないプログラムは、ターンが`engine_failed`で失敗します。
- **長い手順**。手順の中の64 KiBを超えるテキストは、先頭と末尾を残し、省略した量の注記が付きます。
- **適用されないOctomindの機能**。圧縮、プラグイン、スキル、スケジュール、支出上限はOctomind自身のエンジンの機能です。外部エンジンは自分が持つ機能を使います。

## 関連項目

- [WebSocketサーバー](01-websocket-server.ja.md)：すべてのメッセージ、トークン、再開と観察。
- [エンジンの追加](../dev/06-adding-an-engine.ja.md)：別のプログラムを接続する方法。
- [ACPプロトコル](02-acp-protocol.ja.md)：逆方向。エディターや他のエージェントがOctomindを動かします。
- [ロール](../usage/06-roles.ja.md)と[MCPツール](../usage/07-mcp-tools.ja.md)：セッションへの指示とツール。
