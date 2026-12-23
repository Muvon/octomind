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

При выборе формата важно учитывать два различия:

1. **`--format plain` — вывод для человека, а не данные.** Ответ ассистента по умолчанию обрамляется горизонтальными линиями
   `─────` и отображается как markdown; если окружение вывода поддерживает оформление терминала, оно применяется. Для `jq`
   такой вывод не годится.
2. **`--format jsonl` — формат для машинной обработки.** Он выдаёт *поток* JSON-объектов, по одному на строку. У каждого
   объекта есть тип: `assistant`, `cost`, а при наличии соответствующих событий — `thinking`, `tool_use`, `tool_result`, `status`.
   Чтобы получить ответ модели, выберите из потока строки с типом `assistant`, а не разбирайте весь вывод как один JSON-объект.

> **Структурированный вывод:** `octomind run --schema <PATH>` загружает JSON Schema и требует, чтобы выбранная модель
> поддерживала вывод, ограниченный схемой. `--format jsonl` по-прежнему управляет транспортом: ответ модели приходит в
> событиях `assistant` внутри потока JSONL. У провайдера запрашивается строгое соблюдение схемы.

> **Замечание об агентах:** команды ниже используют агента `developer` из tap. Он поставляется во встроенном tap по умолчанию
> `muvon/tap`, который клонируется автоматически при первом использовании, а при последующих обращениях система пытается его
> обновить. См. [Система tap](../integration/04-tap-system.ru.md).

### Базовый вариант: ревью из stdin

Переключитесь на последний коммит исходной ветки pull request и загрузите целевую ветку через `git fetch`. Если цель —
не `origin/main`, укажите нужную ветку, например `origin/develop`. При клонировании с ограниченной глубиной загрузите
достаточно истории, чтобы Git нашёл общего предка обеих веток. С тремя точками в `git diff origin/main...HEAD` Git сравнивает
этого предка (базу слияния) с `HEAD`: изменения, внесённые только в целевую ветку, в ревью не попадут.

В неинтерактивном режиме Octomind читает **всё** сообщение из одного потока stdin. Не сочетайте конвейер (`|`) с here-string
(`<<<`): в stdin попадут данные только из одного источника, а другой будет проигнорирован без предупреждения. Соберите
промпт вместе с диффом и передайте его целиком через конвейер:

```bash
# Feed the prompt + diff to Octomind and print a human-readable review
diff=$(git diff origin/main...HEAD) &&
  printf 'Review this diff for bugs and security issues. Cite files and lines.\n\n%s' "$diff" \
    | octomind run developer --format plain
```

Вывод `--format plain` обрамлён и может быть оформлен для терминала — для человека, читающего лог, это нормально. Если ответ
нужно извлекать программно, используйте JSONL.

## Настройка структурированного ревью

Создайте файл схемы, укажите его при запуске через `--schema`, выберите `--format jsonl` и извлеките из потока содержимое
последнего события `assistant`:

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

## Запуск CI-гейта

Запустите скрипт из корня репозитория. Настройте CI так, чтобы задание завершалось с ошибкой, если скрипт вернул ненулевой код.

```bash
bash ci-review.sh
```

Скрипт завершается с кодом `1`, если по итогам ревью нужно внести изменения или есть замечание уровня `error`. Благодаря
`set -euo pipefail` ошибки команд, провайдера и разбора JSON также приводят к сбою задания CI. Сам по себе вывод ревью
в формате `--format plain` предназначен для чтения и не блокирует пайплайн при обнаружении проблем.

Для многошагового ревью см. [пользовательские воркфлоу разработки](03-custom-development-workflow.ru.md).

## Чистые логи CI

Чтобы вывод CI был аккуратным:

- Неинтерактивный режим (`--format plain`/`jsonl` при передаче stdin через pipe) не показывает спиннер и анимации — они
  появляются только в интерактивном терминале.
- Задайте `log_level = "none"` в конфигурации (или выполните `octomind config --log-level none`), чтобы отключить
  информационное логирование.
- Ограничьте запись в файловую систему флагом `--sandbox` (или `sandbox = true` в конфигурации). Политика ОС разрешает запись
  в рабочее дерево, а также в каталоги состояния и временных файлов, предусмотренные реализацией песочницы на данной платформе.
  Octomind может использовать настроенные инструменты для работы с файлами и запуска команд, а не только переданный дифф.

```bash
octomind config --log-level none
printf 'Review the current checkout for bugs. Do not edit files.\n' \
  | octomind run developer --sandbox --format jsonl
```

На поддерживаемых системах Linux и macOS песочница ограничивает запись, но разрешает её и в рабочее дерево, и в каталоги
состояния. Рабочее дерево не становится доступным только для чтения. На неподдерживаемых платформах Octomind выводит
предупреждение и продолжает работу без ограничений на запись. В Linux работа также может продолжиться без этих ограничений,
если Landlock недоступен.

## Частые вопросы

- **Почему stdin оказывается пустым?** Передавайте через pipe непустой промпт. Дифф может быть пустым, поэтому включайте
  инструкцию, даже если файлы не менялись. `--format` при stdin из терминала приводит к ошибке, если не используется режим
  демона.
- **Почему `jq` падает?** Разбирайте JSONL как поток, выбирайте последний ответ `assistant`, а затем разбирайте его
  `content`. Не склеивайте отдельные ответы ассистента и не передавайте в `jq` обрамлённый plain-вывод.
- **Почему запрос со схемой завершается ошибкой?** Выбранная модель должна поддерживать структурированный вывод, а провайдер
  должен принять вашу схему. `--schema` читает JSON-объект из файла, но не переключает формат вывода с `plain` на JSONL.

## См. также

- [Справочник по конфигурации](../reference/03-config-reference.ru.md)
- [Система tap](../integration/04-tap-system.ru.md)
- [Пользовательские воркфлоу разработки](03-custom-development-workflow.ru.md)
