# 独自フック：AIエージェント向けのwebhookスクリプト

スクリプトで処理するHTTPリスナーを使い、独自のwebhookフックで外部イベントを実行中のOctomindセッションへのメッセージに変えます。このガイドは独自の連携を作るユーザー向けで、設定、実行可能なスクリプト、リクエストのメタデータ、トラブルシューティングを扱います。

> **`[[hooks]]`と`[[hook]]`は別の仕組みです。** このドキュメントは**HTTP webhookフック**(メイン設定の複数形`[[hooks]]`)を扱います。外部のPOSTリクエストがスクリプトを実行し、**終了コード0で空でないstdout**のときに出力をセッションに注入します。これはガードレールの`[[hook]]`(単数形、`.agents/guardrails.toml`内)とは無関係です。そちらはツール結果の後に実行し、ルールが**逆**で、**0以外の終了で空でないstdout**のときにstdoutを注入します。ツール結果の後の方針フックは[ガードレール](../usage/18-guardrails.ja.md)を参照してください。このページはwebhookリスナーだけを扱います。

## 始める

下のシェルの例は、Unix系のシステムと、インストールして設定済みのOctomindを前提にします。プロジェクトに最小の実行可能スクリプトを作ります：

```bash
mkdir -p hooks
cat > hooks/my-hook.sh <<'SH'
#!/bin/sh
set -eu
body=$(cat)
[ -n "$body" ] || exit 0
printf 'External event from %s:\n%s\nPlease summarize this event.\n' "$HOOK_NAME" "$body"
SH
chmod +x hooks/my-hook.sh
```

これをOctomindの設定ディレクトリの`hooks.toml`に追加します。macOS/Linuxの既定のディレクトリは`~/.local/share/octomind/config`、Windowsは`%LOCALAPPDATA%/octomind/config`です。`OCTOMIND_DATA_DIR`を設定している場合はその`config`サブディレクトリを使います。`OCTOMIND_CONFIG_PATH`を設定している場合は、選んだ設定ファイルの隣に`hooks.toml`を置きます。

```toml
[[hooks]]
name = "my-hook"
bind = "127.0.0.1:9876"
script = "./hooks/my-hook.sh"
timeout = 30
```

`hooks/`を含むプロジェクトディレクトリから開始します。相対のスクリプトパスはOctomindプロセスの作業ディレクトリが基準です。サービスが別の場所で起動する場合は絶対パスを使ってください。

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

別のターミナルからイベントを送ります：

```bash
curl -i -X POST http://127.0.0.1:9876/events \
  -H 'Content-Type: text/plain' \
  --data-binary 'Build 42 passed.'
```

HTTP `200`と本文`ok`が返ります。これはスクリプトの出力が待機列に入ったことを示すもので、AIの処理完了ではありません。応答は実行中のセッションで確認してください。

## フックを設定して有効にする

フックは、HTTPリスナー、実行可能スクリプト、セッションのinboxからなります。各リクエストは次の経路を通ります：

```text
External System (HTTP POST only)
    |
    v
Hook HTTP Listener (bind address:port)
    |
    | passes raw HTTP body to stdin
    | passes headers as HOOK_HEADER_* env vars
    | passes method, path, query as env vars
    v
Your Script (any language, any logic)
    |
    | exit 0 + non-empty stdout → inject message into AI session  (HTTP 200 "ok")
    | exit 0 + empty stdout      → skipped                        (HTTP 204)
    | exit non-zero              → not injected; stderr logged at error level (HTTP 500)
    v
AI Agent Session (processes message with its configured role and tool grants)
```

HTTPリクエストからAIが見る内容までは、すべてあなたが制御します。

**リスナーはPOSTだけを受け付けます。** GET、PUTなど他のメソッドは`405 Method Not Allowed`を返し、スクリプトは実行されません。スクリプトは応答本文を設定できず、stdoutはセッションのinboxに入ります。イベントの送信元がチャレンジ応答を求める場合は、Octomindに転送する前にアダプターかプロキシで処理してください。

### 設定項目

| 項目 | 必須と既定 | 意味 |
|---|---|---|
| `name` | 必須 | `--hook`で選ぶ一意の識別子 |
| `bind` | 必須 | `127.0.0.1:9876`のような数値のIPアドレスとポート。ホスト名は不可 |
| `script` | 必須 | 実行可能ファイルのパス。シェルのコマンド解析を通さず直接起動 |
| `timeout` | `30`秒 | スクリプトの実行制限。有効範囲は`1`〜`3600` |

設定の読み込みは、設定したすべてのフックについて、空でない項目、一意のフック名とbind文字列、アドレスの構文、タイムアウトの範囲を検証します。選んだ各フックがバインドする前に、起動処理はスクリプトが存在して通常ファイルであることを確認し、Unixでは実行ビットも必要です。選ばないフックはこのファイル確認を受けません。

フックは`octomind run --hook NAME`で有効にします。複数選ぶには`--hook`を繰り返します。このフラグがあり、HTTP webhookリスナーを起動するのは`run`だけです。

### リスナーを動かし続ける

フックのリスナーは対話と非対話の両方の`octomind run`セッションで起動し、セッション終了で停止します。通常の非対話の実行は、予約項目やバックグラウンドの作業がなくなると終了します。webhookのリクエストの間も生かすには`--daemon`を使います。プロセスが終了するとリスナーはなくなり、新しいHTTP接続はセッションに届かず失敗します。無人のフック駆動エージェントには`--daemon`を使ってください。

stdinがターミナルなら、デーモンは空の入力で開始してフックを待てます。TTYがなくパイプしたstdinもない場合は、すぐに`No input provided via stdin`で失敗します。そのため初期メッセージをパイプします：

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

## 受信イベントを観察する

`--format jsonl`モードでは、待機列から取り出した各フックのメッセージが、モデルの処理前に`injected`レコードを出します。クイックスタートのリクエストを読みやすく整形すると次のとおりです(実際のJSONLレコードは1行です)：

```json
{
  "type": "injected",
  "source_kind": "webhook",
  "source_label": "webhook my-hook",
  "content": "External event from my-hook:\nBuild 42 passed.\nPlease summarize this event.",
  "session_id": "my-agent"
}
```

未処理のinboxメッセージが複数あれば、1回のAIターンでまとめて処理することがあります。後段の利用側は、`"type":"injected"`と`"source_kind":"webhook"`でフック起点のターンとユーザーのターンを区別できます。

## イベントのアダプターを書く

これらのスクリプトは入力の形の例を定義し、下のローカルPOSTコマンドで示します。サービスのペイロードをこの形に合わせてください。Octomindは生の本文とメタデータを渡すだけで、サービス固有のイベントは解釈しません。各スクリプトを既存の`hooks/`ディレクトリに保存し、下の複数フックの設定で有効にします。

### Python：課題管理のアダプター

実行可能ファイルとして`./hooks/jira.py`に保存します。

```python
#!/usr/bin/env python3
"""Process the issue-event input shape documented below."""
import json
import os
import sys

payload = json.load(sys.stdin)
event = os.environ.get("HOOK_HEADER_X_ISSUE_EVENT", "")

if event == "issue_created":
    issue = payload["issue"]
    key = issue["key"]
    summary = issue["fields"]["summary"]
    description = issue["fields"].get("description", "No description")
    priority = (issue["fields"].get("priority") or {}).get("name", "Unspecified")
    assignee = (issue["fields"].get("assignee") or {}).get("displayName", "Unassigned")

    print(f"""New issue {key} ({priority}): {summary}
Assigned to: {assignee}

Description:
{description}

Please:
1. Analyze if this issue relates to any recent code changes
2. Identify the relevant source files
3. Suggest an implementation approach if it's a feature, or root cause if it's a bug""")

elif event == "issue_updated":
    changelog = payload.get("changelog", {}).get("items", [])
    status_change = next((c for c in changelog if c["field"] == "status"), None)
    if status_change and status_change["toString"] == "In Review":
        key = payload["issue"]["key"]
        print(f"Issue {key} moved to In Review. Please review the associated code changes.")
    else:
        sys.exit(0)  # Ignore other updates (empty stdout -> HTTP 204)
else:
    sys.exit(0)  # Ignore unknown events (empty stdout -> HTTP 204)
```

### Node.js：チャットのメンションのアダプター

実行可能ファイルとして`./hooks/slack.js`に保存します。

```javascript
#!/usr/bin/env node
const payload = JSON.parse(require('fs').readFileSync(0, 'utf8'));

// Only react to app mentions
if (payload.event?.type !== 'app_mention') {
  process.exit(0);
}

const user = payload.event.user;
const text = payload.event.text.replace(/<@[A-Z0-9]+>/g, '').trim();
const channel = payload.event.channel;

console.log(`Chat request from <@${user}> in #${channel}:

${text}

Summarize the request concisely. Do not send a reply to the chat service.`);
```

### Bash：pushイベントのアダプター

下の複数フックの設定用に、実行可能ファイルとして`./hooks/github-push.sh`に保存します。

```bash
#!/bin/bash
set -euo pipefail
# Requires jq. Minimal hook: extract essentials, let the AI figure out the rest

payload=$(cat)
branch=$(printf '%s' "$payload" | jq -r '.ref | sub("^refs/heads/"; "")')

# Only care about main and develop
case "$branch" in
  main|develop) ;;
  *) exit 0 ;;
esac

commits=$(printf '%s' "$payload" | jq -r '.commits[] | "- \(.message) (\(.author.name))"')
files=$(printf '%s' "$payload" | jq -r '.commits[] | (.added[]?, .modified[]?, .removed[]?)' | sort -u)

echo "Push to $branch:
$commits

Files changed:
$files

Review these changes for issues."
```

### Ruby：独自の監視アラート

実行可能ファイルとして`./hooks/alerts.rb`に保存します。

```ruby
#!/usr/bin/env ruby
require 'json'

payload = JSON.parse($stdin.read)
severity = payload['severity']
service = payload['service']
message = payload['message']
metrics = payload['metrics'] || {}

# Only alert on warning and critical
exit 0 unless %w[warning critical].include?(severity)

puts <<~MSG
  #{severity.upcase} alert from #{service}: #{message}

  Metrics: #{metrics.map { |k, v| "#{k}=#{v}" }.join(', ')}

  Please:
  1. Check the #{service} source code for potential causes
  2. Look at recent changes that might have caused this
  3. Suggest immediate mitigation steps
MSG
```

### Go：コンパイルしたデプロイのアダプター

次を`hooks/deploy.go`として保存します。Goのソースはshebangを持てないため、コンパイルしてできた実行ファイルをフックの`script`に指定します：

```bash
go build -o hooks/deploy hooks/deploy.go
```

```go
package main

import (
    "encoding/json"
    "fmt"
    "io"
    "os"
)

type DeployEvent struct {
    Environment string `json:"environment"`
    Version     string `json:"version"`
    Status      string `json:"status"`
    Services    []struct {
        Name   string `json:"name"`
        Health string `json:"health"`
    } `json:"services"`
}

func main() {
    data, err := io.ReadAll(os.Stdin)
    if err != nil {
        fmt.Fprintln(os.Stderr, err)
        os.Exit(1)
    }
    var event DeployEvent
    if err := json.Unmarshal(data, &event); err != nil {
        fmt.Fprintln(os.Stderr, err)
        os.Exit(1)
    }

    if event.Status != "completed" {
        return // Ignore incomplete deployments: empty stdout produces HTTP 204.
    }

    unhealthy := []string{}
    for _, s := range event.Services {
        if s.Health != "healthy" {
            unhealthy = append(unhealthy, s.Name)
        }
    }

    if len(unhealthy) > 0 {
        fmt.Printf("Deploy %s to %s completed but %d services unhealthy: %v\n",
            event.Version, event.Environment, len(unhealthy), unhealthy)
        fmt.Println("\nInvestigate the unhealthy services and suggest fixes.")
    } else {
        fmt.Printf("Deploy %s to %s successful. All %d services healthy.\n",
            event.Version, event.Environment, len(event.Services))
        fmt.Println("\nRun a quick smoke test on the key API endpoints.")
    }
}
```

## 複数のフックを実行する

Python、Node.js、Bash、Rubyの例にはそれぞれのインタープリターが必要で、Bashのアダプターには`jq`も必要です。開始する前にスクリプトを実行可能にします：

```bash
chmod +x hooks/jira.py hooks/slack.js hooks/github-push.sh hooks/alerts.rb
```

設定ディレクトリの`hooks.toml`に次の項目を追加します。各スクリプトパスは起動ディレクトリが基準です：

```toml
[[hooks]]
name = "github"
bind = "127.0.0.1:9001"
script = "./hooks/github-push.sh"
timeout = 30

[[hooks]]
name = "jira"
bind = "127.0.0.1:9002"
script = "./hooks/jira.py"
timeout = 30

[[hooks]]
name = "monitoring"
bind = "127.0.0.1:9003"
script = "./hooks/alerts.rb"
timeout = 15

[[hooks]]
name = "slack"
bind = "127.0.0.1:9004"
script = "./hooks/slack.js"
timeout = 10
```

```bash
printf '%s\n' 'Standby for adapter events.' | \
  octomind run --name ops-agent --daemon --format jsonl \
  --hook github \
  --hook jira \
  --hook monitoring \
  --hook slack
```

1つのAIエージェントに4つのイベント源があり、それぞれ自分の言語のスクリプトを持ちます。各フックは別々のポートにバインドします(`bind`アドレスは一意)。イベントは同じ会話に入り、通常のコンテキストと圧縮の上限に従います。スクリプトは並行実行されることがあります。副作用の直列化にHTTPの到着順を頼らないでください。

### 各アダプターを試す

bindアドレスにPOSTを送り、注入されたターンをセッションのJSONLストリームで確認します：

```bash
curl -X POST http://127.0.0.1:9001/ \
  -H 'Content-Type: application/json' \
  -d '{"ref":"refs/heads/main","commits":[{"message":"smoke test","author":{"name":"CI"},"modified":["README.md"]}]}'
```

他の3つのアダプターには対応する試験データを使います：

```bash
curl -i -X POST http://127.0.0.1:9002/ \
  -H 'Content-Type: application/json' -H 'X-Issue-Event: issue_created' \
  -d '{"issue":{"key":"APP-42","fields":{"summary":"Login fails","description":"Login returns 500","assignee":null}}}'
curl -i -X POST http://127.0.0.1:9004/ \
  -H 'Content-Type: application/json' \
  -d '{"event":{"type":"app_mention","user":"U42","channel":"C42","text":"Review the latest changes"}}'
curl -i -X POST http://127.0.0.1:9003/ \
  -H 'Content-Type: application/json' \
  -d '{"severity":"warning","service":"api","message":"Latency increased","metrics":{"p95_ms":800}}'
```

コンパイルしたGoのアダプターを使うには、その設定を追加して有効にします：

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 30
```

```bash
printf '%s\n' 'Standby for deployment events.' | \
  octomind run --name deploy-agent --daemon --format jsonl --hook deploy
```

```bash
curl -i -X POST http://127.0.0.1:9005/ \
  -H 'Content-Type: application/json' \
  -d '{"environment":"staging","version":"1.2.3","status":"completed","services":[{"name":"api","health":"unhealthy"}]}'
```

本文`ok`の`200`はスクリプトがメッセージを注入したことを示します。`204`は終了コード0でstdoutが空(除外)、`500`は0以外の終了か実行の失敗(エラーログを確認)です。エージェントの`--format jsonl`出力に、`source_kind`が`webhook`の`injected`レコードが表示されるはずです。

## スクリプトの設計パターン

### 早めに絞り込み、完結した依頼を出力する

イベントをきれいに無視するには、stdoutなしで0で終了します。診断のエラーはstderrに送り、stdoutはAIに処理させるメッセージ専用にします。pushイベントだけを受け付けるスクリプトは、本文を処理する前に次を置きます：

```bash
[ "${HOOK_HEADER_X_GITHUB_EVENT:-}" = "push" ] || exit 0
```

上のアダプターは、イベントの識別、関連する詳細、具体的な依頼を含めます。チャットのイベントを表示しても、そのチャットサービスには返信されません。必要なら必要なツールを設定し、送信を明示的に依頼してください。

### 出力前に署名を検証する

リスナー自体はリクエストを認証しません。`X-Hub-Signature-256`のSHA-256 HMACを使う取り決めのアダプターでは、この完全なPythonスクリプトは、シークレットがないか署名が不正な場合に失敗します。本文を一度だけ読み、そのバイト列そのものを検証してから解析します：

```python
#!/usr/bin/env python3
import hashlib
import hmac
import json
import os
import sys

secret = os.environ.get("WEBHOOK_SECRET")
if not secret:
    sys.exit("WEBHOOK_SECRET is required")
body = sys.stdin.buffer.read()
signature = os.environ.get("HOOK_HEADER_X_HUB_SIGNATURE_256", "")
expected = "sha256=" + hmac.new(secret.encode(), body, hashlib.sha256).hexdigest()
if not hmac.compare_digest(signature, expected):
    sys.exit("Invalid webhook signature")
payload = json.loads(body)
print(f"Verified event: {payload['message']}\nPlease summarize it.")
```

`hooks/signed.py`として保存して実行可能にし、共有する`WEBHOOK_SECRET`をOctomindプロセスに渡します。`WEBHOOK_SECRET`はこのスクリプトが定義するもので、Octomindの設定項目ではありません。ローカルの試験では、両方のターミナルで下の明示した試験用シークレットを使えます：

```bash
chmod +x hooks/signed.py
export WEBHOOK_SECRET='local-test-only'
```

```toml
[[hooks]]
name = "signed"
bind = "127.0.0.1:9006"
script = "./hooks/signed.py"
timeout = 30
```

```bash
printf '%s\n' 'Standby for signed events.' | \
  octomind run --name signed-agent --daemon --format jsonl --hook signed
```

送信側のターミナルで：

```bash
export WEBHOOK_SECRET='local-test-only'
body='{"message":"Build 42 passed"}'
signature=$(printf '%s' "$body" | python3 -c \
  'import hashlib,hmac,os,sys; print("sha256="+hmac.new(os.environ["WEBHOOK_SECRET"].encode(),sys.stdin.buffer.read(),hashlib.sha256).hexdigest())')
curl -i -X POST http://127.0.0.1:9006/ \
  -H 'Content-Type: application/json' \
  -H "X-Hub-Signature-256: $signature" --data-binary "$body"
```

### スクリプトの処理時間を延ばす

コンパイルしたデプロイのアダプターでは、必要なら既存の項目のタイムアウトを延ばします：

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 120
```

以前の`deploy`項目を置き換えてください。重複して追加しないでください。タイムアウトが対象にするのは、スクリプトのstdinへの書き込みと出力の待機で、AIの応答や前のHTTP本文のアップロードは含みません。期限が切れるとリスナーは`504`を返し、直接の子プロセスを終了させます。スクリプトが起動した子孫の後片付けは保証しません。

## よくある質問

**起動時に`No input provided via stdin`と出るのはなぜですか。** TTYのないデーモンの起動には、空でないパイプしたプロンプトが必要です。「始める」の完全なパイプ起動のコマンドを使ってください。

**待ち受けの前に起動が失敗したのはなぜですか。** 選んだフック名が存在し、スクリプトが実行可能で、インタープリターがインストール済みで、数値のbindアドレスが空いていることを確認してください。名前とbind文字列は設定内で一意である必要があります。

**リスナーが止まったのはなぜですか。** リスナーは`run`セッションと寿命を共にします。リクエストの間待つ必要がある無人のプロセスには`--daemon`を使ってください。対話の`run --hook`もプロンプトで待てます。通常の非対話の実行は、未処理の予約とバックグラウンド作業がなくなると終了することがあります。

**curlにAIの応答がないのはなぜですか。** HTTP応答はスクリプトの実行とinboxへの挿入を確認するものです。セッションの出力を読んでください。フックのスクリプトはHTTPの応答本文や状態を自分では選べません。

**イベントが飛ばされた、または拒否されたのはなぜですか。** 空や空白だけのstdoutで終了コード0なら`204`です。0以外の終了は`500`でstderrをログに出します。不正なJSONはスクリプト側の責任です。リスナー単位の再送の重複排除はありません。送信元が再試行する場合はアダプターで実装してください。

クイックスタートのフックで、除外とPOSTのみのルールを試します：

```bash
curl -i -X POST http://127.0.0.1:9876/events --data-binary ''
curl -i http://127.0.0.1:9876/events
```

そのリスナーが動いていれば、それぞれ`204`と`405`を返します。

## リスナーのリファレンス

**呼び出し元に返すHTTP状態コード：**

| 状況 | 状態 | 注入 |
|---|---|---|
| POST以外のメソッド | `405 Method Not Allowed` | なし(スクリプトは実行しない) |
| 本文を読めない | `400 Bad Request` | なし |
| 終了コード0でstdoutが空でない | `200 OK`(本文`ok`) | あり |
| 終了コード0でstdoutが空か空白だけ | `204 No Content` | なし(飛ばす) |
| 0以外の終了、起動失敗、出力のIOエラー | `500 Internal Server Error` | なし。0以外の終了はstderrを、他の失敗はそのエラーをログに出す |
| `timeout`より長く実行 | `504 Gateway Timeout` | なし |

### リクエストの環境

スクリプトはOctomindプロセスの環境に加えて、次のリクエストごとの変数を受け取ります：

| 変数 | 例 | 説明 |
|----------|---------|-------------|
| `HOOK_NAME` | `jira-webhook` | 起動したフック |
| `HOOK_METHOD` | `POST` | HTTPメソッド |
| `HOOK_PATH` | `/webhook/jira` | リクエストのパス |
| `HOOK_QUERY` | `token=abc` | クエリ文字列 |
| `HOOK_CONTENT_TYPE` | `application/json` | Content-Typeヘッダー |
| `HOOK_SESSION` | `my-agent` | セッション名 |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` | 任意のヘッダーを`HOOK_HEADER_*`として |

これらを使って、1つのスクリプトでイベントの種類を振り分け、署名を検証し、送信元で絞り込みます。

ヘッダー名は大文字になり、ハイフンはアンダースコアになります。`X-Issue-Event`は`HOOK_HEADER_X_ISSUE_EVENT`です。テキストとして表せるヘッダー値だけをexportします。どのPOSTパスも受け付けます。振り分けが必要ならスクリプトで`HOOK_PATH`と`HOOK_QUERY`を使ってください。`0.0.0.0`はすべてのIPv4インターフェースにバインドします。例はローカルの呼び出し元向けにloopbackにバインドしています。

実装：[HTTPリスナーとスクリプトの実行](../../src/session/webhook_listener.rs)、[設定の検証](../../src/config/validation.rs)、[CLIセッションのライフサイクル](../../src/session/chat/session/main_loop.rs)。

## 関連項目

- [デーモンとフック](../integration/03-daemon-and-hooks.ja.md)
- [イベント駆動エージェント](02-event-driven-agent.ja.md)
- [ガードレール](../usage/18-guardrails.ja.md)
- [環境変数](../reference/04-environment-variables.ja.md)
