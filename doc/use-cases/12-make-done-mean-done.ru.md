# Проверьте результат, прежде чем принимать «готово»

Настройте проверку завершения и исполняемые проверки, чтобы «готово» значило, что изменение действительно работает, прежде
чем вы примете результат агента.

## Проблема

Вы просите агента исправить баг, получаете сообщение о завершении, запускаете тесты сами — и обнаруживаете, что баг на
месте. Чем длиннее задача, тем сложнее: агент теряет требования или пропускает сбои в большом логе. Вам нужна проверка
завершения, привязанная к вашему запросу, и запуск тестов, который проверяет реальные файлы.

## Что вы настроите

- Проверку завершения, менеджер плана и сжатие слишком больших текстовых результатов инструментов — их обеспечивает
  плагин Besydr. Новая конфигурация подключает плагин по умолчанию; см. [Плагин Besydr](../usage/14-supervisor.ru.md) и
  [механику Besydr](https://besydr.com/docs/mechanics).
- [Валидатор ограничителей после хода](../usage/18-guardrails.ru.md), который запускает набор тестов.
- [Локальную роль](../usage/06-roles.ru.md) с явно настроенным [MCP-сервером](../usage/07-mcp-tools.ru.md).

## Предварительные требования

Нужны macOS или Linux, Unix-шелл и Python 3.11 или новее. Проверьте установленный бинарник, логин и Python:

```bash
octomind --version
octomind login
python3 --version
```

Установите Octofs по его [собственной инструкции](https://github.com/muvon/octofs#installation). Он предоставляет
инструменты `shell` и `view`, которые используются здесь. Проверьте исполняемый файл и сохраните найденный путь в
окружении; MCP-конфигурация берёт это пользовательское значение через `{{ENV:TUTORIAL_OCTOFS}}`.

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

## Шаги

### 1. Создайте проект с падающим тестом

Приложение должно соединять имя и фамилию одним пробелом. В начальной реализации этот пробел пропущен. В наборе тестов
есть случай с полным именем и случай с одним именем. Вы разрешите агенту менять приложение, сохраняя эти проверки.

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

### 2. Убедитесь, что Besydr подключён

В Octomind больше нет встроенного супервизора: проверку завершения, менеджер плана и сжатие выполняет плагин Besydr.
Новая конфигурация подключает его, так что здесь ничего включать не нужно. Сгенерируйте отдельную конфигурацию, сохранив
ваш обычный логин, и проверьте, что в ней есть плагин:

```bash
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
grep besydr .octomind-config/config.toml
```

В записи `besydr` не должно быть `enabled = false`. Если программа `besydr` не установлена, Octomind скачает её при
первом использовании. Besydr читает ключ хаба Octomind, который сохраняет `octomind login`, поэтому задавать ключ не нужно.

В собственном конфигурационном файле Besydr проверка завершения (`[gate]`), менеджер плана (`[plan]`) и сжатие
(`[condense]`) включены по умолчанию; см. [конфигурацию Besydr](https://besydr.com/docs/configuration). Besydr также по
умолчанию сохраняет уроки из сессий; задайте там `[learning] enabled = false`, если не хотите, чтобы это упражнение
попало в хранилище уроков.

Сохраните `.octomind-config/90-completion.toml`. Приведённые ниже таблицы целиком сливаются со сгенерированными
значениями по умолчанию. Эта роль явно использует только установленный сервер Octofs; ни dev-tap, ни установка
дополнительных серверов не нужны.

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

### 3. Добавьте независимый запуск тестов после хода

Валидатор получает свой JSON-пейлоад, запускает настоящий набор тестов и сохраняет код возврата и вывод. При сбое он
выводит непустой stdout и завершается с ненулевым кодом, чтобы Octomind поставил в очередь сообщение `<validation>`.
Безусловный валидатор не позволяет принять попытку вызвать шелл за успешный прогон тестов.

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

Сохраните `.agents/guardrails.toml`. Этот валидатор не зависит от `[skills].auto_validation` и запускается после каждого
хода ассистента для роли с точным именем `completion`.

```toml
[[validator]]
name = "name-tests"
roles = ["completion"]
script = ".agents/validators/tests"
```

### 4. Убедитесь, что валидатор ловит исходный баг

Вызовите исполняемый файл напрямую с пустым JSON-объектом; этому скрипту поля пейлоада не нужны. Он должен вывести
сообщение о сбое и вернуть статус 1. В сохранённом JSON должен быть ненулевой `exit_code`.

```bash
printf '{}\n' | .agents/validators/tests
cat validation.json
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind config --validate
```

### 5. Дайте агенту наблюдаемый контракт завершения

Запустите настроенную роль, затем посмотрите набор инструментов. Проверка завершения в Besydr сопоставляет подходящие
заявления о завершении с вашим запросом и записанными свидетельствами. Она может вернуть агента к работе со списком
пробелов или оставить ход непроверенным. Она не гарантирует, что любое написанное моделью предложение о завершении
означает прохождение набора тестов.

```bash
octomind run completion
```

Отправьте три строки ниже одним запросом. Шелл-инструмент умеет редактировать этот файл, отдельный инструмент
редактирования не нужен. После ответа выполните `/plan`, чтобы увидеть план, который ведёт Besydr, и `/info` — чтобы
увидеть строки Besydr. У небольшого исправления вполне может не быть плана. `/plan` показывает план, но не создаёт его.

```text
/mcp full
Fix names.py so full_name joins nonempty names with one space. Preserve every assertion in test_names.py.
You may edit names.py and run python3 -m unittest -v. Run that command after the final edit.
Report its exit status and the two tested cases. Do not claim success from source inspection alone.
/plan
/info
```

### 6. Проверьте сохранённый результат, прежде чем принимать завершение

Дождитесь окончания хода. Валидатор ограничителей запускается после последнего сообщения ассистента и ставит сообщение о
сбое в очередь для следующего запроса; он не превращает вердикт проверки завершения синхронно в вердикт набора тестов.
Если сохранённый результат показывает сбой, явно попросите агента его исправить.

Проверка завершения настолько хороша, насколько хороша её модель, и не заменяет ревью кода. Ваше явное требование
прогнать тесты и валидатор задают для этого упражнения более жёсткое требование времени выполнения.

```text
Read validation.json with view. If its exit_code is nonzero, fix names.py and rerun python3 -m unittest -v.
Report the observed result and leave any remaining failure explicit.
/exit
```

### 7. Попробуйте большой диагностический результат

Создайте лог с повторяющимися строками статуса и одним маркером сбоя. Этот файл сильно превышает порог сжатия Besydr по
умолчанию в 5 000 оценочных токенов, но остаётся ниже жёсткого лимита на результат инструмента по умолчанию.

```bash
python3 - <<'PY'
from pathlib import Path
lines = [f"status {i}: unrelated background item completed" for i in range(1000)]
lines.insert(300, "FAILURE MARKER: worker-17 missed its deadline")
Path("diagnostic.log").write_text("\n".join(lines) + "\n")
PY
octomind run completion
```

Запросите полный вывод, чтобы у Besydr появился кандидат на сжатие. Для сжатия нужен агент, который умеет читать файлы
(у этой роли есть `view`): Besydr сначала сохраняет полный оригинал и указывает его путь в сокращённом результате.
Нужные строки он оставляет дословно. Он может оставить всё как есть: кандидат не гарантирует, что вывод будет сокращён.

```text
/loglevel debug
Use shell to run cat diagnostic.log. Identify the failure marker and report its worker name.
If the result is condensed and you need omitted context, use view on the supplied spill-file path.
/info
/loglevel info
/exit
```

## Проверьте, что всё работает

Запустите набор тестов сами и посмотрите независимый результат валидатора. Оба теста должны пройти, а сохранённый
`exit_code` должен быть равен `0`. Правильный ответ на диагностический запрос называет `worker-17`.

```bash
python3 -m unittest -v
python3 -c 'import json; r=json.load(open("validation.json")); print(r["exit_code"]); print(r["output"])'
```

## Варианты

- Для зависимой работы запросите реализацию, обновление совместимости и проверку с раздельными условиями приёмки. Besydr
  сам решает, нужен ли план; просматривайте его через `/plan` между запросами.
- Измените `condense.tokens_threshold` или `condense.adaptive` в конфигурационном файле Besydr, затем перезапустите
  сервер Besydr, чтобы он перечитал файл.
- В CI передайте промпт для исправления в `octomind run completion --format plain` через конвейер, а следующим шагом CI
  запустите `python3 -m unittest -v`. Сигналом приёмки считайте код возврата процесса тестов.

## Устранение неполадок

**Агент говорит «готово», но валидация падает.** Прочитайте `validation.json` и отправьте найденный сбой следующим
запросом. Повторы проверки завершения ограничены (не более 3 проверок за ход), а обратная связь после хода не отзывает
уже показанный ответ. Оставьте независимый запуск тестов.

**План не появляется.** Планирование — исключение и находится в ведении Besydr. Исправление из двух тестов может
обойтись без плана. Посмотрите строки Besydr в `/info` и `[plan] enabled` в его конфигурации, а не придумывайте
слэш-команду для создания плана.

**Ничего не сжимается.** Проверьте `condense.tokens_threshold` в конфигурации Besydr (по умолчанию `5000`), фактический
размер результата и доступность `view`. Сужаются только подходящие текстовые результаты. Если вызов сжимателя завершился
ошибкой или принято решение сохранить результат целиком, он остаётся нетронутым.

**Валидатор не запускается.** Проверьте имя роли, рабочий каталог проекта и бит исполнения. Ошибки запуска покажет
`/loglevel debug`. При ошибках разбора ограничителей написанные вами правила отбрасываются, а успешная проверка основной
конфигурации не проверяет `.agents/guardrails.toml`.

## См. также

- [Плагин Besydr](../usage/14-supervisor.ru.md)
- [Механика Besydr](https://besydr.com/docs/mechanics)
- [Ограничители](../usage/18-guardrails.ru.md)
- [Роли](../usage/06-roles.ru.md)
- [MCP-инструменты](../usage/07-mcp-tools.ru.md)
