# Разработка MCP-серверов: встроенный MCP-сервер на Rust

Добавляйте встроенный MCP-сервер на Rust, когда расширяете сам Octomind: от определений инструментов и маршрутизации до
проверки. В этом руководстве для контрибьюторов также описаны активация по ролям, обработка ошибок и полный пример.

## Когда добавлять новый сервер

Добавляйте встроенный сервер, когда нужно:

- Глубокая интеграция с внутренностями Octomind (состояние сессии, конфигурация)
- Функциональность, которой нечего делать во внешнем процессе
- Инструменты, которым нужен доступ к координатору MCP

Для внешних инструментов используйте настроенный сервер `stdio` или `http`; см. [MCP-инструменты](../usage/07-mcp-tools.ru.md). Для
скрипта проекта см. [Локальные инструменты](../usage/17-local-tools.ru.md).

> Терминология: в кодовой базе инструмент определяется структурой `McpFunction` (`name`, `description` и `parameters` в
> формате JSON Schema), а вызов во время работы называется `McpToolCall` и возвращает `McpToolResult`. «Функция» — это
> статическое определение; «инструмент» — вызываемая поверхность рантайма.

> Самый короткий образец для копирования: прочитайте `src/mcp/core/functions.rs`, `src/mcp/core/recall.rs` и то, как сервер
> `core` подключён в `src/mcp/mod.rs`. Планирование выполняет плагин, и это не пример определения инструмента.

## Встроенные серверы

Три встроенных сервера поставляются как записи `[[mcp.servers]]` в `config-templates/default.toml` (`core`,
`orchestration`, `runtime`):

| Сервер | Расположение | Инструменты |
|--------|--------------|-------------|
| `core` | `src/mcp/core/` | `recall`, когда включено внимание или управление вниманием; `context` в делегированной сессии |
| `orchestration` | `src/mcp/orchestration/` | `tap`, `schedule`, `monitor` |
| `runtime` | `src/mcp/runtime/` | `mcp`, `skill`, `capability` |

`filesystem` упоминается в поставляемых ролях, но не объявлен в массиве серверов по умолчанию. Наборы внешних инструментов
берутся из разрешённого tap/capability или вашей конфигурации; изучайте их обнаруженные схемы, а не предполагайте
фиксированный список инструментов (`src/agent/registry.rs`, `src/mcp/server.rs`).

## Пошаговое руководство

### 1. Создайте модуль сервера

В примере ниже добавляется `text_metrics`, который предоставляет `text_length` для подсчёта скалярных значений Unicode в
строке. Эти имена — пример кода, который нужно реализовать, а не существующие поставляемые инструменты.

```text
src/mcp/
  text_metrics/
    mod.rs        # Function definitions + execute fn
```

Начинайте каждый новый файл Rust с заголовка Apache 2.0 из репозитория.

### 2. Реализуйте `get_all_functions()`

Верните список определений `McpFunction`. Поле `parameters` — это JSON Schema, построенная через `serde_json::json!`.
`get_recall_function()` в `src/mcp/core/recall.rs` — самый короткий актуальный пример:

```rust
use crate::mcp::McpFunction;
use serde_json::json;

pub fn get_all_functions() -> Vec<McpFunction> {
    vec![McpFunction {
        name: "text_length".to_string(),
        description: "Count Unicode scalar values in a non-empty string.".to_string(),
        freeform: None,
        parameters: json!({
            "type": "object",
            "properties": {
                "text": {
                    "type": "string",
                    "description": "The text to count",
                    "minLength": 1
                }
            },
            "required": ["text"],
            "additionalProperties": false
        }),
    }]
}
```

Если список ваших функций зависит от конфигурации, принимайте `&Config` напрямую, как показано в разделе
[Функции, зависящие от конфигурации](#функции-зависящие-от-конфигурации).

### 3. Зарегистрируйте перечисление, маршрутизацию и карту инструментов

Добавьте объявление модуля и **три** ветки match: перечисление и выполнение в `src/mcp/mod.rs`, а также сопоставление в
`src/mcp/tool_map.rs`. Если подключено только перечисление или только выполнение, инструмент окажется недоступным или
немаршрутизируемым.

**(a)** Объявите модуль рядом с другими строками `pub mod` (`src/mcp/mod.rs`):

```rust
pub mod text_metrics;
```

**(b)** Добавьте ветку перечисления в `server_functions_for`, чтобы инструмент предлагался модели. Для сервера без
состояния используйте кэширующий помощник `get_filtered_server_functions`:

```rust
"text_metrics" => {
    get_filtered_server_functions("text_metrics", &allowed, text_metrics::get_all_functions)
}
```

**(c)** Добавьте ветку выполнения в `route_builtin_tool` (`src/mcp/mod.rs`), которая вызывает вашу функцию выполнения и
превращает жёсткую ошибку в мягкий результат-ошибку:

```rust
"text_metrics" => {
    let result = text_metrics::execute_tool(call)
        .await
        .map_err(|e| format!("text_metrics tool failed: {}", e));
    match result {
        Ok(mut r) => {
            r.tool_id = call.tool_id.clone();
            Ok(r)
        }
        Err(msg) => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            msg,
        )),
    }
}
```

**(d)** Добавьте встроенную ветку в `build_tool_server_map_impl` в `src/mcp/tool_map.rs`:

```rust
"text_metrics" => crate::mcp::get_filtered_server_functions(
    "text_metrics",
    server.tools(),
    crate::mcp::text_metrics::get_all_functions,
),
```

Обе карты используют первый настроенный сервер для повторяющегося имени инструмента. Выбирайте уникальное имя инструмента,
чтобы избежать коллизий (`build_tool_server_map` и `build_tool_server_map_impl`).

### 4. Реализуйте выполнение инструмента

Функции выполнения принимают `&McpToolCall` (в нём `tool_name`, `parameters` и `tool_id`) и, как правило, `&Config`. Они
возвращают `anyhow::Result<McpToolResult>`. Читайте параметры из `call.parameters`:

```rust
use crate::mcp::{McpToolCall, McpToolResult};
use anyhow::Result;

pub async fn execute_tool(call: &McpToolCall) -> Result<McpToolResult> {
    match call.tool_name.as_str() {
        "text_length" => {
            let text = match call.parameters.get("text").and_then(|v| v.as_str()) {
                Some(v) if !v.is_empty() => v,
                // Soft (user-facing) failure: return Ok(error result), do NOT bail with Err.
                _ => return Ok(McpToolResult::error(
                    call.tool_name.clone(),
                    call.tool_id.clone(),
                    "text must be a non-empty string".to_string(),
                )),
            };

            Ok(McpToolResult::success(
                call.tool_name.clone(),
                call.tool_id.clone(),
                text.chars().count().to_string(),
            ))
        }
        other => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            format!("Unknown tool: {}", other),
        )),
    }
}
```

Существующие образцы с точными сигнатурами:

- `pub async fn execute_recall(call: &McpToolCall) -> Result<McpToolResult>` (`src/mcp/core/recall.rs`)
- `pub async fn execute_tap_command(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  (`src/mcp/orchestration/tap.rs`)
- `pub async fn execute_runtime_tool(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  (`src/mcp/runtime/mod.rs`)

**Контракт обработки ошибок:**

- **Мягкие / видимые пользователю сбои** (отсутствует параметр, неверный ввод, отказ на уровне инструмента): возвращайте
  `Ok(McpToolResult::error(name, tool_id, msg))`. Модель видит текст ошибки и может повторить попытку.
- **Неожиданные сбои обработчика** тоже нужно преобразовывать в `Ok(McpToolResult::error(...))` на границе обработчика.
  `route_builtin_tool` на всякий случай оборачивает возвращённый `Err`, но реализация инструмента не должна полагаться на
  этот запасной вариант при обычных сбоях.

### 5. Добавьте регистрацию в конфигурации

При поставке зарегистрируйте сервер в `config-templates/default.toml`. Для запуска в разработке после компиляции нового
обработчика добавьте следующее в соседний файл `mcp-text-metrics.toml` в каталоге конфигурации. `auto_bind` включает его
для указанного точного тега роли:

```toml
[[mcp.servers]]
name = "text_metrics"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`tools = []` означает, что открыты **все** инструменты этого сервера. Непустой массив фильтрует по точному имени или по
шаблону с префиксом и завершающим `*` (`is_tool_allowed_by_patterns`), например `tools = ["text_*"]`. Включение
capability во время работы (инструмент `capability` с `action = "enable"`) может открыть инструменты, которые этот
фильтр скрывает.

Либо привяжите сервер через `server_refs` и `allowed_tools` роли. Добавьте эту новую роль в соседний файл `roles.toml` в
каталоге конфигурации:

```toml
[[roles]]
name = "text_counter"
system = "Use text_length to count the supplied text."
welcome = "Send text to count."

[roles.mcp]
server_refs = ["text_metrics"]
allowed_tools = ["text_metrics:*"]
```

```bash
octomind run text_counter
```

Одного объявления сервера недостаточно, чтобы включить его для каждой роли. Не добавляйте частичную дублирующую запись
`[[roles]]`: запись с тем же именем заменяет роль целиком.

```bash
octomind config --validate
octomind run developer
```

В этой сессии:

```text
/mcp
Use text_length to count the characters in "hello".
```

Обработчик получает такую внутреннюю структуру `McpToolCall` и возвращает текст `5`:

```json
{"tool_name":"text_length","parameters":{"text":"hello"},"tool_id":"demo-1"}
```

### 6. Подсказки при неправильном использовании (необязательно)

Статической таблицы подсказок объявлять не нужно. Чтобы подтолкнуть модель при неверном использовании инструмента,
отправьте подсказку императивно изнутри вашей функции выполнения:

```rust
if crate::mcp::tool_map::get_server_for_tool("text_length").is_some() {
    crate::mcp::hint_accumulator::push_hint(
        "Use text_length when you need a Unicode scalar count of supplied text.",
    );
}
```

Подсказки привязаны к сессии, дедуплицируются и выгружаются слоем сессии один раз за раунд инструментов (`drain_hints()`),
а затем внедряются одним сообщением с ролью пользователя — так они направляют модель, не засоряя строки результатов
отдельных инструментов (`src/mcp/hint_accumulator.rs`).

## Соответствие протоколу

Все инструменты должны следовать протоколу MCP:

- Возвращайте `McpToolResult::error(...)` вместо паники.
- Проверяйте все параметры и давайте понятные сообщения об ошибках.
- Корректно обрабатывайте отсутствующие, пустые параметры и параметры неверного типа.
- Долгие инструменты могут принимать токен отмены. В остальных случаях отмену централизованно обеспечивает
  `try_execute_tool_call`, который через `tokio::select!` сравнивает ваш future с
  сигналом отмены. `execute_recall` и `execute_tap_command` токен не принимают.
- `McpToolResult` — внутренняя обёртка с `tool_name`, `tool_id` и вложенным `CallToolResult` из rmcp.
  Возвращайте вспомогательные функции success/error; вложенный результат протокола несёт блоки содержимого и необязательный `isError`.
  Встроенная диспетчеризация выполняется в том же процессе, поэтому эта обёртка сама по себе не является внешним ответом JSON-RPC.

### Возврат метаданных вместе с текстом

Чтобы прикрепить к успешному результату структурированные метаданные, используйте `McpToolResult::success_with_metadata(name, tool_id, text,
json_value)`. Метаданные сохраняются как `structured_content` результата; `extract_content()` добавляет их к тексту
блоком `[Metadata: ...]` (`src/mcp/mod.rs`). Например, этим можно заменить успешный возврат внутри `text_length`:

```rust
Ok(McpToolResult::success_with_metadata(
    call.tool_name.clone(),
    call.tool_id.clone(),
    text.chars().count().to_string(),
    serde_json::json!({"unit": "unicode_scalar", "count": text.chars().count()}),
))
```

## Тестирование

Постройте настоящий `McpToolCall` и передайте его своей функции выполнения. Тела тестов держите в соседнем файле по
соглашению репозитория. Рабочий модуль лишь объявляет его:

```rust
#[cfg(test)]
#[path = "text_metrics_tests.rs"]
mod tests;
```

В `text_metrics_tests.rs` добавьте в начало тот же заголовок лицензии и проверьте и успешную работу, и неверные параметры.
`is_error()` — это метод:

```rust
use super::*;
use crate::mcp::McpToolCall;

#[tokio::test]
async fn counts_unicode_scalars() {
    let call = McpToolCall {
        tool_name: "text_length".to_string(),
        parameters: serde_json::json!({"text": "aé"}),
        tool_id: "test-id".to_string(),
    };
    let result = execute_tool(&call).await.unwrap();
    assert!(!result.is_error());
    assert!(matches!(
        &result.result.content[0],
        rmcp::model::ContentBlock::Text(text) if text.text == "2"
    ));
    assert_eq!(result.tool_id, "test-id");
}

#[tokio::test]
async fn invalid_text_is_a_tool_error() {
    for parameters in [
        serde_json::json!({}),
        serde_json::json!({"text": ""}),
        serde_json::json!({"text": 42}),
    ] {
        let call = McpToolCall {
            tool_name: "text_length".to_string(),
            parameters,
            tool_id: "test-id".to_string(),
        };
        let result = execute_tool(&call).await.unwrap();
        assert!(result.is_error());
        assert_eq!(result.extract_content(), "text must be a non-empty string");
    }
}
```

После добавления модуля из примера и подключения выполните:

```bash
cargo test mcp::text_metrics::tests
cargo check --all-targets --all-features
```

Также проверьте, что инструмент перечисляется и маршрутизируется через настроенную роль, на примере сессии выше; одних
модульных тестов обработчика недостаточно, они не затрагивают все три ветки регистрации.

## Частые вопросы

| Симптом | Что проверить |
|---------|---------------|
| Инструмент никогда не появляется | Обе ветки перечисления, `server_refs`/`auto_bind` роли и фильтры инструментов |
| Перечисленный инструмент не выполняется | `route_builtin_tool` и `build_tool_server_map_impl` |
| Вызов обрабатывает не тот сервер | Повторяющиеся имена инструментов; побеждает первый настроенный сервер |
| `recall` отсутствует | И внимание, и управление отключены, либо роль исключает `core` |
| Внешний сервер не запускается | Команду/URL, отсутствующие подстановки переменных окружения и перехваченный stderr |

Прежде чем менять маршрутизацию, воспользуйтесь диагностикой сессии:

```text
/mcp
/loglevel debug
```

## Образцы для справки

### Функции, зависящие от конфигурации

Пример списка инструментов, зависящего от конфигурации, см. в `core::get_all_functions(config)`.

### Кэширование функций

Списки функций встроенных серверов без состояния мемоизируются через `get_filtered_server_functions(...)`, который кэширует
по ключу `server_type` + набор разрешённых инструментов в `INTERNAL_FUNCTION_CACHE` (`src/mcp/mod.rs`). Текущие списки
`runtime` и `orchestration` используют этот кэш. Серверы, зависящие от конфигурации (например, `core`), его обходят и каждый
раз вызывают `get_all_functions(config)`. `clear_function_cache()` очищает кэш для тестов или при смене конфигурации.

### Таймауты и отмена

`timeout_seconds` — поле сервера, а не `config.timeout`. Вызовы внешних MCP используют дедлайн простоя, который
обновляется уведомлениями о прогрессе в `src/mcp/client.rs`. Встроенная маршрутизация обеспечивает отмену, но не оборачивает
каждый обработчик в таймаут сервера автоматически. У внешних вызовов есть и абсолютный предел — двадцать таймаутов
простоя. Оба действуют, пока пользователь отвечает на запрос уточнения (elicitation) по этому вызову (см. ниже). Встроенный
инструмент с долгой операцией должен сам реализовать свой дедлайн и возвращать мягкую ошибку по истечении; длительность
берите из разрешённой конфигурации сервера.

Эта обёртка — полный пример вокруг обработчика выше; вызывайте её из ветки выполнения, если нужна такая политика:

```rust
pub async fn execute_with_timeout(
    call: &crate::mcp::McpToolCall,
    config: &crate::config::Config,
) -> anyhow::Result<crate::mcp::McpToolResult> {
    use crate::mcp::McpToolResult;
    let Some(server) = config.get_server_config("text_metrics") else {
        return Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics is not configured".into(),
        ));
    };
    match tokio::time::timeout(
        std::time::Duration::from_secs(server.timeout_seconds()),
        execute_tool(call),
    ).await {
        Ok(result) => result,
        Err(_) => Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics timed out".into(),
        )),
    }
}
```

### Проверки владения сессией для динамических инструментов

Если вы добавляете динамические или регистрируемые во время работы инструменты (например, инструменты динамических
серверов), учтите, что `execute_tool_without_cancellation` (`src/mcp/mod.rs`) проверяет владение сессией: глобальная карта
инструментов может содержать инструменты, зарегистрированные другими сессиями, поэтому в контексте сессии проверяется, что
динамический инструмент либо определён в конфигурации, либо принадлежит текущей сессии; иначе возвращается ошибка «belongs
to another session». Статические встроенные инструменты (`recall`, `tap`, `schedule` и т. д.) и локальные инструменты проекта
на синтетическом сервере `local` эту проверку обходят.

### Перехват stderr сервера

Для stdio-серверов строки stderr фоновыми задачами чтения сливаются в приватную карту `SERVER_STDERR` (`Arc<RwLock<HashMap<String,
StderrBuffer>>>` в `src/mcp/process.rs`) и выводятся в диагностике инициализации. Публичного
метода доступа `get_server_stderr` нет.

### Ход инициализации

Чтобы показывать ход инициализации в UI, передайте колбэк в `initialize_servers_for_role_with_callback(config,
Some(&callback))` (`src/mcp/mod.rs`). Он получает `McpInitProgress::Starting { servers }` перед инициализацией и
`McpInitProgress::Completed { server, success, function_count }`, когда завершает работу очередной внешний сервер. Встроенным
серверам запуск процесса не нужен. Например, внутри асинхронной функции, возвращающей `anyhow::Result<()>`:

```rust
let callback = |progress: crate::mcp::McpInitProgress| {
    crate::log_debug!("MCP initialization: {:?}", progress);
};
crate::mcp::initialize_servers_for_role_with_callback(config, Some(&callback)).await?;
```

### Контекст сессии для внешних серверов

Внешние серверы получают вызывающую сессию в `capabilities.experimental.session` (`build_client_info` в
`src/mcp/client.rs`). Современные соединения (2026-07-28) несут её в `_meta` каждого запроса; устаревшие соединения несут
её один раз в `initialize`. Одно соединение с сервером общее для всех сессий процесса, поэтому каждый вызов инструмента и
каждый `tools/list` переопределяют значение, заданное при подключении, контекстом вызывающей сессии.

Списки инструментов кэшируются по серверу (`FUNCTION_CACHE` в `src/mcp/server.rs`) до перезапуска сервера или до
`tools/list_changed`. Список, который сервер пометил `cacheScope: private`, запрашивается один раз на сессию и сбрасывается в
`cleanup_session`; любой другой список запрашивается один раз и общий для всех сессий.

| Поле | Значение |
|------|----------|
| `role` | Имя роли (`developer` для агента `developer`) |
| `project` | `octolib::utils::path_to_id(workdir)`: 16 шестнадцатеричных символов, хеш нормализованного git remote или, при его отсутствии, канонического пути. Стабильный ключ, не для отображения |
| `session_id` | ID сессии Octomind; пустой вне сессии |
| `workdir` | Якорный каталог сессии (абсолютный), а не текущее переопределение `workdir` |
| `git` | Является ли сам `workdir` корнем git-репозитория (а не родительского репозитория) |
| `shell` | Может ли сессия сейчас вызывать инструмент `shell` этого сервера (булево). `false`, когда фильтр инструментов роли для этого сервера исключает `shell`. Предлагайте возможности, запускающие команды (параметр `check` у инструментов редактирования в octofs), только когда значение `true`. Устаревшее соединение присылает значение, которое было при подключении |
| `context_epoch` | Поколение контекста модели сессии (беззнаковое целое, только современные соединения). Меняется всякий раз, когда модель теряет выданные ей результаты инструментов: компактификация, трим на месте, переписывание истории `/run`, результаты, отброшенные отменой, (пере)инициализация сессии. Значения не повторяются |
| `script` | `true` при вызове инструмента из скрипта режима кода (только современные соединения). Модель видит только то, что скрипт печатает, поэтому не считайте этот результат увиденным моделью |

Правила для авторов серверов:

- Разрешайте контекст для каждого запроса и привязывайте состояние сессии по `session_id`. Никогда не применяйте его один
  раз на соединение: следующий запрос может принадлежать другой сессии.
- Используйте `project`, когда достаточно непрозрачного стабильного ключа. Для читаемого ключа (`github.com/org/repo` или
  `local/<parent>/<dir>` без remote) получите `octolib::utils::path_to_scope(workdir)`; обе функции читают один и тот же
  git remote, поэтому два ключа всегда называют один и тот же проект.
- Отсутствие `experimental.session` трактуйте как клиента без сессий (Claude Code, другие хосты) и возвращайтесь к
  собственному корню сервера.
- Если список инструментов зависит от сессии (параметры или допустимые значения различаются по сессиям), пометьте
  результат `tools/list` как `cacheScope: private`. Публичный список показывается каждой сессии.
- Если результат отдаётся относительно того, что сервер вернул раньше (дельта-просмотры octofs: «unchanged since your
  last view»), храните это состояние по `session_id` и сбрасывайте при смене `context_epoch` — у модели его уже может не
  быть. Без `context_epoch` (устаревшие соединения, другие хосты) никогда не отвечайте относительно более раннего результата.

Octobrain (область памяти из `path_to_scope(workdir)`, приватный список инструментов с именами репозиториев сессии), octofs
(рабочий каталог и кэш просмотров на сессию) и octocode (каталог каждой сессии отдаётся как в `mcp --auto`) следуют этим
правилам.

### Elicitation

На `elicitation/create` внешнего сервера отвечает тот, кто отвечает за сессию, сделавшую вызов инструмента
(`src/mcp/elicitation.rs`). Каждая точка входа регистрирует этот ответчик через `set_answerer`, потому что он различается
по точке входа и по клиенту: интерактивный CLI регистрирует `Answerer::Terminal` (вопросы задаются в поле
ввода кодом `src/session/chat/elicitation.rs`); WebSocket-сервер даёт ему следовать за владением выводом (`SessionStream::set_owner` в
`src/websocket/stream.rs`): `Answerer::Client`, пока в bind владеющего соединения указан `elicitation_v1`, иначе ответчика нет, а
если живого владельца нет, открытые вопросы сессии завершаются; агент ACP регистрирует `Client`, когда в `initialize` клиента
объявлено `clientCapabilities.elicitation`. Вопрос `Client` уходит как `ServerMessage::Elicitation`
по каналу уведомлений сессии (ACP переводит его в собственный `elicitation/create`), ждёт в таблице ожидающих и
получает ответ через `resolve`. `cleanup_session` закрывает открытые вопросы сессии как `cancel`; сессии без
ответчика отклоняют вопросы.

Маршрутизация вопроса к его сессии (`calls_awaiting_elicitation` в `src/mcp/client.rs`) использует `IN_FLIGHT_CALLS` —
реестр выполняющихся раундов `tools/call`, ключ которого — сервер и id запроса:

- **Серверы 2026-07-28** возвращают вопрос как раунд `input_required` самого вызова, поэтому ответ даётся в задаче и
  сессии самого вызова (`fulfill_input_requests`), между раундами, без работающего таймера раунда.
- **Более старые серверы по Streamable HTTP** присылают его в потоке ответа своего вызова; rmcp помечает его id запроса
  этого вызова (`InboundStreamOrigin::OutboundRequest`).
- **Более старые серверы по stdio** не несут привязки (SEP-2260 не определяет поля в протоколе): вопрос маршрутизируется
  только когда все выполняющиеся вызовы на этом сервере принадлежат одной сессии, иначе отклоняется.

Вызов, сделанный внутри `with_non_interactive` (отсоединённая задача MCP), никогда никого не спрашивает. Пока
вопрос открыт, счётчик `awaiting_user` его вызова удерживает и дедлайн простоя, и абсолютный предел; когда раунд
заканчивается, его токен `ended` отзывает вопрос, даже если сервер его так и не отменил. Возможности подчиняются тому же
правилу: возможности каждого запроса предлагают `elicitation`, только когда у вызывающей сессии есть ответчик; устаревшее
рукопожатие, говорящее за всё общее соединение, предлагает его, когда процесс вызывает `accept_elicitations` (интерактивный CLI,
`octomind server`, `octomind acp`). Устаревшим серверам предлагается протокол 2025-11-25.

## См. также

- [Архитектура](02-architecture.ru.md)
- [Сборка из исходников](01-building-from-source.ru.md)
- [MCP-инструменты](../usage/07-mcp-tools.ru.md)
- [Локальные инструменты](../usage/17-local-tools.ru.md)
- [Справочник по конфигурации](../reference/03-config-reference.ru.md)
