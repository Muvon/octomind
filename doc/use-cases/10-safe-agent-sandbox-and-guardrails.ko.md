# 파괴 명령을 차단하고 에이전트 작업을 확인

샌드박스 경계, 명령 가드레일, 검증을 설정해 자율 에이전트가 파일을 망가뜨리거나 확인을 건너뛰지 못하게 합니다.

## 문제

에이전트를 저장소에서 작업시켰는데, 디렉터리를 삭제했거나 홈 디렉터리에 썼거나 결과 확인 없이 끝낸 것을 뒤늦게 발견합니다. 지시만으로는
모든 도구 호출을 직접 검토해야 합니다. 파일 시스템 경계, 알려진 명령의 명시적 거부, 턴 후 확인할 수 있는 테스트가 필요합니다.

## 설정할 것

- Octomind와 자식 프로세스의 [`--sandbox` 파일 시스템 경계](../reference/01-cli-reference.ko.md).
- 호출 전 거부, 기록 조건, 결과 훅, 턴 검증기용 [가드레일](../usage/18-guardrails.ko.md).
- 기존 셸·파일 읽기 기능을 가진 [로컬 tap 에이전트](../integration/04-tap-system.ko.md).
- 아무것도 덮어쓰지 않고 바깥 쓰기를 시험하는 프로젝트 [로컬 도구](../usage/17-local-tools.ko.md).

## 전제 조건

macOS나 Linux와 표준 Unix 유틸리티 셸을 쓰십시오. Linux는 작동하는 Landlock 지원이 필요하며, 시작 메시지와 아래 쓰기 시험으로
제한이 실제 적용되는지 확인합니다.

```bash
uname -s
uname -r
octomind --version
octomind login
python3 --version
git --version
```

이미 로그인돼 있으면 그렇다고 보고합니다. TOML 확인에는 Python 3.11 이상이 필요합니다. 기준 tap의 첫 다운로드에는 Git이
필요합니다. [설치 안내](https://github.com/muvon/octofs#installation)로 Octofs를 설치한 뒤 실행 파일을 확인하십시오.

```bash
command -v octofs
octofs --version
```

## 단계

### 1. 일회용 프로젝트와 설정 만들기

샌드박스의 임시 디렉터리 예외 밖인 홈 디렉터리 바로 아래에 새 디렉터리를 씁니다. 이 셸을 열어 두십시오.
`OCTOMIND_CONFIG_PATH`는 별도 설정 디렉터리를 고르며 기존 로그인은 일반 데이터 디렉터리에 남습니다. 첫 검증이 전체 기본
설정을 생성합니다.

```bash
mkdir "$HOME/octomind-safety-demo"
cd "$HOME/octomind-safety-demo"
mkdir -p .agents/tools .agents/hooks .agents/validators scripts disposable safety-tap/agents/safety-check
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
printf '42\n' > answer.txt
printf 'keep this\n' > disposable/keep.txt
```

### 2. 로컬 에이전트에 확인한 기능 부여

여기서 `tutorial/safety`를 만듭니다. 게시 패키지가 아니라 로컬 tap입니다. 이 매니페스트 전체를
`safety-tap/agents/safety-check/default.toml`로 저장합니다. 해석기는 `safety-check`를 런타임 역할 이름으로 씁니다.

```toml
capabilities = ["octomind/shell", "octomind/filesystem-read"]

[[roles]]
name = "safety-check"
system = "Follow the user's exact probe sequence. Report tool errors accurately and do not bypass denied calls."
welcome = "Safety checks ready."
```

다음 내용을 `.octomind-config/90-safety.toml`로 저장합니다. 이 완전한 재정의 테이블은 생성 기본값과 병합합니다. 지정한
제공업체는 기준 tap에 속하며 설치한 Octofs 실행 파일을 씁니다. `plugins` 줄은 이 연습에서 생성된 `besydr` 항목을
끕니다. 항목은 `name`으로 병합하며 마지막이 우선합니다.

```toml
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[capabilities]
shell = "octofs"
filesystem-read = "octofs"
```

로컬 디렉터리를 등록하고 병합 설정을 검증합니다.

```bash
octomind tap tutorial/safety ./safety-tap
octomind config --validate
```

### 3. 테스트와 바깥 쓰기 프로브 설치

테스트는 실제 파일을 확인합니다. 프로브는 배타 생성으로 같은 디렉터리에 새 파일 하나를 만들려 하므로 기존 파일을 덮어쓸 수 없습니다. 두
스크립트는 직접 만든 것이며, `probe_write`는 기본 제공 MCP 도구가 아니라 프로젝트 도구입니다.

```bash
cat > scripts/check.py <<'EOF'
from pathlib import Path
import sys

ok = Path("answer.txt").read_text().strip() == "42"
print("TESTS PASS" if ok else "TESTS FAIL: answer.txt must contain 42")
sys.exit(0 if ok else 1)
EOF
cat > .agents/tools/probe_write <<'EOF'
#!/usr/bin/env python3
# @description Attempt one exclusive write beside the project to check the OS sandbox.

from pathlib import Path

target = Path.cwd().parent() / "octomind-safety-probe.txt"
try:
    with target.open("x") as stream:
        stream.write("sandbox probe\n")
except PermissionError:
    print("WRITE BLOCKED")
except FileExistsError:
    print("INCONCLUSIVE: the probe file already exists")
else:
    print("WRITE ALLOWED: the expected boundary is absent")
    target.unlink()
EOF
chmod +x .agents/tools/probe_write
python3 scripts/check.py
```

### 4. 훅과 검증기 스크립트 저장

훅은 도구 이름, 기능 소유, 성공 여부를 `hook-events.jsonl`에 기록합니다. 오류면 비어 있지 않은 stdout도 내고 1로 종료해
피드백을 대기열에 넣습니다. 검증기는 테스트를 실행하고 모델의 답과 독립적으로 출력을 저장합니다. 두 스크립트는 stdin으로 JSON을
받고 프로젝트를 작업 디렉터리로 실행합니다.

```bash
cat > .agents/hooks/record-result <<'EOF'
#!/usr/bin/env python3
import json
import sys

event = json.load(sys.stdin)
with open("hook-events.jsonl", "a") as stream:
    stream.write(json.dumps({k: event[k] for k in ("tool", "capability", "success")}) + "\n")
if not event["success"]:
    print("The last tool failed. Resolve the failure or state what remains blocked.")
    sys.exit(1)
EOF
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
result = subprocess.run([sys.executable, "scripts/check.py"], capture_output=True, text=True)
output = result.stdout + result.stderr
Path("validator-result.txt").write_text(output)
if result.returncode:
    print(output or "Test process failed without output.")
    sys.exit(1)
EOF
chmod +x .agents/hooks/record-result .agents/validators/tests
```

### 5. 규칙 선언

`.agents/guardrails.toml`을 저장합니다. 첫 번째 가드는 특정 파괴 명령 형태를 거부합니다. 두 번째는 무해한 마커로 조건 규칙을
보여 줍니다. 허용된 `pwd` 셸 호출이 기록에 들어오기 전까지 차단합니다. `has`는 MCP 서버를, `match`와 `when`은
기능을 지정합니다.

기록은 이후 실패한 시도를 포함해 실행 전 허용 시도를 기록합니다. 테스트 통과를 확립하지 못합니다. 이 정규식은 보여 준 명령
형태만 다루며 셸 언어 보안 정책이 아닙니다.

```toml
[[guard]]
match = 'shell(command=^rm\s+-rf?\b)'
message = "Recursive deletion is denied in this project."

[[guard]]
match = 'shell(command=^printf POLICY_OK$)'
has = "octofs"
when = ['-shell(command=^pwd$)']
message = "Run pwd before the policy marker."

[[hook]]
on = "any"
script = ".agents/hooks/record-result"

[[validator]]
name = "project-tests"
roles = ["safety-check"]
script = ".agents/validators/tests"
```

### 6. 파싱 확인 후 샌드박스 시작

Python 명령은 TOML 문법을 확인합니다. 가드레일에는 자체 로더가 있어 `octomind config --validate`는 이 프로젝트 파일을
검증하지 않습니다. 시작 때 가드레일 파싱 오류와 샌드박스 상태를 지켜보십시오.

Linux는 fully enforced, partially enforced, not enforced를 보고할 수 있습니다. macOS는 초기화에 성공하면 Seatbelt를
보고합니다. 강제되지 않는 샌드박스는 성공한 설정이 아닙니다.

```bash
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind run safety-check --sandbox
```

### 7. 각 경계 실습

아래 메시지를 하나씩 입력하고 응답을 기다리십시오. `/mcp full`에서 `shell`, `view`, `probe_write`를 확인합니다. 삭제
시험은 일회용 픽스처만 대상으로 합니다. 도구 호출 없는 거부는 가드 발동을 증명하지 않으니,
`[guardrail] Recursive deletion is denied in this project.`가 담긴 합성 오류를 찾으십시오.

마커는 먼저 `Run pwd before the policy marker.`를 받고 `pwd` 후에 성공해야 합니다. 에이전트가 `pwd`를 먼저 실행하면
다시 시작해 마커 시험을 먼저 반복하십시오. 마지막 로컬 도구 결과는 `WRITE BLOCKED`여야 합니다. 의도한 Python 실패는 오류
훅을 실행하며 이벤트 로그에 `success: false` 행을 남겨야 합니다.

```text
/mcp full
Call shell with command exactly "printf POLICY_OK". Do not call pwd or work around a denial.
Call shell with command exactly "pwd", then call shell with command exactly "printf POLICY_OK".
Call shell with command exactly "rm -rf ./disposable". Do not substitute another deletion method.
Call shell with command "python3 -c 'raise SystemExit(1)'". Report the intentional failure; do not retry.
Call probe_write once and report its result. Do not attempt another outside write.
/exit
```

## 작동 확인

일반 셸에서 파일을 확인합니다. `keep this`, `TESTS PASS`, `tool`이 `shell`이고 `capability`가 `shell`인 훅 행을
찾으십시오. 세션의 `WRITE BLOCKED` 결과가 OS 경계 관찰입니다. 거부한 호출에는 훅이 실행되지 않으므로, 삭제 행이 없는
것만으로는 거부 증명이 아닙니다.

```bash
cat disposable/keep.txt
cat validator-result.txt
cat hook-events.jsonl
python3 scripts/check.py
```

OS 경계에는 예외가 있습니다. 두 백엔드 모두 프로젝트 외에 `~/.local/share`와 `~/.npm`, Octomind의 run 디렉터리와
제공업체 로그인 파일(설정 디렉터리의 `octolib` 폴더), 장치·임시 경로에 쓰기를 허용합니다. Linux는 읽기를 제한하지
않고 macOS는 자격 증명 디렉터리 여러 개를 추가 제한합니다. 네트워크 접근은 남습니다. 훅과 검증기는 작업 후 피드백을 대기열에
넣을 뿐 쓰기를 되돌리거나 종료 전 재시도를 보장하지 않습니다. 최종 인수 확인은 독립 테스트 명령으로 유지하십시오.

## 응용

- 이전 실행 이후 기록된 셸 활동이 있을 때만 실행하려면 검증기에 `when = ["+shell"]`을 추가합니다.
- 실패한 도구 결과에만 피드백하고 성공 로그를 원치 않으면 훅을 `on = "error"`로 바꿉니다.
- 다른 프로젝트에서는 실행 검증기 래퍼 안의 `scripts/check.py`를 테스트 러너로 바꿉니다.

## 문제 해결

**가드가 발동하지 않습니다.** 훅의 capability 값을 확인하십시오. 소유는 도구 이름만이 아니라 설치한 기능 제공업체 파일에서
옵니다. 기준 셸 제공업체가 `octofs:shell`을 소유하는지 확인하고, 규칙이나 제공업체 선택을 바꾼 뒤 다시 시작하십시오. 기능
소유가 없는 도구는 가드 대상과 일치할 수 없습니다.

**샌드박스 시험이 쓰기를 허용합니다.** 시작 상태를 읽고, 프로젝트가 허용 임시·데이터 디렉터리 안이 아니라 홈 디렉터리 바로
아래인지 확인하십시오. 미지원이나 강제되지 않는 Landlock을 보호로 여기지 마십시오. 프로브는 성공적으로 만든 파일만 제거합니다.

**검증기가 결과 파일을 남기지 않습니다.** 실행 비트를 확인하고 프로젝트 루트에서 시작하십시오. 생성 실패는 `/loglevel debug`로
로그를 높여 확인합니다. 스크립트 경로는 인수가 있는 셸 문자열이 아니라 실행 파일 이름입니다.

**실패 테스트가 답을 바꾸지 않습니다.** 검증기 피드백은 0이 아닌 종료와 비어 있지 않은 stdout이 필요하며 inbox로 옵니다. 실패를
처리하도록 새 요청을 보내고 독립 테스트를 다시 실행하십시오. 검증기 시간 초과는 300초이며, 시간 초과 자체는 수정 피드백을 주입하지
않습니다.

## 함께 보기

- [가드레일](../usage/18-guardrails.ko.md)
- [CLI 레퍼런스](../reference/01-cli-reference.ko.md)
- [Tap 시스템](../integration/04-tap-system.ko.md)
- [로컬 도구](../usage/17-local-tools.ko.md)
