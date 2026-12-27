<div align="center">
  <a href="https://octomind.run">
    <img src="assets/logo.svg" width="560" alt="Octomind — open source харнесс для агента-программиста" />
  </a>

  <h3>Open source агент для программирования в вашем терминале. Используйте его с той моделью, которую выберете.</h3>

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

Octomind читает и редактирует ваш код, запускает команды и ищет по репозиторию. Он работает с OpenAI, Anthropic, OpenRouter, DeepSeek, Ollama и другими провайдерами. Он не просит подтверждать каждый вызов инструмента: то, чего агенту делать нельзя, вы описываете [правилами](#ограждения-политика-как-код) в файле, поэтому тот же агент может работать в CI без присмотра. По умолчанию такого файла нет, и агенту доступны все инструменты, разрешённые его ролью.

Установите его на macOS (Apple Silicon) или Linux и запустите в своём проекте. При первом запуске он спросит, какого провайдера моделей использовать. [Windows, Homebrew и другие варианты](#установка).

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
cd ~/your/project
octomind run developer
```

На той же модели, что и Codex CLI, Octomind тратил примерно на треть меньше токенов на решённую задачу на gpt-6.1-sol и вдвое меньше на gpt-6.2-astra. В сравнении с [Freehand](https://github.com/microsoft/FreeHand), агентом Microsoft с одним инструментом, на gpt-6.3-astra он решил столько же отдельных задач примерно с тем же числом токенов на решение:

<p align="center">
  <a href="https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gold--13-one-shots--2-long-run-sequences">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/bench-tokens-dark.svg">
      <img src="assets/bench-tokens-light.svg" width="100%" alt="Octomind против Codex CLI, Freehand и Pi на одной и той же модели, набор octobench GOLD, по 5 раундов на клиента. gpt-6.1-sol: в отдельных задачах оба решили 38 из 65, токенов на решение 3.4M у Codex CLI и 2.2M у Octomind, стоимость решения $0.59 и $0.45. gpt-6.2-astra: Codex CLI решил 56 из 65, Octomind 53 из 65, токенов на решение 3.0M и 1.5M, стоимость решения $1.85 и $1.15. gpt-6.3-astra: Freehand и Octomind решили по 54 из 65, токенов на решение по 1.7M, стоимость решения $1.45 у Freehand и $1.37 у Octomind. Отдельная пара на gpt-6.3-astra: Pi решил 56 из 65, Codex CLI 53 из 65, токенов на решение 3.1M и 2.9M, стоимость решения $1.88 и $1.81">
    </picture>
  </a>
</p>

Доли решённых отдельных задач совпали на gpt-6.1-sol и, в паре с Freehand, на gpt-6.3-astra и не показали явной разницы на gpt-6.2-astra (56 из 65 у Codex CLI, 53 из 65 у Octomind). Pi и Codex CLI прошли gpt-6.3-astra отдельной парой и решили 56 и 53 из 65. [Числа и записи по раундам](#octomind-против-codex-cli-freehand-и-pi-на-одной-и-той-же-модели).

<p align="center">
  <a href="examples/fix-a-bug">
    <img src="examples/fix-a-bug/demo.gif" width="720" alt="Octomind исправляет ошибку с вложенными диапазонами, проходит все семь тестов и не меняет файл тестов">
  </a>
</p>

[Записанная демонстрация исправления ошибки](examples/fix-a-bug): два падающих теста, исправление агентом и независимый повторный прогон тестов.

Octomind — open source под лицензией Apache 2.0. Установка по умолчанию также скачивает [Besydr](#besydr), бесплатный плагин с закрытым кодом, который планирует работу, проверяет её и учится на ней. Выключается одной строкой конфигурации.

## Как это работает

Схема показывает один ход — от вашего сообщения до ответа: что получает модель, как она запускает инструменты, когда ход может завершиться и что запомнит следующая сессия. Цикл выполняет Octomind (слева). К [Besydr](https://besydr.com) (справа) он обращается в пяти точках.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-it-works-dark.svg">
  <img src="assets/how-it-works-light.svg" width="100%" alt="Две дорожки. Octomind (open source) выполняет цикл агента: запрос, сборка контекста (AGENTS.md и навыки, сжатие), модель, цикл инструментов (guards, инструменты MCP, hooks, остановка при повторах), конец хода, validators, ответ. Besydr (закрытый код, бесплатно вместе с Octomind, besydr.com) отвечает на пять событий этого цикла: при каждом запросе добавляет подходящие уроки и постоянные правила, перед инструментами может отклонить вызов, после инструментов сокращает большие результаты и добавляет заметки о зацикливании, когда модель говорит, что закончила, проверяет полноту выполнения, а по /done или при выходе извлекает уроки, которые вспоминаются в следующих сессиях">
</picture>

- **То, что видит модель,** собирается один раз на сообщение пользователя, а не на каждый раунд инструментов: `AGENTS.md`, навыки, правила которых совпали с запросом (стандартные папки с `SKILL.md`), и наборы инструментов, нужные этим навыкам (они запускают собственные MCP-серверы по требованию). Besydr добавляет несколько подходящих уроков из прошлого и ваши постоянные правила. [Навыки](doc/usage/15-skills.ru.md) · [Обучение](doc/usage/13-learning.ru.md)
- **Сжатие** заменяет старые ходы сводкой, когда разговор становится длинным. Исходные сообщения остаются в архиве сессии, а сводка указывает, из какого его блока взята каждая часть. Любой блок агент может вернуть дословно инструментом `recall`. Он приходит как обычный результат инструмента, поэтому предыдущие сообщения не меняются и кэш промптов остаётся действительным. [Сжатие](doc/usage/08-compression.ru.md)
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

Besydr также создаёт и продвигает план, который показывает `/plan`. В новой конфигурации Besydr уже указан, и Octomind скачивает его при первом использовании; дальше один сервер Besydr обслуживает все ваши сессии. Поставьте `enabled = false` в его записи, чтобы запускать простой цикл агента без него. [Как Octomind запускает Besydr](doc/usage/14-supervisor.ru.md) · [Протокол плагинов](doc/integration/05-plugins.ru.md) · [Обучение](doc/usage/13-learning.ru.md) · [Документация Besydr](https://besydr.com/docs)

## Почему Octomind?

Octomind создан для долгих задач и для запусков, за которыми никто не следит:

- **Правила в файле вместо окон подтверждения.** [Ограждения](doc/usage/18-guardrails.ru.md) — это правила в TOML и скрипты: guards выполняются перед вызовом инструмента, hooks — после его результата, validators — после хода. Ничего не нужно нажимать, поэтому они работают и в CI, демонах и запусках по расписанию.
- **Опубликованные бенчмарки.** Задачи, записи по раундам и инструкция по воспроизведению доступны из раздела [бенчмарков](#бенчмарки).
- **Готовые агенты.** `octomind run developer` загружает упакованного агента (промпт, модель, MCP-серверы, разрешения на инструменты) из [tap](doc/integration/04-tap-system.ru.md). Агент — это один файл, `agents/<name>/default.toml`, а его специализации — навыки, которые загружаются, когда ваш запрос им соответствует; приватный tap может добавить варианты вроде `acme:reviewer`. Своих агентов можно опубликовать одним репозиторием.
- **Длинные сессии.** [Сжатие](doc/usage/08-compression.ru.md) сокращает старую часть длинного разговора и сохраняет задачу и ваши последние сообщения.
- **Изучает проект по ходу работы.** Через [Besydr](https://besydr.com) ваши исправления и правила становятся уроками: они цитируют ваши слова, привязаны к проекту и роли и возвращаются в следующих сессиях. [Обучение](doc/usage/13-learning.ru.md)
- **Любая модель, любой бюджет.** Используйте хаб Octomind или свой ключ (OpenRouter, Anthropic, OpenAI, DeepSeek, Ollama и другие), выбирайте модель для каждой роли и ограничивайте расходы на запрос и на сессию. При достижении лимита сессии терминальная сессия спрашивает y/N, при достижении лимита запроса — останавливает запрос. Неинтерактивный запуск в обоих случаях останавливается с кодом выхода 75.
- **Конфигурация на обычном TOML.** Модели, инструменты, роли, ограждения и бюджеты задаются в TOML-файлах, без написания кода.

```bash
# Интерактивно
octomind run developer

# Неинтерактивно — CI, скрипты, автоматизация
echo "Explain the auth module" | octomind run developer --format plain

# Демон — оставьте работать и обращайтесь к нему из другого терминала
echo "watch the build" | octomind run --name watcher --daemon --format jsonl
octomind send --name watcher "run the test suite"
```

## Быстрый старт

**1. Установите** (macOS, Linux):

```bash
curl -fsSL https://raw.githubusercontent.com/muvon/octomind/master/install.sh | bash
```

В Windows, в PowerShell:

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

В macOS можно установить и через Homebrew:

```bash
brew install muvon/tap/octomind
```

**2. Выберите, откуда брать модели.** Один раз запустите octomind в терминале:

```bash
octomind
```

Перед записью конфигурации первый интерактивный запуск спрашивает, откуда брать модели:

- **Octomind hub** (рекомендуется): один вход через браузер, `auto` подбирает модель под каждую задачу, оплата из купленных кредитов.
- **Ваш провайдер**: OpenRouter, OpenAI, Anthropic, DeepSeek, Ollama Cloud и любой другой провайдер, которого поддерживает octomind. Octomind запрашивает ключ со скрытым вводом, сохраняет его в собственный `.env` (читать его можете только вы) и показывает список моделей провайдера на выбор. Одна модель может обслуживать и основного агента, и сжатие, или можно выбрать разные.
- **На этом компьютере**: выберите `local` для любого сервера моделей, который вы запускаете. Ключ не нужен, а в списке будут модели этого сервера. Адрес по умолчанию — `localhost:11434`, его использует Ollama; для другого сервера задайте `LOCAL_API_URL`. У Besydr свои настройки моделей.
- **Пропустить**: оставить настройки из поставки (`octohub:auto`).

Чтобы изменить это позже, запустите `octomind configure`. Скрипты, ввод через пайп и запуски с `--format` этот экран не видят; они используют конфигурацию по умолчанию.

**3. Запустите агента** в своём проекте:

```bash
cd ~/your/project
octomind run developer
```

Теперь вы в сессии с агентом `developer`. Он сам читает ваш код и запускает команды. Интерфейс — простая строка ввода с отрисовкой markdown: осваивать TUI не нужно, поэтому он работает по SSH, в `tmux` и в логах CI. При первом запуске агент может установить свои инструменты и запросить учётные данные.

> `developer` берётся из tap по умолчанию [`muvon/tap`](https://github.com/muvon/octomind-tap), а не из вашей локальной конфигурации. Простой `octomind run` запускает роль `default` из конфигурации, `assistant`, то есть глобального ассистента. Роль в вашей конфигурации с тем же именем, что у агента из tap, имеет приоритет над ним.

## Бенчмарки

Измерено на [octobench](https://github.com/Muvon/octobench), бенчмарке, собранном из слитых пул-реквестов open source проектов. Каждый агент работает в репозитории до исправления; пройдена задача или нет, решают скрытые тесты из слитого исправления. Это опубликованные результаты, а не измерение этой копии репозитория.

### Octomind против Codex CLI, Freehand и Pi на одной и той же модели

Набор GOLD в octobench — это 13 отдельных задач и две последовательности по 15 ходов, которые не помещаются в контекстное окно модели. Для каждой модели Octomind и один из других клиентов пять раз прошли набор с одинаковыми уровнем рассуждения и контекстным окном, с 8 ноября по 23 декабря 2026 года. Затем Pi и Codex CLI прошли набор на gpt-6.3-astra второй парой, тоже пять раз, с 23 по 27 декабря. Решение — это пройденная отдельная задача или пройденный ход последовательности.

| Модель | Клиент | Решено отдельных задач | Пройдено ходов последовательностей | Токенов на решение | Стоимость решения |
|---|---|---|---|---|---|
| gpt-6.1-sol | Codex CLI | 38/65 | 140/140 | 3.4M | $0.59 |
| | Octomind | 38/65 | 140/140 | 2.2M | $0.45 |
| gpt-6.2-astra | Codex CLI | 56/65 | 136/140 | 3.0M | $1.85 |
| | Octomind | 53/65 | 134/140 | 1.5M | $1.15 |
| gpt-6.3-astra | Freehand | 54/65 | 140/140 | 1.7M | $1.45 |
| | Octomind | 54/65 | 137/140 | 1.7M | $1.37 |
| gpt-6.3-astra, вторая пара | Pi | 56/65 | 140/140 | 3.1M | $1.88 |
| | Codex CLI | 53/65 | 140/140 | 2.9M | $1.81 |

- **Столько же решений, меньше токенов, чем у Codex CLI.** На gpt-6.1-sol оба клиента решили 38 из 65 отдельных запусков и все 140 оцениваемых ходов последовательностей. Раунд занял 76.6M токенов у Octomind и 122.4M у Codex CLI.
- **Разница в решениях на gpt-6.2-astra не является явной.** Codex CLI решил 56 отдельных запусков, Octomind 53; парный тест octobench даёт p=0.45. Раунд занял 54.5M токенов у Octomind и 114.8M у Codex CLI.
- **Почти вровень с Freehand на gpt-6.3-astra.** Оба решили 54 из 65 отдельных запусков. Раунд стоил $52.47 в Octomind и $56.05 в Freehand: общее число токенов близко, но Freehand чаще платил полную цену за ввод и написал больше вывода ([почему стоимость различается](https://octomind.run/blog/octomind-vs-freehand)). Octomind не прошёл три хода последовательностей, Freehand ни одного; все три неудачи пришлись на проверки, о которых в исходном запросе не говорилось ([поправка к протоколу](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/PROTOCOL.md#amendments)).
- **Octomind потратил меньше токенов на самой длинной последовательности, Freehand — на большинстве остального.** Последовательность DuckDB заняла в медиане 16.3M токенов у Octomind и 29.9M у Freehand. Freehand потратил меньше токенов на последовательности ESLint (2.4M против 5.6M) и на 12 из 13 отдельных задач. При сравнении по элементам, на том, что решили оба, Freehand был и дешевле (индекс относительной стоимости 0.82 против 1.09), а его раунды занимали меньше времени агента (2.8 часа против 3.6).
- **Pi и Codex CLI прошли gpt-6.3-astra отдельной парой.** [Pi](https://www.npmjs.com/package/@earendil-works/pi-coding-agent) решил 56 из 65 отдельных запусков, Codex CLI 53, и это не явная разница; оба прошли все 140 оцениваемых ходов последовательностей. Раунд занял 120.9M токенов у Pi и 110.8M у Codex CLI, почти все они прочитаны из кэша, и 4.3 и 3.1 часа времени агента. В первой паре раунд занял 63.2M токенов у Octomind и 64.8M у Freehand. Пары запускались в разные даты, и один запрос ESLint был сформулирован иначе ([поправка к протоколу](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/PROTOCOL.md#amendments)), поэтому числа из разных пар показывают масштаб и не являются контролируемым сравнением.
- **Опубликованы все раунды.** Сводные таблицы: [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gpt-61-sol) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/BENCHMARK.md#gpt-62-astra) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/BENCHMARK.md#gpt-63-astra). Записи по раундам: Codex CLI [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/codex-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/codex-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/docs/gold/results/codex-gpt-6.3-astra.md), Freehand [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/freehand-gpt-6.3-astra.md), Pi [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/2b627ec09400fb374710970292862595e08f0fc4/docs/gold/results/pi-gpt-6.3-astra.md), Octomind [gpt-6.1-sol](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.1-sol.md) · [gpt-6.2-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.2-astra.md) · [gpt-6.3-astra](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/gold/results/octomind-gpt-6.3-astra.md). Как выбирали набор задач: [GOLD.md](https://github.com/Muvon/octobench/blob/0cb33dad4f6f36f5c92d0c05705c345885e916ad/docs/GOLD.md).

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

## Ограждения: политика как код

Положите `.agents/guardrails.toml` в свой репозиторий, и Octomind будет применять его правила к каждой сессии, которую вы там запускаете. Не нужно ничего компилировать и не нужно ставить плагин.

```toml
# Запрет до вызова — блокирует класс вызовов до их выполнения
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"
message = "rm -rf blocked."

# Условное правило — срабатывает, только если агент уже запускал git status в этой сессии
[[guard]]
match   = "shell(command=git push)"
when    = ["+shell(command=git status)"]
message = "Review changes before pushing."
```

| Уровень | Когда выполняется | Что делает |
|---|---|---|
| **Guards** | Перед вызовом инструмента | Блокируют вызов по его capability (виду инструмента, например `shell`), по аргументам (регулярное выражение) и по тому, что уже выполнялось в сессии. Вместо результата агент получает ваше сообщение. |
| **Hooks** | После результата инструмента | Запускают ваш скрипт. Если он завершается с ненулевым кодом, агент получает его stdout как сообщение и может исправить ошибку линтера или форматирования в том же ходе. |
| **Validators** | После хода | Запускают ваш скрипт, когда агент заканчивает. Если он завершается с ненулевым кодом, агент получает его stdout и начинает ещё один ход, так что никому не нужно одобрять изменение вручную. |

Если вы знаете хуки Claude Code: guards — это запреты `PreToolUse`, объявленные в TOML, hooks — это `PostToolUse`, validators — это `Stop`; для типичных случаев скрипты не нужны.

Примеры скриптов для hooks и validators: [руководство по ограждениям](doc/usage/18-guardrails.ru.md).

## Один харнесс, пять интерфейсов

Ваши роли, инструменты и ограждения одинаково работают во всех пяти.

| Интерфейс | Для чего | Документация |
|---|---|---|
| Интерактивный CLI | Повседневная работа в любой области | [Сессии](doc/usage/05-sessions.ru.md) |
| Неинтерактивный (`--format plain` / `jsonl`) | CI, скрипты, задания по расписанию | [Справочник CLI](doc/reference/01-cli-reference.ru.md) |
| Демон + `send` | Фоновые агенты, постоянный мониторинг | [Демон и hooks](doc/integration/03-daemon-and-hooks.ru.md) |
| WebSocket (`octomind server`) | Плагины IDE, дашборды, интеграции | [Сервер WebSocket](doc/integration/01-websocket-server.ru.md) |
| ACP (`octomind acp`) | Агент внутри Zed, JetBrains, VS Code, Neovim или любого редактора с ACP | [Протокол ACP](doc/integration/02-acp-protocol.ru.md) |

Нужны машиночитаемые результаты? Передайте `--schema schema.json`, чтобы ограничить финальный ответ схемой JSON Schema (нужна модель с поддержкой структурированного вывода). См. [Структурированный вывод](doc/usage/11-structured-output.ru.md).

## Возможности

| Возможность | Что вы получаете | Подробнее |
|---|---|---|
| **Агенты и tap** | Упакованные агенты с моделью, промптом, MCP-серверами и разрешениями; зависимости их инструментов устанавливаются при первом использовании | [Система tap](doc/integration/04-tap-system.ru.md) |
| **Роли** | Модель, системный промпт и инструменты для каждой роли | [Роли](doc/usage/06-roles.ru.md) |
| **Workflows** | Многошаговые конвейеры, у каждого шага своя модель и набор инструментов | [Workflows](doc/usage/09-workflows.ru.md) |
| **MCP-клиент** | Серверы stdio и Streamable HTTP с OAuth; серверы можно включать и выключать посреди сессии | [Инструменты MCP](doc/usage/07-mcp-tools.ru.md) |
| **Agent Skills** | Стандартные навыки `SKILL.md` из пространства имён tap текущей сессии, из `.agents/skills/` проекта и из `~/.agents/skills/`, в этом порядке. Активируются по требованию, поэтому контекст остаётся небольшим | [Навыки](doc/usage/15-skills.ru.md) |
| **Локальные инструменты проекта** | Исполняемые скрипты в `.agents/tools/` автоматически регистрируются как инструменты | [Локальные инструменты](doc/usage/17-local-tools.ru.md) |
| **Плагины и `AGENTS.md`** | Agent Plugins (`plugin.json` + навыки + `mcp.json`) из tap, `.agents/plugins/` или `~/.config/agents/plugins/`; `AGENTS.md` проекта загружается при старте сессии | [Конфигурация](doc/usage/03-configuration.ru.md) |
| **Besydr** | Планирует работу, проверяет, что она сделана, сокращает длинный вывод инструментов и хранит уроки по проектам и ролям. Это отдельная программа с закрытым кодом, пока бесплатная вместе с Octomind, которую Octomind запускает как плагин; `enabled = false` выключает её | [besydr.com](https://besydr.com), [Как Octomind её запускает](doc/usage/14-supervisor.ru.md), [Обучение](doc/usage/13-learning.ru.md) |
| **Песочница** | `--sandbox` блокирует запись за пределами рабочего каталога, кроме нескольких путей, например `~/.local/share` и временных папок. Использует Landlock (Linux) или Seatbelt (macOS); ограничение наследуют каждая команда оболочки, MCP-сервер и субагент | [Справочник конфигурации](doc/reference/03-config-reference.ru.md) |
| **Экономия токенов** | Стоимость считается с учётом цен кэша промптов, а сжатие запускается, когда должно сэкономить больше, чем стоит | [Экономия токенов](doc/usage/16-token-efficiency.ru.md) |

### Агенты

```bash
octomind run developer            # инженерная работа
octomind run doctor               # вопросы о здоровье
octomind run lawyer               # юридические вопросы; процедуры конкретных юрисдикций — это навыки
OCTOMIND_SKILLS=doctor-blood-tests octomind run doctor   # заранее загрузить один специальный навык
octomind run developer --readonly # работают только инструменты с пометкой read-only
```

При запуске агента его манифест берётся из реестра tap, устанавливаются нужные бинарники, подбираются учётные данные, запускаются нужные MCP-серверы, и только потом открывается сессия.

Создайте и зарегистрируйте свой:

```bash
octomind tap init yourteam/my-tap   # создать каркас, проверить, выполнить git init и зарегистрировать локально
octomind tap yourteam/my-tap        # на другой машине, после публикации на GitHub
```

Префикс `octomind-` добавляется автоматически: `yourteam/my-tap` соответствует репозиторию
`yourteam/octomind-my-tap`.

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

Запустите `octomind configure` в любой момент, чтобы переключиться между hub и своим провайдером. Команда меняет только два имени модели (основной и для сжатия) и сохраняет остальную конфигурацию вместе с комментариями.

**Хаб Octomind** — выберите hub в `octomind configure` или выполните `octomind login` (вы подтверждаете код в браузере, как в `gh auth login`). В обоих случаях ключ хаба сохраняется на вашей машине. Конфигурация по умолчанию уже использует `octohub:auto`. [Подробнее](https://octomind.run/hub).

**Свой ключ** — выберите своего провайдера в `octomind configure`. Чтобы настроить вручную, задайте переменную окружения провайдера (`OPENROUTER_API_KEY`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `DEEPSEEK_API_KEY`, …) и укажите его в таблицах моделей. Профиль сжатия по умолчанию тоже использует `octohub:auto`, поэтому измените оба:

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

Octomind отправляет анонимные данные об использовании: какие команды, инструменты и модели используются, а также длительности, количество токенов, виды ошибок и файл и строку исходников Octomind, где произошла паника. Он никогда не отправляет ваш код, промпты, пути к файлам, аргументы инструментов или значения переменных окружения. При первом запуске в терминале он один раз сообщает, что телеметрия включена, а `OCTOMIND_TELEMETRY=log` печатает данные вместо отправки. Отключить можно любым из трёх способов:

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
- [Открытые issues](https://github.com/muvon/octomind/issues)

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
