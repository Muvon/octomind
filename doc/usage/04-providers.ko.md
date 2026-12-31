# AI 제공업체: 다중 LLM 모델 라우팅과 로컬 모델

`provider:model`로 모델을 고르고 인증합니다. 이 가이드는 Octomind 허브, 직접 제공업체, 로컬 엔드포인트, CLI 기반 모델을
다룹니다.

## OctoHub로 시작

기본 제공 설정은 기본적으로 Octomind 허브(`octohub:` 모델)를 사용합니다. 가장 짧은 설정은 터미널에서 `octomind`를
실행해 첫 실행 화면에서 허브를 고르거나, 직접 로그인하는 것입니다.

```bash
octomind login
octomind
```

`octomind login`은 기기 인증 흐름을 시작해 짧은 코드를 표시하고 브라우저 승인 페이지를 엽니다. 승인 후 Octomind는
`OCTOHUB_API_KEY`를 `<data-dir>/config/.env`에, 계정 세션을 `<data-dir>/config/auth.json`에 저장합니다. 허브를 통해
쓰는 모델에는 별도 자격 증명이 필요 없습니다.

기본 모델은 `octohub:auto`입니다. 한 세션에서 허브가 제공하는 다른 모델을 쓰려면 명시적 모델 재정의를
넘기십시오.

```bash
octomind run -m 'octohub:<model>'
```

`<model>`을 허브가 제공하는 모델 이름으로 바꾸십시오. Octomind는 비어 있지 않은 이름이면 그대로 보내며, 사용자의 키로
그 모델을 쓸 수 있는지는 허브가 결정합니다.

다른 OctoHub 게이트웨이 배포를 쓰려면 `OCTOHUB_API_URL`을 기본 URL로, `OCTOHUB_API_KEY`를 그 배포가 발급한 자격 증명으로
설정하십시오. 예를 들어 게이트웨이가 로컬 8080 포트에서 수신한다면:

```bash
export OCTOHUB_API_URL="http://localhost:8080"
export OCTOHUB_API_KEY="your_key"
octomind run -m octohub:auto
```

### `octohub:auto`의 용도별 라우팅

Octomind는 요청의 용도를 `X-Model-Purpose` 헤더로 알리므로, 게이트웨이가 `octohub:auto`에 대해 용도별로 모델을 고를 수
있습니다. 값은 두 가지 중 하나입니다.

| 용도 | Octomind 프로필 |
|---------|------------------|
| `main` | `[model]` |
| `compression` | `[compression.model]` |

기본 제공 설정은 둘 다 `octohub:auto`를 사용합니다. 다음은 완전한 대체 설정이 아니라 기존 프로필의 편집이며, 다른 필드는
유지하십시오.

```toml
[model]
name = "octohub:auto"

[compression.model]
name = "octohub:auto"
```

헤더에는 `supervisor` 값도 예약되어 있지만 Octomind는 더 이상 보내지 않습니다. 그 작업은 이제 Besydr 플러그인이 자체
요청과 설정으로 수행합니다. 라우팅과 모델 사용 가능 여부는 게이트웨이가 제어하며, Octomind는 라우팅 정책을 구현하지
않습니다.

## 자신의 키 사용

허브는 건너뛸 수 있습니다. 가장 짧은 방법은 대화형 설정입니다.

```bash
octomind configure
```

제공업체를 고르고, 물으면 키를 입력하고(숨김 입력), 메인 모델을 고르십시오. 그런 다음 설정은 압축에도 같은 모델을 쓸지
묻습니다. 더 저렴한 모델을 고르려면 `n`으로 답하십시오. 키는 사용자 범위 `<data-dir>/config/.env`(Unix에서 소유자 전용
권한)에 저장하며 `config.toml`에는 저장하지 않습니다. 설정이 아직 없는 첫 대화형 `octomind` 실행에서도 같은 화면이
나타납니다.

에이전트의 작업을 확인하는 프로그램인 Besydr는 자체 모델 두 개를 쓰며 기본값은 `octohub:auto`이고 허브가 필요합니다.
그래서 Besydr가 설치되어 있으면 제공업체를 고른 뒤 설정이 `Set up Besydr's models now? [y/N]`를 묻습니다. `y`를 입력하면
`besydr configure`가 열립니다.

직접 설정하려면 자격 증명을 export하십시오. 예를 들어 OpenAI:

```bash
export OPENAI_API_KEY="your_key"
```

`your_key`를 자격 증명으로 바꾸십시오. 생성된 설정에서 다른 설정은 유지하면서 기존 두 프로필의 `name`을 바꿉니다.
메인 모델만 재정의하면 기본 제공 압축 프로필은 Octomind 허브에 남습니다.

```toml
[model]
name = "openai:gpt-5.6-sol"

[compression.model]
name = "openai:gpt-5.6-sol"
```

그런 다음 검증하고 세션을 시작합니다.

```bash
octomind config --validate
octomind run -m openai:gpt-5.6-sol
```

제공업체 계정이 접근할 수 있는 모델을 사용하십시오. 명시적 역할 모델은 메인 기본값을 재정의할 수 있습니다. 다른 모델이
보이면 [역할](06-roles.ko.md)을 확인하십시오.

### 환경 파일 우선순위

제공업체 클라이언트는 환경에서 자격 증명을 읽습니다. `octomind config --api-key`는 키 저장을 거부합니다. 자격 증명을
환경이나 `.env` 파일에 넣거나, `octomind configure`가 사용자 `.env`를 쓰게 하십시오.

Octomind는 세 출처에서 자격 증명을 로드하며 뒤 출처가 앞 것을 덮어씁니다.

1. 프로세스 환경
2. 사용자 범위 `<data-dir>/config/.env`
3. 프로젝트 로컬 `./.env`

프로젝트 `.env`는 사용자 파일과 다른 자격 증명을 선택할 수 있습니다. 예를 들어 실제 키로 이 줄을 `.env`에 넣고 파일은
버전 관리에서 제외하십시오.

```bash
OPENAI_API_KEY="your_key"
```

export한 값이 적용되게 하려면 뒤 파일의 오래된 대입을 제거하십시오. 빈 값 처리는 제공업체마다 다르므로 빈 대입을 자격
증명 대체로 쓰지 마십시오. `OCTOMIND_CONFIG_PATH`는 사용자 자격 증명 디렉터리를 바꾸지 않습니다.

## 로컬 엔드포인트 URL

`octomind configure`에서 이 컴퓨터의 모델 서버에는 `local`을 고르십시오. `ollama` 행은 Ollama Cloud입니다.

`local:`의 기본값은 `http://localhost:11434/v1/chat/completions`입니다. `ollama:`의 기본값은
`https://ollama.com/v1/chat/completions`이므로 로컬 Ollama 서버를 쓰려면 명시적 엔드포인트를 설정하십시오.

```bash
export OLLAMA_API_URL="http://localhost:11434/v1/chat/completions"
octomind run -m ollama:glm-5.3
```

실행 중인 서버에 그 모델이 있어야 합니다. 모든 모델 요청을 로컬에 두려면 압축도 설정하십시오. Besydr 같은 플러그인은
자체 모델 설정이 있습니다. `LOCAL_API_URL`과 `OLLAMA_API_URL`에는 전체 엔드포인트 경로를 사용하고,
`OCTOHUB_API_URL`은 기본 URL을 받습니다. `openai:` 어댑터는 Responses API를 사용하므로, 로컬 Chat Completions 호환
엔드포인트에는 `local:`을 사용하십시오.

## 로컬 CLI 기반 모델

특수 `cli` 메타 제공업체는 로컬 에이전트 CLI를 실행하며 제공업체 자격 증명 검증을 건너뜁니다. 형식은
`cli:<backend>/<model>`입니다.

```toml
[model]
name = "cli:codex/gpt-5.6-sol"
```

설치한 백엔드가 받아들이는 모델을 고르고 기존 `[model]` 테이블을 편집하십시오. 백엔드는 별도로 설치하고 인증해야 합니다.
알려진 어댑터는 `codex`, `claude`, `cursor`, `gemini`이며 다른 백엔드 이름은 일반 어댑터를 씁니다. 실행 파일의 기본값은
백엔드 이름이며 Cursor만 `cursor-agent`입니다.

| 변수 패턴 | 효과 |
|------------------|--------|
| `CLI_<BACKEND>_COMMAND` | 실행 파일 이름이나 경로. 변수에서 백엔드 이름은 대문자 |
| `CLI_<BACKEND>_EXTRA_ARGS` | 셸 따옴표 파싱 없이 공백으로 나눈 추가 인수 |
| `CLI_<BACKEND>_MODEL_FLAG` | 어댑터의 모델 플래그 재정의 |
| `CLI_<BACKEND>_PROMPT_FLAG` | 어댑터의 프롬프트 플래그 재정의 |

Codex 백엔드는 다음 호환 변수도 받습니다.

```bash
export CODEX_COMMAND="codex"
export CODEX_REASONING_EFFORT="medium"  # low | medium | high
export CODEX_SKIP_GIT_CHECK="false"
octomind run -m cli:codex/gpt-5.6-sol
```

`CLI_CODEX_COMMAND`와 `CLI_CODEX_REASONING_EFFORT`는 `CODEX_` 별칭보다 우선합니다. 압축에는 여전히 작동하는
자체 제공업체가 필요합니다.

## 모델 전환

이번 호출만 재정의:

```bash
octomind run -m 'anthropic:claude-sonnet-4-6'
```

활성 세션 변경:

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

또는 영속 기본값은 `[model].name`을 편집하십시오. 역할과 압축 프로필은
[설정](03-configuration.ko.md#모델-프로필과-용도)에 설명한 대로 메인 프로필을 재정의할 수 있습니다.

## 제공업체 설정 진단

로드한 설정을 확인하고 작은 제공업체 요청을 해 봅니다.

```bash
octomind config --show
printf '%s\n' 'Reply with OK.' | octomind run --format plain
```

`config --show`는 Octomind 로그인을 수동 export한 게이트웨이 키와 따로 보고합니다. 그 자격 증명 행은 불완전하며 레거시
Google/AWS 변수 이름을 포함하므로, 실제 입력은 아래 제공업체 레퍼런스를 사용하십시오. 설정 검증은 설정과 모델 이름을
확인할 뿐 원격 인증이나 계정 접근은 확인하지 않습니다.

흔한 실패:

- `Invalid model format`: `provider:model`의 두 부분을 모두 넣으십시오.
- `Unsupported provider`: 아래 제공업체 레퍼런스의 접두사를 사용하십시오.
- 자격 증명 없음: 선택한 접두사의 변수를 설정하거나, 기본 Octomind 허브라면 `octomind login`을 실행하십시오.
- Octomind 허브가 키를 거부: 머신에 저장된 자격 증명을 바꾸도록 새 로그인을 강제하십시오.

```bash
octomind login --force
```

## 제공업체 레퍼런스

표는 `Cargo.lock`에 고정한 `octolib` 0.62.3을 반영합니다. 엔드포인트 변수는 선택적 재정의입니다.

| 제공업체 | 접두사 | 자격 증명과 라우팅 변수 | 엔드포인트 재정의 |
|----------|--------|----------------------------------|-------------------|
| ChatGPT | `chatgpt` | `octomind login chatgpt`로 로그인. ChatGPT 요금제 사용 | — |
| OpenRouter | `openrouter` | `OPENROUTER_API_KEY` | `OPENROUTER_API_URL` |
| OpenAI | `openai` | `OPENAI_API_KEY` | `OPENAI_API_URL` |
| Anthropic | `anthropic` | `ANTHROPIC_API_KEY` | `ANTHROPIC_API_URL` |
| Google Vertex AI | `google-vertex` | `GOOGLE_VERTEX_CREDENTIAL_FILE` 또는 `GOOGLE_APPLICATION_CREDENTIALS`. 선택 `GOOGLE_VERTEX_PROJECT_ID`, `GOOGLE_VERTEX_LOCATION` | `GOOGLE_VERTEX_API_URL` |
| Google AI Studio | `google-studio` | `GOOGLE_STUDIO_API_KEY` | `GOOGLE_STUDIO_API_URL` |
| Amazon Bedrock | `amazon` | `AWS_BEARER_TOKEN_BEDROCK`. 선택 `AWS_BEDROCK_REGION` | `AWS_BEDROCK_API_URL` |
| Cloudflare Workers AI | `cloudflare` | `CLOUDFLARE_API_KEY`와 `CLOUDFLARE_ACCOUNT_ID` | `CLOUDFLARE_API_URL` |
| DeepSeek | `deepseek` | `DEEPSEEK_API_KEY` | `DEEPSEEK_API_URL` |
| Cerebras | `cerebras` | `CEREBRAS_API_KEY` | `CEREBRAS_API_URL` |
| Groq | `groq` | `GROQ_API_KEY` | `GROQ_API_URL` |
| Together | `together` | `TOGETHER_API_KEY` | `TOGETHER_API_URL` |
| Fireworks | `fireworks` | `FIREWORKS_API_KEY` | `FIREWORKS_API_URL` |
| NVIDIA | `nvidia` | `NVIDIA_API_KEY` | `NVIDIA_API_URL` |
| MiniMax | `minimax` | `MINIMAX_API_KEY` | `MINIMAX_API_URL` |
| Moonshot / Kimi | `moonshot` 또는 `kimi` | `MOONSHOT_API_KEY` | `MOONSHOT_API_URL` |
| Z.AI | `zai` | `ZAI_API_KEY` | `ZAI_API_URL` |
| BytePlus | `byteplus` | `BYTEPLUS_API_KEY` | `BYTEPLUS_API_URL` |
| Alibaba Model Studio | `alibaba` | `ALIBABA_API_KEY`; 선택 `ALIBABA_WORKSPACE_ID` | `ALIBABA_API_URL` |
| Featherless | `featherless` | `FEATHERLESS_API_KEY` | `FEATHERLESS_API_URL` |
| Hetzner | `hetzner` | `HETZNER_API_KEY` | `HETZNER_API_URL` |
| Meta | `meta` | `META_API_KEY`. 없으면 `MODEL_API_KEY`로 대체 | `META_API_URL` |
| OpenCode Zen | `opencode-zen` | `OPENCODE_API_KEY` | `OPENCODE_ZEN_API_URL` |
| OpenCode Go | `opencode-go` | `OPENCODE_API_KEY` | `OPENCODE_GO_API_URL` |
| xAI | `xai` | `XAI_API_KEY` | `XAI_API_URL` |
| Inception Labs | `inception` | `INCEPTION_API_KEY` | `INCEPTION_API_URL` |
| Tinker | `tinker` | `TINKER_API_KEY` | `TINKER_API_URL` |
| Isoquant | `isoquant` | `ISOQUANT_API_KEY` | `ISOQUANT_API_URL` |
| Reflection | `reflection` | `REFLECTION_API_KEY` | `REFLECTION_API_URL` |
| Xiaomi MiMo | `xiaomi` | `XIAOMI_API_KEY` | `XIAOMI_API_URL` |
| OctoHub | `octohub` | 필요할 때 `OCTOHUB_API_KEY` | `OCTOHUB_API_URL` |
| WebWright | `webwright` | `WEBWRIGHT_API_KEY` | `WEBWRIGHT_API_URL` |
| Ollama | `ollama` | `OLLAMA_API_KEY`는 선택 | `OLLAMA_API_URL` |
| 로컬 OpenAI 호환 엔드포인트 | `local` | `LOCAL_API_KEY`는 선택 | `LOCAL_API_URL` |

과거의 `google:` 접두사는 현재 제공업체 팩토리가 받지 않습니다. `google-vertex:`나 `google-studio:`를 사용하십시오.
`kimi:` 접두사는 `moonshot:`의 별칭이며 `MOONSHOT_API_KEY`를 사용합니다.

다른 접두사는 해당 변수와 모델로 위의 export 후 프로필 설정 절차를 따르십시오. OpenRouter 귀속 정보는 변수가 없을 때만
`Octomind`와 `https://octomind.run`이 기본값입니다.

```bash
export OPENROUTER_APP_TITLE="My terminal assistant"
export OPENROUTER_HTTP_REFERER="https://example.com"
```

## 함께 보기

- [설정](03-configuration.ko.md) — 모델 프로필과 우선순위
- [환경 변수](../reference/04-environment-variables.ko.md) — 더 넓은 런타임 변수 레퍼런스
- [압축](08-compression.ko.md) — 압축 프로필 동작
