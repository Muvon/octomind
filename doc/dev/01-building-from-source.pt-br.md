# Compilar o Octomind a partir do código-fonte (Rust)

Compile o Octomind a partir do código-fonte em Rust e prepare as verificações locais usadas ao contribuir com mudanças,
incluindo builds por plataforma. Este guia é para quem contribui e precisa de um binário de desenvolvimento.

## Pré-requisitos

- **Rust** 1.95+ ([rustup.rs](https://rustup.rs))
- **Git**
- **Toolchain C/C++** (para dependências nativas)
  - Linux: `build-essential` / `gcc`
  - macOS: Xcode Command Line Tools (`xcode-select --install`)
- **Compilador de Protocol Buffers (`protoc`)** no PATH para os builds
- **ripgrep (`rg`)** e **ast-grep** no PATH para testes que executam esses comandos

O `Cargo.toml` declara o Rust 1.95 como mínimo. Verifique suas ferramentas antes de compilar:

```bash
rustc --version
cargo --version
protoc --version
rg --version
ast-grep --version
```

Para configurar as bibliotecas nativas de teste, veja [Problemas comuns de build](#problemas-comuns-de-build).

## Build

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

Duas features do Cargo, ambas ativas por padrão, adicionam código que precisa de dependências próprias:

| Feature | Adiciona |
|---------|------|
| `tui` | A sessão interativa de terminal: editor de linha, destaque de markdown e código, prévias de imagem, área de transferência |
| `server` | O servidor WebSocket (`octomind server`) |

Os builds de release são `cargo build --release` (completo), `--no-default-features` (headless) e
`--no-default-features --features server` (servidor); `.github/scripts/build-release-variants.sh` compila os três para um alvo.
Todo build mantém `run`, `workflow`, `acp` e `compact`, porque as sessões os iniciam como processos filhos do binário.
O CI roda o clippy em cada conjunto de features, então verifique o que sua mudança afeta:

```bash
cargo clippy --all-targets --no-default-features -- -D warnings
cargo clippy --all-targets --no-default-features --features server -- -D warnings
cargo clippy --all-targets --no-default-features --features tui -- -D warnings
```

## Estilo de código

Configure seu editor a partir de `rustfmt.toml` e `.editorconfig`. Hooks de formatação e de espaços em branco aplicam parte dessa
política; os hooks listados não validam cabeçalhos de copyright nem todas as configurações de editor.

- **Tabs, não espaços** — `rustfmt.toml` define `hard_tabs = true`.
- **Fim de linha LF, UTF-8, nova linha final, limite de 120 colunas** — definido em `.editorconfig`.
- **Cabeçalho de copyright Apache 2.0** — todo arquivo `.rs` novo precisa começar com o
  cabeçalho padrão da Apache License (veja o bloco exato em `CONTRIBUTING.md`).

Rodar `cargo fmt --all` antes do commit cuida da formatação automaticamente. Mantenha o corpo dos testes unitários em arquivos
`*_tests.rs` vizinhos, como exige o `AGENTS.md`.

## Fluxo de desenvolvimento

Use as flags declaradas em `.pre-commit-config.yaml`. As flags `--all-targets --all-features` fazem o clippy e o check
cobrirem testes, exemplos e código atrás de features — sem elas, sua verificação é mais fraca que a dos hooks.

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

### Alvos do Make

O `Makefile` envolve esses comandos e adiciona auxiliares de build multiplataforma. Ele também exporta `RUSTFLAGS=-C
target-feature=+crt-static`, então um build pelo Make pode diferir de um build direto pelo Cargo. Os alvos mais úteis para compilar
a partir do código-fonte:

| Alvo | Ação |
|--------|--------|
| `make build` | Build de release para a plataforma atual (`cargo build --release`) |
| `make quick` | Build de debug (`cargo build`) |
| `make fmt` | Formata o código (`cargo fmt --all`) |
| `make fmt-check` | Verifica a formatação sem modificar arquivos |
| `make clippy` | `cargo clippy --all-targets --all-features -- -D warnings` |
| `make test` | Roda os testes (`cargo test --release`) |
| `make dev` | Barreira antes de um push: `fmt-check`, `check`, Clippy nos quatro conjuntos de features e testes em debug. Não altera nenhum arquivo |
| `make pre-commit` | Roda todos os hooks de pre-commit em todos os arquivos |
| `make pre-commit-install` | Instala o hook de pre-commit do Git |
| `make install` | Compila em release e copia o binário para `/usr/local/bin` (usa `sudo`) |
| `make install-completions` | Instala o autocompletar do shell |
| `make audit` | Roda `cargo audit` (exige `cargo-audit`) |

```bash
make help
make quick
make fmt-check
```

## Hooks de pre-commit

Hooks de pre-commit garantem a qualidade antes de cada commit. A instalação é **obrigatória** e por clone: o hook não é
commitado no repositório, então `.git/hooks/pre-commit` não existe até você instalá-lo. Os hooks não rodam sozinhos
depois do `git clone`.

```bash
# Install pre-commit (if not installed)
pip install pre-commit

# Install hooks (or: make pre-commit-install)
pre-commit install
```

### Verificações feitas

| Verificação | Descrição |
|-------|-------------|
| `cargo fmt` | Formatação Rust (`--all`) |
| `cargo clippy` | Lint, avisos como erros (`--all-targets --all-features -- -D warnings`) |
| `cargo check` | Compilação (`--all-targets --all-features`) |
| `check-merge-conflict` | Sem marcadores de conflito de merge |
| `check-toml` | Arquivos TOML válidos |
| `check-yaml` | Arquivos YAML válidos |
| `check-added-large-files` | Nenhum arquivo > 1000 KB (~1 MB) |
| `trailing-whitespace` | Sem espaços no fim das linhas |
| `end-of-file-fixer` | Arquivos terminam com nova linha |

### Execução manual

```bash
# Run all hooks
make pre-commit

# Or directly
pre-commit run --all-files
```

## Compilação cruzada

O `Makefile` define seis alvos de build e pede linkagem estática do CRT usando o
[`cross`](https://github.com/cross-rs/cross):

- `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`
- `aarch64-unknown-linux-gnu`, `aarch64-unknown-linux-musl`
- `x86_64-pc-windows-gnu`
- `aarch64-apple-darwin` (compilado nativamente só em hosts macOS)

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

Os alvos Linux e Windows são compilados dentro de contêineres do `cross` (Docker ou Podman, definido por `CROSS_CONTAINER_ENGINE`). Os alvos
macOS compilam nativamente e exigem um host macOS.

## Problemas comuns de build

### Testes falham ao linkar o ONNX Runtime

O job de CI Linux x86-64 baixa o ONNX Runtime 1.24.2 e aponta `ORT_LIB_LOCATION` para a biblioteca estática. Para reproduzir
essa configuração em um shell Bash:

```bash
ort_workdir=$(mktemp -d)
ort_asset=onnxruntime-linux-x64-static_lib-1.24.2-glibc2_17
curl -fL "https://github.com/csukuangfj/onnxruntime-libs/releases/download/v1.24.2/${ort_asset}.zip" \
  -o "$ort_workdir/ort.zip"
unzip -q "$ort_workdir/ort.zip" -d "$ort_workdir"
export ORT_LIB_LOCATION="$ort_workdir/$ort_asset/lib"
cargo test --verbose
```

No Windows MSVC, o CI usa flags de CRT dinâmico para combinar com as bibliotecas ONNX baixadas. Rode o seguinte no Bash com o
toolchain MSVC; é diferente do alvo Windows GNU do Makefile:

```bash
RUSTFLAGS='-C target-feature=-crt-static' CXXFLAGS_x86_64_pc_windows_msvc=-MD cargo test --verbose
```

Windows e macOS podem usar os pré-compilados do ONNX Runtime quando `ORT_LIB_LOCATION` não está definido. Builds Linux musl não
podem usar esses pré-compilados nem o pacote glibc acima: o [job musl do CI](../../.github/workflows/ci.yml) e o
[workflow de release](../../.github/workflows/release.yml) linkam uma biblioteca estática específica para musl no Alpine. Os
[benchmarks no Debian](../../bench/README.md), por outro lado, usam um build glibc.

Os testes de smoke de embedding podem baixar `muvon/octomind-embed` (cerca de 130 MB) no primeiro uso. O workflow de CI guarda
esses pesos em cache separado de `target/`; veja [ci.yml](../../.github/workflows/ci.yml) para os caminhos de cache de cada plataforma.

### Qual binário ou configuração estou usando?

Use o caminho explícito do binário para evitar uma versão instalada antiga. `OCTOMIND_DATA_DIR` seleciona uma raiz de dados separada,
incluindo configuração, sessões e registros de aprendizado:

```bash
./target/debug/octomind --version
OCTOMIND_DATA_DIR="$PWD/target/octomind-dev-data" ./target/debug/octomind config --show
```

## Otimizações do build de release

A seção `[profile.release]` do `Cargo.toml` vale para o `cargo build --release` acima:

- LTO ativado (otimização em tempo de linkagem)
- Uma única unidade de codegen (`codegen-units = 1`)
- `opt-level = "s"` (otimiza o tamanho mantendo a vetorização)
- `panic = "abort"` (binário menor)
- Remoção de símbolos (`strip = true`)
- `overflow-checks = false` (desativado em release)

## Referência por plataforma

- **Linux**: suporte a sandbox Landlock (kernel 5.13+); a aplicação depende do suporte do kernel
- **macOS**: suporte a sandbox Seatbelt
- **Windows**: `%LOCALAPPDATA%/octomind` é o diretório de dados padrão

Esses backends de sandbox são escolhidos quando o sandboxing está ativado, por exemplo:

```bash
./target/debug/octomind run --sandbox
```

## Veja também

- [Arquitetura](02-architecture.pt-br.md)
- [Desenvolvimento de servidores MCP](03-mcp-server-development.pt-br.md)
- [Contribuindo](../../CONTRIBUTING.md)
- [Referência de configuração](../reference/03-config-reference.pt-br.md)
