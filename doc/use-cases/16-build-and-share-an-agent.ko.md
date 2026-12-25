# 팀에 재사용 릴리스 리뷰 에이전트 제공

릴리스 리뷰 에이전트를 tap(에이전트를 담은 폴더나 Git 저장소)으로 묶어, 팀의 모든 릴리스 리뷰가 같은 체크리스트를
실행하게 합니다. 팀 전체가 이를 설치하며, 체크리스트에는 롤아웃과 롤백 세부 사항이 들어 있습니다.

## 문제

한 팀원은 어떤 릴리스 세부가 중요한지 알지만 그 지식은 프롬프트와 리뷰 댓글에 있습니다. 다른 사람들은 릴리스 리뷰를 요청하고 롤아웃이나
롤백 세부가 빠진 서로 다른 체크리스트를 받습니다. 리뷰 방법을 모두가 설치할 수 있는 이름 있는 에이전트에 담되, 각 팀의 제품 이름은
공유 매니페스트 밖에 두십시오.

## 설정할 것

- `octomind tap init`을 통한 [Tap 스캐폴드와 등록](../integration/04-tap-system.ko.md).
- 이름으로 부르는 [에이전트 매니페스트](../integration/04-tap-system.ko.md).
- `{{ENV:TEAM_PRODUCT}}`를 쓰는 [매니페스트 환경 입력](../integration/04-tap-system.ko.md).
- 같은 에이전트를 쓰는 [대화형·파이프 세션](../usage/05-sessions.ko.md).
- GitHub나 로컬 디렉터리를 통한 [Tap 배포와 제거](../integration/04-tap-system.ko.md).

## 전제 조건

macOS나 Linux의 Bash를 쓰십시오. Octomind와 기존 로그인을 확인합니다.

```bash
octomind --version
octomind login
octomind config --validate
```

tap 초기화는 Git과 내장 `muvon/tap`에서 내려받는 스캐폴드를 씁니다. 스캐폴드 검증기는 Bash와 TOML 지원 Python을 요구할 수
있습니다. 시작 전에 확인하십시오.

```bash
git --version
bash --version
python3 -c 'import tomllib; print("TOML parser ready")'
```

그 확인에는 Python 3.11 이상을 쓰십시오. 초기 스캐폴드 다운로드에는 네트워크 접근이 필요합니다. GitHub로 공유하려면 브라우저에서
GitHub 계정에 로그인하고
[저장소 만들기 안내](https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-new-repository)를
따르십시오. 로컬 작성 단계에는 GitHub 토큰이 필요 없습니다.

## 단계

### 1. 계정 이름으로 tap 만들기

프로젝트를 두는 상위 디렉터리에서 실행합니다. 프롬프트에 GitHub 사용자 이름을 입력하십시오. `release-kit`는 tap의 짧은 저장소
이름이고, `release-reviewer`는 2·3단계에서 만드는 에이전트입니다. 기존 공개 tap이 아니라 직접 만드는 리소스입니다.

명령은 `./octomind-release-kit`를 만들고 렌더한 스캐폴드를 검증하고 Git 저장소를 초기화해 로컬에 등록합니다.
`agents/release-reviewer/default.toml`에 시작 에이전트를 생성합니다. 출력에서 그 디렉터리와 에이전트 이름을 찾으십시오.

```bash
printf 'Your GitHub username: '
read -r TAP_OWNER
export TAP_OWNER
octomind tap init "$TAP_OWNER/release-kit" --agent release-reviewer
```

### 2. 에이전트 위치 확인

시작 에이전트는 tap 안의 `agents/release-reviewer/default.toml`입니다. 디렉터리 `release-reviewer`가 에이전트의
네임스페이스(스킬과 변형이 함께 쓰는 이름)입니다. 파일 `default.toml`이 기본 에이전트이므로 실행하는 태그는
`release-reviewer`입니다. 릴리스 리뷰 스킬은 `agents/release-reviewer/skills/` 아래에 추가하십시오. 기능, 의존성 설치기,
워크플로, Agent Plugins는 각자 최상위 디렉터리를 가집니다. 이 에이전트는 릴리스 노트를 대화에서 주므로 매니페스트만
필요합니다.

바꾸기 전에 생성된 시작 파일을 확인합니다.

```bash
cat octomind-release-kit/agents/release-reviewer/default.toml
```

### 3. 릴리스 리뷰 방법 저장

`octomind-release-kit/agents/release-reviewer/default.toml`을 이 완전한 매니페스트로 바꿉니다. 처음 캐시 사본에 지시가
담기도록 에이전트를 처음 실행하기 전에 저장하십시오.

`Title`과 `Description` 주석 줄은 누군가 에이전트를 검색할 때 에이전트를 설명합니다. Octomind는 첫 역할의 `name`을
디렉터리에서 얻은 태그로 설정하므로, 직접 쓰는 이름을 경로와 일치시키십시오.

`TEAM_PRODUCT`는 비밀이 아닌 입력입니다. 치환이 값을 프롬프트에 바로 넣으므로 자격 증명에 쓰지 마십시오. 설치자가 모델을 고를
수 있게 모델 프로필은 생략합니다.

```toml
# Agent: release-reviewer
# Title: Release Readiness Reviewer
# Description: Review release notes for compatibility, rollout, verification, and rollback evidence.

[[roles]]
name = "release-reviewer"
system = """
You review release notes for {{ENV:TEAM_PRODUCT}}.
Use only information supplied in the conversation.
Do not fetch files, run commands, or deploy anything.
For each review, use these four headings:
Compatibility, Rollout, Verification, Rollback.
Under each heading, quote relevant evidence from the supplied note.
If evidence is missing, write Missing and ask one specific question.
Finish with Ready only when all four areas have explicit evidence;
otherwise finish with Needs details.
Treat a claim that something was tested as a claim, not independent proof.
"""
welcome = "Release review for {{ENV:TEAM_PRODUCT}}. Paste a release note."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 4. 제품 입력을 주고 에이전트 시작

첫 실행에는 예시 제품 값을 씁니다. 팀원마다 tap을 편집하지 않고 다른 값을 export할 수 있습니다. 같은 입력이 환영 메시지에 나타나
요청 전에 치환을 눈으로 확인합니다.

변수가 설정되어 있지 않으면 Octomind가 값을 물어보고 현재 디렉터리의 `.env`에 저장할 수 있습니다. 먼저 export하면 파이프 실행에서도
입력 프롬프트를 피합니다. TOML 구분 문자가 없는 단순 텍스트를 쓰십시오.

```bash
export TEAM_PRODUCT='Harbor Reports'
octomind run release-reviewer
```

### 5. 리뷰 방법 실습

의도적으로 불완전한 릴리스 노트를 입력합니다. `/info`와 `/exit` 전에 리뷰를 기다리십시오.

요청한 네 제목과 빠진 롤아웃·검증·롤백 근거에 대한 질문을 기대합니다. `Needs details`가 요청한 판정입니다. 프롬프트의 인수
기준이며 모델 출력 보장이 아닙니다. `/info`로 활성 역할이 `release-reviewer`인지 확인합니다.

```text
Review this release note: Harbor Reports 2.4 changes the CSV export date format from MM/DD/YYYY to YYYY-MM-DD.
/info
/exit
```

### 6. 입력이 매니페스트와 독립적으로 바뀌는지 확인

다른 제품 이름과 완전한 노트로 두 번째 리뷰를 실행합니다. 모델은 같은 제목 아래 공급한 근거를 평가해야 합니다. 단계적 롤아웃이나 롤백
훈련을 스스로 수행했다고 주장해서는 안 됩니다.

```bash
export TEAM_PRODUCT='Harbor Inventory'
printf '%s\n' \
  'Review: Harbor Inventory 2.4 keeps the existing CSV schema.' \
  'Rollout: enable for the internal team first, then expand after a day without export errors.' \
  'Verification: the release owner reports that the CSV fixture checks passed on the release candidate.' \
  'Rollback: disable the feature flag and restore the previous service image; the owner reports a drill passed.' | \
  octomind run release-reviewer --format plain
```

### 7. 매니페스트를 게시하고 다른 컴퓨터에 설치

GitHub에서 1단계에 입력한 계정 아래 `octomind-release-kit`라는 이름 그대로의 저장소를 만듭니다. GitHub의
[파일 업로드 안내](https://docs.github.com/en/repositories/working-with-files/managing-files/adding-a-file-to-a-repository)로
같은 상대 경로에 `agents/release-reviewer/default.toml`을 추가하고 저장소 변경을 저장합니다. 이 에이전트는 스캐폴드
파일을 참조하지 않으므로 매니페스트 하나로 충분합니다.

이 예에는 공개 저장소를 씁니다. Octomind를 설치하고 로그인한 두 번째 컴퓨터에서 게시자 사용자 이름을 입력해 설치합니다. 설치기는
`user/release-kit`를 GitHub의 `user/octomind-release-kit`에 매핑합니다.

```bash
printf 'Publisher GitHub username: '
read -r TAP_OWNER
export TEAM_PRODUCT='Harbor Reports'
octomind tap "$TAP_OWNER/release-kit"
octomind run release-reviewer
```

### 8. 시험이 끝나면 설치 제거

먼저 세션을 종료합니다. `TAP_OWNER`를 설정한 같은 셸에서 tap을 제거하고 등록 목록을 확인합니다. 로컬 tap 제거는 소스
디렉터리를 남깁니다. GitHub tap 제거는 클론을 디스크에 남깁니다. 둘 다 캐시한 에이전트 매니페스트를 지우지 않으므로, 등록 제거만으로는
태그가 더는 실행되지 않는지 확인한 것은 아닙니다.

```bash
octomind untap "$TAP_OWNER/release-kit"
octomind tap
```

## 작동 확인

작성 컴퓨터에서 로컬 tap 등록을 유지합니다. 8단계에서 제거했다면 먼저
`octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit`로 복원한 뒤 작은 리뷰를 보냅니다.

```bash
export TEAM_PRODUCT='Harbor Reports'
printf '%s\n' 'Review: Harbor Reports changes a CSV column name. No rollout or rollback details are available.' | \
  octomind run release-reviewer --format plain
```

네 리뷰 제목, 빠진 세부, `Needs details`를 확인하십시오. 제품 치환은 대화형 환영 메시지로 따로 확인합니다. 두 번째 컴퓨터의
같은 입력과 비교해 공유 동작을 확인하십시오.

## 스킬 또는 변형

에이전트는 한 업무 분야 전체를 맡고 직접 작업합니다. 분야 안의 전문(절차, 형식, 관할, 플랫폼)은 에이전트 네임스페이스의 스킬입니다.
이것이 기본이며 커뮤니티 tap의 구성 방식입니다. 기본 에이전트 36개, 네임스페이스 소유 스킬 수백 개, 변형 없음입니다.

변형(`<namespace>:<variant>`)은 예외입니다. 비공개 tap용이며 스킬로 할 수 없을 때만 씁니다. 다음 순서로 물어 고르십시오.

1. 에이전트에 절차, 형식, 관할, 플랫폼용 추가 지시가 필요한가? 스킬을 쓰십시오.
2. 기본 에이전트 위에 추가 도구가 필요한가? frontmatter의 `capabilities:`로 도구를 가져오는 스킬을 쓰십시오.
3. 자체 시스템 프롬프트와 정체성, 자체 기능 집합(더 적거나 다른 도구), 자체 모델, 자체 안전 규칙이 필요한가? 변형을 쓰십시오.

두 가지의 배치는 [Tap 시스템](../integration/04-tap-system.ko.md#스킬-또는-변형)을 참고하십시오.

## 응용

- **로컬 공유.** 팀원에게 tap 디렉터리를 주십시오. 게시 없이
  `octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit`로 등록할 수 있습니다.
- **다른 모델.** 실행 명령에 `-m octohub:auto`를 더하거나, tap 가이드의 이름 전용 `[taps]` 모델 매핑을 설정합니다.
  명시 역할 모델이 있는 매니페스트가 매핑보다 우선합니다.
- **다른 업무 분야.** 방법을 새 `agents/<name>/default.toml`로 복사하고 명시 역할 이름을 맞춘 뒤 팀 분야에 맞는 체크리스트를
  넣으십시오.
- **전문 분야.** 소유 스킬을 `agents/release-reviewer/skills/<skill>/SKILL.md`에 추가합니다. 네임스페이스의 기본 에이전트와
  모든 변형에 적용됩니다.
- **변형.** 스킬로 할 수 없을 때만(위 참고) `agents/release-reviewer/strict.toml`을 자체 완전 매니페스트로 추가합니다.
  `octomind run release-reviewer:strict`로 시작합니다. `octomind run release-reviewer`는 여전히 기본 에이전트를
  시작합니다.

## 문제 해결

**초기화가 대상을 거부합니다.** `--dir ./release-kit-draft`로 빈 대상을 고르거나 기존 tap 디렉터리를 쓰십시오. 초기화는
비어 있지 않은 디렉터리와 이미 등록한 tap ID를 거부합니다.

**편집 후에도 옛 프롬프트가 실행됩니다.** 태그에는 로컬 심볼릭 링크여도 별도 매니페스트 캐시가 있습니다.
`${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/agents/release-reviewer.*.toml`만 제거한 뒤 새 세션을 시작하십시오.
`cache_ttl_hours = 0`만으로는 백그라운드 갱신 중 낡은 캐시 응답이 허용됩니다.

**제품 입력이 잘못됐거나 실행이 물어봅니다.** 실행 셸에서 `TEAM_PRODUCT`를 export하십시오. 사용자 범위나 프로젝트
`.env`의 뒤 대입이 export 값을 덮을 수 있으니 확인하십시오. 명시적으로 빈 환경 변수는 빈 입력으로 받으며 프롬프트를 띄우지
않습니다.

**GitHub 설치가 에이전트를 못 찾습니다.** `octomind-` 저장소 접두사와 정확한
`agents/release-reviewer/default.toml` 경로를 확인하십시오. 다른 tap이 같은 에이전트 이름을 가릴 수 있고, 매니페스트 캐시가
이전 해석을 유지할 수 있습니다. 프롬프트를 다시 바꾸기 전에 `octomind tap`과 태그의 캐시 매니페스트를 확인하십시오.

## 함께 보기

- [Tap 시스템](../integration/04-tap-system.ko.md)
- [역할](../usage/06-roles.ko.md)
- [세션](../usage/05-sessions.ko.md)
- [세션 명령](../reference/02-session-commands.ko.md)
- [환경 변수](../reference/04-environment-variables.ko.md)
