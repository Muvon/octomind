# Octomind 문서: 오픈 소스 AI 코딩 에이전트 CLI

Octomind는 터미널용 오픈 소스 AI 코딩 에이전트이자 에이전트 런타임입니다. Rust 바이너리 하나이며, 원하는 모델과 함께
동작하고 도구는 MCP 서버에서 가져옵니다. 이 가이드는 설치, 설정, 실행 방법과 Rust 코드를 다루는 방법을 설명합니다.
터미널 세션으로 시작한 다음 자동화, 연동, 개발로 넘어가십시오.

## 시작하기

바이너리를 설치하고 Octomind 계정에 로그인하십시오. 기본 설정은 Octomind 허브의 모델을 사용합니다.

```bash
curl -fsSL https://octomind.run/install.sh | bash
octomind login
octomind
```

`octomind login`은 브라우저와 CLI에서 코드를 확인하도록 요청한 뒤, 허브 키는 Octomind 자체의 `config/.env`에,
계정 자격 증명은 `config/auth.json`에 저장합니다. 모델 선택은 바꾸지 않습니다. 새 설정은 기본 에이전트로
`assistant`를, 모델 이름으로 `octohub:auto`를 사용합니다. 전체 설정은
[설치](usage/01-installation.ko.md)와 [빠른 시작](usage/02-quickstart.ko.md)을 참고하십시오.

## 설정

역할이나 도구를 추가하기 전에 설정을 살펴보고 오류가 있는지 확인하십시오.

```bash
octomind config --show
octomind config --validate
```

기본 설정은 Linux/macOS에서 `~/.local/share/octomind/config/`, Windows에서 `%LOCALAPPDATA%/octomind/config/` 아래에
있습니다. Octomind의 모든 데이터를 다른 폴더에 두려면 `OCTOMIND_DATA_DIR`을 설정하십시오.

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind config --show
```

파일 병합과 재정의는 [설정](usage/03-configuration.ko.md)을, 직접 제공업체 자격 증명을 넣으려면 [AI
제공업체](usage/04-providers.ko.md#자신의-키-사용)를 참고하십시오.

## 운영

이름 있는 대화형 세션을 만들거나 이어서 실행합니다.

```bash
octomind run --name project-review
# After exiting, continue the same session:
octomind run --resume project-review
```

세션 안에서 명령 목록을 보고 어떤 도구가 활성인지 확인합니다.

```text
/help
/mcp
/exit
```

자동화에서는 프롬프트를 stdin으로 넘기고 `plain`이나 `jsonl` 출력을 선택합니다.

```bash
printf '%s\n' 'Summarize the responsibilities of an MCP server in three sentences.' | octomind run --format plain
```

`octomind run`의 인수는 시작할 에이전트이므로 메시지는 stdin으로 전달합니다. 계속 실행되는 워커는 [데몬과
훅](integration/03-daemon-and-hooks.ko.md)을, 여러 단계의 실행은 [워크플로](usage/09-workflows.ko.md)를 참고하십시오.

## 사용 가이드

| 문서 | 설명 |
|----------|-------------|
| [설치](usage/01-installation.ko.md) | 권장 설정, 다른 설치 방법, 셸 자동 완성 |
| [빠른 시작](usage/02-quickstart.ko.md) | 첫 세션, 자주 쓰는 명령, 비대화형 사용 |
| [설정](usage/03-configuration.ko.md) | 설정 위치, 병합, 모델, 역할, MCP 서버 |
| [제공업체](usage/04-providers.ko.md) | Octomind 허브, 제공업체 자격 증명, 모델 선택, 로컬 CLI 백엔드 |
| [세션](usage/05-sessions.ko.md) | 대화형 세션, 지속성, 멀티모달 입력 |
| [역할](usage/06-roles.ko.md) | 역할, 프롬프트, 권한, 도구 접근 |
| [MCP 도구](usage/07-mcp-tools.ko.md) | 내장 도구와 런타임 도구 관리 |
| [압축](usage/08-compression.ko.md) | 자동 컨텍스트 압축 |
| [워크플로](usage/09-workflows.ko.md) | 여러 단계의 AI 처리 워크플로 |
| [명령과 에이전트](usage/10-commands-and-layers.ko.md) | 커스텀 명령, 에이전트, 프롬프트 |
| [구조화 출력](usage/11-structured-output.ko.md) | 자동화를 위한 JSON Schema 출력 |
| [편집기 연동](usage/12-editor-integration.ko.md) | Neovim, Zed, JetBrains 설정 |
| [학습](usage/13-learning.ko.md) | Besydr 플러그인이 제공하는 과거 세션의 교훈 |
| [Besydr 플러그인](usage/14-supervisor.ko.md) | Besydr 플러그인이 제공하는 완료 확인, 계획, 짧게 줄인 도구 결과 |
| [스킬](usage/15-skills.ko.md) | 자동 활성화 스킬과 검증기 |
| [토큰 효율](usage/16-token-efficiency.ko.md) | Octomind가 컨텍스트를 작게 유지하는 방식과 조정할 수 있는 항목 |
| [로컬 도구](usage/17-local-tools.ko.md) | 프로젝트 로컬 스크립트를 MCP 도구로 노출 |
| [가드레일](usage/18-guardrails.ko.md) | 도구 호출을 막는 프로젝트 규칙과 결과를 검사하는 스크립트 |

## 연동 가이드

| 문서 | 설명 |
|----------|-------------|
| [WebSocket 서버](integration/01-websocket-server.ko.md) | WebSocket을 통한 원격 세션 |
| [ACP 프로토콜](integration/02-acp-protocol.ko.md) | Agent Client Protocol 연동 |
| [데몬과 훅](integration/03-daemon-and-hooks.ko.md) | 장시간 세션과 웹훅 리스너 |
| [Tap 시스템](integration/04-tap-system.ko.md) | 에이전트, 스킬, 기능, 워크플로 레지스트리 |
| [플러그인](integration/05-plugins.ko.md) | 플러그인 작성 레퍼런스: 이벤트, 효과, 설정 |
| [외부 엔진](integration/06-outside-engines.ko.md) | Claude Code, Codex, Antigravity, OpenCode, Pi를 하나의 클라이언트로 |
| [Octomind로 로그인](integration/07-login-with-octomind.ko.md) | 사용자가 Octomind 계정으로 사이트에 로그인하게 하기 |

## 사용 사례

| 문서 | 설명 |
|----------|-------------|
| [CI/CD 코드 리뷰](use-cases/01-ci-cd-code-review.ko.md) | 구조화 출력을 사용한 자동 리뷰 |
| [이벤트 기반 에이전트](use-cases/02-event-driven-agent.ko.md) | 웹훅으로 구동하는 데몬 세션 |
| [커스텀 워크플로](use-cases/03-custom-development-workflow.ko.md) | 여러 단계의 개발 워크플로 |
| [웹 대시보드](use-cases/04-web-dashboard-integration.ko.md) | WebSocket으로 세션 내장 |
| [멀티 에이전트 위임](use-cases/05-multi-agent-delegation.ko.md) | 전문 에이전트에 작업 위임 |
| [동적 MCP 서버](use-cases/06-dynamic-mcp-servers.ko.md) | 런타임 도구 서버 설정 |
| [예약 작업](use-cases/07-scheduled-tasks.ko.md) | 시간 지정 메시지와 반복 작업 |
| [장시간 개발](use-cases/08-long-running-development.ko.md) | 이름 있는 세션과 재개 워크플로 |
| [커스텀 훅](use-cases/09-custom-hooks.ko.md) | 스크립트 기반 웹훅 연동 |
| [안전한 에이전트: 샌드박스와 가드레일](use-cases/10-safe-agent-sandbox-and-guardrails.ko.md) | 파괴적 명령을 차단하고 에이전트의 작업 검증 |
| [예측 가능한 AI 지출](use-cases/11-keep-ai-spend-predictable.ko.md) | 지출 점검 지점, 역할별 모델, 사용량 보고 |
| [“완료”를 진짜 완료로](use-cases/12-make-done-mean-done.ko.md) | 완료 확인, 계획 점검, 테스트 검증기 |
| [스킬로 프로젝트 규칙 전달](use-cases/13-teach-project-conventions-with-skills.ko.md) | 자동 활성화 스킬과 규칙 검증기 |
| [과거 세션에서 배우기](use-cases/14-learn-from-past-sessions.ko.md) | 수정 사항을 다음 세션에 반영 |
| [프로젝트 스크립트를 도구로](use-cases/15-expose-project-scripts-as-tools.ko.md) | 로컬 도구로 에이전트가 점검을 실행하게 하기 |
| [에이전트 만들고 공유하기](use-cases/16-build-and-share-an-agent.ko.md) | tap 에이전트 생성, 게시, 설치 |
| [코드베이스 이해하기](use-cases/17-understand-an-unfamiliar-codebase.ko.md) | 낯선 저장소의 소스 기반 온보딩 |
| [비공개 코드, 로컬 모델](use-cases/18-private-code-with-local-models.ko.md) | 비공개 역할은 Ollama로, 나머지는 클라우드로 |
| [팬아웃으로 2차 의견](use-cases/19-compare-models-with-parallel-fanout.ko.md) | 병렬 분기와 판정 단계 |
| [동적 팬아웃 조사](use-cases/20-research-a-topic-with-dynamic-fanout.ko.md) | 플래너가 주도하는 병렬 조사 |
| [구현–리뷰–수정 루프](use-cases/21-implement-review-fix-loop.ko.md) | 리뷰를 통과할 때까지의 제한된 그래프 워크플로 |
| [Git 이력으로 릴리스 노트](use-cases/22-release-notes-from-git-history.ko.md) | 평문 초안과 스키마 검증 릴리스 데이터 |

## 개발 가이드

| 문서 | 설명 |
|----------|-------------|
| [소스에서 빌드](dev/01-building-from-source.ko.md) | Rust 설정과 개발 빌드 |
| [아키텍처](dev/02-architecture.ko.md) | 소스 모듈과 내부 흐름 |
| [MCP 서버 개발](dev/03-mcp-server-development.ko.md) | Octomind용 MCP 서버 만들기 |
| [학습 벤치마크](dev/05-learning-benchmark.ko.md) | 학습을 Besydr가 맡게 된 지금, 학습 벤치마크는 어떻게 되었는지 |
| [엔진 추가](dev/06-adding-an-engine.ko.md) | 세션을 실행할 수 있는 다른 코딩 프로그램 연결 |

## 자주 묻는 질문

기본 설치 후 셸이 바이너리를 찾지 못하면 설치 디렉터리를 현재 셸의 경로에 추가하십시오.

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

로그인할 때 로컬 브라우저를 열 수 없으면, 대신 URL을 출력하도록 실행하십시오.

```bash
octomind login --no-browser
```

파이프로 넘긴 명령이 멈춰 있으면 생산자가 stdin을 닫는지 확인하십시오. Octomind는 시작하기 전에 프롬프트 전체를 읽습니다.
설정과 자격 증명 오류는 위의 `octomind config --validate`와 아래 가이드에서 시작하십시오.

## 문제 해결과 레퍼런스

| 문서 | 설명 |
|----------|-------------|
| [일반 문제](troubleshooting/01-common-issues.ko.md) | 설치, 설정, 제공업체, 세션 문제 |
| [마이그레이션 가이드](troubleshooting/02-migration-guide.ko.md) | 레거시 설정 업그레이드 |
| [CLI 레퍼런스](reference/01-cli-reference.ko.md) | CLI 하위 명령과 플래그 |
| [세션 명령](reference/02-session-commands.ko.md) | 대화형 슬래시 명령 |
| [설정 레퍼런스](reference/03-config-reference.ko.md) | 설정 필드와 기본값 |
| [환경 변수](reference/04-environment-variables.ko.md) | 자격 증명, 재정의, 런타임 변수 |

## 함께 보기

- [아키텍처](dev/02-architecture.ko.md)
- [CLI 레퍼런스](reference/01-cli-reference.ko.md)
- [일반 문제](troubleshooting/01-common-issues.ko.md)
- [GitHub 저장소](https://github.com/muvon/octomind)
- [이슈](https://github.com/muvon/octomind/issues)
- [토론](https://github.com/muvon/octomind/discussions)
- [제공업체 라이브러리](https://github.com/muvon/octolib)
- [OctoHub 게이트웨이](https://github.com/Muvon/octohub)
