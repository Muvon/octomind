# “완료”를 받아들이기 전에 결과 확인

완료 검토와 실행 가능한 확인을 설정해, 에이전트 결과를 받기 전에 요청한 변경이 실제로 작동해야 “완료”가 되게 합니다.

## 문제

버그를 고치라고 요청해 완료 메시지를 받았는데, 테스트를 직접 돌려 보니 버그가 그대로입니다. 작업이 길수록 더 어렵습니다. 에이전트가
요구를 놓치거나 큰 로그의 실패를 지나칩니다. 요청에 묶인 완료 검토와 실제 파일을 확인하는 테스트 러너가 필요합니다.

## 설정할 것

- Besydr 플러그인이 제공하는 완료 확인, 계획 관리자, 과대 일반 텍스트 도구 결과의 응축. 새 설정은 플러그인을 기본으로
  나열합니다. [Besydr 플러그인](../usage/14-supervisor.ko.md)와 [Besydr의 mechanics](https://besydr.com/docs/mechanics)를
  참고하십시오.
- 테스트 스위트를 실행하는 [턴 후 가드레일 검증기](../usage/18-guardrails.ko.md).
- 명시적으로 설정한 [MCP 서버](../usage/07-mcp-tools.ko.md)가 있는 [로컬 역할](../usage/06-roles.ko.md).

## 전제 조건

macOS나 Linux, Unix 셸, Python 3.11 이상을 쓰십시오. 설치한 바이너리, 로그인, Python을 확인합니다.

```bash
octomind --version
octomind login
python3 --version
```

[자체 설치 안내](https://github.com/muvon/octofs#installation)에 따라 Octofs를 설치합니다. 여기서 쓰는 `shell`과
`view` 도구를 제공합니다. 실행 파일을 확인하고 찾은 경로를 환경에 두십시오. MCP 설정은 이 사용자 공급 값을
`{{ENV:TUTORIAL_OCTOFS}}`로 읽습니다.

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

## 단계

### 1. 실패하는 프로젝트 만들기

애플리케이션은 이름과 성을 공백 하나로 이어야 합니다. 초기 구현은 그 공백을 빠뜨립니다. 테스트 스위트에는 전체 이름과 단일 이름
사례가 있습니다. 이 assertion을 유지하면서 애플리케이션을 바꾸도록 에이전트에게 권한을 줍니다.

```bash
mkdir "$HOME/octomind-done-demo"
cd "$HOME/octomind-done-demo"
mkdir -p .agents/validators
cat > names.py <<'EOF'
def full_name(first, last):
    return first + last
EOF
cat > test_names.py <<'EOF'
import unittest
from names import full_name

class NameTests(unittest.TestCase):
    def test_full_name(self):
        self.assertEqual(full_name("Ada", "Lovelace"), "Ada Lovelace")

    def test_single_name(self):
        self.assertEqual(full_name("Ada", ""), "Ada")

if __name__ == "__main__":
    unittest.main()
EOF
python3 -m unittest -v
```

### 2. Besydr 연결 확인

Octomind에는 더 이상 내장 supervisor가 없습니다. Besydr 플러그인이 완료 확인, 계획 관리자, 응축을 합니다. 새 설정이 나열하므로
여기서 켤 것은 없습니다. 일반 로그인을 유지한 채 별도 설정을 생성하고 플러그인이 나열되는지 확인합니다.

```bash
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
grep besydr .octomind-config/config.toml
```

`besydr` 항목에 `enabled = false`가 없어야 합니다. `besydr` 프로그램이 설치돼 있지 않으면 Octomind가 처음 사용할 때
내려받습니다. Besydr는 `octomind login`이 저장한 Octomind 허브 키를 읽으므로 키를 설정하지 않습니다.

Besydr 자체 설정 파일에서 완료 확인(`[gate]`), 계획 관리자(`[plan]`), 응축(`[condense]`)은 기본으로 켜져 있습니다.
[Besydr 설정](https://besydr.com/docs/configuration)을 참고하십시오. Besydr는 기본으로 세션의 교훈도 보관합니다. 이 연습을
교훈 저장소에 남기지 않으려면 거기서 `[learning] enabled = false`를 설정하십시오.

`.octomind-config/90-completion.toml`을 저장합니다. 아래 완전한 테이블은 생성 기본값과 병합합니다. 이 역할은 설치한 Octofs
서버만 명시적으로 씁니다. 개발 tap이나 추가 서버 설치가 필요 없습니다.

```toml
auto_capabilities = false

[[roles]]
name = "completion"
system = "Complete the requested change and report observed verification. Preserve test assertions."
welcome = "Completion exercise ready."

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

### 3. 독립 턴 후 테스트 러너 추가

검증기는 JSON 페이로드를 소비하고 실제 테스트 스위트를 실행해 종료 코드와 출력을 저장합니다. 실패하면 비어 있지 않은 stdout을 내고
0이 아닌 코드로 종료해 Octomind가 `<validation>` 메시지를 대기열에 넣게 합니다. 조건 없는 검증기는 시도한 셸 호출을 성공한
테스트 실행으로 착각하지 않습니다.

```bash
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
run = subprocess.run([sys.executable, "-m", "unittest", "-v"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("validation.json").write_text(json.dumps({"exit_code": run.returncode, "output": output}, indent=2))
if run.returncode:
    print("The project test suite failed. Fix names.py without weakening test_names.py.")
    print(output or "The test process returned no output.")
    sys.exit(1)
EOF
chmod +x .agents/validators/tests
```

`.agents/guardrails.toml`을 저장합니다. 이 검증기는 `[skills].auto_validation`과 독립이며 정확히 `completion`
역할의 모든 assistant 턴 후에 실행합니다.

```toml
[[validator]]
name = "name-tests"
roles = ["completion"]
script = ".agents/validators/tests"
```

### 4. 검증기가 초기 버그를 잡는지 확인

빈 JSON 객체로 실행 파일을 직접 호출합니다. 이 스크립트는 페이로드 필드가 필요 없습니다. 실패 피드백을 출력하고 상태 1을 반환해야
합니다. 저장 JSON의 `exit_code`는 0이 아니어야 합니다.

```bash
printf '{}\n' | .agents/validators/tests
cat validation.json
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind config --validate
```

### 5. 에이전트에 관찰 가능한 완료 계약 주기

설정한 역할을 시작하고 사용 가능한 도구를 확인합니다. Besydr의 완료 확인은 대상 완료 주장을 요청과 기록 증거에 비교합니다. 빠진 항목
목록과 함께 에이전트를 되돌려 보내거나 턴을 미검증으로 남길 수 있습니다. 모델이 쓴 모든 완료 문장이 통과 스위트를 뜻한다고
약속하지 않습니다.

```bash
octomind run completion
```

아래 세 줄 문장을 요청 하나로 보내십시오. 셸 도구가 파일을 편집할 수 있으며 편집 도구는 필요 없습니다. 응답 후 `/plan`으로
Besydr가 유지하는 계획을, `/info`로 Besydr의 행을 봅니다. 작은 수정은 계획이 없는 것이 정상일 수 있습니다. `/plan`은
계획을 표시할 뿐 만들지 않습니다.

```text
/mcp full
Fix names.py so full_name joins nonempty names with one space. Preserve every assertion in test_names.py.
You may edit names.py and run python3 -m unittest -v. Run that command after the final edit.
Report its exit status and the two tested cases. Do not claim success from source inspection alone.
/plan
/info
```

### 6. 완료를 받기 전에 저장 확인 검토

턴이 끝나기를 기다리십시오. 가드레일 검증기는 최종 assistant 메시지 후에 실행해 실패 피드백을 다음 요청의 대기열에 넣습니다.
완료 확인의 판정을 테스트 스위트 판정으로 동기 변환하지 않습니다. 저장 결과가 실패면 에이전트에게 명시적으로 처리를 요청하십시오.

완료 확인의 품질은 사용하는 모델에 달려 있으며, 코드 리뷰를 대신하지 않습니다. 명시적 테스트 요구와 검증기가 이 연습에서 더 강한 런타임 요구 사항이 됩니다.

```text
Read validation.json with view. If its exit_code is nonzero, fix names.py and rerun python3 -m unittest -v.
Report the observed result and leave any remaining failure explicit.
/exit
```

### 7. 큰 진단 결과 시험

반복 상태 줄과 실패 표시 하나가 있는 로그를 만듭니다. 이 픽스처는 Besydr의 기본 응축 임계값인 추정 5,000 토큰을 훨씬 넘지만
기본 강제 도구 결과 상한보다는 작습니다.

```bash
python3 - <<'PY'
from pathlib import Path
lines = [f"status {i}: unrelated background item completed" for i in range(1000)]
lines.insert(300, "FAILURE MARKER: worker-17 missed its deadline")
Path("diagnostic.log").write_text("\n".join(lines) + "\n")
PY
octomind run completion
```

Besydr가 응축 후보를 갖도록 전체 출력을 요청합니다. 응축에는 파일을 읽을 수 있는 에이전트가 필요합니다(이 역할에는 `view`가
있음). Besydr는 먼저 전체 원본을 저장하고 줄인 결과에 경로를 적습니다. 필요한 줄은 그대로 유지합니다. 전부 유지할 수도 있으며,
후보라고 출력이 줄어든다는 보장은 없습니다.

```text
/loglevel debug
Use shell to run cat diagnostic.log. Identify the failure marker and report its worker name.
If the result is condensed and you need omitted context, use view on the supplied spill-file path.
/info
/loglevel info
/exit
```

## 작동 확인

스위트를 직접 실행하고 검증기의 독립 결과를 확인합니다. 두 테스트가 통과하고 저장 `exit_code`가 `0`이어야 합니다. 진단
요청의 올바른 답은 `worker-17`을 지목합니다.

```bash
python3 -m unittest -v
python3 -c 'import json; r=json.load(open("validation.json")); print(r["exit_code"]); print(r["output"])'
```

## 응용

- 의존 작업에는 별도 인수 조건을 가진 구현, 호환성 갱신, 검증을 요청하십시오. Besydr가 계획이 유용한지 정하며, 요청 사이에
  `/plan`으로 확인합니다.
- Besydr 설정 파일의 `condense.tokens_threshold`나 `condense.adaptive`를 바꾼 뒤, 파일을 읽도록 Besydr 서버를 다시
  시작하십시오.
- CI에서는 수정 프롬프트를 `octomind run completion --format plain`에 파이프한 뒤, 다음 CI 단계에서 `python3 -m unittest -v`를
  실행하십시오. 테스트 프로세스의 종료 코드를 인수 신호로 쓰십시오.

## 문제 해결

**에이전트는 완료했다는데 검증이 실패합니다.** `validation.json`을 읽고 실패를 다음 요청으로 되돌려 보내십시오. 완료 확인
재시도는 제한되며(턴당 최대 3회), 턴 후 피드백은 표시한 답을 철회하지 않습니다. 독립 테스트를 유지하십시오.

**계획이 나타나지 않습니다.** 계획은 예외적이며 Besydr 소유입니다. 테스트 두 개짜리 수정은 계획이 없을 수 있습니다. 계획 생성
슬래시 명령을 지어내지 말고 `/info`의 Besydr 행과 설정의 `[plan] enabled`를 확인하십시오.

**아무것도 응축되지 않습니다.** Besydr 설정의 `condense.tokens_threshold`(기본 `5000`), 실제 결과 크기, `view`
가용성을 확인하십시오. 대상 일반 텍스트 결과만 좁힙니다. 응축기 호출 실패나 전체 유지 결정은 그대로 둡니다.

**검증기가 실행되지 않습니다.** 역할 이름, 프로젝트 작업 디렉터리, 실행 비트를 확인하십시오. 생성 오류는 `/loglevel debug`를
쓰십시오. 가드레일 파싱 실패는 직접 작성한 규칙을 버립니다. 메인 설정 검증 성공은 `.agents/guardrails.toml`을 검증하지 않습니다.

## 함께 보기

- [Besydr 플러그인](../usage/14-supervisor.ko.md)
- [Besydr mechanics](https://besydr.com/docs/mechanics)
- [가드레일](../usage/18-guardrails.ko.md)
- [역할](../usage/06-roles.ko.md)
- [MCP 도구](../usage/07-mcp-tools.ko.md)
