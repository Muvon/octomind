# Referência de ferramentas MCP: adicione servidores MCP ao seu agente de CLI

Use esta referência para adicionar servidores MCP ao Octomind, um cliente MCP, e inspecionar as ferramentas da sessão
do seu agente de CLI. Ela cobre controles embutidos, capacidades de tap, servidores MCP externos e ferramentas locais
de projeto.

## Primeiros passos

Inicie uma sessão e inspecione o conjunto de ferramentas:

```bash
octomind run
```

```text
/mcp list
/mcp full
```

`/mcp full` mostra os schemas anunciados pelos servidores ativados. Os exemplos JSON abaixo são argumentos da ferramenta MCP
citada, não comandos com barra; quando aparecem vários objetos, faça uma chamada de ferramenta por objeto.

## Arquitetura

O Octomind traz três servidores MCP embutidos (`core`, `orchestration`, `runtime`), mais um servidor `local`
descoberto automaticamente para scripts de projeto:

| Servidor | Tipo | Descrição |
|--------|------|-------------|
| `core` | embutido | Recuperação da memória da sessão (`recall` quando a atenção ou a governança está ativada, `context` em agentes iniciados pelo `tap`) e `code` (scripts que chamam ferramentas externas; veja [abaixo](#chamar-ferramentas-externas-a-partir-de-scripts-ferramenta-code)) |
| `orchestration` | embutido | Delegação (`tap`), mensagens/chamadas de ferramenta agendadas (`schedule`) e streams de eventos (`monitor`) |
| `runtime` | embutido | Muda a sessão em execução: adiciona servidores MCP (`mcp`), carrega skills (`skill`), ativa capacidades (`capability`) |
| `local` | embutido | Ferramentas locais de projeto, scripts com shebang, descobertas automaticamente em `<workdir>/.agents/tools/`. Veja [Ferramentas locais](17-local-tools.pt-br.md). |

As ferramentas de filesystem vêm de servidores externos como o `octofs`; o Octomind não as implementa. Para ativá-las, use uma
capacidade instalada (um pacote nomeado de servidores MCP de um tap) ou configure o servidor você mesmo.

O planejamento é feito por um plugin (Besydr, quando instalado e ativado), não por uma ferramenta MCP. O Octomind guarda o estado do plano
que o plugin grava e o mostra com `/plan`. Veja [Plugin Besydr](14-supervisor.pt-br.md).

Servidores adicionais podem ser incluídos via configuração `[[mcp.servers]]` como tipos `http` ou `stdio`.

## Configurar servidores MCP externos

### Adicionar servidores HTTP

Troque o endpoint pela URL do seu servidor e defina `CUSTOM_API_TOKEN` com o token emitido antes de iniciar o Octomind. Adicione
`auto_bind` ou referencie o servidor no seu papel para que ele fique visível.

```toml
[[mcp.servers]]
name = "custom_api"
type = "http"
url = "https://api.example.com/mcp"
headers = { Authorization = "Bearer {{ENV:CUSTOM_API_TOKEN}}" }  # optional
timeout_seconds = 30
tools = []
```

`headers` é enviado em toda requisição. Os valores podem usar marcadores `{{ENV:KEY}}`; um servidor cujos marcadores referenciem
variáveis de ambiente sem definir ou vazias não consegue conectar e é registrado como erro de inicialização. Quando há um cabeçalho `Authorization` configurado, ele é usado como está
e a descoberta OAuth fica desativada para aquele servidor; sem ele, o Octomind roda a MCP Authorization Discovery (RFC 9728) e
tenta a autenticação OAuth quando o servidor exige.

Defina no ambiente o token emitido pelo seu servidor antes de iniciar:

```bash
export CUSTOM_API_TOKEN='token-issued-by-your-server'
octomind run
```

### Adicionar servidores Stdio

Este exemplo exige que seu módulo MCP Python `my_mcp_server` esteja instalado. `env` passa valores ao filho, e
`cwd` define o diretório de trabalho dele. Troque esses valores específicos da implantação pelas configurações do seu servidor.

```toml
[[mcp.servers]]
name = "custom_tools"
type = "stdio"
command = "python"
args = ["-m", "my_mcp_server"]
env = { API_TOKEN = "{{ENV:CUSTOM_API_TOKEN}}" }
cwd = "."
timeout_seconds = 30
tools = []
```

Em chamadas de ferramenta, `timeout_seconds` é um prazo de ociosidade, não um limite total de execução: cada notificação de progresso MCP
o renova. As chamadas ainda têm um teto absoluto de 20 vezes esse valor. Enquanto você responde a uma pergunta do servidor sobre
a chamada (veja [Perguntas do servidor](#perguntas-do-servidor-elicitation)), os dois prazos ficam suspensos: o de ociosidade recomeça quando
a pergunta se fecha e o teto absoluto se desloca pelo tempo em que ela ficou aberta. Depois de um timeout, a conclusão e os efeitos
colaterais podem ser desconhecidos, então inspecione o estado antes de tentar de novo; prefira uma operação mais estreita, um fluxo em segundo plano/monitor ou
uma task MCP para trabalho naturalmente longo.

### Perguntas do servidor (elicitation)

Um servidor MCP pode pedir uma entrada sua no meio de uma chamada de ferramenta: confirmar um reembolso, escolher um ambiente, preencher um
detalhe que falta ou abrir uma página de login. É a elicitation do MCP. O Octomind a responde onde há uma pessoa presente:

| Onde a sessão roda | Como você responde |
|---|---|
| CLI interativa (`octomind run`) | Um prompt no terminal: uma linha por campo, com verificação de tipos, depois `Send? [Y/n]`. Ctrl+C cancela. Perguntas com URL mostram a URL completa e o domínio e só a abrem depois que você confirma. |
| Cliente WebSocket (`octomind server`) | O cliente recebe um frame `elicitation` e responde, quando se vinculou com a capacidade `elicitation_v1` ([servidor WebSocket](../integration/01-websocket-server.pt-br.md)). |
| Cliente ACP (`octomind acp`) | Encaminhada como ACP `elicitation/create` quando o cliente anunciou `clientCapabilities.elicitation` ([protocolo ACP](../integration/02-acp-protocol.pt-br.md)). |

A pergunta é **recusada** sem perguntar a ninguém quando ninguém pode responder: execuções por pipe e com `--format`, subagentes e
tarefas em segundo plano, clientes que não optaram e chamadas que o Octomind não consegue atribuir a uma sessão (veja abaixo). Sua
resposta — aceitar com os valores, recusar ou cancelar — volta ao servidor sem alterações. Uma pergunta aberta termina como
`cancel` quando a chamada de ferramenta dela termina, quando a sessão fecha ou quando o cliente WebSocket que a responde desconecta sem
que outro assuma.

Servidores no MCP 2026-07-28 retornam a pergunta como parte do resultado da chamada de ferramenta, então ela sempre chega à sessão
certa. Servidores mais antigos a empurram enquanto a chamada roda: via HTTP ela traz a chamada a que pertence, mas via stdio não,
então, quando chamadas de mais de uma sessão esperam no mesmo servidor stdio (um daemon atendendo vários
clientes), a pergunta é recusada em vez de adivinhada. O Octomind oferece a servidores antigos o protocolo 2025-11-25, o primeiro com
perguntas por URL.

### Auto-bind a papéis

Use tags exatas de papel. Este exemplo ativa o servidor para qualquer um dos papéis listados:

```toml
[[mcp.servers]]
name = "my_server"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = []
auto_bind = ["developer", "assistant"]
```

### Filtro de ferramentas

Use nomes anunciados pelo seu servidor; `search` e `get_record` abaixo são nomes de exemplo específicos de um servidor.

```toml
# Only expose specific tools
[[mcp.servers]]
name = "local_api"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = ["search", "get_record"]

# Alternative wildcard filter: tools = ["get_*"]
```

### Arquivos de sobrescrita (mcp-*.toml)

Arquivos chamados `mcp-*.toml` têm um comportamento especial de ordem de carga — são carregados **depois** de todos os outros `*.toml`,
seja qual for a ordem alfabética. Assim eles sobrescrevem com segurança servidores de mesmo nome.

**Caso de uso: persistir servidores dinâmicos**

Quando você usa `mcp(action="persist", name="my_server")`, o Octomind grava:

- Arquivo: `<config_dir>/mcp-my_server.toml`
- Conteúdo: a configuração completa do servidor; servidores ativados recebem `auto_bind = ["<current_role>"]`, desativados a limpam

Na próxima inicialização, esse arquivo é carregado depois de todos os outros arquivos de configuração, então ele:

1. Sobrescreve qualquer servidor existente chamado `my_server` (a última entrada de mesmo nome tem precedência)
2. Liga automaticamente ao papel que o persistiu, se o servidor estava ativado na persistência

**Exemplo de arquivo de sobrescrita persistido:**

```toml
[[mcp.servers]]
name = "my_server"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Esse servidor ficará disponível automaticamente para o agente de tap `developer` na próxima inicialização.

## Ferramentas do servidor core

### Planejamento por um plugin

Não há ferramenta MCP `plan` que o modelo possa chamar. Tarefas focadas são executadas direto. O plano vem de um plugin como o
Besydr, que altera o plano que o octomind guarda para a sessão. Use este comando de sessão para inspecionar o checklist
atual:

```text
/plan
```

### `recall` — recuperar blocos de compressão arquivados

`recall` só é anunciada quando a atenção de compressão ou a camada de governança está ativada. Ela aceita `ids`, um array de
um ou dois handles de sessão como `block17` (ou os IDs legados `b:<hex>`) citados por unidades `<folded_state>` comprimidas,
procura-os no arquivo da sessão atual e retorna os rótulos de papel e o texto original (com espaços das bordas
removidos). IDs desconhecidos e
sessões sem histórico arquivado retornam erros; recalls maiores exigem outra chamada. Copie um ID do seu resumo para
este payload:

```json
{"ids": ["block17"]}
```

O ID mostrado ilustra o formato; troque-o por um ID de bloco citado na sua própria sessão.

## Ferramentas do servidor orchestration

### `context` — pesquisar a conversa por trás de uma delegação

Um agente iniciado por `tap run` no mesmo workspace pode pesquisar o que os agentes acima dele viram: suas decisões
anteriores, a discussão do assistente e evidências escolhidas. Passe `query` e, opcionalmente, `scope` (`ancestors`,
`parent` ou `root`) e `limit` (padrão 5, máximo 12). Os resultados incluem um rótulo de origem, a profundidade do
ancestral, uma referência e um trecho exato. Confira as flags de cobertura lexical e semântica antes de tratar um
resultado vazio como conclusivo.

A pesquisa vê a conversa de cada ancestral só até o momento em que ele despachou a execução. Retomar uma execução mantém
esse corte. Use `tap send` para enviar novas instruções a um agente em execução. Use `recall` com um ID de bloco de
compressão para recuperar o material arquivado exato da sessão atual.

Se o pai cancelar e remover um turno, a pesquisa de ancestrais o exclui, inclusive em concessões existentes.

### Ferramenta `tap`: rodar agentes de taps

Delegue trabalho a um agente instalado por um tap (por exemplo, `developer`). Cada agente traz o próprio prompt
de sistema, preferências de modelo e kit de ferramentas MCP. Use `tap` para repassar uma tarefa focada, acompanhar o que está rodando e parar uma
execução. O runtime associa o prompt a um agente. Quem chama também pode nomeá-lo com `role`.

Um agente que declara a capacidade `orchestration` também pode iniciar cópias de si mesmo: `role` com o próprio nome, ou sem `role` quando não alcança outro agente. Cada cópia é uma sessão nova do mesmo agente, sem memória da conversa de quem chamou. Várias cópias com escrita podem rodar ao mesmo tempo em partes independentes, cada uma nos próprios arquivos. Uma cópia não pode iniciar outras cópias; o `run` dela retorna um erro mandando fazer a parte dela sozinha.

**Parâmetros:**

| Parâmetro | Tipo / requisito | Significado |
|-----------|--------------------|---------|
| `action` | string, obrigatório | `run`, `create`, `persist`, `unpersist`, `list`, `stop`, `send`, `capability`, `workflow` |
| `prompt` | string | Tarefa do `run` (o runtime a associa a um agente), mensagem de usuário do `send` ou intenção de capacidade do `capability`. Obrigatório nessas ações. |
| `role` | string | Agente a iniciar num `run` novo sem associação: um nome de agente (`developer`), entre os que quem chama alcança. Opcional. Ignorado ao retomar com `session`. Em `persist` e `unpersist`: a tag que o `create` retornou. |
| `readonly` | booleano | Com `run`, `true` inicia o filho numa sessão somente leitura: só ferramentas cuja anotação MCP `readOnlyHint` é true são oferecidas e podem rodar, então o filho não tem shell e não pode delegar. Opcional, padrão `false`. Uma execução mantém o modo com que começou: `true` junto com `session` numa execução iniciada com escrita é um erro. |
| `session` | string | Id da execução (por exemplo, `tap-developer-red-door`). Obrigatório em `stop` e `send`. No `run`, informe para retomar uma execução existente em vez de iniciar uma nova. |
| `workdir` | string | Diretório de trabalho em que o papel atua. Opcional — o padrão é o cwd atual da sessão pai. |
| `name` | string | Slug em minúsculas que nomeia o papel no `create`; nome do workflow no `workflow`. |
| `description`, `system` | strings | Obrigatórios no `create`: uma descrição de uma linha e o prompt de sistema. |
| `model` | string | Opcional. No `create`, define o modelo padrão do papel; omita para herdar o configurado. No `run`, sobrescreve o modelo de uma sessão filha nova ou retomada sem mudar o papel. Omita na retomada para manter o modelo salvo da sessão. |
| `effort` | string | Opcional, só `run`: `none`, `low`, `medium`, `high`, `xhigh` ou `max`. Sobrescreve o esforço de raciocínio de uma sessão filha nova ou retomada. Omita para usar o nível configurado do papel; uma execução retomada mantém o nível com que começou. |
| `tools` | array de strings | Nomes de ferramentas opcionais do `create`. `tools` omitido significa nenhuma ferramenta. Cada nome precisa ser uma ferramenta que o criador pode chamar agora; ferramentas dos servidores orchestration, runtime e local, e `code`, `search_tools`, `context`, não podem ser concedidas. |
| `input` | string | Texto de entrada do `workflow` (obrigatório com `name`). |

| Ação | Descrição |
|--------|-------------|
| `create` | Define um especialista privado para a sessão atual e retorna a tag, `<namespace>:<name>`. Um papel base de tap cria no próprio namespace; um papel de configuração local cria no namespace `personal`. Variantes, cópias e execuções somente leitura não podem criar, salvar nem excluir papéis. Criar o mesmo nome de novo na sessão substitui a definição. |
| `persist` | Salva um papel criado nesta sessão no tap pessoal, sem pedir aprovação (igual a `mcp persist`). Passe a tag que o `create` retornou como `role`. Salvar de novo sobrescreve o anterior. Sessões posteriores encontram o papel salvo: o `run` pode associá-lo e o `role` pode nomeá-lo. É recusado quando outro tap fornece essa tag, quando a tag é um alias ou quando um arquivo que você colocou à mão no tap pessoal tem esse nome. |
| `unpersist` | Exclui do tap pessoal um papel salvo com `persist`. Passe a tag como `role`. Só papéis do namespace de quem chama podem ser excluídos; arquivos colocados ali à mão são deixados em paz. |
| `run` | Associa o `prompt` a um agente e o inicia em segundo plano (ou retoma uma execução por `session`, o que reaproveita o papel original sem associação). Com `role`, inicia esse agente sem associação. Retorna `{id, role, title, workdir, message}` na hora e injeta a resposta depois. Se nenhum agente combinar, não inicia nada e retorna um erro listando os mais próximos. Veja [Associação de agentes](#associação-de-agentes). Retomar uma execução que ainda está num turno anterior é rejeitado com erro de ocupado; use `send` para enfileirar um acompanhamento enquanto ela roda. |
| `send` | Enfileira um prompt de usuário para um agente em execução pertencente a esta sessão. Retorna na hora; o filho processa os prompts em ordem nos turnos seguintes, mantendo a conversa e o trabalho atual. Exige `session` e `prompt` não vazios. Execuções terminadas precisam ser retomadas com `run`; workflows não aceitam prompts. Uma fila cheia ou uma execução fechando a entrada retorna erro. |
| `list` | Mostra toda execução desta sessão: id, papel, workdir, status (`running` / `done` / `failed` / `cancelled`), horário de início. |
| `stop` | Cancela um papel em execução pelo id. A execução para no próximo ponto de verificação. |
| `capability` | Ativa as capacidades (pacotes de ferramentas) que combinam com o prompt, como acontece automaticamente com as suas mensagens. |
| `workflow` | Roda um workflow de tap instalado (`name` + `input`) como execução em segundo plano; a saída da última etapa é injetada depois. Sem `name`, lista os workflows instalados. `stop` com o id retornado o cancela. |

```jsonl
{"action": "run", "prompt": "Review src/main.rs and report concrete bugs."}
{"action": "run", "prompt": "Audit this auth module", "role": "developer"}
{"action": "list"}
{"action": "send", "session": "tap-developer-red-door", "prompt": "Also check cancellation before you finish."}
{"action": "stop", "session": "tap-developer-red-door"}
{"action": "run", "session": "tap-developer-red-door", "prompt": "Check the error handling too."}
```

Troque os IDs de sessão de amostra por IDs retornados por `run` ou `list`.

#### Associação de agentes

Os candidatos são os agentes que quem chama alcança. Um agente base com a capacidade `orchestration` alcança as variantes do próprio namespace. O cabeçalho `# Uses:` dele acrescenta agentes: uma lista separada por vírgulas de `<namespace>`, `<namespace>:<variant>` ou `*` para todos os outros
agentes, variantes incluídas. O cabeçalho só é lido num agente base; uma variante alcança só cópias de si mesma. Um agente com o cabeçalho declara a capacidade `orchestration`; no tap da comunidade, `assistant` tem `# Uses: *` e os outros agentes listam os que assumem parte do trabalho deles. Leia o cabeçalho `# Uses:` de quem chama para ver os handoffs atuais. Um agente com o cabeçalho só inicia uma cópia de si mesmo com `role` igual ao próprio nome; um run sem `role` nunca escolhe quem chama. Quem chama e não é um agente de tap, como um papel da sua configuração local, alcança todo agente instalado.
A associação automática usa similaridades de cosseno do modelo de embedding local:

1. Pontua o título e a descrição de cada agente alcançável. O vencedor precisa de pontuação de pelo menos 0.70 e vantagem de pelo menos 0.08 sobre o segundo alcançável.
2. Se nenhum cabeçalho vencer, pontua de novo todo agente do catálogo: 30% da pontuação do cabeçalho mais 70% da melhor correspondência com o título e a descrição de uma skill própria. Um agente sem skills próprias mantém a pontuação do cabeçalho. Só inicia um agente se ele for alcançável, pontuar ao menos 0.62 e superar todo outro agente do catálogo, inclusive os inalcançáveis, por pelo menos 0.06. Um plugin não pode substituir o resultado nem anular uma abstenção.

O roteamento compara só metadados; não carrega skill. Se nada combinar, o `run` não inicia nada e lista até cinco cabeçalhos alcançáveis mais próximos para diagnóstico. Quando o usuário ou as instruções de quem chama especificam um papel exato, passe-o direto, mesmo depois de nenhuma correspondência. O nome não precisa aparecer nas sugestões; o Tap verifica o alcance. Não adivinhe um papel para forçar um handoff. Um `role` fora do alcance de quem chama é recusado com um erro que lista os nomes que se pode passar. Quem
chama e não alcança agente algum recebe `No agent matches this task. Do it with the tools you have, or report that it is
outside what you can do.`

**Ciclo de vida.** As execuções de tap duram enquanto a sessão pai durar. Quando a sessão pai termina, todas as execuções em andamento
são canceladas. O manifesto do papel em disco não é afetado.

**Não interativo.** As execuções de tap rodam em modo não interativo, então marcadores `{{INPUT:KEY}}` / `{{ENV:KEY}}` que
normalmente perguntariam no stdin retornam um erro estruturado. Resolva os marcadores interativos e forneça as variáveis
de ambiente obrigatórias antes de delegar:

```bash
octomind run developer
```

As outras ferramentas de orquestração são [`schedule`](#ferramenta-schedule-mensagens-e-chamadas-de-ferramenta-agendadas) e `monitor`. `monitor` roda um
comando de stream de eventos, limita e agrupa as injeções de saída e é inspecionado por `/status monitors`.

Agendamentos (`schedule1-2`), monitores (`monitor2`) e manifestos de skill aprovados (`manifest3`) recebem nomes dentro da
sessão. Uma sessão salva reserva um namespace de agendamento quando aberta: o segundo agendamento dela pode ser `schedule1-2`.
A retomada mantém os IDs de agendamento existentes e começa um namespace novo para entradas novas. Uma task nativa MCP em segundo plano como
`job1-2` usa um número de processo e um número de task; pare-a na sessão que a iniciou. Links de recursos fornecidos por servidores
mantêm as URIs originais.

### Ferramenta `schedule`: mensagens e chamadas de ferramenta agendadas

A ferramenta MCP `schedule` do agente agenda uma mensagem para injeção futura ou uma chamada direta de ferramenta MCP na sessão
atual — num horário específico ou na próxima ociosidade. O comando com barra
[`/schedule`](../reference/02-session-commands.pt-br.md#schedule-subcommand-args) voltado ao usuário continua só com mensagens.

**Parâmetros:**

| Parâmetro | Tipo / requisito | Significado |
|-----------|--------------------|---------|
| `command` | string, obrigatório | `"add"`, `"list"`, `"remove"`, `"edit"` |
| `message` | string, exatamente um payload no `add` | texto exato injetado como mensagem de usuário quando a entrada dispara; exclui `tool_call` |
| `tool_call` | objeto, exatamente um payload no `add` | `{"name":"tool_name","arguments":{...}}`; roda direto uma ferramenta MCP ativada, sem um turno do modelo pai |
| `when` | string, opcional no `add` | quando disparar. O padrão é `"idle"` quando `when` e `every` são omitidos. |
| `every` | string, opcional | intervalo de repetição — a entrada se reagenda depois de cada disparo até ser removida |

**Formatos de `when`** (fuso local):

- `"idle"` — dispara na próxima vez que a sessão ficar ociosa (sem taps nem jobs em segundo plano rodando)
- `"now"` (dispara na hora, no próximo tick do agendador)
- Relativo: `"in 5m"`, `"in 2h"`, `"in 1h30m"`, `"in 90s"`
- Hora de hoje: `"15:30"`, `"3:30pm"`, `"9am"` (horários passados disparam amanhã)
- Exato: `"2030-03-22 15:30"`

**Formato de `every`** (omita para disparo único):

- `"idle"` — dispara em toda transição para ociosidade (combina com `when="idle"` ou omitido)
- Mesma sintaxe do `when` relativo sem o prefixo `in` — `"10m"`, `"1h"`, `"1h30m"`
- Passe `"none"` (ou `"off"`) em `edit` para limpar um intervalo existente

| Comando | Parâmetros obrigatórios | Descrição |
|---------|----------------|-------------|
| `add` | exatamente um de `message` ou `tool_call` | Agenda uma mensagem ou chamada de ferramenta. `when` é `"idle"` por padrão. `description` e `every` são opcionais. |
| `list` | -- | Mostra as entradas pendentes com payloads e contagem regressiva |
| `remove` | `id` | Cancela disparos futuros por ID, não o trabalho já iniciado |
| `edit` | `id` | Atualiza `when`, `description` ou `every`; informar `message` ou `tool_call` substitui o payload inteiro (nunca mescla argumentos). Informe no máximo um payload. Altere `when` para alternar entre disparos por tempo e por inatividade sem mudar o ID. |

- De um temporizador de disparo único para a próxima entrada em inatividade — `/schedule edit <id> when="idle"`
- De um temporizador periódico para cada entrada em inatividade — `/schedule edit <id> when="idle" every="idle"`
- De cada entrada em inatividade para um lembrete a cada 10 minutos — `/schedule edit <id> when="in 10m" every="10m"`

Ao mudar o modo de uma entrada recorrente, ajuste `every` ao novo modo ou use `every="none"` para cancelar a repetição. Se o intervalo for incompatível, a entrada permanecerá inalterada.

Entradas de disparo único disparam uma vez e são removidas; entradas repetidas (`every` definido) se reagendam automaticamente depois de cada disparo.
Entradas idle só disparam quando o loop de resposta está ocioso E nenhum tap-run nem job de shell destacado está
rodando, para que mensagens não interrompam trabalho em andamento. Os agendamentos são salvos no log da sessão e restaurados quando ela é
retomada; não disparam com o processo parado.

Chamadas diretas de ferramenta precisam estar disponíveis na sessão tanto ao agendar quanto ao disparar. Agendar não contorna as permissões nem os guardrails normais: eles valem no momento do disparo. As chamadas usam o diretório de trabalho capturado no agendamento, e
resultados e erros chegam ao inbox da sessão. Os agendamentos são presos à sessão, não ao cron do sistema. Chamadas de ferramenta repetidas pulam
ticks enquanto o mesmo agendamento está ocupado, em vez de sobrepor ou enfileirar execuções; um `tap` `run` iniciado conta
como ocupado até terminar. Remover um agendamento só para os disparos futuros; use `tap(action="stop", session="<run-id>")`
para cancelar uma execução já iniciada.

Num timer repetido, informe `when` e `every`; só o intervalo de tempo é rejeitado. Dê às mensagens repetidas uma condição
de parada. Chame `schedule`:

```jsonl
{"command": "add", "when": "in 10m", "every": "10m", "message": "Check the deployment status. If complete, remove this schedule using its ID from schedule list."}
{"command": "list"}
```

Quando `tap` está ativado, agende uma execução de agente direto com os argumentos comuns de `tap` aninhados em
`tool_call.arguments` — não há campos de agendamento específicos de tap:

```json
{"command":"add","when":"in 5m","tool_call":{"name":"tap","arguments":{"action":"run","prompt":"Review auth"}}}
```

Use `message` quando o agente pai precisar interpretar a tarefa com o contexto da conversa antes de escolher ferramentas.

### `monitor` — streams de eventos duradouros

A ferramenta `monitor` de orquestração tem as ações `start`, `list` e `stop`. `start` exige um `command` inline e
aceita opcionalmente `description`, `working_directory`, `flush_interval_seconds`, `max_batch_bytes`, `timeout_ms` e
`persistent`. O comando roda uma vez via `sh -c`; o stdout é entregue ao inbox da sessão em lotes limitados e agrupados,
o stderr é diagnóstico, e uma saída inesperada é injetada uma vez. Os monitores pertencem à sessão, nunca são
reiniciados automaticamente e param com `stop` explícito ou na limpeza da sessão.

| Opção do monitor | Padrão | Intervalo aceito / significado |
|----------------|---------|--------------------------|
| `flush_interval_seconds` | `30` | `5`–`3600` segundos entre entregas |
| `max_batch_bytes` | `65536` | `1024`–`1048576` bytes retidos por lote |
| `timeout_ms` | `600000` | `1000`–`86400000` ms de vida |
| `persistent` | `false` | Ignora o prazo até `stop` ou a limpeza da sessão |

Um monitor tem por padrão 600000 ms de vida. `persistent = true` remove esse prazo, mas a limpeza da sessão ainda o
para. Num arquivo de log existente, chame `monitor` (exige `sh` e `tail`):

```jsonl
{"action": "start", "command": "tail -n 0 -f /tmp/service.log", "flush_interval_seconds": 30, "persistent": true}
{"action": "list"}
```

Use o ID retornado para pará-lo:

```json
{"action": "stop", "id": "monitor-id-from-list"}
```

```text
/status monitors
```

## Ferramentas do servidor runtime

Use estas ferramentas para adicionar servidores ou ativar skills e capacidades durante uma sessão.

### `mcp` — gerenciamento dinâmico de servidores MCP

Gerencie servidores MCP em execução sem editar a configuração.

**Parâmetros:**

| Parâmetro | Tipo / requisito | Significado |
|-----------|--------------------|---------|
| `action` | string, obrigatório | `"list"`, `"add"`, `"enable"`, `"disable"`, `"remove"`, `"persist"`, `"unpersist"` |

| Ação | Descrição |
|--------|-------------|
| `list` | Mostra todos os servidores com status e informação de persistência |
| `add` | Registra um servidor novo (ainda não conecta) |
| `enable` | Conecta e ativa as ferramentas de um servidor registrado. Aceita um array `tools` opcional para aplicar um filtro por ativação (sobrescreve o filtro registrado; vazio/omitido = todas as ferramentas anunciadas pelo servidor). Em um servidor já ativado, as ferramentas recém-correspondidas são somadas às que ele já expõe. |
| `disable` | Desativa as ferramentas do servidor (a configuração fica) |
| `remove` | Remove o registro por completo |
| `persist` | Salva a configuração do servidor no diretório de configuração. Se o servidor está ativado, o liga automaticamente ao papel atual; se desativado, limpa `auto_bind` (o arquivo persiste, mas não carrega sozinho). |
| `unpersist` | Remove o arquivo de configuração persistido |

**Parâmetros do add:**

| Parâmetro | Tipo / requisito | Significado |
|-----------|--------------------|---------|
| `name` | string | Nome único do servidor |
| `server_type` | string | `"stdio"` ou `"http"` |
| `command` | string | Executável (em stdio) |
| `args` | array | Argumentos (em stdio) |
| `url` | string | Endpoint (em http) |
| `timeout_seconds` | número | Timeout por operação; o progresso de uma chamada renova este prazo de ociosidade, e ele fica suspenso enquanto você responde a uma pergunta do servidor (padrão: 30) |
| `tools` | array | Filtro de ferramentas (vazio = todas, aceita curingas como `"github_*"`). Também aceito pelo `enable` como filtro por ativação. |

Num servidor MCP HTTP local que já escuta neste endpoint, chame `mcp` em sequência:

```jsonl
{"action": "add", "name": "local_api", "server_type": "http", "url": "http://localhost:3000/mcp"}
{"action": "enable", "name": "local_api"}
{"action": "persist", "name": "local_api"}
{"action": "disable", "name": "local_api"}
{"action": "unpersist", "name": "local_api"}
{"action": "remove", "name": "local_api"}
```

### `skill` — gerenciamento de skills de taps

Gerencie skills locais, de tap, de Agent Plugin e de MCP. O catálogo manual inclui skills de tap de todos os namespaces de agentes instalados. Use o `namespace/name` listado numa skill de outro namespace. Isso carrega só as instruções: sem capacidades, recursos empacotados nem validadores. A ativação automática e os pré-carregamentos na inicialização continuam restritos ao dono.

**Parâmetros:**

| Parâmetro | Tipo / requisito | Significado |
|-----------|--------------------|---------|
| `action` | string, obrigatório | `"list"`, `"use"`, `"forget"` |
| `name` | string | Nome simples de skill, referência de tap entre namespaces (`namespace/name`) ou referência de skill MCP qualificada por servidor (obrigatório no `use` e ao esquecer uma skill local ou de tap) |
| `resource` | string | URI de arquivo de apoio no `use` de skill MCP |
| `manifest` | string | Identificador de manifesto do `use` de skill MCP, obrigatório para arquivos de apoio |
| `pattern` | string | Filtro por substring (no `list`) |
| `offset` | inteiro | Deslocamento de paginação (padrão: 0) |
| `limit` | inteiro | Máximo de resultados (padrão: 20) |

Chame `skill` para listar, ativar e depois esquecer uma skill instalada. De fora de `developer`, por exemplo:

```jsonl
{"action": "list", "pattern": "spec-authoring"}
{"action": "use", "name": "developer/spec-authoring"}
{"action": "forget", "name": "developer/spec-authoring"}
```

A ativação injeta instruções; esquecer remove a entrada ativa e deixa a próxima compressão automática limpar
o conteúdo antigo.

Em Skills over MCP (SEP-2640), o `list` inclui skills dos servidores conectados ativados na sessão. Passe a
referência qualificada por servidor, por exemplo `docs:skill://release/SKILL.md`, ao `use`. O Octomind pede ao usuário para aprovar
a skill e retorna as instruções verificadas como saída de ferramenta. Para ler um arquivo de apoio, chame `use` com o mesmo
`name`, a URI do arquivo como `resource` e o identificador `manifest` retornado. Skills MCP exigem um manifesto estático e
uma sessão que possa responder a elicitation. Valem as permissões de ferramentas da sessão.

**Recursos de skills:** skills podem incluir os subdiretórios `scripts/`, `references/` e `assets/`. Quando ativadas, um
catálogo de recursos com caminhos absolutos é fornecido na ativação local e no namespace do dono.

> **Nota:** o comando `/skill` e os pré-carregamentos na inicialização carregam skills sem uma chamada de ferramenta do modelo.

Para forçar o carregamento de uma skill instalada na inicialização da sessão, use o nome exato:

```bash
OCTOMIND_SKILLS=code-review octomind run
```

Troque `code-review` por um nome instalado; vários nomes são separados por vírgula.

### `capability` — descobrir e ativar pacotes de domínio

Ative pacotes de servidores MCP ("capacidades") sob demanda. Capacidades são grupos de servidores MCP e filtros
de ferramentas definidos em TOML e distribuídos por taps (`<tap>/capabilities/<name>/<provider>.toml`).

**Parâmetros:**

| Parâmetro | Tipo / requisito | Significado |
|-----------|--------------------|---------|
| `action` | string, obrigatório | `"list"`, `"discover"`, `"enable"`, `"disable"` |
| `name` | string | Nome da capacidade (obrigatório em `enable` e `disable`) |
| `intent` | string | Intenção em texto livre do `discover` (por exemplo, `"I need to query a database"`) |

| Ação | Descrição |
|--------|-------------|
| `list` | Mostra toda capacidade instalada com marcador de ativa |
| `discover` | Busca semântica por intenção — capacidades com cosseno acima de 0.2, as 5 melhores retornadas |
| `enable` | Registra e conecta os servidores MCP de uma capacidade (filtrado por domínio — veja abaixo) |
| `disable` | Desconecta as ferramentas de uma capacidade (considera contagem de referências — veja abaixo) |

Use um nome instalado retornado por `list` no lugar de `database-postgres`:

```jsonl
{"action": "list"}
{"action": "discover", "intent": "I need to query a Postgres database"}
{"action": "enable", "name": "database-postgres"}
{"action": "disable", "name": "database-postgres"}
```

**`discover` exige o modelo de embedding.** A descoberta semântica gera o embedding da sua intenção com o modelo local
(muvon/octomind-embed). Se esse modelo ainda não foi inicializado, o `discover` retorna um erro em vez de degradar — espere um
momento depois da inicialização e tente de novo. Os resultados são filtrados por cosseno > 0.2 e limitados aos 5 primeiros.

**`enable` é filtrado por domínio.** Uma capacidade cujo manifesto a prende a domínios específicos só pode ser ativada quando o
domínio atual da sessão corresponde; ativar uma presa a outros domínios é recusado com erro. Capacidades sem
lista `domains` são universais e ativam em qualquer lugar.

**`disable` considera referências.** Quando várias capacidades ativas (ou a configuração estática de um papel) referenciam o mesmo
servidor MCP, desativar uma capacidade só retira as ferramentas *daquela* capacidade — o servidor continua rodando para os
outros consumidores. O processo do servidor só é totalmente desligado quando essa era a última referência e nenhuma configuração estática de papel
o possui.

**Ativação automática.** Capacidades também se ativam antes de cada chamada de API quando a mensagem do usuário corresponde fortemente aos
gatilhos escritos à mão de uma capacidade (correspondência semântica via embedding local, sem LLM no meio). A ativação usa um
limite de similaridade de 0.68 com margem de abstenção em empate de 0.05 e considera as 3 maiores pontuações de gatilho; o conjunto ativo é
limitado por uma política de descarte LRU (teto flexível de 4) só quando `mcp.code_mode = false`. Veja [Eficiência de
tokens](16-token-efficiency.pt-br.md#ativação-automática-determinística) para o algoritmo completo. Em code mode, quando as ferramentas da capacidade
correspondente já podem ser chamadas nos servidores externos configurados do papel, o runtime pula a ativação.
Chame essas ferramentas num script; um marcador de capacidade inativa não significa que as ferramentas estão indisponíveis.

**Forçar na inicialização.** Use `OCTOMIND_CAPABILITIES` para forçar a ativação de uma lista de capacidades separadas por vírgula ao iniciar.
Cada valor precisa ser o diretório/nome exato da capacidade instalada; esse caminho não faz descoberta
semântica, expansão de alias nem correspondência aproximada. Capacidades forçadas continuam filtradas por domínio e ambiente. Numa
capacidade instalada chamada `database-postgres`:

```bash
OCTOMIND_CAPABILITIES=database-postgres octomind run
```

## Chamar ferramentas externas a partir de scripts (ferramenta `code`)

Em vez de uma chamada de ferramenta JSON por etapa, o modelo pode escrever um script curto que chama as ferramentas dos seus servidores
MCP externos (`stdio` ou `http`), inclusive servidores adicionados em execução com a ferramenta `mcp` ou uma capacidade. A ferramenta `code`
roda o script e retorna só o que ele imprime ou retorna. A ferramenta `code` faz parte do servidor embutido
`core`.

**O que é enviado ao modelo.** Ferramentas embutidas (`recall`, `tap`, `mcp`, ...) são enviadas como sempre, mais `code`. Ferramentas externas
não são enviadas como definições de ferramenta. A descrição de `code` lista cada uma numa linha: como chamá-la,
`server.tool({arg: type, ...})` com os campos de objetos aninhados e itens de lista por extenso, depois as primeiras frases
da descrição. O texto também diz por que um script deve conter várias chamadas: cada chamada `code` envia a
conversa de novo. Dentro de um script, `help("server")` e
`help("server.tool")` imprimem as descrições completas sob demanda. Se nenhuma ferramenta externa está listada (nenhuma conectada, ou todas mantidas
como definições), `code` não é enviada.

Quando a lista seria maior que um resultado de ferramenta pode ser (`mcp_response_tokens_threshold`, 20.000 tokens por padrão),
ela não é enviada em toda requisição. A descrição de `code` então cita cada servidor com o número de ferramentas, e uma
segunda ferramenta embutida, `search_tools`, é enviada junto. Dado o que uma ferramenta deve fazer, nas palavras do próprio modelo ou pelo nome,
ela imprime as cinco ferramentas que melhor correspondem, prontas para chamar no próximo script; `help("server")` dentro de um script lista as
ferramentas de um servidor também. A correspondência funde dois rankings com reciprocal rank fusion: BM25 sobre o servidor, o nome,
a descrição e os nomes de argumentos de cada ferramenta, que acha as palavras exatas que o modelo digita, e a similaridade de cosseno de embeddings do
modelo de embedding local do octomind, que acha uma ferramenta descrita com outras palavras ("remove a file" para `delete_path`).
Só as ferramentas do próprio papel são listadas e pesquisadas. Como `code`, `search_tools` vem com o code mode seja o que o papel
conceder, e não é enviada enquanto a lista inteira couber.

Toda chamada de uma ferramenta listada passa por um script. Um modelo ainda pode escrever essa chamada como uma ferramenta própria, pelo
nome listado (`server.tool`) ou pelo nome da própria ferramenta; o octomind a transforma na chamada `code` que ela significa,
`return await server.tool({...})`, antes de mostrá-la ou executá-la. Um texto que escreve um número, booleano, null, lista ou objeto
é primeiro lido como o schema da ferramenta o tipa, porque o modelo escreveu a chamada sem o schema; a verificação de tipos
responde ao que ainda não couber. Uma chamada que cita um servidor em vez de uma ferramenta vira `help("server")`, que lista as
ferramentas do servidor. Na primeira vez que uma ferramenta é chamada assim, o modelo também recebe a descrição completa dela, e
de novo depois que uma compactação a removeu.

**Exemplo.** Ler dois arquivos em paralelo e depois substituir um arquivo de configuração por texto de várias linhas escrito no script:

```ts
const [a, b] = await Promise.all([
  files.read({ path: "src/a.rs" }),
  files.read({ path: "src/b.rs" }),
]);
print(`a: ${a.split("\n").length} lines, b: ${b.split("\n").length} lines`);
await files.write({ path: "notes.txt", content: `first line
second line` });
```

O servidor `files` e suas ferramentas representam o que quer que seus servidores exponham. A chamada `code` recebe um parâmetro, `script`;
não há segundo parâmetro para texto.

**Regras do script.**
- TypeScript; JavaScript puro é válido. `await` e `return` no nível superior funcionam.
- Tudo que o script precisa é escrito nele. Texto longo ou de várias linhas (conteúdo de arquivo, patches) é um template literal,
  `` `...` ``, com crase e `${` escapados dentro, como em qualquer literal TypeScript.
- `await server.tool({...})` resolve para a saída em texto da ferramenta. Uma ferramenta que declara um `outputSchema` MCP resolve para
  o resultado estruturado, tipado a partir desse schema; a lista mostra o tipo depois de `->`. Uma ferramenta que falha lança um
  `Error`, assim como uma que declara um schema de saída mas não retorna resultado estruturado. Uma chamada de uma ferramenta assim
  que o servidor ainda roda em segundo plano lança um erro citando o job, já que ainda não há valor (veja
  [Chamadas de ferramenta demoradas](#chamadas-de-ferramenta-demoradas)). `help` lista os campos de um resultado cujo schema os descreve.
- O valor da última expressão, ou do `return`, é o resultado. `print(...)` acrescenta linhas a ele. Texto é mostrado como
  está, e qualquer outro valor como JSON, com uma exceção: uma lista de textos em que ao menos um ocupa várias linhas (os arquivos que um
  `Promise.all` leu) é mostrada texto a texto, cada um sob uma linha que indica sua posição, como `── 2 of 5 ──`.
- `Promise.all` roda chamadas ao mesmo tempo. `sleep(ms)` espera.
- Sem imports, arquivos, rede nem acesso a processos. Ferramentas são a única saída.
- Limites: 256 MB de memória de script, 1 MB de texto impresso e retornado, uma hora no total. Um script que computa por
  10 segundos sem chamar uma ferramenta, dormir ou terminar é parado.

**Verificações antes de o script rodar.** O script passa por verificação de tipos em modo estrito pelo compilador TypeScript (versão 6.0.3). O
compilador está embutido no binário do Octomind e roda num motor QuickJS embutido, então o Node.js não é necessário. Uma ferramenta
desconhecida, um argumento errado ou ausente, um `await` faltando ou um resultado em texto usado como lista rejeita o script inteiro, e
nenhuma ferramenta é chamada. Logo antes de cada chamada, os argumentos são comparados de novo com o JSON schema da ferramenta. Isso pega
valores tipados como `any` e inteiro versus número.

Cada chamada que um script faz passa pelos mesmos guardrails e pela mesma verificação de plugin `tool.before` de uma chamada direta; scripts só rodam
dentro de uma sessão, onde essas verificações existem. Se um script falha no meio, o erro diz quais chamadas de ferramenta rodaram. O plugin
recebe a conversa como estava quando a rodada começou e marca essa chamada com `script_call_id`, o id da
chamada `code`. Notas ou uma mudança de plano que ele retorne para essa chamada são aplicadas quando a rodada termina.

**O que o resto da sessão vê de um script.** O resultado `code` guarda um registro de toda chamada que o script fez: a
ferramenta, os argumentos, se falhou ou foi negada e a saída. A saída de uma leitura só é mantida quando o script
a imprimiu, porque o modelo nunca viu o resto. Com isso:
- o terminal mostra uma linha por chamada sob a chamada `code` (`▸ server.tool(arguments) ✓`);
- a compactação trata um arquivo que um script leu e imprimiu, ou editou, como um que o modelo leu ou editou direto;
- o evento de plugin `tool.after` lista cada chamada sob a chamada `code` em `script_calls`. Um plugin só pode substituir a saída da
  chamada `code`: o script, não o modelo, leu o resultado de cada chamada.

Clientes WebSocket, JSONL e ACP recebem cada chamada conforme acontece: um frame `tool_use` quando o script a inicia e um
frame `tool_result` com a saída completa quando termina, como numa chamada direta. O `tool_id` dela é `<code call id>:<n>`, com `n`
contando as chamadas na ordem em que o script as iniciou, para o cliente poder mostrá-la sob a chamada `code`.

Um servidor é informado de quais chamadas um script faz: o octomind envia `script: true` no contexto de sessão dessa chamada
(`experimental.session` nas capacidades do cliente). O resultado dela vai para o script, e o modelo só vê
o que o script imprime. O `octofs` usa isso: um arquivo que um script visualiza não conta como visto pelo modelo, então a
visualização posterior do próprio modelo vem completa. Todo o resto é igual para um script, inclusive os ids de linha que o `octofs` põe em
linhas de arquivo numeradas na saída de shell (`grep -n`, `nl -ba`): um script que imprime essas linhas entrega ao modelo ids pelos quais
ele pode editar.

**Desligar o code mode (`code_mode`).** `[mcp] code_mode` (padrão `true`) vale para toda sessão: a principal,
agentes, camadas e workflows. Ligado, toda ferramenta externa é alcançada por scripts, e `code` está presente sempre que a
sessão tem uma ferramenta externa, digam o que disserem os servidores e `allowed_tools` do papel; `allowed_tools` ainda decide quais
ferramentas externas a lista mostra. Duas ferramentas de um servidor cujos nomes de script colidem: a segunda é numerada
(`get_item_2`). Desligado, toda ferramenta é enviada ao modelo como definição simples e não há ferramenta `code`.

```toml
[mcp]
code_mode = false
```

**Limitações conhecidas.**
- O primeiro script de um processo espera cerca de um segundo enquanto o compilador carrega. O carregamento começa em segundo plano assim
  que uma requisição oferece a ferramenta `code`.

O compilador embutido é reconstruído com `assets/typescript/vendor.sh` (versão fixa, checksum verificado), que grava
os arquivos ao lado dele.

## Chamadas de ferramenta demoradas

Uma chamada a um servidor MCP, uma ferramenta de projeto ou `code` pode rodar mais do que a rodada deveria esperar. `[mcp]`
`async_yield_seconds` (padrão `0`, desligado) é quanto uma chamada pode rodar antes de a rodada ser respondida sem ela. A
chamada não é reiniciada nem cortada: segue de onde estava, como um job da sessão — listado em `/status`,
parado por `monitor` como qualquer job — e o resultado chega ao modelo quando termina.

Jobs não têm limite de tempo. Enquanto um roda, o modelo recebe uma verificação curta de status com a saída mais recente após cerca de 3, 9, 21
e 45 minutos, cada pausa o dobro da anterior, e decide se o job ainda faz sentido. Jobs que vencem perto uns dos outros
compartilham uma verificação.

A chamada mantém seu lugar na ordem do turno através desse handoff: uma escrita posterior espera uma escrita repassada, e uma
leitura não observa nenhuma.

O handoff em si é igual em todo provedor: só muda o que o modelo ouve sobre a chamada em execução. A
opção é desligada por padrão; para ativar:

```toml
[mcp]
# Hand a call off after 10 s (the shipped default is 0: off)
async_yield_seconds = 10
```

Um servidor também pode responder a uma chamada com uma task — trabalho que ele mesmo continua rodando — em vez de um resultado pronto. Essa
task roda como job da sessão do mesmo jeito, mesmo com `async_yield_seconds` em `0`: o resultado da chamada cita o
job, e o desfecho da task chega ao modelo quando termina.

O que o modelo ouve depende do provedor dele.

**Um modelo que aceita resultados assíncronos nativamente.** Só um provedor que informe o modelo capaz disso naquele
endpoint — a própria API da Anthropic informa, pela Models API — é respondido como o
[Make tool calls async](https://platform.claude.com/docs/en/agents-and-tools/tool-use/make-tool-calls-async) da Anthropic
define:

- O primeiro resultado da chamada é curto e diz que ela ainda está rodando; é enviado com `tool_result_status: "running"`.
  Uma requisição só oferece a ferramenta `wait` se também oferece ferramentas e nenhuma delas já se chama `wait` — a
  API recusa as duas juntas, então a ferramenta `wait` própria de um servidor mantém o nome.
- `wait` fica retida enquanto uma chamada roda, até chegar um resultado, o usuário enviar uma mensagem, o turno ser cancelado ou
  passar `timeout_seconds`, o que vier primeiro. A retenção nunca passa de `[mcp] async_max_wait_seconds` (padrão
  `600`). Uma chamada `wait` que não está sozinha na resposta, ou que não encontra nada rodando, é respondida na hora.
- Quando a chamada termina, o desfecho é enviado como um segundo resultado da mesma chamada, com `completed` ou `failed`. O
  conteúdo é o que a ferramenta retornou, limitado como qualquer resultado de ferramenta.

**Qualquer outro modelo** recebe um resultado comum que cita o job e diz que a saída chegará como a próxima mensagem.
E chega, como a entrega do job: uma vez, em texto.

O handoff cobre uma chamada `code` como uma unidade; o octomind nunca repassa as chamadas que o script faz dentro. Uma task de servidor
retornada a essa chamada roda como job da sessão, como numa chamada direta: a chamada resolve para o texto que cita
o job, o script continua, e o desfecho da task chega ao modelo quando termina. O resultado de `code` cita cada job
que as chamadas deixaram rodando, tenha o script impresso ou não o aviso. Uma ferramenta que declara um schema de saída
não tem resultado estruturado nesse caso, então a chamada lança erro.

## Ferramentas externas de filesystem

O Octomind carrega os schemas das ferramentas externas na conexão. Este repositório não define os contratos de parâmetros do
`octofs` nem de outros servidores companheiros; inspecione o servidor instalado antes de chamar as ferramentas dele:

```text
/mcp full
/status jobs
```

`/status jobs` também mostra jobs de shell destacados descobertos por links de recursos MCP. Veja [Ferramentas
locais](17-local-tools.pt-br.md) se quiser expor seus próprios scripts de projeto.

## Monitoramento de saúde

Servidores MCP são monitorados automaticamente:

- Verificações de saúde a cada 120 segundos em servidores externos (HTTP + stdio)
- Servidores embutidos são sempre considerados saudáveis
- Só processos locais reiniciáveis reiniciam sozinhos: servidores stdio. Endpoints HTTP são verificados, mas não podem ser reiniciados pelo
  Octomind (a configuração HTTP não tem comando de inicialização).
- Três falhas consecutivas de reinício marcam um servidor como falho; as tentativas são separadas por um cooldown de 30 segundos
- Um estado terminal `Failed` é deixado em paz pelo monitor; ele não é sondado nem reiniciado automaticamente de novo
- Use `/mcp health` para rodar uma verificação imediata nos servidores externos do papel ativo. Não é somente leitura:
  aplica as mesmas regras do monitor em segundo plano, então um servidor stdio morto é reiniciado (sujeito ao cooldown e ao
  limite de falhas acima), um servidor HTTP sem conexão ativa é reconectado e servidores `Failed` são pulados

## Perguntas comuns

**Por que falta uma ferramenta configurada?** Confira o papel ativo, a tag exata de `auto_bind`, o `server_refs` e os filtros de ferramentas. Um
servidor instalado não está necessariamente ativado. Rode:

```text
/role
/mcp list
/mcp full
/mcp health
```

**Por que a descoberta falhou?** Espere o modelo de embedding local inicializar e tente `discover` de novo; o `list` não
precisa de correspondência semântica. Verifique variáveis de ambiente ausentes se a ativação de capacidade for recusada.

**Onde ficam os servidores persistidos?** No subdiretório `config/` do diretório de dados. No macOS/Linux o padrão é
`~/.local/share/octomind/config/`; no Windows, `%LOCALAPPDATA%/octomind/config/`. `OCTOMIND_DATA_DIR` move
essa árvore de dados. Nomes exatos de papel importam no `auto_bind`.

## Referência do código

- [Ferramentas embutidas e roteamento](../../src/mcp/tool_map.rs)
- [Configuração MCP e padrões](../../src/config/mcp.rs)
- [Ferramentas de runtime](../../src/mcp/runtime/mod.rs)
- [Agendamentos e monitores](../../src/mcp/orchestration/mod.rs)
- [Ciclo de vida de servidores externos](../../src/mcp/health_monitor.rs)
- [Chamadas de ferramenta demoradas](../../src/session/chat/response/async_calls.rs)

## Veja também

- [Referência de configuração](../reference/03-config-reference.pt-br.md)
- [Comandos de sessão](../reference/02-session-commands.pt-br.md)
- [Sistema de taps](../integration/04-tap-system.pt-br.md)
- [Ferramentas locais](17-local-tools.pt-br.md)
