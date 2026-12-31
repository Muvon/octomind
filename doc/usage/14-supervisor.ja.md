# スーパーバイザー：完了確認、計画、ループのメモはBesydrが提供します

Octomindには組み込みのスーパーバイザー機能がなくなりました。完了確認、ツール呼び出しの確認、計画、ループのメモ、教訓はBesydrプラグインが提供します。設定バージョン31までは、長いツール出力の要約とともに、これらはOctomindの一部でした。**Besydr**は、Octomindがプラグインとして実行する別のプログラムです。このページでは、Octomindがプラグインを一覧にして起動する方法、Octomind単体で今も行うこと、古い設定の移動先を説明します。

## プラグインとは

プラグインは、Octomindがイベント(セッション開始、各プロンプト、ツール呼び出しの前後、ターンの終了)を送り、その回答をOctomindが適用するプログラムです。プロトコルは[プラグイン](../integration/05-plugins.ja.md)で説明し、`src/plugins/`で実装しています。新しい設定に含まれるプラグインはBesydrだけです。

## Besydrが行うこと

各部分、そのスイッチ、上限は、Besydr自身のドキュメントで説明しています：

- [仕組み](https://besydr.com/docs/mechanics)：完了確認、ツールの許可、大きなツール出力の要約、
  計画マネージャー、ループと停滞のメモ、常設ルール、`/info`の追加の行。
- [学習](https://besydr.com/docs/learning)：セッションをまたぐ教訓と`/learning`コマンド。
  [セッションをまたぐ学習](13-learning.ja.md)も参照。
- [設定](https://besydr.com/docs/configuration)：モデルを含むBesydrのすべての設定。

BesydrはOctomindでは無料で、ライセンスは不要です。

## Octomindがプラグインを一覧にして起動する方法

新しい設定は、ルートキー`plugins`に1つの項目を持ちます。インラインテーブルなので、このキーは`config.toml`の最初の`[table]`見出しより上に置きます：

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

- `type = "stdio"`は、Octomindが`besydr connect`を起動し、標準入出力でやり取りすることを意味します。このコマンドは、すべてのクライアントで共有するBesydrサーバーに接続し、動いていなければ起動します。
- `besydr`プログラムが未インストールの場合、Octomindは初回使用時に、`install_manifest`が指す署名済みリリースからダウンロードします。リリースは`install_key`で署名されている必要があり、そうでなければ何もインストールしません。Octomindがプログラムを自動で更新することはありません。
- プロバイダーのキー：Besydrは`octomind login`が保存したOctomind hubのキーを読むため、ログイン済みのユーザーは何も設定しません。このログインがない場合、2つのモデルには別のプロバイダーとキーが必要です。`octomind configure`を実行してプロバイダーを選び、Besydrについての質問に`y`と答えてください。それまでBesydrはオフで、モデルへのリクエストを送らず、各セッションの開始時に不足しているものを伝えます。

バージョン32より前に書かれた設定は、すでに`besydr`という名前のプラグインがない限り、Octomindがアップグレードするときにこの項目を追加します。

## オフにする

`besydr`の項目に`enabled = false`を追加するか、項目を削除します。するとOctomindは素のエージェントループとして動きます。`supervisor.enabled`のスイッチはもうありません。一覧にないプラグイン、または`enabled = false`のプラグインには何も送られません。

Besydrの一部(要約や学習など)だけをオフにするには、OctomindではなくBesydr自身の設定ファイルを変更します。

## プラグインなしでOctomindが行うこと

プラグインの有無にかかわらず、Octomindは次を実行します：

- エージェントループ、ツールとMCPサーバー、セッションと費用の計算
- `/done`を含む、長い会話の圧縮
- `.agents/guardrails.toml`のルール([ガードレール](18-guardrails.ja.md)を参照)
- 計画(`/plan`)の保存と表示。エージェントには計画を変更するツールはなく、プラグインが作成して進めます
- ステータス行：エージェントは各応答の末尾に状態を伝える非表示の行を付け、Octomindが読み取って表示前に取り除きます
- 暴走するツールループの強制停止：直近の新しい結果以降に見た呼び出しと結果の繰り返しが`max_identical_rounds`回(既定`10`)続くと、繰り返した呼び出しを示す通知でターンを終了します。`0`で停止をオフにします。`config.toml`のルートキーで、`-c max_identical_rounds=0`で1回の実行に設定できます
- 依頼がどのスキルと機能を有効にするか、委任タスクをどのエージェントに渡すか、圧縮でどのツール結果を要約するかの独自ルール

Octomindは、スキルの有効化、機能の有効化、圧縮についてプラグインに判断を求められます。回答がなければルール自身の結果が有効です。エージェントの自動選択では、プラグインの判断は求めません。[プラグイン：judge](../integration/05-plugins.ja.md#judge)を参照してください。

プラグインがなければ、完了確認、ツールの許可の確認、セッションをまたぐ学習、ツール出力の要約、計画マネージャーはありません。

## プラグインが動かない場合

プラグインがイベントに応答しない場合、Octomindはその回答なしで続行し、通知を待機列に入れます。処理中のプラグインは停止とは見なしません。回答の作成中はプラグインがOctomindにそう伝え、Octomindは最長1時間待ちます。応答のないイベントが3回続くと、プラグインは30秒間一時停止し、次のイベントで再試行します。失敗した試行のたびに停止時間は2倍になり、最長10分です。応答が1回返れば停止は解除され、`plugin 'besydr' answers again`と通知します。閉じられた接続は、次のイベントの前に開き直します。まったく起動できないプラグインはそのセッションではオフになり、次のセッションで再試行します。

Octomindはこの通知を標準エラーに出力します。ただし標準エラーがターミナルで、出力形式が`jsonl`でない場合に限ります。一時停止中や起動できないプラグインは、通知が表示されない場所でも報告します。`octomind run`は、`--format jsonl`や標準エラーをファイルに送る場合も、通知をエラーとして標準エラーに出力し、ACPとWebSocketのサーバーは同じ行をログファイルに書きます。セッションは、プラグインが再び応答するまでプラグインなしで続きます。

## 古い設定の移動先

設定のバージョン32で、`[supervisor]`(すべてのサブテーブルを含む)と`[decision]`のテーブルは`config.toml`から削除されました。その設定は現在、[Besydrの設定ページ](https://besydr.com/docs/configuration)で説明するBesydrの設定ファイルにあります。

Octomindは設定をアップグレードするとき、削除したテーブルを変更せずに、`config.toml`のあるフォルダーの`besydr-carry/supervisor.toml`に保存します。Besydrは初回実行時にそのファイルを一度だけ読み、対応する設定を自身の設定ファイルに引き継ぎます。同じアップグレードで、さらに2つの値が移動します：

- `supervisor.max_identical_rounds`はルートキー`max_identical_rounds`になります。
- `supervisor.enabled = false`は`besydr`プラグイン項目の`enabled = false`になります。

`-c supervisor.gate.enabled=false`のようなコマンドラインの上書きは、もうOctomindの設定を指しません。`[decision]`モデルと`octomind evaluate`コマンドもなくなりました。Octomind独自の評価モデルはなく、判断にはBesydrが答えます。

Octomindが以前に学習した教訓は、Besydrが初回実行時に取り込みます。

## 関連項目

- [セッションをまたぐ学習](13-learning.ja.md)
- [ガードレール](18-guardrails.ja.md)
- [トークン効率](16-token-efficiency.ja.md)
- [設定リファレンス](../reference/03-config-reference.ja.md)
