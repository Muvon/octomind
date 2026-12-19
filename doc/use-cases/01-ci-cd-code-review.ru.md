# AI code review в CI/CD: автоматическое ревью кода в пайплайне

Это руководство показывает, как добавить ревью Octomind в CI-пайплайн: промпты через stdin, структурированные результаты и
shell-гейт для pull request.

## Быстрый старт

Установите Octomind по [руководству по установке](../usage/01-installation.ru.md) и убедитесь, что на CI-раннере доступны `git`
и `jq`. Авторизуйтесь локально, затем сохраните выданный `OCTOHUB_API_KEY` в хранилище секретов вашего CI:

```bash
octomind login
```

В выводе `login` указан файл, в котором лежит ключ. Основная модель по умолчанию — `octohub:auto`; передайте секрет в окружение
раннера как `OCTOHUB_API_KEY`. Команда `run` принимает в качестве позиционного аргумента только роль или тег tap; промпт
читается из stdin.

## Выбор формата вывода

Два факта определяют всё дальнейшее, поэтому уясните их сразу:

1. **`--format plain` — вывод для человека, а не данные.** Ответ ассистента по умолчанию обрамляется горизонтальными линиями
   `─────` и отображается как markdown; если окружение вывода поддерживает оформление терминала, оно применяется. Для `jq`
   такой вывод не годится.
2. **`--format jsonl` — формат для машинной обработки.** Он выдаёт *поток* JSON-объектов с типами, по одному в строке:
   `assistant`, `cost` и (когда они возникают) `thinking`, `tool_use`, `tool_result`, `status`. Это НЕ один JSON-объект.
   Чтобы получить ответ модели, нужно отфильтровать из потока строки `assistant`.

> **Структурированный вывод:** `octomind run --schema <PATH>` загружает JSON Schema и требует, чтобы выбранная модель
> поддерживала вывод, ограниченный схемой. `--format jsonl` по-прежнему управляет транспортом: ответ модели приходит в
> событиях `assistant` внутри потока JSONL. У провайдера запрашивается строгое соблюдение схемы.

> **Замечание об агентах:** команды ниже используют агента `developer` из tap. Он поставляется во встроенном tap по умолчанию
> `muvon/tap`, который клонируется автоматически при первом использовании, а при последующих обращениях система пытается его
> обновить. См. [Система tap](../integration/04-tap-system.ru.md).

### Базовый вариант: ревью из stdin

Переключитесь на ветку pull request и получите целевую ветку. В примерах это `origin/main`. Если у вас другая
целевая ветка, подставьте её имя. В неглубоком клоне загрузите достаточно истории, чтобы Git нашёл общего предка.
Три точки в `git diff origin/main...HEAD` означают, что Git сравнивает общего предка с `HEAD`. Так изменения,
которые внесли только в целевую ветку, не попадут в ревью.

В неинтерактивном режиме Octomind читает **всё** сообщение из stdin — это один поток. Не сочетайте pipe с here-string
(`<<<`): до stdin дойдёт только что-то одно, а второе будет молча отброшено. Соберите весь промпт целиком, вместе с диффом,
и передайте его через pipe один раз:

```bash
# Feed the prompt + diff to Octomind and print a human-readable review
diff=$(git diff origin/main...HEAD) &&
  printf 'Review this diff for bugs and security issues. Cite files and lines.\n\n%s' "$diff" \
    | octomind run developer --format plain
```

Вывод `--format plain` обрамлён и может быть оформлен для терминала — для человека, читающего лог, это нормально. Если ответ
нужно извлекать программно, используйте JSONL.

## Настройка структурированного ревью

Создайте файл схемы, передайте его через `--schema`, запустите с `--format jsonl` и достаньте итоговую нагрузку `assistant`
из потока:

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

Сохраните его как `review-schema.json` в корне репозитория. Следующий скрипт сохраните как `ci-review.sh`:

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
    then . else error("missing review fields") end')

# Read the checked fields used by this gate.
approval=$(echo "$review" | jq -r '.approval')
errors=$(echo "$review" | jq '[.issues[] | select(.severity == "error")] | length')

echo "Review: $approval ($errors errors)"

if [ "$approval" = "request_changes" ] || [ "$errors" -gt 0 ]; then
  echo "$review" | jq '.issues[]'
  exit 1
fi
```

## Запуск CI-гейта

Запустите скрипт из корня репозитория. Настройте задачу CI так, чтобы ненулевой код выхода скрипта означал ошибку.

```bash
bash ci-review.sh
```

Скрипт завершается с кодом 1, если запрошены изменения или есть замечание с серьёзностью `error`. Благодаря
`set -euo pipefail` сбои команд, провайдера и разбора JSON тоже приводят к падению задачи. Один лишь читаемый для человека
ревью в формате `--format plain` не блокирует пайплайн из-за найденных проблем.

Для многошагового ревью см. [пользовательские воркфлоу разработки](03-custom-development-workflow.ru.md).

## Чистые логи CI

Чтобы вывод CI был аккуратным:

- Неинтерактивный режим (`--format plain`/`jsonl` при передаче stdin через pipe) не показывает спиннер и анимации — они
  появляются только в интерактивном терминале.
- Задайте `log_level = "none"` в конфигурации (или выполните `octomind config --log-level none`), чтобы отключить
  информационное логирование.
- Ограничьте запись в файловую систему флагом `--sandbox` (или `sandbox = true` в конфигурации). Политика ОС разрешает
  рабочее дерево и платформенно-зависимые пути состояния и временных файлов, описанные в реализации песочницы. Octomind может
  использовать настроенные файловые и shell-инструменты, а не только дифф, который вы передаёте через pipe.

```bash
octomind config --log-level none
printf 'Review the current checkout for bugs. Do not edit files.\n' \
  | octomind run developer --sandbox --format jsonl
```

Песочница ограничивает запись на поддерживаемых системах Linux/macOS; она разрешает пути состояния наряду с чекаутом. Она не
делает чекаут доступным только для чтения. На неподдерживаемых платформах выводится предупреждение, и работа продолжается без
ограничений записи; в Linux работа также может продолжаться без принудительного применения ограничений, если Landlock
недоступен.

## Частые вопросы

- **Почему stdin оказывается пустым?** Передавайте через pipe непустой промпт. Дифф может быть пустым, поэтому включайте
  инструкцию, даже если файлы не менялись. `--format` при stdin из терминала приводит к ошибке, если не используется режим
  демона.
- **Почему `jq` падает?** Разбирайте JSONL как поток, выбирайте последний ответ `assistant`, а затем разбирайте его
  `content`. Не склеивайте отдельные ответы ассистента и не передавайте в `jq` обрамлённый plain-вывод.
- **Почему запрос со схемой завершается ошибкой?** Выбранная модель должна поддерживать структурированный вывод, а провайдер
  должен принять вашу схему. `--schema` читает JSON-объект из файла; он не превращает plain-транспорт в JSONL.

## См. также

- [Справочник по конфигурации](../reference/03-config-reference.ru.md)
- [Система tap](../integration/04-tap-system.ru.md)
- [Пользовательские воркфлоу разработки](03-custom-development-workflow.ru.md)
