# Храните приватный код в сессиях с локальными моделями на Ollama

Настройте сессии с локальными моделями на Ollama, которые держат приватный код на вашей машине и делают любое
переключение на облачную модель явным.

## Задача

Вам нужна помощь в разборе приватного кода, но команда не может отправлять его в облачную модель. Возможно, вы также хотите,
чтобы обычные объяснения шли через вашу машину, а не через платный API. Выбрать имя модели, которое выглядит локальным,
недостаточно: важны endpoint, внутренние запросы к модели и любое последующее переключение на облачную роль.

## Что вы настроите

- [Маршрутизация к провайдеру Ollama](../usage/04-providers.ru.md) через явно заданный локальный `OLLAMA_API_URL`.
- [Изолированная конфигурация](../usage/03-configuration.ru.md) с локальной основной моделью, локальной моделью для сжатия
  (сокращения длинного разговора) и отключённым плагином Besydr.
- [Выбор модели для каждой роли](../usage/06-roles.ru.md) для приватных и публичных разговоров.
- [Сопоставление модели для tap](../integration/04-tap-system.ru.md) для агента, написанного локально.
- [Переопределения во время работы и просмотр](../reference/02-session-commands.ru.md) через `-m` и `/info`.

## Требования

Используйте Bash на macOS или Linux. Проверьте Octomind, существующий вход в систему для позднего облачного примера и
утилиты, которые используются для настройки в этом руководстве:

```bash
octomind --version
octomind login
bash --version
git --version
python3 --version
curl --version
```

Установите Ollama и скачайте модель, которую способна запустить ваша машина, по [документации CLI](https://docs.ollama.com/cli).
Выберите локально хранимую модель, а не облачную. Проверьте установленную команду и список моделей сервера:

```bash
command -v ollama
ollama ls
curl --fail http://localhost:11434/api/tags
```

Последняя команда должна вернуть массив `models` с выбранной вами моделью, как описано в
[API списка моделей](https://docs.ollama.com/api/tags) Ollama. Доступность моделей, требования к памяти и поддерживаемые
функции зависят от вашей установки. Вы введёте фактическое имя установленной модели, а не будете скачивать здесь
жёстко заданную. Для запуска tap также нужны Git и первоначальный доступ к сети, чтобы скачать встроенный резервный tap.

## Шаги

### 1. Отключите облачные функции Ollama

Следуйте [инструкции Ollama по отключению облака](https://docs.ollama.com/faq) для уже работающего сервиса и перезапустите
его. Убедитесь, что в его логах есть строка `Ollama cloud disabled: true`. Настройка должна дойти до процесса сервера
Ollama, а не только до Octomind.

Если вы запускаете сервер вручную, сначала остановите уже работающий экземпляр и запустите эту команду в отдельном
терминале. Оставьте её работать и продолжайте в исходном терминале:

```bash
OLLAMA_NO_CLOUD=1 ollama serve
```

### 2. Выберите установленную модель и локальный endpoint

Введите имя модели точно так, как его выводит `ollama ls`, без префикса провайдера `ollama:`. Оболочка добавит префикс для
Octomind. Например, `ollama:glm-5.3` встречается в руководстве по провайдерам, но им можно пользоваться, только если ваш
сервер действительно может держать эту модель. Выберите ту модель, которая у вас уже есть.

По умолчанию модели `ollama:` отправляют запросы на `https://ollama.com/v1/chat/completions` — это облако Ollama. Полный
локальный URL Chat Completions задайте сами. Ollama описывает этот API в разделе
[OpenAI compatibility](https://docs.ollama.com/api/openai-compatibility).

```bash
printf 'Installed local Ollama model name: '
read -r PRIVATE_OLLAMA_MODEL
test -n "$PRIVATE_OLLAMA_MODEL"
export PRIVATE_MODEL="ollama:$PRIVATE_OLLAMA_MODEL"
export OLLAMA_API_URL='http://localhost:11434/v1/chat/completions'
```

### 3. Создайте отдельную конфигурацию для этих сессий

Создайте новый экспериментальный каталог вне вашего приватного репозитория. Octomind генерирует полную конфигурацию по
умолчанию, когда в указанном каталоге конфигурации нет TOML-файлов. Ваш текущий вход в систему остаётся доступным, потому что
меняется только расположение конфигурации, а не каталог данных.

Первичная проверка генерирует и проверяет значения по умолчанию; она не отправляет промпт с кодом. Не закрывайте эту
оболочку, потому что следующие команды используют её переменные окружения.

```bash
mkdir octomind-private-lab
cd octomind-private-lab
mkdir settings public
export OCTOMIND_CONFIG_PATH="$PWD/settings/config.toml"
octomind config --validate
unset OCTOMIND_CAPABILITIES OCTOMIND_SKILLS
```

### 4. Сохраните конфигурацию маршрутизации моделей

Сохраните это полное дополнение в `octomind-private-lab/settings/privacy.toml`. Оно объединяется со сгенерированным
`config.toml`. Следующий шаг заменяет пример локального имени вашим фактическим выбором, прежде чем начнётся любой разговор.

Основная модель и модель сжатия остаются локальными. Плагин Besydr отключён: он делает собственные вызовы модели со своими
моделями (по умолчанию `octohub:auto`, хаб Octomind в облаке) и отправляет им текст сессии. У приватной роли своя таблица
модели; публичная роль использует хаб Octomind. Пустые ссылки на серверы и отключённая автоматическая активация сохраняют
фокус примера на вставляемом тексте. Запускайте его в этом новом каталоге, без инструментов и инструкций уровня проекта.

```toml
auto_capabilities = false
telemetry = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "ollama:glm-5.3"
reasoning_effort = "medium"
max_tokens = 4096
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[compression.model]
name = "ollama:glm-5.3"
max_tokens = 4096

[skills]
auto_activation = false
auto_validation = false

[taps]
"private-notes-review" = "ollama:glm-5.3"

[[roles]]
name = "private_review"
system = "Explain the code supplied in this conversation. Do not request external tools or delegate work."
welcome = "Local code discussion. Check /info before pasting code."

[roles.model]
name = "ollama:glm-5.3"

[roles.mcp]
server_refs = []
allowed_tools = []

[[roles]]
name = "public_brief"
system = "Write short explanations from public information supplied by the user."
welcome = "Cloud conversation: public information only."

[roles.model]
name = "octohub:auto"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 5. Подставьте свою локальную модель и проверьте endpoint

Этот небольшой скрипт заменяет каждую примерную локальную модель в дополнении. Кавычки JSON-строки для обычного
идентификатора модели дают и корректную базовую строку TOML. Он записывает только `settings/privacy.toml`.

Также сохраните проектный `.env` с явным endpoint. Octomind загружает `.env` уровня пользователя после экспортированных
значений, а проектный `.env` — последним. Присваивание в проекте не даёт старому endpoint уровня пользователя
перенаправить эту сессию.

```bash
python3 - <<'PY'
import json
import os
from pathlib import Path
path = Path('settings/privacy.toml')
text = path.read_text()
path.write_text(text.replace('"ollama:glm-5.3"', json.dumps(os.environ['PRIVATE_MODEL'])))
PY
printf '%s\n' 'OLLAMA_API_URL=http://localhost:11434/v1/chat/completions' > .env
octomind config --validate
```

### 6. Проверьте локальный ответ, прежде чем вставлять приватный код

Используйте новую сессию. `-m` выбирает основную модель для этого запуска. Сжатие по-прежнему использует модель из
дополнения, которое вы только что сохранили.

```bash
octomind run private_review --name local-code-check -m "$PRIVATE_MODEL"
```

Вводите каждую строку отдельно. `/info` должен показать вашу модель `ollama:` и роль `private_review`. Сначала используйте
этот безобидный пример, затем снова выполните `/info` после ответа. Правильное объяснение: срез исключает последний
элемент.

```text
/info
Explain this Python function: def total(items): return sum(items[:-1])
/info
/exit
```

### 7. Примените сопоставление только по имени к агенту из tap

Создайте собственный локальный каталог tap и сохраните манифест ниже в
`octomind-private-lab/octomind-private-notes/agents/private-notes-review/default.toml`. Этого агента предоставляет файл,
который вы создаёте; предполагать, что он есть во встроенном tap, нельзя.

```bash
mkdir -p octomind-private-notes/agents/private-notes-review
```

В роли нет `[roles.model]`, поэтому основную модель выбирает запись `[taps]` из `privacy.toml`. `PRIVATE_WORKSPACE` —
несекретная метка, которую Octomind подставляет при загрузке манифеста.

```toml
# Title: Private Code Notes
# Description: Explain supplied code and record unresolved questions for a local workspace.

[[roles]]
name = "private-notes-review"
system = "Explain code supplied for {{ENV:PRIVATE_WORKSPACE}}. Use only conversation content."
welcome = "Local notes for {{ENV:PRIVATE_WORKSPACE}}. Check /info before adding code."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 8. Запустите агента с сопоставлением

Зарегистрируйте каталог как локальный tap. `tutorial/private-notes` — лишь локальная регистрация в этом примере; удалённый
репозиторий не нужен. Проверьте `/info` в получившейся сессии, затем выполните `/exit` перед продолжением.

```bash
export PRIVATE_WORKSPACE='Private code lab'
octomind tap tutorial/private-notes ./octomind-private-notes
octomind run private-notes-review
```

### 9. Держите облачную работу в свежем публичном разговоре

Запускайте облачную роль из пустого каталога `public`, в новом процессе и новой сессии. Абсолютный путь к конфигурации по-прежнему указывает на настройки вашей лаборатории. Не возобновляйте приватный разговор с облачным переопределением: его
история может уйти новому провайдеру.

```bash
cd public
printf '%s\n' 'Explain what a CSV file is in two sentences.' | octomind run public_brief --format plain
cd ..
```

## Как проверить, что всё работает

Начните новый локальный разговор и посмотрите его до и после безобидного запроса:

```bash
octomind run private_review -m "$PRIVATE_MODEL"
```

```text
/info
Reply with the word local.
/info
```

Ищите выбранную вами модель `ollama:`. Во втором терминале `ollama ps` должен показать модель, загруженную на вашем сервере.
Проверьте, что `settings/privacy.toml` назначает один и тот же локальный провайдер основной модели и сжатию и отключает запись
плагина `besydr`. `/info` показывает основную модель сессии; это не аудит всех внутренних запросов и не доказательство
отсутствия сетевого трафика. Эта настройка управляет маршрутизацией моделей, а не сетевыми правами ОС.

## Варианты

- **Другая установленная модель.** Измените имена локальных моделей во всех четырёх местах дополнения. Смена только
  основной модели через `-m` не обновляет сжатие. Выберите модель с нужными вам функциями и размером контекста.
- **Besydr с локальными моделями.** Модели Besydr задаются в его собственном файле конфигурации, а не в конфигурации Octomind:
  `[model] name` и `[decision] model` (см. [конфигурацию Besydr](https://besydr.com/docs/configuration)). Укажите в обоих
  модели `ollama:` и выполните `besydr config`, который выводит модели, используемые Besydr, прежде чем убирать
  переопределение `plugins`. Собственные настройки Octomind не управляют тем, куда Besydr отправляет текст.
- **Конфигурация только для приватной работы.** Уберите объявление роли `public_brief` и её вложенные таблицы, чтобы
  исключить облачный пример. Модель сжатия оставьте локальной.
- **Вернуться к обычным настройкам.** В новой оболочке экспортированного пути к конфигурации не будет. В этой оболочке
  перед новым запуском выполните `unset OCTOMIND_CONFIG_PATH`, чтобы вернуть расположение конфигурации по умолчанию.

## Устранение неполадок

**Запрос уходит на облачный endpoint.** Проверьте присваивания в `.env` проекта и пользователя, полный
`OLLAMA_API_URL` и сообщение сервера Ollama об отключённом облаке. После смены настроек сервера перезапустите его.

**Модель отсутствует или даёт сбой во время запроса.** Сравните её точное имя с `ollama ls`. Проверка конфигурации не
загружает веса модели и не доказывает совместимость API. Проверьте логи Ollama, доступную память и поддерживаемые
моделью контекст и структурированный вывод; запросам на сжатие может требоваться больше, чем базовое завершение текста.

**Сопоставление для tap, похоже, игнорируется.** Явно заданная в манифесте модель роли имеет приоритет над `[taps]`; `-m`
имеет приоритет над обоими. В примере манифеста модель роли намеренно не указана. Если вы правили манифест после
первого запуска, проверьте кэшированный манифест тега по процедуре очистки кэша из руководства по tap.

**Первый локальный ответ работает, но следующие запросы идут к другой модели.** Проверьте имя модели сжатия, любые
переопределения ролей, выбранный каталог конфигурации и то, что запись плагина `besydr` отключена. Никогда не используйте
`/model`, чтобы переключить приватный разговор на облачного провайдера. Публичную работу начинайте в свежем разговоре без
приватных инструкций и файлов в контексте.

## См. также

- [Провайдеры](../usage/04-providers.ru.md)
- [Конфигурация](../usage/03-configuration.ru.md)
- [Роли](../usage/06-roles.ru.md)
- [Tap System](../integration/04-tap-system.ru.md)
- [Команды сессии](../reference/02-session-commands.ru.md)
- [Сжатие](../usage/08-compression.ru.md)
- [Плагин Besydr](../usage/14-supervisor.ru.md)
