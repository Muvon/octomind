# ワークフロー：複数エージェント・複数ステップのAIエージェントワークフロー

AIエージェントのワークフローで、ローカルのTOMLファイルやインストール済みのtapから、繰り返せる複数ステップのタスクをターミナルから直接実行します。このガイドは、CLI自動化向けの逐次、並列、ループ、条件、グラフの実行を扱います。

## 始める

これを`myflow.toml`として保存します。`assistant`は既定のエージェントで、組み込みのtapに含まれています：

```toml
name = "summarize"

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize this in one sentence:\n{{input}}"
```

```bash
octomind workflow myflow.toml --dry-run
printf '%s\n' 'The deployment succeeded. Two checks remain.' | octomind workflow myflow.toml --format jsonl
```

実際の実行は進捗と応答をstderrに表示します。構造化されたstdoutには`--format jsonl`を使います。指定しないとstdoutは空です。`--dry-run`はstdinを読まず、ステップも起動せずに計画を表示します。

セッション内の入力の前処理は[ガードレール](18-guardrails.ja.md#pipeガードレールモデル前の入力変換)を参照してください。

## 考え方

```text
stdin ─► octomind workflow NAME|file.toml
                    │
                    ├── step "spec"      → octomind run (subprocess)
                    ├── step "developer" → octomind run (subprocess)  ─┐
                    └── step "tester"    → octomind run (subprocess)  ─┘  loop
                    │
                    ▼
        stderr: per-step responses + progress, cost, tokens, totals (human)
        stdout: empty by default · --format jsonl → per-step + cost events · --dry-run → plan
```

ワークフローファイルは持ち運べるTOML文書で、メインの設定に追加するものはありません。ロールと必要なツールはすでに解決できる必要があります。各ステップは`octomind run --format jsonl`を呼び、JSONLのイベントログを受け、アシスタントの文章と費用・トークンの合計を蓄積して、取得した出力を次のステップに渡します。

## ワークフローを選ぶ

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml

# If research appears in the list, run that installed tap workflow
echo "research this topic" | octomind workflow research

# List public tap workflows
octomind workflow

# Validate + print execution plan without spawning anything
octomind workflow myflow.toml --dry-run
```

- 選んだローカルファイルや取得したtapのワークフローは、stdinを読む前にTOMLとして解析し検証します。そのため`--dry-run`はstdinを読みません。tapのワークフローはさらに公開のtapロールに限定し、ローカルファイルは限定しません。
- 実際の実行にはstdinが必要です(`--dry-run`は不要)。ターミナルのstdin(パイプなし)も、空のパイプ(前後の空白を除くと空)も、同じエラー`workflow requires input via stdin`で失敗します。
- stderrは、各ステップのアシスタントのメッセージ(`enable_markdown_rendering`がオンならmarkdownとして描画)、進捗の行、ステップごとの統計、警告、最後の合計という人向けの表示を受け取ります。**stdoutは既定で空**です。stdoutに機械可読の結果を出すには`--format jsonl`(ステップごとの`assistant`と最後の`cost`イベント。[機械可読の出力](#機械可読の出力jsonl形式)を参照)、計画の表示には`--dry-run`を渡します。

## ファイル形式

次の完全な例を`my-workflow.toml`として保存します。ステップの`role`はエージェント名です。例は`developer`を使いますが、ローカルの`[[roles]]`の名前にも置き換えられます。専門性が必要なステップは、事前に読み込むスキルを列挙します(例：`skills = ["spec-authoring"]`)。示すモデル名は明示的な上書きで、同梱の既定ではありません。設定したプロバイダーで使える必要があります。

```toml
name        = "my-workflow"
description = "Specify, implement, review, and score a requested change"

# ── Sequential step (the default) ─────────────────────────────────────
[[steps]]
name    = "spec"
role    = "developer"   # any installed role or tap agent name
prompt  = """
User request:
{{input}}

Write a tight implementation spec.
"""
session = "fresh"               # "fresh" (default) | "continue"
timeout = 0                     # seconds; 0 = no timeout (default)
retries = 0                     # extra attempts on failure (default 0)
# model = "anthropic:claude-sonnet-4-6"   # optional main-purpose name override
# skills = ["code-review"]              # use an exact installed skill name
# capabilities = ["cron", "docker"]      # exact capability names, forwarded through OCTOMIND_CAPABILITIES

# ── Parallel block — sub-steps run concurrently ───────────────────────
[[steps]]
name     = "review"
parallel = true

  [[steps.run]]
  name   = "security"
  role   = "developer"
  prompt = "Security review of:\n{{spec}}"

  [[steps.run]]
  name   = "performance"
  role   = "developer"
  prompt = "Performance review of:\n{{spec}}"

# ── Loop block — generator/evaluator refine pattern ───────────────────
[[steps]]
name           = "refine"
loop           = true
max_iterations = 3                                       # default 10
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"            # see "Session modes" below
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nCode:\n{{developer}}\nReply NO ISSUES only when verification passes."

# ── Conditional block — branch on a pattern match ─────────────────────
[[steps]]
name        = "route"
conditional = true
condition   = { output = "spec", contains = "security" }
on_match    = ["deep-dive"]
on_no_match = ["quick-summary"]

  [[steps.run]]
  name   = "deep-dive"
  role   = "developer"
  prompt = "Deep analysis:\n{{spec}}"

  [[steps.run]]
  name   = "quick-summary"
  role   = "developer"
  prompt = "One-line summary:\n{{spec}}"

# ── Final step ────────────────────────────────────────────────────────
[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score 1-10:
{{developer}}

SCORE: <n>/10
"""
```

保存した後にそのファイルを実行します：

```bash
octomind workflow my-workflow.toml --dry-run
printf '%s\n' 'Build a JSON-to-CSV CLI in Rust' | octomind workflow my-workflow.toml
```

## グラフのルーティング

順序つきのワークフローは引き続き既定です。同じ種類のステップを回数制限つきの制御フローグラフとしてつなぐには、`entry`、`max_transitions`、順序つきの`[[edges]]`を宣言します：

```toml
name            = "review-cycle"
entry           = "implement"
max_transitions = 12

[[steps]]
name   = "implement"
role   = "developer"
prompt = "Implement:\n{{input}}"

[[steps]]
name    = "review"
role    = "developer"
session = "continue"
prompt  = "Review the implementation. Reply PASS when complete."

[[steps]]
name    = "fix"
role    = "developer"
session = "continue"
prompt  = "Apply this review:\n{{review}}"

[[edges]]
from = "implement"
to   = "review"

[[edges]]
from = "review"
to   = "$end"
when = { contains = "PASS" }

[[edges]]
from = "review"
to   = "fix"       # required unconditional route, declared last

[[edges]]
from = "fix"
to   = "review"
```

ノードからの辺は宣言順に判定します。条件つきの辺は、`when.output`で別の出力を指定しない限り、直前に終了したノードの出力を判定します。すべてのノードは無条件の辺をちょうど1つ持ち、最後に宣言する必要があります。`$end`は予約された終端です。循環は許され、`max_transitions`がノード実行の総数を厳密に制限します。

既存のすべてのステップの種類がグラフのノードになるため、組み合わせに再帰構文は不要です。並列ブロックは、ループ、条件ブロック、別の並列ブロック、前のノードに経路を向けられます。`entry`も`[[edges]]`もなければ、宣言順の動作は変わりません。すぐ実行できる並列レビューと修正のサイクルは[`config-templates/workflow-graph.toml`](../../config-templates/workflow-graph.toml)にあります。

## 変数の置換

すべてのステップのプロンプトは**3回の処理**で展開します：

**1回目：ワークフロー変数。** プロンプト内のどこでも、`{{name}}`は次に置き換わります：

| 変数           | 値                                                                  |
|--------------------|------------------------------------------------------------------------|
| `{{input}}`        | stdinの生の内容(前後の空白を除去)                                        |
| `{{step_name}}`    | 名前で指定した、前に完了したステップの出力全文          |
| `{{parallel_step}}`| 並列**ブロック**の名前は全サブステップの出力の連結、展開したサブステップの名前はその全レプリカの出力の連結([並列](#parallelモードtrueで並行実行)を参照)。**動的並列ブロック**(`match`あり)では、ブロック名はテンプレート内で項目ごとのループ変数で、ファンアウト完了後は連結したブロック出力になる([動的ファンアウト](#動的ファンアウトmatch)を参照)。 |

未知の`{{var}}`はこの回では**そのまま**残し、次の回で組み込みとして扱えるようにします。

**2回目：組み込みのプレースホルダー。** 続いて、チャットと同じように次の組み込みを展開します(プロンプトで引用符なしで使う)：

| プレースホルダー      | 展開される内容                                              |
|------------------|---------------------------------------------------------|
| `{{DATE}}`       | 現在の日時                                       |
| `{{CWD}}`        | プロジェクトの作業ディレクトリ                               |
| `{{SHELL}}`      | 検出したシェル                                          |
| `{{OS}}`         | OS                                        |
| `{{BINARIES}}`   | PATHで使える開発用バイナリ                    |
| `{{ROLE}}`       | 解決したロール名                                  |
| `{{SYSTEM}}`     | システム情報の要約                                     |
| `{{CONTEXT}}`    | プロジェクトのコンテキストのまとまり                                  |
| `{{GIT_STATUS}}` | 作業ディレクトリの`git status`                   |
| `{{GIT_TREE}}`   | Gitが追跡するファイルツリー                                   |
| `{{README}}`     | プロジェクトのREADMEの内容                                 |

> 最初のステップより前に実行する検証は、上の組み込みを受け付けます。`{{input}}`、宣言したステップ名、これらの組み込みのいずれでもない`{{var}}`は、どのステップも実行する前に*unknown variable*として拒否されます。

**3回目：コンテキストファイルの取り込み。** `<context>path</context>`や`<context>path:start:end</context>`ブロックは、指定したファイルの内容をXMLで描画したものに置き換えます(チャットと同じ方法)。行の範囲だけを取り込むには`path:start:end`を使います。すべてのステップのプロンプトで実行するため、ステップは*自分の*応答に`<context>src/main.rs</context>`ブロックを出すこともでき、`{{that_step}}`を埋め込む次のステップはファイルを取り込んで受け取ります。

順序つきのワークフローでは、前方参照(前のステップからの`{{later}}`)は実行前に拒否します。グラフのワークフローは宣言済みの出力をファイルのどの順でも許しますが、選んだ経路がまだ生成していない場合は実行時に失敗します。
ステップ名はすべてのサブステップを含めファイル全体で一意である必要があります。`<context>`ブロックは`{{ }}`ではなく山括弧を使うため、変数参照とは扱いません。

たとえば、`spec`の後にこの逐次ステップを追加すると、その出力とソースファイルの両方を含められます：

```toml
[[steps]]
name = "source-review"
role = "developer"
prompt = "Review in {{CWD}}:\n{{spec}}\n<context>src/main.rs:1:40</context>"
```

## ステップの種類

### 逐次(既定)

解決したプロンプトで`octomind run`を1回実行します。フラグは不要で、`parallel`/`loop`/`conditional = true`のない`[[steps]]`テーブルは逐次です。

逐次ステップ(並列・ループ・条件ブロック内のサブステップを含む)の任意の項目：

| 項目 | 既定 | 説明 |
|-------|---------|-------------|
| `session` | `"fresh"` | セッション再利用の方針([セッションモード](#セッションモード)を参照) |
| `timeout` | `0` | 子プロセスを終了させるまでの秒数。0はタイムアウトなし |
| `retries` | `0` | 0以外の終了や空の出力での追加試行 |
| `model` | _(ロールの既定)_ | このステップのmain用途のモデルを上書き。`provider:model`形式(例：`anthropic:claude-sonnet-4-6`)。子プロセスに`--model`として渡す。指定するなら空にできない。 |
| `workdir` | _(オーケストレーターのcwd)_ | 子の作業ディレクトリ。相対パスはオーケストレーターのcwdが基準。実行時に存在するディレクトリである必要がある。 |
| `skills` | _(環境を継承)_ | 最初のターンの前に子プロセスで強制読み込みするスキル名の一覧。`OCTOMIND_SKILLS`(カンマ区切り)として渡す。対話セッションの環境変数読み込みと同じ仕組み。 読み込めないスキルがあると、ステップは`Skill <name> not found`で失敗します。 |
| `capabilities` | _(環境を継承)_ | 最初のターンの前に強制読み込みする、インストール済みの正確な機能名。`OCTOMIND_CAPABILITIES`(カンマ区切り)として渡す。別名やあいまい一致はない。 |
| `readonly` | `false` | ステップのエージェントを`--readonly`で起動する。MCPの`readOnlyHint`注釈がtrueのツールだけが提供され実行できるため、シェルはなく委任もできない。`true`か`false`。 |

### `parallel`モード：trueで並行実行

サブステップは並行して実行し、ブロックの完了前に合流します。次の最上位ステップは全サブステップの完了後にだけ始まります。サブステップは互いを参照できず、外側のスコープだけです。

並列サブステップの`session = "continue"`は**警告なしに無視されます**。並列のサブステップは常に新しいセッションで実行します。セッションの再利用は、ループの反復やグラフの繰り返し訪問を含む逐次実行に適用します。

**ブロックの項目**(`parallel = true`の`[[steps]]`テーブル)：

| 項目 | 既定 | 説明 |
|-------|---------|-------------|
| `min_success` | _(すべて)_ | ブロックが成功するために必要な最小のレプリカ成功数(`count`展開後のブロック全体)。不安定な分岐をファンアウトで許容する。範囲外は事前検証エラー。 |
| `max_parallel` | _(無制限)_ | 同時に実行するレプリカの上限(セマフォで制御)。省略すると全部同時に起動。1以上。 |

**異なるモデルやプロンプト**は、単に名前つきのサブステップです。各々が自分の`model`と`prompt`を持ちます。専用の「モデル掃引」項目はありません。分岐ごとに`[[steps.run]]`ブロックをコピーします(名前が一意なので各分岐を参照できます)。ファンアウトの項目は、同一のサブステップを繰り返す`count`だけです：

| 項目 | 既定 | 説明 |
|-------|---------|-------------|
| `count` | _(1)_ | このサブステップを**変更せずに**N回実行する(同じ`role`、`model`、`prompt`)。サンプリングで出力が変わり、集約側が最良を選ぶか統合する(best-of-Nサンプリング)。同じブロックをN回コピーする省略形。2以上。並列サブステップ**だけ**で有効で、他では拒否。 |

```toml
name = "parallel-candidates"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2          # two successes out of five replicas are enough
# max_parallel = 4       # optional concurrency cap

  # Same task on two different models → two named sub-steps.
  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve:\n{{input}}"

  # Best-of-3 with one model + prompt → use count instead of copy-pasting.
  [[steps.run]]
  name   = "sampler"
  role   = "developer"
  prompt = "Solve:\n{{input}}"
  count  = 3
```

**集約の変数。** 並列ブロックの完了後、後のステップで2種類の`{{var}}`が使えます：

- `{{<sub-step-name>}}` — `count`つきのサブステップは、`── <name> #N ──`の見出しの下に**全レプリカの出力を連結**したものになります。単純なサブステップは従来どおり生の出力1つになります。
- `{{<parallel-step-name>}}` — **全サブステップの(集約した)出力の連結**になるため、集約側は分岐を1つずつ列挙せずにブロック全体を参照できます。

失敗したレプリカ(`min_success`の範囲内)は、両方の連結で飛ばします。

### 動的ファンアウト(`match`)

ここまではすべて**静的**で、分岐はファイルで固定です。**実行時に決まる**数の分岐にファンアウトするには(例：プランナーのステップが一覧を出し、項目ごとに1分岐が欲しい)、並列ブロックに`match`正規表現を追加します。これがあるとブロックは**動的**モードになります：

- `match`は、明示的に指定した`source`の出力に適用する正規表現です。一致ごとに1分岐です。
- ブロックのサブステップは**ちょうど1つ**で、項目ごとのテンプレートです。
- ブロック自体の名前が**ループ変数**です。テンプレート内の`{{<block-name>}}`は*この分岐の一致した項目*(1つのタスク)になります。各分岐の出力は**サブステップの名前**の下に蓄積するので、後のステップは`{{<sub-step-name>}}`を読めば*全分岐の連結*を得ます。
- 項目の文章は正規表現の**キャプチャグループ1**です(正規表現で定義が必須)。前後の空白を除き、空の一致は捨てます。
- 分岐数は実行時まで分かりません。`max_parallel`が同時実行を制限し、`max_cost`は分岐の実行中にも適用されます(費用の予算を参照)。`min_success`は絶対数です。

```toml
name = "dynamic-research"

[[steps]]
name   = "plan"
role   = "developer"
prompt = "Break this into independent research tasks, each wrapped in <task>…</task>:\n{{input}}"

[[steps]]
name         = "research"
parallel     = true
source       = "plan"
match        = "(?s)<task>(.*?)</task>"   # one branch per <task> block
max_parallel = 4
min_success  = 1
  [[steps.run]]
  name   = "researcher"
  role   = "developer"
  prompt = "Research this task thoroughly:\n{{research}}"     # {{research}} = THIS branch's one task

[[steps]]
name   = "summary"
role   = "developer"
prompt = "Synthesize all findings:\n\n{{researcher}}"         # {{researcher}} = every branch's output joined
```

`(?s)`はタスクの本文が複数行にまたがることを許し、`(.*?)`は非貪欲なので各`<task>…</task>`が別の項目になります。ファンアウト中、2つの名前は別の役割を持ちます。`{{research}}`(ブロック)はループ変数で分岐ごとに一致した1タスク、`{{researcher}}`(サブステップ)は全分岐の出力を蓄積します。ブロック完了後は`{{researcher}}`とブロック自体の出力`{{research}}`の両方が連結結果を持ちます。すぐ実行できるコピーは[`config-templates/workflow-research.toml`](../../config-templates/workflow-research.toml)にあります。

### ループ(`loop = true`)

サブステップは各反復の中で順に実行します。反復の間に、指定したステップの出力に対して`exit_when`を確認します：

- `exit_when = { output = "tester", contains = "NO ISSUES" }` — 部分文字列の一致
- `exit_when = { output = "tester", matches = "^PASS" }` — Rustの正規表現の一致
- `output`を省くと直近のステップの出力を判定

終了せずに`max_iterations`に達すると、ループは最後の反復の出力とstderrへの警告で抜けます(ワークフローは**失敗しません**)。

### 条件(`conditional = true`)

`condition`は前のステップの出力を判定します(`exit_when`と同じ形)。一致すれば`on_match`の名前を実行し、そうでなければ`on_no_match`を実行します。飛ばしたサブステップの名前は、後の置換で空文字列になります。

`condition`で`output`を省くと、直近に完了したステップを判定します。**どの**ステップもまだ完了していない場合(条件が最初のステップ)、ワークフローは`conditional step '<name>': no prior step output to test`で失敗します。

## セッションモード

| モード                          | 動作                                                              |
|-------------------------------|------------------------------------------------------------------------|
| `session = "fresh"`(既定) | 呼び出しごとに新しいセッション。以前のセッション履歴は再利用しない。セッションのファイルとツールの副作用は残ることがある。                 |
| `session = "continue"`        | 初回は新しいセッションでIDを記憶。成功した実行の後の実行(ループの2回目以降や再試行)は、`/done`の送信を試みてから同じセッションを再利用する。一度も成功していない段階の再試行は、新しいセッションを始める。自動の再利用はこのワークフロー呼び出し内に限る。 |

**継続セッションのプロンプトのルール：** 継続セッションの*初回*は、テンプレートのプロンプトを送ります。前の呼び出しが成功した後の実行では、テンプレートのプロンプトを直前のステップの生の出力に**置き換えます**。セッションはすでに全コンテキストを持つので、反応する最新の信号だけで足ります。これにより、生成側とテスト側のループを、反復ごとに仕様全体を送り直さずに回せます。

各ステップは自分のセッションIDを持ちます。ループでは`developer`と`tester`が独立した履歴を蓄積します。生成されるセッション名は`wf-<sanitized-workflow-name>-<step-name>-runN`の形です(ワークフロー名とステップ名はASCIIの英数字と`-`に整形。Nは共有のセッションディレクトリで予約)。ワークフローはこの呼び出しの間だけこれらの名前を覚え、後の実行では再利用しません。保存されたセッションファイルは削除されず、ファイルシステムの変更も取り消されません。

## 費用の予算(`max_cost`)

`max_cost`は、ワークフローの1回の実行が使う金額のUSDでの厳格な上限です。実行の費用が上限に達すると、どのステップもモデルへのリクエストを送りません。逐次と並列のステップ、再試行、ループ、そしてステップが起動するすべて(委任したエージェント、履歴の圧縮、入れ子のワークフロー)が対象です。実行中のリクエストは最後まで進むため、超過はその時点で動いているプロセス1つにつきリクエスト1回までです。

`[[steps]]`テーブルの前に正のUSD額を設定します。例：

```toml
name = "budgeted-summary"
max_cost = 1.0

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize:\n{{input}}"
```

`max_cost`を省くと上限はありません。`--dry-run`は設定した金額を表示します。

停止した実行は0以外で終了します。上限で止まったステップは再試行しません。最後のリクエストがちょうど上限に達した実行は正常に終了します。

価格が不明なモデルへのリクエストは`0`として数えるため、実行は上限に近づきません。そのとき実行のレポートには`unpriced: true`が入ります。

プロセスをまたいで費用を数えるため、ワークフローは台帳(一時ディレクトリ内の非公開ファイルで、実行の終了時に削除)を持ちます。各ステップのプロセスはモデルの応答ごとに1行を追記します。プラグインが報告する費用も数えますが、プラグイン自身のリクエストは上限で止まりません。台帳をステップに渡す変数は[環境変数](../reference/04-environment-variables.ja.md)、セッションの費用の項目は[設定リファレンス](../reference/03-config-reference.ja.md)を参照してください。

## 再試行とタイムアウト

- `retries = N` — 失敗時の追加試行は最大N回(既定0は1回の試行)。
- ステップは、子プロセスが0以外で終了する**か**、アシスタントの出力がないと「失敗」です。
- `timeout = S` — 子プロセスを終了させるまでの秒数(既定0はタイムアウトなし)。タイムアウトは再試行の判断で失敗扱いです。
- 再試行をすべて使い切ると、ワークフローは`step '<name>' failed after <N> attempts: <reason>`で0以外で終了します。`<reason>`は最後の試行の失敗で、例は`failed exit code Some(1) (attempt N/N)`、`timed out after Ss (attempt N/N)`、`produced no assistant output (attempt N/N)`、または失敗した実行ファイルを示す起動エラーです。

各試行を制限するには、次のテーブルより前の逐次ステップにこれらの項目を設定します(既存の値を置き換え)：

```toml
timeout = 300
retries = 1
workdir = "."
```

プロンプトのプレースホルダーと`<context>`の展開は、子の起動前にオーケストレーターで実行します。`workdir`の設定は子プロセスのディレクトリを変えるもので、最初の展開に使う基準ディレクトリは変えません。

## 最初から最後までの例

この生成とテストのループを`gan.toml`として保存します。構築、レビュー、採点を行います：

```toml
name   = "gan"

[[steps]]
name   = "spec"
role   = "developer"
prompt = "User request:\n{{input}}\n\nWrite an implementation spec."

[[steps]]
name           = "refine"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nImplementation:\n{{developer}}\nReply NO ISSUES only when verification passes."

[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score this 1-10:
Spec: {{spec}}
Code: {{developer}}
Verdict: {{tester}}

SCORE: <n>/10
VERDICT: <PASS|FAIL>
"""
```

実行します：

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow gan.toml
```

### ファンアウトから集約(複数モデル)

これを`fanout.toml`として保存すると、同じタスクを3モデルで並列実行し、1つの失敗を許容して、集約側が最良の回答を選んで統合します。各分岐は独自の`model`を持つ名前つきサブステップです。すぐ実行できるコピーは[`config-templates/workflow-fanout.toml`](../../config-templates/workflow-fanout.toml)にあります。

```toml
name        = "fan-out-aggregate"
description = "Same task on three models in parallel, one judge synthesizes"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2                     # one model may fail; two is enough

  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gemini"
  role   = "developer"
  model  = "google:gemini-3-pro"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

[[steps]]
name   = "judge"
role   = "developer"
prompt = """
Independent solutions to the same task, one per model:

{{candidates}}

Pick the strongest, fix any flaws, and produce one final answer.
"""
```

`{{candidates}}`(ブロック名)は、`── opus ──`、`── gpt ──`、`── gemini ──`の見出しの下に3分岐の出力を連結します。`{{opus}}` / `{{gpt}}` / `{{gemini}}`で各分岐を直接参照もできます。実行します：

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow fanout.toml
```

## 進捗の出力(stderr)

進捗はすべて**stderr**に出ます。表示はstderrがターミナルかどうかで異なります：

- **対話(stderrがTTY)：** 各ステップは`╭ <name>`の枠を開き、実行中は動くスピナーが最新のストリームイベントと薄い累計(経過時間・費用・⚒ツール)を表示します。終了するとスピナーを消し、枠を`╰ ✓ <name>  …stats`で閉じます。
- **パイプやリダイレクト：** スピナーはなく、イベントは届いた順に`│ `のレールの下に表示します。表示するのは`ToolUse`(`▸ tool · server`と引数)、`Skill`、`Status`、`McpNotification`、`Retry`、`Error`です。アシスタントの文章、思考、費用のイベントはここに出ません。失敗したツール呼び出しは、ステップと合計の統計の`⚒N ✗F`に表れます。

色と費用集計の列を省いた実行の抜粋は次のとおりです：

```text
workflow · my-workflow

╭ spec
│ ▸ shell · octofs
╰ ✓ spec  2.1s  · 1240 tok  · ⚒3

╭ developer  [1/3] refine
╰ ✓ developer  8.4s  · 3208 tok  · ⚒12

╭ tester  [1/3] refine
╰ ✓ tester  3.2s  · 1450 tok  · ⚒2
· loop 'refine' exit at iteration 1

╭ evaluator
╰ ✓ evaluator  1.8s  · 890 tok  · ⚒0

total · 15.5s  · 6788 tok  · ⚒17
```

- 並列のサブステップは実行中のイベントを表示せず、ブロックの終了時にそれぞれ結果の行を1つ出します。
- ヘッダーは`workflow · <name>`です。実際のフッターには所要時間、費用の集計、トークン、ツール数が入ります。
- ループ内では枠のタイトルに`[i/max] <loop-name>`が付きます。
- 失敗した試行は`╰ ✓ …`ではなく`╰ ✗ <name>  <reason>`で閉じます。
- `⚒N`はツール呼び出し数で、失敗があると`⚒N ✗F`(Fは失敗した呼び出し)になります。

**数値の出どころ。** 統計は`octomind run --format jsonl`が出すJSONLストリーム(費用、トークン合計、イベントごとのツール追跡)から取ります。ステップごとの`cost`、`input_tokens`、`output_tokens`は`cost`イベントのペイロードから取り、**表示するトークン合計は`session_tokens`**(実行が報告するセッション全体の合計)で、`input + output`ではありません。ツール数は随時数えます。`⚒N`は`ToolUse`イベントごとに、`✗F`は失敗した`ToolResult`ごとに増えます。所要時間は子プロセスの実時間です。フッターは全ステップの所要時間、費用、トークン、ツール数を合計します。

> **継続セッションのステップは呼び出しごとの差分を報告します。** `session = "continue"`のステップの子プロセスは、再開のたびに*累計*のセッションの費用とトークンを報告します(ループの反復や再試行)。Octomindはそのステップのセッションが報告済みの分を差し引くため、ステップの行とフッターの合計は報告済みの利用額を二重に数えません。これがないと、N回の改良ループは費用を約N倍(複利的に)過大に数えます。新しいステップと並列ステップは呼び出しごとに新しいセッションで、そのまま報告します。

## 機械可読の出力：JSONL形式

通常の実行はstdoutに何も書きません。stderrで見るものです。ワークフローの結果をプログラムで使うには`--format jsonl`を渡します：

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
```

するとstdoutは改行区切りのJSONになります：

- 逐次ステップは完了時に`assistant`イベントを1つ出します：
  `{"type":"assistant","content":"…","step":"<step-name>","session_id":""}`。最後が逐次ステップなら、その`assistant`イベントが最終結果です。実行が並列ブロックで終わる場合、最後のイベントは最後のサブステップの出力だけなので、まとめた1つの結果が必要なら逐次の集約ステップを追加してください。全並列分岐の合流後、サブステップごとに1イベント(サブステップ名がキー)を出し、そのサブステップの累積した出力を運びます。ブロック単位の集約と動的`match`ブロックのループ変数は出しません。
- ワークフローの成功完了時に、集計の合計(`session_tokens`、`session_cost`、入力・出力・キャッシュ・推論のトークン内訳)を持つ`cost`イベントを末尾に1つ出します。`session_id`は空です。ワークフローには再開できる単一のセッションがありません。
- `workflow_report`イベントは同じ合計と、モデルを実行するステップごとの項目`{"name", "cost", "tokens", "result"}`をファイル順に持ちます。ステップの開始時と終了時、支出が増えている間は5秒ごと、そして実行がどう終わっても最後に1回出力します。最後のイベントは終了理由も持ちます（`end_reason`：`finished`、`failed`、`cost_limit`、`canceled`）。`result`は`pending`、`running`、`ok`、`failed`、`canceled`、`cost_limit`、`skipped`のいずれかです。複数回実行したステップは、失敗した試行も含めて合算します。コストは常に数値です。価格が不明なリクエストは`0`として数え、そのときイベントとステップに`unpriced: true`が入ります。

SIGTERMやSIGINTを受けると、ワークフローはステップを止め、`workflow_report`イベントを出力してから、そのシグナルで終了します。ステップを止めた時点で実行中だったリクエストは数えません。無効なファイルなどで開始前に失敗したワークフローはイベントを出力しません。

ステップごとの進捗は、どちらのモードでもstderrに出ます。実際の実行で結果のイベントをstdoutに出すのは`jsonl`だけです。`--format`が受け付けるのは`plain`(既定)と`jsonl`だけです。

## セッション内から実行する

セッションからtapワークフローを起動する方法は2つあります。どちらも、入力をstdinに、セッションの環境を引き継いで`octomind workflow <name> --format jsonl`を実行し、最後のステップの`assistant`の文章を返します。

- `/workflow`はインストール済みのtapワークフローを一覧し、`/workflow <name>`はその定義を表示します。`/workflow <name> <input…>`は実行し、終了するまでコマンドは戻りません。名前より後はすべてそのままの入力です。
- `tap`ツール：`tap(action="workflow", name="<name>", input="…")`はバックグラウンドのtap実行として動かし、エージェントの返答と同じように結果をセッションのinboxに注入します。名前なしの`tap(action="workflow")`は一覧します。`tap(action="stop", session=<id>)`は実行中のものを終了します。[MCPツール](07-mcp-tools.ja.md#tapツールtapのエージェントを実行する)を参照。

ここで名前で解決するのはtapのワークフローだけです。ローカルのTOMLパスはCLIだけの機能です。

## 実行計画を確認する

`octomind workflow myflow.toml --dry-run`はファイルを検証し、実行グラフを解決して、計画を**stdout**に表示します。(これは*既定の*実行が出す唯一のstdoutです。`--format jsonl`はさらにステップごとの`assistant`と`cost`イベントを流します。上を参照。)`octomind run`プロセスは起動せず、stdinも読みません(検証はstdinのステップの前に実行し、`--dry-run`はその直後に戻ります)。トークンを払う前の健全性確認に使ってください。

```bash
octomind workflow myflow.toml --dry-run
```

## ベストプラクティス

1. **プロンプトは焦点を絞る。** 各ステップは別のセッションです。多段階のタスクを1ステップに詰め込まないでください。
2. **改良ループには`session = "continue"`を使う。** プロンプトを前のステップの出力に置き換えることで、生成側とテスト側のループが成り立ちます。
3. **`max_iterations`を設定**してループの反復を制限し、追加の制御として`max_cost`とステップごとのタイムアウトを使います。
4. 外部依存で止まる可能性があるステップには **`timeout`を設定**します。
5. 未解決の変数や誤記を捕まえるため、**変更のたびに`--dry-run`** を使います。
6. 解決されたロールを上書きすべきステップにだけ`model`を設定して、**ステップのモデルを意図して選びます**。
7. **合計を見る。** ワークフローの費用が想定より高い場合は、stderrのステップごとの統計でどのステップかがわかります。
8. **グラフのノードは最上位に保つ。** 深く入れ子にせず、既存の並列・ループ・条件ブロックを辺で組み合わせます。

## 対象外

意図的に対応していないもの(シェルの組み合わせか`octomind run`の直接呼び出しを使ってください)：

- CLIの`--var key=value`の変数注入(入力はstdinだけ)
- `default.toml`内のワークフロー定義(外部ファイルだけ)
- ワークフローのセッション名の呼び出しをまたぐ自動再利用
- 専用のワークフロー成果物の項目(ステップはツールでファイルを書けます)

## よくある質問

**stdoutが空なのはなぜですか。** `--format jsonl`を使います。2つの経路を別々に取得するには：

```bash
printf '%s\n' 'Summarize the deployment status' | octomind workflow myflow.toml --format jsonl > result.jsonl 2> progress.log
```

**グラフで変数が失敗するのはなぜですか。** 選んだ経路で、生成側が利用側より先に実行される必要があります。グラフモードではファイルの順序だけでは利用可能かは決まりません。

**成功せずにループが止まったのはなぜですか。** `max_iterations`に達すると警告を出して最新の出力を保ちます。評価側のプロンプトで終了の合図を明確にし、判定を確認してください。

**dry-runは通ったのに実行が失敗するのはなぜですか。** dry-runは構造を確認するもので、ロールの実行、認証情報の確認、ステップの`workdir`の存在の確認はしません。名前つきtapワークフローを解決するために取得することがあります。

## 検証

事前確認(すべて、どのステップの実行前にも厳密に失敗します)：

- ファイルが存在し、正しいTOMLである。
- ステップ名がファイル全体で一意。
- `'input'`は予約語(ステップ名を`input`にできない)。
- すべての`{{var}}`は`input`、組み込みのプレースホルダー(`{{DATE}}`、`{{CWD}}`、`{{CONTEXT}}`、`{{GIT_STATUS}}`…)、宣言した出力のいずれかを参照する。順序つきは生成側が宣言順で前にある必要があり、グラフは生成側の実行前に選んだ経路が利用側に届くと実行時に失敗する。
- 静的な`parallel`ステップはサブステップが2つ以上、`loop`は1つ以上のサブステップと`exit_when`、`conditional`は`condition`と`on_match` / `on_no_match`の少なくとも一方を持つ。
- `matches`の正規表現がコンパイルできる。
- どのステップでも`model`を指定するなら空文字列でない。
- `max_cost`を設定するなら正の有限の数。
- グラフモードは`entry`、`max_transitions >= 1`、少なくとも1つの辺が必要。すべての辺の先は存在するか`$end`で、すべてのノードは到達可能で最後の無条件の経路をちょうど1つ持ち、`$end`への経路が少なくとも1つ到達可能。
- `count`は並列サブステップにだけあり、2以上。
- `min_success`を設定するなら1からブロックのレプリカ総数の間、`max_parallel`を設定するなら1以上。
- `max_iterations`は1以上。
- `match`のある並列ブロック(動的)：`source`が利用できる出力を指し、正規表現がコンパイルでき、サブステップが**ちょうど1つ**で、テンプレートは`count`を使わない。`min_success`(設定時)は1以上。

## ソースの参照先

- [CLI](../../src/commands/workflow.rs)
- [ワークフローのTOML項目](../../src/workflow/schema.rs)
- [検証](../../src/workflow/validate.rs)
- [ルーティング、セッション、費用の集計](../../src/workflow/run.rs)
- [子プロセスと環境](../../src/workflow/proc.rs)

## 関連項目

- [コマンドとエージェント](10-commands-and-layers.ja.md)
- [構造化出力](11-structured-output.ja.md)
- [ガードレール](18-guardrails.ja.md)
- [Tapシステム](../integration/04-tap-system.ja.md)
