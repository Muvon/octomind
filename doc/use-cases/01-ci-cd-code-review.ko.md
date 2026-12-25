# CI/CD 파이프라인의 자동 AI 코드 리뷰

CI 파이프라인에 Octomind 리뷰를 추가하는 가이드입니다. stdin 프롬프트, 구조화된 리뷰 결과, pull request용 셸 게이트를
다룹니다.

## 시작하기

[설치 가이드](../usage/01-installation.ko.md)로 Octomind를 설치하고, CI 러너에서 `git`과 `jq`를 사용할 수 있게 하십시오.
로컬에서 인증한 뒤 발급된 `OCTOHUB_API_KEY`를 CI 비밀 관리자에 저장합니다.

```bash
octomind login
```

로그인 출력은 키가 든 파일을 보여 줍니다. 기본 제공 메인 모델은 `octohub:auto`이며, 비밀을 러너 환경에
`OCTOHUB_API_KEY`로 주입하십시오. `run`은 위치 인수로 역할이나 tap 태그만 받고, 프롬프트는 stdin에서 옵니다.

## 출력 형식 선택

스크립트를 쓰기 전에 다음 두 가지를 알아 두십시오.

1. **`--format plain`은 스크립트가 아니라 사람이 읽기 위한 출력입니다.** assistant 답은 `─────` 수평선으로 감싸고 기본적으로 마크다운
   렌더하며, 출력 환경이 지원하면 터미널 스타일을 적용합니다. `jq`의 입력이 아닙니다.
2. **`--format jsonl`이 스크립트가 파싱할 수 있는 출력입니다.** 타입 태그가 있는 JSON 객체를 줄당 하나씩 *스트림*으로 냅니다.
   `assistant`, `cost`, (일어나면) `thinking`, `tool_use`, `tool_result`, `status`입니다. 단일 JSON 객체가 아닙니다.
   모델의 답을 얻으려면 스트림에서 `assistant` 줄을 걸러내십시오.

> **구조화 출력:** `octomind run --schema <PATH>`는 JSON Schema를 로드하며 해석한 모델이 스키마 제한 출력을 지원해야 합니다. 전송은 여전히 `--format jsonl`이 정합니다. 모델 응답은 JSONL 스트림의 `assistant` 이벤트에 나타납니다. 엄격한 스키마 강제는 제공업체에 요청합니다.

> **에이전트 참고:** 아래 명령은 tap 에이전트 `developer`를 사용합니다. 내장 기본 tap `muvon/tap`으로 제공되며, 처음 사용할 때 클론하고 이후에는 백그라운드에서 새로 고칩니다. [Tap 시스템](../integration/04-tap-system.ko.md)을 참고하십시오.

### 기본: stdin에서 리뷰

pull request head를 체크아웃하고 대상 브랜치를 가져오십시오. 예는 `origin/main`을 씁니다. 대상 ref가 다르면 바꾸십시오.
shallow 체크아웃에서는 Git이 공통 조상을 찾을 만큼 기록을 가져오십시오. `git diff origin/main...HEAD`의 점 세 개는 그
조상을 `HEAD`와 비교하므로 대상 브랜치에만 한 변경은 리뷰에서 빠집니다.

비대화형 모드에서 Octomind는 **전체** 메시지를 stdin의 단일 스트림으로 읽습니다. 파이프와 here-string(`<<<`)을 결합하지
마십시오. 하나만 stdin에 도달하고 다른 하나는 조용히 버려집니다. diff를 포함한 전체 프롬프트를 만들어 한 번 파이프하십시오.

```bash
# Feed the prompt + diff to Octomind and print a human-readable review
diff=$(git diff origin/main...HEAD) &&
  printf 'Review this diff for bugs and security issues. Cite files and lines.\n\n%s' "$diff" \
    | octomind run developer --format plain
```

`--format plain` 출력은 틀이 씌워지고 터미널 스타일이 있을 수 있어, 로그를 읽는 사람에게는 괜찮습니다. 답을 프로그램으로
추출할 때는 JSONL을 쓰십시오.

## 구조화 리뷰 설정

스키마 파일을 만들어 `--schema`로 넘기고 `--format jsonl`로 실행한 뒤, 스트림에서 마지막 `assistant` 페이로드를
꺼냅니다.

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["summary", "issues", "approval"],
  "properties": {
    "summary": {"type": "string"},
    "issues": {
      "type": "array",
      "items": {
        "type": "object",
        "additionalProperties": false,
        "required": ["file", "line", "severity", "description"],
        "properties": {
          "file": {"type": "string"},
          "line": {"type": "integer", "minimum": 0},
          "severity": {"type": "string", "enum": ["error", "warning", "info"]},
          "description": {"type": "string"}
        }
      }
    },
    "approval": {"type": "string", "enum": ["approve", "request_changes"]}
  }
}
```

저장소 루트에 `review-schema.json`으로 저장합니다. 다음 스크립트를 `ci-review.sh`로 저장합니다.

```bash
#!/bin/bash
# ci-review.sh
set -euo pipefail

diff=$(git diff origin/main...HEAD)

# Run non-interactively. jsonl is a stream of type-tagged objects, one per line.
stream=$(printf 'Review this diff for issues. Return the requested structured review.\n\n%s' "$diff" \
  | octomind run developer --schema review-schema.json --format jsonl)

# Assistant events contain complete responses. Select the last one and fail on missing/invalid JSON.
review=$(printf '%s\n' "$stream" | jq -esc '
  [.[] | select(.type == "assistant") | .content] | last | fromjson
  | if (.approval == "approve" or .approval == "request_changes") and (.issues | type == "array")
    then . else error("missing review fields") end
  | if all(.issues[]; type == "object" and (.severity | . == "error" or . == "warning" or . == "info"))
    then . else error("missing or invalid issue severity") end')

# Read the checked fields used by this gate.
approval=$(echo "$review" | jq -r '.approval')
errors=$(echo "$review" | jq '[.issues[] | select(.severity == "error")] | length')

echo "Review: $approval ($errors errors)"

if [ "$approval" = "request_changes" ] || [ "$errors" -gt 0 ]; then
  echo "$review" | jq '.issues[]'
  exit 1
fi
```

## CI 게이트 실행

저장소 루트에서 스크립트를 실행합니다. 스크립트가 0이 아닌 상태로 종료하면 CI job이 실패하도록 설정하십시오.

```bash
bash ci-review.sh
```

변경 요청이나 severity `error` 문제가 있으면 1로 종료합니다. `set -euo pipefail`은 명령, 제공업체, JSON 파싱 실패도 job
실패로 만듭니다. 사람용 `--format plain` 리뷰만으로는 결과에 게이트를 걸 수 없습니다.

여러 단계 리뷰는 [커스텀 개발 워크플로](03-custom-development-workflow.ko.md)를 참고하십시오.

## 깨끗한 CI 로그

CI 출력을 깔끔하게 유지하려면:

- 비대화형 모드(파이프 stdin의 `--format plain`/`jsonl`)는 스피너나 애니메이션을 보이지 않습니다. 대화형 터미널에서만
  나타납니다.
- 정보 로그를 억제하려면 설정에서 `log_level = "none"`(또는 `octomind config --log-level none`)을 설정하십시오.
- `--sandbox` 플래그(또는 설정의 `sandbox = true`)로 파일 시스템 쓰기를 제한합니다. OS 정책은 작업 트리와 샌드박스 구현이
  설명하는 플랫폼별 상태/임시 경로를 허용합니다. Octomind는 파이프한 diff만이 아니라 설정한 파일·셸 도구를 쓸 수 있습니다.

```bash
octomind config --log-level none
printf 'Review the current checkout for bugs. Do not edit files.\n' \
  | octomind run developer --sandbox --format jsonl
```

샌드박스는 지원하는 Linux/macOS에서 쓰기를 제한하며, 체크아웃뿐 아니라 상태 경로도 허용합니다. 체크아웃을 읽기 전용으로
만들지는 않습니다. 미지원 플랫폼은 경고하고 쓰기 제한 없이 계속합니다. Linux도 Landlock을 쓸 수 없으면 강제 없이 계속할 수
있습니다.

## 자주 묻는 질문

- **stdin이 왜 비어 보이나요?** 비어 있지 않은 프롬프트를 파이프하십시오. diff는 비어 있을 수 있으므로 바뀐 파일이 없어도
  지시문을 넣으십시오. 터미널 stdin의 `--format`은 데몬 모드가 아니면 실패합니다.
- **`jq`가 왜 실패하나요?** JSONL은 스트림으로 파싱하고, 마지막 `assistant` 응답을 고른 뒤 `content`를 파싱하십시오.
  별도 assistant 응답을 이어 붙이거나 틀이 있는 plain 출력을 `jq`에 넣지 마십시오.
- **스키마 요청이 왜 실패하나요?** 해석한 모델이 구조화 출력을 지원해야 하고 제공업체가 스키마를 받아야 합니다.
  `--schema`는 파일에서 JSON 객체를 읽으며 plain 전송을 JSONL로 바꾸지 않습니다.

## 함께 보기

- [설정 레퍼런스](../reference/03-config-reference.ko.md)
- [Tap 시스템](../integration/04-tap-system.ko.md)
- [커스텀 개발 워크플로](03-custom-development-workflow.ko.md)
