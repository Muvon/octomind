# Octomind aus dem Quellcode bauen (Rust)

Baue Octomind in Rust aus dem Quellcode und richte die lokalen Prüfungen für Beiträge ein, einschließlich
plattformspezifischer Builds. Diese Anleitung ist für Mitwirkende, die eine Entwicklungs-Binary brauchen.

## Voraussetzungen

- **Rust** 1.95+ ([rustup.rs](https://rustup.rs))
- **Git**
- **C/C++-Toolchain** (für native Abhängigkeiten)
  - Linux: `build-essential` / `gcc`
  - macOS: Xcode Command Line Tools (`xcode-select --install`)
- **Protocol-Buffers-Compiler (`protoc`)** im PATH für Builds
- **ripgrep (`rg`)** und **ast-grep** im PATH für Tests, die diese Befehle starten

`Cargo.toml` nennt Rust 1.95 als Minimum. Prüfe deine Tools vor dem Bauen:

```bash
rustc --version
cargo --version
protoc --version
rg --version
ast-grep --version
```

Zur Einrichtung der nativen Testbibliothek siehe [Häufige Build-Probleme](#häufige-build-probleme).

## Bauen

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

Zwei Cargo-Features, beide standardmäßig an, ergänzen Code mit eigenen Abhängigkeiten:

| Feature | Ergänzt |
|---------|------|
| `tui` | Die interaktive Terminalsitzung: Zeileneditor, Markdown- und Code-Hervorhebung, Bildvorschauen, Zwischenablage |
| `server` | Den WebSocket-Server (`octomind server`) |

Die Release-Builds sind `cargo build --release` (voll), `--no-default-features` (headless) und
`--no-default-features --features server` (Server); `.github/scripts/build-release-variants.sh` baut alle drei für ein Ziel.
Jeder Build behält `run`, `workflow`, `acp` und `compact`, weil Sitzungen sie als Kindprozesse der Binary starten.
CI führt clippy für jede Feature-Menge aus, prüfe also die, die deine Änderung berührt:

```bash
cargo clippy --all-targets --no-default-features -- -D warnings
cargo clippy --all-targets --no-default-features --features server -- -D warnings
cargo clippy --all-targets --no-default-features --features tui -- -D warnings
```

## Code-Stil

Konfiguriere deinen Editor nach `rustfmt.toml` und `.editorconfig`. Formatierungs- und Whitespace-Hooks setzen einen Teil
dieser Regeln durch; die genannten Hooks prüfen weder Copyright-Header noch jede Editor-Einstellung.

- **Tabs, keine Leerzeichen** — `rustfmt.toml` setzt `hard_tabs = true`.
- **LF-Zeilenenden, UTF-8, abschließender Zeilenumbruch, Limit 120 Spalten** — in `.editorconfig` festgelegt.
- **Apache-2.0-Copyright-Header** — jede neue `.rs`-Datei muss mit dem Standard-Header der Apache-Lizenz beginnen (der
  genaue Block steht in `CONTRIBUTING.md`).

`cargo fmt --all` vor dem Commit erledigt die Formatierung automatisch. Halte die Rümpfe der Unit-Tests in
Geschwisterdateien `*_tests.rs`, wie `AGENTS.md` es verlangt.

## Entwicklungsablauf

Nutze die in `.pre-commit-config.yaml` deklarierten Flags. Mit `--all-targets --all-features` decken clippy und check auch
Tests, Beispiele und feature-gesteuerten Code ab — ohne sie läuft eine schwächere Prüfung als in den Hooks.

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

### Make-Ziele

Das `Makefile` umhüllt diese Befehle und ergänzt Helfer für plattformübergreifende Builds. Es exportiert außerdem `RUSTFLAGS=-C
target-feature=+crt-static`, ein Make-Build kann also von einem direkten Cargo-Build abweichen. Die nützlichsten Ziele beim
Bauen aus dem Quellcode:

| Ziel | Aktion |
|--------|--------|
| `make build` | Release-Build für die aktuelle Plattform (`cargo build --release`) |
| `make quick` | Debug-Build (`cargo build`) |
| `make fmt` | Code formatieren (`cargo fmt --all`) |
| `make fmt-check` | Formatierung prüfen, ohne Dateien zu ändern |
| `make clippy` | `cargo clippy --all-targets --all-features -- -D warnings` |
| `make test` | Tests ausführen (`cargo test --release`) |
| `make dev` | Schranke vor einem Push: `fmt-check`, `check`, Clippy auf allen vier Feature-Mengen und Debug-Tests. Ändert keine Datei |
| `make pre-commit` | Alle Pre-commit-Hooks auf allen Dateien ausführen |
| `make pre-commit-install` | Den Pre-commit-Git-Hook installieren |
| `make install` | Release bauen und die Binary nach `/usr/local/bin` kopieren (nutzt `sudo`) |
| `make install-completions` | Shell-Vervollständigungen installieren |
| `make audit` | `cargo audit` ausführen (braucht `cargo-audit`) |

```bash
make help
make quick
make fmt-check
```

## Pre-commit-Hooks

Pre-commit-Hooks sichern vor jedem Commit die Qualität. Die Installation ist **erforderlich** und gilt je Klon: der Hook ist
nicht ins Repo committet, `.git/hooks/pre-commit` existiert also erst nach der Installation. Nach `git clone` laufen die
Hooks nicht von selbst.

```bash
# Install pre-commit (if not installed)
pip install pre-commit

# Install hooks (or: make pre-commit-install)
pre-commit install
```

### Ausgeführte Prüfungen

| Prüfung | Beschreibung |
|-------|-------------|
| `cargo fmt` | Rust-Formatierung (`--all`) |
| `cargo clippy` | Linting, Warnungen als Fehler (`--all-targets --all-features -- -D warnings`) |
| `cargo check` | Kompilierung (`--all-targets --all-features`) |
| `check-merge-conflict` | Keine Merge-Konflikt-Marker |
| `check-toml` | Gültige TOML-Dateien |
| `check-yaml` | Gültige YAML-Dateien |
| `check-added-large-files` | Keine Dateien > 1000 KB (~1 MB) |
| `trailing-whitespace` | Kein Whitespace am Zeilenende |
| `end-of-file-fixer` | Dateien enden mit Zeilenumbruch |

### Manuell ausführen

```bash
# Run all hooks
make pre-commit

# Or directly
pre-commit run --all-files
```

## Cross-Kompilierung

Das `Makefile` definiert sechs Build-Ziele und verlangt statisches CRT-Linking mit
[`cross`](https://github.com/cross-rs/cross):

- `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`
- `aarch64-unknown-linux-gnu`, `aarch64-unknown-linux-musl`
- `x86_64-pc-windows-gnu`
- `aarch64-apple-darwin` (nur nativ auf macOS-Hosts gebaut)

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

Linux- und Windows-Ziele bauen in `cross`-Containern (Docker oder Podman, gesetzt über `CROSS_CONTAINER_ENGINE`). macOS-Ziele
kompilieren nativ und brauchen einen macOS-Host.

## Häufige Build-Probleme

### Tests scheitern beim Linken der ONNX Runtime

Der CI-Job für Linux x86-64 lädt ONNX Runtime 1.24.2 herunter und zeigt `ORT_LIB_LOCATION` auf ihre statische Bibliothek. So
stellst du diese Einrichtung in einer Bash-Shell nach:

```bash
ort_workdir=$(mktemp -d)
ort_asset=onnxruntime-linux-x64-static_lib-1.24.2-glibc2_17
curl -fL "https://github.com/csukuangfj/onnxruntime-libs/releases/download/v1.24.2/${ort_asset}.zip" \
  -o "$ort_workdir/ort.zip"
unzip -q "$ort_workdir/ort.zip" -d "$ort_workdir"
export ORT_LIB_LOCATION="$ort_workdir/$ort_asset/lib"
cargo test --verbose
```

Für Windows MSVC nutzt CI dynamische CRT-Flags, passend zu den heruntergeladenen ONNX-Bibliotheken. Führe das Folgende in
Bash mit der MSVC-Toolchain aus; das weicht vom Windows-GNU-Ziel des Makefiles ab:

```bash
RUSTFLAGS='-C target-feature=-crt-static' CXXFLAGS_x86_64_pc_windows_msvc=-MD cargo test --verbose
```

Windows und macOS können die vorgebauten ONNX-Runtime-Binaries nutzen, wenn `ORT_LIB_LOCATION` nicht gesetzt ist.
Linux-musl-Builds können weder diese noch das glibc-Archiv oben nutzen: der [CI-musl-Job](../../.github/workflows/ci.yml) und
der [Release-Workflow](../../.github/workflows/release.yml) linken in Alpine ein statisches musl-spezifisches Archiv. Die
[Debian-Benchmarks](../../bench/README.md) nutzen stattdessen einen glibc-Build.

Smoke-Tests für Embeddings können beim ersten Einsatz `muvon/octomind-embed` herunterladen (etwa 130 MB). Der CI-Workflow
cacht diese Gewichte getrennt von `target/`; die Cache-Pfade je Plattform stehen in [ci.yml](../../.github/workflows/ci.yml).

### Welche Binary oder Konfiguration nutze ich?

Nimm den ausdrücklichen Binary-Pfad, um keine ältere installierte Version zu treffen. `OCTOMIND_DATA_DIR` wählt ein eigenes
Datenverzeichnis, einschließlich Konfiguration, Sitzungen und Lerndaten:

```bash
./target/debug/octomind --version
OCTOMIND_DATA_DIR="$PWD/target/octomind-dev-data" ./target/debug/octomind config --show
```

## Optimierungen im Release-Build

Der Abschnitt `[profile.release]` in `Cargo.toml` gilt für `cargo build --release` oben:

- LTO aktiviert (Link-Time-Optimierung)
- Eine Codegen-Einheit (`codegen-units = 1`)
- `opt-level = "s"` (auf Größe optimieren, Vektorisierung bleibt)
- `panic = "abort"` (kleinere Binary)
- Symbole entfernen (`strip = true`)
- `overflow-checks = false` (im Release deaktiviert)

## Plattformreferenz

- **Linux**: Sandbox mit Landlock (Kernel 5.13+); die Durchsetzung hängt von der Kernel-Unterstützung ab
- **macOS**: Sandbox mit Seatbelt
- **Windows**: `%LOCALAPPDATA%/octomind` ist das Standard-Datenverzeichnis

Diese Sandbox-Backends werden gewählt, wenn Sandboxing aktiviert ist, zum Beispiel:

```bash
./target/debug/octomind run --sandbox
```

## Siehe auch

- [Architektur](02-architecture.de.md)
- [MCP-Server-Entwicklung](03-mcp-server-development.de.md)
- [Mitwirken](../../CONTRIBUTING.md)
- [Konfigurationsreferenz](../reference/03-config-reference.de.md)
