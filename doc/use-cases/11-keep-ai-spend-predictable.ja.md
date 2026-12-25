# 各タスクに利用額の区切りを設ける

各タスクにリクエストとセッションの利用額の区切りを設定し、Octomindのすべてのエージェントのタスクで、費用が見えて予測できるようにします。

## 問題

小さなタスクを始めてエージェントに任せると、再試行やツールの追加呼び出しで想定より費用がかかったと分かります。アカウント残高だけでは、どのリクエストで増えたか分かりません。必要なのは、リクエストの閾値、セッションの区切り、個々のタスクの費用を比べる方法です。

## 用意するもの

- [利用額の閾値と設定の確認](../reference/03-config-reference.ja.md)。
- [ロールごとのモデルプロファイル](../usage/06-roles.ja.md)と[tapごとのモデル対応](../integration/04-tap-system.ja.md)。
- アカウントとセッションの会計に使う[`/usage`、`/info`、`/report`](../reference/02-session-commands.ja.md)。
- この例でアイドル時のpingを避ける[キャッシュkeepalive設定](../usage/08-compression.ja.md)。
- ツール後の継続を小さく観察するための[ローカルツール](../usage/17-local-tools.ja.md)。

## 前提条件

Python 3.11以上のUnixシェルを使います。例は`octohub:auto`と既存のOctomindログインを使います。
tapを初めて解決するときはGitが必要です。各前提条件を確認します：

```bash
octomind --version
octomind login
python3 --version
git --version
```

ログイン済みの場合は、サインイン済みと表示されます。外部MCPサーバーは不要で、この手順で使うプロジェクトのツールは自分で作る1つだけです。

## 手順

### 1. 演習用の別の設定を作る

手順の間はこのターミナルを開いたままにしてください。環境の上書きはデモプロジェクト内の完全な生成済み設定を選ぶもので、保存済みのログインは移動しません。そのディレクトリの設定ファイルはマージされます。

```bash
mkdir "$HOME/octomind-spend-demo"
cd "$HOME/octomind-spend-demo"
mkdir -p .agents/tools spend-tap/agents/spend-brief
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
octomind config --show
```

### 2. 区切りとモデルプロファイルを設定する

ブロック全体を`.octomind-config/90-budget.toml`として保存します。ルートキーはすべてのテーブル見出しより前に置きます。
下のUSDの値は演習用の閾値で、特定のタスクの費用の見積もりではありません。

`plugins`の行は、生成された`besydr`項目を無効な項目に置き換えます。プラグインは独自のモデル呼び出しをするため、この比較に混ざります。項目は`name`でマージし、最後のものが有効です。

セッションの閾値は、直近の区切りからの累計費用が$1に達すると、続けるかを尋ねます。承認するとその区切りはリセットされます。リクエストの閾値は、現在のユーザーの依頼の開始から$0.10が発生すると、確認される境界でそれ以上の実行を止めます。どちらかを`0.0`にすると無効になります。

```toml
max_session_spending_threshold = 1.0
max_request_spending_threshold = 0.10
cache_keepalive_enabled = false
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 1024
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[taps]
"spend-brief" = "octohub:auto"

[[roles]]
name = "budget"
system = "Answer briefly. When asked to call budget_probe, call it once and report its result."
welcome = "Budget exercise ready."

[roles.model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 512
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 3. 独立したモデル対応を持つtapエージェントを追加する

`spend-tap/agents/spend-brief/default.toml`を保存します。これは自分で作るローカルtapなので、未公開のリモートエージェントは前提にしません。
マニフェストはロールのモデルプロファイルを省いています。上の`[taps]`の対応がモデル名を選び、他のパラメーターはメインのプロファイルを継承します。単純な`budget`ロールは、代わりに出力512トークンの独自プロファイルを持ちます。

```toml
[[roles]]
name = "spend_brief"
system = "Give concise answers. Use budget_probe once when the user requests it."
welcome = "Brief-answer exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

tapを登録してから検証します。実行時の`--model`の上書きはロールの選択より優先し、ロールのモデル名はtapの対応より優先し、tapの対応はメインのモデル名より優先します。ここではどちらの例もログイン済みのゲートウェイを使います。

```bash
octomind tap tutorial/spend ./spend-tap
octomind config --validate
```

### 4. 確認用のプローブを入れる

このスクリプトに外部の依存はありません。ファイル名が合成の`local`サーバーでのツール名になります。
最初のモデルリクエストがこのツールを要求でき、その結果の処理が、次のモデル呼び出しの前の利用額の確認に到達します。

```bash
cat > .agents/tools/budget_probe <<'EOF'
#!/usr/bin/env python3
# @description Return a fixed marker for the spending checkpoint exercise.

print("PROBE OK")
EOF
chmod +x .agents/tools/budget_probe
.agents/tools/budget_probe
octomind run budget
```

### 5. アカウントの使用量と個々のリクエストを比べる

各行を別々に送り、次の行の前に回答を待ちます。`/usage`はOctomindアカウントの利用額と割り当てを取得します。セッションごとの合計ではなく、独立したプロバイダーのアカウントの請求もまとめません。`/info`はセッションの費用とトークンを含みます。`/report`はセッションログを読み、費用とツールの使用をリクエストごとにまとめます。

レポートで2つのリクエストを探します。正確な金額は実際のプロバイダーの計算に依存し、固定の金額は想定しません。keepaliveは無効で、この独立した比較ではBesydrプラグインをオフにしています。

```text
/mcp full
/usage
Call budget_probe once, then report its result in one sentence.
Explain the difference between a request threshold and a session threshold in two sentences.
/info
/report
/exit
```

### 6. 低いリクエスト閾値を観察する

`.octomind-config/99-probe.toml`を保存します。後のファイル名が手順2のリクエスト閾値を上書きします。
このごく小さい正の閾値では、最初の課金されたツールの往復が、追加呼び出し前の停止候補になります。最初のモデル呼び出しは無料にならず、事前に上限も設けません。

```toml
max_request_spending_threshold = 0.000000001
```

新しい設定が読み込まれるよう、新しいセッションを開始します：

```bash
octomind config --validate
octomind run budget
```

最初の呼び出しに記録された正の費用があり、ツールを呼んだ場合は、`REQUEST SPENDING THRESHOLD EXCEEDED`と、追加呼び出しをキャンセルした通知を探してください。テキストだけの応答や費用ゼロの記録は、この区切りが働いた証拠になりません。ツールのスキーマを確認し、明示したツールの依頼をもう一度試してください。

```text
Call budget_probe exactly once. Wait for its result before answering.
/report
/exit
```

### 7. 作業用のリクエスト閾値に戻す

`.octomind-config/99-probe.toml`を、この完全なルートレベルの上書き文書に置き換えます：

```toml
max_request_spending_threshold = 0.10
```

tapエージェントで非対話のタスクを1つ実行します。任意の引数はエージェント名で、メッセージはstdinから渡します。

```bash
printf '%s\n' 'Call budget_probe once and report its result.' | octomind run spend-brief --format plain
```

## 動作を確認する

マージされた設定を検証してから、保存した設定と起動の要約を確認します：

```bash
octomind config --validate
python3 -c 'import tomllib; print(tomllib.load(open(".octomind-config/99-probe.toml", "rb")))'
octomind config --show
```

設定が正しく、Pythonの出力で`max_request_spending_threshold`が`0.1`であることを確認してください。
`config --show`は選んだ項目の要約で、TOML全体の出力ではありません。予算やkeepaliveのすべての項目は表示しません。独自の設定パスでは、表示されるパスが既定のパスのままのことがあります。上のexportしたパスを使い続けてください。手順6の閾値の通知が動作の確認で、`/report`が実測のリクエスト費用を示します。

これらの閾値は、区切りで記録済みの費用を使います。実行中のリクエストは超えることがあり、1回の最終回答はツール後の確認に到達するとは限りません。タスクごとの前払いの予約ではありません。プラグインのバックグラウンド作業や独立した外部サービスも、共通のハード上限には含まれません。

## 応用

- 自分のOpenAI認証情報を使う場合は、`test -n "$OPENAI_API_KEY"`を確認し、ロールのモデル名か`"spend-brief"`の対応に`openai:gpt-5.6-sol`を使います。[プロバイダーの設定](../usage/04-providers.ja.md)に従い、測定したレポートを比べてください。
- 完了確認が必要なタスクでBesydrプラグインを再び動かすには、`plugins`の上書きを外し、そのモデル呼び出しも利用額の比較に含めます。[Besydrプラグイン](../usage/14-supervisor.ja.md)を参照してください。
- `cache_keepalive_enabled = true`は、対応プロバイダーのキャッシュ更新が必要な場合にだけ有効にします。pingの予算はモデルの価格から決まり、自動で止まります。keepaliveの方針がないプロバイダーは飛ばします。

## トラブルシューティング

**請求が閾値を超える。** 確認は発生済みの費用を使い、次のリクエストの見積もりではありません。閾値を下げ、出力の上限を減らし、ツール後の追加呼び出しと別のサービスを確認してください。プロバイダーの請求の上限として使わないでください。

**tapが想定と違うモデルを使う。** `/role`と`/info`で解決されたロールを確認します。マニフェストのロールのモデルプロファイルは`[taps]`を上書きでき、`--model`は両方を上書きできます。tapの対応はモデル名の文字列だけを受け付けます。

**アカウントの使用量がない。** `/usage`がサインインしていないと表示する場合は、もう一度`octomind login`を実行します。独立したプロバイダーのキーはOctomindアカウントなしでセッションを実行できますが、そのアカウントの請求はこのコマンドの対象外です。

**keepaliveのpingが出ない。** 対象のプロバイダー、使える会話のスナップショット、有限の打ち切りまでの十分なアイドル時間が必要です。有効にしてもキャッシュのヒットや節約は保証されません。実際のセッションのレポートを比べてください。

## 関連項目

- [設定リファレンス](../reference/03-config-reference.ja.md)
- [ロール](../usage/06-roles.ja.md)
- [Tapシステム](../integration/04-tap-system.ja.md)
- [セッションコマンド](../reference/02-session-commands.ja.md)
- [圧縮とキャッシュkeepalive](../usage/08-compression.ja.md)
- [ローカルツール](../usage/17-local-tools.ja.md)
- [プロバイダー](../usage/04-providers.ja.md)
