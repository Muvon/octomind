# Кастомные хуки: webhook-скрипты для ИИ-агента

С помощью HTTP-слушателей, за которыми стоят скрипты, внешние события превращаются в сообщения для запущенной сессии
Octomind — это кастомные webhook-хуки. Руководство адресовано тем, кто строит собственные интеграции: в нём настройка,
исполняемые скрипты, метаданные запроса и устранение неполадок.

> **`[[hooks]]` и `[[hook]]` — две разные системы.** Этот документ описывает **HTTP webhook-хуки** (`[[hooks]]`, во
> множественном числе, в основном конфиге): внешний POST-запрос запускает ваш скрипт, а при **коде выхода 0 и непустом
> stdout** вывод внедряется в сессию. К ним не относится хук ограничителей (guardrails) `[[hook]]` (в единственном числе,
> в `.agents/guardrails.toml`): он срабатывает после результата инструмента, и правило там **обратное** — stdout
> внедряется при **ненулевом коде выхода и непустом stdout**. Хуки политик, которые срабатывают после результата
> инструмента, описаны в разделе [Ограничители](../usage/18-guardrails.ru.md). Эта страница посвящена только
> webhook-слушателям.

## Быстрый старт

Shell-примеры ниже рассчитаны на Unix-подобную систему и установленный, настроенный Octomind. Создайте в проекте
минимальный исполняемый скрипт:

```bash
mkdir -p hooks
cat > hooks/my-hook.sh <<'SH'
#!/bin/sh
set -eu
body=$(cat)
[ -n "$body" ] || exit 0
printf 'External event from %s:\n%s\nPlease summarize this event.\n' "$HOOK_NAME" "$body"
SH
chmod +x hooks/my-hook.sh
```

Добавьте это в `hooks.toml` в каталоге конфигурации Octomind. На macOS/Linux каталог по умолчанию —
`~/.local/share/octomind/config`, на Windows — `%LOCALAPPDATA%/octomind/config`. Если задана `OCTOMIND_DATA_DIR`,
используйте её подкаталог `config`. Если задана `OCTOMIND_CONFIG_PATH`, положите `hooks.toml` рядом с выбранным файлом
конфигурации.

```toml
[[hooks]]
name = "my-hook"
bind = "127.0.0.1:9876"
script = "./hooks/my-hook.sh"
timeout = 30
```

Запускайте из каталога проекта, где лежит `hooks/`. Относительные пути к скриптам разрешаются от рабочего каталога
процесса Octomind; если сервис стартует из другого места, укажите абсолютный путь к скрипту.

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

Из другого терминала отправьте событие:

```bash
curl -i -X POST http://127.0.0.1:9876/events \
  -H 'Content-Type: text/plain' \
  --data-binary 'Build 42 passed.'
```

Ожидайте HTTP `200` с телом `ok`. Это подтверждает, что вывод скрипта поставлен в очередь, а не то, что ИИ закончил его
обработку. Ответ ищите в запущенной сессии.

## Настройка и активация хуков

Хук — это HTTP-слушатель, исполняемый скрипт и входящая очередь сессии. Каждый запрос проходит такой путь:

```text
External System (HTTP POST only)
    |
    v
Hook HTTP Listener (bind address:port)
    |
    | passes raw HTTP body to stdin
    | passes headers as HOOK_HEADER_* env vars
    | passes method, path, query as env vars
    v
Your Script (any language, any logic)
    |
    | exit 0 + non-empty stdout → inject message into AI session  (HTTP 200 "ok")
    | exit 0 + empty stdout      → skipped                        (HTTP 204)
    | exit non-zero              → not injected; stderr logged at error level (HTTP 500)
    v
AI Agent Session (processes message with its configured role and tool grants)
```

Всё между HTTP-запросом и тем, что увидит ИИ, находится под вашим контролем.

**Слушатель принимает только POST.** GET, PUT и любой другой метод получают `405 Method Not Allowed`, а ваш скрипт не
запускается. Скрипт не может задать тело ответа: stdout уходит во входящую очередь сессии. Если источнику событий нужен
ответ на проверочный запрос (challenge), обработайте его в адаптере или прокси до того, как события попадут в Octomind.

### Поля конфигурации

| Поле | Обязательность/значение по умолчанию | Назначение |
|---|---|---|
| `name` | Обязательно | Уникальный идентификатор, выбираемый через `--hook` |
| `bind` | Обязательно | Числовой IP-адрес и порт, например `127.0.0.1:9876`; не имя хоста |
| `script` | Обязательно | Путь к исполняемому файлу; запускается напрямую, без разбора shell-командой |
| `timeout` | `30` секунд | Лимит выполнения скрипта; допустимый диапазон `1`–`3600` |

При загрузке конфигурации проверяются непустые поля, уникальность имён хуков и строк `bind`, синтаксис адреса и диапазон
таймаута — для всех настроенных хуков. Перед тем как выбранный хук займёт адрес, при запуске проверяется, что его скрипт
существует и является обычным файлом; в Unix также нужен бит исполнения. Для невыбранных хуков эта проверка файловой
системы не выполняется.

Активируйте хуки командой `octomind run --hook NAME`; чтобы выбрать несколько, повторите `--hook`. Этот флаг есть только у
`run`, и только он запускает HTTP webhook-слушатели.

### Как не дать слушателю остановиться

Слушатели хуков стартуют как в интерактивных, так и в неинтерактивных сессиях `octomind run` и останавливаются вместе с
сессией. Обычный неинтерактивный запуск завершается, когда не остаётся запланированных задач и фоновой работы. Чтобы
процесс жил между webhook-запросами, используйте `--daemon`: после выхода процесса слушателя нет, и новые HTTP-соединения
завершаются ошибкой, а не попадают в сессию. Для агента, который работает без присмотра и управляется хуками, используйте
`--daemon`.

Если stdin — терминал, демон может стартовать с пустым вводом и ждать хуки в простое. Если же **нет** TTY и нет данных на
stdin через конвейер, запуск сразу падает с `No input provided via stdin`. Поэтому передайте стартовое сообщение через
конвейер:

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

## Наблюдение за входящими событиями

В режиме `--format jsonl` каждое извлечённое из очереди сообщение хука порождает запись `injected` до обработки моделью.
Для запроса из быстрого старта она выглядит так (показана с форматированием для удобства чтения; настоящая JSONL-запись
занимает одну строку):

```json
{
  "type": "injected",
  "source_kind": "webhook",
  "source_label": "webhook my-hook",
  "content": "External event from my-hook:\nBuild 42 passed.\nPlease summarize this event.",
  "session_id": "my-agent"
}
```

Несколько ожидающих сообщений из очереди могут быть обработаны вместе за один ход ИИ. Чтобы отличить ходы, вызванные
хуками, от ходов пользователя, потребители ниже по цепочке могут сопоставлять `"type":"injected"` с
`"source_kind":"webhook"`.

## Написание адаптера событий

Эти скрипты задают примерные формы входных данных; их показывают локальные POST-команды ниже. Приведите payload вашего
сервиса к этим формам: Octomind передаёт необработанное тело и метаданные и не интерпретирует события конкретных
сервисов. Сохраните каждый скрипт в уже созданном каталоге `hooks/`, затем активируйте его с помощью конфигурации с
несколькими хуками ниже.

### Python: адаптер трекера задач

Сохраните этот исполняемый файл как `./hooks/jira.py`.

```python
#!/usr/bin/env python3
"""Process the issue-event input shape documented below."""
import json
import os
import sys

payload = json.load(sys.stdin)
event = os.environ.get("HOOK_HEADER_X_ISSUE_EVENT", "")

if event == "issue_created":
    issue = payload["issue"]
    key = issue["key"]
    summary = issue["fields"]["summary"]
    description = issue["fields"].get("description", "No description")
    priority = (issue["fields"].get("priority") or {}).get("name", "Unspecified")
    assignee = (issue["fields"].get("assignee") or {}).get("displayName", "Unassigned")

    print(f"""New issue {key} ({priority}): {summary}
Assigned to: {assignee}

Description:
{description}

Please:
1. Analyze if this issue relates to any recent code changes
2. Identify the relevant source files
3. Suggest an implementation approach if it's a feature, or root cause if it's a bug""")

elif event == "issue_updated":
    changelog = payload.get("changelog", {}).get("items", [])
    status_change = next((c for c in changelog if c["field"] == "status"), None)
    if status_change and status_change["toString"] == "In Review":
        key = payload["issue"]["key"]
        print(f"Issue {key} moved to In Review. Please review the associated code changes.")
    else:
        sys.exit(0)  # Ignore other updates (empty stdout -> HTTP 204)
else:
    sys.exit(0)  # Ignore unknown events (empty stdout -> HTTP 204)
```

### Node.js: адаптер упоминаний в чате

Сохраните этот исполняемый файл как `./hooks/slack.js`.

```javascript
#!/usr/bin/env node
const payload = JSON.parse(require('fs').readFileSync(0, 'utf8'));

// Only react to app mentions
if (payload.event?.type !== 'app_mention') {
  process.exit(0);
}

const user = payload.event.user;
const text = payload.event.text.replace(/<@[A-Z0-9]+>/g, '').trim();
const channel = payload.event.channel;

console.log(`Chat request from <@${user}> in #${channel}:

${text}

Summarize the request concisely. Do not send a reply to the chat service.`);
```

### Bash: адаптер push-событий

Сохраните этот исполняемый файл как `./hooks/github-push.sh` для конфигурации с несколькими хуками ниже.

```bash
#!/bin/bash
set -euo pipefail
# Requires jq. Minimal hook: extract essentials, let the AI figure out the rest

payload=$(cat)
branch=$(printf '%s' "$payload" | jq -r '.ref | sub("^refs/heads/"; "")')

# Only care about main and develop
case "$branch" in
  main|develop) ;;
  *) exit 0 ;;
esac

commits=$(printf '%s' "$payload" | jq -r '.commits[] | "- \(.message) (\(.author.name))"')
files=$(printf '%s' "$payload" | jq -r '.commits[] | (.added[]?, .modified[]?, .removed[]?)' | sort -u)

echo "Push to $branch:
$commits

Files changed:
$files

Review these changes for issues."
```

### Ruby: кастомное оповещение мониторинга

Сохраните этот исполняемый файл как `./hooks/alerts.rb`.

```ruby
#!/usr/bin/env ruby
require 'json'

payload = JSON.parse($stdin.read)
severity = payload['severity']
service = payload['service']
message = payload['message']
metrics = payload['metrics'] || {}

# Only alert on warning and critical
exit 0 unless %w[warning critical].include?(severity)

puts <<~MSG
  #{severity.upcase} alert from #{service}: #{message}

  Metrics: #{metrics.map { |k, v| "#{k}=#{v}" }.join(', ')}

  Please:
  1. Check the #{service} source code for potential causes
  2. Look at recent changes that might have caused this
  3. Suggest immediate mitigation steps
MSG
```

### Go: скомпилированный адаптер деплоя

Сохраните следующий код как `hooks/deploy.go`. В Go-исходнике не может быть shebang; скомпилируйте его и укажите
получившийся исполняемый файл в `script` хука:

```bash
go build -o hooks/deploy hooks/deploy.go
```

```go
package main

import (
    "encoding/json"
    "fmt"
    "io"
    "os"
)

type DeployEvent struct {
    Environment string `json:"environment"`
    Version     string `json:"version"`
    Status      string `json:"status"`
    Services    []struct {
        Name   string `json:"name"`
        Health string `json:"health"`
    } `json:"services"`
}

func main() {
    data, err := io.ReadAll(os.Stdin)
    if err != nil {
        fmt.Fprintln(os.Stderr, err)
        os.Exit(1)
    }
    var event DeployEvent
    if err := json.Unmarshal(data, &event); err != nil {
        fmt.Fprintln(os.Stderr, err)
        os.Exit(1)
    }

    if event.Status != "completed" {
        return // Ignore incomplete deployments: empty stdout produces HTTP 204.
    }

    unhealthy := []string{}
    for _, s := range event.Services {
        if s.Health != "healthy" {
            unhealthy = append(unhealthy, s.Name)
        }
    }

    if len(unhealthy) > 0 {
        fmt.Printf("Deploy %s to %s completed but %d services unhealthy: %v\n",
            event.Version, event.Environment, len(unhealthy), unhealthy)
        fmt.Println("\nInvestigate the unhealthy services and suggest fixes.")
    } else {
        fmt.Printf("Deploy %s to %s successful. All %d services healthy.\n",
            event.Version, event.Environment, len(event.Services))
        fmt.Println("\nRun a quick smoke test on the key API endpoints.")
    }
}
```

## Запуск нескольких хуков

Примерам на Python, Node.js, Bash и Ruby нужны соответствующие интерпретаторы; адаптеру на Bash также нужен `jq`.
Перед запуском сделайте скрипты исполняемыми:

```bash
chmod +x hooks/jira.py hooks/slack.js hooks/github-push.sh hooks/alerts.rb
```

Добавьте эти записи в `hooks.toml` в каталоге конфигурации. Путь к каждому скрипту отсчитывается от каталога запуска:

```toml
[[hooks]]
name = "github"
bind = "127.0.0.1:9001"
script = "./hooks/github-push.sh"
timeout = 30

[[hooks]]
name = "jira"
bind = "127.0.0.1:9002"
script = "./hooks/jira.py"
timeout = 30

[[hooks]]
name = "monitoring"
bind = "127.0.0.1:9003"
script = "./hooks/alerts.rb"
timeout = 15

[[hooks]]
name = "slack"
bind = "127.0.0.1:9004"
script = "./hooks/slack.js"
timeout = 10
```

```bash
printf '%s\n' 'Standby for adapter events.' | \
  octomind run --name ops-agent --daemon --format jsonl \
  --hook github \
  --hook jira \
  --hook monitoring \
  --hook slack
```

Один ИИ-агент, четыре источника событий, у каждого свой скрипт на своём языке. Каждый хук занимает отдельный порт (адреса
`bind` должны быть уникальны). События попадают в один и тот же диалог, на который действуют обычные ограничения контекста
и сжатия. Скрипты могут выполняться параллельно: не полагайтесь на порядок прихода HTTP-запросов, чтобы упорядочить
побочные эффекты.

### Проверка каждого адаптера

Отправьте POST на адрес `bind` и следите по JSONL-потоку сессии за внедрённым ходом:

```bash
curl -X POST http://127.0.0.1:9001/ \
  -H 'Content-Type: application/json' \
  -d '{"ref":"refs/heads/main","commits":[{"message":"smoke test","author":{"name":"CI"},"modified":["README.md"]}]}'
```

Для остальных трёх адаптеров используйте соответствующие тестовые данные:

```bash
curl -i -X POST http://127.0.0.1:9002/ \
  -H 'Content-Type: application/json' -H 'X-Issue-Event: issue_created' \
  -d '{"issue":{"key":"APP-42","fields":{"summary":"Login fails","description":"Login returns 500","assignee":null}}}'
curl -i -X POST http://127.0.0.1:9004/ \
  -H 'Content-Type: application/json' \
  -d '{"event":{"type":"app_mention","user":"U42","channel":"C42","text":"Review the latest changes"}}'
curl -i -X POST http://127.0.0.1:9003/ \
  -H 'Content-Type: application/json' \
  -d '{"severity":"warning","service":"api","message":"Latency increased","metrics":{"p95_ms":800}}'
```

Чтобы использовать скомпилированный Go-адаптер, добавьте его конфигурацию и активируйте его:

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 30
```

```bash
printf '%s\n' 'Standby for deployment events.' | \
  octomind run --name deploy-agent --daemon --format jsonl --hook deploy
```

```bash
curl -i -X POST http://127.0.0.1:9005/ \
  -H 'Content-Type: application/json' \
  -d '{"environment":"staging","version":"1.2.3","status":"completed","services":[{"name":"api","health":"unhealthy"}]}'
```

Ответ `200` с телом `ok` означает, что скрипт внедрил сообщение; `204` — что скрипт завершился с кодом 0 и пустым stdout
(событие отфильтровано); `500` — что скрипт завершился с ненулевым кодом или выполнение не удалось (смотрите журналы
ошибок). В выводе агента с `--format jsonl` должна появиться запись `injected`, где `source_kind` равен `webhook`.

## Шаблоны проектирования скриптов

### Фильтруйте рано и выводите законченный запрос

Чтобы чисто проигнорировать событие, завершитесь с кодом 0 без stdout. Диагностические ошибки отправляйте в stderr, а
stdout оставьте для сообщения, которое должен обработать ИИ. Если скрипт принимает только push-события, поставьте это до
обработки тела:

```bash
[ "${HOOK_HEADER_X_GITHUB_EVENT:-}" = "push" ] || exit 0
```

Адаптеры выше содержат тип события, существенные детали и конкретный запрос. Вывод события из чата не отправляет ответ в
этот сервис; если ответ нужен, настройте необходимые инструменты и явно попросите его доставить.

### Проверяйте подпись до вывода

Сам слушатель запросы не аутентифицирует. Для адаптера, контракт которого использует SHA-256 HMAC в
`X-Hub-Signature-256`, этот полный Python-скрипт завершается ошибкой, если секрет не задан или подпись неверна. Он
читает тело один раз, проверяет именно эти байты и только потом разбирает их:

```python
#!/usr/bin/env python3
import hashlib
import hmac
import json
import os
import sys

secret = os.environ.get("WEBHOOK_SECRET")
if not secret:
    sys.exit("WEBHOOK_SECRET is required")
body = sys.stdin.buffer.read()
signature = os.environ.get("HOOK_HEADER_X_HUB_SIGNATURE_256", "")
expected = "sha256=" + hmac.new(secret.encode(), body, hashlib.sha256).hexdigest()
if not hmac.compare_digest(signature, expected):
    sys.exit("Invalid webhook signature")
payload = json.loads(body)
print(f"Verified event: {payload['message']}\nPlease summarize it.")
```

Сохраните его как `hooks/signed.py`, сделайте исполняемым и передайте общий секрет `WEBHOOK_SECRET` процессу Octomind.
`WEBHOOK_SECRET` определяется этим скриптом, а не полем конфигурации Octomind. Для локальной проверки в обоих терминалах
можно использовать явный тестовый секрет ниже:

```bash
chmod +x hooks/signed.py
export WEBHOOK_SECRET='local-test-only'
```

```toml
[[hooks]]
name = "signed"
bind = "127.0.0.1:9006"
script = "./hooks/signed.py"
timeout = 30
```

```bash
printf '%s\n' 'Standby for signed events.' | \
  octomind run --name signed-agent --daemon --format jsonl --hook signed
```

В терминале-отправителе:

```bash
export WEBHOOK_SECRET='local-test-only'
body='{"message":"Build 42 passed"}'
signature=$(printf '%s' "$body" | python3 -c \
  'import hashlib,hmac,os,sys; print("sha256="+hmac.new(os.environ["WEBHOOK_SECRET"].encode(),sys.stdin.buffer.read(),hashlib.sha256).hexdigest())')
curl -i -X POST http://127.0.0.1:9006/ \
  -H 'Content-Type: application/json' \
  -H "X-Hub-Signature-256: $signature" --data-binary "$body"
```

### Больше времени на работу скрипта

Для скомпилированного адаптера деплоя при необходимости увеличьте таймаут в уже существующей записи:

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 120
```

Замените прежнюю запись `deploy`, не добавляйте дубликат. Таймаут охватывает запись в stdin скрипта и ожидание вывода, но
не ответ ИИ и не предшествующую загрузку тела HTTP-запроса. По истечении слушатель возвращает `504` и завершает
непосредственный дочерний процесс; очистку потомков, запущенных скриптом, он не гарантирует.

## Частые вопросы

**Почему при запуске появляется `No input provided via stdin`?** Демону без TTY нужен непустой промпт через конвейер.
Используйте полную команду запуска с конвейером из раздела «Быстрый старт».

**Почему запуск упал до начала прослушивания?** Проверьте, что выбранное имя хука существует, его скрипт исполняемый,
интерпретатор установлен, а числовой адрес `bind` свободен. Имена и строки `bind` в конфигурации должны быть уникальны.

**Почему слушатель остановился?** Слушатели живут вместе с сессией `run`. Для процесса без присмотра, который должен
ждать между запросами, используйте `--daemon`; интерактивный `run --hook` тоже может ждать в приглашении. Обычный
неинтерактивный запуск может завершиться, когда запланированные задачи и фоновая работа исчерпаны.

**Почему в curl нет ответа ИИ?** HTTP-ответ подтверждает лишь выполнение скрипта и постановку сообщения в очередь. Читайте
вывод сессии. Скрипты хуков сами не могут выбрать тело или статус HTTP-ответа.

**Почему событие пропущено или отклонено?** Пустой stdout (или только пробелы) при коде выхода 0 даёт `204`. Ненулевой код
выхода даёт `500` и запись stderr в журнал. За корректность JSON отвечает ваш скрипт. Дедупликации повторов на уровне
слушателя нет: если отправитель событий повторяет запросы, реализуйте её в адаптере.

Проверьте фильтрацию и правило «только POST» на хуке из быстрого старта:

```bash
curl -i -X POST http://127.0.0.1:9876/events --data-binary ''
curl -i http://127.0.0.1:9876/events
```

Пока этот слушатель запущен, команды вернут `204` и `405` соответственно.

## Справочник по слушателю

**HTTP-статусы, возвращаемые вызывающей стороне:**

| Ситуация | Статус | Внедрено? |
|---|---|---|
| Не-POST метод | `405 Method Not Allowed` | нет — скрипт не запускался |
| Не удалось прочитать тело | `400 Bad Request` | нет |
| Скрипт: код 0, непустой stdout | `200 OK` (тело `ok`) | да |
| Скрипт: код 0, пустой stdout или только пробелы | `204 No Content` | нет — пропущено |
| Скрипт: ненулевой код / не удалось запустить / ошибка ввода-вывода | `500 Internal Server Error` | нет; при ненулевом коде в журнал пишется stderr, в остальных случаях — текст ошибки |
| Скрипт работал дольше `timeout` | `504 Gateway Timeout` | нет |

### Окружение запроса

Скрипт наследует окружение процесса Octomind и получает следующие переменные, зависящие от запроса:

| Переменная | Пример | Описание |
|----------|---------|-------------|
| `HOOK_NAME` | `jira-webhook` | Какой хук сработал |
| `HOOK_METHOD` | `POST` | HTTP-метод |
| `HOOK_PATH` | `/webhook/jira` | Путь запроса |
| `HOOK_QUERY` | `token=abc` | Строка запроса |
| `HOOK_CONTENT_TYPE` | `application/json` | Заголовок Content-Type |
| `HOOK_SESSION` | `my-agent` | Имя сессии |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` | Любой заголовок в виде `HOOK_HEADER_*` |

С их помощью можно разводить события разных типов в одном скрипте, проверять подписи и фильтровать по источнику.

Имена заголовков переводятся в верхний регистр, дефисы становятся подчёркиваниями: `X-Issue-Event` превращается в
`HOOK_HEADER_X_ISSUE_EVENT`. Экспортируются только значения заголовков, представимые в виде текста. Принимается любой
POST-путь; если нужна маршрутизация, используйте в скрипте `HOOK_PATH` и `HOOK_QUERY`. `0.0.0.0` занимает все
IPv4-интерфейсы; в примерах используется loopback для локальных вызывающих.

Реализация: [HTTP-слушатель и запуск скриптов](../../src/session/webhook_listener.rs), [проверка
конфигурации](../../src/config/validation.rs) и [жизненный цикл CLI-сессии](../../src/session/chat/session/main_loop.rs).

## См. также

- [Демон и хуки](../integration/03-daemon-and-hooks.ru.md)
- [Событийно-управляемый агент](02-event-driven-agent.ru.md)
- [Ограничители](../usage/18-guardrails.ru.md)
- [Переменные окружения](../reference/04-environment-variables.ru.md)
