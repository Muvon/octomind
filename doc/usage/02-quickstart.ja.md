# クイックスタート：Octomind CLIエージェントを始める

Octomindをインストールし、モデルの入手元を選んで、対話セッションを始めます。その後、日常で必要なコマンドを学びます。

## 2つのコマンドで始める

```bash
# Install
curl -fsSL https://octomind.run/install.sh | bash

# Start an interactive session in the current directory
octomind
```

最初のコマンドはバイナリをインストールします。2番目は`octomind run`と同じです。設定がまだない状態で初めて対話起動すると、モデルの入手元を尋ねます：

| 選択 | 起こること |
|--------|--------------|
| Octomind hub(推奨) | `octomind login`のブラウザでのサインインを実行し、両方のモデルに`octohub:auto`を使います。料金は前もって購入したクレジットで支払います。 |
| 一覧のプロバイダー | 不足しているキーを非表示入力で尋ね、ユーザーの`.env`に保存し、モデルを選べます。 |
| `local` | このコンピューターのモデルサーバーを使います。`LOCAL_API_URL`がなければ`localhost:11434`です。キーは尋ねず、そのサーバーにあるモデルを一覧表示します。 |
| 今はスキップ | 既定の設定をそのまま書き込みます(`octohub:auto`)。 |

環境にすでにキーがあるプロバイダーは先頭に表示されます。メインのモデルを選ぶと、圧縮にも使うか尋ねます。安いモデルを圧縮に選ぶには`n`と答えます。最初の画面のEscはスキップと同じです。

作業を確認するプログラムBesydrは独自のモデルを2つ使い、既定は`octohub:auto`で、hubが必要です。Octomindは最初のセッションの開始時にBesydrをダウンロードします。自分のプロバイダーを選んだ場合は、その後に`octomind configure`をもう一度実行してください。`Set up Besydr's models now? [y/N]`と尋ねられ、`y`でBesydrの設定が開きます。

続いて起動処理で、既定のエージェント`assistant`をtap(エージェント定義のリポジトリ)から読み込みます。プロバイダーやモデルを後で変えるには`octomind configure`を実行します。非対話の実行(パイプ入力、`--format`、`--daemon`)は、尋ねずに既定の設定を作ります。

tapエージェントを初めて使うときは定義と依存関係をダウンロードするため、ネットワーク接続が必要です。プロンプトが表示されたら、起動したディレクトリのプロジェクトを調べる、説明する、変更する、検証するようOctomindに頼みます。

## 自分のキーを使う

hubは任意です。`octomind configure`を実行し、プロバイダーを選び、キーを入力して、モデルを選びます。キーとモデルを手で設定するには[AIプロバイダー](04-providers.ja.md#自分のキーを使う)を参照してください。

## 最初のタスクを試す

セッションのプロンプトに依頼を入力します：

```text
Explain how this project is structured and identify the best starting point for a new contributor.
```

Octomindは有効なロールで使えるツールを利用できます。ファイル編集、シェルコマンド、委任を依頼する前に、現在のツールを確認してください。どの機能が使えるかは、ダウンロードしたエージェントの定義で決まります：

```text
/mcp
```

## 基本のセッションコマンド

| コマンド | 用途 |
|---------|---------|
| `/help` | セッションのコマンドを一覧表示 |
| `/info` | セッション、トークン、費用の詳細を表示 |
| `/status [agents\|monitors\|jobs]` | バックグラウンドの動作を表示 |
| `/model <provider:model>` | セッションのモデルを変更 |
| `/image <path>` | 次のメッセージに画像を添付 |
| `/done` | 会話を今すぐ圧縮(Besydrプラグインがあれば教訓の抽出も開始) |
| `/clear` | ターミナルを消去 |
| `/copy [scope]` | 直前の応答、または`assistant`/`user`/`all`をコピー |
| `/reply [N]` | 以前の返答をプロンプトに引用して1点ずつ回答。行頭の`>`で行を1つずつ選択 |
| `/exit` | セッションを終了。対話入力では`Ctrl+D`でも終了 |

たとえば、セッションの使用量を確認し、圧縮して、終了します：

```text
/help
/info
/status
/done
/exit
```

モデルの切り替えと画像の添付の例は[セッション](05-sessions.ja.md)を参照してください。

## ロールまたはtapエージェントを選ぶ

`octomind run`の任意の位置引数はタグです：

- `developer`のような名前は、設定されたtapからその名前のtapエージェントを起動します。同じ名前のローカル`[[roles]]`があれば、ローカルのロールが優先されます。
- `<namespace>:<variant>`というタグは、非公開tapのバリアントを起動します。例：`acme:reviewer`。tapはエージェントをnamespaceにまとめます。`developer`はnamespace `developer`の基本エージェント、`acme:default`は基本エージェント`acme`です。存在しないバリアントはエラーになり、そのnamespaceのバリアントを一覧表示します。エージェントを専門化するには、通常はバリアントではなくスキルを追加します：[スキルかバリアントか](../integration/04-tap-system.ja.md#スキルかバリアントか)。

```bash
# Configured default tag
octomind

# Registry agent
octomind run developer
```

名前は、設定されたローカルのロール、なければtapエージェントを選びます。ローカルロールの完全な例は[ロール](06-roles.ja.md)、Octomindが名前を検索する仕組みは[Tapシステム](../integration/04-tap-system.ja.md)を参照してください。

## セッションに名前を付けて再開する

```bash
# Create a named session, or resume it when it already exists
octomind run --name my-feature

# Resume a named session
octomind run --resume my-feature

# Open the interactive recent-session picker
octomind run --resume

# Resume the most recent session for this working directory
octomind run --resume-recent
```

## 非対話で実行する

`--format`を付けると、`octomind run`はセッションの入力欄を開かずにstdinからプロンプトを読みます。テキストは`plain`、イベントは`jsonl`を使います。位置引数はエージェントのタグなので、プロンプトはstdinで渡します：

```bash
echo "Explain the authentication module" | \
  octomind run developer --format plain

echo "List TODO items" | \
  octomind run developer --format jsonl
```

`--format`がなくても、パイプしたstdinは非対話の動作になり、plain出力を使います。空のstdinはエラーです。

## よくある質問

**起動にネットワークが必要なのはなぜですか。** Octomindはtapからエージェントの定義をダウンロードし、依存関係をインストールすることがあります。モデルへのリクエストにも、プロバイダーへの接続が必要です。画面のないマシンでログインに失敗する場合：

```bash
octomind login --no-browser
```

**コマンドが「入力がない」と表示するのはなぜですか。** 非対話の実行には、空でないstdinのプロンプトが必要です：

```bash
printf '%s\n' 'Summarize this project.' | octomind run --format plain
```

## 関連項目

- [設定](03-configuration.ja.md) — モデル、ロール、ツール、上限をカスタマイズ
- [AIプロバイダー](04-providers.ja.md) — Octomind hubを選ぶか、プロバイダーの認証情報を設定
- [セッション](05-sessions.ja.md) — 対話セッションと保存されるセッションを管理
- [MCPツール](07-mcp-tools.ja.md) — エージェントが使えるツールを確認
