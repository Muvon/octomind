# Установка Octomind: опенсорсный кодинг-агент для терминала

Установите Octomind — опенсорсный кодинг-агент для терминала, войдите в хаб Octomind (сервис моделей по умолчанию) и
настройте автодополнение в оболочке.

## Начало работы

### 1. Установите бинарный файл

```bash
curl -fsSL https://octomind.run/install.sh | bash
```

Установщик определяет текущую ОС и архитектуру, скачивает подходящий релиз с GitHub и по умолчанию устанавливает
`octomind` в `~/.local/bin`. Если этого каталога нет в `PATH`, скрипт выведет точную команду export, которую нужно
добавить в профиль вашей оболочки.

В Windows вместо этого выполните в PowerShell:

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

`install.ps1` работает в Windows PowerShell 5.1 и PowerShell 7, не требует прав администратора, устанавливает
`octomind.exe` в `%LOCALAPPDATA%\octomind\bin` и добавляет этот каталог в пользовательский `PATH`. Если другие
оболочки пока не находят `octomind`, откройте новый терминал.

Сборке для Windows нужен Microsoft Visual C++ Redistributable, который есть в большинстве систем; если `octomind` не
запускается, установщик подскажет, где его скачать.

### 2. Войдите в аккаунт

```bash
octomind login
```

Команда показывает код подтверждения, открывает страницу подтверждения в браузере и ждёт ответа. Если браузер открыть
не удаётся, она выводит URL. После успешного входа `OCTOHUB_API_KEY` сохраняется в `<data-dir>/config/.env`, поэтому
отдельные учётные данные для моделей, которые вы используете через хаб, не нужны.

### 3. Запустите Octomind

```bash
octomind
```

Запуск `octomind` без подкоманды открывает ту же интерактивную сессию, что и `octomind run`. По умолчанию и сессия, и
сжатие (сокращение длинного разговора) используют `octohub:auto`.
Если конфигурации нет, а stdin и stdout — терминалы, перед её созданием запускается настройка моделей. Выберите хаб,
используйте собственного провайдера или пропустите шаг, чтобы оставить значения по умолчанию. Позже настройку можно
повторить командой `octomind configure`; см. [справочник CLI](../reference/01-cli-reference.ru.md#octomind-configure).
Неинтерактивные запуски создают конфигурацию по умолчанию без вопросов.
В новой конфигурации также указан плагин Besydr: octomind скачивает его при первом использовании и сам никогда не
обновляет; см. [плагин Besydr](14-supervisor.ru.md). Besydr использует две свои модели, по умолчанию `octohub:auto`,
для них нужен вход в хаб. Со своим провайдером запустите `octomind configure` ещё раз после первой сессии, чтобы задать
их.

## Требования установщика и поддерживаемые платформы

Для скрипта установки нужны Unix-подобная оболочка и `curl`, а также `tar` для Unix-архивов или `unzip` для архивов
Windows. В Windows используйте `install.ps1` из PowerShell: он выбирает сборку x86_64 или ARM64 по архитектуре системы.
`install.sh` по-прежнему работает и из Git Bash или MSYS2. Скрипты распознают перечисленные ниже платформы; выбранный
релиз должен содержать соответствующий артефакт:

| Платформа | Целевая сборка |
|----------|--------|
| Linux x86_64 | `x86_64-unknown-linux-musl` |
| Linux ARM64 | `aarch64-unknown-linux-musl` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| Windows x86_64 | `x86_64-pc-windows-msvc` |
| Windows ARM64 | `aarch64-pc-windows-msvc` |

Чтобы выбрать другой каталог установки, задайте `OCTOMIND_INSTALL_DIR`:

```bash
export OCTOMIND_INSTALL_DIR="$HOME/bin"
curl -fsSL https://octomind.run/install.sh | bash
```

## Свой API-ключ

Входить в аккаунт необязательно. О настройке учётных данных прямых провайдеров, основной модели и модели сжатия см.
[Провайдеры ИИ](04-providers.ru.md#свои-ключи).

## Другие способы установки

### Homebrew (macOS)

```bash
brew install muvon/tap/octomind
```

[Tap Muvon](https://github.com/muvon/homebrew-tap) предоставляет релизные бинарные файлы для Mac на Apple Silicon.
После установки выполните шаги входа и запуска, описанные выше.

### Scoop (Windows)

```powershell
scoop bucket add muvon https://github.com/Muvon/scoop-bucket
scoop install muvon/octomind
```

[Bucket Muvon](https://github.com/Muvon/scoop-bucket) предоставляет релизные бинарные файлы для x86_64 и ARM64 и
обновляется с каждым релизом. Команда `scoop update octomind` обновляет установленную версию.

### Архив релиза на GitHub

Скачайте архив для своей платформы со страницы [GitHub Releases](https://github.com/muvon/octomind/releases). Артефакты
релиза названы по такой схеме:

```text
octomind-<version>-<target>.tar.gz
octomind-<version>-<target>.zip
```

Unix-архивы содержат `octomind`, архивы для Windows — `octomind.exe`. Распакуйте бинарный файл и переместите его в
каталог из `PATH`.

Для Unix-архива задайте в `OCTOMIND_ARCHIVE` путь к скачанному файлу и выполните:

```bash
tar -xzf "$OCTOMIND_ARCHIVE" octomind
mkdir -p ~/.local/bin
install -m 755 octomind ~/.local/bin/octomind
```

Для ZIP-архива Windows в PowerShell:

```powershell
$env:OCTOMIND_ARCHIVE = "$HOME\Downloads\octomind-<version>-x86_64-pc-windows-msvc.zip"
Expand-Archive $env:OCTOMIND_ARCHIVE -DestinationPath "$env:LOCALAPPDATA\octomind\bin" -Force
```

Затем добавьте этот каталог в пользовательский `PATH`.

### Сборки без терминального интерфейса

Каждый релиз содержит три сборки для каждой платформы. Установщики, Homebrew и Scoop ставят полную сборку; две другие
предназначены для серверов, контейнеров и CI, где за терминалом никто не сидит:

| Архив | Что умеет бинарный файл |
|---------|------------------------|
| `octomind-<version>-<target>` | Всё: интерактивная сессия, `run --format`, воркфлоу, ACP и `octomind server` |
| `octomind-headless-<version>-<target>` | `run --format plain` или `--format jsonl`, воркфлоу и ACP; без интерактивной сессии и WebSocket-сервера |
| `octomind-server-<version>-<target>` | Headless-сборка плюс `octomind server` |

В headless- и server-сборки не входят редактор строки, подсветка markdown и кода, предпросмотр изображений и доступ к
буферу обмена. Если запустить их в терминале без `--format`, они завершатся и попросят указать этот флаг. Подкоманда,
которой нет в сборке (например, `server` в headless-сборке), отклоняется как неизвестная. Бинарный файл в каждом архиве
называется `octomind`.

### Cargo

```bash
cargo install octomind
```

Эта команда собирает Octomind из исходников и требует Rust 1.95 или новее. Настройку окружения для разработки
репозитория см. в разделе [Сборка из исходников](../dev/01-building-from-source.ru.md).

Чтобы собрать headless- или server-вариант из исходников:

```bash
cargo install octomind --no-default-features                    # headless
cargo install octomind --no-default-features --features server  # server
```

## Автоматическая установка

Оба установщика принимают такие переменные окружения:

| Переменная | Назначение |
|----------|---------|
| `GITHUB_TOKEN` | Аутентификация запросов к GitHub API |
| `GH_TOKEN` | Альтернативная переменная для токена GitHub |
| `OCTOMIND_INSTALL_DIR` | Переопределить каталог назначения |
| `OCTOMIND_VERSION` | Установить конкретную версию релиза |

Флаги, переданные скрипту через конвейер, переопределяют соответствующие переменные окружения:

```bash
curl -fsSL https://octomind.run/install.sh | \
  bash -s -- --target aarch64-apple-darwin --install-dir "$HOME/.local/bin"
```

Чтобы зафиксировать релиз, задайте в `OCTOMIND_VERSION` его точный тег и выполните:

```bash
curl -fsSL https://octomind.run/install.sh | bash -s -- --version "$OCTOMIND_VERSION"
```

`install.ps1` не принимает флагов; задайте переменные в PowerShell до запуска:

```powershell
$env:OCTOMIND_VERSION = "<tag>"
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

## Автодополнение в оболочке

Сгенерируйте скрипт автодополнения для нужной оболочки:

```bash
# Bash
mkdir -p ~/.local/share/bash-completion/completions
octomind completion bash > ~/.local/share/bash-completion/completions/octomind

# Zsh
mkdir -p ~/.zfunc
octomind completion zsh > ~/.zfunc/_octomind

# Fish
mkdir -p ~/.config/fish/completions
octomind completion fish > ~/.config/fish/completions/octomind.fish

# PowerShell
octomind completion powershell > octomind.ps1

# Elvish
mkdir -p ~/.config/elvish/lib
octomind completion elvish > ~/.config/elvish/lib/octomind.elv
```

Для Zsh добавьте `~/.zfunc` в `fpath` и инициализируйте автодополнение в конфигурации оболочки:

```bash
fpath=(~/.zfunc $fpath)
autoload -Uz compinit && compinit
```

## Проверка установки

```bash
octomind --version
octomind config --show
```

## Устранение неполадок

Если оболочка не находит установленный по умолчанию файл, добавьте каталог в путь текущей оболочки:

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

На машине без браузера выведите URL подтверждения явно. Чтобы заменить существующий вход, добавьте `--force`:

```bash
octomind login --no-browser
octomind login --force --no-browser
```

## См. также

- [Быстрый старт](02-quickstart.ru.md)
- [Конфигурация](03-configuration.ru.md)
- [Провайдеры ИИ](04-providers.ru.md)
