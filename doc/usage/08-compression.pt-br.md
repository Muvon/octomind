# Compressão de contexto e gerenciamento da janela de contexto

Configure e inspecione a compressão de contexto, que gerencia a janela de sessões longas do Octomind com compactações
automáticas e limites de tarefa. Uma compactação é uma passada de compressão. Este guia também explica o contexto retido
e a recuperação do histórico arquivado.

## Primeiros passos

A compressão vem ativada por padrão em `120000` tokens. Inicie uma sessão e inspecione o contexto com `/info`; use `/done`
quando terminar uma tarefa e quiser comprimir o histórico antes da próxima:

```bash
octomind run
```

```text
/info
/done
/info
```

## Visão geral

Conforme as sessões crescem, o custo de tokens aumenta e as janelas de contexto enchem. O sistema de compressão:

1. Monitora o uso de tokens contra limites configuráveis
2. Decide se comprimir economizaria dinheiro (economia que considera o cache)
3. Esvazia trocas antigas num resumo gerado por IA e reinjeta a intenção mais recente
4. Retém conhecimento crítico entre compressões

Dois recursos relacionados trabalham junto com a compressão automática:

- **O teto de contexto** — o menor entre `max_session_tokens_threshold` (configuração raiz, padrão `300000`) e a janela
  utilizável do modelo da sessão; atingir a margem de segurança pede uma compactação forçada (veja [O teto rígido](#o-teto-rígido)).
- **Keepalive de cache** — um subsistema opcional que mantém o cache de prompt aquecido em tempo ocioso (veja [Cache
  keepalive](#configurar-o-keepalive-de-cache)).

## Configuração

```toml
# Root config field — the user half of the hard compression ceiling (0 = model window only)
max_session_tokens_threshold = 300000

[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000

# The baseline compression trigger, in absolute tokens (0 = compression disabled).
# Depth is NOT configured — it is computed per cycle from the measured session
# growth rate and the context ceiling.
threshold = 120000
plan = true

[compression.model]
name = "openai:gpt-5.6-luna"
reasoning_effort = "none"
max_tokens = 32000
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

O exemplo usa uma sobrescrita explícita de modelo de compressão; o nome distribuído é `octohub:auto`.

| Campo | Padrão distribuído | Finalidade |
|-------|-----------------|---------|
| `compression.threshold` | `120000` | Gatilho automático suave; `0` desativa a compactação automática |
| `compression.idle` | `true` | Comprimir antes de uma mensagem nova quando o cache de prompt expirou e isso economiza dinheiro |
| `compression.plan` | `true` | Considerar uma compactação antecipada uma vez quando um plugin avança um plano existente para a próxima tarefa |
| `compression.knowledge_retention` | `25` | Máximo de entradas de conhecimento crítico rotativo |
| `compression.analysis_findings_max_tokens` | `6000` | Orçamento de achados retidos; `0` desativa este canal |
| `compression.attention.enabled` | `false` | Ativar resumos PACT com atribuição |
| `compression.attention.validator` | `true` | Validar a atribuição dos resumos |
| `compression.attention.telemetry` | `true` | Gravar diagnósticos locais de compressão |
| `compression.attention.governance.enabled` | `true` | Preservar e verificar o contexto de governança do runtime |
| `compression.attention.governance.verify_hash` | `true` | Verificar a governança antes de confirmar uma compactação |

A conclusão de um plano é uma dica de momento, não uma ordem de compactar: as verificações normais de custo, cooldown e segurança continuam valendo.
Um terminal interativo mostra um aviso quando essa verificação antecipada roda; o aviso não significa que houve compactação.
Iniciar, revisar ou terminar um plano não pede compressão. Defina `plan = false` para manter a
política automática usual sem essa dica; isso não muda como o plugin gerencia planos.

Para ativar resumos PACT com atribuição, defina estas tabelas depois dos campos escalares de `[compression]`; substitua tabelas
existentes em vez de definir a mesma tabela duas vezes:

```toml
[compression.attention]
enabled = true
validator = true
telemetry = true

[compression.attention.governance]
enabled = true
verify_hash = true
```

Veja a [Referência de configuração](../reference/03-config-reference.pt-br.md#compression) para todos os campos.

## Modelo de compressão

O Octomind tem duas finalidades persistentes de modelo: o principal `[model]` e
`[compression.model]`. O perfil de compressão faz tanto a decisão de compressão quanto a geração do resumo; não é
uma terceira finalidade de modelo. O perfil distribuído usa `octohub:auto`, e campos de sobrescrita omitidos herdam de `[model]`.

## Configurar o keepalive de cache

Quando você se afasta depois da resposta da IA, ou enquanto uma ferramenta longa roda, o TTL do cache de prompt conta para trás e o próximo turno
pode errar o cache. O keepalive envia pings de pré-aquecimento (`max_tokens: 0`, só leitura de cache, sem saída) contra um
snapshot congelado da conversa. Coloque este campo raiz antes de qualquer cabeçalho de tabela:

```toml
cache_keepalive_enabled = true  # opt in; shipped default is false
```

- Só recebem ping os modelos cujo provedor retorna uma política de keepalive; o runtime ignora os outros.
- Via `octohub:`, o hub decide por faixa: o ping vai só ao provedor que atendeu a conversa, e uma
  faixa (uma rota até um provedor de modelos) que não pode ser pré-aquecida responde com uma resposta de leitura zero e custo
  zero, o que encerra o keepalive. Precisa de
  octohub >= 0.16.3.
- O **intervalo de ping é 0,9 × o TTL do marcador de cache mais novo** (270s no cache de conversa de 5m), não um valor de
  configuração.
- Quantos pings uma espera recebe é precificado, não definido por configuração. Um ping custa uma leitura de cache do prompt; deixar
  o cache expirar custa uma reescrita da cauda da conversa (ferramentas e o prompt de sistema continuam quentes no cache de 1h).
  O n-ésimo ping só é enviado enquanto a chance de a espera terminar no próximo intervalo supera custo do ping / reescrita
  economizada. Essa chance é aprendida por sessão com as próprias esperas — respostas, trabalho em segundo plano (execuções de tap, jobs de shell ou
  de agente) e execuções de ferramenta, cada uma à parte, com as esperas recentes pesando mais e as interrompidas (saída, desconexão) incluídas.
  Os pings nunca passam da maior espera desse tipo já vista; a primeira espera mais longa paga uma reescrita e estende
  o registro. Todo orçamento fica dentro do limite de ski-rental `(cache_write − cache_read) / cache_read × tail share`;
  até três esperas de um tipo serem medidas, o teto é de dois pings.
- Um despertar agendado conhecido é atravessado exatamente quando compensa.
- Nenhum ping é enviado quando a próxima requisição vai comprimir ou cortar a conversa de qualquer forma: o prompt em cache não
  seria lido de novo.
- Um ping que erra o cache para o keepalive.
- Um ping limitado por taxa pelo provedor (HTTP 429) para o keepalive daquela espera: a cota é compartilhada com as
  requisições de verdade.
- Os pings só disparam quando o snapshot tem de fato uma mensagem em cache (senão não há nada a manter quente).
- Cada ping é cobrado só no custo da sessão; não conta como chamada de API nem como tokens de prompt.
- `/info` mostra os pings enviados, o custo e o último orçamento com sua base (partida a frio, aprendido, despertar conhecido,
  prefixo substituído).

## Monitoramento

Use `/info` para ver estatísticas de compressão. Valores ilustrativos depois de três compactações:

```text
compression
  runs               3 · 3 conversation
  messages removed   128
  tokens saved       45,000
  avg ratio          81.8%
```

- `runs` — contagem total, dividida por tipo de compressão (só mostrada quando > 0).
- `messages removed` — mensagens esvaziadas acumuladas em todas as compressões.
- `tokens saved` — tokens recuperados acumulados.
- `avg ratio` — uma heurística saturante, `tokens_saved / (tokens_saved + 10000)` como percentual, não uma razão de
  compressão literal.

Quando disponível, o bloco também informa tokens de entrada/saída do modelo de compressão, vazão e custo. Ele não
informa economia em dinheiro; a economia de tokens sozinha não prova que uma compactação economizou dinheiro.

## Ajustar a compressão

Comece com o limite distribuído. Se os resumos interrompem contexto útil com frequência demais, aumente-o na configuração:

```toml
[compression]
threshold = 100000
```

O teto da janela do modelo ainda limita a folga disponível. Para desativar as compactações automáticas num fluxo de sessões curtas:

```toml
[compression]
threshold = 0
```

O `/done` manual continua disponível. A verificação final do teto de contexto ainda pode rejeitar uma requisição grande demais.

## Solução de problemas

**A compressão não dispara:**

- Confira se `compression.threshold` é diferente de zero e de fato foi ultrapassado.
- Um `max_session_tokens_threshold` zero remove o teto configurado; a janela utilizável do modelo continua valendo.
- Use `/info` para ver a contagem atual de tokens contra os seus limites.

**Compressão agressiva demais:**

- Aumente `compression.threshold`; a profundidade é calculada e não há chave `target_ratio`.

**A compressão não reduz contexto repetido:**

- Revise o perfil `[compression.model]` se ele produz resumos ruins
- Aumente os limites para comprimir com menos frequência

**O contexto ainda passa do teto:** o runtime limita resultados de ferramenta armazenados grandes demais antes de pagar por uma compactação e
confere o contexto materializado de novo antes de enviá-lo. Uma requisição atual protegida ainda pode ser grande demais. Encurte
essa requisição, reduza a saída de ferramentas ou escolha um modelo com mais contexto utilizável; subir o limite suave não resolve.

```text
/info
/loglevel debug
```

Os logs de debug explicam a elegibilidade da linha de disparo, a viabilidade e a economia da compactação; `/info` mostra os resultados acumulados.

## Referência da compressão

### Gatilhos por tokens

A compressão se torna elegível quando o contexto completo (mensagens + prompt de sistema + definições de ferramentas + margem de segurança) passa
da **linha de disparo**: `compression.threshold`, puxada para baixo automaticamente quando a janela do modelo é pequena, para que ao menos 5
chamadas de API de crescimento medido ainda caibam abaixo do teto.

A compressão em ociosidade não espera a linha de disparo. Quando você envia uma mensagem depois que o cache de prompt do
modelo da sessão expirou, o Octomind comprime antes se isso economizar dinheiro. `compression.idle = false` ou
`threshold = 0` desativa isso.

**Profundidade calculada.** A profundidade de cada compressão não é configurada. O controlador escolhe o alvo de tokens pós-compressão
direto da dinâmica medida da sessão:

```text
target_after = fire_line − runway × growth
```

- `growth` — crescimento do contexto completo por chamada de API medido desde o último ponto de compressão, incluindo resultados de ferramenta e
  injeções do runtime; antes da primeira compactação, usa o crescimento de toda a vida do contexto, com o crescimento de saída como piso
- `runway` — a escada autônoma por turno, `5 × 2^consecutive_compressions`

O alvo é preso entre os tamanhos mais profundo e mais suave alcançáveis (a razão derivada sempre fica em **[2.0, 16.0]**)
e precisa ficar ao menos 5 chamadas de API de crescimento abaixo da linha de disparo — uma compressão que redispararia na hora é recusada
antes de uma chamada paga. O efeito: uma sessão quente (crescimento alto, pista prevista longa) comprime fundo e ganha um longo trecho
tranquilo; uma sessão que está terminando pode receber uma compactação mais suave.

(A compressão forçada por `/done` pula o controlador e usa a razão fixa mais suave, 2,0x — é uma fronteira de tarefa, então não há
dinâmica de sessão para projetar na próxima; veja [Compressão forçada e
automática](#compressão-forçada-e-automática).)

### O teto rígido

O teto de contexto é o menor entre `max_session_tokens_threshold` (configuração raiz, padrão `300000`) e a janela física do
modelo da sessão menos o orçamento reservado de resposta (`max_tokens`). Com a compressão automática ativada, uma compactação
é **forçada** uma margem de pista antes — quando a contagem de tokens do contexto completo mais 5 chamadas de crescimento medido atinge o
teto (a margem vale quando ao menos 5 chamadas foram medidas desde a última compactação; antes disso só o teto nu
conta) — para que as próximas rodadas não passem da janela. Uma compactação forçada ignora o filtro de amortização, o
cooldown de falha e o veto do modelo de compressão, roda inline e usa a razão máxima permitida (**16,0x**). Se a
própria chamada de compactação falhar dentro da margem, o erro aparece na requisição em vez de ser repetido rodada após rodada.

### Linha de disparo adaptativa e pista

Dentro de um turno autônomo, cada compressão bem-sucedida incrementa `consecutive_compressions`. A linha de disparo suave
segue `ceiling − (ceiling − threshold) × 0.75^k` (cada compactação acrescenta um quarto do espaço que resta sob o teto
rígido), enquanto a pista tranquila desejada segue `5 × 2^k` chamadas de API: 5, 10, 20, 40 e assim por diante. Um turno novo genuíno do usuário
zera `k`; um `/done` forçado também o zera depois da compactação. Recusas pagas definem um cooldown sem subir a linha.

Antes de aplicar o teto, a linha é elevada ao menos à última marca pós-compressão mais cinco chamadas de
crescimento medido. O teto pode puxá-la abaixo do limite configurado. Se o intervalo ficar vazio ou mesmo uma
compactação de `16.0x` não conseguir pousar de forma útil abaixo da linha, a fonte retorna sem uma chamada paga de compressão. Uma compactação em segundo plano recusada, falha,
cancelada ou descartada define à parte `fold_cooldown_until_call` por uma pista; o teto rígido
ignora esse cooldown.

### Filtro de amortização

Passada a linha de disparo, uma compactação precisa economizar mais do que custa. Há dois casos:

- **Fronteira de turno genuína** (entre uma mensagem do usuário e a primeira chamada de API dela): depois das verificações de elegibilidade e viabilidade,
  o filtro econômico aceita a compactação sem exigir amortização.
- **No meio do turno**: a compactação precisa ser amortizada ao longo do trabalho que o próprio ritmo da sessão prevê.

```text
expected_calls = (median_calls_per_turn − calls_this_turn)⁺ + median_calls_per_turn × turns_seen
                 (never below calls_this_turn; first turn: calls_this_turn)
fold iff expected_calls ≥ runway
     and (current − target_after) × cache_read × expected_calls
         ≥ sent × folder_input + summary × folder_output + target_after × cache_write
```

- `median_calls_per_turn` vem dos últimos 16 turnos genuínos concluídos (`turn_call_counts`); `turns_seen` é o
  número de turnos registrados nesse histórico limitado, usado como estimativa de trabalho futuro.
- `runway` é a escada autônoma (5, 10, 20 … por compactação consecutiva no turno), então cada compactação a mais num turno exige um
  horizonte previsto mais longo.
- A própria linha de disparo é uma escada por turno rumo ao teto: a k-ésima compactação bem-sucedida consecutiva no turno a deixa
  em `ceiling − (ceiling − threshold) × 0.75^k`, limitada a uma margem de segurança abaixo do teto — então um único turno longo ganha
  120k → 165k → 199k → 224k de espaço sob um teto de 300k, em vez de recompactar na mesma marca. Um turno genuíno do usuário
  zera o nível.
- O cálculo de amortização usa a contabilidade do provedor quando disponível e, senão, pesos internos conservadores
  de fallback.
- `sent` é estimado como 45% do intervalo comprimível; `summary` é estimado como esse intervalo dividido por 16, limitado pelo
  orçamento de saída do modelo de compressão quando diferente de zero.

Essas estimativas guiam compactações no meio do turno; elas não sabem quantas chamadas a tarefa vai de fato precisar.

### Compactações em segundo plano

Uma compactação automática fora da margem do teto não bloqueia o agente. O prompt é montado a partir do intervalo esvaziado, a
chamada de decisão+resumo roda numa task separada, e o agente continua trabalhando; o resumo é aplicado numa fronteira de rodada
posterior, e só ao intervalo exato de que foi calculado (uma impressão digital do conteúdo das mensagens esvaziadas — um intervalo
mudado descarta o resumo). Só uma compactação fica em andamento por vez.

- **Fim do turno**: uma compactação concluída é aplicada antes de a sessão ser salva — só substitui, nunca continua sozinha. Uma compactação ainda
  rodando fica estacionada e é coletada na próxima rodada; o fim do turno nunca espera por ela. Quando uma execução de um
  disparo só sai antes, o Octomind entrega a compactação a um processo filho para que uma retomada posterior possa coletá-la.
- **Margem do teto**: uma compactação pendente é aguardada, e o resultado aplicado sem o veto; sem compactação pendente, o
  gatilho roda inline e forçado (veja [O teto rígido](#o-teto-rígido)).
- **Cooldown de falha**: uma compactação que falha, é cancelada ou descartada retém tentativas não forçadas por uma pista de chamadas
  (5, 10, 20… na escada) em vez de tentar de novo na rodada seguinte. Um modelo de compressão lento ou quebrado, portanto, ganha
  uma tentativa por pista, nunca uma por chamada.

### Compressão forçada e automática

O comando `/done` dispara a **compressão forçada**, que se comporta diferente da automática:

| Comportamento | Forçada (`/done`) | Automática |
|----------|------------------|-----------|
| Cooldown de falha | Ignorado | Aplicado fora da margem do teto |
| Filtro de amortização | Ignorado | Aplicado fora da margem do teto |
| Verificação de viabilidade ("não vai cair abaixo do limite") | Ignorada | Aplicada fora da margem do teto |
| Veto da IA | Forçada — a IA não pode recusar | A IA pode recusar fora da margem do teto |
| Mínimo de mensagens de conversa | 3 | Normalmente 5; 3 quando forçada pelo teto |
| Razão de compressão | Razão fixa mais suave, `2.0x` | Calculada do crescimento e da pista da sessão, presa em `2.0x`–`16.0x`; compactações de teto rígido usam `16.0x` |
| Contador de compactações consecutivas após sucesso | Zerado | Incrementado |
| Finalidade | Fronteira de sessão — folha em branco | Otimização de custo no meio da sessão |

Note que `/done` é **menos** agressivo na razão do que uma compressão automática sob alta pressão: usa a razão fixa mais
suave (2,0x), sem ajuste adaptativo. O caráter de "folha em branco" vem de ignorar os filtros e zerar
`consecutive_compressions` enquanto registra o tamanho real do contexto pós-compressão, para que a próxima tarefa comece
sem dívida acumulada de compressão — não de uma razão maior.

### Preservação de skills

Skills injetadas no contexto são tratadas de modo diferente conforme o gatilho da compressão:

| Gatilho | Comportamento de preservação de skills |
|---------|----------------------------|
| Automático (por limite) | Todas as skills ativas preservadas — o conteúdo fica no contexto |
| `/done` (forçado) | Nenhuma skill injetada é preservada, inclusive as carregadas por ambiente |
| `skill(forget)` | Sem compressão imediata — a skill sai da lista ativa, e o conteúdo desatualizado é naturalmente excluído na próxima compressão automática |

**Por que `/done` é diferente:** ele marca uma fronteira de tarefa. A próxima tarefa parte de um estado comprimido limpo e ativa
ou injeta só as skills de que de fato precisa.

**Por que `skill(forget)` não força compressão:** uma compressão imediata é desnecessária. O conteúdo da skill esquecida
desaparece naturalmente na próxima compressão automática, já que não está mais na lista ativa.

### Preservação do contexto

A seleção do intervalo é estrutural. A âncora mantida é a última mensagem do preâmbulo imutável imediatamente antes da primeira
mensagem que enuncia a tarefa; o andaime de sistema, boas-vindas e `<instructions>` fica fora do esvaziamento, enquanto tarefas antigas do usuário,
resumos anteriores e envelopes de continuação anteriores podem ser incorporados ao novo resumo.

A compressão automática preserva a troca ao vivo byte a byte. Quando um pedido novo do usuário é o mais recente, ela mantém a
resposta anterior do assistente mais esse pedido e quaisquer mensagens de controle no meio. No meio da tarefa, mantém o último
passo do assistente e o tráfego de ferramentas que o segue. O `/done` é a exceção deliberada e pode compactar toda a fronteira da tarefa.

O intervalo esvaziado é substituído pelas mensagens preservadas de skills ativas, pelo resumo gerado e — quando preciso — por um envelope de
continuação com a resposta anterior exata do assistente e o pedido do usuário. O resumo retém tarefas antigas do usuário e o
plano ativo. A compressão automática normal exige ao menos cinco mensagens de conversa no intervalo candidato; compactações
forçadas (inclusive `/done` e de teto) exigem três.

### Arquivamento sem perdas e recall

Você pode recuperar o texto comprimido. As mensagens esvaziadas são gravadas em arquivos JSONL por sessão, e (quando a máquina de
atenção/governança PACT está ligada — a governança vem ligada) cada esvaziamento grava também um índice auxiliar de
**IDs de bloco** endereçados por conteúdo (`b:<hex>`). O resumo vivo cita handles de sessão estáveis como `block17`. Compactações
repetidas reusam o mesmo handle para o mesmo bloco; o recall ainda verifica o bloco subjacente e aceita IDs canônicos
de resumos antigos. O histórico arquivado e o mapa de nomes local da sessão ficam no disco.

Com a ferramenta **`recall`**, o modelo passa até 2 IDs de bloco citados por chamada e recebe o texto original
com rótulos de papel (espaços das bordas são removidos). O conteúdo recuperado chega como um resultado normal de ferramenta — acrescentado na
cauda, sem nunca reescrever o histórico — e está sujeito ao `mcp_response_tokens_threshold` global. Se a sessão ainda não tem registro de
blocos, ou um ID é desconhecido, a ferramenta retorna um erro em vez de adivinhar ou varrer um histórico arquivado não citado.

Por exemplo, o modelo chama `recall` com um ID de bloco real copiado do resumo atual:

```json
{"ids": ["block17"]}
```

O ID de amostra mostra o formato e precisa ser substituído. Os arquivos ficam em `sessions/archive/<session-name>/`, com
mensagens `<compression-id>.jsonl` e auxiliares `.blocks.jsonl`. Com atenção/governança ativa, compactações opcionais abortam
em falha de verificação do arquivamento; compactações forçadas podem seguir depois de uma falha de armazenamento, com recall indisponível naquele
ciclo. Uma falha de verificação de governança nunca é contornada.

### Retenção de conhecimento

Cada compressão pode extrair conhecimento crítico (decisões, restrições, preferências). Entradas novas são acrescentadas e a
lista é aparada em FIFO às N mais recentes (configurável por `knowledge_retention`, padrão: 25) — as mais antigas são descartadas
quando o limite é excedido. À parte, `analysis_findings_max_tokens` (padrão `6000`) limita os achados retidos por
relevância, recência e diversidade; `0` desativa esse canal de achados.

**Aprendizado intermediário.** O Octomind avisa cada plugin antes de uma compactação descartar mensagens e depois que ela é aplicada. Com o plugin
Besydr, toda compressão automática bem-sucedida pode iniciar uma passada de extração de lições a partir das mensagens de antes da compactação, para que os turnos que ela descarta ainda sejam
aprendidos, inclusive numa execução autônoma de um disparo só, que tem uma única mensagem de usuário por mais que trabalhe. Isso é
assíncrono e nunca bloqueia a compressão. Veja [Aprendizado](13-learning.pt-br.md).

## Referência do código

- [Padrões](../../config-templates/default.toml)
- [Gatilho e compactações em segundo plano](../../src/session/chat/conversation_compression/mod.rs)
- [Matemática do controlador](../../src/session/chat/conversation_compression/decision.rs)
- [Arquivamento e substituição de contexto](../../src/session/chat/conversation_compression/apply.rs)
- [Política de keepalive](../../src/session/cache_keepalive.rs)

## Veja também

- [Referência de configuração](../reference/03-config-reference.pt-br.md)
- [Ferramentas MCP e recall](07-mcp-tools.pt-br.md)
- [Aprendizado](13-learning.pt-br.md)
- [Eficiência de tokens](16-token-efficiency.pt-br.md)
