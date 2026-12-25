# MCPサーバー開発：組み込みMCPサーバーをRustで作る

Octomind自体を拡張する場合に、ツールの定義とルーティングから検証まで、組み込みMCPサーバーをRustで追加します。この貢献者向けガイドは、ロールでの有効化、エラー処理、完全な例も扱います。

## 新しいサーバーを追加する場合

次が必要なときに組み込みサーバーを追加します：

- Octomindの内部(セッション状態、設定)との深い統合
- 外部プロセスにする意味のない機能
- MCPコーディネーターへのアクセスが必要なツール

外部ツールには、設定した`stdio`か`http`サーバーを使います。[MCPツール](../usage/07-mcp-tools.ja.md)を参照してください。プロジェクトのスクリプトは[ローカルツール](../usage/17-local-tools.ja.md)を参照してください。

> 用語：コードベースはツールを`McpFunction`構造体(`name`、`description`、JSON-Schemaの`parameters`)で定義し、実行時の呼び出しを`McpToolCall`と呼び、`McpToolResult`を返します。「function」は静的な定義、「tool」は実行時に呼び出せる対象を指します。

> コピーする最小の参考：`src/mcp/core/functions.rs`、`src/mcp/core/recall.rs`と、`core`サーバーが`src/mcp/mod.rs`にどう組み込まれているかを読んでください。計画はプラグインが行うため、ツール定義の例ではありません。

## 組み込みサーバー

3つの組み込みサーバー(`core`、`orchestration`、`runtime`)が`config-templates/default.toml`の`[[mcp.servers]]`項目として同梱されます：

| サーバー | 場所 | ツール |
|--------|----------|-------|
| `core` | `src/mcp/core/` | attentionかattentionのガバナンスが有効な場合の`recall`。委任されたセッションでは`context` |
| `orchestration` | `src/mcp/orchestration/` | `tap`、`schedule`、`monitor` |
| `runtime` | `src/mcp/runtime/` | `mcp`、`skill`、`capability` |

`filesystem`は同梱ロールが参照しますが、既定のサーバー配列では宣言していません。外部ツールの設定は、解決されたtapや機能、またはあなたの設定で決まります。固定のツール一覧を仮定せず、検出されたスキーマを確認してください(`src/agent/registry.rs`、`src/mcp/server.rs`)。

## 手順

### 1. サーバーのモジュールを作る

下の例は`text_metrics`を追加し、文字列のUnicodeスカラー値を数える`text_length`を公開します。これらの名前は実装する例のコードで、同梱済みのツールではありません。

```text
src/mcp/
  text_metrics/
    mod.rs        # Function definitions + execute fn
```

新しいRustファイルはすべて、リポジトリのApache 2.0ヘッダーで始めます。

### 2. `get_all_functions()`を実装する

`McpFunction`の定義の一覧を返します。`parameters`項目は`serde_json::json!`で作るJSON Schemaです。`src/mcp/core/recall.rs`の`get_recall_function()`が現在の最小の例です：

```rust
use crate::mcp::McpFunction;
use serde_json::json;

pub fn get_all_functions() -> Vec<McpFunction> {
    vec![McpFunction {
        name: "text_length".to_string(),
        description: "Count Unicode scalar values in a non-empty string.".to_string(),
        freeform: None,
        parameters: json!({
            "type": "object",
            "properties": {
                "text": {
                    "type": "string",
                    "description": "The text to count",
                    "minLength": 1
                }
            },
            "required": ["text"],
            "additionalProperties": false
        }),
    }]
}
```

関数の一覧が設定に依存する場合は、[設定依存の関数](#設定依存の関数)に示すとおり`&Config`を直接受け取ります。

### 3. 一覧、ルーティング、ツールの対応表を登録する

モジュール宣言と**3つ**のmatchの分岐を追加します。`src/mcp/mod.rs`の一覧と実行、`src/mcp/tool_map.rs`の対応付けです。一覧だけや実行だけの配線では、ツールは使えないかルーティングできません。

**(a)** 他の`pub mod`の行の近くでモジュールを宣言します(`src/mcp/mod.rs`)：

```rust
pub mod text_metrics;
```

**(b)** ツールがモデルに提示されるように、`server_functions_for`に一覧の分岐を追加します。状態のないサーバーは、キャッシュ補助`get_filtered_server_functions`を使います：

```rust
"text_metrics" => {
    get_filtered_server_functions("text_metrics", &allowed, text_metrics::get_all_functions)
}
```

**(c)** `route_builtin_tool`(`src/mcp/mod.rs`)に、実行関数に振り分けてハードエラーをソフトエラーの結果に変換する実行の分岐を追加します：

```rust
"text_metrics" => {
    let result = text_metrics::execute_tool(call)
        .await
        .map_err(|e| format!("text_metrics tool failed: {}", e));
    match result {
        Ok(mut r) => {
            r.tool_id = call.tool_id.clone();
            Ok(r)
        }
        Err(msg) => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            msg,
        )),
    }
}
```

**(d)** `src/mcp/tool_map.rs`の`build_tool_server_map_impl`に組み込みの分岐を追加します：

```rust
"text_metrics" => crate::mcp::get_filtered_server_functions(
    "text_metrics",
    server.tools(),
    crate::mcp::text_metrics::get_all_functions,
),
```

両方の対応表は、重複するツール名には最初に設定されたサーバーを使います。衝突しない別のツール名を選んでください(`build_tool_server_map`と`build_tool_server_map_impl`)。

### 4. ツールの実行を実装する

実行関数は`&McpToolCall`(`tool_name`、`parameters`、`tool_id`を持つ)と通常は`&Config`を受け取ります。`anyhow::Result<McpToolResult>`を返します。パラメーターは`call.parameters`から読みます：

```rust
use crate::mcp::{McpToolCall, McpToolResult};
use anyhow::Result;

pub async fn execute_tool(call: &McpToolCall) -> Result<McpToolResult> {
    match call.tool_name.as_str() {
        "text_length" => {
            let text = match call.parameters.get("text").and_then(|v| v.as_str()) {
                Some(v) if !v.is_empty() => v,
                // Soft (user-facing) failure: return Ok(error result), do NOT bail with Err.
                _ => return Ok(McpToolResult::error(
                    call.tool_name.clone(),
                    call.tool_id.clone(),
                    "text must be a non-empty string".to_string(),
                )),
            };

            Ok(McpToolResult::success(
                call.tool_name.clone(),
                call.tool_id.clone(),
                text.chars().count().to_string(),
            ))
        }
        other => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            format!("Unknown tool: {}", other),
        )),
    }
}
```

正確なシグネチャの参考：

- `pub async fn execute_recall(call: &McpToolCall) -> Result<McpToolResult>`(`src/mcp/core/recall.rs`)
- `pub async fn execute_tap_command(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  (`src/mcp/orchestration/tap.rs`)
- `pub async fn execute_runtime_tool(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  (`src/mcp/runtime/mod.rs`)

**エラー処理の取り決め：**

- **ソフトな失敗(ユーザー向けの失敗)**(パラメーターの不足、不正な入力、ツール側の拒否)：
  `Ok(McpToolResult::error(name, tool_id, msg))`を返します。モデルはエラー文を見て再試行できます。
- **予期しないハンドラーの失敗**も、ハンドラーの境界で`Ok(McpToolResult::error(...))`に変換します。`route_builtin_tool`は返された`Err`を防御的に包みますが、ツールの実装は通常の失敗でそのフォールバックに頼るべきではありません。

### 5. 設定の登録を追加する

同梱する場合は`config-templates/default.toml`にサーバーを登録します。開発実行では、新しいハンドラーをコンパイルした後、設定ディレクトリの隣の`mcp-text-metrics.toml`に次を追加します。`auto_bind`は示した正確なロールタグで有効にします：

```toml
[[mcp.servers]]
name = "text_metrics"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`tools = []`は、このサーバーの**すべての**ツールを公開することを意味します。空でない配列は、正確な名前か末尾`*`の接頭辞パターンで絞ります(`is_tool_allowed_by_patterns`)。例：`tools = ["text_*"]`。実行時に機能を有効にする(`action = "enable"`の`capability`ツール)と、このフィルターが隠すツールを解放できます。

または、ロールの`server_refs`と`allowed_tools`でサーバーをバインドします。設定ディレクトリの隣の`roles.toml`にこの新しいロールを追加します：

```toml
[[roles]]
name = "text_counter"
system = "Use text_length to count the supplied text."
welcome = "Send text to count."

[roles.mcp]
server_refs = ["text_metrics"]
allowed_tools = ["text_metrics:*"]
```

```bash
octomind run text_counter
```

サーバーの宣言だけでは、どのロールでも有効になりません。部分的な重複の`[[roles]]`項目を追加しないでください。同名の項目はロール全体を置き換えます。

```bash
octomind config --validate
octomind run developer
```

そのセッションで：

```text
/mcp
Use text_length to count the characters in "hello".
```

ハンドラーはこの内部の`McpToolCall`の形を受け取り、テキスト`5`を返します：

```json
{"tool_name":"text_length","parameters":{"text":"hello"},"tool_id":"demo-1"}
```

### 6. 誤用のヒントを出す(任意)

宣言する静的なヒント表はありません。モデルがツールを誤用したときに促すには、実行関数の中から命令的にヒントを入れます：

```rust
if crate::mcp::tool_map::get_server_for_tool("text_length").is_some() {
    crate::mcp::hint_accumulator::push_hint(
        "Use text_length when you need a Unicode scalar count of supplied text.",
    );
}
```

ヒントはセッション単位で、重複を除き、セッション層がツールのラウンドごとに一度取り出し(`drain_hints()`)、1つのユーザーロールのメッセージとして注入するため、個々のツール結果の文字列を汚さずにモデルを導けます(`src/mcp/hint_accumulator.rs`)。

## プロトコルの準拠

すべてのツールはMCPプロトコルに従う必要があります：

- panicせず`McpToolResult::error(...)`を返す。
- すべてのパラメーターを、明確なエラーメッセージで検証する。
- 不足、空、型の誤ったパラメーターを穏やかに処理する。
- 長時間のツールはキャンセルトークンを受けてもよい。そうでなければ、キャンセルは`try_execute_tool_call`が中央で強制し、`tokio::select!`でfutureとキャンセル信号を競わせる。`execute_recall`と`execute_tap_command`はトークンを受けない。
- `McpToolResult`は`tool_name`、`tool_id`、入れ子のrmcp `CallToolResult`を持つ内部ラッパー。成功・エラーの補助を返す。入れ子のプロトコル結果は内容ブロックと任意の`isError`を持つ。組み込みの振り分けはプロセス内なので、このラッパー自体は外部のJSON-RPC応答ではない。

### テキストと一緒にメタデータを返す

成功結果に構造化メタデータを付けるには`McpToolResult::success_with_metadata(name, tool_id, text, json_value)`を使います。メタデータは結果の`structured_content`に保存し、`extract_content()`が`[Metadata: ...]`ブロックとしてテキストに追加します(`src/mcp/mod.rs`)。たとえば、`text_length`内の成功の返却をこれに置き換えられます：

```rust
Ok(McpToolResult::success_with_metadata(
    call.tool_name.clone(),
    call.tool_id.clone(),
    text.chars().count().to_string(),
    serde_json::json!({"unit": "unicode_scalar", "count": text.chars().count()}),
))
```

## テスト

実際の`McpToolCall`を作って実行関数に渡します。リポジトリの慣習に合わせて、テスト本体は隣のファイルに置きます。本番モジュールは宣言するだけです：

```rust
#[cfg(test)]
#[path = "text_metrics_tests.rs"]
mod tests;
```

`text_metrics_tests.rs`の先頭に同じライセンスヘッダーを付け、成功する処理と不正なパラメーターの両方を確認します。`is_error()`はメソッドです：

```rust
use super::*;
use crate::mcp::McpToolCall;

#[tokio::test]
async fn counts_unicode_scalars() {
    let call = McpToolCall {
        tool_name: "text_length".to_string(),
        parameters: serde_json::json!({"text": "aé"}),
        tool_id: "test-id".to_string(),
    };
    let result = execute_tool(&call).await.unwrap();
    assert!(!result.is_error());
    assert!(matches!(
        &result.result.content[0],
        rmcp::model::ContentBlock::Text(text) if text.text == "2"
    ));
    assert_eq!(result.tool_id, "test-id");
}

#[tokio::test]
async fn invalid_text_is_a_tool_error() {
    for parameters in [
        serde_json::json!({}),
        serde_json::json!({"text": ""}),
        serde_json::json!({"text": 42}),
    ] {
        let call = McpToolCall {
            tool_name: "text_length".to_string(),
            parameters,
            tool_id: "test-id".to_string(),
        };
        let result = execute_tool(&call).await.unwrap();
        assert!(result.is_error());
        assert_eq!(result.extract_content(), "text must be a non-empty string");
    }
}
```

例のモジュールと配線を追加した後、実行します：

```bash
cargo test mcp::text_metrics::tests
cargo check --all-targets --all-features
```

上のセッションの例で、設定したロールを通してツールが一覧とルーティングされることも確認してください。ハンドラーの単体テストだけでは3つの登録の分岐はすべて通りません。

## よくある質問

| 症状 | 確認 |
|---------|-------|
| ツールが出ない | 2つの一覧の分岐、ロールの`server_refs`/`auto_bind`、ツールフィルター |
| 一覧にあるツールが実行できない | `route_builtin_tool`と`build_tool_server_map_impl` |
| 違うサーバーが呼び出しを処理する | ツール名の重複。最初に設定したサーバーが勝つ |
| `recall`がない | attentionとガバナンスの両方が無効か、ロールが`core`を除外 |
| 外部サーバーが起動しない | コマンドやURL、不足する環境の置換、取得したstderr |

ルーティングを変える前にセッションの診断を使います：

```text
/mcp
/loglevel debug
```

## 参考にするパターン

### 設定依存の関数

設定に依存するツール一覧は`core::get_all_functions(config)`を参照してください。

### 関数のキャッシュ

状態のない組み込み関数の一覧は`get_filtered_server_functions(...)`でメモ化し、`INTERNAL_FUNCTION_CACHE`(`src/mcp/mod.rs`)に`server_type`と許可ツールのキーごとにキャッシュします。現在の`runtime`と`orchestration`の一覧はこのキャッシュを使います。設定依存のサーバー(`core`など)はこれを飛ばし、毎回`get_all_functions(config)`を呼びます。`clear_function_cache()`はテストや設定変更のためにキャッシュを空にします。

### タイムアウトとキャンセル

`timeout_seconds`はサーバーの項目で、`config.timeout`ではありません。外部MCP呼び出しは、`src/mcp/client.rs`の進捗通知で更新するアイドルの締め切りを使います。組み込みの振り分けはキャンセルを渡しますが、各ハンドラーを自動でそのサーバーのタイムアウトで包みません。外部呼び出しにはアイドルタイムアウトの20倍の絶対上限もあります。どちらもユーザーが呼び出しのelicitationに回答する間は保たれます(下を参照)。長い操作を持つ組み込みは締め切りを実装し、期限切れでソフトエラーを返す必要があります。時間は解決されたサーバー設定からコピーしてください。

次のラッパーは、上のハンドラーを包む完全な例です。その方針が必要なら実行の分岐から呼びます：

```rust
pub async fn execute_with_timeout(
    call: &crate::mcp::McpToolCall,
    config: &crate::config::Config,
) -> anyhow::Result<crate::mcp::McpToolResult> {
    use crate::mcp::McpToolResult;
    let Some(server) = config.get_server_config("text_metrics") else {
        return Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics is not configured".into(),
        ));
    };
    match tokio::time::timeout(
        std::time::Duration::from_secs(server.timeout_seconds()),
        execute_tool(call),
    ).await {
        Ok(result) => result,
        Err(_) => Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics timed out".into(),
        )),
    }
}
```

### 動的ツールのセッション所有の確認

動的や実行時に登録するツール(例：動的サーバーのツール)を追加する場合、`execute_tool_without_cancellation`(`src/mcp/mod.rs`)がセッションの所有を強制することに注意してください。グローバルのツール対応表には他のセッションが登録したツールが入ることがあるため、セッション内では動的ツールが設定定義か現在のセッションのものかを確認し、そうでなければ"belongs to another session"エラーを返します。静的な組み込みツール(`recall`、`tap`、`schedule`など)と、合成の`local`サーバーのプロジェクト内ツールはこの確認を通りません。

### サーバーのstderrの取得

stdioサーバーでは、stderrの行をバックグラウンドの読み取りタスクが非公開の`SERVER_STDERR`の対応表(`src/mcp/process.rs`の`Arc<RwLock<HashMap<String, StderrBuffer>>>`)に流し込み、初期化の診断に出します。公開の`get_server_stderr`アクセサーはありません。

### 初期化の進捗

初期化の進捗をUIに出すには、`initialize_servers_for_role_with_callback(config, Some(&callback))`(`src/mcp/mod.rs`)にコールバックを渡します。初期化前に`McpInitProgress::Starting { servers }`、外部サーバーの完了ごとに`McpInitProgress::Completed { server, success, function_count }`を受け取ります。組み込みはプロセス起動が不要です。たとえば`anyhow::Result<()>`を返すasync関数内で：

```rust
let callback = |progress: crate::mcp::McpInitProgress| {
    crate::log_debug!("MCP initialization: {:?}", progress);
};
crate::mcp::initialize_servers_for_role_with_callback(config, Some(&callback)).await?;
```

### 外部サーバー向けのセッションのコンテキスト

外部サーバーは、呼び出し元のセッションを`capabilities.experimental.session`で受け取ります(`src/mcp/client.rs`の`build_client_info`)。新しい(2026-07-28)接続はすべてのリクエストの`_meta`で運び、古い接続は`initialize`で一度運びます。サーバーへの1つの接続はプロセスの全セッションで共有するので、各ツール呼び出しと各`tools/list`は、接続時の値を呼び出し元セッションのコンテキストで上書きします。

ツール一覧はサーバーごとに(`src/mcp/server.rs`の`FUNCTION_CACHE`)、サーバーが再起動するか`tools/list_changed`を送るまでキャッシュします。サーバーが`cacheScope: private`とする一覧はセッションごとに一度取得して`cleanup_session`で捨て、他の一覧は一度取得して全セッションで共有します。

| 項目 | 値 |
|-------|-------|
| `role` | ロール名(`developer`エージェントなら`developer`) |
| `project` | `octolib::utils::path_to_id(workdir)`：正規化したgit remote(なければ正規パス)からハッシュした16桁の16進。安定キーで表示用ではない |
| `session_id` | OctomindのセッションID。セッション外は空 |
| `workdir` | セッションの基準ディレクトリ(絶対パス)。現在の`workdir`の上書きではない |
| `git` | `workdir`自体がgitリポジトリのルートか(親のリポジトリではない) |
| `shell` | 今このサーバーの`shell`ツールをセッションが呼べるか(boolean)。このサーバーのロールのツールフィルターが`shell`を外すと`false`。コマンドを実行する機能(octofsの編集ツールの`check`パラメーターなど)は`true`のときだけ提供する。古い接続は接続時の値を送る |
| `context_epoch` | セッションのモデルコンテキストの世代(符号なし整数、新しい接続のみ)。モデルが提供されたツール結果を失うたびに変わる：圧縮、その場の切り詰め、`/run`の履歴の書き換え、キャンセルで捨てた結果、セッションの(再)初期化。値は繰り返さない |
| `script` | コードモードのスクリプトが行ったツール呼び出しでは`true`(新しい接続のみ)。モデルに見えるのはスクリプトが出力した内容だけなので、その結果をモデルが見たものとして扱わない |

サーバー作者向けのルール：

- コンテキストはリクエストごとに解決し、セッション状態は`session_id`をキーにする。接続ごとに一度適用してはいけない。次のリクエストは別のセッションのことがある。
- 不透明な安定キーで足りる場合は`project`を使う。読めるキー(`github.com/org/repo`、remoteがなければ`local/<parent>/<dir>`)には`octolib::utils::path_to_scope(workdir)`を導く。どちらの関数も同じgit remoteを読むので、2つのキーは常に同じプロジェクトを指す。
- `experimental.session`がなければセッションのないクライアント(Claude Code、他のホスト)と扱い、サーバー自身のルートに戻る。
- ツール一覧がセッションに依存する(パラメーターや許可値がセッションで異なる)場合は、`tools/list`の結果に`cacheScope: private`を付ける。公開の一覧は全セッションに表示される。
- 結果がサーバーが前に返したものに対する相対の回答(octofsの差分表示：「前回の表示から変更なし」)なら、その状態を`session_id`ごとに保ち、`context_epoch`が変わったら捨てる。モデルがもう持っていない可能性がある。`context_epoch`がない(古い接続、他のホスト)場合は、前の結果への相対で回答しない。

Octobrain(`path_to_scope(workdir)`の記憶の範囲、セッションのリポジトリを指す非公開のツール一覧)、octofs(セッションごとの作業ディレクトリと表示キャッシュ)、octocode(`mcp --auto`のように各セッションのディレクトリを提供)は、これらのルールに従います。

### Elicitation

外部サーバーの`elicitation/create`は、ツール呼び出しをしたセッションの回答者が答えます(`src/mcp/elicitation.rs`)。各入口は`set_answerer`で回答者を登録します。入口とクライアントで異なるためです。対話CLIは`Answerer::Terminal`を登録します(`src/session/chat/elicitation.rs`が入力欄で質問する)。WebSocketサーバーは出力の所有に従わせます(`src/websocket/stream.rs`の`SessionStream::set_owner`)。所有する接続のbindが`elicitation_v1`を列挙する間は`Answerer::Client`、そうでなければなしで、稼働中の所有者がいなければセッションの開いた質問は終了します。ACPエージェントは、クライアントの`initialize`が`clientCapabilities.elicitation`を通知した場合に`Client`を登録します。`Client`の質問はセッションの通知チャンネルで`ServerMessage::Elicitation`として出し(ACPは独自の`elicitation/create`に変換)、保留表で待ち、`resolve`で回答します。`cleanup_session`はセッションの開いた質問を`cancel`として解決し、回答者のないセッションは断ります。

質問をセッションに届けるルーティング(`src/mcp/client.rs`の`calls_awaiting_elicitation`)は、サーバーとリクエストIDをキーにした実行中の`tools/call`ラウンドの登録簿`IN_FLIGHT_CALLS`を使います：

- **2026-07-28のサーバー**は、呼び出し自体の`input_required`ラウンドとして質問を返すので、呼び出し自身のタスクとセッションで、ラウンドの間に、ラウンドのタイマーを動かさずに回答します(`fulfill_input_requests`)。
- **Streamable HTTPの古いサーバー**は呼び出しの応答ストリームで送り、rmcpがその呼び出しのリクエストIDを付けます(`InboundStreamOrigin::OutboundRequest`)。
- **stdioの古いサーバー**は関連付けを持たないので(SEP-2260はワイヤー項目を定義しない)、そのサーバーの実行中の呼び出しがすべて1つのセッションのときだけ届け、そうでなければ断ります。

`with_non_interactive`内の呼び出し(切り離されたMCPタスク)は、誰にも尋ねません。質問が開いている間、呼び出しの`awaiting_user`カウンターがアイドルの締め切りと絶対上限を保ち、ラウンドが終わると`ended`トークンが、サーバーがキャンセルしなくても質問を撤回します。機能は同じルールに従います。リクエストごとの機能は呼び出し元のセッションに回答者がいるときだけ`elicitation`を提示し、共有接続全体を代表する古いハンドシェイクはプロセスが`accept_elicitations`を呼ぶ場合(対話CLI、`octomind server`、`octomind acp`)に提示します。古いサーバーにはプロトコル2025-11-25を提示します。

## 関連項目

- [アーキテクチャ](02-architecture.ja.md)
- [ソースからのビルド](01-building-from-source.ja.md)
- [MCPツール](../usage/07-mcp-tools.ja.md)
- [ローカルツール](../usage/17-local-tools.ja.md)
- [設定リファレンス](../reference/03-config-reference.ja.md)
