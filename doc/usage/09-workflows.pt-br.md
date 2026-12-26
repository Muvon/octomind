# Workflows: fluxos de agentes de IA com vários agentes e várias etapas

Use workflows de agentes de IA para rodar tarefas repetíveis de várias etapas, a partir de arquivos TOML locais ou taps instalados, direto do
terminal. Este guia cobre execução sequencial, paralela, em loop, condicional e em grafo para automação na CLI.

## Primeiros passos

Salve isto como `myflow.toml`. `assistant` é o agente padrão e vem com o tap embutido:

```toml
name = "summarize"

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize this in one sentence:\n{{input}}"
```

```bash
octomind workflow myflow.toml --dry-run
printf '%s\n' 'The deployment succeeded. Two checks remain.' | octomind workflow myflow.toml --format jsonl
```

Execuções reais mostram progresso e respostas no stderr. Para stdout estruturado, use `--format jsonl`; sem ele, o stdout fica
vazio. `--dry-run` imprime um plano sem ler o stdin nem iniciar etapas.

Para pré-processar a entrada dentro de uma sessão, veja [Guardrails](18-guardrails.pt-br.md#guardrail-pipe-transformação-da-entrada-antes-do-modelo).

## Conceito

```text
stdin ─► octomind workflow NAME|file.toml
                    │
                    ├── step "spec"      → octomind run (subprocess)
                    ├── step "developer" → octomind run (subprocess)  ─┐
                    └── step "tester"    → octomind run (subprocess)  ─┘  loop
                    │
                    ▼
        stderr: per-step responses + progress, cost, tokens, totals (human)
        stdout: empty by default · --format jsonl → per-step + cost events · --dry-run → plan
```

Um arquivo de workflow é um documento TOML portátil. Você não acrescenta nada sobre ele à configuração principal. Os papéis
e as ferramentas exigidos já precisam poder ser resolvidos. Cada etapa chama `octomind run --format jsonl`, transmite o log de eventos JSONL, acumula o texto do assistente e os totais de custo/tokens
e entrega a saída capturada à etapa seguinte.

## Escolha um workflow

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml

# If research appears in the list, run that installed tap workflow
echo "research this topic" | octomind workflow research

# List public tap workflows
octomind workflow

# Validate + print execution plan without spawning anything
octomind workflow myflow.toml --dry-run
```

- O arquivo local escolhido ou o workflow de tap buscado é interpretado como TOML e validado antes de o stdin ser lido. Por isso `--dry-run`
  nunca lê o stdin. Workflows de tap são ainda restritos a papéis de taps públicos; arquivos locais não.
- O stdin é obrigatório numa execução real (não no `--dry-run`). Tanto um stdin de terminal (nada por pipe) quanto um pipe vazio
  (vazio depois de aparado) falham com o mesmo erro: `workflow requires input via stdin`.
- O stderr recebe a mensagem do assistente de cada etapa (renderizada como markdown quando `enable_markdown_rendering` está ligado), linhas
  de progresso, estatísticas por etapa, avisos e o total final — a visão para pessoas. **O stdout fica vazio por padrão**; passe `--format
  jsonl` para um resultado legível por máquina no stdout (eventos `assistant` por etapa + evento `cost` final — veja [Saída legível por
  máquina](#saída-legível-por-máquina-formato-jsonl)), ou `--dry-run` para imprimir o plano.

## Formato do arquivo

Salve o exemplo completo a seguir como `my-workflow.toml`. O `role` de uma etapa é um nome de agente; os exemplos usam
`developer`, mas você pode trocar por um nome local de `[[roles]]`. Uma etapa que precise de uma especialidade lista as skills a pré-carregar,
por exemplo `skills = ["spec-authoring"]`. Os nomes de modelo mostrados são sobrescritas explícitas, não
padrões distribuídos; precisam estar disponíveis no seu provedor configurado.

```toml
name        = "my-workflow"
description = "Specify, implement, review, and score a requested change"

# ── Sequential step (the default) ─────────────────────────────────────
[[steps]]
name    = "spec"
role    = "developer"   # any installed role or tap agent name
prompt  = """
User request:
{{input}}

Write a tight implementation spec.
"""
session = "fresh"               # "fresh" (default) | "continue"
timeout = 0                     # seconds; 0 = no timeout (default)
retries = 0                     # extra attempts on failure (default 0)
# model = "anthropic:claude-sonnet-4-6"   # optional main-purpose name override
# skills = ["code-review"]              # use an exact installed skill name
# capabilities = ["cron", "docker"]      # exact capability names, forwarded through OCTOMIND_CAPABILITIES

# ── Parallel block — sub-steps run concurrently ───────────────────────
[[steps]]
name     = "review"
parallel = true

  [[steps.run]]
  name   = "security"
  role   = "developer"
  prompt = "Security review of:\n{{spec}}"

  [[steps.run]]
  name   = "performance"
  role   = "developer"
  prompt = "Performance review of:\n{{spec}}"

# ── Loop block — generator/evaluator refine pattern ───────────────────
[[steps]]
name           = "refine"
loop           = true
max_iterations = 3                                       # default 10
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"            # see "Session modes" below
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nCode:\n{{developer}}\nReply NO ISSUES only when verification passes."

# ── Conditional block — branch on a pattern match ─────────────────────
[[steps]]
name        = "route"
conditional = true
condition   = { output = "spec", contains = "security" }
on_match    = ["deep-dive"]
on_no_match = ["quick-summary"]

  [[steps.run]]
  name   = "deep-dive"
  role   = "developer"
  prompt = "Deep analysis:\n{{spec}}"

  [[steps.run]]
  name   = "quick-summary"
  role   = "developer"
  prompt = "One-line summary:\n{{spec}}"

# ── Final step ────────────────────────────────────────────────────────
[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score 1-10:
{{developer}}

SCORE: <n>/10
"""
```

Rode o arquivo depois de salvá-lo:

```bash
octomind workflow my-workflow.toml --dry-run
printf '%s\n' 'Build a JSON-to-CSV CLI in Rust' | octomind workflow my-workflow.toml
```

## Roteamento em grafo

Workflows ordenados continuam sendo o padrão. Para ligar os mesmos tipos de etapa como um grafo de fluxo de controle limitado, declare `entry`,
`max_transitions` e `[[edges]]` ordenadas:

```toml
name            = "review-cycle"
entry           = "implement"
max_transitions = 12

[[steps]]
name   = "implement"
role   = "developer"
prompt = "Implement:\n{{input}}"

[[steps]]
name    = "review"
role    = "developer"
session = "continue"
prompt  = "Review the implementation. Reply PASS when complete."

[[steps]]
name    = "fix"
role    = "developer"
session = "continue"
prompt  = "Apply this review:\n{{review}}"

[[edges]]
from = "implement"
to   = "review"

[[edges]]
from = "review"
to   = "$end"
when = { contains = "PASS" }

[[edges]]
from = "review"
to   = "fix"       # required unconditional route, declared last

[[edges]]
from = "fix"
to   = "review"
```

As arestas de um nó são testadas na ordem de declaração. Uma aresta condicional testa a saída do nó que acabou de terminar, a menos que
`when.output` cite outra saída disponível. Todo nó precisa de exatamente uma aresta incondicional, declarada por último; `$end` é o
destino terminal reservado. Ciclos são permitidos, e `max_transitions` limita estritamente o total de execuções de nós.

Todos os tipos de etapa existentes são nós do grafo, então a composição não exige sintaxe recursiva: um bloco paralelo pode levar
a um loop, a um bloco condicional, a outro bloco paralelo ou de volta a um nó anterior. Se nem `entry` nem `[[edges]]`
estiverem presentes, o comportamento na ordem de declaração não muda. Um ciclo pronto de revisão/correção em paralelo está em
[`config-templates/workflow-graph.toml`](../../config-templates/workflow-graph.toml).

## Substituição de variáveis

Todo prompt de etapa é expandido em **três passadas**:

**Passada 1 — variáveis de workflow.** Em qualquer lugar de um prompt, `{{name}}` é substituído por:

| Variável           | Valor                                                                  |
|--------------------|------------------------------------------------------------------------|
| `{{input}}`        | O conteúdo bruto do stdin (aparado)                                    |
| `{{step_name}}`    | A saída de texto completa de uma etapa anterior concluída (pelo nome)  |
| `{{parallel_step}}`| O nome de um **bloco** paralelo → a saída de todas as subetapas unidas; o nome de uma subetapa expandida → todas as saídas das réplicas dela unidas (veja [Paralelo](#modo-parallel-true-ativa-a-concorrência)). Num **bloco paralelo dinâmico** (com `match`), o nome do bloco é a variável de loop por item dentro do template e vira a saída unida do bloco depois que o fan-out termina (veja [Fan-out dinâmico](#fan-out-dinâmico-match)). |

Uma `{{var}}` desconhecida é deixada **intacta** nesta passada, para que a seguinte possa tratá-la como embutida.

**Passada 2 — marcadores embutidos.** Depois, estes embutidos são expandidos, como no chat (sem aspas, usados puros no
prompt):

| Marcador         | Expande para                                            |
|------------------|---------------------------------------------------------|
| `{{DATE}}`       | Data/hora atual                                         |
| `{{CWD}}`        | Diretório de trabalho do projeto                        |
| `{{SHELL}}`      | Shell detectado                                         |
| `{{OS}}`         | Sistema operacional                                     |
| `{{BINARIES}}`   | Binários de desenvolvimento disponíveis no PATH         |
| `{{ROLE}}`       | O nome do papel resolvido                               |
| `{{SYSTEM}}`     | Resumo das informações do sistema                       |
| `{{CONTEXT}}`    | Pacote de contexto do projeto                           |
| `{{GIT_STATUS}}` | `git status` do diretório de trabalho                   |
| `{{GIT_TREE}}`   | Árvore de arquivos rastreados pelo Git                  |
| `{{README}}`     | Conteúdo do README do projeto                           |

> As verificações feitas antes da primeira etapa aceitam os embutidos acima. Uma `{{var}}` que não é `{{input}}`, um nome de etapa declarado nem um desses embutidos é rejeitada como *unknown variable* antes de qualquer etapa rodar.

**Passada 3 — inclusão de arquivos de contexto.** Todo bloco `<context>path</context>` ou `<context>path:start:end</context>` é
substituído pelo conteúdo do arquivo indicado, renderizado como XML (como o chat faz). Use `path:start:end` para
incluir só um intervalo de linhas. Como isso roda em todo prompt de etapa, uma etapa também pode emitir um bloco `<context>src/main.rs</context>`
na *própria* resposta, e a etapa seguinte que interpolar `{{that_step}}` receberá o arquivo incluído.

Em workflows ordenados, referências para a frente (`{{later}}` numa etapa anterior) são rejeitadas antes da execução. Workflows em
grafo permitem saídas declaradas em qualquer ordem no arquivo, mas falham em execução se a rota escolhida não as produziu.
Os nomes das etapas precisam ser únicos em todo o arquivo, inclusive nas subetapas. Blocos `<context>` usam sinais de menor e maior em vez
de `{{ }}`, então não são tratados como referências a variáveis.

Por exemplo, adicione esta etapa sequencial depois de `spec` para incluir a saída dela e um arquivo de código:

```toml
[[steps]]
name = "source-review"
role = "developer"
prompt = "Review in {{CWD}}:\n{{spec}}\n<context>src/main.rs:1:40</context>"
```

## Tipos de etapa

### Sequencial (padrão)

Roda `octomind run` uma vez com o prompt resolvido. Não precisa de flag — qualquer tabela `[[steps]]` sem
`parallel`/`loop`/`conditional = true` é sequencial.

Campos opcionais em qualquer etapa sequencial (inclusive subetapas dentro de blocos paralelo/loop/condicional):

| Campo | Padrão | Descrição |
|-------|---------|-------------|
| `session` | `"fresh"` | Política de reuso de sessão (veja [Modos de sessão](#modos-de-sessão)) |
| `timeout` | `0` | Segundos até o subprocesso ser morto; 0 = sem timeout |
| `retries` | `0` | Tentativas extras em caso de código de saída diferente de zero ou saída vazia |
| `model` | _(padrão do papel)_ | Sobrescreve o modelo principal desta etapa; use o formato `provider:model` (por exemplo, `anthropic:claude-sonnet-4-6`). Repassado ao subprocesso como `--model`. Não pode ser vazio quando informado. |
| `workdir` | _(cwd do orquestrador)_ | Diretório de trabalho do filho; caminhos relativos resolvem contra o cwd do orquestrador. Precisa existir e ser um diretório no momento da execução. |
| `skills` | _(ambiente herdado)_ | Lista de nomes de skills a forçar no subprocesso antes do primeiro turno. Repassada como `OCTOMIND_SKILLS` (separada por vírgulas) — o mesmo mecanismo de carga por ambiente de uma sessão interativa. Uma skill que não pode ser carregada faz a etapa falhar com `Skill <name> not found`. |
| `capabilities` | _(ambiente herdado)_ | Nomes exatos de capacidades instaladas a forçar antes do primeiro turno. Repassados como `OCTOMIND_CAPABILITIES` (separados por vírgulas); sem aliases nem correspondência aproximada. |
| `readonly` | `false` | Inicia o agente da etapa com `--readonly`: só ferramentas cuja anotação MCP `readOnlyHint` é true são oferecidas e podem rodar, então ele não tem shell e não pode delegar. Precisa ser `true` ou `false`. |

### Modo `parallel`: true ativa a concorrência

Subetapas rodam ao mesmo tempo e são reunidas antes de o bloco terminar. A próxima etapa de nível superior só começa depois que toda
subetapa termina. Subetapas não podem referenciar umas às outras; só o escopo externo.

Um campo `session = "continue"` numa subetapa paralela é **ignorado em silêncio** — subetapas paralelas sempre rodam com uma
sessão nova. O reuso de sessão continuada vale para execução sequencial, incluindo iterações de loop e visitas repetidas
em grafo.

**Campos do bloco** (na tabela `[[steps]]` com `parallel = true`):

| Campo | Padrão | Descrição |
|-------|---------|-------------|
| `min_success` | _(todas)_ | Mínimo de réplicas (contadas no bloco inteiro, depois da expansão de `count`) que precisam ter sucesso para o bloco passar. Permite que um fan-out tolere um ramo instável. Fora do intervalo → erro na validação prévia. |
| `max_parallel` | _(sem limite)_ | Teto de quantas réplicas rodam ao mesmo tempo (limitado por semáforo). Omita para lançar todas de uma vez. Precisa ser ≥ 1. |

**Modelos diferentes / prompts diferentes** são só subetapas nomeadas comuns — cada uma traz o próprio `model` e `prompt`.
Não há campo especial de "varredura de modelos"; copie um bloco `[[steps.run]]` por ramo (os nomes são únicos, então cada ramo é
referenciável). O único campo de fan-out é `count`, para repetir uma subetapa idêntica:

| Campo | Padrão | Descrição |
|-------|---------|-------------|
| `count` | _(1)_ | Roda esta subetapa N vezes **sem mudanças** — mesmo `role`, `model` e `prompt`. A amostragem pode gerar saídas diferentes; um agregador então escolhe/mescla a melhor (amostragem best-of-N). É só um atalho para copiar e colar o mesmo bloco N vezes. Precisa ser ≥ 2. Válido **só** numa subetapa paralela; rejeitado em outros lugares. |

```toml
name = "parallel-candidates"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2          # two successes out of five replicas are enough
# max_parallel = 4       # optional concurrency cap

  # Same task on two different models → two named sub-steps.
  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve:\n{{input}}"

  # Best-of-3 with one model + prompt → use count instead of copy-pasting.
  [[steps.run]]
  name   = "sampler"
  role   = "developer"
  prompt = "Solve:\n{{input}}"
  count  = 3
```

**Variáveis de agregação.** Depois que um bloco paralelo termina, dois tipos de `{{var}}` ficam disponíveis para etapas posteriores:

- `{{<sub-step-name>}}` — uma subetapa com `count` resolve para **todas as saídas das réplicas unidas** sob cabeçalhos
  `── <name> #N ──`. Uma subetapa comum resolve para a própria saída bruta, como antes.
- `{{<parallel-step-name>}}` — resolve para **a saída (agregada) de toda subetapa unida**, para que um agregador possa
  referenciar o bloco inteiro de uma vez, em vez de listar cada ramo.

Réplicas que falharam (sob `min_success`) são puladas nas duas uniões.

### Fan-out dinâmico (`match`)

Tudo acima é **estático** — os ramos são fixos no arquivo. Para abrir um número de ramos **definido em execução**
(por exemplo, uma etapa de planejamento emite uma lista, e você quer um ramo por item), adicione uma regex `match` ao bloco paralelo. A presença dela
muda o bloco para o modo **dinâmico**:

- `match` é uma regex aplicada à saída `source` nomeada explicitamente. Cada correspondência é um ramo.
- O bloco tem **exatamente uma** subetapa — o template por item.
- O próprio nome do bloco é a **variável de loop**. Dentro do template, `{{<block-name>}}` resolve para o *item correspondente deste
  ramo* (uma tarefa). A saída de cada ramo se acumula sob o **nome da subetapa**, então uma etapa posterior lê
  `{{<sub-step-name>}}` para obter *todos os ramos unidos*.
- O texto do item = **grupo de captura 1** da regex (a regex precisa definir um). Aparado; correspondências vazias são descartadas.
- O número de ramos só é conhecido na execução. `max_parallel` limita a concorrência; `max_cost` também vale enquanto os ramos executam
  (veja o orçamento de custo); `min_success` é uma contagem absoluta.

```toml
name = "dynamic-research"

[[steps]]
name   = "plan"
role   = "developer"
prompt = "Break this into independent research tasks, each wrapped in <task>…</task>:\n{{input}}"

[[steps]]
name         = "research"
parallel     = true
source       = "plan"
match        = "(?s)<task>(.*?)</task>"   # one branch per <task> block
max_parallel = 4
min_success  = 1
  [[steps.run]]
  name   = "researcher"
  role   = "developer"
  prompt = "Research this task thoroughly:\n{{research}}"     # {{research}} = THIS branch's one task

[[steps]]
name   = "summary"
role   = "developer"
prompt = "Synthesize all findings:\n\n{{researcher}}"         # {{researcher}} = every branch's output joined
```

`(?s)` permite que o corpo de uma tarefa ocupe várias linhas; `(.*?)` é não guloso, então cada `<task>…</task>` é um item próprio. Os dois nomes têm
papéis distintos no fan-out: `{{research}}` (o bloco) é a variável de loop — uma tarefa correspondente por ramo — enquanto
`{{researcher}}` (a subetapa) acumula a saída de todos os ramos. Depois que o bloco termina, tanto `{{researcher}}` quanto
a saída do próprio bloco `{{research}}` contêm o resultado unido. Há uma cópia pronta para rodar em
[`config-templates/workflow-research.toml`](../../config-templates/workflow-research.toml).

### Loop (`loop = true`)

As subetapas rodam em sequência dentro de cada iteração. Entre iterações, `exit_when` é comparado com a saída da etapa
nomeada:

- `exit_when = { output = "tester", contains = "NO ISSUES" }` — correspondência de substring
- `exit_when = { output = "tester", matches = "^PASS" }` — correspondência de regex do Rust
- omita `output` para testar a saída da etapa mais recente

Se `max_iterations` for atingido sem que o loop saia, o loop termina com as saídas da última iteração e um aviso no stderr
(o workflow **não** falha).

### Condicional (`conditional = true`)

`condition` testa a saída de uma etapa anterior (mesmo formato de `exit_when`). Na correspondência, rodam os nomes em `on_match`; senão,
roda `on_no_match`. Nomes de subetapas puladas resolvem para strings vazias em substituições posteriores.

Omitir `output` no `condition` testa a etapa concluída mais recentemente. Se **nenhuma** etapa terminou ainda (a
condicional é a primeira), o workflow falha com `conditional step '<name>': no prior step output to test`.

## Modos de sessão

| Modo                          | Comportamento                                                          |
|-------------------------------|------------------------------------------------------------------------|
| `session = "fresh"` (padrão)  | Sessão nova a cada invocação; o histórico de sessões anteriores não é reaproveitado. Arquivos de sessão e efeitos colaterais de ferramentas podem persistir. |
| `session = "continue"`        | Primeira execução: sessão nova, o ID é lembrado. Execuções seguintes (iteração 2+ do loop, ou nova tentativa) depois de uma execução bem-sucedida reusam a mesma sessão, depois de tentar enviar `/done` a ela. Uma nova tentativa antes de qualquer execução bem-sucedida inicia uma sessão nova. O reuso automático é limitado a esta invocação do workflow. |

**Regra do prompt em sessão continuada:** na *primeira* execução de uma sessão continuada, o prompt do template é enviado. Depois de uma
invocação anterior bem-sucedida, nas execuções seguintes, o prompt do template é **substituído** pela saída bruta da etapa anterior mais
recente — a sessão já tem o contexto completo, então só precisa do sinal mais novo para reagir. Isso permite rodar um
loop gerador/testador sem enviar de novo a especificação inteira a cada iteração.

Cada etapa tem o próprio ID de sessão. Num loop, `developer` e `tester` acumulam históricos independentes. O nome de sessão
gerado tem a forma `wf-<sanitized-workflow-name>-<step-name>-runN` (nomes do workflow e da etapa saneados para alfanuméricos ASCII
e `-`; N é reservado no diretório compartilhado de sessões). O workflow só lembra esses nomes nesta
invocação e não os reusa numa execução posterior. Isso não apaga os arquivos de sessão persistidos nem desfaz
mudanças no sistema de arquivos.

## Orçamento de custo (`max_cost`)

`max_cost` é um limite rígido em USD para o que uma execução do workflow gasta. Quando o custo da execução o alcança, nenhuma etapa envia outra
requisição ao modelo. Isso vale para etapas sequenciais e paralelas, novas tentativas, loops e tudo o que uma etapa inicia, como agentes
delegados, compressão do histórico e workflows aninhados. Uma requisição já em andamento termina, então a execução pode passar do limite em no
máximo uma requisição por processo em execução naquele momento.

Defina um valor positivo em USD antes de qualquer tabela `[[steps]]`, por exemplo:

```toml
name = "budgeted-summary"
max_cost = 1.0

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize:\n{{input}}"
```

Sem `max_cost`, o workflow não tem limite. `--dry-run` mostra o valor configurado.

Uma execução interrompida sai com código diferente de zero. Uma etapa interrompida pelo limite não é tentada de novo. Uma execução cuja última
requisição cai exatamente no limite termina normalmente.

Uma requisição a um modelo sem preço conhecido conta como `0`, portanto não aproxima a execução do limite. O relatório da execução
traz então `unpriced: true`.

Para contar o gasto entre processos, o workflow mantém um registro de gastos: um arquivo privado em um diretório temporário, removido quando a
execução termina. Cada processo de etapa acrescenta uma linha por resposta do modelo. O custo que um plugin informa também conta, mas o limite
não interrompe as requisições do próprio plugin. Veja [Variáveis de ambiente](../reference/04-environment-variables.pt-br.md) para as variáveis
que passam o registro às etapas, e a [Referência de configuração](../reference/03-config-reference.pt-br.md) para os campos de gasto de sessão.

## Novas tentativas e timeouts

- `retries = N` — até N tentativas adicionais em caso de falha (padrão 0 ≙ uma tentativa).
- Uma etapa "falha" quando o subprocesso sai com código diferente de zero **ou** não produz saída do assistente.
- `timeout = S` — segundos até o subprocesso ser morto (padrão 0 ≙ sem timeout). Um timeout conta como falha para
  a lógica de novas tentativas.
- Esgotadas as tentativas → o workflow sai com código diferente de zero com `step '<name>' failed after <N> attempts: <reason>`, em que
  `<reason>` é a falha da última tentativa — por exemplo `failed exit code Some(1) (attempt N/N)`, `timed out after Ss (attempt
  N/N)`, `produced no assistant output (attempt N/N)` ou um erro de inicialização citando o executável que falhou.

Para limitar cada tentativa, defina estes campos numa etapa sequencial antes da próxima tabela (substitua valores existentes):

```toml
timeout = 300
retries = 1
workdir = "."
```

Marcadores de prompt e a expansão de `<context>` rodam no orquestrador antes de o filho iniciar; definir `workdir` muda
o diretório do processo filho, não o diretório base usado nessa expansão inicial.

## Exemplo de ponta a ponta

Salve este loop gerador/testador como `gan.toml`; ele constrói, revisa e pontua:

```toml
name   = "gan"

[[steps]]
name   = "spec"
role   = "developer"
prompt = "User request:\n{{input}}\n\nWrite an implementation spec."

[[steps]]
name           = "refine"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nImplementation:\n{{developer}}\nReply NO ISSUES only when verification passes."

[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score this 1-10:
Spec: {{spec}}
Code: {{developer}}
Verdict: {{tester}}

SCORE: <n>/10
VERDICT: <PASS|FAIL>
"""
```

Rode-o:

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow gan.toml
```

### Fan-out → agregação (entre modelos)

Salve isto como `fanout.toml` para rodar a mesma tarefa em três modelos em paralelo, tolerar uma falha e depois ter um
agregador que escolhe e sintetiza a melhor resposta. Cada ramo é uma subetapa nomeada comum com o próprio `model`. Há
uma cópia pronta em [`config-templates/workflow-fanout.toml`](../../config-templates/workflow-fanout.toml).

```toml
name        = "fan-out-aggregate"
description = "Same task on three models in parallel, one judge synthesizes"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2                     # one model may fail; two is enough

  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gemini"
  role   = "developer"
  model  = "google:gemini-3-pro"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

[[steps]]
name   = "judge"
role   = "developer"
prompt = """
Independent solutions to the same task, one per model:

{{candidates}}

Pick the strongest, fix any flaws, and produce one final answer.
"""
```

`{{candidates}}` (o nome do bloco) expande para as três saídas dos ramos unidas sob os cabeçalhos `── opus ──`, `── gpt ──`, `── gemini
──`; ou referencie cada ramo direto como `{{opus}}` / `{{gpt}}` / `{{gemini}}`. Rode:

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow fanout.toml
```

## Saída de progresso (stderr)

Todo o progresso vai para o **stderr**. A renderização exata depende de o stderr ser um terminal:

- **Interativo (stderr é um TTY):** cada etapa abre uma caixa `╭ <name>` e, enquanto roda, um spinner vivo mostra o
  último evento do stream mais um agregado em andamento, esmaecido (tempo · custo · ⚒ferramentas). Quando a etapa termina, o spinner
  some e a caixa fecha com `╰ ✓ <name>  …stats`.
- **Por pipe / redirecionado:** sem spinner — os eventos são impressos à medida que chegam, atrás de um trilho `│ `. Você vê
  `ToolUse` (`▸ tool · server` mais parâmetros), `Skill`, `Status`, `McpNotification`, `Retry` e `Error`. Texto do assistente,
  pensamento e eventos de custo não são impressos ali; chamadas de ferramenta falhas aparecem na contagem `⚒N ✗F` nas
  estatísticas por etapa e totais.

Uma execução resumida fica assim, sem a cor e a coluna de contabilidade:

```text
workflow · my-workflow

╭ spec
│ ▸ shell · octofs
╰ ✓ spec  2.1s  · 1240 tok  · ⚒3

╭ developer  [1/3] refine
╰ ✓ developer  8.4s  · 3208 tok  · ⚒12

╭ tester  [1/3] refine
╰ ✓ tester  3.2s  · 1450 tok  · ⚒2
· loop 'refine' exit at iteration 1

╭ evaluator
╰ ✓ evaluator  1.8s  · 890 tok  · ⚒0

total · 15.5s  · 6788 tok  · ⚒17
```

- Subetapas paralelas não mostram eventos ao vivo; cada uma imprime uma linha de resultado quando o bloco termina.
- O cabeçalho é `workflow · <name>`; o rodapé real inclui duração, contabilidade agregada, tokens e contagens de ferramentas.
- Dentro de um loop, o título da caixa leva o sufixo `[i/max] <loop-name>`.
- Uma tentativa falha fecha com `╰ ✗ <name>  <reason>` em vez de `╰ ✓ …`.
- O glifo `⚒N` é a contagem de chamadas de ferramenta; com falhas, vira `⚒N ✗F` (F = chamadas falhas).

**De onde vêm os números.** As estatísticas vêm do stream JSONL emitido por `octomind run --format jsonl`: custo,
totais de tokens e rastreio de ferramentas por evento. `cost`, `input_tokens` e `output_tokens` por etapa vêm do payload do evento `cost`,
e o **total de tokens mostrado é `session_tokens`** (o total da sessão informado pela execução), *não*
`input + output`. As contagens de ferramentas são somadas ao vivo: `⚒N` sobe a cada evento `ToolUse` e `✗F` a cada
`ToolResult` falho. A duração é o tempo de relógio do subprocesso. O rodapé soma duração, custo, tokens e contagens de ferramentas
de todas as etapas.

> **Etapas de sessão continuada informam diferenças por invocação.** O subprocesso de uma etapa `session = "continue"` informa custo/tokens *acumulados* da sessão a cada retomada (iteração de loop ou nova tentativa). O Octomind subtrai o que a sessão da etapa já havia informado, para que a linha da etapa e o total do rodapé não recontem gasto de sessão já informado — sem isso, um loop de refinamento de N iterações contaria o custo ~N× a mais (em cascata). Etapas novas e paralelas são uma sessão nova a cada invocação e são informadas como estão.

## Saída legível por máquina: formato JSONL

Uma execução simples não escreve nada no stdout — é para ser acompanhada no stderr. Para consumir o resultado de um workflow
por programa, passe `--format jsonl`:

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
```

O stdout então leva JSON delimitado por quebras de linha:

- Etapas sequenciais emitem um evento `assistant` quando terminam:
  `{"type":"assistant","content":"…","step":"<step-name>","session_id":""}`. Numa etapa final sequencial, o evento
  `assistant` dela é o resultado final. Se a execução termina num bloco paralelo, o último evento contém só a saída da última
  subetapa; adicione um agregador sequencial para emitir um resultado combinado. Depois que todos os ramos paralelos se unem, é emitido um evento
  por subetapa (identificado pelo nome) com a saída acumulada dela; o agregado do bloco
  e a variável de loop de um bloco `match` dinâmico não são emitidos.
- Na conclusão bem-sucedida do workflow, um único evento `cost` no fim com os totais agregados (`session_tokens`,
  `session_cost` e o detalhamento de tokens de entrada/saída/cache/raciocínio). O `session_id` é vazio — um workflow não tem
  uma única sessão retomável.
- Os eventos `workflow_report` trazem os mesmos totais e uma entrada por etapa que executa um modelo, na ordem do arquivo:
  `{"name", "cost", "tokens", "result"}`. Um é impresso quando uma etapa começa ou termina, a cada 5 segundos enquanto o gasto cresce e uma
  vez no fim, seja qual for o fim da execução. O último também informa o motivo (`end_reason`: `finished`, `failed`, `cost_limit` ou
  `canceled`). `result` é `pending`, `running`, `ok`, `failed`, `canceled`, `cost_limit` ou `skipped`. Uma etapa executada várias vezes é
  somada, incluindo tentativas com falha. Um custo é sempre um número: uma requisição sem preço conhecido conta como `0`, e o evento e a
  etapa trazem então `unpriced: true`.

Ao receber SIGTERM ou SIGINT, o workflow para suas etapas, imprime o evento `workflow_report` e termina com esse sinal. Uma requisição ainda em andamento
quando a etapa foi parada não é contada. Um workflow que falha antes de começar, por exemplo com um arquivo inválido, não imprime evento algum.

O progresso por etapa ainda vai para o stderr nos dois modos. Numa execução real, só `jsonl` produz eventos de resultado no
stdout. `--format` aceita só `plain` (o padrão) e `jsonl`.

## Rodar de dentro de uma sessão

Você pode iniciar um workflow de tap a partir de uma sessão de duas formas. As duas rodam `octomind workflow <name> --format jsonl`
com sua entrada no stdin e o ambiente da sessão, e retornam o texto `assistant` da última etapa.

- `/workflow` lista os workflows de tap instalados, e `/workflow <name>` mostra a definição de um. `/workflow <name> <input…>`
  o roda, e o comando só retorna quando ele termina. Tudo depois do nome é a entrada, literalmente.
- A ferramenta `tap`: `tap(action="workflow", name="<name>", input="…")` o roda como tap-run em segundo plano e injeta o
  resultado no inbox da sessão como uma resposta de agente; `tap(action="workflow")` sem nome os lista;
  `tap(action="stop", session=<id>)` mata um que está rodando. Veja [Ferramentas MCP](07-mcp-tools.pt-br.md#ferramenta-tap-rodar-agentes-de-taps).

Só workflows de tap resolvem por nome aqui — caminhos TOML locais são um recurso só da CLI.

## Conferir o plano de execução

`octomind workflow myflow.toml --dry-run` valida o arquivo, resolve o grafo de execução e imprime o plano no
**stdout**. (Esse plano é o único stdout que uma execução *padrão* produz; `--format jsonl` ainda transmite eventos
`assistant` + `cost` por etapa — veja acima.) Ele não inicia processos `octomind run` e nunca lê o stdin (a validação roda
antes da etapa de stdin, e `--dry-run` retorna logo depois). Use para conferir um workflow antes de pagar por
tokens.

```bash
octomind workflow myflow.toml --dry-run
```

## Boas práticas

1. **Mantenha os prompts focados.** Cada etapa é a própria sessão — não tente enfiar uma tarefa de várias fases numa etapa só.
2. **Use `session = "continue"` em loops de refinamento.** Substituir o prompt pela saída da etapa anterior é o que faz um
   loop gerador/testador funcionar.
3. **Defina `max_iterations`** para limitar iterações de loop; use `max_cost` e timeouts por etapa como controles extras.
4. **Defina `timeout`** quando uma etapa puder travar numa dependência externa.
5. **`--dry-run` antes de toda mudança** para pegar variáveis não resolvidas e erros de digitação.
6. **Escolha os modelos das etapas de propósito**, definindo `model` só onde a etapa deve sobrescrever o papel resolvido.
7. **Acompanhe os totais.** Se um workflow custar mais do que você espera, as estatísticas por etapa no
   stderr mostram qual etapa.
8. **Mantenha os nós do grafo no nível superior.** Componha blocos paralelos, de loop e condicionais existentes com arestas, em vez de
   aninhar sintaxe a fundo.

## Fora do escopo

Intencionalmente não suportado (use composição de shell ou chame `octomind run` direto):

- Injeção de variáveis de CLI com `--var key=value` (o stdin é a única entrada)
- Definições de workflow dentro de `default.toml` (só arquivo externo)
- Reuso automático, entre invocações, dos nomes de sessão de workflow
- Um campo dedicado de artefato do workflow (uma etapa ainda pode gravar arquivos com as ferramentas)

## Perguntas comuns

**Por que o stdout está vazio?** Use `--format jsonl`. Para capturar os dois canais separadamente:

```bash
printf '%s\n' 'Summarize the deployment status' | octomind workflow myflow.toml --format jsonl > result.jsonl 2> progress.log
```

**Por que uma variável falha num grafo?** O produtor precisa executar na rota escolhida antes do consumidor. A ordem no arquivo
sozinha não garante disponibilidade no modo grafo.

**Por que o loop parou sem sucesso?** Atingir `max_iterations` emite um aviso e mantém as últimas saídas. Torne o marcador de
saída explícito no prompt do avaliador e inspecione o veredito dele.

**Por que o dry-run passou mas a execução falhou?** O dry-run verifica a estrutura; não executa papéis, não confere credenciais nem
verifica se o `workdir` de uma etapa existe. Ele pode buscar um workflow de tap nomeado para resolvê-lo.

## Validação

Verificações prévias (qualquer uma que falhe interrompe a execução antes de qualquer etapa rodar):

- O arquivo existe e é TOML válido.
- Nomes de etapa únicos em todo o arquivo.
- `'input'` é reservado (não dá para nomear uma etapa `input`).
- Toda `{{var}}` referencia `input`, um marcador embutido (`{{DATE}}`, `{{CWD}}`, `{{CONTEXT}}`, `{{GIT_STATUS}}`,
  …) ou uma saída declarada. Workflows ordenados exigem o produtor antes na ordem de declaração; workflows em grafo falham em
  execução se a rota escolhida chega a um consumidor antes de o produtor rodar.
- Uma etapa `parallel` estática tem ao menos 2 subetapas; `loop` tem ≥1 subetapa + `exit_when`; `conditional` tem `condition`
  e ao menos um de `on_match` / `on_no_match`.
- Padrões regex em `matches` compilam.
- `model`, quando informado em qualquer etapa, não pode ser string vazia.
- `max_cost`, quando definido, é um número positivo finito.
- O modo grafo exige `entry`, `max_transitions >= 1` e ao menos uma aresta. Todo destino de aresta precisa existir ou ser `$end`;
  todo nó precisa ser alcançável e ter exatamente uma última rota incondicional; ao menos uma rota para `$end` precisa ser
  alcançável.
- `count` só aparece em subetapas paralelas e é ≥ 2.
- `min_success`, quando definido, fica entre 1 e o total de réplicas do bloco; `max_parallel`, quando definido, é ≥ 1.
- `max_iterations` é ≥ 1.
- Um bloco paralelo com `match` (dinâmico): `source` cita uma saída disponível, a regex compila, ele tem **exatamente
  uma** subetapa, e o template não usa `count`. `min_success` (quando definido) é ≥ 1.

## Referência do código

- [CLI](../../src/commands/workflow.rs)
- [Campos TOML de workflow](../../src/workflow/schema.rs)
- [Validação](../../src/workflow/validate.rs)
- [Roteamento, sessões e contabilidade](../../src/workflow/run.rs)
- [Processos filhos e ambiente](../../src/workflow/proc.rs)

## Veja também

- [Comandos e agentes](10-commands-and-layers.pt-br.md)
- [Saída estruturada](11-structured-output.pt-br.md)
- [Guardrails](18-guardrails.pt-br.md)
- [Sistema de taps](../integration/04-tap-system.pt-br.md)
