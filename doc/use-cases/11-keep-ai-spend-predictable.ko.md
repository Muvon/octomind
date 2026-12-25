# 작업마다 지출 체크포인트 두기

Octomind에서 각 작업에 요청·세션 지출 체크포인트를 두어, 모든 에이전트 작업의 비용이 보이고 예측 가능하게 합니다.

## 문제

작은 작업을 시작하고 에이전트를 두었더니 재시도와 도구 후속 호출 때문에 예상보다 많은 비용이 들었습니다. 계정 잔액 하나로는 어느 요청이 늘렸는지
알 수 없습니다. 요청 임계값, 세션 체크포인트, 작업별 비용 비교 방법이 필요합니다.

## 설정할 것

- [지출 임계값과 설정 확인](../reference/03-config-reference.ko.md).
- [역할별 모델 프로필](../usage/06-roles.ko.md)과 [tap별 모델 매핑](../integration/04-tap-system.ko.md).
- 계정·세션 회계용 [`/usage`, `/info`, `/report`](../reference/02-session-commands.ko.md).
- 이 예에서 유휴 ping을 피하는 [캐시 keepalive 설정](../usage/08-compression.ko.md).
- 도구 후속 호출의 체크포인트를 작게 관찰해 볼 [로컬 도구](../usage/17-local-tools.ko.md).

## 전제 조건

Python 3.11 이상의 Unix 셸을 쓰십시오. 예는 `octohub:auto`와 기존 Octomind 로그인을 씁니다. tap을 처음 해석할 때 Git이
필요합니다. 전제 조건을 확인합니다.

```bash
octomind --version
octomind login
python3 --version
git --version
```

이미 로그인돼 있으면 그렇다고 보고합니다. 외부 MCP 서버는 필요 없습니다. 안내에서 쓰는 유일한 프로젝트 도구는 직접 만듭니다.

## 단계

### 1. 연습용 별도 설정 만들기

단계 동안 이 터미널을 열어 두십시오. 환경 재정의는 데모 프로젝트 아래의 완전한 생성 설정을 고르며, 저장 로그인을 옮기지 않습니다.
그 디렉터리의 설정 파일은 함께 병합합니다.

```bash
mkdir "$HOME/octomind-spend-demo"
cd "$HOME/octomind-spend-demo"
mkdir -p .agents/tools spend-tap/agents/spend-brief
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
octomind config --show
```

### 2. 체크포인트와 모델 프로필 설정

블록 전체를 `.octomind-config/90-budget.toml`로 저장합니다. 루트 키는 모든 테이블 헤더보다 앞에 와야 합니다. 아래 USD 값은
특정 작업 비용 추정이 아니라 연습 임계값입니다.

`plugins` 줄은 생성된 `besydr` 항목을 비활성 항목으로 대체합니다. 플러그인은 자체 모델 호출을 하므로 이 비교에 섞입니다.
항목은 `name`으로 병합하며 마지막이 우선합니다.

세션 임계값은 마지막 체크포인트 이후 누적 비용이 $1에 도달하면 계속할지 묻습니다. 승낙하면 체크포인트를 초기화합니다. 요청 임계값은
현재 사용자 요청 시작 이후 $0.10이 누적되면 확인된 경계에서 추가 실행을 멈춥니다. 임계값을 `0.0`으로 두면 비활성입니다.

```toml
max_session_spending_threshold = 1.0
max_request_spending_threshold = 0.10
cache_keepalive_enabled = false
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 1024
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[taps]
"spend-brief" = "octohub:auto"

[[roles]]
name = "budget"
system = "Answer briefly. When asked to call budget_probe, call it once and report its result."
welcome = "Budget exercise ready."

[roles.model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 512
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 3. 독립 모델 매핑이 있는 tap 에이전트 추가

`spend-tap/agents/spend-brief/default.toml`을 저장합니다. 직접 작성하는 로컬 tap이므로 게시되지 않은 원격 에이전트를
가정하지 않습니다. 매니페스트는 역할 모델 프로필을 생략합니다. 위의 `[taps]` 매핑이 모델 이름을 고르고 메인 프로필의 다른
매개변수를 상속합니다. 일반 `budget` 역할은 자체 512 출력 토큰 프로필을 가집니다.

```toml
[[roles]]
name = "spend_brief"
system = "Give concise answers. Use budget_probe once when the user requests it."
welcome = "Brief-answer exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

tap을 등록한 뒤 검증합니다. 런타임 `--model` 재정의가 역할 선택보다 우선하고, 역할 모델 이름이 tap 매핑보다, tap 매핑이 메인
모델 이름보다 우선합니다. 두 예 모두 로그인한 게이트웨이를 씁니다.

```bash
octomind tap tutorial/spend ./spend-tap
octomind config --validate
```

### 4. 체크포인트 확인용 도구 설치

이 스크립트는 외부 의존성이 없습니다. 파일 이름이 합성 `local` 서버의 도구 이름이 됩니다. 첫 모델 요청이 이 도구를 호출할 수
있고, 결과 처리가 다음 모델 호출 전에 지출 확인에 도달합니다.

```bash
cat > .agents/tools/budget_probe <<'EOF'
#!/usr/bin/env python3
# @description Return a fixed marker for the spending checkpoint exercise.

print("PROBE OK")
EOF
chmod +x .agents/tools/budget_probe
.agents/tools/budget_probe
octomind run budget
```

### 5. 계정 사용량과 개별 요청 비교

각 줄을 따로 보내고 다음 줄 전에 답을 기다리십시오. `/usage`는 Octomind 계정의 지출과 quota를 가져옵니다. 세션별 합계가
아니며 독립 제공업체 계정의 청구를 요약하지 않습니다. `/info`는 세션 비용과 토큰을 포함합니다. `/report`는 세션 로그를
읽어 요청별 비용과 도구 사용을 묶습니다.

보고서에서 두 요청을 찾으십시오. 정확한 금액은 실제 제공업체 회계에 달렸으며 고정 금액을 기대하지 않습니다. 이 격리 비교를 위해
keepalive와 Besydr 플러그인은 꺼 두었습니다.

```text
/mcp full
/usage
Call budget_probe once, then report its result in one sentence.
Explain the difference between a request threshold and a session threshold in two sentences.
/info
/report
/exit
```

### 6. 낮은 요청 임계값 관찰

`.octomind-config/99-probe.toml`을 저장합니다. 뒤에 오는 파일 이름이 2단계의 요청 임계값을 재정의합니다. 이 아주 작은 양수
임계값은 비용이 든 첫 도구 라운드를 후속 호출 전에 멈출 대상으로 만듭니다. 첫 모델 호출을 무료로 만들거나 미리 제한하지는 않습니다.

```toml
max_request_spending_threshold = 0.000000001
```

새 설정을 로드하도록 새 세션을 시작합니다.

```bash
octomind config --validate
octomind run budget
```

첫 호출의 기록 비용이 양수이고 도구를 호출하면 `REQUEST SPENDING THRESHOLD EXCEEDED`와 취소된 도구 후속 호출 알림을 찾으십시오.
텍스트만의 응답이나 비용 0 기록은 이 체크포인트가 발동했다는 증거가 되지 않습니다. 도구 스키마를 확인하고 명시적 도구 요청을 다시 시도하십시오.

```text
Call budget_probe exactly once. Wait for its result before answering.
/report
/exit
```

### 7. 작업용 요청 임계값 복원

`.octomind-config/99-probe.toml`을 이 완전한 루트 수준 재정의 문서로 바꿉니다.

```toml
max_request_spending_threshold = 0.10
```

tap 에이전트를 비대화형 작업 하나로 실행합니다. 선택 인수는 에이전트 이름이며 메시지는 stdin으로 옵니다.

```bash
printf '%s\n' 'Call budget_probe once and report its result.' | octomind run spend-brief --format plain
```

## 작동 확인

병합 설정을 검증한 뒤 저장 설정과 시작 요약을 확인합니다.

```bash
octomind config --validate
python3 -c 'import tomllib; print(tomllib.load(open(".octomind-config/99-probe.toml", "rb")))'
octomind config --show
```

유효한 설정과 Python 출력에서 `max_request_spending_threshold`가 `0.1`인지 확인하십시오. `config --show`는 전체 TOML
덤프가 아니라 선택 요약이며 모든 예산·keepalive 필드를 출력하지 않습니다. 커스텀 설정 경로에서도 표시 경로가 기본 경로일 수 있으니
위의 export한 경로를 계속 쓰십시오. 6단계의 임계값 알림이 동작 확인이고 `/report`가 관찰한 요청 비용을 줍니다.

이 임계값은 체크포인트에 이미 기록된 비용을 씁니다. 진행 중 요청은 초과할 수 있고, 최종 답 하나만 나오는 경우에는 도구 후속 호출 전 확인을 거치지 않을 수 있습니다. 작업별 선불 예약이 아닙니다. 플러그인의 백그라운드 작업과 독립 외부 서비스도 공유 강제 상한에 포함되지 않습니다.

## 응용

- 자신의 OpenAI 자격 증명이 있으면 `test -n "$OPENAI_API_KEY"`를 확인하고 `openai:gpt-5.6-sol`을 역할 모델 이름이나
  `"spend-brief"` 매핑으로 쓰십시오. [제공업체 설정](../usage/04-providers.ko.md)을 따르고 측정 보고서를 비교하십시오.
- 완료 확인이 필요한 작업에는 `plugins` 재정의를 제거해 Besydr 플러그인을 다시 실행하고, 그 모델 호출을 지출 비교에
  포함하십시오. [Besydr 플러그인](../usage/14-supervisor.ko.md)를 참고하십시오.
- 지원 제공업체의 캐시 갱신을 원할 때만 `cache_keepalive_enabled = true`를 켜십시오. ping 예산은 모델 가격에서 도출하고
  스스로 멈춥니다. keepalive 정책이 없는 제공업체는 건너뜁니다.

## 문제 해결

**청구가 임계값을 넘습니다.** 확인은 다음 요청의 견적이 아니라 누적 비용을 씁니다. 임계값을 낮추고 출력 한도를 줄이고 도구 후속 호출과 별도 서비스를 확인하십시오. 제공업체 청구 상한으로 쓰지 마십시오.

**tap이 예상과 다른 모델을 씁니다.** `/role`과 `/info`로 해석 역할을 확인하십시오. 매니페스트의 역할 모델 프로필은
`[taps]`를, `--model`은 둘 다 재정의할 수 있습니다. tap 매핑은 모델 이름 문자열만 받습니다.

**계정 사용량이 없습니다.** `/usage`가 로그인돼 있지 않다고 하면 `octomind login`을 다시 실행하십시오. 독립 제공업체 키는
Octomind 계정 없이 세션을 실행할 수 있지만 그 계정 청구는 이 명령 밖입니다.

**keepalive가 ping을 내지 않습니다.** 대상 제공업체, 쓸 수 있는 대화 스냅샷, 유한 마감 전 충분한 유휴 시간이 필요합니다. 켠다고
캐시 적중이나 절감이 보장되지 않으니 실제 세션 보고서를 비교하십시오.

## 함께 보기

- [설정 레퍼런스](../reference/03-config-reference.ko.md)
- [역할](../usage/06-roles.ko.md)
- [Tap 시스템](../integration/04-tap-system.ko.md)
- [세션 명령](../reference/02-session-commands.ko.md)
- [압축과 캐시 keepalive](../usage/08-compression.ko.md)
- [로컬 도구](../usage/17-local-tools.ko.md)
- [제공업체](../usage/04-providers.ko.md)
