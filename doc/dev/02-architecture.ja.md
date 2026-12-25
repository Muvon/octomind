# Octomind AIエージェントランタイムのアーキテクチャ

この貢献者向けガイドは、OctomindランタイムでリクエストがCLIの設定からセッション、MCPツール、プラグインへと流れる経路をたどるためのものです。コードを変更するときに保つべきランタイムの境界を示します。

## 入口とセッションの準備

`src/main.rs`はclapのサブコマンドを解析し、`Config`を読み込んでから`src/commands/`に振り分けます。引数なしの`octomind`は`run`の既定引数を使います。

| モード | コマンドハンドラー | セッションの準備 |
|------|-----------------|---------------|
| 対話またはパイプのCLI | `src/commands/run.rs` | `src/session/chat/session/main_loop.rs` |
| WebSocket | `src/commands/server.rs` | `src/websocket/server.rs` |
| ACP stdio | `src/commands/acp.rs` | `src/acp/agent.rs` |
| 外部ワークフロー | `src/commands/workflow.rs` | `src/workflow/proc.rs`が動かす子の`octomind run --format jsonl`プロセス |

どのトランスポートも、ロールと`SessionMode`を`src/session/context.rs`の`init_session_services`に`with_session_id`内で渡します。呼び出し元は、CLIの`init_session_runtime`(対話とパイプ)、ACPの`new_session`と`load_session`(`initialize`ではありません)、WebSocketのbindとディスクからの再読み込みです。セッションをキーにする状態はそこに追加し、1つのトランスポートではなく`cleanup_session`で解放してください。起動したセッションの作業も`with_session_id`に入る必要があります。

MCP elicitationは例外です。各トランスポートが、ユーザーの応答方法に応じて回答者を設定します。対話CLIはセッションを切り替えるたびに再設定します。回答者の所有、ルーティング、後片付けは[MCP elicitation](03-mcp-server-development.ja.md#elicitation)を参照してください。

CLIの`run`経路は、`octomind send`のIPCリスナーと、設定されたwebhookリスナーを所有します。ACPとWebSocketは独自のトランスポートを使い、非同期のスケジュールやジョブのイベント用にinboxモニターを起動します。

次の入口でセッションを開始するか、トランスポートを選びます(それぞれ別々に実行してください)：

```bash
octomind login
octomind run --name architecture-notes
printf '%s\n' 'Explain the session initialization contract.' | octomind run --format jsonl
octomind acp
octomind server --host 127.0.0.1 --port 8080
```

`run`の位置引数はメッセージではなくrole/tagです。パイプしたプロンプトはstdinから読みます。`--format plain`と`--format jsonl`は非対話の出力を明示的に選びます。ACPはstdioプロトコルを話すクライアントを想定します。WebSocketコマンドはターミナルのプロンプトを読まず、クライアントを待ち受けます。ワークフローの定義は[ワークフロー](../usage/09-workflows.ja.md)を参照してください。

### ホストされたACPと返信のない実行

tapの実行や`[[commands]]`のACP項目は、`src/acp/driver.rs`の`run_acp_command`を通ります。同じ環境が見える場合、その`open_peer`は`src/acp/hosted.rs`の`AcpCommand::parse`と`Agent::start`を使い、このバイナリ自身のACPコマンドを別スレッドでインメモリのパイプ経由で提供します。別の実行ファイル、サンドボックス、`--resume-recent`、異なる作業ディレクトリ、すでにホスト中のエージェントID、同名の接続済みMCPサーバーの起動設定の衝突(`runs_with_other_launch`)の場合は、同じドライバーが子プロセスを起動します。

ホストされたエージェントはプロセスを共有しますが、セッションは共有しません。セッション内のツールマップと、提供セッションのテレメトリーを使います。プロセス全体のフラグへのACPの書き込みは、ホストに持ち込まないでください。`initialize`は`on_agent_thread()`を確認し、`is_hosted()`はそのスレッド外のセッションタスクも認識します。ホスト中の診断は`acp-debug.log`に出力されます。ホストされたエージェントがリリースモードでpanicするとプロセス全体が中断し、そのMCP接続はプロセス終了まで開いたままです。

`src/session/prompt.rs`の`no_reply_section`は、ホストやtapを含むOctomindが動かすエージェントには`<delegated_run>`を、ワークフローのステップを含む他の非対話またはJSONLの実行には`<autonomy>`を注入します。対話CLI、WebSocket、通常のIDE ACPセッションにはどちらも入りません。delegatedのフラグは、`initialize`のACPクライアントID、または`is_hosted()`から決まります(`src/agent/inputs.rs`の`is_delegated`を参照)。両セクションは`NO_REPLY_RULES`を共有します。このルールはtapのプロンプト、スキル、ワークフローのステップではなくランタイムで変更し、複数モデルでテストしてください。tap側には、明示的な承認が必要な操作と、承認を求められないときの分野固有の既定だけを書きます。

## 設定とロール

`src/config/loading.rs`の`Config::load`は設定のパスを選び、必要ならそのファイルをアップグレードし、ディレクトリ内のすべてのTOMLファイルをマージします。最初に`config.toml`、次に通常の隣のファイルをアルファベット順、最後に`mcp-*.toml`を読みます。テーブルは深くマージします。テーブルの配列は連結し、`name`ごとに最後の項目全体を残します。スカラーの配列は前の配列を置き換えます。続いて逆シリアル化、ロールマップの構築、検証を行います。`OCTOMIND_CONFIG_PATH`はファイルとその隣のディレクトリを選ぶもので、単一ファイルだけの読み込みではありません。

`src/config/merge.rs`の`Config::get_merged_config_for_role`は、ロールが参照するサーバー、または完全一致の`auto_bind`で合致するサーバーを選びます。ロールの`allowed_tools`が空でなければ、明示した`server_refs`を絞り込みます。`auto_bind`で追加したサーバーには、解決処理が`"<server>:*"`をこの一覧に追加することがありますが、サーバー自身の`tools`フィルターやグローバルの`[mcp].allowed_tools`許可リストは迂回しません。グローバルのフィルターはマージをまたいで別に保ってください。フィルターでツールが1つも許可されないサーバーは外します。サーバーの`tools`一覧が空なのは「なし」ではなく「すべて」です。

対話CLIのロールには通常、`schedule`と`monitor`のオーバーレイが入ります。パイプ、ACP、WebSocketの経路は通常のロールマージのままです。作成されたロールがツールとサーバーの変更不可の権限マップを持つ場合、自動バインド、再マージ、オーバーレイでもその権限は広がりません。

たとえば、設定ディレクトリ内の隣の`roles.toml`に次のロールを追加します。同名の項目を置き換えるには完全なロール定義が必要で、名前は完全一致です。

```toml
[[roles]]
name = "architecture_reader"
system = "Explain the supplied architecture text. State what the text does not establish."
welcome = "Paste the source or question to inspect."

[roles.model]
max_tokens = 8192

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind config --validate
octomind run architecture_reader
```

### モデルの用途

Octomindは2つの用途でモデルにリクエストします。`src/providers.rs`の`ModelPurpose`で表します。enumには今も`Supervisor`という値がありますが、これはOctomind hubとの契約の一部で、現在octomindのコードはこれを送りません。

| 用途 | 設定の持ち主 | 主な呼び出し元 |
|---------|---------------------|-----------------|
| メイン | `[model]`。ロールのプロファイルと実行時の名前で上書き | 通常のセッションとワークフローのステップ |
| 圧縮 | `[compression.model]` | 会話の圧縮 |

完全な`[model]`プロファイルが継承の基準です。ロールと`[compression.model]`のテーブルは部分的な上書きです。同梱の既定は両用途とも`octohub:auto`で、上のとおり`octomind login`で認証します。`src/config/model.rs`は、指定されていない上書き項目をメインのプロファイルで補います。圧縮の明示的な既定は`config-templates/default.toml`にあります。Besydrのようなプラグインは独自のモデル設定を使います。

## MCPの有効化とツールのルーティング

ランタイムは次の組み込みサーバーに振り分けます：

| サーバー | 提供するツール |
|--------|--------------|
| `core` | コードモード(`code`とカタログ検索)。attentionかattention governanceが有効な場合は`recall`。委任されたセッションでは`context` |
| `orchestration` | `tap`、`schedule`、`monitor` |
| `runtime` | `mcp`、`skill`、`capability`の管理 |
| `local` | `<workdir>/.agents/tools/`以下の実行可能なプロジェクトツール |

`initialize_servers_for_role_with_callback`は設定されたstdioとHTTPのサーバーを起動し、進捗を報告します。続いて`tool_map::initialize_tool_map`が、見えるツール名をサーバー設定に対応づけます。呼び出しは`execute_tool_call`と`try_execute_tool_call`を通り、組み込みの呼び出しは`route_builtin_tool`に届き、外部の呼び出しは`mcp::server::execute_tool_call`で転送されます。

目録は2つあります。`get_available_functions`は呼び出せるすべてのツールを返し、ルーティングと表示に使います。`get_model_functions`はモデルに送る内容を返します。`[mcp] code_mode`がオン(既定)の場合、組み込みツールと、セッションに外部ツールがあれば`code`です。外部ツール名は`code`の説明内のカタログになります。このカタログが`mcp_response_tokens_threshold`トークン(既定は20000、`0`で上限なし)より長い場合、`src/mcp/code/mod.rs`は代わりにサーバー一覧を送り、`search_tools`ツールを追加します。スクリプトは`help("server")`でサーバーを調べることもできます。スクリプトのツール呼び出しは`execute_tool_call`を通るため、ガードレールと`tool.before`の確認は各呼び出しに適用されます。

動的MCPサーバーは実行時にツールマップを更新します。セッションのコンテキストが有効な場合、そのレジストリはセッションをキーにし、実行時の確認は別のセッションが所有する動的ツールを拒否します。`<workdir>/.agents/tools/`以下のプロジェクトの実行可能ツールは、合成の`local`サーバーを使い、現在のworkdirに対して再検証されます。

## セッションのコンテキストと非同期の入力

`src/session/context.rs`は、inbox、tap実行の状態、スキル、スケジュール、非公開のtapロール、動的MCPサーバーなどのランタイムサービスをセッションIDでキーにします。これにより、下層のMCP接続が共有されていても、並行するACPとWebSocketのセッションが論理キューを共有しません。`src/mcp/tool_map.rs`の`target_tool_map`は設定が一致すればプロセスのマップを共有でき、ホストされたセッションやツール設定が異なるセッションは独自のマップを使います。

非同期の外部入力は、schedule、monitor、バックグラウンドのエージェントやジョブ、tap実行、skill、inject、webhook、guardrail hook、検証器といった型つきの発生元を持つ`InboxMessage`として`src/session/inbox.rs`に入ります。プラグインのメモは別の経路で、すべてがinboxのメッセージではありません。CLIデーモン、ACP、WebSocketのループはキューを処理し、注入された各ターンに同じAI応答のパイプラインを実行します。

CLIデーモンでは、最初のコマンドを動かしたまま、別のターミナルから送信します：

```bash
printf '%s\n' 'Wait for the next request.' | octomind run --name architecture-demo --daemon --format jsonl
```

```bash
octomind send --name architecture-demo 'Explain which session services are initialized.'
```

UnixのIPCソケットは`$XDG_RUNTIME_DIR/octomind`か、UIDの接尾辞を付けたシステムの一時ディレクトリにあります。Windowsは名前付きパイプを使います。永続データを共有していても、これらはホスト内だけのものです(`src/directories.rs`、`src/commands/send.rs`)。

### ユーザーのターンと非同期のツール呼び出し

ターンはまずスラッシュコマンドを処理し、次にプロンプトがガードレール、pipe、ワークフロー、layerに届く前に、ユーザー入力に対するスキルの有効化を実行します。`run_activation`は、両方のCLIループ、ACPの`prompt`、WebSocketの`handle_user_message`、`add_inbox_batch`のinboxユーザーターンで維持してください。インラインのtap機能もスキルを有効にします。モデルへのリクエストは`src/session/chat/session/api_executor.rs`、応答の処理、ツールループ、`run_validators`は`src/session/chat/response.rs`から読み始めてください。

`mcp.async_yield_seconds`を超える対象のツール呼び出しは、バックグラウンドジョブとして続くことがあります(既定の`0`ではこの動作はオフ)。yield、引き継ぎ、実行中を知らせる受領通知、`wait`のロジックは`src/session/chat/response/async_calls.rs`が持ちます。結果は`src/session/background_jobs.rs`に保存され、`src/session/chat/response/tool_execution.rs`の`add_late_tool_results`で会話記録に戻ります。`src/providers.rs`の`project_async_results`は、ネイティブの非同期対応があるプロバイダーとないプロバイダー向けに形を整えます。

### 出力の形

`src/session/output.rs`の出力シンクは、`server` featureとは独立して、コアの`src/protocol.rs`の`ServerMessage`を使います：

- `SilentSink`はCLIの描画が別に行われるため、構造化イベントを捨てます。
- `JsonlSink`はstdoutの1行に1つのサーバーメッセージを書き出します。
- `WebSocketSink`はチャネル経由でサーバーメッセージを転送します。

ACPは、WebSocketのJSONをstdoutに書き出す代わりに、同じ内部イベントをACPの`session/update`通知と拡張メタデータに変換します。

## 永続化と圧縮

各セッションは、`src/session/logger.rs`が決める、追記専用のzstd圧縮JSONLログを使います。`src/session/persistence.rs`は、要約、メッセージ、コマンドの記録、圧縮と復元の地点、保持した知識を再生します。planとscheduleのモジュールは同じログから個別にスナップショットを復元します。

圧縮を統括するのは`src/session/chat/conversation_compression/`の`check_and_compress_conversation`です。自動の実行は通常、Octomindが調整するトークン量(発火ライン)をコンテキストが超えるまで待ちます。計画のタスクの完了や、新しいメッセージを送ったときのプロンプトキャッシュの期限切れによって、より早く始まることもあります。クールダウンで実行が遅れることもありますが、コンテキスト上限を超えてまでは遅れません。`/done`は同じエンジンを`CompressionTrigger::Done`で使います。圧縮が成功すると`COMPRESSION_POINT`を書き、新しい状態を保存し、限られた量の重要な知識を保持し、通常は要約に含めなかった内容の可逆アーカイブを残します。PACTは、`compression.attention.enabled`か`compression.attention.governance.enabled`(後者は既定でオン)で有効になる圧縮モードです。`conversation_compression/apply.rs`では、任意のPACT圧縮はアーカイブの検証に失敗すると中止します。強制圧縮は、保存に失敗した後でも続行できますが、その回は完全な想起ができません。

上の対話セッション`architecture-notes`で、作業を終えて会話を圧縮して、終了します：

```text
/done
/exit
```

```bash
octomind run --resume architecture-notes
```

`/done`には、CLI/ACPのプロンプトでの横取りと、ACP拡張およびWebSocketのコマンドメッセージ向けの共通ハンドラーの両方があります。ユーザーから見た動作は[圧縮](../usage/08-compression.ja.md)を参照してください。

### プラグインと可観測性

スーパーバイザーと学習はoctomindの一部ではありません。プラグインは別のプログラムで、octomindがイベント(セッション開始、各プロンプト、ツール呼び出しの前後、ターンの終了)を送り、その回答を適用します。ホストは`src/plugins/`、設定項目は`src/config/plugins.rs`です。新しい設定にはBesydrという1つのプラグインがあります。以前の組み込みスーパーバイザーからoctomindに残した部分は`src/session/accounting/`、`src/session/self_report.rs`、`src/session/recite.rs`、`src/session/notice.rs`、`src/session/repeat_guard.rs`、`src/mcp/tool_shape.rs`、`src/acp/handback.rs`、`src/plugins/workdir.rs`です。ユーザー側は[Besydrプラグイン](../usage/14-supervisor.ja.md)と[学習](../usage/13-learning.ja.md)を参照してください。

Octomindは`max_identical_rounds`による強制停止、ガードレール、圧縮、planの状態(`/plan`で表示)を持ち続けます。ある可観測性の出力先の内容を、別の出力先から推測しないでください：

- **会計：** `src/session/accounting/`は、プラグインとバックグラウンドの圧縮がセッションに代わって使った利用額を追跡し、`/info`と費用記録の`supervisor_accounting`セクションに表示します。
- **永続化：** `src/session/mod.rs`の`SessionInfo`が保存されるセッション記録です。再起動をまたいで必要な指標だけを追加し、`#[serde(default)]`を使い、再開もテストしてください。一時的な状態はセッションをキーにしたままで構いません。
- **テレメトリー：** `src/telemetry.rs`の`Event`が匿名の通信スキーマを定義します。ユーザーの設定の文字列ではなく、固定の`Count`の値を`record_count`に使ってください。`SessionScope::Served`の行は`record_session`でタスクローカルなセッションの件数を取り、`Process`の行が残りを取ります。通信項目を追加するときは、送信側と、`../octomind-api/app/src/Telemetry/EventModel.php`の受信側の許可リストを確認してください。CLIの終了とセッション切り替え、ACPの切断、WebSocketのclose、exit、サーバーの停止、ワークフローのテレメトリー(`record_workflow`)を点検してください。panicフックは、`error_kind = "panic"`とソースのみの`location`を持つエラー行を`telemetry-crashes.jsonl`に書き、次の実行が送ります。そこにユーザーのパスを記録しないでください。

```text
/info
```

## トラブルシューティングとエラーの境界

- コマンドと準備の層は、コンテキストつきのエラーを持つ`anyhow::Result`を使います。
- MCPのパラメーターやツールの失敗は`Ok(McpToolResult::error(...))`を返し、モデルが回復可能なツールエラーを受け取ります。
- 中央のルーティングやキャンセルはハードな`Err`を返すことがあり、応答パイプラインがトランスポートの境界で表に出します。
- ACPはstdoutとstderrをプロトコル通信専用にします。トレースと構造化プロトコルエラーは、Octomindのlogsディレクトリ下のファイルに出力します。

ツールが見つからない場合は、ロールの`server_refs`、完全一致の`auto_bind`タグ、`allowed_tools`、続いて`src/mcp/tool_map.rs`の対応を確認してください。セッション内では次から始めます：

```text
/mcp
/loglevel debug
```

セッションの状態を追加するときは、編集する前にすべての初期化と後片付けの経路を見つけてください：

```bash
rg -n 'init_session_services|cleanup_session' src/session src/acp src/websocket
```

## ソースの構成

```text
src/
  main.rs                         CLI parsing and subcommand dispatch
  commands/                       run, login, server, acp, tap, send, workflow
  config/                         TOML loading, merge, validation, migrations, roles
  agent/                          tap registry, manifests, capabilities, dependencies
  acp/                            ACP stdio agent and extension commands
  protocol.rs                     shared JSONL, WebSocket and ACP event frames
  websocket/                      WebSocket transport and server
  engine/                         outside coding programs that can run a WebSocket session
  workflow/                       external workflow schema, validation, execution
  mcp/
    mod.rs                        initialization and builtin/external tool routing
    tool_map.rs                   process and per-session tool-to-server maps
    process.rs                    external process state and notification bridges
    server.rs                     stdio and HTTP MCP clients
    core/                         recall and local project tools
    code/                         code mode and catalog search
    orchestration/                tap, schedule, monitor
    runtime/                      mcp, skill, capability management
    oauth/                        OAuth discovery, PKCE, callback, token storage
  session/
    context.rs                    session-keyed service registries
    persistence.rs                session replay and listing
    logger.rs                     compressed JSONL event log
    inbox.rs                      injected-message queue and source labels
    inject_listener.rs            octomind send IPC endpoint
    webhook_listener.rs           HTTP POST → script → inbox
    output.rs                     silent, JSONL, and WebSocket sinks
    chat/
      response.rs                 response and tool-call processing
      conversation_compression/   compression gate, summary, archive, knowledge
      session/                     setup, loops, commands, API preparation/execution
  plugins/                        plugin host: protocol, transports, install, per-session state
  sandbox/                        Linux Landlock and macOS Seatbelt policies
  logging/                        CLI/ACP/WebSocket tracing and ACP error sink
  providers.rs                    octolib adapter and model-purpose tagging
  directories.rs                 data, config, session, log, and runtime paths
```

テストは通常、隣の`*_tests.rs`ファイルにあり、明示的な`#[path = "..."]`のモジュール宣言で取り込みます。

## 主な依存関係

- `octolib`：プロバイダー実装、モデルのメタデータ、ローカル埋め込み
- `rmcp`：MCPクライアントとプロトコルの型
- `agent-client-protocol`：ACPの型とstdio接続ループ
- `tokio`：非同期ランタイム、タスク、プロセス、ネットワーク、チャネル
- `clap`：CLI解析
- `serde`、`serde_json`、`toml`：設定とプロトコルのシリアル化
- `hyper`：webhookのHTTPサーバー
- `tokio-tungstenite`：WebSocketトランスポート
- `crossterm`：対話ターミナルの入力欄(生のキー、bracketed paste、表示中の行の再描画)

## 関連項目

- [ソースからのビルド](01-building-from-source.ja.md)
- [MCPサーバー開発](03-mcp-server-development.ja.md)
- [エンジンの追加](06-adding-an-engine.ja.md)
- [設定リファレンス](../reference/03-config-reference.ja.md)
- [ACP連携](../integration/02-acp-protocol.ja.md)
- [WebSocketサーバー](../integration/01-websocket-server.ja.md)
