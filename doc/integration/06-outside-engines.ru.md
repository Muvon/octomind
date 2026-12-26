# Сторонние движки: один клиент для Claude Code, Codex и других

Напишите один клиент, и приложение или бот сможет работать с шестью программами для разработки, от Claude Code и Codex до
Octomind, в одном JSON-формате. `octomind server` ведёт сессию на Octomind или на Claude Code, Codex, Antigravity, OpenCode или
Pi, и вашему клиенту не нужно знать о различиях между ними.

**Движок** — это программа, которая в сессии думает и делает работу. **Сторонний движок** — один из тех пяти, что не являются
Octomind. Эта страница для тех, кто пишет клиент. Сами сообщения описаны в разделе
[WebSocket-сервер](01-websocket-server.ru.md#сторонние-движки); чтобы добавить ещё одну программу, прочитайте
[Добавление движка](../dev/06-adding-an-engine.ru.md).

## Что получает ваш клиент

```mermaid
flowchart LR
    client["Your app or bot"] <-->|"JSON messages<br/>over WebSocket"| server["octomind server"]
    server --> own["Octomind's own engine"]
    server <--> claude["Claude Code"]
    server <--> codex["Codex"]
    server <--> antigravity["Antigravity"]
    server <--> opencode["OpenCode"]
    server <--> pi["Pi"]
```

С любым движком ваш клиент может:

- отправить сообщение и читать ответ по мере написания (`assistant`), то, что программа думает (`thinking`), и каждую
  команду, изменение файла или вызов инструмента с результатом (`tool_use`, `tool_result`);
- остановить ход (`cancel`). **Ход** — это всё между сообщением и фреймом `cost`, который его завершает;
- показать человеку вопрос программы и отправить ответ обратно (`elicitation`, `elicitation_response`);
- отправлять с сообщением картинки (`attachments`);
- продолжить разговор позже, в том числе после перезапуска сервера, с тем же `session_id`;
- узнать или сменить модель и уровень рассуждений (`command` с `model` или `effort`);
- дать программе свои инструменты (см. [Свои инструменты и инструкции](#свои-инструменты-и-инструкции)).

Это собственная программа производителя, без изменений. Она использует свои модели, свои инструменты и свои файлы. Octomind запускает её,
передаёт сообщения и переводит то, что она говорит.

## Установка

Установите нужные программы на машине, где работает `octomind server`, для того же пользователя. Сервер находит их в своём
`PATH` и проверяет заново при каждом подключении, поэтому после установки новой программы перезапуск не нужен.

| Движок | Установка | Версия, на которой записаны наши тесты |
|--------|-----------|----------------------------------------|
| `claude` | `npm install -g @anthropic-ai/claude-code` | 2.1.358 |
| `codex` | `npm install -g @agentclientprotocol/codex-acp` | 2.18.0 |
| `antigravity` | [Antigravity CLI](https://antigravity.google/docs/cli/acp), как `agy` | 1.6.4 |
| `opencode` | `npm install -g opencode-ai` | 1.19.6 |
| `pi` | `npm install -g @earendil-works/pi-coding-agent pi-acp` | 1.11.0, с `pi-acp` 0.0.36 |

`codex-acp` и `pi-acp` — это адаптеры: небольшие программы, которые дают Codex и Pi протокол, понятный другой программе.
`codex-acp` несёт с собой собственную копию Codex. Установите также `@openai/codex`, если для входа в аккаунт нужна команда `codex`.
Pi не работает как движок на Windows.

## Вход в аккаунт и оплата

Тот, кто пользуется программой, платит её производителю — по тарифу или по API-ключу. Octomind ничего не добавляет к этому счёту и
не видит его: `session_cost` всегда `0`.

Войдите один раз в терминале на этой машине от имени пользователя, под которым работает сервер. После этого каждая сессия сервера использует этот
вход. Или задайте ключ в окружении `octomind server` и перезапустите его.

| Движок | Вход в терминале | Ключ в окружении |
|--------|------------------|------------------|
| `claude` | `claude auth login` | `ANTHROPIC_API_KEY` |
| `codex` | `codex login` | `CODEX_API_KEY` или `OPENAI_API_KEY` |
| `antigravity` | `agy login --no-browser` | `GEMINI_API_KEY` |
| `opencode` | `opencode auth login` | переменная используемого вами провайдера моделей |
| `pi` | `pi auth login <provider>` | переменная используемого вами провайдера моделей |

Ключ для Codex передаётся при каждом запуске, и Codex сохраняет его в своём файле входа. Когда переменной больше нет, Octomind
снова разлогинивает Codex, но не трогает вход, который человек выполнил сам.

У производителей есть правила для продуктов, построенных на их программах. Прочитайте их до выпуска. По состоянию на 25 декабря 2026 года:

- Anthropic требует, чтобы каждый конечный пользователь входил со своим ключом или тарифом и чтобы вы не платили за использование Claude
  и не перепродавали его от их имени ([юридическая страница Claude Code](https://code.claude.com/docs/en/legal-and-compliance)).
- OpenAI сообщает, что вход через Codex app server, который запускает `codex-acp`, «has never been permitted for
  commercial or hosted services» (никогда не разрешался для коммерческих или размещаемых сервисов) ([Codex app server](https://learn.chatgpt.com/docs/app-server)).
- Google разрешает запускать неизменённый Antigravity через поддерживаемые им интерфейсы и запрещает делить доступ одного человека
  между несколькими пользователями ([условия Antigravity](https://antigravity.google/terms)).

## Полный клиент

Этому клиенту нужен Node.js 22 или новее, пакеты не нужны. Он выводит список установленных движков, открывает сессию на том, что вы
назовёте, отправляет сообщение, печатает текст и шаги, задаёт вам вопросы программы и останавливает ход по Ctrl+C.

Сохраните его как `engine-client.mjs`:

```js
// engine-client.mjs: talk to any coding program that octomind server can run.
import { createInterface } from 'node:readline/promises';

const server = process.env.OCTOMIND_URL ?? 'ws://127.0.0.1:8080';
const [engine, content] = process.argv.slice(2);

// An observer connection learns what is installed without creating a session.
const installed = await new Promise((resolve, reject) => {
  const ws = new WebSocket(server);
  ws.onerror = () => reject(new Error(`no octomind server at ${server}`));
  ws.onopen = () => ws.send(JSON.stringify({ type: 'observe' }));
  ws.onmessage = ({ data }) => {
    const { type, capabilities } = JSON.parse(data);
    if (type !== 'observing') return;
    ws.close();
    resolve(capabilities.flatMap((name) => name.match(/^engine_(.+)_v1$/)?.[1] ?? []));
  };
});
if (!content || !installed.includes(engine)) {
  console.log('usage: node engine-client.mjs <engine> "<message>"\ninstalled:', installed.join(', ') || 'none');
  process.exit(1);
}

const session_id = `example-${engine}`; // the same id continues the same conversation
const terminal = createInterface({ input: process.stdin, output: process.stdout });
const ws = new WebSocket(server);
const send = (frame) => ws.send(JSON.stringify({ session_id, ...frame }));
let running = false; // a turn is open
let answered = false; // our message has its answer
let questions = 0; // forms the person has not filled in yet
let exitCode = 0;
const leaveWhenDone = () => { if (answered && !running && !questions) process.exit(exitCode); };
const stop = () => (running ? send({ type: 'cancel' }) : process.exit(exitCode));
terminal.on('SIGINT', stop); // Ctrl+C while the terminal reads a line
process.on('SIGINT', stop);

async function ask({ id, params }) {
  questions += 1;
  console.log(`\n? ${params.message}`);
  const given = {};
  for (const [name, field] of Object.entries(params.requestedSchema?.properties ?? {})) {
    const choices = field.oneOf ?? field.items?.anyOf ?? [];
    choices.forEach((choice, index) => console.log(`  ${index + 1}. ${choice.title}`));
    const line = await terminal.question(`${field.title ?? name}: `);
    const pick = (text) => choices[text - 1]?.const ?? text.trim();
    if (line) given[name] = field.type === 'array' ? line.split(',').map(pick) : pick(line);
  }
  const accepted = Object.keys(given).length > 0;
  send({ type: 'elicitation_response', id, result: accepted ? { action: 'accept', content: given } : { action: 'decline' } });
  questions -= 1;
  // An answer given after the turn starts another one, whose cost frame ends the program.
  if (!accepted) leaveWhenDone();
}

ws.onopen = () => send({ type: 'session', engine, cwd: process.cwd(), capabilities: ['elicitation_v1'] });
ws.onclose = () => process.exit(1);
ws.onmessage = ({ data }) => {
  const frame = JSON.parse(data);
  if (frame.type === 'ack' && frame.stream) { // only a session that is open has a stream
    running = true;
    send({ type: 'message', request_id: 'turn-1', content });
  }
  if (frame.type === 'injected') running = true; // the program goes on by itself
  if (frame.type === 'assistant') process.stdout.write(frame.content);
  if (frame.type === 'tool_use') console.log(`\n> ${frame.tool} ${JSON.stringify(frame.params)}`);
  if (frame.type === 'tool_result') console.log(`  ${frame.success ? 'done' : 'failed'}: ${frame.content}`);
  if (frame.type === 'elicitation') ask(frame);
  if (frame.type === 'error') {
    exitCode = 1;
    console.error(`\n${frame.code ?? 'error'}: ${frame.message}`);
    // A refused request has no place in the stream, and no cost frame follows it.
    if (!frame.stream_seq && frame.code !== 'elicitation_gone') process.exit(exitCode);
  }
  if (frame.type === 'cost') {
    console.log(`\n${frame.cancelled ? 'stopped' : 'turn over'}, tokens so far: ${frame.session_tokens}`);
    running = false;
    answered ||= frame.request_id === 'turn-1';
    if (frame.cancelled) process.exit(exitCode);
    leaveWhenDone();
  }
};
```

Запустите сервер, затем клиент в той папке, где должна работать программа:

```bash
octomind server --port 8080
```

```bash
node engine-client.mjs
node engine-client.mjs claude "Which files are in this folder?"
```

Первая команда печатает установленные движки:

```text
usage: node engine-client.mjs <engine> "<message>"
installed: claude, codex, opencode, pi
```

Ход с одним шагом выглядит так. Текст взят из теста с заглушкой вместо модели:

```text
I will run it.
> Bash {"command":"echo out-line; echo err-line >&2; pwd","description":"Run a test command"}
  done: out-line
err-line
/tmp/work
It ran.
turn over, tokens so far: 13084
```

В этом клиенте легко ошибиться в четырёх вещах:

- **Список движков приходит из `observe`.** Во фрейме `observing` перечислены `engine_<id>_v1` для каждого установленного движка.
  Ответ на фрейм `session` тоже перечисляет их, но этот фрейм создаёт сессию.
- **Ход завершает фрейм `cost`, а не последний текст.** Неудачный ход присылает сначала `error`, а потом `cost`. Без `cost` остаётся только запрос,
  отклонённый до начала своего хода. У его `error` нет `stream_seq`.
- **Вопрос может пережить свой ход.** Codex может продолжить без ответа и завершить ход. Ответ, отправленный позже, начинает
  новый ход: он открывается фреймом `injected` и заканчивается фреймом `cost` без `request_id`.
- **`thinking` заменяет, `assistant` дополняет.** Каждый фрейм `thinking` стороннего движка содержит текущую мысль целиком на данный момент,
  обрезанную до последних 2 КБ. Этот клиент мысли не показывает.

Клиент отклоняет вопросы без формы, например просьбу открыть веб-страницу. Он также завершается, когда соединение
обрывается. Приложению следует подключиться снова и отправить `resume`; см.
[Позиция в потоке и возобновление](01-websocket-server.ru.md#позиция-в-потоке-и-возобновление).

Если у сервера есть токен (`OCTOMIND_SERVER_TOKEN`), передайте его при подключении. Такой второй аргумент работает в Node.js;
в браузерах его нет:

```js
new WebSocket(server, { headers: { Authorization: `Bearer ${token}` } });
```

## Свои инструменты и инструкции

Укажите [роль](../usage/06-roles.ru.md) в поле `role` фрейма `session`. Программа получает из неё две вещи: текст `system`
роли, добавленный к собственным инструкциям программы, и инструменты MCP-серверов роли. **MCP** — это
Model Context Protocol, распространённый способ предлагать модели инструменты.

```toml
[[mcp.servers]]
name = "tickets"
type = "stdio"
command = "node"
args = ["/srv/app/tickets-mcp.mjs"]
timeout_seconds = 900
tools = []

[[roles]]
name = "support"
system = "Look up the ticket before you change code."
welcome = ""

[roles.mcp]
server_refs = ["tickets"]
allowed_tools = ["tickets:*"]
```

Octomind выполняет вызовы сам и не передаёт программе настройки ваших MCP-серверов. В `tool_use` у такого вызова
имя инструмента и имя вашего сервера в `server`. У вызова собственных инструментов программы там стоит id движка.
Встроенные инструменты Octomind сторонним движкам не предлагаются.

## Различия между движками

| | Claude Code | Codex | Antigravity | OpenCode | Pi |
|---|---|---|---|---|---|
| Имена в `tool` | свои, например `Bash` | `shell`, `view`, `edit`, `agent` | `shell`, `view`, `edit`, `agent`, `update_plan` | свои, например `bash` | свои, например `bash` |
| Вопросы человеку | ход ждёт | может пережить ход | ход ждёт | в наших тестах не встречались | в наших тестах не встречались |
| Ходы, которые движок начинает сам | после фоновой работы | после позднего ответа | после завершения сервера, оставленного работать | не сообщает | не сообщает |
| Счётчики токенов в `cost` | есть | есть | есть | есть | в наших тестах всегда 0 |
| Самый долгий вызов вашего инструмента | лимит не задан | 15 минут | 3 минуты | 15 минут | 15 минут |
| Память после одного короткого хода | 140–145 МБ | 250–300 МБ | около 270 МБ | 420–620 МБ | 116–132 МБ |

- Codex и Antigravity описывают шаги по-своему, поэтому Octomind даёт распространённым короткие имена. Шаги, которых нет в списке,
  сохраняют имя, данное программой.
- У Claude Code в `cost` есть `"pending_work": true`, пока субагент ещё работает. Последует ещё один ход.
- Для ваших инструментов действует и `timeout_seconds` MCP-сервера. Поднять 3 минуты Antigravity может только настройка самого
  человека.
- `/model` и `/effort` принимают то, что предлагает программа, а остальное отклоняют с указанием имени. Какие уровни рассуждений существуют, зависит от
  модели.
- Память мы измеряли 25 декабря 2026 года на Linux.

## Ошибки

| Ошибка | Что делать вашему приложению |
|--------|------------------------------|
| `engine_unavailable` | Ничего не создано. Сообщите, какой программы не хватает, или предложите другой движок. |
| `engine_sign_in` | Попросите человека войти в аккаунт на этой машине, затем отправьте сообщение снова. Следующее сообщение запустит программу заново, и она прочтёт новый вход. Изменённый ключ требует перезапуска сервера. |
| `engine_limit` | Покажите сообщение и не повторяйте запрос самостоятельно: собственный аккаунт человека исчерпан. |
| `engine_session_lost` | Начните новую сессию с новым `session_id`. Программа удалила разговор, и каждое следующее сообщение здесь будет падать так же. |
| `engine_failed` | Покажите сообщение: в нём слова самой программы. Сессия остаётся рабочей. |
| `elicitation_gone` | Закройте форму: этого ответа больше никто не ждёт. |
| без `code`, «is busy processing another request» | Подождите и отправьте снова. Так бывает и несколько секунд после остановки, пока завершается программа, которая не отреагировала. |

Ошибки без `code` могут относиться и к самому запросу, например к отсутствующему вложению.

## Ограничения

- **Полный доступ.** Программа выполняет команды и меняет файлы без вопросов, с правами пользователя сервера.
  Она также получает окружение сервера, кроме `OCTOHUB_API_KEY`, `OCTOHUB_API_URL` и `OCTOMIND_SERVER_TOKEN`. Пользоваться ею может любой,
  кто может подключиться. Задайте `OCTOMIND_SERVER_TOKEN` и запускайте отдельный сервер на каждого человека, в контейнере, если на
  машине есть что-то ещё. См.
  [Один субъект на процесс](01-websocket-server.ru.md#один-субъект-на-процесс).
- **Один движок и одна папка на сессию.** Оба фиксируются при создании сессии. Отправляйте один и тот же `engine` в каждом
  фрейме `session`. Чтобы сменить что-то из них, начните новую сессию.
- **Без видео.** Картинки работают с любым движком; сообщение с видео отклоняется.
- **Запущенные программы.** У каждого открытого разговора своя программа. Octomind отводит им половину памяти машины
  и считает по 640 МиБ на каждую, так что на машине с 4 ГиБ работают три. Там, где память прочитать нельзя (macOS и Windows),
  лимит равен четырём. Затем он завершает ту, что простаивает дольше всех; её разговор продолжится со следующим сообщением.
  Работающие программы ради этого не завершаются, даже сверх лимита.
- **Запуск.** Программа, не готовая через 120 секунд, проваливает ход с `engine_failed`.
- **Длинные шаги.** Текст шага длиннее 64 КиБ сохраняет начало и конец с пометкой, сколько было вырезано.
- **Возможности Octomind, которые не действуют.** Сжатие, плагины, скиллы, расписания и лимиты расходов принадлежат
  собственному движку Octomind. Сторонний движок пользуется тем, что есть у него самого.

## См. также

- [WebSocket-сервер](01-websocket-server.ru.md): все сообщения, токен, возобновление и наблюдение.
- [Добавление движка](../dev/06-adding-an-engine.ru.md): как подключить ещё одну программу.
- [Протокол ACP](02-acp-protocol.ru.md): обратное направление, когда редактор или другой агент запускает Octomind.
- [Роли](../usage/06-roles.ru.md) и [MCP-инструменты](../usage/07-mcp-tools.ru.md): инструкции и инструменты для сессии.
