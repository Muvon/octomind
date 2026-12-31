# Octomind installieren: die Open-Source-CLI für den KI-Coding-Agenten

Installiere Octomind, den Open-Source-KI-Coding-Agenten fürs Terminal, und melde dich beim Octomind-Hub an, dem
Standard-Modelldienst. Richte außerdem die Shell-Vervollständigung ein.

## Loslegen

### 1. Binary installieren

```bash
curl -fsSL https://octomind.run/install.sh | bash
```

Der Installer erkennt Betriebssystem und Architektur, lädt das passende GitHub-Release und installiert `octomind` standardmäßig in
`~/.local/bin`. Liegt das Verzeichnis nicht im `PATH`, gibt das Skript den genauen Export für dein Shell-Profil aus.

Unter Windows führe stattdessen in PowerShell aus:

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

`install.ps1` läuft in Windows PowerShell 5.1 und PowerShell 7, braucht keine Administratorrechte, installiert `octomind.exe` in
`%LOCALAPPDATA%\octomind\bin` und fügt das Verzeichnis deinem Nutzer-`PATH` hinzu. Öffne ein neues Terminal, falls andere Shells `octomind` noch
nicht finden.

Der Windows-Build braucht das Microsoft Visual C++ Redistributable, das die meisten Systeme haben; startet `octomind` nicht, verweist der Installer
auf den Download.

### 2. Anmelden

```bash
octomind login
```

Der Befehl zeigt einen Bestätigungscode, öffnet die Bestätigungsseite im Browser und wartet. Kann der Browser nicht öffnen, gibt er die URL aus.
Die abgeschlossene Anmeldung speichert `OCTOHUB_API_KEY` in `<data-dir>/config/.env`, du brauchst für Modelle, die du über den Hub nutzt, also keine
eigenen Zugangsdaten.

### 3. Octomind starten

```bash
octomind
```

`octomind` ohne Unterbefehl startet dieselbe interaktive Sitzung wie `octomind run`. Standardmäßig nutzen sowohl die Sitzung als auch die
Komprimierung (das Verkleinern eines langen Gesprächs) `octohub:auto`. Gibt es keine Konfiguration und sind stdin und stdout Terminals, öffnet der Start vor dem Anlegen die Modelleinrichtung.
Wähle den Hub, nutze deinen eigenen Anbieter oder überspringe, um die Standards zu behalten. Mit `octomind configure` wiederholst du die
Einrichtung später; siehe die [CLI-Referenz](../reference/01-cli-reference.de.md#octomind-configure). Nicht-interaktive Läufe legen Standards ohne
Nachfragen an. Eine neue Konfiguration führt auch das Plugin Besydr, das octomind beim ersten Einsatz herunterlädt und nie von selbst aktualisiert;
siehe [Besydr-Plugin](14-supervisor.de.md). Besydr nutzt zwei eigene Modelle, standardmäßig `octohub:auto`, wofür die Hub-Anmeldung nötig ist. Mit deinem eigenen Anbieter führst du nach der ersten Sitzung `octomind configure` erneut aus, um sie einzurichten.

## Anforderungen und Ziele des Installers

Das Installationsskript braucht eine Unix-artige Shell und `curl`, außerdem `tar` für Unix-Archive bzw. `unzip` für Windows-Archive. Unter Windows
nutze `install.ps1` aus PowerShell; es wählt nach der Systemarchitektur den Build für x86_64 oder ARM64. `install.sh` läuft weiterhin auch aus
Git Bash oder MSYS2. Die Skripte erkennen diese Ziele; das gewählte Release muss das passende Asset enthalten:

| Plattform | Ziel |
|----------|--------|
| Linux x86_64 | `x86_64-unknown-linux-musl` |
| Linux ARM64 | `aarch64-unknown-linux-musl` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| Windows x86_64 | `x86_64-pc-windows-msvc` |
| Windows ARM64 | `aarch64-pc-windows-msvc` |

Mit `OCTOMIND_INSTALL_DIR` wählst du ein anderes Ziel:

```bash
export OCTOMIND_INSTALL_DIR="$HOME/bin"
curl -fsSL https://octomind.run/install.sh | bash
```

## Eigenen API-Schlüssel mitbringen

Die Anmeldung ist optional. Unter [KI-Anbieter](04-providers.de.md#eigene-schlüssel-mitbringen) konfigurierst du Zugangsdaten direkter Anbieter sowie Haupt-
und Komprimierungsmodell.

## Weitere Installationsarten

### Homebrew (macOS)

```bash
brew install muvon/tap/octomind
```

Der [Muvon-Tap](https://github.com/muvon/homebrew-tap) liefert Release-Binaries für Macs mit Apple Silicon. Folge nach der Installation den Schritten
zur Anmeldung und zum Start oben.

### Scoop (Windows)

```powershell
scoop bucket add muvon https://github.com/Muvon/scoop-bucket
scoop install muvon/octomind
```

Der [Muvon-Bucket](https://github.com/Muvon/scoop-bucket) liefert Release-Binaries für x86_64 und ARM64 und wird bei jedem Release aktualisiert.
`scoop update octomind` hebt die Version an.

### Archiv aus GitHub-Releases

Lade das Archiv für dein Ziel von [GitHub Releases](https://github.com/muvon/octomind/releases). Release-Assets folgen diesem Namensschema:

```text
octomind-<version>-<target>.tar.gz
octomind-<version>-<target>.zip
```

Unix-Archive enthalten `octomind`; Windows-Archive `octomind.exe`. Entpacke das Binary und verschiebe es in ein Verzeichnis im `PATH`.

Setze bei einem Unix-Archiv `OCTOMIND_ARCHIVE` auf den Pfad der heruntergeladenen Datei und führe aus:

```bash
tar -xzf "$OCTOMIND_ARCHIVE" octomind
mkdir -p ~/.local/bin
install -m 755 octomind ~/.local/bin/octomind
```

Für ein Windows-ZIP in PowerShell:

```powershell
$env:OCTOMIND_ARCHIVE = "$HOME\Downloads\octomind-<version>-x86_64-pc-windows-msvc.zip"
Expand-Archive $env:OCTOMIND_ARCHIVE -DestinationPath "$env:LOCALAPPDATA\octomind\bin" -Force
```

Füge dann das Verzeichnis deinem Nutzer-`PATH` hinzu.

### Builds ohne Terminal-Oberfläche

Jedes Release bringt drei Builds je Ziel. Installer, Homebrew und Scoop installieren den vollen Build; die anderen zwei sind für Server, Container
und CI, wo niemand am Terminal tippt:

| Archiv | Was das Binary kann |
|---------|------------------------|
| `octomind-<version>-<target>` | Alles: interaktive Sitzung, `run --format`, Workflows, ACP und `octomind server` |
| `octomind-headless-<version>-<target>` | `run --format plain` oder `--format jsonl`, Workflows und ACP; keine interaktive Sitzung, kein WebSocket-Server |
| `octomind-server-<version>-<target>` | Der Headless-Build plus `octomind server` |

Headless- und Server-Build lassen Zeileneditor, Markdown- und Code-Hervorhebung, Bildvorschau und Zwischenablage weg. Am Terminal ohne `--format`
gestartet, beenden sie sich und verlangen es. Ein Unterbefehl, den ein Build nicht enthält, etwa `server` im Headless-Build, wird als unbekannt
abgelehnt. Jedes Archiv enthält ein Binary namens `octomind`.

### Cargo

```bash
cargo install octomind
```

Das baut Octomind aus dem Quellcode und braucht Rust 1.95 oder neuer. Die Entwicklungseinrichtung des Repositorys steht unter
[Aus dem Quellcode bauen](../dev/01-building-from-source.de.md).

Um die Headless- oder Server-Variante aus dem Quellcode zu bauen:

```bash
cargo install octomind --no-default-features                    # headless
cargo install octomind --no-default-features --features server  # server
```

## Automatisierte Installation

Beide Installer akzeptieren diese Umgebungsvariablen:

| Variable | Zweck |
|----------|---------|
| `GITHUB_TOKEN` | GitHub-API-Anfragen authentifizieren |
| `GH_TOKEN` | Alternative Variable für das GitHub-Token |
| `OCTOMIND_INSTALL_DIR` | Zielverzeichnis überschreiben |
| `OCTOMIND_VERSION` | Eine bestimmte Release-Version installieren |

An das gepipte Skript übergebene Flags überschreiben die Umgebungswerte:

```bash
curl -fsSL https://octomind.run/install.sh | \
  bash -s -- --target aarch64-apple-darwin --install-dir "$HOME/.local/bin"
```

Um ein Release festzulegen, setze `OCTOMIND_VERSION` auf sein exaktes Release-Tag und führe aus:

```bash
curl -fsSL https://octomind.run/install.sh | bash -s -- --version "$OCTOMIND_VERSION"
```

`install.ps1` nimmt keine Flags; setze die Variablen vor dem Start in PowerShell:

```powershell
$env:OCTOMIND_VERSION = "<tag>"
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

## Shell-Vervollständigung

Erzeuge ein Vervollständigungsskript für eine unterstützte Shell:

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

Füge für Zsh `~/.zfunc` zu `fpath` hinzu und initialisiere die Vervollständigung in der Shell-Konfiguration:

```bash
fpath=(~/.zfunc $fpath)
autoload -Uz compinit && compinit
```

## Installation prüfen

```bash
octomind --version
octomind config --show
```

## Fehlerbehebung

Findet deine Shell die Standardinstallation nicht, füge sie dem Pfad der aktuellen Shell hinzu:

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

Gib auf einem Rechner ohne Browser die Bestätigungs-URL ausdrücklich aus. Um eine bestehende Anmeldung zu ersetzen, nutze `--force`:

```bash
octomind login --no-browser
octomind login --force --no-browser
```

## Siehe auch

- [Schnellstart](02-quickstart.de.md)
- [Konfiguration](03-configuration.de.md)
- [KI-Anbieter](04-providers.de.md)
