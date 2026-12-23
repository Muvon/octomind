# エディター連携：ACP経由のNeovim、Zed、JetBrains

このガイドでは、Neovim、Zed、JetBrainsなどのACP対応のエディターやクライアントを、コーディングエージェントとしてOctomindに接続します。起動コマンド、セッションの準備、MCPの注入、対応するプロンプトの内容、トラブルシューティングを扱います。

## 始める

| エディター | ACPエージェントの起動方法 | 節 |
|--------|----------------------------|---------|
| Neovim | プラグインで設定した子プロセス | [Neovim](#neovim) |
| Zed | ネイティブの外部ACPエージェント | [Zed](#zed) |
| JetBrains IDE | AI Assistantの外部ACPエージェント | [JetBrains IDEs](#jetbrains-ides) |

OctomindはJSON-RPCを使うstdio上のACPエージェントとして動きます：

```bash
octomind acp assistant
```

クライアントに実行ファイル`octomind`と引数`acp`、`assistant`を設定します。エディターはこれを子プロセスとして起動し、stdio上のJSON-RPCで通信します。通常のACPのトレースはデータディレクトリの`logs/`サブディレクトリのファイルに出ます。stdoutはJSON-RPC専用にしてください。ACPのログが初期化される前の失敗は、プロセスの終了状態とstderrを確認します。

位置引数のrole/tagは任意です。省略すると、エージェントは設定の既定ロール(同梱の既定は`assistant`)を使います。`TAG`には次を指定できます：

- 設定の**ローカルロール名**
- タグで指定する**tapエージェント**：namespaceの基本エージェントなら`<namespace>`(例：`developer`)、非公開tapのバリアントなら`<namespace>:<variant>`(例：`acme:reviewer`)。

tapエージェントと同名のローカルロールは優先されます。`<namespace>:default`は基本エージェント`<namespace>`です。

tapのロールは次のように起動します：

```bash
octomind acp developer
```

タグを省くと、設定の`default`(`assistant`)を使います。tapエージェント名は、インストール済みや取得したマニフェストから解決する必要があります。組み込みの既定tapは`muvon/tap`です。

各ACPセッションはバックグラウンドのinboxモニターも起動します。ユーザーのプロンプトを待たずに、内部で待機列に入ったスケジュール、モニター、tap実行、切り離したジョブ、スキル、ガードレールのフィードバック、バックグラウンドのエージェントの結果を処理し、これらはエディターにユーザー側のメッセージのチャンクとして届きます。ACPは、`octomind run`が持つ`octomind send`やwebhookのリスナーは起動しません。

## 起動コマンドを設定する

| フラグ | 説明 |
|------|-------------|
| `TAG` | エージェント名(例：`developer`)かローカルロール名。省略すると設定の既定。 |
| `--readonly` | MCPの`readOnlyHint`注釈がtrueのツールだけを提供して実行する。hintのないツールは変更可能と扱うため、セッションにシェルはなく委任もできない。モードはセッションで固定され、再開時に復元される。モデルが呼べるツールを制限するもので、自分で設定したスクリプト(スキルの`validate`スクリプト、ガードレールのスクリプト、フック)は引き続き実行される。 |
| `--name`、`-n` | 次の`new_session`リクエストの希望セッション名 |
| `--resume`、`-r` | 次の`new_session`で名前を指定してセッションを再開 |
| `--resume-recent` | 現在の作業ディレクトリの直近のセッションを再開 |
| `--model`、`-m` | このエージェントが開始するセッションのモデル名を上書き(実行時 > ロール > tap > メインの`[model]`) |
| `--sandbox` | 起動時の作業ディレクトリでプラットフォームのサンドボックスを適用。設定リファレンスを参照 |

名前付きセッションや再開先は、対応するフラグをエディターの引数一覧に渡します：

```bash
octomind acp assistant --name editor-review
octomind acp --resume editor-review
octomind acp --resume-recent
```

モデルを上書きする、またはサンドボックスを指定するには：

```bash
octomind acp assistant --model octohub:auto --sandbox
```

`--name`、`--resume`、`--resume-recent`は最初の`session/new`リクエストで使われます。モデルのオプションは、ACPプロセスの寿命の間に作成や読み込みされるセッションに適用します。プロジェクトのディレクトリでプロセスを起動してください。`session/new`もセッションの作業ディレクトリを渡します。

エディターのプラグイン設定の形式は、このリポジトリには実装されていません。クライアントの外部エージェントの設定で、上の実行ファイルと引数一覧を使ってください。下のプロトコルの例が、接続のOctomind側を定義します。

## Neovim

> 下のエディター側の例は説明用です。プラグインの設定の形は変わるため、各プラグインの現在のドキュメントで確認してください。

### CodeCompanion.nvim

CodeCompanionは組み込みの`octomind`アダプターを持たないため、Octomindを独自のACPアダプターとして設定します。インストールしているCodeCompanionのバージョンに合わせてください。

```lua
require("codecompanion").setup({
  adapters = {
    octomind = function()
      return require("codecompanion.adapters").extend("octomind", {
        command = "octomind",
        args = { "acp", "assistant" },
      })
    end,
  },
  strategies = {
    chat = { adapter = "octomind" },
    inline = { adapter = "octomind" },
  },
})
```

別のtapエージェントを選ぶには、`assistant`を`developer`などの名前に置き換えます。`{ "acp" }`は設定の既定`assistant`を使います。

### avante.nvim

```lua
require("avante").setup({
  provider = "octomind",
  vendors = {
    octomind = {
      command = "octomind",
      args = { "acp", "assistant" },
    },
  },
})
```

## Zed

ZedはネイティブでACPに対応し、外部ACPエージェントは`agent_servers`で設定します。独自エージェントの項目は`"type": "custom"`と`command`、`args`、`env`を持ちます。Zedの`settings.json`に追加します：

```json
{
  "agent_servers": {
    "Octomind": {
      "type": "custom",
      "command": "octomind",
      "args": ["acp", "assistant"],
      "env": {}
    }
  }
}
```

`assistant`を`developer`などの別のエージェント名に置き換えるか、2番目の引数を外して設定の既定を使います。正式なスキーマはZedの外部エージェントの設定ドキュメントを参照してください。

## JetBrains IDEs

AI Assistantプラグインで対応します。外部ACPエージェントを設定します：

1. **Settings > Tools > AI Assistant**を開く
2. 外部エージェントを追加する
3. コマンドに`octomind acp assistant`を設定する(`assistant`は`developer`などの別のエージェント名に置き換えるか、設定の既定を使うなら省く)

正式なスキーマはJetBrains AI Assistantの外部エージェントのドキュメントを参照してください。

## セッションの作成と再開

ACPクライアントは接続を初期化してからセッションを作成します。次のJSON-RPCリクエストは別々の行で送り、次を送る前に各応答を待ちます。`/absolute/project`は実際のプロジェクトのパスに置き換えてください：

```jsonl
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{}}}
{"jsonrpc":"2.0","id":2,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[]}}
```

以後のリクエストには返された`sessionId`を使います。下の`session-id-from-new`はその返り値を意味します：

```json
{"jsonrpc":"2.0","id":3,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Explain the project structure."}]}}
```

エージェントは`loadSession`への対応を通知します。クライアントは保存したIDを直接復元できます：

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"session-id-from-new","cwd":"/absolute/project","mcpServers":[]}}
```

## MCPサーバーの注入

エディターは、ACPの`session/new`と`session/load`リクエストで、Octomindのセッションに追加のMCPサーバーを注入できます。動作は次のとおりです：

- **セッション単位の範囲**：注入されたサーバーはセッションごとの設定のスナップショットにマージされ、そのセッションのロールの`server_refs`にだけ追加されます。基本設定は変更されません。
- **対応するトランスポート**：`stdio`と`HTTP`だけです。エージェントは初期化でHTTP MCP対応(`mcp_capabilities.http = true`)を通知するため、クライアントはHTTPサーバーを提供します。
- **未対応のトランスポート**：`SSE`と未知のトランスポートは読み飛ばします(ログに記録し、接続しない)。
- **タイムアウト**：注入されたサーバーは操作ごとに30秒です。ツールの進捗で無通信の期限はリセットされ、その値の20倍が絶対の上限です。
- **認証情報**：現在の変換はstdioのcommandと引数、HTTPの名前とURLをコピーしますが、ACPのstdioの`env`項目とHTTPの`headers`は無視します。認証情報はOctomindの設定か親プロセスの環境に設定してください。
- **名前の衝突**：既存の設定のサーバーが優先されます。注入は同名のサーバーを置き換えません。ロールのツールフィルターは引き続き適用されるため、サーバー参照の追加だけではツールが見える保証はありません。

ポート3000ですでに待ち受けているローカルのHTTPサーバーの例：

```json
{"jsonrpc":"2.0","id":5,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[{"type":"http","name":"local_api","url":"http://localhost:3000/mcp","headers":[]}]}}
```

結果のツールは`/mcp full`で確認します。認証つきのTOMLサーバーの例は[MCPツール](07-mcp-tools.ja.md)を参照してください。

## ファイル、画像、動画を添付する

ACPは、テキストブロック、埋め込みテキストリソース(@で参照したファイル)、ローカルファイルリンク、インラインのbase64画像、MIMEタイプが`video/`で始まる埋め込みblobリソースを受け付けます。プロンプト内の画像と動画はすべて添付します。音声と他のblobリソースは未対応です。

埋め込みテキストは、URIを見出しにしたフェンス付きブロックとして、周囲のプロンプト文章との順序を保って含まれます：

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/src/main.rs","text":"fn main() {}"}}
```

リソースリンクは、解決したパスがセッションの作業ディレクトリ内の場合にだけUTF-8テキストとして読みます：

```json
{"type":"resource_link","name":"main.rs","uri":"file:///absolute/project/src/main.rs"}
```

そのディレクトリ外のリンク(シンボリックリンクでの脱出を含む)、リモートリンク、存在しないファイル、ディレクトリ、不正なUTF-8は、プロンプトに短い注記を残します。Octomindはリモートのリソースリンクを取得しません。埋め込みとリンクのテキストは、ツール結果と同じプロンプトごとのトークン上限`mcp_response_tokens_threshold`(既定`20000`)を共有します。超えた分は通知を付けて切り捨てます。

具体的な画像の例として、このJSON-RPCのプロンプトは1ピクセルのPNGを添付します：

```json
{"jsonrpc":"2.0","id":6,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Describe this image."},{"type":"image","mimeType":"image/png","data":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4//8/AAX+Av4N70a4AAAAAElFTkSuQmCC"}]}}
```

動画は、ファイルのbase64バイトを持つリソースブロックを作ります：

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/clip.mp4","mimeType":"video/mp4","blob":"BASE64_VIDEO_BYTES"}}
```

`BASE64_VIDEO_BYTES`をエンコードした動画データに置き換え、テキストとともに`session/prompt.params.prompt`にブロックを置きます。URIはリソースの名前で、処理側は`blob`を使います。選んだモデルが送るメディアに対応している必要があります。

## 使えるスラッシュコマンド

ACPエージェントは現在、セッション中に**26個のコマンド名**を通知します。名前は**先頭の`/`なし**で送られ、表示時にクライアントが付けます：

`help`、`role`、`model`、`done`、`info`、`clear`、`copy`、`context`、`list`、`session`、`run`、`workflow`、`mcp`、`plan`、`prompt`、`image`、`video`、`loglevel`、`report`、`skill`、`effort`、`schedule`、`agents`、`usage`、`login`、`exit`

補足：

- メニューは登録済みのコマンドの一部を省き、未対応の名前を2つ含みます。`/share`、`/analyze`、`/rename`、`/reply`、`/status`などはACPでは通知しません。`/reply`は入力すれば動きますが、エディターの入力欄を埋めるのではなく引用をJSONテキストで返します。
- `/done`はACPで特別に扱います。会話を圧縮して結果を報告します。後ろに指示を付ける(`/done <instructions>`)と、まず圧縮して圧縮の状態を送り、次に指示を通常のプロンプトとして処理します。
- 通知する名前のうち2つは共通のスラッシュコマンドの振り分けに接続されていません。`session`と`agents`です。呼ぶとACPは未対応と報告します。クライアントのセッション管理にはACPの`session/new`/`session/load`を、動作の確認には`/status agents`を使ってください。
- `/workflow`は名前でtapのワークフローを実行します。引数なしの`/workflow`は一覧し、`/workflow <name>`は実行せずに定義を表示し、`/workflow <name> <input>`は実行して終了時に出力と費用を返します。ディスク上のワークフローファイルは引き続き`octomind workflow` CLIで実行します。
- `/effort`は`low`、`medium`、`high`、`xhigh`、`max`を受け付けます(通知する入力ヒントは最初の3つだけ)。
- 任意のスラッシュ入力に対応するエディターは、メニューにない登録済みコマンドも送れます。未知のスラッシュコマンドは、モデルに届かず未対応の応答を受け取ります。

任意のスラッシュ入力を受け付けるクライアントの場合：

```text
/info
/mcp full
/status agents
/effort high
/done Review the next requirement.
```

通知する`/done`の説明はauto-commitに触れていますが、処理は会話を圧縮する(セッションから学ぶプラグインがあれば教訓の抽出も始める)もので、変更はコミットしません。後ろに指示を付けた`/done`はプロンプト経路だけの特別な動作です。

### プログラムからのコマンド実行

スラッシュコマンドのメニュー以外にも、クライアントはACP拡張の通信メソッド`_octomind/command`でプログラムからコマンドを呼び出せます。リクエストは`{ session_id, command, args }`を持ち、応答は構造化JSON出力の`{ success, output, error }`を返します。`command`の値は先頭のスラッシュを含める必要があります：

```json
{"jsonrpc":"2.0","id":7,"method":"_octomind/command","params":{"session_id":"session-id-from-new","command":"/mcp","args":["list"]}}
```

外側の`success`だけでなく`output.command_type`とコマンド固有のデータも確認してください。処理されたコマンドが構造化出力内でエラーを返すことがあります。拡張メソッドは、プロンプト経路の`/done <instructions>`の後続動作を適用しません。

## 費用と使用量の報告

セッションの実行中、エージェントはセッション通知に`_meta["octomind.usage"]`ペイロードを持つ`SessionInfoUpdate`通知を出します。`session_tokens`、`session_cost`、`input_tokens`、`output_tokens`、`cache_read_tokens`、`cache_write_tokens`、`reasoning_tokens`を含みます。`_meta`を通すクライアントは、費用とトークン使用量を随時表示できます。使用量ブロックは次の形です(値は説明用)：

```json
{"octomind.usage":{"session_tokens":1200,"session_cost":0.01,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":0,"cache_write_tokens":0,"reasoning_tokens":0}}
```

## ロールのツール選択

選んだロールが、要求するMCPサーバーとツールフィルターを制御します。これは設定であり、単独のセキュリティの境界ではありません。ローカルロールは`[[roles]]`と正確な`name`の値で定義します。設定は[ロール](06-roles.ja.md)、プロセスの制限は[設定リファレンス](../reference/03-config-reference.ja.md#root-level-settings)を参照してください。

## トラブルシューティング

**エージェントが見つからない：** エディターが実行ファイルを見つけられ、要求したロールが解決できることを確認します。CLIが使えるかを確認します：

```bash
command -v octomind
octomind acp --help
```

**応答がない、または固まる：**

- 同梱の`octohub:auto`プロファイルでは`octomind login`を実行します。直接のプロバイダーのモデルでは、その認証情報の変数がエディターのプロセスに届くようにします
- エディターがシェルの環境変数を引き継ぐ必要がある場合があります
- 実行時のエラーは`~/.local/share/octomind/logs/acp-debug.log`を確認します

**ツールが使えない：**

- ロールの`server_refs`と`allowed_tools`が正しいことを確認します
- 構造化されたエラーの詳細は`~/.local/share/octomind/logs/acp-errors.jsonl`を確認します

**エージェントがまったく起動しない：**

- ACPのトレースとエラー出力の初期化失敗は`acp-init-errors.log`を使います。それより前の設定やロールの失敗はstderrに出ることがあるので、クライアントで子プロセスの終了状態とstderrを取得してください。

上のパスはmacOS/Linuxの既定です。Windowsは`%LOCALAPPDATA%/octomind/logs/`を使います。`OCTOMIND_DATA_DIR`はデータツリー全体を移します。既定の場所を使うシェルでは：

```bash
octomind login
tail -n 50 "$HOME/.local/share/octomind/logs/acp-debug.log"
tail -n 20 "$HOME/.local/share/octomind/logs/acp-errors.jsonl"
```

**バックグラウンドの結果を処理している間、リクエストが待つのはなぜですか。** プロンプト、拡張コマンド、inboxの作業はセッションごとの排他ロックを共有し、1つのセッションでは直列に実行します。

## ソースの参照先

- [起動フラグ](../../src/commands/acp.rs)
- [セッション、プロンプトの内容、メニュー、MCPの注入](../../src/acp/agent.rs)
- [コマンド拡張](../../src/acp/commands.rs)
- [ログの初期化](../../src/acp/mod.rs)
- [データのパス](../../src/directories.rs)

## 関連項目

- [ACPプロトコル](../integration/02-acp-protocol.ja.md) — 完全なハンドシェイク、機能、セッションのライフサイクル
- [WebSocketサーバー](../integration/01-websocket-server.ja.md) — もう1つの連携の通信方式
- [CLIリファレンス](../reference/01-cli-reference.ja.md) — `octomind`のコマンドとフラグの完全なリファレンス
- [セッションコマンド](../reference/02-session-commands.ja.md) — すべての対話セッションのコマンド
