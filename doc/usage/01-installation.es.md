# Instalar Octomind: CLI de agente de programación con IA de código abierto

Instala Octomind, agente de programación con IA de código abierto para la terminal, e inicia sesión en su hub, el servicio de modelos predeterminado. Después, activa el autocompletado del shell.

## Primeros pasos

### 1. Instala el binario

```bash
curl -fsSL https://octomind.run/install.sh | bash
```

El instalador detecta el sistema operativo y la arquitectura, descarga la versión correspondiente de GitHub e instala `octomind` en
`~/.local/bin` por defecto. Si ese directorio no está en `PATH`, el script imprime el export exacto que añadir a tu perfil de
shell.

En Windows, ejecuta esto en PowerShell:

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

`install.ps1` funciona en Windows PowerShell 5.1 y PowerShell 7, no necesita permisos de administrador, instala
`octomind.exe` en `%LOCALAPPDATA%\octomind\bin` y añade ese directorio a tu `PATH` de usuario. Abre una terminal nueva si
otros shells aún no encuentran `octomind`.

La versión para Windows necesita Microsoft Visual C++ Redistributable, que la mayoría de sistemas ya tienen; si `octomind` no
arranca, el instalador te indica la descarga.

### 2. Inicia sesión

```bash
octomind login
```

El comando muestra un código de aprobación, abre la página de aprobación en el navegador y espera la confirmación. Si el
navegador no puede abrirse, imprime la URL. El acceso completado guarda `OCTOHUB_API_KEY` en
`<data-dir>/config/.env`, así que no necesitas credenciales aparte para los modelos que uses a través del hub.

### 3. Arranca Octomind

```bash
octomind
```

Ejecutar `octomind` sin subcomando inicia la misma sesión interactiva que `octomind run`. Por defecto, tanto la
sesión como la compresión (que acorta una conversación larga) usan `octohub:auto`.
Cuando no existe configuración y stdin y stdout son terminales, el arranque abre la configuración de modelos antes de crearla. Elige el hub,
usa tu propio proveedor o sáltalo para quedarte con los valores predeterminados. Ejecuta `octomind configure` para repetir la configuración más tarde; consulta la
[referencia de la CLI](../reference/01-cli-reference.es.md#octomind-configure). Las ejecuciones no interactivas crean los valores predeterminados sin preguntar.
Una configuración nueva lista además el plugin Besydr, que octomind descarga en el primer uso y nunca actualiza por su cuenta; consulta
[el plugin Besydr](14-supervisor.es.md). Besydr usa dos modelos propios, `octohub:auto` por defecto, que requieren la sesión en el hub. Con tu propio proveedor, ejecuta `octomind configure` de nuevo después de la primera sesión para configurarlos.

## Requisitos y objetivos del instalador

El script de instalación requiere un shell de tipo Unix y `curl`, además de `tar` para archivos Unix o `unzip` para archivos de Windows.
En Windows, usa `install.ps1` desde PowerShell; elige la versión x86_64 o ARM64 según la arquitectura del sistema.
`install.sh` también sigue funcionando desde Git Bash o MSYS2. Los scripts reconocen estos objetivos; la versión elegida debe
incluir el archivo correspondiente:

| Plataforma | Objetivo |
|----------|--------|
| Linux x86_64 | `x86_64-unknown-linux-musl` |
| Linux ARM64 | `aarch64-unknown-linux-musl` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| Windows x86_64 | `x86_64-pc-windows-msvc` |
| Windows ARM64 | `aarch64-pc-windows-msvc` |

Define `OCTOMIND_INSTALL_DIR` para elegir otro destino:

```bash
export OCTOMIND_INSTALL_DIR="$HOME/bin"
curl -fsSL https://octomind.run/install.sh | bash
```

## Usa tu propia clave de API

Iniciar sesión es opcional. Consulta [Proveedores de IA](04-providers.es.md#usa-tus-propias-claves) para configurar credenciales directas de proveedor
y los modelos principal y de compresión.

## Otros métodos de instalación

### Homebrew (macOS)

```bash
brew install muvon/tap/octomind
```

El [tap de Muvon](https://github.com/muvon/homebrew-tap) ofrece binarios para Mac con Apple Silicon.
Tras instalar, sigue los pasos de inicio de sesión y arranque de arriba.

### Scoop (Windows)

```powershell
scoop bucket add muvon https://github.com/Muvon/scoop-bucket
scoop install muvon/octomind
```

El [bucket de Muvon](https://github.com/Muvon/scoop-bucket) ofrece binarios para x86_64 y ARM64 y se
actualiza en cada versión. `scoop update octomind` lo actualiza.

### Archivo de una versión de GitHub

Descarga el archivo de tu objetivo desde [GitHub Releases](https://github.com/muvon/octomind/releases). Los archivos de cada versión
usan este esquema de nombres:

```text
octomind-<version>-<target>.tar.gz
octomind-<version>-<target>.zip
```

Los archivos Unix contienen `octomind`; los de Windows, `octomind.exe`. Extrae el binario y muévelo a un directorio
del `PATH`.

Para un archivo Unix, define `OCTOMIND_ARCHIVE` con la ruta del archivo descargado y ejecuta:

```bash
tar -xzf "$OCTOMIND_ARCHIVE" octomind
mkdir -p ~/.local/bin
install -m 755 octomind ~/.local/bin/octomind
```

Para un ZIP de Windows en PowerShell:

```powershell
$env:OCTOMIND_ARCHIVE = "$HOME\Downloads\octomind-<version>-x86_64-pc-windows-msvc.zip"
Expand-Archive $env:OCTOMIND_ARCHIVE -DestinationPath "$env:LOCALAPPDATA\octomind\bin" -Force
```

Después añade ese directorio a tu `PATH` de usuario.

### Versiones sin interfaz de terminal

Cada versión publica tres compilaciones por objetivo. Los instaladores, Homebrew y Scoop instalan la completa; las otras
dos son para servidores, contenedores y CI, donde nadie escribe en una terminal:

| Archivo | Qué puede hacer el binario |
|---------|------------------------|
| `octomind-<version>-<target>` | Todo: la sesión interactiva, `run --format`, flujos de trabajo, ACP y `octomind server` |
| `octomind-headless-<version>-<target>` | `run --format plain` o `--format jsonl`, flujos y ACP; sin sesión interactiva ni servidor WebSocket |
| `octomind-server-<version>-<target>` | La versión headless más `octomind server` |

Las versiones headless y server no incluyen el editor de línea, el resaltado de markdown y código, las vistas previas de imágenes ni el acceso
al portapapeles. Arrancadas en una terminal sin `--format`, salen y lo piden. Un subcomando que una versión no incluye, como
`server` en la headless, se rechaza como desconocido. Todos los archivos contienen un binario llamado `octomind`.

### Cargo

```bash
cargo install octomind
```

Esto compila Octomind desde el código y requiere Rust 1.95 o posterior. Consulta [Compilar desde el
código](../dev/01-building-from-source.es.md) para el entorno de desarrollo del repositorio.

Para compilar desde el código la variante headless o server:

```bash
cargo install octomind --no-default-features                    # headless
cargo install octomind --no-default-features --features server  # server
```

## Instalación automatizada

Ambos instaladores aceptan estas variables de entorno:

| Variable | Propósito |
|----------|---------|
| `GITHUB_TOKEN` | Autentica las peticiones a la API de GitHub |
| `GH_TOKEN` | Variable alternativa para el token de GitHub |
| `OCTOMIND_INSTALL_DIR` | Sustituye el directorio de destino |
| `OCTOMIND_VERSION` | Instala una versión concreta |

Las opciones pasadas al script por tubería sustituyen los valores de entorno correspondientes:

```bash
curl -fsSL https://octomind.run/install.sh | \
  bash -s -- --target aarch64-apple-darwin --install-dir "$HOME/.local/bin"
```

Para fijar una versión, define `OCTOMIND_VERSION` con su etiqueta exacta y ejecuta:

```bash
curl -fsSL https://octomind.run/install.sh | bash -s -- --version "$OCTOMIND_VERSION"
```

`install.ps1` no admite opciones; define las variables en PowerShell antes de ejecutarlo:

```powershell
$env:OCTOMIND_VERSION = "<tag>"
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

## Autocompletado del shell

Genera un script de autocompletado para un shell admitido:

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

En Zsh, añade `~/.zfunc` a `fpath` e inicializa el autocompletado en la configuración de tu shell:

```bash
fpath=(~/.zfunc $fpath)
autoload -Uz compinit && compinit
```

## Verifica la instalación

```bash
octomind --version
octomind config --show
```

## Solución de problemas

Si tu shell no encuentra la instalación predeterminada, añádela a la ruta del shell actual:

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

En una máquina sin navegador, imprime la URL de aprobación explícitamente. Para sustituir un acceso existente, usa `--force`:

```bash
octomind login --no-browser
octomind login --force --no-browser
```

## Ver también

- [Inicio rápido](02-quickstart.es.md)
- [Configuración](03-configuration.es.md)
- [Proveedores de IA](04-providers.es.md)
