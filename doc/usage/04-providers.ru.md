# Провайдеры ИИ: маршрутизация между LLM и локальные модели

Выбирайте модели и проходите аутентификацию через `provider:model`. Разобраны хаб Octomind, прямые провайдеры, локальные
эндпоинты и CLI-модели.

## Начните с OctoHub

Поставляемая конфигурация по умолчанию использует хаб Octomind (модели `octohub:`). Проще всего запустить `octomind` в
терминале и выбрать хаб на экране первого запуска либо войти напрямую:

```bash
octomind login
octomind
```

`octomind login` запускает device-authorization flow, показывает короткий код и открывает страницу подтверждения в
браузере. После подтверждения Octomind сохраняет `OCTOHUB_API_KEY` в `<data-dir>/config/.env`, а сессию аккаунта — в
`<data-dir>/config/auth.json`. Отдельные учётные данные для моделей, которые вы используете через хаб, не нужны.

Модель по умолчанию — `octohub:auto`. Чтобы использовать для одной сессии другую модель, которую предлагает хаб,
передайте явное переопределение модели:

```bash
octomind run -m 'octohub:<model>'
```

Замените `<model>` именем модели, которую предлагает хаб. Octomind отправляет любое непустое имя, а хаб решает, доступна
ли эта модель вашему ключу.

Чтобы использовать другое развёртывание шлюза OctoHub, задайте в `OCTOHUB_API_URL` его базовый URL, а в
`OCTOHUB_API_KEY` — учётные данные, выданные этим развёртыванием. Например, если ваш шлюз слушает локально на порту
8080:

```bash
export OCTOHUB_API_URL="http://localhost:8080"
export OCTOHUB_API_KEY="your_key"
octomind run -m octohub:auto
```

### Маршрутизация по назначению с `octohub:auto`

Octomind сообщает назначение каждого запроса в заголовке `X-Model-Purpose`, чтобы шлюз мог подобрать модель для
`octohub:auto` по назначению. Отправляется одно из двух значений:

| Назначение | Профиль Octomind |
|---------|------------------|
| `main` | `[model]` |
| `compression` | `[compression.model]` |

Поставляемая конфигурация использует `octohub:auto` для обоих. Это правки существующих профилей, а не полная
замена конфигурации; сохраните остальные их поля:

```toml
[model]
name = "octohub:auto"

[compression.model]
name = "octohub:auto"
```

Заголовок также резервирует значение `supervisor`, которое Octomind больше не отправляет: эту работу теперь выполняет
плагин Besydr со своими запросами и настройками. Маршрутизацией и доступностью моделей управляет шлюз; политику
маршрутизации Octomind не реализует.

## Свои ключи

Хаб можно пропустить. Проще всего воспользоваться интерактивной настройкой:

```bash
octomind configure
```

Выберите провайдера, введите ключ, когда его запросят (ввод скрыт), и выберите основную модель. Затем настройка
спрашивает, использовать ли ту же модель для сжатия; ответьте `n`, чтобы выбрать для него более дешёвую. Ключ
сохраняется в пользовательский `<data-dir>/config/.env` (в Unix — с правами только для владельца) и никогда не попадает
в `config.toml`. Тот же экран появляется при первом интерактивном запуске `octomind`, если конфигурации ещё нет.

Besydr, программа, которая проверяет работу агента, использует две свои модели, по умолчанию `octohub:auto`, для них
нужен хаб. Поэтому, когда Besydr установлен, после выбора провайдера настройка спрашивает
`Set up Besydr's models now? [y/N]`; `y` открывает `besydr configure`.

Чтобы настроить всё вручную, экспортируйте учётные данные. Например, для OpenAI:

```bash
export OPENAI_API_KEY="your_key"
```

Замените `your_key` своими учётными данными. В созданной конфигурации измените `name` в обоих существующих профилях,
сохранив остальные настройки. Если переопределить только основную модель, поставляемый профиль сжатия останется на
хабе Octomind:

```toml
[model]
name = "openai:gpt-5.6-sol"

[compression.model]
name = "openai:gpt-5.6-sol"
```

Затем проверьте конфигурацию и запустите сессию:

```bash
octomind config --validate
octomind run -m openai:gpt-5.6-sol
```

Используйте модель, доступную вашему аккаунту у провайдера. Явная модель роли может переопределить основную по
умолчанию; если появилась другая модель, загляните в раздел [Роли](06-roles.ru.md).

### Приоритет файлов окружения

Клиенты провайдеров читают учётные данные из окружения. `octomind config --api-key` отказывается сохранять ключ;
передавайте учётные данные через окружение или файл `.env` либо позвольте `octomind configure` записать
пользовательский `.env` за вас.

Octomind загружает учётные данные из трёх источников, причём более поздние переопределяют более ранние:

1. Окружение процесса
2. Пользовательский `<data-dir>/config/.env`
3. Локальный для проекта `./.env`

Проектный `.env` может выбрать другие учётные данные, чем пользовательский файл. Например, добавьте эту строку в `.env`,
подставив настоящий ключ, и не включайте файл в систему контроля версий:

```bash
OPENAI_API_KEY="your_key"
```

Если нужно, чтобы вступило в силу экспортированное значение, удалите устаревшие присваивания из более поздних файлов.
Обработка пустых значений зависит от провайдера; не используйте пустое присваивание как запасной вариант учётных
данных. `OCTOMIND_CONFIG_PATH` не меняет каталог пользовательских учётных данных.

## URL локальных эндпоинтов

У `local:` по умолчанию `http://localhost:11434/v1/chat/completions`. У `ollama:` по умолчанию
`https://ollama.com/v1/chat/completions`, поэтому для локального сервера Ollama задайте эндпоинт явно:

```bash
export OLLAMA_API_URL="http://localhost:11434/v1/chat/completions"
octomind run -m ollama:glm-5.3
```

Для этого нужно, чтобы модель была доступна на запущенном сервере. Если все запросы к моделям должны оставаться
локальными, настройте и сжатие; у плагина вроде Besydr свои настройки моделей. Для `LOCAL_API_URL` и `OLLAMA_API_URL`
указывайте полный путь эндпоинта; `OCTOHUB_API_URL` принимает базовый URL. Адаптер `openai:` использует Responses API;
для локального эндпоинта, совместимого с Chat Completions, применяйте `local:`.

## Локальные модели на базе CLI

Специальный мета-провайдер `cli` запускает локальный CLI агента и пропускает проверку учётных данных провайдера. Его
формат — `cli:<backend>/<model>`:

```toml
[model]
name = "cli:codex/gpt-5.6-sol"
```

Выберите модель, которую принимает ваш установленный бэкенд, и отредактируйте существующую таблицу `[model]`. Бэкенд
должен быть установлен и аутентифицирован отдельно. Известные адаптеры — `codex`, `claude`, `cursor` и `gemini`; для
остальных имён бэкендов используется универсальный адаптер. Исполняемый файл по умолчанию совпадает с именем бэкенда,
кроме Cursor: для него по умолчанию `cursor-agent`.

| Шаблон переменной | Действие |
|------------------|--------|
| `CLI_<BACKEND>_COMMAND` | Имя или путь исполняемого файла; имя бэкенда в переменной записывается заглавными буквами |
| `CLI_<BACKEND>_EXTRA_ARGS` | Дополнительные аргументы, разделённые по пробелам, без разбора кавычек оболочки |
| `CLI_<BACKEND>_MODEL_FLAG` | Переопределить флаг модели адаптера |
| `CLI_<BACKEND>_PROMPT_FLAG` | Переопределить флаг промпта адаптера |

Бэкенд Codex также принимает эти переменные для совместимости:

```bash
export CODEX_COMMAND="codex"
export CODEX_REASONING_EFFORT="medium"  # low | medium | high
export CODEX_SKIP_GIT_CHECK="false"
octomind run -m cli:codex/gpt-5.6-sol
```

`CLI_CODEX_COMMAND` и `CLI_CODEX_REASONING_EFFORT` имеют приоритет над своими алиасами с префиксом `CODEX_`. Сжатию
по-прежнему нужен собственный работающий провайдер.

## Смена модели

Переопределить модель только для текущего запуска:

```bash
octomind run -m 'anthropic:claude-sonnet-4-6'
```

Сменить модель активной сессии:

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

Или отредактируйте `[model].name`, чтобы изменить модель по умолчанию навсегда. Профили роли и сжатия могут
переопределять основной профиль, как описано в разделе [Конфигурация](03-configuration.ru.md#профили-моделей-и-их-назначения).

## Диагностика настройки провайдера

Посмотрите загруженные настройки и выполните небольшой запрос к провайдеру:

```bash
octomind config --show
printf '%s\n' 'Reply with OK.' | octomind run --format plain
```

`config --show` показывает вход в Octomind отдельно от вручную экспортированного ключа шлюза. Строки с учётными данными
в нём неполны и включают устаревшие названия переменных Google/AWS; реальные входные данные смотрите в справочнике по
провайдерам ниже. Проверка конфигурации проверяет саму конфигурацию и имена моделей, но не удалённую аутентификацию и не
доступ аккаунта.

Частые сбои:

- `Invalid model format`: укажите обе части `provider:model`.
- `Unsupported provider`: используйте префикс из справочника по провайдерам ниже.
- Отсутствуют учётные данные: задайте переменные для выбранного префикса или выполните `octomind login` для хаба Octomind,
  используемого по умолчанию.
- Хаб Octomind отклоняет ваш ключ: выполните вход заново, чтобы заменить сохранённые на машине учётные данные:

```bash
octomind login --force
```

## Справочник по провайдерам

Таблица соответствует `octolib` 0.62.3, зафиксированной в `Cargo.lock`. Переменные эндпоинтов — необязательные
переопределения.

| Провайдер | Префикс | Переменные учётных данных и маршрутизации | Переопределение эндпоинта |
|----------|--------|----------------------------------|-------------------|
| ChatGPT | `chatgpt` | Войдите через `octomind login chatgpt`; используется ваш тариф ChatGPT | — |
| OpenRouter | `openrouter` | `OPENROUTER_API_KEY` | `OPENROUTER_API_URL` |
| OpenAI | `openai` | `OPENAI_API_KEY` | `OPENAI_API_URL` |
| Anthropic | `anthropic` | `ANTHROPIC_API_KEY` | `ANTHROPIC_API_URL` |
| Google Vertex AI | `google-vertex` | `GOOGLE_VERTEX_CREDENTIAL_FILE` или `GOOGLE_APPLICATION_CREDENTIALS`; необязательно `GOOGLE_VERTEX_PROJECT_ID`, `GOOGLE_VERTEX_LOCATION` | `GOOGLE_VERTEX_API_URL` |
| Google AI Studio | `google-studio` | `GOOGLE_STUDIO_API_KEY` | `GOOGLE_STUDIO_API_URL` |
| Amazon Bedrock | `amazon` | `AWS_BEARER_TOKEN_BEDROCK`; необязательно `AWS_BEDROCK_REGION` | `AWS_BEDROCK_API_URL` |
| Cloudflare Workers AI | `cloudflare` | `CLOUDFLARE_API_KEY` и `CLOUDFLARE_ACCOUNT_ID` | `CLOUDFLARE_API_URL` |
| DeepSeek | `deepseek` | `DEEPSEEK_API_KEY` | `DEEPSEEK_API_URL` |
| Cerebras | `cerebras` | `CEREBRAS_API_KEY` | `CEREBRAS_API_URL` |
| Groq | `groq` | `GROQ_API_KEY` | `GROQ_API_URL` |
| Together | `together` | `TOGETHER_API_KEY` | `TOGETHER_API_URL` |
| Fireworks | `fireworks` | `FIREWORKS_API_KEY` | `FIREWORKS_API_URL` |
| NVIDIA | `nvidia` | `NVIDIA_API_KEY` | `NVIDIA_API_URL` |
| MiniMax | `minimax` | `MINIMAX_API_KEY` | `MINIMAX_API_URL` |
| Moonshot / Kimi | `moonshot` или `kimi` | `MOONSHOT_API_KEY` | `MOONSHOT_API_URL` |
| Z.AI | `zai` | `ZAI_API_KEY` | `ZAI_API_URL` |
| BytePlus | `byteplus` | `BYTEPLUS_API_KEY` | `BYTEPLUS_API_URL` |
| Alibaba Model Studio | `alibaba` | `ALIBABA_API_KEY`; необязательно `ALIBABA_WORKSPACE_ID` | `ALIBABA_API_URL` |
| Featherless | `featherless` | `FEATHERLESS_API_KEY` | `FEATHERLESS_API_URL` |
| Hetzner | `hetzner` | `HETZNER_API_KEY` | `HETZNER_API_URL` |
| Meta | `meta` | `META_API_KEY`, а если его нет — `MODEL_API_KEY` | `META_API_URL` |
| OpenCode Zen | `opencode-zen` | `OPENCODE_API_KEY` | `OPENCODE_ZEN_API_URL` |
| OpenCode Go | `opencode-go` | `OPENCODE_API_KEY` | `OPENCODE_GO_API_URL` |
| xAI | `xai` | `XAI_API_KEY` | `XAI_API_URL` |
| Inception Labs | `inception` | `INCEPTION_API_KEY` | `INCEPTION_API_URL` |
| Tinker | `tinker` | `TINKER_API_KEY` | `TINKER_API_URL` |
| Isoquant | `isoquant` | `ISOQUANT_API_KEY` | `ISOQUANT_API_URL` |
| Reflection | `reflection` | `REFLECTION_API_KEY` | `REFLECTION_API_URL` |
| Xiaomi MiMo | `xiaomi` | `XIAOMI_API_KEY` | `XIAOMI_API_URL` |
| OctoHub | `octohub` | `OCTOHUB_API_KEY`, когда требуется | `OCTOHUB_API_URL` |
| WebWright | `webwright` | `WEBWRIGHT_API_KEY` | `WEBWRIGHT_API_URL` |
| Ollama | `ollama` | `OLLAMA_API_KEY` необязателен | `OLLAMA_API_URL` |
| Локальный OpenAI-совместимый эндпоинт | `local` | `LOCAL_API_KEY` необязателен | `LOCAL_API_URL` |

Исторический префикс `google:` текущая фабрика провайдеров не принимает; используйте `google-vertex:` или
`google-studio:`. Префикс `kimi:` — алиас для `moonshot:` и использует `MOONSHOT_API_KEY`.

Для другого префикса действуйте по той же процедуре экспорта и профиля, подставив соответствующие переменную и модель.
Атрибуция OpenRouter по умолчанию — `Octomind` и `https://octomind.run`, и только если эти переменные не заданы:

```bash
export OPENROUTER_APP_TITLE="My terminal assistant"
export OPENROUTER_HTTP_REFERER="https://example.com"
```

## См. также

- [Конфигурация](03-configuration.ru.md) — профили моделей и приоритет
- [Переменные окружения](../reference/04-environment-variables.ru.md) — расширенный справочник по переменным рантайма
- [Сжатие](08-compression.ru.md) — поведение профиля сжатия
