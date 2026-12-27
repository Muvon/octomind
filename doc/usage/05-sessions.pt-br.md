# Sessões: retome e persista conversas de agentes

Inicie, retome e inspecione conversas do agente de IA Octomind pelo terminal e mantenha-as persistentes entre execuções
separadas. Este guia também cobre execuções por pipe, operação em segundo plano, configurações salvas e os pontos de entrada para
clientes ACP e WebSocket.

## Iniciar sessões

```bash
# Default agent (assistant)
octomind run

# A tap agent from the registry
octomind run developer

# Read-only session: only tools marked read-only run
octomind run developer --readonly

# Named session
octomind run --name feature-auth

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6
```

Sem argumento, `octomind run` usa o `default` configurado, que é `assistant`. Um nome se refere a um papel da sua
configuração ou então a um agente de tap com esse nome: `developer` inicia o agente `developer`. Um papel da configuração com o
mesmo nome de um agente de tap tem prioridade. Uma tag é `<namespace>`, o agente base de um namespace (`developer`), ou
`<namespace>:<variant>`, uma variante de um tap privado (`acme:reviewer`); `<namespace>:default` é o agente base.

## Sessões somente leitura

`octomind run <name> --readonly` (e `octomind acp <name> --readonly`) inicia uma sessão em que só as ferramentas cuja anotação MCP `readOnlyHint` é true são oferecidas e podem rodar. Uma ferramenta sem dica conta como mutável, e runners de shell declaram `readOnlyHint: false`, então a sessão não tem shell. Ela não pode delegar, e `/run` e `/workflow` são recusados. Os scripts que você configurou ainda rodam: hooks, validators e pipes de guardrail, scripts `validate` de skills, e plugins. O modo limita as ferramentas que o modelo pode chamar, não esses scripts. Em code mode, só as ferramentas somente leitura estão no catálogo.

O modo é fixo durante a vida da sessão e é restaurado quando você a retoma, com ou sem a flag. Passar `--readonly` ao retomar uma sessão gravável a torna somente leitura daí em diante.

## Retomar sessões

```bash
# Resume by name
octomind run --resume feature-auth

# Resume most recent
octomind run --resume-recent

# Pick a recent session interactively
octomind run --resume
```

No seletor, pressione Enter para retomar a sessão selecionada. Esc encerra o Octomind sem erro, sem iniciar uma
sessão, criar um log de sessão nem enviar uma solicitação ao modelo. Se não houver sessões salvas, `--resume` inicia
uma nova sessão diretamente.

`--name feature-auth` retoma essa sessão se ela já existir. Sem uma tag explícita, uma sessão retomada mantém o
papel salvo; uma tag explícita escolhe outro papel. `--resume-recent` procura nas sessões do diretório de trabalho
atual. `--resume` sem valor exige um terminal interativo; scripts precisam informar um nome de sessão.

Liste as sessões salvas, 15 por página:

```text
/list
/list 2
```

Comece uma sessão nova no meio da conversa:

```text
/new
/new Auth Refactor
```

`/new Auth Refactor` dá um título de exibição à sessão nova. Para renomear a sessão atual sem mudar o nome
usado por `--resume` ou `send`, use `/rename`; sem argumento, limpa o título:

```text
/rename Auth Refactor
/rename
```

## Formatos de saída

| Modo | Comportamento |
|------|----------|
| Interativo (sem `--format`, TTY) | Sessão de terminal com cores, markdown e animações |
| `--format plain` | Lê um prompt do stdin e roda sem interação; stdin por pipe escolhe a renderização não interativa |
| `--format jsonl` | Roda sem interação e sempre emite JSON Lines estruturado, com ou sem TTY. Ideal para automação. |

Envie por pipe um prompt não vazio, em vez de passá-lo como argumento posicional:

```bash
printf '%s\n' 'Explain the authentication module.' | octomind run developer --format plain
printf '%s\n' 'List the project entry points.' | octomind run --format jsonl > session-events.jsonl
```

Stdin por pipe também seleciona a operação não interativa sem `--format`. JSONL é um stream de eventos, não um único
resultado JSON. A detecção de terminal no modo plain usa o stdin; não é uma flag incondicional de remoção de cores.

Para respostas finais restritas por schema, veja [Saída estruturada](11-structured-output.pt-br.md) para exemplos de `--schema`.

## Modo daemon

Mantenha uma sessão viva em segundo plano para que outros processos possam injetar mensagens nela:

```bash
printf '%s\n' 'Wait for further instructions.' | \
  octomind run --name ci-watcher --daemon --format jsonl > ci-watcher.jsonl 2> ci-watcher.err &
```

Envie mensagens a ela com `octomind send`:

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Summarize your progress."
```

O `&` do shell joga o processo para segundo plano; `--daemon` o mantém escutando depois de um turno. Espere a inicialização terminar antes de
enviar. Um `send` bem-sucedido confirma a entrega da mensagem, não a conclusão do trabalho do modelo. Um stdin que não é TTY precisa
conter um prompt mesmo no modo daemon; `/dev/null` produz um erro de entrada vazia.

Com stdin de terminal, `--daemon --format jsonl` pode iniciar sem prompt inicial. `--daemon` sem `--format` num
terminal entra no caminho de entrada interativa. Para uso sem supervisão, prefira o exemplo explícito com pipe acima.

Veja [Daemon e hooks](../integration/03-daemon-and-hooks.pt-br.md) para a integração com webhooks.

## Comandos de sessão

O Octomind executa os comandos com barra que conhece. Alguns, como `/done`, `/run` e `/prompt`, podem chamar um modelo.
Na CLI, um comando desconhecido vai para o modelo como entrada comum. Veja a [Referência de comandos de
sessão](../reference/02-session-commands.pt-br.md) para os argumentos de cada comando.

| Área | Comandos e exemplos concretos |
|---------|--------------------------------|
| Ciclo de vida | `/help`, `/exit`, `/quit`, `/clear`, `/list 2`, `/new Auth Refactor`, `/rename Auth Refactor` |
| Monitoramento | `/status`, `/info`, `/report`, `/loglevel debug` |
| Modelo e comportamento | `/model octohub:auto`, `/role assistant`, `/effort high`, `/prompt` |
| Contexto e compressão | `/done`, `/context tool`, `/context large` |
| Responder | `/reply`, `/reply 2`, `/reply parser fix`, `>` no começo de uma linha do prompt |
| Mídia e área de transferência | `/image screenshot.png`, `/video demo.mp4`, `/copy all` |
| Ferramentas e planejamento | `/mcp`, `/run`, `/plan`, `/skill`, `/schedule` |
| Conta, aprendizado e visualização | `/usage`, `/login`, `/share`, `/analyze`; com o plugin Besydr também `/learning list` |

`/?` é um alias de `/help`.

`/status` é o painel de atividade: a visão padrão é concisa e só do que está ativo entre agentes, jobs MCP em segundo plano e
monitores de comando. Use `/status agents`, `/status monitors` ou `/status jobs` para a visão completa da categoria. O status é
restrito ao processo e à sessão atuais.

Por exemplo, inspecione as ferramentas disponíveis, o plano atual e a atividade em segundo plano:

```text
/mcp
/plan
/status agents
/status monitors
/status jobs
```

`/run`, `/prompt`, `/skill` e `/schedule` sem argumentos listam as entradas disponíveis. `/plan` mostra o plano;
só um plugin pode mudá-lo. `/share` envia o log para que você o veja em um link. `/analyze` serve o log a partir do
localhost para o visualizador no navegador, então nada é enviado.

`/workflow` lista workflows de tap; `/workflow <name> <input>` roda um — ele chama `octomind workflow <name> --format jsonl` com a entrada no stdin e retorna a saída da última etapa. Veja [Workflows](09-workflows.pt-br.md) para o formato do arquivo e exemplos de CLI.

## Responder parte de uma resposta

Use `/reply` para responder ponto a ponto uma resposta anterior do assistente. Ele começa seu próximo prompt com essa resposta como
citação em markdown; apague as linhas que não precisa e digite sua resposta embaixo:

```text
/reply
```

O prompt então contém, por exemplo, depois de aparar:

```text
> Fixed the parser and added a regression test.
> Should I also update the CLI docs?

Yes, update the docs too.
```

`/reply 2` cita a resposta anterior à última, e `/reply parser fix` cita a última resposta que contém essas palavras.
Aperte Tab depois de `/reply ` para escolher num menu: cada linha mostra quando a resposta foi enviada, o tamanho e como
começa, então você escolhe pelo conteúdo e não pelo número.

Para citar linhas isoladas em vez de uma resposta inteira, digite `>` no começo de uma linha do prompt. Um menu lista linhas de respostas
recentes, da mais nova à mais antiga; digite palavras para estreitar e aperte Enter para inserir a linha destacada. Digite `>` de novo para a
próxima linha e escreva sua resposta. Esc fecha o menu. Veja [`/reply`](../reference/02-session-commands.pt-br.md#reply-nwords)
para o comportamento completo.

## Acompanhar custos

Acompanhe o uso de tokens e os gastos:

```text
/info
/report
```

`/info` mostra:

- Contagens de tokens (entrada, saída, em cache, raciocínio)
- Custo acumulado da sessão; `/report` fornece o detalhamento de uso
- Custo e tokens que a sessão usou nas últimas 24 horas, nos últimos 7 dias e no mês corrente
- Economia estimada com cache
- Médias de tokens por ferramenta, resposta, requisição (entrada) e compressão (cada uma só quando diferente de zero)
- Estatísticas de marcadores de cache (marcadores de sistema / ferramenta / conteúdo, tokens fora do cache)
- Estatísticas de compressão (quando houve compressão)
- Tempos de requisição/turno, mais um bloco de linhas de cada plugin que responde ao pedido de status

O detalhamento do próprio plugin sobre chamadas de modelo também é salvo no registro de custo da sessão, em `supervisor_accounting`.

Edite estas chaves raiz antes de qualquer cabeçalho de tabela para definir limites em USD (ambas são `0.0` por padrão, desativadas):

```toml
max_session_spending_threshold = 5.0
max_request_spending_threshold = 1.0
```

O limite de sessão pergunta ao usuário de terminal se deve continuar e zera o ponto de referência ao aceitar; entrada por pipe e
ACP/WebSocket recusam automaticamente. O limite de requisição para o trabalho restante da requisição atual. Essas verificações usam o
gasto registrado, então uma chamada ao provedor pode passar de um limite antes da próxima verificação.

## Tempo e energia humanos

`/report` também estima quanto a sessão custou a *você*: as horas de timesheet que ela ocupou e a energia mental que consumiu.
`/report day`, `/report week` e `/report month` somam isso nas suas sessões interativas de CLI desde a meia-noite local, a segunda-feira
ou o dia 1º do mês, por dia e por projeto; adicione `here` para contar só o projeto atual.

```text
/report
/report day
/report week here
/report month
```

Por requisição, `human` é o tempo que a requisição ocupou de você, `DHE` a energia em equivalentes de hora profunda (1 DHE é uma hora
de código profundo antes da IA; o orçamento diário é de 4 DHE), `lines` quantas linhas a execução mudou, e `read` quanto do tempo de leitura
delas você gastou antes da sua próxima mensagem — `unread` na última resposta. As linhas abaixo da tabela dividem seu
tempo em revisão de código, diálogo/verificações de comportamento e espera, e listam os sinais de alerta.

### Por que dois números

Quando um agente escreve o código, seu trabalho passa de escrever para especificar e revisar, e o tempo deixa de ser um bom
indicador de esforço: uma hora revisando saída de agente cansa mais que uma hora programando à mão, e uma hora esperando um
agente cansa muito menos. Timesheets precisam das horas (**tempo**); seu limite de carga de trabalho precisa do desgaste (**energia**). Um dia pode
registrar 8 horas enquanto a energia bate o orçamento diário ao meio-dia.

Autorrelatos não são confiáveis aqui — desenvolvedores num ensaio randomizado ficaram 19% mais lentos com IA enquanto achavam
estar 20% mais rápidos (METR 2025) — então os dois números são calculados a partir do log da sessão, em vez de perguntados.

### Como o tempo é estimado

Cada mensagem genuína do usuário começa um turno. A execução do agente dura até a última mensagem de assistente ou ferramenta antes da sua
próxima entrada; comandos com barra e mensagens de sistema injetadas não são turnos.

1. **Estimativa do turno.** Ler o texto visível da execução anterior a 238 palavras/min (Brysbaert 2019), revisar as linhas
   mudadas a 6,7 linhas/min, cerca de 400 linhas/h (Cohen 2006), e digitar sua entrada a 52 palavras/min (Dhakal et al. 2018),
   mais `think_overhead_min`.
2. **Tempo ativo** antes de uma entrada é o intervalo desde o fim da execução anterior, limitado a `deliberation_factor` × a
   estimativa: um intervalo maior significa que você estava longe ou em outra coisa; um curto (entrada colada) continua curto. A primeira entrada de
   uma sessão é medida a partir da abertura dela. Depois da última execução, soma-se a leitura do texto dela — já quando
   você roda `/report` logo após a resposta; as linhas mudadas ficam `unread` até a próxima mensagem.
3. **Sobreposição.** A atenção só acompanha uma coisa por vez. Onde os intervalos ativos de sessões paralelas se sobrepõem, esses minutos são
   divididos igualmente entre as sessões.
4. **Espera.** Tempo sem nenhum intervalo ativo em lugar algum enquanto uma execução está em andamento conta como espera, mas só por
   `attention_window_min` depois da sua última entrada naquela sessão. Uma execução autônoma longa custa a você o lançamento e a
   revisão, não a duração. Tempo sem nenhum dos dois é ocioso e não é contado.

O tempo de uma sessão é a soma dos minutos ativos e de espera, e o total do dia nunca conta um minuto duas vezes. Os períodos são calculados
dia a dia, já que o orçamento de energia e os sinais são diários. O projeto é o nome do diretório no nome da sessão
(`YYMMDD-<project>-HHMM-<id>`); uma sessão iniciada com um `--name` personalizado é o próprio projeto.

### Revisão de código ou verificação de comportamento

O que você lê é medido, não presumido. O tempo antes da sua próxima mensagem cobre primeiro ler o texto do agente,
decidir e digitar (com a folga do `deliberation_factor`); só o tempo que sobra conta como leitura do código mudado,
até as 400 linhas/h que ela exige. Uma resposta curta depois de uma mudança grande é uma **verificação de comportamento** — você confia no resultado, roda,
ou lê o resumo — e mostra um `read` baixo; uma longa é uma **revisão de código** e mostra até 100%. Você sabe qual
fez; o relatório mostra as duas partes lado a lado, e nada é sinalizado por escolher uma verificação de comportamento.

### Como a energia é estimada

Minutos de leitura de código pesam `review_weight`; diálogo, escrita de spec e verificações de comportamento pesam 1; espera acompanhada pesa
`wait_weight`. Cada troca entre sessões paralelas sem uma pausa de 10 minutos custa `switch_cost_dhe`.

A revisão pesa mais que a escrita porque validar saída é trabalho de vigilância: a detecção cai em 15–30 minutos, e
o trabalho é exigente e estressante, não passivo (Mackworth 1948; Warm, Parasuraman & Matthews 2008). Monitorar
um sistema automatizado costuma ser mais difícil que fazer a tarefa você mesmo (Bainbridge 1983). A IA generativa move o esforço de
produzir para verificar (Lee et al. 2025), a carga de verificação explica em parte o estresse e a fadiga que se acumulam entre
tarefas com assistentes de código de IA (When Help Hurts, CHI 2026), e supervisionar ferramentas de IA além da própria capacidade produz uma
fadiga mental distinta ("AI brain fry", Bedard et al. 2026).

O orçamento de 4 DHE segue as cerca de 4 horas por dia que profissionais de elite sustentam em prática deliberada (Ericsson,
Krampe & Tesch-Römer 1993). Com os pesos padrão, 1,5 h de escrita de spec mais 1,25 h de revisão o atingem.

### Sinais de alerta

| Sinal | Quando aparece | Base |
|------|------------|-------|
| `rubber-stamp` (linha) | Uma execução mudou 50+ linhas e sua próxima mensagem veio em menos de 30% do tempo que leva só para ler o texto do agente e responder | O engajamento com a saída do agente cai conforme a tarefa avança (Catalan et al. 2026) |
| Bloco profundo | Intervalos ativos encadeados sem pausa de 10 minutos por mais de 90 minutos | Sessões de revisão de 60–90 minutos (Cohen 2006); pausas de 10 minutos zeram o acúmulo de estresse (Microsoft WorkLab 2021) |
| Acima do orçamento | A energia passa de 4 DHE | Ericsson, Krampe & Tesch-Römer 1993 |

Um rubber-stamp não é uma verificação de comportamento: significa que uma mudança grande foi aprovada antes mesmo que o resumo pudesse ter sido
lido, que é quando a fadiga entrega bugs.

### Calibrar

As velocidades de leitura, revisão e digitação e os limites dos sinais são valores fixos de pesquisa. As seis chaves `[timing]` (veja a
[Referência de configuração](../reference/03-config-reference.pt-br.md#timing)) são palpites iniciais que devem ser ajustados por pessoa:

1. Por 5–10 dias úteis, registre o tempo por tarefa à mão com um cronômetro trocado a cada mudança de tarefa e anote uma
   nota de fadiga no fim do dia (NASA-TLX, ou de 1 a 10).
2. Ajuste `think_overhead_min`, `deliberation_factor` e `attention_window_min` até os tempos de sessão do `/report day`
   baterem com o registro; busque um erro mediano por tarefa dentro de 15%.
3. Mantenha o peso de diálogo e spec em 1 e ajuste `review_weight`, `wait_weight` e `switch_cost_dhe` contra as notas de
   fadiga.

### Limitações

- Trabalho fora das sessões — ler documentação, revisar na IDE, reuniões — é invisível.
- Linhas mudadas são as linhas das edições do próprio agente conforme um editor por id de linha (`text_edit`, `batch_edit` do octofs) as
  informa. Diffs que o agente só lê, como `git diff` num shell, não contam, e arquivos gravados via `shell` ou
  criados inteiros são invisíveis.
- As velocidades de leitura e digitação são médias da população; código complexo é lido mais devagar que 400 linhas/h.
- `/report day` conta só sessões que uma pessoa conduziu pela CLI interativa. Execuções de tap, etapas de workflow, prompts de disparo único do
  `octomind run` e sessões ACP/WebSocket ficam de fora porque os prompts muitas vezes vêm de outro agente;
  isso também exclui uma pessoa digitando num editor ACP. Sessões usadas pela última vez antes de esse marcador existir também ficam de fora.
- Os pesos de energia são hipóteses, não medições, e um único número funde a carga executiva (revisão, spec) com outros
  tipos de fadiga.
- A estimativa é para autorrelato e normas de equipe. Usada para vigilância por minuto, mudaria o comportamento
  e deixaria de medir o que diz medir.

### Referências

- Bainbridge, L. (1983). Ironies of automation. *Automatica*, 19(6), 775–779.
- Bedard, J., Kropp, M., Hsu, M., Karaman, O. T., Hawes, J., & Kellerman, G. R. (2026, March). When using AI leads to
  "brain fry". *Harvard Business Review*. <https://hbr.org/2026/03/when-using-ai-leads-to-brain-fry>
- Brysbaert, M. (2019). How many words do we read per minute? A review and meta-analysis of reading rate. *Journal of
  Memory and Language*, 109, 104047.
- Catalan, C. R., Dizon, L. M., Monderin, P. N., & Kuang, E. (2026). "I'm not reading all of that": Understanding
  software engineers' level of cognitive engagement with agentic coding assistants. CHI 2026 Workshop on Tools for
  Thought. <https://arxiv.org/abs/2603.14225>
- Cohen, J. (2006). *Best Kept Secrets of Peer Code Review*. SmartBear Software (Cisco case study).
- Dhakal, V., Feit, A. M., Kristensson, P. O., & Oulasvirta, A. (2018). Observations on typing from 136 million
  keystrokes. *CHI 2018*.
- Ericsson, K. A., Krampe, R. T., & Tesch-Römer, C. (1993). The role of deliberate practice in the acquisition of expert
  performance. *Psychological Review*, 100(3), 363–406.
- Lee, H.-P., et al. (2025). The impact of generative AI on critical thinking: Self-reported reductions in cognitive
  effort and confidence effects from a survey of knowledge workers. *CHI 2025*.
- Mackworth, N. H. (1948). The breakdown of vigilance during prolonged visual search. *Quarterly Journal of Experimental
  Psychology*, 1(1), 6–21.
- METR (2025). Measuring the impact of early-2025 AI on experienced open-source developer productivity.
  <https://arxiv.org/abs/2507.09089>
- Microsoft WorkLab (2021). Research proves your brain needs breaks.
- Warm, J. S., Parasuraman, R., & Matthews, G. (2008). Vigilance requires hard mental work and is stressful. *Human
  Factors*, 50(3), 433–441.
- When help hurts: Verification load and fatigue with AI coding assistants (2026). *CHI 2026*.
  <https://doi.org/10.1145/3772318.3791176>

## Ajustar modelo e comportamento

Alguns comandos mudam configurações em execução sem mexer na configuração global:

- `/model <provider:model>` troca o modelo ativo e **o salva no arquivo da sessão**, então a retomada o restaura.
  Não muda sua configuração global.
- `/effort <level>` define o esforço de raciocínio da sessão (`none`, `low`, `medium`, `high`, `xhigh`, `max`) e também o salva
  no arquivo da sessão. Espelha o campo de configuração `reasoning_effort` e é ignorado por modelos que não pensam. Veja
  [Configuração](03-configuration.pt-br.md).
- `/loglevel <none|info|debug>` muda a verbosidade dos logs só na sessão em execução. **Nunca** é salvo no
  arquivo da sessão nem na configuração global.

```text
/model octohub:auto
/effort high
/loglevel debug
```

## Multimodal (visão)

Anexe imagens para análise da IA:

```text
/image screenshot.png
Explain the error shown in this screenshot.
```

Use um caminho de imagem existente. Com uma imagem copiada para a área de transferência do sistema, anexe sem caminho:

```text
/image
Describe this image.
```

Formatos de imagem suportados: PNG, JPEG, GIF, WebP. Imagens maiores que 5 MiB são rejeitadas, e as imagens são
redimensionadas automaticamente para caber em 1568x1568.

Anexe vídeos:

```text
/video demo.mp4
Summarize the actions in this video.
```

Use um caminho de vídeo existente. `/video` exige um caminho; sem argumento, nada é anexado depois da verificação de capacidade do modelo.
Formatos de vídeo suportados: mp4, mov, avi, webm, mkv, m4v, 3gp. Vídeos maiores que 100 MiB são rejeitados. No modo interativo,
`Ctrl+V` também pode anexar um arquivo de vídeo copiado ou uma imagem da área de transferência.

Os anexos ficam na fila para a sua **próxima** mensagem em vez de serem enviados na hora, e o suporte a visão/vídeo depende do
modelo ativo. Use `/model` para conferir ou trocar para um modelo com visão.

## Gerenciamento de contexto

Conforme as sessões crescem, gerencie o contexto para controlar custos:

| Comando | Efeito |
|---------|--------|
| `/done` | Força a compressão de contexto; com o plugin Besydr, também inicia a extração de lições |
| `/context` | Vê o contexto atual (igual a `/context all`) |
| `/context all` | Mostra todas as mensagens |
| `/context assistant` | Mostra só mensagens do assistente |
| `/context user` | Mostra só mensagens do usuário |
| `/context tool` | Mostra só mensagens de ferramenta |
| `/context large` | Mostra mensagens cujo conteúdo passa de 1000 bytes UTF-8 |

Um filtro não reconhecido retorna um erro que lista os filtros válidos.

A compressão automática também roda conforme as sessões crescem. Veja [Compressão](08-compression.pt-br.md).

```text
/context large
/done
/learning list    # only with the Besydr plugin
```

`/done` ignora os limites da compressão automática e mantém a sessão aberta. Com o plugin Besydr, a extração de lições roda
de forma assíncrona sobre a transcrição de antes da compressão; a lista de aprendizado pode não atualizar na hora.

## Instruções de projeto

Veja [Configuração](03-configuration.pt-br.md#instruções-de-projeto-e-variáveis-de-template) para o carregador de `AGENTS.md` e um
exemplo de instruções de projeto.

## Conectar um cliente ACP ou WebSocket

Configure um cliente ACP para iniciar este comando via stdio:

```bash
octomind acp developer --name editor-session
```

O ACP cria sessões quando o cliente pede. Veja [Protocolo ACP](../integration/02-acp-protocol.pt-br.md) para o ciclo de vida do
cliente. Para iniciar um servidor WebSocket para um cliente:

```bash
octomind server developer --host 127.0.0.1 --port 8080
```

Clientes de navegador precisam ter a origem exata permitida, por exemplo:

```bash
octomind server --allow-origin http://localhost:3000
```

Veja [Servidor WebSocket](../integration/01-websocket-server.pt-br.md) para os payloads JSON de sessão e mensagem. A disponibilidade de
comandos e os efeitos no ciclo de vida dependem do transporte; as transcrições interativas deste guia miram a CLI.

## Armazenamento de sessões

As sessões ficam em `~/.local/share/octomind/sessions/` (no Windows, `%LOCALAPPDATA%\octomind\sessions\`). Cada
sessão é um arquivo de log JSONL comprimido com zstd, somente de acréscimo, chamado `<session_name>.jsonl.zst`. Cada linha é um
frame zstd independente que registra mensagens da conversa, chamadas de ferramenta, snapshots de custo e tokens e marcadores de compressão — então o arquivo
cresce conforme a sessão continua, em vez de ser reescrito.

`OCTOMIND_DATA_DIR` muda o diretório de dados pai. Processos em execução, monitores e conexões MCP precisam ser
inicializados de novo ao reiniciar; salvar uma conversa não preserva processos em execução.

`octomind run` e `/new` geram nomes como `261226-project-1539-red-power` no formato
`YYMMDD-<basename>-HHMM-<word>-<word>`. `basename` é o nome do diretório de trabalho. Use `--name` para escolher o
nome. Scripts podem passar para `--resume` o `session_id` retornado. Os nomes antigos não mudam e continuam válidos.

Ao fazer backup ou mover sessões, inclua `sessions/handles/` (os contadores de alocação) e `sessions/archive/`
(as mensagens arquivadas, índices e mapas de nomes de bloco). Isso é estado persistente, não cache descartável.

Para inspecionar uma sessão salva, retome-a e abra o visualizador local:

```bash
octomind run --resume feature-auth
```

```text
/analyze
```

Se você tiver o `zstd` instalado, descomprima o log antes de passá-lo a ferramentas de texto (caminho padrão do Unix):

```bash
zstd -dc ~/.local/share/octomind/sessions/feature-auth.jsonl.zst
```

## Solução de problemas

**Por que a resposta parou?** Confira em `/info` o gasto registrado e em `/status` o trabalho ativo. Para cancelar uma operação
atual, aperte `Ctrl+C`; para sair da entrada interativa, use `/exit` ou `Ctrl+D`.

**Por que o `send` diz que não há sessão em execução?** Um arquivo de sessão salvo não basta. Inicie ou retome a sessão nomeada
antes, espere a inicialização e envie do mesmo ambiente de execução de máquina/usuário.

**Por que um anexo é rejeitado?** Confira o caminho, o tamanho e o suporte a imagem/vídeo do modelo ativo. Anexe primeiro e depois envie
seu texto; só anexar não pede resposta.

## Veja também

- [Papéis](06-roles.pt-br.md)
- [Referência de comandos de sessão](../reference/02-session-commands.pt-br.md)
- [Compressão](08-compression.pt-br.md)
- [Daemon e hooks](../integration/03-daemon-and-hooks.pt-br.md)
