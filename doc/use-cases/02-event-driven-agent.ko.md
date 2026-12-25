# 이벤트 기반 웹훅: GitHub 이벤트로 AI 에이전트 실행

GitHub 웹훅 같은 외부 HTTP 이벤트를 AI 에이전트를 실행하는 영속 Octomind 세션에 연결하는 가이드입니다. 웹훅 스크립트, 데몬
시작, 수동 메시지, 전달 문제 해결을 다룹니다.

## 시작하기

셸 예에는 Bash, `jq`, 설치·인증한 Octomind가 필요합니다. 에이전트가 살펴볼 체크아웃에서 시작하십시오. 웹훅 수신은 그
체크아웃을 fetch하거나 갱신하지 않습니다.

### 아키텍처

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

**inbox**는 처리를 기다리는 이벤트를 담는 데몬의 대기열입니다. 훅 스크립트가 비어 있지 않은 출력으로 0 종료하면 그 stdout이 세션에 **다음
사용자 메시지**로 추가됩니다. 대화형으로 입력한 것처럼 AI가 다음 턴에 응답합니다. 데몬은 각 외부 이벤트가 대기열 앞에
도달하면 별도 사용자 턴으로 처리합니다.

## 훅 스크립트 작성

체크아웃에 아래 내용의 `hooks/github-push.sh`를 만듭니다.

```bash
mkdir -p hooks
```

무슨 일이 일어날지는 스크립트의 **종료 코드**가 결정합니다.

- **비어 있지 않은 stdout으로 exit 0** — 다듬은 stdout을 다음 사용자 메시지로 주입합니다(리스너는 `200
  ok` 응답).
- **빈 stdout으로 exit 0** — 아무것도 주입하지 않으며 리스너는 `204 No Content`를 응답합니다.
- **0이 아닌 종료** — 아무것도 주입하지 않으며 리스너는 `500`을 응답하고 스크립트 stderr를 error 수준으로 로그합니다.

의도적으로 무시하는 이벤트는 아무것도 출력하지 않고 `0`으로 종료해 발신자가 `204`를 받게 하십시오. 0이 아닌 종료는 실제
스크립트 실패에만 쓰십시오. `500`을 반환하며 발신자의 재시도나 알림 정책을 일으킬 수 있습니다.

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

실행 가능하게 만듭니다.

```bash
chmod +x ./hooks/github-push.sh
```

## 훅 설정

Octomind 설정 디렉터리의 `.toml` 파일에 이 블록을 추가합니다. 재정의하면 `$OCTOMIND_DATA_DIR/config`, 아니면
Linux/macOS는 `~/.local/share/octomind/config`, Windows는 `%LOCALAPPDATA%/octomind/config`입니다. 상대 스크립트 경로는
프로세스 작업 디렉터리 기준입니다.

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/github-push.sh"
timeout = 30
```

각 훅에는 **고유한 `name`** 과 **고유한 `bind` 주소**가 필요합니다. `bind`는 숫자 IP와 포트(예:
`127.0.0.1:9876`), `script`는 비어 있지 않아야 하고, `timeout`은 1에서 3600초(기본 30)여야 합니다. Octomind는 시작 시
검증하며 규칙을 어기면 실행을 거부합니다. 활성화한 스크립트는 존재하는 파일이어야 하고 Unix에서는 실행 가능해야 합니다.

## 데몬 시작

```bash
printf 'Wait for events and review the local checkout when requested.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl --hook github-push
```

`--daemon`은 inbox 작업을 기다리는 비대화형 세션을 유지합니다. 기계 판독 출력은 `--format jsonl`을 쓰십시오. 터미널
stdin이면 초기 프롬프트를 생략할 수 있고, 비터미널 stdin(`/dev/null` 포함)이면 위처럼 비어 있지 않은 프롬프트가 필요합니다.
`--name`은 선택이지만 발신자에게 예측 가능한 세션 이름을 주며, 재사용하면 기존 기록을 재개합니다.

## 이벤트 전달

다른 터미널에서 이 로컬 픽스처를 보냅니다. `200` 응답은 AI 리뷰 완료가 아니라 대기열 접수 확인입니다.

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

리스너는 일반 HTTP POST 처리를 구현합니다. 웹훅 서명을 검증하거나 TLS를 제공하지 않습니다. 외부 발신자에는 인증과 TLS를
ingress 프록시에 두고 검증한 요청을 이 loopback 리스너로 전달하십시오. 발신자 검증을 구현하면 스크립트가 요청 헤더를
받습니다.

### 여러 Hook

`--hook`을 반복해 설정한 여러 훅을 활성화할 수 있습니다. 예를 들어 같은 스크립트를 쓰는 두 번째 리스너를 추가합니다(위의
`github-push` 블록은 한 번만 둡니다).

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/github-push.sh"
timeout = 15
```

둘 다 9876 포트의 리스너를 활성화하므로, 대체 데몬을 시작하기 전에 첫 데몬을 멈추십시오.

```bash
printf 'Wait for push events.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl \
      --hook github-push --hook github-push-secondary
```

### 메시지 수동 주입

웹훅 외에 메시지를 직접 주입할 수 있습니다.

```bash
echo "Summarize what happened in the last hour" | octomind send --name code-monitor
```

`octomind send`는 세션별 Unix 소켓(`<run_dir>/<stem>.sock`, 긴 이름은 줄여 해시)이나 Windows의 named pipe
(`\\.\pipe\octomind-<name>`)로 실행 중 세션에 연결합니다. **그 이름의 데몬/세션이 살아 있을 때만** 작동하며, 실행 중
세션이 없으면 `no running session named '<name>'`으로 실패합니다. 메시지는 비어 있으면 안 되며, `send`는 성공 시 `ok`,
아니면 오류 문자열을 읽어 옵니다. (stdin 파이프 대신 메시지를 인수로 넘길 수 있습니다.) CLI는 AI 응답이 아니라 전송 확인을 출력합니다.

```bash
octomind send --name code-monitor 'Summarize the events received so far.'
```

Unix에서 `run_dir`은 설정돼 있으면 `$XDG_RUNTIME_DIR/octomind`, 아니면 시스템 임시 디렉터리의 `octomind-<uid>`입니다.
호스트 로컬이며 `OCTOMIND_DATA_DIR` 아래가 아닙니다.

### 백그라운드 작업에 반응

백그라운드 에이전트와 tap 결과도 inbox로 옵니다. [멀티 에이전트 위임](05-multi-agent-delegation.ko.md)을 참고하십시오. 이 결과는 시스템이 관리하는 이어 실행이며 한 번에 묶여 처리될 수 있습니다. 웹훅과 `send`는 별도 사용자 턴입니다. JSONL은 inbox 메시지마다
`source_kind`, `source_label`, `content`, `session_id`가 있는 `injected` 이벤트를 냅니다.

## 자주 묻는 질문

- **시작이 왜 입력이 없다고 하나요?** stdin이 터미널이 아니면 위의 파이프 시작 프롬프트를 쓰십시오.
- **훅이 왜 수신 전에 실패하나요?** 선택한 훅이 존재하는지, 스크립트가 실행 가능한지, 포트가 비었는지 확인하십시오.
  `--hook`이 지목한 훅만 활성화합니다.
- **리뷰 전에 왜 HTTP 200이 왔나요?** 스크립트 출력이 메모리 inbox에 들어갔다는 확인입니다. 전달이 영구히 보장된다는 확인이나 AI 완료 신호가 아니며, inbox에서 대기 중인 메시지는 프로세스가 종료되면 사라집니다.
- **데몬은 살아 있는데 턴이 왜 실패했나요?** 데몬은 API 응답 실패를 로그하고 계속 수신하며, 일회성 실행은 그 오류를
  반환합니다. 설정이나 준비 오류는 여전히 데몬을 종료시킬 수 있습니다.
- **바뀐 파일은 어디 있나요?** 에이전트는 설정한 도구로 로컬 체크아웃을 사용할 수 있습니다. 예제 웹훅은 메타데이터만
  공급하며 소스 파일을 동기화하지 않습니다.

## Hook 스크립트 환경

스크립트는 환경 변수로 요청 정보를 받습니다.

| 변수 | 예 |
|----------|---------|
| `HOOK_NAME` | `github-push` |
| `HOOK_METHOD` | `POST` |
| `HOOK_PATH` | `/`(발신자가 POST한 경로) |
| `HOOK_QUERY` | `repo=foo&action=push`(원시 URL 쿼리 문자열, 없으면 빔) |
| `HOOK_CONTENT_TYPE` | `application/json` |
| `HOOK_SESSION` | `code-monitor` |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` |

리스너는 모든 경로를 받으며 메서드가 `POST`이기만 하면 되므로, `HOOK_PATH`는 발신자가 쓴 URL을 반영합니다. 텍스트로
디코드할 수 있는 값의 모든 요청 헤더도 `HOOK_HEADER_<NAME>`(대문자, 대시는 밑줄)으로 노출합니다.

이를 이용해 스크립트 하나에서 이벤트 유형을 라우팅합니다.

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

## HTTP 응답

리스너는 웹훅 발신자가 재시도와 상태 로직에 쓸 수 있는 상태 코드를 반환합니다.

| 상태 | 의미 |
|--------|---------|
| `200` | 스크립트가 출력과 함께 0 종료. 메시지 주입(본문 `ok`) |
| `204` | 스크립트가 빈 출력으로 0 종료. 주입 없음 |
| `400` | 요청 본문을 읽을 수 없음 |
| `405` | 요청이 `POST`가 아님 |
| `413` | 요청 본문이 10 MiB 초과. 스크립트를 실행하지 않음 |
| `500` | 스크립트가 0이 아닌 코드로 종료, 생성 실패나 IO 오류 |
| `504` | 스크립트가 `timeout` 초과 |

0이 아닌 스크립트 종료는 발신자에게 `500`(본문 `Script error (exit N)`)을 반환하고 stderr를 error 수준으로 로그합니다.
그러므로 웹훅 제공업체에서 보이는 500은 보통 Octomind가 내려간 것이 아니라 훅 스크립트가 실패했거나 의도적으로 중단한
것입니다.

## 함께 보기

- [CLI 레퍼런스](../reference/01-cli-reference.ko.md)
- [커스텀 훅](09-custom-hooks.ko.md)
- [멀티 에이전트 위임](05-multi-agent-delegation.ko.md)
