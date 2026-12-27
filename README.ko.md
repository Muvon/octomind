<div align="center">
  <a href="https://octomind.run">
    <img src="assets/logo.svg" width="560" alt="Octomind — 오픈 소스 코딩 에이전트 하네스" />
  </a>

  <h3>터미널에서 쓰는 오픈 소스 코딩 에이전트. 원하는 모델과 함께 쓰세요.</h3>

  [![CI](https://github.com/Muvon/octomind/actions/workflows/ci.yml/badge.svg)](https://github.com/Muvon/octomind/actions/workflows/ci.yml)
  [![Crates.io](https://img.shields.io/crates/v/octomind?style=flat-square&color=7c3aed)](https://crates.io/crates/octomind)
  [![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmuvon%2Foctomind%2Fbadges%2Fcoverage.json&style=flat-square)](https://github.com/muvon/octomind/actions/workflows/ci.yml)
  [![License](https://img.shields.io/badge/license-Apache%202.0-7c3aed?style=flat-square)](LICENSE)
  [![Stars](https://img.shields.io/github/stars/muvon/octomind?style=flat-square&color=7c3aed)](https://github.com/muvon/octomind/stargazers)

  [웹사이트](https://octomind.run) · [문서](https://octomind.run/docs/) · [Tap 레지스트리](https://github.com/muvon/octomind-tap) · [벤치마크](#벤치마크) · [이슈](https://github.com/muvon/octomind/issues)

  <a href="README.md">English</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.pt-br.md">Português (Brasil)</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.zh-cn.md">简体中文</a> |
  <a href="README.zh-tw.md">繁體中文</a>
</div>

---

Octomind는 코드를 읽고 고치며, 명령을 실행하고, 저장소를 검색해요. OpenAI, Anthropic, OpenRouter, DeepSeek, Ollama 등 여러 제공업체와 작동해요. 도구를 호출할 때마다 승인을 묻지 않아요. 해서는 안 되는 일을 파일에 [규칙](#가드레일-코드로-쓰는-정책)으로 적어 두므로, 같은 에이전트를 아무도 지켜보지 않는 CI에서도 돌릴 수 있어요. 기본적으로는 그런 파일이 없어서, 역할이 허용하는 모든 도구를 쓸 수 있어요.

macOS(Apple Silicon)나 Linux에 설치한 다음 프로젝트에서 시작하세요. 첫 실행 때 어떤 모델 제공업체를 쓸지 물어봐요. [Windows, Homebrew 및 다른 방법](#설치).

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
cd ~/your/project
octomind run developer
```

Codex CLI와 같은 모델에서 Octomind는 해결한 작업당 토큰을 gpt-6.1-sol에서는 약 3분의 1 적게, gpt-6.2-astra에서는 절반만 썼어요. Microsoft의 도구 하나짜리 에이전트인 [Freehand](https://github.com/microsoft/FreeHand)와는 gpt-6.3-astra에서 비교했는데, 단발 작업 해결 수가 같았고 해결당 토큰도 거의 같았어요.

<p align="center">
  <a href="https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gold--13-one-shots--2-long-run-sequences">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/bench-tokens-dark.svg">
      <img src="assets/bench-tokens-light.svg" width="100%" alt="같은 모델에서 Octomind와 Codex CLI, Freehand, Pi 비교. octobench GOLD 스위트, 클라이언트당 5라운드. gpt-6.1-sol: 단발 실행은 둘 다 65개 중 38개 해결, 해결당 토큰은 Codex CLI 3.4M, Octomind 2.2M, 해결당 비용은 $0.59와 $0.45. gpt-6.2-astra: 해결은 Codex CLI 65개 중 56개, Octomind 65개 중 53개, 해결당 토큰은 3.0M과 1.5M, 해결당 비용은 $1.85와 $1.15. gpt-6.3-astra: Freehand와 Octomind 모두 65개 중 54개 해결, 해결당 토큰은 둘 다 1.7M, 해결당 비용은 Freehand $1.45, Octomind $1.37. gpt-6.3-astra의 별도 쌍: 해결은 Pi 65개 중 56개, Codex CLI 65개 중 53개, 해결당 토큰은 3.1M과 2.9M, 해결당 비용은 $1.88와 $1.81">
    </picture>
  </a>
</p>

단발 작업 해결률은 gpt-6.1-sol에서, 그리고 Freehand와 비교한 gpt-6.3-astra에서 같았고, gpt-6.2-astra에서는 뚜렷한 차이가 없었어요(65개 중 Codex CLI 56개, Octomind 53개). Pi와 Codex CLI는 gpt-6.3-astra를 별도 쌍으로 실행해 65개 중 56개와 53개를 해결했어요. [수치와 라운드별 기록](#같은-모델에서-비교한-octomind-codex-cli-freehand-pi).

<p align="center">
  <a href="examples/fix-a-bug">
    <img src="examples/fix-a-bug/demo.gif" width="720" alt="Octomind가 중첩 범위 버그를 고치고 테스트 7개를 모두 통과시키며 테스트 파일은 그대로 둬요">
  </a>
</p>

[녹화한 버그 수정 데모](examples/fix-a-bug): 실패하는 테스트 두 개, 에이전트의 수정, 그리고 독립적인 테스트 재실행이에요.

Octomind는 Apache 2.0 오픈 소스예요. 기본 설치는 [Besydr](#besydr)도 내려받아요. Besydr는 작업을 계획하고 확인하며 거기서 배우는 무료 비공개 소스 플러그인이에요. 설정 한 줄로 끌 수 있어요.

## 작동 방식

그림은 여러분의 메시지에서 답까지 턴 하나를 따라가요. 모델이 무엇을 보게 되는지, 도구를 어떻게 실행하는지, 턴이 언제 끝날 수 있는지, 다음 세션이 무엇을 기억하는지예요. 왼쪽의 Octomind가 루프를 실행해요. 오른쪽의 [Besydr](https://besydr.com)에는 루프의 다섯 지점에서 물어봐요.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-it-works-dark.svg">
  <img src="assets/how-it-works-light.svg" width="100%" alt="두 개의 레인. Octomind(오픈 소스)는 에이전트 루프를 실행해요: 프롬프트, 컨텍스트 조립(AGENTS.md와 스킬, 압축), 모델, 도구 루프(가드, MCP 도구, 훅, 반복 중단), 턴 종료, 검증기, 응답. Besydr(비공개 소스, Octomind와 함께 무료, besydr.com)는 그 루프의 다섯 이벤트에 답해요: 프롬프트마다 맞는 교훈과 상시 규칙을 더하고, 도구 전에 호출을 거부할 수 있고, 도구 뒤에 큰 결과를 압축하고 루프 메모를 더하며, 모델이 끝났다고 하면 완료 확인을 실행하고, /done이나 종료 때 이후 세션이 떠올릴 교훈을 배워요">
</picture>

- **모델이 보는 것**은 도구 라운드마다가 아니라 사용자 메시지마다 한 번 만들어요. `AGENTS.md`, 규칙이 프롬프트와 맞는 스킬(표준 `SKILL.md` 폴더), 그 스킬에 필요한 도구 묶음(필요할 때 자체 MCP 서버를 시작해요)이에요. Besydr는 맞는 과거 교훈 몇 개와 상시 규칙을 더해요. [스킬](doc/usage/15-skills.ko.md) · [학습](doc/usage/13-learning.ko.md)
- **압축**은 대화가 길어지면 오래된 턴을 요약으로 바꿔요. 원본 메시지는 세션 보관소에 남고, 요약에는 각 부분이 보관소의 어느 블록에서 왔는지 적혀요. 에이전트는 `recall` 도구로 어떤 블록이든 글자 그대로 다시 가져올 수 있어요. 일반 도구 결과로 도착하므로 앞의 메시지는 바뀌지 않고 프롬프트 캐시가 유지돼요. [압축](doc/usage/08-compression.ko.md)
- **가드, 훅, 검증기**는 `.agents/guardrails.toml`의 규칙과 그 규칙이 호출하는 스크립트예요. 적용 여부는 모델이 결정하지 않으며, Besydr의 검사보다 먼저 실행돼요. [가드레일](doc/usage/18-guardrails.ko.md)
- **반복되는 도구 라운드**는 똑같은 라운드가 연속 `max_identical_rounds`번(기본 10) 실행되면 알림과 함께 턴을 끝내요. Besydr가 있든 없든 Octomind가 직접 해요.

### Besydr

[Besydr](https://besydr.com)는 작업을 계획하고 확인하며 거기서 배워요. 별도의 비공개 소스 프로그램이며, 지금까지는 Octomind와 함께 무료예요. Octomind 자체는 오픈 소스(Apache 2.0)이고 에이전트 루프, 도구, 가드레일을 실행해요.

Octomind는 Besydr를 플러그인으로 실행해요. 루프의 정해진 지점에서 Octomind가 이벤트를 보내고, 답을 기다려 적용해요.

| 시점 | Besydr가 하는 일 |
|---|---|
| 프롬프트마다 | 맞는 과거 교훈 몇 개와 상시 규칙을 모델이 보는 내용에 더해요 |
| 도구 호출 전 | 그 라운드의 호출을 확인하고, 충돌이 확인될 때만 거부해요 |
| 도구 호출 후 | 너무 큰 결과는 작업에 필요한 줄만 남기고, 라운드가 반복되거나 새로운 것이 없으면 메모를 더해요 |
| 모델이 끝났다고 할 때 | 여러분의 요청으로 만든 체크리스트에 비추어 작업을 확인해요. 빠진 것이 있으면 에이전트를 다시 작업으로 돌려보내요 |
| `/done` 또는 세션 종료 | 세션에서 여러분의 말 그대로 교훈을 뽑고, 이후 세션이 맞는 것을 떠올려요 |

Besydr는 `/plan`이 보여 주는 계획도 만들고 진행해요. 새 설정에는 Besydr가 들어 있고 Octomind가 처음 쓸 때 내려받아요. 그 뒤에는 Besydr 서버 하나가 모든 세션을 처리해요. Besydr 없이 단순한 에이전트 루프를 돌리려면 해당 항목에 `enabled = false`를 설정하세요. [Octomind가 Besydr를 실행하는 방식](doc/usage/14-supervisor.ko.md) · [플러그인 프로토콜](doc/integration/05-plugins.ko.md) · [학습](doc/usage/13-learning.ko.md) · [Besydr 문서](https://besydr.com/docs)

## Octomind를 쓰는 이유

Octomind는 긴 작업과 아무도 지켜보지 않는 실행을 위해 만들었어요.

- **승인 프롬프트 대신 파일에 쓰는 규칙.** [가드레일](doc/usage/18-guardrails.ko.md)은 TOML 규칙과 스크립트예요. 가드는 도구 호출 전에, 훅은 결과 뒤에, 검증기는 턴 뒤에 실행돼요. 아무도 클릭할 필요가 없으므로 CI, 데몬, 예약 실행에서도 작동해요.
- **공개 벤치마크.** 작업, 라운드별 기록, 재현 안내는 [벤치마크](#벤치마크)에 링크해 뒀어요.
- **바로 쓰는 에이전트.** `octomind run developer`는 [tap](doc/integration/04-tap-system.ko.md)에서 패키지된 에이전트(프롬프트, 모델, MCP 서버, 도구 권한)를 가져와요. 에이전트는 파일 하나, `agents/<name>/default.toml`이고, 전문 분야는 요청이 맞을 때 로드되는 스킬이에요. 비공개 tap에는 `acme:reviewer` 같은 변형을 추가할 수 있어요. 저장소 하나로 직접 게시하세요.
- **긴 세션.** [압축](doc/usage/08-compression.ko.md)은 긴 대화의 오래된 부분을 줄이고 작업과 최근 메시지 몇 개는 남겨 둬요.
- **일하면서 프로젝트를 배워요.** [Besydr](https://besydr.com)를 통해, 여러분이 바로잡은 것과 말한 규칙이 여러분의 말을 인용한 교훈이 되어 프로젝트와 역할 범위에 저장되고, 이후 세션에서 다시 나와요. [학습](doc/usage/13-learning.ko.md)
- **어떤 모델이든, 어떤 예산이든.** Octomind 허브나 직접 발급한 키(OpenRouter, Anthropic, OpenAI, DeepSeek, Ollama 등)를 쓰고, 역할마다 모델을 고르고, 요청별·세션별 지출 상한을 둘 수 있어요. 세션 상한에 도달하면 터미널 세션은 y/N을 묻고, 요청 상한에 도달하면 해당 요청을 멈춰요. 비대화형 실행은 어느 상한이든 종료 코드 75로 멈춰요.
- **단순한 TOML 설정.** 모델, 도구, 역할, 가드레일, 예산을 코드를 쓰지 않고 TOML 파일에서 설정해요.

```bash
# 대화형
octomind run developer

# 비대화형 — CI, 스크립트, 자동화
echo "Explain the auth module" | octomind run developer --format plain

# 데몬 — 계속 띄워 두고 다른 터미널에서 말 걸기
echo "watch the build" | octomind run --name watcher --daemon --format jsonl
octomind send --name watcher "run the test suite"
```

## 빠른 시작

**1. 설치** (macOS, Linux):

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
```

Windows에서는 PowerShell에서 실행해요.

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

macOS에서는 Homebrew로도 설치할 수 있어요.

```bash
brew install muvon/tap/octomind
```

**2. 모델을 어디에서 가져올지 고르세요.** 터미널에서 octomind를 한 번 실행하세요.

```bash
octomind
```

첫 대화형 실행은 설정을 쓰기 전에 모델을 어디에서 가져올지 물어봐요.

- **Octomind hub**(권장): 브라우저 로그인 한 번이면 `auto`가 작업마다 모델을 골라요. 구매한 크레딧으로 결제해요.
- **직접 사용하는 제공업체**: OpenRouter, OpenAI, Anthropic, DeepSeek, Ollama Cloud를 비롯해 octomind가 지원하는 모든 제공업체예요. Octomind는 입력이 보이지 않게 키를 묻고, 자체 `.env`(여러분만 읽을 수 있어요)에 저장한 뒤, 제공업체의 모델 목록에서 고르게 해요. 모델 하나로 메인 에이전트와 압축을 모두 처리하거나 각각 고를 수 있어요.
- **이 컴퓨터**: 직접 실행하는 모델 서버에는 `local`을 고르세요. 키가 필요 없고 그 서버의 모델을 보여 줘요. 기본 주소는 Ollama가 쓰는 `localhost:11434`예요. 다른 서버는 `LOCAL_API_URL`을 설정하세요. Besydr는 자체 모델 설정이 있어요.
- **건너뛰기**: 기본 제공 설정(`octohub:auto`)을 유지해요.

나중에 바꾸려면 `octomind configure`를 실행하세요. 스크립트, 파이프 입력, `--format` 실행에는 이 화면이 나오지 않고 기본 설정을 써요.

**3. 프로젝트에서 에이전트를 실행하세요.**

```bash
cd ~/your/project
octomind run developer
```

이제 `developer` 에이전트와의 세션에 들어왔어요. 에이전트가 직접 코드를 읽고 명령을 실행해요. 인터페이스는 마크다운을 렌더링하는 단순한 줄 프롬프트라서 배울 TUI가 없고, SSH, `tmux`, CI 로그에서도 작동해요. 에이전트를 처음 실행하면 도구를 설치하고 자격 증명을 물어볼 수 있어요.

> `developer`는 로컬 설정이 아니라 기본 tap [`muvon/tap`](https://github.com/muvon/octomind-tap)에서 와요. 인자 없는 `octomind run`은 설정의 `default`인 `assistant`(범용 어시스턴트)를 시작해요. 설정에 tap 에이전트와 같은 이름의 역할이 있으면 그 역할이 우선해요.

## 벤치마크

오픈 소스 프로젝트에 병합된 pull request로 만든 벤치마크 [octobench](https://github.com/Muvon/octobench)에서 측정했어요. 각 에이전트는 수정 전 저장소에서 작업하고, 병합된 수정의 숨겨 둔 테스트가 통과 여부를 정해요. 공개된 결과이며 이 체크아웃을 측정한 것은 아니에요.

### 같은 모델에서 비교한 Octomind, Codex CLI, Freehand, Pi

octobench의 GOLD 스위트는 단발 작업 13개와, 모델의 컨텍스트 창을 넘어서는 15턴 시퀀스 두 개예요. 모델마다 Octomind와 다른 클라이언트 하나가 같은 reasoning effort와 컨텍스트 창으로 스위트를 다섯 번 실행했어요. 기간은 2026년 11월 8일부터 12월 23일까지예요. 그다음 Pi와 Codex CLI가 두 번째 쌍으로 gpt-6.3-astra에서 똑같이 다섯 번 실행했어요. 기간은 12월 23일부터 27일까지예요. 해결이란 통과한 단발 작업 또는 통과한 시퀀스 턴이에요.

| 모델 | 클라이언트 | 해결한 단발 실행 | 통과한 시퀀스 턴 | 해결당 토큰 | 해결당 비용 |
|---|---|---|---|---|---|
| gpt-6.1-sol | Codex CLI | 38/65 | 140/140 | 3.4M | $0.59 |
| | Octomind | 38/65 | 140/140 | 2.2M | $0.45 |
| gpt-6.2-astra | Codex CLI | 56/65 | 136/140 | 3.0M | $1.85 |
| | Octomind | 53/65 | 134/140 | 1.5M | $1.15 |
| gpt-6.3-astra | Freehand | 54/65 | 140/140 | 1.7M | $1.45 |
| | Octomind | 54/65 | 137/140 | 1.7M | $1.37 |
| gpt-6.3-astra, 두 번째 쌍 | Pi | 56/65 | 140/140 | 3.1M | $1.88 |
| | Codex CLI | 53/65 | 140/140 | 2.9M | $1.81 |

- **Codex CLI와 해결 수는 같고 토큰은 적어요.** gpt-6.1-sol에서 두 클라이언트 모두 단발 실행 65개 중 38개를 해결했고 채점한 시퀀스 턴 140개를 모두 통과했어요. 한 라운드에 Octomind는 76.6M, Codex CLI는 122.4M 토큰을 썼어요.
- **gpt-6.2-astra의 해결 수 차이는 뚜렷한 차이가 아니에요.** 단발 실행을 Codex CLI는 56개, Octomind는 53개 해결했어요. octobench의 대응 검정에서 p=0.45예요. 한 라운드에 Octomind는 54.5M, Codex CLI는 114.8M 토큰을 썼어요.
- **gpt-6.3-astra에서는 Freehand와 비슷해요.** 둘 다 단발 실행 65개 중 54개를 해결했어요. 한 라운드 비용은 Octomind $52.47, Freehand $56.05였어요. 총 토큰은 비슷했지만 Freehand는 입력 전액을 내는 토큰이 더 많았고 출력도 더 많이 썼어요([비용이 다른 이유](https://octomind.run/blog/octomind-vs-freehand)). Octomind는 시퀀스 턴 세 개를 놓쳤고 Freehand는 하나도 놓치지 않았어요. 세 번 모두 원래 프롬프트에 없던 확인에서 실패했어요([프로토콜 수정](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/PROTOCOL.md#amendments)).
- **가장 긴 시퀀스에서는 Octomind가, 그 밖의 대부분 항목에서는 Freehand가 토큰을 적게 썼어요.** DuckDB 시퀀스의 중앙값은 Octomind 16.3M, Freehand 29.9M이었어요. ESLint 시퀀스(2.4M 대 5.6M)와 단발 작업 13개 중 12개에서는 Freehand가 적었어요. 둘 다 해결한 작업을 항목별로 보면 Freehand가 비용도 쌌고(상대 비용 지수 0.82 대 1.09), 라운드당 에이전트 시간도 적었어요(2.8시간 대 3.6시간).
- **Pi와 Codex CLI는 gpt-6.3-astra를 별도 쌍으로 실행했어요.** 단발 실행 65개 중 [Pi](https://www.npmjs.com/package/@earendil-works/pi-coding-agent)는 56개, Codex CLI는 53개를 해결했고, 뚜렷한 차이는 아니에요. 채점한 시퀀스 턴 140개는 둘 다 모두 통과했어요. 한 라운드에 Pi는 120.9M, Codex CLI는 110.8M 토큰을 썼는데 거의 전부 캐시 읽기였고, 에이전트 시간은 4.3시간과 3.1시간이었어요. 첫 번째 쌍의 한 라운드는 Octomind 63.2M, Freehand 64.8M 토큰이었어요. 두 쌍은 실행한 날짜가 다르고 ESLint 프롬프트 하나의 문구도 달라서([프로토콜 수정](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/PROTOCOL.md#amendments)), 서로 다른 쌍의 수치는 규모를 보여 줄 뿐 조건을 맞춘 비교가 아니에요.
- **모든 라운드를 공개했어요.** 점수표: [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gpt-61-sol) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gpt-62-astra) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/BENCHMARK.md#gpt-63-astra). 라운드별 기록: Codex CLI [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/codex-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/codex-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/docs/gold/results/codex-gpt-6.3-astra.md), Freehand [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/freehand-gpt-6.3-astra.md), Pi [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/docs/gold/results/pi-gpt-6.3-astra.md), Octomind [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.3-astra.md). 스위트를 고른 방법: [GOLD.md](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/GOLD.md).

### 작업 25개에서의 에이전트 네 종

2026년 7월 30일 실행이에요. Python, PHP, Rust, C++, JavaScript의 **병합된 pull request에서 모은 작업 25개**를 에이전트 네 종이 수행했어요. Claude Code, Codex, opencode는 튜닝 없이 실행했어요. Octomind는 glm-5.2에 맞춰 조정한 설정을 썼고, 에이전트가 너무 일찍 멈추면 다시 돌려보내는 확인 단계를 추가한 빌드로 실행했어요.

| | 해결 | judge Σ / 2500 | 비용 | 실제 경과 시간 |
|---|---|---|---|---|
| **octomind + glm-5.2** | **24/25** | **2264** | $63.43 | 3.6h |
| claude code + claude-opus-5 | 23/25 | 2262 | $81.79 | 6.7h |
| codex + gpt-5.6-sol | 21/25 | 2127 | $14.86 | 1.0h |
| opencode + glm-5.2 | 19/25 | 2093 | $129.54 | 3.3h |

- **하네스가 중요해요.** opencode는 같은 모델과 엔드포인트를 썼지만 octomind가 24 대 19로 더 많이 해결했고 비용은 약 절반이었어요. 개별 기능이 아니라, 조정한 octomind 설정까지 포함한 하네스 전체를 비교한 것이에요.
- **glm-5.2는 프롬프트 캐시가 없었어요.** 입력 요금을 전부 냈고, Opus는 컨텍스트 재읽기의 약 97%를 캐시 요금으로 냈어요. 그래도 octomind가 해결 수, 비용, 경과 시간에서 claude code를 앞섰어요. codex는 더 싸고 빨랐지만 해결한 작업이 더 적었어요.
- **재현할 수 있어요.** 사례별 표, 산출물, 재현 안내: [BENCHMARK.md](https://github.com/Muvon/octobench/blob/8aa39684ff6103782aacb1bd79ea98e96e50d6cf/BENCHMARK.md). 배경: [블로그 글](https://octomind.run/blog/coding-agent-benchmark-real-prs).

## 가드레일: 코드로 쓰는 정책

저장소에 `.agents/guardrails.toml`을 넣으면 Octomind가 거기서 시작하는 모든 세션에 규칙을 적용해요. 컴파일할 코드도, 설치할 플러그인도 없어요.

```toml
# 호출 전 거부 — 특정 종류의 호출을 실행 전에 차단
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"
message = "rm -rf blocked."

# 조건부 규칙 — 이 세션에서 에이전트가 git status를 실행한 뒤에만 작동
[[guard]]
match   = "shell(command=git push)"
when    = ["+shell(command=git status)"]
message = "Review changes before pushing."
```

| 계층 | 실행 시점 | 하는 일 |
|---|---|---|
| **가드** | 도구 호출 전 | capability(`shell` 같은 도구 종류), 인자(정규식), 세션에서 이미 실행한 것으로 호출을 차단해요. 에이전트는 결과 대신 여러분의 메시지를 받아요. |
| **훅** | 도구 결과 후 | 스크립트를 실행해요. 0이 아닌 코드로 종료하면 에이전트가 표준 출력을 메시지로 받아 같은 턴에서 린트나 포맷 오류를 고칠 수 있어요. |
| **검증기** | 턴 후 | 에이전트가 끝나면 스크립트를 실행해요. 0이 아닌 코드로 종료하면 에이전트가 표준 출력을 받고 새 턴을 시작하므로, 사람이 직접 변경을 승인할 필요가 없어요. |

Claude Code 훅을 안다면, 가드는 TOML로 선언하는 `PreToolUse` 거부, 훅은 `PostToolUse`, 검증기는 `Stop`이에요. 흔한 경우에는 스크립트가 필요 없어요.

훅과 검증기 스크립트 예시: [가드레일 안내](doc/usage/18-guardrails.ko.md).

## 하나의 하네스, 다섯 가지 인터페이스

다섯 가지 모두에서 역할, 도구, 가드레일이 똑같이 동작해요.

| 인터페이스 | 용도 | 문서 |
|---|---|---|
| 대화형 CLI | 모든 분야의 일상 작업 | [세션](doc/usage/05-sessions.ko.md) |
| 비대화형(`--format plain` / `jsonl`) | CI, 스크립트, 예약 작업 | [CLI 레퍼런스](doc/reference/01-cli-reference.ko.md) |
| 데몬 + `send` | 백그라운드 에이전트, 지속 모니터링 | [데몬과 훅](doc/integration/03-daemon-and-hooks.ko.md) |
| WebSocket(`octomind server`) | IDE 플러그인, 대시보드, 연동 | [WebSocket 서버](doc/integration/01-websocket-server.ko.md) |
| ACP(`octomind acp`) | Zed, JetBrains, VS Code, Neovim 등 ACP 에디터 안의 에이전트 | [ACP 프로토콜](doc/integration/02-acp-protocol.ko.md) |

기계가 읽을 결과가 필요한가요? `--schema schema.json`을 넘기면 최종 응답을 JSON Schema로 제한해요(구조화 출력을 지원하는 모델이 필요해요). [구조화 출력](doc/usage/11-structured-output.ko.md)을 참고하세요.

## 기능

| 기능 | 얻는 것 | 더 알아보기 |
|---|---|---|
| **에이전트와 tap** | 모델, 프롬프트, MCP 서버, 권한이 묶인 에이전트. 도구 의존성은 처음 쓸 때 설치해요 | [tap 시스템](doc/integration/04-tap-system.ko.md) |
| **역할** | 역할별 모델, 시스템 프롬프트, 도구 | [역할](doc/usage/06-roles.ko.md) |
| **워크플로** | 여러 단계의 파이프라인. 단계마다 모델과 도구 모음이 따로 있어요 | [워크플로](doc/usage/09-workflows.ko.md) |
| **MCP 클라이언트** | stdio와 Streamable HTTP 서버, OAuth 지원. 세션 중에 서버를 켜고 끌 수 있어요 | [MCP 도구](doc/usage/07-mcp-tools.ko.md) |
| **Agent Skills** | 표준 `SKILL.md` 스킬. 세션의 tap 네임스페이스, 프로젝트 `.agents/skills/`, `~/.agents/skills/` 순서로 읽어요. 필요할 때 활성화되므로 컨텍스트가 작게 유지돼요 | [스킬](doc/usage/15-skills.ko.md) |
| **로컬 프로젝트 도구** | `.agents/tools/`의 실행 가능한 스크립트는 자동으로 도구로 등록돼요 | [로컬 도구](doc/usage/17-local-tools.ko.md) |
| **플러그인과 `AGENTS.md`** | tap, `.agents/plugins/`, `~/.config/agents/plugins/`의 Agent Plugins(`plugin.json` + 스킬 + `mcp.json`). 프로젝트 `AGENTS.md`는 세션 시작 때 로드돼요 | [설정](doc/usage/03-configuration.ko.md) |
| **Besydr** | 작업을 계획하고, 완료를 확인하고, 긴 도구 출력을 줄이고, 프로젝트와 역할별로 교훈을 보관해요. 지금까지는 Octomind와 함께 무료인 별도의 비공개 소스 프로그램이며 Octomind가 플러그인으로 실행해요. `enabled = false`로 끌 수 있어요 | [besydr.com](https://besydr.com), [Octomind가 Besydr를 실행하는 방식](doc/usage/14-supervisor.ko.md), [학습](doc/usage/13-learning.ko.md) |
| **샌드박스** | `--sandbox`는 `~/.local/share`나 임시 폴더 같은 몇몇 경로를 제외하고 작업 디렉터리 밖의 쓰기를 차단해요. Landlock(Linux)이나 Seatbelt(macOS)를 사용하며, 모든 셸, MCP 서버, 하위 에이전트가 물려받아요 | [설정 레퍼런스](doc/reference/03-config-reference.ko.md) |
| **토큰 효율** | 프롬프트 캐시 요금을 반영한 비용 계산과, 드는 비용보다 많이 절약할 것으로 보일 때 실행하는 압축 | [토큰 효율](doc/usage/16-token-efficiency.ko.md) |

### 에이전트

```bash
octomind run developer            # 개발 작업
octomind run doctor               # 건강 질문
octomind run lawyer               # 법률 질문. 관할별 절차는 스킬
OCTOMIND_SKILLS=doctor-blood-tests octomind run doctor   # 전문 스킬 하나를 미리 로드
octomind run developer --readonly # 읽기 전용 도구만 실행 가능
```

에이전트를 실행하면 tap 레지스트리에서 매니페스트를 가져오고, 필요한 바이너리를 설치하고, 자격 증명을 해결하고, 알맞은 MCP 서버를 시작한 뒤 세션을 열어요.

직접 만들어 등록하세요.

```bash
octomind tap init yourteam/my-tap   # 뼈대 생성, 검증, git init, 로컬 등록
octomind tap yourteam/my-tap        # GitHub에 게시한 뒤 다른 컴퓨터에서
```

`octomind-` 접두사는 자동으로 붙어요. `yourteam/my-tap`은 저장소
`yourteam/octomind-my-tap`에 대응해요.

## 설치

| 방법 | 명령 |
|---|---|
| **설치 스크립트**(권장) | `curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh \| bash` |
| **설치 스크립트**(Windows PowerShell) | `irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 \| iex` |
| **Homebrew**(macOS) | `brew install muvon/tap/octomind` |
| **Scoop**(Windows) | `scoop bucket add muvon https://github.com/Muvon/scoop-bucket` 다음에 `scoop install muvon/octomind` |
| **Cargo**(Rust 1.95+) | `cargo install octomind` |
| **Docker** | `docker run --rm ghcr.io/muvon/octomind --help` |
| **소스에서** | `git clone https://github.com/muvon/octomind.git && cd octomind && cargo build --release` |

설치 스크립트는 OS와 아키텍처(x86_64/aarch64 Linux, Apple Silicon macOS)를 감지해 `~/.local/bin/`에 설치해요. 바꾸려면 `--install-dir <DIR>`을 넘기거나 `OCTOMIND_INSTALL_DIR`을 설정하세요. Windows(x86_64/aarch64)에서는 `install.ps1`이 `%LOCALAPPDATA%\octomind\bin`에 설치하고 사용자 `PATH`에 추가해요. `OCTOMIND_INSTALL_DIR`과 `OCTOMIND_VERSION`도 따라요. `install.sh`는 Git Bash나 MSYS2에서도 여전히 작동해요.

**명령을 찾을 수 없나요?** 설치 디렉터리를 `PATH`에 추가하세요.

```bash
export PATH="$HOME/.local/bin:$PATH"
```

소스에서 빌드하려면 `protoc`이 필요해요. OS별 준비 사항은 [소스에서 빌드하기](doc/dev/01-building-from-source.ko.md)를 참고하세요.

확인하세요.

```bash
octomind --version
octomind config      # 기본 설정 생성
octomind run         # 첫 세션 시작
```

셸 자동 완성: `octomind completion <bash|zsh|fish|elvish|powershell>`.

### 모델 연결

`octomind configure`를 언제든 실행해 허브와 직접 제공업체를 전환할 수 있어요. 모델 이름 두 개(메인, 압축)만 바꾸고 나머지 설정과 주석은 그대로 둬요.

**Octomind 허브** — `octomind configure`에서 허브를 고르거나 `octomind login`을 실행하세요(`gh auth login`처럼 브라우저에서 코드를 확인해요). 어느 쪽이든 허브 키가 컴퓨터에 저장돼요. 기본 설정은 이미 `octohub:auto`를 써요. [더 알아보기](https://octomind.run/hub).

**직접 발급한 키 사용** — `octomind configure`에서 제공업체를 고르세요. 직접 설정하려면 제공업체의 환경 변수(`OPENROUTER_API_KEY`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `DEEPSEEK_API_KEY` 등)를 설정하고 모델 테이블에서 지정하세요. 압축 프로필의 기본값도 `octohub:auto`이므로 둘 다 바꿔야 해요.

```toml
[model]
name = "anthropic:claude-sonnet-5-5"

[compression.model]
name = "anthropic:claude-haiku-5-5"
```

제공업체 상세 정보와 역할별 재정의: [제공업체와 모델](doc/usage/04-providers.ko.md).

## 설정

설정 파일은 macOS와 Linux에서는 `~/.local/share/octomind/config/config.toml`에, Windows에서는 `%LOCALAPPDATA%/octomind/config/` 아래에 있어요. 데이터 루트를 바꾸려면 `OCTOMIND_DATA_DIR`을 설정하세요.

```bash
octomind config --show       # 현재 설정 보기
octomind config --validate   # 설정 검증
```

`-c`로 한 번의 실행에만 값을 재정의할 수 있어요.

```bash
octomind run -c max_identical_rounds=0
```

Unix에서는 실행 중인 프로세스가 Octomind 0.80.2 이상인지 확인하세요. 이전 버전은 SIGHUP에 종료될 수 있어요.
그런 다음 실행 중인 `octomind run`, `octomind acp`, `octomind server`에 `kill -HUP <pid>`를 보내면
[다시 시작하지 않고 설정을 다시 불러와요](doc/usage/03-configuration.ko.md#실행-중인-프로세스-다시-로드unix).

전체 레퍼런스: [설정 레퍼런스](doc/reference/03-config-reference.ko.md) · [환경 변수](doc/reference/04-environment-variables.ko.md).

### 세션 명령

| 명령 | 설명 |
|---|---|
| `/help` | 모든 명령 보기 |
| `/info` | 토큰 사용량과 비용 |
| `/model anthropic:claude-sonnet-5-5` | 세션 중에 모델 전환 |
| `/role developer` | 설정한 역할이나 tap 에이전트로 전환 |
| `/new Review auth` | 새 세션 시작(제목은 선택) |
| `/done` | 컨텍스트 압축 강제 실행(Besydr 플러그인이 있으면 교훈 추출도 시작) |
| `/exit` | 세션 종료 |

전체 목록: [세션 명령](doc/reference/02-session-commands.ko.md).

### 텔레메트리

Octomind는 익명 사용 정보를 보고해요. 사용한 명령, 도구, 모델과 실행 시간, 토큰 수, 오류 종류, panic이 발생한 Octomind의 소스 파일과 줄이에요. 코드, 프롬프트, 파일 경로, 도구 인자, 환경 변수 값은 절대 보내지 않아요. 터미널에서 첫 실행 때 텔레메트리가 켜져 있다고 한 번 알려 주며, `OCTOMIND_TELEMETRY=log`는 보내지 않고 내용을 출력해요. 끄는 방법은 세 가지예요.

```bash
export DO_NOT_TRACK=1          # 여러 도구가 따르는 표준, 가장 먼저 적용
export OCTOMIND_TELEMETRY=0    # 이 셸의 이후 명령에 적용
# 또는 config.toml에 `telemetry = false` 설정
```

정확한 항목 목록: [텔레메트리](doc/reference/04-environment-variables.ko.md#텔레메트리).

## 문서

| 시작하기 | 더 깊이 | 연동 | 레퍼런스 |
|---|---|---|---|
| [설치](doc/usage/01-installation.ko.md) | [역할](doc/usage/06-roles.ko.md) | [WebSocket 서버](doc/integration/01-websocket-server.ko.md) | [CLI](doc/reference/01-cli-reference.ko.md) |
| [빠른 시작](doc/usage/02-quickstart.ko.md) | [워크플로](doc/usage/09-workflows.ko.md) | [ACP 프로토콜](doc/integration/02-acp-protocol.ko.md) | [설정](doc/reference/03-config-reference.ko.md) |
| [설정](doc/usage/03-configuration.ko.md) | [압축](doc/usage/08-compression.ko.md) | [데몬과 훅](doc/integration/03-daemon-and-hooks.ko.md) | [세션 명령](doc/reference/02-session-commands.ko.md) |
| [제공업체와 모델](doc/usage/04-providers.ko.md) | [가드레일](doc/usage/18-guardrails.ko.md) | [에디터 연동](doc/usage/12-editor-integration.ko.md) | [환경 변수](doc/reference/04-environment-variables.ko.md) |

전체 색인: [doc/README.md](doc/README.ko.md) · 온라인: [octomind.run/docs](https://octomind.run/docs/).

## 기여하기

가장 도움이 되는 것은 **에이전트와 스킬**이에요. 심장 전문의는 `doctor-medication-info` 스킬을, 세무 변호사는 `lawyer-us-law`를, 보안 연구자는 `security-code-review`를 게시할 수 있어요. `SKILL.md` 파일 하나면, 같은 문제를 가진 누구나 그 분야를 아는 에이전트를 얻어요.

- [tap 에이전트 작성 방법](https://github.com/muvon/octomind-tap)
- [열린 이슈](https://github.com/muvon/octomind/issues)

코드 기여도 환영해요. 훅을 설정하고 push하기 전에 게이트를 실행하세요.

```bash
pip install pre-commit && pre-commit install
make dev    # fmt 검사, check, 4가지 feature 조합의 Clippy, 디버그 테스트
```

커밋은 [Conventional Commits](https://www.conventionalcommits.org)를 따라요. 전체 안내, 아키텍처 개요, 코드 규칙: [CONTRIBUTING.md](CONTRIBUTING.md) · 내부 구조: [아키텍처](doc/dev/02-architecture.ko.md).

커뮤니티 참여는 [행동 강령](CODE_OF_CONDUCT.md)을 따라요. 취약점은 [보안 정책](SECURITY.md)에 따라 비공개로 신고하세요.

## 라이선스

Apache License 2.0 — [LICENSE](LICENSE)를 참고하세요.

---

<div align="center">
  <strong>Octomind</strong> by <a href="https://muvon.io">Muvon</a> · <a href="https://octomind.run">웹사이트</a> · <a href="https://octomind.run/docs/">문서</a>
</div>
