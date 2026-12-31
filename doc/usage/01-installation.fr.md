# Installer Octomind : agent de code IA open source en CLI

Installez Octomind, agent de code IA open source pour le terminal, et connectez-vous au hub Octomind, le service de modèles
par défaut. Activez aussi les complétions shell.

## Pour commencer

### 1. Installer le binaire

```bash
curl -fsSL https://octomind.run/install.sh | bash
```

L’installateur détecte le système et l’architecture, télécharge la version GitHub correspondante et installe `octomind` dans
`~/.local/bin` par défaut. Si ce répertoire n’est pas dans `PATH`, le script affiche l’export exact à ajouter au profil de votre
shell.

Sous Windows, lancez plutôt ceci dans PowerShell :

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

`install.ps1` fonctionne avec Windows PowerShell 5.1 et PowerShell 7, ne demande aucun droit d’administrateur, installe
`octomind.exe` dans `%LOCALAPPDATA%\octomind\bin` et ajoute ce répertoire au `PATH` de l’utilisateur. Ouvrez un nouveau terminal si
d’autres shells ne trouvent pas encore `octomind`.

Le build Windows exige le redistribuable Microsoft Visual C++, que la plupart des systèmes ont déjà ; si `octomind` ne
démarre pas, l’installateur vous indique le téléchargement.

### 2. Se connecter

```bash
octomind login
```

La commande affiche un code d’approbation, ouvre la page d’approbation dans votre navigateur et attend la confirmation. Si le
navigateur ne peut pas s’ouvrir, elle affiche l’URL. La connexion terminée enregistre `OCTOHUB_API_KEY` dans
`<data-dir>/config/.env`, vous n’avez donc pas besoin d’identifiants séparés pour les modèles utilisés via le hub.

### 3. Démarrer Octomind

```bash
octomind
```

Lancer `octomind` sans sous-commande démarre la même session interactive que `octomind run`. Par défaut, la session comme la
compression (le raccourcissement d’une longue conversation) utilisent `octohub:auto`.
Quand aucune configuration n’existe et que stdin et stdout sont des terminaux, le démarrage ouvre la configuration des modèles avant de la créer. Choisissez le hub,
utilisez votre fournisseur, ou passez pour garder les valeurs par défaut. Lancez `octomind configure` pour refaire la configuration plus tard ; voir la
[référence de la CLI](../reference/01-cli-reference.fr.md#octomind-configure). Les exécutions non interactives créent les valeurs par défaut sans rien demander.
Une nouvelle configuration liste aussi le plugin Besydr, qu’octomind télécharge à la première utilisation et ne met jamais à jour tout seul ; voir
[Plugin Besydr](14-supervisor.fr.md). Besydr utilise deux modèles à lui, `octohub:auto` par défaut, qui demandent la connexion au hub. Avec votre propre fournisseur, relancez `octomind configure` après la première session pour les configurer.

## Prérequis et cibles de l’installateur

Le script d’installation exige un shell de type Unix et `curl`, plus `tar` pour les archives Unix ou `unzip` pour les archives Windows.
Sous Windows, utilisez `install.ps1` depuis PowerShell ; il choisit le build x86_64 ou ARM64 selon l’architecture du système.
`install.sh` fonctionne aussi depuis Git Bash ou MSYS2. Les scripts reconnaissent ces cibles ; la version choisie doit
contenir le fichier correspondant :

| Plateforme | Cible |
|----------|--------|
| Linux x86_64 | `x86_64-unknown-linux-musl` |
| Linux ARM64 | `aarch64-unknown-linux-musl` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| Windows x86_64 | `x86_64-pc-windows-msvc` |
| Windows ARM64 | `aarch64-pc-windows-msvc` |

Définissez `OCTOMIND_INSTALL_DIR` pour choisir une autre destination :

```bash
export OCTOMIND_INSTALL_DIR="$HOME/bin"
curl -fsSL https://octomind.run/install.sh | bash
```

## Apporter votre propre clé d’API

La connexion est optionnelle. Voir [Fournisseurs d’IA](04-providers.fr.md#apporter-vos-propres-clés) pour configurer les identifiants d’un fournisseur direct
et les modèles principal et de compression.

## Autres méthodes d’installation

### Homebrew (macOS)

```bash
brew install muvon/tap/octomind
```

Le [tap Muvon](https://github.com/muvon/homebrew-tap) fournit des binaires de version pour les Mac Apple Silicon.
Après l’installation, suivez les étapes de connexion et de démarrage ci-dessus.

### Scoop (Windows)

```powershell
scoop bucket add muvon https://github.com/Muvon/scoop-bucket
scoop install muvon/octomind
```

Le [bucket Muvon](https://github.com/Muvon/scoop-bucket) fournit des binaires de version pour x86_64 et ARM64 et est
mis à jour à chaque version. `scoop update octomind` le met à niveau.

### Archive de version GitHub

Téléchargez l’archive de votre cible depuis les [versions GitHub](https://github.com/muvon/octomind/releases). Les fichiers de version
suivent ce schéma de nommage :

```text
octomind-<version>-<target>.tar.gz
octomind-<version>-<target>.zip
```

Les archives Unix contiennent `octomind` ; les archives Windows contiennent `octomind.exe`. Extrayez le binaire et déplacez-le dans un répertoire
du `PATH`.

Pour une archive Unix, définissez `OCTOMIND_ARCHIVE` sur le chemin du fichier téléchargé, puis lancez :

```bash
tar -xzf "$OCTOMIND_ARCHIVE" octomind
mkdir -p ~/.local/bin
install -m 755 octomind ~/.local/bin/octomind
```

Pour un ZIP Windows dans PowerShell :

```powershell
$env:OCTOMIND_ARCHIVE = "$HOME\Downloads\octomind-<version>-x86_64-pc-windows-msvc.zip"
Expand-Archive $env:OCTOMIND_ARCHIVE -DestinationPath "$env:LOCALAPPDATA\octomind\bin" -Force
```

Ajoutez ensuite ce répertoire au `PATH` de l’utilisateur.

### Builds sans interface terminal

Chaque version livre trois builds pour chaque cible. Les installateurs, Homebrew et Scoop installent le build complet ; les deux
autres sont pour les serveurs, conteneurs et CI, où personne ne tape au terminal :

| Archive | Ce que le binaire sait faire |
|---------|------------------------|
| `octomind-<version>-<target>` | Tout : la session interactive, `run --format`, les workflows, ACP et `octomind server` |
| `octomind-headless-<version>-<target>` | `run --format plain` ou `--format jsonl`, les workflows et ACP ; ni session interactive ni serveur WebSocket |
| `octomind-server-<version>-<target>` | Le build headless plus `octomind server` |

Les builds headless et server omettent l’éditeur de ligne, la coloration du markdown et du code, les aperçus d’images et l’accès au
presse-papiers. Démarrés dans un terminal sans `--format`, ils quittent en le demandant. Une sous-commande absente d’un build, comme
`server` dans le build headless, est refusée comme inconnue. Chaque archive contient un binaire nommé `octomind`.

### Cargo

```bash
cargo install octomind
```

Ceci compile Octomind depuis les sources et exige Rust 1.95 ou plus récent. Voir [Compiler depuis les
sources](../dev/01-building-from-source.fr.md) pour la mise en place du développement dans le dépôt.

Pour compiler la variante headless ou server depuis les sources :

```bash
cargo install octomind --no-default-features                    # headless
cargo install octomind --no-default-features --features server  # server
```

## Installation automatisée

Les deux installateurs acceptent ces variables d’environnement :

| Variable | Rôle |
|----------|---------|
| `GITHUB_TOKEN` | Authentifie les requêtes à l’API GitHub |
| `GH_TOKEN` | Autre variable de token GitHub |
| `OCTOMIND_INSTALL_DIR` | Remplace le répertoire de destination |
| `OCTOMIND_VERSION` | Installe une version précise |

Les options passées au script en pipe remplacent les valeurs d’environnement correspondantes :

```bash
curl -fsSL https://octomind.run/install.sh | \
  bash -s -- --target aarch64-apple-darwin --install-dir "$HOME/.local/bin"
```

Pour figer une version, définissez `OCTOMIND_VERSION` sur son tag exact et lancez :

```bash
curl -fsSL https://octomind.run/install.sh | bash -s -- --version "$OCTOMIND_VERSION"
```

`install.ps1` ne prend aucune option ; définissez les variables dans PowerShell avant de le lancer :

```powershell
$env:OCTOMIND_VERSION = "<tag>"
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

## Complétions du shell

Générez un script de complétion pour un shell pris en charge :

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

Pour Zsh, ajoutez `~/.zfunc` à `fpath` et initialisez la complétion dans la configuration de votre shell :

```bash
fpath=(~/.zfunc $fpath)
autoload -Uz compinit && compinit
```

## Vérifier l’installation

```bash
octomind --version
octomind config --show
```

## Dépannage

Si votre shell ne trouve pas l’installation par défaut, ajoutez-la au path du shell courant :

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

Sur une machine sans navigateur, affichez explicitement l’URL d’approbation. Pour remplacer une connexion existante, utilisez `--force` :

```bash
octomind login --no-browser
octomind login --force --no-browser
```

## Voir aussi

- [Démarrage rapide](02-quickstart.fr.md)
- [Configuration](03-configuration.fr.md)
- [Fournisseurs d’IA](04-providers.fr.md)
