# 환경 변수 레퍼런스

환경 변수로 자격 증명을 설정하거나, 상태를 옮기거나, 시작·스크립트 동작을 진단할 때 사용하는 레퍼런스입니다. Octomind가
직접 읽는 변수(`src/`), 모델 라이브러리가 읽는 변수, 빌드와 테스트에서만 쓰는 변수를 정리합니다.

## 시작하기

```bash
octomind login
octomind run
```

직접 관리하는 제공업체 키는 실제 값을 환경이나 `.env`에 저장한 뒤 맞는 모델을 선택하십시오. `octomind config`는 키를
표시하지 않고 자격 증명의 존재/출처를 보여 줍니다.

## .env 파일 지원

Octomind는 시작 시 `.env` 파일을 자동으로 로드하므로 셸에서 변수를 export하는 대신 쓸 수 있습니다. API 키에
유용합니다.

```bash
# .env
OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
```

`.env` 위치 두 곳을 우선순위 순서(뒤가 우선)로 로드합니다.

1. **사용자 범위** — 공유 설정 디렉터리의 `<config_dir>/.env`(`OCTOMIND_DATA_DIR` 또는 표준 데이터 루트 아래이며 `OCTOMIND_CONFIG_PATH`와 무관). 모든 프로젝트가 공유합니다.
2. **프로젝트 로컬** — 현재 작업 디렉터리의 `./.env`. 사용자 범위 파일을 덮어씁니다.

시스템 환경 변수가 바탕이며 두 `.env` 파일이 이를 덮어씁니다.

주요 동작:

- **`.env`는 시스템 환경을 덮어씁니다.** 둘 다에 정의하면 `.env` 값이 우선합니다.
- **프로젝트 로컬 `.env`는 사용자 범위 `.env`를 덮어씁니다.** 작업 디렉터리에 설정한 키가 공유 설정 디렉터리의 같은 키보다 우선합니다.
- **빈 값은 "설정 안 됨"으로 취급합니다.** 값이 비었거나 공백뿐인 변수는 API 키 출처 감지에서 `NotFound`로 보고하지만, 이전 값은 여전히 덮어씁니다. 개별 제공업체는 빈 문자열을 없음으로 취급하지 않아도 됩니다.
- **출처 추적.** `octomind config`의 자격 증명 상태 행은 각 변수가 시스템 환경(`System`)에서 왔는지 `.env` 파일(`DotEnv`)에서
  왔는지 보여 줍니다. Octomind는 `.env`를 로드하기 전후의 값을 비교하므로
  같은 `.env` 값은 여전히 원래 환경 출처로 보고합니다.

`YOUR_PROVIDER_KEY`는 해당 제공업체에서 받은 자격 증명입니다. `.env` 파싱은 CLI/설정 로드 전에 일어나며, 파싱 오류는
경고를 출력하고 남은 dotenv 단계를 중단합니다. 사용자 범위 `.env` 위치를 선택하게 하려면 실행 환경에
`OCTOMIND_DATA_DIR`을 설정하십시오.

## API 키

보안을 위해 모든 API 키는 환경 변수에서 읽습니다. **API 키를 설정 파일에 넣지 마십시오.** `octomind
config --api-key provider:key` 명령은 런타임에 의도적으로 거부되며("API keys can no longer be set in config
file for security reasons") 대신 해당 환경 변수를 export하라고 알립니다.

제공업체 변수는 Octomind가 사용하는 모델 라이브러리 octolib(버전 0.62.3, [providers.rs](../../src/providers.rs) 경유)가
읽습니다. 아래 이름은 제공업체마다 명시적으로 정한 것이며 접두사를 대문자로 바꾸는 일반 규칙이 아닙니다. 키는 제공업체
자격 증명 확인과 요청 시 읽습니다. URL 재정의는 요청을 만들 때 읽지만, CLI 백엔드 설정은 백엔드를 구성할 때 캡처합니다.

### 제공업체 자격 증명

행에 달리 적혀 있지 않으면 필수이며, 설정하지 않은 자격 증명은 다른 제공업체에서 상속하지 않습니다.

| 변수 | 모델 접두사 | 읽는 시점 / 효과 |
|---|---|---|
| `OPENROUTER_API_KEY` | `openrouter` | OpenRouter 자격 증명. |
| `OPENAI_API_KEY` | `openai` | OpenAI 자격 증명. 아래 OAuth 주의 참고. |
| `ANTHROPIC_API_KEY` | `anthropic` | Anthropic 자격 증명. 아래 OAuth 주의 참고. |
| `DEEPSEEK_API_KEY` | `deepseek` | DeepSeek 자격 증명. |
| `GOOGLE_STUDIO_API_KEY` | `google-studio` | Google AI Studio 자격 증명. |
| `GOOGLE_VERTEX_CREDENTIAL_FILE` | `google-vertex` | 비어 있지 않은 서비스 계정 JSON 경로. 표준 Google 변수보다 우선. |
| `GOOGLE_APPLICATION_CREDENTIALS` | `google-vertex` | 대체 서비스 계정 JSON 경로. Octomind 설정 확인에도 표시. |
| `AWS_BEARER_TOKEN_BEDROCK` | `amazon` | 비어 있지 않은 Bedrock bearer 토큰. 이 어댑터는 SigV4 액세스 키를 쓰지 않음. |
| `AWS_ACCESS_KEY_ID` | 확인 전용 | `octomind config` 상태 행이 읽음. 설정해도 현재 Bedrock 어댑터를 인증하지 않음. |
| `CLOUDFLARE_API_KEY` | `cloudflare` | Workers AI 토큰. |
| `CLOUDFLARE_ACCOUNT_ID` | `cloudflare` | 요청을 만들 때 필요한 계정 식별자. |
| `CEREBRAS_API_KEY` | `cerebras` | Cerebras 자격 증명. |
| `GROQ_API_KEY` | `groq` | Groq 자격 증명. |
| `TOGETHER_API_KEY` | `together` | Together 자격 증명. |
| `FIREWORKS_API_KEY` | `fireworks` | Fireworks 자격 증명. |
| `NVIDIA_API_KEY` | `nvidia` | NVIDIA 자격 증명. |
| `MINIMAX_API_KEY` | `minimax` | MiniMax 자격 증명. |
| `MOONSHOT_API_KEY` | `moonshot`, `kimi` | 정식 접두사와 별칭이 공유하는 자격 증명. |
| `XAI_API_KEY` | `xai` | xAI 자격 증명. |
| `ZAI_API_KEY` | `zai` | Z.AI 자격 증명. |
| `BYTEPLUS_API_KEY` | `byteplus` | BytePlus 자격 증명. |
| `ALIBABA_API_KEY` | `alibaba` | Alibaba 자격 증명. |
| `FEATHERLESS_API_KEY` | `featherless` | Featherless 자격 증명. |
| `HETZNER_API_KEY` | `hetzner` | Hetzner 자격 증명. |
| `OPENCODE_API_KEY` | `opencode-zen`, `opencode-go` | 두 OpenCode 어댑터의 공유 자격 증명. |
| `INCEPTION_API_KEY` | `inception` | Inception Labs 자격 증명. |
| `META_API_KEY` | `meta` | Meta Model API 자격 증명. 없으면 `MODEL_API_KEY`로 대체. |
| `TINKER_API_KEY` | `tinker` | Tinker 자격 증명. |
| `WEBWRIGHT_API_KEY` | `webwright` | WebWright 자격 증명. |
| `ISOQUANT_API_KEY` | `isoquant` | Isoquant 자격 증명. |
| `REFLECTION_API_KEY` | `reflection` | Reflection 자격 증명. |
| `XIAOMI_API_KEY` | `xiaomi` | Xiaomi MiMo 자격 증명. |
| `OCTOHUB_API_KEY` | `octohub` | 게이트웨이 자격 증명. `octomind login`이 공유 `.env`와 현재 프로세스에 씁니다. 계정 조회도 레거시 마이그레이션을 위해 읽습니다. |
| `OLLAMA_API_KEY` | `ollama` | 선택. 생략하면 빈 자격 증명. |
| `LOCAL_API_KEY` | `local` | 선택. 생략하면 빈 자격 증명. |

```bash
export OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
echo "Explain this project" | octomind run --model openrouter:anthropic/claude-sonnet-4 --format plain
```

### OAuth 변수

| 변수 | 읽는 시점 / 효과 |
|---|---|
| `OPENAI_OAUTH_ACCESS_TOKEN` | octolib의 OpenAI OAuth 요청 경로는 API 키 인증보다 우선합니다. |
| `OPENAI_OAUTH_ACCOUNT_ID` | 그 요청 경로에서 OpenAI OAuth 토큰과 함께 필수. |
| `ANTHROPIC_OAUTH_ACCESS_TOKEN` | octolib의 Anthropic OAuth 요청 경로는 API 키 인증보다 우선합니다. |

CLI 세션이 시작되기 전에 Octomind는 API 키를 확인하며, OAuth 액세스 토큰 변수 중 하나라도 설정되어 있으면 이 확인이
실패합니다. 따라서 제공업체가 OAuth를 지원해도 OAuth만 설정한 환경에서는 `octomind run`을 시작할 수 없습니다. API 키를
쓰려면 `.env`와 실행 환경 모두에서 충돌하는 토큰을 제거하십시오.

```bash
unset OPENAI_OAUTH_ACCESS_TOKEN ANTHROPIC_OAUTH_ACCESS_TOKEN
octomind config
```

### 제공업체 라우팅과 엔드포인트 재정의

각 URL 변수는 행에 “base URL”이라 적히지 않은 한 어댑터의 기본 요청 URL을 대체합니다. 내장 엔드포인트를 쓰려면
설정하지 마십시오. 일반 `GOOGLE_API_URL`이나 범용 `<PREFIX>_API_URL` 대체는 없습니다.

| 변수 | 읽는 시점 / 효과 |
|---|---|
| `GOOGLE_VERTEX_PROJECT_ID` | 비어 있지 않은 값은 기본 Vertex URL에서 서비스 계정 JSON의 `project_id`를 덮어씀. |
| `GOOGLE_VERTEX_LOCATION` | 기본 Vertex URL의 리전. 미설정/공백이면 `us-central1`. |
| `AWS_BEDROCK_REGION` | 기본 Bedrock URL의 리전. 미설정이면 `us-east-1`. |
| `OPENROUTER_API_URL` | OpenRouter 요청 엔드포인트. |
| `OPENAI_API_URL` | OpenAI 요청 엔드포인트. |
| `ANTHROPIC_API_URL` | Anthropic 요청 엔드포인트. |
| `GOOGLE_VERTEX_API_URL` | 전체 Vertex 엔드포인트. 프로젝트/위치 URL 구성을 우회. |
| `GOOGLE_STUDIO_API_URL` | Google AI Studio 엔드포인트. |
| `AWS_BEDROCK_API_URL` | Bedrock 엔드포인트. 리전 URL 구성을 덮어씀. |
| `CLOUDFLARE_API_URL` | Workers AI 전체 엔드포인트 재정의. 기본 URL은 `CLOUDFLARE_ACCOUNT_ID`로 구성. |
| `CEREBRAS_API_URL` | Cerebras 엔드포인트. |
| `GROQ_API_URL` | Groq 엔드포인트. |
| `FIREWORKS_API_URL` | Fireworks 엔드포인트. |
| `NVIDIA_API_URL` | NVIDIA 엔드포인트. |
| `MINIMAX_API_URL` | MiniMax 엔드포인트. |
| `ZAI_API_URL` | Z.AI 엔드포인트. |
| `BYTEPLUS_API_URL` | BytePlus 엔드포인트. |
| `ALIBABA_API_URL` | Alibaba 엔드포인트. |
| `FEATHERLESS_API_URL` | Featherless 엔드포인트. |
| `HETZNER_API_URL` | Hetzner 엔드포인트. |
| `OPENCODE_ZEN_API_URL` | OpenCode Zen 엔드포인트. |
| `OPENCODE_GO_API_URL` | OpenCode Go 엔드포인트. |
| `XAI_API_URL` | xAI Responses 엔드포인트. |
| `OCTOHUB_API_URL` | OctoHub 기본 URL. |
| `OLLAMA_API_URL` | Ollama OpenAI 호환 채팅 엔드포인트. |
| `LOCAL_API_URL` | 셀프 호스팅 OpenAI 호환 채팅 엔드포인트. |
| `INCEPTION_API_URL` | Inception Labs 요청 엔드포인트. |
| `META_API_URL` | Meta Model API 요청 엔드포인트. |
| `TINKER_API_URL` | Tinker 요청 엔드포인트. |
| `WEBWRIGHT_API_URL` | WebWright 요청 엔드포인트. |
| `DEEPSEEK_API_URL` | DeepSeek 엔드포인트. |
| `MOONSHOT_API_URL` | Moonshot 엔드포인트. |
| `TOGETHER_API_URL` | Together 엔드포인트. |
| `ISOQUANT_API_URL` | Isoquant 엔드포인트. |
| `REFLECTION_API_URL` | Reflection 엔드포인트. |
| `XIAOMI_API_URL` | Xiaomi MiMo 엔드포인트. |
| `ALIBABA_WORKSPACE_ID` | Alibaba 워크스페이스. `ALIBABA_API_URL`이 없고 `ALIBABA_API_MODE=openai`가 아니면 해당 워크스페이스의 Anthropic Messages 엔드포인트를 선택. |
| `<PREFIX>_API_MODE` | 사용할 프로토콜 `anthropic` 또는 `openai`. 다른 값은 거부. `alibaba`, `deepseek`, `isoquant`, `local`, `minimax`, `moonshot`, `tinker`, `xiaomi`, `zai`에서 읽음. |
| `LOCAL_ANTHROPIC_MODELS` | 항상 Anthropic Messages 프로토콜을 쓰는 `local:` 모델 ID의 쉼표 구분 목록. |

실행 중인 로컬 서비스의 예(모델은 서비스하는 것으로 바꾸십시오):

```bash
export LOCAL_API_URL="http://127.0.0.1:8080/v1/chat/completions"
octomind run --model local:my-model
```

### CLI 메타 제공업체 백엔드 변수

`cli:BACKEND/MODEL`은 설치된 실행 파일을 실행합니다. Octomind는 `cli`의 자격 증명을 확인하지 않으며 외부
프로그램이 자체 인증을 관리합니다. 정규화한 백엔드 이름은 변수 이름에서 대문자가 됩니다.

| 변수 | 백엔드 구성 시 기본 / 재정의 동작 |
|---|---|
| `CLI_<BACKEND>_COMMAND` | 실행 파일. 보통 백엔드 이름(`cursor`는 `cursor-agent`). |
| `CODEX_COMMAND` | `CLI_CODEX_COMMAND` 다음의 레거시 Codex 실행 파일 대체. 기본 `codex`. |
| `CLI_<BACKEND>_EXTRA_ARGS` | 비어 있음. 셸 따옴표 파싱 없이 공백으로 나눈 추가 인수. |
| `CLI_<BACKEND>_MODEL_FLAG` | `-m`. 일반 백엔드 모델 인수 플래그. |
| `CLI_<BACKEND>_PROMPT_FLAG` | `-p`. 일반 백엔드 프롬프트 인수 플래그. |
| `CLI_CODEX_REASONING_EFFORT`, `CODEX_REASONING_EFFORT` | 첫 번째 변수 우선. `low`, `medium`, `high`. 미설정/잘못된 값은 `high`. |
| `CLI_CODEX_SKIP_GIT_CHECK`, `CODEX_SKIP_GIT_CHECK` | 둘 중 참 값이면 건너뜀. 기본 false. 참: `1`, `true`, `yes`, `on`(대소문자 무관). |

```bash
export CLI_CODEX_COMMAND="codex"
export CLI_CODEX_REASONING_EFFORT="high"
octomind run --model cli:codex/gpt-5
```

## Octomind 설정

| 변수 | 설명 |
|----------|-------------|
| `OCTOMIND_DATA_DIR` | 영속 Octomind 상태(설정, 세션, 로그, 캐시)를 담는 디렉터리를 재정의합니다. 호스트 로컬 실행 소켓과 의존성이 소유한 모델 캐시는 별개입니다. 데이터 경로를 해석할 때마다 읽습니다. 기본값: `~/.local/share/octomind`(Linux/macOS) 또는 `%LOCALAPPDATA%\octomind`(Windows). Windows에서는 `HOME` 리디렉션이 작동하지 않으므로, 일회용 상태 디렉터리로 octomind를 실행하는 이식 가능한 방법입니다. |
| `OCTOMIND_CONFIG_PATH` | 시작 시 주 설정 로드/마이그레이션/저장 경로를 선택합니다. 값은 주 설정 TOML의 경로이며, 그 부모 디렉터리가 여러 파일 병합의 설정 디렉터리가 됩니다(그곳의 모든 `*.toml` 병합). 기본 파일: `~/.local/share/octomind/config/config.toml`(Linux/macOS) 또는 `%LOCALAPPDATA%\octomind\config\config.toml`(Windows). |
| `OCTOMIND_SKILLS` | 세션 시작 시 사전 로드할 **정확한 스킬 이름**(쉼표 구분). 별칭, glob, 의미 조회 없음. 알 수 없는 이름은 개별적으로 실패. 반면 워크플로 단계나 WebSocket 바인드에서 지정한 스킬은 `Skill <name> not found`로 실패합니다. |
| `OCTOMIND_CAPABILITIES` | 세션 시작 시 강제 활성화할 **정확한 설치 기능 이름**(쉼표 구분). 제공업체/도구 별칭이나 퍼지 매칭 없음. 도메인과 필수 환경 게이트는 적용. |
| `OCTOMIND_RUN_LEDGER` | `octomind workflow`가 단계에 설정합니다. 실행의 비공개 비용 장부 경로입니다. 자식 프로세스가 물려받아 모델 응답마다 비용을 추가합니다. 직접 설정하지 않습니다. |
| `OCTOMIND_RUN_STEP` | `OCTOMIND_RUN_LEDGER`와 함께 설정합니다. 프로세스가 어느 워크플로 단계를 위해 일하는지 나타내며, 실행이 단계별 비용을 보고할 수 있게 합니다. |
| `OCTOMIND_SERVER_TOKEN` | 모든 WebSocket 핸드셰이크가 `Authorization: Bearer <token>`으로 제시해야 하는 공유 비밀. 환경 변수로만 지정하므로 `ps`에 나타나지 않음. 미설정이면 인증 비활성. [WebSocket 서버](../integration/01-websocket-server.ko.md) 참고. |
| `OCTOMIND_API_URL` | 계정/기기 로그인이나 텔레메트리 호출 시 읽음. 기본 `https://api.octomind.run`. 모델 라우팅이 아니라 컨트롤 플레인 기본 URL을 재정의. |
| `OCTOMIND_PANEL_URL` | 로그인 링크를 만들 때 읽음. `/app` 앞의 접두부를 설정한 패널 URL로 대체. 미설정이거나 `/app`이 없는 URL은 그대로. |
| `OCTOMIND_MEDIA_ROOT` | 첨부를 해석할 때마다 읽음. WebSocket 서버가 이름이 `<id>.`로 시작하는 첨부 파일 정확히 하나를 찾는 디렉터리. 기본 `/home/octo/.octomind/media`. [WebSocket 서버](../integration/01-websocket-server.ko.md) 참고. |
| `OCTOMIND_SHARE_URL` | 공유/분석할 때 읽음. `/share`(업로드 엔드포인트)와 `/analyze`(뷰어 링크)가 쓰는 웹 뷰어 기본 URL. 기본 `https://octomind.run`. 셀프 호스팅 인스턴스나 로컬 개발 서버를 가리킬 때만 재정의. |
| `OCTOMIND_TELEMETRY` | 텔레메트리 초기화 시 읽음. 이번 실행의 사용 텔레메트리를 끄려면 `0`/`false`/`off`/`no`, 보내지 않고 페이로드를 stderr에 출력하려면 `log`, 설정과 관계없이 강제로 켜려면 그 밖의 값. 미설정 = 설정의 `telemetry`를 따름(기본 켜짐). [텔레메트리](#텔레메트리) 참고. |
| `DO_NOT_TRACK` | 도구 간 공통 거부 표준([consoledonottrack.com](https://consoledonottrack.com)). 텔레메트리 초기화 시 읽음. 앞뒤 공백 제거 후 빈 값/`0`/`false`(`false`는 대소문자 무관)가 아니면 텔레메트리를 끄며, `OCTOMIND_TELEMETRY`와 설정**보다 먼저** 적용. |
| `RUST_LOG` | 트레이싱 필터(표준 `tracing`/`env_logger` 문법, 예: `RUST_LOG=debug`, `RUST_LOG=octomind=debug`). CLI 모드(`run --daemon` 포함)의 로깅 초기화에서 설정하면 stderr 트레이싱 구독자를 켭니다(미설정 = 색상 로그 매크로만, 트레이싱 없음). ACP/WebSocket 모드에서는 모드별 디버그 로그 파일의 `log_level` 유래 필터를 덮어씁니다. |

```bash
OCTOMIND_DATA_DIR=/tmp/octomind-demo octomind config
OCTOMIND_CONFIG_PATH=./octomind-config/config.toml octomind config --validate
RUST_LOG=octomind=debug octomind run
OCTOMIND_API_URL=http://127.0.0.1:8000 OCTOMIND_PANEL_URL=http://127.0.0.1:5173 octomind login --no-browser
OCTOMIND_MEDIA_ROOT=/srv/octomind/media octomind server
OCTOMIND_SHARE_URL=http://127.0.0.1:5173 octomind run
```

사전 로드에는 세션 `/skill`과 기능 검색의 실제 설치 이름을 고르십시오. 예를 들어 `code-review`와 `filesystem`이 설치되어
있고 사용 가능하다면:

```bash
OCTOMIND_SKILLS=code-review OCTOMIND_CAPABILITIES=filesystem octomind run developer
```

## 텔레메트리

Octomind는 CLI에서 무엇을 개선할지 정하기 위해 사용 정보를 보고합니다. 보고는 익명이지만,
Octomind 허브에 로그인한 상태라면 계정에 연결됩니다. 텔레메트리는 **기본으로 켜져** 있습니다.
`DO_NOT_TRACK=1`, `OCTOMIND_TELEMETRY=0`, 설정의 `telemetry = false`로 끕니다.
거부는 로컬에서 즉시 적용됩니다. 이를 알리는 요청을 보내지 않고 아무것도 버퍼에 담지 않습니다.

stderr가 터미널인 첫 실행은 세 줄 안내를 한 번 출력합니다. 무엇을 보내는지, 끄는 방법, 페이로드 보는 방법입니다. 설정
디렉터리의 `telemetry-notice` 파일이 표시했음을 기록합니다.

무엇이 보내지는지 정확히 보려면 `OCTOMIND_TELEMETRY=log`로 아무 명령이나 실행하십시오. 종료 시 JSON 페이로드를 stderr에
출력하고 요청은 보내지 않습니다. `DO_NOT_TRACK=1`은 여전히 우선합니다. 설정하면 아무것도 기록하거나 출력하지 않습니다.

**보내는 것** — 호출당 `start` 행, 세션이나 워크플로가 끝날 때 `session` 행, 명령이 실패하거나 프로그램이 패닉할 때
`error` 행:

- 하위 명령 이름과 사용한 긴 플래그 **이름**(값은 절대 아님)
- CLI 버전, OS, 아키텍처, 설치 출처(brew/cargo/docker/source/binary), 릴리스 변형
  (`full`, `tui`, `server`, `headless`), WSL 안에서 실행하는지, 설정이 켠 플러그인 수
- 실행이 대화형인지, CI인지, 로그인 상태인지, 첫 실행인지
- 세션 형태: 에이전트 태그, 제공업체와 모델 ID, 기간, 턴 수, 도구 호출
  수, 토큰 수(입력, 출력, 캐시 읽기, 캐시 쓰기, 추론, 압축으로 절약), 비용, 압축
  횟수, MCP 서버 수, resume/sandbox/read-only 플래그, Ctrl+C로 중단한 횟수
- 세션이 끝난 방식: `ok`, 지출 임계값이 끝낸 `stopped`, 고정 종류의 `error`(아래 제공업체
  종류, 또는 `io`, `parse`, `other`). 파이프 실행과 워크플로만 `error`로 분류합니다. 대화형, ACP, WebSocket 세션은
  실패한 턴에도 살아남으며 그 실패는 제공업체 실패로 셉니다
- 모델을 기다린 시간, 도구 실행 시간, 시작한 턴의 수와 총시간
- 세션이 시작한 서브에이전트 실행 수
- 세션 안의 다음 이벤트 **횟수**(고정 이름): 이 프로세스에서 서비스되거나 프로세스로 시작한 서브에이전트, 시작에 실패한
  MCP 서버, 가드레일이 거부한 도구 호출, 출력이 모델에 도달한 가드레일 훅이나 검증기, 실패한 스킬 검증 스크립트, 활성화한
  스킬이나 기능, 동일 라운드 한도로 끝난 턴, 다시 요청한 빈 모델 응답
- 도구별 호출 **횟수**, 도구별 실패 **횟수**, 슬래시 명령별 **횟수**. 내장 도구 이름은 그대로 보내고, 그 밖의 (MCP) 도구는
  MCP 도구 이름이 설정에서 오므로 `ext:github` 같은 고정 범주로 줄입니다
- 고정 종류별 제공업체 실패 **횟수**(`rate_limit`, `overloaded`, `auth`,
  `context_length`, `server`, `timeout`, `network`) — 횟수만, 제공업체 메시지는 절대 아님
- `octomind workflow`의 경우: 워크플로가 선언한 `name`(파일 안의 라벨이며 로드한 경로는 아님), 단계 수, 합계, 실패 여부
- 패닉의 경우: Octomind 자체 소스에서 발생한 위치(`src/acp/hosted.rs:332` 같은 소스 파일과 줄. 의존성은
  `tokio-1.54.1/src/runtime/park.rs:7`)와 하위 명령, 시작 후 시간. 패닉 메시지는 보내지 않음
- 컴퓨터에서 생성하며 어떤 신원과도 연결되지 않는 무작위 로컬 설치 ID. 로그인한 경우 이벤트는 계정에 귀속됩니다.

**절대 보내지 않는 것** — 코드, 프롬프트, 모델 응답, 파일 경로, 도구 인수, 셸 명령, 환경 값, 저장소 이름이나 remote,
오류 메시지. 실패는 고정 슬러그(`network`, `timeout`, `io`, `parse`, `panic`, `other`)로만 보고하며, 패닉은 위의 소스
위치를 추가합니다.

정확한 전송 키:

| 객체 | 키 |
|---|---|
| Batch | `v`, `machine_id`, `version`, `os`, `arch`, `install`, `events` |
| Event identity | `name`, `ts`, `command`, `flags`, `kind`, `agent`, `provider`, `model`, `outcome`, `error_kind`, `location` |
| Event measurements | `duration_ms`, `turns`, `tool_calls`, `tokens_in`, `tokens_out`, `tokens_cached`, `tokens_reasoning`, `cost_micro`, `compressions`, `mcp_servers`, `api_ms`, `tool_ms`, `user_turns`, `turn_ms`, `tokens_cache_write`, `tokens_saved`, `agent_runs`, `plugins`, `cancels` |
| Event counts | `tools`, `tool_errors`, `commands`, `api_errors`, `counts` |
| Event state | `build`, `wsl`, `readonly`, `resumed`, `sandbox`, `tty`, `ci`, `signed_in`, `first_run` |

`counts`의 키는 `agent_hosted`, `agent_process`, `mcp_start_failed`, `guardrail_block`, `hook_note`,
`validator_note`, `skill_validation_failed`, `skill`, `capability`, `stop_identical_rounds`, `empty_retry`입니다.

비어 있거나 기본값인 선택 필드는 생략하며, 비용은 정수 마이크로 USD입니다.

전송하는 모든 것은 `src/telemetry.rs`의 구조체에 이름 붙은 필드이며, 선언한 에이전트/모델/워크플로 식별자는 문자열입니다.
로컬 회계는 그 전송 스키마에 없습니다. 이벤트는 메모리에 버퍼링해 종료 시 2초 제한 시간으로 한 번 보냅니다. 플러시가 종료에
최대 그만큼 더할 수 있고 실패는 디버그 로그만 남깁니다.

패닉은 아무것도 보내기 전에 프로그램을 끝내므로, 그 행은 데이터 디렉터리의 `telemetry-crashes.jsonl`에 써 다음 실행이
보냅니다. 최신 10개까지만 대기합니다. 텔레메트리를 끈 실행은 아무것도 보내지 않고 파일을 삭제합니다.

`complete`와 `compact`는 텔레메트리 초기화를 건너뜁니다. 도구, 명령, 이벤트 횟수는 세션별로 보관하므로, 여러 세션을
서비스하는 프로세스(WebSocket 서버, ACP 에이전트, 다른 세션 프로세스에 호스팅된 에이전트, `/new` 뒤의 대화형 실행)는 각
세션의 횟수와 그 세션을 로드한 이후 시간을 보고합니다. WebSocket 서버는 클라이언트가 세션을 닫거나 명령으로 끝낼 때
session 행을 기록하고 바로 보냅니다. Ctrl+C나 SIGTERM에서는 아직 가진 모든 세션의 행을 기록하고, MCP 서버를 닫고,
버퍼를 보낸 뒤 상태 0으로 종료합니다. 두 번째 Ctrl+C나 SIGTERM은 상태 130으로 즉시 끝냅니다. 그 순간 턴 중간인 세션은
보고하지 않으며, 서버 시작 때 실패한 MCP 서버처럼 서버가 세션 밖에서 센 것도 보고하지 않습니다. start 행은
`CI`(`DO_NOT_TRACK`과 같은 규칙의 참 값)와 `GITHUB_ACTIONS`(빈 값을 포함해 존재하는 Unicode 값)도 읽으며, 이는
`ci` 필드를 설정할 뿐 세션 동작을 바꾸지 않습니다.

```bash
DO_NOT_TRACK=1 octomind run
OCTOMIND_TELEMETRY=0 octomind run
OCTOMIND_TELEMETRY=log octomind run   # print the payload, send nothing
```

## 설치 스크립트

자동화/CI 환경에서 `install.sh`가 쓰는 변수입니다.

| 변수 | 설명 |
|----------|-------------|
| `GITHUB_TOKEN` | 인증 설치 요청용 GitHub API 토큰 |
| `GH_TOKEN` | 대체 토큰 변수(GitHub CLI 관례) |
| `OCTOMIND_INSTALL_DIR` | 설치 디렉터리 재정의(기본값: `~/.local/bin/`) |
| `OCTOMIND_VERSION` | 최신 대신 특정 버전 설치 |

```bash
OCTOMIND_INSTALL_DIR="$HOME/.local/bin" bash install.sh
```

소스 체크아웃에서 실행하십시오. 필요하면 `GITHUB_TOKEN`, `GH_TOKEN`, `OCTOMIND_VERSION`을 사용자가 제공합니다.
이는 설치 프로그램 입력이며 Rust 런타임이 읽는 것이 아닙니다.

## OpenRouter 전용

이 귀속 헤더는 OpenRouter가 앱을 식별하고 순위를 매기는 방식을 제어합니다.

| 변수 | 기본값 | 설명 |
|----------|---------|-------------|
| `OPENROUTER_APP_TITLE` | `"Octomind"` | OpenRouter에 보내는 애플리케이션 제목 |
| `OPENROUTER_HTTP_REFERER` | `"https://octomind.run"` | OpenRouter에 보내는 HTTP referer |
| `OPENROUTER_APP_CATEGORIES` | `"cli-agent"` | 쉼표로 구분한 OpenRouter 앱 카테고리(`X-OpenRouter-Categories`) |

보통 직접 설정하지 않습니다. Octomind가 시작 시(`.env` 로드 단계이며 `.env` 파일이 없어도 항상 실행)
**아직 정의되지 않은 경우에만** 나열한 기본값으로 자동 설정합니다. 기본값을 바꾸려면 직접 export하십시오.

```bash
OPENROUTER_APP_TITLE="My Octomind setup" OPENROUTER_HTTP_REFERER="https://example.org" octomind run
```

## 템플릿 변수

역할 프롬프트 자리표시자와 `octomind vars`는 [설정
레퍼런스](03-config-reference.ko.md#템플릿-변수)에 설명되어 있으며 프로세스 환경 변수가 아닙니다.

## 웹훅 훅 환경 변수

들어오는 웹훅을 처리하는 훅 스크립트에서 사용할 수 있습니다.

| 변수 | 설명 |
|----------|-------------|
| `HOOK_NAME` | 발동한 훅 이름 |
| `HOOK_METHOD` | HTTP 메서드. 다른 메서드는 스크립트 실행 전에 거부하므로 항상 `POST` |
| `HOOK_PATH` | 요청 경로 |
| `HOOK_QUERY` | 쿼리 문자열 |
| `HOOK_CONTENT_TYPE` | Content-Type 헤더 값 |
| `HOOK_SESSION` | 훅이 연결된 세션 이름 |
| `HOOK_HEADER_*` | 각 HTTP 헤더를 `HOOK_HEADER_<NAME>`으로(대문자, 하이픈은 밑줄) |

웹훅 처리 스크립트에서 원시 본문은 stdin입니다. 다음 실행 본문은 주입할 메시지를 출력합니다.

```bash
#!/bin/sh
printf 'Webhook %s received at %s\n' "$HOOK_NAME" "$HOOK_PATH"
cat
```

`[[hooks]].script`에 경로를 설정하십시오. 실행 가능한 설정은 [설정 레퍼런스](03-config-reference.ko.md#hooks)를
참고하십시오.

## 로컬 도구와 가드레일 스크립트 변수

다음은 Octomind가 설정하는 자식 프로세스 계약이며 시작 설정이 아닙니다.

| 변수 | 사용 위치 |
|----------|----------------|
| `OCTOMIND_TOOL_NAME` | 프로젝트 로컬 도구 이름 |
| `OCTOMIND_PARAM_<NAME>` | 로컬 도구 매개변수 하나(이름 대문자화). 복합 값은 JSON 문자열 |
| `OCTOMIND_WORKDIR` | 로컬 도구, 파이프, 훅, 검증기, 모니터의 현재 세션 workdir |
| `OCTOMIND_SCRIPT_DIR` | 가드레일 파이프·훅·검증기. `$0`이 세션 스냅샷 사본이므로 원본 스크립트의 디렉터리 |
| `OCTOMIND_ROLE` | 가드레일 파이프와 검증기의 현재 역할 |
| `PIPE_NAME`, `PIPE_RUN_COUNT`, `SESSION_MESSAGE_COUNT` | 가드레일 `[[pipe]]` 식별과 세션별 카운터 |
| `OCTOMIND_CAPABILITY`, `OCTOMIND_TOOL`, `OCTOMIND_SUCCESS` | 가드레일 `[[hook]]` 호출 메타데이터. 성공은 `1` 또는 `0` |
| `OCTOMIND_VALIDATOR` | 가드레일 `[[validator]]` 이름 |
| `OCTOMIND_MONITOR_ID` | 내장 모니터 명령 식별자 |

해당 스크립트 안에서 export된 메타데이터를 사용합니다. 예를 들어 로컬 도구:

```bash
#!/bin/sh
printf 'Tool %s in %s\n' "$OCTOMIND_TOOL_NAME" "$OCTOMIND_WORKDIR"
```

MCP stdio 자식은 프로세스 환경을 상속하며, 명시적 서버 `env` 항목이 상속값을 덮어씁니다. [MCP
도구](../usage/07-mcp-tools.ko.md)를 참고하십시오.

## 동적 환경 이름

| 사용 위치 | 읽는 시점 / 재정의 동작 |
|---|---|
| tap `{{ENV:KEY}}` 자리표시자 | 에이전트 해석 중 지정 변수를 읽음. 미설정 값은 대화형으로 요청해 실행 디렉터리 `./.env`에 덧붙이고 프로세스에 저장할 수 있음. 명시적 빈 값은 허용. |
| `{{ENV:KEY}}`를 포함한 MCP stdio `command`, `args`, `env`나 HTTP `headers` | 생성/연결 전에 부모 환경에서 해석. 없거나 빈 의존성은 기능 활성화를 막음. 명시적 자식 항목이 상속값을 덮어씀. |
| 스킬 `env(KEY)` / `env(KEY=value)` 규칙 술어 | 규칙 매칭 중 지정 변수를 지정한 정확한 값과 비교하거나, 값이 없으면 비어 있지 않은 존재를 요구. |
| 자격 증명 출처 확인 | `octomind config`가 `.env`를 로드하기 전에 모든 Unicode 환경 변수를 기록하고 상태 표시에 필요한 키를 읽음. 다른 설정은 정의하지 않음. |

```toml
[[mcp.servers]]
name = "private-api"
type = "http"
url = "http://127.0.0.1:9000/mcp"
headers = { Authorization = "Bearer {{ENV:PRIVATE_API_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

연결하기 전에 `PRIVATE_API_TOKEN`을 서버의 자격 증명으로 설정하십시오. 키 이름은 이 설정이 정합니다.

## 런타임과 플랫폼 변수

| 변수 | 효과 |
|----------|--------|
| `XDG_RUNTIME_DIR` | Unix에서 세션 소켓/PID 파일을 `$XDG_RUNTIME_DIR/octomind` 아래에 둠. 아니면 사용자별 시스템 임시 디렉터리 사용. |
| `KITTY_WINDOW_ID` | 인라인 이미지 표시의 Kitty 그래픽 지원 신호. |
| `TERM` | `kitty`를 포함한 값도 Kitty 인라인 이미지 프로토콜을 선택. |
| `TERM_PROGRAM` | `ghostty`/`WezTerm`은 Kitty 그래픽, `iTerm.app`/`Tabby`/`vscode`는 iTerm2 이미지 프로토콜 선택. |
| `SHELL` | 프롬프트 시스템 정보로 읽음. 미설정이면 `unknown` 표시. tap 의존성 실행기를 고르지는 않음. |
| `ProgramFiles`, `ProgramFiles(x86)` | Windows 의존성 스크립트 시작이 PATH의 `bash`로 대체하기 전에 이 디렉터리 아래 `Git/bin/bash.exe`를 탐색. |
| `HOME`, `LOCALAPPDATA` | 기본 데이터/홈 경로를 위한 디렉터리 라이브러리의 플랫폼 입력. `HOME`은 스킬 테스트에서 직접 저장/복원. |
| `TMPDIR` | macOS/Unix의 플랫폼 임시 디렉터리 입력. `std::env::temp_dir()`를 통해 런타임 파일과 추출 스냅샷에 영향. |
| `PATH` | 하위 프로세스/의존성의 실행 파일 조회. 소스 테스트가 직접 저장/복원하고 CLI 제공업체가 읽음. |
| `CODEX_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY` | `codex`와 `antigravity` 엔진의 API 키. 없으면 엔진이 자체 로그인을 사용. [외부 엔진](../integration/06-outside-engines.md) 참고. |
| `WSL_DISTRO_NAME` | 설정되어 있으면 텔레메트리 행을 WSL에서 온 것으로 표시. |

이 입력은 디렉터리, 실행 파일, 프롬프트, 이미지 프로토콜을 해석할 때 읽으며 TOML 재정의가 아닙니다.
`KITTY_WINDOW_ID` 존재가 `TERM`보다, `TERM`이 `TERM_PROGRAM`보다 우선합니다. `src/`에는 Octomind의
`HF_HUB_CACHE`나 `HF_HOME` 읽기가 없으며, 고정된 octolib Hugging Face 로더가 `HF_HOME`을 공유 모델 캐시로
설정합니다. Octomind의 임베딩 가중치를 옮기려고 이전에 문서화한 그 이름에 의존하지 마십시오. 모델 다운로드는
`OCTOMIND_DATA_DIR/cache/embeddings` 아래 벡터 캐시와 별개입니다.

```bash
XDG_RUNTIME_DIR=/tmp octomind run --name runtime-demo
```

Unix에서 이는 `/tmp/octomind`를 사용하며 비공개 디렉터리 소유/권한 확인을 합니다.

## 빌드와 테스트 전용 변수

다음은 `src/`에 있지만 프로덕션 CLI 설정이 아닙니다. 설정해도 벤치마크나 테스트가 실행되지 않습니다.

| 변수 | 읽는 시점 / 기본값 / 용도 |
|---|---|
| `CARGO_PKG_VERSION` | 컴파일 시점 `env!`. CLI 버전, 브랜딩, ACP/MCP 구현 정보, 계정 클라이언트 정보, 텔레메트리에 포함. Cargo가 제공. |
| `CARGO_MANIFEST_DIR` | 테스트의 컴파일 시점 `env!`. 저장소 픽스처 위치를 찾음. |
| `OCTOMIND_ACP_TEST_FIXTURE` | 비어 있지 않은 마커가 자식 프로세스 ACP 픽스처를 선택. 보통 없음. |
| `OCTOMIND_RESOLVER_PROBE` | 임시 리졸버 테스트 마커. 의존성 격리 검증을 위해 저장/복원. |
| `GIT_DIR`, `GIT_WORK_TREE` | Git 검사를 격리하려 플러그인 테스트에서 저장/복원. Octomind 설정 재정의가 아님. |

테스트 환경 가드는 위의 런타임/제공업체 변수를 포함해 테스트가 고른 임의 이름도 읽고/저장하고/복원합니다. 그 픽스처 이름과
값은 프로덕션 설정 옵션을 추가하지 않습니다.

## 자주 묻는 질문

- **export한 키가 왜 적용되지 않나요?** 두 `.env` 파일이 export를 덮어씁니다. 프로젝트 파일을 마지막에 확인하십시오. 빈 대입도
  앞의 값을 가립니다.
- **커스텀 설정 경로가 왜 자기 `.env`를 로드하지 않나요?** 사용자 dotenv 로드는 항상 데이터 루트 아래의 표준 공유 설정
  디렉터리를 씁니다. `OCTOMIND_CONFIG_PATH`는 TOML 로드/저장 동작만 선택합니다.
- **config는 AWS가 설정됐다는데 Bedrock은 왜 키가 없다고 하나요?** 상태 행은 `AWS_ACCESS_KEY_ID`를 확인하고,
  제공업체는 `AWS_BEARER_TOKEN_BEDROCK`이 필요합니다.
- **OAuth가 왜 첫 요청 전에 실패하나요?** Octomind는 세션이 시작되기 전에 API 키가 필요합니다. OAuth 주의를 참고하십시오.
- **텔레메트리를 꺼도 왜 로컬 파일이 남나요?** 텔레메트리 거부는 세션 로그, 로컬 회계, 압축 아카이브를 끄지 않습니다.

## 소스 맵

직접 읽기: [env_source.rs](../../src/config/env_source.rs), [loading.rs](../../src/config/loading.rs),
[directories.rs](../../src/directories.rs), [account.rs](../../src/account.rs), [telemetry.rs](../../src/telemetry.rs),
[client.rs](../../src/mcp/client.rs), [skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) (`OCTOMIND_SKILLS`),
[skill.rs](../../src/mcp/runtime/skill.rs)(스킬 `env(KEY)` 술어),
[capability.rs](../../src/mcp/runtime/capability.rs). 제공업체 위임/사전 점검:
[providers.rs](../../src/providers.rs), [setup.rs](../../src/session/chat/session/setup.rs). 제공업체 이름과
변수는 고정된 `octolib 0.62.3` 소스의 `src/llm/factory.rs`와 `src/llm/providers/*.rs`
(`cli/mod.rs` 포함)에서 확인했습니다. 모델 캐시 동작은
`src/embedding/provider/huggingface/mod.rs`와 `src/storage.rs`에 있습니다.

## 함께 보기

- [CLI 레퍼런스](01-cli-reference.ko.md)
- [세션 명령](02-session-commands.ko.md)
- [설정 레퍼런스](03-config-reference.ko.md)
- [제공업체 가이드](../usage/04-providers.ko.md)
