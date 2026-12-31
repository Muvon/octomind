# Supervisor: 완료 확인, 계획, 루프 알림은 이제 Besydr에서 옵니다

Octomind에는 더 이상 내장 supervisor가 없습니다. 완료 확인, 도구 호출 검사, 계획, 루프 알림, 교훈은 이제 Besydr
플러그인에서 옵니다. 설정 버전 31까지는 그 작업과 긴 도구 출력 응축이 Octomind의 일부였습니다. **Besydr**는 Octomind가
플러그인으로 실행하는 별도 프로그램입니다. 이 페이지는 Octomind가 플러그인을 나열·시작하는 방식, Octomind가 여전히 직접
하는 일, 이전 설정이 간 곳을 설명합니다.

## 플러그인이란

플러그인은 Octomind가 이벤트(세션 시작, 각 프롬프트, 도구 호출 전후, 턴 종료)를 보내고 답을 적용하는 프로그램입니다.
프로토콜은 [플러그인](../integration/05-plugins.ko.md)에 설명되어 있고 `src/plugins/`에 구현되어 있습니다. 새 설정이 나열하는
플러그인은 Besydr뿐입니다.

## Besydr가 하는 일

Besydr 자체 문서가 각 부분, 스위치, 한계를 설명합니다.

- [Mechanics](https://besydr.com/docs/mechanics): 완료 확인, 도구 허가, 큰 도구 출력 응축, 계획 관리자, 루프·진전 없음
  알림, 상시 규칙, `/info`의 추가 행.
- [Learning](https://besydr.com/docs/learning): 세션 간 교훈과 `/learning` 명령. [세션 간 학습](13-learning.ko.md)도
  참고하십시오.
- [Configuration](https://besydr.com/docs/configuration): 모델을 포함한 모든 Besydr 설정.

Besydr는 Octomind와 함께 무료이며 여기서는 라이선스가 필요 없습니다.

## Octomind가 플러그인을 나열하고 시작하는 방식

새 설정에는 루트 키 `plugins`에 항목 하나가 있습니다. 인라인 테이블이므로 키는 `config.toml`의 첫 `[table]` 헤더보다
위에 있습니다.

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

- `type = "stdio"`는 Octomind가 `besydr connect`를 시작해 표준 입출력으로 대화한다는 뜻입니다. 이 명령은 모든
  클라이언트가 공유하는 Besydr 서버에 합류하고, 실행 중이 아니면 시작합니다.
- `besydr` 프로그램이 설치되어 있지 않으면 Octomind가 처음 사용할 때 `install_manifest`가 지목한 서명 릴리스에서
  내려받습니다. 릴리스는 `install_key`로 서명해야 하며 아니면 설치하지 않습니다. Octomind는 프로그램을 스스로 업데이트하지
  않습니다.
- 제공업체 키: Besydr는 `octomind login`이 저장한 Octomind 허브 키를 읽으므로 로그인한 사용자는 설정할 것이 없습니다.
  이 로그인이 없으면 두 모델에 다른 제공업체와 키가 필요합니다. `octomind configure`를 실행해 제공업체를 고르고 Besydr에 관한 질문에 `y`로 답하십시오.
  그때까지 Besydr는 꺼져 있습니다. 모델 요청을 보내지 않으며, 세션을 시작할 때마다 빠진 것을 알려 줍니다.

버전 32 이전에 작성한 설정은 Octomind가 업그레이드할 때 이 항목을 받습니다. 이미 `besydr` 플러그인이 있으면 제외합니다.

## 끄기

`besydr` 항목에 `enabled = false`를 추가하거나 항목을 제거합니다. 그러면 Octomind는 일반 에이전트 루프로 실행합니다.
`supervisor.enabled` 스위치는 더 이상 없습니다. 나열하지 않았거나 `enabled = false`로 나열한 플러그인은 아무것도 받지
않습니다.

Besydr의 일부(예: 응축이나 학습)만 끄려면 Octomind가 아니라 Besydr 자체 설정 파일을 바꾸십시오.

## 플러그인 없이 Octomind가 하는 일

플러그인이 있든 없든 Octomind는 여전히 다음을 실행합니다.

- 에이전트 루프, 도구와 MCP 서버, 세션과 비용 회계
- `/done`을 포함한 긴 대화 압축
- `.agents/guardrails.toml`의 규칙([가드레일](18-guardrails.ko.md) 참고)
- 계획(`/plan`)의 저장과 표시. 에이전트에는 계획을 바꾸는 도구가 없으며 플러그인이 만들고 진행시킵니다
- 상태 줄: 에이전트는 각 응답을 상태를 보고하는 숨은 줄로 끝내고, Octomind가 표시 전에 읽고 제거합니다
- 폭주 도구 루프의 강제 중지: `max_identical_rounds`(기본 `10`)번 연속 도구 라운드가 마지막 새 결과 이후 이미 본 호출과
  결과를 반복하면, 반복 호출을 지목한 알림과 함께 턴을 끝냅니다. `0`은 중지를 끕니다. `config.toml`의 루트 키이며
  `-c max_identical_rounds=0`은 한 번의 실행에 설정합니다
- 요청이 어떤 스킬과 기능을 활성화하는지, 위임 작업을 어떤 에이전트가 받는지, 압축이 어떤 도구 결과를 요약하는지에 대한
  자체 규칙

Octomind는 스킬 활성화, 기능 활성화, 압축에 대해 플러그인에 판단을 요청할 수 있습니다. 답이 없으면 규칙의 결과가
유지됩니다. 자동 에이전트 매칭은 플러그인 판단을 요청하지 않습니다.
[플러그인: judge](../integration/05-plugins.ko.md#judge)를 참고하십시오.

플러그인이 없으면 완료 확인, 도구 허가 검사, 세션 간 학습, 도구 출력 응축, 계획 관리자가 없습니다.

## 플러그인이 작동하지 않을 때

플러그인이 이벤트에 답하지 않으면 Octomind는 그 답 없이 계속하고 알림을 대기열에 넣습니다. 바쁜 플러그인은 죽은 것으로
보지 않습니다. 답을 작업하는 동안 Octomind에 알리며 Octomind는 최대 한 시간 기다립니다. 이벤트 세 개가 연속으로 답이
없으면 플러그인을 30초 일시중지한 뒤 다음 이벤트로 다시 시도합니다. 실패할 때마다 일시중지가 두 배가 되며 최대
10분입니다. 답한 이벤트 하나가 끝내며 `plugin 'besydr' answers again` 알림이 나옵니다. 닫힌 연결은 다음 이벤트 전에 다시
엽니다. 아예 시작할 수 없는 플러그인은 그 세션에서 꺼지고 다음 세션이 다시 시도합니다.

Octomind는 이런 알림을 표준 오류에 출력하며, 표준 오류가 터미널이고 출력 형식이 `jsonl`이 아닐 때만 합니다. 일시중지했거나
시작할 수 없는 플러그인은 알림을 보여 주지 않는 곳에서도 보고합니다. `octomind run`은 `--format jsonl`이나 표준 오류를
파일로 보낸 경우에도 표준 오류에 알림을 오류로 출력하고, ACP와 WebSocket 서버는 로그 파일에 같은 줄을 씁니다. 세션은
플러그인이 다시 답할 때까지 플러그인 없이 계속됩니다.

## 이전 설정이 간 곳

설정 버전 32는 `config.toml`에서 `[supervisor]`(모든 하위 테이블 포함)와 `[decision]` 테이블을 제거했습니다. 그 설정은
이제 [Besydr 설정 페이지](https://besydr.com/docs/configuration)에 설명한 Besydr 설정 파일에 있습니다.

Octomind는 설정을 업그레이드할 때 제거한 테이블을 그대로 `config.toml`이 있는 폴더의
`besydr-carry/supervisor.toml`에 저장합니다. Besydr는 첫 실행에서 그 파일을 한 번 읽어 해당 설정을 자체 설정 파일로
가져갑니다. 같은 업그레이드에서 값 두 개가 더 옮겨집니다.

- `supervisor.max_identical_rounds`는 루트 키 `max_identical_rounds`가 됩니다.
- `supervisor.enabled = false`는 `besydr` 플러그인 항목의 `enabled = false`가 됩니다.

`-c supervisor.gate.enabled=false` 같은 명령줄 재정의는 더 이상 Octomind 설정을 지목하지 않습니다. `[decision]` 모델과
`octomind evaluate` 명령도 사라졌습니다. Octomind에는 자체 평가 모델이 없으며 Besydr가 판단에 답합니다.

Octomind가 이전에 배운 교훈은 Besydr가 첫 실행에서 가져옵니다.

## 함께 보기

- [세션 간 학습](13-learning.ko.md)
- [가드레일](18-guardrails.ko.md)
- [토큰 효율](16-token-efficiency.ko.md)
- [설정 레퍼런스](../reference/03-config-reference.ko.md)
