# 빠른 시작: Octomind CLI 에이전트 시작하기

Octomind를 설치하고, 모델을 어디서 가져올지 고르고, 대화형 세션을 시작합니다. 그런 다음 일상에서 필요한 명령을
익힙니다.

## 명령 두 개로 시작

```bash
# Install
curl -fsSL https://octomind.run/install.sh | bash

# Start an interactive session in the current directory
octomind
```

첫 명령은 바이너리를 설치합니다. 두 번째는 `octomind run`과 같습니다. 설정이 없는 상태의 첫 대화형 실행에서는 모델을
어디서 가져올지 묻습니다.

| 선택 | 결과 |
|--------|--------------|
| Octomind 허브(권장) | `octomind login`의 브라우저 로그인을 실행하고 두 모델 모두 `octohub:auto`를 유지합니다. 요금은 미리 구매한 크레딧으로 지불합니다. |
| 목록의 제공업체 | 없는 키를 숨김 입력으로 묻고 사용자 `.env`에 저장한 뒤 모델을 고르게 합니다. |
| `local` | 이 컴퓨터의 모델 서버를 사용합니다(`LOCAL_API_URL`이 없으면 `localhost:11434`). 키를 묻지 않고 서버가 가진 모델을 나열합니다. |
| 지금은 건너뛰기 | 기본 설정(`octohub:auto`)을 그대로 씁니다. |

키가 이미 환경에 있는 제공업체는 먼저 나열합니다. 메인 모델을 고른 뒤 설정은 압축에도 쓸지 묻습니다. 더 저렴한 모델을
고르려면 `n`으로 답하십시오. 첫 화면에서 Esc는 건너뛰기와 같이 작동합니다.

에이전트의 작업을 확인하는 프로그램인 Besydr는 자체 모델 두 개를 쓰며 기본값은 `octohub:auto`이고 허브가 필요합니다.
Octomind는 첫 세션이 시작될 때 Besydr를 내려받습니다. 직접 제공업체를 골랐다면 그 뒤에 `octomind configure`를 다시
실행하십시오. 그러면 `Set up Besydr's models now? [y/N]`를 묻고, `y`를 입력하면 Besydr 설정이 열립니다.

그런 다음 시작 과정이 tap(에이전트 정의 저장소)에서 기본 에이전트 `assistant`를 로드합니다. 나중에 제공업체나 모델을
바꾸려면 `octomind configure`를 실행하십시오. 비대화형 실행(파이프 입력, `--format`, `--daemon`)은 묻지 않고 기본 설정을
만듭니다.

tap 에이전트를 처음 사용할 때는 정의와 의존성을 내려받으므로 네트워크 접근이 필요합니다. 프롬프트가 나타나면
Octomind에게 시작한 디렉터리의 프로젝트를 살펴보고, 설명하고, 바꾸고, 확인해 달라고 요청하십시오.

## 자신의 키 사용

허브는 선택 사항입니다. `octomind configure`를 실행해 제공업체를 고르고 키를 입력한 뒤 모델을 고르십시오. 키와 모델을
직접 설정하려면 [AI 제공업체](04-providers.ko.md#자신의-키-사용)를 참고하십시오.

## 첫 작업 시도

세션 프롬프트에 요청을 입력하십시오.

```text
Explain how this project is structured and identify the best starting point for a new contributor.
```

Octomind는 활성 역할에 켜진 도구를 사용할 수 있습니다. 파일 편집, 셸 명령, 위임을 요청하기 전에 현재 도구를 확인하십시오.
어떤 도구를 받는지는 내려받은 에이전트 정의가 정합니다.

```text
/mcp
```

## 필수 세션 명령

| 명령 | 용도 |
|---------|---------|
| `/help` | 세션 명령 목록 표시 |
| `/info` | 세션, 토큰, 비용 세부 정보 표시 |
| `/status [agents\|monitors\|jobs]` | 백그라운드 활동 표시 |
| `/model <provider:model>` | 세션 모델 변경 |
| `/image <path>` | 다음 메시지에 이미지 첨부 |
| `/done` | 대화를 지금 압축(Besydr 플러그인이 있으면 교훈 추출도 시작) |
| `/clear` | 터미널 지우기 |
| `/copy [scope]` | 마지막 응답 또는 `assistant`/`user`/`all` 복사 |
| `/reply [N]` | 이전 답변을 프롬프트에 인용해 항목별로 답함. 줄 시작의 `>`로 한 줄씩 선택 |
| `/exit` | 세션 종료. `Ctrl+D`도 대화형 입력을 종료 |

예를 들어 세션 사용량을 확인하고 압축한 뒤 종료합니다.

```text
/help
/info
/status
/done
/exit
```

모델 전환과 이미지 첨부 예는 [세션](05-sessions.ko.md)을 참고하십시오.

## 역할 또는 tap 에이전트 선택

`octomind run`의 선택적 위치 인수는 태그입니다.

- `developer` 같은 이름은 설정한 tap의 그 이름 tap 에이전트를 시작합니다. 같은 이름의 로컬 `[[roles]]` 항목이 있으면 로컬 역할이 우선합니다.
- 태그 `<namespace>:<variant>`는 비공개 tap의 변형을 시작합니다(예: `acme:reviewer`). Tap은 에이전트를 네임스페이스로 묶습니다. `developer`는 네임스페이스 `developer`의 기본 에이전트이고 `acme:default`는 기본 에이전트 `acme`입니다. 존재하지 않는 변형은 네임스페이스의 변형을 나열하는 오류입니다. 에이전트를 특화할 때는 보통 변형이 아니라 스킬을 추가합니다. [스킬 또는 변형](../integration/04-tap-system.ko.md#스킬-또는-변형)을 참고하십시오.

```bash
# Configured default tag
octomind

# Registry agent
octomind run developer
```

이름은 설정한 로컬 역할을, 없으면 tap 에이전트를 선택합니다. 완전한 로컬 역할 예는 [역할](06-roles.ko.md), Octomind가 이름을 찾는 방법은
[Tap 시스템](../integration/04-tap-system.ko.md)을 참고하십시오.

## 세션 이름 지정과 재개

```bash
# Create a named session, or resume it when it already exists
octomind run --name my-feature

# Resume a named session
octomind run --resume my-feature

# Open the interactive recent-session picker
octomind run --resume

# Resume the most recent session for this working directory
octomind run --resume-recent
```

## 비대화형 실행

`--format`을 주면 `octomind run`은 세션 프롬프트를 여는 대신 stdin에서 프롬프트를 읽습니다. 텍스트는 `plain`, 이벤트는
`jsonl`을 사용합니다. 위치 인수는 에이전트 태그이므로 프롬프트는 stdin으로 파이프하십시오.

```bash
echo "Explain the authentication module" | \
  octomind run developer --format plain

echo "List TODO items" | \
  octomind run developer --format jsonl
```

파이프 stdin은 `--format` 없이도 plain 출력의 비대화형 작동을 선택합니다. 빈 stdin은 오류입니다.

## 자주 묻는 질문

**시작에 왜 네트워크 접근이 필요한가요?** Octomind는 tap에서 에이전트 정의를 내려받고 의존성을 설치할 수 있습니다. 모델
요청도 제공업체에 접근해야 합니다. 헤드리스 머신에서 로그인이 실패하면:

```bash
octomind login --no-browser
```

**명령이 왜 입력이 없다고 하나요?** 비대화형 실행에는 비어 있지 않은 stdin 프롬프트가 필요합니다.

```bash
printf '%s\n' 'Summarize this project.' | octomind run --format plain
```

## 함께 보기

- [설정](03-configuration.ko.md) — 모델, 역할, 도구, 한도 사용자 지정
- [AI 제공업체](04-providers.ko.md) — Octomind 허브 선택 또는 제공업체 자격 증명 설정
- [세션](05-sessions.ko.md) — 대화형·영속 세션 관리
- [MCP 도구](07-mcp-tools.ko.md) — 에이전트가 쓸 수 있는 도구 확인
