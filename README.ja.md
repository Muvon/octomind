<div align="center">
  <a href="https://octomind.run">
    <img src="assets/logo.svg" width="560" alt="Octomind、オープンソースのAIコーディングエージェント" />
  </a>

  <h3>オープンソースのAIコーディングエージェント。より少ないトークンで動く。</h3>

  [![CI](https://github.com/Muvon/octomind/actions/workflows/ci.yml/badge.svg)](https://github.com/Muvon/octomind/actions/workflows/ci.yml)
  [![Crates.io](https://img.shields.io/crates/v/octomind?style=flat-square&color=7c3aed)](https://crates.io/crates/octomind)
  [![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmuvon%2Foctomind%2Fbadges%2Fcoverage.json&style=flat-square)](https://github.com/muvon/octomind/actions/workflows/ci.yml)
  [![License](https://img.shields.io/badge/license-Apache%202.0-7c3aed?style=flat-square)](LICENSE)
  [![Stars](https://img.shields.io/github/stars/muvon/octomind?style=flat-square&color=7c3aed)](https://github.com/muvon/octomind/stargazers)

  [Webサイト](https://octomind.run) · [ドキュメント](https://octomind.run/docs/) · [Tapレジストリ](https://github.com/muvon/octomind-tap) · [ベンチマーク](#ベンチマーク) · [Issue](https://github.com/muvon/octomind/issues)

  <a href="README.md">English</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.pt-br.md">Português (Brasil)</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.zh-cn.md">简体中文</a> |
  <a href="README.zh-tw.md">繁體中文</a>
</div>

---

Octomindは、ターミナルやCIで、コードを読んで編集し、コマンドやテストを実行します。同じモデルgpt-6.3-astraを使った比較で、解決したタスクあたりのトークンは1.6Mでした。Codex CLIは2.9M、Piは3.1M、Microsoftのツール1つだけのエージェント[Freehand](https://github.com/microsoft/FreeHand)は1.7Mです。解決数は、どれも1回完結の実行65件中53件から56件でした。1回完結の実行とは、エージェントが依頼を1回だけ受け取る実行です。Octomindは私たちが作っていて、テストも私たち自身が行いましたが、[全周の記録を公開しています](#同じモデルで比べるoctomindとcodex-clifreehandpi)。

<p align="center">
  <a href="https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gold--13-one-shots--2-long-run-sequences">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/bench-tokens-dark.svg">
      <img src="assets/bench-tokens-light.svg" width="100%" alt="同じモデルでのOctomindとCodex CLI、Freehand、Piの比較。octobench GOLDスイート、クライアントごとに5周。gpt-6.1-sol: 1回完結の実行はどちらも65件中38件を解決、解決あたりのトークンはCodex CLIが3.4M、Octomindが2.2M、解決あたりの費用は$0.59と$0.45。gpt-6.2-astra: 解決はCodex CLIが65件中56件、Octomindが53件、解決あたりのトークンは3.0Mと1.5M、解決あたりの費用は$1.85と$1.15。gpt-6.3-astra: FreehandとOctomindはどちらも65件中54件を解決、解決あたりのトークンはFreehandが1.7M、Octomindが1.6M、解決あたりの費用は$1.44と$1.36。Piは65件中56件、Codex CLIは53件を解決、解決あたりのトークンは3.1Mと2.9M、解決あたりの費用は$1.88と$1.81">
    </picture>
  </a>
</p>

グラフは、テストした3つのモデルすべてを示しています。解決あたりのトークンは、Codex CLIと比べて、gpt-6.1-solでは約3分の1少なく、gpt-6.2-astraでは約半分でした。解決数の差は小さすぎて、どちらが上とは言えません。

Octomindが介入するのは、3つの場面です。

- **コンテキストがいっぱいになりそうな時**。古いメッセージは要約に置き換えられ、エージェントは元の内容を一字一句そのまま呼び戻せます。[圧縮](doc/usage/08-compression.ja.md)
- **コマンドがルールに反する時**。Octomindは実行前にブロックします。ルールはあなたがファイルに書きます。書くまでは1つもありません。[ガードレール](#ガードレール-ファイルに書くルール)
- **「完了」と言いながら終わっていない時**。既定の構成に含まれるプラグイン[Besydr](#besydr)が、作業を依頼内容と照らし合わせ、抜けがあればエージェントを作業に戻します。クローズドソースで、今のところ無料です。

ChatGPTのプラン、OpenAI、Anthropic、OpenRouter、DeepSeekなどのプロバイダーのAPIキー、または自分のマシンで動くモデルで使えます。Octomind自体はApache 2.0のオープンソースです。

## クイックスタート

**1. インストール**(Apple Silicon搭載のmacOS、Linux):

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
```

Windows、Homebrew、その他の方法は[インストール](#インストール)をご覧ください。

**2. モデルの取得元を選ぶ**。ターミナルでoctomindを一度起動します。

```bash
octomind
```

最初の対話実行では、設定を書き込む前に、モデルをどこから取得するかを尋ねます。

- **Octomind hub**(推奨): 私たちの有料モデルサービスです。ブラウザでのサインイン1回で、`auto`が仕事ごとにモデルを選びます。購入したクレジットで支払います。
- **自分のプロバイダー**: OpenRouter、OpenAI、Anthropic、DeepSeek、Ollama Cloudなど、octomindが対応するすべてのプロバイダーです。Octomindは非表示の入力でキーを尋ね、Octomind専用の`.env`(あなただけが読めます)に保存し、そのプロバイダーのモデルを一覧にして選べるようにします。1つのモデルをメインのエージェントと圧縮の両方に使うことも、それぞれ選ぶこともできます。
- **自分のChatGPTプラン**: `chatgpt`を選び、ブラウザでサインインします。APIキーは不要です。
- **このコンピューター**: 自分で動かすモデルサーバーには`local`を選びます。キーは不要で、そのサーバーのモデルを一覧にします。既定のアドレスは`localhost:11434`で、Ollamaが使うものです。別のサーバーには`LOCAL_API_URL`を設定します。
- **スキップ**: 出荷時の既定(`octohub:auto`)を使います。

後で変えるには`octomind configure`を実行します。スクリプト、パイプ入力、`--format`を指定した実行ではこの質問は出ず、既定の設定を使います。作業を確認するプログラム[Besydr](#besydr)は、独自のモデルを2つ使います。既定ではどちらも`octohub:auto`で、hubへのログインが必要です。自分のプロバイダーを選んだ場合は、最初のセッションの後に`octomind configure`をもう一度実行してください。その時点でOctomindはBesydrをダウンロード済みで、設定がそのモデルの設定を提案します。

**3. プロジェクトでエージェントを実行する。**

```bash
cd ~/your/project
octomind run developer
```

これで`developer`エージェントのセッションに入ります。やってほしいことを入力してください。エージェントは、確認を求めずにコードを読み、コマンドを実行します。エージェントを初めて実行するときは、ツールをインストールし、認証情報を尋ねることがあります。インターフェースはMarkdown表示に対応したシンプルな1行入力のプロンプトなので、SSH、`tmux`、CIのログでも動きます。

> `developer`はローカルの設定ではなく、既定のtap(エージェントをまとめた共有gitリポジトリ)である[`muvon/tap`](https://github.com/muvon/octomind-tap)のものです。名前を指定しない`octomind run`は、設定の`default`である`assistant`(汎用アシスタント)を起動します。tapのエージェントと同じ名前のロールが設定にあれば、そのロールが優先されます。

<p align="center">
  <a href="examples/fix-a-bug">
    <img src="examples/fix-a-bug/demo.gif" width="720" alt="Octomindが入れ子の範囲のバグを直し、7つのテストすべてに合格し、テストファイルは変更しない">
  </a>
</p>

[録画したバグ修正のデモ](examples/fix-a-bug): 失敗する2つのテスト、エージェントによる修正、そして独立したテストの再実行です。

## 知っておきたい既定の動作

- **コマンドを実行する前に確認を求めません**。[ルール](#ガードレール-ファイルに書くルール)を書くまで、エージェントはツールで可能なことは何でもできます。macOSとLinuxでは、`--sandbox`がプロジェクトの外への書き込みを禁止します。ただし`~/.local/share`や一時フォルダーなどの一部のパスは除きます。LinuxではLandlockに対応したカーネル(5.13以降)が必要で、対応していなければ何も禁止されません。サンドボックスは、ネットワークアクセスと、ほとんどの読み取りは禁止しません。`--readonly`は、読み取り専用のツールだけを使えるエージェントを起動します。
- **支出の上限は、自分で設定するまでありません**。`max_request_spending_threshold`は1回のリクエストの上限、`max_session_spending_threshold`はセッション全体の上限で、どちらも米ドルです。リクエストの上限に達すると、そのリクエストは停止します。セッションの上限に達すると、ターミナルのセッションでは続けるかどうかを尋ねます。非対話の実行は、どちらの上限でも終了コード75で停止します。
- **一部はクローズドソースです**。Octomindは初回の利用時に[Besydr](#besydr)をダウンロードします。Besydrなしで動かすには、設定のその項目に`enabled = false`を指定します。
- **利用状況の報告はオンです**。コードやプロンプトは含まれません。[送る内容とオフにする方法](#テレメトリ)。

## 仕組み

図は、あなたのメッセージから回答までの1ターンを追います。モデルに何が見えるか、ツールをどう実行するか、ターンがいつ終われるか、次のセッションが何を覚えているかです。左のOctomindがループを実行します。右の[Besydr](https://besydr.com)には、ループの5つの地点で問い合わせます。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-it-works-dark.svg">
  <img src="assets/how-it-works-light.svg" width="100%" alt="2つのレーン。Octomind(オープンソース)はエージェントのループを実行する: プロンプト、コンテキストの組み立て(AGENTS.mdとスキル、圧縮)、モデル、ツールのループ(ガード、MCPツール、フック、繰り返しの停止)、ターンの終了、バリデーター、応答。Besydr(クローズドソース、Octomindとともに無料、besydr.com)はそのループの5つのイベントに応える: プロンプトのたびに該当する教訓と常設ルールを加え、ツールの前に呼び出しを拒否することがあり、ツールの後に大きな結果を縮めてループの注記を加え、モデルが完了と言ったら完了の確認を実行し、/doneか終了時に教訓を学び、後のセッションで呼び戻す">
</picture>

- **モデルが見るもの**は、ツールの往復ごとではなく、ユーザーのメッセージごとに1回組み立てます。`AGENTS.md`、ルールがプロンプトに一致するスキル(標準の`SKILL.md`フォルダー)、それらのスキルが必要とするツール群(必要になったらそれぞれのMCPサーバーを起動します)です。Besydrは、一致する過去の教訓をいくつかと、常設ルールを加えます。[スキル](doc/usage/15-skills.ja.md) · [学習](doc/usage/13-learning.ja.md)
- **圧縮**は、会話が長くなると古いターンを要約に置き換え、タスクと直近の数件のメッセージは残します。元のメッセージはセッションのアーカイブに残り、要約は各部分がアーカイブのどのブロックに由来するかを示します。エージェントは`recall`ツールで、どのブロックも一字一句そのまま呼び戻せます。呼び戻した内容は通常のツール結果として届くので、それより前のメッセージは変わらず、プロンプトキャッシュも有効なままです。[圧縮](doc/usage/08-compression.ja.md)
- **ガード、フック、バリデーター**は、`.agents/guardrails.toml`のルールと、それが呼び出すスクリプトです。適用するかどうかをモデルが決めることはなく、Besydrの確認より先に実行されます。[ガードレール](doc/usage/18-guardrails.ja.md)
- **ツール往復の繰り返し**は、同じ往復が`max_identical_rounds`回(既定は10)続くと、通知を出してターンを終えます。これはBesydrの有無にかかわらずOctomind自身が行います。

### Besydr

[Besydr](https://besydr.com)は仕事を計画し、確認し、そこから学びます。別のクローズドソースのプログラムで、今のところOctomindとともに無料です。Octomind自体はオープンソース(Apache 2.0)で、エージェントのループ、ツール、ガードレールを実行します。

OctomindはBesydrをプラグインとして実行します。ループの決まった地点でOctomindがイベントを送り、答えを待って適用します。

| いつ | Besydrがすること |
|---|---|
| プロンプトのたび | 一致する過去の教訓をいくつかと常設ルールを、モデルが見る内容に加える |
| ツール呼び出しの前 | その往復の呼び出しを確認し、衝突が確かめられた場合だけ拒否する |
| ツール呼び出しの後 | 大きすぎる結果を、タスクに必要な行まで削る。往復が繰り返されるか新しいものを生まないときは注記を加える |
| モデルが完了と言ったとき | あなたの依頼から作ったチェックリストに照らして仕事を確認する。抜けがあればエージェントを作業に戻す |
| `/done`またはセッション終了 | セッションから、あなた自身の言葉で教訓を抽出する。後のセッションが一致するものを呼び戻す |

Besydrは、`/plan`が表示する計画も作り、進めます。新しい設定にはBesydrが含まれていて、Octomindは初回の利用時にダウンロードします。その後は1つのBesydrサーバーがすべてのセッションに対応します。Besydrは独自のモデルを2つ使い、既定はhubへのログインが必要な`octohub:auto`です。自分のプロバイダーを選んだ場合は、`octomind configure`がその設定を提案します。Besydrなしの素のエージェントループを動かすには、その項目に`enabled = false`を設定します。[OctomindがBesydrを実行する方法](doc/usage/14-supervisor.ja.md) · [プラグインのプロトコル](doc/integration/05-plugins.ja.md) · [学習](doc/usage/13-learning.ja.md) · [Besydrのドキュメント](https://besydr.com/docs)

## ガードレール: ファイルに書くルール

リポジトリに`.agents/guardrails.toml`を置くと、Octomindは、そこで始めるすべてのセッションにそのルールを適用します。コンパイルするコードも、インストールするプラグインもありません。誰かがクリックする必要もないので、ルールはCI、デーモン、定期実行でも働きます。

```toml
# ある種類のコマンドを実行前に止める
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"
message = "rm -rf blocked."

# このセッションでエージェントがgit statusを実行するまで、pushを止める
[[guard]]
match   = "shell(command=git push)"
when    = ["-shell(command=git status)"]
message = "Run git status and review the changes before pushing."
```

| 層 | 実行するとき | すること |
|---|---|---|
| **ガード** | ツール呼び出しの前 | 能力(`shell`などのツールの種類)、引数(正規表現)、セッションですでに実行した内容で呼び出しを止めます。エージェントには結果の代わりにあなたのメッセージが届きます。 |
| **フック** | ツールの結果の後 | スクリプトを実行します。0以外で終了すると、エージェントには標準出力がメッセージとして届き、同じターン内でlintやformatのエラーを直せます。 |
| **バリデーター** | ターンの後 | エージェントが終了したときにスクリプトを実行します。0以外で終了すると、エージェントには標準出力が届き、もう1ターンを始めるので、誰かが手作業で変更を承認する必要はありません。 |

Claude Codeのフックを知っている場合: ガードはTOMLで書く`PreToolUse`の拒否で、スクリプトは要りません。この表のフックは`PostToolUse`、バリデーターは`Stop`にあたります。

フックとバリデーターのスクリプト例: [ガードレールのガイド](doc/usage/18-guardrails.ja.md)。

## 実行できる場所

起動する方法は5つあります。ロール、ツール、ガードレールは、どの方法でも同じように働きます。

| 使い方 | 用途 | ドキュメント |
|---|---|---|
| 対話型CLI | 日々の仕事、分野を問わない | [セッション](doc/usage/05-sessions.ja.md) |
| 非対話(`--format plain` / `jsonl`) | CI、スクリプト、定期ジョブ | [CLIリファレンス](doc/reference/01-cli-reference.ja.md) |
| デーモン + `send` | バックグラウンドのエージェント、継続監視 | [デーモンとフック](doc/integration/03-daemon-and-hooks.ja.md) |
| WebSocket(`octomind server`) | IDEプラグイン、ダッシュボード、連携 | [WebSocketサーバー](doc/integration/01-websocket-server.ja.md) |
| ACP(`octomind acp`) | Zed、JetBrains、VS Code、NeovimなどACP対応エディタ内のエージェント | [ACPプロトコル](doc/integration/02-acp-protocol.ja.md) |

```bash
# 対話モード
octomind run developer

# 非対話モード — CI、スクリプト、自動化
echo "Explain the auth module" | octomind run developer --format plain

# デーモン — 動かし続け、別のターミナルから話しかける
echo "watch the build" | octomind run --name watcher --daemon --format jsonl
octomind send --name watcher "run the test suite"
```

機械可読の結果が必要ですか? `--schema schema.json`を渡すと、最終応答をJSON Schemaに制約します(構造化出力に対応するモデルが必要)。[構造化出力](doc/usage/11-structured-output.ja.md)をご覧ください。

## 機能

| 機能 | 得られるもの | 詳しく |
|---|---|---|
| **エージェントとtap** | モデル、プロンプト、MCPサーバー、権限をまとめたエージェント。ツールの依存関係は初回の利用時にインストールします | [tapの仕組み](doc/integration/04-tap-system.ja.md) |
| **モデル** | Octomind hub、ChatGPTのプラン、自分のAPIキー、またはローカルモデル。ロールごとに別のモデルも使えます | [プロバイダーとモデル](doc/usage/04-providers.ja.md) |
| **ロール** | ロールごとのモデル、システムプロンプト、ツール | [ロール](doc/usage/06-roles.ja.md) |
| **ワークフロー** | 複数ステップのパイプライン。ステップごとにモデルとツール群を持ちます | [ワークフロー](doc/usage/09-workflows.ja.md) |
| **MCPクライアント** | stdioとStreamable HTTPのサーバー(OAuth対応)。セッション中にサーバーの有効/無効を切り替えられます | [MCPツール](doc/usage/07-mcp-tools.ja.md) |
| **Agent Skills** | 標準の`SKILL.md`スキル。セッションのtap名前空間、プロジェクトの`.agents/skills/`、`~/.agents/skills/`の順で読みます。必要なときに有効になるので、コンテキストは小さいままです | [スキル](doc/usage/15-skills.ja.md) |
| **ローカルのプロジェクトツール** | `.agents/tools/`の実行可能スクリプトは、自動でツールとして登録されます | [ローカルツール](doc/usage/17-local-tools.ja.md) |
| **プラグインと`AGENTS.md`** | tap、`.agents/plugins/`、`~/.config/agents/plugins/`のAgent Plugins(`plugin.json` + スキル + `mcp.json`)。プロジェクトの`AGENTS.md`はセッション開始時に読み込みます | [設定](doc/usage/03-configuration.ja.md) |
| **Besydr** | 作業を計画し、完了を確認し、長いツール出力を短くし、プロジェクトとロールごとに教訓を保持します | [Besydr](#besydr) |
| **サンドボックス** | `--sandbox`は、`~/.local/share`や一時フォルダーなどの一部のパスを除き、作業ディレクトリの外への書き込みを禁止します。Landlock(Linux)かSeatbelt(macOS)を使い、すべてのシェル、MCPサーバー、サブエージェントに引き継がれます | [設定リファレンス](doc/reference/03-config-reference.ja.md) |
| **トークン効率** | プロンプトキャッシュの料金を反映した費用の集計と、かかる費用より多く節約できるときに実行する圧縮 | [トークン効率](doc/usage/16-token-efficiency.ja.md) |

### エージェント

エージェントは`agents/<name>/default.toml`という1つのファイルです。プロンプト、モデル、MCPサーバー、ツールの権限が入っていて、コードを書く必要はありません。専門知識はスキルから得ます。スキルは、依頼が条件に一致すると読み込まれます。エージェントは[tap](doc/integration/04-tap-system.ja.md)で共有します。tapは、他の人も追加できるgitリポジトリです。非公開のtapを使えば、`acme:reviewer`のような、エージェントの独自の派生版を追加できます。

```bash
octomind run developer            # 開発の仕事
octomind run doctor               # 健康の質問
octomind run lawyer               # 法律の質問。法域ごとの手続きはスキル
OCTOMIND_SKILLS=doctor-blood-tests octomind run doctor   # 専門スキルを1つ先に読み込む
octomind run developer --readonly # 読み取り専用のツールだけが実行できる
```

エージェントを実行すると、tapからそのファイルをダウンロードし、必要なプログラムをインストールし、認証情報を集め、適切なMCPサーバーを起動してから、セッションを開きます。

自分のものを作って登録できます。

```bash
octomind tap init yourteam/my-tap   # 雛形作成、検証、git init、ローカル登録
octomind tap yourteam/my-tap        # GitHubに公開した後、別のマシンで
```

`octomind-`の接頭辞は自動で付きます。`yourteam/my-tap`は
`yourteam/octomind-my-tap`リポジトリに対応します。

## ベンチマーク

オープンソースのプロジェクトでマージされたプルリクエストから作ったベンチマーク[octobench](https://github.com/Muvon/octobench)で測定しました。各エージェントは修正前のリポジトリで作業し、マージされた修正に含まれる非公開のテストが合否を決めます。これは公開済みの結果で、このチェックアウトを測ったものではありません。

### 同じモデルで比べるOctomindとCodex CLI、Freehand、Pi

octobenchのGOLDスイートは、13の1回完結のタスクと、モデルのコンテキストウィンドウを超える15ターンの系列2つです。モデルごとに、Octomindともう1つのクライアントが、同じ思考の強度とコンテキストウィンドウでスイートを5回実行しました。期間は2026年11月8日から12月27日です。PiとCodex CLIも、gpt-6.3-astraで5回実行しました。期間は12月23日から27日です。解決とは、合格した1回完結のタスク、または合格した系列のターンです。

| モデル | クライアント | 1回完結の解決 | 合格した系列ターン | 解決あたりのトークン | 解決あたりの費用 |
|---|---|---|---|---|---|
| gpt-6.1-sol | Codex CLI | 38/65 | 140/140 | 3.4M | $0.59 |
| | Octomind | 38/65 | 140/140 | 2.2M | $0.45 |
| gpt-6.2-astra | Codex CLI | 56/65 | 136/140 | 3.0M | $1.85 |
| | Octomind | 53/65 | 134/140 | 1.5M | $1.15 |
| gpt-6.3-astra | Codex CLI | 53/65 | 140/140 | 2.9M | $1.81 |
| | Freehand | 54/65 | 140/140 | 1.7M | $1.44 |
| | Pi | 56/65 | 140/140 | 3.1M | $1.88 |
| | Octomind | 54/65 | 140/140 | 1.6M | $1.36 |

- **Codex CLIと同じ解決数で、トークンは少ない**。gpt-6.1-solでは、どちらのクライアントも1回完結の実行65件中38件を解決し、採点した系列ターン140すべてに合格しました。1周で使ったトークンは、Octomindが76.6M、Codex CLIが122.4Mでした。
- **gpt-6.2-astraの解決数の差は、明確な差ではない**。1回完結の実行の解決は、Codex CLIが56件、Octomindが53件でした。octobenchの対になった検定ではp=0.45です。1周で使ったトークンは、Octomindが54.5M、Codex CLIが114.8Mでした。
- **gpt-6.3-astraではFreehandに近い**。どちらも1回完結の実行65件中54件を解決し、採点した系列ターン140すべてに合格しました。1周の費用はOctomindが$52.78、Freehandが$55.94でした。合計トークンは近いものの、Freehandは入力の全額料金を払うトークンが多く、出力も多く書きました([費用が違う理由](https://octomind.run/blog/octomind-vs-freehand))。
- **最も長い系列ではOctomindが、他の大半の項目ではFreehandがトークンが少ない**。DuckDBの系列の中央値は、Octomindが16.3M、Freehandが29.9Mでした。ESLintの系列(2.2M対6.4M)と、13の1回完結のタスクのうち12では、Freehandが少なくなりました。両者が解決した仕事を項目ごとに見ると、Freehandは費用も安く(相対費用指数0.80対1.11)、1周のエージェント時間も短くなりました(2.8時間対3.6時間)。
- **gpt-6.3-astraでは、PiとCodex CLIのほうがトークンが多い**。1回完結の実行65件のうち、[Pi](https://www.npmjs.com/package/@earendil-works/pi-coding-agent)は56件、Codex CLIは53件を解決しました。明確な差ではありません。採点した系列ターン140は、どちらもすべて合格しました。1周で使ったトークンはPiが120.9M、Codex CLIが110.8Mで、ほとんどがキャッシュの読み取りです。エージェント時間は4.3時間と3.1時間でした。1周のトークンは、Octomindが63.9M、Freehandが64.6Mでした。
- **すべての周を公開しています**。スコアカード: [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-61-sol) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-62-astra) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-63-astra)。周ごとの記録: Codex CLI [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.3-astra.md)、Freehand [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/freehand-gpt-6.3-astra.md)、Pi [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/pi-gpt-6.3-astra.md)、Octomind [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.3-astra.md)。スイートの選び方: [GOLD.md](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/GOLD.md)。

### 25タスクでの4つのエージェント

2026年7月30日の実行です。Python、PHP、Rust、C++、JavaScriptの**マージされたプルリクエストから集めた25タスク**を、4つのエージェントで実行しました。Claude Code、Codex、opencodeは調整なしです。Octomindはglm-5.2向けに調整した設定を使い、早く止まりすぎたエージェントを作業に戻す追加の確認を入れたビルドで実行しました。

| | 解決 | judge Σ / 2500 | 費用 | 実時間 |
|---|---|---|---|---|
| **octomind + glm-5.2** | **24/25** | **2264** | $63.43 | 3.6h |
| claude code + claude-opus-5 | 23/25 | 2262 | $81.79 | 6.7h |
| codex + gpt-5.6-sol | 21/25 | 2127 | $14.86 | 1.0h |
| opencode + glm-5.2 | 19/25 | 2093 | $129.54 | 3.3h |

- **ハーネスが効きます**。opencodeは同じモデルとエンドポイントを使いましたが、octomindは24対19で多く解決し、費用はおよそ半分でした。これは個々の機能ではなく、octomindの調整済みの設定も含めたハーネス全体の比較です。
- **glm-5.2はプロンプトキャッシュなし**。glm-5.2は入力の料金を全額払い、Opusはコンテキストの再読み込みの約97%がキャッシュ料金でした。それでもoctomindは解決数、費用、実時間でclaude codeを上回りました。codexはより安く速い一方、解決数は少なめでした。
- **再現できます**。ケースごとの表、成果物、再現の手引き: [BENCHMARK.md](https://github.com/Muvon/octobench/blob/8aa39684ff6103782aacb1bd79ea98e96e50d6cf/BENCHMARK.md)。背景: [ブログ記事](https://octomind.run/blog/coding-agent-benchmark-real-prs)。

## インストール

| 方法 | コマンド |
|---|---|
| **インストールスクリプト**(推奨) | `curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh \| bash` |
| **インストールスクリプト**(Windows PowerShell) | `irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 \| iex` |
| **Homebrew**(macOS) | `brew install muvon/tap/octomind` |
| **Scoop**(Windows) | `scoop bucket add muvon https://github.com/Muvon/scoop-bucket`の後に`scoop install muvon/octomind` |
| **Cargo**(Rust 1.95+) | `cargo install octomind` |
| **Docker** | `docker run --rm ghcr.io/muvon/octomind --help` |
| **ソースから** | `git clone https://github.com/muvon/octomind.git && cd octomind && cargo build --release` |

インストールスクリプトはOSとアーキテクチャ(x86_64/aarch64のLinux、Apple SiliconのmacOS)を検出し、`~/.local/bin/`にインストールします。変更するには`--install-dir <DIR>`を渡すか、`OCTOMIND_INSTALL_DIR`を設定します。Windows(x86_64/aarch64)では、`install.ps1`が`%LOCALAPPDATA%\octomind\bin`にインストールしてユーザーの`PATH`に追加します。`OCTOMIND_INSTALL_DIR`と`OCTOMIND_VERSION`にも従います。`install.sh`はGit BashやMSYS2でも引き続き動きます。

**コマンドが見つからない場合は?** インストール先を`PATH`に追加します。

```bash
export PATH="$HOME/.local/bin:$PATH"
```

ソースからのビルドには`protoc`が必要です。OSごとの前提条件は[ソースからのビルド](doc/dev/01-building-from-source.ja.md)をご覧ください。

確認します。

```bash
octomind --version
octomind config      # 既定の設定を生成する
octomind run         # 最初のセッションを開始する
```

シェル補完: `octomind completion <bash|zsh|fish|elvish|powershell>`。

### モデルへのアクセス

`octomind configure`はいつでも実行でき、ハブと自分のプロバイダーを切り替えられます。変更するのは2つのモデル名(メイン、圧縮)だけで、他の設定とコメントは保たれます。自分のプロバイダーを選び、Besydrがインストールされている場合は、Besydrの2つのモデルの設定も提案します。

**Octomind hub** — `octomind configure`でハブを選ぶか、`octomind login`を実行します(`gh auth login`のように、ブラウザでコードを確認します)。どちらの場合も、hubキーがあなたのマシンに保存されます。既定の設定はすでに`octohub:auto`を使います。[詳しく](https://octomind.run/hub)。

**ChatGPTプラン** — `octomind configure`で`chatgpt`を選び、ブラウザでサインインします。その後、OctomindはAPIキーの代わりにあなたのプランを使います。

**自分のキーを使う** — `octomind configure`でプロバイダーを選びます。手動で設定する場合は、プロバイダーの環境変数(`OPENROUTER_API_KEY`、`OPENAI_API_KEY`、`ANTHROPIC_API_KEY`、`DEEPSEEK_API_KEY`など)を設定し、そのプロバイダーのモデルを設定ファイルに書きます。圧縮のモデルも既定は`octohub:auto`なので、両方を変更してください。

```toml
[model]
name = "anthropic:claude-sonnet-5-5"

[compression.model]
name = "anthropic:claude-haiku-5-5"
```

プロバイダーの詳細とロールごとの上書き: [プロバイダーとモデル](doc/usage/04-providers.ja.md)。

## 設定

設定ファイルは、macOSとLinuxでは`~/.local/share/octomind/config/config.toml`、Windowsでは`%LOCALAPPDATA%/octomind/config/`にあります。データのルートを変えるには`OCTOMIND_DATA_DIR`を設定します。

```bash
octomind config --show       # 現在の設定を表示する
octomind config --validate   # 設定を検証する
```

`-c`で1回の実行だけ任意の値を上書きできます。

```bash
octomind run -c max_identical_rounds=0
```

Unixでは、実行中のプロセスがOctomind 0.80.2以降であることを確認してください。古い版はSIGHUPで終了することがあります。
そのうえで、実行中の`octomind run`、`octomind acp`、`octomind server`に`kill -HUP <pid>`を送ると、
[再起動せずに設定を再読み込み](doc/usage/03-configuration.ja.md#実行中のプロセスを再読み込みするunix)します。

詳細: [設定リファレンス](doc/reference/03-config-reference.ja.md) · [環境変数](doc/reference/04-environment-variables.ja.md)。

### セッションのコマンド

| コマンド | 説明 |
|---|---|
| `/help` | すべてのコマンドを表示 |
| `/info` | トークン使用量と費用 |
| `/model anthropic:claude-sonnet-5-5` | セッション中にモデルを切り替える |
| `/role developer` | 設定済みのロールかtapのエージェントに切り替える |
| `/new Review auth` | 新しいセッションを始める(タイトルは任意) |
| `/done` | コンテキストの圧縮を強制する(Besydrプラグインがあれば、教訓の抽出も始めます) |
| `/exit` | セッションを終了する |

全一覧: [セッションのコマンド](doc/reference/02-session-commands.ja.md)。

### テレメトリ

Octomindは利用状況を報告します。送るのは、使われたコマンド、ツール、モデル、実行時間、トークン数、エラーの種類、panicが起きたOctomindのソースファイルと行です。Octomind hubにサインインしていなければ、報告は匿名です。サインインしている場合は、アカウントに紐づきます。コード、プロンプト、ファイルパス、ツールの引数、環境変数の値が含まれることはありません。ターミナルでの初回実行で、テレメトリがオンであることを一度表示します。`OCTOMIND_TELEMETRY=log`は、送信せずに内容を出力します。無効にする方法は3つあります。

```bash
export DO_NOT_TRACK=1          # ツール共通の標準。最優先される
export OCTOMIND_TELEMETRY=0    # このシェルの以降のコマンド向け
# またはconfig.tomlで`telemetry = false`を設定する
```

項目の一覧: [テレメトリ](doc/reference/04-environment-variables.ja.md#テレメトリー)。

## ドキュメント

| はじめに | さらに詳しく | 連携 | リファレンス |
|---|---|---|---|
| [インストール](doc/usage/01-installation.ja.md) | [ロール](doc/usage/06-roles.ja.md) | [WebSocketサーバー](doc/integration/01-websocket-server.ja.md) | [CLI](doc/reference/01-cli-reference.ja.md) |
| [クイックスタート](doc/usage/02-quickstart.ja.md) | [ワークフロー](doc/usage/09-workflows.ja.md) | [ACPプロトコル](doc/integration/02-acp-protocol.ja.md) | [設定](doc/reference/03-config-reference.ja.md) |
| [設定](doc/usage/03-configuration.ja.md) | [圧縮](doc/usage/08-compression.ja.md) | [デーモンとフック](doc/integration/03-daemon-and-hooks.ja.md) | [セッションのコマンド](doc/reference/02-session-commands.ja.md) |
| [プロバイダーとモデル](doc/usage/04-providers.ja.md) | [ガードレール](doc/usage/18-guardrails.ja.md) | [エディタ連携](doc/usage/12-editor-integration.ja.md) | [環境変数](doc/reference/04-environment-variables.ja.md) |

全索引: [doc/README.md](doc/README.ja.md) · オンライン版: [octomind.run/docs](https://octomind.run/docs/)。

## コントリビューション

いちばん助けになるのは、**エージェントとスキル**です。心臓専門医なら`doctor-medication-info`スキル、税務弁護士なら`lawyer-us-law`、セキュリティ研究者なら`security-code-review`を公開できます。必要なのは`SKILL.md`ファイル1つで、同じ問題を抱える誰もが、その分野を知るエージェントを使えます。

- [tapエージェントの書き方](https://github.com/muvon/octomind-tap)
- [未解決のIssue](https://github.com/Muvon/octomind/issues/171)

コードの貢献も歓迎します。フックを設定し、pushする前にゲートを実行してください。

```bash
pip install pre-commit && pre-commit install
make dev    # fmtの確認、check、4つのfeature構成のClippy、デバッグテスト
```

コミットは[Conventional Commits](https://www.conventionalcommits.org)に従います。詳しいガイド、アーキテクチャの概要、コード規約: [CONTRIBUTING.md](CONTRIBUTING.md) · 内部構造: [アーキテクチャ](doc/dev/02-architecture.ja.md)。

コミュニティへの参加は[行動規範](CODE_OF_CONDUCT.md)に従います。脆弱性は[セキュリティポリシー](SECURITY.md)に沿って非公開で報告してください。

## ライセンス

Apache License 2.0 — [LICENSE](LICENSE)をご覧ください。

---

<div align="center">
  <strong>Octomind</strong> by <a href="https://muvon.io">Muvon</a> · <a href="https://octomind.run">Webサイト</a> · <a href="https://octomind.run/docs/">ドキュメント</a>
</div>
