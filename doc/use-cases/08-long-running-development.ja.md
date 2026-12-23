# 長時間の開発：名前付きのAIエージェントセッションを再開する

名前付きセッションと再開を使い、作業を保存しコンテキストの増加を抑えながら、複数回にわたって開発を続けます。再開したセッションが何を復元できるかも説明します。

## タスクを開始して再開する

名前付きセッションは、復元できる会話の状態をディスクに保存します。同じセッションを再開するとタスクを続けられます。独立した会話が必要なら別のセッションを始めてください。

### 1日目：タスクを始める

```bash
octomind run --name auth-refactor
```

プロジェクトで、タスクと制約を明示して伝えます：

```text
Refactor the authentication module to support OAuth2. First inspect the current implementation,
identify the affected files, and propose a design. Wait for my approval before editing.
```

セッションコマンドで作業を終えます：

```text
/exit
```

メッセージと状態の更新は作業中にログに記録され、正常終了時にはセッションのメタデータも保存されます。バックグラウンドの作業や教訓の抽出を終わらせるのに、ターミナルを急に閉じることに頼らないでください。

### 2日目：保存されたコンテキストを再開する

```bash
octomind run --resume auth-refactor
```

```text
Summarize the retained design decisions, inspect the current files for changes since our last sitting,
and continue with the implementation phase.
```

実行中の会話は、圧縮の地点と保持した知識を含めてログから復元します。圧縮された履歴は要約として戻り、元のすべてのメッセージがモデルのコンテキストに戻るわけではありません。タグを明示せずに再開すると保存されたロールを復元し、タグを指定するとそのロールを意図的に選びます。

### 3日目：すぐに再開する

正確なセッション名を覚えていない場合は`--resume-recent`を使います：

```bash
octomind run --resume-recent
```

これは、現在のディレクトリのベース名を`-myproject-`のような**ハイフンで区切られた部分**として名前に含むセッションのうち、最後に変更されたものを選びます。`auth-refactor`のような独自の名前は一致しないことがあるので、`--resume auth-refactor`を使ってください。ベース名が同じディレクトリは、同じ保存済みセッションに一致することがあります。

保存済みセッションを対話で選ぶには、引数なしの`--resume`を使います(ターミナルが必要)：

```bash
octomind run --resume
```

または、すべてのセッションを一覧表示します：

```bash
octomind run
```

```text
/list
# Lists saved sessions with metadata including name, date, model, tokens, and cost.
# Paginated 15 per page — use "/list 2" for the next page.
```

## コンテキスト管理を設定する

自動圧縮は既定のテンプレートで有効です。次はテンプレートからコピーした同梱の上限です。ルートレベルの項目は設定ファイルのどのテーブル見出しよりも前に置いてください：

```toml
max_session_tokens_threshold = 300000

[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
```

| 項目 | 既定 | 意味 |
|---|---|---|
| `max_session_tokens_threshold` | `300000` | コンテキストの上限。モデルのコンテキストウィンドウから出力の予約を引いた値でさらに制限。`0`はモデルの上限だけを使用 |
| `compression.threshold` | `120000` | 絶対トークン数の基本の自動発火点。`0`は自動の対象を無効化 |
| `compression.knowledge_retention` | `25` | 保持する重要な知識の件数。`0`はこの項目の切り詰めを無効化 |
| `compression.analysis_findings_max_tokens` | `6000` | 保持する分析結果のトークン予算。`0`は保持を無効化 |

基本の発火点は、長い自律ターンの間は等比的に大きくなり、本当に新しいユーザーのターンでリセットされます。圧縮の深さとタイミングは、測定した増加量と見込みの節約も考慮します。通常の圧縮はエージェントの作業中にバックグラウンドで実行でき、要約は後のラウンドの境界で適用します。コンテキストの上限に近いと圧縮は強制され、完了を待ちます。それでも残りが使える上限を超える場合は、大きすぎるプロンプトを送らずにリクエストが失敗します。

自動圧縮は、進行中のやり取りと有効なスキルの指示を保ちます。`/done`は同じ圧縮の仕組みを明示的なタスクの区切りとして使い、タスク全体を折りたたむことができ、注入したスキルは保持しません。どちらも、すべての詳細が要約に残ることは保証しません。圧縮のモデルは`[compression.model]`で別に設定します。仕組みは[コンテキスト圧縮](../usage/08-compression.ja.md)を参照してください。

## 長いセッションを扱う

使用量と、現在コンテキストにあるメッセージを確認します：

```text
/info
/context
/context large
```

`/context large`は、テキストが1000バイトを超えるメッセージを絞り込みます。調べるのは有効なコンテキストで、過去のログ全体ではありません。

### タスクを終えるか次の段階を始める

```text
/done
```

`/done`は自動の閾値や費用の制限を待たずに圧縮を強制します。CLIセッションでは次の依頼を続けて書くと、まず圧縮してから、その文章を新しいユーザーメッセージとして処理します：

```text
/done focus on the API layer and the migration plan
```

続けた文章は圧縮の要約の方向を決めません。引数なしの`/done`は圧縮後に戻り、セッションは終了しません。ACPのプロンプト経路も後ろの指示に対応します。WebSocketのコマンドメッセージとACPのコマンド拡張の呼び出しは汎用のハンドラーを使うので、次のプロンプトは別に送ってください。

設定された`reduce`コマンドは、自動圧縮とは独立した別のACP変換です：

```text
/run reduce
```

既定のテンプレートのように、`[[commands]]`の設定に`reduce`の項目がある場合にだけ使ってください。

### 関連するタスクは別々のセッションに保つ

関連するタスクを別々のセッションで並行して進めます：

```bash
# Main feature work
octomind run --name auth-refactor

# Bug found during refactoring
octomind run --name auth-bugfix-csrf

# Tests for the new feature
octomind run --name auth-tests
```

`/list`は保存済みセッションを確認するもので、会話は切り替えません。現在のセッションを終了して別のものを再開します：

```text
/exit
```

```bash
octomind run --resume auth-bugfix-csrf
```

対話セッション内で最初から始めるには、`/new`が任意の**表示タイトル**を受け付けて新しいセッションIDを生成します。タイトルは再開に使えるセッション名ではありません：

```text
/new Investigate the CSRF bug
```

各セッションは独立した会話の状態を持ちます。Gitブランチは作らず、作業ツリーのファイルも分離しません。

### エージェントと組み合わせる

大きなタスクでは、メインのセッションをタスクの記録として保ちながら、焦点を絞った調査を委任します。既定のテンプレートの`context_gatherer`エージェントが設定されていれば、次のように頼みます：

```text
Use context_gatherer to inspect the authentication tests. Report what their assertions cover and identify
missing cases before we change the implementation.
```

エージェントの準備、ツールの引数、実行の動作は[複数エージェントへの委任](05-multi-agent-delegation.ja.md)を参照してください。

### 別々のセッションをまたいで知識を引き継ぐ

圧縮は1つのセッションを要約します。新しい設定に既定で含まれるBesydrプラグインは、根拠のある選んだ教訓を、プロジェクトとロールの記録やグローバルのユーザールールを含めて、後のセッションで取り出せるように保存します。Octomind自体はこれを行いません。プラグインがなければ学習はなく、設定は`config.toml`ではなくBesydrの設定にあります。

`/done`は折りたたむ前に会話をプラグインに知らせるため、教訓の抽出は元のメッセージから始められます。Besydrはセッションが正常に終了するときも抽出します。ターミナルを急に閉じると、終了を報告する前にクライアントが終わることがあり、そのセッションからは何も抽出されません。

想起は、現在の依頼のコンテキストに範囲を限った教訓を追加します。別のセッションの全履歴を新しいセッションにコピーすることはなく、すべての教訓が想起される保証もありません。プラグインが接続されていれば、抽出後に保存された教訓を確認します：

```text
/learning
/learning show 1
```

`/learning`が返す番号を使ってください。教訓がどう作られ、想起され、引退するかは[セッションをまたぐ学習](../usage/13-learning.ja.md)と[Besydrの学習ページ](https://besydr.com/docs/learning)を参照してください。

## 再開と圧縮のトラブルシューティング

**`/done`が圧縮するものがないと言うのはなぜですか。** 対象範囲にはuser/assistantのメッセージが少なくとも3つ必要です(通常の圧縮は5つ)。これは範囲の最小の大きさで、末尾に残すメッセージ数ではありません。短い会話や、タスクを折りたたんだ後の2回目の`/done`には、対象の範囲がないことがあります。

**セッションが見つからないのはなぜですか。** `--resume NAME`には、読める既存のセッションが必要です。`/list`かピッカーの正確なID、同じ`OCTOMIND_DATA_DIR`、独自の名前には明示的な`--resume`を使ってください。データを分離している場合：

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --name auth-refactor
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --resume auth-refactor
```

**昨日のツールやジョブがないのはなぜですか。** 再開は会話の状態を復元するもので、稼働中の子プロセスは復元しません。必要な接続をつなぎ直し、停止時に動いていた作業を確認し直してください。次回も選ばれるようにしたい動的MCPの設定は、終了前に永続化してください。[動的MCPサーバー](06-dynamic-mcp-servers.ja.md)を参照してください。

**AIがファイルをもう一度調べる必要があるのはなぜですか。** 保存された会話の状態と圧縮の要約は、古いチェックアウトを説明している可能性があります。特にセッションの外で変更した後は、続ける前に現在のファイルを調べるよう頼んでください。

## 永続化のリファレンス

セッションは、Octomindの`sessions`ディレクトリにある追記専用の`.jsonl.zst`ファイル(zstd圧縮のJSON行)です：

| プラットフォームや上書き | ディレクトリ |
|---|---|
| macOS/Linuxの既定 | `~/.local/share/octomind/sessions/` |
| Windowsの既定 | `%LOCALAPPDATA%/octomind/sessions/` |
| `OCTOMIND_DATA_DIR`を設定 | `$OCTOMIND_DATA_DIR/sessions/` |

再開時は、メッセージの記録と、`SUMMARY`、`COMPRESSION_POINT`、`RESTORATION_POINT`、`KNOWLEDGE_ENTRY`、`COMMAND`などの印を再生します。planとscheduleのスナップショットはそれぞれの状態を復元します。

| 保存される状態 | 再開時の動作 |
|---|---|
| メッセージ、ツール呼び出し、結果 | 圧縮と復元の印の後の有効な表示を復元 |
| トークンと費用の会計 | 保存した累計のメタデータと新しい使用記録を復元 |
| 圧縮の知識 | 保持した知識の項目を再生。圧縮範囲は要約に置き換え |
| スケジュール | 読める最新の`SCHEDULE_SNAPSHOT`を復元 |
| モデルとロール | 保存された状態を復元。起動時の明示的な上書きが優先 |
| 画像と動画の添付 | メッセージの記録とともに保存。有効なコンテキストに残るかはメッセージの保持による |

実行中のジョブと動的サーバーの登録は実行時の状態です。会話を保存しても、バックグラウンドのプロセスは再起動せず、中断したワークフローの実行も再開しません。

実装：[セッションの再生](../../src/session/persistence.rs)、[圧縮](../../src/session/chat/conversation_compression/mod.rs)、[圧縮の範囲](../../src/session/chat/conversation_compression/range.rs)、[既定の設定](../../config-templates/default.toml)。

## 関連項目

- [セッション](../usage/05-sessions.ja.md)
- [コンテキスト圧縮](../usage/08-compression.ja.md)
- [適応的な学習](../usage/13-learning.ja.md)
- [動的MCPサーバー](06-dynamic-mcp-servers.ja.md)
- [複数エージェントへの委任](05-multi-agent-delegation.ja.md)
