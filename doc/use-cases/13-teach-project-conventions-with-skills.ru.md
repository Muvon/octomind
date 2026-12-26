# Применяйте конвенции проекта, не повторяя их в каждой сессии

Оформите конвенции проекта как постоянные инструкции, переиспользуемые скиллы и исполняемые проверки, которые действуют
в каждой подходящей сессии.

## Проблема

Вы раз за разом исправляете одно и то же: имена вспомогательных функций написаны не в том стиле, доменный код
импортирует транспортные библиотеки, а агент называет правдоподобную реализацию законченной. Повторять правила в каждом
промпте долго, и пробелы всё равно остаются. Вам нужны постоянные инструкции проекта, скилл, который включается для
подходящей работы, и исполняемая проверка.

## Что вы настроите

- [Инструкции проекта в `AGENTS.md`](../usage/03-configuration.ru.md), которые загружаются при старте сессии.
- [Скилл в собственном пространстве имён с правилами активации по содержимому](../usage/15-skills.ru.md).
- [Локальный tap](../integration/04-tap-system.ru.md) (папка с агентами и скиллами, которую загружает Octomind) со скиллом и
  его валидатором — скриптом, проверяющим результат.
- [Просмотр и переключение через `/skill`](../reference/02-session-commands.ru.md).
- Явно настроенный [MCP-сервер](../usage/07-mcp-tools.ru.md) для чтения файлов и запуска команд.

## Предварительные требования

Нужны macOS или Linux, Unix-шелл и Python 3.11 или новее:

```bash
octomind --version
octomind login
python3 --version
```

Установите Octofs по его [инструкции](https://github.com/muvon/octofs#installation). Проверьте исполняемый файл и
экспортируйте найденный путь для значения конфигурации `{{ENV:TUTORIAL_OCTOFS}}`:

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

Удалённый пакет скиллов не нужен. Локальный tap и его скилл вы напишете ниже.

## Шаги

### 1. Создайте проект и постоянные инструкции

В тестовом проекте есть функция метки клиента, которая по ошибке сохраняет пробелы по краям. Границы проекта просты:
`domain.py` содержит чистые функции, а имена пишутся в snake_case.

```bash
mkdir "$HOME/octomind-conventions-demo"
cd "$HOME/octomind-conventions-demo"
mkdir -p project-tap/agents/conventions/skills/customer-domain
cat > domain.py <<'EOF'
def customer_label(customer_name):
    return customer_name
EOF
cat > AGENTS.md <<'EOF'
Keep domain.py independent of transport, database, and filesystem code.
Preserve the public customer_label(customer_name) function.
Change only domain.py for this exercise. Do not weaken check_conventions.py.
Run python3 check_conventions.py after your final edit and report its result.
EOF
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. Опишите конвенции исполняемой проверкой

Эта проверка просматривает имя каждой функции и каждый параметр, отклоняет импорты в доменном модуле и проверяет
поведение метки клиента. Она проверяет итоговый файл, поэтому одним лишь хорошо написанным финальным ответом её не
удовлетворить.

Первый запуск должен завершиться ошибкой, потому что `customer_label("  Ada  ")` возвращает строку с пробелами по краям.

```bash
cat > check_conventions.py <<'EOF'
import ast
from pathlib import Path
import re
import runpy
import sys

def check():
    tree = ast.parse(Path("domain.py").read_text())
    for node in ast.walk(tree):
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            raise ValueError("domain.py must remain import-free")
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.name):
                raise ValueError("function names must use snake_case")
        if isinstance(node, ast.arg):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.arg):
                raise ValueError("parameter names must use snake_case")
    namespace = runpy.run_path("domain.py")
    label = namespace["customer_label"]
    if label("  Ada  ") != "Ada":
        raise ValueError("customer_label must strip surrounding whitespace")
    if label(customer_name="Ada Lovelace") != "Ada Lovelace":
        raise ValueError("customer_label must preserve internal spaces")

try:
    check()
except Exception as error:
    print(f"CONVENTIONS FAIL: {error}")
    sys.exit(1)
print("CONVENTIONS PASS")
EOF
python3 check_conventions.py
```

### 3. Напишите скилл и правило его активации

Сохраните `project-tap/agents/conventions/skills/customer-domain/SKILL.md` с точно таким содержимым, как ниже. Имя
каталога и имя во frontmatter должны совпадать. Поля `name` и `description` обязательны.

Путь скилла привязывает его к пространству имён `conventions`, которое совпадает с именем локальной роли, создаваемой
далее. В скилле для tap опустите `domains:`. Две проверки в одной строке правила объединяются по И: файл `domain.py`
должен существовать, а новый запрос пользователя — содержать слово `customer`. Отдельные строки правил объединялись бы
по ИЛИ.

```markdown
---
name: customer-domain
description: Implement customer domain functions with the project's naming and dependency conventions.
rules:
  - file(domain.py) content(customer)
---
Keep domain.py import-free. Put transport and persistence work outside this module.
Use snake_case for every function name and parameter.
Preserve customer_label(customer_name); strip surrounding whitespace and keep internal spaces.
Read the current implementation before editing it.
Run python3 check_conventions.py after the final edit.
Report the observed result. Do not claim a check passed from reading its source.
```

Убедитесь, что по пути обнаружения сохранён непустой файл:

```bash
test -s project-tap/agents/conventions/skills/customer-domain/SKILL.md
```

### 4. Добавьте валидатор скилла внутрь tap

Сохраните скрипт командой ниже. Валидаторы скиллов получают `assistant` первым аргументом, а финальный текст ассистента
— на stdin. Этот валидатор считывает текст, а затем проверяет реальный проект.

Когда он завершается с ненулевым кодом и печатает ошибку в stderr (или в stdout, если stderr пуст), Octomind отправляет этот
текст обратно агенту на исправление. Код 0 сбрасывает счётчик сбоев скилла. `skill-validation.json` показывает, какая проверка
запускалась.

```bash
cat > project-tap/agents/conventions/skills/customer-domain/validate <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

sys.stdin.read()
run = subprocess.run([sys.executable, "check_conventions.py"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("skill-validation.json").write_text(
    json.dumps({"exit_code": run.returncode, "output": output}, indent=2)
)
if run.returncode:
    print(output or "The convention check failed without output.", file=sys.stderr)
    sys.exit(1)
EOF
chmod +x project-tap/agents/conventions/skills/customer-domain/validate
printf 'Proposed change.\n' | project-tap/agents/conventions/skills/customer-domain/validate assistant
```

### 5. Включите автоматическую активацию и валидацию

Сохраните `.octomind-config/90-conventions.toml`. Эта полная таблица `[skills]` включает оба механизма, задаёт таймаут
скрипта 60 секунд и лимит в три сбоя на скилл. Поле таймаута активации зарезервировано; показанное правило по файлу и
содержимому вычисляется внутри процесса.

```toml
auto_capabilities = false

[skills]
auto_activation = true
auto_validation = true
activation_timeout = 3
validation_timeout = 60
max_retries = 3

[[roles]]
name = "conventions"
system = "Follow project instructions and active skills. Make the requested change and verify the result."
welcome = "Convention exercise ready."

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

Зарегистрируйте `project-tap` как локальный tap под именем `tutorial/conventions`. Сейчас Octomind запускает валидаторы
только для скиллов из tap. Тот же скрипт в `.agents/skills` не запустится.

```bash
octomind tap tutorial/conventions ./project-tap
octomind config --validate
octomind run conventions
```

### 6. Проверьте автоматическую активацию и выполните исправление

Отправьте запрос одним сообщением. Для автоматической активации нужно не менее восьми непробельных символов, а этому
правилу нужно слово `customer`. Когда скилл активируется, его инструкции добавляются в контекст модели.

После ответа `/skill` должен показать `customer-domain` как активный. Найдите вывод инструмента проверки конвенций,
затем посмотрите сохранённый результат валидатора в разделе «Проверьте, что всё работает».

```text
/mcp full
Fix the customer label function so it strips surrounding whitespace and preserves internal spaces.
/skill
/exit
```

### 7. Проверьте ручную активацию в новой сессии

Запустите роль снова. Инструкции проекта из `AGENTS.md` загружаются независимо от активации скиллов.

```bash
octomind run conventions
```

Перед отправкой задачи включите именно этот скилл и выведите список. Ручная активация не вычисляет правила. В сессии
`conventions` используйте короткое имя, чтобы активировать скилл вместе с его валидатором. Повторное точно такое же
переключение выключает скилл. Вывод списка через `/skill` ничего не переключает.

```text
/skill customer-domain
/skill
Explain the active naming and dependency rules, then run python3 check_conventions.py without editing files.
/exit
```

## Проверьте, что всё работает

Запустите независимую проверку и посмотрите запись, которую оставил валидатор скилла. Ожидайте `CONVENTIONS PASS` и
сохранённый `exit_code`, равный `0`. Активная запись в `/skill` подтверждает загрузку; JSON-файл подтверждает, что
скрипт запускался.

```bash
python3 check_conventions.py
python3 -c 'import json; r=json.load(open("skill-validation.json")); print(r["exit_code"]); print(r["output"])'
```

## Варианты

- Для скиллов только с инструкциями используйте `.agents/skills/customer-domain/SKILL.md` и опустите валидатор. Скиллы
  проекта поддерживают автоматическую активацию через `domains: conventions` во frontmatter; автоматический поиск
  валидатора по-прежнему требует tap.
- Предзагрузите зарегистрированный скилл так: `OCTOMIND_SKILLS=customer-domain octomind run conventions`. Это пропускает
  правила активации и принимает точные имена скиллов через запятую.
- Замените проверку содержимого на `content(review)`, чтобы скилл включался по запросам на ревью, или добавьте вторую
  строку правила для другого триггера. Держите скилл tap в пространстве имён роли (тег до первого `:`).

## Устранение неполадок

**Скилл есть в списке, но никогда не активируется.** Проверьте каталог владельца, правило и совпадение имени каталога с
именем во frontmatter. После добавления скилла перезапустите сессию. Автоматическая активация пропускает сообщения короче
восьми непробельных символов, например «ok».

**Валидатор не запускается.** Держите `validate` внутри зарегистрированного tap, включите `auto_validation` и сделайте
скрипт исполняемым. `/loglevel debug` показывает ошибки запуска и таймаута; сами эти ошибки обратной связи для
исправления не порождают.

**Агент перестаёт получать исправления.** После трёх записанных сбоев валидатор скилла в этом примере прекращает
повторы. Устраните первопричину и начните новую сессию. Ненулевой код возврата без перехваченного вывода обратной связи
не даёт.

**Загружается тело другого скилла.** Tap имеют приоритет над каталогами скиллов проекта и глобальными по имени во
frontmatter. Используйте уникальное имя скилла и держите его идентичным имени каталога. Метаданные `allowed-tools` не
выдают разрешений для MCP.

## См. также

- [Конфигурация и инструкции проекта](../usage/03-configuration.ru.md)
- [Скиллы](../usage/15-skills.ru.md)
- [Система tap](../integration/04-tap-system.ru.md)
- [Команды сессии](../reference/02-session-commands.ru.md)
- [MCP-инструменты](../usage/07-mcp-tools.ru.md)
