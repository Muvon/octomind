# セッションをまたぐ学習：セッションをまたぐエージェントの記憶

セッションをまたぐ学習は、エージェントに伝えた指摘やルールを教訓として保存し、後の依頼に合うものをコンテキストに追加します。Octomind自体はこれを行わなくなりました。Besydrプラグインが提供します。このページでは、入手方法、オフにする方法、設定の移動先を説明します。

## 提供元

Besydrは、Octomindがプラグインとして実行する別のプログラムです。新しい設定ではルートキー`plugins`に含まれ、未インストールならOctomindが初回使用時にプログラムをダウンロードします。プラグインの一覧と起動、失敗した場合の動作は[Besydrプラグイン](14-supervisor.ja.md)を参照してください。

学習はBesydrでは既定でオンです。何を保存し、教訓をどう抽出、想起、廃止し、どう確認するかは、Besydr自身のページで説明しています：

- [学習](https://besydr.com/docs/learning)：教訓の種類、範囲、保存、想起、保持、生成されるルール。
- [設定](https://besydr.com/docs/configuration)：`[learning]`と`[learning.evolution]`の設定。

## コマンド

Besydrが接続されていると、プラグインはセッションに`/learning`を登録します。サブコマンドは`list`、`show`、`delete`、`clear`、`evolution`で、上のBesydrのページに一覧があります。プラグインがないとOctomindに`/learning`コマンドはなく、非表示の`octomind distill`コマンドはなくなりました。

抽出は今もセッションに従います。`/done`はOctomindに会話の圧縮を依頼し、Octomindは何かを削除する前にプラグインに知らせます。

## オフにする

学習だけをオフにするには、Besydrの設定ファイルで`[learning] enabled = false`を設定します。Besydr全体をオフにするには、`config.toml`の`plugins`の項目に`enabled = false`を設定するか、項目を削除します。プラグインがなければ、Octomind自体はセッションをまたいで何も保存しません。

## 設定の移動先

設定バージョン32から、`[supervisor.learning]`テーブルは`config.toml`からなくなりました。Octomindは設定をアップグレードするとき、削除したテーブルを変更せずに、`config.toml`のあるフォルダーの`besydr-carry/supervisor.toml`に保存します。Besydrは初回実行時にそのファイルを一度だけ読み、対応する設定を自身の設定ファイルに引き継ぎます。

Octomindが以前に学習した教訓は、Besydrが初回実行時に取り込みます。その後、教訓はBesydrのデータディレクトリに保存されます。

## 関連項目

- [Besydrプラグイン](14-supervisor.ja.md)
- [スキル](15-skills.ja.md)
- [ガードレール](18-guardrails.ja.md)
- [セッションコマンド](../reference/02-session-commands.ja.md)
- [設定リファレンス](../reference/03-config-reference.ja.md)
