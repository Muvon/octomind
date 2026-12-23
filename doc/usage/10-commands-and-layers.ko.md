# 커스텀 명령, 에이전트, 프롬프트 템플릿

Octomind에 커스텀 명령, ACP 서브에이전트, 프롬프트 템플릿을 추가합니다. 설정 디렉터리의 TOML 파일에 정의합니다.

## 시작하기

제공되는 `reduce` 명령은 로컬 `reduce` 역할로 대화 기록을 압축합니다. 기존 세션에서:

```text
/run
/run reduce
```

Unix에서는 [설정 다시 로드](03-configuration.ko.md#reload-a-running-process-unix)로 기존 역할을 대상으로 하는 명령을 로드할
수 있습니다. 변경이 아래의 `analysis` 같은 `[[roles]]` 항목을 추가하면 다시 로드 전체를 거부하므로 Octomind를
재시작하십시오. 새로 실행하면 다음과 같습니다.

```bash
octomind run assistant
```

설정 위치와 로드 규칙은 [설정 레퍼런스](../reference/03-config-reference.ko.md)를 참고하십시오.

## 확장 유형

- **명령** — `/run <name>`으로 대화형으로 실행하는 ACP 기반 단계(`[[commands]]`).
- **에이전트** — `orchestration:tap`으로 위임하는 설치 또는 세션 비공개 tap 역할.
- **프롬프트** — `/prompt <name>`으로 대기열에 넣는 재사용 프롬프트 템플릿(`[[prompts]]`).

모두 사용자 정의(또는 tap 제공)입니다. 기본 설정은 명령 하나(`reduce`)와 에이전트 하나(`context_gatherer`)를
제공합니다.

## 커스텀 명령

명령은 `/run <name> [input]`으로 실행하며 ACP(Agent Client Protocol)로 동작합니다. 모델, 시스템 프롬프트, MCP 도구
접근은 `[[roles]]` 설정에 있고, 명령은 `command` 필드로 역할을 참조합니다.

`octomind acp <role>`로 쓴 명령은 세션 자체 프로세스 안에서 실행하므로 따로 시작하는 것이 없습니다. 다른 프로그램은 자식
프로세스로 시작하며 stdio로 ACP 통신을 해야 합니다. `octomind acp`도 자체 프로세스를 받는 경우는
[에이전트 위임](../integration/02-acp-protocol.ko.md#agent-delegation)에 나열했습니다.

### 설정

아래 예는 설명용 커스텀 명령이며 기본 제공되지 않고 `[[roles]]`에 일치하는 `analysis` 역할이 필요합니다(아래 역할 예
참고).

```toml
[[commands]]
name = "analysis"
description = "Analyze the previous response and current request"
command = "octomind acp analysis"
input_mode = "last"
output_mode = "append"
output_role = "assistant"
```

`input_mode`, `output_mode`, `output_role`은 **모두 필수**입니다. serde 기본값이 없어 하나라도 빠지면 TOML 파싱
오류입니다. `workdir`만 기본값(`"."`)이 있습니다.

### 입력 모드

명령이 대화 입력을 받는 방식:

| 모드 | 설명 |
|------|-------------|
| `"last"` | 명시 입력과 마지막 assistant 응답. 입력이 비면 마지막 assistant 응답이나 마지막 실제 사용자 작업 |
| `"all"` | system 제외 시간순 대화록과 뒤의 현재 작업 |
| `"summary"` | 2000자로 자른 assistant 텍스트 결합, 현재 입력, 요약 요청 |

### 출력 모드

명령 출력이 세션에 미치는 영향:

| 모드 | 설명 |
|------|-------------|
| `"none"` | 중간 처리. 세션을 바꾸지 않음 |
| `"append"` | 출력을 새 메시지로 세션에 추가 |
| `"replace"` | 첫 system 메시지를 유지하고 welcome/instructions를 다시 만들고 모든 명령 출력을 삽입 |
| `"last"` | 마지막 응답만 세션에 덧붙임(여러 출력 무시) |
| `"restart"` | 모든 메시지를 지우고 마지막 명령 출력만 삽입 |

### 명령 필드

| 필드 | 타입 | 필수 | 설명 |
|-------|------|----------|-------------|
| `name` | string | 예 | 명령 이름. `/run` 뒤에 입력 |
| `description` | string | 예 | 사람이 읽는 용도(help에 표시) |
| `command` | string | 예 | 실행할 ACP 명령: `octomind acp <role_name>` |
| `workdir` | string | 아니요 | 작업 디렉터리(기본값 `"."`이 있는 유일한 필드). 상대 경로는 세션 작업 디렉터리 기준. |
| `input_mode` | string | 예 | `"last"`, `"all"`, `"summary"` |
| `output_mode` | string | 예 | `"none"`, `"append"`, `"replace"`, `"last"`, `"restart"` |
| `output_role` | string | 예 | `"assistant"` 또는 `"user"` — 출력 메시지의 역할. 기본값 없음. 명시해야 함. |

`command` 필드는 공백으로 실행 파일과 인수를 나누며 셸이 평가하지 않습니다. 셸 따옴표, 파이프, 환경 대입을 넣지
마십시오. 복잡한 실행 로직은 `command`가 ACP 서버를 시작하는 래퍼 실행 파일을 가리키게 하십시오. 모델, 시스템 프롬프트,
도구 접근은 ACP 자식 역할이 해석합니다.

위 `analysis` 명령이 대상으로 할 역할 정의 예(설정이나 tap):
```toml
[[roles]]
name = "analysis"
system = "Analyze the supplied code or requirements. Identify assumptions, concrete risks, and next steps."
welcome = ""

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 사용법

```text
/run
/run analysis Check the assumptions in this design
```

`/run`은 `Config::get_role_config`로 명령을 해석합니다. 현재 설정 병합이 전역 `[[commands]]` 집합을 역할에
공급합니다. 부모는 현재 역할의 해석된 명령 집합을 쓰고, `command` 실행 파일이 자식 역할을 선택합니다. 명령 이름 뒤의
단어는 명시 입력이 됩니다. 없으면 `/run`은 마지막 실제 사용자 작업을 공급합니다. 세션과 요청 지출 확인이 자식 시작 전에
실행을 거절할 수 있습니다.

## 에이전트

전문가를 만들고, 실행하고, 저장하는 방법은 [tap 역할에 작업 위임](../use-cases/05-multi-agent-delegation.ko.md)을
참고하십시오.

## 프롬프트 템플릿

`/prompt <name>`으로 세션에 보내는 재사용 프롬프트입니다. 프롬프트 텍스트는 세션 inbox 대기열에 넣고, 메인 루프가 다음
턴의 일반 **user 메시지**로 가져갑니다. 그래서 AI는 새 사용자 턴으로 응답하며 조용히 덧붙이지 않습니다. 템플릿은 그대로
보냅니다. 프롬프트 템플릿 변수 치환(`{role}`, `{model}` 등)은 현재 구현되어 있지 않습니다.

`description` 필드는 선택이며 아래 예는 설정했지만 생략할 수 있습니다.

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""

[[prompts]]
name = "explain"
description = "Ask for detailed explanation"
prompt = "Please provide a detailed explanation of the code/concept above."

[[prompts]]
name = "test"
description = "Request test cases"
prompt = """Please help create comprehensive tests:
- Unit test cases
- Edge cases and error conditions
- Integration test considerations"""
```

### 사용법

```text
/prompt
/prompt review
```

## 자주 묻는 질문

**명령이 왜 `/run`에 없나요?** `[[commands]]`에 넣으십시오. 대상 역할이 이미 있으면 Unix에서 설정을 다시 로드하거나
Octomind를 재시작합니다. `[[roles]]` 항목도 추가했다면 다시 로드 전체가 거부되므로 재시작하십시오. 그런 다음 `/run`을
다시 호출해 로드한 명령을 나열합니다.

**명령이 왜 시작하지 못하나요?** 실행 파일 설치와 역할 해석을 확인하십시오. 명령 정의가 역할을 정의하지는 않습니다.

```bash
octomind acp analysis --help
```

이는 명령줄 문법을 확인할 뿐 커스텀 역할을 실행하거나 검증하지 않습니다. 세션을 시작하고 작은 입력으로 명령을 호출해
실행을 확인하십시오.

```text
/run analysis Summarize the assumptions in the previous answer
```

**replace가 왜 대화를 지웠나요?** `output_mode = "replace"`는 첫 system 메시지를 유지하고 welcome/instructions를 다시
만들고 이전 대화를 명령 출력으로 대체합니다. 대화를 유지하려면 `append`를 쓰십시오.

## 소스 참고

- [제공 정의](../../config-templates/default.toml)
- [명령 필드와 입력 준비](../../src/session/layers/layer_trait.rs)
- [명령 출력 모드](../../src/session/chat/command_executor.rs)
- [에이전트 실행](../../src/acp/driver.rs)
- [프롬프트 대기열](../../src/session/chat/session/commands/prompt.rs)

## 함께 보기

- [MCP 도구](07-mcp-tools.ko.md)
- [컨텍스트 압축](08-compression.ko.md)
- [워크플로](09-workflows.ko.md)
- [역할](06-roles.ko.md)
- [편집기 연동](12-editor-integration.ko.md)
