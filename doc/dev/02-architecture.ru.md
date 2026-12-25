# Архитектура рантайма AI-агента Octomind

Это руководство для контрибьюторов: оно помогает проследить запрос от конфигурации CLI через сессии, MCP-инструменты и
плагины в рантайме Octomind. Здесь описаны границы рантайма, которые нужно сохранять при изменении кода.

## Точки входа и настройка сессии

`src/main.rs` разбирает подкоманду clap и загружает `Config`, прежде чем передать управление в `src/commands/`. Голый
`octomind` использует аргументы `run` по умолчанию.

| Режим | Обработчик команды | Настройка сессии |
|-------|--------------------|------------------|
| Интерактивный или конвейерный CLI | `src/commands/run.rs` | `src/session/chat/session/main_loop.rs` |
| WebSocket | `src/commands/server.rs` | `src/websocket/server.rs` |
| ACP stdio | `src/commands/acp.rs` | `src/acp/agent.rs` |
| Внешний воркфлоу | `src/commands/workflow.rs` | дочерние процессы `octomind run --format jsonl`, которыми управляет `src/workflow/proc.rs` |

Все транспорты передают роль и `SessionMode` в `init_session_services` из `src/session/context.rs` внутри
`with_session_id`. Вызывающие: `init_session_runtime` в CLI (интерактивный и конвейерный режимы), `new_session` и
`load_session` в ACP (но не `initialize`), а в WebSocket — привязка и повторная загрузка с диска. Состояние с ключом по сессии добавляйте там и
освобождайте в `cleanup_session`, а не в отдельном транспорте. Порождённая работа сессии тоже должна входить в `with_session_id`.

Исключение — MCP-elicitation: каждый транспорт задаёт своего отвечающего в зависимости от того, как может ответить пользователь.
Интерактивный CLI задаёт его заново при переключении сессий. О владении отвечающим, маршрутизации и очистке см.
[MCP-elicitation](03-mcp-server-development.ru.md#elicitation).

Путь CLI `run` владеет IPC-слушателем `octomind send` и настроенными слушателями вебхуков. ACP и WebSocket
используют собственные транспорты и запускают мониторы входящих сообщений для асинхронных событий расписания и заданий.

Запустите сессию или выберите транспорт с помощью этих точек входа (запускайте каждую отдельно):

```bash
octomind login
octomind run --name architecture-notes
printf '%s\n' 'Explain the session initialization contract.' | octomind run --format jsonl
octomind acp
octomind server --host 127.0.0.1 --port 8080
```

`run` принимает позиционный аргумент роли/тега, а не сообщения. Промпты через конвейер читаются из stdin; `--format plain`
и `--format jsonl` явно выбирают неинтерактивный вывод. ACP ожидает клиента, говорящего на его stdio-протоколе;
команда WebSocket слушает клиентов, а не читает промпт из терминала. Определения воркфлоу см. в
[Воркфлоу](../usage/09-workflows.ru.md).

### ACP в общем процессе и запуски без возможности ответа

Запуск tap или запись ACP в `[[commands]]` проходит через `run_acp_command` в `src/acp/driver.rs`. Функция
`open_peer` использует `AcpCommand::parse` и `Agent::start` из `src/acp/hosted.rs`: если собственная команда
ACP этого бинарного файла получит то же окружение, она выполняется в другом потоке и обменивается данными
через канал в памяти. Тот же драйвер запускает дочерний процесс при другом исполняемом файле, изоляции в
песочнице, `--resume-recent`, другом рабочем каталоге, уже размещённом в процессе агенте с тем же ID или
конфликтующих параметрах запуска подключённого MCP-сервера с тем же именем (`runs_with_other_launch`).

Размещённые в общем процессе агенты не делят сессию: телеметрия относится к обслуживаемой сессии. Не позволяйте
ACP менять флаги всего процесса при работе в общем процессе: `initialize` проверяет `on_agent_thread()`, а
`is_hosted()` распознаёт и задачи сессии за пределами этого потока. Диагностика пишется в `acp-debug.log`.
Паника такого агента в релизной сборке аварийно завершает весь процесс; его MCP-соединения остаются открытыми
до завершения процесса.

Функция `no_reply_section` в `src/session/prompt.rs` добавляет `<delegated_run>` для агентов, которыми
управляет Octomind, в том числе для агентов в общем процессе и агентов tap, либо `<autonomy>` для остальных
неинтерактивных запусков и запусков с выводом JSONL, включая шаги воркфлоу. Интерактивный CLI, WebSocket и
обычные сессии ACP в IDE не получают ни одной из этих секций. Признак делегирования определяется по идентификатору
клиента ACP в `initialize` или по `is_hosted()` (см. `is_delegated` в `src/agent/inputs.rs`).
Обе секции используют `NO_REPLY_RULES`. Меняйте эти правила в рантайме и проверяйте их на разных моделях, а не
дублируйте в промптах tap, скиллах или шагах воркфлоу. В них указывайте только действия, требующие явного
одобрения, и, если одобрение запросить нельзя, поведение по умолчанию для конкретной задачи.

## Конфигурация и роли

`Config::load` в `src/config/loading.rs` выбирает путь к конфигу, при необходимости обновляет этот файл, затем сливает все
файлы TOML из его каталога. Первым загружается `config.toml`, затем обычные соседние файлы по алфавиту, последними —
файлы `mcp-*.toml`. Таблицы сливаются в глубину; массивы таблиц конкатенируются и сохраняют последнюю целую запись для
каждого `name`; скалярные массивы заменяют более ранние. Затем идут десериализация, построение карты ролей и валидация.
`OCTOMIND_CONFIG_PATH` выбирает файл и его соседний каталог, а не изолированную загрузку одного файла.

`Config::get_merged_config_for_role` в `src/config/merge.rs` выбирает серверы, на которые ссылается роль или которые
сопоставлены через `auto_bind` по точному совпадению строки. Если роль использует непустой список `allowed_tools`,
инструменты вне его шаблонов отфильтровываются. Роли интерактивного CLI получают узкое наложение для `schedule` и
`monitor`; пути с конвейером, ACP и WebSocket сохраняют обычное слияние ролей.

Например, добавьте эту роль в соседний файл `roles.toml` в каталоге конфигурации. При замене записи с тем же именем нужно
дать определение роли целиком; имена сопоставляются точно.

```toml
[[roles]]
name = "architecture_reader"
system = "Explain the supplied architecture text. State what the text does not establish."
welcome = "Paste the source or question to inspect."

[roles.model]
max_tokens = 8192

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind config --validate
octomind run architecture_reader
```

### Назначения моделей

Octomind делает запросы к модели для двух назначений, они представлены `ModelPurpose` в `src/providers.rs`. В enum всё ещё
есть вариант `Supervisor`, он входит в контракт с хабом Octomind; сейчас никакой код octomind его не отправляет.

| Назначение | Владелец конфигурации | Типичные вызывающие |
|------------|-----------------------|---------------------|
| Main | `[model]`, с профилем роли и переопределениями имени в рантайме | обычные запросы сессии и шагов воркфлоу |
| Compression | `[compression.model]` | сжатие разговора |

Полный профиль `[model]` — база наследования. Роль и таблицы `[compression.model]` — частичные переопределения.
Поставляемое значение по умолчанию для обоих назначений — `octohub:auto`, аутентификация через `octomind login`, как
показано выше. `src/config/model.rs` разрешает отсутствующие поля переопределений по основному профилю; явное значение
для сжатия по умолчанию берётся из `config-templates/default.toml`. Плагин, такой как Besydr, использует собственные
настройки модели.

## Активация MCP и маршрутизация инструментов

Конфигурация по умолчанию объявляет четыре встроенных сервера:

| Сервер | Набор инструментов |
|--------|--------------------|
| `core` | Режим кода (`code` и поиск по каталогу); `recall`, когда включено внимание или управление вниманием; `context` в делегированной сессии |
| `orchestration` | `tap`, `schedule`, `monitor` |
| `runtime` | управление `mcp`, `skill`, `capability` |
| `local` | Исполняемые инструменты проекта в `<workdir>/.agents/tools/` |

`initialize_servers_for_role_with_callback` запускает настроенные stdio- и HTTP-серверы и сообщает о ходе. Затем
`tool_map::initialize_tool_map` сопоставляет имя каждого видимого инструмента с конфигурацией его сервера. Вызов проходит
через `execute_tool_call` и `try_execute_tool_call`; встроенные вызовы попадают в `route_builtin_tool`, а внешние
пересылаются через `mcp::server::execute_tool_call`.

Существуют два перечня. `get_available_functions` возвращает все вызываемые инструменты и служит для маршрутизации и
отображения. `get_model_functions` возвращает то, что отправляется модели. При включённом `[mcp] code_mode` (по умолчанию)
это встроенные инструменты и `code`, который идёт с каждой сессией, где есть внешний инструмент; внешние инструменты
становятся каталогом сигнатур скриптов внутри описания `code` (`src/mcp/code/`). Если этот каталог длиннее
`mcp_response_tokens_threshold` токенов (20000 по умолчанию, `0` снимает ограничение), `src/mcp/code/mod.rs` отправляет
вместо него список серверов и добавляет инструмент `search_tools`; скрипты также могут посмотреть сервер через
`help("server")`. Вызовы инструментов из скрипта возвращаются через `execute_tool_call`, поэтому ограничители
(guardrails) и проверка `tool.before` применяются к каждому из них.

Динамические MCP-серверы обновляют карту инструментов во время работы. Их реестры привязаны к сессии, когда активен
контекст сессии, а проверки при выполнении отклоняют динамический инструмент, принадлежащий другой сессии. Локальные
исполняемые инструменты проекта в `<workdir>/.agents/tools/` используют синтетический сервер `local` и перепроверяются
относительно текущего workdir.

## Контекст сессии и асинхронный ввод

`src/session/context.rs` привязывает по ID сессии входящие сообщения, состояние запусков tap, скиллы, расписания, приватные
роли tap, динамические MCP-серверы и другие сервисы рантайма. Благодаря этому параллельные сессии ACP и WebSocket
не делят логические очереди, даже если используют общие MCP-соединения. `target_tool_map` в `src/mcp/tool_map.rs`
может использовать общую карту инструментов процесса при совпадении конфигураций. Сессии агентов, размещённых в
этом же процессе, и сессии с отличающейся конфигурацией инструментов используют собственные карты.

Асинхронный внешний ввод попадает в `src/session/inbox.rs` как `InboxMessage` с типизированным источником: расписание,
монитор, фоновый агент/задание, запуск tap, скилл, inject, вебхук, хук ограничителя или валидатор. У заметок плагинов
отдельные пути; не все они — входящие сообщения. Циклы демона CLI, ACP и WebSocket вычитывают очередь и запускают один и
тот же конвейер ответа ИИ для каждого внедрённого хода.

Для демона CLI оставьте первую команду работающей и отправляйте из другого терминала:

```bash
printf '%s\n' 'Wait for the next request.' | octomind run --name architecture-demo --daemon --format jsonl
```

```bash
octomind send --name architecture-demo 'Explain which session services are initialized.'
```

Unix IPC-сокеты находятся в `$XDG_RUNTIME_DIR/octomind` или во временном каталоге системы с суффиксом UID; Windows
использует именованные каналы. Они локальны для хоста, даже если постоянные данные общие (`src/directories.rs`,
`src/commands/send.rs`).

### Ходы пользователя и асинхронные вызовы инструментов

В начале хода обрабатываются слеш-команды, затем по вводу пользователя активируются скиллы, прежде чем промпт
попадёт к ограничителям, в конвейер, воркфлоу и слои. Сохраняйте вызов `run_activation` в обоих циклах CLI,
в `prompt` транспорта ACP, в `handle_user_message` транспорта WebSocket и для пользовательских ходов из очереди
в `add_inbox_batch`. Встроенные в запрос возможности tap тоже активируют скиллы. Запросы к модели начинайте
отслеживать с `src/session/chat/session/api_executor.rs`, а обработку ответа, цикл вызовов инструментов и
`run_validators` — с `src/session/chat/response.rs`.

Вызовы инструментов, для которых разрешён фоновый режим, могут продолжиться как фоновые задания, если длятся
дольше `mcp.async_yield_seconds` (`0`, значение по умолчанию, отключает это). Модуль `src/session/chat/response/async_calls.rs` отвечает за возврат
управления, перевод вызова в фон, уведомление о том, что задание ещё выполняется, и логику `wait`. Результаты
хранятся в `src/session/background_jobs.rs` и возвращаются в историю диалога через `add_late_tool_results` в
`src/session/chat/response/tool_execution.rs`. Функция `project_async_results` в `src/providers.rs` формирует
их представление для провайдеров с нативной поддержкой асинхронных вызовов и без неё.

### Поверхности вывода

`src/session/output.rs` определяет три приёмника поверх общей схемы `websocket::ServerMessage`:

- `SilentSink` отбрасывает структурированные события, потому что отрисовка CLI выполняется отдельно.
- `JsonlSink` сериализует одно серверное сообщение на строку stdout.
- `WebSocketSink` пересылает серверные сообщения через канал.

ACP переводит те же внутренние события в уведомления ACP `session/update` и метаданные расширений, а не сериализует
JSON WebSocket в stdout.

## Хранение и сжатие

Каждая сессия использует append-only журнал JSONL со сжатием zstd, путь к которому определяет `src/session/logger.rs`.
`src/session/persistence.rs` воспроизводит сводки, сообщения, записи команд, точки сжатия/восстановления и сохранённые
знания. Модули плана и расписания отдельно восстанавливают свои снимки из того же журнала.

Оркестратор сжатия — `check_and_compress_conversation` в `src/session/chat/conversation_compression/`. Автоматические
запуски обычно ждут, пока контекст не превысит порог в токенах, который Octomind подстраивает (линия срабатывания).
Завершённая задача плана или истёкший кэш промптов в момент отправки нового сообщения могут запустить сжатие раньше.
Пауза может отложить запуск, но не дальше предела контекста. `/done` использует тот же движок с `CompressionTrigger::Done`.
Успешное сжатие записывает `COMPRESSION_POINT`, сохраняет новое состояние, удерживает ограниченный объём критически
важных знаний и обычно хранит архив без потерь для того, что не попало в сводку. PACT — это режим сжатия, который
включают `compression.attention.enabled` или `compression.attention.governance.enabled` (второй включён по умолчанию). В `conversation_compression/apply.rs` необязательное
сжатие PACT прерывается, если проверка архива не проходит; принудительное может продолжиться после сбоя хранилища,
но без точного воспроизведения на этом цикле.

В интерактивной сессии `architecture-notes` выше завершите задачу, сожмите разговор и выйдите:

```text
/done
/exit
```

```bash
octomind run --resume architecture-notes
```

У `/done` есть и перехват промпта в CLI/ACP, и общий обработчик команд для сообщений расширений ACP и команд WebSocket.
Поведение для пользователя описано в разделе [Сжатие](../usage/08-compression.ru.md).

### Плагины и наблюдаемость

Супервизия и обучение не входят в octomind. Плагин — это отдельная программа, которой octomind отправляет события (начало
сессии, каждый промпт, до и после вызовов инструментов, конец хода) и ответы которой он применяет; хост находится в
`src/plugins/`, а запись в конфигурации — в `src/config/plugins.rs`. Новая конфигурация перечисляет один плагин, Besydr.
От прежнего встроенного супервизора octomind сохранил `src/session/accounting/`, `src/session/self_report.rs`,
`src/session/recite.rs`, `src/session/notice.rs`, `src/session/repeat_guard.rs`, `src/mcp/tool_shape.rs`,
`src/acp/handback.rs` и `src/plugins/workdir.rs`. Сторону для пользователя см. в [плагине Besydr](../usage/14-supervisor.ru.md) и
разделе [Обучение](../usage/13-learning.ru.md).

`src/session/accounting/` хранит то, что плагины и фоновое сжатие потратили от имени сессии; это показывает `/info`.
Сохраняемый учёт сессии находится в `SessionInfo`; анонимная телеметрия имеет собственную явную схему в
`src/telemetry.rs`. Не делайте выводов о содержимом одного приёмника по другому.

```text
/info
```

## Устранение неполадок и границы ошибок

- Слои команд и настройки используют `anyhow::Result` с контекстными ошибками.
- Сбои параметров и инструментов MCP возвращают `Ok(McpToolResult::error(...))`, чтобы модель получила исправимую ошибку инструмента.
- Центральная маршрутизация/отмена может вернуть жёсткий `Err`, который конвейер ответа выводит на границе транспорта.
- ACP резервирует stdout и stderr для протокольного трафика; трассировка и структурированные ошибки протокола уходят в
  файлы в каталоге логов Octomind.

Если инструмент отсутствует, проверьте `server_refs` роли, точный тег `auto_bind` и `allowed_tools`, затем
сопоставление в `src/mcp/tool_map.rs`. Внутри сессии начните с:

```text
/mcp
/loglevel debug
```

Перед добавлением состояния сессии найдите все инициализаторы и пути очистки:

```bash
rg -n 'init_session_services|cleanup_session' src/session src/acp src/websocket
```

## Структура исходников

```text
src/
  main.rs                         CLI parsing and subcommand dispatch
  commands/                       run, login, server, acp, tap, send, workflow
  config/                         TOML loading, merge, validation, migrations, roles
  agent/                          tap registry, manifests, capabilities, dependencies
  acp/                            ACP stdio agent and extension commands
  protocol.rs                     shared JSONL, WebSocket and ACP event frames
  websocket/                      WebSocket transport and server
  engine/                         outside coding programs that can run a WebSocket session
  workflow/                       external workflow schema, validation, execution
  mcp/
    mod.rs                        initialization and builtin/external tool routing
    tool_map.rs                   process and per-session tool-to-server maps
    process.rs                    external process state and notification bridges
    server.rs                     stdio and HTTP MCP clients
    core/                         recall and local project tools
    code/                         code mode and catalog search
    orchestration/                tap, schedule, monitor
    runtime/                      mcp, skill, capability management
    oauth/                        OAuth discovery, PKCE, callback, token storage
  session/
    context.rs                    session-keyed service registries
    persistence.rs                session replay and listing
    logger.rs                     compressed JSONL event log
    inbox.rs                      injected-message queue and source labels
    inject_listener.rs            octomind send IPC endpoint
    webhook_listener.rs           HTTP POST → script → inbox
    output.rs                     silent, JSONL, and WebSocket sinks
    chat/
      response.rs                 response and tool-call processing
      conversation_compression/   compression gate, summary, archive, knowledge
      session/                     setup, loops, commands, API preparation/execution
  plugins/                        plugin host: protocol, transports, install, per-session state
  sandbox/                        Linux Landlock and macOS Seatbelt policies
  logging/                        CLI/ACP/WebSocket tracing and ACP error sink
  providers.rs                    octolib adapter and model-purpose tagging
  directories.rs                 data, config, session, log, and runtime paths
```

Тесты обычно лежат в соседних файлах `*_tests.rs` и подключаются явным объявлением модуля с `#[path = "..."]`.

## Ключевые зависимости

- `octolib`: реализации провайдеров, метаданные моделей и локальные эмбеддинги
- `rmcp`: MCP-клиенты и типы протокола
- `agent-client-protocol`: типы ACP и цикл stdio-соединения
- `tokio`: асинхронный рантайм, задачи, процессы, сеть и каналы
- `clap`: разбор CLI
- `serde`, `serde_json` и `toml`: сериализация конфигурации и протоколов
- `hyper`: HTTP-сервер вебхуков
- `tokio-tungstenite`: транспорт WebSocket
- `crossterm`: интерактивное поле ввода в терминале (сырые клавиши, bracketed paste, перерисовка живых строк)

## См. также

- [Сборка из исходников](01-building-from-source.ru.md)
- [Разработка MCP-серверов](03-mcp-server-development.ru.md)
- [Добавление движка](06-adding-an-engine.ru.md)
- [Справочник по конфигурации](../reference/03-config-reference.ru.md)
- [Интеграция ACP](../integration/02-acp-protocol.ru.md)
- [WebSocket-сервер](../integration/01-websocket-server.ru.md)
