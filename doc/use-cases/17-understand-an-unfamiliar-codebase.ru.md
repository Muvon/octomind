# Постройте карту незнакомой кодовой базы с опорой на исходники

Постройте карту незнакомой кодовой базы с опорой на исходники: от точек входа и владельцев состояния до тестов и одного
пути выполнения.

## Задача

Вы пришли в команду с унаследованным репозиторием и должны внести изменение, не успев понять, как всё устроено. README
описывает продукт, но не говорит, где входят запросы, какой код владеет состоянием и какие тесты важны. Используйте
постоянный разговор, чтобы пройти от дерева файлов до одного конкретного пути выполнения, отделяя подтверждённые
исходниками факты от догадок.

## Что вы настроите

- [Инструкции проекта и переменные шаблона](../usage/03-configuration.ru.md) в `AGENTS.md`.
- [Просмотр переменных](../reference/01-cli-reference.ru.md) командой `octomind vars`.
- [Собственная роль](../usage/06-roles.ru.md) с [локальным инструментом чтения файлов](../usage/17-local-tools.ru.md).
- [Просмотр контекста и модели](../reference/02-session-commands.ru.md) командами `/context` и `/info`.
- [Именованная сессия](../usage/05-sessions.ru.md), к которой можно вернуться во время онбординга.

## Требования

Используйте Bash на macOS или Linux, из корня репозитория, который хотите изучить. В репозитории уже должны быть
отслеживаемые файлы с исходным кодом и `README.md`. Проверьте инструменты и вход в систему:

```bash
octomind --version
octomind login
git --version
bash --version
command -v nl cat chmod
```

Перед началом убедитесь, что чекаут и README на месте. `git ls-files` должен вывести пути к исходникам:

```bash
git status --short
git ls-files
test -s README.md
```

Вам нужно разрешение отправлять содержимое этого репозитория настроенному провайдеру. Для настройки с локальным
провайдером сначала прочитайте [Храните приватный код в сессиях с локальными моделями](18-private-code-with-local-models.ru.md).
Дальнейший сценарий использует вашу существующую конфигурацию и учётные данные Octomind.

## Шаги

### 1. Посмотрите, какой контекст может собрать Octomind

Выполните команды для переменных в корне репозитория. `{{README}}` берётся из `README.md` в рабочем каталоге.
`{{GIT_TREE}}` строится по списку отслеживаемых Git файлов; он не включает неотслеживаемые файлы с исходниками и их
содержимое.

В развёрнутом виде должны быть текст вашего README и узнаваемые отслеживаемые пути. Если каталог выбран неверно или README
пуст, исправьте это, прежде чем продолжать.

```bash
octomind vars
octomind vars --expand
```

### 2. Сохраните инструкции для онбординга

Сохраните этот блок в `<repository-root>/AGENTS.md`. Если файл уже существует, добавьте блок в редакторе, сохранив
имеющиеся инструкции команды. Сохраните его до открытия новой сессии.

Octomind загружает `AGENTS.md` как сообщение с инструкциями при старте сессии и раскрывает его переменные. Если держать цель
и правила работы с доказательствами здесь, их не придётся повторять в каждом вопросе. Эти инструкции направляют модель, но
не задают границу прав доступа к файловой системе.

```markdown
Onboarding instructions:

Explain this repository to a developer who has not worked on it before.
Do not edit files or run builds, tests, migrations, or deployment commands.
Use read_project_file to inspect tracked text files when you need source evidence.
Cite the path and line number for implementation claims.
Separate README claims, source observations, and unverified behavior.
If you cannot establish a fact, say what file or runtime check would settle it.
Explain unfamiliar project terms when you first use them.

Tracked project files:
{{GIT_TREE}}

Project overview:
{{README}}
```

### 3. Дайте роли способ читать исходники

Создайте `<repository-root>/.agents/tools/read_project_file`. Эта обёртка проверяет, что путь отслеживается, перед
чтением и добавляет номера строк для ссылок. Её единственный аргумент — путь относительно корня проекта.

Используйте этот инструмент для исходного текста. Огромный сгенерированный файл или бинарный файл не годятся как
контекст для онбординга. Обёртка — удобное средство чтения, а не песочница безопасности: отслеживаемые симлинки могут
указывать за пределы проекта.

```bash
mkdir -p .agents/tools
cat > .agents/tools/read_project_file <<'EOF'
#!/usr/bin/env bash
# @description Read a tracked text file with line numbers to support repository explanations.
# @param *path string Path of a tracked text file relative to the repository root.

set -euo pipefail
path="${OCTOMIND_PARAM_PATH:?path is required}"
git ls-files --error-unmatch -- "$path" >/dev/null
nl -ba "$OCTOMIND_WORKDIR/$path"
EOF
chmod +x .agents/tools/read_project_file
```

### 4. Сохраните роль для объяснений с опорой на доказательства

Найдите активный каталог конфигурации. Эта команда работает и с каталогом данных по умолчанию, и с явно заданным
`OCTOMIND_CONFIG_PATH`. Выполните её в той оболочке, которую будете использовать для остальных команд:

```bash
tutorial_config_file="${OCTOMIND_CONFIG_PATH:-${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config/config.toml}"
tutorial_config_dir="$(dirname "$tutorial_config_file")"
printf '%s\n' "$tutorial_config_dir/onboarding.toml"
```

Сохраните следующее полное объявление роли по выведенному пути `onboarding.toml`. Используйте новый файл; если файл с таким
именем у вас уже есть, выберите другое неиспользуемое имя `.toml` в том же каталоге. Octomind объединяет эти файлы с
основной конфигурацией. Ссылка `core` указывает на встроенный MCP-сервер из поставки и оставляет активным путь со списком
инструментов MCP для обнаружения.

```toml
[[roles]]
name = "onboarding"
system = """
Help a new teammate understand the current repository.
Read source before explaining implementation details.
Use short explanations and cite file paths with line numbers.
Follow the project onboarding instructions.
"""
welcome = "Ask about one execution path. Working directory: {{CWD}}"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 5. Откройте именованную сессию и посмотрите её начальный контекст

Проверьте объединённую конфигурацию, затем запустите сессию. Для первого прохода используйте новое имя:

```bash
octomind config --validate
octomind run onboarding --name legacy-map
```

### 6. Проверьте, что агент действительно получил

Вводите каждую команду отдельно. `/info` показывает роль `onboarding`, модель и имя сессии. `/context user` должен содержать
развёрнутые инструкции, включая содержимое README и дерево отслеживаемых файлов. `/mcp full` должен содержать
`read_project_file` с обязательным строковым аргументом `path`.

Отображение контекста показывает сохранённые сообщения. Оно не читает новые файлы только потому, что вы попросили показать
контекст.

```text
/info
/context user
/mcp full
```

### 7. Попросите самую маленькую полезную карту репозитория

Начните с ориентации, а не с просьбы объяснить каждый файл. Отправьте это сообщение и дождитесь ответа. Вам нужны три
пути, которые можно изучить дальше, и чёткое разделение между тем, что говорит README, и тем, что доказывает исходный код.

```text
I am new to this repository. From the README and tracked tree, explain its purpose in five sentences.
Then identify three files worth reading first and explain why. Label filename-based guesses as guesses.
Use read_project_file to inspect the most likely entry point before describing how execution begins.
```

### 8. Пройдите один путь выполнения и поставьте объяснение под сомнение

Отправляйте эти вопросы по одному, дожидаясь каждого ответа. Первый сужает область; второй проверяет ветку, которую обзор
часто упускает; третий связывает объяснение с тестами.

Ответы определяются репозиторием. Не принимайте выдуманные имена файлов и утверждения о том, что тесты прошли, если в этой
сессии были прочитаны только их исходники.

```text
Choose one common operation shown by the entry point. Read its implementation and follow it to its result.
Explain the callers, state changes, and return value. Cite path:line for every link in the chain.
What happens when that operation receives invalid input? Read the relevant branch before answering.
Which tracked tests cover this operation? Read their assertions and distinguish coverage from a passing test run.
```

### 9. Сохраните точку остановки и вернитесь к ней

Попросите краткую передачу контекста в разговоре, затем выйдите. Дождитесь этой сводки, прежде чем вводить `/exit`:

```text
Summarize the execution path we established, the source files we read, and three unresolved questions.
Suggest the next file to read. Do not modify files or execute tests.
/exit
```

Возобновите сессию из того же корня репозитория. Если не указывать роль при возобновлении, сохраняется роль сессии:

```bash
octomind run --resume legacy-map
```

## Как проверить, что всё работает

В возобновлённой сессии посмотрите её идентичность и записанные результаты инструментов:

```text
/info
/context tool
```

Ищите сессию `legacy-map`, роль `onboarding` и результаты чтения файлов из предыдущего обсуждения. Задайте один уточняющий
вопрос о выбранном пути; сохранённая передача контекста всё ещё должна быть доступна в разговоре. Прежде чем вносить изменение
на основе объяснения, сверьте одну из процитированных строк с настоящим файлом в редакторе.

## Варианты

- **Другая подсистема.** Запустите `octomind run onboarding --name billing-map` и сосредоточьтесь на другой операции. Уже
  занятое имя возобновляет тот разговор, а не начинает чистый.
- **Более короткий стартовый контекст.** Оставьте README в `AGENTS.md` и уберите `{{GIT_TREE}}`, если дерево отслеживаемых
  файлов слишком велико. В первом вопросе укажите небольшой набор релевантных путей.
- **Вернуться к недавней работе.** Используйте `octomind run --resume-recent` из того же рабочего каталога или просто
  `octomind run --resume` для интерактивного выбора.

## Устранение неполадок

**Дерево пусто или в нём не хватает файла.** `{{GIT_TREE}}` использует `git ls-files`. Проверьте, что вы в нужном чекауте и
что файл отслеживается. Неотслеживаемый файл нужно передать отдельно; инструмент чтения тоже требует отслеживаемых путей.

**Новые инструкции не появляются.** Сохраните `AGENTS.md` в корне рабочего каталога сессии и начните новую именованную
сессию. Не считайте, что правка файла переписывает уже идущий разговор. Проверьте загруженный текст через
`/context user`.

**Агент не может прочитать исходники.** Просмотрите `/mcp full`, проверьте бит исполнения у обёртки и убедитесь, что роль
`onboarding` по-прежнему ссылается на встроенный сервер `core`. Отсутствие вызова инструмента — не то же самое, что вызов,
который завершился ошибкой, потому что запрошенный путь не отслеживается.

**Объяснение звучит уверенно, но без доказательств.** Попросите агента прочитать процитированный файл и привести нужные
строки. README описывает задуманное поведение, а тело теста — утверждение; ни то ни другое не доказывает текущий результат
во время выполнения. Выводы без подтверждения оставляйте в нерешённых вопросах передачи контекста.

## См. также

- [Конфигурация](../usage/03-configuration.ru.md)
- [Справочник CLI](../reference/01-cli-reference.ru.md)
- [Роли](../usage/06-roles.ru.md)
- [Локальные инструменты](../usage/17-local-tools.ru.md)
- [Команды сессии](../reference/02-session-commands.ru.md)
- [Сессии](../usage/05-sessions.ru.md)
