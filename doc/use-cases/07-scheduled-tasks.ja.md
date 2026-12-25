# AIエージェントのスケジュールタスクと時間指定メッセージ

組み込みの`schedule`ツールか`/schedule`コマンドで、実行中のセッションのリマインダー、定期的な確認、追跡作業を行います。このガイドは、対話でのスケジュール、デーモンの運用、保存したスケジュールの再開を扱います。

## はじめに

対話セッションを開始し、リマインダーを直接追加します：

```bash
octomind run --name project-monitor
```

```text
/schedule add when="in 5m" message="Remind me to check the build" description="Build reminder"
/schedule
```

対話CLIのセッションでは、ロールが`tap create`で作られたものか、グローバルの`mcp.allowed_tools`が除外している場合を除き、`orchestration`サーバーの`schedule`と`monitor`ツールが使えます。非対話、ACP、WebSocketのセッションで使えるのは、ロールが付与したものだけです。既定の`assistant` tapエージェントにはorchestrationが含まれます。`/schedule`はAIにツールを呼ばせずに、直接スケジューラーに渡します。

AIのツールでは、`command="add"`に`message`が必須です。`when`と`every`を両方省くと、次のアイドル時の1回実行が既定です。`"10m"`のような時間の`every`には、最初の発火を指定する`when`も必要です。

## 追跡作業を予約する

以下の記録はプロンプトとAIツールの引数を示すもので、そのままのシェルコマンドではありません。予約したメッセージはセッションのinbox(保留中のメッセージの待ち行列)に入り、応答ループが扱えるときに処理します。実行中のモデル応答は中断しません。スケジュール由来のメタデータを保持し、人の現在のタスクを置き換えません。

### 基本：次のアイドル時に発火(既定)

最も単純なスケジュールは時刻を持たず、セッションがアイドル(実行中のtapや切り離したシェルジョブがない状態)になり次第発火します：

```text
> When you're done with the current work, summarize everything we did today

AI calls: schedule(command="add",
          message="Summarize all changes made in this session today",
          description="Daily summary")

# 'when'/'every' omitted -> defaults to when="idle"
# Fires once the session becomes idle, then is removed
```

### 基本：時間指定のリマインダー

```text
> Schedule a reminder in 30 minutes to check the CI build

AI calls: schedule(command="add", when="in 30m",
          message="Check the CI build status and report any failures",
          description="CI build check")

# 30 minutes later, the message fires automatically
# AI processes it: reads CI status, reports results
```

### 時刻の指定

```text
> At 3pm, summarize everything we've done today

AI calls: schedule(command="add", when="3:00pm",
          message="Summarize all changes made in this session today",
          description="Daily summary")
```

今日の時刻がすでに過ぎていれば、明日に発火します。

### 絶対日時

```text
> On March 30th at 10am, remind me to deploy the release

AI calls: schedule(command="add", when="2030-03-30 10:00",
          message="Time to deploy the release. Run the deployment checklist.",
          description="Release deployment")
```

### アイドル時の繰り返し

最初だけでなく**毎回**のアイドルで発火するには`every="idle"`を使います：

```text
AI calls: schedule(command="add", every="idle",
          message="Remind me to commit; remove this schedule once I have committed.",
          description="Commit nudge")
# Re-fires each time the session returns to idle, until removed
```

アイドルのスケジュールは時刻指定と併用できません。時間ベースの`when`(例：`"in 5m"`)と`every="idle"`、または時間ベースの`every`と`when="idle"`の組み合わせはエラーになります。両方の項目にidleを使うか、不要な方を省いてください。

### 定期的な確認

発火のたびにモデルに新しい1回実行を作らせる代わりに、ネイティブの繰り返しには`every`を使います：

```json
{
  "command": "add",
  "when": "in 10m",
  "every": "10m",
  "message": "Check the CI build status. Report failures. If the build is finished, list schedules and remove the entry described as CI watch.",
  "description": "CI watch"
}
```

ロールにはCIサービスを調べられるツールが必要です。スケジュールが提供するのは追跡のメッセージで、そのツールではありません。繰り返しは固定のIDを持ち、削除するか1回実行に変えるまで続きます。処理が遅れた場合、次の発火は逃した分をまとめて実行せず、飛ばします。繰り返しのタスクには必ず停止条件を含めてください。

実行中のプロセスの出力には、タイマーではなく`monitor`ツールを使います。[イベント駆動エージェント](02-event-driven-agent.ja.md)を参照してください。切り離したシェルジョブは、すでにinboxで完了を通知します。

## スケジュールを管理する

`list`が返すIDを使います。この記録のIDは例なので、自分のものに置き換えてください。

```text
> What's scheduled?

AI calls: schedule(command="list")
# Shows all pending entries with IDs, trigger times, and countdown

> Cancel the deployment reminder

AI calls: schedule(command="remove", id="abc12345")

> Push the build check back to 20 minutes

AI calls: schedule(command="edit", id="def67890", when="in 20m")

> Stop the daily standup reminder from repeating, but keep its next firing

AI calls: schedule(command="edit", id="ghi13579", every="none")
# every="none" (or every="off") clears the interval, turning a recurring entry into a one-shot
```

### 直接操作：`/schedule`スラッシュコマンド

同じ操作はセッションコマンドでもできるため、AIを介さずにスケジュールの一覧、追加、編集、削除ができます：

```text
/schedule
/schedule add message="summarize what we just did"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup" every="24h" description="daily"
/schedule add every="idle" message="Remind me to commit; remove this schedule once I have committed."
/schedule edit abc12345 when="in 1h"
/schedule edit abc12345 every="none"
/schedule remove abc12345
```

複数語の値は引用符で囲みます(`when="in 1h 30m"`、`message='hello world'`)。詳しくは[セッションコマンド](../reference/02-session-commands.ja.md)を参照してください。

## デーモンを動かし続ける

長時間の自動化にはデーモンモードと組み合わせます。クイックスタートに従っている場合は、同じ名前を使う前に対話セッションを終了してください：

```text
/exit
```

```bash
# Keep this process running; send follow-up messages from another terminal.
printf '%s\n' 'Wait for my monitoring instructions.' | \
  octomind run assistant --name project-monitor --daemon --format jsonl
```

次に`octomind send`で、セッションのソケットに設定のメッセージを送ります：

```bash
octomind send --name project-monitor \
  'Schedule a reminder in 30 minutes, repeating every 30 minutes, to review project progress. Stop when I ask.'
```

AIは`when="in 30m"`と`every="30m"`の項目を追加できます。`--daemon`のセッションはスケジュールの待機列に関係なく動き続けるため、項目は無期限に発火します。`octomind send`が実行中のセッションに届く仕組みは[デーモンとフック](../integration/03-daemon-and-hooks.ja.md)を参照してください。

## 保存とよくある質問

**Octomindを閉じた後もスケジュールは実行されますか。** いいえ。スケジュールの変更と発火は、セッションの圧縮された`.jsonl.zst`ログに、可能な範囲で`SCHEDULE_SNAPSHOT`を書きます。再開すると読める最新のスナップショットを復元しますが、プロセスが停止している間は何も実行されません。名前で再開します：

```bash
octomind run --resume project-monitor
```

**パイプした実行が終了しないのはなぜですか。** `--daemon`がない非対話の実行は、スケジュール、モニター、tap実行、切り離したシェルジョブが残る間は待ちます。そのため繰り返しのスケジュールは実行を無期限に生かします。対話セッションとデーモンは、スケジュールの待機列と関係なく動き続けます。不要な繰り返しは`/schedule`か`schedule(command="list")`のIDで削除してください。

**`every="10m"`が拒否されるのはなぜですか。** 最初の発火のために`when="in 10m"`を追加してください。時刻指定と`every="idle"`、または`when="idle"`と時間間隔は併用しないでください。1日は`24h`を使います。`1d`、`1w`、`10min`は無効です。

**アイドルの繰り返しがプロンプトを出し続けるのはなぜですか。** 自身の応答が落ち着くと再び発火します。タイマーではなく自律的なループです。削除するか、`edit ... every="none"`で次のアイドル発火だけを残してください。

**時間指定の項目をアイドルの項目に変えられますか。** はい、`edit`は`when="idle"`を受け付けます。項目がタイマーで繰り返す場合は、`every="idle"`か`every="none"`も渡してください：

```text
/schedule edit abc12345 when="idle"
/schedule edit def67890 when="idle" every="idle"
```

**どのタイムゾーンを使いますか。** 実行中のプロセスのローカルタイムゾーンです。過去の時刻は翌日になり、過去の絶対日時はすぐに実行対象になります。一意に解決できないローカル時刻は拒否します。

ACPとWebSocketにも、時間指定とアイドルの項目を配信するスケジュール・inboxのモニターがあります。セッションの接続とプロセスを生かしてください。スケジュールは外部のcronサービスではありません。

## 時刻の形式

| 形式 | 例 | 説明 |
|--------|---------|-------------|
| アイドル | `idle` | 次にセッションがアイドル(実行中のtapやシェルジョブがない)になったときに発火 |
| 即時 | `now` | 次のスケジューラーの刻みで発火 |
| 相対 | `in 5m` | 今から数分後 |
| 相対 | `in 2h` | 今から数時間後 |
| 相対 | `in 1h30m` | 時間と分の組み合わせ |
| 相対 | `in 90s` | 今から数秒後 |
| 相対 | `in 2h 30m 10s` | すべての組み合わせ(空白は任意) |
| 今日の時刻 | `9am` | 時だけの12時間表記(分と秒は0が既定) |
| 今日の時刻 | `15:30` | 24時間表記(過ぎていれば明日) |
| 今日の時刻 | `3:30pm` | 12時間表記(過ぎていれば明日) |
| 絶対 | `2030-03-30 15:30` | 正確な日付と時刻 |

相対の期間は**h**(時間)、**m**(分)、**s**(秒)だけを任意の組み合わせで受け付けます(`90s`、`10m`、`1h30m`、`2h 30m 10s`)。日や週の単位はなく、`1d`は無効です。

繰り返し項目の`every`も同じ`h`/`m`/`s`の期間の文法を使います(例：`every="10m"`、`every="1h30m"`)。最初は`when`に発火し、その後その間隔で繰り返します。`every="idle"`はアイドルのたびに繰り返します。

実装：[スケジュールのコマンドと配信](../../src/mcp/orchestration/schedule/core.rs)、[時刻の解析と繰り返し](../../src/mcp/orchestration/schedule/storage.rs)、[スラッシュコマンドの解析](../../src/session/chat/session/commands/schedule.rs)。

## 関連項目

- [セッションコマンド](../reference/02-session-commands.ja.md)
- [デーモンとフック](../integration/03-daemon-and-hooks.ja.md)
- [イベント駆動エージェント](02-event-driven-agent.ja.md)
- [長時間の開発](08-long-running-development.ja.md)
