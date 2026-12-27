# Структурированный вывод: JSON Schema и JSONL для ответов LLM

Руководство показывает, как получать активность сессии Octomind в виде JSONL и запрашивать у модели ответы по JSON Schema в
машиночитаемой форме. Оно предназначено для скриптов и клиентов.

Эти две опции делают разное: `--format jsonl` печатает происходящее в сессии как JSON-события; `--schema` просит модель
отвечать в форме вашей JSON Schema. WebSocket и ACP отдают активность по своим собственным протоколам.

## Быстрый старт с JSONL

Команда `run` принимает флаг `--format` с двумя допустимыми значениями:

- `plain` — вывод в терминал для человека (по умолчанию).
- `jsonl` — по одному JSON-объекту на строку (JSON Lines) в stdout.

Любое другое значение парсер аргументов отклоняет до начала сессии.

Флаг `--format jsonl` переводит Octomind в неинтерактивный режим: он читает промпт из **stdin** и выводит сессию потоком
JSONL.

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

Если тег не указан, используется настроенное значение по умолчанию (в поставке — `assistant`):

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

Примечания:

- Из подкоманд, обслуживающих сессии, флаг `--format` есть только у `run`; `server` и `acp` работают по своим протоколам.
  Отдельная команда `workflow` тоже принимает `--format`, но события в stdout выводит только значение `jsonl`.
- Для обычных одноразовых запусков `--format` требует stdin из канала. Без `--format` перенаправленный stdin тоже запускает
  неинтерактивный запуск, но с обычным выводом. Пустой канал отклоняется. `--format jsonl --daemon` может стартовать без
  начального промпта, если stdin — терминал.
- По умолчанию используется `assistant` (tap-агент из встроенного tap по умолчанию `muvon/tap`); в стандартной
  конфигурации также есть локальные роли `task_refiner`, `task_researcher` и `reduce`. (Полный набор флагов — в [справочнике
  по CLI](../reference/01-cli-reference.ru.md), имена — в разделе [Роли](06-roles.ru.md).)

## Что содержит поток JSONL

Каждая строка — отдельный JSON-объект. События сессии различаются по полю `type`. У результата слэш-команды,
переданной через конвейер, вместо него может быть поле верхнего уровня `command_type`. В таблице перечислены события
сессии.

| `type` | Значение | Ключевые поля |
|--------|---------|-----------|
| `assistant` | Текст ответа ассистента | `content`, `session_id` |
| `thinking` | Рассуждения модели (отдельно от ответа) | `content`, `session_id` |
| `tool_use` | Агент собирается вызвать инструмент | `tool`, `tool_id`, `server`, `params`, `session_id` |
| `tool_result` | Результат вызова инструмента | `tool`, `tool_id`, `server`, `content`, `success`, `session_id` |
| `cost` | Учёт токенов и стоимости | `session_tokens`, `session_cost`, `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`, `session_id` |
| `status` | Некритичные сообщения о состоянии или справочная информация | `message`, `session_id?`, `data?` |
| `error` | Сообщение об ошибке | `message`, `request_id?` |
| `retry` | Неудачный вызов модели сейчас будет повторён; ход не окончен | `purpose`, `provider`, `model`, `attempt`, `max_retries`, `delay_ms`, `reason`, `message`, `session_id?` |
| `mcp_notification` | Уведомление, пересланное от MCP-сервера | `server`, `method`, `params`, `tool_id?` |
| `skill` | Событие жизненного цикла скилла (`activate` / `use` / `forget`) | `action`, `name`, `trigger?`, `session_id` |
| `evolution` | Событие жизненного цикла сгенерированного поведения | `action`, `id`, `name`, `kind`, `state`, `scope`, `session_id` |
| `injected` | Не пользовательское сообщение, внедрённое в цикл (расписание, монитор, фоновый агент или задача, запуск tap, скилл, вебхук, ограничитель и т. д.) | `source_kind`, `source_label`, `content`, `session_id` |

`session_cost` — всегда число. Запрос с неизвестной ценой считается как `0`, и тогда событие содержит `unpriced: true`.

Транспорт WebSocket дополнительно отправляет `ack` для корректного клиентского кадра, включая корреляцию запроса и
идентификаторы сессии. У запуска `run --format jsonl` через канал нет входящего WebSocket-кадра, который нужно подтверждать.

Примеры событий запуска с `jsonl` (один объект на физическую строку):

```jsonl
{"type":"status","message":"Session created: my-session","session_id":"my-session"}
{"type":"tool_use","tool":"mcp","tool_id":"call_abc","server":"runtime","params":{"action":"list"},"session_id":"my-session"}
{"type":"tool_result","tool":"mcp","tool_id":"call_abc","server":"runtime","content":"No MCP servers configured or registered.","success":true,"session_id":"my-session"}
{"type":"assistant","content":"No additional MCP servers were found.","session_id":"my-session"}
{"type":"cost","session_tokens":1234,"session_cost":0.0,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":30,"cache_write_tokens":4,"reasoning_tokens":0,"session_id":"my-session"}
```

Чтобы получить каждое сообщение ассистента по мере появления, отфильтруйте поток через `jq` (установите `jq` отдельно):

```bash
echo "Summarize recent changes" | octomind run --format jsonl \
  | jq -r 'select(.type == "assistant") | .content'
```

Чтобы получить только последнее сообщение ассистента из завершённого одноразового запуска, соберите события и выберите
последнее:

```bash
printf '%s\n' 'Summarize recent changes' | octomind run --format jsonl \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content // empty'
```

Такая команда ждёт EOF, поэтому для демон-сессий используйте потоковый фильтр. Проверяйте код завершения процесса-источника
наравне с событиями `error`: сбои до инициализации сессии могут попасть в stderr.

### Слэш-команды через конвейер

Чтобы различать строки, проверяйте оба поля. Для новой сессии `notes` с одним запросом к модели этот пример выведет
`assistant`, `cost`, `cost`, а затем `list` и `effort`.

```bash
echo 'hello' | octomind run --format jsonl --name notes > notes.jsonl
jq -r '.type // .command_type' notes.jsonl
echo '/list' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
echo '/effort' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
```

Обе команды завершаются сразу после вывода результата, поэтому не ждите в конце события `cost`. WebSocket передаёт
результаты команд в `status.data`. Ниже показаны отдельные поля результатов CLI:

```jsonl
{"command_type":"list","sessions":[{"name":"notes"}],"total_sessions":1}
{"command_type":"effort","new_effort":"medium","changed":false}
```

### Как узнать общую стоимость сессии

При завершении разового запуска может прийти ещё одно событие `cost`. Дочитайте файл до конца и для каждого
`session_id` возьмите последнее значение `session_cost`. Не складывайте промежуточные итоги. Для единственной сессии
из примера подойдёт такой фильтр:

```bash
jq -s 'map(select(.type == "cost")) | last.session_cost // empty' notes.jsonl
```

Если запрос стоит 0,01 доллара США, два значения `0.01` всё равно означают общий итог 0,01 доллара. После `--resume`
вычтите прежний итог, чтобы оценить стоимость нового хода (`0.02 - 0.01 = 0.01` USD).

## Принудительная схема (`--schema`)

Сохраните эту схему как `todos.schema.json`:

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["todos"],
  "properties": {
    "todos": {"type": "array", "items": {"type": "string"}}
  }
}
```

Передайте файл в `octomind run`, чтобы запросить ответы такой формы:

```bash
printf '%s\n' 'List three follow-up tasks for a completed deployment' | octomind run --format jsonl --schema todos.schema.json
```

- Схема прикрепляется к запросам к модели на протяжении всего процесса, включая повторные запросы после инструментов и
  ходы демона. События активности сохраняют обычную внешнюю форму; строка `assistant.content` содержит ответ модели.
- Провайдер вашей модели должен сообщать о поддержке структурированного вывода, иначе запуск завершится ошибкой при
  старте. Это сообщение берётся из библиотеки провайдеров, с которой собран Octomind; оно не гарантирует, что схему
  соблюдает каждый маршрут.
- Как и `--model`, схема — **переопределение на время выполнения**: она не сохраняется вместе с сессией, поэтому при
  возобновлении передайте её снова.
- Файл должен быть корректным JSON с объектом в корне; Octomind не компилирует всю схему при загрузке. Готовый пример
  поставляется в [`config-templates/todos.schema.json`](../../config-templates/todos.schema.json).
- `--schema` есть только у `octomind run` — сообщения инициализации сессии в WebSocket и ACP схему не принимают.

Успешный ответ, соответствующий схеме, всё равно приходит обёрнутым в событие:

```json
{"type":"assistant","content":"{\"todos\":[\"Check logs\",\"Verify health\",\"Record the release\"]}","session_id":"deployment"}
```

Разберите ответ отдельно от оболочки события:

```bash
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content | fromjson'
```

При возобновлении передайте схему снова:

```bash
printf '%s\n' 'List remaining tasks' | octomind run --name deployment --format jsonl --schema todos.schema.json
```

Проверяйте ответы по своей схеме в своём приложении. Проверка при старте и разбор JSON не гарантируют, что каждый ответ
соответствует схеме.

Сжатие проверяет это отдельно: если провайдер заявляет, что соблюдает схемы для модели, сжатие отправляет строгую
JSON-схему; иначе запрашивает XML и разбирает его локально. Настройка описана в разделе
[Сжатие контекста](08-compression.ru.md).

## Двунаправленные клиенты

Для клиента, которому нужно отправлять дополнительные ходы, запустите любой из серверных режимов:

```bash
octomind server --host 127.0.0.1 --port 8080
```

Или позвольте ACP-клиенту запустить его сам:

```bash
octomind acp
```

WebSocket использует то же семейство событий, что и JSONL. Отправьте кадр сессии, дождитесь его статуса, затем отправьте
сообщение пользователя:

```jsonl
{"type":"session","request_id":"create-1","session_id":"deployment"}
{"type":"message","request_id":"turn-1","session_id":"deployment","content":"Summarize the deployment status"}
```

`ack` подтверждает приём корректного кадра, а не завершение его обработки. Для корреляции подтверждений и ошибок
используйте `request_id`, а для событий сессии — `session_id`. Подключения из браузера требуют совпадающего
`--allow-origin`:

```bash
octomind server --allow-origin http://localhost:3000
```

ACP отображает активность в собственные обновления сессии и поддерживает запросы `_octomind/command`. Полный пример
полезной нагрузки команды — в разделе [Интеграция с редакторами](12-editor-integration.ru.md). Ни один из транспортов не
принимает схему при создании сессии.

## Частые вопросы

**Почему ответ всё ещё строка?** `--schema` задаёт форму ответа внутри `assistant.content`; разберите эту строку как
JSON. Оболочка события не меняется.

**Почему при старте моя схема отклоняется?** Проверьте, что файл читается, является корректным JSON и на верхнем уровне
содержит объект. Если модель сообщает об отсутствии поддержки структурированного вывода, выберите подходящую модель
через `--model`.

**Почему конвейер выглядел успешным, хотя Octomind завершился с ошибкой?** В Bash включите `pipefail`, чтобы последующий
фильтр не скрывал сбой процесса-источника:

```bash
set -o pipefail
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -c 'select(.type == "assistant")'
```

## Исходный код

- [CLI и stdin](../../src/commands/run.rs)
- [Содержимое событий](../../src/protocol.rs)
- [Загрузка схемы и проверка возможностей](../../src/session/completion.rs)
- [Выбор JSON или XML для сжатия](../../src/session/chat/conversation_compression/ai.rs)

## См. также

- [Справочник по CLI](../reference/01-cli-reference.ru.md)
- [Воркфлоу](09-workflows.ru.md)
- [Сжатие контекста](08-compression.ru.md)
- [Интеграция с редакторами](12-editor-integration.ru.md)
- [WebSocket-сервер](../integration/01-websocket-server.ru.md)
