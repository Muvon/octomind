# エージェントにプロジェクトの確認を正しく実行させる

プロジェクトのスクリプトを型つきのローカルツールとして公開し、AIコーディングエージェントがリポジトリで正しいビルド、テスト、リリースのコマンドを実行できるようにします。

## 問題

チームにはビルド、テスト、リリース用のスクリプトがありますが、新しいエージェントのセッションは名前も引数も知りません。同じコマンドを何度も説明することになり、エージェントがプロジェクトの確認を含まない汎用のテストコマンドで代用することもあります。スクリプトに、検出できる説明と型つきの引数を与えれば、エージェントが直接呼び出せます。

## 用意するもの

- 作業ディレクトリの`.agents/tools/`から検出される[ローカルツール](../usage/17-local-tools.ja.md)。
- スクリプトのヘッダーから生成される[ツールの説明と引数のスキーマ](../usage/17-local-tools.ja.md)。
- `/mcp list`と`/mcp full`による[MCPの確認](../reference/02-session-commands.ja.md)。
- 同じ確認をターミナルから繰り返すための[パイプのセッション](../usage/05-sessions.ja.md)。

## 前提条件

macOSかLinuxで、Bashと一般的なコマンドラインユーティリティを使います。バイナリとシェルを確認します：

```bash
octomind --version
bash --version
command -v mkdir cat chmod test printf
```

既定の構成が使うモデルサービスであるOctomind hubにサインインします。サインインしていなければ、このコマンドがブラウザでのサインインを開始します。サインイン済みの場合は、その旨が表示されます：

```bash
octomind login
```

組み込みのtapの既定の`assistant`エージェントと、設定したモデルを使います。ファイルを作る前に設定を確認します：

```bash
octomind config --validate
```

`Configuration is valid.`を確認します。例のスクリプトに外部MCPサーバーもパッケージマネージャーも不要です。

## 手順

### 1. 実際の確認スクリプトを持つ小さなプロジェクトを作る

実験用のディレクトリで次のコマンドをBashで実行します。例が既存プロジェクトのスクリプトを上書きしないよう、新しいディレクトリを使います。この確認は、プロジェクトのREADMEが存在し内容があることを確認します。

```bash
mkdir octomind-tools-lab
cd octomind-tools-lab
mkdir -p scripts .agents/tools
printf '%s\n' '# Tools lab' 'A project with a bespoke documentation check.' > README.md
cat > scripts/check.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail

suite="${1:?suite is required}"
verbose="${2:-false}"

if [[ "$suite" != "docs" ]]; then
  printf 'Unsupported suite: %s; choose docs\n' "$suite" >&2
  exit 2
fi

if [[ ! -s README.md ]]; then
  printf 'README.md is missing or empty\n' >&2
  exit 1
fi

if [[ "$verbose" == "true" ]]; then
  printf 'Checked README.md from the project root\n'
fi
printf 'PASS: docs\n'
EOF
bash scripts/check.sh docs true
```

### 2. スクリプトをローカルツールとして包む

次のラッパーを`octomind-tools-lab/.agents/tools/project_check`に保存します。ファイル名がツール名になります。英字、数字、アンダースコア、ハイフンを使い、ツールのファイル名に`.sh`拡張子を付けないでください。

連続するコメントブロックがスキーマを提供します。`*suite`は文字列引数を必須にし、`verbose`は任意の真偽値です。スクリプトは引き続き自分で入力を確認します。スキーマはスクリプトの検証の代わりではありません。

```bash
cat > .agents/tools/project_check <<'EOF'
#!/usr/bin/env bash
# @description Run the project's documentation checks. Use suite docs; report the real exit result.
# @param *suite string Check suite to run. The supported value is docs.
# @param verbose boolean Include the names of checked files. Defaults to false.

set -euo pipefail
: "${OCTOMIND_PARAM_SUITE:?suite is required}"

exec bash scripts/check.sh \
  "$OCTOMIND_PARAM_SUITE" \
  "${OCTOMIND_PARAM_VERBOSE:-false}"
EOF
chmod +x .agents/tools/project_check
```

### 3. モデルに使わせる前にラッパーを確認する

Octomindは、セッションの作業ディレクトリを現在のディレクトリとしてラッパーを実行します。引数はstdinのJSONオブジェクトと、環境変数`OCTOMIND_PARAM_<UPPERCASE_NAME>`の両方で届きます。このラッパーは環境変数の方を使います。

成功したstdoutがツールの結果になります。0以外の終了はエラー結果になり、stderrは`[stderr]`マーカーを付けて含まれます。このシェルでの直接確認では、`Checked README.md from the project root`、次に`PASS: docs`の2行が出るはずです。

```bash
OCTOMIND_PARAM_SUITE=docs OCTOMIND_PARAM_VERBOSE=true ./.agents/tools/project_check
```

### 4. 検出されたツールを確認する

`.agents/tools/`がある`octomind-tools-lab`からセッションを開始します。別の作業ディレクトリのスクリプトは、このセッションのツールになりません。

```bash
octomind run assistant
```

### 5. スキーマを読んで確認を呼び出す

次の項目をOctomindのプロンプトに1つずつ入力します。`/mcp list`の`local`に`project_check`が含まれるはずです。`/mcp full`には説明、必須の文字列`suite`、任意の真偽値`verbose`が表示されるはずです。

最後の項目はモデルへの依頼です。文言は変わることがあります。スクリプトの成功時の出力は`PASS: docs`です。エージェントの要約を受け入れる前に、実際のツールの動きを確認してください。

```text
/mcp list
/mcp full
Call project_check with suite "docs" and verbose true. Report its output and whether it succeeded.
```

### 6. スクリプトの失敗がエージェントに届くことを確認する

未対応のsuiteを要求します。ラッパーはそれをスクリプトに渡し、スクリプトはstderrに`Unsupported suite: missing; choose docs`を書いて状態2で終了します。エージェントはdocsが成功したと言わず、確認の失敗を報告するはずです。

返答の後、`/exit`でシェルに戻ります。

```text
Call project_check with suite "missing". Do not change any files; report the tool's error.
/exit
```

### 7. 対話セッションなしで成功した呼び出しを繰り返す

プロンプトをstdinでパイプします。`run`の位置引数はメッセージではなくロールです。この呼び出しは同じ作業ディレクトリを使い、同じラッパーを検出します。

```bash
printf '%s\n' 'Call project_check with suite "docs" and verbose true. Report the result.' | \
  octomind run assistant --format plain
```

## 動作を確認する

`octomind-tools-lab`でもう1つセッションを開始します：

```bash
octomind run assistant
```

スキーマを確認して呼び出しを依頼します：

```text
/mcp full
Call project_check with suite "docs" and verbose false.
```

`project_check`、2つのパラメーター、`PASS: docs`を含む成功したツール結果を確認します。ツール呼び出しのない成功の文は、検出も実行も確認したことになりません。

## 応用

- **既存のテストスクリプト。** ラッパーの`exec bash scripts/check.sh`の呼び出しを、チームで文書化したスクリプトと対応する引数に置き換えます。パラメーターの値は引用符で囲み、スクリプトの終了状態を保ってください。
- **ビルドやデプロイのスクリプト。** 別の名前と説明を持つ別の実行可能ラッパーを作ります。デプロイスクリプトに文書化されたdry-runがあれば、実際のデプロイを有効にする前にそのモードを明示して公開してください。
- **構造化された引数。** ヘッダーの型に`array`か`object`を使い、スクリプトでstdinのJSONを解析します。複雑な値は対応する環境変数にもJSON文字列で入ります。
- **自動化。** Octomindの認証情報とプロジェクトのチェックアウトがあるジョブで、手順7のパイプのコマンドを使います。利用側が構造化されたセッションイベントを必要とする場合は`--format jsonl`を選びます。

## トラブルシューティング

**ツールが`/mcp list`にない。** セッションの作業ディレクトリ、実行ビット、ファイル名を確認します。ヘッダーには空でない`@description`が必要です。ヘッダーのタグは、ヘッダー開始後の最初の空行や実行文より上にまとめてください。調べるのは先頭80行だけです。既定の`assistant`エージェントにはMCPサーバーがあります。MCPサーバーのない独自ロールには、ローカルツールがありません。

**スクリプトが空の引数を受け取る。** `SUITE`ではなく`OCTOMIND_PARAM_SUITE`を使います。任意のパラメーターはないことがあるので、ラッパーで既定値を与えてください。ヘッダーで`suite`を必須にしていても、必須引数の確認は残してください。

**ラッパーは手動では動くがセッションではプロジェクトのファイルが見つからない。** 相対パスは`.agents/tools/`ではなくセッションの作業ディレクトリが基準です。プロジェクトのルートでOctomindを開始するか、ラッパー内で提供される`OCTOMIND_WORKDIR`環境変数を使ってください。

**長いスクリプトがタイムアウトする。** ローカルツールの実行には300秒のタイムアウトがあります。操作を範囲の限った確認に分けるか、長い作業には既存のジョブの仕組みを使ってください。スクリプトのヘッダーの`timeout`コメントでは、この上限は設定できません。

## 関連項目

- [ローカルツール](../usage/17-local-tools.ja.md)
- [MCPツール](../usage/07-mcp-tools.ja.md)
- [セッションコマンド](../reference/02-session-commands.ja.md)
- [セッション](../usage/05-sessions.ja.md)
