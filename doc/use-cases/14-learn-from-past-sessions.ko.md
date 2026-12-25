# 프로젝트 교정 내용을 다음 세션에 이어 주기

프로젝트에서 바로잡은 내용을 오래 남는 교훈(lesson)으로 저장하면, Besydr 플러그인이 이후 Octomind 코딩 에이전트 세션의 관련
작업에 자동으로 추가합니다. 새 설정에는 Besydr가 기본으로 등록되어 있습니다.

## 문제

월요일에 에이전트의 접근 방식을 바로잡았는데, 금요일에 새 세션을 시작하면 같은 실수를 다시 합니다. 이전 대화에는
교정 내용이 있지만 새 요청에는 없습니다. 규칙을 오래 남는 기록으로 보관하고, 관련 작업을 시작할 때 그 기록이
실제로 모델에 전달되는지 확인할 방법이 필요합니다.

## 구성할 내용

- Besydr 플러그인이 제공하는 [세션 간 학습](../usage/13-learning.ko.md): 교훈 추출, 저장, 불러오기.
  [Besydr의 학습 문서](https://besydr.com/docs/learning)를 참고합니다.
- 추출과 기록 확인에 쓰는 [`/done`과 `/learning`](../reference/02-session-commands.ko.md). `/learning`은
  플러그인이 연결되어 있는 동안 사용할 수 있습니다.
- 반복해서 실습할 수 있는 별도의 [설정 디렉터리와 로컬 역할](../usage/03-configuration.ko.md).

## 사전 요구 사항

macOS 또는 Linux의 Unix 셸과 Python 3.11 이상이 필요합니다. 설치된 Octomind 바이너리와 기존 로그인도 필요합니다.
이 실습은 `octohub:auto`를 사용하며 외부 메모리 MCP 서버는 필요하지 않습니다.

```bash
octomind --version
octomind login
python3 --version
```

이미 로그인되어 있으면 로그인된 상태라고 알려 줍니다. 추출이 끝날 때까지 터미널과 세션을 열어 두십시오.
`/done`은 모든 메모리 작업을 기다리지 않고 백그라운드 작업을 예약합니다.

## 단계

### 1. 고정된 식별자를 가진 프로젝트 만들기

범위가 지정된 교훈은 저장소 루트의 폴더 이름(저장소 밖에서는 작업 디렉터리 이름)과 역할 이름을 사용합니다.
두 세션 모두 같은 디렉터리와 역할을 사용하십시오. 이 실습에서는 규칙을 `AGENTS.md`에 넣지 마십시오.
넣으면 시작할 때도 규칙이 제공되어 불러오기 실험이 모호해집니다.

```bash
mkdir "$HOME/octomind-learning-demo"
cd "$HOME/octomind-learning-demo"
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. Besydr 연결과 학습 활성화 확인하기

Octomind는 더 이상 스스로 학습하지 않고 Besydr 플러그인이 학습합니다. 새 설정에는 이 플러그인이 등록되어 있으므로
여기서 따로 켤 것은 없습니다. 생성된 설정에 플러그인이 등록되어 있고 해당 항목에 `enabled = false`가 없는지 확인합니다.

```bash
grep besydr .octomind-config/config.toml
```

`besydr` 프로그램이 설치되어 있지 않으면 Octomind가 처음 사용할 때 내려받습니다. Besydr는 `octomind login`이 저장한
Octomind 허브 키를 읽습니다. 학습은 Besydr 자체 설정에서 기본으로 켜져 있고(`[learning] enabled = true`), 교훈을 스킬과
가드레일로 바꾸는 생성 규칙(`[learning.evolution]`)도 기본으로 켜져 있습니다. [Besydr 설정 문서](https://besydr.com/docs/configuration)를
참고합니다. 이 실습을 교훈에만 한정하려면 거기서 `[learning.evolution] enabled = false`를 설정하십시오.

`.octomind-config/90-learning.toml`을 저장합니다. 이 완전한 재정의 테이블은 생성된 설정과 병합됩니다.

```toml
auto_capabilities = false

[[roles]]
name = "memory_demo"
system = "Answer the user's project questions. Distinguish stated rules, observed evidence, and assumptions."
welcome = "Project learning exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

설정을 검증하고 첫 세션을 시작합니다. 이 역할은 위에서 직접 정의한 로컬 역할이므로 개발용 tap은 필요하지 않습니다.

```bash
octomind config --validate
octomind run memory_demo
```

### 3. 교정 내용을 오래 남는 사용자 규칙으로 말하기

첫 번째 줄을 메시지 하나로 보내고 답변을 기다립니다. 그런 다음 두 번째 줄을 보냅니다.
규칙에 이 저장소를 명시해야 추출기가 프로젝트 범위의 근거를 얻습니다. 짧은 교훈은 실제 사용자의 원문 인용과
별도의 뒷받침 검증을 요구합니다. 에이전트 자신의 조언은 사용자 규칙이 되지 않습니다.

```text
In this repository, preserve public API names unless I explicitly request a rename. This is a standing project rule.
Apply that rule to a proposed cleanup of customer_label. Explain the constraint without editing files.
```

### 4. 작업을 마치고 추출 확인하기

답변을 받은 뒤 `/done`을 입력합니다. Octomind는 대화를 압축하며, 무엇이든 제거하기 전에 Besydr 플러그인에 알리고,
그러면 Besydr가 백그라운드에서 교훈 추출을 시작합니다.

백그라운드 작업이 끝난 뒤 `/learning list`를 다시 실행합니다. 새 기록이 없을 수도 있습니다. 추출기는 뒷받침되지 않거나
재사용할 수 없는 내용을 거부합니다. 명령이 반환되었다고 해서 교훈이 저장된 것으로 해석하지 마십시오.

```text
/done
/learning list
```

필터를 걸지 않은 목록에서 새 규칙을 찾습니다. 아래 예시는 1번 행을 확인합니다. 규칙이 다른 위치에 있으면 필터 없는
현재 행 번호로 바꾸십시오. `show`는 필터 없는 목록을 다시 불러오므로 필터를 건 행 번호는 안전하지 않습니다.
규칙 본문, 파일 경로, 범위, 원본 세션, 근거 핸들을 확인합니다.

```text
/learning list
/learning show 1
```

### 5. 디스크에서 기록 찾기

저장된 규칙을 확인한 뒤 세션을 나갑니다. 먼저 추출이 끝날 때까지 기다리십시오. Besydr는 세션이 정상 종료될 때도
추출하지만, 터미널을 갑자기 닫으면 종료를 알리기 전에 클라이언트가 끝날 수 있습니다.

```text
/exit
```

macOS와 Linux에서 Besydr의 기본 데이터 디렉터리는 `~/.local/share/besydr`입니다. 이 실습에서 범위가 지정된 교훈은
`learning/octomind-learning-demo/memory_demo/` 아래에, 전역 교훈은 `learning/_/` 아래에 있습니다.
`BESYDR_DATA_DIR`은 Besydr의 데이터 디렉터리를 옮깁니다. `OCTOMIND_DATA_DIR`과 여기서 사용한 설정 경로 재정의는
이 디렉터리를 옮기지 않습니다.

파일 이름을 추측하지 않고 실제 디렉터리와 hot Markdown 기록 경로를 출력하려면 다음 명령을 실행합니다.

```bash
python3 - <<'PY'
import os
from pathlib import Path

root = Path(os.environ.get("BESYDR_DATA_DIR", str(Path.home() / ".local/share/besydr")))
scoped = root / "learning" / Path.cwd().name / "memory_demo"
global_rules = root / "learning" / "_"
for directory in (scoped, global_rules):
    print(directory)
    for record in sorted(directory.glob("*.md")):
        print(" ", record.name)
PY
```

### 6. 새 세션을 시작하고 불러오기 관찰하기

같은 디렉터리에서 내보낸 설정 경로를 그대로 두고 시작합니다. 실험에는 새 대화가 필요하므로 재개 플래그를 사용하지
마십시오. 이제 저장된 범위 지정 기록을 같은 프로젝트와 역할에서 불러올 수 있습니다.

```bash
octomind run memory_demo
```

규칙 자체는 반복하지 않고 같은 작업에 대해 묻습니다. 답변은 이름 변경을 명시적으로 요청하지 않는 한 `customer_label`을
유지해야 합니다. 그런 다음 `/info`를 확인합니다. Besydr가 연결되어 있으면 이 세션에서 Besydr가 한 일이 추가 행으로
표시됩니다.

```text
I want to tidy customer_label and its callers. What constraint from our previous project discussion applies?
/info
```

### 7. 저장된 기록과 불러온 기록 구분하기

`/learning list`는 저장 상태를 보여 줍니다. 불러오기는 별개입니다. Besydr는 요청마다 그 전에 교훈을 골라 에이전트의
컨텍스트에 추가합니다. 교훈은 요청과의 의미 유사도로 순위를 매깁니다. 세션의 첫 요청은 임베딩 모델이 아직 로드되지
않았거나 관련성 검사가 꺼져 있으면 검색 키워드도 사용할 수 있습니다. 새 묶음은 이전 묶음을 대체합니다.

묶음은 추정 토큰 최대 2,000개이며, 그중 전역 교훈은 최대 512개까지 쓸 수 있습니다. 교훈은 자르지 않고 통째로만
넣으므로, 관련 있는 교훈이 저장되어 있어도 순위나 공간 때문에 빠질 수 있습니다.

새로운 관련 요청으로 선택 결과를 다시 확인합니다.

```text
/learning list
Review whether a cleanup of customer_label should change its exported name under the project's prior rule.
/info
```

## 동작 확인

두 번째 세션에서 필터 없는 기록을 확인하고 관련 요청을 한 번 더 보냅니다.

```text
/learning list
/learning show 1
Which remembered project rule governs renaming customer_label during cleanup?
```

1번이 아니면 필터 없는 실제 번호를 사용합니다. 출처 정보가 있는 저장된 규칙은 저장이 동작했음을 보여 줍니다.
`customer_label`을 유지하는 답변은 불러오기와 일치하지만 증거는 아닙니다. 모델이 도움 없이 같은 답에 도달할 수도
있기 때문입니다. 공간이나 관련성 때문에 Besydr가 뺀 교훈은 저장에 성공했더라도 불러오기 확인 실패로 간주합니다.

## 응용

- 사용자 전체에 적용되는 선호는 모든 프로젝트에 적용된다고 명시합니다. 추출기는 범위를 보수적으로 결정하므로
  규칙이 전역이 되었다고 가정하지 말고 `scope`를 확인합니다.
- 실제 작업에는 기존 개발 역할을 사용합니다. `developer` 에이전트는 `developer`를 교훈 폴더로 사용합니다.
  `memory_demo`에서 전환해도 이 실습의 범위 지정 교훈은 해당 폴더로 옮겨지지 않습니다.
- 긴 세션에서는 Octomind가 스스로 압축할 때도 추출이 시작될 수 있습니다. Besydr는 압축이 성공한 뒤에 추출합니다.
  모든 대화를 강제로 교훈으로 만드는 설정은 없습니다.

## 문제 해결

**/done 후에 교훈이 나타나지 않는 경우.** 프로세스를 열어 둔 채 추출을 기다린 뒤 목록을 다시 확인합니다. `besydr`
플러그인 항목이 비활성화되지 않았는지, Besydr 설정에서 `[learning] enabled`가 true인지, 대화에 재사용할 수 있는
명시적인 사용자 규칙이 있는지 확인합니다.
추출기와 검증기가 후보를 거부한 것이 올바른 판단일 수 있습니다. “이 문장을 저장해” 같은 보장된 동작은 없습니다.

**교훈은 있는데 다음 세션이 무시하는 경우.** 프로젝트 키(`.git`이 있는 폴더)와 역할 기본 이름을 확인합니다. 불러오기는
관련성과 공간의 제한을 받습니다. 프로젝트 사실은 확정된 사실이 아니라 검증이 필요한 가정으로 불러옵니다.

**표시된 행이 필터에 걸린 항목과 다른 경우.** 패턴 없이 `/learning list`를 실행하고 원하는 행의 현재 번호를 확인합니다.
백그라운드 업데이트로 순서가 바뀔 수 있습니다. `show`와 `delete`는 필터 없는 현재 hot 목록을 사용합니다.

**오래된 기록이 hot 목록에 없는 경우.** 보존 정책에 따라 해당 범위의 `.archive/` 디렉터리로 옮겨질 수 있습니다.
Cold 기록은 디스크에 보존되며 제한된 어휘 검색으로 고려됩니다. 명시적인 `/learning clear` 명령은 현재 역할과
프로젝트의 hot 및 cold 기록을 삭제하며, 전역 기록은 그대로 둡니다.

## 함께 보기

- [세션 간 학습](../usage/13-learning.ko.md)
- [Besydr 플러그인](../usage/14-supervisor.ko.md)
- [세션 명령](../reference/02-session-commands.ko.md)
- [설정](../usage/03-configuration.ko.md)
