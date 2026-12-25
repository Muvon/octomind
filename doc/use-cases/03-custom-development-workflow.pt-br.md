# Workflow de desenvolvimento personalizado com IA

Use este guia para montar um workflow de desenvolvimento personalizado que refina um pedido, pesquisa o checkout e implementa uma
correção. Ele cobre etapas sequenciais e um loop de revisão limitado para quem escreve TOML de workflow local.

## Primeiros passos

Use a CLI externa `octomind workflow <file.toml>` para encadear várias invocações independentes de `octomind run`. Cada etapa
é a própria sessão, com papel, modelo e ferramentas próprios. As saídas passam entre etapas pela substituição `{{step_name}}`.

Rode arquivos de workflow independentes pelo shell com o subcomando `workflow`. Dentro de uma sessão,
`/workflow <name> <input>` roda um workflow de tap. Veja [Workflows](../usage/09-workflows.pt-br.md) para os dois pontos de entrada.
Instale e autentique o Octomind antes de rodar os exemplos:

```bash
octomind login
```

> Este caso de uso cobre etapas **sequenciais** e a etapa de **loop**. Workflows também suportam etapas **paralelas** e
> **condicionais**, além de **roteamento em grafo** (um grafo de fluxo de controle `[[edges]]` limitado com `entry` e
> `max_transitions`) — veja [Workflows](../usage/09-workflows.pt-br.md) para isso, além da referência completa de `retries`,
> `timeout`, `model` e substituição de variáveis.

### Arquitetura

```text
echo "fix the login bug" | octomind workflow dev.toml
    |
    v
[refine]        Clarify the request and identify likely files
    |
    v
[research]      Read code, search patterns, gather context
    |
    v
[execute]       Produce the fix with full understanding
    |
    v
stderr (each step's response + per-step stats + totals)
```

## Configurar o workflow

Salve isto como `dev.toml` no checkout. O bloco de contexto lê `AGENTS.md`; mude esse caminho para o arquivo de instruções do
seu projeto se precisar. As tags de papel resolvem pelos taps configurados, com `muvon/tap` como fallback embutido
(clonado no primeiro uso e depois atualizado em segundo plano). Você pode trocar por tags instaladas ou papéis locais `[[roles]]`
definidos explicitamente. A etapa de execução demonstra uma sobrescrita de modelo da Anthropic e exige `ANTHROPIC_API_KEY`
e acesso a esse modelo; omita a linha `model` para usar o modelo do papel resolvido.

```toml
name   = "dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = """
Refine this request into a clear, actionable task. Guess which files might
be relevant, labeling guesses. Do not edit files. If already clear, return unchanged. Respond ONLY with the
refined task.

Request:
{{input}}
"""

[[steps]]
name    = "research"
role    = "developer"
session = "fresh"
workdir = "."                          # relative to the directory running the workflow
timeout = 300                          # seconds; 0 = no timeout (default)
prompt  = """
Gather the key context for this task. Search relevant files, read
implementations needed to verify behavior, and note conventions. Do not edit files. Output:
- Starting Points: key files/functions
- Patterns: code conventions
- Context: dependencies / related components

Task:
{{refine}}

Working directory: {{CWD}}
Project instructions:
<context>AGENTS.md</context>
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
model   = "anthropic:claude-sonnet-4-6"     # main model name override
retries = 1                                # one extra attempt on failure
prompt  = """
Implement the task using the gathered context.

Task:
{{refine}}

Context:
{{research}}
"""
```

Os exemplos usam estes campos opcionais de etapa sequencial (os padrões vêm de `src/workflow/schema.rs`, não da configuração global):

| Campo | Padrão | O que faz |
|-------|---------|--------------|
| `session` | `"fresh"` | `"fresh"` = sessão nova; `"continue"` = retoma a mesma sessão entre iterações de loop |
| `model` | _(padrão do papel)_ | Sobrescrita `provider:model` repassada como `--model`; não pode ser vazia quando definida |
| `timeout` | `0` | Segundos até o subprocesso ser morto; `0` = sem timeout. Um timeout conta como falha |
| `retries` | `0` | Tentativas extras quando a etapa falha (total de tentativas = `retries + 1`) |
| `workdir` | Herda o cwd do workflow | Diretório do subprocesso; caminhos relativos resolvem a partir do processo do workflow, não do arquivo TOML |

Uma etapa **falha** quando o subprocesso `octomind run` sai com código diferente de zero, não produz saída do assistente ou atinge o `timeout`.
Esgotadas as tentativas, o workflow inteiro para e sai com código diferente de zero com `step '<name>' failed after <N>
attempts: <reason>`.

## Rodar e inspecionar os resultados

```bash
octomind workflow dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow dev.toml
```

O texto acumulado do assistente de cada etapa é renderizado no stderr, junto com tempo, custo e tokens. Vários eventos de assistente
de um subprocesso são unidos com quebras de linha. A execução simples de workflow deixa o stdout vazio. Para capturar
saída legível por máquina, rode:

```bash
printf 'Fix the login bug: valid credentials return 401.\n' \
  | octomind workflow dev.toml --format jsonl > results.jsonl 2> progress.log &&
  jq -ers '.[] | select(.type == "assistant" and .step == "execute") | .content' results.jsonl
```

Se `execute` falhar, `results.jsonl` ainda pode conter a resposta de `research`. Com `&&`, o `jq` só roda depois que o
workflow dá certo. O filtro seleciona a resposta de `execute`.

O JSONL de workflow emite as respostas das etapas concluídas com o nome em `step`, seguidas de um evento `cost` agregado. `--dry-run`
valida e imprime um plano sem ler o stdin nem iniciar sessões; não verifica o acesso ao provedor nem o sucesso da
tarefa.

> **Prompts de etapa de workflow resolvem três tipos de `{{var}}`:** `{{input}}` (stdin), qualquer saída anterior `{{step_name}}` e
> marcadores embutidos (`{{DATE}}`, `{{CWD}}`, `{{GIT_STATUS}}`, …). A validação prévia (`src/workflow/validate.rs`,
> que roda até com `--dry-run`) rejeita **qualquer outra** `{{var}}` antes de o workflow rodar. Você também pode incluir um arquivo com
> um bloco `<context>path</context>` / `<context>path:start:end</context>`. Veja [Workflows → Substituição de
> variáveis](../usage/09-workflows.pt-br.md#substituição-de-variáveis).

## Adicionar um loop de validação limitado

Salve esta alternativa como `validated-dev.toml` para adicionar um ciclo pesquisador/testador. As duas subetapas mantêm uma sessão continuada
com `session = "continue"`, então cada iteração do loop se apoia na anterior em vez de começar do zero:

```toml
name   = "validated_dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = "Refine: {{input}}"

[[steps]]
name           = "verify"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", matches = '^\s*READY\s*$' }

  [[steps.run]]
  name    = "research"
  role    = "developer"
  session = "continue"
  prompt  = "Gather context for: {{refine}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = """
Is the gathered context sufficient to proceed?
- Yes  → reply READY
- No   → state what's missing

Context:
{{research}}
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
prompt  = "Implement: {{refine}}\n\nContext:\n{{research}}"
```

Rode com:

```bash
octomind workflow validated-dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow validated-dev.toml
```

Sessões continuadas se comportam assim:

- A **iteração 1** roda `research` com o prompt do template (`Gather context for: <refined task>`), depois `tester` com
  o prompt do template dele.
- **Iteração 2+**: em cada etapa de sessão continuada, o `octomind` primeiro tenta `/done` (melhor esforço) para comprimir o
  contexto anterior e depois **substitui o prompt do template pela saída bruta da etapa anterior mais recente**. Então, na rodada 2,
  `research` não recebe de novo `Gather context for: …`; recebe o último veredito do `tester` e reage a ele. Do mesmo modo,
  `tester` reage à saída nova de `research`. A sessão já tem a tarefa completa, então cada rodada só a alimenta com
  o sinal mais novo.
- Depois de cada iteração, `exit_when` é testado. O loop para assim que a saída do `tester` for `READY`, permitindo
  espaços ao redor. A regex ancorada evita corresponder a `NOT READY`.

O reuso de nomes de sessões continuadas é **limitado a uma única invocação de `octomind workflow`** — os nomes gerados
(`wf-<workflow>-<step>-<uuid>`) são criados de novo a cada execução; o histórico persistido não é apagado automaticamente.
Para a referência completa desse comportamento, veja [Workflows → Modos de sessão](../usage/09-workflows.pt-br.md#modos-de-sessão).

Atingir `max_iterations` sem correspondência avisa e segue para `execute` com as últimas saídas. É um loop de refinamento
limitado, não uma barreira de aprovação obrigatória. Use [roteamento condicional ou em grafo](../usage/09-workflows.pt-br.md#tipos-de-etapa)
quando a implementação precisar depender de um veredito.

## Perguntas comuns

- **Por que o stdout está vazio?** Workflows simples renderizam no stderr. Use o comando JSONL acima para coletar a saída das etapas.
- **Por que o pesquisador recebeu a resposta do testador?** No reuso, uma etapa continuada recebe a saída da etapa anterior mais
  recente em vez do template original. Cada etapa nomeada guarda a própria conversa; as etapas não compartilham uma.
- **Por que uma etapa repetiu mudanças em arquivos?** Novas tentativas rodam etapas falhas de novo; não desfazem efeitos no sistema de arquivos. O
  exemplo permite uma nova tentativa em `execute`, então use só quando repetir trabalho parcial for aceitável.
- **Por que uma variável é rejeitada?** Prompts sequenciais podem referenciar `input`, saídas concluídas e marcadores
  embutidos. `--dry-run` pega referências para a frente indisponíveis e condições de loop malformadas antes de o trabalho começar.

## Finalidade do modelo e sobrescritas

O Octomind usa dois modelos: o **principal**, que faz o trabalho, e o de **compressão**, que encolhe a conversa. Etapas de
workflow são subprocessos `octomind run` comuns, então o `model` opcional de uma etapa muda só o modelo principal daquele
subprocesso, não o de compressão. Por padrão os dois são `octohub:auto`, servido pelo hub do Octomind depois do
`octomind login`. O workflow acima sobrescreve o modelo principal em uma etapa para mostrar como.

O Octomind escolhe o modelo principal de uma etapa de workflow nesta ordem (o mais alto tem precedência):

1. **`model = "provider:model"` por etapa** — mostrado acima. Sobrescreve só o nome do modelo e mantém todos os
   outros parâmetros resolvidos.
2. O modelo declarado pela definição de papel/agente de tap da etapa (uma entrada `[[roles]]` simples ou o papel do manifesto de um agente
   de tap).
3. Uma entrada em `[taps]` que mapeia a tag do agente para um nome de modelo.
4. A seção `[model]`, que a sua configuração precisa ter.

## Veja também

- [Referência de workflows](../usage/09-workflows.pt-br.md)
- [Revisão de código em CI/CD](01-ci-cd-code-review.pt-br.md)
- [Delegação entre vários agentes](05-multi-agent-delegation.pt-br.md)
