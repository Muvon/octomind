# 独自コマンド、エージェント、プロンプトテンプレート

Octomindに独自コマンド、ACPサブエージェント、プロンプトテンプレートを追加します。設定ディレクトリのTOMLファイルに定義します。

## はじめに

同梱の`reduce`コマンドは、ローカルの`reduce`ロールを通して会話履歴を圧縮します。既存のセッションで：

```text
/run
/run reduce
```

Unixでは、[設定を再読み込み](03-configuration.ja.md#実行中のプロセスを再読み込みするunix)して、既存のロールを対象にするコマンドを読み込めます。下の`analysis`のような`[[roles]]`の項目を追加する変更は、再読み込み全体が拒否されるため、代わりにOctomindを再起動してください。新規起動の例：

```bash
octomind run assistant
```

設定の場所と読み込みルールは[設定リファレンス](../reference/03-config-reference.ja.md)を参照してください。

## 拡張の種類

- **コマンド** — `/run <name>`で対話的に起動する、ACPを使う処理(`[[commands]]`)。
- **エージェント** — モデルが`orchestration:tap`で作業を引き渡す、インストール済みまたはセッション専用のtapロール。
- **プロンプト** — `/prompt <name>`で待機列に入れる、再利用できるプロンプトテンプレート(`[[prompts]]`)。

これらはすべて自分で定義するか、tapから入手します。既定の設定にはコマンドが1つ(`reduce`)含まれます。

## 独自コマンド

コマンドは`/run <name> [input]`で実行し、ACP(Agent Client Protocol)で動きます。モデル、システムプロンプト、MCPツールのアクセスは`[[roles]]`の設定にあり、コマンドは`command`項目でロールを参照します。

`octomind acp <role>`と書いたコマンドはセッション自身のプロセス内で動くため、何も起動しません。他のプログラムは子プロセスとして起動し、stdioでACPを話す必要があります。`octomind acp`でも独自のプロセスになる場合は[エージェントへの委任](../integration/02-acp-protocol.ja.md#エージェントの委任)にまとめています。

### 設定

下の例は説明用の独自コマンドです。既定では含まれず、対応する`analysis`ロールが`[[roles]]`に必要です(下のロールの例を参照)：

```toml
[[commands]]
name = "analysis"
description = "Analyze the previous response and current request"
command = "octomind acp analysis"
input_mode = "last"
output_mode = "append"
output_role = "assistant"
```

`input_mode`、`output_mode`、`output_role`は**すべて必須**です。既定値がないため、どれかを省くとTOMLの解析エラーになります。既定値があるのは`workdir`(`"."`)だけです。

### 入力モード

コマンドが会話の入力を受け取る方法：

| モード | 説明 |
|------|-------------|
| `"last"` | 直前のアシスタントの応答と入力。入力がなければ、`/run`は直前のあなたのメッセージを入力にする |
| `"all"` | systemを除くすべてのメッセージを古い順に並べ、続けて現在のタスク |
| `"summary"` | アシスタントの文章を連結して2000文字に切り詰め、現在の入力と要約の依頼を付けたもの |

### 出力モード

コマンドの出力がセッションに与える影響：

| モード | 説明 |
|------|-------------|
| `"none"` | 中間処理。セッションは変更しない |
| `"append"` | 出力を新しいメッセージとしてセッションに追加 |
| `"replace"` | 最初のsystemメッセージを残し、welcomeと指示を作り直して、すべてのコマンド出力を挿入 |
| `"last"` | 最後の応答だけをセッションに追加(複数の出力は無視) |
| `"restart"` | すべてのメッセージを消し、最後のコマンド出力だけを挿入 |

### コマンドの項目

| 項目 | 型 | 必須 | 説明 |
|-------|------|----------|-------------|
| `name` | string | はい | コマンド名。`/run`の後に入力 |
| `description` | string | はい | 人が読む用途の説明(helpに表示) |
| `command` | string | はい | 実行するACPコマンド：`octomind acp <role_name>` |
| `workdir` | string | いいえ | 作業ディレクトリ(既定値があるのはこの項目だけ：`"."`)。相対パスはセッションの作業ディレクトリが基準です。 |
| `input_mode` | string | はい | `"last"`、`"all"`、`"summary"` |
| `output_mode` | string | はい | `"none"`、`"append"`、`"replace"`、`"last"`、`"restart"` |
| `output_role` | string | はい | `"assistant"`または`"user"` — 出力メッセージのrole。既定値はなく、明示が必要です。 |

`command`項目は空白で実行ファイルと引数に分割し、シェルでは解釈しません。シェルの引用符、パイプ、環境変数の代入を埋め込まないでください。複雑な起動処理には、ACPサーバーを起動するラッパーの実行ファイルを`command`に指定します。モデル、システムプロンプト、ツールアクセスはACPの子ロールが解決します。

上の`analysis`コマンドが対象にするロール定義の例(設定内またはtapから)：
```toml
[[roles]]
name = "analysis"
system = "Analyze the supplied code or requirements. Identify assumptions, concrete risks, and next steps."
welcome = ""

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 使い方

```text
/run
/run analysis Check the assumptions in this design
```

どのロールにも同じ`[[commands]]`の一覧が見えます。作業するロールは`command`の値で選びます。コマンド名の後の語は入力になります。指定がなければ、`/run`は直前に入力したメッセージを送ります。リクエストの利用額の上限に達していると、コマンドは起動しません。セッションの上限に達した場合、ターミナルのセッションは先にy/Nを尋ね、非対話のセッションはコマンドを起動しません。

## エージェント

専門エージェントの作成、実行、保存は[tapのロールに作業を委任する](../use-cases/05-multi-agent-delegation.ja.md)を参照してください。

## プロンプトテンプレート

`/prompt <name>`で送る再利用可能なプロンプトです。文章はキューに入り、次のターンで通常の**ユーザーメッセージ**として届くため、モデルはそれに応答します。書いたとおりに送られ、`{role}`や`{model}`などの変数は置換されません。

`description`項目は任意です。下の例では設定していますが、省略できます。

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""

[[prompts]]
name = "explain"
description = "Ask for detailed explanation"
prompt = "Please provide a detailed explanation of the code/concept above."

[[prompts]]
name = "test"
description = "Request test cases"
prompt = """Please help create comprehensive tests:
- Unit test cases
- Edge cases and error conditions
- Integration test considerations"""
```

### 使い方

```text
/prompt
/prompt review
```

## よくある質問

**コマンドが`/run`に出ないのはなぜですか。** `[[commands]]`に入れてください。対象のロールがすでにある場合は、Unixなら設定を再読み込みし、そうでなければOctomindを再起動します。`[[roles]]`の項目も追加した場合は再読み込み全体が拒否されるため、再起動してください。その後、もう一度`/run`で読み込まれたコマンドを一覧表示します。

**コマンドが起動に失敗するのはなぜですか。** 実行ファイルがインストールされ、ロールが解決できることを確認してください。コマンドを定義してもロールは定義されません。

```bash
octomind acp analysis --help
```

これはコマンドラインの構文を確認するもので、独自ロールの起動や検証はしません。セッションを開始し、小さな入力でコマンドを呼んで実行を確認してください：

```text
/run analysis Summarize the assumptions in the previous answer
```

**replaceで会話が消えたのはなぜですか。** `output_mode = "replace"`は最初のsystemメッセージを残し、welcomeと指示を作り直して、古い会話をコマンドの出力に置き換えます。会話を残す必要があるときは`append`を使ってください。

## ソースの参照先

- [同梱の定義](../../config-templates/default.toml)
- [コマンドの項目と入力の準備](../../src/session/layers/layer_trait.rs)
- [コマンドの出力モード](../../src/session/chat/command_executor.rs)
- [エージェントの実行](../../src/acp/driver.rs)
- [プロンプトの待機列](../../src/session/chat/session/commands/prompt.rs)

## 関連項目

- [MCPツール](07-mcp-tools.ja.md)
- [コンテキスト圧縮](08-compression.ja.md)
- [ワークフロー](09-workflows.ja.md)
- [ロール](06-roles.ja.md)
- [エディター連携](12-editor-integration.ja.md)
