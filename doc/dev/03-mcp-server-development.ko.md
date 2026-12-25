# MCP 서버 개발: Rust로 내장 MCP 서버 만들기

Octomind 자체를 확장할 때 Rust로 내장 MCP 서버를 추가합니다. 도구 정의와 라우팅부터 검증까지 다룹니다.
이 기여자 가이드는 역할 활성화, 오류 처리, 완전한 예제도 설명합니다.

## 새 서버를 추가하는 경우

다음이 필요할 때 내장 서버를 추가하십시오.

- Octomind 내부(세션 상태, 설정)와의 깊은 통합
- 외부 프로세스로 두기에 맞지 않는 기능
- MCP 코디네이터에 접근해야 하는 도구

외부 도구에는 설정한 `stdio`나 `http` 서버를 사용하십시오. [MCP 도구](../usage/07-mcp-tools.ko.md)를 참고하십시오. 프로젝트
스크립트는 [로컬 도구](../usage/17-local-tools.ko.md)를 참고하십시오.

> 용어: 코드베이스는 `McpFunction` 구조체(`name`, `description`, JSON Schema `parameters`)로 도구를 정의하고, 런타임
> 호출을 `McpToolResult`를 반환하는 `McpToolCall`이라고 부릅니다. "Function"은 정적 정의이고, "tool"은 호출 가능한
> 런타임 인터페이스입니다.

> 가장 작은 참고 예제: `src/mcp/core/functions.rs`, `src/mcp/core/recall.rs`, 그리고 `core` 서버가 `src/mcp/mod.rs`에
> 연결되는 방식을 읽으십시오. 계획은 플러그인이 수행하며 도구 정의 예제가 아닙니다.

## 내장 서버

내장 서버 세 개가 `config-templates/default.toml`의 `[[mcp.servers]]` 항목으로 제공됩니다(`core`,
`orchestration`, `runtime`).

| 서버 | 위치 | 도구 |
|--------|----------|-------|
| `core` | `src/mcp/core/` | 어텐션이나 어텐션 거버넌스를 켜면 `recall`; 위임된 세션에서는 `context` |
| `orchestration` | `src/mcp/orchestration/` | `tap`, `schedule`, `monitor` |
| `runtime` | `src/mcp/runtime/` | `mcp`, `skill`, `capability` |

`filesystem`은 기본 제공 역할이 참조하지만 기본 서버 배열에는 선언되어 있지 않습니다. 외부 도구 구성은 해석된
tap/기능이나 사용자 설정에서 옵니다. 고정된 도구 목록을 가정하지 말고 발견된 스키마를 확인하십시오
(`src/agent/registry.rs`, `src/mcp/server.rs`).

## 단계별 가이드

### 1. 서버 모듈 만들기

아래 예제는 문자열의 Unicode 스칼라 값을 세는 `text_length`를 노출하는 `text_metrics`를 추가합니다. 이 이름은
구현할 예제 코드이며 기본 제공 도구가 아닙니다.

```text
src/mcp/
  text_metrics/
    mod.rs        # Function definitions + execute fn
```

모든 새 Rust 파일은 저장소의 Apache 2.0 헤더로 시작하십시오.

### 2. `get_all_functions()` 구현

`McpFunction` 정의 목록을 반환합니다. `parameters` 필드는 `serde_json::json!`으로 만든 JSON Schema입니다.
`src/mcp/core/recall.rs`의 `get_recall_function()`이 가장 작은 현재 예제입니다.

```rust
use crate::mcp::McpFunction;
use serde_json::json;

pub fn get_all_functions() -> Vec<McpFunction> {
    vec![McpFunction {
        name: "text_length".to_string(),
        description: "Count Unicode scalar values in a non-empty string.".to_string(),
        freeform: None,
        parameters: json!({
            "type": "object",
            "properties": {
                "text": {
                    "type": "string",
                    "description": "The text to count",
                    "minLength": 1
                }
            },
            "required": ["text"],
            "additionalProperties": false
        }),
    }]
}
```

함수 목록이 설정에 따라 다르면 [설정에 따른 함수](#설정에-따른-함수)처럼 `&Config`를 직접 받으십시오.

### 3. 목록, 라우팅, 도구 맵 등록

모듈 선언과 **세 개**의 match 분기를 추가합니다. `src/mcp/mod.rs`의 목록과 실행, 그리고 `src/mcp/tool_map.rs`의
매핑입니다. 목록만 또는 실행만 연결하면 도구를 사용할 수 없거나 라우팅할 수 없습니다.

**(a)** 다른 `pub mod` 줄 근처에 모듈을 선언합니다(`src/mcp/mod.rs`).

```rust
pub mod text_metrics;
```

**(b)** 모델에 도구가 제공되도록 `server_functions_for`에 목록 분기를 추가합니다. 상태 없는 서버에는
캐시 도우미 `get_filtered_server_functions`를 사용합니다.

```rust
"text_metrics" => {
    get_filtered_server_functions("text_metrics", &allowed, text_metrics::get_all_functions)
}
```

**(c)** `route_builtin_tool`(`src/mcp/mod.rs`)에 실행 분기를 추가합니다. 실행 함수로 디스패치하고 하드 오류를 소프트 오류 결과로 변환합니다.

```rust
"text_metrics" => {
    let result = text_metrics::execute_tool(call)
        .await
        .map_err(|e| format!("text_metrics tool failed: {}", e));
    match result {
        Ok(mut r) => {
            r.tool_id = call.tool_id.clone();
            Ok(r)
        }
        Err(msg) => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            msg,
        )),
    }
}
```

**(d)** `src/mcp/tool_map.rs`의 `build_tool_server_map_impl`에 내장 분기를 추가합니다.

```rust
"text_metrics" => crate::mcp::get_filtered_server_functions(
    "text_metrics",
    server.tools(),
    crate::mcp::text_metrics::get_all_functions,
),
```

두 맵은 중복된 도구 이름에 대해 첫 번째로 설정된 서버를 사용합니다. 충돌을 피하려면 구별되는 도구 이름을 고르십시오
(`build_tool_server_map`과 `build_tool_server_map_impl`).

### 4. 도구 실행 구현

실행 함수는 `&McpToolCall`(`tool_name`, `parameters`, `tool_id`를 담음)과 보통 `&Config`를 받습니다.
`anyhow::Result<McpToolResult>`를 반환합니다. 매개변수는 `call.parameters`에서 읽습니다.

```rust
use crate::mcp::{McpToolCall, McpToolResult};
use anyhow::Result;

pub async fn execute_tool(call: &McpToolCall) -> Result<McpToolResult> {
    match call.tool_name.as_str() {
        "text_length" => {
            let text = match call.parameters.get("text").and_then(|v| v.as_str()) {
                Some(v) if !v.is_empty() => v,
                // Soft (user-facing) failure: return Ok(error result), do NOT bail with Err.
                _ => return Ok(McpToolResult::error(
                    call.tool_name.clone(),
                    call.tool_id.clone(),
                    "text must be a non-empty string".to_string(),
                )),
            };

            Ok(McpToolResult::success(
                call.tool_name.clone(),
                call.tool_id.clone(),
                text.chars().count().to_string(),
            ))
        }
        other => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            format!("Unknown tool: {}", other),
        )),
    }
}
```

정확한 시그니처의 기존 참고 자료:

- `pub async fn execute_recall(call: &McpToolCall) -> Result<McpToolResult>` (`src/mcp/core/recall.rs`)
- `pub async fn execute_tap_command(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  (`src/mcp/orchestration/tap.rs`)
- `pub async fn execute_runtime_tool(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  (`src/mcp/runtime/mod.rs`)

**오류 처리 계약:**

- **소프트 실패/사용자 대상 실패**(누락된 매개변수, 잘못된 입력, 도구 수준 거부):
  `Ok(McpToolResult::error(name, tool_id, msg))`를 반환합니다. 모델이 오류 텍스트를 보고 다시 시도할 수 있습니다.
- **예상하지 못한 핸들러 실패**도 핸들러 경계에서 `Ok(McpToolResult::error(...))`로 바꿔야 합니다.
  `route_builtin_tool`은 반환된 `Err`를 방어적으로 감싸지만, 도구 구현은 정상적인 실패에서 그 대체 처리에
  의존하면 안 됩니다.

### 5. 설정 등록 추가

서버를 배포할 때는 `config-templates/default.toml`에 등록합니다. 개발 실행에서는 새 핸들러를 컴파일한 뒤 설정
디렉터리에 둔 다른 파일 `mcp-text-metrics.toml`에 다음을 추가합니다. `auto_bind`는 표시된 정확한 역할 태그에 대해
활성화합니다.

```toml
[[mcp.servers]]
name = "text_metrics"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`tools = []`는 이 서버의 **모든** 도구를 노출한다는 뜻입니다. 비어 있지 않은 배열은 정확한 이름이나 끝의 `*`
접두 패턴(`is_tool_allowed_by_patterns`)으로 필터링합니다. 예: `tools = ["text_*"]`. 런타임에 capability를
켜면(`action = "enable"`인 `capability` 도구) 이 필터가 숨긴 도구가 열릴 수 있습니다.

또는 역할의 `server_refs`와 `allowed_tools`로 서버를 연결합니다. 설정 디렉터리에 둔 다른 파일 `roles.toml`에 이 새 역할을
추가합니다.

```toml
[[roles]]
name = "text_counter"
system = "Use text_length to count the supplied text."
welcome = "Send text to count."

[roles.mcp]
server_refs = ["text_metrics"]
allowed_tools = ["text_metrics:*"]
```

```bash
octomind run text_counter
```

서버 선언만으로는 모든 역할에 활성화되지 않습니다. 부분적으로 중복된 `[[roles]]` 항목을 추가하지 마십시오. 같은
이름의 항목은 역할 전체를 대체합니다.

```bash
octomind config --validate
octomind run developer
```

그 세션에서:

```text
/mcp
Use text_length to count the characters in "hello".
```

핸들러는 다음 내부 `McpToolCall` 형태를 받고 텍스트 `5`를 반환합니다.

```json
{"tool_name":"text_length","parameters":{"text":"hello"},"tool_id":"demo-1"}
```

### 6. 오용 힌트 노출(선택)

선언할 정적 힌트 표는 없습니다. 모델이 도구를 잘못 쓸 때 유도하려면 실행 함수 안에서 명령형으로 힌트를 넣습니다.

```rust
if crate::mcp::tool_map::get_server_for_tool("text_length").is_some() {
    crate::mcp::hint_accumulator::push_hint(
        "Use text_length when you need a Unicode scalar count of supplied text.",
    );
}
```

힌트는 세션 범위이고 중복이 제거되며, 세션 계층이 도구 라운드마다 한 번 비워(`drain_hints()`) 사용자 역할 메시지
하나로 주입합니다. 따라서 개별 도구 결과 문자열을 오염시키지 않고 모델을 안내합니다
(`src/mcp/hint_accumulator.rs`).

## 프로토콜 준수

모든 도구는 MCP 프로토콜을 따라야 합니다.

- 패닉 대신 `McpToolResult::error(...)`를 반환하십시오.
- 모든 매개변수를 명확한 오류 메시지로 검증하십시오.
- 누락/빈 값/잘못된 타입의 매개변수를 정상적으로 처리하십시오.
- 오래 실행되는 도구는 취소 토큰을 받을 수 있습니다. 그렇지 않으면 `try_execute_tool_call`이 중앙에서 취소를
  적용하며, `tokio::select!`로 future와 취소 신호를 경쟁시킵니다. `execute_recall`과 `execute_tap_command`는
  토큰을 받지 않습니다.
- `McpToolResult`는 `tool_name`, `tool_id`, 중첩 rmcp `CallToolResult`를 담은 내부 래퍼입니다.
  success/error 도우미를 반환하십시오. 중첩 프로토콜 결과는 콘텐츠 블록과 선택적 `isError`를 담습니다.
  내장 디스패치는 프로세스 내부이므로 이 래퍼 자체는 외부 JSON-RPC 응답이 아닙니다.

### 텍스트와 함께 메타데이터 반환

성공 결과에 구조화 메타데이터를 붙이려면 `McpToolResult::success_with_metadata(name, tool_id, text,
json_value)`를 사용합니다. 메타데이터는 결과의 `structured_content`로 저장되며, `extract_content()`가
`[Metadata: ...]` 블록으로 텍스트에 덧붙입니다(`src/mcp/mod.rs`). 예를 들어 `text_length` 안의 성공 반환을 다음으로
바꿀 수 있습니다.

```rust
Ok(McpToolResult::success_with_metadata(
    call.tool_name.clone(),
    call.tool_id.clone(),
    text.chars().count().to_string(),
    serde_json::json!({"unit": "unicode_scalar", "count": text.chars().count()}),
))
```

## 테스트

실제 `McpToolCall`을 만들어 실행 함수에 넘기십시오. 저장소 관례에 맞춰 테스트 본문은 같은 디렉터리의 다른 파일에 둡니다. 프로덕션
모듈은 선언만 합니다.

```rust
#[cfg(test)]
#[path = "text_metrics_tests.rs"]
mod tests;
```

`text_metrics_tests.rs`에는 같은 라이선스 헤더를 앞에 붙이고 성공 동작과 잘못된 매개변수를 모두 확인하십시오.
`is_error()`는 메서드입니다.

```rust
use super::*;
use crate::mcp::McpToolCall;

#[tokio::test]
async fn counts_unicode_scalars() {
    let call = McpToolCall {
        tool_name: "text_length".to_string(),
        parameters: serde_json::json!({"text": "aé"}),
        tool_id: "test-id".to_string(),
    };
    let result = execute_tool(&call).await.unwrap();
    assert!(!result.is_error());
    assert!(matches!(
        &result.result.content[0],
        rmcp::model::ContentBlock::Text(text) if text.text == "2"
    ));
    assert_eq!(result.tool_id, "test-id");
}

#[tokio::test]
async fn invalid_text_is_a_tool_error() {
    for parameters in [
        serde_json::json!({}),
        serde_json::json!({"text": ""}),
        serde_json::json!({"text": 42}),
    ] {
        let call = McpToolCall {
            tool_name: "text_length".to_string(),
            parameters,
            tool_id: "test-id".to_string(),
        };
        let result = execute_tool(&call).await.unwrap();
        assert!(result.is_error());
        assert_eq!(result.extract_content(), "text must be a non-empty string");
    }
}
```

예제 모듈과 연결을 추가한 뒤 실행합니다.

```bash
cargo test mcp::text_metrics::tests
cargo check --all-targets --all-features
```

위의 세션 예제로 설정한 역할을 통해 도구가 목록에 있고 라우팅되는지도 확인하십시오. 핸들러 단위 테스트만으로는 세
등록 분기를 모두 검증하지 못합니다.

## 자주 묻는 질문

| 증상 | 확인할 것 |
|---------|-------|
| 도구가 나타나지 않음 | 두 목록 분기, 역할의 `server_refs`/`auto_bind`, 도구 필터 |
| 목록에 있는 도구가 실행되지 않음 | `route_builtin_tool`과 `build_tool_server_map_impl` |
| 다른 서버가 호출을 처리 | 중복된 도구 이름. 첫 번째로 설정된 서버가 우선 |
| `recall`이 없음 | 어텐션과 거버넌스가 모두 꺼져 있거나 역할이 `core`를 제외함 |
| 외부 서버 시작 실패 | 명령/URL, 누락된 환경 변수 치환, 캡처된 stderr |

라우팅을 바꾸기 전에 세션 진단을 사용하십시오.

```text
/mcp
/loglevel debug
```

## 참고 패턴

### 설정에 따른 함수

설정에 따라 달라지는 도구 목록은 `core::get_all_functions(config)`를 참고하십시오.

### 함수 캐싱

상태 없는 내장 함수 목록은 `get_filtered_server_functions(...)`를 통해 메모이제이션되며, `server_type` +
허용 도구 키별로 `INTERNAL_FUNCTION_CACHE`(`src/mcp/mod.rs`)에 캐시합니다. 현재 `runtime`과
`orchestration` 목록이 이 캐시를 사용합니다. 설정에 의존하는 서버(`core` 등)는 건너뛰고 매번
`get_all_functions(config)`를 호출합니다. `clear_function_cache()`는 테스트나 설정 변경을 위해 캐시를 비웁니다.

### 제한 시간과 취소

`timeout_seconds`는 `config.timeout`이 아니라 서버 필드입니다. 외부 MCP 호출은 `src/mcp/client.rs`에서 진행
알림마다 갱신되는 유휴 기한을 사용합니다. 내장 라우팅은 취소를 제공하지만 모든 핸들러를 자동으로 그 서버 제한
시간으로 감싸지는 않습니다. 외부 호출에는 유휴 제한 시간의 20배인 절대 상한도 있습니다. 사용자가 그 호출의
elicitation에 답하는 동안에는 둘 다 멈춥니다(아래 참고). 오래 걸리는 작업을 소유한 내장 도구는 자체 기한을 구현하고
만료 시 소프트 오류를 반환해야 합니다. 기간은 해석된 서버 설정에서 복사하십시오.

이 래퍼는 위 핸들러를 감싼 완전한 예제입니다. 그 정책이 필요하면 실행 분기에서 호출하십시오.

```rust
pub async fn execute_with_timeout(
    call: &crate::mcp::McpToolCall,
    config: &crate::config::Config,
) -> anyhow::Result<crate::mcp::McpToolResult> {
    use crate::mcp::McpToolResult;
    let Some(server) = config.get_server_config("text_metrics") else {
        return Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics is not configured".into(),
        ));
    };
    match tokio::time::timeout(
        std::time::Duration::from_secs(server.timeout_seconds()),
        execute_tool(call),
    ).await {
        Ok(result) => result,
        Err(_) => Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics timed out".into(),
        )),
    }
}
```

### 동적 도구의 세션 소유권 확인

동적 또는 런타임 등록 도구(동적 서버의 도구 등)를 추가한다면, `execute_tool_without_cancellation`
(`src/mcp/mod.rs`)이 세션 소유권을 강제한다는 점에 유의하십시오. 전역 도구 맵에는 다른 세션이 등록한 도구가 있을
수 있으므로, 세션 컨텍스트에서는 동적 도구가 설정에 정의되었거나 현재 세션의 것인지 확인하고, 아니면 "belongs to
another session" 오류를 반환합니다. 정적 내장 도구(`recall`, `tap`, `schedule` 등)와 합성 `local` 서버의
프로젝트 로컬 도구는 이 확인을 건너뜁니다.

### 서버 Stderr 캡처

stdio 서버의 stderr 줄은 백그라운드 리더 태스크가 비공개 `SERVER_STDERR` 맵(`src/mcp/process.rs`의
`Arc<RwLock<HashMap<String, StderrBuffer>>>`)에 모으고 초기화 진단에 표시합니다. 공개 `get_server_stderr` 접근자는
없습니다.

### 초기화 진행 상황

UI에 초기화 진행을 표시하려면 `initialize_servers_for_role_with_callback(config,
Some(&callback))`(`src/mcp/mod.rs`)에 콜백을 전달합니다. 초기화 전에는 `McpInitProgress::Starting { servers }`를,
외부 서버가 끝날 때마다 `McpInitProgress::Completed { server, success, function_count }`를 받습니다. 내장 도구는
프로세스를 시작할 필요가 없습니다. 예를 들어 `anyhow::Result<()>`를 반환하는 async 함수 안에서:

```rust
let callback = |progress: crate::mcp::McpInitProgress| {
    crate::log_debug!("MCP initialization: {:?}", progress);
};
crate::mcp::initialize_servers_for_role_with_callback(config, Some(&callback)).await?;
```

### 외부 서버의 세션 컨텍스트

외부 서버는 호출 세션을 `capabilities.experimental.session`으로 받습니다(`src/mcp/client.rs`의
`build_client_info`). 최신(2026-07-28) 연결은 모든 요청의 `_meta`에 담고, 레거시 연결은 `initialize`에 한 번
담습니다. 서버 연결 하나를 프로세스의 모든 세션이 공유하므로, 각 도구 호출과 각 `tools/list`는 연결 시점의 값을 호출
세션의 컨텍스트로 덮어씁니다.

도구 목록은 서버가 재시작하거나 `tools/list_changed`를 보낼 때까지 서버별로 캐시합니다(`src/mcp/server.rs`의
`FUNCTION_CACHE`). 서버가 `cacheScope: private`로 표시한 목록은 세션마다 한 번 가져오고 `cleanup_session`에서
버립니다. 그 밖의 목록은 한 번 가져와 모든 세션이 공유합니다.

| 필드 | 값 |
|-------|-------|
| `role` | 역할 이름(`developer` 에이전트는 `developer`) |
| `project` | `octolib::utils::path_to_id(workdir)`: 정규화한 git remote, 없으면 표준 경로에서 해시한 16자리 16진수. 표시용이 아닌 안정적인 키 |
| `session_id` | Octomind 세션 ID. 세션 밖에서는 빈 값 |
| `workdir` | 현재 `workdir` 재정의가 아닌 세션의 기준 디렉터리(절대 경로) |
| `git` | `workdir` 자체가 git 저장소 루트인지(상위 저장소가 아님) |
| `shell` | 세션이 지금 이 서버의 `shell` 도구를 호출할 수 있는지(불리언). 이 서버에 대한 역할의 도구 필터가 `shell`을 제외하면 `false`. `true`일 때만 명령을 실행하는 기능(편집 도구의 octofs `check` 매개변수 등)을 제공하십시오. 레거시 연결은 연결 시점의 값을 보냅니다 |
| `context_epoch` | 세션 모델 컨텍스트의 세대(부호 없는 정수, 최신 연결만). 모델이 제공받은 도구 결과를 잃을 때마다 바뀝니다: 압축, 제자리 정리, `/run` 기록 재작성, 취소로 버려진 결과, 세션 (재)초기화. 값은 반복되지 않습니다 |
| `script` | 코드 모드 스크립트가 보낸 도구 호출이면 `true`(최신 연결만). 모델은 스크립트가 출력한 것만 보므로, 그 결과를 모델이 본 것으로 간주하지 마십시오 |

서버 작성자를 위한 규칙:

- 요청마다 컨텍스트를 해석하고 세션 상태는 `session_id`로 구분하십시오. 연결당 한 번만 적용하지 마십시오. 다음
  요청은 다른 세션의 것일 수 있습니다.
- 불투명하고 안정적인 키면 충분할 때는 `project`를 사용하십시오. 읽기 쉬운 키(`github.com/org/repo`, remote가
  없으면 `local/<parent>/<dir>`)가 필요하면 `octolib::utils::path_to_scope(workdir)`로 도출하십시오. 두 함수는 같은
  git remote를 읽으므로 두 키는 항상 같은 프로젝트를 가리킵니다.
- `experimental.session`이 없으면 세션이 없는 클라이언트(Claude Code, 기타 호스트)로 간주하고 서버 자체 루트로
  대체하십시오.
- 도구 목록이 세션에 따라 달라지면(세션별 매개변수나 허용 값) `tools/list` 결과를 `cacheScope: private`로
  표시하십시오. 공개 목록은 모든 세션에 보입니다.
- 서버가 이전에 반환한 것을 기준으로 결과에 답한다면(octofs 델타 보기: "마지막 보기 이후 변경 없음"), 그 상태를
  `session_id`별로 보관하고 `context_epoch`가 바뀌면 버리십시오. 모델이 더 이상 갖고 있지 않을 수 있습니다.
  `context_epoch`가 없으면(레거시 연결, 기타 호스트) 이전 결과를 기준으로 답하지 마십시오.

Octobrain(`path_to_scope(workdir)`의 메모리 범위, 세션의 저장소를 명시하는 비공개 도구 목록), octofs(세션별
workdir과 보기 캐시), octocode(`mcp --auto`처럼 각 세션의 디렉터리를 서비스)가 이 규칙을 따릅니다.

### Elicitation

외부 서버의 `elicitation/create`에는 도구 호출을 만든 세션의 응답자가 답합니다(`src/mcp/elicitation.rs`).
진입점과 클라이언트마다 다르므로 각 진입점이 `set_answerer`로 answerer를 등록합니다. 대화형 CLI는
`Answerer::Terminal`(`src/session/chat/elicitation.rs`가 입력 상자에서 질문)을 등록합니다. WebSocket 서버는 출력
소유권을 따릅니다(`src/websocket/stream.rs`의 `SessionStream::set_owner`): 소유 연결의 바인드에
`elicitation_v1`이 있으면 `Answerer::Client`, 아니면 없음, 살아 있는 소유자가 없으면 세션의 열린 질문이 끝납니다.
ACP 에이전트는 클라이언트의 `initialize`가 `clientCapabilities.elicitation`을 알렸을 때 `Client`를 등록합니다.
`Client` 질문은 세션 알림 채널의 `ServerMessage::Elicitation`으로 나가고(ACP는 자체 `elicitation/create`로 변환),
대기 표에서 기다리며 `resolve`로 답합니다. `cleanup_session`은 세션의 열린 질문을 `cancel`로 처리하고, answerer가
없는 세션은 거절합니다.

질문을 세션으로 라우팅하는 것(`src/mcp/client.rs`의 `calls_awaiting_elicitation`)은 서버와 요청 ID로 구분하는
진행 중 `tools/call` 라운드 레지스트리 `IN_FLIGHT_CALLS`를 사용합니다.

- **2026-07-28 서버**는 질문을 호출 자체의 `input_required` 라운드로 반환하므로, 라운드 사이에 라운드 타이머 없이
  호출 자신의 태스크와 세션에서 답합니다(`fulfill_input_requests`).
- **Streamable HTTP의 이전 서버**는 호출의 응답 스트림에 질문을 보냅니다. rmcp는 그 호출의 요청 ID를
  태그합니다(`InboundStreamOrigin::OutboundRequest`).
- **stdio의 이전 서버**는 연관 정보가 없습니다(SEP-2260은 전송 필드를 정의하지 않음). 그 서버의 모든 진행 중 호출이
  한 세션의 것일 때만 라우팅하고, 아니면 거절합니다.

`with_non_interactive` 안의 호출(분리된 MCP 태스크)은 누구에게도 묻지 않습니다. 질문이 열려 있는 동안
호출의 `awaiting_user` 카운터가 유휴 기한과 절대 상한을 모두 멈춥니다. 라운드가 끝나면 `ended` 토큰이 서버가
취소하지 않아도 질문을 철회합니다. capability도 같은 규칙을 따릅니다. 요청별 capability는 호출 세션에 answerer가
있을 때만 `elicitation`을 제공합니다. 공유 연결 전체를 대변하는 레거시 핸드셰이크는 프로세스가
`accept_elicitations`를 호출할 때(대화형 CLI, `octomind server`, `octomind acp`) 제공합니다. 레거시 서버에는
프로토콜 2025-11-25를 제공합니다.

## 함께 보기

- [아키텍처](02-architecture.ko.md)
- [소스에서 빌드](01-building-from-source.ko.md)
- [MCP 도구](../usage/07-mcp-tools.ko.md)
- [로컬 도구](../usage/17-local-tools.ko.md)
- [설정 레퍼런스](../reference/03-config-reference.ko.md)
