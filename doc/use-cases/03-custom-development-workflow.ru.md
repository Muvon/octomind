# AI workflow разработки: собственный воркфлоу с ИИ-агентом

Это руководство показывает, как собрать собственный воркфлоу разработки, который уточняет запрос, изучает репозиторий и
реализует исправление. Оно охватывает последовательные шаги и ограниченный цикл проверки для тех, кто пишет локальные
TOML-файлы воркфлоу.

## Быстрый старт

Внешняя CLI-команда `octomind workflow <file.toml>` объединяет несколько независимых вызовов `octomind run` в цепочку.
Каждый шаг — отдельная сессия со своей ролью, моделью и набором инструментов. Выводы передаются между шагами через
подстановку `{{step_name}}`.

Автономные файлы воркфлоу запускайте из shell подкомандой `workflow`. Внутри сессии `/workflow <name> <input>` запускает
воркфлоу из tap. Оба способа входа описаны в разделе [Воркфлоу](../usage/09-workflows.ru.md).
Перед запуском примеров установите Octomind и авторизуйтесь:

```bash
octomind login
```

> Этот сценарий охватывает **последовательные** шаги и шаг-**цикл**. Воркфлоу также поддерживают **параллельные** и
> **условные** шаги, а также **маршрутизацию по графу** (ограниченный граф потока управления `[[edges]]` с `entry` и
> `max_transitions`) — о них, а также о полном справочнике по `retries`, `timeout`, `model` и подстановке переменных
> см. [Воркфлоу](../usage/09-workflows.ru.md).

### Архитектура

```text
echo "fix the login bug" | octomind workflow dev.toml
    |
    v
[refine]        Clarify the request and identify likely files
    |
    v
[research]      Read code, search patterns, gather context
    |
    v
[execute]       Produce the fix with full understanding
    |
    v
stderr (each step's response + per-step stats + totals)
```

## Настройте воркфлоу

Сохраните этот файл как `dev.toml` в репозитории. Блок context читает `AGENTS.md`; при необходимости замените этот путь
на файл с инструкциями вашего проекта. Теги ролей разрешаются через настроенные tap, а встроенным запасным вариантом
служит `muvon/tap` (клонируется при первом использовании, при последующем разрешении предпринимается попытка
обновления). Можно подставить установленные теги или явно определённые локальные `[[roles]]`. Шаг выполнения
демонстрирует переопределение модели Anthropic и требует `ANTHROPIC_API_KEY` и доступа к этой модели; чтобы использовать
модель разрешённой роли, уберите строку `model`.

```toml
name   = "dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = """
Refine this request into a clear, actionable task. Guess which files might
be relevant, labeling guesses. Do not edit files. If already clear, return unchanged. Respond ONLY with the
refined task.

Request:
{{input}}
"""

[[steps]]
name    = "research"
role    = "developer"
session = "fresh"
workdir = "."                          # relative to the directory running the workflow
timeout = 300                          # seconds; 0 = no timeout (default)
prompt  = """
Gather the key context for this task. Search relevant files, read
implementations needed to verify behavior, and note conventions. Do not edit files. Output:
- Starting Points: key files/functions
- Patterns: code conventions
- Context: dependencies / related components

Task:
{{refine}}

Working directory: {{CWD}}
Project instructions:
<context>AGENTS.md</context>
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
model   = "anthropic:claude-sonnet-4-6"     # main model name override
retries = 1                                # one extra attempt on failure
prompt  = """
Implement the task using the gathered context.

Task:
{{refine}}

Context:
{{research}}
"""
```

В примерах используются эти необязательные поля последовательных шагов (значения по умолчанию берутся из
`src/workflow/schema.rs`, а не из глобальной конфигурации):

| Поле | По умолчанию | Что делает |
|-------|---------|--------------|
| `session` | `"fresh"` | `"fresh"` — совершенно новая сессия; `"continue"` — продолжение той же сессии между итерациями цикла |
| `model` | _(модель роли)_ | Переопределение `provider:model`, передаваемое как `--model`; если задано, не должно быть пустым |
| `timeout` | `0` | Секунды до принудительного завершения подпроцесса; `0` — без тайм-аута. Тайм-аут считается сбоем |
| `retries` | `0` | Дополнительные попытки при сбое шага (всего попыток = `retries + 1`) |
| `workdir` | Наследует cwd воркфлоу | Каталог подпроцесса; относительные пути разрешаются от процесса воркфлоу, а не от его TOML-файла |

Шаг **завершается сбоем**, если его подпроцесс `octomind run` выходит с ненулевым кодом, не выдаёт ответа ассистента или
достигает своего `timeout`. Когда все попытки исчерпаны, весь воркфлоу останавливается и завершается с ненулевым кодом
и сообщением `step '<name>' failed after <N> attempts: <reason>`.

## Запуск и просмотр результатов

```bash
octomind workflow dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow dev.toml
```

Накопленный текст ассистента каждого шага выводится в stderr вместе со временем, стоимостью и токенами. Несколько событий
ассистента от одного подпроцесса объединяются переводами строк. При обычном выполнении воркфлоу stdout остаётся пустым.
Чтобы получить машиночитаемый вывод, выполните:

```bash
printf 'Fix the login bug: valid credentials return 401.\n' \
  | octomind workflow dev.toml --format jsonl > results.jsonl 2> progress.log &&
  jq -ers '.[] | select(.type == "assistant" and .step == "execute") | .content' results.jsonl
```

Если шаг `execute` завершится с ошибкой, в `results.jsonl` может остаться ответ шага `research`. Оператор `&&`
запускает `jq` только после успешного завершения воркфлоу, а фильтр выбирает ответ шага `execute`.

Воркфлоу в формате JSONL выдаёт завершённые ответы шагов с именем `step`, а затем итоговое событие `cost`. Режим
`--dry-run` проверяет и печатает план, не читая stdin и не запуская сессии; он не проверяет доступ к провайдеру и
успешность выполнения задачи.

> **Промпты шагов воркфлоу разрешают три вида `{{var}}`:** `{{input}}` (stdin), вывод любого предыдущего
> `{{step_name}}` и встроенные плейсхолдеры (`{{DATE}}`, `{{CWD}}`, `{{GIT_STATUS}}`, …). Предварительная проверка
> (`src/workflow/validate.rs`, выполняется даже при `--dry-run`) отклоняет **любой другой** `{{var}}` до запуска
> воркфлоу. Файл также можно встроить блоком `<context>path</context>` / `<context>path:start:end</context>`. См.
> [Воркфлоу → Подстановка переменных](../usage/09-workflows.ru.md#подстановка-переменных).

## Добавьте ограниченный цикл проверки

Сохраните этот вариант как `validated-dev.toml`, чтобы добавить цикл «исследователь/тестировщик». Оба подшага сохраняют
продолжающуюся сессию через `session = "continue"`, поэтому каждая итерация цикла опирается на предыдущую, а не
начинается с нуля:

```toml
name   = "validated_dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = "Refine: {{input}}"

[[steps]]
name           = "verify"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", matches = '^\s*READY\s*$' }

  [[steps.run]]
  name    = "research"
  role    = "developer"
  session = "continue"
  prompt  = "Gather context for: {{refine}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = """
Is the gathered context sufficient to proceed?
- Yes  → reply READY
- No   → state what's missing

Context:
{{research}}
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
prompt  = "Implement: {{refine}}\n\nContext:\n{{research}}"
```

Запустите его так:

```bash
octomind workflow validated-dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow validated-dev.toml
```

Продолжающиеся сессии ведут себя так:

- **Итерация 1** запускает `research` с шаблонным промптом (`Gather context for: <уточнённая задача>`), затем
  `tester` с его шаблонным промптом.
- **Итерация 2 и далее**: для каждого шага с продолжающейся сессией `octomind` сначала пытается выполнить `/done` (по
  возможности), чтобы сжать предыдущий контекст, а затем **заменяет шаблонный промпт сырым выводом ближайшего
  предыдущего шага**. Поэтому во втором раунде `research` не получает повторно `Gather context for: …`, а получает
  последний вердикт `tester` и реагирует на него. Аналогично `tester` реагирует на свежий вывод `research`. Сессия
  уже содержит всю задачу, так что каждый раунд подаёт ей только последний сигнал.
- После каждой итерации проверяется `exit_when`. Цикл останавливается, как только вывод `tester` становится `READY`
  (окружающие пробелы допускаются). Регулярное выражение с якорями не даёт совпасть с `NOT READY`.

Повторное использование имён продолжающихся сессий **ограничено одним вызовом `octomind workflow`**: их сгенерированные
имена сессий (`wf-<workflow>-<step>-<uuid>`) создаются заново при каждом запуске, а сохранённая история автоматически не
удаляется. Полное описание этого поведения см. в [Воркфлоу → Режимы сессий](../usage/09-workflows.ru.md#режимы-сессии).

Если `max_iterations` достигнут без совпадения, выводится предупреждение, и воркфлоу переходит к `execute` с последними
выводами. Это ограниченный цикл уточнения, а не обязательный шлюз одобрения. Если реализация должна зависеть от
вердикта, используйте [условную маршрутизацию или маршрутизацию по графу](../usage/09-workflows.ru.md#типы-шагов).

## Частые вопросы

- **Почему stdout пуст?** Обычные воркфлоу выводят результат в stderr. Чтобы собрать вывод шагов, используйте команду
  JSONL выше.
- **Почему исследователь получил ответ тестировщика?** При повторном использовании продолжающийся шаг получает вывод
  ближайшего предыдущего шага вместо своего исходного шаблона. Каждый именованный шаг хранит собственный диалог; общего
  диалога у шагов нет.
- **Почему шаг повторил изменения файлов?** Повторы перезапускают упавшие шаги и не откатывают изменения в файловой
  системе. Пример допускает один повтор для `execute`, поэтому используйте его, только если повтор частично выполненной
  работы приемлем.
- **Почему переменная отклонена?** Последовательные промпты могут ссылаться на `input`, выводы завершённых шагов и
  встроенные плейсхолдеры. Режим `--dry-run` до начала работы ловит недоступные ссылки вперёд и некорректные условия
  цикла.

## Назначение модели и переопределения

В Octomind есть два назначения модели: **main** и **compression**. Шаги воркфлоу — обычные подпроцессы `octomind run`,
поэтому необязательный `model` шага меняет только модель назначения main для этого подпроцесса и не создаёт третьего
назначения. Поставляемая конфигурация по умолчанию использует OctoHub через `octomind login` с `octohub:auto` для обоих
назначений; воркфлоу выше намеренно показывает вместо этого конкретное переопределение main.

Имя модели main для шага воркфлоу выбирается в таком порядке приоритета (выигрывает самый высокий):

1. **`model = "provider:model"` на уровне шага** — самый простой и прямой рычаг, показанный выше. Он переопределяет
   только имя и сохраняет все разрешённые параметры.
2. Модель, объявленная в определении роли шага / роли tap-агента (обычная запись `[[roles]]` или роль из манифеста
   tap-агента).
3. Скалярное сопоставление имени модели в `[taps]` по тегу агента.
4. Обязательная базовая `[model]`.

## См. также

- [Справочник по воркфлоу](../usage/09-workflows.ru.md)
- [Ревью кода в CI/CD](01-ci-cd-code-review.ru.md)
- [Делегирование нескольким агентам](05-multi-agent-delegation.ru.md)
