# 커스텀 훅: AI 에이전트용 웹훅 스크립트

스크립트 기반 HTTP 리스너로 외부 이벤트를 커스텀 웹훅 훅을 통해 실행 중 Octomind 세션의 메시지로 바꿉니다. 커스텀 연동을
만드는 사용자를 위한 가이드이며 설정, 실행 스크립트, 요청 메타데이터, 문제 해결을 다룹니다.

> **`[[hooks]]`와 `[[hook]]`은 서로 다른 시스템입니다.** 이 문서는 **HTTP 웹훅 훅**(메인 설정의 복수형 `[[hooks]]`)을 다룹니다. 외부 POST 요청이 스크립트를 실행하고, **비어 있지 않은 stdout으로 exit 0**이면 출력을 세션에 주입합니다. 가드레일의 `[[hook]]`(단수, `.agents/guardrails.toml`)과는 무관합니다. 그것은 도구 결과 후에 실행하며 규칙이 **반대**입니다. **비어 있지 않은 stdout으로 0이 아닌 종료**가 stdout을 주입합니다. 도구 결과 후 정책 훅은 [가드레일](../usage/18-guardrails.ko.md)을 참고하십시오. 이 페이지는 웹훅 리스너만 다룹니다.

## 시작하기

아래 셸 예는 Unix 계열 시스템과 설치·설정한 Octomind를 가정합니다. 프로젝트에 최소 실행 스크립트를 만듭니다.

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

Octomind 설정 디렉터리의 `hooks.toml`에 이를 추가합니다. macOS/Linux 기본 디렉터리는 `~/.local/share/octomind/config`,
Windows는 `%LOCALAPPDATA%/octomind/config`입니다. `OCTOMIND_DATA_DIR`이 설정되면 그 `config` 하위 디렉터리를 씁니다.
`OCTOMIND_CONFIG_PATH`가 설정되면 선택한 설정 파일 옆에 `hooks.toml`을 두십시오.

```toml
[[hooks]]
name = "my-hook"
bind = "127.0.0.1:9876"
script = "./hooks/my-hook.sh"
timeout = 30
```

`hooks/`가 있는 프로젝트 디렉터리에서 시작합니다. 상대 스크립트 경로는 Octomind 프로세스의 작업 디렉터리 기준입니다.
서비스가 다른 곳에서 시작하면 절대 경로를 쓰십시오.

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

다른 터미널에서 이벤트를 보냅니다.

```bash
curl -i -X POST http://127.0.0.1:9876/events \
  -H 'Content-Type: text/plain' \
  --data-binary 'Build 42 passed.'
```

본문 `ok`와 HTTP `200`을 기대합니다. 스크립트 출력이 대기열에 들어갔다는 확인이며 AI 처리가 끝났다는 뜻이 아닙니다. 실행
중 세션에서 응답을 지켜보십시오.

## 훅 설정과 활성화

훅은 HTTP 리스너, 실행 스크립트, 세션 inbox입니다. 요청마다 이 경로를 따릅니다.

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

HTTP 요청부터 AI가 보는 것까지 전부 직접 제어합니다.

**리스너는 POST만 받습니다.** GET, PUT 등 다른 메서드는 `405 Method Not Allowed`를 반환하며 스크립트를 실행하지 않습니다.
스크립트는 응답 본문을 정할 수 없고 stdout은 세션 inbox로 갑니다. 이벤트 출처가 challenge 응답을 요구하면, Octomind로
전달하기 전에 어댑터나 프록시에서 처리하십시오.

### 설정 필드

| 필드 | 필수/기본값 | 의미 |
|---|---|---|
| `name` | 필수 | `--hook`으로 고르는 고유 식별자 |
| `bind` | 필수 | 숫자 IP 주소와 포트(예: `127.0.0.1:9876`). 호스트 이름 아님 |
| `script` | 필수 | 실행 파일 경로. 셸 명령 파서 없이 직접 호출 |
| `timeout` | `30`초 | 스크립트 실행 한도. 범위 `1`–`3600` |

설정 로드는 모든 설정 훅에 대해 비어 있지 않은 필드, 고유한 훅 이름과 bind 문자열, 주소 문법, timeout 범위를
검증합니다. 선택한 훅이 바인드하기 전에 시작 시 스크립트가 존재하는 일반 파일인지 확인하며, Unix는 실행 비트도 요구합니다.
선택하지 않은 훅은 이 파일 시스템 확인을 거치지 않습니다.

`octomind run --hook NAME`으로 활성화하고 여러 개는 `--hook`을 반복합니다. `run`만 이 플래그가 있고 HTTP 웹훅 리스너를
시작합니다.

### 리스너 유지

훅 리스너는 대화형과 비대화형 `octomind run` 세션 모두에서 시작하고 세션이 끝나면 멈춥니다. 일반 비대화형 실행은 예약
항목이나 백그라운드 작업이 남지 않으면 종료합니다. 웹훅 요청 사이에 살려 두려면 `--daemon`을 쓰십시오. 프로세스가 끝나면
리스너가 사라지고 새 HTTP 연결은 세션에 도달하지 않고 실패합니다. 무인 훅 구동 에이전트에는 `--daemon`을 쓰십시오.

stdin이 터미널이면 데몬은 빈 입력으로 시작해 훅을 기다리며 대기할 수 있습니다. TTY도 파이프 stdin도 **없으면** 실행은 바로
`No input provided via stdin`으로 실패합니다. 그러므로 초기 메시지를 파이프하십시오.

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

## 들어오는 이벤트 관찰

`--format jsonl` 모드에서는 대기열에서 꺼낸 각 훅 메시지가 모델 처리 전에 `injected` 레코드를 냅니다. 빠른 시작 요청의
경우, 읽기 좋게 서식화한 것입니다(실제 JSONL 레코드는 한 줄).

```json
{
  "type": "injected",
  "source_kind": "webhook",
  "source_label": "webhook my-hook",
  "content": "External event from my-hook:\nBuild 42 passed.\nPlease summarize this event.",
  "session_id": "my-agent"
}
```

대기 inbox 메시지 여러 개를 AI 턴 하나에서 함께 처리할 수 있습니다. 출력을 받아 처리하는 프로그램은 `"type":"injected"`와
`"source_kind":"webhook"`을 맞춰 훅 구동 턴을 사용자 턴과 구분할 수 있습니다.

## 이벤트 어댑터 작성

이 스크립트들은 아래 로컬 POST 명령이 보여 주는 예시 입력 형태를 정의합니다. 서비스 페이로드를 그 형태에 맞추십시오.
Octomind는 서비스별 이벤트를 해석하지 않고 원시 본문과 메타데이터를 공급합니다. 각 스크립트를 기존 `hooks/` 디렉터리에
저장한 뒤 아래 여러 훅 설정으로 활성화합니다.

### Python: 이슈 트래커 어댑터

`./hooks/jira.py`로 실행 가능하게 저장합니다.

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

### Node.js: 채팅 멘션 어댑터

`./hooks/slack.js`로 실행 가능하게 저장합니다.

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

### Bash: Push 이벤트 어댑터

아래 여러 훅 설정용으로 `./hooks/github-push.sh`에 실행 가능하게 저장합니다.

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

### Ruby: 커스텀 모니터링 알림

`./hooks/alerts.rb`로 실행 가능하게 저장합니다.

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

### Go: 컴파일한 배포 어댑터

다음을 `hooks/deploy.go`로 저장합니다. Go 소스에는 shebang을 둘 수 없으므로 컴파일해, 생성된 실행 파일을 훅의
`script`로 설정하십시오.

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

## 여러 훅 실행

Python, Node.js, Bash, Ruby 예는 각 인터프리터가 필요하며, Bash 어댑터는 `jq`도 필요합니다. 시작 전에 스크립트를 실행
가능하게 표시합니다.

```bash
chmod +x hooks/jira.py hooks/slack.js hooks/github-push.sh hooks/alerts.rb
```

설정 디렉터리의 `hooks.toml`에 이 항목들을 추가합니다. 각 스크립트 경로는 실행 디렉터리 상대입니다.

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

AI 에이전트 하나가 이벤트 출처 네 곳을 처리하며, 출처마다 각자의 언어로 작성한 스크립트를 씁니다. 각 훅은 별도 포트에 바인드합니다(`bind` 주소는
고유해야 함). 이벤트는 같은 대화에 들어가며 일반 컨텍스트·압축 한도를 받습니다. 스크립트는 동시에 실행할 수 있으므로, HTTP
도착 순서로 부수 효과가 직렬화된다고 기대하지 마십시오.

### 어댑터별 시험

bind 주소에 POST를 보내고 세션의 JSONL 스트림에서 주입 턴을 지켜보십시오.

```bash
curl -X POST http://127.0.0.1:9001/ \
  -H 'Content-Type: application/json' \
  -d '{"ref":"refs/heads/main","commits":[{"message":"smoke test","author":{"name":"CI"},"modified":["README.md"]}]}'
```

나머지 세 어댑터에는 대응 픽스처를 쓰십시오.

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

컴파일한 Go 어댑터를 쓰려면 설정을 추가하고 활성화합니다.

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

본문 `ok`와 `200`은 스크립트가 메시지를 주입했다는 뜻, `204`는 빈 stdout으로 0 종료(걸러짐), `500`은 0이 아닌 종료나
실행 실패(error 로그 확인)입니다. 에이전트의 `--format jsonl` 출력에서 `source_kind`가 `webhook`인 `injected`
레코드를 보아야 합니다.

## 스크립트 설계 패턴

### 일찍 거르고 완결된 요청 출력

이벤트를 깨끗이 무시하려면 stdout 없이 0으로 종료하십시오. 진단 오류는 stderr로 보내고, stdout은 AI가 처리할 메시지에만
쓰십시오. push 이벤트만 받는 스크립트는 본문 처리 전에 이것을 두십시오.

```bash
[ "${HOOK_HEADER_X_GITHUB_EVENT:-}" = "push" ] || exit 0
```

위 어댑터는 이벤트 종류, 관련 세부, 구체적 요청을 담습니다. 채팅 이벤트를 출력한다고 그 채팅 서비스에 답을 보내지는 않습니다.
필요하면 필요한 도구를 설정하고 전달을 명시적으로 요청하십시오.

### 출력 전에 서명 검증

리스너는 요청을 스스로 인증하지 않습니다. 규약이 `X-Hub-Signature-256`의 SHA-256 HMAC인 어댑터라면, 이 완전한 Python
스크립트는 비밀이 없거나 서명이 잘못되면 실패합니다. 본문을 한 번 읽고 그 바이트 그대로 검증한 뒤 파싱합니다.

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

`hooks/signed.py`로 저장해 실행 가능하게 하고, 공유 `WEBHOOK_SECRET`을 Octomind 프로세스에 공급하십시오.
`WEBHOOK_SECRET`은 Octomind 설정 필드가 아니라 이 스크립트가 정의합니다. 로컬 시험은 두 터미널에서 아래 명시 시험 비밀을
쓸 수 있습니다.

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

보내는 터미널에서:

```bash
export WEBHOOK_SECRET='local-test-only'
body='{"message":"Build 42 passed"}'
signature=$(printf '%s' "$body" | python3 -c \
  'import hashlib,hmac,os,sys; print("sha256="+hmac.new(os.environ["WEBHOOK_SECRET"].encode(),sys.stdin.buffer.read(),hashlib.sha256).hexdigest())')
curl -i -X POST http://127.0.0.1:9006/ \
  -H 'Content-Type: application/json' \
  -H "X-Hub-Signature-256: $signature" --data-binary "$body"
```

### 스크립트 처리 시간 늘리기

컴파일한 배포 어댑터는 필요하면 기존 항목의 timeout을 늘리십시오.

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 120
```

앞의 `deploy` 항목을 대체하고 중복 추가하지 마십시오. timeout은 스크립트 stdin 쓰기와 출력 대기를 포함하며, AI 응답이나
선행 HTTP 본문 업로드는 아닙니다. 만료 시 리스너는 `504`를 반환하고 직접 자식 프로세스를 종료합니다. 스크립트가 띄운
후손의 정리는 보장하지 않습니다.

## 자주 묻는 질문

**시작이 왜 `No input provided via stdin`이라고 하나요?** 비TTY 데몬 시작에는 비어 있지 않은 파이프 프롬프트가 필요합니다.
시작하기의 완전한 파이프 시작 명령을 쓰십시오.

**왜 수신 전에 시작이 실패했나요?** 선택한 훅 이름이 있는지, 스크립트가 실행 가능한지, 인터프리터가 설치됐는지, 숫자 bind
주소가 비었는지 확인하십시오. 설정의 이름과 bind 문자열은 고유해야 합니다.

**리스너가 왜 멈췄나요?** 리스너는 `run` 세션이 살아 있는 동안만 동작합니다. 요청 사이에 기다려야 하는 무인 프로세스에는 `--daemon`을
쓰십시오. 대화형 `run --hook`도 프롬프트에서 기다릴 수 있습니다. 일반 비대화형 실행은 대기 예약과 백그라운드 작업이 소진되면
종료할 수 있습니다.

**curl에 왜 AI 응답이 없나요?** HTTP 응답은 스크립트 실행과 inbox 삽입을 확인합니다. 세션 출력을 읽으십시오. 훅 스크립트는
HTTP 응답 본문이나 상태를 고를 수 없습니다.

**이벤트가 왜 건너뛰어지거나 거부됐나요?** 빈/공백뿐인 stdout과 0 종료는 `204`입니다. 0이 아닌 종료는 `500`이며 stderr를
로그합니다. 잘못된 JSON은 스크립트의 책임입니다. 리스너 수준의 재전송 중복 제거는 없으니, 발신자가 재시도하면 어댑터에서
구현하십시오.

빠른 시작 훅으로 필터링과 POST 전용 규칙을 시험합니다.

```bash
curl -i -X POST http://127.0.0.1:9876/events --data-binary ''
curl -i http://127.0.0.1:9876/events
```

리스너가 실행 중이면 각각 `204`와 `405`를 반환합니다.

## 리스너 레퍼런스

**호출자에게 반환하는 HTTP 상태 코드:**

| 상황 | 상태 | 주입? |
|---|---|---|
| POST 아닌 메서드 | `405 Method Not Allowed` | 아니요 — 스크립트 실행 안 함 |
| 본문을 읽을 수 없음 | `400 Bad Request` | 아니요 |
| 스크립트 exit 0, 비어 있지 않은 stdout | `200 OK`(본문 `ok`) | 예 |
| 스크립트 exit 0, 빈/공백 stdout | `204 No Content` | 아니요 — 건너뜀 |
| 0이 아닌 종료 / 생성 실패 / 출력 IO 오류 | `500 Internal Server Error` | 아니요. 0이 아닌 종료는 stderr, 다른 실패는 오류를 로그 |
| 스크립트가 `timeout`보다 오래 실행 | `504 Gateway Timeout` | 아니요 |

### 요청 환경

스크립트는 Octomind 프로세스 환경에 더해 다음 요청별 변수를 상속합니다.

| 변수 | 예 | 설명 |
|----------|---------|-------------|
| `HOOK_NAME` | `jira-webhook` | 발동한 훅 |
| `HOOK_METHOD` | `POST` | HTTP 메서드 |
| `HOOK_PATH` | `/webhook/jira` | 요청 경로 |
| `HOOK_QUERY` | `token=abc` | 쿼리 문자열 |
| `HOOK_CONTENT_TYPE` | `application/json` | Content-Type 헤더 |
| `HOOK_SESSION` | `my-agent` | 세션 이름 |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` | 모든 헤더를 `HOOK_HEADER_*`로 |

스크립트 하나에서 이벤트 유형을 라우팅하거나, 서명을 검증하거나, 출처로 거를 때 씁니다.

헤더 이름은 대문자로 바꾸고 하이픈은 밑줄이 됩니다: `X-Issue-Event`는 `HOOK_HEADER_X_ISSUE_EVENT`입니다. 텍스트로 표현할
수 있는 헤더 값만 내보냅니다. 모든 POST 경로를 받으며, 라우팅이 필요하면 `HOOK_PATH`와 `HOOK_QUERY`를 쓰십시오.
`0.0.0.0`은 모든 IPv4 인터페이스에 바인드합니다. 예는 로컬 호출자를 위해 loopback에 바인드합니다.

구현: [HTTP 리스너와 스크립트 실행](../../src/session/webhook_listener.rs),
[설정 검증](../../src/config/validation.rs), [CLI 세션 수명 주기](../../src/session/chat/session/main_loop.rs).

## 함께 보기

- [데몬과 훅](../integration/03-daemon-and-hooks.ko.md)
- [이벤트 기반 에이전트](02-event-driven-agent.ko.md)
- [가드레일](../usage/18-guardrails.ko.md)
- [환경 변수](../reference/04-environment-variables.ko.md)
