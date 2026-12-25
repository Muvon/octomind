# 데몬 모드와 웹훅 훅: 백그라운드 AI 에이전트 실행

Octomind를 외부 이벤트에 반응하는 상주 데몬 세션으로 실행하고, `octomind send`나 HTTP 웹훅 훅으로 작업을 대기열에
넣습니다. 자동화를 만드는 사람을 위한 가이드입니다.

## 데몬 모드

터미널에서, 처리를 마친 뒤에도 살아서 주입 메시지를 받는 세션을 시작합니다.

```bash
octomind run --name ci-watcher --daemon --format jsonl
```

| 플래그 | 용도 |
|------|---------|
| `--name` | 선택 사항. 없으면 세션에 자동 생성 이름이 붙습니다. `octomind send`로 메시지를 주입하려면 고정 이름을 주십시오. |
| `--daemon` | 첫 턴 뒤에도 세션을 유지하고 주입 메시지를 기다립니다. |
| `--format <plain\|jsonl>` | stdin이 터미널일 때 비대화형 출력을 선택합니다. 프로그램에서 출력을 받을 때는 `jsonl`을 권장하며 `plain`도 됩니다. |
| `--hook <NAME>` | 설정한 웹훅 리스너를 활성화합니다. 반복 가능. |

`--daemon`은 비대화형 루프에서 효력이 있습니다. `--format` 값을 주거나 stdin이 TTY가 아니면 세션은
비대화형입니다. 따라서 터미널에서는 `--format plain`이나 `--format jsonl`을 지정하십시오. stdin을 파이프로 넘기면
`--format`은 선택 사항입니다.

파이프라인, 서비스, 백그라운드 셸 작업에서는 비어 있지 않은 초기 프롬프트를 주십시오. 프로세스는 리스너를 시작하기
전에 stdin을 EOF까지 읽으며, `/dev/null`과 빈 파이프는 `--daemon`이어도 실패합니다. `--daemon`은 프로세스를 살려
두지만 터미널에서 분리하지는 않습니다.

```bash
printf '%s\n' 'Wait for CI events and summarize each event.' | \
  octomind run --name ci-watcher --daemon --format jsonl >ci-watcher.jsonl 2>ci-watcher.log &
ci_watcher_pid=$!
```

백그라운드 프로세스를 다 썼으면 같은 셸에서 중지합니다.

```bash
kill -TERM "$ci_watcher_pid"
```

Unix에서 SIGTERM은 MCP 서버를 정리하고 상태 130으로 종료합니다. 이는 현재 AI 턴을 마치라는 요청이 아니라 프로세스
종료이며, 다음 바인드에서 정리할 IPC 파일이 남을 수 있습니다.

`--daemon`이 없어도 비대화형 실행은 대기 중인 스케줄, 타임아웃이 있는 모니터, 분리 셸 작업, tap 실행을 기다리고
그것들이 끝나면 종료합니다. 영구(persistent) 모니터는 기다리지 않습니다. `--daemon`을 쓰면 모델 호출 실패는
보고하고 데몬은 계속 수신하지만, 시작 오류와 일부 다른 오류는 여전히 프로세스를 종료시킵니다.

### 그 밖의 장시간 백그라운드 세션

`octomind run --daemon`이 유일한 장시간 실행 진입점은 아닙니다. `octomind server`(WebSocket)와 `octomind acp`도 상주 세션을
실행합니다. 다만 접근 방식이 다릅니다.

- **`octomind server`** — WebSocket 서버([WebSocket 서버](01-websocket-server.ko.md) 참고). 클라이언트는 WebSocket
  연결로 메시지를 보냅니다. 주입 소켓과 `--hook` 지원은 없습니다.

- **`octomind acp`** — Agent Client Protocol 브리지. ACP 클라이언트가 stdio로 세션을 구동합니다. `octomind acp`에는
  `--hook` 플래그가 없고 `octomind send` 소켓도 노출하지 않습니다.

모든 진입점은 같은 내부 메시지 큐를 사용하지만, 외부 `octomind send`와 아래의 `--hook` 웹훅 리스너는
`octomind run`만 바인드합니다.

Unix에서는 실행 중인 프로세스가 Octomind 0.80.2 이상인지 확인하십시오. 이전 버전은 SIGHUP에 종료될 수 있습니다.
설정을 저장한 뒤 데몬 프로세스에 `kill -HUP <pid>`를 보냅니다. 데몬과 진행 중인 턴은 계속 실행되고, 다음 inbox 턴은
수락된 변경을 사용합니다. 거부된 다시 로드는 마지막으로 수락한 설정을 유지하며, 웹훅 정의(`[[hooks]]`) 변경은
재시작이 필요합니다. [설정 다시 로드](../usage/03-configuration.ko.md#실행-중인-프로세스-다시-로드unix)를 참고하십시오.

### 메시지 보내기

실행 중인 세션에 이름으로 메시지를 주입합니다. 인수로 넘기거나 stdin으로 파이프합니다.

```bash
# As an argument
octomind send --name ci-watcher "Check the build status"

# Or piped from stdin
echo "Check the build status" | octomind send --name ci-watcher
```

전송 성공은 메시지가 큐에 들어갔다는 뜻이지 AI가 답했다는 뜻이 아닙니다. 응답은 데몬 출력에서 읽으십시오.
리스너는 성공하면 `ok\n`, 실패하면 `error: ...\n`을 응답으로 보내며, `send`는 오류 시 0이 아닌 코드로 종료합니다.
그 이름의 세션이 실행 중이 아니면 `send`는 즉시 실패합니다. 오류의 엔드포인트는 런타임 디렉터리와 사용자 ID에 따라
다릅니다.

```text
no running session named 'ci-watcher' (socket not found at "/tmp/octomind-1000/ci-watcher.sock")
```

### IPC 엔드포인트

실행 중인 각 세션은 `octomind send`가 연결하는 이름별 IPC 엔드포인트 하나를 노출합니다.

| 플랫폼 | 엔드포인트 | 추가 |
|----------|----------|-------|
| Unix (macOS/Linux) | `$XDG_RUNTIME_DIR/octomind/<name>.sock`의 Unix 소켓(대체: `<system tmp>/octomind-<uid>/<name>.sock`) | PID를 `<name>.pid`에 기록 |
| Windows | 명명된 파이프 `\\.\pipe\octomind-<name>` | — |

긴 Unix 소켓 이름은 플랫폼 경로 한도에 맞게 줄이고 해시를 붙입니다. `send`는 같은 파일 이름을 도출합니다. 보내는
쪽은 같은 OS 사용자와 같은 런타임 환경으로 실행하십시오. `OCTOMIND_DATA_DIR`은 이 호스트 로컬 엔드포인트를 옮기지
않습니다. 같은 세션 이름의 실행 중 `run` 프로세스를 둘 두지 마십시오.

이 파일은 세션 시작 시 생성하고 종료 시 자동 정리합니다(충돌로 남은 소켓은 다음 바인드에서 제거). 주입 메시지는 앞뒤
공백을 제거하며, 빈 메시지는 `error: empty message`로 거부합니다.

## 웹훅 훅

훅은 HTTP 리스너입니다. 각 요청 본문을 스크립트로 넘기고, 스크립트의 출력을 메시지로 세션에 추가합니다.

### 설정

다음 Bash 예제는 `jq`가 필요하며 로컬 실행 스크립트를 만듭니다. 데몬을 시작할 디렉터리에서 실행하십시오.

```bash
mkdir -p hooks
cat >hooks/process-github-push.sh <<'SH'
#!/bin/bash
set -euo pipefail
jq -er '"New push to \(.repository.full_name) (\(.ref | sub("^refs/heads/"; ""))) by \(.pusher.name): \(.commits | length) commit(s). Please review the changes."'
SH
chmod +x hooks/process-github-push.sh
```

Octomind 데이터 디렉터리(`OCTOMIND_DATA_DIR`, 없으면 macOS/Linux의 `~/.local/share/octomind`, Windows의
`%LOCALAPPDATA%/octomind`)의 `config/config.toml`에 다음 항목을 추가합니다. 상대 스크립트 경로는 프로세스 실행
디렉터리 기준이며, 서비스 배포에는 절대 경로를 사용하십시오.

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/process-github-push.sh"
timeout = 30
```

| 필드 | 타입 | 기본값 | 설명 |
|-------|------|---------|-------------|
| `name` | string | 필수 | 고유 훅 식별자(`--hook`이 참조). `[[hooks]]` 전체에서 고유해야 합니다. |
| `bind` | string | 필수 | HTTP 리스너 `address:port`. 소켓 주소로 파싱되어야 하며 `[[hooks]]` 전체에서 고유해야 합니다. |
| `script` | string | 필수 | 실행 스크립트 경로 |
| `timeout` | u64 | 30 | 스크립트 제한 시간(초, 0보다 커야 하며 최대 3600) |

> **시작 시 검증.** 설정 검증은 중복 훅 이름, 중복 바인드 주소, 비었거나 잘못된 바인드 주소, `1..=3600` 밖의 제한
> 시간을 거부합니다. 훅을 활성화하면 바인드 전에 다시 검증합니다. 바인드 주소가 파싱되어야 하고, 스크립트가 존재하는
> 일반 파일이어야 하며, Unix에서는 실행 가능해야 합니다(`chmod +x`). 어떤 실패든 세션 시작을 중단하므로
> `chmod +x`가 빠지면 조용한 무동작이 아니라 시작 오류입니다.

### 훅 활성화

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push
```

리스너 두 개를 활성화하려면 먼저 고유한 이름과 바인드 주소의 설정 항목을 하나 더 추가합니다.

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/process-github-push.sh"
timeout = 30
```

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push --hook github-push-secondary
```

이 시작 예제는 터미널 stdin을 가정합니다. 백그라운드 서비스에는 위의 비어 있지 않은 파이프라인을 사용하십시오.
이 리스너는 `run`만 시작합니다. 위의 전송 방식 비교를 참고하십시오.

### 스크립트 인터페이스

**POST** 요청만 스크립트를 호출합니다. POST가 아닌 요청은 스크립트를 생성하기 *전에* `405`로 거부하므로
`HOOK_METHOD`(아래 참고)는 사실상 항상 `POST`입니다.

POST가 도착하면:

| 채널 | 내용 |
|---------|---------|
| **stdin** | 원시 HTTP 요청 본문 |
| **stdout** | 세션에 주입할 메시지(종료 코드 0일 때) |
| **stderr** | 오류 정보(0이 아닌 종료 시 로그) |

**종료 코드:**

- `0` — 성공. stdout은 **트림**(앞뒤 공백 제거)한 뒤 사용자 메시지로 주입합니다. 트림 후 stdout이 **비어 있으면
  아무것도 주입하지 않고** 종료 코드 0이어도 리스너는 `204`를 반환합니다.

- 0이 아님 — 실패. stderr를 로그하고 리스너는 `500`을 반환합니다.

### HTTP 응답 계약

외부 발신자(GitHub, Slack 등)는 다음 상태 코드를 해석할 수 있습니다.

| 상태 | 의미 |
|--------|---------|
| `200 ok` | 스크립트 성공. 트림한 stdout을 세션에 주입 |
| `204` | 스크립트는 성공했지만 빈 출력. 주입 없음 |
| `400` | 요청 본문을 읽지 못함 |
| `413` | 요청 본문이 10 MiB보다 큼(스크립트 실행 안 함) |
| `405` | POST가 아닌 요청 거부(스크립트 실행 안 함) |
| `500` | 스크립트 생성 실패, I/O 오류, 0이 아닌 종료 |
| `504` | 스크립트가 `timeout`초를 넘어 종료됨 |

> **"왜 메시지가 주입되지 않았나" 디버깅.** 발신자가 `204`를 기록하면 스크립트는 정상 실행됐지만 (트림 후) 아무것도
> 출력하지 않은 것입니다. 실제로 메시지를 echo하는지 확인하십시오. `405`는 요청이 리스너에 도달했지만 POST가
> 아니었다는 뜻입니다.

### 환경 변수

훅 스크립트에서 사용할 수 있습니다.

| 변수 | 설명 |
|----------|-------------|
| `HOOK_NAME` | 훅 식별자 |
| `HOOK_METHOD` | HTTP 메서드. 항상 `POST`(POST가 아닌 요청은 스크립트에 도달하지 않음) |
| `HOOK_PATH` | 요청 경로 |
| `HOOK_QUERY` | 쿼리 문자열 |
| `HOOK_CONTENT_TYPE` | Content-Type 헤더 |
| `HOOK_SESSION` | 세션 이름 |
| `HOOK_HEADER_*` | 각 HTTP 헤더(대문자, 하이픈은 밑줄로) |

### GitHub push 페이로드 테스트

데몬이 실행 중일 때 다른 터미널에서 로컬 테스트 이벤트를 보냅니다.

```bash
curl -i 'http://127.0.0.1:9876/push?source=local' \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' \
  --data '{"repository":{"full_name":"example/demo"},"ref":"refs/heads/main","pusher":{"name":"alice"},"commits":[{"id":"abc123"}]}'
```

HTTP `200`과 `ok`를 받고, 데몬 출력에 주입 턴이 이어져야 합니다. 스크립트는 커스텀 헤더를
`HOOK_HEADER_X_GITHUB_EVENT`로, 경로를 `HOOK_PATH=/push`로, 쿼리를 `HOOK_QUERY=source=local`로 읽을 수 있습니다.
모든 경로가 POST를 받으며 설정된 라우트 필터는 없습니다. 리스너는 웹훅 서명을 검증하지 않고 TLS/인증을 제공하지
않습니다. 이 로컬 예제는 서명 검증을 하지 않으므로, 원격 이벤트를 받기 전에 스크립트나 프록시에 추가하십시오. 훅의
`200`은 메시지가 큐에 들어갔다는 뜻이지 AI가 작업을 마쳤다는 뜻이 아닙니다.

## 통합 Inbox

주입되는 모든 메시지는 세션마다 따로 있는 큐인 inbox로 들어갑니다. 새 메시지가 오면 유휴 세션이 깨어납니다.

**메시지 출처:**

- **Schedule** — `schedule` 도구의 예약 메시지
- **Monitor** — `monitor` 도구의 제한된 출력 배치
- **BackgroundJob** — 완료된 분리 셸 작업
- **TapRun** — 완료된 tap 실행 작업
- **Skill** — 콘텐츠 주입이 필요한 스킬 활성화
- **SkillValidator** — 스킬 검증 결과
- **Inject** — `octomind send`를 통한 외부 주입
- **Webhook** — HTTP 웹훅 요청
- **GuardrailHook** — 가드레일 post-result `[[hook]]` 스크립트의 출력([가드레일](../usage/18-guardrails.ko.md) 참고)

- **GuardValidator** — 가드레일 턴 종료 `[[validator]]`의 출력([가드레일](../usage/18-guardrails.ko.md) 참고)

턴 사이에 Octomind는 큐 앞쪽에서부터 메시지를 가져옵니다. 연달아 있는 백그라운드 작업 결과는 AI 턴 하나를 함께 쓸 수
있고, `send`나 웹훅 메시지는 각각 별도 턴을 가집니다. 턴 도중에 Octomind는 새 메시지를 대기시킨 채 큐 뒤쪽의
백그라운드 결과를 가져갈 수 있습니다. 같은 모니터의 대기 중인 출력은 합치고 크기를 제한합니다. 따라서 이벤트당 턴
하나나 엄격한 도착 순서를 기대하지 마십시오.

## 자주 묻는 질문

| 증상 | 확인할 것 |
|---------|---------------|
| `No input provided via stdin` | 비어 있지 않은 초기 프롬프트를 파이프하십시오. 데몬도 빈 stdin은 거부합니다. |
| `send`가 세션을 찾지 못함 | 실행 중인 `run` 세션, 정확한 이름, 같은 OS 사용자와 런타임 디렉터리를 사용하십시오. |
| 시작 중 훅 실패 | 고유한 이름/바인드, 존재하는 실행 스크립트, 사용 가능한 포트를 확인하십시오. |
| HTTP `204` | 스크립트가 공백만 내거나 stdout이 없습니다. 주입할 메시지를 출력하십시오. |
| HTTP `405` | 위의 `curl --data` 예처럼 POST를 보내십시오. |
| HTTP `500` 또는 `504` | 스크립트 stderr와 제한 시간을 확인하십시오. 제한 시간은 스크립트 I/O를 포함하며 요청 본문 업로드는 아닙니다. |
| HTTP `200`인데 AI 답이 아직 없음 | 메시지가 대기열에 있습니다. 데몬 스트림과 현재 작업을 확인하십시오. |

## 함께 보기

- [Run 플래그](../../src/commands/run.rs), [리스너 시작](../../src/session/chat/session/main_loop.rs), [send
  명령](../../src/commands/send.rs).

- [HTTP 훅 구현](../../src/session/webhook_listener.rs), [훅 검증](../../src/config/validation.rs),
  [inbox 배치 처리](../../src/session/inbox.rs).

- [커스텀 훅](../use-cases/09-custom-hooks.ko.md) — 훅 스크립트 예제 더 보기.
- [WebSocket 서버](01-websocket-server.ko.md) — WebSocket을 통한 원격 세션.
- [ACP 프로토콜](02-acp-protocol.ko.md) — stdio 세션과 백그라운드 inbox 업데이트.
- [가드레일](../usage/18-guardrails.ko.md) — HTTP `[[hooks]]`와 별개인 가드레일 스크립트.
