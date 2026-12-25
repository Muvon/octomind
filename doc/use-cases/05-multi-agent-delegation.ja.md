# tapのロールに作業を委任する

コーディネーターにorchestrationサーバーと`orchestration:tap`ツールを与えると、インストール済みのロールをバックグラウンドで実行し、返答を読めます。

インストール済みのロールを起動するには`tap`を呼びます：

```json
{"action": "run", "prompt": "Audit src/auth/ for security bugs. Do not edit files. Return file:line evidence and concrete failure scenarios."}
```

Octomindはプロンプトに最も合うインストール済みエージェントを照合して起動し、返答に合致した`role`と`title`が入ります。合うエージェントがなければ、`run`は何も起動せず、近いものを一覧にしたエラーを返します。ユーザーや指示がロールを指定している場合は、その正確な名前を`role`に直接渡してください。候補に出ていなくても構いません。Tapは指定されたロールを起動するか、起動できない理由を報告します。

`run`はバックグラウンドで開始し、IDを返します。終了すると、IDとロールを付けた結果が新しいメッセージとしてセッションに届きます。次の引数で、確認、メッセージ送信、再開、停止ができます：

```json
{"action": "list"}
```

エージェントの実行中は、次に処理できるターンに向けて追加の指示を送れます。現在のターンを続け、同じ会話で待機中のメッセージを受け取ります：

```json
{"action": "send", "session": "RUN_ID", "prompt": "Also check cancellation and report any uncovered races."}
```

終了後は、`run`で再開します：

```json
{"action": "run", "session": "RUN_ID", "prompt": "Recheck the highest-severity finding and report the evidence."}
```

```json
{"action": "stop", "session": "RUN_ID"}
```

`orchestration`機能を宣言するエージェントは、自分のコピーを起動できます。`role`を自分の名前にするか、他のエージェントに届かない場合は`role`を省略します。`"readonly": true`を付けると、ファイルを変更せずに調査やレビューをする読み取り専用のコピーを起動します。重ならないファイルであれば、書き込み可能なコピーを複数同時に実行できます。コピーはさらにコピーを起動できません。

`list`はインストール済みのロール目録ではなく、現在のセッションの実行を一覧します。追加の指示で`session`を省略すると、新しいエージェントが起動します。まだ実行中のtapを再開するとbusyエラーが返ります。

照合にはローカルの埋め込みモデルの準備が必要で、失敗すると`run`はエラーを返します。あいまいなプロンプトはどのエージェントにも合わないことがあります。`capability`アクションは別物で、プロンプトに必要なツールを有効にするだけで、エージェントは起動しません。何も合わなければ、エラーではなく空の一覧を返します：

```json
{"action": "capability", "prompt": "I need to search the project's source code."}
```

## 1つのセッション用の専門エージェントを作る

```json
{"action":"create","name":"summary","description":"Summarize supplied notes","system":"Return three bullets grounded in the notes.","tools":[]}
```

`create`は`<namespace>:<name>`形式のタグを返します。基本のtapロールは自分のnamespaceに、ローカル設定のロールは`personal` namespaceに作成します。バリアント、コピー、読み取り専用の実行はロールを作れません。

返されたタグは`{"action":"run","role":"RETURNED_TAG","prompt":"Summarize these notes: …"}`で実行します。
このロールは作成したセッション専用です。toolsを省略するとツールはありません。`tools`には作成者が今呼べるツールを指定します。orchestration、runtime、localサーバーのツールと、`code`、`search_tools`、`context`は付与できません。任意の`model`でモデルを上書きします。セッション内で同じ名前を再作成すると定義が置き換わります。

個人tapは、Octomindが`<data dir>/personal-tap/`に持つローカルフォルダーです。Gitのクローンではなく、Gitから更新されることはありません。保存したロールは`agents/<namespace>/<name>.toml`にあります。

後のセッションでも使うには、個人tapに保存します。承認の確認は表示されません：
`{"action":"persist","role":"RETURNED_TAG"}`。
後のセッションは保存したロールを見つけます。`run`の照合に使え、`role`で名前を指定できます。再保存は前の保存を上書きします。別のtapがそのタグを提供している場合は拒否されます。

保存したロールは、作成時のツール一覧のままです。プロンプトやツールを変えるには、同じ名前で作り直して再度保存します。個人tapに保存済みの名前は作り直せます。再保存するまではセッションのコピーが使われます。

保存したロールを削除するには`{"action":"unpersist","role":"RETURNED_TAG"}`を使います。削除できるのは自分のnamespaceのロールだけです。

workdirと読み取り専用モードは定義ではなく実行に属します。

## 関連項目

- [MCPツール](../usage/07-mcp-tools.ja.md)
- [Tapシステム](../integration/04-tap-system.ja.md)
- [ロール](../usage/06-roles.ja.md)
- [独自の開発ワークフロー](03-custom-development-workflow.ja.md)
- [イベント駆動のwebhook](02-event-driven-agent.ja.md)
