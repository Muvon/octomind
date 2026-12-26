# 세션마다 반복하지 않고 프로젝트 규칙 적용

프로젝트 규칙을 상시 지시, 재사용 스킬, 실행 가능한 확인으로 묶어 관련 세션마다 적용합니다.

## 문제

같은 변경을 계속 바로잡습니다. 도우미 이름이 잘못된 스타일이고, 도메인 코드가 전송 라이브러리를 import하고, 에이전트는 그럴듯한
구현을 완료라고 합니다. 프롬프트마다 규칙을 반복하면 시간이 걸리고 빈틈이 남습니다. 상시 프로젝트 지시, 관련 작업에 활성화되는 스킬,
실행 가능한 확인이 필요합니다.

## 설정할 것

- 세션 시작에 로드하는 [프로젝트 `AGENTS.md` 지시](../usage/03-configuration.ko.md).
- [콘텐츠 활성화 규칙이 있는 네임스페이스 소유 스킬](../usage/15-skills.ko.md).
- 스킬과 검증기(결과를 확인하는 스크립트)를 담은 [로컬 tap](../integration/04-tap-system.ko.md)(Octomind가 로드하는 에이전트와
  스킬 폴더).
- [`/skill` 확인과 전환](../reference/02-session-commands.ko.md).
- 파일 읽기와 명령 실행용으로 명시적으로 설정한 [MCP 서버](../usage/07-mcp-tools.ko.md).

## 전제 조건

macOS나 Linux, Unix 셸, Python 3.11 이상을 쓰십시오.

```bash
octomind --version
octomind login
python3 --version
```

[설치 안내](https://github.com/muvon/octofs#installation)로 Octofs를 설치합니다. 실행 파일을 확인하고
`{{ENV:TUTORIAL_OCTOFS}}` 설정 값용으로 찾은 경로를 export합니다.

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

원격 스킬 팩은 필요 없습니다. 아래에서 로컬 tap과 스킬을 직접 작성합니다.

## 단계

### 1. 프로젝트와 상시 지시 만들기

픽스처에는 주변 공백을 잘못 보존하는 고객 라벨 함수가 있습니다. 프로젝트 경계는 단순합니다. `domain.py`는 순수 함수만 담고
이름은 snake_case를 씁니다.

```bash
mkdir "$HOME/octomind-conventions-demo"
cd "$HOME/octomind-conventions-demo"
mkdir -p project-tap/agents/conventions/skills/customer-domain
cat > domain.py <<'EOF'
def customer_label(customer_name):
    return customer_name
EOF
cat > AGENTS.md <<'EOF'
Keep domain.py independent of transport, database, and filesystem code.
Preserve the public customer_label(customer_name) function.
Change only domain.py for this exercise. Do not weaken check_conventions.py.
Run python3 check_conventions.py after your final edit and report its result.
EOF
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. 규칙의 실행 가능한 정의 작성

이 확인은 모든 함수 이름과 매개변수를 검사하고, 도메인 모듈의 import를 거부하며, 고객 라벨 동작을 확인합니다. 결과 파일을
확인하므로 잘 쓴 최종 답만으로는 만족시킬 수 없습니다.

처음 실행은 실패해야 합니다. `customer_label("  Ada  ")`가 주변 공백을 반환하기 때문입니다.

```bash
cat > check_conventions.py <<'EOF'
import ast
from pathlib import Path
import re
import runpy
import sys

def check():
    tree = ast.parse(Path("domain.py").read_text())
    for node in ast.walk(tree):
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            raise ValueError("domain.py must remain import-free")
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.name):
                raise ValueError("function names must use snake_case")
        if isinstance(node, ast.arg):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.arg):
                raise ValueError("parameter names must use snake_case")
    namespace = runpy.run_path("domain.py")
    label = namespace["customer_label"]
    if label("  Ada  ") != "Ada":
        raise ValueError("customer_label must strip surrounding whitespace")
    if label(customer_name="Ada Lovelace") != "Ada Lovelace":
        raise ValueError("customer_label must preserve internal spaces")

try:
    check()
except Exception as error:
    print(f"CONVENTIONS FAIL: {error}")
    sys.exit(1)
print("CONVENTIONS PASS")
EOF
python3 check_conventions.py
```

### 3. 스킬과 활성화 규칙 작성

아래 내용 그대로 `project-tap/agents/conventions/skills/customer-domain/SKILL.md`를 저장합니다. 디렉터리와 frontmatter
이름이 일치해야 합니다. `name`과 `description` 둘 다 필수입니다.

스킬의 경로가 만들 로컬 역할 이름과 일치하는 `conventions` 네임스페이스에 묶습니다. tap 스킬에서는 `domains:`를
생략합니다. 규칙 한 줄의 두 확인은 AND입니다. `domain.py`가 있어야 하고 새 사용자 요청에 `customer`라는 단어가 있어야
합니다. 규칙 줄을 나누면 OR입니다.

```markdown
---
name: customer-domain
description: Implement customer domain functions with the project's naming and dependency conventions.
rules:
  - file(domain.py) content(customer)
---
Keep domain.py import-free. Put transport and persistence work outside this module.
Use snake_case for every function name and parameter.
Preserve customer_label(customer_name); strip surrounding whitespace and keep internal spaces.
Read the current implementation before editing it.
Run python3 check_conventions.py after the final edit.
Report the observed result. Do not claim a check passed from reading its source.
```

검색 경로에 비어 있지 않은 파일이 저장됐는지 확인합니다.

```bash
test -s project-tap/agents/conventions/skills/customer-domain/SKILL.md
```

### 4. tap 안에 스킬 검증기 추가

아래 명령으로 스크립트를 저장합니다. 스킬 검증기는 첫 인수로 `assistant`를, stdin으로 최종 assistant 텍스트를 받습니다.
이 검증기는 그 텍스트를 소비한 뒤 실제 프로젝트를 확인합니다.

0이 아닌 코드로 종료하면서 stderr(비어 있으면 stdout)에 오류를 출력하면, Octomind는 그 텍스트를 에이전트에게 돌려보내
고치게 합니다. exit 0은 스킬의 실패 카운터를 초기화합니다. 어느 확인이 실행됐는지는 `skill-validation.json`에서 볼 수 있습니다.

```bash
cat > project-tap/agents/conventions/skills/customer-domain/validate <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

sys.stdin.read()
run = subprocess.run([sys.executable, "check_conventions.py"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("skill-validation.json").write_text(
    json.dumps({"exit_code": run.returncode, "output": output}, indent=2)
)
if run.returncode:
    print(output or "The convention check failed without output.", file=sys.stderr)
    sys.exit(1)
EOF
chmod +x project-tap/agents/conventions/skills/customer-domain/validate
printf 'Proposed change.\n' | project-tap/agents/conventions/skills/customer-domain/validate assistant
```

### 5. 자동 활성화와 검증 켜기

`.octomind-config/90-conventions.toml`을 저장합니다. 이 완전한 `[skills]` 테이블은 두 장치를 켜며 스크립트 시간
초과 60초와 스킬당 실패 3회 상한을 둡니다. 활성화 시간 초과 필드는 예약이며, 표시한 file/content 규칙은 프로세스 안에서
평가합니다.

```toml
auto_capabilities = false

[skills]
auto_activation = true
auto_validation = true
activation_timeout = 3
validation_timeout = 60
max_retries = 3

[[roles]]
name = "conventions"
system = "Follow project instructions and active skills. Make the requested change and verify the result."
welcome = "Convention exercise ready."

[roles.mcp]
server_refs = ["octofs"]
allowed_tools = ["octofs:shell", "octofs:view"]

[[mcp.servers]]
name = "octofs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS}}"
args = ["mcp"]
timeout_seconds = 300
tools = []
```

`project-tap`을 `tutorial/conventions`라는 이름의 로컬 tap으로 등록합니다. Octomind는 현재 tap에 있는 스킬의 검증기만
실행합니다. 같은 스크립트를 `.agents/skills`에 두면 실행되지 않습니다.

```bash
octomind tap tutorial/conventions ./project-tap
octomind config --validate
octomind run conventions
```

### 6. 자동 활성화 확인 후 수정

요청을 메시지 하나로 보냅니다. 자동 활성화에는 공백 아닌 문자가 8자 이상 필요하고, 이 규칙에는 `customer`라는 단어가
필요합니다. 스킬이 활성화되면 해당 지침이 모델 컨텍스트에 더해집니다.

응답 후 `/skill`에 `customer-domain`이 active로 보여야 합니다. 규칙 확인 도구 출력을 찾은 뒤, "작동 확인" 아래의 저장
검증기 결과를 확인하십시오.

```text
/mcp full
Fix the customer label function so it strips surrounding whitespace and preserves internal spaces.
/skill
/exit
```

### 7. 새 세션에서 수동 활성화 확인

역할을 다시 시작합니다. 프로젝트 `AGENTS.md` 지시는 스킬 활성화와 독립적으로 로드합니다.

```bash
octomind run conventions
```

작업을 보내기 전에 정확한 스킬을 켠 뒤 나열합니다. 수동 활성화는 규칙을 평가하지 않습니다. `conventions` 세션에서는 단순
이름으로 검증기와 함께 스킬을 활성화합니다. 같은 전환을 다시 입력하면 꺼집니다. `/skill`로 나열하면 전환하지 않습니다.

```text
/skill customer-domain
/skill
Explain the active naming and dependency rules, then run python3 check_conventions.py without editing files.
/exit
```

## 작동 확인

독립 확인을 실행하고 스킬 검증기가 쓴 기록을 확인합니다. `CONVENTIONS PASS`와 저장 `exit_code` `0`이 나와야 합니다.
`/skill`의 활성 항목은 로딩을, JSON 파일은 스크립트 실행을 증명합니다.

```bash
python3 check_conventions.py
python3 -c 'import json; r=json.load(open("skill-validation.json")); print(r["exit_code"]); print(r["output"])'
```

## 응용

- 지시 전용 스킬은 `.agents/skills/customer-domain/SKILL.md`를 쓰고 검증기를 생략하십시오. 프로젝트 스킬은 frontmatter에
  `domains: conventions`로 자동 활성화를 지원합니다. 자동 검증기 검색에는 여전히 tap이 필요합니다.
- `OCTOMIND_SKILLS=customer-domain octomind run conventions`로 등록 스킬을 미리 로드합니다. 활성화 규칙을 건너뛰고 쉼표로
  구분한 정확한 스킬 이름을 씁니다.
- 콘텐츠 확인을 `content(review)`로 바꿔 리뷰 요청에 활성화하거나, 다른 트리거용 두 번째 규칙 줄을 추가합니다. tap 스킬은 역할의
  네임스페이스(`:` 앞 태그) 아래에 두십시오.

## 문제 해결

**스킬이 나열되지만 활성화되지 않습니다.** 소유 디렉터리, 규칙, 디렉터리/frontmatter 이름 일치를 확인하고 스킬 추가 후 다시
시작하십시오. 자동 활성화는 "ok"처럼 공백 아닌 문자가 8자보다 적은 메시지를 건너뜁니다.

**검증기가 실행되지 않습니다.** `validate`를 등록한 tap 안에 두고 `auto_validation`을 켜고 스크립트를 실행 가능하게
하십시오. `/loglevel debug`는 생성·시간 초과 오류를 보여 줍니다. 그 오류 자체는 수정 피드백을 만들지 않습니다.

**에이전트가 정정을 더 받지 않습니다.** 기록 실패 세 번 후 이 예의 스킬 검증기는 재시도를 멈춥니다. 근본 문제를 고치고 새 세션을
시작하십시오. 캡처 출력 없는 0이 아닌 종료는 피드백을 만들지 않습니다.

**다른 스킬 본문이 로드됩니다.** frontmatter 이름이 같으면 tap이 프로젝트·전역 스킬 디렉터리보다 우선합니다. 고유한 스킬 이름을 쓰고
디렉터리와 같게 하십시오. `allowed-tools` 메타데이터는 MCP 권한을 주지 않습니다.

## 함께 보기

- [설정과 프로젝트 지시](../usage/03-configuration.ko.md)
- [스킬](../usage/15-skills.ko.md)
- [Tap 시스템](../integration/04-tap-system.ko.md)
- [세션 명령](../reference/02-session-commands.ko.md)
- [MCP 도구](../usage/07-mcp-tools.ko.md)
