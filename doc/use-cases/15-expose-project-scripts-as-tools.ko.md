# 에이전트가 프로젝트 확인을 올바르게 실행하게 하기

프로젝트 스크립트를 타입이 있는 로컬 도구로 노출해, AI 코딩 에이전트가 저장소에서 맞는 빌드, 테스트, 릴리스 명령을 실행하게 합니다.

## 문제

팀에는 빌드, 테스트, 릴리스 스크립트가 있지만 새 에이전트 세션은 이름이나 인수를 모릅니다. 같은 명령을 계속 설명하고, 에이전트는 때때로
프로젝트 고유의 검사를 빠뜨리는 일반 테스트 명령을 대신 씁니다. 스크립트에 에이전트가 찾을 수 있는 설명과 타입 있는 인수를 주어 에이전트가 바로 호출하게
하십시오.

## 설정할 것

- 작업 디렉터리의 `.agents/tools/`에서 발견하는 [로컬 도구](../usage/17-local-tools.ko.md).
- 스크립트 헤더에서 생성하는 [도구 설명과 인수 스키마](../usage/17-local-tools.ko.md).
- `/mcp list`와 `/mcp full`을 통한 [MCP 확인](../reference/02-session-commands.ko.md).
- 터미널에서 같은 확인을 반복하는 [파이프 세션](../usage/05-sessions.ko.md).

## 전제 조건

Bash와 일반 명령줄 유틸리티가 있는 macOS나 Linux를 쓰십시오. 바이너리와 셸을 확인합니다.

```bash
octomind --version
bash --version
command -v mkdir cat chmod test printf
```

기본 설정이 사용하는 모델 서비스인 Octomind 허브에 로그인합니다. 로그인되어 있지 않으면 이 명령이 브라우저 로그인을 시작하고, 이미 되어 있으면 그렇다고 알려 줍니다.

```bash
octomind login
```

내장 tap의 기본 `assistant` 에이전트와 설정한 모델을 씁니다. 파일을 만들기 전에 설정을 확인합니다.

```bash
octomind config --validate
```

`Configuration is valid.`를 확인하십시오. 예 스크립트에는 외부 MCP 서버나 패키지 관리자가 필요 없습니다.

## 단계

### 1. 실제 확인 스크립트가 있는 작은 프로젝트 만들기

실험을 두는 디렉터리에서 Bash로 명령을 실행합니다. 기존 프로젝트 스크립트를 덮어쓰지 않도록 새 디렉터리를 쓰십시오. 확인은 프로젝트
README가 존재하고 내용이 있는지 검사합니다.

```bash
mkdir octomind-tools-lab
cd octomind-tools-lab
mkdir -p scripts .agents/tools
printf '%s\n' '# Tools lab' 'A project with a bespoke documentation check.' > README.md
cat > scripts/check.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail

suite="${1:?suite is required}"
verbose="${2:-false}"

if [[ "$suite" != "docs" ]]; then
  printf 'Unsupported suite: %s; choose docs\n' "$suite" >&2
  exit 2
fi

if [[ ! -s README.md ]]; then
  printf 'README.md is missing or empty\n' >&2
  exit 1
fi

if [[ "$verbose" == "true" ]]; then
  printf 'Checked README.md from the project root\n'
fi
printf 'PASS: docs\n'
EOF
bash scripts/check.sh docs true
```

### 2. 스크립트를 로컬 도구로 감싸기

다음 래퍼를 `octomind-tools-lab/.agents/tools/project_check`에 저장합니다. 파일 이름이 도구 이름이 됩니다. 문자, 숫자,
밑줄, 하이픈을 쓰며 도구 파일 이름에 `.sh` 확장자를 붙이지 마십시오.

이어진 주석 블록이 스키마를 줍니다. `*suite`는 문자열 인수를 필수로 만듭니다. `verbose`는 선택 boolean입니다. 스크립트는
여전히 자체 입력을 확인합니다. 스키마는 스크립트 검증의 대체가 아닙니다.

```bash
cat > .agents/tools/project_check <<'EOF'
#!/usr/bin/env bash
# @description Run the project's documentation checks. Use suite docs; report the real exit result.
# @param *suite string Check suite to run. The supported value is docs.
# @param verbose boolean Include the names of checked files. Defaults to false.

set -euo pipefail
: "${OCTOMIND_PARAM_SUITE:?suite is required}"

exec bash scripts/check.sh \
  "$OCTOMIND_PARAM_SUITE" \
  "${OCTOMIND_PARAM_VERBOSE:-false}"
EOF
chmod +x .agents/tools/project_check
```

### 3. 모델에게 쓰게 하기 전에 래퍼 확인

Octomind는 세션 작업 디렉터리를 현재 디렉터리로 래퍼를 실행합니다. 인수는 stdin의 JSON 객체와
`OCTOMIND_PARAM_<UPPERCASE_NAME>` 환경 변수 두 방식으로 옵니다. 이 래퍼는 환경 형태를 씁니다.

성공한 stdout이 도구 결과가 됩니다. 0이 아닌 종료는 오류 결과이며 stderr를 `[stderr]` 표시와 함께 포함합니다. 이 직접 셸
확인은 `Checked README.md from the project root`와 `PASS: docs` 두 줄이 나와야 합니다.

```bash
OCTOMIND_PARAM_SUITE=docs OCTOMIND_PARAM_VERBOSE=true ./.agents/tools/project_check
```

### 4. 발견한 도구 확인

`.agents/tools/`가 있는 `octomind-tools-lab`에서 세션을 시작합니다. 다른 작업 디렉터리의 스크립트는 이 세션의 도구가
되지 않습니다.

```bash
octomind run assistant
```

### 5. 스키마를 읽고 확인 호출

Octomind 프롬프트에 다음 항목을 따로 입력합니다. `/mcp list`의 `local` 아래에 `project_check`가 있어야 합니다.
`/mcp full`은 설명, 필수 문자열 `suite`, 선택 boolean `verbose`를 보여야 합니다.

마지막 항목은 모델에 대한 요청입니다. 표현은 다를 수 있으며 스크립트의 성공 출력은 `PASS: docs`입니다. 에이전트 요약을 받기
전에 실제 도구 활동을 확인하십시오.

```text
/mcp list
/mcp full
Call project_check with suite "docs" and verbose true. Report its output and whether it succeeded.
```

### 6. 스크립트 실패가 에이전트에 도달하는지 확인

지원하지 않는 suite를 요청합니다. 래퍼가 스크립트에 전달하면, 스크립트는 `Unsupported suite: missing; choose
docs`를 stderr에 쓰고 상태 2로 종료합니다. 에이전트는 docs 통과를 주장하지 말고 확인 실패를 보고해야 합니다.

답 후에 `/exit`로 셸로 돌아갑니다.

```text
Call project_check with suite "missing". Do not change any files; report the tool's error.
/exit
```

### 7. 대화형 세션 없이 성공 호출 반복

프롬프트를 stdin으로 파이프합니다. `run`의 위치 인수는 메시지가 아니라 역할입니다. 이 호출은 같은 작업 디렉터리를 쓰고 같은
래퍼를 발견합니다.

```bash
printf '%s\n' 'Call project_check with suite "docs" and verbose true. Report the result.' | \
  octomind run assistant --format plain
```

## 작동 확인

`octomind-tools-lab`에서 새 세션을 하나 더 시작합니다.

```bash
octomind run assistant
```

스키마를 확인하고 호출을 요청합니다.

```text
/mcp full
Call project_check with suite "docs" and verbose false.
```

`project_check`, 매개변수 둘, `PASS: docs`가 있는 성공 도구 결과를 찾으십시오. 도구 호출 없이 성공을 주장하는 문장은
발견이나 실행을 확인하지 못합니다.

## 응용

- **기존 테스트 스크립트.** 래퍼의 `exec bash scripts/check.sh` 호출을 팀의 문서화한 스크립트와 지원 인수로 바꾸십시오.
  매개변수 값은 따옴표로 감싸고 스크립트 종료 상태를 유지하십시오.
- **빌드나 배포 스크립트.** 이름과 설명이 다른 별도 실행 래퍼를 만드십시오. 배포 스크립트에 문서화한 dry-run 모드가 있으면, 실제
  배포를 켜기 전에 그 모드를 명시적으로 노출하십시오.
- **구조화 인수.** `array`나 `object` 헤더 타입을 쓰고 스크립트에서 stdin JSON을 파싱하십시오. 복합 값은 대응 환경
  변수에도 JSON 문자열입니다.
- **자동화.** Octomind 자격 증명과 프로젝트 체크아웃이 있는 작업(job)에서 7단계의 파이프 명령을 쓰십시오. 소비자가 구조화 세션
  이벤트를 원하면 `--format jsonl`을 고르십시오.

## 문제 해결

**도구가 `/mcp list`에 없습니다.** 세션 작업 디렉터리, 실행 비트, 파일 이름을 확인하십시오. 헤더에는 비어 있지 않은
`@description`이 필요합니다. 모든 헤더 태그를 헤더 시작 후 첫 빈 줄이나 실행 문 위에 함께 두십시오. 처음 80줄만
검색합니다. 기본 `assistant` 에이전트에는 MCP 서버가 있습니다. MCP 서버가 없는 커스텀 역할은 로컬 도구를 받지 않습니다.

**스크립트가 빈 인수를 봅니다.** `SUITE`가 아니라 `OCTOMIND_PARAM_SUITE`를 쓰십시오. 선택 매개변수는 없을 수 있으니
래퍼에서 기본값을 주십시오. 헤더가 `suite`를 필수로 표시해도 필수 인수 확인을 유지하십시오.

**래퍼가 수동으로는 되는데 세션에서 프로젝트 파일을 못 찾습니다.** 상대 경로는 `.agents/tools/`가 아니라 세션 작업
디렉터리 기준입니다. 프로젝트 루트에서 Octomind를 시작하거나 래퍼 안에서 제공하는 `OCTOMIND_WORKDIR` 환경 변수를
쓰십시오.

**긴 스크립트가 시간 초과합니다.** 로컬 도구 실행 시간 초과는 300초입니다. 작업을 제한된 확인으로 나누거나 긴 작업은 기존 작업(job) 시스템을 쓰십시오. 스크립트 헤더의 `timeout` 주석은 이 한도를 설정하지 않습니다.

## 함께 보기

- [로컬 도구](../usage/17-local-tools.ko.md)
- [MCP 도구](../usage/07-mcp-tools.ko.md)
- [세션 명령](../reference/02-session-commands.ko.md)
- [세션](../usage/05-sessions.ko.md)
