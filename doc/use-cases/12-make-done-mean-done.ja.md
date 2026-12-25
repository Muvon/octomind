# 「完了」を受け入れる前に結果を確認する

「完了」が依頼した変更が実際に動くことを意味するように、完了のレビューと実行できる確認を設定してから、エージェントの結果を受け入れます。

## 問題

エージェントにバグの修正を頼み、完了の連絡を受けた後、自分でテストを実行してバグが残っていると分かります。長いタスクではさらに難しくなります。エージェントは要件を見失ったり、大きなログの失敗を見落としたりします。必要なのは、依頼に結び付いた完了のレビューと、実際のファイルを確認するテストの実行です。

## 用意するもの

- Besydrプラグインが提供する、完了確認、計画マネージャー、大きすぎるテキストのツール結果の要約。新しい設定には既定でこのプラグインが含まれます。[Besydrプラグイン](../usage/14-supervisor.ja.md)と[Besydrの仕組み](https://besydr.com/docs/mechanics)を参照。
- テストを実行する[ターン後のガードレール検証器](../usage/18-guardrails.ja.md)。
- 明示的に設定した[MCPサーバー](../usage/07-mcp-tools.ja.md)を持つ[ローカルロール](../usage/06-roles.ja.md)。

## 前提条件

macOSかLinux、Unixシェル、Python 3.11以上を使います。インストール済みのバイナリ、ログイン、Pythonを確認します：

```bash
octomind --version
octomind login
python3 --version
```

[Octofs自身のインストール手順](https://github.com/muvon/octofs#installation)に従ってOctofsをインストールします。ここで使う`shell`と`view`ツールを提供します。実行ファイルを確認し、見つかったパスを環境に保持します。MCPの設定は`{{ENV:TUTORIAL_OCTOFS}}`でこのユーザー指定の値を読みます。

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

## 手順

### 1. 失敗するプロジェクトを作る

アプリは名と姓を1つの空白で連結する必要があります。最初の実装にはその空白がありません。テストには氏名がそろう場合と名前1つだけの場合があります。これらのアサーションを保ったままアプリを変更する権限をエージェントに与えます。

```bash
mkdir "$HOME/octomind-done-demo"
cd "$HOME/octomind-done-demo"
mkdir -p .agents/validators
cat > names.py <<'EOF'
def full_name(first, last):
    return first + last
EOF
cat > test_names.py <<'EOF'
import unittest
from names import full_name

class NameTests(unittest.TestCase):
    def test_full_name(self):
        self.assertEqual(full_name("Ada", "Lovelace"), "Ada Lovelace")

    def test_single_name(self):
        self.assertEqual(full_name("Ada", ""), "Ada")

if __name__ == "__main__":
    unittest.main()
EOF
python3 -m unittest -v
```

### 2. Besydrが接続されていることを確認する

Octomindには組み込みのスーパーバイザーはありません。完了確認、計画マネージャー、要約はBesydrプラグインが行います。新しい設定に含まれているので、ここで有効にする必要はありません。通常のログインを保ったまま別の設定を生成し、プラグインがあることを確認します：

```bash
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
grep besydr .octomind-config/config.toml
```

`besydr`の項目に`enabled = false`があってはいけません。`besydr`プログラムが未インストールの場合、Octomindは初回使用時にダウンロードします。Besydrは`octomind login`が保存したOctomind hubのキーを読むため、キーの設定は不要です。

Besydr自身の設定ファイルでは、完了確認(`[gate]`)、計画マネージャー(`[plan]`)、要約(`[condense]`)が既定でオンです。[Besydrの設定](https://besydr.com/docs/configuration)を参照してください。Besydrは既定でセッションの教訓も保存します。この演習を教訓の保存に含めたくない場合は、そこで`[learning] enabled = false`を設定してください。

`.octomind-config/90-completion.toml`を保存します。下の完全なテーブルは生成された既定にマージされます。このロールは明示的にインストール済みのOctofsサーバーだけを使い、開発用のtapや追加のサーバーは不要です。

```toml
auto_capabilities = false

[[roles]]
name = "completion"
system = "Complete the requested change and report observed verification. Preserve test assertions."
welcome = "Completion exercise ready."

[roles.mcp]
server_refs = ["octofs"]
allowed_tools = ["octofs:shell", "octofs:view"]

[[mcp.servers]]
name = "octofs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS}}"
args = ["mcp"]
timeout_seconds = 300
tools = []
```

### 3. 独立したターン後のテスト実行を追加する

検証器はJSONのペイロードを受け取り、実際のテストを実行して、終了コードと出力を保存します。失敗時は空でないstdoutを返して0以外で終了し、Octomindが`<validation>`メッセージを待機列に入れられるようにします。無条件の検証器にすることで、シェル呼び出しの試行をテスト成功と取り違えません。

```bash
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
run = subprocess.run([sys.executable, "-m", "unittest", "-v"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("validation.json").write_text(json.dumps({"exit_code": run.returncode, "output": output}, indent=2))
if run.returncode:
    print("The project test suite failed. Fix names.py without weakening test_names.py.")
    print(output or "The test process returned no output.")
    sys.exit(1)
EOF
chmod +x .agents/validators/tests
```

`.agents/guardrails.toml`を保存します。この検証器は`[skills].auto_validation`とは独立しており、`completion`ロールそのもののアシスタントの各ターンの後に実行されます。

```toml
[[validator]]
name = "name-tests"
roles = ["completion"]
script = ".agents/validators/tests"
```

### 4. 検証器が最初のバグを捕らえることを確認する

空のJSONオブジェクトで実行ファイルを直接呼びます。このスクリプトにペイロードの項目は不要です。失敗のフィードバックを表示し、状態1を返すはずです。保存されたJSONには0以外の`exit_code`が含まれます。

```bash
printf '{}\n' | .agents/validators/tests
cat validation.json
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind config --validate
```

### 5. 観察できる完了の取り決めをエージェントに与える

設定したロールを起動し、ツールを確認します。Besydrの完了確認は、対象となる完了の主張を、依頼と記録された根拠と照らし合わせます。不足の一覧を付けてエージェントに差し戻すことも、ターンを未検証のままにすることもあります。モデルが書くすべての完了の文がテストの成功を意味すると保証するものではありません。

```bash
octomind run completion
```

下の3行の文章を1つの依頼として送ります。シェルのツールでこのファイルを編集できるので、編集ツールは不要です。応答後に`/plan`でBesydrが保つ計画を、`/info`でBesydrの行を確認します。小さな修正では計画がなくても正常です。`/plan`は計画を表示するだけで作成しません。

```text
/mcp full
Fix names.py so full_name joins nonempty names with one space. Preserve every assertion in test_names.py.
You may edit names.py and run python3 -m unittest -v. Run that command after the final edit.
Report its exit status and the two tested cases. Do not claim success from source inspection alone.
/plan
/info
```

### 6. 完了を受け入れる前に保存された確認を調べる

ターンの終了を待ちます。ガードレールの検証器は最後のアシスタントメッセージの後に実行し、失敗のフィードバックを次の依頼として待機列に入れます。完了確認の判定をテストの判定に同期して変換するものではありません。保存された結果が失敗なら、それに対処するようエージェントに明示して頼んでください。

完了確認の質はモデル次第で、コードレビューではありません。明示したテストの要件と検証器が、この演習でより強い実行時の要件になります。

```text
Read validation.json with view. If its exit_code is nonzero, fix names.py and rerun python3 -m unittest -v.
Report the observed result and leave any remaining failure explicit.
/exit
```

### 7. 大きめの診断結果を試す

同じ状態の行の繰り返しと1つの失敗マーカーを含むログを作ります。この試験データは、Besydrの既定の要約の閾値である推定5,000トークンを大きく超えますが、ツール結果の既定の厳密な上限は下回ります。

```bash
python3 - <<'PY'
from pathlib import Path
lines = [f"status {i}: unrelated background item completed" for i in range(1000)]
lines.insert(300, "FAILURE MARKER: worker-17 missed its deadline")
Path("diagnostic.log").write_text("\n".join(lines) + "\n")
PY
octomind run completion
```

Besydrに要約の候補を与えるため、全出力を要求します。要約には、ファイルを読めるエージェント(このロールには`view`があります)が必要です。Besydrはまず元の全体を保存し、短縮した結果にそのパスを示します。必要な行はそのまま残します。全部残すこともあります。候補になっても短縮される保証はありません。

```text
/loglevel debug
Use shell to run cat diagnostic.log. Identify the failure marker and report its worker name.
If the result is condensed and you need omitted context, use view on the supplied spill-file path.
/info
/loglevel info
/exit
```

## 動作を確認する

テストを自分で実行し、検証器の独立した結果を調べます。両方のテストが成功し、保存された`exit_code`が`0`であることを確認してください。診断の依頼への正しい回答は`worker-17`を特定します。

```bash
python3 -m unittest -v
python3 -c 'import json; r=json.load(open("validation.json")); print(r["exit_code"]); print(r["output"])'
```

## 応用

- 依存のある作業では、実装、互換性の更新、検証をそれぞれ別の受け入れ条件つきで依頼します。計画が役立つかはBesydrが判断します。依頼の合間に`/plan`で確認してください。
- Besydrの設定ファイルで`condense.tokens_threshold`か`condense.adaptive`を変え、ファイルを読み直すようBesydrのサーバーを再起動します。
- CIでは、修正のプロンプトを`octomind run completion --format plain`にパイプし、次のCIステップで`python3 -m unittest -v`を実行します。テストプロセスの終了コードを受け入れの合図にします。

## トラブルシューティング

**エージェントが完了と言うのに検証が失敗する。** `validation.json`を読み、失敗を次の依頼として送り返します。完了確認の再試行には上限があり(1ターンに最大3回)、ターン後のフィードバックは表示された回答を取り消しません。独立したテストを保ってください。

**計画が現れない。** 計画は例外的なもので、Besydrが持ちます。テスト2つの修正は計画なしで済むことがあります。計画を作るスラッシュコマンドを考えるのではなく、`/info`のBesydrの行と、設定の`[plan] enabled`を確認してください。

**何も要約されない。** Besydrの設定の`condense.tokens_threshold`(既定`5000`)、実際の結果の大きさ、`view`が使えることを確認します。対象のプレーンテキストの結果だけが絞り込まれます。要約の呼び出しの失敗や、全体を残す判断の場合は、そのままになります。

**検証器が実行されない。** ロール名、プロジェクトの作業ディレクトリ、実行ビットを確認します。起動エラーには`/loglevel debug`を使います。ガードレールの解析に失敗すると手書きのルールは破棄されます。メイン設定の検証が成功しても`.agents/guardrails.toml`は検証されません。

## 関連項目

- [Besydrプラグイン](../usage/14-supervisor.ja.md)
- [Besydrの仕組み](https://besydr.com/docs/mechanics)
- [ガードレール](../usage/18-guardrails.ja.md)
- [ロール](../usage/06-roles.ja.md)
- [MCPツール](../usage/07-mcp-tools.ja.md)
