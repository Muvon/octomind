# Octomind ドキュメント：オープンソースのAIコーディングエージェントCLI

Octomindはターミナル向けのオープンソースのAIコーディングエージェントおよびエージェントランタイムです。Rustのバイナリ1つで、選んだモデルを使い、ツールはMCPサーバーから取得します。これらのガイドでは、インストール、設定、実行の方法と、Rustコードに手を加える方法を説明します。まずターミナルのセッションから始め、次に自動化、連携、開発のガイドに進んでください。

## はじめに

バイナリをインストールして自分のOctomindアカウントにサインインすると、使えるようになります。既定の設定は、モデルをOctomindのhubから取得します：

```bash
curl -fsSL https://octomind.run/install.sh | bash
octomind login
octomind
```

`octomind login`は、ブラウザとCLIに表示されるコードの確認を求め、hubキーをOctomind専用の`config/.env`に、アカウントの認証情報を`config/auth.json`に保存します。モデルの選択は変わりません。新しい設定では、既定のエージェントは`assistant`、モデル名は`octohub:auto`です。詳しい手順は[インストール](usage/01-installation.ja.md)と[クイックスタート](usage/02-quickstart.ja.md)を参照してください。

## 設定

ロールやツールを追加する前に、設定を表示してエラーがないか確認します：

```bash
octomind config --show
octomind config --validate
```

既定の設定は、Linux/macOSでは`~/.local/share/octomind/config/`、Windowsでは`%LOCALAPPDATA%/octomind/config/`にあります。`OCTOMIND_DATA_DIR`を設定すると、Octomindのすべてのデータを別のフォルダーに置けます：

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind config --show
```

ファイルのマージと上書きは[設定](usage/03-configuration.ja.md)、プロバイダーの認証情報を自分で指定する場合は[AIプロバイダー](usage/04-providers.ja.md#自分のキーを使う)を参照してください。

## 運用

名前付きの対話セッションを作成または再開します：

```bash
octomind run --name project-review
# After exiting, continue the same session:
octomind run --resume project-review
```

セッション内で、コマンドを調べ、有効なツールを確認します：

```text
/help
/mcp
/exit
```

自動化では、プロンプトをstdinで渡し、出力形式に`plain`か`jsonl`を選びます：

```bash
printf '%s\n' 'Summarize the responsibilities of an MCP server in three sentences.' | octomind run --format plain
```

`octomind run`の引数は起動するエージェントなので、メッセージはstdinで渡します。常駐ワーカーは[デーモンとフック](integration/03-daemon-and-hooks.ja.md)、複数ステップの実行は[ワークフロー](usage/09-workflows.ja.md)を参照してください。

## 使い方ガイド

| ドキュメント | 説明 |
|----------|-------------|
| [インストール](usage/01-installation.ja.md) | 推奨手順、その他のインストール方法、シェル補完 |
| [クイックスタート](usage/02-quickstart.ja.md) | 最初のセッション、よく使うコマンド、非対話の利用 |
| [設定](usage/03-configuration.ja.md) | 設定の場所、マージ、モデル、ロール、MCPサーバー |
| [プロバイダー](usage/04-providers.ja.md) | Octomindのhub、プロバイダーの認証情報、モデルの選択、ローカルCLIバックエンド |
| [セッション](usage/05-sessions.ja.md) | 対話セッション、保存、マルチモーダル入力 |
| [ロール](usage/06-roles.ja.md) | ロール、プロンプト、権限、ツールアクセス |
| [MCPツール](usage/07-mcp-tools.ja.md) | 組み込みツールと実行時のツール管理 |
| [圧縮](usage/08-compression.ja.md) | コンテキストの自動圧縮 |
| [ワークフロー](usage/09-workflows.ja.md) | 複数ステップのAI処理ワークフロー |
| [コマンドとエージェント](usage/10-commands-and-layers.ja.md) | 独自コマンド、エージェント、プロンプト |
| [構造化出力](usage/11-structured-output.ja.md) | 自動化向けのJSON Schema出力 |
| [エディター連携](usage/12-editor-integration.ja.md) | Neovim、Zed、JetBrainsの設定 |
| [学習](usage/13-learning.ja.md) | 過去のセッションの教訓(Besydrプラグインが提供) |
| [Besydrプラグイン](usage/14-supervisor.ja.md) | 完了確認、計画、ツール結果の短縮(Besydrプラグインが提供) |
| [スキル](usage/15-skills.ja.md) | 自動で有効になるスキルと検証器 |
| [トークン効率](usage/16-token-efficiency.ja.md) | Octomindがコンテキストを小さく保つ仕組みと、調整できる項目 |
| [ローカルツール](usage/17-local-tools.ja.md) | プロジェクト内のスクリプトをMCPツールとして公開 |
| [ガードレール](usage/18-guardrails.ja.md) | ツール呼び出しを止めるプロジェクトのルールと、結果を検査するスクリプト |

## 連携ガイド

| ドキュメント | 説明 |
|----------|-------------|
| [WebSocketサーバー](integration/01-websocket-server.ja.md) | WebSocket経由のリモートセッション |
| [ACPプロトコル](integration/02-acp-protocol.ja.md) | Agent Client Protocolとの連携 |
| [デーモンとフック](integration/03-daemon-and-hooks.ja.md) | 長時間動くセッションとwebhookの待ち受け |
| [Tapシステム](integration/04-tap-system.ja.md) | エージェント、スキル、機能、ワークフローのレジストリ |
| [プラグイン](integration/05-plugins.ja.md) | プラグインを書くためのリファレンス：イベント、効果、設定 |
| [外部エンジン](integration/06-outside-engines.ja.md) | Claude Code、Codex、Antigravity、OpenCode、Piを1つのクライアントで使う |
| [Octomindでログイン](integration/07-login-with-octomind.ja.md) | 利用者がOctomindアカウントであなたのサイトにログインできるようにする |

## ユースケース

| ドキュメント | 説明 |
|----------|-------------|
| [CI/CDのコードレビュー](use-cases/01-ci-cd-code-review.ja.md) | 構造化出力による自動レビュー |
| [イベント駆動エージェント](use-cases/02-event-driven-agent.ja.md) | webhookで動くデーモンセッション |
| [独自ワークフロー](use-cases/03-custom-development-workflow.ja.md) | 複数段階の開発ワークフロー |
| [Webダッシュボード](use-cases/04-web-dashboard-integration.ja.md) | WebSocketでセッションを組み込む |
| [複数エージェントへの委任](use-cases/05-multi-agent-delegation.ja.md) | 専門エージェントに作業を任せる |
| [動的MCPサーバー](use-cases/06-dynamic-mcp-servers.ja.md) | 実行時のツールサーバー設定 |
| [スケジュールタスク](use-cases/07-scheduled-tasks.ja.md) | 時間指定メッセージと定期作業 |
| [長時間の開発](use-cases/08-long-running-development.ja.md) | 名前付きセッションと再開の流れ |
| [独自フック](use-cases/09-custom-hooks.ja.md) | スクリプトで処理するwebhook連携 |
| [安全なエージェント：サンドボックスとガードレール](use-cases/10-safe-agent-sandbox-and-guardrails.ja.md) | 破壊的なコマンドを防ぎ、エージェントの作業を検証 |
| [予測できるAI利用額](use-cases/11-keep-ai-spend-predictable.ja.md) | 利用額のチェックポイント、ロールごとのモデル、利用レポート |
| [「完了」を本当の完了に](use-cases/12-make-done-mean-done.ja.md) | 完了確認、計画の確認、テストの検証器 |
| [スキルでプロジェクトの規約を伝える](use-cases/13-teach-project-conventions-with-skills.ja.md) | 自動で有効になるスキルと規約の検証器 |
| [過去のセッションから学ぶ](use-cases/14-learn-from-past-sessions.ja.md) | 指摘した内容を次のセッションに引き継ぐ |
| [プロジェクトのスクリプトをツールに](use-cases/15-expose-project-scripts-as-tools.ja.md) | ローカルツールでエージェントに確認を実行させる |
| [エージェントを作って共有](use-cases/16-build-and-share-an-agent.ja.md) | tapエージェントの作成、公開、インストール |
| [コードベースを理解する](use-cases/17-understand-an-unfamiliar-codebase.ja.md) | ソースを根拠にした未知のリポジトリの把握 |
| [非公開コードとローカルモデル](use-cases/18-private-code-with-local-models.ja.md) | 非公開のロールはOllama、他はクラウドへ |
| [ファンアウトで別の意見を得る](use-cases/19-compare-models-with-parallel-fanout.ja.md) | 並列の分岐と判定ステップ |
| [動的ファンアウトで調査](use-cases/20-research-a-topic-with-dynamic-fanout.ja.md) | プランナー主導の並列調査 |
| [実装・レビュー・修正のループ](use-cases/21-implement-review-fix-loop.ja.md) | レビューを通るまで続く回数制限つきのグラフワークフロー |
| [Git履歴からリリースノート](use-cases/22-release-notes-from-git-history.ja.md) | 文章の下書きとスキーマ検証済みのリリースデータ |

## 開発ガイド

| ドキュメント | 説明 |
|----------|-------------|
| [ソースからのビルド](dev/01-building-from-source.ja.md) | Rustの準備と開発ビルド |
| [アーキテクチャ](dev/02-architecture.ja.md) | ソースのモジュールと内部の流れ |
| [MCPサーバー開発](dev/03-mcp-server-development.ja.md) | Octomind向けMCPサーバーの作り方 |
| [学習ベンチマーク](dev/05-learning-benchmark.ja.md) | 学習をBesydrが担うようになった後の学習ベンチマークの扱い |
| [エンジンの追加](dev/06-adding-an-engine.ja.md) | セッションを動かせる別のコーディングプログラムを接続する |

## よくある質問

既定の方法でインストールしてもシェルがバイナリを見つけられない場合は、インストーラーのディレクトリを現在のシェルのパスに追加します：

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

ログインでローカルのブラウザを開けない場合は、代わりにURLを表示します：

```bash
octomind login --no-browser
```

パイプしたコマンドが止まったままになる場合は、生成側がstdinを閉じていることを確認してください。Octomindは開始前にプロンプト全体を読みます。設定や認証情報のエラーは、上の`octomind config --validate`と以下のガイドから始めてください。

## トラブルシューティングとリファレンス

| ドキュメント | 説明 |
|----------|-------------|
| [よくある問題](troubleshooting/01-common-issues.ja.md) | インストール、設定、プロバイダー、セッションの問題 |
| [移行ガイド](troubleshooting/02-migration-guide.ja.md) | 旧設定のアップグレード |
| [CLIリファレンス](reference/01-cli-reference.ja.md) | CLIのサブコマンドとフラグ |
| [セッションコマンド](reference/02-session-commands.ja.md) | 対話のスラッシュコマンド |
| [設定リファレンス](reference/03-config-reference.ja.md) | 設定項目と既定値 |
| [環境変数](reference/04-environment-variables.ja.md) | 認証情報、上書き、実行時の変数 |

## 関連項目

- [アーキテクチャ](dev/02-architecture.ja.md)
- [CLIリファレンス](reference/01-cli-reference.ja.md)
- [よくある問題](troubleshooting/01-common-issues.ja.md)
- [GitHubリポジトリ](https://github.com/muvon/octomind)
- [Issues](https://github.com/muvon/octomind/issues)
- [Discussions](https://github.com/muvon/octomind/discussions)
- [プロバイダーライブラリ](https://github.com/muvon/octolib)
- [OctoHubゲートウェイ](https://github.com/Muvon/octohub)
