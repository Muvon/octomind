# Configuração: modelos, papéis e MCP em TOML

Configure modelos, papéis, ferramentas e limites de execução do Octomind em TOML, incluindo locais de arquivos, ordem de merge e
sobrescritas. Este guia é para quem mantém a própria configuração TOML.

## Criar e inspecionar a configuração

O Octomind cria a configuração padrão automaticamente quando não existe nenhum TOML. Você também pode criá-la ou
inspecioná-la explicitamente:

```bash
octomind config             # create config.toml when absent
octomind config --show      # display key effective settings
octomind config --validate  # validate the merged configuration
octomind config --upgrade   # run the current migration explicitly
octomind configure          # interactive provider, credentials, and model setup
```

No primeiro início interativo de `octomind` ou `octomind run` sem configuração, o assistente oferece o hub do Octomind, seu próprio
provedor ou pular antes de gravar o template. `octomind configure` edita só os nomes dos modelos principal e de compressão,
preservando comentários e outras configurações; as credenciais ficam à parte no `.env` do usuário.
Se você escolher o seu próprio provedor, ele também oferece configurar os modelos do Besydr, o programa que confere o
trabalho do agente, quando o Besydr está instalado.

O template padrão vem embutido no binário a partir de `config-templates/default.toml`. Configurações antigas são atualizadas
automaticamente na carga; uma migração grava um backup versionado ao lado do original antes de substituí-lo.

## Locais dos arquivos

| Plataforma | Diretório de dados | Arquivo principal |
|----------|----------------|------------------|
| macOS | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Linux | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Windows | `%LOCALAPPDATA%/octomind/` | `%LOCALAPPDATA%/octomind/config/config.toml` |

O diretório de dados também guarda sessões salvas, logs, cache e taps. Duas variáveis de ambiente
movem a configuração e o estado:

| Variável | Efeito |
|----------|--------|
| `OCTOMIND_DATA_DIR` | Substitui o diretório de dados da plataforma para configuração e outro estado persistente |
| `OCTOMIND_CONFIG_PATH` | Seleciona um arquivo principal específico; o pai dele vira o diretório de merge de vários arquivos |

Para uma instalação persistente separada, defina o diretório de dados antes de iniciar o Octomind:

```bash
OCTOMIND_DATA_DIR="$HOME/.local/share/octomind-demo" octomind config --show
```

Para carregar uma configuração alternativa existente, use o caminho absoluto. Todos os TOML ao lado dela também são carregados:

```bash
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

`OCTOMIND_CONFIG_PATH` não move as credenciais: o `.env` do usuário continua em `<data-dir>/config/`. Os sockets
e arquivos PID locais usam o diretório de runtime/temporário do sistema, não `OCTOMIND_DATA_DIR`.

Com um caminho de configuração personalizado, `config --show` ainda rotula a saída com o caminho padrão, e
`config --upgrade` mira esse caminho padrão. A carga normal migra o arquivo personalizado selecionado automaticamente.

## Configurações centrais

As configurações raiz distribuídas começam assim. Edite essas chaves existentes antes de qualquer cabeçalho de tabela TOML; não as acrescente
abaixo de `[model]`. Deixe `version` para o sistema de migração.

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"

mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false

enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
auto_capabilities = true
```

O valor `default` é a tag usada quando `octomind run` não recebe tag. `assistant` é o agente assistente global do
`muvon/tap` embutido. Um papel local em `[[roles]]` com o mesmo nome de um agente de tap tem prioridade sobre ele.

Liste os temas e escolha um com:

```bash
octomind config --list-themes
octomind config --markdown-theme dark
```

Para todo campo raiz e regra de validação, veja a [Referência de configuração](../reference/03-config-reference.pt-br.md).

## Perfis de modelo e finalidades

O próprio Octomind chama um modelo para duas coisas:

| Finalidade | Configuração | Usada em |
|---------|---------------|----------|
| `main` | `[model]` | A conversa da sessão ativa e o keepalive do cache dela |
| `compression` | `[compression.model]` | Decisões e resumos de compressão de conversa |

`[model]` define todos os campos, e os outros perfis partem dele:

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

`[compression.model]` e `[roles.model]` aceitam os mesmos campos como sobrescritas parciais; valores omitidos herdam de
`[model]`. O template distribuído dá à compressão um perfil completo próprio, chamado `octohub:auto`. Um plugin como
o Besydr escolhe os próprios modelos na configuração dele, não aqui. Os dois modelos do Besydr são `octohub:auto` por
padrão, o que exige login no hub; quando você escolhe o seu próprio provedor, `octomind configure` oferece defini-los.

Nomes de modelo precisam usar `provider:model`. Na CLI interativa, a precedência do nome do modelo é:

```text
runtime override > active role profile > tap model mapping > main [model]
```

Por exemplo, depois de configurar a credencial do provedor:

```bash
octomind run -m 'openai:gpt-5.6-sol'
```

Isso muda o nome do modelo da sessão. A compressão mantém o próprio perfil de modelo; configure-o também ao
sair do hub do Octomind. Veja [Provedores de IA](04-providers.pt-br.md#use-suas-próprias-chaves).

## Papéis e tags

Um nome seleciona uma entrada local de `[[roles]]` ou então um agente de tap com esse nome. A tag de um agente de tap é `<namespace>` para o agente base de um namespace (`developer`) ou `<namespace>:<variant>` para uma variante de um tap privado (`acme:reviewer`); `<namespace>:default` é o agente base. Veja [Papéis](06-roles.pt-br.md)
para exemplos completos, herança de perfil e permissões de ferramentas.

## Servidores MCP

O registro padrão declara três servidores MCP embutidos:

| Servidor | Grupo de ferramentas |
|--------|------------|
| `core` | `recall` quando a atenção de compressão ou a governança dela está ativada |
| `orchestration` | Ferramentas de tap, agendamento e monitor |
| `runtime` | Gerenciamento de MCP, skills e capacidades |

Servidores externos usam `http` ou `stdio`. No stdio, defina `PROJECT_MCP_COMMAND` com o caminho absoluto do executável do seu servidor
MCP instalado; este exemplo supõe que ele fala MCP no stdio sem argumentos. Adicione os argumentos necessários a `args`
se for preciso. Exporte o caminho no shell que vai iniciar o Octomind (troque pelo caminho informado por você):

```bash
export PROJECT_MCP_COMMAND="/path/to/installed/mcp-server"
```

Salve esta definição como `mcp-project.toml` no diretório de configuração:

```toml
[[mcp.servers]]
name = "project_tools"
type = "stdio"
command = "{{ENV:PROJECT_MCP_COMMAND}}"
args = []
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Depois inicie o papel correspondente e inspecione o servidor:

```bash
octomind run developer
```

```text
/mcp
```

`auto_bind` corresponde a nomes exatos de papel. Numa referência recém-adicionada, ele
também adiciona uma concessão `project_tools:*` quando o papel tem uma lista de permissões não vazia. Só registrar não ativa um servidor;
use `auto_bind` ou o `server_refs` de um papel. Valores de cabeçalho HTTP aceitam `{{ENV:KEY}}`; sem um cabeçalho `Authorization`
explícito, o cliente HTTP pode
usar a descoberta de autorização MCP. Veja [Ferramentas MCP](07-mcp-tools.pt-br.md) e a [Referência de
configuração](../reference/03-config-reference.pt-br.md#mcp) para a configuração HTTP.

## Configuração em vários arquivos

O Octomind mescla todo arquivo `*.toml` do diretório de configuração selecionado:

1. `config.toml` é carregado primeiro.
2. Os outros arquivos TOML comuns são carregados em ordem alfabética.
3. Arquivos chamados `mcp-*.toml` são carregados por último; `mcp.toml` é um arquivo comum.
4. Tabelas são mescladas recursivamente e valores escalares posteriores substituem os anteriores.
5. Arrays de tabelas são concatenados; entradas com o mesmo `name` são deduplicadas, mantendo a última.
6. Outros arrays são substituídos pelo valor posterior.

Isso torna um arquivo como `mcp-project.toml` uma sobrescrita explícita de um servidor de mesmo nome declarado antes. A última
entrada de array com o mesmo nome substitui a entrada inteira, então repita todos os campos obrigatórios do servidor ou papel. Só o nome de arquivo literal
`config.toml` tem prioridade máxima, mesmo com `OCTOMIND_CONFIG_PATH` definida.

Por exemplo, coloque esta sobrescrita parcial em `settings.toml` ao lado de `config.toml` e valide o resultado mesclado:

```toml
log_level = "debug"

[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## Recarregar um processo em execução (Unix)

Antes de enviar SIGHUP, confirme que o processo em execução é o Octomind 0.80.2 ou mais novo. Versões antigas podem encerrar
com SIGHUP. Se você não conseguir confirmar a versão em execução, não envie o sinal.

Depois de salvar os arquivos de configuração, envie SIGHUP ao processo do Octomind:

```bash
kill -HUP <pid>
```

Ao receber SIGHUP, `octomind run` interativo e em daemon, `octomind acp` e `octomind server`
releem o diretório de configuração original na ordem de merge usual, com as sobrescritas
`-c` originais. Recarregar não cria nem migra arquivos nem relê o `.env`.
Se o processo rejeitar uma recarga, ele informa o motivo no stderr ou nos logs do serviço
e mantém ativa a última configuração aceita. Corrija os arquivos e envie o sinal de novo.
Modelos padrão e de papéis configurados alterados, sobrescritas de modelo `[taps]`
novas ou alteradas e modelos de compressão explícitos novos ou alterados (`[compression.model]`
`name`) precisam passar na mesma verificação local de credencial de uma sessão nova. Remover uma sobrescrita de modelo de tap
ou uma sobrescrita explícita do modelo de compressão exige reinício, porque o modelo que assume no lugar
pode depender da definição de agente carregada na inicialização.
Seleções inalteradas não são verificadas de novo na publicação, e nenhum provedor é
contatado. Com arquivos de configuração divididos, termine de escrever todos antes de enviar o sinal.

O mesmo processo continua rodando, e as sessões e conexões WebSocket existentes
ficam abertas. Sessões novas e a próxima requisição ou turno de inbox usam as mudanças aceitas,
como padrões de modelo, limites de requisição e comandos configurados. Turnos em andamento
mantêm a configuração.

Uma sessão existente mostra um aviso quando aplica a recarga, não quando o sinal
chega. A CLI o escreve no stderr; JSONL e WebSocket enviam um frame `status`,
e o ACP envia uma atualização de pensamento do agente. O aviso cita o modelo novo se ele mudou,
ou o modelo mantido e o motivo se a sessão não pôde trocar. Na CLI, esse aviso
é destacado em amarelo quando a cor está ativada.

Transcrições existentes mantêm as mensagens iniciais de sistema e boas-vindas. Escolhas
explícitas de modelo da sessão (inclusive `--model` e `/model`) e modelos restaurados
do disco são preservados, assim como sobrescritas de `/loglevel` no WebSocket (inclusive ao
trocar de papel) e os modos de saída estruturada de WebSocket e ACP. Se um perfil novo
não puder impor o schema JSON de uma sessão existente ou o modelo substituto falhar na
validação de credencial do provedor, essa sessão mantém o modelo e as configurações
de requisição anteriores e adota as outras configurações recarregáveis. Uma recarga compatível posterior pode
atualizar o perfil. Clientes WebSocket que usam `commands_v1` recebem um menu de comandos atualizado
na próxima vinculação de sessão, não quando o sinal chega.

Reinicie para mudar a lista de papéis ou o papel padrão, entradas de servidor MCP
(incluindo URLs, comandos, ferramentas e timeouts), permissões de ferramentas de papel ou globais,
o code mode, mapeamentos de capacidades ou concessões automáticas, ou interruptores de atenção/governança
que afetem ferramentas. O sandbox, definições de plugins, telemetria, a origem do tap
embutido, o endereço de escuta do WebSocket, origens permitidas e o token de conexão são
configurações de inicialização. Mudanças em `skills.auto_activation`, definições de webhook
(`[[hooks]]`) ou `max_session_tokens_threshold` também exigem reinício; uma recarga
com qualquer uma dessas mudanças é rejeitada por inteiro. Recarregar não reinicia as conexões
MCP existentes nem reconstrói os mapas de ferramentas. O Windows não suporta esse sinal.

## Sobrescritas de tap e capacidade

`[capabilities]` escolhe um arquivo de provedor dentro de um tap. Quando uma capacidade não tem sobrescrita, o nome do provedor é
`default`:

```toml
[capabilities]
codesearch = "octocode"
```

`[taps]` muda só o nome do modelo de um agente de tap; o resto do perfil principal continua herdado até um perfil de papel
ativo sobrescrevê-lo:

```toml
[taps]
"developer" = "ollama:glm-5.3"
```

Estes exemplos exigem o arquivo do provedor de capacidade escolhido num tap e o modelo escolhido no Ollama. Aplique uma das
sobrescritas à tabela existente e rode:

```bash
octomind run developer
```

O tap embutido e a revisão dele a servir são definidos com `[registry] tap` e `ref`; veja a [Referência de configuração](../reference/03-config-reference.pt-br.md).

## Instruções de projeto e variáveis de template

Quando existe `AGENTS.md` no diretório de trabalho, o Octomind carrega o conteúdo não vazio numa sessão nova como instruções
do projeto e expande os mesmos marcadores usados no texto de `system` e `welcome` dos papéis.

Por exemplo, coloque este texto no `AGENTS.md` do projeto:

```text
Working directory: {{CWD}}
Explain your proposed changes before editing files. Preserve unrelated changes.
```

| Marcador | Valor |
|-------------|-------|
| `{{CWD}}` | Diretório de trabalho atual |
| `{{ROLE}}` | Papel ativo, ou `unknown` quando nenhum papel foi informado na expansão |
| `{{DATE}}` | Data e fuso atuais |
| `{{SHELL}}` | Informações do shell atual |
| `{{OS}}` | Informações do sistema operacional |
| `{{BINARIES}}` | Ferramentas de desenvolvimento detectadas |
| `{{GIT_STATUS}}` | Status do Git, ou string vazia quando indisponível |
| `{{GIT_TREE}}` | Árvore de arquivos do projeto, ou string vazia quando indisponível |
| `{{README}}` | Conteúdo do README da raiz, ou string vazia quando indisponível |
| `{{SYSTEM}}` | Informações combinadas de shell, SO, diretório e ferramentas |
| `{{CONTEXT}}` | Contexto combinado de README, status do Git e árvore de arquivos |

Inspecione os valores de contexto com:

```bash
octomind vars            # list names
octomind vars --preview  # preview values (-p)
octomind vars --expand   # print full values (-e)
```

O `octomind vars` informa também `{{HOME}}`, mas `{{HOME}}` não é expandido em prompts de papel nem no `AGENTS.md`.
Por outro lado, a expansão de prompt de papel suporta `{{ROLE}}`, enquanto o comando `vars` avulso não tem valor de papel ativo para
listar.

## Solução de problemas

**Por que uma edição na configuração é ignorada?** Confira os arquivos posteriores no diretório de merge e se a chave está abaixo do
cabeçalho de tabela certo. Valide depois de editar:

```bash
octomind config --validate
octomind config --show
```

**Por que minha credencial exportada perde para outro valor?** A ordem de carga é ambiente do shell, depois o
`<data-dir>/config/.env` do usuário, depois o `.env` do diretório de trabalho; cada arquivo posterior sobrescreve os valores anteriores. Veja [Provedores de
IA](04-providers.pt-br.md#precedência-dos-arquivos-de-ambiente) para exemplos.

## Veja também

- [Referência de configuração](../reference/03-config-reference.pt-br.md) — referência completa de campos
- [Variáveis de ambiente](../reference/04-environment-variables.pt-br.md) — variáveis de execução e credenciais
- [Provedores de IA](04-providers.pt-br.md) — gateways de modelo e configuração de provedores
- [Compressão](08-compression.pt-br.md) — comportamento e configuração da compressão
- [Plugin Besydr](14-supervisor.pt-br.md) — a lista `plugins` e o que o Besydr faz pelo octomind
- [Workflows](09-workflows.pt-br.md) — configuração de workflows externos
