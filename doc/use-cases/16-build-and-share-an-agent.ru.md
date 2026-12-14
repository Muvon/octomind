# Дайте команде переиспользуемого агента для проверки релизов

Упакуйте агента для проверки релизов в tap, который установит вся команда: каждый релиз пойдёт по одному чек-листу, с
деталями выкатки и отката.

## Задача

Один из коллег знает, какие детали релиза важны, но это знание живёт в его промптах и комментариях к ревью. Остальные
просят проверить релиз и получают разные чек-листы, в которых не хватает деталей выкатки или отката. Положите метод
проверки в именованного агента, которого сможет установить каждый, а название продукта каждой команды оставьте вне общего
манифеста.

## Что вы настроите

- [Создание и регистрация tap](../integration/04-tap-system.ru.md) командой `octomind tap init`.
- [Манифест агента](../integration/04-tap-system.ru.md), доступный по имени.
- [Входные данные манифеста из окружения](../integration/04-tap-system.ru.md) через `{{ENV:TEAM_PRODUCT}}`.
- [Интерактивные и конвейерные сессии](../usage/05-sessions.ru.md) с одним и тем же агентом.
- [Распространение и удаление tap](../integration/04-tap-system.ru.md) через GitHub или локальный каталог.

## Требования

Используйте Bash на macOS или Linux. Проверьте Octomind и текущий вход в систему:

```bash
octomind --version
octomind login
octomind config --validate
```

Инициализация tap использует Git и скаффолд, который скачивается из встроенного `muvon/tap`. Валидатору скаффолда могут
понадобиться Bash и Python с поддержкой TOML. Проверьте это перед началом:

```bash
git --version
bash --version
python3 -c 'import tomllib; print("TOML parser ready")'
```

Для этой проверки нужен Python 3.11 или новее. Для первоначальной загрузки скаффолда нужен доступ к сети. Чтобы
поделиться tap через GitHub, войдите в свой аккаунт GitHub в браузере и следуйте
[инструкции по созданию репозитория](https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-new-repository).
Для локальной работы над агентом токен GitHub не нужен.

## Шаги

### 1. Создайте tap под именем своего аккаунта

Выполните команду из родительского каталога, где вы храните проекты. По запросу введите своё имя пользователя GitHub.
`release-kit` — короткое имя репозитория tap, а `release-reviewer` — агент, которого вы создадите на шагах 2 и 3. Это
ресурсы, которые вы создаёте сами, а не уже существующий публичный tap.

Команда создаёт `./octomind-release-kit`, проверяет сгенерированный скаффолд, инициализирует его Git-репозиторий и
регистрирует его локально. Она генерирует стартового агента в `agents/release-reviewer/default.toml`. Ищите этот каталог
и имя агента в её выводе.

```bash
printf 'Your GitHub username: '
read -r TAP_OWNER
export TAP_OWNER
octomind tap init "$TAP_OWNER/release-kit" --agent release-reviewer
```

### 2. Определите, куда поместить агента

Стартовый агент лежит в `agents/release-reviewer/default.toml` внутри tap. Каталог `release-reviewer` — это
пространство имён агента, а файл `default.toml` — его базовый агент, поэтому тег агента — `release-reviewer`. Скиллы для
проверки релизов добавляйте в `agents/release-reviewer/skills/`. У возможностей (capabilities), установщиков зависимостей,
воркфлоу и плагинов агентов есть собственные каталоги верхнего уровня. Этому агенту нужен только манифест, потому что
релизную заметку вы передадите в разговоре.

Просмотрите сгенерированный стартовый файл, прежде чем заменять его:

```bash
cat octomind-release-kit/agents/release-reviewer/default.toml
```

### 3. Сохраните метод проверки релиза

Замените `octomind-release-kit/agents/release-reviewer/default.toml` этим полным манифестом. Сохраните его до первого
запуска агента, чтобы в первой кэшированной копии уже были ваши инструкции.

Заголовки title и description описывают агента для поиска. Каталог пространства имён задаёт тег рантайма, который Octomind
подставляет в `name` первой роли. Явно заданное имя должно совпадать с путём.

`TEAM_PRODUCT` — несекретное входное значение. Подстановка вставляет его прямо в промпт, поэтому не используйте это поле
для учётных данных. Не указывайте профиль модели, чтобы каждый, кто устанавливает агента, мог выбрать свою модель.

```toml
# Agent: release-reviewer
# Title: Release Readiness Reviewer
# Description: Review release notes for compatibility, rollout, verification, and rollback evidence.

[[roles]]
name = "release-reviewer"
system = """
You review release notes for {{ENV:TEAM_PRODUCT}}.
Use only information supplied in the conversation.
Do not fetch files, run commands, or deploy anything.
For each review, use these four headings:
Compatibility, Rollout, Verification, Rollback.
Under each heading, quote relevant evidence from the supplied note.
If evidence is missing, write Missing and ask one specific question.
Finish with Ready only when all four areas have explicit evidence;
otherwise finish with Needs details.
Treat a claim that something was tested as a claim, not independent proof.
"""
welcome = "Release review for {{ENV:TEAM_PRODUCT}}. Paste a release note."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 4. Передайте название продукта и запустите агента

Для первого запуска используйте пример значения. Каждый коллега может экспортировать своё значение, не редактируя tap.
Это же значение попадает в приветственное сообщение, так что перед отправкой запроса подстановку можно проверить глазами.

Если переменной нет, при разрешении манифеста может появиться запрос, а значение-запасной вариант сохранится в `.env`
текущего каталога. Если экспортировать её заранее, запросов не будет и при запуске через конвейер. Используйте простой
текст без символов-разделителей TOML.

```bash
export TEAM_PRODUCT='Harbor Reports'
octomind run release-reviewer
```

### 5. Проверьте метод проверки на примере

Введите намеренно неполную заметку о релизе. Дождитесь ответа, прежде чем вводить `/info` и `/exit`.

Ожидайте четыре запрошенных заголовка и вопросы о недостающих данных по выкатке, проверке и откату. `Needs details` —
запрошенный вердикт. Это критерии приёмки промпта, а не гарантированный вывод модели. По `/info` можно убедиться, что
активная роль — `release-reviewer`.

```text
Review this release note: Harbor Reports 2.4 changes the CSV export date format from MM/DD/YYYY to YYYY-MM-DD.
/info
/exit
```

### 6. Убедитесь, что входные данные меняются независимо от манифеста

Запустите вторую проверку с другим названием продукта и полной заметкой. Модель должна оценить предоставленные данные под
теми же заголовками. Она не должна утверждать, что сама провела поэтапную выкатку или учения по откату.

```bash
export TEAM_PRODUCT='Harbor Inventory'
printf '%s\n' \
  'Review: Harbor Inventory 2.4 keeps the existing CSV schema.' \
  'Rollout: enable for the internal team first, then expand after a day without export errors.' \
  'Verification: the release owner reports that the CSV fixture checks passed on the release candidate.' \
  'Rollback: disable the feature flag and restore the previous service image; the owner reports a drill passed.' | \
  octomind run release-reviewer --format plain
```

### 7. Опубликуйте манифест и установите его на другой машине

В GitHub создайте репозиторий с точным именем `octomind-release-kit` в аккаунте, который вы ввели на шаге 1. Добавьте в
него `agents/release-reviewer/default.toml` по тому же относительному пути, следуя
[инструкции GitHub по загрузке файлов](https://docs.github.com/en/repositories/working-with-files/managing-files/adding-a-file-to-a-repository).
Сохраните изменение в репозитории. Одного манифеста для этого агента достаточно: он не ссылается на файлы скаффолда.

Для этого примера используйте публичный репозиторий. На второй машине с установленным и авторизованным Octomind введите
имя пользователя автора и установите tap. Установщик сопоставляет `user/release-kit` с `user/octomind-release-kit` на
GitHub.

```bash
printf 'Publisher GitHub username: '
read -r TAP_OWNER
export TEAM_PRODUCT='Harbor Reports'
octomind tap "$TAP_OWNER/release-kit"
octomind run release-reviewer
```

### 8. Удалите установку, когда закончите пробовать

Сначала выйдите из сессии. В той же оболочке, где задана `TAP_OWNER`, удалите tap и просмотрите список регистраций.
Удаление локального tap сохраняет его исходный каталог. Удаление GitHub-tap оставляет его клон на диске. Ни одна из этих
операций не очищает кэшированные манифесты агентов, поэтому удаление регистрации само по себе не доказывает, что тег
больше не запустится.

```bash
octomind untap "$TAP_OWNER/release-kit"
octomind tap
```

## Как проверить, что всё работает

На машине, где вы создавали агента, оставьте локальный tap зарегистрированным. Если вы удалили его на шаге 8,
сначала восстановите его командой `octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit`. Затем отправьте небольшую
заметку на проверку:

```bash
export TEAM_PRODUCT='Harbor Reports'
printf '%s\n' 'Review: Harbor Reports changes a CSV column name. No rollout or rollback details are available.' | \
  octomind run release-reviewer --format plain
```

Ищите четыре заголовка проверки, недостающие детали и `Needs details`. Подстановку названия продукта проверьте отдельно —
через приветственное сообщение в интерактивной сессии. Чтобы проверить общее поведение, сравните результат для того же
входа на второй машине.

## Скилл или вариант

Агент охватывает целую область работы и выполняет её сам. Узкая специализация внутри области (процедура, формат,
юрисдикция, платформа) — это скилл в пространстве имён агента. Это вариант по умолчанию, и именно так устроен
общедоступный tap сообщества: 34 базовых агента, сотни скиллов, принадлежащих пространствам имён, и ни одного варианта.

Вариант (`<namespace>:<variant>`) — исключение. Он нужен для приватного tap и только тогда, когда скилл не справляется.
Выбирайте, отвечая на вопросы по порядку:

1. Нужны ли агенту дополнительные инструкции для процедуры, формата, юрисдикции или платформы? Напишите скилл.
2. Нужны ли ему дополнительные инструменты поверх базового агента? Напишите скилл, который приносит их через
   `capabilities:` во frontmatter.
3. Нужны ли ему собственный системный промпт и идентичность, собственный набор возможностей (меньше инструментов или
   другие), собственная модель или собственные правила безопасности? Напишите вариант.

Структуру обоих см. в разделе [Tap System](../integration/04-tap-system.ru.md#skill-or-variant).

## Варианты

- **Поделиться локально.** Передайте коллеге каталог tap. Он сможет зарегистрировать его командой
  `octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit` без публикации.
- **Другая модель.** Добавьте `-m octohub:auto` к команде запуска или настройте сопоставление модели только по имени в
  `[taps]`, как описано в руководстве по tap. Явно заданная в манифесте модель роли имеет приоритет над таким
  сопоставлением.
- **Другая область работы.** Скопируйте метод в новый `agents/<name>/default.toml`, измените явное имя роли так, чтобы оно
  совпадало, и составьте чек-лист, подходящий для области вашей команды.
- **Специализация.** Добавьте скилл пространства имён в `agents/release-reviewer/skills/<skill>/SKILL.md`; он применяется
  к базовому агенту и ко всем вариантам этого пространства имён.
- **Вариант.** Только когда скилл не справляется (см. выше): добавьте `agents/release-reviewer/strict.toml` — отдельный
  полный манифест. Запускайте его командой `octomind run release-reviewer:strict`; `octomind run release-reviewer` по-прежнему
  запускает базового агента.

## Устранение неполадок

**Инициализация отказывается работать с указанным каталогом.** Выберите пустой каталог через `--dir ./release-kit-draft`
или используйте свой существующий каталог tap. Инициализация отказывается работать с непустыми каталогами и уже
зарегистрированными идентификаторами tap.

**После правки всё равно запускается старый промпт.** У тега отдельный кэш манифеста, даже для локальных симлинков.
Удалите только `${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/agents/release-reviewer.*.toml` и начните новую сессию.
Одна лишь настройка `cache_ttl_hours = 0` всё равно допускает устаревший кэшированный ответ, пока обновление идёт в фоне.

**Входное значение продукта неверное, или запуск запрашивает его.** Экспортируйте `TEAM_PRODUCT` в оболочке, из которой
вы запускаете агента. Проверьте более позднее присваивание в `.env` уровня пользователя или проекта: оно может
переопределить экспортированные значения. Явно пустая переменная окружения принимается как пустой ввод и запроса не
вызывает.

**Установка из GitHub не находит агента.** Проверьте префикс репозитория `octomind-` и точный путь
`agents/release-reviewer/default.toml`. Другие tap могут перекрывать то же имя агента, а кэш манифеста может сохранять более
раннее разрешение. Прежде чем снова менять промпт, посмотрите `octomind tap` и кэшированный манифест тега.

## См. также

- [Tap System](../integration/04-tap-system.ru.md)
- [Роли](../usage/06-roles.ru.md)
- [Сессии](../usage/05-sessions.ru.md)
- [Команды сессии](../reference/02-session-commands.ru.md)
- [Переменные окружения](../reference/04-environment-variables.ru.md)
