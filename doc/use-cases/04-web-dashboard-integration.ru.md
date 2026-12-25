# Интеграция с веб-дашбордом: встраивание ИИ-агента через WebSocket

Это руководство показывает, как подключить браузерный дашборд к WebSocket-серверу Octomind и встроить ИИ-агента во
фронтенд. Оно охватывает настройку сессии, завершение запроса, ссылки на медиафайлы и границы развёртывания для
фронтенд-разработчиков.

## Запустите сервер

Запускайте его из репозитория, с которым должен работать ассистент, при настроенных учётных данных провайдера.

```bash
octomind server --host 127.0.0.1 --port 8080
```

По умолчанию `--host` равен `127.0.0.1`, а `--port` (коротко `-p`) — `8080`, поэтому голая команда
`octomind server` привязывается к `ws://127.0.0.1:8080`. Необязательный позиционный аргумент `TAG` выбирает
tap-агента, например `assistant` или `developer`; без него используется корневой `default`. Простое имя разрешается
только если явно определено в локальных `[[roles]]`; неизвестные локальные роли и отсутствующие tap-агенты приводят к
сбою разрешения или инициализации сессии.

```bash
octomind server -p 8080
```

Поскольку дашборд подключается из браузера, нужно внести origin страницы в список разрешённых: сервер отклоняет любое
рукопожатие с заголовком `Origin`, которого нет в списке:

```bash
octomind server -p 8080 --allow-origin http://localhost:3000
```

Передавайте `--allow-origin` по одному разу на каждый origin. О том, почему это обязательно, см.
[Origin браузера](../integration/01-websocket-server.ru.md#источники-в-браузере).

Для прокси в продакшене на том же хосте, обслуживающего `https://ai.yourcompany.com`, оставьте бэкенд на loopback:

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin https://ai.yourcompany.com
```

> Сервер строго применяет список разрешённых origin браузера, но не обеспечивает аутентификацию пользователей,
> авторизацию и TLS. Любой допущенный клиент, который достаёт до сокета, может управлять сессиями с общими учётными
> данными процесса. Развёртывания вне локальной машины размещайте за обратным прокси, который обеспечивает TLS и
> аутентификацию.

## Настройте прокси для продакшена

В этом примере nginx предполагается, что сертификат, файл с паролями и сборка фронтенда уже лежат по указанным путям.
Замените домен и пути значениями своего развёртывания. Отдавайте страницу с того же origin, который разрешён выше;
браузер подключается к `wss://ai.yourcompany.com/ws`.

```nginx
# /etc/nginx/sites-available/octomind
server {
    listen 443 ssl;
    server_name ai.yourcompany.com;

    ssl_certificate /etc/letsencrypt/live/ai.yourcompany.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/ai.yourcompany.com/privkey.pem;

    auth_basic "Octomind";
    auth_basic_user_file /etc/nginx/octomind.htpasswd;

    # WebSocket proxy
    location /ws {
        proxy_pass http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host $host;
        proxy_read_timeout 3600s;
        proxy_send_timeout 3600s;
    }

    # Static frontend
    location / {
        root /var/www/dashboard;
        try_files $uri /index.html;
    }
}
```

## Подключение из JavaScript

Запускайте это на странице, которую отдаёт разрешённый origin. Каждый вызов создаёт новую сессию, если не передать
сохранённое имя. Код обрабатывает один запрос переднего плана на соединение; для сессий, которые планируют или
делегируют фоновую работу, держите долгоживущего потребителя событий. Закрытие сокета не является запросом отмены по
протоколу.

```javascript
function askOctomind(url, question, requestedSession) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    let activeSession = '';
    let promptSent = false;
    let settled = false;
    const parts = [];
    const timer = setTimeout(() => finish(new Error('Timed out waiting for the server')), 600000);

    function finish(error) {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      ws.close();
      if (error) reject(error);
      else resolve({ sessionId: activeSession, answer: parts.join('\n') });
    }

    ws.onopen = () => ws.send(JSON.stringify({
      type: 'session', request_id: 'session-1', session_id: requestedSession,
    }));

    ws.onmessage = (event) => {
      try {
        const msg = JSON.parse(event.data);
        if (msg.type === 'error') {
          finish(new Error(msg.message));
          return;
        }
        // The welcome has no session_id; ack is receipt, not completed setup.
        if (msg.type === 'status' && msg.session_id && !msg.data && !promptSent) {
          activeSession = msg.session_id;
          promptSent = true;
          ws.send(JSON.stringify({
            type: 'message', request_id: 'question-1',
            session_id: activeSession, content: question,
          }));
        } else if (msg.session_id === activeSession) {
          if (msg.type === 'assistant') parts.push(msg.content);
          if (msg.type === 'tool_use') console.log('tool:', msg.tool, msg.params);
          if (msg.type === 'injected') console.log('inbox:', msg.source_label, msg.content);
          if (msg.type === 'cost' && promptSent) finish();
        }
      } catch (error) {
        finish(error);
      }
    };
    ws.onerror = () => finish(new Error('WebSocket connection failed'));
    ws.onclose = () => finish(new Error('Connection closed before completion'));
  });
}

askOctomind('ws://127.0.0.1:8080', 'Explain how authentication works')
  .then(console.log)
  .catch(console.error);
```

## Выполнение команд сессии

В установленном соединении отправляйте имя команды без `/`. Для сессии, созданной как `dev-session`:

```json
{"type":"command","request_id":"info-1","session_id":"dev-session","command":"info","args":[]}
```

Чтобы завершить команду вроде `info`, дождитесь `status` с `data`; команды, как правило, не выдают `cost`.
Ход сообщения заканчивается событием `cost`, после `error`, если он не удался; на сообщение, отклонённое ещё до хода,
приходит только `error`. `request_id` есть в подтверждениях, некоторых ошибках и в фрейме `cost`, завершающем ваш ход, но
не в событиях `assistant` и статусах команд. Отслеживайте одну незавершённую операцию на соединение и не считайте, что у
каждой ошибки есть идентификатор корреляции.

## Отправка ссылок на медиафайлы

Подтверждение `session` объявляет `message_attachments_v1`. Загружайте медиафайлы через собственный бэкенд, а затем
отправляйте одно атомарное `message` с текстом и ссылками на вложения; в этом сервере нет эндпоинта загрузки. Корень
медиафайлов — `OCTOMIND_MEDIA_ROOT` (по умолчанию `/home/octo/.octomind/media`), он не зависит от
`OCTOMIND_DATA_DIR`.

Чтобы проверить работу с локальным изображением, возьмите существующий `screenshot.png` (не более 5 MiB). Остановите прежний сервер и
перезапустите его с тем же корнем медиафайлов:

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/ABCDEFGHIJKLMNOPQRSTUVWX.png"
wc -c < screenshot.png
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" \
  octomind server --allow-origin http://localhost:3000
```

После установки `dev-session` отправьте этот кадр, заменив `size` числом байт файла:

```json
{
  "type": "message",
  "request_id": "image-1",
  "session_id": "dev-session",
  "content": "Explain this screenshot.",
  "attachments": [{
    "id": "ABCDEFGHIJKLMNOPQRSTUVWX",
    "kind": "image",
    "media_type": "image/png",
    "name": "screenshot.png",
    "size": 1024
  }]
}
```

ID должен состоять ровно из 24 ASCII-букв/цифр и совпадать ровно с одним обычным файлом (не символической ссылкой) с
именем `ID.extension`. Модель должна поддерживать зрение для изображений или видео для видеофайлов. Ссылки на аудио
проверяются на читаемость, но модели не передаются. Подробности о полезной нагрузке см. в
[контракте вложений](../integration/01-websocket-server.ru.md#от-клиента-к-серверу).

## Работа с несколькими сессиями

Для параллельной работы на переднем плане используйте отдельные соединения, потому что одно соединение обрабатывает один
запрос за раз. Приведённая выше функция открывает по одному соединению на вызов и не передаёт имя сессии, поэтому сессии
получаются разными:

```javascript
Promise.all([
  askOctomind('ws://127.0.0.1:8080', 'Review the auth module'),
  askOctomind('ws://127.0.0.1:8080', 'Suggest tests for the API'),
]).then(console.log).catch(console.error);
```

Между соединениями сообщение или команда, обнаружившие, что их сессия заблокирована, получают ошибку busy. Перед
следующей операцией с той же сессией дождитесь завершения. Отключение не удаляет историю сессии; чтобы возобновить её,
передайте возвращённый `sessionId` третьим аргументом функции. Идентификаторы сессий не являются границами
авторизации пользователей: все клиенты разделяют учётные данные, доступ к файловой системе и настроенные инструменты
процесса сервера.

## Частые вопросы

- **Почему рукопожатие в браузере возвращает 403?** Разрешите точный origin страницы, включая схему и порт. Нативные
  клиенты без заголовка `Origin` обходят эту проверку; список разрешённых их не аутентифицирует.
- **Почему ack пришёл раньше сбоя?** Ack означает, что разобранный и проверенный ввод получен, а не что его сессия
  существует, блокировка получена или выполнение прошло успешно. На некорректный JSON и ошибки семантической проверки
  ack не отправляется.
- **Почему ответ неполный?** Обрабатывайте `error`, ранее закрытие сокета и тайм-аут клиента. Событие `assistant`
  содержит блок ответа, а не обязательно один токен. Для сессий с фоновой работой продолжайте читать события.
- **Почему большая нагрузка привела к разрыву?** Ограничения на кадр/сообщение и проверка содержимого используют 10 MiB.
  К лимиту транспорта относится сериализованный конверт; кадры чрезмерного размера могут закрыть соединение без ошибки
  уровня приложения.

## Сообщения протокола

| Направление | Тип | Назначение |
|-----------|------|---------|
| Клиент -> сервер | `session` | Создать или возобновить сессию (без вызова ИИ). Без `session_id` сервер создаёт сессию с автоматическим именем; с `session_id` возобновляет эту сессию, если она есть на диске, иначе создаёт сессию с этим именем. Необязательный `resume` (`stream`, `after`) воспроизводит вывод, пропущенный оборвавшимся соединением, и берёт вывод сессии на себя. |
| Клиент -> сервер | `message` | Отправить ввод пользователя (поле `content`, максимум 10 MiB; необязательные `attachments`) |
| Клиент -> сервер | `command` | Выполнить команду сессии (поле `command`, голое имя без начального `/`; необязательный массив `args`) |
| Сервер -> клиент | `ack` | Подтверждение получения, когда разобранный и проверенный ввод клиента прочитан (`message_type`, необязательные `request_id` и `session_id`, `status = "received"`; ack сессии также объявляют `capabilities` и, после привязки, `stream` с его `stream_seq`, а также `resumed`, если запрошено возобновление). Некорректный ввод вместо этого возвращает `error`. |
| Сервер -> клиент | `assistant` | Текст ответа ИИ (`content`) |
| Сервер -> клиент | `thinking` | Расширенное рассуждение (`content`, если модель его поддерживает) |
| Сервер -> клиент | `tool_use` | Вызываемый инструмент (`tool`, `tool_id`, `server`, `params`) |
| Сервер -> клиент | `tool_result` | Результат выполнения инструмента (`tool`, `tool_id`, `server`, `content`, `success`) |
| Сервер -> клиент | `cost` | Накопленное использование/стоимость сессии; завершает ход сообщения (в том числе неудачный или отменённый) и каждый ход, который сессия начинает сама |
| Сервер -> клиент | `status` | Свободный текст статуса в `message` (например, приветствие при подключении, `Session created: <id>` / `Session resumed: <id>`, уведомления о выполнении команд, `Session ended`, `Conversation compressed`). Статусы завершения команд несут `data`; ходы сообщений заканчиваются `cost`. Может нести необязательный `session_id`. |
| Сервер -> клиент | `error` | Текст ошибки в `message`, в некоторых сценариях сбоя с `request_id`; наличие не гарантируется |
| Сервер -> клиент | `mcp_notification` | Уведомление, пересланное от MCP-сервера (`server`, `method`, `params`, необязательный `tool_id`) |
| Сервер -> клиент | `skill` | Событие жизненного цикла скилла (`action` = activate/use/forget, `name`, необязательный `trigger`) |
| Сервер -> клиент | `evolution` | Событие жизненного цикла обоснованного поведения (`action`, `id`, `name`, `kind`, `state`, `scope`); определено, но сейчас не отправляется |
| Сервер -> клиент | `injected` | Ввод из inbox, добавляемый в диалог (`source_kind` = schedule/monitor/background_job/tap_run/skill/skill_validator/inject/webhook/guardrail_hook/guardrail_validator, `source_label`, `content`); выдаётся непосредственно перед ответом ИИ, чтобы интерфейс мог показать, что его вызвало |

Каждый кадр, который производит сессия, также несёт `stream_seq` (1, 2, 3 … в пределах потока), поэтому дашборд при
переподключении может привязаться через `resume` и отрисовать только пропущенное.

Полный список полей см. в [справочнике по WebSocket](../integration/01-websocket-server.ru.md).

## См. также

- [Справочник по WebSocket-серверу](../integration/01-websocket-server.ru.md)
- [Команды сессии](../reference/02-session-commands.ru.md)
- [Вебхуки для событий](02-event-driven-agent.ru.md)
