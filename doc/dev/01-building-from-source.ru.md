# Сборка Octomind из исходников (Rust)

Соберите Octomind из исходников на Rust и подготовьте локальные проверки для вклада в код, включая сборки под отдельные
платформы. Это руководство для контрибьюторов, которым нужен бинарник для разработки.

## Требования

- **Rust** 1.95+ ([rustup.rs](https://rustup.rs))
- **Git**
- **Тулчейн C/C++** (для нативных зависимостей)
  - Linux: `build-essential` / `gcc`
  - macOS: Xcode Command Line Tools (`xcode-select --install`)
- **Компилятор Protocol Buffers (`protoc`)**, **ripgrep** и **ast-grep** для тестового окружения CI.

`Cargo.toml` объявляет минимальной версией Rust 1.95; тестовая матрица CI в репозитории использует 1.99.1, а на Linux
ещё beta и nightly. Перед сборкой проверьте инструменты:

```bash
rustc --version
cargo --version
protoc --version
rg --version
ast-grep --version
```

О настройке нативных библиотек для тестов см. [Типичные проблемы сборки](#типичные-проблемы-сборки).

## Сборка

```bash
git clone https://github.com/muvon/octomind.git
cd octomind

# Debug build
cargo build

# Release build (optimized)
cargo build --release

# Binary location
./target/release/octomind --version
```

Две возможности Cargo (обе включены по умолчанию) добавляют код со своими зависимостями:

| Feature | Что добавляет |
|---------|---------------|
| `tui` | Интерактивную терминальную сессию: редактор строки, подсветку markdown и кода, предпросмотр изображений, буфер обмена |
| `server` | WebSocket-сервер (`octomind server`) |

Релизные сборки — это `cargo build --release` (полная), `--no-default-features` (headless) и
`--no-default-features --features server` (сервер); `.github/scripts/build-release-variants.sh` собирает все три для одной целевой платформы.
Любая сборка сохраняет `run`, `workflow`, `acp` и `compact`, потому что сессии запускают их как дочерние процессы бинарника.
CI запускает clippy для каждого набора возможностей, поэтому проверьте тот, которого касается ваше изменение:

```bash
cargo clippy --all-targets --no-default-features -- -D warnings
cargo clippy --all-targets --no-default-features --features server -- -D warnings
cargo clippy --all-targets --no-default-features --features tui -- -D warnings
```

## Стиль кода

Настройте редактор по `rustfmt.toml` и `.editorconfig`. Часть этих правил обеспечивают хуки форматирования и пробельных
символов; перечисленные хуки не проверяют заголовки с авторскими правами и не все настройки редактора.

- **Табы, а не пробелы** — `rustfmt.toml` задаёт `hard_tabs = true`.
- **Окончания строк LF, UTF-8, перевод строки в конце файла, предел 120 столбцов** — определено в `.editorconfig`.
- **Заголовок авторских прав Apache 2.0** — каждый новый файл `.rs` должен начинаться со стандартного заголовка
  лицензии Apache (точный блок см. в `CONTRIBUTING.md`).

Запуск `cargo fmt --all` перед коммитом сам приведёт форматирование в порядок. Тела модульных тестов держите в соседних
файлах `*_tests.rs`, как требует `AGENTS.md`.

## Рабочий процесс разработки

Используйте флаги, объявленные в `.pre-commit-config.yaml`. Флаги `--all-targets --all-features` заставляют clippy и check
охватывать тесты, примеры и код за feature-флагами — без них вы запускаете более слабую проверку, чем хуки.

```bash
# Check compilation (matches the hook)
cargo check --all-targets --all-features

# Run clippy (linting; warnings treated as errors)
cargo clippy --all-targets --all-features -- -D warnings

# Format code (matches the fmt hook args)
cargo fmt --all

# Run tests
cargo test

# Run a specific test
cargo test directories::tests::test_config_file_path
```

### Цели Make

`Makefile` оборачивает эти команды и добавляет помощники для кросс-платформенной сборки. Он также экспортирует
`RUSTFLAGS=-C target-feature=+crt-static`, поэтому сборка через Make может отличаться от прямой сборки через Cargo. Самые
полезные цели для сборки из исходников:

| Цель | Действие |
|------|----------|
| `make build` | Релизная сборка для текущей платформы (`cargo build --release`) |
| `make quick` | Debug-сборка (`cargo build`) |
| `make fmt` | Форматирование кода (`cargo fmt --all`) |
| `make fmt-check` | Проверка форматирования без изменения файлов |
| `make clippy` | `cargo clippy --all-targets --all-features -- -D warnings` |
| `make test` | Запуск тестов (`cargo test --release`) |
| `make dev` | Проверка перед пушем: `fmt-check`, `check`, Clippy на всех четырёх наборах возможностей и debug-тесты. Файлы не меняет |
| `make pre-commit` | Запуск всех pre-commit-хуков для всех файлов |
| `make pre-commit-install` | Установка Git-хука pre-commit |
| `make install` | Релизная сборка и копирование бинарника в `/usr/local/bin` (использует `sudo`) |
| `make install-completions` | Установка автодополнений для оболочки |
| `make audit` | Запуск `cargo audit` (нужен `cargo-audit`) |

```bash
make help
make quick
make fmt-check
```

## Pre-commit-хуки

Pre-commit-хуки следят за качеством перед каждым коммитом. Установка **обязательна** и делается для каждого клона: хук не
коммитится в репозиторий, поэтому `.git/hooks/pre-commit` не существует, пока вы его не установите. Сразу после
`git clone` хуки не запускаются.

```bash
# Install pre-commit (if not installed)
pip install pre-commit

# Install hooks (or: make pre-commit-install)
pre-commit install
```

### Выполняемые проверки

| Проверка | Описание |
|----------|----------|
| `cargo fmt` | Форматирование Rust (`--all`) |
| `cargo clippy` | Линтинг, предупреждения как ошибки (`--all-targets --all-features -- -D warnings`) |
| `cargo check` | Компиляция (`--all-targets --all-features`) |
| `check-merge-conflict` | Нет маркеров конфликта слияния |
| `check-toml` | Корректные файлы TOML |
| `check-yaml` | Корректные файлы YAML |
| `check-added-large-files` | Нет файлов > 1000 KB (~1 MB) |
| `trailing-whitespace` | Нет пробелов в конце строк |
| `end-of-file-fixer` | Файлы заканчиваются переводом строки |

### Запуск вручную

```bash
# Run all hooks
make pre-commit

# Or directly
pre-commit run --all-files
```

## Кросс-компиляция

`Makefile` определяет шесть целей сборки и запрашивает статическую линковку CRT через
[`cross`](https://github.com/cross-rs/cross):

- `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`
- `aarch64-unknown-linux-gnu`, `aarch64-unknown-linux-musl`
- `x86_64-pc-windows-gnu`
- `aarch64-apple-darwin` (собирается нативно только на macOS-хостах)

```bash
# Install Rust targets, cross, and audit tooling
make setup

# Generate Cross.toml (cross-compilation config)
make cross-config

# Build everything (Linux + Windows + macOS-on-macOS)
make build-all

# Or build a single platform group
make build-linux
make build-windows
make build-macos      # macOS host only

# Package release archives into dist/
make dist
```

Цели для Linux и Windows собираются внутри контейнеров `cross` (Docker или Podman, задаётся через
`CROSS_CONTAINER_ENGINE`). Цели для macOS компилируются нативно и требуют macOS-хоста.

## Типичные проблемы сборки

### Тесты не линкуются с ONNX Runtime

Задача CI для Linux x86-64 скачивает ONNX Runtime 1.24.2 и указывает в `ORT_LIB_LOCATION` на его статическую библиотеку.
Чтобы воспроизвести эту настройку в оболочке Bash:

```bash
ort_workdir=$(mktemp -d)
ort_asset=onnxruntime-linux-x64-static_lib-1.24.2-glibc2_17
curl -fL "https://github.com/csukuangfj/onnxruntime-libs/releases/download/v1.24.2/${ort_asset}.zip" \
  -o "$ort_workdir/ort.zip"
unzip -q "$ort_workdir/ort.zip" -d "$ort_workdir"
export ORT_LIB_LOCATION="$ort_workdir/$ort_asset/lib"
cargo test --verbose
```

Для Windows MSVC CI использует флаги динамического CRT, чтобы соответствовать скачанным библиотекам ONNX. Выполните
следующее из Bash с тулчейном MSVC; это отличается от цели Makefile для Windows GNU:

```bash
RUSTFLAGS='-C target-feature=-crt-static' CXXFLAGS_x86_64_pc_windows_msvc=-MD cargo test --verbose
```

Smoke-тесты эмбеддингов при первом запуске могут скачивать веса моделей. Рабочий процесс CI кэширует эти веса отдельно от
`target/`; пути кэша для платформ и точную настройку см. в [ci.yml](../../.github/workflows/ci.yml).

### Какой бинарник или конфигурацию я использую?

Указывайте путь к бинарнику явно, чтобы не запустить более старый установленный релиз. `OCTOMIND_DATA_DIR` выбирает
отдельный корень данных, включая конфигурацию, сессии и записи обучения:

```bash
./target/debug/octomind --version
OCTOMIND_DATA_DIR="$PWD/target/octomind-dev-data" ./target/debug/octomind config --show
```

## Оптимизации релизной сборки

Раздел `[profile.release]` в `Cargo.toml` применяется к `cargo build --release` выше:

- LTO включён (оптимизация на этапе линковки)
- Одна единица кодогенерации (`codegen-units = 1`)
- `opt-level = "s"` (оптимизация по размеру с сохранением векторизации)
- `panic = "abort"` (бинарник меньше)
- Удаление символов (`strip = true`)
- `overflow-checks = false` (отключены в релизе)

## Справка по платформам

- **Linux**: поддержка песочницы Landlock (ядро 5.13+); применение зависит от поддержки в ядре
- **macOS**: поддержка песочницы Seatbelt
- **Windows**: каталог данных по умолчанию — `%LOCALAPPDATA%/octomind`

Эти бэкенды песочницы выбираются, когда песочница включена, например:

```bash
./target/debug/octomind run --sandbox
```

## См. также

- [Архитектура](02-architecture.ru.md)
- [Разработка MCP-серверов](03-mcp-server-development.ru.md)
- [Участие в разработке](../../CONTRIBUTING.md)
- [Справочник по конфигурации](../reference/03-config-reference.ru.md)
