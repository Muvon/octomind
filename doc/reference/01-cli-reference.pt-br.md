# Referência da CLI: comandos, flags e opções do Octomind

Inicie sessões, configure o Octomind e automatize fluxos a partir do seu shell. Esta referência cobre todo comando, flag
e argumento, inclusive os ocultos.

## Sinopse

```bash
octomind [COMMAND]
octomind COMMAND --help
```

A maioria das opções vem depois do subcomando. A opção global `-c/--config` pode aparecer antes ou depois do subcomando;
chaves booleanas são `false` por padrão, valores opcionais ficam sem definir e opções repetíveis começam como lista vazia, salvo
indicação em contrário.

O subcomando é opcional. O `octomind` sem argumentos se comporta como `octomind run` com a tag padrão configurada.

| Comando | Finalidade |
|---------|---------|
| `run` | Inicia uma sessão de IA interativa ou não (o comando principal). |
| `login` | Entra em uma conta do Octomind ou numa assinatura do ChatGPT. |
| `configure` | Escolhe de forma interativa um provedor, credenciais e os modelos principal e de compressão. |
| `server` | Inicia um servidor WebSocket para sessões remotas. Veja [Servidor WebSocket](../integration/01-websocket-server.pt-br.md). |
| `acp` | Roda como agente Agent Client Protocol sobre stdio para integração com editores. Veja [Protocolo ACP](../integration/02-acp-protocol.pt-br.md). |
| `config` | Cria, valida, exibe ou atualiza a configuração. Veja [Referência de configuração](03-config-reference.pt-br.md). |
| `tap` | Adiciona um tap de registro (fonte de agentes), lista os taps ativos ou cria um tap novo com `tap init`. |
| `untap` | Remove um tap adicionado antes. |
| `vars` | Mostra as variáveis de marcador e os valores resolvidos. |
| `send` | Injeta uma mensagem numa sessão nomeada em execução. |
| `workflow` | Lista workflows de tap ou roda um pelo nome/arquivo TOML local. Veja [Workflows](../usage/09-workflows.pt-br.md). |
| `completion` | Gera scripts de autocompletar do shell. |
| `complete` | Oculto: imprime candidatos de autocompletar em cache. |
| `help [COMMAND]...` | Ajuda gerada pelo Clap, incluindo comandos aninhados como `help tap init`. |

### Sobrescritas globais de configuração

Use `-c/--config KEY=VALUE` para sobrescrever um valor de configuração existente em uma única invocação. `KEY` é um caminho com pontos, e a
opção pode ser repetida. Os valores são lidos como valores TOML quando possível; senão são tratados como strings. Chaves
desconhecidas e caminhos através de arrays são erros. Índices de array não são suportados. As sobrescritas não são salvas no arquivo de configuração
e não podem ser combinadas com os subcomandos `config` ou `configure`.

```bash
octomind -c max_identical_rounds=0 run
octomind run -c max_identical_rounds=0 -c log_level=debug
```

O arquivo global de configuração fica em `~/.local/share/octomind/config/config.toml` no macOS e Linux
(`%LOCALAPPDATA%\octomind\config\config.toml` no Windows). Sobrescreva o caminho de carga com `OCTOMIND_CONFIG_PATH`, ou
mude a árvore de dados com `OCTOMIND_DATA_DIR`. Veja [Variáveis de ambiente](04-environment-variables.pt-br.md) para saber como
a carga e a gravação usam esses caminhos.

### Recarregar a configuração (Unix)

No Unix, confirme que o processo em execução é o Octomind 0.80.2 ou mais novo; versões antigas podem encerrar com SIGHUP.
Depois de salvar a configuração, use `kill -HUP <pid>` num `octomind run`, `octomind acp` ou `octomind server` em execução.
O mesmo processo continua e os turnos em andamento mantêm a configuração. Mudanças aceitas valem para sessões novas e o próximo
turno; mudanças rejeitadas deixam ativa a última configuração aceita. O Windows não suporta esse sinal. Veja
[recarregar a configuração](../usage/03-configuration.pt-br.md#recarregar-um-processo-em-execução-unix) para as configurações que exigem reinício.

### Resolução de TAG

`run`, `server` e `acp` recebem um `TAG` opcional:

- Um **nome de papel** — comparado com os `[[roles]]` da sua configuração. Um papel com o mesmo nome de um agente de tap tem prioridade sobre ele.
- Um **nome de agente de tap** (por exemplo, `developer`) — resolvido pelos seus [taps](../integration/04-tap-system.pt-br.md) instalados; o agente base de um namespace `<name>` é o arquivo `agents/<name>/default.toml` de um tap. O mesmo vale para `acp` e o comando `/role`. O parâmetro `role` da ferramenta `tap` alcança só agentes de tap, então um papel da configuração nunca tem precedência ali.
- Uma **variante** `<namespace>:<variant>` (por exemplo, `acme:reviewer`) — o arquivo `agents/<namespace>/<variant>.toml` de um tap privado. `<namespace>:default` é o agente base `<namespace>`. Uma variante que nenhum tap tem é um erro que lista os agentes do namespace. Uma variante é a exceção; uma especialidade é uma skill ([Skill ou variante](../integration/04-tap-system.pt-br.md#skill-ou-variante)).
- Omitido — usa a tag `default` da configuração.

Prioridade de resolução do modelo, da maior à menor: sobrescrita explícita em execução > perfil de papel > mapeamento de nome do tap > o
`[model]` principal obrigatório.

Só `run` e `workflow` aceitam `--format`. Os dois aceitam apenas `plain` ou `jsonl`; o clap rejeita qualquer
outro valor.

## `octomind configure`

Uma tela lista primeiro o hub do Octomind (recomendado), depois todo provedor suportado, depois "Skip for now". Digite para
filtrar, Enter para escolher, Esc funciona como Skip. A configuração pelo hub reaproveita o `octomind login` e define tanto o
modelo principal quanto o de compressão como `octohub:auto`. Provedores cuja chave já existe aparecem primeiro. Num provedor direto, a configuração pede
com entrada oculta a chave dele e qualquer outra variável obrigatória ausente (entrada vazia pergunta de novo), depois oferece uma
lista filtrável de modelos com uma linha "other" para digitar um ID de modelo. As listas do OpenRouter e do Ollama Cloud são buscadas nos
catálogos públicos de modelos deles; se isso falhar, você digita o ID. Depois do modelo principal, a configuração pergunta `Use <model> for compression too? It shortens long conversations; a cheaper model often fits. [Y/n]`; Enter o mantém para os dois, `n` abre um seletor do modelo de compressão.

```bash
octomind configure
```

Só `[model].name` e `[compression.model].name` mudam no arquivo de configuração selecionado;
comentários e outras configurações são preservados. Configurações novas usam o template embutido. As credenciais vão para o
`<data-dir>/config/.env` do escopo do usuário, com permissões só para o dono no Unix, e nunca para o `config.toml`.
Skip deixa a configuração existente como está; na primeira execução, grava o template padrão. O resumo final mostra cada
modelo, provedor e se a chave está presente.
Use `octomind configure` de novo, `/model provider:model` numa sessão, ou edite o caminho de configuração exibido.

O Besydr, o programa que confere o trabalho do agente, usa dois modelos próprios, `octohub:auto` por padrão, que
precisam do hub. Depois que você escolhe o seu próprio provedor, e só quando o Besydr está instalado, a configuração
explica o Besydr, mostra a linha de `besydr config --check` e pergunta `Set up Besydr's models now? [y/N]`; `y` roda
`besydr configure`, Enter pula. O hub e o Skip não perguntam nada. Quando a configuração tem um plugin `besydr`
ativado, o resumo tem uma linha `besydr`: `on` com o modelo, `off` com o motivo, `not installed yet`, ou `unknown`
quando a verificação falha.

A tela também aparece antes de criar uma configuração ausente no primeiro `octomind` ou `octomind run` interativo.
stdin e stdout precisam ser terminais, sem `--format` nem `--daemon`. Outros comandos e execuções não interativas
mantêm o comportamento de configuração padrão, sem perguntar. O `configure` explícito exige os dois terminais;
para automação, use `octomind config --model provider:model` e edite o `config.toml`.

## `octomind login`

Entre no hub do Octomind: você confirma um código no navegador, e o Octomind guarda sua chave do hub no próprio arquivo `.env`.

| Flag | Descrição |
|------|-------------|
| `--force` | Entra de novo mesmo quando a máquina já tem uma sessão de conta. |
| `--no-browser` | Imprime a URL de confirmação em vez de tentar abri-la. |

```bash
octomind login
octomind login --force --no-browser
```

Use `octomind login chatgpt` para entrar com uma conta ChatGPT. Modelos com o prefixo `chatgpt:` usam o plano ChatGPT
da conta conectada:

```bash
octomind login chatgpt
octomind run -m 'chatgpt:<model>'
```

Adicione `--force` para entrar de novo ou `--no-browser` para imprimir a URL de autorização em vez de abri-la. Veja a
[referência de provedores](../usage/04-providers.pt-br.md#referência-de-provedores) para o prefixo `chatgpt:`.

## `octomind config [OPTIONS]`

Cria, valida, exibe ou atualiza a configuração. Sem flags, cria uma configuração padrão se não existir nenhuma; caso
contrário, o comando em si não muda nada.

O Octomind carrega a configuração antes de rodar o subcomando, então até `--show` ou `--validate` pode criá-la ou migrá-la.

**Flags que modificam** (aplicam as mudanças e salvam no caminho de configuração carregado):

| Flag | Descrição |
|------|-------------|
| `--model MODEL` | Define o modelo no nível raiz (formato `provider:model`). |
| `--log-level <none\|info\|debug>` | Define o nível de log (sem diferenciar maiúsculas); qualquer outro valor é erro. |
| `--mcp-providers <a,b,c>` | **Substitui** a lista de servidores MCP: apaga todos os configurados e adiciona cada um nomeado como servidor `builtin` (timeout 30s). |
| `--mcp-server <name,key=value,...>` | Adiciona ou atualiza um servidor MCP. Veja [os detalhes do formato `--mcp-server`](01-cli-reference.pt-br.md) abaixo. |
| `--system TEXT` | Grava/redefine o campo raiz legado `system`. Os prompts de sessão atuais vêm de `[[roles]].system`, então prefira editar o papel. |
| `--markdown-enable BOOL` | Ativa ou desativa a renderização de markdown. |
| `--markdown-theme THEME` | Define o tema de markdown (precisa ser um dos temas de `--list-themes`). |

**Flags de inspeção / manutenção:**

| Flag | Descrição |
|------|-------------|
| `--show` | Exibe um resumo selecionado (modelo, logs, renderização, papéis, credenciais e MCP), não um despejo TOML completo. |
| `--validate` | Valida a configuração sem fazer mudanças. |
| `--list-themes` | Lista os temas de markdown disponíveis. |
| `--upgrade` | Atualiza e reescreve o arquivo de configuração padrão quando é preciso migrar. |

**Nota sobre `--api-key`:** o parser aceita um argumento `--api-key provider:key`, mas o caminho de modificação o rejeita em
execução — chaves de api nunca podem ser guardadas no arquivo de configuração por segurança. Defina a variável de ambiente do provedor
no lugar; [Variáveis de ambiente](04-environment-variables.pt-br.md) lista as variáveis de credencial e tem um exemplo.

`--list-themes`, `--show`, `--validate` e `--upgrade` rodam sozinhas: combinar uma com outra delas ou com uma
flag que modifica (inclusive `--api-key`) é rejeitado como erro de uso. Opções com valor recebem um valor. `--markdown-enable` exige
`true` ou `false`; `--system default` limpa o prompt legado.

```bash
octomind config --model octohub:auto --log-level debug
octomind config --markdown-enable true --markdown-theme dark
octomind config --system default
octomind config --mcp-providers core,runtime,orchestration
octomind config --upgrade
```

`--api-key PROVIDER:KEY` não tem flag curta e recebe uma string; use credenciais por ambiente no lugar.

### Formato de `--mcp-server`

`--mcp-server name,key=value,...` — o primeiro token separado por vírgula é o nome do servidor; o resto são pares `key=value`:

| Chave | Significado |
|-----|---------|
| `type` | `http`, `stdio` ou `builtin` (padrão `http`). |
| `url` | URL do endpoint — **obrigatória** em `http`. |
| `command` | Executável a iniciar — **obrigatório** em `stdio`. |
| `args` | Argumentos separados por espaço de um comando `stdio`. |
| `timeout` / `timeout_seconds` | Timeout por operação em segundos (padrão `30`); o progresso de uma chamada de ferramenta renova o prazo de ociosidade, e ele fica suspenso enquanto o usuário responde a uma elicitação MCP. |

O nome não pode estar em branco e toda opção precisa conter `=`. Só o primeiro `=` separa chave de valor, então `url=http://localhost:9000/mcp?mode=read` e `args=--mode=read` mantêm os valores intactos. Entrada malformada é informada e nada é salvo.

```bash
# HTTP server
octomind config --mcp-server "search,url=http://localhost:9000,timeout=60"

# stdio server
octomind config --mcp-server "files,type=stdio,command=octofs"
```

**Exemplos:**

```bash
# Create a default config (only if none exists; otherwise reports
# the current state with no changes — it does NOT regenerate).
octomind config

# Show current settings
octomind config --show

# Validate config
octomind config --validate

# List themes
octomind config --list-themes
```

## `octomind run [TAG]`

Inicia uma sessão de IA interativa ou não.

| Flag | Curta | Descrição |
|------|-------|-------------|
| `TAG` | | Nome de papel ou tag de agente de tap (por exemplo, `developer`, ou `acme:reviewer` para uma variante num tap privado). Usa o `default` da configuração (`assistant`) se omitido. |
| `--name NAME` | `-n` | Cria uma sessão nomeada, ou a retoma se já existir. |
| `--resume [SESSION]` | `-r` | Retoma pelo nome; num TTY interativo, `--resume` sem valor abre o seletor de sessões recentes |
| `--resume-recent` | | Retoma a sessão mais recente do diretório atual |
| `--format FORMAT` | | Modo de saída: só `plain` ou `jsonl`; outros valores são rejeitados. Não vem definido por padrão e resolve para `plain`. |
| `--model MODEL` | `-m` | Sobrescreve o modelo (formato `provider:model`) |
| `--readonly` | | Inicia uma sessão somente leitura: só ferramentas cuja anotação MCP `readOnlyHint` é true são oferecidas e podem rodar. Uma ferramenta sem dica conta como mutável, e runners de shell declaram `readOnlyHint: false`, então não há shell. A sessão não pode delegar, e `/run` e `/workflow` são recusados. O modo dura a sessão inteira e é restaurado quando você a retoma, com ou sem a flag; `--readonly` na retomada de uma sessão gravável a torna somente leitura daí em diante. Em code mode, o catálogo de ferramentas lista só as somente leitura. Isso restringe as ferramentas que o modelo pode chamar; scripts que você mesmo configurou (scripts `validate` de skills, scripts de guardrail, hooks) ainda rodam. |
| `--daemon` | | Mantém a sessão viva para mensagens injetadas. Combine com `--format jsonl` para uso sem interface; o uso em TTY continua interativo. |
| `--sandbox` | | Restringe escritas no sistema de arquivos ao diretório de trabalho. Veja [Sandbox](#sandbox). |
| `--hook NAME` | | Ativa hook(s) de webhook pelo nome (definidos na configuração `[[hooks]]`). Pode repetir. Veja [Daemon e hooks](../integration/03-daemon-and-hooks.pt-br.md). |
| `--schema PATH` | | Caminho de um arquivo JSON Schema de **objeto**. Restringe a saída do modelo para combinar com ele (saída estruturada). O modelo resolvido precisa suportar saída estruturada, ou a execução falha cedo. Veja a nota abaixo. |

**Interatividade e `--format`:** `--format` não é definido por padrão. Se for omitido e o stdin for um TTY, a sessão roda
**de forma interativa**. Se `--format` for dado (`plain` ou `jsonl`) **ou** o stdin vier por pipe, a sessão roda
**sem interação**, lendo a entrada do stdin. Internamente, um formato não definido resolve para `plain`.

`run` não tem argumento de mensagem: o único argumento posicional é `TAG`. Com `--format`, uma execução sem daemon exige
stdin por pipe não vazio; um TTY gera erro. Retomar sem tag explícita restaura o papel salvo.

**Modo daemon:** `--daemon` mantém a sessão viva depois de um turno. Combine com `--format jsonl` para um stream de eventos
sem interface. Quando ligado a um TTY sem `--format`, a inicialização usa uma entrada inicial vazia e o terminal continua
interativo. Injete mais mensagens com [`octomind send --name <name>`](#octomind-send).

**Saída estruturada (`--schema`):** passe o caminho de um arquivo JSON Schema de **objeto** para restringir a saída do modelo. O
schema vale para toda resposta do assistente durante a vida da sessão — em sessões de vários turnos, retomadas e modo
daemon — enquanto as chamadas de ferramenta seguem normais por baixo. Se o modelo resolvido informar que não suporta saída estruturada, a
execução falha antes da requisição ao provedor. O schema é uma sobrescrita só em execução e não é persistido, então passe-o de novo ao
retomar. É mais útil com `--format jsonl`. Um exemplo pronto está em
[`config-templates/todos.schema.json`](../../config-templates/todos.schema.json).

**Exemplos:**

```bash
# Interactive session with the default tap agent
octomind run

# Tap agent
octomind run developer

# Read-only session
octomind run developer --readonly

# Non-interactive: pipe message via stdin
echo "Explain the auth module" | octomind run --format plain

# Named session
octomind run --name feature-auth

# Resume session
octomind run --resume feature-auth
octomind run --resume-recent

# Daemon mode with webhook
echo "Wait for build events" | octomind run --name ci-watcher --daemon --format jsonl --hook github-push

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6

# Structured output — constrain replies to a JSON Schema (structured-output models only)
echo "List the top 3 TODOs" | octomind run developer --format jsonl --schema config-templates/todos.schema.json
```

## `octomind server [TAG]`

Inicia um servidor WebSocket para sessões remotas de IA.

| Flag | Curta | Descrição |
|------|-------|-------------|
| `TAG` | | Nome de papel ou de agente de tap |
| `--host HOST` | | Endereço de escuta (padrão: `127.0.0.1`) |
| `--port PORT` | `-p` | Porta (padrão: `8080`) |
| `--sandbox` | | Restringe escritas no sistema de arquivos ao diretório de trabalho. Veja [Sandbox](#sandbox). |
| `--allow-origin ORIGIN` | | Permite um cabeçalho `Origin` de navegador; pode repetir. Origens não listadas são rejeitadas, enquanto clientes nativos sem `Origin` não precisam de entrada. |

**Exemplos:**

```bash
octomind server
octomind server --host 0.0.0.0 --port 9090
octomind server developer --sandbox
octomind server --allow-origin http://localhost:3000
```

## `octomind acp [TAG]`

Roda como agente Agent Client Protocol sobre stdio (para integração com editores).

| Flag | Curta | Descrição |
|------|-------|-------------|
| `TAG` | | Nome de papel ou de agente de tap |
| `--readonly` | | Igual a `octomind run --readonly`: só ferramentas cuja anotação MCP `readOnlyHint` é true são oferecidas e podem rodar, e a sessão não pode delegar. |
| `--name NAME` | `-n` | Nome da sessão (usado quando o cliente cria uma sessão) |
| `--resume SESSION` | `-r` | Retoma uma sessão específica pelo nome |
| `--resume-recent` | | Retoma a sessão mais recente |
| `--model MODEL` | `-m` | Sobrescreve o modelo (formato `provider:model`) |
| `--effort LEVEL` | | Sobrescreve o esforço de raciocínio: `none`, `low`, `medium`, `high`, `xhigh` ou `max`. Sem ela, as sessões usam o nível configurado do papel. Uma sessão retomada sem a flag mantém o nível com que começou. |
| `--sandbox` | | Restringe escritas no sistema de arquivos ao diretório de trabalho. Veja [Sandbox](#sandbox). |

**Exemplos:**

```bash
octomind acp
octomind acp developer --sandbox
octomind acp -m openai:gpt-5.6-luna
```

## `octomind tap [TAP] [PATH]`

Adiciona ou lista taps de registro (fontes de agentes no estilo Homebrew). Troque `myorg/my-tap` e o caminho local abaixo pelo seu
tap. `myorg/my-tap` resolve para o repositório `myorg/octomind-my-tap`.

| Argumento | Descrição |
|----------|-------------|
| `TAP` | Identificador do tap (formato `user/repo`). Omita para listar todos os taps. |
| `PATH` | Caminho local opcional. Se informado, cria symlink em vez de clonar do GitHub. |

**Exemplos:**

```bash
# List all taps
octomind tap

# Add tap from GitHub
octomind tap myorg/my-tap

# Add local tap (symlink)
octomind tap myorg/my-tap /path/to/local/tap
```

## `octomind tap init <TAP>`

Cria um repositório de tap novo a partir do scaffold do tap padrão (`scaffolds/tap/` em
[muvon/octomind-tap](https://github.com/muvon/octomind-tap)). Renderiza o template, valida, roda `git init` e
registra o diretório como tap local — o agente inicial já pode rodar.

| Argumento | Descrição |
|----------|-------------|
| `TAP` | Identificador do tap novo (formato `user/repo`). |
| `--agent NAME` | Nome do agente inicial: letras minúsculas, dígitos e hifens, sem `:`. Gravado em `agents/<name>/default.toml`. O padrão é o nome do repositório. |
| `--dir DIR` | Diretório de destino. O padrão é `./octomind-<repo>`. |

**Exemplos:**

```bash
# Scaffold ./octomind-team, validate, git init, register as local tap
octomind tap init acme/team --agent team

# Then run the starter agent (team)
octomind run team

# Custom starter agent and destination
octomind tap init acme/team --agent legal --dir ~/work/acme-tap
```

O destino precisa estar ausente ou ser um diretório vazio. A renderização falha se algum token do scaffold ficar sem resolver ou se o
comando de validação declarado pelo scaffold instalado falhar.

## `octomind untap <TAP>`

Remove um tap adicionado antes. `TAP` é obrigatório; use um identificador listado por `octomind tap`.

```bash
octomind untap myorg/my-tap
```

## `octomind vars`

Mostra todas as variáveis de marcador e os valores atuais.

| Flag | Curta | Descrição |
|------|-------|-------------|
| `--preview` | `-p` | Mostra uma prévia curta (até 3 linhas) de cada valor de marcador |
| `--expand` | `-e` | Mostra os valores completos expandidos dos marcadores |

Sem flag, `vars` roda no modo **lista** (nomes + descrições). Não é possível combinar `--preview` e `--expand`.

```bash
octomind vars
octomind vars --preview
octomind vars --expand
```

Exibe o conjunto de marcadores que o `octomind vars` informa: `{{DATE}}`, `{{SHELL}}`, `{{OS}}`, `{{BINARIES}}`, `{{CWD}}`,
`{{HOME}}`, `{{SYSTEM}}` (informações completas do sistema), `{{CONTEXT}}` (README + git status + árvore git), `{{GIT_STATUS}}`,
`{{GIT_TREE}}` e `{{README}}`. (`{{ROLE}}` é substituído em prompts de papel, mas **não** está entre os valores que o `vars`
lista.)

## `octomind send`

Injeta uma mensagem numa sessão nomeada em execução.

Funciona com qualquer sessão em execução que tenha iniciado o ouvinte de injeção (normalmente uma sessão aberta com `--daemon`,
mas não só). A mensagem chega à sessão por um transporte específico do SO:

- **Unix:** um socket de domínio Unix em `<run_dir>/<stem>.sock` (nomes longos são encurtados e recebem um sufixo de oito dígitos de SHA-256) (o run dir é `$XDG_RUNTIME_DIR/octomind/`, ou `<system tmp>/octomind-<uid>/` quando essa variável não está definida).
- **Windows:** um named pipe `\\.\pipe\octomind-<name>`.

A sessão responde `ok` na entrega bem-sucedida; qualquer outra resposta é tratada como erro e informada.

| Flag | Curta | Descrição |
|------|-------|-------------|
| `--name NAME` | `-n` | Nome da sessão em execução para onde enviar (obrigatório) |
| `MESSAGE` | | Texto da mensagem. Se omitido, lê do stdin. |

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Check build status"
```

## `octomind workflow [NAME|FILE]`

Roda um workflow de várias etapas definido num arquivo TOML.

| Flag | Curta | Descrição |
|------|-------|-------------|
| `NAME|FILE` | | Nome de workflow de tap ou caminho TOML local. Omita para listar os workflows de tap disponíveis. |
| `--dry-run` | | Valida e imprime o plano de execução sem rodar etapa alguma |
| `--format <FORMAT>` | | Só `plain` ou `jsonl`; outros valores são rejeitados. `jsonl` transmite ao stdout um evento `assistant` por etapa + um evento `cost` agregado final |

Rodar um workflow lê a entrada do stdin; listar workflows e `--dry-run` não leem. Workflows de tap públicos só podem referenciar
papéis de taps públicos; arquivos locais não têm essa restrição. Respostas do assistente, progresso, custo
e estatísticas de tokens por etapa vão para o **stderr**. Ao executar um alvo, o **stdout** só recebe saída em `--dry-run` (o
plano de execução) ou em `jsonl`. Listar sem alvo também imprime no stdout. Com `--format jsonl`, o stdout transmite uma
linha `{"type":"assistant","content":...,"step":"<name>","session_id":""}` **conforme cada etapa termina** (o resultado final
é simplesmente a última) seguida de uma linha `{"type":"cost",...}` com tokens/custo agregados. São os mesmos formatos de evento
que o `octomind run --format jsonl` emite, com um campo extra `step` identificando a etapa de origem (omitido na
saída do `run`). Workflows não têm uma única sessão retomável, então `session_id` é vazio. Veja
[Workflows](../usage/09-workflows.pt-br.md).

Crie `myflow.toml` no diretório de trabalho com esta definição de uma etapa que já roda:

```toml
name = "refine"

[[steps]]
name = "refine"
role = "task_refiner"
prompt = "{{input}}"
```

```bash
octomind workflow
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
octomind workflow myflow.toml --dry-run
```

## `octomind completion <SHELL>`

Gera scripts de autocompletar do shell.

| Argumento | Descrição |
|----------|-------------|
| `SHELL` | Shell de destino: `bash`, `zsh`, `fish`, `powershell`, `elvish` |

| Shell | Comando |
|-------|---------|
| Bash | `octomind completion bash > ~/.local/share/bash-completion/completions/octomind` |
| Zsh | `octomind completion zsh > ~/.zfunc/_octomind` |
| Fish | `octomind completion fish > ~/.config/fish/completions/octomind.fish` |
| PowerShell | `octomind completion powershell > octomind.ps1` |
| Elvish | `octomind completion elvish > octomind.elv` |

Crie o diretório de destino antes de redirecionar a saída. No Zsh:

```bash
mkdir -p ~/.zfunc
octomind completion zsh > ~/.zfunc/_octomind
```

Adicione `~/.zfunc` ao `fpath` do Zsh antes do `compinit` na configuração do shell.

Os scripts de **bash**, **zsh**, **fish** e **PowerShell** completam tags de agente e nomes de papéis em `octomind run <TAB>`, workflows de tap em
`octomind workflow <TAB>` e taps instalados em `octomind untap <TAB>`. Eles obtêm os nomes pelo comando oculto
`complete`. O script de Elvish não completa esses nomes.

## Comandos internos ocultos

A ajuda normal não lista estes comandos, mas você ainda pode chamá-los. O Octomind e o seu shell os rodam por você.
`complete` lê dados de tap em cache; um subcomando desconhecido não imprime nada.

| Comando / argumento | Obrigatório / padrão | Significado |
|---|---|---|
| `complete SUBCOMMAND` | Obrigatório | `run` lista tags de agentes e papéis configurados; `workflow` lista workflows públicos; `untap` lista taps instalados. |
| `compact --fold PATH --session-file PATH` | Ambos obrigatórios | Um `run` de uma só execução o inicia ao sair para terminar em segundo plano uma compressão pendente. |
| `engine-tools` | Sem argumentos; só em builds com `server` | Um engine externo o inicia para acessar as ferramentas da sessão dele. |
| `acp --copy` | Desligado | Definido por uma sessão que inicia uma cópia de si mesma; a cópia não pode iniciar outras cópias. |
| `acp --bound-tap` | Desligado; exige `TAG` e `--name` | Definido por uma execução de tap para carregar o manifesto exato fixado nessa execução. |

```bash
octomind complete run
octomind complete workflow
```

## Sandbox

Quando ativado, o sandbox restringe escritas com Landlock no Linux ou Seatbelt no macOS, mantendo as exceções de estado/temporários
definidas por cada backend. Fica ativo se a configuração `sandbox` **ou** a flag `--sandbox`
estiver definida, e vale só para `run`, `server` e `acp` — todos os outros subcomandos ignoram as duas. Outras plataformas registram que
o sandbox não é suportado.

```bash
octomind run developer --sandbox
```

## Códigos de saída

| Código | Significado |
|------|---------|
| `0` | Sucesso. |
| `1` | O comando falhou; o erro vai para o stderr. Um `run` sem daemon também sai com `1` quando uma chamada ao provedor falha. |
| `2` | Argumentos de linha de comando inválidos (informado pelo parser de argumentos antes de qualquer coisa rodar). |
| `75` | Um `run` não interativo parou num limite de gasto (`max_request_spending_threshold` ou `max_session_spending_threshold`). O stderr termina com `Stopped: request spending threshold reached` ou `Stopped: session spending threshold reached`. A sessão é salva, então a execução pode ser retomada (`EX_TEMPFAIL`). |
| `130` | Uma sessão `run` foi parada à força: um segundo Ctrl+C, ou SIGTERM no Unix. O primeiro Ctrl+C só cancela a operação atual. Um `server` também sai com `130` se um segundo pedido de parada interromper o encerramento dele. |

Num TTY interativo, um limite de gasto de sessão pergunta `Do you want to continue? (y/N)` em vez de parar o
processo com `75`.

## Perguntas comuns

- **Por que `--format` rejeita a inicialização?** Envie por pipe um prompt não vazio; stdin vazio redirecionado também falha no modo daemon.
- **Por que `--resume` sem valor falha num script?** Informe um nome de sessão; o seletor exige um TTY interativo.
- **Por que o `send` falha?** A sessão destinatária precisa continuar rodando com o ouvinte de injeção ativo. Uma sessão apenas
  salva não recebe mensagens.
- **Por que um hook falha?** Os nomes de `--hook` precisam existir em `[[hooks]]`; veja
  [Daemon e hooks](../integration/03-daemon-and-hooks.pt-br.md) para uma configuração completa de hook.

## Ajuda e versão

| Flag | Curta | Descrição |
|------|-------|-------------|
| `--help` | `-h` | Ajuda raiz ou do subcomando. |
| `--version` | `-V` | Flag de versão da raiz; não herdada pelos subcomandos. |

```bash
octomind --version
octomind help tap init
octomind run --help
```

## Mapa do código

Registro da CLI: [main.rs](../../src/main.rs). Structs de argumentos e comportamento: [run.rs](../../src/commands/run.rs),
[config.rs](../../src/commands/config.rs), [server.rs](../../src/commands/server.rs),
[acp.rs](../../src/commands/acp.rs), [tap.rs](../../src/commands/tap.rs), [untap.rs](../../src/commands/untap.rs),
[login.rs](../../src/commands/login.rs), [send.rs](../../src/commands/send.rs),
[vars.rs](../../src/commands/vars.rs),
[workflow.rs](../../src/commands/workflow.rs), [complete.rs](../../src/commands/complete.rs). Schema do arquivo de workflow: [schema.rs](../../src/workflow/schema.rs).
Caminhos de estado: [directories.rs](../../src/directories.rs).

## Veja também

- [Comandos de sessão](02-session-commands.pt-br.md)
- [Referência de configuração](03-config-reference.pt-br.md)
- [Variáveis de ambiente](04-environment-variables.pt-br.md)
- [Workflows](../usage/09-workflows.pt-br.md)
