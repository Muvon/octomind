# 동적 MCP 서버: 런타임에 MCP 서버 추가

작업 중 도구가 더 필요할 때 내장 `mcp` 도구로 라이브 세션에서 MCP 도구 서버를 연결하고 관리합니다. 이후 세션에 어떤 연결을
유지할지 정하려는 사용자를 위한 가이드입니다.

## 시작하기

`mcp` 도구는 `runtime` 내장 MCP 서버에 있습니다. 역할에 그 서버가 포함되고 `runtime:mcp`나 `runtime:*`를 허용해야
합니다. 기본 제공 tap의 `octomind` 에이전트에는 이 도구가 있고, 기본 `assistant` 에이전트에는 없습니다.

```bash
octomind run octomind
```

서버를 추가하기 전에 AI에게 서버를 살펴보게 하십시오.

```text
List your MCP servers and tell me which are enabled.
```

AI는 이 JSON 인수 객체로 `mcp`를 호출합니다. 아래 JSON 예는 셸이나 슬래시 명령이 아니라 도구 인수입니다.

```json
{
  "action": "list"
}
```

결과는 `Configured servers:`와 `Dynamic servers:`를 구분합니다. 설정 행에는 서버 타입과 `active` 라벨이 있고, 동적 행은
enabled/disabled 상태를 보여 줍니다. 둘 다 저장한 도구 필터와 영속 표시가 있습니다. 설정의 `active` 라벨은 실시간 상태
점검이 아닙니다. 연결 진단은 `/mcp health`를 쓰십시오. 실제 목록은 역할, tap, 설정에 따라 다릅니다.

## 서버 연결

`add`는 연결 없이 서버를 등록하고, `enable`은 연결해 도구를 발견하고 AI에 노출합니다. 동적 등록은 현재 세션에 속합니다.

### Stdio 서버(로컬 도구)

`octocode`를 설치하고 Octomind 프로세스 PATH에서 쓸 수 있는 상태로 요청합니다.

```text
Add a stdio MCP server named octocode using command octocode, args ["mcp", "--path=."],
and timeout_seconds 240. Then enable it and report the tool names returned by the server.
```

대응하는 `mcp` 호출:

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240
}
```

```json
{
  "action": "enable",
  "name": "octocode"
}
```

기본 설정 템플릿의 Octocode 실행 인수를 씁니다. 도구 수나 집합이 고정이라고 가정하지 마십시오. `enable`이 반환한 이름을
쓰거나 `/mcp list`를 확인하십시오.

`timeout_seconds`는 선택이며 기본 **30**입니다. 도구 호출에서는 MCP progress에 재설정되는 유휴 기한입니다. 서버가
progress를 보고하거나 제한된 장시간 작업의 task를 반환할 수 없을 때만 올리십시오.

### HTTP 서버

`http://localhost:3000/mcp`에서 이미 실행 중인 MCP 서버에는 이 인수를 쓰십시오. URL을 서버의 실제 MCP 엔드포인트로
바꾸십시오. 일반 REST API URL로는 안 됩니다.

```json
{
  "action": "add",
  "name": "my_http_server",
  "server_type": "http",
  "url": "http://localhost:3000/mcp"
}
```

```json
{
  "action": "enable",
  "name": "my_http_server"
}
```

동적 도구는 `headers`, `env`, `cwd`를 받지 않습니다. 서버에 그 필드의 커스텀 값이 필요하면 TOML에 정의하십시오. 예를
들어 설정 디렉터리의 `.toml` 파일에 넣고 일치하는 역할로 다시 시작합니다. Octomind를 시작하기 전에 환경에
`MY_MCP_TOKEN`을 공급하십시오.

```toml
[[mcp.servers]]
name = "my_http_server"
type = "http"
url = "http://localhost:3000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["assistant"]
```

`auto_bind`는 전체 역할 이름과 정확히 일치합니다. 정적 서버 설정은
[설정 레퍼런스](../reference/03-config-reference.ko.md)를 참고하십시오.

### 도구 필터링

서버 목록의 실제 이름을 써서 원하는 필터를 `enable`에 넘기십시오. 예를 들어 서버가 `semantic_search`를 보고하면 그
도구만 노출합니다.

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_search"
  ]
}
```

끝의 `*`는 이름 접두사에 일치하고, `tools: []`는 전체 목록을 노출합니다. `enable`은 매번 이미 노출된 도구에 추가하므로,
범위를 좁히려면 먼저 서버를 `disable`하십시오.

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_*"
  ]
}
```

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": []
}
```

현재 동적 연결 경로는 `enable`에 준 필터를 적용합니다. `add`에 준 `tools` 값은 서버 설정에 저장하지만 동적
`enable`만으로는 적용하지 않습니다. 또한 `enable` 필터는 저장 설정에 되쓰지 않습니다. `persist`는 임시 필터가 아니라
등록한 설정을 저장합니다. 영속 제한은 서버를 처음 등록할 때 `tools`를 넣고, 같은 필터를 `enable`에도 넘기십시오. 예를
들어 위의 무제한 `add` 대신 이것을 씁니다.

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240,
  "tools": [
    "semantic_search"
  ]
}
```

저장(persist)한 뒤에는 다음 세션의 목록을 확인하십시오.

## 서버 영구 저장 또는 연결 해제

서버가 유용하면 `persist`로 저장합니다.

```json
{
  "action": "persist",
  "name": "octocode"
}
```

Octomind 설정 디렉터리에 `mcp-octocode.toml`을 씁니다. 설정에서 로드한 서버에도 작동합니다.

| persist 시점 상태 | 저장하는 `auto_bind` |
|---|---|
| 활성화, 현재 역할 있음 | 현재 역할 이름 그대로 |
| 비활성화 | 비움. 명시적 역할 `server_refs`로 여전히 서버 선택 가능 |

설정 디렉터리는 macOS/Linux는 `~/.local/share/octomind/config`, Windows는 `%LOCALAPPDATA%/octomind/config`입니다.
`OCTOMIND_DATA_DIR`이 설정되면 `$OCTOMIND_DATA_DIR/config`입니다. `OCTOMIND_CONFIG_PATH`로 시작 때 다른 디렉터리를
로드해도 `persist`는 항상 여기에 씁니다. 영속성을 시험할 때는 일반 데이터 디렉터리를 쓰십시오.

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run octomind
```

영속한 `mcp-*.toml` 파일은 일반 설정 파일 뒤에 로드하며 같은 이름의 서버를 재정의합니다. 서버 비활성화는 실시간 도구 목록에만 영향이 있고 저장 설정을 다시 쓰지 않습니다.

```json
{
  "action": "disable",
  "name": "octocode"
}
```

서버 사용을 멈추고 저장한 재정의를 제거하려면 따로 호출합니다.

```json
{
  "action": "unpersist",
  "name": "octocode"
}
```

```json
{
  "action": "remove",
  "name": "octocode"
}
```

`unpersist`는 `mcp-octocode.toml`만 삭제하며 라이브 서버를 끊거나 다른 설정 파일의 선언을 제거하지 않습니다. `remove`는
동적 항목을 등록 해제하고 프로세스를 정리하지만 저장 TOML은 삭제하지 않습니다.

## 자주 묻는 질문

**왜 `/mcp add`를 입력할 수 없나요?** 서버는 `mcp` 도구가 관리합니다. 사람용 `/mcp` 명령은 조회용이며 `info`(기본),
`list`, `full`, `health`, `dump`, `validate`만 지원합니다.

```text
/mcp
/mcp list
/mcp full
/mcp health
/mcp dump
/mcp validate
```

**왜 활성화가 실패하거나 도구를 노출하지 않나요?** stdio는 실행 파일과 인수를, HTTP는 실제 MCP 엔드포인트와 인증을
확인하십시오. `/mcp health`와 `/mcp full`을 쓰고 필터 문자열을 반환된 도구 이름과 비교하십시오. `mcp` 자체가 없으면
역할의 `server_refs`와 `allowed_tools`에 `runtime` 접근이 있는지 확인하십시오. tap 에이전트에는 `runtime` capability가
필요합니다.

**왜 서버가 다음 세션에 돌아오나요?** `disable`과 `remove`는 저장 설정을 바꾸지 않습니다. `unpersist`로 영속 재정의를
제거하고, 다른 선언이나 명시적 역할 참조를 확인하십시오.

## MCP 관리 레퍼런스

| Action | `action` 외 인수 | 효과 |
|---|---|---|
| `list` | 없음 | 설정·동적 서버를 상태와 함께 표시 |
| `add` | `name`, `server_type`. stdio는 `command`, HTTP는 `url` | 연결 없이 등록. 선택 `args`, `tools`, `timeout_seconds` |
| `enable` | `name`, 선택 `tools` | 연결하고 발견한 도구를 주어진 필터로 활성화 |
| `disable` | `name` | 등록은 유지하고 도구 비활성화 |
| `remove` | `name` | 동적 등록 제거. 설정 파일은 편집 안 함 |
| `persist` | `name` | 등록 설정 저장, `auto_bind` 설정 또는 비움 |
| `unpersist` | `name` | 대응 `mcp-<name>.toml` 재정의 삭제 |

세션 중에 에이전트를 만들려면 `action="create"`로 `tap`을 사용하십시오. 에이전트 설정과 실행은
[멀티 에이전트 위임](05-multi-agent-delegation.ko.md)을 참고하십시오.

구현: [런타임 서버 관리](../../src/mcp/runtime/dynamic.rs),
[도구 목록과 필터링](../../src/mcp/server.rs), [역할/서버 선택](../../src/config/mcp.rs).

## 함께 보기

- [설정 레퍼런스](../reference/03-config-reference.ko.md)
- [세션 명령](../reference/02-session-commands.ko.md)
- [멀티 에이전트 위임](05-multi-agent-delegation.ko.md)
