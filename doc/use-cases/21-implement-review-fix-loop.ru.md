# Дорабатывайте изменение, пока оно не пройдёт ревью

Постройте конечный цикл реализации, независимого ревью и исправлений, который продолжает работу, пока изменение не
пройдёт ревью.

## Задача

Вы просите агента реализовать изменение, затем при ревью обнаруживаете пропущенные случаи и копируете замечания в новый
промпт. Второе исправление может внести новый дефект. Вам нужно, чтобы реализация, независимые ревью и исправляющие
проходы шли по явному маршруту с конечной точкой остановки.

## Что вы настроите

- [Графовые воркфлоу](../usage/09-workflows.ru.md) с условными рёбрами и `max_transitions`.
- [Отдельные роли](../usage/06-roles.ru.md) для редактирования и ревью одних и тех же файлов.
- [Внешние MCP-инструменты](../usage/07-mcp-tools.ru.md), которые предоставляет Octofs.
- [Вывод JSONL](../usage/11-structured-output.ru.md) для просмотра каждого вердикта.

## Предварительные требования

Используйте Bash на macOS или Linux. Установите Python 3 и [Octofs по его собственной инструкции по
установке](https://github.com/Muvon/octofs#installation). Octofs предоставляет инструменты файловой системы и оболочки;
в Octomind они не встроены.

```bash
bash --version
python3 --version
octofs --version
octofs mcp --help
octomind --version
octomind login
```

Проверка входа должна сообщить `already signed in`; иначе пройдите вход через браузер. Воркфлоу использует
`octohub:auto`. Выполняйте это упражнение в новом каталоге: шаги реализации и исправления будут записывать туда модуль
Python.

## Шаги

### 1. Создайте упражнение и определите исполняемый файл Octofs

Команда сервера будет использовать обязательную переменную окружения. Так определяется ваш установленный исполняемый
файл без предположений о пути установки. Не закрывайте этот терминал до конца упражнения:

```bash
mkdir review-loop-demo
cd review-loop-demo
export TUTORIAL_OCTOFS_BIN="$(command -v octofs)"
test -x "$TUTORIAL_OCTOFS_BIN"
octomind config --show
```

### 2. Зарегистрируйте сервер и две роли

Сохраните это дополнение к конфигурации целиком как `~/.local/share/octomind/config/tutorial-review-loop.toml` на
macOS/Linux. Если вы переопределили каталог данных или путь к конфигурации, сохраните его рядом с активной базовой
конфигурацией. Аргумент `mcp` — это [документированная точка входа stdio в
Octofs](https://github.com/Muvon/octofs#quick-start).

```toml
[[roles]]
name = "tutorial-implement"
system = """
Implement the supplied request in the current directory using the available
tools. Read existing files first. Change only slug.py. Never change tests.
Run python3 -m unittest -v test_slug.py and report its actual result.
Do not claim a successful check unless you ran it successfully.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view", "tutorial-fs:text_edit", "tutorial-fs:shell"]

[[roles]]
name = "tutorial-review"
system = """
Review the actual current files against the supplied request. Use view to
read them. You cannot execute tests: distinguish source inspection from
reported test results. Follow the requested output format. For reviews,
return actionable issues, or exactly NO ISSUES. For evaluation, use PASS or FIX.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view"]

[[mcp.servers]]
name = "tutorial-fs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS_BIN}}"
args = ["mcp"]
timeout_seconds = 60
tools = ["view", "text_edit", "shell"]
```

### 3. Сохраните проверки поведения

Сохраните `test_slug.py` в `review-loop-demo/`. Реализация должна переводить латинские буквы ASCII в нижний регистр,
заменять каждую последовательность символов, не являющихся алфавитно-цифровыми ASCII, одним дефисом и удалять дефисы в
начале и в конце.

```python
import unittest
from slug import slugify

class SlugTests(unittest.TestCase):
    def test_words(self):
        self.assertEqual(slugify("Hello World"), "hello-world")

    def test_punctuation(self):
        self.assertEqual(slugify("  Ship...It!! "), "ship-it")

    def test_empty(self):
        self.assertEqual(slugify(""), "")
        self.assertEqual(slugify(" !!! "), "")

    def test_digits_and_non_ascii(self):
        self.assertEqual(slugify("Release 42"), "release-42")
        self.assertEqual(slugify("café"), "caf")

if __name__ == "__main__":
    unittest.main()
```

### 4. Сохраните ограниченный граф

Сохраните `review-loop.toml` в `review-loop-demo/`. Каждый лист использует новую сессию. Рецензенты при каждом заходе
читают актуальное рабочее дерево, поэтому исправление видно без опоры на прежнюю сводку реализации.

```toml
name = "slug-review-loop"
entry = "implement"
max_transitions = 12
max_cost = 3.0

[[steps]]
name = "implement"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Implement and test this request:\n{{input}}"

[[steps]]
name = "reviews"
parallel = true
min_success = 2
max_parallel = 2

[[steps.run]]
name = "correctness"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review correctness against:\n{{input}}"

[[steps.run]]
name = "edge_cases"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review boundary cases and unnecessary complexity:\n{{input}}"

[[steps]]
name = "verdict"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = """
Evaluate both reviews against the request. If both report NO ISSUES and
neither has an actionable concern, return exactly PASS with no other text.
Otherwise return FIX followed by every valid actionable issue. Never include
a standalone PASS line in a rejection.
Request: {{input}}
Reviews: {{reviews}}
"""

[[steps]]
name = "fix"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Apply valid review issues and rerun the tests.\nRequest: {{input}}\nVerdict: {{verdict}}"

[[edges]]
from = "implement"
to = "reviews"

[[edges]]
from = "reviews"
to = "verdict"

[[edges]]
from = "verdict"
to = "$end"
when = { matches = "(?m)^PASS\\s*$" }

[[edges]]
from = "verdict"
to = "fix"

[[edges]]
from = "fix"
to = "reviews"
```

### 5. Проверьте маршруты и просмотрите доступ к инструментам

Рёбра (маршруты между шагами) из одного шага проверяются в порядке следования в файле. Побеждает первое совпадение;
последнее безусловное ребро — его обязательный запасной вариант. Без `when.output` проверяется вывод только что
завершившегося узла, здесь — `verdict`.

Шаблон `(?m)^PASS\s*$` из конфигурации сопоставляется с отдельной строкой `PASS` в любом месте ответа, в том числе в
более длинном отклонении. Он чувствителен к регистру и не понимает смысла вердикта. Поэтому промпт оценщика запрещает
строку `PASS` при отклонении. Если указать и `contains`, и `matches`, ребро может выбрать любая из проверок; они не
объединяются по И.

Убедитесь, что план показывает графовый режим, вход `implement`, условный выход и переход по умолчанию к `fix`:

```bash
octomind config --validate
octomind workflow review-loop.toml --dry-run
octomind run tutorial-review
```

Просмотрите активные инструменты. Для `tutorial-fs` рецензент должен видеть только `view`; затем завершите сессию
просмотра:

```text
/mcp full
/exit
```

### 6. Запустите цикл реализации и ревью

Счётчик измеряет выполнения узлов верхнего уровня, включая повторные заходы. Успешный первый проход стоит три захода:
`implement`, `reviews`, `verdict`. Каждый цикл исправления добавляет ещё три. Параллельные рецензенты считаются одним
узлом графа, хотя каждый делает собственные вызовы модели. Исчерпание счётчика завершается ошибкой; это не принятое
ревью.

Запускайте из `review-loop-demo/`, чтобы все дочерние сессии видели одни и те же файлы. Порог стоимости проверяется
после завершённой работы, а не как жёсткий предел для выполняющихся запросов:

```bash
printf '%s\n' \
  'Create slug.py exporting slugify(text). Lowercase ASCII letters; replace runs outside a-z and 0-9' \
  'with one hyphen; trim edge hyphens. Use only the standard library. Preserve test_slug.py.' \
  | octomind workflow review-loop.toml --format jsonl > review.jsonl
```

## Проверьте, что всё работает

Выполните независимые проверки. Ожидайте четыре пройденных теста и `OK`; затем просмотрите последний ответ оценщика. Его
точная проверка на `PASS` ниже строже, чем многострочное регулярное выражение из шаблона воркфлоу.

```bash
python3 -m unittest -v test_slug.py && python3 - <<'PY'
import json
from pathlib import Path
with Path("review.jsonl").open(encoding="utf-8") as stream:
    events = [json.loads(line) for line in stream]
verdicts = [e["content"] for e in events if e["type"] == "assistant" and e["step"] == "verdict"]
if not verdicts or verdicts[-1].strip() != "PASS":
    raise SystemExit(f"Expected a final PASS verdict, got {verdicts!r}")
if events[-1]["type"] != "cost":
    raise SystemExit("Missing final cost event")
print(f"Accepted after {len(verdicts)} evaluation(s)")
PY
```

## Варианты

- **Требуйте вердикт на весь ответ.** Замените шаблон ребра на `\APASS\s*\z`, записанный в буквальной строке TOML как
  `'\APASS\s*\z'`. Абсолютные якоря регулярных выражений Rust не дают совпасть строке `PASS`, встроенной в другой текст.
- **Разрешите один цикл исправления.** Задайте `max_transitions` равным `6`: три узла для первого прохода и три для
  одной правки. Воркфлоу завершится ошибкой, если шестой узел всё ещё направит на очередное исправление.
- **Используйте проверки вашего репозитория.** Меняйте роль, запрос и промпты рецензентов вместе, включая разрешённую
  область правок и точную команду тестов. Держите доступ рецензентов к файлам отдельно от инструментов редактора.

## Устранение неполадок

**Сервер не запускается.** Заново экспортируйте `TUTORIAL_OCTOFS_BIN` в терминале, запускающем воркфлоу, и проверьте его
командой `test -x "$TUTORIAL_OCTOFS_BIN"`. Заполнитель `{{ENV:TUTORIAL_OCTOFS_BIN}}` должен разрешаться в непустой путь
к исполняемому файлу.

**Граф достигает лимита.** Прочитайте сохранённые вердикты и устраните повторяющуюся проблему, прежде чем запускать
снова. Увеличение лимита допускает больше работы, но не доказывает прогресса. Файлы, записанные до сбоя, остаются в
каталоге.

**Граф принимает отклонение, содержащее PASS.** Используйте вариант с регулярным выражением на весь ответ и просмотрите
вердикт целиком. Сопоставление текстовое; оно не может определить, что окружающий текст противоречит совпавшей строке.

**Агент говорит, что тесты прошли, а ваша проверка падает.** Считайте наблюдаемым результатом локальную команду тестов.
Просмотрите `slug.py` и вывод инструмента; не приравнивайте вердикт модели или успешное завершение воркфлоу к выполнению
тестов.

## См. также

- [Воркфлоу](../usage/09-workflows.ru.md)
- [Роли](../usage/06-roles.ru.md)
- [MCP-инструменты](../usage/07-mcp-tools.ru.md)
- [Структурированный вывод](../usage/11-structured-output.ru.md)
