<div align="center">
  <a href="https://octomind.run">
    <img src="assets/logo.svg" width="560" alt="Octomind, open-source ИИ-агент для программирования" />
  </a>

  <h3>Open-source ИИ-агент для программирования, который тратит меньше токенов.</h3>

  [![CI](https://github.com/Muvon/octomind/actions/workflows/ci.yml/badge.svg)](https://github.com/Muvon/octomind/actions/workflows/ci.yml)
  [![Crates.io](https://img.shields.io/crates/v/octomind?style=flat-square&color=7c3aed)](https://crates.io/crates/octomind)
  [![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmuvon%2Foctomind%2Fbadges%2Fcoverage.json&style=flat-square)](https://github.com/muvon/octomind/actions/workflows/ci.yml)
  [![License](https://img.shields.io/badge/license-Apache%202.0-7c3aed?style=flat-square)](LICENSE)
  [![Stars](https://img.shields.io/github/stars/muvon/octomind?style=flat-square&color=7c3aed)](https://github.com/muvon/octomind/stargazers)

  [Сайт](https://octomind.run) · [Документация](https://octomind.run/docs/) · [Реестр tap](https://github.com/muvon/octomind-tap) · [Бенчмарки](#бенчмарки) · [Issues](https://github.com/muvon/octomind/issues)

  <a href="README.md">English</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.ja.md">日本語</a> |
  <a href="README.ko.md">한국어</a> |
  <a href="README.pt-br.md">Português (Brasil)</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.zh-cn.md">简体中文</a> |
  <a href="README.zh-tw.md">繁體中文</a>
</div>

---

Octomind читает и редактирует ваш код, запускает команды и тесты — в вашем терминале или в CI. На одной и той же модели, gpt-6.3-astra, он тратил 1.6M токенов на решённую задачу. Codex CLI тратил 2.9M, Pi — 3.1M, а [Freehand](https://github.com/microsoft/FreeHand), агент Microsoft с одним инструментом, — 1.7M. Каждый решил от 53 до 56 из 65 отдельных запусков, в которых агент получает один-единственный запрос. Мы делаем Octomind и проводили тест сами, и [каждый раунд опубликован](#octomind-против-codex-cli-freehand-и-pi-на-одной-и-той-же-модели).

<p align="center">
  <a href="https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gold--13-one-shots--2-long-run-sequences">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/bench-tokens-dark.svg">
      <img src="assets/bench-tokens-light.svg" width="100%" alt="Octomind против Codex CLI, Freehand и Pi на одной и той же модели, набор octobench GOLD, по 5 раундов на клиента. gpt-6.1-sol: в отдельных задачах оба решили 38 из 65, токенов на решение 3.4M у Codex CLI и 2.2M у Octomind, стоимость решения $0.59 и $0.45. gpt-6.2-astra: Codex CLI решил 56 из 65, Octomind 53 из 65, токенов на решение 3.0M и 1.5M, стоимость решения $1.85 и $1.15. gpt-6.3-astra: Freehand и Octomind решили по 54 из 65, токенов на решение 1.7M у Freehand и 1.6M у Octomind, стоимость решения $1.44 и $1.36. Pi решил 56 из 65, Codex CLI 53 из 65, токенов на решение 3.1M и 2.9M, стоимость решения $1.88 и $1.81">
    </picture>
  </a>
</p>

На графике — все три модели, которые мы тестировали. На gpt-6.1-sol Octomind тратил на решённую задачу примерно на треть меньше токенов, чем Codex CLI, а на gpt-6.2-astra — примерно вдвое меньше. Разница в числе решённых запусков слишком мала, чтобы называть победителя.

Octomind вмешивается в трёх случаях:

- **Контекст заканчивается.** Старые сообщения заменяются сводкой, а агент может дословно вернуть оригиналы. [Сжатие](doc/usage/08-compression.ru.md)
- **Команда нарушает ваши правила.** Octomind блокирует её до запуска. Правила вы пишете в файле, и пока не напишете, их нет. [Ограждения](#ограждения-правила-в-файле)
- **«Готово» на деле ещё не готово.** [Besydr](#besydr), плагин из настройки по умолчанию, сверяет работу с вашим запросом и отправляет агента доделывать, если чего-то не хватает. Код у него закрытый, и пока он бесплатен.

Используйте его со своим тарифом ChatGPT, API-ключом OpenAI, Anthropic, OpenRouter, DeepSeek или другого провайдера либо с моделью на своей машине. Сам Octomind — open source под Apache 2.0.

## Быстрый старт

**1. Установите** (macOS на Apple Silicon, Linux):

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
```

Про Windows, Homebrew и другие варианты см. [Установка](#установка).

**2. Выберите, откуда брать модели.** Один раз запустите octomind в терминале:

```bash
octomind
```

Перед записью конфигурации первый интерактивный запуск спрашивает, откуда брать модели:

- **Хаб Octomind** (рекомендуется): наш платный сервис моделей. Один вход через браузер, `auto` подбирает модель под каждую задачу, оплата купленными кредитами.
- **Ваш провайдер**: OpenRouter, OpenAI, Anthropic, DeepSeek, Ollama Cloud и любой другой провайдер, который поддерживает octomind. Octomind запрашивает ключ со скрытым вводом, сохраняет его в собственный `.env` (читать его можете только вы) и показывает список моделей провайдера на выбор. Одна модель может обслуживать и основного агента, и сжатие, или можно выбрать разные.
- **Ваш тариф ChatGPT**: выберите `chatgpt` и войдите через браузер. API-ключ не нужен.
- **На этом компьютере**: выберите `local` для любого сервера моделей, который вы запускаете. Ключ не нужен, а в списке будут модели этого сервера. Адрес по умолчанию — `localhost:11434`, его использует Ollama; для другого сервера задайте `LOCAL_API_URL`.
- **Пропустить**: оставить настройки из поставки (`octohub:auto`).

Чтобы изменить это позже, запустите `octomind configure`. Скрипты, ввод через пайп и запуски с `--format` этот вопрос не видят; они используют конфигурацию по умолчанию. [Besydr](#besydr), программа, которая проверяет работу агента, использует две свои модели. Обе по умолчанию `octohub:auto`, для этого нужен вход в хаб. Если вы выберете своего провайдера, запустите `octomind configure` ещё раз после первой сессии: к этому времени Octomind уже скачает Besydr, и настройка предложит задать его модели.

**3. Запустите агента** в своём проекте:

```bash
cd ~/your/project
octomind run developer
```

Теперь вы в сессии с агентом `developer`. Напишите, что нужно сделать. Он читает ваш код и запускает команды, не спрашивая разрешения. При первом запуске агент может установить свои инструменты и запросить учётные данные. Интерфейс — простая строка ввода с выводом в Markdown, поэтому он работает и по SSH, в `tmux` и в логах CI.

> `developer` берётся из [`muvon/tap`](https://github.com/muvon/octomind-tap), tap по умолчанию (общего git-репозитория с агентами), а не из вашей локальной конфигурации. Без имени `octomind run` запускает `default` из вашей конфигурации: `assistant`, ассистента общего назначения. Роль в вашей конфигурации с тем же именем, что у агента из tap, имеет приоритет над ним.

<p align="center">
  <a href="examples/fix-a-bug">
    <img src="examples/fix-a-bug/demo.gif" width="720" alt="Octomind исправляет ошибку с вложенными диапазонами, проходит все семь тестов и не меняет файл тестов">
  </a>
</p>

[Записанная демонстрация исправления ошибки](examples/fix-a-bug): два падающих теста, исправление агентом и независимый повторный прогон тестов.

## Настройки по умолчанию, о которых стоит знать

- **Команды запускаются без подтверждения.** Пока вы не напишете [правила](#ограждения-правила-в-файле), агент может делать всё, что позволяют его инструменты. В macOS и Linux `--sandbox` блокирует запись за пределами вашего проекта, кроме нескольких путей, например `~/.local/share` и временных папок. В Linux для этого нужно ядро с Landlock (5.13 или новее), без него ничего не блокируется. Доступ к сети и большую часть чтения песочница не блокирует. `--readonly` запускает агента, которому доступны только инструменты с пометкой «только чтение».
- **Лимита расходов нет, пока вы его не зададите.** `max_request_spending_threshold` ограничивает один запрос, а `max_session_spending_threshold` — всю сессию, оба в долларах США. При достижении лимита запроса запрос останавливается. При достижении лимита сессии сессия в терминале спрашивает, продолжать ли. Неинтерактивный запуск при любом из этих лимитов завершается с кодом выхода 75.
- **Одна часть — с закрытым кодом.** Octomind скачивает [Besydr](#besydr) при первом использовании. Чтобы работать без него, задайте `enabled = false` в его записи в конфигурации.
- **Отчёты об использовании включены.** В них никогда нет вашего кода или промптов. [Что отправляется и как это отключить](#телеметрия).

## Как это работает

Схема показывает один ход — от вашего сообщения до ответа: что получает модель, как она запускает инструменты, когда ход может завершиться и что запомнит следующая сессия. Цикл выполняет Octomind (слева). К [Besydr](https://besydr.com) (справа) он обращается в пяти точках.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-it-works-dark.svg">
  <img src="assets/how-it-works-light.svg" width="100%" alt="Две дорожки. Octomind (open source) выполняет цикл агента: запрос, сборка контекста (AGENTS.md и навыки, сжатие), модель, цикл инструментов (guards, инструменты MCP, hooks, остановка при повторах), конец хода, validators, ответ. Besydr (закрытый код, бесплатно вместе с Octomind, besydr.com) отвечает на пять событий этого цикла: при каждом запросе добавляет подходящие уроки и постоянные правила, перед инструментами может отклонить вызов, после инструментов сокращает большие результаты и добавляет заметки о зацикливании, когда модель говорит, что закончила, проверяет полноту выполнения, а по /done или при выходе извлекает уроки, которые вспоминаются в следующих сессиях">
</picture>

- **То, что видит модель,** собирается один раз на сообщение пользователя, а не на каждый раунд инструментов: `AGENTS.md`, навыки, правила которых совпали с запросом (стандартные папки с `SKILL.md`), и наборы инструментов, нужные этим навыкам (они запускают собственные MCP-серверы по требованию). Besydr добавляет несколько подходящих уроков из прошлого и ваши постоянные правила. [Навыки](doc/usage/15-skills.ru.md) · [Обучение](doc/usage/13-learning.ru.md)
- **Сжатие** заменяет старые ходы сводкой, когда разговор становится длинным, и сохраняет задачу и ваши последние сообщения. Исходные сообщения остаются в архиве сессии, а сводка указывает, из какого его блока взята каждая часть. Любой блок агент может вернуть дословно инструментом `recall`. Он приходит как обычный результат инструмента, поэтому предыдущие сообщения не меняются и кэш промптов остаётся действительным. [Сжатие](doc/usage/08-compression.ru.md)
- **Guards, hooks и validators** — это правила в `.agents/guardrails.toml` и скрипты, которые они вызывают. Никакая модель не решает, применяются ли они, и выполняются они раньше проверок Besydr. [Ограждения](doc/usage/18-guardrails.ru.md)
- **Повторяющиеся раунды инструментов** завершают ход с уведомлением, когда подряд прошло `max_identical_rounds` (по умолчанию 10) одинаковых раундов. Octomind делает это сам, с Besydr или без него.

### Besydr

[Besydr](https://besydr.com) планирует работу, проверяет её и учится на ней. Это отдельная программа с закрытым кодом, и пока она бесплатна вместе с Octomind. Сам Octomind — open source (Apache 2.0), он выполняет цикл агента, инструменты и ограждения.

Octomind запускает Besydr как плагин. В фиксированных точках цикла Octomind отправляет ему событие, ждёт ответа и применяет его:

| Когда | Что делает Besydr |
|---|---|
| Каждый запрос | Добавляет к тому, что видит модель, несколько подходящих уроков из прошлого и ваши постоянные правила |
| Перед вызовами инструментов | Проверяет раунд вызовов и отклоняет вызов, только когда подтверждает конфликт |
| После вызовов инструментов | Сокращает слишком большой результат до строк, нужных для задачи, и добавляет заметку, когда раунды повторяются или не приносят ничего нового |
| Модель говорит, что закончила | Проверяет работу по чек-листу, составленному из вашего запроса; пробелы возвращают агента к работе |
| `/done` или конец сессии | Извлекает уроки из сессии вашими же словами; следующие сессии вспоминают подходящие |

Besydr также создаёт и продвигает план, который показывает `/plan`. В новой конфигурации Besydr уже указан, и Octomind скачивает его при первом использовании; дальше один сервер Besydr обслуживает все ваши сессии. Он использует две свои модели, по умолчанию `octohub:auto`, для них нужен вход в хаб; если вы выберете своего провайдера, `octomind configure` предложит их задать. Поставьте `enabled = false` в его записи, чтобы запускать простой цикл агента без него. [Как Octomind запускает Besydr](doc/usage/14-supervisor.ru.md) · [Протокол плагинов](doc/integration/05-plugins.ru.md) · [Обучение](doc/usage/13-learning.ru.md) · [Документация Besydr](https://besydr.com/docs)

## Ограждения: правила в файле

Положите `.agents/guardrails.toml` в свой репозиторий, и Octomind будет применять его правила к каждой сессии, которую вы там запускаете. Не нужно ничего компилировать и не нужно ставить плагин. Никому не нужно ничего нажимать, поэтому правила работают и в CI, и в демоне, и в запусках по расписанию.

```toml
# Блокирует вид команд до их выполнения
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"
message = "rm -rf blocked."

# Блокирует push, пока агент не выполнит git status в этой сессии
[[guard]]
match   = "shell(command=git push)"
when    = ["-shell(command=git status)"]
message = "Выполните git status и проверьте изменения перед push."
```

| Уровень | Когда выполняется | Что делает |
|---|---|---|
| **Guards** | Перед вызовом инструмента | Блокируют вызов по его capability (виду инструмента, например `shell`), по аргументам (регулярное выражение) и по тому, что уже выполнялось в сессии. Вместо результата агент получает ваше сообщение. |
| **Hooks** | После результата инструмента | Запускают ваш скрипт. Если он завершается с ненулевым кодом, агент получает его stdout как сообщение и может исправить ошибку линтера или форматирования в том же ходе. |
| **Validators** | После хода | Запускают ваш скрипт, когда агент заканчивает. Если он завершается с ненулевым кодом, агент получает его stdout и начинает ещё один ход, так что никому не нужно одобрять изменение вручную. |

Если вы знаете хуки Claude Code: guard — это запрет `PreToolUse`, записанный в TOML, без скрипта. Hooks из этой таблицы соответствуют `PostToolUse`, а validators — `Stop`.

Примеры скриптов для hooks и validators: [руководство по ограждениям](doc/usage/18-guardrails.ru.md).

## Где он работает

Запустить его можно пятью способами. Ваши роли, инструменты и ограждения одинаково работают во всех.

| Интерфейс | Для чего | Документация |
|---|---|---|
| Интерактивный CLI | Повседневная работа в любой области | [Сессии](doc/usage/05-sessions.ru.md) |
| Неинтерактивный (`--format plain` / `jsonl`) | CI, скрипты, задания по расписанию | [Справочник CLI](doc/reference/01-cli-reference.ru.md) |
| Демон + `send` | Фоновые агенты, постоянный мониторинг | [Демон и hooks](doc/integration/03-daemon-and-hooks.ru.md) |
| WebSocket (`octomind server`) | Плагины IDE, дашборды, интеграции | [Сервер WebSocket](doc/integration/01-websocket-server.ru.md) |
| ACP (`octomind acp`) | Агент внутри Zed, JetBrains, VS Code, Neovim или любого редактора с ACP | [Протокол ACP](doc/integration/02-acp-protocol.ru.md) |

```bash
# Интерактивно
octomind run developer

# Неинтерактивно — CI, скрипты, автоматизация
echo "Explain the auth module" | octomind run developer --format plain

# Демон — оставьте работать и обращайтесь к нему из другого терминала
echo "watch the build" | octomind run --name watcher --daemon --format jsonl
octomind send --name watcher "run the test suite"
```

Нужны машиночитаемые результаты? Передайте `--schema schema.json`, чтобы ограничить финальный ответ схемой JSON Schema (нужна модель с поддержкой структурированного вывода). См. [Структурированный вывод](doc/usage/11-structured-output.ru.md).

## Возможности

| Возможность | Что вы получаете | Подробнее |
|---|---|---|
| **Агенты и tap** | Упакованные агенты с моделью, промптом, MCP-серверами и разрешениями; зависимости их инструментов устанавливаются при первом использовании | [Система tap](doc/integration/04-tap-system.ru.md) |
| **Модели** | Хаб Octomind, ваш тариф ChatGPT, собственный API-ключ или локальная модель; при желании для каждой роли своя | [Провайдеры и модели](doc/usage/04-providers.ru.md) |
| **Роли** | Модель, системный промпт и инструменты для каждой роли | [Роли](doc/usage/06-roles.ru.md) |
| **Workflows** | Многошаговые конвейеры, у каждого шага своя модель и набор инструментов | [Workflows](doc/usage/09-workflows.ru.md) |
| **MCP-клиент** | Серверы stdio и Streamable HTTP с OAuth; серверы можно включать и выключать посреди сессии | [Инструменты MCP](doc/usage/07-mcp-tools.ru.md) |
| **Agent Skills** | Стандартные навыки `SKILL.md` из пространства имён tap текущей сессии, из `.agents/skills/` проекта и из `~/.agents/skills/`, в этом порядке. Активируются по требованию, поэтому контекст остаётся небольшим | [Навыки](doc/usage/15-skills.ru.md) |
| **Локальные инструменты проекта** | Исполняемые скрипты в `.agents/tools/` автоматически регистрируются как инструменты | [Локальные инструменты](doc/usage/17-local-tools.ru.md) |
| **Плагины и `AGENTS.md`** | Agent Plugins (`plugin.json` + навыки + `mcp.json`) из tap, `.agents/plugins/` или `~/.config/agents/plugins/`; `AGENTS.md` проекта загружается при старте сессии | [Конфигурация](doc/usage/03-configuration.ru.md) |
| **Besydr** | Планирует работу, проверяет, что она сделана, сокращает длинный вывод инструментов и хранит уроки по проектам и ролям | [Besydr](#besydr) |
| **Песочница** | `--sandbox` блокирует запись за пределами рабочего каталога, кроме нескольких путей, например `~/.local/share` и временных папок. Использует Landlock (Linux) или Seatbelt (macOS); ограничение наследуют каждая команда оболочки, MCP-сервер и субагент | [Справочник конфигурации](doc/reference/03-config-reference.ru.md) |
| **Экономия токенов** | Стоимость считается с учётом цен кэша промптов, а сжатие запускается, когда должно сэкономить больше, чем стоит | [Экономия токенов](doc/usage/16-token-efficiency.ru.md) |

### Агенты

Агент — это один файл, `agents/<name>/default.toml`. В нём промпт, модель, MCP-серверы и разрешения на инструменты, а писать код не нужно. Специальные знания приходят из навыков, которые загружаются, когда ваш запрос им подходит. Агентами делятся через [tap](doc/integration/04-tap-system.ru.md) — git-репозиторий, который могут подключить другие. В приватный tap можно добавить свои варианты агента, например `acme:reviewer`.

```bash
octomind run developer            # инженерная работа
octomind run doctor               # вопросы о здоровье
octomind run lawyer               # юридические вопросы; процедуры конкретных юрисдикций — это навыки
OCTOMIND_SKILLS=doctor-blood-tests octomind run doctor   # заранее загрузить один специальный навык
octomind run developer --readonly # работают только инструменты с пометкой read-only
```

При запуске агента его файл скачивается из tap, устанавливаются нужные ему программы, собираются его учётные данные, запускаются нужные MCP-серверы и открывается сессия.

Создайте и зарегистрируйте свой:

```bash
octomind tap init yourteam/my-tap   # создать каркас, проверить, выполнить git init и зарегистрировать локально
octomind tap yourteam/my-tap        # на другой машине, после публикации на GitHub
```

Префикс `octomind-` добавляется автоматически: `yourteam/my-tap` соответствует репозиторию
`yourteam/octomind-my-tap`.

## Бенчмарки

Измерено на [octobench](https://github.com/Muvon/octobench), бенчмарке, собранном из слитых пул-реквестов open source проектов. Каждый агент работает в репозитории до исправления; пройдена задача или нет, решают скрытые тесты из слитого исправления. Это опубликованные результаты, а не измерение этой копии репозитория.

### Octomind против Codex CLI, Freehand и Pi на одной и той же модели

Набор GOLD в octobench — это 13 отдельных задач и две последовательности по 15 ходов, которые не помещаются в контекстное окно модели. Для каждой модели Octomind и один из других клиентов пять раз прошли набор с одинаковыми уровнем рассуждения и контекстным окном, с 8 ноября по 27 декабря 2026 года. Pi и Codex CLI тоже пять раз прошли набор на gpt-6.3-astra, с 23 по 27 декабря. Решение — это пройденная отдельная задача или пройденный ход последовательности.

| Модель | Клиент | Решено отдельных задач | Пройдено ходов последовательностей | Токенов на решение | Стоимость решения |
|---|---|---|---|---|---|
| gpt-6.1-sol | Codex CLI | 38/65 | 140/140 | 3.4M | $0.59 |
| | Octomind | 38/65 | 140/140 | 2.2M | $0.45 |
| gpt-6.2-astra | Codex CLI | 56/65 | 136/140 | 3.0M | $1.85 |
| | Octomind | 53/65 | 134/140 | 1.5M | $1.15 |
| gpt-6.3-astra | Codex CLI | 53/65 | 140/140 | 2.9M | $1.81 |
| | Freehand | 54/65 | 140/140 | 1.7M | $1.44 |
| | Pi | 56/65 | 140/140 | 3.1M | $1.88 |
| | Octomind | 54/65 | 140/140 | 1.6M | $1.36 |

- **Столько же решений, меньше токенов, чем у Codex CLI.** На gpt-6.1-sol оба клиента решили 38 из 65 отдельных запусков и все 140 оцениваемых ходов последовательностей. Раунд занял 76.6M токенов у Octomind и 122.4M у Codex CLI.
- **Разница в решениях на gpt-6.2-astra не является явной.** Codex CLI решил 56 отдельных запусков, Octomind 53; парный тест octobench даёт p=0.45. Раунд занял 54.5M токенов у Octomind и 114.8M у Codex CLI.
- **Почти вровень с Freehand на gpt-6.3-astra.** Оба решили 54 из 65 отдельных запусков и прошли все 140 оцениваемых ходов последовательностей. Раунд стоил $52.78 в Octomind и $55.94 в Freehand: общее число токенов близко, но Freehand чаще платил полную цену за ввод и написал больше вывода ([почему стоимость различается](https://octomind.run/blog/octomind-vs-freehand)).
- **Octomind потратил меньше токенов на самой длинной последовательности, Freehand — на большинстве остального.** Последовательность DuckDB заняла в медиане 16.3M токенов у Octomind и 29.9M у Freehand. Freehand потратил меньше токенов на последовательности ESLint (2.2M против 6.4M) и на 12 из 13 отдельных задач. При сравнении по элементам, на том, что решили оба, Freehand был и дешевле (индекс относительной стоимости 0.80 против 1.11), а его раунды занимали меньше времени агента (2.8 часа против 3.6).
- **Pi и Codex CLI потратили больше токенов на gpt-6.3-astra.** [Pi](https://www.npmjs.com/package/@earendil-works/pi-coding-agent) решил 56 из 65 отдельных запусков, Codex CLI 53, и это не явная разница; оба прошли все 140 оцениваемых ходов последовательностей. Раунд занял 120.9M токенов у Pi и 110.8M у Codex CLI, почти все они прочитаны из кэша, и 4.3 и 3.1 часа времени агента. Раунд занял 63.9M токенов у Octomind и 64.6M у Freehand.
- **Опубликованы все раунды.** Сводные таблицы: [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-61-sol) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-62-astra) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/BENCHMARK.md#gpt-63-astra). Записи по раундам: Codex CLI [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/codex-gpt-6.3-astra.md), Freehand [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/freehand-gpt-6.3-astra.md), Pi [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/pi-gpt-6.3-astra.md), Octomind [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/gold/results/octomind-gpt-6.3-astra.md). Как выбирали набор задач: [GOLD.md](https://github.com/Muvon/octobench/blob/156068ba43ecccffd3182f81b329b2aaaa2633d2/docs/GOLD.md).

### Четыре агента на 25 задачах

Прогон от 30 июля 2026 года: **25 задач, собранных из слитых пул-реквестов** на Python, PHP, Rust, C++ и JavaScript, четыре агента. Claude Code, Codex и opencode работали без настройки. Octomind работал с настройками, подогнанными под glm-5.2, и в сборке с дополнительной проверкой, которая возвращает агента к работе, если он остановился слишком рано.

| | решено | судья Σ / 2500 | стоимость | общее время |
|---|---|---|---|---|
| **octomind + glm-5.2** | **24/25** | **2264** | $63.43 | 3.6h |
| claude code + claude-opus-5 | 23/25 | 2262 | $81.79 | 6.7h |
| codex + gpt-5.6-sol | 21/25 | 2127 | $14.86 | 1.0h |
| opencode + glm-5.2 | 19/25 | 2093 | $129.54 | 3.3h |

- **Харнесс имеет значение.** opencode использовал ту же модель и тот же эндпоинт; octomind решил 24 против 19 примерно за половину стоимости. Это сравнение харнессов целиком, включая подогнанные настройки octomind, а не отдельных функций.
- **glm-5.2 без кэширования промптов.** Он платил полную цену за входные токены, а у Opus около 97% повторного чтения контекста оплачивалось по кэш-тарифу. octomind всё равно обошёл claude code по решениям, стоимости и общему времени. codex был дешевле и быстрее, но решил меньше задач.
- **Воспроизводимо.** Таблица по задачам, артефакты и инструкция по воспроизведению: [BENCHMARK.md](https://github.com/Muvon/octobench/blob/8aa39684ff6103782aacb1bd79ea98e96e50d6cf/BENCHMARK.md). Подробности: [статья в блоге](https://octomind.run/blog/coding-agent-benchmark-real-prs).

## Установка

| Способ | Команда |
|---|---|
| **Скрипт установки** (рекомендуется) | `curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh \| bash` |
| **Скрипт установки** (Windows PowerShell) | `irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 \| iex` |
| **Homebrew** (macOS) | `brew install muvon/tap/octomind` |
| **Scoop** (Windows) | `scoop bucket add muvon https://github.com/Muvon/scoop-bucket`, затем `scoop install muvon/octomind` |
| **Cargo** (Rust 1.95+) | `cargo install octomind` |
| **Docker** | `docker run --rm ghcr.io/muvon/octomind --help` |
| **Из исходников** | `git clone https://github.com/muvon/octomind.git && cd octomind && cargo build --release` |

Скрипт установки определяет вашу ОС и архитектуру (Linux на x86_64/aarch64, macOS на Apple Silicon) и ставит программу в `~/.local/bin/`. Чтобы изменить каталог, передайте `--install-dir <DIR>` или задайте `OCTOMIND_INSTALL_DIR`. В Windows (x86_64/aarch64) `install.ps1` ставит в `%LOCALAPPDATA%\octomind\bin` и добавляет этот каталог в пользовательский `PATH`; он тоже учитывает `OCTOMIND_INSTALL_DIR` и `OCTOMIND_VERSION`. `install.sh` по-прежнему работает из Git Bash или MSYS2.

**Команда не найдена?** Добавьте каталог установки в `PATH`:

```bash
export PATH="$HOME/.local/bin:$PATH"
```

Для сборки из исходников нужен `protoc`; требования для каждой ОС описаны в [Сборке из исходников](doc/dev/01-building-from-source.ru.md).

Проверьте:

```bash
octomind --version
octomind config      # создать конфигурацию по умолчанию
octomind run         # начать первую сессию
```

Автодополнение для оболочки: `octomind completion <bash|zsh|fish|elvish|powershell>`.

### Доступ к моделям

Запустите `octomind configure` в любой момент, чтобы переключиться между hub и своим провайдером. Команда меняет только два имени модели (основной и для сжатия) и сохраняет остальную конфигурацию вместе с комментариями. Если вы выберете своего провайдера и Besydr установлен, команда также предложит настроить две модели Besydr.

**Хаб Octomind** — выберите hub в `octomind configure` или выполните `octomind login` (вы подтверждаете код в браузере, как в `gh auth login`). В обоих случаях ключ хаба сохраняется на вашей машине. Конфигурация по умолчанию уже использует `octohub:auto`. [Подробнее](https://octomind.run/hub).

**Тариф ChatGPT** — выберите `chatgpt` в `octomind configure` и войдите через браузер. Тогда Octomind использует ваш тариф вместо API-ключа.

**Свой ключ** — выберите своего провайдера в `octomind configure`. Чтобы настроить вручную, задайте переменную окружения провайдера (`OPENROUTER_API_KEY`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `DEEPSEEK_API_KEY`, …) и укажите модели этого провайдера в конфигурации. Модель сжатия по умолчанию тоже `octohub:auto`, поэтому измените обе:

```toml
[model]
name = "anthropic:claude-sonnet-5-5"

[compression.model]
name = "anthropic:claude-haiku-5-5"
```

О провайдерах и переопределениях для ролей: [Провайдеры и модели](doc/usage/04-providers.ru.md).

## Конфигурация

Конфигурация лежит в `~/.local/share/octomind/config/config.toml` на macOS и Linux и в `%LOCALAPPDATA%/octomind/config/` на Windows. Корневой каталог данных можно переопределить через `OCTOMIND_DATA_DIR`.

```bash
octomind config --show       # показать текущую конфигурацию
octomind config --validate   # проверить конфигурацию
```

Любое значение можно переопределить на один запуск через `-c`:

```bash
octomind run -c max_identical_rounds=0
```

В Unix сначала убедитесь, что запущенный процесс — это Octomind 0.80.2 или новее; старые версии могут завершиться по SIGHUP.
Затем отправьте `kill -HUP <pid>` работающему `octomind run`, `octomind acp` или `octomind server`, чтобы
[перечитать конфигурацию без перезапуска](doc/usage/03-configuration.ru.md#перезагрузка-конфигурации-работающего-процесса-unix).

Полный справочник: [Справочник конфигурации](doc/reference/03-config-reference.ru.md) · [Переменные окружения](doc/reference/04-environment-variables.ru.md).

### Команды сессии

| Команда | Описание |
|---|---|
| `/help` | Показать все команды |
| `/info` | Расход токенов и стоимость |
| `/model anthropic:claude-sonnet-5-5` | Сменить модель посреди сессии |
| `/role developer` | Переключиться на настроенную роль или агента из tap |
| `/new Review auth` | Начать новую сессию (название необязательно) |
| `/done` | Принудительно сжать контекст (с плагином Besydr также запускает извлечение уроков) |
| `/exit` | Выйти из сессии |

Полный список: [Команды сессии](doc/reference/02-session-commands.ru.md).

### Телеметрия

Octomind отправляет данные об использовании: какие команды, инструменты и модели используются, а также длительности, количество токенов, виды ошибок и файл и строку исходников Octomind, где произошла паника. Отчёты анонимны, если вы не вошли в хаб Octomind; если вошли, они привязываются к вашему аккаунту. В них никогда нет вашего кода, промптов, путей к файлам, аргументов инструментов или значений переменных окружения. При первом запуске в терминале Octomind один раз сообщает, что телеметрия включена, а `OCTOMIND_TELEMETRY=log` печатает данные вместо отправки. Отключить можно любым из трёх способов:

```bash
export DO_NOT_TRACK=1          # общий для разных инструментов стандарт, учитывается первым
export OCTOMIND_TELEMETRY=0    # для следующих команд в этой оболочке
# или задайте `telemetry = false` в config.toml
```

Точный список полей: [Телеметрия](doc/reference/04-environment-variables.ru.md#телеметрия).

## Документация

| Начните здесь | Глубже | Интеграция | Справочник |
|---|---|---|---|
| [Установка](doc/usage/01-installation.ru.md) | [Роли](doc/usage/06-roles.ru.md) | [Сервер WebSocket](doc/integration/01-websocket-server.ru.md) | [CLI](doc/reference/01-cli-reference.ru.md) |
| [Быстрый старт](doc/usage/02-quickstart.ru.md) | [Workflows](doc/usage/09-workflows.ru.md) | [Протокол ACP](doc/integration/02-acp-protocol.ru.md) | [Конфигурация](doc/reference/03-config-reference.ru.md) |
| [Конфигурация](doc/usage/03-configuration.ru.md) | [Сжатие](doc/usage/08-compression.ru.md) | [Демон и hooks](doc/integration/03-daemon-and-hooks.ru.md) | [Команды сессии](doc/reference/02-session-commands.ru.md) |
| [Провайдеры и модели](doc/usage/04-providers.ru.md) | [Ограждения](doc/usage/18-guardrails.ru.md) | [Интеграция с редакторами](doc/usage/12-editor-integration.ru.md) | [Переменные окружения](doc/reference/04-environment-variables.ru.md) |

Полный указатель: [doc/README.md](doc/README.ru.md) · Онлайн: [octomind.run/docs](https://octomind.run/docs/).

## Участие в разработке

Больше всего помогают **агенты и навыки**. Кардиолог мог бы опубликовать навык `doctor-medication-info`, налоговый юрист — `lawyer-us-law`, исследователь безопасности — `security-code-review`. Для этого нужен один файл `SKILL.md`, и каждый с такой задачей получает агента, который знает эту область.

- [Как написать агента для tap](https://github.com/muvon/octomind-tap)
- [Открытые issues](https://github.com/Muvon/octomind/issues/171)

Вклад в код тоже приветствуется. Настройте хуки и перед отправкой прогоните все проверки:

```bash
pip install pre-commit && pre-commit install
make dev    # проверка форматирования, check, Clippy на 4 наборах feature, отладочные тесты
```

Коммиты следуют [Conventional Commits](https://www.conventionalcommits.org). Полное руководство, обзор архитектуры и соглашения по коду: [CONTRIBUTING.md](CONTRIBUTING.md) · внутреннее устройство: [Архитектура](doc/dev/02-architecture.ru.md).

Участие в сообществе регулируется нашим [кодексом поведения](CODE_OF_CONDUCT.md). Об уязвимостях сообщайте приватно по [политике безопасности](SECURITY.md).

## Лицензия

Apache License 2.0 — см. [LICENSE](LICENSE).

---

<div align="center">
  <strong>Octomind</strong> от <a href="https://muvon.io">Muvon</a> · <a href="https://octomind.run">Сайт</a> · <a href="https://octomind.run/docs/">Документация</a>
</div>
