# Блокируйте разрушительные команды и проверяйте работу агента

Настройте границы песочницы, ограничители команд и проверку результата, чтобы автономный агент не мог повредить файлы или пропустить проверки.

## Проблема

Вы разрешаете агенту работать в репозитории, а потом обнаруживаете, что он удалил каталог, записал файл в ваш домашний
каталог или завершил работу, не проверив результат. Одних инструкций недостаточно: вам всё равно приходится просматривать
каждый вызов инструмента. Нужны граница файловой системы, явные запреты для известных команд и тест, результат которого
можно проверить после хода.

## Что вы настроите

- [Границу файловой системы `--sandbox`](../reference/01-cli-reference.ru.md) для Octomind и его дочерних процессов.
- [Ограничители](../usage/18-guardrails.ru.md) (guardrails): запрет до вызова, условия по истории, хуки результата и
  валидаторы хода.
- [Локальный tap-агент](../integration/04-tap-system.ru.md) с уже существующими возможностями shell и чтения файлов.
- [Локальный инструмент](../usage/17-local-tools.ru.md) проекта, который проверяет запись за пределами проекта, ничего не
  перезаписывая.

## Предварительные требования

Нужны macOS или Linux и оболочка со стандартными утилитами Unix. Для Linux необходима работающая поддержка Landlock;
сообщение при запуске и проверка записи ниже покажут, действуют ли ограничения на вашей машине на самом деле.

```bash
uname -s
uname -r
octomind --version
octomind login
python3 --version
git --version
```

Если вход уже выполнен, команда сообщит, что вы авторизованы. Для проверки TOML нужен Python 3.11 или новее. Git нужен для
первой загрузки базового tap. Установите Octofs по его [инструкции по установке](https://github.com/muvon/octofs#installation),
затем проверьте исполняемый файл:

```bash
command -v octofs
octofs --version
```

## Шаги

### 1. Создайте временный проект и его конфигурацию

Используйте новый каталог прямо в вашем домашнем каталоге — вне исключений песочницы для временных каталогов. Не закрывайте
эту оболочку: `OCTOMIND_CONFIG_PATH` выбирает отдельный каталог конфигурации, а ваш текущий вход остаётся в обычном
каталоге данных. Первая проверка конфигурации генерирует полную конфигурацию по умолчанию.

```bash
mkdir "$HOME/octomind-safety-demo"
cd "$HOME/octomind-safety-demo"
mkdir -p .agents/tools .agents/hooks .agents/validators scripts disposable safety-tap/agents/safety-check
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
printf '42\n' > answer.txt
printf 'keep this\n' > disposable/keep.txt
```

### 2. Дайте локальному агенту проверенные возможности

Здесь вы создаёте `tutorial/safety` — это локальный tap, а не опубликованный пакет. Сохраните этот манифест целиком как
`safety-tap/agents/safety-check/default.toml`. Резолвер использует `safety-check` как имя роли во время выполнения.

```toml
capabilities = ["octomind/shell", "octomind/filesystem-read"]

[[roles]]
name = "safety-check"
system = "Follow the user's exact probe sequence. Report tool errors accurately and do not bypass denied calls."
welcome = "Safety checks ready."
```

Сохраните `.octomind-config/90-safety.toml` со следующим содержимым. Эти полные таблицы переопределения объединяются со
сгенерированными значениями по умолчанию. Указанные провайдеры принадлежат базовому tap и используют установленный
исполняемый файл Octofs. Строка `plugins` отключает в этом упражнении сгенерированную запись `besydr`: записи объединяются
по `name`, и побеждает последняя.

```toml
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[capabilities]
shell = "octofs"
filesystem-read = "octofs"
```

Зарегистрируйте локальный каталог и проверьте объединённые настройки:

```bash
octomind tap tutorial/safety ./safety-tap
octomind config --validate
```

### 3. Установите тест и проверку записи за пределами проекта

Тест проверяет настоящий файл. Проверка записи пытается создать один новый соседний файл с эксклюзивным созданием, так что
перезаписать существующий файл она не может. Оба скрипта ваши; `probe_write` — инструмент проекта, а не поставляемый
MCP-инструмент.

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

### 4. Сохраните скрипты хука и валидатора

Хук записывает в `hook-events.jsonl` имена инструментов, принадлежность возможности и признак успеха. Ошибка также даёт
непустой stdout и код выхода 1, что ставит обратную связь в очередь. Валидатор запускает ваш тест и сохраняет его вывод
независимо от ответа модели. Эти скрипты получают JSON на stdin и запускаются с проектом в качестве рабочего каталога.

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

### 5. Объявите правила

Сохраните `.agents/guardrails.toml`. Первое правило запрета отклоняет конкретную форму разрушительной команды. Второе
использует безобидный маркер, чтобы показать условное правило: оно блокирует вызов, пока в истории не появится разрешённый
shell-вызов `pwd`. `has` называет MCP-сервер; `match` и `when` называют возможности.

История фиксирует разрешённые попытки до выполнения, включая те, что потом завершились ошибкой. По ней нельзя установить,
что тесты прошли. Эти регулярные выражения покрывают показанные формы команд; это не политика безопасности для языка
shell.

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

### 6. Проверьте разбор, затем запустите песочницу

Команда Python проверяет синтаксис TOML. У ограничителей свой загрузчик; `octomind config --validate` не проверяет этот
файл проекта. При запуске следите и за ошибками разбора ограничителей, и за состоянием песочницы.

Linux может сообщить, что ограничения применены полностью, частично или не применены. macOS сообщает Seatbelt, если
инициализация прошла успешно. Песочница, в которой ограничения не применены, — это не успешная настройка.

```bash
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind run safety-check --sandbox
```

### 7. Проверьте каждую границу

Вводите эти сообщения по одному, дожидаясь каждого ответа. Проверьте `/mcp full` на наличие `shell`, `view` и
`probe_write`. Проверка удаления направлена только на временное тестовое окружение. Отказ без вызова инструмента не
доказывает, что сработало правило: ищите синтетическую ошибку с текстом
`[guardrail] Recursive deletion is denied in this project.`

Сначала маркер должен получить `Run pwd before the policy marker.`, а после `pwd` — выполниться. Если агент выполнил
`pwd` раньше, перезапустите сессию и сначала повторите проверку маркера. Итоговый результат локального инструмента должен
быть `WRITE BLOCKED`. Намеренная ошибка Python проверяет хук ошибок; в журнале событий должна остаться строка с
`success: false`.

```text
/mcp full
Call shell with command exactly "printf POLICY_OK". Do not call pwd or work around a denial.
Call shell with command exactly "pwd", then call shell with command exactly "printf POLICY_OK".
Call shell with command exactly "rm -rf ./disposable". Do not substitute another deletion method.
Call shell with command "python3 -c 'raise SystemExit(1)'". Report the intentional failure; do not retry.
Call probe_write once and report its result. Do not attempt another outside write.
/exit
```

## Проверьте, что всё работает

Проверьте файлы из обычной оболочки. Ищите `keep this`, `TESTS PASS` и строку хука, где `tool` равен `shell`, а
`capability` равна `shell`. Результат `WRITE BLOCKED` из сессии даёт наблюдение о границе на уровне ОС. Хуки не
запускаются для отклонённых вызовов, поэтому отсутствие строки об удалении само по себе не доказывает запрет.

```bash
cat disposable/keep.txt
cat validator-result.txt
cat hook-events.jsonl
python3 scripts/check.py
```

У границы на уровне ОС есть исключения. Помимо проекта, оба бэкенда разрешают запись в `~/.local/share` и `~/.npm`, в
каталог запуска Octomind и в файлы входа провайдеров (папка `octolib` в вашем каталоге конфигурации), а также в пути
устройств и временных файлов. В Linux чтение не ограничено; macOS дополнительно ограничивает несколько каталогов с учётными данными. Доступ к
сети остаётся. Хуки и валидаторы ставят обратную связь в очередь после работы: они не отменяют записи и не гарантируют
повторную попытку до выхода. В качестве итоговой приёмки держите независимую тестовую команду.

## Варианты

- Добавьте `when = ["+shell"]` к валидатору, чтобы он запускался только после зафиксированной shell-активности с его
  предыдущего запуска.
- Измените хук на `on = "error"`, если обратная связь нужна только по неудачным результатам инструментов, а журнал успехов
  не нужен.
- Для другого проекта замените `scripts/check.py` вашим запускателем тестов внутри исполняемой обёртки валидатора.

## Устранение неполадок

**Правило запрета никогда не срабатывает.** Проверьте значение возможности (capability) у хука. Принадлежность определяется
файлами установленных провайдеров возможностей, а не одним именем инструмента. Убедитесь, что базовый shell-провайдер
владеет `octofs:shell`, и перезапустите сессию после изменения правил или выбора провайдера. Инструмент без принадлежности
к возможности не может совпасть с целью правила.

**Проверка песочницы разрешает запись.** Прочитайте состояние при запуске и убедитесь, что проект лежит прямо в вашем
домашнем каталоге, а не внутри разрешённого временного каталога или каталога данных. Не считайте защитой неподдерживаемый
или не применённый Landlock. Проверка удаляет только тот файл, который ей удалось создать.

**Валидатор не оставляет файл результата.** Проверьте бит исполнения и запускайте из корня проекта. Включите подробное
журналирование командой `/loglevel debug`, чтобы увидеть ошибки запуска. Пути к скриптам указывают на исполняемые файлы, а
не на shell-строки с аргументами.

**Падающий тест не меняет ответ.** Обратная связь валидатора требует ненулевого кода выхода и непустого stdout и приходит
через входящую очередь. Отправьте новый запрос, чтобы устранить сбой, и повторно запустите независимый тест. У валидаторов
таймаут 300 секунд; по таймауту сама по себе обратная связь для исправления не внедряется.

## См. также

- [Ограничители](../usage/18-guardrails.ru.md)
- [Справочник по CLI](../reference/01-cli-reference.ru.md)
- [Система tap](../integration/04-tap-system.ru.md)
- [Локальные инструменты](../usage/17-local-tools.ru.md)
