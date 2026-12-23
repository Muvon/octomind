# イベント駆動のwebhook：GitHubのイベントでAIエージェントを動かす

このガイドでは、GitHubのwebhookなどの外部HTTPイベントを、AIエージェントを実行する常駐のOctomindセッションに接続します。webhookのスクリプト、デーモンの起動、手動メッセージ、配信のトラブルシューティングを扱います。

## 始める

シェルの例にはBash、`jq`、インストールして認証済みのOctomindが必要です。エージェントに調べさせるチェックアウトで開始してください。webhookを受け取っても、そのチェックアウトは取得も更新もされません。

### 設定

```text
GitHub/Slack/PagerDuty
    |
    | HTTP POST
    v
Webhook Hook (HTTP listener on port 9876)
    |
    | stdin: raw HTTP body
    v
Hook Script (github-push.sh)
    |
    | stdout: message for AI (only on exit 0)
    v
Daemon Session Inbox
    |
    v
AI processes event, takes action
```

**inbox**はデーモンの未処理イベントの待機列です。フックのスクリプトが空でない出力で終了コード0になると、そのstdoutが**次のユーザーメッセージ**としてセッションに追加され、AIは対話で入力したのと同じように次のターンで応答します。デーモンは、外部イベントが待機列の先頭に来るたびに、それぞれ別のユーザーターンとして処理します。

## フックのスクリプトを書く

チェックアウトに次の内容で`hooks/github-push.sh`を作成します：

```bash
mkdir -p hooks
```

取り決めは単純で、スクリプトの**終了コード**で決まります：

- **終了コード0で空でないstdout** — 前後の空白を除いたstdoutを次のユーザーメッセージとして注入します(リスナーは`200 ok`を返します)。
- **終了コード0でstdoutが空** — 何も注入せず、リスナーは`204 No Content`を返します。
- **0以外の終了** — 何も注入せず、リスナーは`500`を返し、スクリプトのstderrをerrorレベルでログに出します。

意図的に無視するイベントでは、何も出力せず終了コード`0`で終えると、送信側は`204`を受け取ります。0以外の終了は実際のスクリプトの失敗に使ってください。`500`を返し、送信側の再試行や警告の方針が働くことがあります。

```bash
#!/bin/bash
# ./hooks/github-push.sh
set -euo pipefail

payload=$(cat)

repo=$(echo "$payload" | jq -r '.repository.full_name')
branch=$(echo "$payload" | jq -r '.ref' | sed 's|refs/heads/||')
pusher=$(echo "$payload" | jq -r '.pusher.name')
commits=$(echo "$payload" | jq -r '.commits | length')

# Only react to main branch
if [ "$branch" != "main" ]; then
  exit 0  # Empty stdout = nothing injected (sender gets HTTP 204)
fi

# Show up to 20 distinct paths across all commits in the payload
files=$(printf '%s' "$payload" |
  jq -r '.commits[] | (.added[]?, .modified[]?, .removed[]?)' |
  sort -u | sed -n '1,20p')

cat <<EOF
Push to $repo/$branch by $pusher ($commits commits).

Changed files:
$files

Please:
1. Review the changes for potential issues
2. Check if any tests might be affected
3. Summarize the changes in 2-3 sentences
EOF
```

実行可能にします：

```bash
chmod +x ./hooks/github-push.sh
```

## フックを設定する

このブロックをOctomindの設定ディレクトリの`.toml`ファイルに追加します。上書きしている場合は`$OCTOMIND_DATA_DIR/config`、そうでなければLinux/macOSは`~/.local/share/octomind/config`、Windowsは`%LOCALAPPDATA%/octomind/config`です。相対のスクリプトパスはプロセスの作業ディレクトリを基準にします。

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/github-push.sh"
timeout = 30
```

各フックには**一意の`name`の値**と**一意の`bind`アドレス**が必要です。`bind`は数値のIPとポート(例：`127.0.0.1:9876`)、`script`は空でなく、`timeout`は1〜3600秒(既定30)です。Octomindは起動時にこれらを検証し、違反があれば起動を拒否します。有効化するスクリプトは存在し、ファイルで、Unixでは実行可能である必要があります。

## デーモンを起動する

```bash
printf 'Wait for events and review the local checkout when requested.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl --hook github-push
```

`--daemon`は、非対話のセッションをinboxの作業待ちのまま保ちます。機械可読の出力には`--format jsonl`を使います。ターミナルのstdinなら初期プロンプトは省略できますが、ターミナルでないstdin(`/dev/null`を含む)では、上のように空でないプロンプトが必要です。`--name`は任意ですが、送信側が予測できるセッション名になります。同じ名前を再利用すると既存の履歴を再開します。

## イベントを送る

別のターミナルから、このローカルの試験データを送ります。`200`の応答は待機列への受付を示すもので、AIのレビュー完了ではありません：

```bash
curl -i http://127.0.0.1:9876/ \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' \
  --data '{
    "repository":{"full_name":"example/project"}, "ref":"refs/heads/main",
    "pusher":{"name":"ci"},
    "commits":[{
      "added":["src/lib.rs"], "modified":["src/main.rs"], "removed":["src/old.rs"]
    }]
  }'
```

リスナーは単純なHTTP POSTの処理を実装するもので、webhookの署名検証もTLSも提供しません。外部の送信元には、ingressプロキシで認証とTLSを用意し、検証済みのリクエストをこのloopbackのリスナーに転送してください。スクリプトはリクエストヘッダーを受け取るので、そこで送信元の検証を実装することもできます。

### 複数のフック

`--hook`を繰り返すと、設定した複数のフックを有効にできます。たとえば同じスクリプトを使う2つ目のリスナーを追加します(上の`github-push`ブロックは1つだけ残します)：

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/github-push.sh"
timeout = 15
```

両方がポート9876のリスナーを有効にするため、この置き換えを起動する前に最初のデーモンを停止してください：

```bash
printf 'Wait for push events.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl \
      --hook github-push --hook github-push-secondary
```

### 手動でメッセージを注入する

webhookのほかに、メッセージを直接注入することもできます：

```bash
echo "Summarize what happened in the last hour" | octomind send --name code-monitor
```

`octomind send`は、実行中のセッションにセッションごとのUnixソケット(`<run_dir>/<stem>.sock`。長い名前は短縮してハッシュ化)、Windowsでは名前付きパイプ(`\\.\pipe\octomind-<name>`)で接続します。**その名前のデーモンかセッションが動いている間**だけ使えます。動いていなければ`no running session named '<name>'`で失敗します。メッセージは空にできず、`send`は成功なら`ok`、失敗ならエラー文字列を受け取ります。(stdinでパイプする代わりに引数で渡すこともできます。)CLIが表示するのは送信の受領で、AIの応答ではありません：

```bash
octomind send --name code-monitor 'Summarize the events received so far.'
```

Unixの`run_dir`は、`$XDG_RUNTIME_DIR/octomind`が設定されていればそこ、そうでなければシステムの一時ディレクトリと`octomind-<uid>`です。ホスト内だけのもので、`OCTOMIND_DATA_DIR`の下にはありません。

### バックグラウンド作業への反応

バックグラウンドのエージェントやtapの結果もinboxに届きます。[複数エージェントへの委任](05-multi-agent-delegation.ja.md)を参照してください。これらはシステムが管理する継続で、まとめて処理されることがあります。webhookと`send`はそれぞれ別のユーザーターンになります。JSONLはinboxの各メッセージについて、`source_kind`、`source_label`、`content`、`session_id`を持つ`injected`イベントを出します。

## よくある質問

- **起動時に入力がないと言われるのはなぜですか。** stdinがターミナルでない場合は、上のパイプした起動プロンプトを使ってください。
- **待ち受けの前にフックが失敗するのはなぜですか。** 選んだフックが存在し、スクリプトが実行可能で、ポートが空いていることを確認してください。`--hook`で指定したフックだけが有効になります。
- **レビューの前にHTTP 200が届いたのはなぜですか。** スクリプトの出力がメモリ上のinboxに入ったことを示します。永続的な配信の受領でもAIの完了の合図でもなく、未処理のinboxのメッセージはプロセス終了で失われます。
- **デーモンは動いたままなのにターンが失敗したのはなぜですか。** デーモンはAPI応答の失敗をログに残して待ち受けを続けます。1回実行はそのエラーを返します。準備の段階のエラーはデーモンを終了させることがあります。
- **変更されたファイルはどこにありますか。** エージェントは設定されたツールをローカルのチェックアウトで使えます。サンプルのwebhookはメタデータを渡すだけで、ソースファイルは同期しません。

## フックのスクリプトの環境

スクリプトは環境変数で詳しいコンテキストを受け取ります：

| 変数 | 例 |
|----------|---------|
| `HOOK_NAME` | `github-push` |
| `HOOK_METHOD` | `POST` |
| `HOOK_PATH` | `/`(送信元がPOSTしたパス) |
| `HOOK_QUERY` | `repo=foo&action=push`(URLのクエリ文字列そのまま。なければ空) |
| `HOOK_CONTENT_TYPE` | `application/json` |
| `HOOK_SESSION` | `code-monitor` |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` |

リスナーはすべてのパスを受け付け、メソッドが`POST`であることだけを求めるため、`HOOK_PATH`は送信元が使ったURLになります。テキストとして復号できる値を持つリクエストヘッダーは、すべて`HOOK_HEADER_<NAME>`(大文字、ハイフンはアンダースコア)としても公開されます。

これらを使って、1つのスクリプトでイベントの種類を振り分けます：

```bash
#!/bin/bash
event="$HOOK_HEADER_X_GITHUB_EVENT"
payload=$(cat)   # read the HTTP body once — stdin can only be consumed a single time

case "$event" in
  push)
    echo "Code pushed: $(echo "$payload" | jq -r '.commits | length') commits"
    ;;
  pull_request)
    echo "PR $(echo "$payload" | jq -r '.action'): $(echo "$payload" | jq -r '.pull_request.title')"
    ;;
  *)
    exit 0  # Unknown event: empty stdout, nothing injected (HTTP 204)
    ;;
esac
```

## HTTPの応答

リスナーは、送信元が再試行や稼働確認の判断に使える状態コードを返します：

| 状態 | 意味 |
|--------|---------|
| `200` | スクリプトが出力ありで終了コード0。メッセージを注入(本文`ok`) |
| `204` | スクリプトが出力なしで終了コード0。何も注入しない |
| `400` | リクエスト本文を読めない |
| `405` | リクエストが`POST`でない |
| `413` | リクエスト本文が10 MiBを超える。スクリプトは実行しない |
| `500` | スクリプトが0以外で終了、または起動失敗やIOエラー |
| `504` | スクリプトが`timeout`を超過 |

スクリプトが0以外で終了すると、送信元に`500`(本文`Script error (exit N)`)を返し、スクリプトのstderrをerrorレベルでログに出します。webhookの提供元で500が見えたら、多くはOctomindの停止ではなく、フックのスクリプトが失敗したか意図的に中止したということです。

## 関連項目

- [CLIリファレンス](../reference/01-cli-reference.ja.md)
- [独自フック](09-custom-hooks.ja.md)
- [複数エージェントへの委任](05-multi-agent-delegation.ja.md)
