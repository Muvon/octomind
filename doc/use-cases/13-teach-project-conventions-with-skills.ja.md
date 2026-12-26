# 毎回繰り返さずにプロジェクトの規約を適用する

プロジェクトの規約を、常設の指示、再利用できるスキル、実行できる確認にまとめ、関係するすべてのセッションに適用します。

## 問題

同じ変更を何度も直すことになります。補助関数の命名が違う、ドメインのコードが通信ライブラリを取り込む、もっともらしい実装をエージェントが完了と言う。毎回のプロンプトでルールを繰り返すと時間がかかり、それでも漏れます。必要なのは、常設のプロジェクト指示、関係する作業で有効になるスキル、実行できる確認です。

## 用意するもの

- セッション開始時に読み込む[プロジェクトの`AGENTS.md`指示](../usage/03-configuration.ja.md)。
- [内容による有効化ルールを持つ、namespace所有のスキル](../usage/15-skills.ja.md)。
- スキルと検証器(結果を確認するスクリプト)を収めた[ローカルtap](../integration/04-tap-system.ja.md)(Octomindが読み込むエージェントとスキルのフォルダー)。
- [`/skill`の確認と切り替え](../reference/02-session-commands.ja.md)。
- ファイルを読みコマンドを実行する、明示的に設定した[MCPサーバー](../usage/07-mcp-tools.ja.md)。

## 前提条件

macOSかLinux、Unixシェル、Python 3.11以上を使います：

```bash
octomind --version
octomind login
python3 --version
```

[インストール手順](https://github.com/muvon/octofs#installation)でOctofsをインストールします。実行ファイルを確認し、見つかったパスを`{{ENV:TUTORIAL_OCTOFS}}`の設定の値としてexportします：

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

リモートのスキルパックは不要です。ローカルtapとスキルは以下で自分で作ります。

## 手順

### 1. プロジェクトと常設の指示を作る

試験用のコードには、前後の空白を誤って残すcustomer-labelの関数があります。プロジェクトの境界は単純です。`domain.py`は純粋な関数を持ち、名前はsnake_caseを使います。

```bash
mkdir "$HOME/octomind-conventions-demo"
cd "$HOME/octomind-conventions-demo"
mkdir -p project-tap/agents/conventions/skills/customer-domain
cat > domain.py <<'EOF'
def customer_label(customer_name):
    return customer_name
EOF
cat > AGENTS.md <<'EOF'
Keep domain.py independent of transport, database, and filesystem code.
Preserve the public customer_label(customer_name) function.
Change only domain.py for this exercise. Do not weaken check_conventions.py.
Run python3 check_conventions.py after your final edit and report its result.
EOF
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. 規約を実行できる定義として書く

この確認は、すべての関数名と引数を調べ、ドメインモジュールのimportを拒否し、customer labelの動作を確認します。できあがったファイルを調べるため、よく書かれた最終回答だけでは満たせません。

`customer_label("  Ada  ")`が前後の空白を返すため、最初の実行は失敗する必要があります。

```bash
cat > check_conventions.py <<'EOF'
import ast
from pathlib import Path
import re
import runpy
import sys

def check():
    tree = ast.parse(Path("domain.py").read_text())
    for node in ast.walk(tree):
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            raise ValueError("domain.py must remain import-free")
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.name):
                raise ValueError("function names must use snake_case")
        if isinstance(node, ast.arg):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.arg):
                raise ValueError("parameter names must use snake_case")
    namespace = runpy.run_path("domain.py")
    label = namespace["customer_label"]
    if label("  Ada  ") != "Ada":
        raise ValueError("customer_label must strip surrounding whitespace")
    if label(customer_name="Ada Lovelace") != "Ada Lovelace":
        raise ValueError("customer_label must preserve internal spaces")

try:
    check()
except Exception as error:
    print(f"CONVENTIONS FAIL: {error}")
    sys.exit(1)
print("CONVENTIONS PASS")
EOF
python3 check_conventions.py
```

### 3. スキルと有効化ルールを作る

`project-tap/agents/conventions/skills/customer-domain/SKILL.md`を下の内容そのままで保存します。ディレクトリ名とfrontmatterの名前は一致する必要があります。`name`と`description`の両方が必須です。

スキルのパスが、これから作るローカルロールの名前と一致する`conventions` namespaceに結び付けます。tapのスキルでは`domains:`を省きます。ルール1行の2つの条件はANDで、`domain.py`が存在し、かつ新しいユーザーの依頼に`customer`という語が必要です。行を分けるとORになります。

```markdown
---
name: customer-domain
description: Implement customer domain functions with the project's naming and dependency conventions.
rules:
  - file(domain.py) content(customer)
---
Keep domain.py import-free. Put transport and persistence work outside this module.
Use snake_case for every function name and parameter.
Preserve customer_label(customer_name); strip surrounding whitespace and keep internal spaces.
Read the current implementation before editing it.
Run python3 check_conventions.py after the final edit.
Report the observed result. Do not claim a check passed from reading its source.
```

検出パスに空でないファイルを保存したことを確認します：

```bash
test -s project-tap/agents/conventions/skills/customer-domain/SKILL.md
```

### 4. tap内にスキルの検証器を追加する

下のコマンドでスクリプトを保存します。スキルの検証器は、第1引数に`assistant`、stdinに最終のアシスタントの文章を受け取ります。この検証器はその文章を読み捨て、実際のプロジェクトを確認します。

検証器が0以外で終了してstderr(stderrが空ならstdout)にエラーを出力すると、Octomindはその文章をエージェントに送り返して修正させます。終了コード0はスキルの失敗回数をリセットします。`skill-validation.json`で、どの確認が実行されたかがわかります。

```bash
cat > project-tap/agents/conventions/skills/customer-domain/validate <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

sys.stdin.read()
run = subprocess.run([sys.executable, "check_conventions.py"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("skill-validation.json").write_text(
    json.dumps({"exit_code": run.returncode, "output": output}, indent=2)
)
if run.returncode:
    print(output or "The convention check failed without output.", file=sys.stderr)
    sys.exit(1)
EOF
chmod +x project-tap/agents/conventions/skills/customer-domain/validate
printf 'Proposed change.\n' | project-tap/agents/conventions/skills/customer-domain/validate assistant
```

### 5. 自動の有効化と検証をオンにする

`.octomind-config/90-conventions.toml`を保存します。この完全な`[skills]`テーブルは両方の仕組みを有効にし、スクリプトのタイムアウトは60秒、スキルごとの失敗は3回までです。有効化のタイムアウト項目は予約されています。示したファイルと内容のルールはプロセス内で評価します。

```toml
auto_capabilities = false

[skills]
auto_activation = true
auto_validation = true
activation_timeout = 3
validation_timeout = 60
max_retries = 3

[[roles]]
name = "conventions"
system = "Follow project instructions and active skills. Make the requested change and verify the result."
welcome = "Convention exercise ready."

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

`project-tap`を`tutorial/conventions`という名前のローカルtapとして登録します。Octomindが検証器を実行するのは、現在tap内のスキルだけです。同じスクリプトを`.agents/skills`に置いても実行されません。

```bash
octomind tap tutorial/conventions ./project-tap
octomind config --validate
octomind run conventions
```

### 6. 自動の有効化を確認して修正する

依頼を1つのメッセージとして送ります。自動有効化には空白以外の文字が8文字以上必要で、このルールには`customer`という語が必要です。スキルが有効になると、その指示がモデルのコンテキストに追加されます。

応答後、`/skill`で`customer-domain`が有効と表示されるはずです。規約確認のツール出力を探し、「動作を確認する」で保存された検証結果を調べます。

```text
/mcp full
Fix the customer label function so it strips surrounding whitespace and preserves internal spaces.
/skill
/exit
```

### 7. 新しいセッションで手動の有効化を確認する

ロールをもう一度起動します。プロジェクトの`AGENTS.md`指示はスキルの有効化と関係なく読み込まれます。

```bash
octomind run conventions
```

タスクを送る前に、そのスキルをオンに切り替えて一覧を表示します。手動の有効化はルールを評価しません。`conventions`のセッションでは、修飾なしの名前で検証器つきのスキルを有効にします。同じ切り替えをもう一度入力するとオフになります。`/skill`の一覧表示は何も切り替えません。

```text
/skill customer-domain
/skill
Explain the active naming and dependency rules, then run python3 check_conventions.py without editing files.
/exit
```

## 動作を確認する

独立した確認を実行し、スキルの検証器が書いた記録を調べます。`CONVENTIONS PASS`と、保存された`exit_code`が`0`であることを確認してください。`/skill`の有効な項目は読み込みの証拠で、JSONファイルはスクリプトが実行された証拠です。

```bash
python3 check_conventions.py
python3 -c 'import json; r=json.load(open("skill-validation.json")); print(r["exit_code"]); print(r["output"])'
```

## 応用

- 指示だけのスキルには`.agents/skills/customer-domain/SKILL.md`を使い、検証器は省きます。プロジェクトのスキルは、frontmatterの`domains: conventions`で自動の有効化に対応します。検証器の自動検索には引き続きtapが必要です。
- `OCTOMIND_SKILLS=customer-domain octomind run conventions`で登録済みスキルを事前に読み込めます。有効化ルールは飛ばし、カンマ区切りの正確なスキル名を使います。
- 内容の条件を`content(review)`に置き換えるとレビューの依頼で有効になります。別のきっかけには2行目のルールを追加します。tapのスキルはロール(`:`より前のタグ)のnamespaceに置いてください。

## トラブルシューティング

**スキルが一覧にあるのに有効にならない。** 所有ディレクトリ、ルール、ディレクトリ名とfrontmatterの名前の一致を確認します。スキルを追加した後は再起動してください。自動有効化は、「ok」のように空白以外の文字が8文字に満たないメッセージを飛ばします。

**検証器が実行されない。** `validate`は登録したtap内に置き、`auto_validation`を有効にし、スクリプトを実行可能にします。`/loglevel debug`で起動とタイムアウトのエラーが表示されます。これらのエラー自体は修正のフィードバックを生みません。

**エージェントが指摘を受け取らなくなる。** 記録された失敗が3回になると、この例のスキル検証器は再試行をやめます。根本の問題を直して新しいセッションを始めてください。出力のない0以外の終了はフィードバックを生みません。

**別のスキル本文が読み込まれる。** frontmatterの名前で、tapがプロジェクトやグローバルのスキルディレクトリより優先されます。一意のスキル名を使い、ディレクトリ名と同じにしてください。`allowed-tools`のメタデータはMCPの権限を付与しません。

## 関連項目

- [設定とプロジェクトの指示](../usage/03-configuration.ja.md)
- [スキル](../usage/15-skills.ja.md)
- [Tapシステム](../integration/04-tap-system.ja.md)
- [セッションコマンド](../reference/02-session-commands.ja.md)
- [MCPツール](../usage/07-mcp-tools.ja.md)
