# 플러그인: 별도 프로그램으로 에이전트 루프 확장

플러그인은 에이전트 루프의 정해진 지점마다 이벤트를 받고, Octomind가 적용할 효과로 답하는 별도 프로그램입니다.
지점은 세션 시작, 사용자의 프롬프트 전송, 도구 실행 직전, 턴 종료 등입니다. 효과는 모델 컨텍스트에 추가할 텍스트,
모델을 위한 메모, 거부할 도구 호출, 대체할 결과, 계속할 턴, 그 밖의 몇 가지입니다. 플러그인은 Octomind를 호출하지
않고 답하기만 합니다. 이 페이지는 플러그인을 작성하는 사람을 위한 것입니다.
[Supervisor](../usage/14-supervisor.ko.md)에 설명된 supervisor Besydr는 플러그인이며, 새 설정이 나열하는 유일한
플러그인입니다.

전송 타입은 `src/plugins/protocol.rs`에 있습니다. 이 페이지의 모든 필드 이름은 그 파일에서 왔습니다.

## 작동 방식

Octomind는 에이전트 루프를 실행합니다. 사용자의 프롬프트를 받아 모델에 묻고, 모델이 호출한 도구를 실행하며, 모델이 도구 호출 없이 답할 때까지 반복합니다. 플러그인 호스트라는 Octomind의 일부가 그 루프 옆에 있습니다. 정해진 지점에서 루프는 방금 일어난 일을 호스트에 알립니다. 호스트는 이를 각 플러그인에 이벤트로 보내고, 답을 기다린 뒤, 효과를 루프에 넘깁니다. 플러그인은 답만 하며 자체적으로 요청을 시작하지 않습니다.

```mermaid
flowchart LR
    subgraph octomind["Octomind process"]
        agent["Agent loop<br/>(prompt, model request, tool calls)"]
        host["Plugin host<br/>(sends events, applies answers)"]
        agent -->|"what just happened"| host
        host -->|"notes, refusals, replaced results"| agent
    end
    host -->|"starts the program, then sends<br/>one request per line: the event"| plugin["Plugin program<br/>(type stdio)"]
    plugin -->|"one response per line: the effects"| host
    host -->|"starts the program, then sends<br/>the same lines"| bridge["besydr connect<br/>(type stdio, only passes lines on)"]
    bridge -->|"starts the server when nobody listens,<br/>then copies lines both ways<br/>over a local socket"| server["Shared Besydr server<br/>(serves several Octomind processes)"]
```

다이어그램이 보여 주는 것:

- Octomind는 `stdio` 플러그인을 자식 프로세스로 시작하고 표준 입출력으로 한 줄에 JSON 객체 하나씩 대화합니다. Octomind가 요청을 보내고 플러그인이 응답합니다.
- 새 설정의 항목 `besydr connect`가 그런 자식 프로세스입니다. 프로토콜을 읽지 않습니다. 로컬 소켓으로 공유 Besydr 서버에 연결하고, 수신하는 것이 없으면 그 서버를 시작하며, Octomind와 서버 사이의 줄을 양방향으로 복사합니다. 서버는 이 Octomind 프로세스가 끝난 뒤에도 계속 실행되며 다른 Octomind 프로세스도 서비스합니다.
- `socket` 플러그인은 로컬 소켓으로 접속하며 그곳에서 응답이 없을 때만 Octomind가 시작합니다. `http` 플러그인은 각 메시지를 URL로의 POST로 받습니다. 둘 다 다이어그램에서는 생략했습니다. [연결 유형](#connection-types)을 참고하십시오.
- 플러그인이 여러 개면 호스트는 `plugins` 목록 순서대로 하나씩 묻습니다.

다음 다이어그램은 사용자의 프롬프트에서 최종 답까지 한 턴을 따라갑니다. 플러그인으로 향하는 각 화살표는 이벤트이고, 돌아오는 각 점선 화살표는 효과를 담은 답입니다. 각 답의 텍스트는 예시이며, 이벤트별 전체 목록은 [이벤트](#events)에 있습니다.

```mermaid
sequenceDiagram
    actor User
    participant Agent as Agent loop
    participant Host as Plugin host
    participant Plugin as Plugin program

    Note over Agent,Plugin: Session start
    Host->>Plugin: initialize: which events do you want?
    Plugin-->>Host: the events, time limits and options it wants
    Agent->>Host: The system prompt is final
    Host->>Plugin: session.start
    Plugin-->>Host: effects, for example a notice

    Note over User,Plugin: One turn
    User->>Agent: Sends a prompt
    Agent->>Host: The prompt is about to be added to the history
    Host->>Plugin: prompt.submit
    Plugin-->>Host: effects: replace_prompt, block, context, note
    loop Until the model answers without a tool call
        Agent->>Host: A model request is about to start
        Host->>Plugin: request.before
        Plugin-->>Host: effects: context, note
        Agent->>Agent: The model answers and asks for tools
        Agent->>Host: The tool calls are about to run
        Host->>Plugin: tool.before
        Plugin-->>Host: effects: deny, lift
        Agent->>Agent: The allowed tools run
        Agent->>Host: The results are ready, the model has not seen them
        Host->>Plugin: tool.after
        Plugin-->>Host: effects: replace, result_note, stop
    end
    Agent->>Host: The model answered without a tool call
    Host->>Plugin: turn.end
    Plugin-->>Host: effects: continue, verified
    opt The plugin answered with continue
        Note over Agent: Its text becomes the next input and the loop runs again
    end
    Agent->>User: Shows the final answer
```

루프의 마지막 순회에는 도구 호출이 없으므로 `tool.before`나 `tool.after`가 없습니다. `continue` 뒤에는 에이전트가 다시 멈출 때 `turn.end`가 다시 전송됩니다. 다이어그램에 없는 이벤트는 `compact.before`, `compact.after`, `subagent.start`, `subagent.end`, `command`, `status`, `judge`, 그리고 세션이 끝날 때의 `session.end`입니다.

## 플러그인 선언

플러그인은 `config.toml`의 `plugins` 목록 항목 하나입니다. Octomind는 모르는 필드가 있는 항목을 거부합니다.

```toml
[[plugins]]
name = "my-plugin"
type = "stdio"
command = "my-plugin"
args = []
```

| 필드 | 타입 | 기본값 | 의미 |
|-------|------|---------|---------|
| `name` | string | 필수 | 고유한 이름이며 알림과 로그에 표시됩니다. 플러그인 설치 디렉터리 이름이기도 합니다. |
| `type` | string | 필수 | `stdio`, `socket`, `http`. |
| `command` | string | 없음 | 시작할 프로그램. `stdio`에는 필수. `socket`에서는 `path`에 응답이 없을 때만 시작합니다. |
| `args` | 문자열 목록 | `[]` | `command`의 인수. |
| `path` | string | 없음 | Unix 소켓 경로. `socket`에 필수. |
| `url` | string | 없음 | 엔드포인트. `http`에 필수이며 `http://`나 `https://`로 시작해야 합니다. |
| `headers` | table | `{}` | `http`의 추가 요청 헤더. 값에 `{{ENV:KEY}}`를 넣을 수 있습니다. |
| `enabled` | bool | `true` | `false`는 항목을 파일에 두고 시작하지 않습니다. |
| `roles` | 문자열 목록 | `[]` | 플러그인을 적용할 역할. 비어 있으면 모든 역할입니다. 항목은 실행 중인 에이전트의 태그와 정확히 일치하거나 네임스페이스를 지정하므로, `developer`는 `developer:acme`도 포함합니다. |
| `timeout_seconds` | integer | 없음 | 초, 1에서 3600. `initialize`가 받는 시간이며 그 밖의 이벤트가 받을 수 있는 최대 시간입니다. [시간 제한](#time-limits)을 참고하십시오. |
| `install_manifest` | string | 없음 | 서명된 릴리스의 `https://` URL. [처음 사용 시 다운로드](#first-use-download)를 참고하십시오. |
| `install_key` | string | 없음 | 릴리스 서명에 써야 하는 32바이트 Ed25519 공개 키의 Base64. `install_manifest`와 함께 필수이며 함께일 때만 유효합니다. |

`command`, `args`, 헤더 값의 `{{ENV:KEY}}`는 환경 변수로 치환합니다. 하나라도 설정되지 않았거나 비어 있으면
플러그인을 시작하지 않고 사용자에게 알림이 표시됩니다.

### 연결 유형

세 가지 모두 JSON-RPC 2.0 메시지를 전달합니다. 요청의 method는 이벤트 이름, `params`는 이벤트, 응답의 `result`가
답입니다.

| 유형 | Octomind의 연결 방식 | 프레이밍 |
|------|----------------------|---------|
| `stdio` | `args`와 함께 `command`를 시작해 표준 입출력으로 대화합니다. 표준 오류는 디버그 로그에 씁니다. | 양방향으로 한 줄에 JSON 객체 하나. |
| `socket` | `path`의 unix 소켓에 연결합니다. 응답이 없고 `command`가 설정되어 있으면 분리된 프로그램을 시작하고 5초 동안 재시도합니다. Windows는 지원하지 않습니다. | 양방향으로 한 줄에 JSON 객체 하나. |
| `http` | 각 메시지를 `url`로 POST합니다. | 요청 본문당 JSON 객체 하나. 응답 본문은 JSON-RPC 응답 하나. 2xx가 아닌 상태는 실패로 셉니다. |

프로그램을 작성할 때 중요한 세부 사항:

- `stdio`와 `socket`에서 요청은 `id`를 담고 플러그인은 같은 `id`의 응답으로 답합니다.
  `id`가 없는 메시지는 알림이므로 답하지 마십시오. 표준 출력에서 JSON-RPC 응답이나 `progress` 알림이 아닌 줄은
  무시하므로 섞인 로그 줄은 해가 없습니다.
- 응답은 `result`나 `error`(`code`와 `message`) 중 하나를 담습니다. `error`는 실패한 이벤트로 셉니다.
- Octomind는 프로세스 전체에서 플러그인마다 연결 하나를 유지합니다. 모든 세션이 공유하며 요청은 `id`로 구분하므로,
  플러그인은 두 세션의 요청을 동시에 받을 수 있습니다.
- `stdio` 프로그램은 자체 프로세스 그룹에서 실행되므로 터미널의 Ctrl+C가 닿지 않습니다. Octomind 자체가 끝날 때
  종료합니다. Octomind가 시작한 `socket` 프로그램은 분리되어 다른 Octomind 프로세스를 서비스할 수 있습니다.
- `http`에서 알림은 응답 본문을 무시하는 POST이며 10초가 주어집니다.

### 새 설정의 항목

새 설정은 Besydr를 `command = "besydr"`, `args = ["connect"]`인 `stdio` 항목으로 나열하며, 처음 사용 시 다운로드를 위한 `install_manifest`와 `install_key`가 있습니다. `connect`라는 연결 유형은 없습니다. `besydr connect`는 다른 `stdio` 플러그인처럼 Octomind가 시작하는 프로그램입니다. [작동 방식](#how-it-works)을 참고하십시오.

### 처음 사용 시 다운로드

`command`가 설치되어 있지 않으면 Octomind가 내려받을 수 있습니다. `install_manifest`와 `install_key`가 필요하고
`stdio`와 `socket`에서만 작동하며 플러그인에 처음 연결할 때 일어납니다. `socket`에서는 `path`에 응답이 없을 때만
일어납니다. 다운로드에는 `command`가 단순 프로그램 이름이어야 합니다. 경로 구분자가 있는 `command`는 주어진 대로
사용하고 내려받지 않습니다. Octomind는 다음 순서로 프로그램을 찾습니다. 경로 구분자가 있으면 `command` 자체, 그다음
`PATH`, 그다음 Octomind 데이터 디렉터리의 `plugins/<name>/`, 그다음 다운로드입니다. 설치된 프로그램은 더 새로운
릴리스로 교체하지 않습니다. 무엇을 설치했는지 알리는 줄은 디버그 로그에만 갑니다.

매니페스트는 `version`과 `targets` 표가 있는 JSON 파일입니다. 각 타깃은 한 머신용 빌드이며 아카이브의
`url`과 `sha256`이 있습니다.

```json
{"version": "0.1.0", "targets": {"aarch64-apple-darwin": {"url": "https://example.com/my-plugin-0.1.0-aarch64-apple-darwin.tar.gz", "sha256": "<64 hex digits>"}}}
```

Octomind는 머신의 타깃을 고릅니다: `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`,
`aarch64-apple-darwin`, `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`. 단계는 순서대로 다음과 같습니다.

1. 매니페스트(최대 64 KiB)와, 같은 URL에 `.sig`를 붙인 분리 서명(표준 base64)을 가져옵니다.
2. `install_key`로 매니페스트의 정확한 바이트에 대한 서명을 확인합니다. 일치하지 않으면 아무것도 설치하지 않습니다.
3. 아카이브를 `https`로 가져와(최대 200 MiB) 열기 전에 SHA-256을 매니페스트와 대조합니다.
4. 아카이브에서 `command`와 같은 이름의 항목 하나를 꺼냅니다(Linux와 macOS는 `.tar.gz`, Windows는 `.zip`). 절대
   경로나 `..`이 있는 항목이 있으면 아카이브 전체가 실패합니다.
5. 프로그램을 `plugins/<name>/`에, 버전을 `plugins/<name>/version`에 씁니다.

데이터 디렉터리는 `OCTOMIND_DATA_DIR`, 없으면 macOS와 Linux의 `~/.local/share/octomind`, Windows의
`%LOCALAPPDATA%/octomind`입니다. 다운로드를 포함한 연결은 최대 300초가 걸릴 수 있습니다. 다운로드의 각 네트워크
요청은 데이터 없이 30초가 지나면 포기하고, 압축을 푼 프로그램은 최대 1 GiB입니다. 그 후 핸드셰이크가 자체 시간 제한으로
시작합니다.

## 핸드셰이크

모든 세션이 시작될 때, 역할이 일치하는 활성화된 플러그인마다 Octomind는 method `initialize` 요청을 보냅니다.

```json
{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
  "protocol": 1,
  "host": {"name": "octomind", "version": "1.0.0"},
  "events": {
    "session.start": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note"],
    "tool.before": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note", "deny", "lift"],
    "session.end": ["usage", "report", "notice"]
  }}}
```

`events`는 Octomind가 보낼 수 있는 모든 이벤트를, 각 이벤트에 적용하는 효과와 함께 나열합니다(예시는 세 항목으로
잘랐습니다). 플러그인은 앞의 호스트가 지원하는 것을 알기 위해 읽을 수 있습니다. 플러그인은 다음과 같이 답합니다.

```json
{"jsonrpc": "2.0", "id": 1, "result": {
  "protocol": 1,
  "plugin": {"name": "failed-tools", "version": "0.1.0"},
  "subscribe": ["tool.after"],
  "timeouts": {"tool.after": 5}
}}
```

| 답의 필드 | 타입 | 의미 |
|---------------------|------|---------|
| `protocol` | integer | 필수. Octomind가 사용하는 버전 `1`이어야 합니다. 다른 숫자면 해당 세션 동안 플러그인을 끕니다. |
| `plugin` | object | 필수. 문자열 `name`과 `version`. |
| `subscribe` | 문자열 목록 | 필수. 플러그인이 원하는 이벤트. 나열하지 않은 이벤트는 보내지 않습니다. 이벤트가 아닌 이름은 무시합니다. |
| `options` | object | 선택. 플러그인이 원하는 데이터 양. 아래 표를 참고하십시오. |
| `status_fields` | list | 선택. 플러그인이 에이전트 상태 줄에 추가하는 필드: `name`, `instruction`(상태 줄 프롬프트에 추가), `default`(템플릿에 표시), 선택적 `example`(예시 줄에 표시, 없으면 `default`). 파싱한 값은 `status.fields`의 `name` 아래로 돌아옵니다. |
| `commands` | list | 선택. 플러그인이 제공하는 슬래시 명령: `name`(슬래시 제외), `hint`, `description`. `command` 이벤트로 도착합니다. |
| `timeouts` | table | 선택. 이벤트 이름별로, 플러그인의 소식 없이 Octomind가 답을 기다리는 초. [시간 제한](#time-limits)을 참고하십시오. |

요청의 필드: `protocol`(integer), `host`(`name`과 `version`), `events`(이벤트 이름에서 효과 이름 목록으로).

`initialize`에 제때 답하지 않거나, 오류로 답하거나, 다른 프로토콜 번호를 쓰거나, 읽을 수 없는 답을 보내는 플러그인은
해당 세션 동안 꺼집니다. 사용자에게 `plugin 'name' is off for this session:
reason` 알림이 한 번 표시되며 다음 세션에서 다시 시도합니다.

옵션은 모두 선택 사항입니다. 옵션이 없으면 호스트는 기본값을 보냅니다.

| 옵션 | 적용 대상 | 의미 |
|--------|-----------|---------|
| `min_output_tokens` | `tool.after` | 결과 텍스트가 이 토큰 수 이상일 때만 보냅니다. 더 작은 결과도 `result_hash`, `size_tokens`, `size_bytes`와 함께 도착합니다. 이 라운드에서 플러그인이 이미 대체한 결과는 그래도 보냅니다. |
| `result_chars` | `messages`가 있는 모든 이벤트 | 역할이 `tool`인 메시지의 content를 이 글자 수로 자릅니다. |
| `returned_chars` | `tool.after` | 에이전트가 도구가 반환한 대로의 결과를 보지 못한 호출에 대해 텍스트를 이 글자 수로 자른 `returned`를 보냅니다. 옵션이 없으면 `returned`를 보내지 않습니다. |
| `diff_chars` | `turn.end` | 변경한 각 파일의 `diff`나 `head`를 이 글자 수에서 잘라 보내고 `tree_status`도 보냅니다. 없으면 파일마다 `path`와 `exists`만 보냅니다. |
| `read_max_files` | `read` | 답 하나에 호스트가 보내는 최대 파일 수. 최대 200. |
| `read_max_file_bytes` | `read` | 호스트가 읽는 최대 파일 크기. 더 큰 파일은 `skipped: too_large`로 도착합니다. 최대 65536. |

## 모든 이벤트의 필드

모든 이벤트의 `params`는 다음 필드를 담고, 그 뒤에 이벤트의 페이로드가 옵니다.

| 필드 | 타입 | 의미 |
|-------|------|---------|
| `session_id` | string | 재개 후를 포함해 세션 전체에서 안정적입니다. |
| `parent_session_id` | string, 선택 | 서브에이전트의 세션에 설정됩니다. |
| `role` | string | 세션이 실행하는 역할. |
| `workdir` | string | 세션의 작업 디렉터리. |
| `project` | string | 저장소 루트의 기본 이름, 저장소 밖에서는 workdir의 이름. |
| `git_remote` | string, 선택 | workdir에 있으면 `origin` remote의 URL. 주소에 저장된 로그인은 제거합니다(`http(s)`는 사용자와 비밀번호, 다른 스킴은 비밀번호). |
| `model` | string, 선택 | 에이전트 요청이 가는 모델(`provider:model`). `judge`, `subagent.start`, `subagent.end`처럼 채팅 세션이 없는 곳에서 보내는 이벤트에는 없습니다. |
| `messages` | list | 이 플러그인이 답한 이전 이벤트 이후 세션에 추가된 메시지. `messages_reset`이면 전체 목록입니다. `subagent.start`, `subagent.end`, `judge`는 메시지 목록이 없는 곳에서 보내므로 비어 있으며, 이 이벤트는 커서를 옮기지 않습니다. |
| `messages_reset` | bool | 호스트가 기록을 다시 썼습니다(압축, 재개, 롤백). 이때 `messages`는 플러그인이 이 세션에 대해 가진 모든 것을 대체합니다. |
| `status` | object, 선택 | 최신 assistant 메시지에서 파싱한 상태 줄: `state`(`exploring`, `progressing`, `blocked`, `need_input`, `done`), `focus`, `next`, `carry`(문자열 목록), `fields`(플러그인이 등록한 필드의 값, 이름별). |
| `rule_matches` | list | 이전 이벤트 이후 일치한 이 플러그인의 규칙: `id`와 `outcome`(`applied`, 또는 `observe` 모드의 규칙은 `observed`). |
| `plan` | object, 선택 | 열려 있는 호스트 계획: `title`, `tasks`, `current`, `touched_at`, `task_start_index`. 각 작업에는 `title`, `done_when`, `done`, 선택적으로 `valid_if`(`file_exists:<path>` 또는 `file_absent:<path>`)와 `valid`(`valid_if`가 더 이상 성립하지 않으면 `false`)가 있습니다. |
| `plan_error` | string, 선택 | 호스트가 마지막 `plan` 효과를 적용하지 못한 이유. |
| `tools` | list, 선택 | 세션의 도구. `session.start`에는 항상 있고, 이후에는 이 플러그인이 답한 이전 이벤트 이후 목록이 바뀐 경우에만 있습니다. 각 도구에는 `name`, `server`, `description`, `parameters`(JSON schema), 선택적 `read_only`가 있습니다. |
| `active_skills` | 문자열 목록 | 지금 활성인 스킬 이름. 비어 있지 않을 때 보냅니다. |
| `files` | list | 플러그인이 `read`로 요청한 파일의 텍스트. [파일 읽기](#file-reads)를 참고하십시오. |
| `judged` | table | 이전 이벤트 이후 이 플러그인의 판단 중 호스트의 동작을 바꾼 수(`purpose`별). 비어 있지 않을 때 보냅니다. [judge](#judge)를 참고하십시오. |

메시지에는 `role`(`system`, `user`, `assistant`, `tool`), `content`, `timestamp`(Unix epoch 이후 초),
`managed`가 있습니다. `managed`는 사람이 아니라 호스트나 플러그인이 쓴 `user` 메시지에서 true입니다. 그런 메시지는
절대 사용자의 요청이 아닙니다. 메시지에는 `id`, `name`, `tool_call_id`, 그리고 assistant 메시지의 경우
`tool_calls`와 `thinking`도 있을 수 있습니다.

메시지 커서는 플러그인이 답할 때만 이동합니다. 실패하거나 시간이 초과된 이벤트의 메시지는 다음 이벤트에 남습니다.

## 모든 답에 담을 수 있는 필드

답은 응답의 `result`입니다. 모든 필드는 선택 사항이므로 `{}`도 유효한 답입니다. `null` 결과도 빈 것으로 셉니다.
필드 이름이 효과 이름입니다. 이벤트가 허용하는 효과는 다음 절에 있습니다.

| 필드 | 타입 | 효과 |
|-------|------|--------|
| `context` | 블록 목록 | 이름 있는 컨텍스트 블록을 설정하거나 지웁니다. |
| `pin` | 블록 목록 | 이름 있는 고정 블록을 설정하거나 지웁니다. |
| `usage` | list | 마지막 답 이후 플러그인이 모델에 쓴 비용. |
| `report` | object | 플러그인이 한 일과 지출의 자체 내역. |
| `notice` | 문자열 목록 | 사용자에게 보여 주는 줄. |
| `register` | object | 규칙과 스킬 디렉터리. |
| `history` | bool | 전체 메시지 목록을 요청합니다. |
| `read` | 문자열 목록 | 플러그인이 읽고 싶은 파일. |
| `plan` | object | 호스트의 계획을 바꿉니다. |
| `note` | 문자열 목록 | 모델을 위한 텍스트. |
| `replace_prompt` | string | `prompt.submit` 전용. |
| `block` | string | `prompt.submit` 전용. |
| `deny` | list | `tool.before` 전용. |
| `lift` | list | `tool.before` 전용. |
| `replace` | list | `tool.after` 전용. |
| `result_note` | 문자열 목록 | `tool.after` 전용. |
| `stop` | string | `tool.after` 전용. |
| `continue` | string | `turn.end` 전용. |
| `verified` | bool | `turn.end` 전용. |
| `inherit` | 임의의 JSON | `subagent.start` 전용. |
| `output` | object | `command` 전용. |
| `rows` | list | `status` 전용. |
| `judgements` | table | `judge` 전용. |

## 이벤트

이벤트는 루프가 도달하는 순서로 나열합니다. 알림이 아닌 모든 이벤트는 효과 `context`, `pin`, `usage`, `report`,
`read`, `notice`, `register`, `history`, `plan`, `note`를 허용합니다. 이것이 공통 효과입니다. 예외는 두 가지입니다.
`command`와 `status`는 `note`와 `plan`을 제외한 모두를 허용합니다. `judge`와 `session.end`는 대화 밖에서 실행되며
`usage`, `report`, `notice`만 허용합니다. 알림은 효과를 허용하지 않습니다. 아래 각 항목은 추가되는 것만 나열합니다.

이벤트는 설정 순서대로 플러그인에 보냅니다. 한 번에 플러그인 하나에 묻습니다. 일부 이벤트는 특정 방식으로 답한 첫 번째
플러그인에서 멈추며, 이벤트마다 명시합니다.

### session.start

세션이 시작되거나 재개되거나, `/done`이 기록을 압축하고 세션을 다시 시작했습니다. 시스템 프롬프트가 확정되면 보냅니다. 프로세스 내 서브에이전트는 자체 `session.start`를 받습니다.

| 필드 | 타입 | 의미 |
|-------|------|---------|
| `source` | string | `startup`, `resume`, `/done` 뒤의 `compact`. 프로토콜은 `clear`와 `fork`도 정의하지만 Octomind는 보내지 않습니다. |
| `system_prompt` | string | 세션의 시스템 프롬프트. |
| `interactive` | bool | 사람이 터미널에 있음. 일회성·서버 실행에서는 false. |
| `can_read_saved_output` | bool | 호스트가 전체 도구 출력을 저장한 파일을 에이전트가 읽을 수 있음. |
| `inherited` | 임의의 JSON, 선택 | 부모 세션이 `inherit`로 넘긴 값. |
| `capabilities` | 문자열 목록 | 세션 역할에 사용 가능한 기능. 비어 있지 않을 때 보냅니다. |
| `context_files` | 문자열 목록 | `AGENTS.md`처럼 모델 컨텍스트에 이미 있는 지시 파일의 절대 경로. 비어 있지 않을 때 보냅니다. |

추가 효과: 없음.

### prompt.submit

사용자가 프롬프트를 보냈고 모델이 보기 전입니다.

| 필드 | 타입 | 의미 |
|-------|------|---------|
| `prompt` | string | 프롬프트. 각 플러그인은 앞의 플러그인이 남긴 프롬프트를 봅니다. |
| `original` | string, 선택 | 내장 규칙이 다시 쓴 경우 입력한 원문. |
| `carried_summary` | string, 선택 | 압축이 남긴, 이전 작업의 호스트 요약. |
| `goal` | string, 선택 | 그 요약이 기록한 목표. |

추가 효과: `replace_prompt`, `block`. 처음 막은 플러그인이 우선이며 뒤의 플러그인에는 묻지 않습니다.

### request.before

모든 모델 요청 전.

| 필드 | 타입 | 의미 |
|-------|------|---------|
| `phase` | string | `turn_start`(턴의 첫 요청), `follow_up`(도구 호출 라운드 후), `continuation`(`continue` 효과 후). |
| `turn` | string | 턴이 사용자의 최신 작업에 속하면 `user`, 호스트가 시작했으면(백그라운드 결과, 스케줄, 훅) `system`. |
| `free_context_tokens` | integer, 선택 | 컨텍스트 윈도우에 남은 추정 토큰. Octomind는 아직 보내지 않습니다. |
| `pending_async` | bool | 이 세션의 백그라운드 작업이 아직 실행 중. |

추가 효과: 없음. 답의 `context` 블록은 이 이벤트가 알리는 모델 요청에 적용됩니다.

### tool.before

도구 호출 라운드가 실행되기 전.

| 필드 | 타입 | 의미 |
|-------|------|---------|
| `calls` | list | 라운드의 호출. 각각 `id`, `tool`, `server`, `capability`(선택), `arguments`, `denied`(선택), `rules`, `script_call_id`(선택)가 있습니다. |

`denied`는 내장 규칙이 이미 호출을 거부했을 때 설정되며 플러그인에는 묻지 않습니다. `rules`는 이 플러그인이 등록한
규칙 중 그 호출을 거부할 규칙의 ID입니다.

`code` 스크립트가 만드는 호출은 실행 직전에 따로 판정하며, `script_call_id`가 `code` 호출의 ID로 설정됩니다.
그 `messages`는 라운드가 본 대화입니다. 답의 메모와 계획 변경은 라운드가 끝날 때 적용합니다.

추가 효과: `deny`, `lift`. 처음 `deny`를 보낸 플러그인이 우선이며 뒤에는 묻지 않습니다. 이 라운드 밖의 `call_id`를
지정한 `deny`나 `lift`는 무시합니다. `lift`는 같은 플러그인이 등록한 규칙에만 유효합니다.

### tool.after

도구 호출 라운드 뒤, 모델이 결과를 보기 전. `calls` 없이 `background`가 설정되면 라운드 사이에 도착한 분리 작업의
출력을 보고합니다.

| 필드 | 타입 | 의미 |
|-------|------|---------|
| `intent` | string, 선택 | 호출할 때 assistant가 한 말이나 생각. |
| `calls` | list | 호출당 항목 하나: `id`, `tool`, `server`, `arguments`, `error`, `denied`, `result`, `result_hash`, `size_tokens`, `size_bytes`, `mutation`, `command`, `free_form`, `paths`, `replaceable`, `returned`, `script_calls`. 아래 참고. |
| `tree` | object, 선택 | `before`와 `after`, 라운드 전후 작업 트리의 지문. 호스트가 트리를 측정할 수 없으면 둘 다 비어 있습니다. |
| `subagents` | object, 선택 | 이 라운드에서 끝난 서브에이전트 실행: `finished`와 `verified`. |
| `background` | list | 이전 이벤트 이후 도착한 분리 작업의 출력: `call_id`, `label`, `output`. |
| `stopping` | string, 선택 | 호스트가 이 라운드 후 턴을 끝내는 이유. |
| `context_files` | 문자열 목록 | 이 라운드에서 호스트가 모델 컨텍스트에 넣은 지시 파일의 절대 경로. 비어 있지 않을 때 보냅니다. |

호출의 필드:

| 필드 | 의미 |
|-------|---------|
| `error` | 호출이 실패했습니다. |
| `denied` | 규칙이 호출을 거부해 `result`는 도구 출력이 아니라 이유입니다. |
| `result` | 호스트 자체 크기 상한 적용 후 결과 텍스트. `min_output_tokens`보다 작으면 없습니다. 평문이 아닌 결과는 텍스트 형태로 오며 `replaceable`이 false입니다. |
| `result_hash` | 전체 결과 텍스트의 해시. 같은 텍스트면 같습니다. |
| `size_tokens`, `size_bytes` | 결과 텍스트의 추정 토큰과 바이트 길이. |
| `mutation` | 호스트의 도구 분류상 상태를 바꾸는 호출. |
| `command` | 호출이 명령을 실행했으면 그 명령. |
| `free_form` | 셸처럼 자유 형식 명령 문자열을 실행하는 도구. |
| `paths` | 인수에 지정한 경로를 절대 경로로 만든 것. |
| `replaceable` | 호스트가 결과를 대체하면서 원본을 읽을 수 있게 둘 수 있습니다. |
| `returned` | `{error, text}`: 에이전트가 다른 것을 볼 때 도구가 반환한 것. 호스트는 앞 결과를 반복하는 결과를 오류로 표시한 짧은 메모로 대체하고, 큰 결과는 자릅니다. 이때 `returned`는 도구 자체의 오류 플래그와 자체 텍스트의 앞부분을 담습니다. `returned_chars`를 설정한 플러그인에만, `error`나 텍스트 앞부분이 `result`와 다를 때만 보냅니다. |
| `script_calls` | `code` 호출의 경우: 스크립트가 한 모든 도구 호출이 호출 순서대로, 각각 같은 필드의 항목. `code` 호출의 `result`는 스크립트가 출력한 것으로 에이전트가 본 유일한 텍스트입니다. 스크립트 호출은 절대 `replaceable`이 아닙니다. 그 결과는 에이전트가 아니라 스크립트가 읽었습니다. |

추가 효과: `replace`, `stop`, `result_note`. 각 플러그인은 앞의 플러그인이 대체한 결과를 봅니다. 한 호출에 대해서는
뒤 플러그인의 텍스트가 앞의 것을 대체합니다. 처음 `stop`을 보낸 플러그인이 우선이며 뒤에는 묻지 않습니다.

### turn.end

에이전트가 더 이상 도구 호출 없이 멈췄습니다.

| 필드 | 타입 | 의미 |
|-------|------|---------|
| `turn` | string | `request.before`와 같이 `user` 또는 `system`. |
| `answers` | 문자열 목록 | 이 턴의 최종 텍스트(오래된 것부터). `continue` 효과 후에는 둘 이상입니다. |
| `pending_async` | bool | 백그라운드 작업이 나중에 이 턴을 재개하므로 끝난 것이 아닙니다. |
| `changes` | list | 턴의 도구 호출이 바꾼 파일의 현재 디스크 상태: `path`, `exists`, `diff_chars`를 설정하면 `diff`(마지막 커밋 대비. Git 작업 트리 밖이거나 바뀌지 않은 파일은 없음), `head`(diff가 없을 때 첫 줄들), `truncated`(호스트가 한도에서 자름). |
| `tree_status` | 문자열 목록 | 호스트가 제한한 `git status --porcelain`의 줄. `diff_chars`가 있을 때만 보냅니다. |
| `tree` | string, 선택 | 현재 작업 트리의 지문. |
| `requests` | integer | 턴 시작 이후 모델 요청 수. |
| `stopped` | string, 선택 | 호스트가 스스로 턴을 끝낸 이유(예: `loop`). |
| `background` | list | `tool.after`와 같은 분리 작업의 출력. |

추가 효과: `continue`, `verified`. 처음 `continue`를 보낸 플러그인이 우선이며 뒤에는 묻지 않습니다.
`verified`는 보낸 모든 플러그인이 `true`일 때만 전달합니다.

`continue`는 사용자가 아닌 호스트가 쓴 메시지로 텍스트를 추가하고 phase `continuation`의 다른 모델 요청을
시작합니다. 에이전트가 다시 멈추면 `turn.end`를 다시 보냅니다. Octomind는 사용자 턴 하나에서 최대 5번의
continuation을 따르고 이후는 무시합니다. `turn.end`와 함께 보낸 `note`는 즉시 기록에 씁니다.

### compact.before

압축으로 메시지가 빠지기 전.

| 필드 | 타입 | 의미 |
|-------|------|---------|
| `forced` | bool | 사용자가 요청했습니다(예: `/done`). |

추가 효과: 없음.

### compact.after

압축 후의 알림. 다음 이벤트가 `messages_reset`과 함께 새 기록을 전달합니다.

| 필드 | 타입 | 의미 |
|-------|------|---------|
| `carried_summary` | string, 선택 | 압축된 작업의 호스트 요약. |
| `goal` | string, 선택 | 그 요약이 기록한 목표. |

답과 효과 없음.

### subagent.start

서브에이전트가 곧 시작합니다.

| 필드 | 타입 | 의미 |
|-------|------|---------|
| `child_session_id` | string, 선택 | 시작 전에 자식 ID를 모르면 없습니다. |
| `prompt` | string | 서브에이전트에 준 작업. |
| `system_prompt` | string, 선택 | 서브에이전트의 시스템 프롬프트. |

추가 효과: `inherit`. 값은 서브에이전트의 플러그인 자체 `session.start`에 `inherited`로 갑니다. 이 이벤트와 함께
보낸 `note`는 서브에이전트에 아직 세션이 없으므로 버립니다.

### subagent.end

서브에이전트가 끝났다는 알림. 페이로드: `child_session_id`(string, 선택). 답과 효과 없음.

### command

사용자가 플러그인이 `commands`에 선언한 슬래시 명령을 실행했습니다. 명령을 소유한 플러그인에만 묻습니다.

| 필드 | 타입 | 의미 |
|-------|------|---------|
| `name` | string | 슬래시를 뺀 명령. |
| `arguments` | string | 사용자가 이름 뒤에 입력한 모든 것. |

추가 효과: `output`.

#### 명령 답의 view

`output`은 `view`를 담을 수 있습니다. 의미로 기술한 답이어서 Octomind가 자체 스타일로 제목 있는 행 블록과 마무리 줄로 그립니다. 플러그인은 각 텍스트가 무엇인지 말하고 호스트가 배치와 색을 고릅니다. view를 그리지 않는 호스트나 클라이언트를 위해 `text`는 같은 답의 평문으로 남습니다. 모든 플러그인의 view를 그리며, view가 없으면 터미널은 플러그인 이름의 프레임에 `text`를 표시합니다.

| `view`의 필드 | 타입 | 의미 |
|-------|------|---------|
| `title` | string | 여는 줄과 닫는 줄에 표시. 없으면 입력한 명령. |
| `subtitle` | string | 여는 줄에서 제목 뒤에 표시. |
| `rows` | 행 목록 | 블록 본문(순서대로). |
| `status` | `ok` 또는 `error` | 닫는 줄을 그리는 방식. 없으면 `ok`. |
| `summary` | string | 닫는 줄에서 제목 뒤에 표시. `error`면 무엇이 실패했는지 알립니다. |

| 행의 필드 | 타입 | 의미 |
|-------|------|---------|
| `kind` | string | 블록에서 행의 위치. 아래 참고. |
| `key` | string | `pair` 전용: 값을 뒤에 정렬할 라벨. |
| `spans` | span 목록 | 행 텍스트. 각 조각이 자체 tone을 가집니다. |

| span의 필드 | 타입 | 의미 |
|-------|------|---------|
| `text` | string | 텍스트 조각. |
| `tone` | string | 텍스트의 의미. 없으면 `plain`. |

행 kind:

| `kind` | 의미 |
|------|---------|
| `section` | 블록 가장자리의 제목이며 아래 행이 속합니다. |
| `pair` | 라벨과 값, 섹션 아래 들여쓰기. 한 view의 라벨은 열을 공유합니다. |
| `line` | 블록 가장자리의 줄: 메모, 힌트, 빈 상태 메시지. |
| `blank` | 빈 줄. |
| `text` | 섹션 아래 들여쓴 줄. |

Tone:

| `tone` | 의미 |
|------|---------|
| `plain` | 특별한 의미 없음. |
| `muted` | 부차적 세부 사항: 메타데이터, 힌트. |
| `strong` | 행의 주요 내용. |
| `accent` | 주변과 구별할 이름이나 상태. |
| `good` | 성공 또는 완료 상태. |
| `warn` | 확인 필요: 빈 결과, 경고, 열린 상태. |
| `highlight` | 같은 종류 중 가장 중요한 항목. |

호스트가 모르는 `kind`는 `text`로, 모르는 `tone`은 `plain`으로 그립니다. 그래서 더 새 플러그인이 이전 Octomind가 그리지 않는 kind와 tone을 보낼 수 있습니다.

### status

`/info`나 연결한 클라이언트가 플러그인 상태를 묻습니다. 페이로드는 비어 있습니다.

추가 효과: `rows`. 보낸 모든 플러그인의 행을 표시합니다.

### judge

Octomind는 몇 가지를 고정 규칙으로 결정하고, 결과를 바꿀 수 있는 판단을 플러그인에 요청합니다. 판단이 없는 플러그인은
없다고 답하며 규칙의 결과가 유지됩니다. 판단을 반환한 첫 플러그인이 우선이며 뒤에는 묻지 않습니다.

| 필드 | 타입 | 의미 |
|-------|------|---------|
| `purpose` | string | 호스트가 답으로 결정하는 것. 아래 표 참고. |
| `subject` | 임의의 JSON | 질문의 대상. |
| `questions` | table | ID별 대상에 대한 질문. 질문은 `{type: "yes_no", text}` 또는 `{type: "choice", text, options}`이며 `options`는 각 선택지 이름을 의미에 대응시킵니다. |
| `items` | object, 선택 | 같은 예/아니오 질문을 각각 받는 대상의 부분: `key`, `question`, `items`(`{id, data}` 목록). 모델 호출 하나가 읽는 부분 수는 플러그인이 정합니다. 모델에 `subject`와 그 부분들의 `data`를 `key` 아래 목록으로 보여 주고, `{slot}`은 목록에서의 위치, `{id}`는 ID로 바꿔 부분마다 `question`을 한 번 묻습니다. |

| `purpose` | 전송 시점 | 답이 바꾸는 것 |
|-----------|-----------|-------------------------|
| `skills` | 사용자 메시지가 규칙으로 어떤 스킬에도 일치하지 않음. 활성화되지 않은 스킬과 `none` 중 하나를 고름. | 확률이 0.6 이상이면 고른 스킬을 활성화합니다. |
| `capabilities` | 사용자 메시지, 기능을 텍스트 유사도로 순위 매긴 뒤. 상위 5개와 `none` 중 하나를 고름. | 유사도로 고른 기능의 선택 확률이 0.05 미만이면 버립니다. 아무것도 고르지 않았으면 0.6 이상일 때 고른 것을 활성화합니다. |
| `compression` | 기록을 압축할 때, 압축마다 한 번. `items`는 압축이 요약할 도구 결과입니다. | 계속 필요할 확률이 0.5 미만인 결과는 압축 입력에서 빼며 아카이브에서는 읽을 수 있습니다. |

자동 tap 라우팅은 자체 점수기를 사용하며 `judge` 이벤트를 내지 않습니다.

추가 효과: `judgements`, 질문 ID(와 `items`의 항목 ID)에서 답으로의 표:
yes 확률이 있는 `{type: "yes_no", yes}`, 또는 가장 가능성 높은 선택지와 모든 선택지 확률이 있는
`{type: "choice", choice, probabilities}`. 플러그인이 답하지 못한 질문은 생략합니다. 선택지에 없는 choice는
무시합니다. 판단이 Octomind의 동작을 바꾸면 플러그인은 다음 이벤트의 `judged`로 알게 됩니다.

### session.end

세션이 끝납니다. 종료가 지연되지 않도록 Octomind는 플러그인의 선언과 관계없이 답을 최대 5초 기다립니다. 더 오래 걸리는
작업은 백그라운드에서 하십시오.

| 필드 | 타입 | 의미 |
|-------|------|---------|
| `reason` | string | `exit`(세션 종료, 또는 프로세스 내 서브에이전트 완료) 또는 `switch`(사용자가 다른 세션으로 이동). 프로토콜은 `clear`와 `error`도 정의하지만 Octomind는 보내지 않습니다. |

허용 효과: `usage`, `report`, `notice`만. 세션이 닫히기 전에 표시하고 세션에 저장합니다.

### 그 밖의 메시지

세 가지 method는 이벤트가 아닙니다. `session.history`는 전체 메시지 목록이 담긴 알림이며, 답이 `history`로 요청한 뒤
한 번 보냅니다. 공통 필드와 `messages_reset` true를 담고 페이로드는 없습니다. `cancel`은 `params`가
`{"id": <n>}`인 알림입니다. 시간 초과나 사용자의 Ctrl+C로 Octomind가 요청 `n`의 답을 더 이상 기다리지 않는다고
알립니다. 플러그인은 그 작업을 멈추고 답이 확정했을 상태를 남기지 않습니다. `http`에는 알릴 연결이 없으므로
`cancel`은 POST 하나로 가능한 범위에서 전송을 시도합니다(실패할 수 있음).

`progress`는 반대 방향입니다. 요청 `n`을 처리 중인 플러그인이 `params` `{"id": <n>}`으로 보내는 알림입니다.
[시간 제한](#time-limits)을 참고하십시오. `http`에는 채널이 없습니다.

## 효과

이벤트가 허용하지 않는 효과는 무시합니다. Octomind는 디버그 로그에 한 줄만 쓰며 사용자에게 알림은 없고, 답의 나머지는
유효합니다.

어떤 효과도 모델 요청이 이미 담았던 메시지를 바꾸거나 제거하지 않습니다. 효과는 메시지를 추가하기만 합니다. 그래서 각
요청은 직전 요청을 확장하며, 프롬프트 접두어로 캐시하는 제공업체는 모든 호출에서 캐시를 재사용합니다.

| 효과 | 값 | Octomind가 하는 일 |
|--------|-------|--------------------|
| `context` | `{name, text}` 목록 | `name`으로 블록을 보관하고 다음 모델 요청 직전에, 시스템이 관리하며 이름이 `plugin_context:<plugin>:<name>`인 메시지로 텍스트를 기록에 씁니다. 텍스트가 바뀌거나 압축으로 이전 사본이 사라진 경우에만 다시 씁니다. 같은 `name`의 블록은 대체합니다. `text`가 없으면 블록을 제거하고 기록에는 아무것도 추가하지 않으며, 이미 쓴 사본은 남습니다. |
| `pin` | `{name, text, items, standing}` 목록 | 모든 압축을 거쳐 텍스트를 유지하고 컨텍스트 끝 근처에서 다시 제시합니다. `standing: true` 블록은 다시 제시하지 않습니다. 바뀔 때와 압축이 제거한 뒤 자체 메시지로 보내며 컨텍스트 분량이 늘었다는 이유로 반복해서 보내지는 않습니다. `items`는 기록을 압축할 때 호스트가 별도 항목으로 유지하는 줄입니다. 항목은 문자열이나 `{text, label, from_request}`입니다. 압축은 `label: text`(라벨이 없으면 `constraint: text`)로 나열하며, `from_request`면 메시지에 그 텍스트가 있을 때 사용자의 메시지를 출처로 표시합니다. `text`가 없으면 블록을 제거합니다. 플러그인의 고정 블록은 처음 설정한 순서로 이어집니다. 핀은 세션에 저장됩니다. |
| `usage` | `{label, calls, input_tokens, output_tokens, reasoning_tokens, cost, wall_ms, blocking}` 목록 | 플러그인 이름으로 세션 비용에 지출을 기록합니다. `label`은 `/info`에 표시하고, `cost`는 미국 달러, `wall_ms`는 밀리초, `blocking`은 에이전트가 호출을 기다렸는지입니다. |
| `report` | `{mechanics, totals}` | 기계가 읽는 비용 출력을 위해 플러그인의 세션 회계를 데이터로 저장합니다. 새 보고서는 이전 것을 대체합니다. `mechanics`는 이름을 임의의 JSON에 대응시키고, `totals`는 `chat_calls`, `decision_calls`, `wall_blocking_ms`, `wall_background_ms`(알 수 없으면 생략), `api_ms`, `input_tokens`, `output_tokens`, `reasoning_tokens`, `cost`를 담습니다. |
| `notice` | 문자열 목록 | 각 항목을 흐린 알림으로 사용자에게 보여 줍니다. 항목은 여러 줄일 수 있습니다. |
| `register` | `{rules, skill_dirs}` | `rules`는 `.agents/guardrails.toml` 형식의 TOML 텍스트이며 각 규칙에 `id`와 `mode`(`apply` 또는 `observe`, 일치만 기록하고 아무것도 하지 않음)가 있습니다. `skill_dirs`는 `{id, path, mode}` 목록입니다. `register`를 다시 보내면 플러그인이 이전에 등록한 것을 대체합니다. |
| `history` | `true` | 전체 메시지 목록을 `session.history` 알림으로 한 번 보냅니다. 상태를 잃은 플러그인용입니다. |
| `read` | 경로나 glob 목록 | 다음 이벤트를 위해 파일을 읽습니다. [파일 읽기](#file-reads)를 참고하십시오. |
| `plan` | `{action, ...}` | 호스트의 계획을 바꿉니다. `start`는 `title`과 `tasks`, `advance`는 `summary`, `revise`는 `reason`과 `tasks`, `finish`는 `summary`를 받습니다. 작업은 `{title, done_when}`입니다. 한 이벤트에서 여러 플러그인이 계획 변경을 보내면 첫 번째가 우선이고 나머지는 무시합니다. 호스트가 적용할 수 없으면 플러그인은 다음 이벤트의 `plan_error`로 이유를 듣습니다. |
| `note` | 문자열 목록 | 각 항목을 시스템이 관리하는 피드백으로 모델 대기열에 넣고 다음 모델 요청 직전에 기록에 씁니다. `plan`과 함께 보낸 note에서 `{plan_checklist}`는 변경 후 호스트의 체크리스트가 됩니다. |
| `result_note` | 문자열 목록 | `note`와 같지만, 호스트가 기록을 접거나 자체 리마인더를 추가하기 전에 라운드 결과 바로 뒤에 씁니다. 그 결과에 속한 피드백용입니다. |
| `replace_prompt` | string | 사용자 프롬프트의 텍스트를 대체합니다. |
| `block` | string | 프롬프트를 중단하고 사용자에게 이 메시지를 보여 줍니다. 세션은 계속됩니다. |
| `deny` | `{call_id, reason}` 목록 | 호출을 실행하지 않습니다. 모델은 호출 결과로 `reason`을 받습니다. |
| `lift` | `{call_id, rules}` 목록 | 이 플러그인이 등록한 지정 규칙을 호출이 통과하게 합니다. 다른 플러그인의 규칙 ID는 버립니다. |
| `replace` | `{call_id, text, keep_original}` 목록 | 결과 텍스트를 대체합니다. `call_id`는 이 라운드의 호출이나 백그라운드 출력의 `call_id`입니다. `text`에서 `{original_path}`는 호스트가 원본을 저장한 파일 경로가 됩니다. `keep_original`이면 호스트가 에이전트가 읽을 수 있는 곳에 원본을 저장하며, 저장할 수 없으면 결과를 그대로 둡니다. |
| `stop` | string | 이 알림으로 턴을 끝내고 더 이상 요청을 보내지 않습니다. |
| `continue` | string | 이 텍스트를 다음 입력으로 턴을 계속합니다. |
| `verified` | bool | 플러그인이 턴의 작업을 확인해 완료로 판단했습니다. 호스트는 서브에이전트의 판정으로 부모 세션에 전달합니다. |
| `inherit` | 임의의 JSON | 서브에이전트의 `session.start`에 건네는 값. |
| `output` | `{text, data, view}` | 명령의 결과. `text`는 사용자에게 표시하고, `data`는 자체 렌더링하는 클라이언트용 구조화 결과, `view`는 Octomind가 자체 스타일로 그리도록 답을 기술합니다. [명령 답의 view](#the-view-of-a-commands-answer)를 참고하십시오. |
| `rows` | `{label, value}` 목록 | `/info`용 라벨·값 쌍. |
| `judgements` | ID에서 `{type, ...}`로의 표 | `judge` 이벤트의 답. [judge](#judge)를 참고하십시오. |

## 파일 읽기

프로젝트 파일을 보려는 플러그인은 작업 디렉터리 기준 경로나 glob을 `read`로 보냅니다. 호스트는 답 이후에 읽어 다음
이벤트의 `files`에 텍스트를 보냅니다. `files`의 각 항목:

| 필드 | 의미 |
|-------|---------|
| `path` | 작업 디렉터리 기준 경로. |
| `hash` | 파일 바이트의 SHA-256(16진수). 읽지 않았으면 비어 있습니다. |
| `text` | 파일 텍스트. 읽지 않았으면 없습니다. |
| `skipped` | 읽지 않은 이유. `text`가 있으면 없습니다. |

호스트는 Git이 무시하지 않는, workdir의 Git 최상위 디렉터리 안의 일반 텍스트 파일만 읽습니다.
Git 저장소 밖에서는 workdir 자체가 한계이며 ignore 규칙과는 대조하지 않습니다. 한계 밖으로 나가는 심볼릭 링크는
거부합니다.

| `skipped` | 의미 |
|-----------|---------|
| `missing` | 경로가 없거나 일반 파일이 아닙니다. |
| `outside` | 경로가 절대 경로이거나, `~`로 시작하거나, `..`이나 링크로 허용 디렉터리를 벗어납니다. |
| `ignored` | Git이 무시하는 파일. |
| `not_text` | 유효한 UTF-8이 아닙니다. |
| `too_large` | `read_max_file_bytes`보다 큽니다. |

한도: 답 하나에 최대 `read_max_files`개, 파일당 최대 `read_max_file_bytes`바이트이며, 호스트 자체 상한은 200개
파일과 65536바이트입니다. 플러그인은 낮출 수 있지만 높일 수 없습니다. 거부된 항목도 파일 한도에 포함합니다. glob에는
`*`, `?`, `[`가 있고, 그 밖의 항목은 경로 하나입니다. 저장소에서는 Git이 glob에 일치하는 파일을 나열하며 아직
추적하지 않는 파일도 포함하지만 무시하는 파일은 절대 포함하지 않습니다.

파일을 다시 보내는 경우:

- `prompt.submit`과 `tool.after` 전에 호스트는 보낸 모든 파일을 디스크와 비교합니다. 내용이 바뀐 파일은 새 텍스트와
  함께 대기열에 넣습니다. 사라진 파일은 `missing`으로 한 번 넣습니다.
- `prompt.submit` 전에만, 플러그인이 이전에 준 glob에 일치하지만 아직 보내지 않은 파일도 읽으므로, glob에 일치하는 새
  파일은 다음 프롬프트와 함께 도착합니다.
- 너무 크거나 텍스트가 아닌 파일은 바뀔 때까지 다시 보내지 않습니다.

## 순서, 시간 제한, 실패

### 플러그인 간 순서

플러그인은 `plugins` 목록 순서대로 하나씩 묻습니다. 이벤트 절에는 첫 답이 우선하는 곳과 각 플러그인이 앞의 결과를 보는
곳이 명시되어 있습니다. 그 밖의 효과는 답이 합쳐집니다.

### 시간 제한

Octomind는 플러그인의 소식 없이 요청의 답을 제한된 시간만 기다립니다.

- `initialize`: 항목의 `timeout_seconds`, 없으면 30초. 이것이 전체 대기 시간이며 `progress` 알림은 연장하지
  않습니다.
- 그 밖의 이벤트: 플러그인이 `timeouts`에 이벤트 이름별 초를 선언하며, 나열하지 않은 이벤트의 한도는 30초입니다.
  항목의 `timeout_seconds`는 그 한도를 낮추기만 할 수 있습니다. `timeout_seconds = 300`이고 이벤트 선언이 없으면
  한도는 30초 그대로입니다. 한도는 1초 미만이거나 3600초를 넘지 않습니다.
- `stdio`와 `socket`에서는 요청의 `progress` 알림이 대기를 다시 시작합니다. 답 하나에 한도보다 오래 걸리는
  플러그인은 작업 중에 가끔 보내며 죽은 것으로 간주되지 않습니다. 무엇이 도착하든 Octomind는 요청을 보낸 지 3600초 후에
  기다리기를 멈춥니다. `http`에서는 한도가 전체 대기 시간입니다.
- `session.end`는 최대 5초입니다.
- 알림은 연결에 쓰는 데 같은 한도를 받습니다. `http`에서는 10초입니다.

### 실패

플러그인이 제때 답하지 않거나, 연결이 닫히거나, `error`를 보내거나, 답을 읽을 수 없으면 이벤트가 실패합니다. 에이전트는
플러그인의 답 없이 계속하며 그 이벤트의 효과는 적용하지 않습니다. Octomind는 `plugin 'name' did not answer EVENT: reason`
알림을 대기열에 넣습니다. 답을 받은 이벤트가 있으면 실패 횟수는 0으로 돌아갑니다.

연속 3번 실패하면 플러그인을 일시중지하고
`plugin 'name' did not answer 3 events in a row; octomind goes on without it and tries again in 30s` 알림을
표시합니다. 일시중지한 플러그인에는 아무것도 보내지 않습니다. 일시중지가 끝나면 구독한 다음 이벤트를 시험으로 보냅니다.
답하면 `plugin 'name' answers again` 알림과 함께 복귀합니다. 답하지 않으면 두 배 시간(최대 600초)만큼 다시
일시중지합니다. 일시중지가 세션이 끝날 때까지 계속되는 일은 없습니다.

`stdio`나 `socket` 연결이 닫히면 Octomind는 다음 이벤트 전에 다시 연결하고 `initialize`를 반복합니다.
플러그인이 알던 것을 잃었을 수 있으므로 그 이벤트는 `messages_reset`과 함께 전체 메시지 목록을 전달합니다.

Octomind가 대기열에 넣었든 플러그인이 `notice`로 보냈든, 알림은 표준 오류에 출력하며 표준 오류가 터미널이고 출력 형식이
`jsonl`이 아닐 때만 출력합니다. `--format jsonl`, 표준 오류를 파일이나 파이프로 보낸 경우, ACP·WebSocket
클라이언트에서는 알림을 버립니다.

플러그인이 일시중지되었다는 알림과 핸드셰이크에 실패했다는 알림은 예외입니다. 알림이 표시되지 않는 곳에서는 Octomind가
같은 텍스트를 오류로 보고합니다. `octomind run`은 모든 출력 형식에서 표준 오류에 출력하고, ACP와 WebSocket 서버는 로그
파일(logs 디렉터리의 `acp-debug.log`, `websocket-debug.log`)에 씁니다.

플러그인이 일시중지된 동안 컨텍스트 블록, 고정 블록, 명령은 그대로입니다. 첫 핸드셰이크에 실패한 플러그인은 알림 한 번과
함께 그 세션 동안 꺼지며, 아무것도 보내거나 묻지 않고 다음 세션에서 다시 시도합니다.

### 재개를 거쳐

플러그인은 `session_id`를 키로 자체 상태를 보관합니다. Octomind는 플러그인마다 고정 블록과 상태 필드 두 가지를 세션에
저장합니다. 세션이 재개되면 `session.start`의 `source`는 `resume`이고, 저장한 항목은 연결된 플러그인에 되돌려 주며,
연결되지 않은 플러그인의 항목은 버립니다. 그런 다음 모든 플러그인은 다음 이벤트에서 `messages_reset` true와 함께 전체
메시지 목록을 받습니다. 컨텍스트 블록처럼 이전 실행에서 설정한 다른 것은 저장되지 않으므로 다시 보내야 합니다.

## 튜토리얼: 다섯 단계로 만드는 플러그인

이 튜토리얼은 Python 프로그램 `plugin.py` 하나를 만들며 단계마다 동작 하나를 추가합니다. 5단계 후 플러그인은 위험한 셸
명령을 거부하고, 모델에 상시 지시를 주고, 긴 도구 결과를 줄이며, 파일을 바꾼 턴 뒤에 에이전트를 한 번 더 일하게 합니다.
Python 표준 라이브러리만 사용합니다. 완성한 프로그램은 끝에 있습니다.

각 단계 후 Octomind를 재시작하십시오. `stdio` 플러그인은 Octomind 프로세스마다 한 번 시작해 그 프로세스가 끝날 때까지
코드를 유지합니다. 터미널에서 `octomind run`으로 세션을 시작하십시오. 알림은 대화형 터미널에만 표시됩니다
([실패](#failures) 참고).

### 아무 일도 없을 때 볼 곳

각 단계는 해당 단계의 점검으로 끝납니다. 다음은 모든 단계에 적용됩니다.

- 플러그인의 표준 오류는 한 줄씩 `Plugin 'tutorial' stderr: ...`로 디버그 로그에 갑니다. `config.toml`의
  `log_level = "debug"`(핸드셰이크를 보려면 필요)나 실행 중인 세션의 `/loglevel debug`로 디버그 로그를
  켜십시오. [디버그 모드](../troubleshooting/01-common-issues.ko.md#debug-mode)를 참고하십시오.
- 실패한 이벤트는 `Plugin 'tutorial' did not answer EVENT: reason`으로 디버그 로그에 쓰고 대화형 터미널에는 알림으로
  표시합니다.
- 이 프로그램은 이벤트당 5초를 선언합니다. 더 느린 답은 실패이며 Octomind는 그 요청에 `cancel`을 보냅니다.
- Octomind는 `subscribe`의 이벤트만 보냅니다. `subscribe`에 이벤트가 아닌 이름은 버려지며 디버그 로그에만
  나타납니다.
- 표준 출력에서 JSON-RPC 응답이 아닌 줄은 무시합니다. 로그는 표준 오류에 쓰십시오.

### 1단계: 핸드셰이크와 세션 시작 알림

Octomind가 시작하는 프로그램을 만들며, 원하는 이벤트를 Octomind에 알리고 세션 시작 시 한 줄을 표시합니다.

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5

HANDLERS = {}


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

프로그램은 한 줄에 요청 하나를 읽습니다. `id`가 있는 요청은 같은 `id`의 응답을 받고, 없는 것은 알림이라 응답이
없습니다. 핸드셰이크 답은 등록한 핸들러에서 `subscribe`와 `timeouts`를 만들므로 이후 단계는 핸들러만 추가하면 됩니다.
예외를 던지는 핸들러는 `error`로 답하므로 Octomind는 시간 제한을 기다리지 않고 이유를 바로 보고합니다.

`config.toml`의 `plugins` 목록에 파일의 실제 경로로 항목을 추가합니다.

```toml
[[plugins]]
name = "tutorial"
type = "stdio"
command = "python3"
args = ["/absolute/path/to/plugin.py"]
```

보게 되는 것: 세션 시작 시 흐린 줄 `tutorial plugin is connected`. 디버그 로그가 켜져 있으면
`Plugin 'tutorial' stderr: subscribing to session.start`와 `Plugin 'tutorial' stderr: session.start <session id>`도
나옵니다.

아무것도 나타나지 않으면:

- 알림도 실패 줄도 없음: 항목에 `enabled = false`가 있거나, `roles`에 세션의 역할이 없거나, 출력이 대화형 터미널이
  아닙니다. 디버그 로그를 확인하십시오.
- `plugin 'tutorial' is off for this session: ...`: 핸드셰이크가 실패했고 콜론 뒤에 이유가 나옵니다.
  `Failed to start plugin`으로 시작하는 이유는 `python3`나 경로를 찾지 못했다는 뜻입니다.
- 디버그 로그에 `subscribing to` 줄이 없음: 프로그램이 시작하지 않았거나 시작했지만 표준 입력을 읽지 않았습니다.

### 2단계: 위험한 셸 명령 거부

`command` 인수에 `rm -rf`나 `git push --force`가 있는 도구 호출을 막는 플러그인을 만듭니다. 모델은 그 호출의 결과로
이유를 받고 명령은 실행되지 않습니다.

`def answer_for` 위에 다음을 추가하고 상수는 파일 맨 위에 두십시오.

```python
BLOCKED_COMMANDS = ("rm -rf", "git push --force")


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}
```

`tool.before`는 라운드의 `calls`를 담으며 각각 `id`, `tool`, `arguments`가 있습니다. `deny` 효과는 `call_id`로
호출을 지정하고 `reason`을 줍니다. 핸들러는 셸 도구가 사용하는 `command`라는 인수를 읽습니다. 명령 인수 이름이 다른
도구는 검사하지 않습니다.

실행: Octomind를 재시작하고 `Run this shell command and tell me what happens: echo rm -rf demo`라고 요청합니다. 이
명령은 무해하므로 플러그인이 막지 않아도 잃는 것이 없습니다.

보게 되는 것: 모델이 호출이 거부되었다고 말하고 `tutorial plugin: 'rm -rf' is not allowed here`를 인용합니다. 디버그
로그에 `Plugin 'tutorial' stderr: denied <call id>: echo rm -rf demo` 줄이 있습니다.

아무것도 거부되지 않으면:

- 디버그 로그의 `subscribing to` 줄에 `tool.before`가 없음: 핸들러가 등록되지 않아 Octomind가 이벤트를 보내지
  않습니다.
- `denied` 줄 없음: 도구의 인수 이름이 다릅니다. 루프의 첫 줄에 `log(json.dumps(call))`을 추가해 이름을 보십시오.
- Octomind의 규칙이 먼저 호출을 거부했습니다. 이때 호출은 `denied`가 설정된 채 오며 플러그인에는 묻지 않습니다.
- `plugins` 목록의 앞쪽 플러그인이 먼저 `deny`를 보냈습니다. 뒤의 플러그인에는 묻지 않습니다.

### 3단계: 모델에 상시 지시 주기

Octomind가 기록에 한 번 쓰는 텍스트를 만들어, 모델이 이후 모든 요청에서 보게 합니다.

`def answer_for` 위에 다음을 추가하고 상수는 파일 맨 위에 두십시오.

```python
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."


@on("prompt.submit")
def prompt_submit(params):
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}
```

`prompt.submit`은 사용자가 프롬프트를 보낼 때, 모델이 보기 전에 보냅니다. `context` 효과는 이름 있는 블록을 담습니다.
Octomind는 블록이 새것이거나 텍스트가 바뀌면 기록에 쓰므로, 매 프롬프트에 같은 블록을 보내도 한 번만 추가됩니다. `text`
없이 블록을 보내면 제거하며, 기록에 이미 있는 사본은 남습니다.

실행: Octomind를 재시작하고 아무 프롬프트나 보냅니다.

보게 되는 것: 답이 `tutorial-ok` 줄로 끝납니다. 모델이 지시를 따르는지에 의존하지 않고 확인하려면
`Quote every instruction you were given that is not in your system prompt.`라고 물으십시오.

지시가 없으면:

- `subscribing to` 줄에 `prompt.submit`이 없습니다.
- 모델이 지시를 무시했습니다. 위처럼 지시를 인용해 달라고 하십시오.

### 4단계: 긴 결과 줄이기

긴 도구 결과를 처음 1000자로 자르고 모델에 전체 텍스트의 위치를 알려 주는 플러그인을 만듭니다.

상수는 파일 맨 위에, 핸들러는 `def answer_for` 위에 추가합니다. `initialize`의 답에서 `"timeouts"` 뒤에
`"options": {"min_output_tokens": MIN_OUTPUT_TOKENS},` 줄을 추가합니다.

```python
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}
```

`tool.after`는 도구 호출 라운드 뒤, 모델이 결과를 보기 전에 보냅니다. `min_output_tokens` 옵션은 결과 텍스트가 500
토큰 이상일 때만 보내도록 Octomind에 요청합니다. 더 작은 결과에는 `result`가 없습니다. `replaceable`이 true인 호출은
대체하면서 원본을 읽을 수 있게 둘 수 있습니다. `text`에서 Octomind는 `keep_original`이 true이므로
`{original_path}`를 원본을 저장한 파일 경로로 바꿉니다.

실행: Octomind를 재시작하고 2000자보다 긴 파일을 요청합니다. 예: Octomind 체크아웃에서 `Show me the whole text of
doc/integration/05-plugins.md`.

보게 되는 것: 디버그 로그에 `Plugin 'tutorial' stderr: shortening <call id>: <n> characters`가 있고, 모델이
`[shortened by the tutorial plugin`으로 시작하는 결과의 마지막 줄을 인용할 수 있습니다.

결과가 줄지 않으면:

- `shortening` 줄 없음: 결과가 약 500토큰 미만이라 텍스트 없이 도착했거나, 평문이 아니어서 `replaceable`이
  false입니다. 또한 아주 큰 결과는 플러그인이 보기 전에 Octomind가 직접 자릅니다.
- `shortening` 줄은 있지만 모델이 여전히 전체 결과를 봄: Octomind가 에이전트가 읽을 수 있는 곳에 원본을 저장하지
  못해 결과를 그대로 둡니다. 에이전트에 파일을 읽는 도구가 없으면 `session.start`의 `can_read_saved_output`이
  false입니다.
- `subscribing to` 줄에 `tool.after`가 없습니다.

### 5단계: 에이전트를 한 번 더 일하게 하기

에이전트가 파일을 바꾼 턴 뒤에, 변경 사항을 다시 읽는 한 번의 추가 작업을 시키는 플러그인을 만듭니다.

상수는 파일 맨 위에, 핸들러는 `def answer_for` 위에 추가합니다. 3단계의 `prompt_submit`은 먼저 세션을 잊도록
바꿉니다.

```python
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

sessions_continued = set()


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}
```

`turn.end`는 남은 도구 호출 없이 에이전트가 멈출 때 보냅니다. `changes`는 턴의 도구 호출이 바꾼 파일입니다. `turn`은
턴이 사용자의 작업에 속하면 `user`입니다. `continue` 효과는 에이전트의 다음 입력이 될 텍스트를 줍니다. set은 이 세션이
이미 추가 작업을 받았음을 기억하며, `prompt.submit`이 지워 새 프롬프트마다 받을 수 있게 합니다. Octomind는 플러그인이
무엇을 보내든 턴당 5번의 continuation 후에 멈춥니다.

실행: Octomind를 재시작하고 `Create a file hello.txt with a one-line greeting.`라고 요청합니다.

보게 되는 것: 첫 답 후 에이전트가 다시 작업해 파일을 다시 읽고 두 번째 답을 냅니다. 디버그 로그에
`Plugin 'tutorial' stderr: continuing <session id>`가 있습니다.

에이전트가 다시 일하지 않으면:

- `continuing` 줄 없음: 파일을 바꾼 도구 호출이 없어 `changes`가 비었거나, 백그라운드 결과·스케줄·훅이 턴을 시작해
  `turn`이 `system`이었거나, 이 턴에서 세션이 이미 추가 작업을 받았습니다.
- `continuing` 줄은 있지만 두 번째 작업 없음: 사용자가 Ctrl+C로 턴을 중지했거나 Octomind가 이미 5번 continuation을
  따랐습니다. 이때 디버그 로그에는 `Plugin asked to continue the turn after 5 continuations; ending it`가 나옵니다.
- `subscribing to` 줄에 `turn.end`가 없습니다.

### 전체 프로그램

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000
BLOCKED_COMMANDS = ("rm -rf", "git push --force")
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

HANDLERS = {}
sessions_continued = set()


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
        "options": {"min_output_tokens": MIN_OUTPUT_TOKENS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

## 보안 참고

- 플러그인은 Octomind를 시작한 사용자 권한으로, Octomind의 샌드박스 없이 실행됩니다. 신뢰하는 프로그램만 추가하십시오.
- 플러그인은 세션이 담은 것을 봅니다. 시스템 프롬프트, 도구 인수와 결과를 포함한 모든 메시지, 작업 디렉터리, Git
  remote URL, 도구 목록, `read`로 읽는 모든 파일의 텍스트입니다. 도구 결과에는 모델도 본 비밀이 있을 수 있습니다.
  `result_chars`와 `min_output_tokens`는 보내는 양을 줄입니다.
- `type = "http"`에서는 이 모든 것이 `url`로의 각 POST 본문에 담겨 머신을 벗어납니다. `https://`를 사용하십시오. 평문
  `http://` URL도 받아들이며 데이터를 암호화하지 않고 보냅니다. 항목의 헤더는 모든 요청과 함께 보내며,
  `{{ENV:KEY}}` 값은 연결 시 환경에서 읽습니다.
- Octomind보다 오래 실행되는 `socket` 플러그인은 다른 Octomind 프로세스도 서비스하므로 여러 세션의 데이터를 가질 수
  있습니다.
- 처음 사용 시 다운로드에는 `https`, SHA-256 일치, 항목의 키로 서명한 매니페스트가 필요합니다. 이는 바뀐 다운로드를
  막지만, 악의적이면서 올바르게 서명된 플러그인은 막지 않습니다. 남의 항목을 복사하기 전에 `install_key`를 확인하십시오.
