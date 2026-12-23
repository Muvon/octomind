# Compiler Octomind depuis les sources (Rust)

Compilez Octomind depuis les sources en Rust et préparez les contrôles locaux utilisés pour proposer des changements, y compris
les builds propres à une plateforme. Ce guide s’adresse aux contributeurs qui ont besoin d’un binaire de développement.

## Prérequis

- **Rust** 1.95+ ([rustup.rs](https://rustup.rs))
- **Git**
- **Chaîne d’outils C/C++** (pour les dépendances natives)
  - Linux : `build-essential` / `gcc`
  - macOS : Xcode Command Line Tools (`xcode-select --install`)
- **Compilateur Protocol Buffers (`protoc`)** dans le PATH pour les builds
- **ripgrep (`rg`)** et **ast-grep** dans le PATH pour les tests qui lancent ces commandes

`Cargo.toml` déclare Rust 1.95 comme minimum. Vérifiez vos outils avant de compiler :

```bash
rustc --version
cargo --version
protoc --version
rg --version
ast-grep --version
```

Pour la mise en place des bibliothèques natives des tests, voir [Problèmes de build courants](#common-build-problems).

## Compiler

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

Deux features Cargo, activées par défaut, ajoutent du code qui exige ses propres dépendances :

| Feature | Ajoute |
|---------|------|
| `tui` | La session interactive dans le terminal : éditeur de ligne, coloration du markdown et du code, aperçus d’images, presse-papiers |
| `server` | Le serveur WebSocket (`octomind server`) |

Les builds de version sont `cargo build --release` (complet), `--no-default-features` (sans interface) et
`--no-default-features --features server` (serveur) ; `.github/scripts/build-release-variants.sh` construit les trois pour une cible.
Chaque build garde `run`, `workflow`, `acp` et `compact`, car les sessions les lancent comme processus enfants du binaire.
La CI exécute clippy sur chaque jeu de features, vérifiez donc celui que votre changement touche :

```bash
cargo clippy --all-targets --no-default-features -- -D warnings
cargo clippy --all-targets --no-default-features --features server -- -D warnings
cargo clippy --all-targets --no-default-features --features tui -- -D warnings
```

## Style de code

Configurez votre éditeur d’après `rustfmt.toml` et `.editorconfig`. Les hooks de formatage et d’espaces appliquent une partie de cette
politique ; les hooks listés ne valident ni les en-têtes de copyright ni tous les réglages d’éditeur.

- **Des tabulations, pas des espaces** — `rustfmt.toml` fixe `hard_tabs = true`.
- **Fins de ligne LF, UTF-8, saut de ligne final, limite de 120 colonnes** — définis dans `.editorconfig`.
- **En-tête de copyright Apache 2.0** — tout nouveau fichier `.rs` doit commencer par
  l’en-tête standard de la licence Apache (voir `CONTRIBUTING.md` pour le bloc exact).

Lancer `cargo fmt --all` avant de committer gère le formatage automatiquement. Gardez le corps des tests unitaires dans des fichiers
voisins `*_tests.rs`, comme l’exige `AGENTS.md`.

## Cycle de développement

Utilisez les options déclarées dans `.pre-commit-config.yaml`. Avec `--all-targets --all-features`, clippy et check
couvrent les tests, les exemples et le code derrière des features ; sans elles, le contrôle est plus faible que celui des hooks.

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

### Cibles Make

Le `Makefile` enveloppe ces commandes et ajoute des aides au build multiplateforme. Il exporte aussi `RUSTFLAGS=-C
target-feature=+crt-static`, un build Make peut donc différer d’un build Cargo direct. Les cibles les plus utiles pour compiler
depuis les sources :

| Cible | Action |
|--------|--------|
| `make build` | Build de version pour la plateforme courante (`cargo build --release`) |
| `make quick` | Build de débogage (`cargo build`) |
| `make fmt` | Formate le code (`cargo fmt --all`) |
| `make fmt-check` | Vérifie le formatage sans modifier de fichiers |
| `make clippy` | `cargo clippy --all-targets --all-features -- -D warnings` |
| `make test` | Lance les tests (`cargo test --release`) |
| `make dev` | Barrière avant un push : `fmt-check`, `check`, Clippy sur les quatre jeux de features et tests de débogage. Ne modifie aucun fichier |
| `make pre-commit` | Lance tous les hooks pre-commit sur tous les fichiers |
| `make pre-commit-install` | Installe le hook Git pre-commit |
| `make install` | Construit la version et copie le binaire dans `/usr/local/bin` (utilise `sudo`) |
| `make install-completions` | Installe les complétions du shell |
| `make audit` | Lance `cargo audit` (nécessite `cargo-audit`) |

```bash
make help
make quick
make fmt-check
```

## Hooks pre-commit

Les hooks pre-commit imposent la qualité avant chaque commit. Leur installation est **obligatoire** et propre à chaque clone : le hook n’est pas
committé dans le dépôt, `.git/hooks/pre-commit` n’existe donc pas tant que vous ne l’installez pas. Les hooks ne tournent pas d’office
après `git clone`.

```bash
# Install pre-commit (if not installed)
pip install pre-commit

# Install hooks (or: make pre-commit-install)
pre-commit install
```

### Contrôles effectués

| Contrôle | Description |
|-------|-------------|
| `cargo fmt` | Formatage Rust (`--all`) |
| `cargo clippy` | Lint, avertissements traités comme erreurs (`--all-targets --all-features -- -D warnings`) |
| `cargo check` | Compilation (`--all-targets --all-features`) |
| `check-merge-conflict` | Aucun marqueur de conflit de fusion |
| `check-toml` | Fichiers TOML valides |
| `check-yaml` | Fichiers YAML valides |
| `check-added-large-files` | Aucun fichier > 1000 KB (~1 MB) |
| `trailing-whitespace` | Aucun espace en fin de ligne |
| `end-of-file-fixer` | Les fichiers se terminent par un saut de ligne |

### Exécution manuelle

```bash
# Run all hooks
make pre-commit

# Or directly
pre-commit run --all-files
```

## Compilation croisée

Le `Makefile` définit six cibles de build et demande un lien statique du CRT avec
[`cross`](https://github.com/cross-rs/cross) :

- `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`
- `aarch64-unknown-linux-gnu`, `aarch64-unknown-linux-musl`
- `x86_64-pc-windows-gnu`
- `aarch64-apple-darwin` (construite nativement sur les hôtes macOS uniquement)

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

Les cibles Linux et Windows se construisent dans des conteneurs `cross` (Docker ou Podman, réglé par `CROSS_CONTAINER_ENGINE`). Les cibles macOS
se compilent nativement et exigent un hôte macOS.

## Problèmes de build courants

### Les tests échouent à lier ONNX Runtime

Le job CI Linux x86-64 télécharge ONNX Runtime 1.24.2 et pointe `ORT_LIB_LOCATION` vers sa bibliothèque statique. Pour reproduire
cette configuration dans un shell Bash :

```bash
ort_workdir=$(mktemp -d)
ort_asset=onnxruntime-linux-x64-static_lib-1.24.2-glibc2_17
curl -fL "https://github.com/csukuangfj/onnxruntime-libs/releases/download/v1.24.2/${ort_asset}.zip" \
  -o "$ort_workdir/ort.zip"
unzip -q "$ort_workdir/ort.zip" -d "$ort_workdir"
export ORT_LIB_LOCATION="$ort_workdir/$ort_asset/lib"
cargo test --verbose
```

Pour Windows MSVC, la CI utilise des options de CRT dynamique adaptées aux bibliothèques ONNX téléchargées. Lancez ce qui suit depuis Bash avec la
chaîne d’outils MSVC ; elles diffèrent de la cible Windows GNU du Makefile :

```bash
RUSTFLAGS='-C target-feature=-crt-static' CXXFLAGS_x86_64_pc_windows_msvc=-MD cargo test --verbose
```

Windows et macOS peuvent utiliser les binaires précompilés d’ONNX Runtime quand `ORT_LIB_LOCATION` n’est pas défini. Les builds Linux musl ne peuvent
utiliser ni ces binaires ni l’archive glibc ci-dessus : le [job CI musl](../../.github/workflows/ci.yml) et
le [workflow de publication](../../.github/workflows/release.yml) lient une archive statique propre à musl dans Alpine. Les
[benchmarks Debian](../../bench/README.md) utilisent plutôt un build glibc.

Les tests rapides d’embeddings peuvent télécharger `muvon/octomind-embed` (environ 130 MB) à la première utilisation. Le workflow CI met
ces poids en cache à part de `target/` ; voir [ci.yml](../../.github/workflows/ci.yml) pour les chemins de cache par plateforme.

### Quel binaire ou quelle configuration est-ce que j’utilise ?

Utilisez le chemin explicite du binaire pour éviter une ancienne version installée. `OCTOMIND_DATA_DIR` sélectionne une racine de données distincte,
avec la configuration, les sessions et les enregistrements d’apprentissage :

```bash
./target/debug/octomind --version
OCTOMIND_DATA_DIR="$PWD/target/octomind-dev-data" ./target/debug/octomind config --show
```

## Optimisations du build de version

La section `[profile.release]` de `Cargo.toml` s’applique à `cargo build --release` ci-dessus :

- LTO activé (optimisation à l’édition des liens)
- Une seule unité de génération de code (`codegen-units = 1`)
- `opt-level = "s"` (optimise la taille tout en gardant la vectorisation)
- `panic = "abort"` (binaire plus petit)
- Suppression des symboles (`strip = true`)
- `overflow-checks = false` (désactivé en version)

## Référence par plateforme

- **Linux** : bac à sable Landlock (noyau 5.13+) ; son application dépend de la prise en charge du noyau
- **macOS** : bac à sable Seatbelt
- **Windows** : `%LOCALAPPDATA%/octomind` est le répertoire de données par défaut

Ces backends de bac à sable sont sélectionnés quand le sandboxing est activé, par exemple :

```bash
./target/debug/octomind run --sandbox
```

## Voir aussi

- [Architecture](02-architecture.fr.md)
- [Développement de serveurs MCP](03-mcp-server-development.fr.md)
- [Contribuer](../../CONTRIBUTING.md)
- [Référence de configuration](../reference/03-config-reference.fr.md)
