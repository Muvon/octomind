# ガードレール：安全なAIエージェントの方針、フック、検証器

`.agents/guardrails.toml`でAIエージェントのガードレールを設定します。セッションの入力の変換、一致するツール呼び出しの拒否、フィードバックスクリプトの実行ができます。このガイドは、これらのルールを設定して実行の境界を確認するプロジェクトの開発者向けです。

ユーザーの依頼に照らした意味の確認には、Besydrプラグインがツール許可確認があります(既定でオン)。ツールの実行前に動きます。[Besydrプラグイン](14-supervisor.ja.md)と[Besydrの仕組み](https://besydr.com/docs/mechanics)を参照してください。

## 始める

プロジェクトのルートから、入力を変換するスクリプトを作ります：

```bash
mkdir -p .agents scripts
cat > scripts/prepare-input.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' 'Project rule: distinguish observed results from assumptions.'
cat
EOF
chmod +x scripts/prepare-input.sh
```

この項目を`.agents/guardrails.toml`に追加します(ファイルがなければ作成)：

```toml
[[pipe]]
name = "prepare"
command = "./scripts/prepare-input.sh"
roles = ["developer"]
```

新しいセッションを開始して読み込みます：

```bash
printf '%s\n' 'Explain the project rule added to this request.' | octomind run developer --format jsonl
```

pipeは入力の前にルールを付けます。以下の例はそのファイルの代わりか追加です。すべてに一致するpipeを複数組み合わせないでください。1つのメッセージに一致できるのは最大1つです。スクリプトの例はUnixと指定のインタープリターのインストールを前提にします。保存後に各ファイルを実行可能にしてください。`command`と`script`は実行ファイルのパスで、引数付きのシェルコマンド文字列ではありません。

## 概要

| 節 | 段階 | 働き | 副作用 |
|---|---|---|---|
| `[[pipe]]` | モデル前 | モデルが見る前にユーザーの入力を変換か検証 | 0以外の終了は強制停止。stdoutがユーザーメッセージを置き換える |
| `[[guard]]` | 呼び出し前 | ツールの実行をブロック | 合成のエラー結果をモデルに返す |
| `[[hook]]` | 結果の後 | ツール結果に対してスクリプトを実行 | 0以外の終了はスクリプトのstdoutをセッションのinboxに入れる(後のリクエストでシステム管理のフィードバックとして配信) |
| `[[validator]]` | ターン終了 | アシスタントの最後のメッセージの後にスクリプトを実行 | 0以外の終了は`<validation>`で包んだstdoutをセッションのinboxに入れる |

4つはすべて同じファイルに置きます。必須のものはなく、ファイルがなければ、手書きのルールはありません。プラグインはセッション用のルールを追加登録でき、Octomindはそれを手書きのルールの後に追加します([よくある質問](#よくある質問)を参照)。

**止められるものと促せるもの：** *ブロック*できるのは`[[pipe]]`と`[[guard]]`だけです。pipeはモデルが見る前にメッセージを止め、guardはツール呼び出しを実行前に止めます。`[[hook]]`と`[[validator]]`は*促す*だけで、フィードバックはツール結果を取り消さず、モデルが次のターンで読むメッセージをinboxに入れます。

## ファイルの場所

`<workdir>/.agents/guardrails.toml`。セッション開始時に新しく読み込みます。解析エラーはstderrに表示し、手書きのルールがないものとして扱います。壊れたファイルで対話セッションが落ちることはありません。誰も応答できない実行(パイプ入力や`--format`。`--daemon`の有無を問わない)は、解析エラーと0以外の終了で起動に失敗するため、強制するはずのルールなしで実行されることはありません。

ルールと実行時の履歴はセッション単位です。編集は即時反映されません。ルールの再読み込みと履歴のリセットには新しいセッションを始めてください。

ルールが実行するスクリプトは、ルールと一緒にスナップショットします。内容はルールの読み込み時に読み、実行のたびに作業ディレクトリのファイルではなく、Octomindのデータディレクトリ(`<data>/guardrails/`)の非公開のコピーの内容を実行します。そのためセッション中にpipe、hook、検証器のスクリプトを編集してもルールは変わらず動き、編集は次の再読み込みで適用されます。これにより、エージェントがスクリプトを書き換えてルールを変えたり無効にしたりすることも防ぎます。ルールの読み込み時になかったスクリプトは、セッション中に後から現れても取り込みません。

`$0`は非公開のコピーを指すので、隣のファイルを読むスクリプトは`dirname "$0"`ではなく`$OCTOMIND_SCRIPT_DIR`(元のスクリプトのディレクトリ)を使う必要があります。作業ディレクトリ基準の相対パスはそのまま動きます。`cwd`はセッションの作業ディレクトリのままです。

## 照合のDSL

`match`(guard、hook)内と`when`の項目(guard、検証器)内で使います：

```text
capability                       # any call to that capability
capability(regex)                # regex matched against full args JSON
capability(arg_name=regex)       # regex matched against a specific arg
```

- **capability** = tapのマニフェストか実行時のオーバーレイから解決した正確なMCPの機能名(例：`shell`、`filesystem-read`、`filesystem-write`)。照合は完全一致で、接頭辞やあいまい一致ではありません。ツール名やMCPサーバー名は、解決した機能の正確な名前でもある場合にだけ使えます。所有する機能のないツールは決して一致しません。
- **引数JSON全体への正規表現** = 呼び出しのparamsオブジェクトをJSONにシリアル化して照合。任意の引数の形に使います。
- **引数指定** = その引数の値だけに正規表現を照合。文字列の引数は直接(引用符なし)、配列・オブジェクト・数値はJSON形式で照合します。例：`paths=secret`は`paths=["a","b/secret.env"]`に一致します。対象が`["a","b/secret.env"]`になるためです。

> **1つの言葉、2つの名前空間。** 「capability」は3か所に現れ、**2つの別の意味**を持つので注意してください：
> - `match` / `when`の対象とhookのペイロード(`capability`項目 / `OCTOMIND_CAPABILITY`環境変数)では**機能名**(ツールを所有する解決済みのtap機能。例：`shell`、`filesystem-read`)です。
> - `[[guard]] has`では**MCPサーバー名**(ロールで有効な設定済み`[[mcp.servers]]`項目の名前。例：`core`、`runtime`、`orchestration`、`filesystem`)です。機能名ではないため、`has = "filesystem-read"`はそれが実際の設定サーバー名でもある場合にだけ動きます。

### ツール呼び出しが機能に解決される仕組み

`match` / `when`の対象と、hookの`capability`/`OCTOMIND_CAPABILITY`の値はすべて**機能名**を使います。Octomindは呼び出しの`(server, tool)`の組を次のように解決します：

1. **静的なtapマニフェストが先** — インストール済みの各機能の`allowed_tools`から`(server, tool) → capability`の対応表を作ります。機能の`allowed_tools`が`server:tool`(完全一致)か`server:*`(ワイルドカード)を含むと、その機能がツールを「所有」します。完全一致の項目は`server:*`より優先し、各対応表内では最初に見つかった所有者が採用されます。
2. **実行時オーバーレイのフォールバック** — 実行時の機能有効化が追加した静的サーバーのツール追加分を、正確なツール名で次に調べます。
3. **所有者がなければ一致なし。** どちらの参照項目もないツールは機能に解決されず、DSLの対象に一致しません。直接設定したツールも、インストール済みの機能がその`(server, tool)`の組を宣言していれば所有者を持てます。

つまりたとえば`view`ツールの機能名は、`allowed_tools`に`filesystem:view`(か`filesystem:*`)を含むtap機能で、サーバー名`filesystem`ではありません。`/mcp full`はサーバー名とツール名を示し、解決した機能の所有の対応は示しません。インストール済みの機能プロバイダーのファイルと、実際の観察にはhookのペイロードの`capability`の値を確認してください。下のhookは`match`フィルターなしで動き、機能の所有者がないローカルツールにも適用されます：

```toml
[[hook]]
on = "any"
script = ".agents/hooks/show-owner"
```

```bash
mkdir -p .agents/hooks
cat > .agents/hooks/show-owner <<'EOF'
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
print(json.dumps({key: payload[key] for key in ("tool", "capability")}), file=sys.stderr)
sys.exit(1)
EOF
chmod +x .agents/hooks/show-owner
```

`/loglevel debug`で実行してツールを呼びます。この診断スクリプトは1で終了するため、hook実行部がstderrをログに出します。stdoutが空なのでinboxへのフィードバックはありません。終わったら診断用のhookは削除してください。

```text
/loglevel debug
Use an available read-only tool to inspect the project directory.
/loglevel info
```

## `when`条件(符号つきの一覧)

`[[guard]]`(セッション全体の履歴)と`[[validator]]`(前回の実行以降の履歴)が使います。各項目は符号の接頭辞を持つDSLの対象1つです：

```toml
when = [
  "+filesystem-write",                  # was used
  "-shell(command=cargo test)",         # was NOT used
]
```

- `+target` = 対象の履歴の範囲に一致する呼び出しが1つ以上ある。
- `-target` = 対象の履歴の範囲に一致する呼び出しがない。

すべての`when`項目はANDです。履歴は実行前に記録する許可した呼び出しのセッションのログで、ブロックした呼び出しは入りません。後のツールエラーは、許可した呼び出しを消しません。

## `pipe`ガードレール：モデル前の入力変換

一致するスクリプトを、生のユーザー入力に対して**モデルが見る前に**実行します。スクリプトはstdinでユーザーメッセージを受け取り、そのstdoutがモデルに送るメッセージを置き換えます。0以外の終了は強制停止で、メッセージはモデルに送らずエラーを表示します。

ユーザーメッセージ1つに一致できる`[[pipe]]`は最大1つです。複数の一致はエラーです。

```toml
[[pipe]]
name    = "prepare"                        # required: identifier
command = "./scripts/prepare-input.sh"       # required: path relative to workdir
match   = ".*"                              # optional: regex on user message text
when    = "any"                             # optional: "first" | "any" (default)
roles   = ["developer"]                    # optional: role filter
```

### 意味

- すべてのユーザーメッセージで評価します(フィルターに従う)。
- フィルターの評価順(軽い順)：`roles` → `when` → `match`。
- メッセージごとに一致できるpipeは最大1つです。2つ以上一致するとエラーを表示し、メッセージはモデルに送りません。
- pipeはセッションの作業ディレクトリで実行します。
- 出力待ちのタイムアウト：300秒(hookと検証器と同じ)。stdinは並行して書き込みます。

### 項目

| 項目 | 型 | 必須 | 備考 |
|---|---|---|---|
| `name` | string | はい | 識別子。エラーメッセージと`PIPE_NAME`環境変数で使う |
| `command` | path | はい | スクリプトのパス。作業ディレクトリ基準か絶対パス |
| `match` | regex | いいえ | ユーザーメッセージの文章への正規表現。空はすべてのメッセージに一致 |
| `when` | enum | いいえ | `"first"`(最初のメッセージだけ)か`"any"`(既定、すべてのメッセージ) |
| `roles` | 文字列の一覧 | いいえ | ロールのフィルター。項目は実行中エージェントのタグに完全一致するか、そのnamespace(`:`の前)を指す。`developer`は`developer`と`developer:acme`に一致、`developer:acme`はそのバリアントだけ、`developer:default`は`developer` |

### スクリプトの取り決め

| 経路 | 用途 |
|---|---|
| **cwd** | セッションの作業ディレクトリ |
| **stdin** | ユーザーメッセージの生の文章 |
| **env** | `OCTOMIND_ROLE`、`OCTOMIND_WORKDIR`、`OCTOMIND_SCRIPT_DIR`、`PIPE_NAME`、`PIPE_RUN_COUNT`、`SESSION_MESSAGE_COUNT` |
| **stdout** | ユーザーメッセージを置き換える(空白除去せずそのまま使用) |
| **stderr** | debugレベルで記録。0以外の終了では拒否エラーに使う |
| **exit 0** | stdoutが新しいユーザーメッセージになる |
| **exit ≠ 0** | 強制停止。エラーを表示し、メッセージはモデルに送らない |
| **timeout** | 300秒。終了させて強制停止 |

### 環境変数

| 変数 | 説明 |
|---|---|
| `OCTOMIND_ROLE` | 現在のセッションのロール(例：`developer`) |
| `OCTOMIND_WORKDIR` | セッションの作業ディレクトリのパス |
| `OCTOMIND_SCRIPT_DIR` | 元のスクリプトのディレクトリ(`$0`はセッションのスナップショットのコピー) |
| `PIPE_NAME` | `[[pipe]]`項目の`name` |
| `PIPE_RUN_COUNT` | このセッションでこのpipeを呼び出した回数(`1`から) |
| `SESSION_MESSAGE_COUNT` | pipe処理の経路を通った件数。今回の試行を含み、pipeが一致しないか拒否しても数える。スラッシュコマンドの数ではない |

### 例：入力形式を検証する

```toml
[[pipe]]
name    = "validate"
command = "./scripts/validate-input.sh"
```

これを`scripts/validate-input.sh`として保存し、`chmod +x scripts/validate-input.sh`を実行します：

```bash
#!/usr/bin/env bash
set -euo pipefail
input=$(cat)
if [[ "$input" != Task:* ]]; then
  printf '%s\n' 'Start the request with Task: followed by the work to do.' >&2
  exit 1
fi
printf '%s\n' "$input"
```

このpipeをクイックスタートのpipeの代わりにして、次を試します：

```bash
printf '%s\n' 'Task: Explain the project layout.' | octomind run developer --format jsonl
```

既知のスラッシュコマンドは別に振り分けます。pipeで`/exit`や`/done`を禁止することはできません。

### 例：最初のメッセージにコンテキストを加える

すべてに一致する項目の代わりに、クイックスタートのスクリプトをこのpipeで使います：

```toml
[[pipe]]
name    = "context-enricher"
command = "./scripts/prepare-input.sh"
when    = "first"
roles   = ["developer"]
```
---

## `[[guard]]` — 呼び出し前の拒否ルール

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"   # required: DSL target on the call
has     = "filesystem"                   # optional: MCP server must be in merged config
when    = ["-filesystem-read"]           # optional: history filter
message = "rm -rf blocked."              # required: shown to the model
```

### 意味

- 宣言順に評価し、**最初の一致が採用されます**。
- すべての条件はAND。ルールは次の場合にだけ発火します：
  - `match`の対象が現在の呼び出しに一致し、かつ
  - すべての`has`項目が、マージされたロール設定のMCP**サーバー**名であり、かつ
  - すべての`when`項目がセッションの呼び出しログに対して満たされる。
- **`has`は機能名ではなくMCPサーバー名です。** 現在のロールで有効な設定済み`[[mcp.servers]]`項目の集合(例：`core`、`runtime`、`orchestration`、`filesystem`)に照らします。`match`/`when`の機能の語彙ではありません。マージ設定のサーバー名を読むもので、接続の稼働は確認せず、動的に登録されたすべてのサーバーは含みません。
- ルールが発火すると、呼び出しは実行部の前で**ブロック**されます。モデルは合成のツールエラー`[guardrail] <message>`を受け取ります。

### 項目

| 項目 | 型 | 必須 | 備考 |
|---|---|---|---|
| `match` | DSLの対象 | はい | 一致させる呼び出し |
| `has` | 文字列か一覧 | いいえ | 設定済みMCP**サーバー**名のフィルター(例：`core`、`filesystem`)。空はフィルターなし。機能名ではない。 |
| `when` | `+/-target`の一覧 | いいえ | 履歴のフィルター。空はフィルターなし |
| `message` | string | はい | モデルが見る文章 |

### 例：段階的なシェルの方針

これらの例には、インストール済みの機能の所有名`shell`と`filesystem-read`、および`has`を使う箇所では`filesystem`という設定済みサーバーが必要です。引数の文字列そのものに一致するもので、シェルの意味は解釈せず、同等の破壊的コマンドすべてを網羅しません。

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?\\s+/)"
message = "Refusing rm -rf on root paths."

[[guard]]
match   = 'shell(command=git push.*(?:--force(?:\s|$)|-f(?:\s|$)))'
message = "Force push blocked. Use --force-with-lease and ask first."

[[guard]]
match   = "shell(command=^ls\\b)"
has     = "filesystem"
when    = ["-filesystem-read"]
message = "Use the available file-listing tool instead of ls."
```

`has = "filesystem"`は`filesystem` MCPサーバーがマージしたロール設定にあることを確認し、`when = ["-filesystem-read"]`は`filesystem-read`*機能*がこのセッションでまだ使われていないことを確認します。2つの名前空間が協力します。

### 性能

guardは**まとめて、到着順に、ツール起動の前に**評価します。許可した呼び出しはセッションのログに記録するため、同じまとまりの次の呼び出しは、前の呼び出しが実行や成功する前でも`when`で見えます。ブロックした呼び出しは実行部に届かず、時間を無駄にしません。

---

## `[[hook]]` — 結果の後のスクリプト

```toml
[[hook]]
match  = "shell(command=^cargo build)"   # optional: filter on the call
result = "error\\[E\\d+\\]"              # optional: regex on result text
on     = "any"                           # optional: "success" | "error" | "any"
script = ".agents/hooks/cargo-summary.sh"   # required: path relative to workdir
```

### 意味

- 通常のツールのまとまりの完了後、切り詰めや要約とモデルへの配信の前に、各ツール結果が届くたびに発火します。
- 一致するすべてのhookが発火します(最初の一致だけではない)。複数のhookを組み合わせられます。
- ガードレールがブロックしたツールは飛ばします。合成の結果は実際の結果ではありません。
- スクリプトはツールのコンテキストをstdinと環境で受け取ります。終了コード0は何もせず、0以外はstdoutをセッションのinboxに入れます(後のリクエストでシステム管理のフィードバックとして配信)。stdoutは先に空白を除き、除いて空なら0以外の終了でも何も入れません。

### 項目

| 項目 | 型 | 必須 | 備考 |
|---|---|---|---|
| `match` | DSLの対象 | いいえ | 呼び出しのフィルター。空や空白はすべてのツール(フィルターなしとして扱う) |
| `result` | regex | いいえ | 結果の文章への正規表現。`result = ""`はすべてに一致する正規表現になる(空を飛ばす`match`と違い、空を含むすべての結果に一致) |
| `on` | enum | いいえ | `success`、`error`、`any`(既定) |
| `script` | path | はい | 作業ディレクトリ基準か絶対パス |

### スクリプトの取り決め

| 経路 | 用途 |
|---|---|
| **cwd** | セッションの作業ディレクトリ |
| **stdin** | JSON `{capability, tool, tool_id, params, result, success}`(`capability`は解決した機能名。どの機能も所有しないツールは`null`) |
| **env** | `OCTOMIND_CAPABILITY`、`OCTOMIND_TOOL`、`OCTOMIND_SUCCESS=1\|0`、`OCTOMIND_WORKDIR`、`OCTOMIND_SCRIPT_DIR` |
| **stdout** | 終了コードが0以外ならセッションのinboxに入れる。先に空白を除去 |
| **stderr** | 0以外の終了ではdebugログ。注入はしない。終了コード0のstderrは記録しない |
| **exit 0** | 何もしない |
| **exit ≠ 0** | 空白を除いたstdoutをinboxへ。除いて空なら何も入れない |
| **timeout** | 300秒。終了させて注入しない |

### 例：ビルドのたびにcargoのエラーを解析する

```toml
[[hook]]
match  = "shell(command=cargo (build|test|check))"
result = "error\\["
script = ".agents/hooks/cargo-summary.sh"
```

これを`.agents/hooks/cargo-summary.sh`として保存し(`jq`が必要)、実行可能にします：

```bash
#!/usr/bin/env bash
set -euo pipefail
payload=$(cat)
errors=$(printf '%s' "$payload" | jq -r '.result' | grep -oE 'error\[E[0-9]+\]' | sort -u || true)
[ -z "$errors" ] && exit 0
printf '%s\n' "Build emitted: $errors. Inspect the diagnostics before continuing."
exit 1
```

```bash
chmod +x .agents/hooks/cargo-summary.sh
printf '%s' '{"capability":"shell","tool":"shell","tool_id":"build-1","params":{"command":"cargo check"},"result":"error[E0308]: mismatched types","success":false}' | .agents/hooks/cargo-summary.sh
```

この直接の呼び出しは診断メッセージを表示して1で終了するはずです。Cargoは実行しません。

---

## `[[validator]]` — ターン終了のスクリプト

```toml
[[validator]]
name   = "test-before-done"
match  = "(?i)\\b(done|finished|completed)\\b"   # optional: regex on assistant message
when   = [                                        # optional: tool-history filter
  "+filesystem-write",
  "-shell(command=cargo test)",
]
roles  = ["developer"]                            # optional: role filter
script = ".agents/validators/remind-tests.sh"
```

### 意味

- アシスタントのターンの終わり(モデルがそれ以上のツール呼び出しなしに最後のメッセージを出した後)に一度発火します。
- 検証器ごとにセッションの呼び出しログのカーソルを持ちます。`when`は`call_log[cursor..]`、つまり**この検証器が前回実行された以降の呼び出し**に対して評価します。実行すると、カーソルは`call_log.len()`に進みます。
- すべてのフィルターはAND。何も設定しなければ毎ターン発火します(スキルのような動き)。
- ガードレールの検証器は**すべて**のアシスタントのターンの終わりに実行します(`roles`/`when`/`match`フィルターだけに従う)。スキルの`SKILL.md`のvalidateスクリプトとは別の仕組みで、`[skills].auto_validation`の設定フラグの影響を受け**ません**。そのフラグはスキルの検証器だけを制御します。
- 終了コードが0以外の場合、stdoutの空白を除き、`<validation validator="<name>">…</validation>`で包んでセッションのinboxに入れます。除いてstdoutが空なら、0以外の終了でも何も入れません。

### 項目

| 項目 | 型 | 必須 | 備考 |
|---|---|---|---|
| `name` | string | はい | 一意の識別子。カーソルとXMLタグに使う |
| `match` | regex | いいえ | アシスタントの最後のメッセージの文章に照合 |
| `when` | `+/-target`の一覧 | いいえ | 前回の実行以降の区間に対する履歴の確認 |
| `roles` | 文字列の一覧 | いいえ | ロールのフィルター。項目は実行中エージェントのタグに完全一致するか、そのnamespace(`:`の前)を指す。`developer`は`developer`と`developer:acme`に一致、`developer:acme`はそのバリアントだけ、`developer:default`は`developer` |
| `script` | path | はい | 作業ディレクトリ基準か絶対パス |

### フィルターの打ち切り順(軽い順)

1. **ロールのフィルター** — 一覧のどの項目も現在のセッションのロールに一致しなければ、検証器全体を飛ばします。
2. **`when`フィルター** — この検証器のカーソルから呼び出しログを切り出し、`+used / -unused`を確認します。
3. **`match`正規表現** — アシスタントの最後のメッセージの文章に正規表現を実行します。

3つのフィルターをすべて通った検証器だけがスクリプトを起動します。カーソルは、OSのプロセス起動の成功が分かる前の、**非同期の実行タスクを予約したとき**に進みます。起動の失敗、タイムアウト、0以外の終了でも、その履歴の区間は消費されます。

### スクリプトの取り決め

| 経路 | 用途 |
|---|---|
| **cwd** | セッションの作業ディレクトリ |
| **stdin** | JSON `{validator, role, assistant_text, triggered_by:[{capability,params}, …]}` |
| **env** | `OCTOMIND_VALIDATOR`、`OCTOMIND_ROLE`、`OCTOMIND_WORKDIR`、`OCTOMIND_SCRIPT_DIR` |
| **stdout** | 空白を除去し、終了コードが0以外なら包んでinboxに入れる |
| **stderr** | 0以外の終了ではdebugログ。終了コード0のstderrは記録しない |
| **exit 0** | 何もしない |
| **exit ≠ 0** | `<validation validator="<name>">stdout</validation>`をinboxへ。空白を除いてstdoutが空なら何も入れない |
| **timeout** | 300秒 |

`triggered_by`は、前回の実行以降の区間で`+used`の対象に一致した呼び出しの一覧です。検証器に`+used`の対象がなければ、代わりにその区間の**すべて**の呼び出し、つまり前回の実行以降に起きたことすべてが入るため、常時動く検証器も全体の活動を見られます。

### 例：編集後の確認を促す

履歴はテストの成功を証明できません。下の否定のshell条件は、一致する呼び出しが試されていないことを意味し、成功した実行がないことではありません。スクリプトは、ユーザーの検証の指示を尊重するようモデルに頼みます。

```toml
[[validator]]
name   = "test-after-edit"
when   = ["+filesystem-write", "-shell(command=cargo test)"]
script = ".agents/validators/remind-tests.sh"
```

これを`.agents/validators/remind-tests.sh`として保存し、実行可能にします：
```bash
#!/usr/bin/env bash
printf '%s\n' "Edits were attempted without a recorded cargo test call. Follow the user’s verification instructions and report validation limits."
exit 1
```

```bash
mkdir -p .agents/validators
# Save remind-tests.sh above in this directory before running chmod.
chmod +x .agents/validators/remind-tests.sh
```

### 例：常時動く応答の確認

```toml
[[validator]]
name   = "validation-statement"
script = ".agents/validators/validation-statement"
```

フィルターがないと、共通の応答の経路で毎ターンの終わりに実行します。この完全なスクリプトを`.agents/validators/validation-statement`として保存します：

```python
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
if "validation" not in payload["assistant_text"].lower():
    print("Include a validation statement describing what you checked and what remains unverified.")
    sys.exit(1)
```

```bash
chmod +x .agents/validators/validation-statement
printf '%s' '{"validator":"validation-statement","role":"developer","assistant_text":"Changed the docs.","triggered_by":[]}' | .agents/validators/validation-statement
```

この直接の確認はフィードバックを出して1で終了します。検証の文を含めると終了コード0になります。ガードレールの検証器には`[skills].max_retries`の上限がないため、問題に対処したらフィードバックを出さないようにスクリプトを設計してください。

---

## 履歴の仕組み(呼び出しログ)

通常のツールのまとまりでは、セッションは順序のある1つの呼び出しログ`Vec<(capability, params)>`を持ちます。**許可した**ツール呼び出しはすべて実行前に追加するため、外部ツールが後でエラーを返しても履歴に残ります。ブロックした呼び出しは実行されないので記録しません。

- `[[guard]]`の`when`はログ全体(セッション全体の履歴)を読みます。
- `[[validator]]`の`when`は`log[cursor..]`を読みます。カーソルは検証器ごとです。
- `[[hook]]`は`when`を使いません。結果ごとの反応です。

これらの条件は試した呼び出しを追うもので、結果ではありません。`+shell(command=cargo test)`の条件は、失敗したテストや同じまとまりの前の許可した呼び出しでも満たされます。成功を確認するには、実際のスクリプトの確認かツール結果を使ってください。

メインセッションの単一呼び出し`tap`の`capability`アクションはインラインで実行します。`[[guard]]`ルールは適用され、呼び出しログにも記録されますが、`[[hook]]`スクリプトは実行されません。ガードレールはプロセスやファイルシステムの完全なサンドボックスではありません。

---

## 実行の順序

```text
User sends message
  ├── run_pipe (pre-model):
  │     evaluate [[pipe]] rules (roles → when → match)
  │     at most one pipe may match; multiple = error
  │     if matched → spawn script, stdin = user message
  │       exit 0 → stdout replaces user message
  │       exit ≠ 0 → hard stop, error displayed
  │     if no match → pass through unchanged
LLM receives (possibly transformed) user message
LLM emits tool calls [t0, t1, …]
  ├── check_batch (pre-call):
  │     for each ti in arrival order:
  │       resolve capability
  │       evaluate [[guard]] rules
  │       if blocked → don't spawn, return synthetic error
  │       if allowed → record in call log; execute after batch checks
  ├── join_all (parallel tool execution)
  ├── run_hooks (post-result):
  │     for each (call, real result):
  │       evaluate [[hook]] rules
  │       spawn matching scripts in parallel
  │       non-zero exits with non-empty (trimmed) stdout → inbox push
  ├── truncate large plain-text outputs (a plugin may also condense them)
  ├── return results to the LLM
LLM produces final assistant message (no more tool calls)
  ├── run_turn_validators:
  │     for each [[validator]] in declaration order:
  │       role filter → when filter → match filter
  │       survivors spawn scripts; advance their cursors immediately
  │         (cursor moves regardless of exit code — "the validator ran")
  │       collect outputs; non-zero exits → wrap + inbox push
Inbox feedback flows into a subsequent API request as system-managed user-role content
```

---

## inboxのルーティング

hookと検証器の注入は**セッションのinbox**に入ります。スキルの検証器、予約メッセージ、webhookなどと同じ待機列です。セッションのループは次のAPIリクエストの前にinboxを空にします。空でない空白除去後のstdoutを持つ0以外で終了した各スクリプトは、inboxの項目を1つ作り、入れた順に流します。

ガードレールが出すinboxの発生元の種類(JSONL/WebSocket出力の`source_kind`項目)：

| 発生元 | いつ |
|---|---|
| `guardrail_hook` | `[[hook]]`のスクリプトが0以外で終了(空白除去後のstdoutが空でない) |
| `guardrail_validator` | `[[validator]]`のスクリプトが0以外で終了(空白除去後のstdoutが空でない) |

この2つの値で、同じ待機列を共有する他の発生元(`skill_validator`、`schedule`、`monitor`、`background_job`、`webhook`、`tap_run`、`skill`、`inject`)とガードレールの注入を区別できます。ガードレールの出力だけを取り出すには、JSONL/WebSocketのストリームを`source_kind`でgrepします。構造化出力のスキーマは[WebSocketサーバー](../integration/01-websocket-server.ja.md)を参照してください。

---

## 作成のこつ

- **緩く始め、徐々に厳しくする。** 間違った`[[guard]]`は実際の作業を止め、間違った`[[validator]]`はうるさいだけです。試行錯誤の間は検証器を使います。
- **条件つきルールには別々の`[[guard]]`ではなく`+used / -unused`を使う。** 2つのルールを`when`で組むほうが、履歴のない3つのルールより明快です。
- **スクリプトは速く保つ。** hookと検証器はターンの境界で同期実行するため、30秒のスクリプトは30秒の停止です。300秒のタイムアウトは安全策で、目標ではありません。
- **stdoutはメッセージ、stderrはデバッグ。** 雑音を注入するとモデルのコンテキストを消費し、別の応答を引き起こします。フィードバックはシステム管理で、新しいユーザーの指示ではありません。正確に書いてください。
- **まずスクリプトの動作を確認する。** 上のstdinの直接の例を使い、次に実際のセッションの注入を観察します。たとえばvalidation-statementの検証器を入れた状態で：

```bash
printf '%s\n' 'Reply with the single word Hello.' | octomind run developer --format jsonl \
  | jq 'select(.type == "injected") | select(.source_kind == "guardrail_validator")'
```

これはフィードバックのイベントを確認するもので、guardがツールを拒否したかではありません。guardはhookや検証器の注入イベントではなくツールエラーを返し、モデルのツール選択は変わることがあります。

---

## スキルとの違い

| | スキルの検証器(`programming-rust`など) | ガードレール(`[[validator]]`) |
|---|---|---|
| 出どころ | `<tap>/agents/<namespace>/skills/<name>/validate` | `.agents/guardrails.toml`(プロジェクト) |
| きっかけ | 有効なスキルと有効化した検証 | guardrailsファイルで宣言 |
| 状態 | スキルの自動有効化 | 呼び出しログへの検証器ごとのカーソル |
| フィルター | スキルが有効なら常に | `roles` + `when` + `match` |
| `[skills].auto_validation`の制御 | はい(フラグがスキルのvalidateスクリプトをオンオフ) | いいえ(ガードレールの検証器は常にターン終了で実行) |
| 包み | `<validation skill="…">` | `<validation validator="…">` |

inboxの経路と失敗で動く形は共通ですが、層が違います。スキルはプロジェクトをまたいで再利用し、ガードレールはプロジェクト内の方針です。

## よくある質問

**ルールが読み込まれないのはなぜですか。** 対話セッションでは、解析エラーがあると手書きのファイル全体が無効になります(非対話の実行は起動を拒否します)。TOMLの構文、正規表現のエスケープ、符号つきの`when`の項目、一意のpipe名と検証器名を確認してください。新しいセッションを始めてdebug出力を調べます：

```bash
octomind config --log-level debug
octomind run developer
```

**拒否ルールが一致しないのはなぜですか。** 対象はツール名ではなく解決した機能名です。上の所有のhookを使ってください。所有者がないツールは、フィルターなしのhookや別の強制の仕組みが必要です。`has`は設定のサーバーの所属を確認し、`roles`フィルターはエージェントのタグかnamespaceに一致します。

**スクリプトのフィードバックがないのはなぜですか。** hookと検証器は、0以外の終了で空でないstdoutだけを注入します。タイムアウトや起動失敗は修正のフィードバックを注入しません。実行権限とスクリプトのパスを確認してください。タイムアウトでは直接の子を終了させ、子孫プロセスの後片付けは保証しません。

**生成されたルールはこのファイルを上書きしますか。** いいえ。プラグインはセッション用のルールを登録でき、Octomindはそれを手書きのルールの後に追加します。Besydrプラグインは生成ルールでこれを行います(既定はオン)。`/learning evolution`コマンドで管理します。[学習](13-learning.ja.md)を参照してください。

## ソースの参照先

| 対象 | ソース |
|---------|--------|
| ファイルの形式と照合 | [src/config/guardrails.rs](../../src/config/guardrails.rs) |
| セッションの状態、所有、履歴 | [src/session/guardrails.rs](../../src/session/guardrails.rs) |
| pipeの実行 | [src/session/pipe.rs](../../src/session/pipe.rs) |
| hookと検証器 | [src/session/hooks.rs](../../src/session/hooks.rs) |
| まとまりの順序とinboxのルーティング | [src/session/chat/response/tool_execution.rs](../../src/session/chat/response/tool_execution.rs)、[src/session/inbox.rs](../../src/session/inbox.rs) |
| プラグインが登録するルール | [src/session/guardrails.rs](../../src/session/guardrails.rs)(`sync_plugin_rules`) |

## 関連項目

- [スキル](15-skills.ja.md)
- [ローカルツール](17-local-tools.ja.md)
- [トークン効率](16-token-efficiency.ja.md)
- [セッションをまたぐ学習](13-learning.ja.md)
- [WebSocketサーバー](../integration/01-websocket-server.ja.md)
- [設定リファレンス](../reference/03-config-reference.ja.md)
