# 낯선 코드베이스의 소스 기반 지도 만들기

낯선 코드베이스를 소스 근거로 정리한 지도를 만듭니다. 진입점과 상태를 소유하는 코드부터 테스트, 실행 경로 하나까지 다룹니다.

## 문제

레거시 저장소를 가진 팀에 합류했고, 어떻게 맞물리는지 이해하기 전에 변경해야 합니다. README는 제품을 설명하지만 요청이 어디로
들어오는지, 어느 코드가 상태를 소유하는지, 어느 테스트가 중요한지는 말하지 않습니다. 영속 대화로 파일 트리에서 구체적 실행 경로 하나로
이동하며, 소스 근거와 추측을 분리하십시오.

## 설정할 것

- `AGENTS.md`의 [프로젝트 지시와 템플릿 변수](../usage/03-configuration.ko.md).
- `octomind vars`를 통한 [변수 확인](../reference/01-cli-reference.ko.md).
- [로컬 파일 읽기 도구](../usage/17-local-tools.ko.md)가 있는 [커스텀 역할](../usage/06-roles.ko.md).
- `/context`와 `/info`를 통한 [컨텍스트·모델 확인](../reference/02-session-commands.ko.md).
- 온보딩 중 재개할 수 있는 [이름 있는 세션](../usage/05-sessions.ko.md).

## 전제 조건

이해하려는 저장소 루트에서 macOS나 Linux의 Bash를 쓰십시오. 저장소에는 이미 추적 소스 파일과 `README.md`가 있어야 합니다.
도구와 로그인을 확인합니다.

```bash
octomind --version
octomind login
git --version
bash --version
command -v cat chmod
```

시작 전에 체크아웃과 README를 확인합니다. `git ls-files`는 소스 경로를 출력해야 합니다.

```bash
git status --short
git ls-files
test -s README.md
```

이 저장소 내용을 설정한 제공업체에 보낼 권한이 필요합니다. 로컬 제공업체 설정은 먼저
[비공개 코드를 로컬 모델 세션에 두기](18-private-code-with-local-models.ko.md)를 쓰십시오. 다음 안내는 기존 Octomind 설정과
자격 증명을 씁니다.

## 단계

### 1. Octomind가 수집할 수 있는 컨텍스트 확인

저장소 루트에서 변수 명령을 실행합니다. `{{README}}`는 작업 디렉터리의 `README.md`에서 옵니다. `{{GIT_TREE}}`는 Git의
추적 파일 목록으로 만들며 추적하지 않는 소스 파일이나 내용은 포함하지 않습니다.

확장 뷰에는 README 텍스트와 알아볼 수 있는 추적 경로가 있어야 합니다. 디렉터리가 틀렸거나 README가 비었으면 먼저 해결하십시오.

```bash
octomind vars
octomind vars --expand
```

### 2. 온보딩 지시 저장

이 블록을 `<repository-root>/AGENTS.md`에 저장합니다. 파일이 이미 있으면 팀의 기존 지시를 보존하며 편집기에서 블록을
덧붙이십시오. 새 세션을 열기 전에 저장합니다.

Octomind는 세션 시작에 `AGENTS.md`를 지시 메시지로 로드하고 변수를 확장합니다. 목표와 근거 규칙을 여기 두면 질문마다 반복하지
않습니다. 지시는 모델을 안내할 뿐 파일 시스템 권한 경계를 강제하지 않습니다.

```markdown
Onboarding instructions:

Explain this repository to a developer who has not worked on it before.
Do not edit files or run builds, tests, migrations, or deployment commands.
Use read_project_file to inspect tracked text files when you need source evidence.
Cite the path and line number for implementation claims.
Separate README claims, source observations, and unverified behavior.
If you cannot establish a fact, say what file or runtime check would settle it.
Explain unfamiliar project terms when you first use them.

Tracked project files:
{{GIT_TREE}}

Project overview:
{{README}}
```

### 3. 역할에 소스를 읽을 수단 주기

`<repository-root>/.agents/tools/read_project_file`을 만듭니다. 이 래퍼는 읽기 전에 경로가 추적 중인지 확인하고 인용용
줄 번호를 붙입니다. 유일한 인수는 프로젝트 루트 상대 경로입니다.

이 도구는 소스 텍스트용으로 두십시오. 거대한 생성 파일이나 바이너리는 온보딩에 유용한 컨텍스트가 아닙니다. 래퍼는 편리한 읽기 도구이지
보안 샌드박스가 아니며, 추적 심볼릭 링크는 다른 곳을 가리킬 수 있습니다.

```bash
mkdir -p .agents/tools
cat > .agents/tools/read_project_file <<'EOF'
#!/usr/bin/env bash
# @description Read a tracked text file with line numbers to support repository explanations.
# @param *path string Path of a tracked text file relative to the repository root.

set -euo pipefail
path="${OCTOMIND_PARAM_PATH:?path is required}"
git ls-files --error-unmatch -- "$path" >/dev/null
cat -n "$OCTOMIND_WORKDIR/$path"
EOF
chmod +x .agents/tools/read_project_file
```

### 4. 근거 기반 설명용 역할 저장

활성 설정 디렉터리를 찾습니다. 이 명령은 기본 데이터 디렉터리와 명시적 `OCTOMIND_CONFIG_PATH`를 모두 처리합니다. 나머지 명령에
쓸 셸에서 실행하십시오.

```bash
tutorial_config_file="${OCTOMIND_CONFIG_PATH:-${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config/config.toml}"
tutorial_config_dir="$(dirname "$tutorial_config_file")"
printf '%s\n' "$tutorial_config_dir/onboarding.toml"
```

출력한 `onboarding.toml` 경로에 다음 완전한 역할 선언을 저장합니다. 새 파일을 쓰십시오. 같은 이름이 있으면 같은 디렉터리에서 쓰지
않는 다른 `.toml` 이름을 고르십시오. Octomind는 이 파일들을 메인 설정과 병합합니다. `core`는 Octomind에 내장된 서버입니다.
역할에는 MCP 서버가 하나 이상 필요하며, 없으면 Octomind는 로컬 도구를 포함해 어떤 도구도 나열하지 않습니다.

```toml
[[roles]]
name = "onboarding"
system = """
Help a new teammate understand the current repository.
Read source before explaining implementation details.
Use short explanations and cite file paths with line numbers.
Follow the project onboarding instructions.
"""
welcome = "Ask about one execution path. Working directory: {{CWD}}"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 5. 이름 있는 세션을 열고 초기 컨텍스트 확인

병합 설정을 검증한 뒤 세션을 시작합니다. 첫 안내에는 새 이름을 쓰십시오.

```bash
octomind config --validate
octomind run onboarding --name legacy-map
```

### 6. 에이전트가 실제 받은 것 확인

각 명령을 따로 입력합니다. `/info`는 `onboarding` 역할, 모델, 세션 이름을 식별합니다. `/context user`에는 README
내용과 추적 트리를 포함한 확장 지시가 있어야 합니다. `/mcp full`에는 필수 문자열 `path` 인수가 있는
`read_project_file`이 있어야 합니다.

`/context`는 세션이 이미 가진 메시지를 보여 줍니다. 파일은 읽지 않습니다.

```text
/info
/context user
/mcp full
```

### 7. 가장 작은 쓸모 있는 저장소 지도 요청

모든 파일을 설명하게 하지 말고 방향 잡기부터 하십시오. 이 메시지를 보내고 답을 기다립니다. 다음에 볼 경로 셋을 원하며, README의
말과 소스가 증명하는 것을 분명히 구분해야 합니다.

```text
I am new to this repository. From the README and tracked tree, explain its purpose in five sentences.
Then identify three files worth reading first and explain why. Label filename-based guesses as guesses.
Use read_project_file to inspect the most likely entry point before describing how execution begins.
```

### 8. 실행 경로 하나를 따라가며 설명 검증

질문을 하나씩 보내고 답을 기다립니다. 첫 번째는 범위를 좁히고, 두 번째는 개요가 자주 놓치는 분기를 확인하며, 세 번째는 설명을
테스트에 연결합니다.

답은 저장소가 정합니다. 이 세션이 소스만 읽었다면 지어낸 파일 이름이나 테스트 통과 주장을 받아들이지 마십시오.

```text
Choose one common operation shown by the entry point. Read its implementation and follow it to its result.
Explain the callers, state changes, and return value. Cite path:line for every link in the chain.
What happens when that operation receives invalid input? Read the relevant branch before answering.
Which tracked tests cover this operation? Read their assertions and distinguish coverage from a passing test run.
```

### 9. 중단 지점을 저장하고 재개

대화에 간결한 인계를 요청한 뒤 종료합니다. `/exit`를 입력하기 전에 인계를 기다리십시오.

```text
Summarize the execution path we established, the source files we read, and three unresolved questions.
Suggest the next file to read. Do not modify files or execute tests.
/exit
```

같은 저장소 루트에서 재개합니다. 재개 때 역할을 생략하면 세션의 저장 역할을 유지합니다.

```bash
octomind run --resume legacy-map
```

## 작동 확인

재개한 세션에서 세션 정보와 기록된 도구 결과를 확인합니다.

```text
/info
/context tool
```

세션 `legacy-map`, 역할 `onboarding`, 앞 논의의 파일 읽기 결과를 찾으십시오. 고른 경로에 후속 질문을 하나 하십시오.
기존 인계가 대화에 여전히 있어야 합니다. 설명을 바탕으로 변경하기 전에 인용 줄 하나를 편집기의 실제 파일과 대조하십시오.

## 응용

- **다른 하위 시스템.** `octomind run onboarding --name billing-map`을 시작해 다른 작업에 집중하십시오. 이미 쓰는 이름은
  빈 대화가 아니라 그 대화를 재개합니다.
- **짧은 시작 컨텍스트.** 추적 트리가 너무 크면 `AGENTS.md`에 README는 두고 `{{GIT_TREE}}`를 제거하십시오. 첫 질문에
  관련 경로 몇 개를 주십시오.
- **최근 작업으로 복귀.** 같은 작업 디렉터리에서 `octomind run --resume-recent`, 또는 대화형 선택기용 인수 없는
  `octomind run --resume`을 쓰십시오.

## 문제 해결

**트리가 비었거나 파일이 빠졌습니다.** `{{GIT_TREE}}`는 `git ls-files`를 씁니다. 의도한 체크아웃인지, 파일이 추적
중인지 확인하십시오. 추적하지 않는 파일은 따로 공급해야 하며 읽기 도구도 추적 경로를 요구합니다.

**새 지시가 나타나지 않습니다.** 세션 작업 디렉터리 루트에 `AGENTS.md`를 저장하고 새 이름 있는 세션을 시작하십시오. 파일 편집이
기존 대화를 다시 쓴다고 가정하지 마십시오. `/context user`로 로드한 텍스트를 확인합니다.

**에이전트가 소스를 읽지 못합니다.** `/mcp full`을 확인하고, 래퍼의 실행 비트를 확인하고, `onboarding` 역할이 기본 제공
`core` 서버를 여전히 참조하는지 확인하십시오. 도구 호출이 없는 것과 요청 경로가 추적되지 않아 실패한 도구 호출은 다릅니다.

**설명이 확신에 차 있지만 근거가 없습니다.** 인용 파일을 읽고 관련 줄을 인용하게 하십시오. README는 의도한 동작을, 테스트 본문은
assertion을 설명하며, 어느 것도 현재 런타임 결과를 증명하지 않습니다. 뒷받침 없는 결론은 인계의 미해결 질문에 두십시오.

## 함께 보기

- [설정](../usage/03-configuration.ko.md)
- [CLI 레퍼런스](../reference/01-cli-reference.ko.md)
- [역할](../usage/06-roles.ko.md)
- [로컬 도구](../usage/17-local-tools.ko.md)
- [세션 명령](../reference/02-session-commands.ko.md)
- [세션](../usage/05-sessions.ko.md)
