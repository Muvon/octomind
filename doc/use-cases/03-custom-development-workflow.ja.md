# 独自のAI開発ワークフロー

このガイドでは、依頼を推敲し、チェックアウトを調査して、修正を実装する独自の開発ワークフローを作ります。ローカルのワークフローTOMLを書くユーザー向けに、逐次ステップと回数制限つきのレビューループを扱います。

## 始める

外部の`octomind workflow <file.toml>` CLIで、独立した複数の`octomind run`呼び出しをつなぎます。各ステップは独自のロール、モデル、ツールを持つ別々のセッションです。出力は`{{step_name}}`の置換によって、次のステップへ渡されます。

単独のワークフローファイルは、シェルから`workflow`サブコマンドで実行します。セッション内の`/workflow <name> <input>`はtapのワークフローを実行します。両方の入口は[ワークフロー](../usage/09-workflows.ja.md)を参照してください。
例を実行する前に、Octomindをインストールして認証してください：

```bash
octomind login
```

> このユースケースは**逐次**ステップと**loop**ステップを扱います。ワークフローは**parallel**と**conditional**のステップ、さらに**graph routing**(`entry`と`max_transitions`を持つ回数制限つきの`[[edges]]`制御フローグラフ)にも対応します。それらと、`retries`、`timeout`、`model`、変数置換の完全なリファレンスは[ワークフロー](../usage/09-workflows.ja.md)を参照してください。

### 設定

```text
echo "fix the login bug" | octomind workflow dev.toml
    |
    v
[refine]        Clarify the request and identify likely files
    |
    v
[research]      Read code, search patterns, gather context
    |
    v
[execute]       Produce the fix with full understanding
    |
    v
stderr (each step's response + per-step stats + totals)
```

## ワークフローを設定する

これをチェックアウトに`dev.toml`として保存します。contextブロックは`AGENTS.md`を読みます。必要ならプロジェクトの指示ファイルのパスに変えてください。ロールのタグは設定されたtapで解決し、組み込みの`muvon/tap`がフォールバックです(初回使用時にクローンし、その後はバックグラウンドで更新します)。インストール済みのタグや、明示的に定義したローカル`[[roles]]`に置き換えられます。実行ステップはAnthropicのモデル上書きを示すもので、`ANTHROPIC_API_KEY`とそのモデルへのアクセスが必要です。解決されたロールのモデルを使うなら`model`の行を省きます。

```toml
name   = "dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = """
Refine this request into a clear, actionable task. Guess which files might
be relevant, labeling guesses. Do not edit files. If already clear, return unchanged. Respond ONLY with the
refined task.

Request:
{{input}}
"""

[[steps]]
name    = "research"
role    = "developer"
session = "fresh"
workdir = "."                          # relative to the directory running the workflow
timeout = 300                          # seconds; 0 = no timeout (default)
prompt  = """
Gather the key context for this task. Search relevant files, read
implementations needed to verify behavior, and note conventions. Do not edit files. Output:
- Starting Points: key files/functions
- Patterns: code conventions
- Context: dependencies / related components

Task:
{{refine}}

Working directory: {{CWD}}
Project instructions:
<context>AGENTS.md</context>
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
model   = "anthropic:claude-sonnet-4-6"     # main model name override
retries = 1                                # one extra attempt on failure
prompt  = """
Implement the task using the gathered context.

Task:
{{refine}}

Context:
{{research}}
"""
```

例では次の任意の逐次ステップ項目を使います(既定値はグローバル設定ではなく`src/workflow/schema.rs`が決めます)：

| 項目 | 既定 | 働き |
|-------|---------|--------------|
| `session` | `"fresh"` | `"fresh"`は新しいセッション、`"continue"`はループの反復で同じセッションを再開 |
| `model` | _(ロールの既定)_ | `--model`として渡す`provider:model`の上書き。指定するなら空にできない |
| `timeout` | `0` | 子プロセスを終了させるまでの秒数。`0`はタイムアウトなし。タイムアウトは失敗扱い |
| `retries` | `0` | ステップ失敗時の追加試行(合計試行 = `retries + 1`) |
| `workdir` | ワークフローのcwdを継承 | 子プロセスのディレクトリ。相対パスはTOMLファイルではなくワークフローのプロセスが基準 |

ステップは、`octomind run`の子プロセスが0以外で終了する、アシスタントの出力がない、または`timeout`に達すると**失敗**します。すべての試行を使い切ると、ワークフロー全体が停止し、`step '<name>' failed after <N> attempts: <reason>`を出して0以外で終了します。

## 実行して結果を確認する

```bash
octomind workflow dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow dev.toml
```

各ステップのアシスタントの文章は、所要時間、費用、トークンとともにstderrに表示されます。子プロセスからの複数のアシスタントイベントは改行で連結します。plainのワークフロー実行ではstdoutは空です。機械可読の出力を得るには、次を実行します：

```bash
printf 'Fix the login bug: valid credentials return 401.\n' \
  | octomind workflow dev.toml --format jsonl > results.jsonl 2> progress.log &&
  jq -ers '.[] | select(.type == "assistant" and .step == "execute") | .content' results.jsonl
```

`execute`が失敗しても、`results.jsonl`に`research`の応答が残ることがあります。`&&`により、`jq`はワークフローが成功した後にだけ実行されます。フィルターは`execute`の応答を選びます。

ワークフローのJSONLは、完了したステップの応答を`step`名つきで出力し、最後に集計の`cost`イベントを出します。`--dry-run`はstdinを読まず、セッションを起動せずに検証して計画を表示します。プロバイダーへのアクセスやタスクの成功は確認しません。

> **ワークフローのステップのプロンプトは3種類の`{{var}}`を解決します：** `{{input}}`(stdin)、前の`{{step_name}}`の出力、組み込みのプレースホルダー(`{{DATE}}`、`{{CWD}}`、`{{GIT_STATUS}}`など)。事前検証(`src/workflow/validate.rs`。`--dry-run`でも実行)は、ワークフローの実行前に**それ以外の**`{{var}}`を拒否します。`<context>path</context>` / `<context>path:start:end</context>`ブロックでファイルを取り込むこともできます。[ワークフロー → 変数の置換](../usage/09-workflows.ja.md#変数の置換)を参照してください。

## 回数制限つきの検証ループを追加する

この代替版を`validated-dev.toml`として保存すると、調査担当とテスト担当のサイクルが追加されます。両方のサブステップは`session = "continue"`でセッションを引き継ぐため、各反復は最初からではなく前回を積み上げます：

```toml
name   = "validated_dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = "Refine: {{input}}"

[[steps]]
name           = "verify"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", matches = '^\s*READY\s*$' }

  [[steps.run]]
  name    = "research"
  role    = "developer"
  session = "continue"
  prompt  = "Gather context for: {{refine}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = """
Is the gathered context sufficient to proceed?
- Yes  → reply READY
- No   → state what's missing

Context:
{{research}}
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
prompt  = "Implement: {{refine}}\n\nContext:\n{{research}}"
```

次のように実行します：

```bash
octomind workflow validated-dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow validated-dev.toml
```

継続セッションの動作は次のとおりです：

- **1回目**は、テンプレートのプロンプト(`Gather context for: <refined task>`)で`research`を実行し、続いてテンプレートのプロンプトで`tester`を実行します。
- **2回目以降**は、継続セッションの各ステップで、`octomind`はまず以前のコンテキストを圧縮するために`/done`を試み(可能な範囲で)、次に**テンプレートのプロンプトを直前のステップの生の出力に置き換えます**。そのため2周目の`research`は`Gather context for: …`を再び受け取らず、`tester`の直近の判定を受け取って反応します。同様に`tester`は新しい`research`の出力に反応します。セッションはすでにタスク全体を持つため、各周は最新の信号だけを渡します。
- 各反復の後に`exit_when`を判定します。`tester`の出力が前後の空白を許して`READY`になると、ループはすぐ止まります。アンカー付きの正規表現は`NOT READY`には一致しません。

継続セッションの名前の再利用は**1回の`octomind workflow`呼び出し内に限られます**。生成されるセッション名(`wf-<workflow>-<step>-<uuid>`)は実行のたびに作り直されます。保存された履歴は自動では削除されません。この動作の詳細は[ワークフロー → セッションモード](../usage/09-workflows.ja.md#セッションモード)を参照してください。

一致しないまま`max_iterations`に達すると、警告して最後の出力で`execute`に進みます。これは回数制限つきの改良ループで、必須の承認ゲートではありません。実装を判定に依存させる場合は[conditionalかgraphのルーティング](../usage/09-workflows.ja.md#ステップの種類)を使ってください。

## よくある質問

- **stdoutが空なのはなぜですか。** plainのワークフローはstderrに表示します。ステップの出力を集めるには上のJSONLコマンドを使ってください。
- **調査担当がテスト担当の返答を受け取ったのはなぜですか。** 再利用時、継続するステップは元のテンプレートではなく直前のステップの出力を受け取ります。名前のある各ステップは自分の会話を保ち、ステップ同士では共有しません。
- **ステップがファイルの変更を繰り返したのはなぜですか。** 再試行は失敗したステップを再実行するもので、ファイルシステムへの影響は巻き戻しません。例は`execute`に1回の再試行を許しているので、途中の作業の繰り返しが許容できる場合にだけ使ってください。
- **変数が拒否されるのはなぜですか。** 逐次のプロンプトは`input`、完了した出力、組み込みのプレースホルダーを参照できます。`--dry-run`は、使えない前方参照や不正なループ条件を作業開始前に検出します。

## モデルの用途と上書き

Octomindは2つのモデルを使います。作業を行う**main**と、会話を短くする**compression**です。ワークフローのステップは通常の`octomind run`子プロセスなので、ステップの任意の`model`はその子プロセスのmainモデルだけを変え、compressionモデルは変えません。既定ではどちらも`octohub:auto`で、`octomind login`の後はOctomind hubが提供します。上のワークフローは、その方法を示すために1つのステップでmainモデルを上書きしています。

Octomindはワークフローのステップのmainモデルを、次の順に選びます(上ほど優先)：

1. **ステップごとの`model = "provider:model"`** — 上で示した方法。モデル名だけを上書きし、解決された他のパラメーターはすべて保ちます。
2. ステップのロールやtapエージェントの定義(単純な`[[roles]]`項目、またはtapエージェントのマニフェストのロール)が宣言するモデル。
3. エージェントのタグをモデル名に対応づける`[taps]`の項目。
4. `[model]`セクション(設定に必須)。

## 関連項目

- [ワークフローのリファレンス](../usage/09-workflows.ja.md)
- [CI/CDのコードレビュー](01-ci-cd-code-review.ja.md)
- [複数エージェントへの委任](05-multi-agent-delegation.ja.md)
