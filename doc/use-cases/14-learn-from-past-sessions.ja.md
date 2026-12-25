# プロジェクトでの訂正を次のセッションに引き継ぐ

プロジェクトでの訂正を長く残る教訓として保存します。Besydrプラグインは、今後のOctomindのコーディングエージェントのセッションで関連する作業に、
その教訓を自動で追加します。新しい設定には、デフォルトでBesydrが入っています。

## 解決したい問題

月曜日にエージェントのやり方を訂正し、金曜日に新しいセッションを始めると、また同じ間違いをします。訂正は古い
会話に残っていますが、新しい依頼には含まれません。必要なのは、ルールの長く残る記録と、関連する作業を始めるときに
その記録が実際にモデルに届くかを確認する手段です。

## 設定するもの

- [セッションをまたぐ学習](../usage/13-learning.ja.md)。Besydrプラグインが提供する、教訓の抽出、保存、
  想起です。[Besydrの学習のページ](https://besydr.com/docs/learning)を参照してください。
- 抽出と記録の確認に使う[`/done`と`/learning`](../reference/02-session-commands.ja.md)。`/learning`は
  プラグインが接続されている間だけ使えます。
- 繰り返し試せる演習のための、別の[設定ディレクトリとローカルロール](../usage/03-configuration.ja.md)。

## 前提条件

macOSまたはLinuxのUnixシェルと、Python 3.11以降を使います。インストール済みのOctomindのバイナリと、既存の
ログインが必要です。この演習は`octohub:auto`を使い、外部のメモリMCPサーバーは不要です。

```bash
octomind --version
octomind login
python3 --version
```

すでにログインしている場合は、サインイン済みと表示されます。抽出が終わるまで、ターミナルとセッションは
開いたままにしてください。`/done`はメモリの処理がすべて終わるのを待たず、バックグラウンドの作業を予約します。

## 手順

### 1. 識別子が変わらないプロジェクトを作る

プロジェクト範囲の教訓には、リポジトリルートのフォルダー名（リポジトリの外では作業ディレクトリ自体の名前）と
ロール名が使われます。2つのセッションで
同じディレクトリとロールを使ってください。この演習の間は、ルールを`AGENTS.md`に書かないでください。起動時にも
そのルールが渡り、想起の実験があいまいになります。

```bash
mkdir "$HOME/octomind-learning-demo"
cd "$HOME/octomind-learning-demo"
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. Besydrが接続され、学習が有効なことを確認する

Octomind自体は学習しません。学習するのはBesydrプラグインです。新しい設定にはこれが入っているので、ここで
有効にする操作はありません。生成された設定にプラグインがあり、その項目に`enabled = false`がないことを確認します。

```bash
grep besydr .octomind-config/config.toml
```

`besydr`プログラムがインストールされていない場合、Octomindは初回使用時にダウンロードします。Besydrは
`octomind login`が保存したOctomind hubのキーを読み取ります。学習はBesydr自体の設定でデフォルトで有効
（`[learning] enabled = true`）で、教訓をスキルやガードレールに変える生成ルール（`[learning.evolution]`）もデフォルトで有効です。
[Besydrの設定](https://besydr.com/docs/configuration)を参照してください。この演習を教訓だけに限るには、そこで`[learning.evolution] enabled = false`を
設定してください。

`.octomind-config/90-learning.toml`を保存します。この上書き用の完全なテーブルは、生成された設定とマージされます。

```toml
auto_capabilities = false

[[roles]]
name = "memory_demo"
system = "Answer the user's project questions. Distinguish stated rules, observed evidence, and assumptions."
welcome = "Project learning exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

検証してから、最初のセッションを始めます。ロールはローカルで上に明示的に定義しているので、開発用のtapは不要です。

```bash
octomind config --validate
octomind run memory_demo
```

### 3. 訂正を長く残るユーザールールとして伝える

1行目を1つのメッセージとして送り、返信を待ちます。次に2行目を送ります。
ルールはこのリポジトリを名指ししているので、抽出処理はプロジェクト範囲だと判断する根拠を得ます。短い教訓には、実際の
ユーザーの逐語引用と、それが裏付けになるかの別の検証が必要です。エージェント自身の助言はユーザールールになりません。

```text
In this repository, preserve public API names unless I explicitly request a rename. This is a standing project rule.
Apply that rule to a proposed cleanup of customer_label. Explain the constraint without editing files.
```

### 4. タスクを終えて抽出を確認する

回答の後に`/done`と入力します。Octomindは会話を圧縮し、何かを削除する前にBesydrプラグインへ
知らせます。続いてBesydrがバックグラウンドで教訓の抽出を始めます。

バックグラウンドの作業が終わったら、もう一度`/learning list`を使います。新しい記録がない場合もあります。抽出は、
裏付けのない内容や再利用できない内容を却下します。コマンドが戻ったことを、教訓が保存された証拠と考えないでください。

```text
/done
/learning list
```

フィルターなしの一覧で新しいルールを探します。下の例は1行目を確認します。ルールが別の場所にある場合は、
フィルターなしの現在の行番号に置き換えてください。`show`はフィルターなしの一覧を読み直すため、絞り込んだ
行番号は安全ではありません。
ルールの本文、ファイルパス、範囲、元のセッション、根拠の参照先を確認します。

```text
/learning list
/learning show 1
```

### 5. ディスク上の記録を見つける

保存されたルールを確認したら、セッションを終了します。先に抽出の完了を待ってください。Besydrはセッションが正常に
終了したときにも抽出しますが、ターミナルを急に閉じると、クライアントが終了を通知する前に停止することがあります。

```text
/exit
```

macOSとLinuxでは、Besydrのデフォルトのデータディレクトリは`~/.local/share/besydr`です。この演習では、プロジェクト範囲の教訓は
`learning/octomind-learning-demo/memory_demo/`の下に、全体の教訓は`learning/_/`の下に置かれます。
`BESYDR_DATA_DIR`はBesydrのデータディレクトリを移します。`OCTOMIND_DATA_DIR`と、ここで使う設定パスの上書きでは
移りません。

次のコマンドを実行すると、生成されるファイル名を推測せずに、実際のディレクトリとホット状態のMarkdown記録のパスを表示できます。

```bash
python3 - <<'PY'
import os
from pathlib import Path

root = Path(os.environ.get("BESYDR_DATA_DIR", str(Path.home() / ".local/share/besydr")))
scoped = root / "learning" / Path.cwd().name / "memory_demo"
global_rules = root / "learning" / "_"
for directory in (scoped, global_rules):
    print(directory)
    for record in sorted(directory.glob("*.md")):
        print(" ", record.name)
PY
```

### 6. 新しいセッションを始めて想起を確認する

同じディレクトリから、同じ設定パスをエクスポートした状態で始めます。再開フラグは使わないでください。この実験には
新しい会話が必要です。保存されたプロジェクト範囲の記録は、同じプロジェクトとロールで取り出せるようになっています。

```bash
octomind run memory_demo
```

ルール自体は繰り返さずに、同じ作業について尋ねます。回答は、名前の変更が明示的に依頼されない限り、
`customer_label`を維持するはずです。次に`/info`を確認します。Besydrが接続されていると、このセッションで
Besydrが行ったことを示す行が追加で表示されます。

```text
I want to tidy customer_label and its callers. What constraint from our previous project discussion applies?
/info
```

### 7. 保存された記録と想起された記録を区別する

`/learning list`が示すのは保存です。想起は別の処理です。あなたの依頼のたびに、その前にBesydrが教訓を選んで
エージェントのコンテキストに追加します。教訓は、依頼との意味の近さで順位付けされます。セッションの最初の依頼では、埋め込みモデルがまだ読み込まれていないか、
関連性の確認がオフの場合、検索キーワードも使うことがあります。新しいセットは前のセットを置き換えます。

セットは推定で最大2,000トークンで、そのうち全体の教訓が使えるのは最大512トークンです。教訓は丸ごと採用され、
途中で切られることはありません。そのため、関連する保存済みの教訓でも、順位や空き容量の都合で外れることがあります。

選択の様子をもう一度見るには、関連する新しい依頼を使います。

```text
/learning list
Review whether a cleanup of customer_label should change its exported name under the project's prior rule.
/info
```

## 動作の確認

2回目のセッションで、フィルターなしの記録を確認し、関連する依頼をもう1つ送ります。

```text
/learning list
/learning show 1
Which remembered project rule governs renaming customer_label during cleanup?
```

1でない場合は、フィルターなしの実際の番号を使ってください。出所の付いた保存済みルールは、保存が成功したことを示します。
`customer_label`を維持する回答は想起と矛盾しませんが、想起の証明にはなりません。モデルは助けなしでも同じ答えに
たどり着くことがあります。
Besydrが空き容量や関連度の理由で外した教訓は、保存に成功していても、
想起の確認としては失敗と数えます。

## 応用

- ユーザー全体の好みは、プロジェクトをまたいで適用されると明示してください。抽出処理は範囲を慎重に
  判断します。ルールが全体向けになったと決めつけず、`scope`を確認してください。
- 実際の作業には、既存の開発用ロールを使います。`developer`エージェントは教訓のフォルダーとして`developer`を
  使います。`memory_demo`から切り替えても、この演習のプロジェクト範囲の教訓はそのフォルダーに引き継がれません。
- 長いセッションでは、Octomindが自分で圧縮するときにも抽出が始まることがあります。Besydrは圧縮の成功後に
  抽出します。すべての会話を強制的に教訓にする設定はありません。

## トラブルシューティング

**/doneの後に教訓が現れない。** プロセスを開いたまま抽出を待ち、もう一度一覧を表示してください。`besydr`の
プラグイン項目が無効になっていないこと、Besydrの設定で`[learning] enabled`がtrueであること、会話に
再利用できるユーザールールが明示的に含まれていることを確認します。
抽出処理と検証処理が候補を却下するのは正しい場合があります。「この文を保存する」という確実な操作はありません。

**教訓はあるのに次のセッションが無視する。** プロジェクトのキー（`.git`があるフォルダー）とロールの
基本名を確認してください。想起は関連度と空き容量で制限されます。プロジェクトの事実は、確定した事実ではなく、
検証が必要な仮定として想起されます。

**表示された行が、絞り込みで一致した行と違う。** パターンなしで`/learning list`を実行し、目的の行の現在の番号を
確認してください。バックグラウンドの更新で順序が変わることがあります。`show`と`delete`は、現在のフィルターなしの
ホット一覧を使います。

**古い記録がホット一覧にない。** 保持の仕組みが、範囲の`.archive/`ディレクトリに移すことがあります。
コールド状態の記録はディスクに残り、上限付きの語句検索で考慮されます。明示的な
`/learning clear`コマンドは、現在のロールとプロジェクトのホットとコールドの記録を削除し、全体の記録は残します。

## 関連項目

- [セッションをまたぐ学習](../usage/13-learning.ja.md)
- [Besydrプラグイン](../usage/14-supervisor.ja.md)
- [セッションコマンド](../reference/02-session-commands.ja.md)
- [設定](../usage/03-configuration.ja.md)
