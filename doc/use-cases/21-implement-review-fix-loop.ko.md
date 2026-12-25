# 리뷰를 통과할 때까지 변경 수정

변경이 리뷰를 통과할 때까지 구현, 독립적인 리뷰, 수정을 정해진 횟수 안에서 반복하는 유한 루프를 만듭니다.

## 문제

에이전트에게 변경 구현을 요청했는데, 리뷰에서 빠진 사례를 발견해 피드백을 다른 프롬프트에 복사해야 합니다. 두 번째 수정이 새 결함을
들일 수 있습니다. 구현, 독립 리뷰, 수정 패스가 유한한 정지 지점을 가진 명시 경로를 따르기를 원합니다.

## 설정할 것

- 조건 간선과 `max_transitions`가 있는 [그래프 워크플로](../usage/09-workflows.ko.md).
- 같은 파일의 편집과 리뷰를 위한 [별도 역할](../usage/06-roles.ko.md).
- Octofs가 공급하는 [외부 MCP 도구](../usage/07-mcp-tools.ko.md).
- 판정마다 확인하는 [JSONL 출력](../usage/11-structured-output.ko.md).

## 전제 조건

macOS나 Linux의 Bash를 쓰십시오. Python 3과
[자체 설치 안내로 Octofs](https://github.com/Muvon/octofs#installation)를 설치합니다. Octofs가 파일 시스템·셸 도구를
공급하며 Octomind는 내장 도구로 제공하지 않습니다.

```bash
bash --version
python3 --version
octofs --version
octofs mcp --help
octomind --version
octomind login
```

로그인 확인은 `already signed in`을 보고해야 합니다. 아니면 브라우저 흐름을 완료하십시오. 워크플로는 `octohub:auto`를
씁니다. 이 연습은 새 디렉터리에서 실행하십시오. 구현·수정 단계가 거기에 Python 모듈을 씁니다.

## 단계

### 1. 연습을 만들고 Octofs 실행 파일 식별

서버 명령은 필수 환경 변수를 씁니다. 설치 경로를 가정하지 않고 설치한 실행 파일을 해석합니다. 나머지 명령을 위해 이 터미널을 열어
두십시오.

```bash
mkdir review-loop-demo
cd review-loop-demo
export TUTORIAL_OCTOFS_BIN="$(command -v octofs)"
test -x "$TUTORIAL_OCTOFS_BIN"
octomind config --show
```

### 2. 서버와 역할 둘 등록

macOS/Linux에서 이 완전한 설정 추가를 `~/.local/share/octomind/config/tutorial-review-loop.toml`로 저장합니다. 데이터나
설정 경로를 재정의했으면 활성 기본 설정 옆에 저장하십시오. `mcp` 인수는
[문서화한 Octofs stdio 진입점](https://github.com/Muvon/octofs#quick-start)입니다.

```toml
[[roles]]
name = "tutorial-implement"
system = """
Implement the supplied request in the current directory using the available
tools. Read existing files first. Change only slug.py. Never change tests.
Run python3 -m unittest -v test_slug.py and report its actual result.
Do not claim a successful check unless you ran it successfully.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view", "tutorial-fs:text_edit", "tutorial-fs:shell"]

[[roles]]
name = "tutorial-review"
system = """
Review the actual current files against the supplied request. Use view to
read them. You cannot execute tests: distinguish source inspection from
reported test results. Follow the requested output format. For reviews,
return actionable issues, or exactly NO ISSUES. For evaluation, use PASS or FIX.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view"]

[[mcp.servers]]
name = "tutorial-fs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS_BIN}}"
args = ["mcp"]
timeout_seconds = 60
tools = ["view", "text_edit", "shell"]
```

### 3. 동작 확인 저장

`test_slug.py`를 `review-loop-demo/`에 저장합니다. 구현은 ASCII 문자를 소문자로 하고, ASCII 영숫자가 아닌 연속
문자를 하이픈 하나로 바꾸며, 앞뒤 하이픈을 제거해야 합니다.

```python
import unittest
from slug import slugify

class SlugTests(unittest.TestCase):
    def test_words(self):
        self.assertEqual(slugify("Hello World"), "hello-world")

    def test_punctuation(self):
        self.assertEqual(slugify("  Ship...It!! "), "ship-it")

    def test_empty(self):
        self.assertEqual(slugify(""), "")
        self.assertEqual(slugify(" !!! "), "")

    def test_digits_and_non_ascii(self):
        self.assertEqual(slugify("Release 42"), "release-42")
        self.assertEqual(slugify("café"), "caf")

if __name__ == "__main__":
    unittest.main()
```

### 4. 제한된 그래프 저장

`review-loop.toml`을 `review-loop-demo/`에 저장합니다. 모든 말단 단계는 새 세션을 씁니다. 리뷰어는 방문마다 현재 worktree를
읽으므로 앞 구현 요약에 기대지 않고 수정이 보입니다.

```toml
name = "slug-review-loop"
entry = "implement"
max_transitions = 12
max_cost = 3.0

[[steps]]
name = "implement"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Implement and test this request:\n{{input}}"

[[steps]]
name = "reviews"
parallel = true
min_success = 2
max_parallel = 2

[[steps.run]]
name = "correctness"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review correctness against:\n{{input}}"

[[steps.run]]
name = "edge_cases"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review boundary cases and unnecessary complexity:\n{{input}}"

[[steps]]
name = "verdict"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = """
Evaluate both reviews against the request. If both report NO ISSUES and
neither has an actionable concern, return exactly PASS with no other text.
Otherwise return FIX followed by every valid actionable issue. Never include
a standalone PASS line in a rejection.
Request: {{input}}
Reviews: {{reviews}}
"""

[[steps]]
name = "fix"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Apply valid review issues and rerun the tests.\nRequest: {{input}}\nVerdict: {{verdict}}"

[[edges]]
from = "implement"
to = "reviews"

[[edges]]
from = "reviews"
to = "verdict"

[[edges]]
from = "verdict"
to = "$end"
when = { matches = "(?m)^PASS\\s*$" }

[[edges]]
from = "verdict"
to = "fix"

[[edges]]
from = "fix"
to = "reviews"
```

### 5. 경로 검증과 도구 접근 확인

한 단계의 간선(단계 사이의 경로)은 파일 순서로 검사합니다. 첫 일치가 우선하며 마지막 무조건 간선은 반드시 두어야 하는 대체 경로입니다. `when.output`이 없으면 방금 완료한
노드, 여기서는 `verdict`를 검사합니다.

템플릿의 `(?m)^PASS\s*$`는 긴 거부 안이라도 답 어디서든 단독 `PASS` 줄에 일치합니다. 대소문자를 구분하며 판정의 뜻을
이해하지 못합니다. 그래서 평가자 프롬프트가 거부 때 `PASS` 줄을 금지합니다. `contains`와 `matches`를 둘 다 지정하면 어느 한쪽만 맞아도 그 간선을 선택합니다. AND가 아닙니다.

계획에 graph 모드, 진입 `implement`, 조건 종료, `fix` 대체가 나오는지 확인합니다.

```bash
octomind config --validate
octomind workflow review-loop.toml --dry-run
octomind run tutorial-review
```

활성 도구를 확인합니다. `tutorial-fs`에서 리뷰어는 `view`만 보아야 합니다. 그런 다음 확인 세션을 종료합니다.

```text
/mcp full
/exit
```

### 6. 구현·리뷰 순환 실행

카운터는 반복 방문을 포함한 최상위 노드 실행을 셉니다. 첫 통과 성공은 방문 세 번(`implement`, `reviews`, `verdict`)이
듭니다. 수정 순환마다 셋이 늘어납니다. 병렬 리뷰어는 각자 모델 호출을 하지만 그래프 노드 하나로 셉니다. 한도를 다 쓰면 리뷰 승인이 아니라 오류로 종료합니다.

모든 자식이 같은 파일을 보도록 `review-loop-demo/`에서 실행합니다. 비용 임계값은 진행 중 요청의 엄격한 상한이 아니라 완료 작업 후
확인합니다.

```bash
printf '%s\n' \
  'Create slug.py exporting slugify(text). Lowercase ASCII letters; replace runs outside a-z and 0-9' \
  'with one hyphen; trim edge hyphens. Use only the standard library. Preserve test_slug.py.' \
  | octomind workflow review-loop.toml --format jsonl > review.jsonl
```

## 작동 확인

독립 확인을 실행합니다. 통과 테스트 넷과 `OK`를 기대한 뒤 마지막 평가자 답을 확인합니다. 아래 정확한 `PASS` 검사는 워크플로
템플릿의 여러 줄 정규식보다 엄격합니다.

```bash
python3 -m unittest -v test_slug.py && python3 - <<'PY'
import json
from pathlib import Path
with Path("review.jsonl").open(encoding="utf-8") as stream:
    events = [json.loads(line) for line in stream]
verdicts = [e["content"] for e in events if e["type"] == "assistant" and e["step"] == "verdict"]
if not verdicts or verdicts[-1].strip() != "PASS":
    raise SystemExit(f"Expected a final PASS verdict, got {verdicts!r}")
if events[-1]["type"] != "cost":
    raise SystemExit("Missing final cost event")
print(f"Accepted after {len(verdicts)} evaluation(s)")
PY
```

## 응용

- **전체 답 판정 요구.** 간선 패턴을 TOML literal 문자열 `'\APASS\s*\z'`로 인코딩한 `\APASS\s*\z`로 바꾸십시오. Rust
  정규식의 절대 앵커는 다른 문장에 박힌 `PASS` 줄의 일치를 막습니다.
- **수정 순환 하나 허용.** `max_transitions`를 `6`으로 하십시오. 첫 통과 노드 셋과 수정 한 번의 셋입니다. 여섯 번째 노드가
  여전히 다른 fix로 라우팅하면 워크플로가 실패합니다.
- **저장소 확인 사용.** 허용 편집 범위와 정확한 테스트 명령을 포함해 역할, 요청, 리뷰어 프롬프트를 함께 바꾸십시오. 리뷰어의 파일
  접근은 편집자 도구와 분리하십시오.

## 문제 해결

**서버가 시작되지 않습니다.** 워크플로를 실행하는 터미널에서 `TUTORIAL_OCTOFS_BIN`을 다시 export하고
`test -x "$TUTORIAL_OCTOFS_BIN"`으로 확인하십시오. `{{ENV:TUTORIAL_OCTOFS_BIN}}` 자리표시자는 비어 있지 않은 실행
경로로 해석해야 합니다.

**그래프가 한도에 도달합니다.** 저장 판정을 읽고 반복 문제를 고친 뒤 다시 실행하십시오. 한도를 올리면 작업은 더 허용되지만 진전이 보장되지는 않습니다. 실패 전에 쓴 파일은 디렉터리에 남습니다.

**그래프가 PASS를 담은 거부를 승인합니다.** 전체 답 정규식 변형을 쓰고 전체 판정을 확인하십시오. 일치는 텍스트 기반이며 주변 문장이
일치 줄과 모순되는지 추론할 수 없습니다.

**에이전트는 테스트 통과라는데 확인이 실패합니다.** 로컬 테스트 명령을 관찰 결과로 삼으십시오. `slug.py`와 도구 출력을 확인하고,
모델 판정이나 워크플로 성공 종료를 테스트 실행과 동일시하지 마십시오.

## 함께 보기

- [워크플로](../usage/09-workflows.ko.md)
- [역할](../usage/06-roles.ko.md)
- [MCP 도구](../usage/07-mcp-tools.ko.md)
- [구조화 출력](../usage/11-structured-output.ko.md)
