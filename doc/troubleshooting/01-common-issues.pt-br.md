# Problemas comuns e solução de problemas

Use estas verificações quando a instalação, a autenticação, a configuração, as ferramentas MCP ou as sessões do Octomind não
funcionarem como esperado. Este guia também cobre restrições de sandbox e problemas de inicialização ACP/WebSocket.

## Instalação

### Binário não encontrado

```text
octomind: command not found
```

Confira se o binário está no PATH:

```bash
command -v octomind
# If you installed the binary in ~/.local/bin:
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

### Permissão negada

Num binário baixado em `~/.local/bin`, torne-o executável:

```bash
chmod +x "$HOME/.local/bin/octomind"
```

### Arquitetura errada

Baixe o binário correto para a sua plataforma. No Linux/macOS, verifique a arquitetura:

```bash
uname -m
```

- `x86_64` / `amd64` — Intel/AMD
- `arm64` / `aarch64` — Apple Silicon / ARM

## Chaves de api

### Login padrão no OctoHub

Os perfis de modelo principal e de compressão distribuídos usam por padrão
`octohub:auto`, um modelo do hub do Octomind. Entre nele:

```bash
octomind login
```

Um login bem-sucedido guarda sua chave do hub do Octomind como
`OCTOHUB_API_KEY` no `.env` de escopo do usuário do Octomind. Use `octomind login --force`
para substituir um login existente. Numa máquina sem navegador, imprima a URL de confirmação:

```bash
octomind login --force --no-browser
```

### Chave não encontrada

Num erro de autenticação de provedor, confira as variáveis citadas na configuração distribuída:

| Provedor | Variável de credencial |
|---|---|
| OctoHub | `OCTOHUB_API_KEY` (gravada pelo `octomind login`) |
| OpenRouter | `OPENROUTER_API_KEY` |
| OpenAI | `OPENAI_API_KEY` |
| Anthropic | `ANTHROPIC_API_KEY` |
| DeepSeek | `DEEPSEEK_API_KEY` |
| Google | `GOOGLE_APPLICATION_CREDENTIALS` (caminho do JSON de credenciais) |
| Amazon | `AWS_ACCESS_KEY_ID` |
| Cloudflare | `CLOUDFLARE_API_KEY` |

Por exemplo, coloque a chave emitida pelo seu provedor:

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

Veja [Variáveis de ambiente](../reference/04-environment-variables.pt-br.md) para a configuração de cada provedor.
A ordem de carga é ambiente do processo → `<data-root>/config/.env` → `.env` do diretório de inicialização; os posteriores têm precedência.
`OCTOMIND_CONFIG_PATH` não muda o local do `.env` de escopo do usuário. Se um login recente ainda parecer sem efeito,
verifique se o `.env` do projeto sobrescreve `OCTOHUB_API_KEY`.

Confira a configuração atual:

```bash
octomind config --show
```

### Formato de modelo inválido

Definir um modelo sem prefixo de provedor é rejeitado, por exemplo:

```text
model must be in provider:model format
```

Use um nome qualificado pelo provedor ao definir o modelo:

```bash
octomind config --model octohub:auto
```

Para o formato atual do perfil em TOML e as regras de herança, veja
[Perfil de modelo e formato de provedor](02-migration-guide.pt-br.md#perfil-de-modelo-e-formato-de-provedor).

## Configuração

### A validação da configuração falha

```bash
octomind config --validate
```

As causas comuns são campos obrigatórios ausentes, TOML inválido ou valores fora do intervalo. Compare seu arquivo com
[o template padrão](../../config-templates/default.toml). A validação inclui:

| Campo | Valores aceitos |
|---|---|
| O `name` de todo perfil de modelo resolvido | Um nome aceito pela fábrica de provedores |
| `max_session_tokens_threshold` | No máximo `2000000`; `0` desativa o limite configurado |
| `timeout_seconds` de servidor MCP | `1`–`3600` segundos |
| `timeout` de webhook | `1`–`3600` segundos |

### A configuração não carrega

Inspecione as configurações carregadas:

```bash
octomind config --show
```

No Linux/macOS, o padrão é `~/.local/share/octomind/config/config.toml`.
Veja [Caminhos e logs](#caminhos-e-logs) para o Windows e as sobrescritas da raiz de dados.
O cabeçalho de caminho em `config --show` sempre mostra o padrão da raiz de dados; ele não confirma um
`OCTOMIND_CONFIG_PATH` personalizado. Para verificar uma escolha personalizada, defina o caminho explicitamente ao validá-lo, como abaixo.

O Octomind mescla o `config.toml` com todos os outros `*.toml` do mesmo
diretório: `config.toml` primeiro, os outros em ordem alfabética, depois as sobrescritas `mcp-*.toml` em ordem alfabética.
Um backup `.toml` esquecido pode, portanto, mudar as configurações carregadas. Entradas de array com o mesmo nome, como papéis e
servidores, são substituídas pela última entrada, sem merge campo a campo.

Sobrescreva o caminho do arquivo de configuração (é um caminho completo para um arquivo `.toml`, não um
diretório — o diretório pai dele é então usado para mesclar os `*.toml` irmãos):

```bash
OCTOMIND_CONFIG_PATH="$HOME/.local/share/octomind/config/config.toml" octomind config --validate
```

Configurações antigas são atualizadas na inicialização antes da validação. Para backups, atualizações manuais e recuperação quando a carga
falha, siga o [Guia de migração](02-migration-guide.pt-br.md).

## Ferramentas MCP

### Ferramenta não encontrada

Selecione servidores estáticos com `server_refs` ou uma correspondência exata de `auto_bind`.
Sessões interativas da CLI também recebem `schedule` e `monitor`; essa concessão implícita não adiciona `tap`.
Ferramentas e capacidades MCP em execução podem acrescentar ferramentas durante uma sessão. A configuração distribuída declara três servidores
embutidos: `core`, `orchestration` e `runtime`. `filesystem` é um servidor companheiro externo, não um embutido;
uma referência de papel sozinha não o configura. Confira o conjunto de ferramentas resolvido:

```text
/mcp list
/mcp full
```

Com o `octocode` instalado, adicione este servidor e este papel personalizado a um `reviewer.toml` irmão no seu diretório de configuração:

```toml
# Define the server (this stdio example is from default.toml)
[[mcp.servers]]
name = "octocode"
type = "stdio"
command = "octocode"
args = ["mcp", "--path=."]
timeout_seconds = 240
tools = []

# Reference it from a complete custom role
[[roles]]
name = "octocode-reviewer"
system = "Use the configured tools to inspect and review this project."
welcome = ""
[roles.mcp]
server_refs = ["octocode"]
allowed_tools = ["octocode:*"]
```

Inicie o papel personalizado:

```bash
octomind run octocode-reviewer
```

Como alternativa, adicione `auto_bind = ["developer"]` dentro do bloco do servidor para ligá-lo a esse nome exato de papel. Servidores ligados automaticamente recebem um curinga de servidor quando a
lista de permissões do papel não está vazia.

`server_refs` controla quais servidores estáticos o papel enxerga. Uma lista `allowed_tools`
vazia não tem restrição; quando a lista não está vazia, ela também precisa
conceder cada ferramenta desejada ou um curinga do servidor correspondente.

### O servidor não responde

Inspecione a camada MCP:

| Comando | Uso |
|---|---|
| `/mcp` ou `/mcp info` | Visão geral dos servidores |
| `/mcp list` | Nomes das ferramentas |
| `/mcp full` | Detalhes e schemas das ferramentas |
| `/mcp health` | Verificações de saúde dos servidores |
| `/mcp dump` | Definições de ferramentas para inspeção |
| `/mcp validate` | Validação dos schemas de parâmetros |

```text
/mcp health
/mcp list
/mcp validate
```

Em erros de inicialização/handshake, ative o [log de debug](#modo-debug) antes de reiniciar a sessão.

Em servidores stdio, confira se o comando está no PATH (coloque o binário
do seu servidor):

```bash
which octocode
```

### Permissão de ferramenta negada

Confira `allowed_tools` na configuração do papel:

| Padrão | Significado |
|---|---|
| `"core:*"` | Todas as ferramentas disponíveis de `core` |
| `"filesystem:view"` | Só `view` do servidor `filesystem` configurado |
| `[]` | Sem filtro de lista de permissões nos servidores selecionados |

Use o exemplo de papel personalizado acima para conceder `octocode:*`. Para ver quais schemas de fato chegaram à sessão:

```text
/mcp full
```

## Taps e agentes

### Agente não encontrado

Agentes de tap são endereçados por tag: `developer`, o agente base do namespace `developer`, ou `acme:reviewer`, uma
variante do namespace `acme`. Se uma tag não for encontrada, liste os taps ativos e confirme que o arquivo do agente
`agents/<name>/default.toml` (numa variante, `agents/<namespace>/<variant>.toml`) existe. Um arquivo `agents/<name>.toml`
direto em `agents/` não é um agente; o erro indica o caminho que ele precisa ter. Uma variante desconhecida lista os agentes
do namespace.

```bash
octomind tap            # list active taps (no URL = list mode)
```

O tap padrão embutido (`muvon/tap`) está sempre presente como último recurso,
mas resolver uma tag ainda exige que o manifesto e as dependências estejam disponíveis.
Num repositório seu, coloque o dono e o nome do tap reais:

```bash
octomind tap myorg/my-agents     # clones github.com/myorg/octomind-my-agents
octomind untap myorg/my-agents   # remove a tap
```

### Perguntas de marcadores do manifesto

Na primeira vez que você roda um agente de tap, o manifesto pode pedir valores de `{{INPUT:KEY}}`.
As respostas são salvas em `<data-root>/inputs.toml` e reutilizadas.
`{{ENV:KEY}}` no próprio manifesto lê o ambiente; se não estiver definida, pergunta e salva a resposta no
`.env` do diretório de inicialização. Um valor de ambiente explicitamente vazio é aceito. Uma capacidade listada nunca pergunta: enquanto
alguma chave que a ligação dela referencia estiver sem definir ou vazia, o octomind a pula e o agente roda sem as ferramentas dela; defina a chave
e comece uma sessão nova para carregá-la. `{{CWD}}` é o diretório de trabalho em execução.

Se uma execução delegada informar que falta uma entrada, rode aquele papel de forma interativa uma vez para fornecer os valores do manifesto:

```bash
octomind run developer
```

Use a tag exata do erro se ele citar outro papel.

## Sessões

### A sessão não é retomada

As sessões ficam em `<data-root>/sessions/`. Numa sessão interativa, confira:

```text
/list
```

Retome pelo nome:

```bash
octomind run --resume my-session
```

Se não lembrar o nome, retome a sessão mais recente do diretório de trabalho
atual:

```bash
octomind run --resume-recent
```

`--resume` sem valor abre um seletor de sessões num terminal; execuções por pipe exigem um nome de sessão.
Sem uma tag de papel explícita, a retomada restaura o papel salvo:

```bash
octomind run --resume
```

### A entrada por pipe falha

`run` recebe um papel/tag opcional, não um argumento de mensagem. Envie o prompt por pipe; `--format` aceita `plain` ou `jsonl`:

```bash
printf '%s\n' 'Explain the project structure.' | octomind run --format plain
```

Um pipe vazio falha com `No input provided via stdin`. Com stdin de terminal, `--format` exige entrada por pipe,
a menos que você também use `--daemon`.

### Alto uso de tokens

Monitore com:

```text
/info
```

Use `/done` para forçar a compressão na fronteira de uma tarefa. O comando `/run reduce` distribuído é uma alternativa
que substitui o histórico da sessão pela saída do papel ACP:

```text
/done
```

```text
/run reduce
```

A compressão automática já vem ativada no template. Para restaurar o gatilho distribuído, defina esta chave na
tabela `[compression]` existente, antes de tabelas aninhadas como `[compression.model]`:

```toml
[compression]
threshold = 120000
```

`0` desativa a compressão automática; `/done` ainda ignora as guardas de limite/cooldown. As verificações automáticas rodam nas
fronteiras de chamada de API e de resultado de ferramenta; atingir o gatilho não garante que a compressão rode na hora. Veja
[Compressão](../usage/08-compression.pt-br.md) para o comportamento completo.

### Não dá para enviar a uma sessão em execução

`send` exige uma sessão viva, não só um arquivo de sessão salvo. Inicie um daemon nomeado num terminal:

```bash
octomind run --daemon --format jsonl -n my-daemon
```

Depois, em outro terminal no mesmo host:

```bash
octomind send -n my-daemon "Summarize your current status."
```

`--daemon` sozinho continua interativo quando o stdin é um terminal. Com stdin por pipe, `--format` é opcional, mas o
prompt inicial não pode estar vazio:

```bash
printf '%s\n' 'Wait for my next request.' | octomind run --daemon --format jsonl -n my-daemon
```

Sessões interativas da CLI também iniciam um ouvinte de mensagens. Se o socket faltar ou a conexão falhar, confira o
nome da sessão, se o processo ainda está rodando e se os dois terminais usam o mesmo diretório de execução.
No Unix, os sockets ficam em `$XDG_RUNTIME_DIR/octomind` (se não vazio) ou `<system tmp>/octomind-<uid>`.
Nomes longos de sessão são encurtados e recebem hash para caber no limite de caminho de socket; use `send` em vez de montar o caminho.
O Windows usa `\\.\pipe\octomind-<name>`.

## Transportes

### A conexão WebSocket do navegador retorna 403

Um handshake com cabeçalho `Origin` precisa corresponder exatamente a uma origem permitida. Clientes nativos sem esse cabeçalho
são isentos. Num app de navegador servido em `http://localhost:3000`:

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin http://localhost:3000
```

Repita `--allow-origin` para origens adicionais. Veja [Servidor WebSocket](../integration/01-websocket-server.pt-br.md)
para o protocolo do cliente.

### O ACP não mostra um prompt interativo

O ACP serve um protocolo de cliente sobre stdio; para uma sessão interativa da CLI, use `run`. Num cliente ACP,
configure esta invocação do executável:

```bash
octomind acp
```

Se o cliente não inicializar, ative o log de debug antes de abri-lo e inspecione os arquivos de log do ACP abaixo.
Veja [Protocolo ACP](../integration/02-acp-protocol.pt-br.md) para as mensagens do protocolo.

## Problemas de plataforma e sandbox

O sandbox (`--sandbox` ou `sandbox = true` na raiz) vale para `run`, `server` e `acp`:

```bash
octomind run --sandbox
```

Rode a partir do diretório do projeto que você pretende modificar.

| Plataforma | Política de sistema de arquivos |
|---|---|
| Linux (Landlock) | Leituras continuam irrestritas; escritas são liberadas no cwd, no run dir (sockets de injeção, arquivos PID) e, quando existem, em `~/.local/share`, `<config_dir>/octolib`, `~/.npm`, `/tmp`, `$TMPDIR`, `/dev/null`, `/dev/zero`, `/dev/full`, `/dev/tty` e `/dev/pts`. |
| macOS (Seatbelt) | Escritas: cwd, `~/.local/share`, `<config_dir>/octolib`, o run dir, `~/.npm`, `/dev`, `/tmp`, `/private/tmp`, `/private/var/folders`. |
| Windows | Pedidos de sandbox registram um aviso e seguem sem restrições de escrita do SO. |

O macOS também nega leituras de `~/.ssh`, `~/.gnupg`, `~/.aws`, `~/.kube`, `~/.config/gcloud`, `~/.azure` e
`~/.config/op`. No Linux, esses caminhos só ficam protegidos contra escrita quando estão fora dos diretórios liberados; iniciar
do seu diretório home libera escritas em todo ele. Um `OCTOMIND_DATA_DIR` personalizado fora dos
caminhos permitidos não recebe liberação de escrita automaticamente.

### Linux: o sandbox não funciona

O Landlock exige kernel 5.13+:

```bash
uname -r  # Check kernel version
```

Em kernels mais antigos, o Octomind não falha. Ele roda com restrições parciais, ou sem nenhuma se o kernel não aplicar o
Landlock. O log no nível info diz qual dos casos.

### macOS: permissões do sandbox

O Seatbelt pode bloquear certas operações (inclusive leituras dos diretórios de credenciais
listados acima). Confira o caminho de arquivo configurado e mova a saída gravável do projeto para dentro do cwd.
A invocação de sandbox acima reproduz as mesmas restrições nos processos MCP filhos.

### Windows: problemas de caminho

A raiz de dados padrão vem do Local AppData do Windows, com fallback para
`%USERPROFILE%\AppData\Local\octomind`. Escape as barras invertidas nos caminhos TOML ou use strings literais.
Por exemplo, dentro de um bloco de servidor MCP stdio existente:

```toml
command = 'C:\Tools\octocode.exe'
```

## Modo debug

Ative o log detalhado:

```text
/loglevel debug
```

Para diagnósticos de inicialização, defina o campo raiz na configuração existente antes de reiniciar a CLI, o cliente ACP ou o servidor:

```toml
log_level = "debug"
```

### Caminhos e logs

`<data-root>` é `~/.local/share/octomind` no Linux/macOS e o diretório `octomind` do Local AppData
no Windows. `OCTOMIND_DATA_DIR` sobrescreve essa raiz. Os sockets de execução continuam no diretório de runtime/temporário do host.

| Estado | Local |
|---|---|
| Configuração | `<data-root>/config/config.toml`; `OCTOMIND_CONFIG_PATH` escolhe outro arquivo e o diretório dele |
| Credenciais compartilhadas | `<data-root>/config/.env` |
| Sessões | `<data-root>/sessions/` |
| Entradas de manifesto | `<data-root>/inputs.toml` |
| Logs da CLI | Saída do terminal |
| Logs do WebSocket | `<data-root>/logs/websocket-debug.log` |
| Logs do ACP | `<data-root>/logs/acp-debug.log` |
| Erros do ACP | `<data-root>/logs/acp-errors.jsonl` |

Para uma raiz de dados separada, defina-a antes de iniciar o Octomind:

```bash
export OCTOMIND_DATA_DIR="$HOME/octomind-state"
octomind config --show
```

Leia os logs do ACP no Linux/macOS com:

```bash
tail -n 100 "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/logs/acp-debug.log"
```

## Veja também

- [Variáveis de ambiente](../reference/04-environment-variables.pt-br.md) — lista completa de chaves de api por provedor
- [Ferramentas MCP](../usage/07-mcp-tools.pt-br.md) — configurar servidores e ferramentas MCP
- [Ferramentas locais](../usage/17-local-tools.pt-br.md) — ferramentas de projeto executáveis em `.agents/tools/`
- [Compressão](../usage/08-compression.pt-br.md) — como funciona a compressão automática de contexto
- [Guia de migração](02-migration-guide.pt-br.md) — atualizações, backups e recuperação
