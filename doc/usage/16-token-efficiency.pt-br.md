# Eficiência de tokens: reduza o uso e o custo de tokens de LLM

Use este guia para reduzir o uso de tokens de LLM com schemas de ferramentas enxutos, capacidades sob demanda e
inspeção do contexto que a sessão envia. Ele cobre a ativação em execução, o descarte de ferramentas (descarregar
ferramentas de novo) e os limites desses mecanismos.

## Primeiros passos

Comece com um papel que tenha as ferramentas de runtime, inspecione as ferramentas disponíveis e depois peça a capacidade de que precisa:

```bash
octomind run developer
```

```text
/mcp full
Use the capability tool to list the database tools available to this role.
```

Capacidades são pacotes de taps instalados. Carregar menos pacotes opcionais pode reduzir o contexto de schemas de ferramentas; a economia
depende dos schemas em si. Os servidores estáticos do papel ficam fora do descarte em execução.

## Configurar a ativação

São configurações de nível raiz; coloque-as antes de qualquer tabela TOML na configuração existente:

```toml
auto_capabilities = true
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
```

| Configuração | Padrão distribuído | Uso |
|---------|----------------:|-----|
| `auto_capabilities` | `true` | Associa a intenção nova do usuário a gatilhos de capacidade antes das requisições |
| `mcp_response_tokens_threshold` | `20000` | Limita o contexto de cada resultado de ferramenta |
| `max_session_tokens_threshold` | `300000` | Teto configurado do contexto da sessão, também limitado pela capacidade do modelo |

Para a compressão do histórico, veja [Compressão](08-compression.pt-br.md). A condensação de resultados de ferramenta grandes demais é feita pelo plugin
Besydr, não pelo Octomind; veja [Plugin Besydr](14-supervisor.pt-br.md) e [as mecânicas do Besydr](https://besydr.com/docs/mechanics).
O descarte de capacidades não encolhe o texto anterior da conversa.

### Anatomia de uma capacidade

Cada capacidade são dois tipos de arquivo:

- **`config.toml`** — metadados no nível da capacidade, compartilhados por todos os providers. Contém o array **obrigatório** `triggers = [...]`
  (as frases que comandam a ativação automática e o `discover`) e um array **opcional** `domains = [...]` (os namespaces
  que podem carregá-la; um namespace é a tag do agente sem o `:<variant>`). Se o `config.toml` faltar ou não tiver um array `triggers` de strings não vazio, a capacidade não
  resolve.
- **`<provider>.toml`** — a ligação MCP específica do provedor: `[[mcp.servers]]`, `server_refs`, `allowed_tools` e `[deps]`.
  O nome do provedor vem do mapa de configuração `[capabilities]` (`<name> = "<provider>"`) e é `default` por padrão,
  então o arquivo de fallback é `default.toml`.

Os gatilhos ficam no `config.toml`, nunca no arquivo de provider. Por exemplo, num tap local seu, crie
`project-tools/capabilities/project-read/config.toml`. Primeiro crie o diretório:

```bash
mkdir -p project-tools/capabilities/project-read
```

```toml
triggers = ["read project files", "inspect repository contents", "find the source file"]
domains = ["developer"]
```

Com um executável `octofs` instalado no PATH, `project-tools/capabilities/project-read/default.toml` pode conter:

```toml
[roles.mcp]
server_refs = ["project-files"]
allowed_tools = ["project-files:view"]

[[mcp.servers]]
name = "project-files"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
```

Aqui `[roles.mcp]` é o schema do arquivo de provedor da capacidade; não é uma declaração de papel na sua configuração. Registre
o diretório do tap que contém esses arquivos e comece uma sessão nova:

```bash
octomind tap myorg/project-tools ./project-tools
octomind run developer
```

Referências nomeadas podem ser simples (`project-read`), fixadas no tap base (`octomind/memory-read`) ou fixadas na
organização de um tap conectado (`myorg/project-read`). O primeiro tap conectado dessa organização tem precedência. Sobrescritas de provedor
em `[capabilities]` usam o nome simples, mesmo em referências fixadas. Para escolher explicitamente o provedor `default.toml`
do exemplo:

```toml
[capabilities]
project-read = "default"
```

## A ferramenta `capability`

Uma ferramenta MCP `runtime` embutida. O servidor `runtime` hospeda `mcp`, `skill` e `capability`; `orchestration`
hospeda `tap`, `schedule` e `monitor`; `core` expõe `recall` sob condições. Planejamento não é ferramenta: um plugin é o dono
(veja [Plugin Besydr](14-supervisor.pt-br.md)).

| Ação | Descrição |
|--------|-------------|
| `list` | Mostra todas as capacidades instaladas (no domínio atual). As ativas são marcadas. |
| `discover` | Busca semântica: `intent="read project files"` pontua capacidades por similaridade de gatilhos, descarta o que estiver no piso de ruído de cosseno 0.2 ou abaixo e retorna até as 5 melhores. |
| `enable` | Registra e conecta os servidores MCP de uma capacidade. As ferramentas ficam disponíveis nas requisições seguintes ao modelo. |
| `disable` | Remove a ativação em execução e as contribuições de ferramentas; servidores compartilhados/estáticos continuam ativados. |

Passe um objeto de argumentos por chamada à ferramenta MCP `capability`. Os exemplos de enable/disable usam a capacidade local
`project-read` acima:

```json
{"action":"list"}
```

```json
{"action":"discover","intent":"read the project source files"}
```

```json
{"action":"enable","name":"project-read"}
```

```json
{"action":"disable","name":"project-read"}
```

`enable` e `disable` são idempotentes. O ativador automático e o pré-carregamento por ambiente usam esse registro de runtime. Capacidades declaradas por skills
usam um caminho à parte de carga de servidores/contagem de referências. O limite de quatro capacidades ativas no modo direto
(`mcp.code_mode = false`, veja [Descarte LRU](#descarte-lru)) não as governa. LRU significa a menos usada recentemente.

**Domínios.** A listagem, a descoberta e a nova ativação por nome são restritas ao *domínio* da sessão atual — o nome
da tag do papel ativo sem o `:<variant>` (por exemplo, `developer` em `developer:acme`). Uma capacidade com lista `domains` não vazia só
é visível a papéis nesses domínios; uma lista vazia significa universal. `list` e `discover` omitem em silêncio as capacidades fora
do domínio, e `enable` **falha** para uma delas (retornando um erro que cita o papel que você precisaria rodar). Veja [Filtro por
domínio](#filtro-por-domínio) abaixo.

### O que "ativar" faz de fato

Para cada bloco `[[mcp.servers]]` no `<provider>.toml` resolvido da capacidade:

1. Calcula um filtro de ferramentas por servidor a partir do `allowed_tools` da capacidade — prefixos de namespace (`playwright:*`) são
  reduzidos aos nomes simples (`*`); padrões restritos a outros servidores são descartados.
2. Ramifica conforme o servidor já esteja na configuração **estática** do papel:
   - **Já estático** (o `capabilities = [...]` do manifesto do agente o trouxe na inicialização): o servidor já está
     rodando, então não o registramos de novo. Estendemos o filtro efetivo por servidor do papel via
     `runtime_overlay::set_capability_extras` e registramos as ferramentas nomeadas dessa capacidade no mapa global para o despacho
     roteá-las. Como o servidor pertence ao papel, o descarte nunca o derruba — só as ferramentas acrescentadas pela capacidade
     são retiradas.
   - **Totalmente dinâmico** (a capacidade trouxe o servidor em execução): registra-o no registro dinâmico e o
     `dynamic::enable_server` o conecta, busca a lista de ferramentas, aplica o filtro e registra as ferramentas resultantes.
3. A capacidade é registrada no conjunto ativo com seus registros `(server, tools)`. Só o modo direto registra `last_used`.

Capacidades sem bloco `[[mcp.servers]]` mas com uma lista `[deps].require` não vazia são capacidades de toolchain (por exemplo,
`programming-nodejs`): a ativação roda os instaladores de dependências, e *isso* é a ativação. São acompanhadas no registro ativo com lista de servidores vazia.

## Ativação automática determinística

Perguntar ao modelo "você precisa de uma ferramenta de banco de dados?" antes de cada turno queimaria um turno de roteamento por mensagem. Em vez disso,
o Octomind gera o embedding da mensagem do usuário e o compara com os gatilhos escritos à mão no `config.toml` de cada capacidade.
Sem LLM no loop de roteamento.

### Quando roda

Dentro de `prepare_for_api_call`, no preparo da requisição (a própria ativação exige intenção nova do usuário):

```text
user message arrives
  → skill activation
  → optional input pipe
  → prepare_for_api_call
       ├─ compression check
       ├─ if config.auto_capabilities:    ← master toggle (default true)
       │     auto_activate_capabilities   ← here
       └─ system message caching
  → API call
```

`auto_capabilities = true` no `default.toml` é o interruptor geral desse caminho. Defina `false` para desativar o caminho automático
antes da requisição. Chamadas enable por nome, pré-carregamento por ambiente, capacidades declaradas por skills e a ação explícita de intenção
de capacidade do `tap` continuam sendo caminhos de ativação separados. Esta última aceita este objeto de argumentos na ferramenta
MCP `tap` e avalia skills/capacidades para o prompt fornecido:

```json
{"action":"capability","prompt":"read the project source files"}
```

É uma operação nula silenciosa quando:

- `config.auto_capabilities` é `false` (a chamada toda depende do interruptor geral).
- A última mensagem da sessão não é uma mensagem nova do usuário (por exemplo, no meio de um loop de ferramentas).
- A mensagem limpa do usuário tem menos de `MIN_INTENT_NON_WS_CHARS` (8) caracteres não vazios — respostas curtas
  como `ok` ou `do it` são suprimidas porque geram embeddings ruidosos que podem passar do limite
  contra um gatilho sem relação por coincidência.
- O modelo de embedding local (`muvon/octomind-embed`) ainda não está pronto (ainda baixando na primeira execução).
- Nenhuma capacidade inativa elegível tem gatilhos e todas as variáveis de ambiente obrigatórias.
- Nenhuma pontuação passa do filtro.

### Como decide

```text
1. Strip XML blocks (skill injections, <log> pastes, <instructions>, etc.)
   from the user message so pasted content does not drive matches.

2. Bail if the cleaned intent has < 8 non-whitespace chars.

3. Drop out-of-domain capabilities (current role's domain), then keep
   only inactive ones whose required environment variables are set.

4. Embed the (cleaned) intent once.

5. For each remaining capability:
     - Embed its triggers (cached by content hash; free after first turn).
     - Score = mean of top-3 cosines between intent and trigger vectors.

6. Margin gate:
     activate iff   top1 >= 0.68   AND   top1 - top2 >= 0.05.

7. On a hit, register + enable the capability's MCP servers directly.
   Subsequent model requests receive the changed tool surface.
```

| Constante | Valor | Finalidade |
|----------|-------|---------|
| `AUTO_ACTIVATE_THRESHOLD` | `0.68` | Mínimo da média das 3 maiores similaridades de cosseno para a ativação automática. |
| `AUTO_ACTIVATE_MARGIN` | `0.05` | Distância exigida entre o 1º e o 2º. Evita ligar um concorrente quase empatado. |
| `AUTO_ACTIVATE_TOP_K` | `3` | Número de gatilhos na média por capacidade. A média do top-K suaviza um gatilho ruidoso isolado e ainda premia gatilhos alinhados com o autor. |

São constantes de compilação em `src/mcp/runtime/capability.rs`; os fixtures de roteamento ficam em
`src/mcp/runtime/capability_inline_tests.rs`.

### Por que a margem importa

Duas capacidades de banco de dados podem pontuar acima do limite e ainda assim ficar próximas demais para escolher com confiança. O filtro de margem
faz o sistema se **abster** nesses casos. O usuário (ou o agente num turno posterior via `capability(action="discover")`)
fornece o sinal que desambigua.

### Por que gatilhos, não descrições

Descrições são escritas para pessoas e tendem a usar linguagem abstrata de domínio ("adaptador PostgreSQL para consultas
relacionais"). As mensagens do usuário são concretas e verbais ("quero olhar a query lenta do nosso Postgres em produção").
Gatilhos de exemplo escritos à mão ("query a postgres database", "EXPLAIN ANALYZE a slow postgres query", "look at the
postgres schema") soam como o que os usuários digitam, então a média do top-K do cosseno sobre eles corresponde melhor a
uma mensagem.

## Filtro por domínio

Uma capacidade pode declarar `domains = [...]` opcional no `config.toml`. O **domínio da sessão** é o namespace da
tag do papel ativo: o agente `developer` e suas variantes rodam no domínio `developer`. A regra é simples:

- **`domains` vazio** → universal. Disponível em todo papel (típico de utilitários no estilo filesystem).
- **`domains` não vazio** → a capacidade só está disponível quando o domínio da sessão está na lista.

A ferramenta capability aplica o filtro de domínio nesses caminhos; a carga de servidores declarada por skills é um caminho separado:

- `capability(action="list")` e `capability(action="discover")` omitem em silêncio capacidades fora do domínio.
- A ativação automática filtra capacidades fora do domínio *antes* de gerar o embedding dos gatilhos — então uma mensagem de `developer`
  nunca liga por acaso uma capacidade do domínio `medical`.
- `capability(action="enable")` **falha** numa capacidade fora do domínio, com um erro como `Capability 'X' is bound to
  domains ["medical"]; current domain is 'developer'. Run the matching role (e.g. octomind run doctor) to
  access it.`
- A carga na inicialização por `OCTOMIND_CAPABILITIES` (abaixo) passa pelo mesmo caminho do `enable`, então também é filtrada.

Quando não há domínio algum (início cedo, chamadas de ferramenta fora de sessão), só sobrevivem as capacidades universais — a leitura
estrita de "uma capacidade restrita por domínio precisa de um contexto de domínio conhecido".

## Descarte LRU

Com `mcp.code_mode = true` (o padrão), ferramentas externas ficam no catálogo de scripts até serem desativadas ou a sessão terminar.
Um índice longo de ferramentas se reduz a uma lista de servidores com `search_tools`; ativar outra capacidade não descarta nenhuma.

Com `mcp.code_mode = false`, ferramentas externas são enviadas como definições diretas. O conjunto ativo tem um teto flexível de quatro capacidades
de runtime: ativar uma quinta desativa a **usada há mais tempo**. Não há timer de ociosidade.

### Servidores compartilhados e estáticos

Capacidades podem compartilhar um servidor com filtros de ferramentas disjuntos. Desativar uma remove os nomes de ferramenta registrados dela e mantém
ativado um servidor referenciado. Nomes de ferramenta sobrepostos não são uma garantia separada de posse por ferramenta.

Cada `CapState` registra `server_tools: Vec<(String, Vec<String>)>` — a lista exata de nomes simples de ferramentas que *esta*
capacidade registrou em cada servidor de apoio. O descarte (e o `disable` explícito) calcula uma contagem de referências no conjunto
ativo:

- **disable server = true** → o servidor *não* está na configuração estática do papel **e** nenhuma outra capacidade ativa o referencia.
  O servidor é marcado como desativado, o cache de funções é limpo e as ferramentas registradas são removidas. Esse caminho não
  garante o encerramento imediato do processo.
- **disable server = false** → outra capacidade ativa ainda referencia o servidor, **ou** ele é declarado na configuração
  estática do papel. Só as ferramentas **desta capacidade** são retiradas do `TOOL_MAP`; o servidor continua ativado e o processo
  segue rodando.

Então um servidor presente na configuração estática do papel **nunca é derrubado** pelo descarte nem por `disable` — `kill = !static_owned
&& refcount == 0`. A capacidade só contribuiu um filtro de sobreposição e algumas entradas do mapa de ferramentas a um servidor que o papel
já possui; essas ferramentas acrescentadas são retiradas, e o servidor continua ativado.

A decisão é por par (capacidade, servidor), calculada de forma atômica sob um único lock de escrita do registro, para que as contagens nunca
vejam um estado parcial. Isso significa que autores de taps podem dividir uma capacidade grande em subcapacidades focadas (`filesystem` +
`filesystem-edit`, `memory` + `memory-knowledge`, `codesearch` + `codesearch-structural` + `codesearch-graph`) sem
perder servidores referenciados por outros pacotes — mesmo quando todas apontam para o mesmo binário de servidor MCP.

### O que "usada recentemente" significa

No modo direto, o despacho atualiza a recência depois da ativação:

- Toda execução cujo resultado externo do despachante é `Ok(McpToolResult)` verifica se a ferramenta veio de uma
  capacidade apoiada em servidor dinâmico.
- Se sim, o `last_used` da primeira entrada de capacidade correspondente é atualizado para `Instant::now()`.
- Um erro no nível da ferramenta é um `Ok(McpToolResult { is_error: true, ... })`, então ainda atualiza a recência. Só um
  `Err` externo de roteamento/execução não atualiza a recência.

A atualização da recência é uma varredura do registro ativo da sessão. O uso de servidor compartilhado atualiza a primeira entrada correspondente, não
necessariamente toda capacidade daquele servidor; um despacho só estático não atualiza esse gancho de servidor dinâmico.

### Sequência de descarte

Quando uma nova ativação de runtime chega ao teto flexível, o registro remove uma entrada usada há mais tempo, limpa a sobreposição
do servidor estático dela e desativa as ferramentas registradas. A nova ativação então prossegue. A ativação só de dependências usa
o mesmo passo de descarte. Desativar ferramentas não desinstala pacotes de dependência.

### Limites

- **Idempotente abaixo do teto.** Operação nula barata até todos os slots de `MAX_ACTIVE_CAPS` se encherem.
- **Um descarte por ativação.** Combina com o padrão de chamadas (cada ativação nova abre espaço para si); não é preciso
  loop.
- **Só sob demanda.** Sem timer em segundo plano nem limpeza por ociosidade. Uma capacidade parada com 4/4 fica ativa para sempre
  — até uma 5ª ativação empurrar para fora a usada há mais tempo.
- **Tolerante a falhas.** Uma falha ao desativar um servidor é registrada, mas não bloqueia a nova ativação. No pior caso: a
  capacidade sai do conjunto ativo enquanto um servidor continua ativado — melhor que recusar a ativação.
- **Servidores estáticos são protegidos.** Um servidor declarado na configuração estática do papel nunca é morto por descarte ou
  `disable`, mesmo com refcount 0 — só as ferramentas acrescentadas pela capacidade saem do `TOOL_MAP`.
- **Capacidades pré-carregadas na inicialização não são rastreadas.** Tudo que é resolvido do manifesto do agente na inicialização é mesclado na
  configuração efetiva do papel e se comporta como um servidor MCP comum. O registro LRU só governa capacidades ativadas em execução.

## Notas operacionais

- **Logs.** A ativação automática registra em `info` (`· capability auto-activated: 'X' (score 0.NN) — servers: [...]`). O descarte
  registra em `info` (`capability LRU evicted: 'X' (N server-tool-group(s) processed)`). O aquecimento do modelo de embedding e os saltos
  silenciosos (incluindo os de intenção curta demais e de domínio) registram em `debug`.
- **Descobrir o que está instalado.** `capability(action="list")` mostra tudo que há no domínio atual com
  marcadores de ativo. `capability(action="discover", intent="read project files")` ordena capacidades do domínio por similaridade de
  gatilhos, descarta pontuações no piso de ruído 0.2 ou abaixo e retorna até 5. `discover` usa só embeddings — não há
  fallback por palavra-chave, então dá erro se o modelo de embedding ainda estiver baixando.
- **Skills podem puxar capacidades.** Capacidades declaradas por skills carregam servidores por um caminho próprio de contagem de referências,
  fora do LRU de runtime. Veja [Skills](15-skills.pt-br.md#carregamento-automático-de-capacidades).
- **Forçar na inicialização.** `OCTOMIND_CAPABILITIES=project-read octomind run developer` força a ativação das
  capacidades listadas no início da sessão. Cada item separado por vírgula precisa ser um nome de capacidade instalada ou uma
  referência qualificada por tap; não há resolução aproximada, por nome de ferramenta nem de provider. A ativação ainda passa pelas
  verificações de ambiente/domínio e, no modo direto, pelo LRU; falhas são registradas e puladas.
- **Interruptor geral.** `auto_capabilities = true` (o padrão em `default.toml`) controla todo o caminho de ativação automática;
  defina `false` para desativar o caminho antes da requisição.
- **`MAX_ACTIVE_CAPS = 4`** é uma constante de compilação em `src/mcp/runtime/capability.rs`. Limita só as capacidades ativadas
  em execução no modo direto; o número exato de ferramentas expostas ainda depende do schema de cada servidor ativo.
- **Reativação na próxima correspondência.** Capacidades descartadas podem ser reativadas na hora se a próxima mensagem do usuário ou
  chamada `enable` as exigir. O descarte remove o estado de ativação/ferramentas; os embeddings dos gatilhos ficam em cache.

## Intuição sobre custo em tokens

No modo direto, cada turno leva as definições das ferramentas ativas. No code mode, ferramentas externas contribuem para o
índice do `code` em vez de somar uma definição por ferramenta.

Compare as ferramentas disponíveis e o uso durante a sessão:

```text
/mcp full
/usage
/info
```

Isso mostra as ferramentas disponíveis e o uso medido; não prevê uma economia fixa de tokens por capacidade. O teto flexível de quatro
entradas cobre as capacidades ativadas em execução de uma sessão no modo direto, não todas as ferramentas. Servidores
estáticos e servidores carregados por skills podem expor ferramentas adicionais.

## Perguntas comuns

**Por que nada ativou?** Faça um pedido específico, inspecione as pontuações em debug e verifique o domínio e as variáveis de ambiente
obrigatórias. Correspondências quase empatadas se abstêm; cite uma capacidade conhecida para ativá-la explicitamente. `discover` precisa de embeddings;
`list` e o `enable` por nome não precisam de pontuação de similaridade.

```text
/loglevel debug
Read the project source files using the project-read capability.
/mcp full
/loglevel info
```

**Como pré-carregar a capacidade de exemplo?** Depois de registrar o tap acima:

```bash
OCTOMIND_CAPABILITIES=project-read octomind run developer
```

Uma capacidade carregada por ambiente só conta para o LRU de runtime no modo direto. Capacidades do manifesto do agente viram servidores estáticos do papel.

## Onde procurar (mapa do código)

| Assunto | Arquivo |
|---------|------|
| Registro ativo, descarte, pontuação, ativação automática | [src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) |
| Gancho de atualização de recência no despacho de ferramentas | [src/mcp/mod.rs](../../src/mcp/mod.rs) (perto de `try_execute_tool_call`) |
| Ponto de chamada da ativação automática | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs) → `prepare_for_api_call` |
| Ativar / desativar / remover servidor | [src/mcp/runtime/dynamic.rs](../../src/mcp/runtime/dynamic.rs) |
| Extensão de filtro de servidor estático | [src/config/runtime_overlay.rs](../../src/config/runtime_overlay.rs) → `set_capability_extras` |
| Filtro por domínio | [src/agent/registry.rs](../../src/agent/registry.rs) → `cap_available_in_domain`; [src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) → `filter_caps_by_domain` |
| Modelo de embedding | [src/embeddings/mod.rs](../../src/embeddings/mod.rs) (`muvon/octomind-embed`, modelo local interno via octolib) |
| Leitura do TOML de capacidade (`config.toml` + `<provider>.toml`) | [src/agent/registry.rs](../../src/agent/registry.rs) → `read_capability_config`, `parse_capability_toml`, `list_all_capabilities` |
| Interruptor geral / filtro de intenção | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs); [src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) → `MIN_INTENT_NON_WS_CHARS` |
| Layout de tap (diretório de capacidades) | [doc/integration/04-tap-system.md](../../doc/integration/04-tap-system.pt-br.md) |

## Veja também

- [Referência de ferramentas MCP](07-mcp-tools.pt-br.md) — referência completa das ferramentas embutidas.
- [Skills](15-skills.pt-br.md) — skills podem declarar capacidades a carregar automaticamente.
- [Sistema de taps](../integration/04-tap-system.pt-br.md) — onde as capacidades ficam no disco.
- [Papéis](06-roles.pt-br.md) — conjunto de ferramentas base de cada papel antes da ativação em execução.
