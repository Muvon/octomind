# 세션 간 학습: 세션을 넘는 에이전트 메모리

세션 간 학습은 에이전트에게 준 교정과 규칙을 교훈으로 저장하고, 이후 요청에 맞는 것을 컨텍스트에 추가합니다. Octomind는
더 이상 직접 하지 않습니다. Besydr 플러그인이 제공합니다. 이 페이지는 얻는 방법, 끄는 방법, 설정이 옮겨진 곳을 설명합니다.

## 출처

Besydr는 Octomind가 플러그인으로 실행하는 별도 프로그램입니다. 새 설정은 루트 키 `plugins`에 나열하며, 설치되어 있지
않으면 Octomind가 처음 사용할 때 내려받습니다. Octomind가 플러그인을 나열·시작하는 방식과 실패 시 동작은
[Supervisor](14-supervisor.ko.md)를 참고하십시오.

학습은 Besydr에서 기본으로 켜져 있습니다. 저장하는 것, 교훈의 추출·recall·폐기 방식, 확인 방법은 Besydr 자체 페이지가
다룹니다.

- [Learning](https://besydr.com/docs/learning): 교훈 종류, 범위, 저장, recall, 보존, 생성 규칙.
- [Configuration](https://besydr.com/docs/configuration): `[learning]`과 `[learning.evolution]` 설정.

## 명령

Besydr를 연결하면 플러그인이 세션에 `/learning`을 등록하며 하위 명령은 `list`, `show`, `delete`, `clear`,
`evolution`입니다. 위 Besydr 페이지에 나열되어 있습니다. 플러그인이 없으면 Octomind에는 `/learning` 명령이 없고, 숨겨진
`octomind distill` 명령은 사라졌습니다.

추출은 여전히 세션을 따릅니다. `/done`이 Octomind에 대화 압축을 요청하고, Octomind는 내용을 압축해 덜어내기 전에
플러그인에 알립니다.

## 끄기

학습만 끄려면 Besydr 설정 파일에 `[learning] enabled = false`를 설정합니다. Besydr 전체를 끄려면 `config.toml`의
`plugins` 항목에 `enabled = false`를 설정하거나 항목을 제거합니다. 플러그인이 없으면 Octomind는 세션 간에 스스로
아무것도 보관하지 않습니다.

## 설정이 옮겨진 곳

`[supervisor.learning]` 테이블은 설정 버전 32부터 `config.toml`에서 사라졌습니다. Octomind는 설정을 업그레이드할 때
제거한 테이블을 그대로 `config.toml`이 있는 폴더의 `besydr-carry/supervisor.toml`에 저장합니다. Besydr는 첫 실행에서
그 파일을 한 번 읽어 해당 설정을 자체 설정 파일로 가져갑니다.

Octomind가 이전에 배운 교훈은 Besydr가 첫 실행에서 가져옵니다. 이후 교훈은 Besydr의 데이터 디렉터리에 있습니다.

## 함께 보기

- [Supervisor](14-supervisor.ko.md)
- [스킬](15-skills.ko.md)
- [가드레일](18-guardrails.ko.md)
- [세션 명령](../reference/02-session-commands.ko.md)
- [설정 레퍼런스](../reference/03-config-reference.ko.md)
