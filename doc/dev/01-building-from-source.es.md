# Compilar Octomind desde el código fuente (Rust)

Compila Octomind desde el código fuente en Rust y prepara las comprobaciones locales que se usan al contribuir cambios, incluidas
las compilaciones específicas de plataforma. Esta guía es para contribuidores que necesitan un binario de desarrollo.

## Requisitos previos

- **Rust** 1.95+ ([rustup.rs](https://rustup.rs))
- **Git**
- **Cadena de herramientas C/C++** (para dependencias nativas)
  - Linux: `build-essential` / `gcc`
  - macOS: Xcode Command Line Tools (`xcode-select --install`)
- **Compilador de Protocol Buffers (`protoc`)** en el PATH para compilar
- **ripgrep (`rg`)** y **ast-grep** en el PATH para las pruebas que lanzan estos comandos

`Cargo.toml` declara Rust 1.95 como mínimo. Comprueba tus herramientas antes de compilar:

```bash
rustc --version
cargo --version
protoc --version
rg --version
ast-grep --version
```

Para configurar las bibliotecas nativas de las pruebas, consulta [Problemas comunes de compilación](#common-build-problems).

## Compilar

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

Dos funciones de Cargo, ambas activas por defecto, añaden código que necesita sus propias dependencias:

| Función | Añade |
|---------|------|
| `tui` | La sesión interactiva de terminal: editor de líneas, resaltado de markdown y código, vistas previas de imágenes, portapapeles |
| `server` | El servidor WebSocket (`octomind server`) |

Las compilaciones de versión son `cargo build --release` (completa), `--no-default-features` (sin interfaz) y
`--no-default-features --features server` (servidor); `.github/scripts/build-release-variants.sh` compila las tres para un objetivo.
Toda compilación conserva `run`, `workflow`, `acp` y `compact`, porque las sesiones los lanzan como procesos hijos del binario.
La CI ejecuta clippy en cada conjunto de funciones, así que comprueba el que toque tu cambio:

```bash
cargo clippy --all-targets --no-default-features -- -D warnings
cargo clippy --all-targets --no-default-features --features server -- -D warnings
cargo clippy --all-targets --no-default-features --features tui -- -D warnings
```

## Estilo de código

Configura tu editor a partir de `rustfmt.toml` y `.editorconfig`. Los hooks de formato y espacios aplican parte de esta
política; los hooks listados no validan las cabeceras de copyright ni todos los ajustes del editor.

- **Tabuladores, no espacios**: `rustfmt.toml` define `hard_tabs = true`.
- **Finales de línea LF, UTF-8, salto final y límite de 120 columnas**: definidos en `.editorconfig`.
- **Cabecera de copyright Apache 2.0**: todo archivo `.rs` nuevo debe empezar con la
  cabecera estándar de la licencia Apache (consulta `CONTRIBUTING.md` para el bloque exacto).

Ejecutar `cargo fmt --all` antes de hacer commit resuelve el formato automáticamente. Mantén los cuerpos de las pruebas unitarias en
archivos hermanos `*_tests.rs`, como exige `AGENTS.md`.

## Flujo de desarrollo

Usa las opciones declaradas en `.pre-commit-config.yaml`. Las opciones `--all-targets --all-features` hacen que clippy y check
cubran pruebas, ejemplos y código condicionado a funciones; sin ellas ejecutas una comprobación más débil que la de los hooks.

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

### Objetivos de Make

El `Makefile` envuelve estos comandos y añade ayudas para compilar en varias plataformas. También exporta `RUSTFLAGS=-C
target-feature=+crt-static`, así que una compilación con Make puede diferir de una directa con Cargo. Los objetivos más útiles para compilar
desde el código fuente:

| Objetivo | Acción |
|--------|--------|
| `make build` | Compilación de versión para la plataforma actual (`cargo build --release`) |
| `make quick` | Compilación de depuración (`cargo build`) |
| `make fmt` | Formatea el código (`cargo fmt --all`) |
| `make fmt-check` | Comprueba el formato sin modificar archivos |
| `make clippy` | `cargo clippy --all-targets --all-features -- -D warnings` |
| `make test` | Ejecuta las pruebas (`cargo test --release`) |
| `make dev` | Control previo a un push: `fmt-check`, `check`, Clippy en los cuatro conjuntos de funciones y pruebas de depuración. No cambia ningún archivo |
| `make pre-commit` | Ejecuta todos los hooks de pre-commit sobre todos los archivos |
| `make pre-commit-install` | Instala el hook de Git de pre-commit |
| `make install` | Compila la versión y copia el binario a `/usr/local/bin` (usa `sudo`) |
| `make install-completions` | Instala el autocompletado del shell |
| `make audit` | Ejecuta `cargo audit` (requiere `cargo-audit`) |

```bash
make help
make quick
make fmt-check
```

## Hooks de pre-commit

Los hooks de pre-commit imponen calidad antes de cada commit. Instalarlos es **obligatorio** y va por clon: el hook no se
guarda en el repositorio, así que `.git/hooks/pre-commit` no existe hasta que lo instales. Los hooks no se ejecutan sin más
tras `git clone`.

```bash
# Install pre-commit (if not installed)
pip install pre-commit

# Install hooks (or: make pre-commit-install)
pre-commit install
```

### Comprobaciones

| Comprobación | Descripción |
|-------|-------------|
| `cargo fmt` | Formato de Rust (`--all`) |
| `cargo clippy` | Análisis, los avisos son errores (`--all-targets --all-features -- -D warnings`) |
| `cargo check` | Compilación (`--all-targets --all-features`) |
| `check-merge-conflict` | Sin marcadores de conflicto de fusión |
| `check-toml` | Archivos TOML válidos |
| `check-yaml` | Archivos YAML válidos |
| `check-added-large-files` | Ningún archivo > 1000 KB (~1 MB) |
| `trailing-whitespace` | Sin espacios al final de línea |
| `end-of-file-fixer` | Los archivos terminan con salto de línea |

### Ejecución manual

```bash
# Run all hooks
make pre-commit

# Or directly
pre-commit run --all-files
```

## Compilación cruzada

El `Makefile` define seis objetivos de compilación y pide enlazado estático de la CRT usando
[`cross`](https://github.com/cross-rs/cross):

- `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`
- `aarch64-unknown-linux-gnu`, `aarch64-unknown-linux-musl`
- `x86_64-pc-windows-gnu`
- `aarch64-apple-darwin` (solo se compila de forma nativa en hosts macOS)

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

Los objetivos Linux y Windows se compilan dentro de contenedores `cross` (Docker o Podman, fijado con `CROSS_CONTAINER_ENGINE`). Los objetivos
macOS se compilan de forma nativa y requieren un host macOS.

## Problemas comunes de compilación

### Las pruebas no logran enlazar ONNX Runtime

El trabajo de CI para Linux x86-64 descarga ONNX Runtime 1.24.2 y apunta `ORT_LIB_LOCATION` a su biblioteca estática. Para reproducir
esa configuración en un shell Bash:

```bash
ort_workdir=$(mktemp -d)
ort_asset=onnxruntime-linux-x64-static_lib-1.24.2-glibc2_17
curl -fL "https://github.com/csukuangfj/onnxruntime-libs/releases/download/v1.24.2/${ort_asset}.zip" \
  -o "$ort_workdir/ort.zip"
unzip -q "$ort_workdir/ort.zip" -d "$ort_workdir"
export ORT_LIB_LOCATION="$ort_workdir/$ort_asset/lib"
cargo test --verbose
```

Para Windows MSVC, la CI usa opciones de CRT dinámica para que coincidan con las bibliotecas ONNX descargadas. Ejecuta lo siguiente desde Bash con la
cadena de herramientas MSVC; son distintas del objetivo Windows GNU del Makefile:

```bash
RUSTFLAGS='-C target-feature=-crt-static' CXXFLAGS_x86_64_pc_windows_msvc=-MD cargo test --verbose
```

Windows y macOS pueden usar los binarios precompilados de ONNX Runtime cuando `ORT_LIB_LOCATION` no está definida. Las compilaciones Linux musl no pueden
usar esos binarios ni el archivo glibc de arriba: el [trabajo musl de CI](../../.github/workflows/ci.yml) y el
[flujo de publicación](../../.github/workflows/release.yml) enlazan un archivo estático específico de musl en Alpine. Los
[benchmarks en Debian](../../bench/README.md) usan en su lugar una compilación glibc.

Las pruebas rápidas de embeddings pueden descargar `muvon/octomind-embed` (unos 130 MB) en el primer uso. El flujo de CI guarda
esos pesos en caché aparte de `target/`; consulta [ci.yml](../../.github/workflows/ci.yml) para las rutas de caché de cada plataforma.

### ¿Qué binario o configuración estoy usando?

Usa la ruta explícita del binario para evitar una versión instalada más antigua. `OCTOMIND_DATA_DIR` selecciona una raíz de datos aparte,
incluida la configuración, las sesiones y los registros de aprendizaje:

```bash
./target/debug/octomind --version
OCTOMIND_DATA_DIR="$PWD/target/octomind-dev-data" ./target/debug/octomind config --show
```

## Optimizaciones de la compilación de versión

La sección `[profile.release]` de `Cargo.toml` se aplica al `cargo build --release` de arriba:

- LTO activado (optimización en tiempo de enlazado)
- Una sola unidad de generación de código (`codegen-units = 1`)
- `opt-level = "s"` (optimiza el tamaño conservando la vectorización)
- `panic = "abort"` (binario más pequeño)
- Eliminación de símbolos (`strip = true`)
- `overflow-checks = false` (desactivado en versiones)

## Referencia de plataformas

- **Linux**: compatibilidad con el sandbox Landlock (kernel 5.13+); su aplicación depende del soporte del kernel
- **macOS**: compatibilidad con el sandbox Seatbelt
- **Windows**: `%LOCALAPPDATA%/octomind` es el directorio de datos predeterminado

Estos backends de sandbox se eligen cuando el sandbox está activado, por ejemplo:

```bash
./target/debug/octomind run --sandbox
```

## Ver también

- [Arquitectura](02-architecture.es.md)
- [Desarrollo de servidores MCP](03-mcp-server-development.es.md)
- [Contribuir](../../CONTRIBUTING.md)
- [Referencia de configuración](../reference/03-config-reference.es.md)
