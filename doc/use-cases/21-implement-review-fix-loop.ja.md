# レビューに通るまで変更を直し続ける

変更がレビューに通るまで、実装、独立したレビュー、修正を決まった回数の範囲内で繰り返す、有限のループを作ります。

## 問題

エージェントに変更の実装を頼み、レビューで抜けたケースに気づき、フィードバックを別のプロンプトに貼り直します。2回目の修正が新しい欠陥を持ち込むこともあります。実装、独立したレビュー、修正の回を、有限の停止点を持つ明示的な経路に沿って進めたいのです。

## 用意するもの

- 条件つきの辺と`max_transitions`を持つ[グラフワークフロー](../usage/09-workflows.ja.md)。
- 同じファイルを編集する役とレビューする役の[別々のロール](../usage/06-roles.ja.md)。
- Octofsが提供する[外部MCPツール](../usage/07-mcp-tools.ja.md)。
- 各判定を確認する[JSONL出力](../usage/11-structured-output.ja.md)。

## 前提条件

macOSかLinuxでBashを使います。Python 3と、[Octofs自身のインストールガイド](https://github.com/Muvon/octofs#installation)でOctofsをインストールします。
Octofsはファイルシステムとシェルのツールを提供します。Octomindはこれらを組み込みツールとして同梱していません。

```bash
bash --version
python3 --version
octofs --version
octofs mcp --help
octomind --version
octomind login
```

ログインの確認は`already signed in`を表示するはずです。そうでなければブラウザの手順を完了してください。ワークフローは`octohub:auto`を使います。この演習は新しいディレクトリで実行してください。実装と修正のステップがそこにPythonのモジュールを書きます。

## 手順

### 1. 演習を作り、Octofsの実行ファイルを特定する

サーバーのコマンドは必須の環境変数を使います。これにより、インストール先を仮定せずに実行ファイルを解決します。残りのコマンドのためにこのターミナルを開いたままにしてください：

```bash
mkdir review-loop-demo
cd review-loop-demo
export TUTORIAL_OCTOFS_BIN="$(command -v octofs)"
test -x "$TUTORIAL_OCTOFS_BIN"
octomind config --show
```

### 2. サーバーと2つのロールを登録する

この完全な設定の追加を、macOS/Linuxでは`~/.local/share/octomind/config/tutorial-review-loop.toml`に保存します。データや設定のパスを上書きする場合は、有効な基本設定の隣に保存してください。
`mcp`の引数は[文書化されたOctofsのstdio入口](https://github.com/Muvon/octofs#quick-start)です。

```toml
[[roles]]
name = "tutorial-implement"
system = """
Implement the supplied request in the current directory using the available
tools. Read existing files first. Change only slug.py. Never change tests.
Run python3 -m unittest -v test_slug.py and report its actual result.
Do not claim a successful check unless you ran it successfully.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view", "tutorial-fs:text_edit", "tutorial-fs:shell"]

[[roles]]
name = "tutorial-review"
system = """
Review the actual current files against the supplied request. Use view to
read them. You cannot execute tests: distinguish source inspection from
reported test results. Follow the requested output format. For reviews,
return actionable issues, or exactly NO ISSUES. For evaluation, use PASS or FIX.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view"]

[[mcp.servers]]
name = "tutorial-fs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS_BIN}}"
args = ["mcp"]
timeout_seconds = 60
tools = ["view", "text_edit", "shell"]
```

### 3. 動作の確認を保存する

`test_slug.py`を`review-loop-demo/`に保存します。実装はASCII文字を小文字にし、ASCII英数字以外の連続を1つのハイフンに置き換え、先頭と末尾のハイフンを除く必要があります。

```python
import unittest
from slug import slugify

class SlugTests(unittest.TestCase):
    def test_words(self):
        self.assertEqual(slugify("Hello World"), "hello-world")

    def test_punctuation(self):
        self.assertEqual(slugify("  Ship...It!! "), "ship-it")

    def test_empty(self):
        self.assertEqual(slugify(""), "")
        self.assertEqual(slugify(" !!! "), "")

    def test_digits_and_non_ascii(self):
        self.assertEqual(slugify("Release 42"), "release-42")
        self.assertEqual(slugify("café"), "caf")

if __name__ == "__main__":
    unittest.main()
```

### 4. 回数制限つきのグラフを保存する

`review-loop.toml`を`review-loop-demo/`に保存します。末端はすべて新しいセッションを使います。レビュー担当は訪れるたびに現在の作業ツリーを読むので、以前の実装の要約に頼らずに修正が見えます。

```toml
name = "slug-review-loop"
entry = "implement"
max_transitions = 12
max_cost = 3.0

[[steps]]
name = "implement"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Implement and test this request:\n{{input}}"

[[steps]]
name = "reviews"
parallel = true
min_success = 2
max_parallel = 2

[[steps.run]]
name = "correctness"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review correctness against:\n{{input}}"

[[steps.run]]
name = "edge_cases"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review boundary cases and unnecessary complexity:\n{{input}}"

[[steps]]
name = "verdict"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = """
Evaluate both reviews against the request. If both report NO ISSUES and
neither has an actionable concern, return exactly PASS with no other text.
Otherwise return FIX followed by every valid actionable issue. Never include
a standalone PASS line in a rejection.
Request: {{input}}
Reviews: {{reviews}}
"""

[[steps]]
name = "fix"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Apply valid review issues and rerun the tests.\nRequest: {{input}}\nVerdict: {{verdict}}"

[[edges]]
from = "implement"
to = "reviews"

[[edges]]
from = "reviews"
to = "verdict"

[[edges]]
from = "verdict"
to = "$end"
when = { matches = "(?m)^PASS\\s*$" }

[[edges]]
from = "verdict"
to = "fix"

[[edges]]
from = "fix"
to = "reviews"
```

### 5. 経路を検証してツールのアクセスを確認する

1つのステップから出る辺(ステップ間の経路)はファイルの順に判定します。最初に一致したものが選ばれ、最後の無条件の辺は必須のフォールバックです。
`when.output`がなければ、直前に完了したノード(ここでは`verdict`)を照合します。

テンプレートの`(?m)^PASS\s*$`は、長い却下の中を含め、回答のどこかの単独の`PASS`の行に一致します。大文字小文字を区別し、判定の意味は理解しません。そのため評価側のプロンプトは、却下時に`PASS`の行を禁じています。`contains`と`matches`の両方を指定すると、どちらかで辺が選ばれます。ANDではありません。

計画にグラフモード、入口`implement`、条件つきの出口、`fix`へのフォールバックが表示されることを確認します：

```bash
octomind config --validate
octomind workflow review-loop.toml --dry-run
octomind run tutorial-review
```

有効なツールを確認します。`tutorial-fs`では、レビュー担当には`view`だけが見えるはずです。確認したらセッションを終了します：

```text
/mcp full
/exit
```

### 6. 実装とレビューのサイクルを実行する

カウンターは、繰り返しの訪問を含む最上位ノードの実行を数えます。最初に成功する回は`implement`、`reviews`、`verdict`の3回の訪問です。修正の各サイクルはさらに3つ足します。並列のレビュー担当は、それぞれがモデルを呼びますがグラフの1ノードと数えます。使い切るとエラーで終了し、承認されたレビューではありません。

すべての子が同じファイルを見るよう、`review-loop-demo/`から実行します。費用の閾値は完了した作業の後に確認し、実行中のリクエストの厳密な上限ではありません：

```bash
printf '%s\n' \
  'Create slug.py exporting slugify(text). Lowercase ASCII letters; replace runs outside a-z and 0-9' \
  'with one hyphen; trim edge hyphens. Use only the standard library. Preserve test_slug.py.' \
  | octomind workflow review-loop.toml --format jsonl > review.jsonl
```

## 動作を確認する

独立した確認を実行します。4つのテストが成功して`OK`が出ることを確認し、最後の評価の回答を調べます。下の正確な`PASS`の確認は、ワークフローのテンプレートの複数行の正規表現より厳密です。

```bash
python3 -m unittest -v test_slug.py && python3 - <<'PY'
import json
from pathlib import Path
with Path("review.jsonl").open(encoding="utf-8") as stream:
    events = [json.loads(line) for line in stream]
verdicts = [e["content"] for e in events if e["type"] == "assistant" and e["step"] == "verdict"]
if not verdicts or verdicts[-1].strip() != "PASS":
    raise SystemExit(f"Expected a final PASS verdict, got {verdicts!r}")
if events[-1]["type"] != "cost":
    raise SystemExit("Missing final cost event")
print(f"Accepted after {len(verdicts)} evaluation(s)")
PY
```

## 応用

- **回答全体の判定を必須にする。** 辺の形を`\APASS\s*\z`に置き換え、TOMLのリテラル文字列として`'\APASS\s*\z'`と書きます。Rustの正規表現の絶対アンカーにより、他の文章に埋め込まれた`PASS`の行は一致しません。
- **修正サイクルを1回だけ許す。** `max_transitions`を`6`にします。最初の回に3ノード、修正1回に3ノードです。6番目のノードが別の修正に進むとワークフローは失敗します。
- **自分のリポジトリの確認を使う。** 許可する編集範囲と正確なテストコマンドを含め、ロール、依頼、レビュー担当のプロンプトを一緒に変えます。レビュー担当のファイルアクセスは、編集側のツールと分けてください。

## トラブルシューティング

**サーバーが起動できない。** ワークフローを起動するターミナルで`TUTORIAL_OCTOFS_BIN`をもう一度exportし、`test -x "$TUTORIAL_OCTOFS_BIN"`で確認します。`{{ENV:TUTORIAL_OCTOFS_BIN}}`のプレースホルダーは空でない実行ファイルのパスに解決される必要があります。

**グラフが上限に達した。** 保存された判定を読み、繰り返す問題を直してから再実行します。上限を増やすと作業は増えますが、進展は保証されません。失敗前に書いたファイルはディレクトリに残ります。

**PASSを含む却下をグラフが受け入れる。** 回答全体の正規表現の応用を使い、判定の全文を確認してください。照合は文字列だけで、周りの文章が一致した行と矛盾することは推測できません。

**エージェントはテストが通ったと言うが、自分の確認は失敗する。** ローカルのテストコマンドを観察できる結果としてください。`slug.py`とツールの出力を調べ、モデルの判定やワークフローの成功終了をテストの実行と同じと考えないでください。

## 関連項目

- [ワークフロー](../usage/09-workflows.ja.md)
- [ロール](../usage/06-roles.ja.md)
- [MCPツール](../usage/07-mcp-tools.ja.md)
- [構造化出力](../usage/11-structured-output.ja.md)
