# 로컬 도구: 프로젝트 스크립트를 MCP 도구로

로컬 도구로 MCP 서버 설정 추가 없이 프로젝트 스크립트를 MCP action으로 노출합니다. 스크립트 헤더, 입력, 출력을
다루며, 도구 탐색과 실패 처리도 설명합니다.

## 빠른 시작

```bash
mkdir -p .agents/tools
cat > .agents/tools/echo <<'EOF'
#!/usr/bin/env bash
# @description Echo a message back, optionally uppercased.
# @param *message string The text to echo
# @param uppercase boolean Uppercase the output

set -euo pipefail
: "${OCTOMIND_PARAM_MESSAGE:?message is required}"

if [[ "${OCTOMIND_PARAM_UPPERCASE:-false}" == "true" ]]; then
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE" | tr '[:lower:]' '[:upper:]'
else
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE"
fi
EOF
chmod +x .agents/tools/echo

octomind run developer
```

세션에서 모델은 이제 서버 `local` 아래의 `echo`를 봅니다. `/mcp list`(매개변수 스키마는 `/mcp full`)를 실행해 탐색됐는지
확인합니다.

```text
/mcp full
Call the echo tool with message "hello" and uppercase true.
```

`echo` 도구의 인수:

```json
{"message":"hello","uppercase":true}
```

성공 결과는 `HELLO`입니다. 모델 없이 스크립트를 직접 확인하려면:

```bash
printf '%s' '{"message":"hello","uppercase":true}' | \
  OCTOMIND_PARAM_MESSAGE=hello OCTOMIND_PARAM_UPPERCASE=true .agents/tools/echo
```

## 파일 규약

| 항목 | 규칙 |
|---|---|
| **경로** | `<workdir>/.agents/tools/<tool-name>`(확장자 없음) |
| **도구 이름** | 파일 이름. `[A-Za-z0-9_-]+`와 일치해야 함. Octomind는 이름이 `-`로 시작하거나 확장자의 `.` 같은 다른 문자가 든 파일을 건너뜀. |
| **실행 가능** | Unix에서는 `chmod +x`해야 함. 실행 불가 파일은 건너뜀(debug 로그). 비 Unix 플랫폼(예: Windows)에서는 실행 비트 확인을 건너뛰어, 존재하는 파일은 실행 가능으로 보고 OS가 실행 여부를 결정. |
| **Shebang** | 1행은 `#!...` shebang일 수 있음. 헤더 파싱에서 건너뜀. Unix 텍스트 스크립트에는 인터프리터 shebang을 사용. Windows 직접 생성은 Bash/shebang 어댑터를 제공하지 않음. |
| **헤더** | 선두 주석 블록. 주석 접두사 `#`, `//`, `--`를 인식. 코드, 주석 시작 후 첫 빈 줄, 또는 80줄 후에 파싱 중지. |

지원 주석 접두사가 있는 언어와 설치한 인터프리터를 사용하십시오. 아래 예는 Bash, Python, Node이며, 직접 스크립트 실행은
플랫폼에 달려 있습니다.

## 헤더 스키마

```bash
#!/usr/bin/env bash
# @description Short summary the model sees in the tool list. Continuation
# lines without an @ tag continue the tag above them, @description or
# @param — keep multi-line descriptions readable.
# @param *target string Path to operate on
# @param force boolean Overwrite if the destination exists
# @param count integer Number of iterations
```

### 태그

| 태그 | 필수 | 참고 |
|---|---|---|
| `@description`(또는 `@desc`) | 예 | 자유 텍스트. 연속 줄(앞 `@` 없음)은 덧붙임. |
| `@param NAME TYPE DESC`(또는 `@arg`) | 반복 가능 | 매개변수 선언. 아래 참고. 연속 줄(앞 `@` 없음)은 설명에 덧붙임. |

알 수 없는 태그는 debug 로그와 함께 무시하므로, 기존 도구를 깨지 않고 형식이 확장될 수 있습니다.

### 매개변수 문법

```text
@param [*]NAME TYPE DESCRIPTION...
```

- **필수** — 이름 앞에 `*`(예: `*target`). octomind가 `/mcp full` 출력에서 필수 매개변수를 렌더하는 방식과
  같습니다. `*`는 이름에 바로 붙여야 합니다. `* target`이 아니라 `*target`입니다.
- **선택** — 접두사 없음. 기본입니다.
- **TYPE** — `string`, `number`, `integer`, `boolean`, `array`, `object` 중 하나. 흔한 별칭(`str`→string,
  `int`→integer, `num`/`float`→number, `bool`→boolean, `list`→array, `obj`/`map`→object)은 정규화합니다. 생략하거나
  알 수 없는 타입은 `string`으로 대체합니다.
- **DESCRIPTION** — 타입 뒤의 모든 것을 공백 하나로 결합합니다. 도구의 매개변수 문서에 표시합니다.

이름 없는 단독 `*`(예: `@param * string ...`)나 빈 `@param` 줄은 조용히 건너뜁니다(debug 로그). 매개변수가 사라진 것처럼
보이면 이름 형식을 확인하십시오.

모든 유형 예:

```bash
# @param *target string  Required path argument
# @param force boolean   Optional flag (no * prefix)
# @param count integer   Optional, default behavior left to the script
# @param tags array      Optional list, JSON-encoded on stdin
```

### 스키마 생성

헤더는 표준 JSON-Schema 도구 정의로 변환합니다.

```json
{
  "name": "echo",
  "description": "Echo a message back, optionally uppercased.",
  "parameters": {
    "type": "object",
    "properties": {
      "message":   {"type": "string",  "description": "The text to echo"},
      "uppercase": {"type": "boolean", "description": "Uppercase the output"}
    },
    "required": ["message"]
  }
}
```

스키마는 모델에 어떤 값을 보낼지 알려 줍니다. 로컬 실행기는 스크립트를 실행하기 전에 필수 필드나 타입을 검증하지 않으므로
스크립트 안에서 입력을 검증하십시오. 선택 매개변수에는 생성 기본값이 없고, 배열에는 항목 스키마가, 객체에는 중첩 스키마가
이 헤더 형식에 없습니다.

## 호출 규약

모델이 도구를 호출하면 octomind는 다음 값을 넘기며 스크립트를 실행합니다.

| 채널 | 내용 |
|---|---|
| **stdin** | 모든 매개변수의 JSON 객체(`{"message":"hi","uppercase":true}`). 한 번 쓰고 EOF. |
| **env `OCTOMIND_PARAM_<UPPER>`** | 매개변수마다 별도 환경 변수. 문자열/숫자/불리언은 자연스러운 문자열, 배열/객체는 JSON 문자열, `null`은 빈 문자열. 제공한 키만 할당. |
| **env `OCTOMIND_TOOL_NAME`** | 도구 이름. 바이너리 하나가 여러 개를 처리할 때용. |
| **env `OCTOMIND_WORKDIR`** | 세션 작업 디렉터리(`cwd`이기도 함). |
| **stdout** | 모델에 보여 주는 결과 내용. |
| **stderr** | 공백이 아닌 stderr는 성공(exit 0) 실행에서도 `[stderr]` 표시 아래 결과에 덧붙임. 모델이 보기를 원하는 내용에만 stderr를 쓰고 진행 상황 메시지를 내보내지 마십시오. |
| **exit code** | 0이 아니면 도구 오류. 메시지는 `local tool '<name>' exited with status <status>`이며, 뒤에 (비어 있지 않으면) `[stderr]` 블록과 별도 `[stdout]` 블록. |

언어에 맞는 입력 방식을 고르십시오. Bash 스크립트는 보통 환경 변수를 읽고, Python 스크립트는 stdin JSON을 파싱하는 경우가
많습니다. JSON 페이로드와 제공한 매개변수 변수는 호출마다 도착합니다. 자식은 부모 환경도 상속하므로
`OCTOMIND_PARAM_*`를 전역 export하지 마십시오. 위치 인수는 제공하지 않습니다.

### Bash 예(환경 변수 방식)

빠른 시작처럼 `.agents/tools/greet`로 저장하고 실행 가능하게 만듭니다.

```bash
#!/usr/bin/env bash
# @description Greet someone politely.
# @param *who string Person to greet
# @param shout boolean Yell the greeting
set -euo pipefail
greeting="Hello, ${OCTOMIND_PARAM_WHO}"
if [[ "${OCTOMIND_PARAM_SHOUT:-false}" == "true" ]]; then
  greeting="$(printf '%s' "$greeting" | tr '[:lower:]' '[:upper:]')!"
fi
printf '%s\n' "$greeting"
```

### Python 예(stdin JSON)

`.agents/tools/sum-values`로 저장합니다.

```python
#!/usr/bin/env python3
# @description Sum a list of integers.
# @param *values array JSON list of integers, e.g. [1,2,3]
import json
import sys
params = json.load(sys.stdin)
values = params.get("values")
if not isinstance(values, list) or any(type(value) is not int for value in values):
    print("values must be a list of integers", file=sys.stderr)
    sys.exit(1)
print(sum(values))
```

저장한 뒤 예를 들어:

```bash
chmod +x .agents/tools/sum-values
printf '%s' '{"values":[1,2,3]}' | .agents/tools/sum-values
```

결과는 `6`입니다.

### Node 예

`.agents/tools/capitalize`로 저장하고 실행 가능하게 만듭니다.

```javascript
#!/usr/bin/env node
// @description Capitalize a string.
// @param *text string Input text
let buf = '';
process.stdin.on('data', d => buf += d);
process.stdin.on('end', () => {
  const { text } = JSON.parse(buf || '{}');
  if (typeof text !== 'string') {
    console.error('text must be a string');
    process.exitCode = 1;
    return;
  }
  console.log(text.toUpperCase());
});
```

```bash
chmod +x .agents/tools/greet .agents/tools/capitalize
printf '%s' '{"text":"hello"}' | .agents/tools/capitalize
```

## 탐색과 수명 주기

- **시점**: Octomind가 사용 가능 함수 목록을 다시 만들 때마다, 그리고 로컬 도구를 라우팅/실행할 때. 탐색은 `read_dir`과 헤더 파싱이며 캐시가 없습니다.
- **위치**: **세션의 현재 작업 디렉터리**. Octomind를 시작한 위치이거나 ACP·WebSocket 클라이언트가 설정한 디렉터리입니다.
- **항상 켜짐**: 모든 역할의 도구 목록에 자동 추가합니다. `[[mcp.servers]]` 항목을 추가할 필요도, `allowed_tools` 필터도
  없습니다. 예외: 읽기 전용 세션, `tap create`로 만든 역할, MCP 서버가 없는 역할은 로컬 도구를 받지 않습니다.
- **이름 충돌**: 로컬 도구 이름이 역할 서버의 도구와 같으면 세션 시작이 `Duplicate tool names`로 실패하며 두 출처를
  지목합니다. 스크립트 이름을 바꾸십시오. 이름이 세션 중 추가한 도구와 같으면 추가한 도구가 우선합니다. 스크립트를
  `shell`로 지어 `shell`을 실수로 가로챌 수 없습니다.
- **핫 리로드**: 편집하고 저장하면 실행이 스크립트를 다시 읽고, 다음에 함수 목록을 다시 만들 때 갱신된 스키마를 알립니다. 세션
  재시작이 필요 없습니다.

## 오류와 경계 사례

| 증상 | 원인 | 해결 |
|---|---|---|
| `/mcp`의 서버 `local`에 도구가 없음 | 실행 불가(Unix) | `chmod +x .agents/tools/<name>` |
| `/mcp`의 서버 `local`에 도구가 없음 | 헤더에 `@description` 없음 | 줄 추가. debug 로그에 `parse … failed: missing @description` |
| `/mcp`의 서버 `local`에 도구가 없음 | 파일 이름에 `.`(예: `mytool.sh`) 또는 `-`/`.`로 시작 | 확장자와 앞 구두점 제거 — `mytool` |
| 출력에 대체 문자 | 바이너리/비 UTF-8 stdout은 손실 디코드 | UTF-8 텍스트 반환. JSON은 선택 |
| 도구 시간 초과 | 입력 전송과 출력 대기에 300초 제한. 로컬 도구는 설정 불가 | 스크립트를 빠르게 하거나 여러 호출로 분할 |
| 매개변수 값이 이상함 | 스크립트가 존재/타입을 검증 없이 가정 | 필수 스키마 필드를 표시하고 스크립트에서 입력 검증 |

300초 타이머는 stdin 쓰기와 출력 대기를 포함하며 생성 재시도는 포함하지 않습니다. 호출이 끝나거나 시간 초과되거나
취소되면 Octomind는 스크립트와 스크립트가 시작한 프로세스를 종료합니다. 스크립트를 제한하고 큰 JSON 페이로드를
받으면 stdin을 읽으십시오.

탐색 중 특정 파일을 건너뛴 이유를 보려면 설정 `log_level = "debug"`, `/loglevel debug` 세션 명령, 트레이싱 설정으로
로그 수준을 올리십시오. `--log-level`은 `octomind config`의 것이며 설정을 저장합니다.

```text
/loglevel debug
/mcp full
/loglevel info
```

이후 시작에도 debug 로그를 유지하려면:

```bash
octomind config --log-level debug
```

## 보안 참고

로컬 도구는 **디스크의 임의 코드**이며 octomind와 같은 권한으로 실행합니다. 프로젝트 작성자가 써서 저장소에 커밋한
스크립트를 위한 것입니다. `.agents/tools/`를 `package.json`의 `scripts:`나 `Makefile`처럼 취급해 출처를
신뢰하십시오.

로컬 도구를 담은 서드파티 프로젝트를 체크아웃하면, 모델이 호출하기 전에 감사하십시오. 탐색 단계는 스키마만 알리며, 선택한 도구
스크립트는 Octomind의 프로세스 권한으로 실행합니다.

## 비교

| 필요 | 사용 |
|---|---|
| 도메인 *지침*을 컨텍스트에 주입 | [스킬](15-skills.ko.md) |
| 프로젝트 고유의 일회성 *작업*(게시, lint, 내부 데이터 가져오기) | **로컬 도구** |
| 스키마, 프롬프트, 여러 단계 로직이 있는 프로젝트 간 재사용 도구 | MCP 서버가 있는 tap 작성 |
| 장수명 프로세스가 필요한 도구 | `[[mcp.servers]]`에 설정한 외부 `stdio`/`http` MCP 서버 |

## 소스 참고

| 영역 | 소스 |
|---------|--------|
| 헤더, 스키마, 탐색, 실행 | [src/mcp/core/local_tool.rs](../../src/mcp/core/local_tool.rs) |
| 등록과 라우팅 | [src/mcp/tool_map.rs](../../src/mcp/tool_map.rs), [src/mcp/mod.rs](../../src/mcp/mod.rs) |
| 확인·로깅 명령 | [src/session/chat/session/commands/mcp.rs](../../src/session/chat/session/commands/mcp.rs), [src/commands/config.rs](../../src/commands/config.rs) |

## 함께 보기

- [스킬](15-skills.ko.md)
- [MCP 도구](07-mcp-tools.ko.md)
- [가드레일](18-guardrails.ko.md)
- [Tap 시스템](../integration/04-tap-system.ko.md)
