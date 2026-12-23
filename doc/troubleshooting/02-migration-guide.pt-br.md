# Guia de migração: atualize o Octomind e a configuração

Use este guia para atualizar uma instalação existente do Octomind ou portar uma configuração escrita à mão para o esquema
de configuração atual, versão 32. Ele cobre mudanças na configuração de modelos e ferramentas e a recuperação quando uma atualização não carrega.

## Faça backup e atualize

A carga da configuração pode atualizar o arquivo selecionado antes de qualquer handler de comando rodar, inclusive `config --show` e
`config --validate`. Faça backup do diretório inteiro de configuração primeiro, para incluir os arquivos irmãos.
No Linux/macOS, com o local padrão:

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
cp -R "$migration_config_dir" "${migration_config_dir}.before-upgrade"
octomind config --upgrade
octomind config --validate
```

Escolha um destino de backup livre se `.before-upgrade` já existir. A cadeia de migrações registrada atualiza
arquivos antigos para o esquema `35`; uma versão ausente é tratada como `0`. Ela cria um backup antes de substituir o arquivo
selecionado de forma atômica e imprime o caminho do backup. Só transforma campos que pertencem às suas etapas: um
carimbo de versão atualizado não prova que uma configuração histórica tem todos os campos hoje obrigatórios.

Não edite `version` para forçar ou pular uma migração. Arquivos já atuais não são consertados por `--upgrade`.

### Local do arquivo de configuração

| Configuração | O que ela seleciona |
|---|---|
| Padrão no Linux/macOS | `~/.local/share/octomind/config/config.toml` |
| Padrão no Windows | `octomind\config\config.toml` no Local AppData |
| `OCTOMIND_DATA_DIR` | Raiz de dados de configuração, sessões, credenciais, logs e outro estado persistente |
| `OCTOMIND_CONFIG_PATH` | Arquivo de configuração a carregar/atualizar automaticamente; o diretório pai fornece os TOML irmãos |

Não há busca em locais antigos de configuração. Para migrar um arquivo guardado em outro lugar, defina o caminho completo.
Por exemplo, se o arquivo antigo é `~/.config/octomind/config.toml`:

```bash
cp -R "$HOME/.config/octomind" "$HOME/.config/octomind.before-upgrade"
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

Essa inicialização atualiza automaticamente o arquivo selecionado antes de validar a configuração mesclada. O handler explícito
`config --upgrade` mira `<data-root>/config/config.toml`, mesmo quando `OCTOMIND_CONFIG_PATH` seleciona
outro arquivo; use o comando de validação acima para um caminho personalizado. O `.env` de escopo do usuário continua em
`<data-root>/config/`.

### Dividir uma configuração monolítica

O carregador mescla `config.toml` primeiro, os outros `*.toml` em ordem alfabética e os `mcp-*.toml` em ordem alfabética
por último. Tabelas são mescladas recursivamente; entradas de mesmo nome em arrays como `[[roles]]` e `[[mcp.servers]]` são substituídas
inteiras pela última entrada. Arrays escalares como `server_refs` são substituídos.

Guarde backups fora desse diretório ou com um sufixo que não seja `.toml`. Mova entradas completas de servidor para um
`mcp-servers.toml` irmão, por exemplo:

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []
```

Isso substitui qualquer entrada `runtime` anterior. A cadeia de atualizações versionadas roda no arquivo de configuração selecionado, não em todos
os irmãos; revise também as sobreposições em busca de chaves antigas, papéis duplicados e tipos de servidor.

## Perfil de modelo e formato de provedor

A versão `12` move a antiga string de modelo na raiz e as configurações planas de geração para `[model]`.
Este exemplo completo mantém uma escolha explícita de provedor/modelo:

```toml
[model]
name = "openrouter:anthropic/claude-sonnet-4-6"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

Todos os nomes de modelo exigem o formato `provider:model`. O Octomind faz requisições para duas finalidades próprias, a
conversa principal e a compressão; um papel pode sobrescrever o perfil principal:

| Perfil | Finalidade e herança |
|---|---|
| `[model]` | Base principal completa, obrigatória |
| `[roles.model]` | Sobrescrita parcial das requisições principais daquele papel; campos omitidos herdam o principal |
| `[compression.model]` | Decisões e resumos de compressão; campos omitidos herdam o principal |

A migração da versão `12` renomeia `[compression.decision]` para `[compression.model]` e a chave `model` para `name`.
As configurações de modelo do supervisor que ela aninhava em `[supervisor.model]` sumiram junto com o supervisor na versão 32;
veja [Referência da versão 32](#versão-32-supervisor-virou-um-plugin). O bloco de compressão migrado preenche os
parâmetros ausentes a partir do template; revise esses valores explícitos se você queria que eles acompanhassem mudanças no perfil principal.

Para compartilhar as configurações principais sobrescrevendo só o nome do modelo de compressão, substitua o bloco existente por:

```toml
[compression.model]
name = "octohub:auto"
```

Os mapeamentos de tap e os campos `model` de etapas de workflow continuam strings, não tabelas de perfil. Uma sobrescrita de tap na configuração fica assim:

```toml
[taps]
"developer" = "octohub:auto"
```

Os perfis principal e de compressão distribuídos usam `octohub:auto`. A migração não exige trocar
uma escolha intencional de modelo por esse padrão. Autentique o padrão com:

```bash
octomind login
```

Veja [Provedores](../usage/04-providers.pt-br.md) para as credenciais de cada provedor.

### Chaves de api são só por ambiente

As credenciais de provedor são lidas do ambiente. Remova os blocos legados de provedor com `api_key` depois de
mover as credenciais para o seu ambiente. O `octomind login` guarda `OCTOHUB_API_KEY` no `.env` de escopo do usuário;
`config --api-key` só informa que chaves em arquivo de configuração não são suportadas. Para um provedor alternativo, coloque a chave
emitida por ele:

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

Os valores do `.env` do projeto sobrescrevem os do `.env` do usuário, que sobrescrevem o ambiente do processo. Veja
[Problemas comuns](01-common-issues.pt-br.md#chave-não-encontrada) se uma chave antiga continuar tendo precedência.

## Configuração de papéis

Substitua tabelas legadas de papel nomeado por uma entrada `[[roles]]` completa. Para um papel local usando os servidores embutidos:

```toml
[[roles]]
name = "developer"
system = "You are the project developer. Work in {{CWD}}."
welcome = ""

[roles.model]
name = "openrouter:anthropic/claude-sonnet-4-6"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*"]
```

| Configuração legada | Ação atual |
|---|---|
| Tabelas nomeadas como `[developer]` | Use `[[roles]]` com `name`, `system` e `welcome` |
| `enabled` do papel | Remova; papéis definidos são selecionáveis |
| `enable_layers` ou `workflow` do papel | Remova; use a CLI externa de workflow para orquestração de várias etapas |
| Configurações planas de modelo do papel | Coloque as sobrescritas suportadas em `[roles.model]` |
| `enabled` do MCP | Selecione servidores com `[roles.mcp].server_refs` e conceda ferramentas com `allowed_tools` |

Inicie o papel local acima com:

```bash
octomind run developer
```

O `default` da raiz é `assistant` no template e vale quando `run`, `acp` ou `server` não recebem tag.
Para tornar seu papel local recém-definido o padrão, defina isto antes de qualquer cabeçalho de tabela:

```toml
default = "developer"
```

## Configuração MCP

Use entradas explícitas de servidor no lugar das listas legadas `[mcp].enabled` ou `providers`:

```toml
[mcp]
allowed_tools = []

[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
```

Cada servidor tem tipo, timeout e lista de ferramentas próprios. Selecione servidores estáticos com `server_refs` ou uma correspondência
exata de `auto_bind`. Um `allowed_tools` de papel vazio significa sem filtro de lista de permissões; uma lista não vazia precisa das concessões correspondentes.

### Mudança do namespace de runtime

O conjunto atual de ferramentas embutidas se divide em três servidores:

| Servidor | Ferramentas atuais |
|---|---|
| `core` | `recall`, anunciada quando a atenção de compressão ou a governança dela está ativada |
| `runtime` | `mcp`, `skill`, `capability` |
| `orchestration` | `tap`, `schedule`, `monitor` |

Não há ferramenta MCP `plan`. Um plugin define o plano, e `/plan` o exibe.
Adicione os blocos de servidor ausentes a uma configuração escrita à mão; eles já estão no template:

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []

[[mcp.servers]]
name = "orchestration"
type = "builtin"
timeout_seconds = 30
tools = []
```

O exemplo de papel local acima concede esses servidores. Remova referências e concessões de servidores que você não precisa.
Para delegar, conceda `orchestration:tap` explicitamente. A configuração v36 remove o wrapper ACP padrão;
entradas `[[agents]]` personalizadas exigem migração manual para papéis de tap. Inspecione as ferramentas numa sessão nova:

```text
/mcp list
/plan
```

### Filesystem é externo; servidores de processo usam `stdio`

`filesystem` não é embutido. A configuração padrão não tem entrada de servidor para ele; a configuração de tap/capacidade pode
fornecer um servidor externo. O `server_refs` de um papel sozinho não cria esse servidor.

Se sua configuração declara `filesystem` como `type = "builtin"`, remova esse bloco quando o tap escolhido fornecer o
servidor. Se a configuração do servidor é sua e o `octofs` está instalado, substitua por:

```toml
[[mcp.servers]]
name = "filesystem"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Use o nome exato do papel em `auto_bind`; no papel local acima, mude para `["developer"]`.
Servidores ligados automaticamente também recebem uma concessão curinga quando a lista de permissões do papel não está vazia.

O tipo de servidor em TOML é `"stdio"`, nunca `"stdin"`. A cadeia de atualização não reescreve tipos de servidor nem substitui
declarações embutidas de filesystem. Veja [Problemas comuns](01-common-issues.pt-br.md#ferramenta-não-encontrada) para a ligação estática de papéis.

## Configuração de comandos

Coloque comandos chamados pelo usuário em `[[commands]]`. Esta é a entrada `reduce` distribuída; substitua uma entrada desatualizada
em vez de acrescentar outra com o mesmo nome:

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

`[[layers]]` não existe mais. Apague entradas antigas: `octomind config --validate` as informa como chaves desconhecidas e sai com 1.
O `command` escolhe um processo e um papel ACP; modelo, prompt de sistema e configurações MCP pertencem a esse papel.
O template inclui o papel `reduce` usado acima.

| Campo | Requisito |
|---|---|
| `name`, `description`, `command` | Strings obrigatórias |
| `input_mode`, `output_mode`, `output_role` | Obrigatórios; aqui, todo o histórico é substituído pela saída do assistente |
| `workdir` | Opcional; o padrão é `"."` |

Remova os campos legados `builtin`, `enabled`, `enable_tools`, `model` e `max_tokens`. Rode o comando
dentro de uma sessão com:

```text
/run reduce
```

### Migração da configuração de workflows

`[[workflows]]` na configuração principal e os campos `workflow` de papel não são o esquema atual de workflow.
Porte definições legadas para arquivos independentes usando [Workflows](../usage/09-workflows.pt-br.md).
Você pode rodar um arquivo pelo shell com `octomind workflow <file.toml>` ou usar `/workflow <name> <input>`
dentro de uma sessão em workflows de tap. Depois de salvar um arquivo independente como `workflow.toml` no projeto:

```bash
octomind workflow workflow.toml --dry-run
printf '%s\n' 'Review the project and summarize the findings.' | octomind workflow workflow.toml --format jsonl
```

`--dry-run` valida a definição e imprime um plano sem executar etapas. A execução exige stdin não vazio;
`--format jsonl` expõe os resultados das etapas e o custo agregado no stdout. Deixe os arquivos de workflow fora do diretório de configuração,
onde todo `.toml` seria tratado como configuração.

## Comandos da CLI e de sessão

`octomind run` recebe uma tag opcional, não um argumento de mensagem. Para portar uma invocação de disparo único, envie o prompt por pipe:

```bash
printf '%s\n' 'Explain this project.' | octomind run --format plain
```

| Comando | Comportamento atual |
|---|---|
| `/save` | Não suportado; as sessões são salvas automaticamente, inclusive na saída normal da CLI |
| `/skill` | Lista skills; um número escolhe a página, `*` filtra, um nome exato alterna a ativação |
| `/plan` | Exibição somente leitura do plano definido por um plugin; sem plugin não há plano |
| `/done` | Força a compressão numa fronteira explícita de tarefa |
| `/help` | Mostra a lista de comandos da sessão |

Para descoberta e inspeção:

```text
/help
/skill
/skill 2
/skill *review*
/plan
```

Para alternar uma skill, troque `NAME` por um nome exato retornado por `/skill`:

```text
/skill NAME
```

Veja [Comandos de sessão](../reference/02-session-commands.pt-br.md) para a lista completa de comandos.

## Perguntas comuns sobre atualização

### Por que a validação falha antes de o `--upgrade` rodar?

A CLI carrega e valida a configuração antes de despachar o comando. TOML inválido ou um arquivo irmão incompatível pode
parar tudo ali. Conserte o arquivo citado no erro, compare os campos obrigatórios com
[o template](../../config-templates/default.toml) e tente de novo:

```bash
octomind config --validate
```

Um arquivo já carimbado `35` não é migrado de novo. Não baixe a versão para consertar campos ausentes; restaure os
campos ausentes a partir do template nas tabelas corretas. Em especial, coloque as chaves escalares de compressão antes dos cabeçalhos aninhados
`[compression.attention]` ou `[compression.model]`.

### Por que um papel ou servidor perdeu configurações?

Uma entrada posterior de array com o mesmo nome substitui a anterior inteira. Inspecione todos os `.toml` irmãos, especialmente os
`mcp-*.toml`, e mantenha completa a entrada de papel/servidor que tem precedência. Depois inspecione a configuração carregada e uma sessão nova:

```bash
octomind config --show
octomind run
```

```text
/mcp full
```

### Como recuperar a configuração anterior?

Use a cópia do diretório feita antes de atualizar. No Linux/macOS, depois de parar as sessões que podem salvar a configuração,
mova o diretório atualizado para o lado e copie o backup para o lugar (escolha um destino `.after-upgrade` livre):

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
mv "$migration_config_dir" "${migration_config_dir}.after-upgrade"
cp -R "${migration_config_dir}.before-upgrade" "$migration_config_dir"
```

Num local personalizado, use o diretório que você copiou. Iniciar o binário atual contra a configuração antiga restaurada
a atualiza de novo. Uma configuração mais nova que o esquema suportado pelo binário é rejeitada; use um binário compatível
ou o backup correspondente em vez de mudar o número da versão.

## Referência da migração de compressão e supervisor

Estas são transformações implementadas pela cadeia registrada; não há necessidade de aplicá-las à mão numa
configuração principal antiga suportada:

| Versão de destino | Transformação |
|---|---|
| `3` | Adiciona `compression.analysis_findings_max_tokens` e a configuração de atenção quando ausentes |
| `4` | Substitui `compression.pressure_levels` por `threshold` |
| `5` | Adiciona as configurações ausentes de barreira e plano do supervisor |
| `6` | Remove configurações obsoletas de dicas de compressão |
| `7` | Remove judges, delegate gate, ajustes de detectores e orçamentos de barreira/plano obsoletos do supervisor |
| `8` | Remove `compression.decision.ignore_cost` |
| `9` | Adiciona `supervisor.condense.adaptive` (padrão do template `false`) |
| `10` | Remove `backend`, `store` e `retrieve` do aprendizado; o aprendizado do supervisor usa arquivos |
| `11` | Adiciona `supervisor.learning.evolution.enabled` (padrão do template `false`) |
| `12` | Aninha os perfis de modelo e remove as configurações de modelo separadas dos subsistemas do supervisor |
| `18` | Adiciona os limites de controle em sombra de `supervisor.learning.evolution` (`min_samples`, `noise_margin`, `cost_allowance`, `cost_per_gain`, `max_trial_uses`) |
| `14`–`17`, `19` | Etapas antigas de inserção de tabelas de avaliação; valores legados existentes são traduzidos pela versão 22 |
| `20` | Adiciona a seção de calibração de tempo |
| `21` | Adiciona a seção opcional de hindsight |
| `22` | Move o roteamento de avaliação para `[decision]`; combina, com um OU lógico, os seis interruptores legados do supervisor em `decision.supervisor` |
| `27` | Adiciona a seção opcional de advise |
| `32` | Remove `[supervisor]` e `[decision]`, move `max_identical_rounds` para a raiz, adiciona a entrada do plugin Besydr; veja abaixo |
| `35` | Reescreve as tags aposentadas do tap comunitário para os agentes atuais (por exemplo, `content:editor` para `writer`) em `default`, chaves de `[taps]`, `roles` de plugin e `auto_bind` de MCP, no `config.toml` e nos outros `.toml` ao lado; toda outra tag, inclusive uma variante de tap privado como `acme:reviewer`, fica como está. Imprime uma linha por tag reescrita. Também remove um papel local `assistant` igual ao que o template antigo distribuía (um alterado fica, com um aviso de que esconde o agente de tap) e adiciona `registry.tap` e `registry.ref` a partir do template |

A versão `22` preserva os valores e comentários legados de modelo, recall, skills, capacidades e compressão.
Os antigos interruptores de autorizador, condense, distill, plano, gate e evolução viram uma única flag `supervisor`: qualquer interruptor
verdadeiro ativa as decisões do supervisor e a avaliação da evolução elegíveis. Flags obrigatórias ausentes vêm do template;
valores malformados e tabelas antigas/novas em conflito abortam a atualização antes de qualquer escrita. Tabelas legadas não migradas em
fronteiras de arquivo único, de sobrescrita de diretório ou de manifesto de agente são rejeitadas. `decision.model` vazio ou ausente desativa
o roteamento; os cinco booleanos continuam obrigatórios, e chaves de decisão desconhecidas são rejeitadas.

A versão `4` preserva um limite existente; senão, usa o menor limite antigo de nível de pressão, ou o
valor do template quando não há limite antigo.

O gatilho de compressão distribuído é `120000` tokens. Para restaurar a configuração atual de compressão, atualize esta chave na
tabela existente; isto é um fragmento, não uma configuração completa:

```toml
[compression]
threshold = 120000
```

### Versão 32: supervisor virou um plugin

Antes da versão 32, o octomind tinha um supervisor embutido: a verificação de conclusão, a autorização de ferramentas, lições aprendidas com
as sessões, a condensação de saídas longas de ferramenta, um gerente de planos e skills e regras geradas. Esse código saiu do
octomind. O [Besydr](https://besydr.com/docs), um programa separado, faz esse trabalho como plugin. A atualização para a versão 32
faz o seguinte no `config.toml`:

| Mudança | Detalhe |
|---|---|
| `[supervisor]`, todas as tabelas `[supervisor.*]` e `[decision]` são removidas | O Octomind não as lê mais. |
| As tabelas removidas são guardadas | Sem alterações, comentários inclusive, em `besydr-carry/supervisor.toml` no diretório de configuração, ao lado do `config.toml`. O Besydr lê esse arquivo uma vez, na primeira execução, e passa as configurações para o próprio arquivo de configuração. O arquivo só é escrito quando a configuração antiga tinha uma das duas tabelas. Uma mensagem com o caminho é impressa na atualização. |
| `max_identical_rounds` vai para a raiz | O valor de `supervisor.max_identical_rounds` é mantido; o octomind ainda para sozinho as rodadas repetidas de ferramenta. |
| Uma entrada `plugins` chamada `besydr` é adicionada | A menos que um plugin com esse nome já esteja listado. Se você tinha `supervisor.enabled = false`, a entrada recebe `enabled = false`. |

O Besydr se instala no primeiro uso: quando o programa `besydr` não é encontrado, o octomind o baixa da release assinada
que a entrada nomeia e nunca o atualiza sozinho. As lições que o octomind aprendeu antes são importadas pelo Besydr na primeira
execução. O comando `/learning` agora vem do plugin, e o comando oculto `octomind distill` sumiu.
O comando `octomind evaluate` foi removido. O Octomind não tem modelo de avaliação próprio; o Besydr responde aos julgamentos.

Para continuar rodando o octomind como um loop de agente simples, defina `enabled = false` na entrada `besydr` ou apague-a; veja
[Plugins](../usage/14-supervisor.pt-br.md) e [Referência de configuração](../reference/03-config-reference.pt-br.md#plugins).

## Veja também

- [Problemas comuns](01-common-issues.pt-br.md) — solução de problemas de credenciais, MCP, sessões e transportes
- [Configuração](../usage/03-configuration.pt-br.md) — layout e merge da configuração
- [Referência de configuração](../reference/03-config-reference.pt-br.md) — campos e padrões atuais
- [Ferramentas MCP](../usage/07-mcp-tools.pt-br.md) — configurar servidores e acesso a ferramentas
- [Workflows](../usage/09-workflows.pt-br.md) — definições independentes de workflow
