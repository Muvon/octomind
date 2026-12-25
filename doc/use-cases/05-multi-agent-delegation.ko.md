# tap 역할에 작업 위임

조정자에게 orchestration 서버와 `orchestration:tap` 도구를 허용하면 설치한 역할을 백그라운드에서 실행하고 답을 읽을 수
있습니다.

설치한 역할을 시작하려면 `tap`을 호출합니다.

```json
{"action": "run", "prompt": "Audit src/auth/ for security bugs. Do not edit files. Return file:line evidence and concrete failure scenarios."}
```

Octomind는 프롬프트를 가장 맞는 설치 에이전트에 매칭해 시작하고, 답에 일치한 `role`과 `title`을 알려 줍니다. 맞는 에이전트가
없으면 `run`은 아무것도 시작하지 않고 가장 가까운 것을 나열하는 오류를 반환합니다. 사용자나 지침이 역할을 지정하면 그 정확한
이름을 `role`에 바로 넘기십시오. 제안에 있을 필요는 없으며, Tap은 요청 역할을 시작하거나 할 수 없는 이유를 보고합니다.

`run`은 백그라운드로 시작하고 ID를 반환합니다. 끝나면 결과가 ID와 역할 라벨이 붙은 새 메시지로 세션에 도착합니다.
다음 인수로 확인, 메시지 전송, 재개, 중지합니다.

```json
{"action": "list"}
```

에이전트 실행 중에는 다음 가능한 턴에 전달할 후속을 보내십시오. 현재 턴 작업을 계속하면서 같은 대화에서 대기 메시지를
받습니다.

```json
{"action": "send", "session": "RUN_ID", "prompt": "Also check cancellation and report any uncovered races."}
```

끝난 뒤에는 `run`으로 재개합니다.

```json
{"action": "run", "session": "RUN_ID", "prompt": "Recheck the highest-severity finding and report the evidence."}
```

```json
{"action": "stop", "session": "RUN_ID"}
```

`orchestration` 기능을 선언한 에이전트는 자신의 사본을 시작할 수 있습니다. `role`에 자기 이름을 넣거나, 다른 에이전트에
도달할 수 없으면 `role`을 생략합니다. 파일을 바꾸지 않고 정찰·리뷰하는 읽기 전용 사본은 `"readonly": true`를 더하십시오.
쓰기 가능한 사본 여러 개는 겹치지 않는 파일에서 동시에 실행할 수 있습니다. 사본은 추가 사본을 시작할 수 없습니다.

`list`는 설치 역할 카탈로그가 아니라 현재 세션의 실행을 나열합니다. 후속에서 `session`을 빼면 새 에이전트를 시작합니다.
아직 실행 중인 tap 재개는 busy 오류를 반환합니다.

매칭에는 로컬 임베딩 모델이 준비되어 있어야 하며, 실패하면 `run`이 오류를 반환합니다. 모호한 프롬프트는 어느
에이전트와도 일치하지 않을 수 있습니다. `capability` action은 다릅니다. 프롬프트에 필요한 도구를 켤 뿐 에이전트를
시작하지 않습니다. 일치하는 것이 없으면 오류 대신 빈 목록을 반환합니다.

```json
{"action": "capability", "prompt": "I need to search the project's source code."}
```

## 한 세션용 전문가 만들기

```json
{"action":"create","name":"summary","description":"Summarize supplied notes","system":"Return three bullets grounded in the notes.","tools":[]}
```

`create`는 `<namespace>:<name>` 형식의 태그를 반환합니다. 기본 tap 역할은 자기 네임스페이스에, 로컬 설정 역할은
`personal` 네임스페이스에 만듭니다. 변형, 사본, 읽기 전용 실행은 역할을 만들 수 없습니다.

반환 태그를 `{"action":"run","role":"RETURNED_TAG","prompt":"Summarize these notes: …"}`로 실행합니다.
역할은 만든 세션 전용입니다. 도구를 생략하면 도구가 없습니다. `tools`는 생성자가 지금 호출할 수 있는 도구를 지정합니다.
orchestration, runtime, local 서버의 도구와 `code`, `search_tools`, `context`는 허용할 수 없습니다. 선택적 `model`은
모델을 재정의합니다. 세션에서 같은 이름을 다시 만들면 정의를 대체합니다.

personal tap은 Octomind가 소유하는 `<data dir>/personal-tap/`의 로컬 폴더입니다. Git 클론이 아니며 Git에서 업데이트하지
않습니다. 저장한 역할은 그 안의 `agents/<namespace>/<name>.toml`에 있습니다.

이후 세션에도 유지하려면 personal tap에 저장합니다. 승인 프롬프트는 없습니다:
`{"action":"persist","role":"RETURNED_TAG"}`.
이후 세션은 저장한 역할을 찾아 `run`이 매칭하고 `role`로 지정할 수 있습니다. 다시 저장하면 이전 저장을 덮어씁니다. 다른
tap이 그 태그를 제공하면 거부합니다.

저장한 역할은 만들 때의 고정 도구 목록을 유지합니다. 프롬프트나 도구를 바꾸려면 같은 이름으로 다시 만든 뒤 다시
persist하십시오. personal tap에 이미 저장한 이름도 다시 만들 수 있으며, 다시 저장하기 전까지 세션 사본을 씁니다.

저장한 역할을 삭제하려면 `{"action":"unpersist","role":"RETURNED_TAG"}`를 쓰십시오. 자기 네임스페이스의 역할만 삭제할 수
있습니다.

workdir과 읽기 전용 모드는 정의가 아니라 실행에 속합니다.

## 함께 보기

- [MCP 도구](../usage/07-mcp-tools.ko.md)
- [Tap 시스템](../integration/04-tap-system.ko.md)
- [역할](../usage/06-roles.ko.md)
- [커스텀 개발 워크플로](03-custom-development-workflow.ko.md)
- [이벤트 기반 웹훅](02-event-driven-agent.ko.md)
