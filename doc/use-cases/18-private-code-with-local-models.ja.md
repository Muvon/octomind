# Ollamaで非公開コードをローカルモデルのセッションに留める

非公開コードを自分のマシンに留め、クラウドモデルへの切り替えを必ず明示的にする、Ollamaのローカルモデルセッションを設定します。

## 問題

非公開コードの理解に助けが必要ですが、チームはホスト型のモデルに送れません。日常の説明にも有料APIではなく自分のマシンを使いたい場合があります。ローカルに見えるモデル名を選ぶだけでは足りません。エンドポイント、内部のモデルリクエスト、後でのクラウドのロールへの切り替えがすべて問題になります。

## 用意するもの

- 明示的なローカルの`OLLAMA_API_URL`による[Ollamaのプロバイダールーティング](../usage/04-providers.ja.md)。
- ローカルのメインモデルと圧縮(長い会話を短くする処理)用のローカルモデルを持ち、Besydrプラグインをオフにした[独立した設定](../usage/03-configuration.ja.md)。
- 非公開と公開の会話のための[ロールごとのモデル選択](../usage/06-roles.ja.md)。
- ローカルで作るエージェントの[tapのモデル対応](../integration/04-tap-system.ja.md)。
- `-m`と`/info`による[実行時の上書きと確認](../reference/02-session-commands.ja.md)。

## 前提条件

macOSかLinuxでBashを使います。Octomind、後のクラウドの例のための既存ログイン、チュートリアルの設定に使うユーティリティを確認します：

```bash
octomind --version
octomind login
bash --version
git --version
python3 --version
curl --version
```

[CLIのドキュメント](https://docs.ollama.com/cli)でOllamaをインストールし、マシンで動くモデルをダウンロードします。クラウドモデルではなく、ローカルに保存されるモデルを選びます。インストールしたコマンドとサーバーのモデル一覧を確認します：

```bash
command -v ollama
ollama ls
curl --fail http://localhost:11434/api/tags
```

最後のコマンドは、Ollamaの[list-models API](https://docs.ollama.com/api/tags)の説明のとおり、選んだモデルを含む`models`配列を返すはずです。モデルの可用性、必要なメモリー、対応機能は環境によります。ここではモデルを固定でダウンロードせず、実際にインストールした名前を入力します。
tapの起動には、Gitと、組み込みのフォールバックtapをダウンロードする初回のネットワーク接続も必要です。

## 手順

### 1. Ollamaのクラウド機能を無効にする

既存のサービスでは、Ollamaの[クラウド無効化の手順](https://docs.ollama.com/faq)に従って再起動します。ログに`Ollama cloud disabled: true`があることを確認します。この設定はOctomindだけでなくOllamaのサーバープロセスに届く必要があります。

サーバーを手動で動かす場合は、先に既存のインスタンスを停止し、別のターミナルで次を起動します。元のターミナルで続ける間は動かしたままにしてください：

```bash
OLLAMA_NO_CLOUD=1 ollama serve
```

### 2. インストールしたモデルとローカルエンドポイントを選ぶ

`ollama ls`の表示どおりのモデル名を、`ollama:`のプロバイダー接頭辞なしで入力します。シェルがOctomind向けに接頭辞を付けます。たとえばプロバイダーのガイドには`ollama:glm-5.3`がありますが、サーバーが実際にそのモデルをホストできる場合にだけ使えます。すでにあるモデルを選んでください。

既定では、`ollama:`のモデルはOllamaのクラウドである`https://ollama.com/v1/chat/completions`にリクエストを送ります。ローカルのChat Completionsの完全なURLを自分で設定してください。このAPIはOllamaの[OpenAI互換性](https://docs.ollama.com/api/openai-compatibility)で説明されています。

```bash
printf 'Installed local Ollama model name: '
read -r PRIVATE_OLLAMA_MODEL
test -n "$PRIVATE_OLLAMA_MODEL"
export PRIVATE_MODEL="ollama:$PRIVATE_OLLAMA_MODEL"
export OLLAMA_API_URL='http://localhost:11434/v1/chat/completions'
```

### 3. これらのセッション用の別の設定を作る

非公開リポジトリの外に新しい実験用ディレクトリを作ります。指定した設定ディレクトリにTOMLファイルがない場合、Octomindは完全な既定の設定を生成します。変わるのは設定の場所だけでデータディレクトリは同じなので、既存のログインは使えます。

最初の検証は既定を生成して確認するもので、コードのプロンプトは送りません。以降のコマンドがこの環境変数を使うので、このシェルは開いたままにしてください。

```bash
mkdir octomind-private-lab
cd octomind-private-lab
mkdir settings public
export OCTOMIND_CONFIG_PATH="$PWD/settings/config.toml"
octomind config --validate
unset OCTOMIND_CAPABILITIES OCTOMIND_SKILLS
```

### 4. モデルのルーティング設定を保存する

この完全なオーバーレイを`octomind-private-lab/settings/privacy.toml`に保存します。生成された`config.toml`とマージされます。次の手順で、会話を始める前に例のローカル名を実際の選択に置き換えます。

メインモデルと圧縮モデルはローカルのままです。Besydrプラグインはオフにしています。独自のモデル呼び出しを独自のモデル(既定はクラウドのOctomind hubの`octohub:auto`)で行い、セッションの文章を送るためです。非公開のロールは独自のモデルテーブルを持ち、公開のロールはOctomind hubを使います。サーバー参照を空にし自動有効化を無効にすることで、この例は貼り付けた文章に集中します。この新しいディレクトリで、プロジェクト内のツールや指示なしで開始してください。

```toml
auto_capabilities = false
telemetry = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "ollama:glm-5.3"
reasoning_effort = "medium"
max_tokens = 4096
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[compression.model]
name = "ollama:glm-5.3"
max_tokens = 4096

[skills]
auto_activation = false
auto_validation = false

[taps]
"private-notes-review" = "ollama:glm-5.3"

[[roles]]
name = "private_review"
system = "Explain the code supplied in this conversation. Do not request external tools or delegate work."
welcome = "Local code discussion. Check /info before pasting code."

[roles.model]
name = "ollama:glm-5.3"

[roles.mcp]
server_refs = []
allowed_tools = []

[[roles]]
name = "public_brief"
system = "Write short explanations from public information supplied by the user."
welcome = "Cloud conversation: public information only."

[roles.model]
name = "octohub:auto"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 5. ローカルモデルに置き換えてエンドポイントを確認する

この小さなスクリプトは、オーバーレイ内の例のローカルモデルをすべて置き換えます。JSONの文字列の引用は、通常のモデル識別子では正しいTOMLの基本文字列にもなります。書き込むのは`settings/privacy.toml`だけです。

明示的なエンドポイントを持つプロジェクトの`.env`も保存します。Octomindはexportした値の後にユーザー単位の`.env`、最後にプロジェクトの`.env`を読み込みます。プロジェクトの指定により、古いユーザー単位のエンドポイントがこのセッションを別の場所に向けることを防ぎます。

```bash
python3 - <<'PY'
import json
import os
from pathlib import Path
path = Path('settings/privacy.toml')
text = path.read_text()
path.write_text(text.replace('"ollama:glm-5.3"', json.dumps(os.environ['PRIVATE_MODEL'])))
PY
printf '%s\n' 'OLLAMA_API_URL=http://localhost:11434/v1/chat/completions' > .env
octomind config --validate
```

### 6. 非公開コードを貼る前にローカルの回答を確認する

新しいセッションを使います。`-m`は今回の実行のメインモデルを選びます。圧縮は引き続き、保存したオーバーレイのモデルを使います。

```bash
octomind run private_review --name local-code-check -m "$PRIVATE_MODEL"
```

各項目を別々に入力します。`/info`に`ollama:`モデルと`private_review`ロールが表示されるはずです。まずこの無害なサンプルを使い、返答の後にもう一度確認します。正しい説明は、スライスが最後の要素を除くということです。

```text
/info
Explain this Python function: def total(items): return sum(items[:-1])
/info
/exit
```

### 7. tapエージェントに名前だけの対応を適用する

自分のローカルtapのディレクトリを作り、下のマニフェストを`octomind-private-lab/octomind-private-notes/agents/private-notes-review/default.toml`に保存します。このエージェントは作ったファイルが提供するもので、組み込みのtapにあるとは想定しません。

```bash
mkdir -p octomind-private-notes/agents/private-notes-review
```

このロールには`[roles.model]`がないので、`privacy.toml`の`[taps]`の項目がメインモデルを選びます。`PRIVATE_WORKSPACE`は秘密でないラベルで、Octomindがマニフェストを読み込むときに値を埋めます。

```toml
# Title: Private Code Notes
# Description: Explain supplied code and record unresolved questions for a local workspace.

[[roles]]
name = "private-notes-review"
system = "Explain code supplied for {{ENV:PRIVATE_WORKSPACE}}. Use only conversation content."
welcome = "Local notes for {{ENV:PRIVATE_WORKSPACE}}. Check /info before adding code."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 8. 対応づけたエージェントを実行する

ディレクトリをローカルtapとして登録します。`tutorial/private-notes`はこの例のローカル登録で、リモートのリポジトリは不要です。できたセッションで`/info`を確認し、続ける前に`/exit`します。

```bash
export PRIVATE_WORKSPACE='Private code lab'
octomind tap tutorial/private-notes ./octomind-private-notes
octomind run private-notes-review
```

### 9. クラウドの作業は新しい公開の会話に分ける

空の`public`ディレクトリから、新しいプロセスとセッションでクラウドのロールを実行します。絶対パスの設定はラボの設定を指したままです。非公開の会話をクラウドの上書きで再開しないでください。その履歴が新しいプロバイダーに送られる可能性があります。

```bash
cd public
printf '%s\n' 'Explain what a CSV file is in two sentences.' | octomind run public_brief --format plain
cd ..
```

## 動作を確認する

新しいローカルの会話を始め、無害な依頼の前後で確認します：

```bash
octomind run private_review -m "$PRIVATE_MODEL"
```

```text
/info
Reply with the word local.
/info
```

選んだ`ollama:`モデルを確認します。2つ目のターミナルで`ollama ps`を実行すると、サーバーに読み込まれたモデルが表示されるはずです。`settings/privacy.toml`がメインと圧縮に同じローカルプロバイダーを割り当て、`besydr`プラグイン項目を無効にしていることを確認します。`/info`はメインのセッションモデルを示すもので、すべての内部リクエストの監査でも、ネットワーク通信がゼロの証明でもありません。この設定はモデルのルーティングを制御するもので、OSのネットワーク権限は制御しません。

## 応用

- **別のインストール済みモデル。** オーバーレイの4か所すべてのローカルモデル名を変えます。メインだけの`-m`の変更は圧縮を更新しません。作業に必要な機能とコンテキストサイズを持つモデルを選んでください。
- **ローカルモデルでBesydrを使う。** Besydrのモデルは、OctomindではなくBesydr自身の設定ファイルの`[model] name`と`[decision] model`で設定します([Besydrの設定](https://besydr.com/docs/configuration)を参照)。`plugins`の上書きを外す前に、両方を`ollama:`モデルに向け、使うモデルを表示する`besydr config`を実行してください。Octomind自身の設定は、Besydrが文章を送る先を制御しません。
- **非公開専用の設定。** `public_brief`のロール宣言と入れ子のテーブルを削除するとクラウドの例を省けます。圧縮モデルはローカルのままにしてください。
- **通常の設定に戻す。** 新しいシェルにはexportした設定パスはありません。このシェルでは、新しい実行の前に`unset OCTOMIND_CONFIG_PATH`を使って既定の設定の場所に戻します。

## トラブルシューティング

**リクエストがクラウドのエンドポイントに行く。** プロジェクトとユーザー単位の`.env`の指定、`OLLAMA_API_URL`の全体、Ollamaサーバーのクラウド無効のログを確認します。設定を変えた後はサーバーを再起動してください。

**モデルがない、またはリクエスト中に失敗する。** 正確な名前を`ollama ls`と比べます。設定の検証はモデルの重みを読み込まず、APIの互換性も証明しません。Ollamaのログ、空きメモリー、モデルが対応するコンテキストと構造化出力の機能を確認してください。圧縮のリクエストには基本のテキスト補完以上が必要なことがあります。

**tapの対応が無視されるように見える。** 明示的なマニフェストのロールのモデルは`[taps]`より優先し、`-m`は両方より優先します。例のマニフェストは意図的にロールのモデルを省いています。初回実行の後に編集した場合は、tapのガイドのキャッシュの手順でタグのキャッシュ済みマニフェストを確認してください。

**最初のローカルの返答は動くが、後のリクエストが別のモデルを使う。** 圧縮モデルの名前、ロールの上書き、選んだ設定ディレクトリ、`besydr`プラグイン項目が無効であることを確認します。非公開の会話を`/model`でクラウドのプロバイダーに切り替えないでください。公開の作業は、非公開の指示やファイルがコンテキストにない新しい会話で始めてください。

## 関連項目

- [プロバイダー](../usage/04-providers.ja.md)
- [設定](../usage/03-configuration.ja.md)
- [ロール](../usage/06-roles.ja.md)
- [Tapシステム](../integration/04-tap-system.ja.md)
- [セッションコマンド](../reference/02-session-commands.ja.md)
- [圧縮](../usage/08-compression.ja.md)
- [Besydrプラグイン](../usage/14-supervisor.ja.md)
