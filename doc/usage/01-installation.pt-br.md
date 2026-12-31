# Instale o Octomind: CLI de agente de código com IA, de código aberto

Instale o Octomind, um agente de código com IA de código aberto para o terminal, e entre no hub do Octomind, o serviço
de modelos padrão. Depois, configure o autocompletar do shell.

## Primeiros passos

### 1. Instale o binário

```bash
curl -fsSL https://octomind.run/install.sh | bash
```

O instalador detecta o SO e a arquitetura atuais, baixa a release correspondente do GitHub e instala o `octomind` em
`~/.local/bin` por padrão. Se esse diretório não estiver no `PATH`, o script imprime o export exato a adicionar ao perfil do
shell.

No Windows, rode isto no PowerShell:

```powershell
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

O `install.ps1` funciona no Windows PowerShell 5.1 e no PowerShell 7, não precisa de direitos de administrador, instala
o `octomind.exe` em `%LOCALAPPDATA%\octomind\bin` e adiciona esse diretório ao `PATH` do usuário. Abra um terminal novo se
outros shells ainda não encontrarem o `octomind`.

O build do Windows precisa do Microsoft Visual C++ Redistributable, que a maioria dos sistemas já tem; se o `octomind` não
iniciar, o instalador aponta o download.

### 2. Faça login

```bash
octomind login
```

O comando mostra um código de aprovação, abre a página de aprovação no navegador e espera a confirmação. Se o
navegador não puder abrir, ele imprime a URL. O login concluído guarda `OCTOHUB_API_KEY` em
`<data-dir>/config/.env`, então você não precisa de credenciais separadas para os modelos que usa pelo hub.

### 3. Inicie o Octomind

```bash
octomind
```

Rodar `octomind` sem subcomando inicia a mesma sessão interativa de `octomind run`. A sessão e a
compressão usam `octohub:auto` por padrão (compressão é encolher uma conversa longa).
Quando não existe configuração e stdin e stdout são terminais, a inicialização abre a configuração de modelo antes de criá-la. Escolha o hub,
use seu próprio provedor ou pule para manter os padrões. Rode `octomind configure` para repetir a configuração depois; veja a
[referência da CLI](../reference/01-cli-reference.pt-br.md#octomind-configure). Execuções não interativas criam os padrões sem perguntar.
Uma configuração nova também lista o plugin Besydr, que o octomind baixa no primeiro uso e nunca atualiza sozinho; veja
[Plugin Besydr](14-supervisor.pt-br.md). O Besydr usa dois modelos próprios, `octohub:auto` por padrão, que exigem o
login no hub. Com o seu próprio provedor, rode `octomind configure` de novo depois da primeira sessão para defini-los.

## Requisitos e alvos do instalador

O script de instalação precisa de um shell no estilo Unix e do `curl`, mais `tar` para pacotes Unix ou `unzip` para pacotes do Windows.
No Windows, use o `install.ps1` pelo PowerShell; ele escolhe o build x86_64 ou ARM64 pela arquitetura do sistema.
O `install.sh` também continua rodando no Git Bash ou MSYS2. Os scripts reconhecem estes alvos; a release escolhida precisa
conter o asset correspondente:

| Plataforma | Alvo |
|----------|--------|
| Linux x86_64 | `x86_64-unknown-linux-musl` |
| Linux ARM64 | `aarch64-unknown-linux-musl` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| Windows x86_64 | `x86_64-pc-windows-msvc` |
| Windows ARM64 | `aarch64-pc-windows-msvc` |

Defina `OCTOMIND_INSTALL_DIR` para escolher outro destino:

```bash
export OCTOMIND_INSTALL_DIR="$HOME/bin"
curl -fsSL https://octomind.run/install.sh | bash
```

## Use sua própria chave de api

Fazer login é opcional. Veja [Provedores de IA](04-providers.pt-br.md#use-suas-próprias-chaves) para configurar credenciais diretas de provedor
e os modelos principal e de compressão.

## Outros métodos de instalação

### Homebrew (macOS)

```bash
brew install muvon/tap/octomind
```

O [tap da Muvon](https://github.com/muvon/homebrew-tap) fornece binários de release para Macs com Apple Silicon.
Depois de instalar, siga os passos de login e inicialização acima.

### Scoop (Windows)

```powershell
scoop bucket add muvon https://github.com/Muvon/scoop-bucket
scoop install muvon/octomind
```

O [bucket da Muvon](https://github.com/Muvon/scoop-bucket) fornece binários de release para x86_64 e ARM64 e é
atualizado a cada release. `scoop update octomind` o atualiza.

### Pacote de release do GitHub

Baixe o pacote do seu alvo em [GitHub Releases](https://github.com/muvon/octomind/releases). Os assets de release
seguem este esquema de nomes:

```text
octomind-<version>-<target>.tar.gz
octomind-<version>-<target>.zip
```

Pacotes Unix contêm `octomind`; pacotes do Windows contêm `octomind.exe`. Extraia o binário e mova-o para um diretório
do `PATH`.

Num pacote Unix, defina `OCTOMIND_ARCHIVE` com o caminho do arquivo baixado e rode:

```bash
tar -xzf "$OCTOMIND_ARCHIVE" octomind
mkdir -p ~/.local/bin
install -m 755 octomind ~/.local/bin/octomind
```

Num ZIP do Windows no PowerShell:

```powershell
$env:OCTOMIND_ARCHIVE = "$HOME\Downloads\octomind-<version>-x86_64-pc-windows-msvc.zip"
Expand-Archive $env:OCTOMIND_ARCHIVE -DestinationPath "$env:LOCALAPPDATA\octomind\bin" -Force
```

Depois adicione esse diretório ao `PATH` do usuário.

### Builds sem a interface de terminal

Cada release traz três builds para cada alvo. Os instaladores, o Homebrew e o Scoop instalam o build completo; os outros
dois são para servidores, contêineres e CI, onde ninguém digita num terminal:

| Pacote | O que o binário faz |
|---------|------------------------|
| `octomind-<version>-<target>` | Tudo: a sessão interativa, `run --format`, workflows, ACP e `octomind server` |
| `octomind-headless-<version>-<target>` | `run --format plain` ou `--format jsonl`, workflows e ACP; sem sessão interativa, sem servidor WebSocket |
| `octomind-server-<version>-<target>` | O build headless mais `octomind server` |

Os builds headless e server deixam de fora o editor de linha, o destaque de markdown e código, as prévias de imagem e o acesso à
área de transferência. Iniciados num terminal sem `--format`, eles saem e pedem a flag. Um subcomando que o build não inclui, como
`server` no build headless, é rejeitado como desconhecido. Todo pacote contém um binário chamado `octomind`.

### Cargo

```bash
cargo install octomind
```

Isto compila o Octomind a partir do código e exige Rust 1.95 ou mais novo. Veja [Compilar a partir do
código](../dev/01-building-from-source.pt-br.md) para o ambiente de desenvolvimento do repositório.

Para compilar a variante headless ou server a partir do código:

```bash
cargo install octomind --no-default-features                    # headless
cargo install octomind --no-default-features --features server  # server
```

## Instalação automatizada

Os dois instaladores aceitam estas variáveis de ambiente:

| Variável | Finalidade |
|----------|---------|
| `GITHUB_TOKEN` | Autentica requisições à API do GitHub |
| `GH_TOKEN` | Variável de token do GitHub alternativa |
| `OCTOMIND_INSTALL_DIR` | Sobrescreve o diretório de destino |
| `OCTOMIND_VERSION` | Instala uma versão específica de release |

Flags passadas ao script via pipe sobrescrevem os valores de ambiente correspondentes:

```bash
curl -fsSL https://octomind.run/install.sh | \
  bash -s -- --target aarch64-apple-darwin --install-dir "$HOME/.local/bin"
```

Para fixar uma release, defina `OCTOMIND_VERSION` com a tag exata dela e rode:

```bash
curl -fsSL https://octomind.run/install.sh | bash -s -- --version "$OCTOMIND_VERSION"
```

O `install.ps1` não recebe flags; defina as variáveis no PowerShell antes de rodá-lo:

```powershell
$env:OCTOMIND_VERSION = "<tag>"
irm https://raw.githubusercontent.com/muvon/octomind/master/install.ps1 | iex
```

## Autocompletar do shell

Gere um script de autocompletar para um shell suportado:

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

No Zsh, adicione `~/.zfunc` ao `fpath` e inicialize o autocompletar na configuração do shell:

```bash
fpath=(~/.zfunc $fpath)
autoload -Uz compinit && compinit
```

## Verifique a instalação

```bash
octomind --version
octomind config --show
```

## Solução de problemas

Se o shell não encontrar a instalação padrão, adicione-a ao path do shell atual:

```bash
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

Numa máquina sem navegador, imprima a URL de aprovação explicitamente. Para substituir um login existente, use `--force`:

```bash
octomind login --no-browser
octomind login --force --no-browser
```

## Veja também

- [Início rápido](02-quickstart.pt-br.md)
- [Configuração](03-configuration.pt-br.md)
- [Provedores de IA](04-providers.pt-br.md)
