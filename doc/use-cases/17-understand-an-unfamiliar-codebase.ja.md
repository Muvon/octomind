# 未知のコードベースの、ソースを根拠にした地図を作る

入口と状態の持ち主からテストと1つの実行経路まで、ソースを根拠にした未知のコードベースの地図を作ります。

## 問題

古いリポジトリを持つチームに参加し、全体の組み合わせを理解する前に変更が必要になります。READMEは製品を説明しますが、リクエストがどこから入り、どのコードが状態を持ち、どのテストが重要かは分かりません。永続する会話で、ファイルツリーから1つの具体的な実行経路へ進み、ソースの根拠と推測を分けます。

## 用意するもの

- `AGENTS.md`の[プロジェクトの指示とテンプレート変数](../usage/03-configuration.ja.md)。
- `octomind vars`による[変数の確認](../reference/01-cli-reference.ja.md)。
- [ローカルのファイル読み取りツール](../usage/17-local-tools.ja.md)を持つ[独自ロール](../usage/06-roles.ja.md)。
- `/context`と`/info`による[コンテキストとモデルの確認](../reference/02-session-commands.ja.md)。
- オンボーディング中に再開できる[名前付きセッション](../usage/05-sessions.ja.md)。

## 前提条件

macOSかLinuxで、理解したいリポジトリのルートからBashを使います。リポジトリには追跡対象のソースファイルと`README.md`が必要です。ツールとログインを確認します：

```bash
octomind --version
octomind login
git --version
bash --version
command -v cat chmod
```

始める前にチェックアウトとREADMEを確認します。`git ls-files`がソースのパスを表示するはずです：

```bash
git status --short
git ls-files
test -s README.md
```

このリポジトリの内容を設定されたプロバイダーに送る許可が必要です。ローカルのプロバイダー設定にする場合は、先に[非公開コードをローカルモデルのセッションに留める](18-private-code-with-local-models.ja.md)を使ってください。以下の手順は既存のOctomindの設定と認証情報を使います。

## 手順

### 1. Octomindが集められるコンテキストを確認する

リポジトリのルートで変数のコマンドを実行します。`{{README}}`は作業ディレクトリの`README.md`から取ります。`{{GIT_TREE}}`はGitの追跡ファイル一覧から作り、未追跡のソースファイルとその内容は含みません。

展開された表示にREADMEの文章と見覚えのある追跡パスが含まれるはずです。ディレクトリ違いや空のREADMEは、先に直してください。

```bash
octomind vars
octomind vars --expand
```

### 2. オンボーディングの指示を保存する

このブロックを`<repository-root>/AGENTS.md`に保存します。ファイルがすでにある場合は、チームの既存の指示を残したまま、エディターで末尾に追加します。新しいセッションを開く前に保存してください。

Octomindはセッション開始時に`AGENTS.md`を指示メッセージとして読み込み、変数を展開します。目標と根拠のルールをここに置けば、質問のたびに繰り返さずに済みます。これらの指示はモデルを導くもので、ファイルシステムの権限の境界は強制しません。

```markdown
Onboarding instructions:

Explain this repository to a developer who has not worked on it before.
Do not edit files or run builds, tests, migrations, or deployment commands.
Use read_project_file to inspect tracked text files when you need source evidence.
Cite the path and line number for implementation claims.
Separate README claims, source observations, and unverified behavior.
If you cannot establish a fact, say what file or runtime check would settle it.
Explain unfamiliar project terms when you first use them.

Tracked project files:
{{GIT_TREE}}

Project overview:
{{README}}
```

### 3. ロールにソースを読む手段を与える

`<repository-root>/.agents/tools/read_project_file`を作ります。このラッパーは読む前にパスが追跡対象かを確認し、引用用の行番号を付けます。唯一の引数はプロジェクトルートからの相対パスです。

このツールはソースの文章向けです。巨大な生成ファイルやバイナリはオンボーディングのコンテキストに役立ちません。ラッパーは便利な読み取りで、セキュリティのサンドボックスではありません。追跡されているシンボリックリンクは別の場所を指すことがあります。

```bash
mkdir -p .agents/tools
cat > .agents/tools/read_project_file <<'EOF'
#!/usr/bin/env bash
# @description Read a tracked text file with line numbers to support repository explanations.
# @param *path string Path of a tracked text file relative to the repository root.

set -euo pipefail
path="${OCTOMIND_PARAM_PATH:?path is required}"
git ls-files --error-unmatch -- "$path" >/dev/null
cat -n "$OCTOMIND_WORKDIR/$path"
EOF
chmod +x .agents/tools/read_project_file
```

### 4. 根拠にもとづく説明のロールを保存する

有効な設定ディレクトリを調べます。このコマンドは既定のデータディレクトリと明示的な`OCTOMIND_CONFIG_PATH`の両方に対応します。以降のコマンドに使うシェルで実行します：

```bash
tutorial_config_file="${OCTOMIND_CONFIG_PATH:-${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config/config.toml}"
tutorial_config_dir="$(dirname "$tutorial_config_file")"
printf '%s\n' "$tutorial_config_dir/onboarding.toml"
```

表示された`onboarding.toml`のパスに、次の完全なロール宣言を保存します。新しいファイルを使ってください。同名がすでにある場合は、同じディレクトリで別の未使用の`.toml`名を選びます。Octomindはこれらのファイルをメイン設定とマージします。`core`はOctomindに組み込まれたサーバーです。ロールには少なくとも1つのMCPサーバーが必要で、ないとOctomindはローカルツールも含め、ツールを一覧に出しません。

```toml
[[roles]]
name = "onboarding"
system = """
Help a new teammate understand the current repository.
Read source before explaining implementation details.
Use short explanations and cite file paths with line numbers.
Follow the project onboarding instructions.
"""
welcome = "Ask about one execution path. Working directory: {{CWD}}"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 5. 名前付きセッションを開き、最初のコンテキストを確認する

マージされた設定を検証してからセッションを開始します。最初の回は新しい名前を使ってください：

```bash
octomind config --validate
octomind run onboarding --name legacy-map
```

### 6. エージェントが実際に受け取った内容を確認する

各コマンドを別々に入力します。`/info`は`onboarding`ロール、モデル、セッション名を示します。`/context user`にはREADMEの内容と追跡ツリーを含む展開済みの指示があるはずです。`/mcp full`には必須の文字列引数`path`を持つ`read_project_file`があるはずです。

`/context`はセッションがすでに持っているメッセージを表示します。ファイルは読みません。

```text
/info
/context user
/mcp full
```

### 7. 役立つ最小限のリポジトリ地図を頼む

すべてのファイルの説明を頼むのではなく、全体像から始めます。このメッセージを送り、回答を待ちます。次に調べられる3つのパスと、READMEの主張とソースが証明することの明確な区別が欲しいのです。

```text
I am new to this repository. From the README and tracked tree, explain its purpose in five sentences.
Then identify three files worth reading first and explain why. Label filename-based guesses as guesses.
Use read_project_file to inspect the most likely entry point before describing how execution begins.
```

### 8. 1つの実行経路をたどり、説明を問い直す

次の質問を1つずつ送り、毎回回答を待ちます。1つ目は範囲を絞り、2つ目は概要が見落としがちな分岐を確認し、3つ目は説明をテストに結び付けます。

答えはリポジトリが決めます。作り上げたファイル名や、このセッションがソースを読んだだけのテストが成功したという主張は受け入れないでください。

```text
Choose one common operation shown by the entry point. Read its implementation and follow it to its result.
Explain the callers, state changes, and return value. Cite path:line for every link in the chain.
What happens when that operation receives invalid input? Read the relevant branch before answering.
Which tracked tests cover this operation? Read their assertions and distinguish coverage from a passing test run.
```

### 9. 区切りを保存して再開する

会話内で簡潔な引き継ぎを頼んでから終了します。引き継ぎを待ってから`/exit`を入力します：

```text
Summarize the execution path we established, the source files we read, and three unresolved questions.
Suggest the next file to read. Do not modify files or execute tests.
/exit
```

同じリポジトリのルートから再開します。再開時にロールを省くと、セッションに保存されたロールが保たれます：

```bash
octomind run --resume legacy-map
```

## 動作を確認する

再開したセッションで、識別情報と記録されたツールの結果を確認します：

```text
/info
/context tool
```

セッション`legacy-map`、ロール`onboarding`、以前の議論のファイル読み取り結果を確認します。選んだ経路について追加の質問を1つします。既存の引き継ぎは会話内に残っているはずです。説明を使って変更する前に、引用された行の1つをエディターで実際のファイルと照合してください。

## 応用

- **別のサブシステム。** `octomind run onboarding --name billing-map`を開始し、別の操作に焦点を当てます。使用中の名前は、空の会話ではなくその会話を再開します。
- **起動時のコンテキストを短くする。** READMEは`AGENTS.md`に残し、追跡ツリーが大きすぎる場合は`{{GIT_TREE}}`を外します。最初の質問で関連するパスを少数渡してください。
- **最近の作業に戻る。** 同じ作業ディレクトリから`octomind run --resume-recent`、または対話ピッカーは引数なしの`octomind run --resume`を使います。

## トラブルシューティング

**ツリーが空、またはファイルがない。** `{{GIT_TREE}}`は`git ls-files`を使います。意図したチェックアウトにいて、ファイルが追跡されていることを確認してください。未追跡のファイルは別に渡す必要があり、読み取りツールも追跡パスを必要とします。

**新しい指示が現れない。** セッションの作業ディレクトリのルートに`AGENTS.md`を保存し、新しい名前付きセッションを始めます。ファイルの編集が既存の会話を書き換えると考えないでください。`/context user`で読み込まれた文章を確認します。

**エージェントがソースを読めない。** `/mcp full`を確認し、ラッパーの実行ビットと、`onboarding`ロールが同梱の`core`サーバーを参照していることを確認します。ツール呼び出しがないのと、要求したパスが未追跡で失敗した呼び出しは別のことです。

**説明は自信ありげだが根拠がない。** 引用したファイルを読み、関連する行を引用するようエージェントに頼みます。READMEは意図した動作を、テストの本文はアサーションを述べるもので、どちらも現在の実行結果の証明ではありません。裏付けのない結論は、引き継ぎの未解決の質問に残してください。

## 関連項目

- [設定](../usage/03-configuration.ja.md)
- [CLIリファレンス](../reference/01-cli-reference.ja.md)
- [ロール](../usage/06-roles.ja.md)
- [ローカルツール](../usage/17-local-tools.ja.md)
- [セッションコマンド](../reference/02-session-commands.ja.md)
- [セッション](../usage/05-sessions.ja.md)
