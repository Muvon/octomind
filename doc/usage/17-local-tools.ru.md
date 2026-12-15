# Локальные инструменты: превращаем скрипты проекта в MCP-инструменты

Локальные инструменты открывают скрипты проекта как MCP-действия без настройки MCP-сервера: заголовки скриптов, входные и
выходные данные. Также здесь разобраны обнаружение инструментов и обработка сбоев.

## Быстрый старт

```bash
mkdir -p .agents/tools
cat > .agents/tools/echo <<'EOF'
#!/usr/bin/env bash
# @description Echo a message back, optionally uppercased.
# @param *message string The text to echo
# @param uppercase boolean Uppercase the output

set -euo pipefail
: "${OCTOMIND_PARAM_MESSAGE:?message is required}"

if [[ "${OCTOMIND_PARAM_UPPERCASE:-false}" == "true" ]]; then
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE" | tr '[:lower:]' '[:upper:]'
else
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE"
fi
EOF
chmod +x .agents/tools/echo

octomind run developer
```

В сессии модель теперь видит `echo` на сервере `local`. Выполните `/mcp list` (или `/mcp full`, чтобы увидеть схемы
параметров) и убедитесь, что инструмент обнаружен:

```text
/mcp full
Call the echo tool with message "hello" and uppercase true.
```

Аргументы инструмента `echo`:

```json
{"message":"hello","uppercase":true}
```

Успешный результат — `HELLO`. Чтобы проверить скрипт напрямую, без модели:

```bash
printf '%s' '{"message":"hello","uppercase":true}' | \
  OCTOMIND_PARAM_MESSAGE=hello OCTOMIND_PARAM_UPPERCASE=true .agents/tools/echo
```

## Контракт файла

| Аспект | Правило |
|---|---|
| **Путь** | `<workdir>/.agents/tools/<tool-name>` (без расширения) |
| **Имя инструмента** | Имя файла. Должно соответствовать `[A-Za-z0-9_-]+`. Имена, начинающиеся с `-` или `.`, а также содержащие любые другие недопустимые символы (например, расширение через `.`), пропускаются. |
| **Исполняемость** | В Unix файл должен быть помечен `chmod +x`; неисполняемые файлы пропускаются (запись в лог на уровне debug). На платформах не Unix (например, Windows) проверка бита исполнения не выполняется: любой существующий файл считается запускаемым, а возможность запуска решает ОС. |
| **Шебанг** | Строка 1 может быть шебангом `#!...`. При разборе заголовка пропускается. Для текстовых скриптов Unix используйте шебанг с интерпретатором; прямой запуск в Windows не предоставляет адаптера Bash или шебанга. |
| **Заголовок** | Ведущий блок комментариев. Распознаются префиксы комментариев `#`, `//`, `--`. Разбор останавливается на коде, на первой пустой строке после начала комментариев или после 80 строк. |

Используйте язык с поддерживаемым префиксом комментария и установленным интерпретатором. В примерах ниже — Bash, Python и
Node; прямой запуск скрипта зависит от вашей платформы.

## Схема заголовка

```bash
#!/usr/bin/env bash
# @description Short summary the model sees in the tool list. Continuation
# lines without an @ tag continue the tag above them, @description or
# @param — keep multi-line descriptions readable.
# @param *target string Path to operate on
# @param force boolean Overwrite if the destination exists
# @param count integer Number of iterations
```

### Теги

| Тег | Обязателен | Примечания |
|---|---|---|
| `@description` (или `@desc`) | да | Произвольный текст. Строки продолжения (без ведущего `@`) добавляются к нему. |
| `@param NAME TYPE DESC` (или `@arg`) | можно повторять | Объявляет параметр. См. ниже. Строки продолжения (без ведущего `@`) добавляются к его описанию. |

Неизвестные теги игнорируются с записью в debug-лог, чтобы формат мог расти, не ломая существующие инструменты.

### Синтаксис параметров

```text
@param [*]NAME TYPE DESCRIPTION...
```

- **Обязательный** — поставьте перед именем `*` (например, `*target`). Так же Octomind отмечает обязательные параметры в
  выводе `/mcp full`. Символ `*` должен стоять вплотную к имени: `*target`, а не `* target`.
- **Необязательный** — без префикса. Это значение по умолчанию.
- **TYPE** — одно из `string`, `number`, `integer`, `boolean`, `array`, `object`. Распространённые синонимы (`str`→string,
  `int`→integer, `num`/`float`→number, `bool`→boolean, `list`→array, `obj`/`map`→object) нормализуются. Пропущенный или
  неизвестный тип заменяется на `string`.
- **DESCRIPTION** — всё после типа, склеенное одиночными пробелами. Показывается в документации параметров инструмента.

Одиночный `*` без имени (например, `@param * string ...`) или пустая строка `@param` молча пропускается (запись на уровне
debug). Если параметр «пропал», проверьте, что имя записано корректно.

Пример со всеми вариантами:

```bash
# @param *target string  Required path argument
# @param force boolean   Optional flag (no * prefix)
# @param count integer   Optional, default behavior left to the script
# @param tags array      Optional list, JSON-encoded on stdin
```

### Генерация схемы

Заголовок преобразуется в стандартное определение инструмента по JSON Schema:

```json
{
  "name": "echo",
  "description": "Echo a message back, optionally uppercased.",
  "parameters": {
    "type": "object",
    "properties": {
      "message":   {"type": "string",  "description": "The text to echo"},
      "uppercase": {"type": "boolean", "description": "Uppercase the output"}
    },
    "required": ["message"]
  }
}
```

Схема сообщает модели, какие значения отправлять. Локальный исполнитель не проверяет обязательные поля и типы перед запуском
скрипта: проверяйте входные данные в самом скрипте. У необязательных параметров нет сгенерированных значений по умолчанию; у
массивов нет схемы элементов, а у объектов — вложенной схемы в этом формате заголовка.

## Соглашение о вызове

Когда модель вызывает инструмент, Octomind запускает скрипт так:

| Канал | Содержимое |
|---|---|
| **stdin** | JSON-объект со всеми параметрами (`{"message":"hi","uppercase":true}`). Одна запись, затем EOF. |
| **env `OCTOMIND_PARAM_<UPPER>`** | Каждый параметр в отдельной переменной окружения. Строки, числа и булевы значения принимают естественный строковый вид; массивы и объекты сериализуются в JSON; `null` становится пустой строкой. Назначаются только переданные ключи. |
| **env `OCTOMIND_TOOL_NAME`** | Имя инструмента — на случай, если один бинарник обслуживает несколько инструментов. |
| **env `OCTOMIND_WORKDIR`** | Рабочий каталог сессии (он же `cwd`). |
| **stdout** | Содержимое результата, которое видит модель. |
| **stderr** | Непустой (не только из пробелов) stderr добавляется к результату под маркером `[stderr]` — даже при успешном запуске (код 0). Используйте stderr только для того, что должна увидеть модель; не засоряйте его сообщениями о прогрессе. |
| **код возврата** | Ненулевой → ошибка инструмента. Сообщение: `local tool '<name>' exited with status <code>`, затем (если не пусто) блок `[stderr]` и отдельный блок `[stdout]`. |

Выбирайте способ ввода, который подходит языку. Скрипты Bash обычно читают переменные окружения; скрипты Python чаще
разбирают JSON из stdin. JSON-нагрузка и переданные переменные параметров приходят при каждом вызове. Дочерний процесс также
наследует окружение родителя, поэтому не экспортируйте `OCTOMIND_PARAM_*` глобально. Позиционные аргументы не передаются.

### Пример на Bash (через переменные окружения)

Сохраните как `.agents/tools/greet` и сделайте исполняемым, как в разделе «Быстрый старт».

```bash
#!/usr/bin/env bash
# @description Greet someone politely.
# @param *who string Person to greet
# @param shout boolean Yell the greeting
set -euo pipefail
greeting="Hello, ${OCTOMIND_PARAM_WHO}"
if [[ "${OCTOMIND_PARAM_SHOUT:-false}" == "true" ]]; then
  greeting="$(printf '%s' "$greeting" | tr '[:lower:]' '[:upper:]')!"
fi
printf '%s\n' "$greeting"
```

### Пример на Python (JSON из stdin)

Сохраните как `.agents/tools/sum-values`:

```python
#!/usr/bin/env python3
# @description Sum a list of integers.
# @param *values array JSON list of integers, e.g. [1,2,3]
import json
import sys
params = json.load(sys.stdin)
values = params.get("values")
if not isinstance(values, list) or any(type(value) is not int for value in values):
    print("values must be a list of integers", file=sys.stderr)
    sys.exit(1)
print(sum(values))
```

Например, после сохранения:

```bash
chmod +x .agents/tools/sum-values
printf '%s' '{"values":[1,2,3]}' | .agents/tools/sum-values
```

Результат — `6`.

### Пример на Node

Сохраните как `.agents/tools/capitalize` и сделайте исполняемым:

```javascript
#!/usr/bin/env node
// @description Capitalize a string.
// @param *text string Input text
let buf = '';
process.stdin.on('data', d => buf += d);
process.stdin.on('end', () => {
  const { text } = JSON.parse(buf || '{}');
  if (typeof text !== 'string') {
    console.error('text must be a string');
    process.exitCode = 1;
    return;
  }
  console.log(text.toUpperCase());
});
```

```bash
chmod +x .agents/tools/greet .agents/tools/capitalize
printf '%s' '{"text":"hello"}' | .agents/tools/capitalize
```

## Обнаружение и жизненный цикл

- **Когда**: всякий раз, когда Octomind перестраивает список доступных функций, а также при маршрутизации и выполнении
  локального инструмента. Обнаружение — это `read_dir` плюс разбор заголовков; кэша нет.
- **Где**: **текущий рабочий каталог сессии**. Если инструмент workdir меняет каталог посреди сессии, список инструментов
  на следующем ходу отражает новое расположение.
- **Всегда включены**: автоматически добавляются в список инструментов каждой роли. Записи `[[mcp.servers]]` добавлять не
  нужно, фильтра `allowed_tools` нет — локальные инструменты по замыслу не зависят от роли (по форме так же, как
  `OCTOMIND_SKILLS`, но управляются наличием файла, а не окружением).
- **Конфликты имён**: если у локального инструмента то же имя, что у инструмента одного из серверов роли, старт сессии
  завершается ошибкой `Duplicate tool names` с указанием обоих источников; переименуйте скрипт. Если имя совпадает с
  инструментом, добавленным во время сессии, побеждает добавленный инструмент. Назвав скрипт `shell`, вы не сможете случайно
  перехватить `shell`.
- **Горячая перезагрузка**: отредактируйте и сохраните — при выполнении скрипт читается заново; следующая перестройка списка
  функций объявит обновлённую схему. Перезапускать сессию не нужно.

## Ошибки и граничные случаи

| Симптом | Причина | Решение |
|---|---|---|
| Инструмента нет под сервером `local` в `/mcp` | Нет бита исполнения (Unix) | `chmod +x .agents/tools/<name>` |
| Инструмента нет под сервером `local` в `/mcp` | В заголовке нет `@description` | Добавьте строку; в debug-логе будет `parse … failed: missing @description` |
| Инструмента нет под сервером `local` в `/mcp` | В имени файла есть `.` (например, `mytool.sh`) или оно начинается с `-`/`.` | Уберите расширение и ведущую пунктуацию — `mytool` |
| В выводе символы замены | Двоичный или не-UTF-8 stdout декодируется с потерями | Возвращайте текст в UTF-8; JSON необязателен |
| Тайм-аут инструмента | 300-секундный тайм-аут ожидания вывода после передачи stdin; для локальных инструментов не настраивается | Ускорьте скрипт или разделите его на несколько вызовов |
| Значения параметров выглядят неверно | Скрипт предположил наличие или тип значения, не проверив его | Пометьте обязательные поля схемы и проверяйте входные данные в скрипте |

300-секундный таймер охватывает ожидание вывода, а не повторные попытки запуска и не запись в stdin. При тайм-ауте или отмене
прямой дочерний процесс завершается при освобождении, а очистка всего дерева потомков не гарантируется. Делайте скрипты
ограниченными по времени и читайте stdin, если принимаете большие JSON-нагрузки.

Чтобы узнать, почему при обнаружении были пропущены конкретные файлы, повысьте уровень логирования: `log_level = "debug"` в
конфигурации, команда сессии `/loglevel debug` или настройка трассировки. Флаг `--log-level` относится к `octomind config` и
сохраняет настройку.

```text
/loglevel debug
/mcp full
/loglevel info
```

Чтобы сохранить отладочное логирование для следующих запусков:

```bash
octomind config --log-level debug
```

## Заметки о безопасности

Локальные инструменты — это **произвольный код на диске**: по определению они выполняются с теми же правами, что и Octomind.
Подразумевается, что «автор проекта написал эти скрипты и закоммитил их в репозиторий». Относитесь к `.agents/tools/` так же,
как к `scripts:` в `package.json` или к `Makefile`: доверяйте источнику.

Если вы клонируете сторонний проект, который поставляет локальные инструменты, проверьте их, прежде чем разрешать модели их
вызывать. Обнаружение лишь объявляет схемы; выбранный скрипт затем запускается с правами процесса Octomind.

## Сравнение

| Задача | Что использовать |
|---|---|
| Добавить в контекст предметные *инструкции* | [Скиллы](15-skills.ru.md) |
| Разовое проектное *действие* (публикация, линтинг, получение внутренних данных) | **Локальные инструменты** |
| Переиспользуемый межпроектный инструмент со схемой, промптами и многошаговой логикой | Написать tap с MCP-сервером |
| Инструмент, которому нужен долгоживущий процесс | Внешний MCP-сервер `stdio`/`http`, настроенный в `[[mcp.servers]]` |

## Справка по исходному коду

| Часть | Исходники |
|---------|--------|
| Заголовок, схема, обнаружение, выполнение | [src/mcp/core/local_tool.rs](../../src/mcp/core/local_tool.rs) |
| Регистрация и маршрутизация | [src/mcp/tool_map.rs](../../src/mcp/tool_map.rs), [src/mcp/mod.rs](../../src/mcp/mod.rs) |
| Команды просмотра и логирования | [src/session/chat/session/commands/mcp.rs](../../src/session/chat/session/commands/mcp.rs), [src/commands/config.rs](../../src/commands/config.rs) |

## См. также

- [Скиллы](15-skills.ru.md)
- [MCP-инструменты](07-mcp-tools.ru.md)
- [Ограничители (guardrails)](18-guardrails.ru.md)
- [Система tap](../integration/04-tap-system.ru.md)
