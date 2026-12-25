# チームに再利用できるリリースレビューのエージェントを配る

リリースレビューのエージェントをtap(エージェントを収めたフォルダーやGitリポジトリ)にまとめ、チームのすべてのリリースレビューが同じチェックリストで行われるようにします。チーム全員がこれをインストールし、チェックリストには展開と巻き戻しの詳細も含まれます。

## 問題

リリースのどの詳細が重要かを1人が知っていますが、その知識はその人のプロンプトとレビューコメントの中にあります。他の人がリリースレビューを頼むと、違うチェックリストになり、展開や巻き戻しの詳細が欠けます。レビューの方法を全員がインストールできる名前つきのエージェントに入れ、各チームの製品名は共有マニフェストの外に置きます。

## 用意するもの

- `octomind tap init`による[tapのひな形と登録](../integration/04-tap-system.ja.md)。
- 名前で指定する[エージェントのマニフェスト](../integration/04-tap-system.ja.md)。
- `{{ENV:TEAM_PRODUCT}}`を使う[マニフェストの環境入力](../integration/04-tap-system.ja.md)。
- 同じエージェントを使う[対話とパイプのセッション](../usage/05-sessions.ja.md)。
- GitHubかローカルディレクトリでの[tapの配布と削除](../integration/04-tap-system.ja.md)。

## 前提条件

macOSかLinuxでBashを使います。Octomindと既存のログインを確認します：

```bash
octomind --version
octomind login
octomind config --validate
```

tapの初期化はGitと、組み込みの`muvon/tap`からダウンロードするひな形を使います。ひな形の検証器にはBashと、TOML対応のPythonが必要になることがあります。開始前に確認します：

```bash
git --version
bash --version
python3 -c 'import tomllib; print("TOML parser ready")'
```

この確認にはPython 3.11以上を使います。最初のひな形のダウンロードにはネットワークが必要です。GitHubで共有する場合は、ブラウザでGitHubアカウントにサインインし、[リポジトリの作成手順](https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-new-repository)に従ってください。ローカルでの作成手順にGitHubトークンは不要です。

## 手順

### 1. 自分のアカウント名でtapを作る

プロジェクトを置く親ディレクトリで実行し、プロンプトにGitHubのユーザー名を入力します。`release-kit`はtapのリポジトリの短い名前で、`release-reviewer`は手順2と3で作るエージェントです。これらはこれから作るもので、既存の公開tapではありません。

このコマンドは`./octomind-release-kit`を作成し、展開されたひな形を検証し、Gitリポジトリを初期化して、ローカルに登録します。開始用のエージェントを`agents/release-reviewer/default.toml`に生成します。出力でそのディレクトリとエージェント名を確認します。

```bash
printf 'Your GitHub username: '
read -r TAP_OWNER
export TAP_OWNER
octomind tap init "$TAP_OWNER/release-kit" --agent release-reviewer
```

### 2. エージェントの置き場所を確認する

開始用のエージェントはtap内の`agents/release-reviewer/default.toml`です。ディレクトリ`release-reviewer`はエージェントのnamespace(そのスキルとバリアントが共有する名前)です。ファイル`default.toml`はその基本エージェントなので、実行するときのタグは`release-reviewer`です。リリースレビューのスキルは`agents/release-reviewer/skills/`に追加します。機能、依存関係のインストーラー、ワークフロー、Agent Pluginは、それぞれ専用の最上位ディレクトリを持ちます。このエージェントは会話でリリースノートを渡すため、マニフェストだけで足ります。

置き換える前に、生成された開始用を確認します：

```bash
cat octomind-release-kit/agents/release-reviewer/default.toml
```

### 3. リリースレビューの方法を保存する

`octomind-release-kit/agents/release-reviewer/default.toml`を、この完全なマニフェストに置き換えます。初回のキャッシュに指示が含まれるよう、エージェントを初めて実行する前に保存してください。

`Title`と`Description`のコメント行は、エージェントを探すときの説明になります。Octomindは最初のロールの`name`をディレクトリから決まるタグに設定するので、自分で書く名前はパスと一致させてください。

`TEAM_PRODUCT`は秘密でない入力です。置換すると値が直接プロンプトに入るため、この項目に認証情報を使わないでください。各ユーザーが自分のモデルを選べるよう、モデルのプロファイルは省きます。

```toml
# Agent: release-reviewer
# Title: Release Readiness Reviewer
# Description: Review release notes for compatibility, rollout, verification, and rollback evidence.

[[roles]]
name = "release-reviewer"
system = """
You review release notes for {{ENV:TEAM_PRODUCT}}.
Use only information supplied in the conversation.
Do not fetch files, run commands, or deploy anything.
For each review, use these four headings:
Compatibility, Rollout, Verification, Rollback.
Under each heading, quote relevant evidence from the supplied note.
If evidence is missing, write Missing and ask one specific question.
Finish with Ready only when all four areas have explicit evidence;
otherwise finish with Needs details.
Treat a claim that something was tested as a claim, not independent proof.
"""
welcome = "Release review for {{ENV:TEAM_PRODUCT}}. Paste a release note."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 4. 製品の入力を渡してエージェントを起動する

最初の実行は例の製品名を使います。各メンバーはtapを編集せずに別の値をexportできます。同じ入力が歓迎メッセージに表示されるので、依頼を送る前に置換を目で確認できます。

変数が設定されていない場合、Octomindは値を尋ね、現在のディレクトリの`.env`に保存することがあります。先にexportすれば、パイプの実行でも入力の確認を避けられます。TOMLの区切り文字を含まない単純な文章を使ってください。

```bash
export TEAM_PRODUCT='Harbor Reports'
octomind run release-reviewer
```

### 5. レビューの方法を試す

意図的に不完全なこのリリースノートを入力します。レビューを待ってから`/info`と`/exit`を入力します。

求めた4つの見出しと、欠けている展開、検証、巻き戻しの根拠についての質問が返ることを期待します。求める判定は`Needs details`です。これはプロンプトの受け入れ条件で、モデルの出力を保証するものではありません。`/info`で有効なロールが`release-reviewer`であることを確認できます。

```text
Review this release note: Harbor Reports 2.4 changes the CSV export date format from MM/DD/YYYY to YYYY-MM-DD.
/info
/exit
```

### 6. 入力がマニフェストと独立して変わることを確認する

別の製品名と完全なノートで2回目のレビューを実行します。モデルは同じ見出しで提供された根拠を評価するはずです。段階展開や巻き戻しの訓練を自分で行ったと主張してはいけません。

```bash
export TEAM_PRODUCT='Harbor Inventory'
printf '%s\n' \
  'Review: Harbor Inventory 2.4 keeps the existing CSV schema.' \
  'Rollout: enable for the internal team first, then expand after a day without export errors.' \
  'Verification: the release owner reports that the CSV fixture checks passed on the release candidate.' \
  'Rollback: disable the feature flag and restore the previous service image; the owner reports a drill passed.' | \
  octomind run release-reviewer --format plain
```

### 7. マニフェストを公開して別のマシンにインストールする

手順1で入力したアカウントに、正確に`octomind-release-kit`という名前のリポジトリをGitHubで作ります。GitHubの[ファイルのアップロード手順](https://docs.github.com/en/repositories/working-with-files/managing-files/adding-a-file-to-a-repository)で、`agents/release-reviewer/default.toml`を同じ相対パスに追加して、変更を保存します。このエージェントはマニフェスト1つで足り、ひな形のファイルは参照しません。

この例では公開リポジトリを使います。Octomindをインストールしてログイン済みの別のマシンで、公開者のユーザー名を入力してインストールします。インストーラーはGitHubで`user/release-kit`を`user/octomind-release-kit`に対応づけます。

```bash
printf 'Publisher GitHub username: '
read -r TAP_OWNER
export TEAM_PRODUCT='Harbor Reports'
octomind tap "$TAP_OWNER/release-kit"
octomind run release-reviewer
```

### 8. 試し終わったらインストールを削除する

先にセッションを終了します。`TAP_OWNER`を設定した同じシェルでtapを削除し、登録一覧を確認します。ローカルtapの削除はソースディレクトリを残します。GitHubのtapの削除はディスク上のクローンを残します。どちらもキャッシュされたエージェントのマニフェストは消さないため、登録の削除だけではタグが実行できなくなったかの確認になりません。

```bash
octomind untap "$TAP_OWNER/release-kit"
octomind tap
```

## 動作を確認する

作成したマシンでは、ローカルtapの登録を残しておきます。手順8で削除した場合は、先に`octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit`で戻します。次に小さなレビューを送ります：

```bash
export TEAM_PRODUCT='Harbor Reports'
printf '%s\n' 'Review: Harbor Reports changes a CSV column name. No rollout or rollback details are available.' | \
  octomind run release-reviewer --format plain
```

4つのレビューの見出し、欠けている詳細、`Needs details`を確認します。製品名の置換は対話の歓迎メッセージで別に確認してください。2台目のマシンで同じ入力を比べ、共有の動作を確認します。

## スキルかバリアントか

エージェントは仕事の1分野全体を受け持ち、自分で作業します。その分野内の専門性(手順、形式、法域、プラットフォーム)は、エージェントのnamespaceのスキルです。これが既定で、コミュニティtapもこの形です。基本エージェント36個、namespace所有のスキル数百個、バリアントはありません。

バリアント(`<namespace>:<variant>`)は例外です。非公開tap向けで、スキルでは仕事ができない場合に限ります。次の順に問いかけて選びます：

1. 手順、形式、法域、プラットフォームについて追加の指示が必要ですか。スキルを書きます。
2. 基本エージェントに加えて追加のツールが必要ですか。frontmatterの`capabilities:`でそれらを持ち込むスキルを書きます。
3. 独自のシステムプロンプトとアイデンティティ、独自の機能の組(少ない、または異なるツール)、独自のモデル、独自の安全ルールが必要ですか。バリアントを書きます。

両方の設定は[Tapシステム](../integration/04-tap-system.ja.md#スキルかバリアントか)を参照してください。

## 応用

- **ローカルで共有。** メンバーにtapのディレクトリを渡します。公開せずに`octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit`で登録できます。
- **別のモデルを使う。** 実行コマンドに`-m octohub:auto`を追加するか、tapのガイドのとおり名前だけの`[taps]`モデル対応を設定します。明示的なロールのモデルを持つマニフェストはその対応より優先します。
- **別の分野の仕事。** 方法を新しい`agents/<name>/default.toml`にコピーし、明示したロール名を合わせ、チームの分野に合うチェックリストを用意します。
- **専門性。** `agents/release-reviewer/skills/<skill>/SKILL.md`に所有スキルを追加します。基本エージェントとnamespaceのすべてのバリアントに適用されます。
- **バリアント。** スキルでは仕事ができない場合に限り(上を参照)、完全な独自マニフェスト`agents/release-reviewer/strict.toml`を追加します。`octomind run release-reviewer:strict`で起動します。`octomind run release-reviewer`は引き続き基本エージェントを起動します。

## トラブルシューティング

**初期化が出力先を拒否する。** `--dir ./release-kit-draft`で空の出力先を選ぶか、既存のtapディレクトリを使います。初期化は空でないディレクトリと登録済みのtap IDを拒否します。

**編集後も古いプロンプトが動く。** タグには、ローカルのシンボリックリンクでも別のマニフェストキャッシュがあります。`${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/agents/release-reviewer.*.toml`だけを削除して、新しいセッションを始めてください。`cache_ttl_hours = 0`だけでは、更新がバックグラウンドで行われる間、古いキャッシュの応答が使われることがあります。

**製品の入力が違う、または実行が尋ねてくる。** 起動するシェルで`TEAM_PRODUCT`をexportしてください。ユーザー単位やプロジェクトの`.env`で後から代入されていないか確認してください。これはexportした値を上書きできます。明示的に空の環境変数は空の入力として受け付けられ、確認は出ません。

**GitHubのインストールでエージェントが見つからない。** リポジトリの`octomind-`接頭辞と、正確な`agents/release-reviewer/default.toml`のパスを確認します。他のtapが同じエージェント名を覆うことがあり、マニフェストのキャッシュは以前の解決を保つことがあります。プロンプトをもう一度変える前に、`octomind tap`とタグのキャッシュ済みマニフェストを確認してください。

## 関連項目

- [Tapシステム](../integration/04-tap-system.ja.md)
- [ロール](../usage/06-roles.ja.md)
- [セッション](../usage/05-sessions.ja.md)
- [セッションコマンド](../reference/02-session-commands.ja.md)
- [環境変数](../reference/04-environment-variables.ja.md)
