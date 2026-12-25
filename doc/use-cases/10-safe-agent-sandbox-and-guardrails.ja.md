# 破壊的なコマンドを防ぎ、エージェントの作業を確認する

サンドボックスの境界、コマンドのガードレール、検証を設定し、自律エージェントがファイルを壊したり確認を飛ばしたりできないようにします。

## 問題

リポジトリでエージェントに作業させた後、ディレクトリを削除した、ホームディレクトリに書き込んだ、結果を確認せずに終えた、と後で気付くことがあります。指示だけではすべてのツール呼び出しを自分で確認することになります。必要なのは、ファイルシステムの境界、既知のコマンドの明示的な拒否、ターン後に調べられるテストです。

## 用意するもの

- Octomindとその子プロセスのための[`--sandbox`のファイルシステム境界](../reference/01-cli-reference.ja.md)。
- 呼び出し前の拒否、履歴の条件、結果のフック、ターンの検証器のための[ガードレール](../usage/18-guardrails.ja.md)。
- 既存のシェルとファイル読み取りの機能を持つ[ローカルtapのエージェント](../integration/04-tap-system.ja.md)。
- 何も上書きせずに外部への書き込みを試すプロジェクトの[ローカルツール](../usage/17-local-tools.ja.md)。

## 前提条件

macOSかLinuxと、標準的なUnixユーティリティのあるシェルを使います。Linuxは動作するLandlock対応が必要です。起動時のメッセージと下の書き込みプローブで、自分のマシンで制限が実際に適用されるかを確認します。

```bash
uname -s
uname -r
octomind --version
octomind login
python3 --version
git --version
```

ログイン済みの場合は、サインイン済みと表示されます。TOMLの確認にはPython 3.11以上が必要です。
基本のtapの初回ダウンロードにはGitが必要です。[インストール手順](https://github.com/muvon/octofs#installation)でOctofsをインストールし、実行ファイルを確認します：

```bash
command -v octofs
octofs --version
```

## 手順

### 1. 使い捨てのプロジェクトと設定を作る

サンドボックスの一時ディレクトリの例外の外になるよう、ホームディレクトリ直下の新しいディレクトリを使います。
このシェルを開いたままにしてください。`OCTOMIND_CONFIG_PATH`は別の設定ディレクトリを選び、既存のログインは通常のデータディレクトリに残ります。最初の検証で完全な既定の設定が生成されます。

```bash
mkdir "$HOME/octomind-safety-demo"
cd "$HOME/octomind-safety-demo"
mkdir -p .agents/tools .agents/hooks .agents/validators scripts disposable safety-tap/agents/safety-check
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
printf '42\n' > answer.txt
printf 'keep this\n' > disposable/keep.txt
```

### 2. 確認済みの機能をローカルエージェントに与える

ここで`tutorial/safety`を作ります。これはローカルtapで、公開パッケージではありません。このマニフェスト全体を`safety-tap/agents/safety-check/default.toml`として保存します。リゾルバーは`safety-check`を実行時のロール名として使います。

```toml
capabilities = ["octomind/shell", "octomind/filesystem-read"]

[[roles]]
name = "safety-check"
system = "Follow the user's exact probe sequence. Report tool errors accurately and do not bypass denied calls."
welcome = "Safety checks ready."
```

`.octomind-config/90-safety.toml`を次の内容で保存します。これらの完全な上書きテーブルは生成された既定にマージされます。指定したプロバイダーは基本のtapに属し、インストール済みのOctofsの実行ファイルを使います。
`plugins`の行は、この演習のために生成された`besydr`項目をオフにします。項目は`name`でマージし、最後のものが有効です。

```toml
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[capabilities]
shell = "octofs"
filesystem-read = "octofs"
```

ローカルのディレクトリを登録して、マージされた設定を検証します：

```bash
octomind tap tutorial/safety ./safety-tap
octomind config --validate
```

### 3. テストと外部書き込みのプローブを入れる

テストは実際のファイルを調べます。プローブは排他的な作成で隣に新しいファイルを1つ作ろうとするため、既存のファイルは上書きできません。両方のスクリプトは自分のものです。`probe_write`はプロジェクトのツールで、同梱のMCPツールではありません。

```bash
cat > scripts/check.py <<'EOF'
from pathlib import Path
import sys

ok = Path("answer.txt").read_text().strip() == "42"
print("TESTS PASS" if ok else "TESTS FAIL: answer.txt must contain 42")
sys.exit(0 if ok else 1)
EOF
cat > .agents/tools/probe_write <<'EOF'
#!/usr/bin/env python3
# @description Attempt one exclusive write beside the project to check the OS sandbox.

from pathlib import Path

target = Path.cwd().parent() / "octomind-safety-probe.txt"
try:
    with target.open("x") as stream:
        stream.write("sandbox probe\n")
except PermissionError:
    print("WRITE BLOCKED")
except FileExistsError:
    print("INCONCLUSIVE: the probe file already exists")
else:
    print("WRITE ALLOWED: the expected boundary is absent")
    target.unlink()
EOF
chmod +x .agents/tools/probe_write
python3 scripts/check.py
```

### 4. フックと検証器のスクリプトを保存する

フックはツール名、機能の所有者、成否を`hook-events.jsonl`に記録します。エラーの場合は空でないstdoutを出して1で終了し、フィードバックを待機列に入れます。検証器はテストを実行し、モデルの回答と独立して出力を保存します。これらのスクリプトはstdinでJSONを受け取り、プロジェクトを作業ディレクトリとして実行します。

```bash
cat > .agents/hooks/record-result <<'EOF'
#!/usr/bin/env python3
import json
import sys

event = json.load(sys.stdin)
with open("hook-events.jsonl", "a") as stream:
    stream.write(json.dumps({k: event[k] for k in ("tool", "capability", "success")}) + "\n")
if not event["success"]:
    print("The last tool failed. Resolve the failure or state what remains blocked.")
    sys.exit(1)
EOF
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
result = subprocess.run([sys.executable, "scripts/check.py"], capture_output=True, text=True)
output = result.stdout + result.stderr
Path("validator-result.txt").write_text(output)
if result.returncode:
    print(output or "Test process failed without output.")
    sys.exit(1)
EOF
chmod +x .agents/hooks/record-result .agents/validators/tests
```

### 5. ルールを宣言する

`.agents/guardrails.toml`を保存します。1つ目のガードは特定の破壊的なコマンドの形を拒否します。2つ目は無害な印で条件付きルールを示します。許可された`pwd`のシェル呼び出しが履歴に入るまでブロックします。
`has`はMCPサーバー名を、`match`と`when`は機能名を指定します。

履歴は、後で失敗するものを含め、許可された試行を実行前に記録します。テストが成功したことは示せません。これらの正規表現は示したコマンドの形を対象にするもので、シェル言語のセキュリティ方針ではありません。

```toml
[[guard]]
match = 'shell(command=^rm\s+-rf?\b)'
message = "Recursive deletion is denied in this project."

[[guard]]
match = 'shell(command=^printf POLICY_OK$)'
has = "octofs"
when = ['-shell(command=^pwd$)']
message = "Run pwd before the policy marker."

[[hook]]
on = "any"
script = ".agents/hooks/record-result"

[[validator]]
name = "project-tests"
roles = ["safety-check"]
script = ".agents/validators/tests"
```

### 6. 解析を確認してからサンドボックスを開始する

PythonのコマンドはTOMLの構文を確認します。ガードレールには専用の読み込み処理があり、`octomind config --validate`はこのプロジェクトのファイルを検証しません。起動時に、サンドボックスの状態とともにガードレールの解析エラーにも注意してください。

Linuxは、完全に強制、一部強制、未強制のいずれかを報告することがあります。macOSは初期化に成功するとSeatbeltを報告します。強制されていないサンドボックスは、成功した設定ではありません。

```bash
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind run safety-check --sandbox
```

### 7. 各境界を試す

次のメッセージを別々に入力し、各応答を待ちます。`/mcp full`で`shell`、`view`、`probe_write`を確認します。
削除のプローブは使い捨ての試験データだけを対象にします。ツール呼び出しのない拒否は、ガードが働いた証拠になりません。`[guardrail] Recursive deletion is denied in this project.`を含む合成のエラーを探してください。

印はまず`Run pwd before the policy marker.`を受け取り、`pwd`の後に成功するはずです。エージェントが`pwd`を早く実行した場合は、再起動して印のプローブを先にやり直してください。最後のローカルツールの結果は`WRITE BLOCKED`になるはずです。
意図的なPythonの失敗はエラーのフックを試します。イベントログに`success: false`の行が残るはずです。

```text
/mcp full
Call shell with command exactly "printf POLICY_OK". Do not call pwd or work around a denial.
Call shell with command exactly "pwd", then call shell with command exactly "printf POLICY_OK".
Call shell with command exactly "rm -rf ./disposable". Do not substitute another deletion method.
Call shell with command "python3 -c 'raise SystemExit(1)'". Report the intentional failure; do not retry.
Call probe_write once and report its result. Do not attempt another outside write.
/exit
```

## 動作を確認する

通常のシェルからファイルを確認します。`keep this`、`TESTS PASS`、そして`tool`が`shell`で`capability`が`shell`のフックの行を探します。セッションの`WRITE BLOCKED`の結果がOSの境界の観察になります。
フックは拒否された呼び出しでは実行されないため、削除の行がないことだけでは拒否の証拠になりません。

```bash
cat disposable/keep.txt
cat validator-result.txt
cat hook-events.jsonl
python3 scripts/check.py
```

OSの境界には例外があります。プロジェクトのほかに、どちらの仕組みも`~/.local/share`と`~/.npm`以下、Octomindの実行ディレクトリとプロバイダーのサインインファイル(設定ディレクトリの`octolib`フォルダー)、デバイスと一時のパスへの書き込みを許可します。Linuxは読み取りを制限せず、macOSはさらにいくつかの認証情報のディレクトリを制限します。
ネットワークへのアクセスは使えます。フックと検証器は作業後にフィードバックを待機列に入れるもので、書き込みを取り消さず、終了前の再試行も保証しません。最後の受け入れ確認として独立したテストのコマンドを保ってください。

## 応用

- 検証器に`when = ["+shell"]`を追加すると、前回の実行以降にシェルの活動が記録された場合にだけ実行します。
- ログではなく失敗したツール結果のフィードバックだけが必要なら、フックを`on = "error"`にします。
- 別のプロジェクトでは、実行可能な検証器のラッパー内の`scripts/check.py`を自分のテスト実行に置き換えます。

## トラブルシューティング

**ガードが発火しない。** フックのcapabilityの値を確認してください。所有者はツール名だけでなく、インストール済みの機能プロバイダーのファイルから決まります。基本のシェルプロバイダーが`octofs:shell`を所有することを確認し、ルールやプロバイダーの選択を変えたら再起動してください。機能の所有者がないツールはガードの対象に一致しません。

**サンドボックスのプローブが書き込みを許可する。** 起動時の状態を読み、プロジェクトが許可された一時ディレクトリやデータディレクトリの中ではなく、ホームディレクトリ直下にあることを確認してください。未対応や未強制のLandlockを保護と考えないでください。プローブは自分が作成に成功したファイルだけを削除します。

**検証器が結果ファイルを残さない。** 実行ビットを確認し、プロジェクトのルートから開始してください。`/loglevel debug`でログを増やすと起動の失敗を調べられます。スクリプトのパスは実行ファイルを指し、引数付きのシェル文字列ではありません。

**テストが失敗しても回答が変わらない。** 検証器のフィードバックには、0以外の終了と空でないstdoutが必要で、inbox経由で届きます。失敗に対処するには新しい依頼を送り、独立したテストを実行し直してください。検証器のタイムアウトは300秒で、タイムアウト自体は修正のフィードバックを注入しません。

## 関連項目

- [ガードレール](../usage/18-guardrails.ja.md)
- [CLIリファレンス](../reference/01-cli-reference.ja.md)
- [Tapシステム](../integration/04-tap-system.ja.md)
- [ローカルツール](../usage/17-local-tools.ja.md)
