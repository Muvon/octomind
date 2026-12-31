# Документация Octomind: открытый AI-агент для написания кода в терминале

Octomind — AI-агент для написания кода и рантайм агентов для терминала с открытым исходным кодом: один бинарник на Rust с
моделью на ваш выбор. Инструменты он получает от MCP-серверов. Эти руководства показывают, как установить, настроить и
запустить его и как работать над его кодом на Rust. Начните с терминальной сессии, затем переходите к автоматизации,
интеграциям и разработке.

## Быстрый старт

Установите бинарный файл и войдите в свой аккаунт Octomind. Конфигурация по умолчанию берёт модели из хаба Octomind:

```bash
curl -fsSL https://octomind.run/install.sh | bash
octomind login
octomind
```

`octomind login` просит подтвердить код в браузере и в CLI, затем сохраняет ключ хаба в собственный `config/.env`
Octomind, а учётные данные вашего аккаунта — в `config/auth.json`. Выбор модели при этом не меняется. В новых конфигурациях
агентом по умолчанию служит `assistant`, а моделью — `octohub:auto`. Полную настройку описывают разделы
[Установка](usage/01-installation.ru.md) и [Быстрый старт](usage/02-quickstart.ru.md).

## Настройка

Прежде чем добавлять роли или инструменты, посмотрите свою конфигурацию и проверьте её на ошибки:

```bash
octomind config --show
octomind config --validate
```

Конфигурация по умолчанию лежит в `~/.local/share/octomind/config/` на Linux и macOS и в
`%LOCALAPPDATA%/octomind/config/` на Windows. Задайте `OCTOMIND_DATA_DIR`, чтобы хранить все данные Octomind в другой
папке:

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind config --show
```

О слиянии файлов и переопределениях читайте в разделе [Конфигурация](usage/03-configuration.ru.md), а чтобы передать
учётные данные провайдера самостоятельно, откройте [AI-провайдеры](usage/04-providers.ru.md#свои-ключи).

## Работа

Создайте именованную интерактивную сессию или возобновите существующую:

```bash
octomind run --name project-review
# After exiting, continue the same session:
octomind run --resume project-review
```

Внутри сессии можно посмотреть список команд и узнать, какие инструменты активны:

```text
/help
/mcp
/exit
```

Для автоматизации передайте промпт через stdin и выберите вывод `plain` или `jsonl`:

```bash
printf '%s\n' 'Summarize the responsibilities of an MCP server in three sentences.' | octomind run --format plain
```

Аргумент `octomind run` — это агент, которого нужно запустить, поэтому сообщение передаётся через stdin. О постоянных воркерах
читайте в разделе [Демон и хуки](integration/03-daemon-and-hooks.ru.md), о многошаговых запусках — в разделе
[Воркфлоу](usage/09-workflows.ru.md).

## Руководство по использованию

| Документ | Описание |
|----------|----------|
| [Установка](usage/01-installation.ru.md) | Рекомендуемая установка, альтернативные способы и автодополнение для оболочек |
| [Быстрый старт](usage/02-quickstart.ru.md) | Первая сессия, типичные команды и неинтерактивный режим |
| [Конфигурация](usage/03-configuration.ru.md) | Расположение конфигурации, слияние, модели, роли и MCP-серверы |
| [Провайдеры](usage/04-providers.ru.md) | Хаб Octomind, учётные данные провайдеров, выбор модели и локальные CLI-бэкенды |
| [Сессии](usage/05-sessions.ru.md) | Интерактивные сессии, сохранение и мультимодальный ввод |
| [Роли](usage/06-roles.ru.md) | Роли, промпты, разрешения и доступ к инструментам |
| [MCP-инструменты](usage/07-mcp-tools.ru.md) | Встроенные инструменты и управление инструментами во время работы |
| [Сжатие](usage/08-compression.ru.md) | Автоматическое сжатие контекста |
| [Воркфлоу](usage/09-workflows.ru.md) | Многошаговые воркфлоу обработки с помощью ИИ |
| [Команды и агенты](usage/10-commands-and-layers.ru.md) | Пользовательские команды, агенты и промпты |
| [Структурированный вывод](usage/11-structured-output.ru.md) | Вывод по JSON Schema для автоматизации |
| [Интеграция с редакторами](usage/12-editor-integration.ru.md) | Настройка Neovim, Zed и JetBrains |
| [Обучение](usage/13-learning.ru.md) | Уроки из прошлых сессий, их обеспечивает плагин Besydr |
| [Плагин Besydr](usage/14-supervisor.ru.md) | Проверка завершения, планы и более короткие результаты инструментов, их обеспечивает плагин Besydr |
| [Скиллы](usage/15-skills.ru.md) | Автоматически активируемые скиллы и валидаторы |
| [Экономия токенов](usage/16-token-efficiency.ru.md) | Как Octomind держит контекст небольшим и что можно настроить |
| [Локальные инструменты](usage/17-local-tools.ru.md) | Скрипты проекта, доступные как MCP-инструменты |
| [Ограничители](usage/18-guardrails.ru.md) | Правила проекта, блокирующие вызовы инструментов, и скрипты, проверяющие результаты |

## Руководство по интеграции

| Документ | Описание |
|----------|----------|
| [WebSocket-сервер](integration/01-websocket-server.ru.md) | Удалённые сессии через WebSocket |
| [Протокол ACP](integration/02-acp-protocol.ru.md) | Интеграция по Agent Client Protocol |
| [Демон и хуки](integration/03-daemon-and-hooks.ru.md) | Долгоживущие сессии и обработчики вебхуков |
| [Система tap](integration/04-tap-system.ru.md) | Реестры агентов, скиллов, возможностей и воркфлоу |
| [Плагины](integration/05-plugins.ru.md) | Справочник по написанию плагина: события, эффекты и конфигурация |
| [Сторонние движки](integration/06-outside-engines.ru.md) | Один клиент для Claude Code, Codex, Antigravity, OpenCode и Pi |
| [Вход через Octomind](integration/07-login-with-octomind.ru.md) | Вход на ваш сайт с аккаунтом Octomind |

## Сценарии использования

| Документ | Описание |
|----------|----------|
| [Ревью кода в CI/CD](use-cases/01-ci-cd-code-review.ru.md) | Автоматическое ревью со структурированным выводом |
| [Агент, управляемый событиями](use-cases/02-event-driven-agent.ru.md) | Сессии демона, которыми управляют вебхуки |
| [Собственный воркфлоу](use-cases/03-custom-development-workflow.ru.md) | Многоэтапные воркфлоу разработки |
| [Веб-дашборд](use-cases/04-web-dashboard-integration.ru.md) | Встраивание сессий через WebSocket |
| [Делегирование нескольким агентам](use-cases/05-multi-agent-delegation.ru.md) | Передача работы специализированным агентам |
| [Динамические MCP-серверы](use-cases/06-dynamic-mcp-servers.ru.md) | Настройка серверов инструментов во время работы |
| [Задачи по расписанию](use-cases/07-scheduled-tasks.ru.md) | Сообщения по таймеру и повторяющаяся работа |
| [Долгая разработка](use-cases/08-long-running-development.ru.md) | Именованные сессии и возобновление работы |
| [Собственные хуки](use-cases/09-custom-hooks.ru.md) | Интеграция вебхуков на основе скриптов |
| [Безопасный агент: песочница и ограничители](use-cases/10-safe-agent-sandbox-and-guardrails.ru.md) | Блокировка разрушительных команд и проверка работы агента |
| [Предсказуемые расходы на ИИ](use-cases/11-keep-ai-spend-predictable.ru.md) | Контрольные точки расходов, модели для каждой роли и отчёты об использовании |
| [Пусть «готово» значит готово](use-cases/12-make-done-mean-done.ru.md) | Проверка завершения, проверки плана и валидатор тестов |
| [Соглашения проекта через скиллы](use-cases/13-teach-project-conventions-with-skills.ru.md) | Автоматически активируемые скиллы и валидаторы соглашений |
| [Учимся на прошлых сессиях](use-cases/14-learn-from-past-sessions.ru.md) | Перенос исправлений в следующую сессию |
| [Скрипты проекта как инструменты](use-cases/15-expose-project-scripts-as-tools.ru.md) | Агент запускает ваши проверки через локальные инструменты |
| [Создайте агента и поделитесь им](use-cases/16-build-and-share-an-agent.ru.md) | Создание, публикация и установка агента из tap |
| [Разобраться в кодовой базе](use-cases/17-understand-an-unfamiliar-codebase.ru.md) | Знакомство с незнакомым репозиторием с опорой на исходники |
| [Закрытый код, локальные модели](use-cases/18-private-code-with-local-models.ru.md) | Закрытые роли идут в Ollama, остальные — в облако |
| [Второе мнение через fan-out](use-cases/19-compare-models-with-parallel-fanout.ru.md) | Параллельные ветки и шаг-судья |
| [Исследование с динамическим fan-out](use-cases/20-research-a-topic-with-dynamic-fanout.ru.md) | Параллельные исследования под управлением планировщика |
| [Цикл «реализация — ревью — исправление»](use-cases/21-implement-review-fix-loop.ru.md) | Ограниченный воркфлоу-граф, пока ревью не пройдёт |
| [Заметки о релизе из истории Git](use-cases/22-release-notes-from-git-history.ru.md) | Черновики простым текстом и релизные данные, проверенные по схеме |

## Руководство по разработке

| Документ | Описание |
|----------|----------|
| [Сборка из исходников](dev/01-building-from-source.ru.md) | Настройка Rust и сборки для разработки |
| [Архитектура](dev/02-architecture.ru.md) | Модули исходного кода и внутренние потоки |
| [Разработка MCP-серверов](dev/03-mcp-server-development.ru.md) | Создание MCP-серверов для Octomind |
| [Бенчмарк обучения](dev/05-learning-benchmark.ru.md) | Что стало с бенчмарком обучения теперь, когда обучением занимается Besydr |
| [Добавление движка](dev/06-adding-an-engine.ru.md) | Подключение ещё одной программы для разработки, способной вести сессию |

## Частые вопросы

Если после установки по умолчанию оболочка не находит бинарный файл, добавьте каталог установщика в путь текущей
оболочки:

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

Если вход не может открыть локальный браузер, выведите URL:

```bash
octomind login --no-browser
```

Если команда в конвейере зависает, убедитесь, что её источник закрывает stdin: Octomind читает промпт целиком, прежде
чем начать работу. При ошибках конфигурации и учётных данных начните с `octomind config --validate` выше и с руководств
ниже.

## Устранение неполадок и справочник

| Документ | Описание |
|----------|----------|
| [Частые проблемы](troubleshooting/01-common-issues.ru.md) | Проблемы с установкой, конфигурацией, провайдерами и сессиями |
| [Руководство по миграции](troubleshooting/02-migration-guide.ru.md) | Обновление устаревших конфигураций |
| [Справочник по CLI](reference/01-cli-reference.ru.md) | Подкоманды и флаги CLI |
| [Команды сессии](reference/02-session-commands.ru.md) | Интерактивные слеш-команды |
| [Справочник по конфигурации](reference/03-config-reference.ru.md) | Поля конфигурации и значения по умолчанию |
| [Переменные окружения](reference/04-environment-variables.ru.md) | Учётные данные, переопределения и переменные времени выполнения |

## См. также

- [Архитектура](dev/02-architecture.ru.md)
- [Справочник по CLI](reference/01-cli-reference.ru.md)
- [Частые проблемы](troubleshooting/01-common-issues.ru.md)
- [Репозиторий GitHub](https://github.com/muvon/octomind)
- [Issues](https://github.com/muvon/octomind/issues)
- [Discussions](https://github.com/muvon/octomind/discussions)
- [Библиотека провайдеров](https://github.com/muvon/octolib)
- [Шлюз OctoHub](https://github.com/Muvon/octohub)
