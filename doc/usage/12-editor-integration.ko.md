# 편집기 연동: ACP를 통한 Neovim, Zed, JetBrains

Neovim, Zed, JetBrains처럼 ACP를 지원하는 편집기나 클라이언트를 코딩 에이전트인 Octomind에 연결하는 가이드입니다. 실행
명령, 세션 설정, MCP 주입, 지원하는 프롬프트 내용, 문제 해결을 다룹니다.

## 시작하기

| 편집기 | ACP 에이전트를 실행하는 방식 | 섹션 |
|--------|----------------------------|---------|
| Neovim | 플러그인이 설정한 하위 프로세스 | [Neovim](#neovim) |
| Zed | 네이티브 외부 ACP 에이전트 | [Zed](#zed) |
| JetBrains IDE | AI Assistant 외부 ACP 에이전트 | [JetBrains IDE](#jetbrains-ides) |

Octomind는 JSON-RPC를 쓰는 stdio 위의 ACP 에이전트로 실행합니다.

```bash
octomind acp assistant
```

클라이언트에 실행 파일 `octomind`와 인수 `acp`, `assistant`를 설정하십시오. 편집기는 하위 프로세스로 실행해 stdio의
JSON-RPC로 통신합니다. 일반 ACP 트레이싱은 데이터 디렉터리의 `logs/` 하위 디렉터리의 파일에 기록됩니다. stdout은 JSON-RPC 전용으로
두고, ACP 로깅 초기화 전 실패는 프로세스 종료 상태와 stderr를 확인하십시오.

위치 인수인 역할/태그는 선택 사항입니다. 생략하면 설정의 기본 역할(제공되는 기본값 `assistant`)을 씁니다. `TAG`는 다음일 수 있습니다.

- 설정의 **로컬 역할 이름**, 또는
- 태그로 지정하는 **tap 에이전트**: 네임스페이스의 기본 에이전트 `<namespace>`(예: `developer`), 또는 비공개 tap의 변형
  `<namespace>:<variant>`(예: `acme:reviewer`).

tap 에이전트와 같은 이름의 로컬 역할이 우선합니다. `<namespace>:default`는 기본 에이전트 `<namespace>`입니다.

tap 역할은 다음으로 실행합니다.

```bash
octomind acp developer
```

태그를 생략하면 설정의 `default`(`assistant`)를 씁니다. tap 에이전트 이름은 설치/가져온 매니페스트에서 해석해야 합니다.
내장 기본 tap은 `muvon/tap`입니다.

각 ACP 세션은 백그라운드 inbox 모니터도 생성합니다. 사용자 프롬프트를 기다리지 않고 내부 대기열의 예약, 모니터, tap 실행,
분리된 작업, 스킬, 가드레일 피드백, 백그라운드 에이전트 결과를 처리하며, 편집기에는 사용자 쪽 메시지 청크로 도착합니다.
ACP는 `octomind run`이 소유한 `octomind send`나 웹훅 리스너를 시작하지 않습니다.

## 실행 명령 설정

| 플래그 | 설명 |
|------|-------------|
| `TAG` | 에이전트 이름(예: `developer`)이나 로컬 역할 이름. 생략하면 설정 기본값. |
| `--readonly` | MCP `readOnlyHint` 주석이 true인 도구만 제공·실행. 힌트 없는 도구는 변경 가능으로 간주하므로 셸이 없고 위임 불가. 모드는 세션 동안 고정되고 재개 시 복원. 모델이 호출할 수 있는 도구를 제한할 뿐, 직접 설정한 스크립트(스킬 `validate` 스크립트, 가드레일 스크립트, 훅)는 여전히 실행. |
| `--name`, `-n` | 다음 `new_session` 요청의 선호 세션 이름 |
| `--resume`, `-r` | 다음 `new_session`에서 이름으로 특정 세션 재개 |
| `--resume-recent` | 현재 작업 디렉터리의 가장 최근 세션 재개 |
| `--model`, `-m` | 이 에이전트가 시작하는 세션의 모델 이름 재정의(런타임 > 역할 > tap > 메인 `[model]`) |
| `--sandbox` | 실행 작업 디렉터리로 플랫폼 샌드박스 적용. 설정 레퍼런스 참고 |

이름 있는 세션이나 재개 대상은 해당 플래그를 편집기의 인수 목록에 넘기십시오.

```bash
octomind acp assistant --name editor-review
octomind acp --resume editor-review
octomind acp --resume-recent
```

모델을 재정의하거나 샌드박스를 요청하려면:

```bash
octomind acp assistant --model octohub:auto --sandbox
```

`--name`, `--resume`, `--resume-recent`는 첫 `session/new` 요청이 소비합니다. 모델 옵션은 ACP 프로세스 수명 동안
만들거나 로드한 세션에 적용합니다. 프로젝트 디렉터리에서 프로세스를 시작하십시오. `session/new`도 세션 작업 디렉터리를
제공합니다.

편집기 플러그인 설정 형식은 이 저장소에 구현되어 있지 않습니다. 클라이언트의 외부 에이전트 설정에서 위의 실행 파일과 인수
목록을 쓰십시오. 아래 프로토콜 예는 연결의 Octomind 쪽을 정의합니다.

## Neovim

> 아래 편집기 쪽 조각은 설명용입니다. 플러그인 설정 형태는 시간이 지나며 바뀌므로 각 플러그인의 최신 문서로 확인하십시오.

### CodeCompanion.nvim

CodeCompanion에는 내장 `octomind` 어댑터가 없으므로 Octomind를 커스텀 ACP 어댑터로 설정합니다. 설치한 CodeCompanion
버전에 맞게 조정하십시오.

```lua
require("codecompanion").setup({
  adapters = {
    octomind = function()
      return require("codecompanion.adapters").extend("octomind", {
        command = "octomind",
        args = { "acp", "assistant" },
      })
    end,
  },
  strategies = {
    chat = { adapter = "octomind" },
    inline = { adapter = "octomind" },
  },
})
```

다른 tap 에이전트를 고르려면 `assistant`를 `developer` 같은 이름으로 바꾸십시오. `{ "acp" }`는 설정 기본값
`assistant`를 씁니다.

### avante.nvim

```lua
require("avante").setup({
  provider = "octomind",
  vendors = {
    octomind = {
      command = "octomind",
      args = { "acp", "assistant" },
    },
  },
})
```

## Zed

Zed는 네이티브 ACP를 지원하며 `agent_servers` 아래에 외부 ACP 에이전트를 설정합니다. 커스텀 에이전트 항목은
`"type": "custom"`과 `command`, `args`, `env`를 받습니다. Zed `settings.json`에 추가합니다.

```json
{
  "agent_servers": {
    "Octomind": {
      "type": "custom",
      "command": "octomind",
      "args": ["acp", "assistant"],
      "env": {}
    }
  }
}
```

`assistant`를 `developer` 같은 다른 에이전트 이름으로 바꾸거나, 두 번째 인수를 빼면 설정 기본값을 씁니다. 정식 스키마는
Zed의 외부 에이전트 설정 문서를 참고하십시오.

## JetBrains IDE

AI Assistant 플러그인으로 지원합니다. 외부 ACP 에이전트를 설정합니다.

1. **Settings > Tools > AI Assistant**를 엽니다
2. 외부 에이전트를 추가합니다
3. 명령을 `octomind acp assistant`로 설정합니다(`assistant`를 `developer` 같은 다른 에이전트 이름으로 바꾸거나, 생략해
   설정 기본값 사용)

정식 스키마는 JetBrains AI Assistant 외부 에이전트 문서를 참고하십시오.

## 세션 생성과 재개

ACP 클라이언트는 연결을 초기화한 뒤 세션을 만듭니다. 이 JSON-RPC 요청은 별도 줄로 보내며, 다음 요청 전에 각 응답을
기다리십시오. `/absolute/project`는 실제 프로젝트 경로로 바꾸십시오.

```jsonl
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{}}}
{"jsonrpc":"2.0","id":2,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[]}}
```

반환된 `sessionId`를 이후 요청에 사용합니다. 아래 `session-id-from-new`는 그 반환값입니다.

```json
{"jsonrpc":"2.0","id":3,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Explain the project structure."}]}}
```

에이전트는 `loadSession`을 지원한다고 알립니다. 클라이언트는 저장한 ID를 직접 복원할 수 있습니다.

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"session-id-from-new","cwd":"/absolute/project","mcpServers":[]}}
```

## MCP 서버 주입

편집기는 ACP `session/new`와 `session/load` 요청으로 Octomind 세션에 추가 MCP 서버를 주입할 수 있습니다. 동작:

- **세션별 범위**: 주입 서버는 세션별 설정 스냅샷에 병합하고 그 세션에만 역할의 `server_refs`에 추가합니다. 기본 설정은
  바꾸지 않습니다.
- **지원 전송**: `stdio`와 `HTTP`만. 초기화 중 HTTP MCP 지원(`mcp_capabilities.http = true`)을 알리므로
  클라이언트가 HTTP 서버를 제공합니다.
- **미지원 전송**: `SSE`와 알 수 없는 전송은 건너뜁니다(로그만, 연결 안 함).
- **시간 제한**: 주입 서버는 작업당 30초이며, 도구 진행이 유휴 기한을 초기화하고 절대 상한은 그 20배입니다.
- **자격 증명**: 현재 변환기는 stdio command/args와 HTTP name/URL은 복사하지만 ACP stdio `env` 항목과 HTTP
  `headers`는 무시합니다. 자격 증명은 Octomind 설정이나 부모 프로세스 환경에 설정하십시오.
- **이름 충돌**: 기존 설정 서버가 우선하며, 주입은 같은 이름 서버를 대체하지 않습니다. 역할 도구 필터는 여전히 적용되므로
  서버 참조 추가만으로 도구가 보인다는 보장은 없습니다.

포트 3000에서 이미 수신 중인 로컬 HTTP 서버:

```json
{"jsonrpc":"2.0","id":5,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[{"type":"http","name":"local_api","url":"http://localhost:3000/mcp","headers":[]}]}}
```

결과 도구는 `/mcp full`로 확인하십시오. 인증 TOML 서버 예는 [MCP 도구](07-mcp-tools.ko.md)를 참고하십시오.

## 파일, 이미지, 동영상 첨부

ACP는 텍스트 블록, 내장 텍스트 리소스(@ 멘션 파일), 로컬 파일 링크, 인라인 base64 이미지, MIME 타입이 `video/`로 시작하는
내장 blob 리소스를 받습니다. 프롬프트의 모든 이미지와 동영상을 첨부합니다. 오디오와 다른 blob 리소스는 여전히 지원하지
않습니다.

내장 텍스트는 주변 프롬프트 텍스트와 순서대로 URI 라벨이 붙은 펜스 블록으로 포함합니다.

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/src/main.rs","text":"fn main() {}"}}
```

리소스 링크는 해석 경로가 세션 작업 디렉터리 안에 있을 때만 UTF-8 텍스트로 읽습니다.

```json
{"type":"resource_link","name":"main.rs","uri":"file:///absolute/project/src/main.rs"}
```

그 디렉터리 밖의 링크(심볼릭 링크 탈출 포함), 원격 링크, 없는 파일, 디렉터리, 잘못된 UTF-8은 프롬프트에 짧은 안내를
남깁니다. Octomind는 원격 리소스 링크를 가져오지 않습니다. 내장·링크 텍스트는 도구 결과가 받는 프롬프트당 토큰 상한
`mcp_response_tokens_threshold`(기본 `20000`)를 공유하며, 넘는 텍스트는 알림과 함께 자릅니다.

구체적 이미지 예로, 이 JSON-RPC 프롬프트는 1픽셀 PNG를 첨부합니다.

```json
{"jsonrpc":"2.0","id":6,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Describe this image."},{"type":"image","mimeType":"image/png","data":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4//8/AAX+Av4N70a4AAAAAElFTkSuQmCC"}]}}
```

동영상은 파일의 base64 바이트로 리소스 블록을 만듭니다.

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/clip.mp4","mimeType":"video/mp4","blob":"BASE64_VIDEO_BYTES"}}
```

`BASE64_VIDEO_BYTES`를 인코딩한 동영상 데이터로 바꾸고, 블록을 텍스트와 함께 `session/prompt.params.prompt`에
넣으십시오. URI는 리소스 라벨이며 핸들러는 `blob`을 소비합니다. 선택한 모델이 보내는 미디어를 지원해야 합니다.

## 사용 가능한 슬래시 명령

ACP 에이전트는 현재 세션 중 **명령 이름 26개**를 알립니다. 이름은 **앞의 `/` 없이** 보내며 클라이언트가 표시할 때
붙입니다.

`help`, `role`, `model`, `done`, `info`, `clear`, `copy`, `context`, `list`, `session`, `run`, `workflow`, `mcp`,
`plan`, `prompt`, `image`, `video`, `loglevel`, `report`, `skill`, `effort`, `schedule`, `agents`, `usage`, `login`,
`exit`

참고:

- 메뉴는 등록 명령 일부를 빼고 지원하지 않는 이름 두 개도 포함합니다. `/share`, `/analyze`, `/rename`, `/reply`,
  `/status` 같은 명령은 ACP에서 알리지 않습니다. `/reply`는 입력하면 여전히 실행되지만 편집기 입력을 채우는 대신 인용을
  JSON 텍스트로 반환합니다.
- `/done`은 ACP에서 특별히 처리합니다. 대화를 압축하고 결과를 보고합니다. 뒤에 지침(`/done <instructions>`)을 넘기면
  에이전트는 먼저 압축해 압축 상태를 보낸 뒤 지침을 일반 프롬프트로 처리합니다.
- 알리는 이름 둘, `session`과 `agents`는 공유 슬래시 명령 디스패처에 연결되어 있지 않아 호출하면 ACP가 미지원으로
  보고합니다. 클라이언트 세션 관리는 ACP `session/new`/`session/load`를, 활동은 `/status agents`를 쓰십시오.
- `/workflow`는 tap 워크플로를 이름으로 실행합니다. 인수 없는 `/workflow`는 나열하고, `/workflow <name>`은 실행 없이 정의를
  보여 주고, `/workflow <name> <input>`은 실행해 끝나면 출력과 비용을 반환합니다. 디스크의 워크플로 파일은 여전히
  `octomind workflow` CLI로 실행합니다.
- `/effort`는 `low`, `medium`, `high`, `xhigh`, `max`를 받습니다(안내되는 입력 힌트는 앞의 셋만 표시).
- 임의 슬래시 입력을 지원하는 편집기는 메뉴에 없는 등록 명령도 보낼 수 있습니다. 알 수 없는 슬래시 명령은 모델에 도달하지
  않고 미지원 명령 응답을 받습니다.

임의 슬래시 입력을 받는 클라이언트:

```text
/info
/mcp full
/status agents
/effort high
/done Review the next requirement.
```

메뉴의 `/done` 설명은 자동 커밋을 언급하지만 핸들러는 대화를 압축합니다(세션에서 배우는 플러그인이 있으면 교훈 추출도
시작). 변경을 커밋하지 않습니다. 뒤 지침이 있는 `/done`은 프롬프트 경로에서 특별합니다.

### 프로그램 명령 실행

슬래시 메뉴 외에 클라이언트는 ACP 확장 전송 메서드 `_octomind/command`로 명령을 프로그램으로 호출할 수 있습니다. 요청은
`{ session_id, command, args }`를 담고 응답은 구조화 JSON 출력의 `{ success, output, error }`를 반환합니다.
`command` 값에는 앞 슬래시가 있어야 합니다.

```json
{"jsonrpc":"2.0","id":7,"method":"_octomind/command","params":{"session_id":"session-id-from-new","command":"/mcp","args":["list"]}}
```

바깥 `success`뿐 아니라 `output.command_type`과 명령별 데이터를 확인하십시오. 처리된 명령도 구조화 출력에 오류를 반환할
수 있습니다. 확장 메서드에는 프롬프트 경로의 `/done <instructions>` 후속 동작이 적용되지 않습니다.

## 비용과 사용량 보고

세션이 실행되면 에이전트는 세션 알림의 `_meta["octomind.usage"]` 페이로드에 `session_tokens`, `session_cost`,
`input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`를 담은
`SessionInfoUpdate` 알림을 냅니다. `_meta`를 통과시키는 클라이언트는 실시간 비용과 토큰 사용을 표시할 수 있습니다. 사용
블록의 형태(값은 예시):

```json
{"octomind.usage":{"session_tokens":1200,"session_cost":0.01,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":0,"cache_write_tokens":0,"reasoning_tokens":0}}
```

## 역할의 도구 선택

선택한 역할이 요청하는 MCP 서버와 도구 필터를 제어합니다. 이는 설정이며 독립 보안 경계가 아닙니다. 로컬 역할은
`[[roles]]`와 정확한 `name` 값으로 정의하십시오. 설정은 [역할](06-roles.ko.md), 프로세스 제한은
[설정 레퍼런스](../reference/03-config-reference.ko.md#root-level-settings)를 참고하십시오.

## 문제 해결

**에이전트를 찾을 수 없음:** 편집기가 실행 파일을 찾고 요청 역할이 해석되는지 확인하십시오. CLI 사용 가능 여부 확인:

```bash
command -v octomind
octomind acp --help
```

**응답 없음 / 멈춤:**

- 기본 제공 `octohub:auto` 프로필은 `octomind login`을 실행하고, 직접 제공업체 모델은 그 자격 증명 변수가 편집기 프로세스에
  도달하는지 확인하십시오
- 편집기가 셸 환경 변수를 상속해야 할 수 있습니다
- 런타임 오류는 `~/.local/share/octomind/logs/acp-debug.log`를 확인하십시오

**도구를 사용할 수 없음:**

- 역할의 `server_refs`와 `allowed_tools`가 맞는지 확인하십시오
- 구조화된 오류 세부는 `~/.local/share/octomind/logs/acp-errors.jsonl`을 확인하십시오

**에이전트가 전혀 시작되지 않음:**

- ACP 트레이싱/오류 싱크 초기화 실패는 `acp-init-errors.log`를 씁니다. 더 이른 설정/역할 실패는 여전히 stderr에 갈 수
  있으므로 클라이언트에서 자식 종료 상태와 stderr를 캡처하십시오.

위 경로는 macOS/Linux 기본입니다. Windows는 `%LOCALAPPDATA%/octomind/logs/`이며 `OCTOMIND_DATA_DIR`은 데이터 트리
전체를 옮깁니다. 기본 위치를 쓰는 셸:

```bash
octomind login
tail -n 50 "$HOME/.local/share/octomind/logs/acp-debug.log"
tail -n 20 "$HOME/.local/share/octomind/logs/acp-errors.jsonl"
```

**백그라운드 결과를 처리하는 동안 요청이 왜 기다리나요?** 프롬프트, 확장 명령, inbox 작업은 세션별 배타 잠금을 공유하며
한 세션에서 순차 실행합니다.

## 소스 참고

- [실행 플래그](../../src/commands/acp.rs)
- [세션, 프롬프트 내용, 메뉴, MCP 주입](../../src/acp/agent.rs)
- [명령 확장](../../src/acp/commands.rs)
- [로깅 초기화](../../src/acp/mod.rs)
- [데이터 경로](../../src/directories.rs)

## 함께 보기

- [ACP 프로토콜](../integration/02-acp-protocol.ko.md) — 전체 핸드셰이크, 기능, 세션 수명 주기
- [WebSocket 서버](../integration/01-websocket-server.ko.md) — 대체 연동 전송
- [CLI 레퍼런스](../reference/01-cli-reference.ko.md) — 전체 `octomind` 명령과 플래그
- [세션 명령](../reference/02-session-commands.ko.md) — 모든 대화형 세션 명령
