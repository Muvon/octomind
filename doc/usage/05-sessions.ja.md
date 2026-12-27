# セッション：エージェントの会話を再開して保存する

ターミナルからOctomindのAIエージェントの会話を開始、再開、確認し、別々の実行をまたいで保存します。このガイドは、パイプ実行、バックグラウンド動作、保存される設定、ACPとWebSocketのクライアントの入口も扱います。

## セッションを開始する

```bash
# Default agent (assistant)
octomind run

# A tap agent from the registry
octomind run developer

# Read-only session: only tools marked read-only run
octomind run developer --readonly

# Named session
octomind run --name feature-auth

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6
```

引数なしの`octomind run`は、設定された`default`(`assistant`)を使います。名前は設定のロールを指し、なければその名前のtapエージェントを指します。`developer`は`developer`エージェントを起動します。tapエージェントと同名の設定ロールは優先されます。タグは、namespaceの基本エージェントの`<namespace>`(`developer`)か、非公開tapのバリアントの`<namespace>:<variant>`(`acme:reviewer`)です。`<namespace>:default`は基本エージェントです。

## 読み取り専用セッション

`octomind run <name> --readonly`(と`octomind acp <name> --readonly`)は、MCPの`readOnlyHint`注釈がtrueのツールだけが提供され実行できるセッションを開始します。hintのないツールは変更可能と扱い、シェル実行は`readOnlyHint: false`を宣言するため、セッションにシェルはありません。委任はできず、`/run`と`/workflow`は拒否されます。自分で設定したスクリプト(ガードレールのフック、検証器、pipe、スキルの`validate`スクリプト、プラグイン)は実行されます。このモードはモデルが呼べるツールを制限するもので、それらのスクリプトは制限しません。コードモードでは、読み取り専用のツールだけがカタログに入ります。

モードはセッションの寿命の間固定され、フラグの有無に関係なく再開時に復元されます。書き込み可能なセッションを`--readonly`で再開すると、それ以降は読み取り専用になります。

## セッションを再開する

```bash
# Resume by name
octomind run --resume feature-auth

# Resume most recent
octomind run --resume-recent

# Pick a recent session interactively
octomind run --resume
```

選択画面でEnterを押すと、選択したセッションを再開します。Escを押すと、セッションを開始せずに正常終了します。セッションログは作成されず、モデルへのリクエストも送信されません。保存済みのセッションがなければ、`--resume`は選択画面を開かずに新しいセッションを開始します。

`--name feature-auth`は、そのセッションがすでにあれば再開します。タグを明示しないと再開したセッションは保存されたロールを保ち、明示すると別のロールを選びます。`--resume-recent`は現在の作業ディレクトリのセッションを検索します。引数なしの`--resume`は対話ターミナルが必要で、スクリプトはセッション名を指定する必要があります。

保存されたセッションを1ページ15件で一覧表示します：

```text
/list
/list 2
```

会話の途中で新しいセッションを始めます：

```text
/new
/new Auth Refactor
```

`/new Auth Refactor`は新しいセッションに表示タイトルを付けます。`--resume`や`send`で使う名前を変えずに現在のセッションのタイトルを変えるには`/rename`を使います。引数なしはタイトルを消します：

```text
/rename Auth Refactor
/rename
```

## 出力形式

| モード | 動作 |
|------|----------|
| 対話(`--format`なし、TTY) | 色、markdown、アニメーションのあるターミナルセッション |
| `--format plain` | stdinからプロンプトを読んで非対話で実行。パイプしたstdinは非対話の描画を選ぶ |
| `--format jsonl` | 非対話で実行し、TTYに関係なく常に構造化JSON Linesを出力。自動化に適する。 |

位置引数として渡すのではなく、空でないプロンプトをパイプします：

```bash
printf '%s\n' 'Explain the authentication module.' | octomind run developer --format plain
printf '%s\n' 'List the project entry points.' | octomind run --format jsonl > session-events.jsonl
```

パイプしたstdinは`--format`なしでも非対話の動作を選びます。JSONLはイベントのストリームで、単一のJSONの結果ではありません。plainモードのターミナル判定はstdinを使い、色を無条件に除くフラグではありません。

スキーマ制約つきの最終応答は、[構造化出力](11-structured-output.ja.md)の`--schema`の例を参照してください。

## デーモンモード

他のプロセスがメッセージを注入できるよう、セッションをバックグラウンドで生かします：

```bash
printf '%s\n' 'Wait for further instructions.' | \
  octomind run --name ci-watcher --daemon --format jsonl > ci-watcher.jsonl 2> ci-watcher.err &
```

`octomind send`でメッセージを送ります：

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Summarize your progress."
```

シェルの`&`はこのプロセスをバックグラウンドにし、`--daemon`はターンの後も待ち受けを続けます。送る前に起動の完了を待ってください。`send`の成功はメッセージの配信を示すもので、モデルの作業の完了ではありません。TTYでないstdinはデーモンモードでもプロンプトが必要で、`/dev/null`は空入力のエラーになります。

ターミナルのstdinでは、`--daemon --format jsonl`は初期プロンプトなしで開始できます。ターミナルで`--format`なしの`--daemon`は対話入力の経路に入ります。無人で使う場合は、上の明示的なパイプの例を使ってください。

webhookの連携は[デーモンとフック](../integration/03-daemon-and-hooks.ja.md)を参照してください。

## セッションコマンド

Octomindは知っているスラッシュコマンドを実行します。`/done`、`/run`、`/prompt`などはモデルを呼び出すことがあります。CLIでは、未知のコマンドは通常の入力としてモデルに送られます。各コマンドの引数は[セッションコマンドのリファレンス](../reference/02-session-commands.ja.md)を参照してください。

| 種類 | コマンドと具体例 |
|---------|--------------------------------|
| ライフサイクル | `/help`、`/exit`、`/quit`、`/clear`、`/list 2`、`/new Auth Refactor`、`/rename Auth Refactor` |
| 監視 | `/status`、`/info`、`/report`、`/loglevel debug` |
| モデルと動作 | `/model octohub:auto`、`/role assistant`、`/effort high`、`/prompt` |
| コンテキストと圧縮 | `/done`、`/context tool`、`/context large` |
| 返信 | `/reply`、`/reply 2`、`/reply parser fix`、プロンプト行の先頭の`>` |
| メディアとクリップボード | `/image screenshot.png`、`/video demo.mp4`、`/copy all` |
| ツールと計画 | `/mcp`、`/run`、`/plan`、`/skill`、`/schedule` |
| アカウント、学習、表示 | `/usage`、`/login`、`/share`、`/analyze`。Besydrプラグインがあれば`/learning list`も |

`/?`は`/help`の別名です。

`/status`は動きの一覧です。既定の表示は簡潔で、エージェント、MCPのバックグラウンドジョブ、コマンドモニターの動作中のものだけです。分類ごとの全表示には`/status agents`、`/status monitors`、`/status jobs`を使います。状態の範囲は現在のプロセスとセッションです。

たとえば、使えるツール、現在の計画、バックグラウンドの動きを確認します：

```text
/mcp
/plan
/status agents
/status monitors
/status jobs
```

引数なしの`/run`、`/prompt`、`/skill`、`/schedule`は使える項目を一覧します。`/plan`は計画を表示します。計画を変更できるのはプラグインだけです。`/share`はログをアップロードして、リンクから閲覧できるようにします。`/analyze`はlocalhostからブラウザのビューアーにログを配信するため、何もアップロードされません。

`/workflow`はtapのワークフローを一覧し、`/workflow <name> <input>`は1つを実行します。入力をstdinにして`octomind workflow <name> --format jsonl`を呼び、最後のステップの出力を返します。ファイル形式とCLIの例は[ワークフロー](09-workflows.ja.md)を参照してください。

## 返答の一部に答える

`/reply`で以前のアシスタントの返答に1点ずつ答えます。その返答をmarkdownの引用にして次のプロンプトを始めるので、不要な行を消し、下に回答を入力します：

```text
/reply
```

たとえば整理した後のプロンプトは次のようになります：

```text
> Fixed the parser and added a regression test.
> Should I also update the CLI docs?

Yes, update the docs too.
```

`/reply 2`は直近の1つ前の返答を引用し、`/reply parser fix`はその語を含む最新の返答を引用します。`/reply `の後でTabを押すとメニューから選べます。各行は返答を送った時刻、長さ、書き出しを示すので、番号ではなく内容で選べます。

返答全体ではなく1行ずつ引用するには、プロンプト行の先頭に`>`を入力します。メニューは直近の返答の行を新しい順に一覧します。語を入力して絞り込み、Enterで強調した行を挿入します。次の行はもう一度`>`を入力し、その後に回答を書きます。Escはメニューを閉じます。詳しい動作は[`/reply`](../reference/02-session-commands.ja.md#reply-nwords)を参照してください。

## 費用の監視

トークン使用量と利用額を追跡します：

```text
/info
/report
```

`/info`が示すもの：

- トークン数(入力、出力、キャッシュ、推論)
- セッションの累計費用。使用量の内訳の詳細は`/report`
- 直近24時間、直近7日間、今の暦月にセッションが使った費用とトークン
- 推定のキャッシュ節約
- ツール別、応答別、リクエスト別(入力)、圧縮別のトークン平均(ゼロでない場合にだけ表示)
- キャッシュマーカーの統計(system / tool / contentのマーカー、キャッシュされないトークン)
- 圧縮の統計(圧縮があった場合)
- リクエストとターンの所要時間と、状態要求に答えた各プラグインの行のブロック

プラグイン独自のモデル呼び出しの内訳も、セッションの費用記録の`supervisor_accounting`に保存されます。

テーブル見出しより前でこれらのルートキーを編集してUSDの閾値を設定します(どちらも既定`0.0`で無効)：

```toml
max_session_spending_threshold = 5.0
max_request_spending_threshold = 1.0
```

セッションの閾値は、ターミナルのユーザーに続けるかを尋ね、承認すると区切りをリセットします。パイプ入力とACP/WebSocketは自動で拒否します。リクエストの閾値は現在のリクエストのそれ以上の作業を止めます。これらの確認は記録済みの利用額を使うので、プロバイダーの呼び出しは次の確認の前に閾値を超えることがあります。

## 人の時間と労力

`/report`は、セッションが*あなた*にかけた費用、つまり占めた勤務時間と消耗した精神的な労力も推定します。`/report day`、`/report week`、`/report month`は、ローカルの深夜0時、月曜日、月の1日以降の対話CLIセッションを、日別とプロジェクト別に集計します。`here`を付けると現在のプロジェクトだけを数えます。

```text
/report
/report day
/report week here
/report month
```

リクエストごとの`human`はあなたが占められた時間、`DHE`は深い集中時間に換算した労力(1 DHEはAI以前の深いコーディング1時間。1日の予算は4 DHE)、`lines`はその実行で変わった行数、`read`は次のメッセージの前にそれを読むのに使った時間の割合(最後の回答は`unread`)です。表の下の行は、時間をコードレビュー、対話・動作確認、待ち時間に分け、警告の印を一覧します。

### 数値が2つある理由

エージェントがコードを書くと、あなたの仕事は書くことから指定とレビューに移り、時間は労力の良い指標でなくなります。エージェントの出力を1時間レビューするほうが手でコードを1時間書くより消耗し、エージェントを1時間待つほうはずっと消耗が少ないです。勤務表には時間(**time**)が、作業負荷の上限には消耗(**energy**)が必要です。1日で8時間を記録しながら、労力は正午に1日の予算に達することがあります。

自己申告はここでは当てになりません。無作為化試験の開発者はAIを使うと19%遅かったのに、20%速くなったと考えていました(METR 2025)。そのため両方の数値は尋ねずにセッションログから計算します。

### 時間の推定方法

本物のユーザーメッセージごとにターンが始まります。エージェントの実行は、次の入力の前の最後のアシスタントかツールのメッセージまでです。スラッシュコマンドと注入されたシステムメッセージはターンではありません。

1. **ターンの推定。** 前の実行の見える文章を毎分238語で読み(Brysbaert 2019)、変更行を毎分6.7行(約400行/時、Cohen 2006)でレビューし、入力を毎分52語で打つ(Dhakal et al. 2018)時間に、`think_overhead_min`を足します。
2. 入力前の**実働時間**は、前の実行の終了からの間隔で、`deliberation_factor` × 推定が上限です。長い間隔は離席や別の作業、短い間隔(貼り付けた入力)は短いままです。セッションの最初の入力はセッションの開始から測ります。最後の実行の後は、その文章を読む時間を足します(回答の直後に`/report`を実行した場合も同じ)。その変更行は次のメッセージまで`unread`のままです。
3. **重なり。** 注意は1つずつです。並行するセッションの実働区間が重なる分は、セッションで均等に分けます。
4. **待ち。** 実行中でどこにも実働区間がない時間は待ちに数えますが、そのセッションへの最後の入力後`attention_window_min`以内に限ります。長い自律実行でかかるのは開始とレビューで、所要時間ではありません。どちらでもない時間はアイドルで数えません。

セッションの時間は実働と待ちの分の合計で、1日の合計は同じ1分を二度数えません。労力の予算と警告の印が日単位なので、期間は日ごとに計算します。プロジェクトはセッション名(`YYMMDD-<project>-HHMM-<id>`)のディレクトリ名です。独自の`--name`で始めたセッションはそれ自体がプロジェクトです。

### コードレビューか動作確認か

何を読んだかは仮定せずに測ります。次のメッセージまでの時間は、まずエージェントの文章を読み、判断して入力する分(`deliberation_factor`の余裕つき)に充てます。残った時間だけが、毎時400行でかかる分まで、変更コードを読んだとみなされます。大きな変更の後の短い返答は**動作確認**(結果を信じて実行するか要約を読む)で`read`が低く、長いのは**コードレビュー**で最大100%です。どちらをしたかは自分で分かります。レポートは両方を並べて示し、動作確認を選んでも印は付きません。

### 労力の推定方法

コードを読む分は`review_weight`で重み付けし、対話、仕様作成、動作確認は1、付き添いの待ちは`wait_weight`です。10分の休憩なしに並行セッションを切り替えるたびに`switch_cost_dhe`が加わります。

レビューが書くことより重いのは、出力の検証が監視の仕事だからです。検出力は15〜30分で落ち、受け身ではなく負担と緊張が大きい仕事です(Mackworth 1948; Warm, Parasuraman & Matthews 2008)。自動化システムの監視は自分で作業するより難しいことがよくあります(Bainbridge 1983)。生成AIは労力を生産から検証に移し(Lee et al. 2025)、検証の負荷はAIコーディング支援でタスクをまたいで蓄積するストレスと疲労を一部説明し(When Help Hurts, CHI 2026)、能力を超えたAIツールの監督は特有の精神的疲労を生みます("AI brain fry", Bedard et al. 2026)。

4 DHEの予算は、一流の演奏者が意図的な練習で維持する1日約4時間に従います(Ericsson, Krampe & Tesch-Römer 1993)。既定の重みでは、仕様作成1.5時間とレビュー1.25時間で達します。

### 警告の印

| 印 | 表示される条件 | 根拠 |
|------|------------|-------|
| `rubber-stamp`(行) | 実行が50行以上を変え、次のメッセージが、エージェントの文章を読んで返信するだけの時間の30%未満で来た | エージェントの出力への関与はタスクが進むにつれて下がる(Catalan et al. 2026) |
| Deep block | 10分の休憩なしに実働区間が90分を超えて連なった | 60〜90分のレビュー(Cohen 2006)。10分の休憩がストレスの蓄積をリセット(Microsoft WorkLab 2021) |
| Over budget | 労力が4 DHEを超える | Ericsson, Krampe & Tesch-Römer 1993 |

rubber-stampは動作確認ではありません。大きな変更が要約すら読めないうちに承認されたことを意味し、疲労でバグが出荷されるのはこういうときです。

### 調整

読む、レビューする、打つ速度と警告の閾値は固定の研究値です。6つの`[timing]`キー([設定リファレンス](../reference/03-config-reference.ja.md#timing)を参照)は、人ごとに合わせるための初期値です：

1. 5〜10営業日の間、タスクの切り替えごとにタイマーで手動で時間を記録し、1日の終わりの疲労度(NASA-TLXか1〜10の評価)を記録します。
2. `/report day`のセッション時間が記録に合うまで`think_overhead_min`、`deliberation_factor`、`attention_window_min`を合わせます。タスクごとの誤差の中央値15%以内を目指します。
3. 対話と仕様の重みは1に保ち、`review_weight`、`wait_weight`、`switch_cost_dhe`を疲労度に合わせます。

### 限界

- セッション外の仕事(ドキュメントを読む、IDEでのレビュー、会議)は見えません。
- 変更行は、行IDエディター(octofsの`text_edit`、`batch_edit`)が報告するエージェント自身の編集の行です。シェルの`git diff`のように読むだけの差分は数えず、`shell`で書いたファイルや丸ごと作成したファイルは見えません。
- 読みと入力の速度は集団の平均です。複雑なコードは毎時400行より遅く読まれます。
- `/report day`が数えるのは、人が対話CLIで操作したセッションだけです。tap実行、ワークフローのステップ、1回限りの`octomind run`、ACP/WebSocketのセッションは、プロンプトが他のエージェント由来のことが多いので除きます。ACPエディターで人が入力する分も除かれます。この印ができる前に最後に使ったセッションも除きます。
- 労力の重みは仮説で測定ではなく、1つの数値は実行機能の負荷(レビュー、仕様)と他の疲労をまとめています。
- この推定は自己報告とチームの取り決めのためのものです。分単位の監視に使うと行動が変わり、測ると主張するものを測れなくなります。

### 参考文献

- Bainbridge, L. (1983). Ironies of automation. *Automatica*, 19(6), 775–779.
- Bedard, J., Kropp, M., Hsu, M., Karaman, O. T., Hawes, J., & Kellerman, G. R. (2026, March). When using AI leads to
  "brain fry". *Harvard Business Review*. <https://hbr.org/2026/03/when-using-ai-leads-to-brain-fry>
- Brysbaert, M. (2019). How many words do we read per minute? A review and meta-analysis of reading rate. *Journal of
  Memory and Language*, 109, 104047.
- Catalan, C. R., Dizon, L. M., Monderin, P. N., & Kuang, E. (2026). "I'm not reading all of that": Understanding
  software engineers' level of cognitive engagement with agentic coding assistants. CHI 2026 Workshop on Tools for
  Thought. <https://arxiv.org/abs/2603.14225>
- Cohen, J. (2006). *Best Kept Secrets of Peer Code Review*. SmartBear Software (Cisco case study).
- Dhakal, V., Feit, A. M., Kristensson, P. O., & Oulasvirta, A. (2018). Observations on typing from 136 million
  keystrokes. *CHI 2018*.
- Ericsson, K. A., Krampe, R. T., & Tesch-Römer, C. (1993). The role of deliberate practice in the acquisition of expert
  performance. *Psychological Review*, 100(3), 363–406.
- Lee, H.-P., et al. (2025). The impact of generative AI on critical thinking: Self-reported reductions in cognitive
  effort and confidence effects from a survey of knowledge workers. *CHI 2025*.
- Mackworth, N. H. (1948). The breakdown of vigilance during prolonged visual search. *Quarterly Journal of Experimental
  Psychology*, 1(1), 6–21.
- METR (2025). Measuring the impact of early-2025 AI on experienced open-source developer productivity.
  <https://arxiv.org/abs/2507.09089>
- Microsoft WorkLab (2021). Research proves your brain needs breaks.
- Warm, J. S., Parasuraman, R., & Matthews, G. (2008). Vigilance requires hard mental work and is stressful. *Human
  Factors*, 50(3), 433–441.
- When help hurts: Verification load and fatigue with AI coding assistants (2026). *CHI 2026*.
  <https://doi.org/10.1145/3772318.3791176>

## モデルと動作を調整する

いくつかのコマンドは、グローバル設定に触れずに実行時の設定を変えます：

- `/model <provider:model>`は有効なモデルを切り替え、**セッションファイルに保存する**ので再開で復元します。グローバル設定は変わりません。
- `/effort <level>`はセッションの推論の強さ(`none`、`low`、`medium`、`high`、`xhigh`、`max`)を設定し、セッションファイルにも保存します。設定の`reasoning_effort`項目に対応し、思考しないモデルは無視します。[設定](03-configuration.ja.md)を参照。
- `/loglevel <none|info|debug>`は実行中のセッションだけのログの詳しさを変えます。セッションファイルやグローバル設定には**決して**保存しません。

```text
/model octohub:auto
/effort high
/loglevel debug
```

## マルチモーダル(視覚)

AIに解析させる画像を添付します：

```text
/image screenshot.png
Explain the error shown in this screenshot.
```

既存の画像パスを使います。画像をシステムのクリップボードにコピーしていれば、パスなしで添付できます：

```text
/image
Describe this image.
```

対応する画像形式はPNG、JPEG、GIF、WebPです。5 MiBを超える画像は拒否し、画像は1568x1568に収まるよう自動でリサイズします。

動画を添付します：

```text
/video demo.mp4
Summarize the actions in this video.
```

既存の動画パスを使います。`/video`はパスが必要で、引数なしはモデルの機能確認の後に何も添付しません。対応する動画形式はmp4、mov、avi、webm、mkv、m4v、3gpです。100 MiBを超える動画は拒否します。対話の`Ctrl+V`でコピーした動画ファイルやクリップボードの画像も添付できます。

添付はすぐには送らず、**次の**メッセージに予約します。視覚と動画の対応は有効なモデルによります。`/model`で視覚対応モデルを確認や切り替えをします。

## コンテキスト管理

セッションが大きくなったら、費用を抑えるためにコンテキストを管理します：

| コマンド | 効果 |
|---------|--------|
| `/done` | コンテキストを強制的に圧縮。Besydrプラグインがあれば教訓の抽出も開始 |
| `/context` | 現在のコンテキストを表示(`/context all`と同じ) |
| `/context all` | すべてのメッセージを表示 |
| `/context assistant` | アシスタントのメッセージだけを表示 |
| `/context user` | ユーザーのメッセージだけを表示 |
| `/context tool` | ツールのメッセージだけを表示 |
| `/context large` | 内容がUTF-8で1000バイトを超えるメッセージを表示 |

認識できないフィルターは、有効なフィルターを一覧するエラーを返します。

セッションが大きくなると自動圧縮も実行します。[圧縮](08-compression.ja.md)を参照してください。

```text
/context large
/done
/learning list    # only with the Besydr plugin
```

`/done`は自動圧縮の閾値を飛ばし、セッションは開いたままにします。Besydrプラグインがあれば、圧縮前の会話記録で教訓の抽出が非同期に実行されます。learningの一覧はすぐに更新されないことがあります。

## プロジェクトの指示

`AGENTS.md`の読み込みとプロジェクト指示の例は[設定](03-configuration.ja.md#プロジェクトの指示とテンプレート変数)を参照してください。

## ACPかWebSocketのクライアントを接続する

ACPクライアントがstdio経由でこのコマンドを起動するよう設定します：

```bash
octomind acp developer --name editor-session
```

ACPはクライアントの要求でセッションを作ります。クライアントのライフサイクルは[ACPプロトコル](../integration/02-acp-protocol.ja.md)を参照してください。クライアント向けにWebSocketサーバーを起動するには：

```bash
octomind server developer --host 127.0.0.1 --port 8080
```

ブラウザのクライアントは正確なoriginの許可が必要です。例：

```bash
octomind server --allow-origin http://localhost:3000
```

セッションとメッセージのJSONペイロードは[WebSocketサーバー](../integration/01-websocket-server.ja.md)を参照してください。コマンドが使えるかとライフサイクルへの影響は通信方式によります。このガイドの対話の記録はCLI向けです。

## セッションの保存

セッションは`~/.local/share/octomind/sessions/`(Windowsは`%LOCALAPPDATA%\octomind\sessions\`)に保存します。各セッションは`<session_name>.jsonl.zst`という追記専用のzstd圧縮JSONLログです。各行は独立したzstdフレームで、会話のメッセージ、ツール呼び出し、費用とトークンのスナップショット、圧縮の印を記録します。ファイルは書き直されず、セッションが続くにつれて大きくなります。

`OCTOMIND_DATA_DIR`は親のデータディレクトリを変えます。実行中のプロセス、モニター、MCP接続は再起動で初期化し直す必要があります。会話の保存は実行中のプロセスを保ちません。

`octomind run`と`/new`は、`261226-project-1539-red-power`のような名前を`YYMMDD-<basename>-HHMM-<word>-<word>`の形式で生成します。`basename`は作業ディレクトリ名です。名前を指定するには`--name`を使います。スクリプトでは返された`session_id`を`--resume`に渡せます。旧形式の名前もそのまま使えます。

セッションをバックアップや移動するときは、`sessions/handles/`(割り当てカウンター)と`sessions/archive/`(アーカイブしたメッセージ、索引、ブロック名の対応)も含めてください。これらは使い捨てのキャッシュではなく永続状態です。

保存されたセッションを調べるには、再開してローカルのビューアーを開きます：

```bash
octomind run --resume feature-auth
```

```text
/analyze
```

`zstd`がインストール済みなら、テキストツールに渡す前にログを展開します(Unixの既定のパス)：

```bash
zstd -dc ~/.local/share/octomind/sessions/feature-auth.jsonl.zst
```

## トラブルシューティング

**応答が止まったのはなぜですか。** `/info`で記録された利用額を、`/status`で動作中の作業を確認します。現在の操作のキャンセルは`Ctrl+C`、対話入力の終了は`/exit`か`Ctrl+D`です。

**`send`が実行中のセッションがないと言うのはなぜですか。** 保存されたセッションファイルだけでは足りません。先に名前付きセッションを開始か再開し、初期化を待ち、同じマシンとユーザーの実行環境から送ってください。

**添付が拒否されるのはなぜですか。** パス、サイズ、有効なモデルの画像や動画の対応を確認します。まず添付してからテキストを送ってください。添付だけでは回答を要求しません。

## 関連項目

- [ロール](06-roles.ja.md)
- [セッションコマンドのリファレンス](../reference/02-session-commands.ja.md)
- [圧縮](08-compression.ja.md)
- [デーモンとフック](../integration/03-daemon-and-hooks.ja.md)
