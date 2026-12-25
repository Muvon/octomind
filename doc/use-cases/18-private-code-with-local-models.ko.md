# Ollama로 비공개 코드를 로컬 모델 세션에 두기

Ollama 로컬 모델 세션을 설정해 비공개 코드를 컴퓨터에 두고, 클라우드 모델로의 전환을 명시적으로 만듭니다.

## 문제

비공개 코드를 이해하는 데 도움이 필요하지만 팀은 호스팅 모델에 보낼 수 없습니다. 일상 설명에 유료 API 대신 자신의 컴퓨터를 쓰고 싶을
수도 있습니다. 로컬처럼 보이는 모델 이름을 고르는 것만으로는 부족합니다. 엔드포인트, 내부 모델 요청, 이후 클라우드 역할 전환이 모두
중요합니다.

## 설정할 것

- 명시적 로컬 `OLLAMA_API_URL`을 통한 [Ollama 제공업체 라우팅](../usage/04-providers.ko.md).
- 로컬 main 모델, 압축(긴 대화를 줄이는 기능)용 로컬 모델, 꺼진 Besydr 플러그인을 가진 [격리 설정](../usage/03-configuration.ko.md).
- 비공개·공개 대화용 [역할별 모델 선택](../usage/06-roles.ko.md).
- 로컬에서 만드는 에이전트의 [tap 모델 매핑](../integration/04-tap-system.ko.md).
- `-m`과 `/info`를 쓰는 [런타임 재정의와 확인](../reference/02-session-commands.ko.md).

## 전제 조건

macOS나 Linux의 Bash를 쓰십시오. Octomind, 뒤의 클라우드 예용 기존 로그인, 튜토리얼 설정에 쓰는 유틸리티를 확인합니다.

```bash
octomind --version
octomind login
bash --version
git --version
python3 --version
curl --version
```

[CLI 문서](https://docs.ollama.com/cli)로 Ollama를 설치하고 컴퓨터가 실행할 수 있는 모델을 내려받으십시오. 클라우드 모델이
아니라 로컬 저장 모델을 고르십시오. 설치한 명령과 서버의 모델 목록을 확인합니다.

```bash
command -v ollama
ollama ls
curl --fail http://localhost:11434/api/tags
```

마지막 명령은 Ollama의 [list-models API](https://docs.ollama.com/api/tags)가 설명하는 대로 고른 모델이 담긴 `models`
배열을 반환해야 합니다. 모델 가용성, 메모리 요구, 지원 기능은 설치에 달렸습니다. 여기서는 고정 모델을 내려받지 않고 실제 설치 이름을
입력합니다. Tap 시작에는 Git과 내장 대체 tap을 내려받는 초기 네트워크 접근도 필요합니다.

## 단계

### 1. Ollama의 클라우드 기능 비활성화

기존 서비스라면 Ollama의 [클라우드 비활성 안내](https://docs.ollama.com/faq)를 따르고 다시 시작하십시오. 로그에
`Ollama cloud disabled: true`가 있는지 확인합니다. 설정은 Octomind만이 아니라 Ollama 서버 프로세스에 도달해야 합니다.

서버를 수동 실행하면 기존 인스턴스를 먼저 멈추고 별도 터미널에서 실행합니다. 원래 터미널에서 계속하는 동안 실행해 두십시오.

```bash
OLLAMA_NO_CLOUD=1 ollama serve
```

### 2. 설치 모델과 로컬 엔드포인트 선택

`ollama ls`에 나온 그대로, `ollama:` 제공업체 접두사 없이 모델 이름을 입력합니다. 셸이 Octomind용 접두사를 붙입니다. 예를
들어 제공업체 가이드에 `ollama:glm-5.3`이 있지만 서버가 실제로 그 모델을 호스팅할 수 있어야 씁니다. 이미 가진 모델을 고르십시오.

기본적으로 `ollama:` 모델은 Ollama 클라우드인 `https://ollama.com/v1/chat/completions`로 요청을 보냅니다. 전체 로컬 Chat
Completions URL을 직접 설정하십시오. Ollama는 이 API를 [OpenAI 호환](https://docs.ollama.com/api/openai-compatibility)에
설명합니다.

```bash
printf 'Installed local Ollama model name: '
read -r PRIVATE_OLLAMA_MODEL
test -n "$PRIVATE_OLLAMA_MODEL"
export PRIVATE_MODEL="ollama:$PRIVATE_OLLAMA_MODEL"
export OLLAMA_API_URL='http://localhost:11434/v1/chat/completions'
```

### 3. 이 세션용 별도 설정 만들기

비공개 저장소 밖에 새 실험 디렉터리를 만듭니다. 지정한 설정 디렉터리에 TOML 파일이 없으면 Octomind가 전체 기본 설정을 생성합니다.
데이터 디렉터리가 아니라 설정 위치만 바꾸므로 기존 로그인은 계속 쓸 수 있습니다.

첫 검증은 기본값을 생성·확인하며 코드 프롬프트를 보내지 않습니다. 이후 명령이 환경 변수를 쓰므로 이 셸을 열어 두십시오.

```bash
mkdir octomind-private-lab
cd octomind-private-lab
mkdir settings public
export OCTOMIND_CONFIG_PATH="$PWD/settings/config.toml"
octomind config --validate
unset OCTOMIND_CAPABILITIES OCTOMIND_SKILLS
```

### 4. 모델 라우팅 설정 저장

이 완전한 오버레이를 `octomind-private-lab/settings/privacy.toml`에 저장합니다. 생성된 `config.toml`과 병합합니다.
다음 단계에서 대화 시작 전에 예시 로컬 이름을 실제 선택으로 바꿉니다.

메인 모델과 압축 모델은 로컬에 남습니다. Besydr 플러그인은 끕니다. Besydr는 자체 모델(기본 `octohub:auto`, 클라우드의 Octomind 허브)을 따로 호출하면서 세션 텍스트를 보내기 때문입니다. 비공개 역할에는 자체 모델 테이블이 있고 공개 역할은 Octomind 허브를 씁니다.
서버 참조를 비우고 자동 활성화를 꺼서 이 예를 붙여 넣은 텍스트에 집중시킵니다. 프로젝트 로컬 도구나 지시 없이 이 새 디렉터리에서
시작하십시오.

```toml
auto_capabilities = false
telemetry = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "ollama:glm-5.3"
reasoning_effort = "medium"
max_tokens = 4096
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[compression.model]
name = "ollama:glm-5.3"
max_tokens = 4096

[skills]
auto_activation = false
auto_validation = false

[taps]
"private-notes-review" = "ollama:glm-5.3"

[[roles]]
name = "private_review"
system = "Explain the code supplied in this conversation. Do not request external tools or delegate work."
welcome = "Local code discussion. Check /info before pasting code."

[roles.model]
name = "ollama:glm-5.3"

[roles.mcp]
server_refs = []
allowed_tools = []

[[roles]]
name = "public_brief"
system = "Write short explanations from public information supplied by the user."
welcome = "Cloud conversation: public information only."

[roles.model]
name = "octohub:auto"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 5. 로컬 모델로 바꾸고 엔드포인트 확인

이 작은 스크립트는 오버레이의 모든 예시 로컬 모델을 바꿉니다. 일반적인 모델 식별자라면 JSON 방식으로 따옴표를 붙인 문자열은 유효한 TOML 기본 문자열이기도 합니다. `settings/privacy.toml`만 씁니다.

명시 엔드포인트를 가진 프로젝트 `.env`도 저장합니다. Octomind는 export 값 다음에 사용자 범위 `.env`, 마지막에 프로젝트
`.env`를 로드합니다. 프로젝트 대입은 옛 사용자 범위 엔드포인트가 이 세션을 돌리지 못하게 합니다.

```bash
python3 - <<'PY'
import json
import os
from pathlib import Path
path = Path('settings/privacy.toml')
text = path.read_text()
path.write_text(text.replace('"ollama:glm-5.3"', json.dumps(os.environ['PRIVATE_MODEL'])))
PY
printf '%s\n' 'OLLAMA_API_URL=http://localhost:11434/v1/chat/completions' > .env
octomind config --validate
```

### 6. 비공개 코드를 붙여 넣기 전 로컬 답 확인

새 세션을 씁니다. `-m`은 이 실행의 메인 모델을 고릅니다. 압축은 계속 방금 저장한 오버레이의 모델을 씁니다.

```bash
octomind run private_review --name local-code-check -m "$PRIVATE_MODEL"
```

각 항목을 따로 입력합니다. `/info`는 `ollama:` 모델과 `private_review` 역할을 보여야 합니다. 먼저 이 무해한 샘플을 쓰고
답 후에 다시 확인합니다. 올바른 설명은 슬라이스가 마지막 항목을 뺀다는 것입니다.

```text
/info
Explain this Python function: def total(items): return sum(items[:-1])
/info
/exit
```

### 7. tap 에이전트에 이름 전용 매핑 적용

로컬 tap 디렉터리를 만들고 아래 매니페스트를
`octomind-private-lab/octomind-private-notes/agents/private-notes-review/default.toml`에 저장합니다. 이 에이전트는 직접
만드는 파일이 공급하며, 내장 tap에 있다고 가정하지 않습니다.

```bash
mkdir -p octomind-private-notes/agents/private-notes-review
```

역할에 `[roles.model]`이 없으므로 `privacy.toml`의 `[taps]` 항목이 메인 모델을 고릅니다. `PRIVATE_WORKSPACE`는 비밀이
아닌 라벨이며 Octomind가 매니페스트를 로드할 때 채웁니다.

```toml
# Title: Private Code Notes
# Description: Explain supplied code and record unresolved questions for a local workspace.

[[roles]]
name = "private-notes-review"
system = "Explain code supplied for {{ENV:PRIVATE_WORKSPACE}}. Use only conversation content."
welcome = "Local notes for {{ENV:PRIVATE_WORKSPACE}}. Check /info before adding code."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 8. 매핑한 에이전트 실행

디렉터리를 로컬 tap으로 등록합니다. `tutorial/private-notes`는 이 예의 로컬 등록일 뿐 원격 저장소가 필요 없습니다. 결과
세션에서 `/info`를 확인하고 계속하기 전에 `/exit`하십시오.

```bash
export PRIVATE_WORKSPACE='Private code lab'
octomind tap tutorial/private-notes ./octomind-private-notes
octomind run private-notes-review
```

### 9. 클라우드 작업은 새 공개 대화에 두기

빈 `public` 디렉터리에서 새 프로세스와 세션으로 클라우드 역할을 실행합니다. 절대 설정 경로는 여전히 실습 설정을 가리킵니다.
클라우드 재정의로 비공개 대화를 재개하지 마십시오. 기록이 새 제공업체에 전송될 수 있습니다.

```bash
cd public
printf '%s\n' 'Explain what a CSV file is in two sentences.' | octomind run public_brief --format plain
cd ..
```

## 작동 확인

새 로컬 대화를 시작해 무해한 요청 전후를 확인합니다.

```bash
octomind run private_review -m "$PRIVATE_MODEL"
```

```text
/info
Reply with the word local.
/info
```

고른 `ollama:` 모델을 확인하십시오. 두 번째 터미널의 `ollama ps`에 서버에 로드한 모델이 보여야 합니다.
`settings/privacy.toml`이 main과 compression에 같은 로컬 제공업체를 지정하고 `besydr` 플러그인 항목을 비활성화하는지
확인하십시오. `/info`는 메인 세션 모델을 보고할 뿐 모든 내부 요청의 감사나 네트워크 트래픽 0의 증명이 아닙니다. 이 설정은 OS
네트워크 권한이 아니라 모델 라우팅을 통제합니다.

## 응용

- **다른 설치 모델.** 오버레이 네 곳의 로컬 모델 이름을 모두 바꾸십시오. main만 바꾸는 `-m`은 compression을 갱신하지
  않습니다. 작업에 필요한 기능과 컨텍스트 크기를 가진 모델을 고르십시오.
- **로컬 모델의 Besydr.** Besydr 모델은 Octomind 설정이 아니라 자체 설정 파일에서 정합니다. `[model] name`과
  `[decision] model`입니다([Besydr 설정](https://besydr.com/docs/configuration) 참고). `plugins` 재정의를 제거하기
  전에 둘 다 `ollama:` 모델로 지정하고, Besydr가 쓸 모델을 출력하는 `besydr config`를 실행하십시오. Octomind의 설정은
  Besydr가 텍스트를 보내는 곳을 통제하지 않습니다.
- **비공개 전용 설정.** 클라우드 예를 빼려면 `public_brief` 역할 선언과 중첩 테이블을 제거하십시오. 압축 모델은 로컬로
  두십시오.
- **일반 설정으로 복귀.** 새 셸에는 export한 설정 경로가 없습니다. 이 셸에서는 새 실행 전에
  `unset OCTOMIND_CONFIG_PATH`로 기본 설정 위치를 복원하십시오.

## 문제 해결

**요청이 클라우드 엔드포인트로 갑니다.** 프로젝트·사용자 범위 `.env` 대입, 전체 `OLLAMA_API_URL`, Ollama 서버의
cloud-disabled 로그 메시지를 확인하십시오. 설정을 바꾼 뒤 서버를 다시 시작하십시오.

**모델이 없거나 요청 중 실패합니다.** 정확한 이름을 `ollama ls`와 비교하십시오. 설정 검증은 모델 가중치를 로드하거나 API 호환을
증명하지 않습니다. Ollama 로그, 가용 메모리, 모델의 지원 컨텍스트와 구조화 출력 기능을 확인하십시오. 압축 요청은 기본 텍스트 완성
이상이 필요할 수 있습니다.

**tap 매핑이 무시되는 것 같습니다.** 명시적 매니페스트 역할 모델이 `[taps]`보다, `-m`이 둘보다 우선합니다. 예 매니페스트는
의도적으로 역할 모델을 생략합니다. 첫 실행 후 편집했다면 tap 가이드의 캐시 절차에 따라 태그의 캐시 매니페스트를 확인하십시오.

**첫 로컬 답은 되는데 이후 요청이 다른 모델을 씁니다.** compression 모델 이름, 역할 재정의, 선택한 설정 디렉터리, `besydr`
플러그인 항목 비활성을 확인하십시오. 비공개 대화를 클라우드 제공업체로 바꾸는 데 `/model`을 쓰지 마십시오. 공개 작업은 비공개 지시나
파일이 컨텍스트에 없는 새 대화에서 시작하십시오.

## 함께 보기

- [제공업체](../usage/04-providers.ko.md)
- [설정](../usage/03-configuration.ko.md)
- [역할](../usage/06-roles.ko.md)
- [Tap 시스템](../integration/04-tap-system.ko.md)
- [세션 명령](../reference/02-session-commands.ko.md)
- [압축](../usage/08-compression.ko.md)
- [Besydr 플러그인](../usage/14-supervisor.ko.md)
