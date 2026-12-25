# Запланированные задачи ИИ-агента и сообщения по таймеру

Используйте встроенный инструмент `schedule` или команду `/schedule` для напоминаний, периодических проверок и
последующей работы в запущенной сессии. Это руководство охватывает интерактивное планирование, работу демона и
возобновление сохранённых расписаний.

## Начало работы

Запустите интерактивную сессию и добавьте напоминание напрямую:

```bash
octomind run --name project-monitor
```

```text
/schedule add when="in 5m" message="Remind me to check the build" description="Build reminder"
/schedule
```

В интерактивной CLI-сессии ваша роль получает инструменты `schedule` и `monitor` сервера `orchestration`, если только роль
не создана через `tap create` и их не исключает ваш глобальный `mcp.allowed_tools`. Неинтерактивные сессии, ACP и WebSocket дают только то, что разрешает роль; tap-агент
`assistant` по умолчанию включает orchestration.
`/schedule` обращается напрямую к планировщику, и ИИ не обязан вызывать инструмент.

Для инструмента ИИ `command="add"` требует `message`. Если не указать ни `when`, ни `every`, расписание по умолчанию
сработает один раз при ближайшем простое. Периодический `every`, например `"10m"`, также требует `when`, задающего
первое срабатывание.

## Последующая работа по расписанию

Приведённые ниже транскрипты иллюстрируют промпты и аргументы инструмента ИИ, а не буквальные команды оболочки.
Запланированное сообщение попадает во входящие сессии (очередь ожидающих сообщений) и обрабатывается, когда цикл ответов может его принять; оно не
прерывает уже идущий ответ модели. Оно сохраняет метаданные источника-расписания и не заменяет активную задачу человека.

### Базовый случай: срабатывание при ближайшем простое (по умолчанию)

Простейшее расписание вообще не содержит времени — оно срабатывает, как только сессия переходит в простой (нет
запущенных tap и отсоединённых задач оболочки):

```text
> When you're done with the current work, summarize everything we did today

AI calls: schedule(command="add",
          message="Summarize all changes made in this session today",
          description="Daily summary")

# 'when'/'every' omitted -> defaults to when="idle"
# Fires once the session becomes idle, then is removed
```

### Базовый случай: напоминания по таймеру

```text
> Schedule a reminder in 30 minutes to check the CI build

AI calls: schedule(command="add", when="in 30m",
          message="Check the CI build status and report any failures",
          description="CI build check")

# 30 minutes later, the message fires automatically
# AI processes it: reads CI status, reports results
```

### Расписание по времени суток

```text
> At 3pm, summarize everything we've done today

AI calls: schedule(command="add", when="3:00pm",
          message="Summarize all changes made in this session today",
          description="Daily summary")
```

Если сегодня это время уже прошло, срабатывание наступит завтра.

### Абсолютные дата и время

```text
> On March 30th at 10am, remind me to deploy the release

AI calls: schedule(command="add", when="2030-03-30 10:00",
          message="Time to deploy the release. Run the deployment checklist.",
          description="Release deployment")
```

### Повтор при простое

Используйте `every="idle"`, чтобы расписание срабатывало при **каждом** простое, а не только при первом:

```text
AI calls: schedule(command="add", every="idle",
          message="Remind me to commit; remove this schedule once I have committed.",
          description="Commit nudge")
# Re-fires each time the session returns to idle, until removed
```

Простой нельзя сочетать с часовым временем: передача `when` со временем (например, `"in 5m"`) вместе с `every="idle"`
либо `every` со временем вместе с `when="idle"` отклоняется с ошибкой. Укажите ключевое слово idle в обоих полях или
опустите ненужное.

### Периодические проверки

Используйте `every` для встроенного повтора вместо того, чтобы просить модель создавать новую однократную запись при
каждом срабатывании:

```json
{
  "command": "add",
  "when": "in 10m",
  "every": "10m",
  "message": "Check the CI build status. Report failures. If the build is finished, list schedules and remove the entry described as CI watch.",
  "description": "CI watch"
}
```

Роли нужны инструменты, способные опрашивать ваш CI-сервис. Планировщик поставляет сообщение для продолжения работы, но
не эти инструменты. Повторы сохраняют постоянный ID и продолжаются, пока их не удалят или не превратят в однократные.
Если обработка отстаёт, следующее срабатывание пропускает пропущенные интервалы, а не выдаёт пачку «догоняющих»
запусков. Включайте условие остановки в каждую периодическую задачу.

Для живого вывода процесса используйте инструмент `monitor` вместо таймера; см. [Событийный
агент](02-event-driven-agent.ru.md). Отсоединённые задачи оболочки и так сообщают о завершении через входящие.

## Управление расписаниями

Используйте ID, возвращённые `list`; ID в этом транскрипте — примеры, замените их своими.

```text
> What's scheduled?

AI calls: schedule(command="list")
# Shows all pending entries with IDs, trigger times, and countdown

> Cancel the deployment reminder

AI calls: schedule(command="remove", id="abc12345")

> Push the build check back to 20 minutes

AI calls: schedule(command="edit", id="def67890", when="in 20m")

> Stop the daily standup reminder from repeating, but keep its next firing

AI calls: schedule(command="edit", id="ghi13579", every="none")
# every="none" (or every="off") clears the interval, turning a recurring entry into a one-shot
```

### Прямое управление: слэш-команда `/schedule`

Те же операции доступны как команда сессии, поэтому вы можете просматривать, добавлять, изменять и удалять расписания
без участия ИИ:

```text
/schedule
/schedule add message="summarize what we just did"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup" every="24h" description="daily"
/schedule add every="idle" message="Remind me to commit; remove this schedule once I have committed."
/schedule edit abc12345 when="in 1h"
/schedule edit abc12345 every="none"
/schedule remove abc12345
```

Значения из нескольких слов нужно заключать в кавычки (`when="in 1h 30m"`, `message='hello world'`). Полный справочник
см. в разделе [Команды сессии](../reference/02-session-commands.ru.md).

## Постоянно работающий демон

Сочетайте расписания с режимом демона для долгих автоматизированных воркфлоу. Если вы идёте по быстрому старту, выйдите
из интерактивной сессии, прежде чем снова использовать её имя:

```text
/exit
```

```bash
# Keep this process running; send follow-up messages from another terminal.
printf '%s\n' 'Wait for my monitoring instructions.' | \
  octomind run assistant --name project-monitor --daemon --format jsonl
```

Затем отправьте ей установочное сообщение через сокет сессии командой `octomind send`:

```bash
octomind send --name project-monitor \
  'Schedule a reminder in 30 minutes, repeating every 30 minutes, to review project progress. Stop when I ask.'
```

ИИ может добавить запись с `when="in 30m"` и `every="30m"`. Сессия с `--daemon` остаётся живой независимо от очереди
расписаний, поэтому записи продолжают срабатывать бесконечно. О том, как `octomind send` достигает запущенной сессии,
см. [Демон и хуки](../integration/03-daemon-and-hooks.ru.md).

## Сохранение и частые вопросы

**Будут ли расписания выполняться после закрытия Octomind?** Нет. Изменения и срабатывания расписаний записывают
`SCHEDULE_SNAPSHOT` (по возможности) в сжатый лог сессии `.jsonl.zst`. При возобновлении восстанавливается последний
читаемый снимок, но пока процесс остановлен, никакая работа не выполняется. Возобновите сессию по имени:

```bash
octomind run --resume project-monitor
```

**Почему запуск через конвейер не завершается?** Без `--daemon` неинтерактивный запуск ждёт, пока остаются расписания,
мониторы, запуски tap или отсоединённые задачи оболочки. Поэтому периодическое расписание может держать
его бесконечно. Интерактивные сессии и запуски-демоны живут независимо от очереди расписаний. Удалите ненужные повторы
по ID из `/schedule` или `schedule(command="list")`.

**Почему `every="10m"` отклоняется?** Добавьте `when="in 10m"` для первого срабатывания. Не сочетайте часовое время с
`every="idle"`, а `when="idle"` — с интервалом по времени. Для суток используйте `24h`; `1d`, `1w` и `10min`
недопустимы.

**Почему повтор при простое продолжает присылать промпты?** Он может сработать снова после того, как отработает его
собственный ответ; это автономный цикл, а не таймер. Удалите его или используйте `edit ... every="none"`, чтобы оставить
только ближайшее срабатывание при простое.

**Можно ли превратить запись по времени в запись при простое?** Да, `edit` принимает `when="idle"`. Если запись
повторяется по таймеру, передайте также `every="idle"` или `every="none"`:

```text
/schedule edit abc12345 when="idle"
/schedule edit def67890 when="idle" every="idle"
```

**Какой часовой пояс используется?** Локальный часовой пояс работающего процесса. Время суток в прошлом переносится на
завтра; абсолютные дата и время в прошлом уже наступили. Локальное время, которое нельзя определить однозначно,
отклоняется.

ACP и WebSocket тоже имеют мониторы расписаний и входящих, которые доставляют записи по времени и при простое. Держите
соединение или процесс сессии живым: планировщик — это не внешний cron-сервис.

## Справочник по форматам времени

| Формат | Пример | Описание |
|--------|---------|-------------|
| Простой | `idle` | Срабатывает в следующий раз, когда сессия в простое (нет запущенных tap или задач оболочки) |
| Немедленно | `now` | Срабатывает на ближайшем такте планировщика |
| Относительное | `in 5m` | Минуты от текущего момента |
| Относительное | `in 2h` | Часы от текущего момента |
| Относительное | `in 1h30m` | Часы и минуты вместе |
| Относительное | `in 90s` | Секунды от текущего момента |
| Относительное | `in 2h 30m 10s` | Полная комбинация (пробелы необязательны) |
| Время сегодня | `9am` | Только час, 12-часовой формат (минуты и секунды по умолчанию 0) |
| Время сегодня | `15:30` | 24-часовой формат (завтра, если время прошло) |
| Время сегодня | `3:30pm` | 12-часовой формат (завтра, если время прошло) |
| Абсолютное | `2030-03-30 15:30` | Точные дата и время |

Относительные длительности принимают только **h** (часы), **m** (минуты) и **s** (секунды) в любой комбинации (`90s`,
`10m`, `1h30m`, `2h 30m 10s`). Единиц для дней и недель нет — `1d` недопустимо.

Поле `every` для повторяющихся записей использует ту же грамматику длительностей `h`/`m`/`s` (например, `every="10m"`,
`every="1h30m"`); первое срабатывание наступает в `when`, затем запись повторяется с этим интервалом. `every="idle"`
вместо этого повторяет запись при каждом простое.

Реализация: [команды и доставка расписаний](../../src/mcp/orchestration/schedule/core.rs), [разбор времени и
повторы](../../src/mcp/orchestration/schedule/storage.rs) и [разбор
слэш-команды](../../src/session/chat/session/commands/schedule.rs).

## См. также

- [Команды сессии](../reference/02-session-commands.ru.md)
- [Демон и хуки](../integration/03-daemon-and-hooks.ru.md)
- [Событийный агент](02-event-driven-agent.ru.md)
- [Долгая разработка](08-long-running-development.ru.md)
