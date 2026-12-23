# Referência de comandos de sessão: comandos com barra dentro da sessão

Use esta referência para operar uma sessão da CLI ou criar um cliente ACP/WebSocket: todo comando com barra, seus argumentos e
saídas, e as diferenças entre transportes.

## Primeiros passos

```bash
octomind run
```

Digite um comando por entrada. A maioria separa por espaços em branco; `/schedule` à parte aceita argumentos `key=value`
entre aspas. Não cole comentários de shell depois de comandos com barra: eles viram argumentos.

```text
/help
/model
/role
/info
```

Na CLI interativa, digite `!` para ver o rótulo **Shell** e sugestões. Continue digitando e aperte Enter para rodar exatamente seu comando, por exemplo `!git status`.
Tab abre o seletor de autocompletar (Enter seleciona, Esc fecha). Caminhos são completados localmente; nomes de comandos vêm do zsh local, se instalado, sem plugins do usuário.
A execução usa a ferramenta MCP `shell` ativada no papel, inclusive uma concedida por uma capacidade. Nenhum servidor é fixo no código e digitar `!` não concede permissão de shell.
O comando e o resultado ficam no contexto da sessão para a próxima requisição ao modelo; o Enter não pede resposta ao modelo.
Como outras entradas sem recuo, o comando é salvo no histórico da CLI. Use comandos não interativos, não editores de terminal.
Use um espaço no começo para enviar um `!` literal como chat. Texto de várias linhas, imagens em Markdown e Ctrl+G nunca executam comando.

## Resumo dos comandos

| Comando | Finalidade |
|---------|---------|
| `/?` | Atalho para `/help` |
| `/help` | Mostra a lista de ajuda do terminal mais os comandos personalizados `/run` |
| `/exit` (`/quit`) | Sai da sessão |
| `/clear` | Limpa a tela do terminal |
| `/list [PAGE]` | Lista as sessões salvas |
| `/new [TITLE]` | Começa uma sessão nova com nome unificado (título opcional) |
| `/rename [TITLE]` | Define ou limpa o título da sessão atual |
| `/info` | Mostra estatísticas da sessão (tokens, custo, cache, compressão) |
| `/status [agents [ID]\|monitors\|jobs]` | Mostra a atividade atual do processo desta sessão |
| `/report` | Relatório detalhado de uso por requisição |
| `/usage` | Mostra uso, cotas e saldo da conta Octomind |
| `/login` | Entra numa conta Octomind |
| `/share` | Envia o log da sessão e imprime a URL de compartilhamento retornada |
| `/analyze` | Abre a sessão no visualizador web localmente, sem enviar nada |
| `/copy [SCOPE]` | Copia a última resposta, ou um escopo: `last`, `assistant`, `user`, `all` |
| `/model [MODEL]` | Mostra ou troca o modelo (execução + arquivo da sessão) |
| `/role [ROLE]` | Mostra ou troca o papel |
| `/effort [LEVEL]` | Mostra ou define o esforço de raciocínio (execução + arquivo da sessão) |
| `/loglevel [LEVEL]` | Define o nível de log (só em execução) |
| `/context [FILTER]` | Inspeciona o contexto da conversa |
| `/reply [N\|WORDS]` | Começa o próximo prompt com uma resposta anterior do assistente citada, para respondê-la ponto a ponto |
| `/done [INSTRUCTIONS]` | Força a compressão do contexto |
| `/image [PATH]` | Anexa uma imagem (de um caminho ou da área de transferência) |
| `/video [PATH]` | Anexa um vídeo |
| `/mcp [ACTION]` | Inspeciona servidores e ferramentas MCP |
| `/run [COMMAND] [INPUT...]` | Roda um comando personalizado da configuração `[[commands]]` |
| `/prompt [NAME]` | Injeta um template de prompt da configuração `[[prompts]]` |
| `/plan [show]` | Mostra o plano estruturado atual |
| `/skill [NAME\|PAGE\|PATTERN]` | Lista ou alterna skills |
| `/schedule [SUBCOMMAND]` | Agenda uma mensagem injetada futura/recorrente |
| `/workflow [NAME [INPUT...]]` | Lista workflows de tap, mostra a definição de um (só com o nome) ou roda um com o resto da linha como entrada |

Comandos que um [plugin](../usage/14-supervisor.pt-br.md) registra (por exemplo, `/learning` do Besydr) são listados depois
desta tabela; veja [Comandos de plugins](#commands-from-plugins).

## Suporte por transporte

Todo comando do resumo chega ao despachante compartilhado pela entrada da CLI, por prompts ACP ou
`_octomind/command`, e por mensagens WebSocket `type: "command"`. A tabela abaixo lista as exceções ao comportamento idêntico;
todos os demais comandos executam o handler compartilhado no servidor e retornam a saída tipada. A CLI renderiza essa
saída como texto de terminal. Prompts ACP a enviam como texto JSON numa mensagem do agente; extensões ACP retornam `success`,
`output` e `error`. O WebSocket retorna `status.data` com `command_type`. Uma saída tratada pode ela mesma conter um erro
ou `success: false`; inspecione-a, não só o envelope do transporte.

| Comandos | CLI | ACP | Comando WebSocket |
|---|---|---|---|
| `/exit`, `/quit` | Sai do loop. | Texto de pedido de saída / `{ "action": "exit" }`; a sessão continua registrada. | Salva e remove a sessão; a conexão fica aberta. |
| `/new [TITLE]` | Reinicializa uma sessão nova. | Define um nome novo e retorna um pedido de saída; use a criação de sessão ACP para uma conversa nova. | Define um nome novo, salva e remove a sessão; crie outra para continuar. |
| `/clear` | O renderizador limpa o terminal. | Retorna sucesso; o cliente decide como limpar a interface. | Retorna sucesso; o cliente decide como limpar a interface. |
| `/copy`, `/image`, `/video` | Usam a área de transferência/arquivos locais. | Usam a área de transferência/arquivos do host do agente, não do cliente. | Usam a área de transferência/arquivos do host do servidor, não do navegador. |
| `/reply [N\|WORDS]` | Começa o próximo prompt com a citação. | Retorna a citação como texto JSON / `output`. | Retorna a citação em `status.data`. |
| `/done [INSTRUCTIONS]` | Comprime e depois processa as instruções, se houver. | O caminho de prompt segue com as instruções; a extensão só comprime e não retorna saída. | Status de compressão e depois processa os args unidos como mensagem. |
| `/analyze` | Imprime a URL da ponte de loopback. | A URL aponta para o loopback do host do agente. | A URL aponta para o loopback do host do servidor. |

A descoberta ACP anuncia exatamente os comandos que o despachante roteia (`build_available_commands()` é
comparado com `COMMANDS` em `acp/agent_tests.rs`), então um cliente pode confiar na lista anunciada — incluindo
`/reply`, `/new`, `/rename`, `/status`, `/share`, `/analyze` e `/workflow`. Os comandos de plugins conectados também são
anunciados, depois que o plugin responde ao handshake.

Para uma sessão existente cujo ID é `demo`, estes são envelopes de comando completos:

```json
{"jsonrpc":"2.0","id":1,"method":"_octomind/command","params":{"session_id":"demo","command":"/context","args":["tool"]}}
```

```json
{"type":"command","session_id":"demo","command":"context","args":["tool"]}
```

Troque `demo` pelo ID retornado na criação da sessão. O ACP inclui a barra; o WebSocket a adiciona. Veja [Protocolo
ACP](../integration/02-acp-protocol.pt-br.md) e [Servidor WebSocket](../integration/01-websocket-server.pt-br.md) para
a conexão e a criação de sessão.

## Configurar a sessão atual

### `/model [MODEL]`

Mostra ou troca o modelo atual. Sem argumento, exibe o modelo atual. Com argumento, passa para o modelo
indicado no formato `provider:model`. A mudança vale **em execução + é salva no arquivo da sessão** — não modifica sua configuração
global.

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

### `/role [ROLE]`

Mostra ou troca o papel atual. Sem argumento, exibe o papel atual.

O argumento é:

- um **nome de papel** definido em `[[roles]]` da configuração (validado antes; um nome desconhecido é rejeitado com `Invalid role`), ou
- um **nome de agente de tap** (por exemplo, `developer`), que resolve o manifesto, os marcadores INPUT/ENV e os scripts de dependência. Um papel da configuração com o mesmo nome tem precedência.

No sucesso, a sessão é salva; na falha, o papel anterior e o perfil de modelo resolvido completo são restaurados.

```text
/role developer
/role assistant
```

> A configuração padrão traz os papéis `task_refiner`, `task_researcher` e `reduce`. `developer` e `assistant` acima são agentes de tap.

### `/effort [LEVEL]`

Mostra ou muda o nível de esforço de raciocínio. Sem argumento, exibe o nível atual. Com argumento, define o esforço
como um de: `low`, `medium`, `high`, `xhigh`, `max`. A mudança é **salva no arquivo da sessão** (não na configuração global) e
é ignorada por modelos que não pensam.

```text
/effort high
/effort max
```

### `/loglevel [LEVEL]`

Sem argumento, mostra o nível atual e as opções válidas. Com argumento, muda o nível de log. Opções: `none`,
`info`, `debug`. É **só em execução** — nunca é gravado em disco.

```text
/loglevel debug
```

A saída de debug prefere um evento compacto por resposta do provedor, atualização de uso e despacho de ferramenta. Os parâmetros de ferramenta são
serializados em uma linha e limitados a 200 tokens; transições rotineiras de animação e respostas brutas completas do provedor não são
impressas.

## Gerenciamento de sessões

### `/help`

Mostra os 30 embutidos com descrições, os comandos `/run` personalizados e os comandos de plugins conectados numa seção
`plugin` própria.

```text
/help
```

### `/exit` / `/quit`

Sai da sessão atual. `/quit` é um atalho de `/exit`.

```text
/quit
```

### `/list [PAGE]`

Lista nomes, títulos, horários de criação, modelos, totais de tokens, custos e marcadores de sessão atual das sessões salvas. As páginas
contêm 15 sessões; o padrão é 1. Páginas zero, inválidas ou fora do intervalo retornam erro.

```text
/list 1
```

### `/new [TITLE]`

- `/new` (sem argumento) cria uma sessão **nova** com um nome gerado no mesmo formato do `octomind run`: `YYMMDD-basename-HHMM-sessionN`.
- `/new <title...>` cria uma sessão nova e define o título dado (igual a `/rename`). O título pode conter espaços (todos os argumentos são unidos).

Este comando **não** mostra informações da sessão atual — use [`/info`](#info) para isso.

```text
/new Authentication review
```

### `/rename [TITLE]`

Define o título de exibição da sessão atual. Os argumentos são unidos com espaços. Rodar `/rename` sem título o limpa;
o nome da sessão e o nome do arquivo de log não mudam.

```text
/rename Authentication review
/rename
```

### `/clear`

Limpa a tela do terminal.

```text
/clear
```

## Informações e monitoramento

### `/status [agents [ID]|monitors|jobs]`

O único lugar para acompanhar a atividade do processo da sessão atual. Os antigos comandos `/agents` e `/monitor` foram
removidos.

| Uso | Descrição |
|-------|-------------|
| `/status` | Visão concisa só do que está ativo: agentes, jobs MCP em segundo plano e monitores de comando |
| `/status agents` | Visão completa de agentes: trabalho em execução mais execuções de tap concluídas, falhas, canceladas e desligadas; preserva modelo, tokens, cache e custo quando disponíveis |
| `/status agents <id>` | Cartão detalhado de uma execução de tap |
| `/status monitors` | Configuração completa e tempo decorrido dos monitores de comando ativos |
| `/status jobs` | Status completo ao vivo e saída limitada dos jobs ativos apoiados em recursos MCP |

As execuções de tap levam contabilidade de uso ao vivo ou persistida. `jobs` é genérico entre servidores MCP: uma
ferramenta precisa retornar um `ResourceLink` padrão de um servidor que anuncie a capacidade padrão `resources.subscribe`,
porque só um servidor assim pode sinalizar que um job terminou. Links de outros servidores são referências simples e
não são acompanhados. O Octomind guarda o servidor de origem e trata a URI como opaca. A visão completa de jobs faz uma
chamada `resources/read` limitada por recurso ativo. A conclusão continua orientada a eventos via `resources/updated` e é
injetada automaticamente.

Todo estado de status é local ao processo e à sessão. Um processo retomado não consegue se reanexar a trabalho do processo
anterior.

```text
/status
/status agents
/status monitors
/status jobs
```

### `/info`

Exibe estatísticas completas da sessão:

- Uso de tokens (entrada, saída, em cache, raciocínio)
- Custo total e do modelo principal, registrados separadamente e preservados na retomada
- O que esta sessão usou nas últimas 24 horas, nos últimos 7 dias e no mês corrente (hora local): custo total e do
  modelo principal e tokens do modelo principal, lidos dos snapshots de uso no log da sessão. O terminal mostra
  custo, tokens de entrada, saída e leitura de cache. Outros clientes recebem `usage_windows` com `last_24h`, `last_7d` e
  `this_month`, cada um com `cost` e `main_cost` em dólares americanos (`main_cost` é `null` quando desconhecido) e
  `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`
- Histórico salvo de agentes de tap e uso informado; execuções antigas sem um handle vivo aparecem como desligadas
- Economia de cache (tokens e estimativa contábil)
- Estatísticas de compressão (se houve compressão)
- Um bloco por plugin conectado, com as linhas de rótulo e valor que ele informa. O Besydr mostra ali as verificações, lições
  e custo; veja a [documentação do Besydr](https://besydr.com/docs).
- Um bloco `supervisor` com o detalhamento de custo do próprio plugin, quando um plugin informa
- Informações do modelo

```text
/info
```

Sessões antigas que nunca registraram custo separado do modelo principal o mostram como desconhecido.
Recibos estruturados de tap recuperam IDs de execuções antigas mesmo depois da compressão de contexto;
os arquivos das sessões filhas disponíveis fornecem o uso. Carregar ou ver o histórico de agentes
não soma de novo o custo dele ao total da sessão.

### `/report`

Gera um relatório de uso da sessão com detalhamento por requisição: custo, chamadas de ferramenta, tempo de tarefa/IA/ferramentas e o
tempo humano estimado (`human`) e a energia (`DHE`) que cada requisição custou a você. Uma linha em que um diff grande foi aprovado mais rápido
do que se consegue ler é marcada com `⚠ rubber-stamp`. A linha de resumo mostra horas de timesheet, energia contra o orçamento diário de 4 DHE
e quaisquer sinais de alerta.

`/report day`, `/report week` e `/report month` somam tempo humano e energia das sessões interativas da CLI desde a meia-noite local,
a segunda-feira ou o dia 1º do mês, com totais por projeto. `day` lista cada sessão; `week` e `month` listam
cada dia com os projetos, marcando os dias acima do orçamento de energia. Sessões sobrepostas são divididas em vez de contadas
duas vezes. Adicione `here` para contar só o projeto atual.

```text
/report
/report day
/report week here
/report month
```

Veja [Tempo e energia humanos](../usage/05-sessions.pt-br.md#human-time-and-energy) para como a estimativa funciona e como
calibrá-la.

### `/usage`

Mostra janelas de gasto, armazenamento e uso de rede da conta Octomind conectada. São informações da conta;
`/info` é a contabilidade local da sessão atual. Sem login, o comando retorna um estado normal de não conectado
em vez de falhar.

```text
/usage
```

### `/login`

Inicia o fluxo de login da conta Octomind confirmado no navegador. Em clientes no estilo ACP, retorna a URL de verificação e o código
na hora enquanto consulta em segundo plano; um processo já conectado informa a conta sem iniciar outro
fluxo. A conclusão atualiza a credencial OctoHub armazenada usada por `octohub:auto`.

```text
/login
```

### `/share`

Envia o log JSONL da sessão atual ao endpoint de compartilhamento e imprime a URL retornada, que aponta para o visualizador web
(`octomind.run/r/<id>`). O conteúdo enviado é o log JSONL salvo, incluindo mensagens registradas, atividade de ferramentas e
contabilidade.

A CLI **não** abre a URL automaticamente — clicar é escolha sua.

```text
/share
```

A saída contém a `url` retornada pelo servidor e o `id` de compartilhamento; os valores são atribuídos pelo serviço.

Sobrescritas por ambiente:

- `OCTOMIND_SHARE_URL` — aponta `/share` e `/analyze` para outro host (o padrão é `https://octomind.run`). Use só para apontar para uma instância auto-hospedada ou um servidor de desenvolvimento local.

### `/analyze`

Abre a sessão atual no visualizador web **sem enviar nada**. Um pequeno servidor HTTP é aberto em `127.0.0.1` numa
porta aleatória; a URL impressa aponta para `octomind.run/analyze?b=127.0.0.1:<port>&t=<token>`, para o navegador buscar o
JSONL direto da sua máquina.

A ponte:

- escuta só em loopback — inacessível a outras máquinas,
- protege as requisições de dados da sessão com um token de 24 caracteres por invocação (reutilizável enquanto a ponte vive), enviado no cabeçalho `X-Bridge-Token`,
- encerra a ponte anterior quando `/analyze` é chamado de novo (porta nova + token novo a cada vez),
- desliga junto com o processo `octomind` — não há estado persistente nem envio.

```text
/analyze
```

A saída inclui a `url` do visualizador, a `port` aleatória de loopback e um token na saída estruturada. Abra a URL impressa na
mesma máquina do Octomind.

Use `/analyze` para revisão efêmera e privada de uma sessão em andamento; use `/share` quando quiser um link para enviar a
outra pessoa.

## Gerenciamento de contexto

### `/context [FILTER]`

Vê o contexto da sessão (histórico de mensagens). Filtros:

- `all` — Mostra todas as mensagens
- `assistant` — Só mensagens do assistente
- `user` — Só mensagens do usuário
- `tool` — Só mensagens com papel `tool`; as mensagens de chamada de ferramenta do assistente exigem `assistant` ou `all`
- `large` — Só mensagens cujo conteúdo passa de 1000 bytes

Um valor de filtro não reconhecido retorna um erro que lista os filtros válidos.

```text
/context
/context tool
/context large
```

### `/reply [N|WORDS]`

Cita uma resposta anterior do assistente para você responder ponto a ponto. Uma resposta é qualquer mensagem não vazia do assistente,
incluindo a prosa de uma mensagem que também chamou ferramentas; chamadas e saídas de ferramenta nunca são citadas. As respostas são
numeradas da mais nova à mais antiga:

| Forma | Cita |
|------|--------|
| `/reply` | A última resposta (padrão) |
| `/reply N` | A enésima resposta mais recente; `1` é a última |
| `/reply WORDS` | A última resposta que contém todas as palavras, em qualquer caixa e ordem |

A CLI começa o próximo prompt com a resposta como citação em markdown (`> ` antes de cada linha, um `>` sozinho nas linhas
vazias) e uma linha em branco abaixo. Apague as linhas citadas que não precisa, digite a resposta embaixo e aperte Enter;
Ctrl+C descarta o rascunho. Um número desconhecido, ou palavras que nenhuma resposta contém, retornam erro. Outros clientes recebem
`command_type: "reply"` com `number`, `timestamp` (segundos Unix), `lines` e o texto `quote`; nada é preenchido
para eles.

Escolher na CLI:

- Aperte Tab depois de `/reply ` para um menu de respostas, da mais nova à mais antiga. Cada linha mostra a resposta: quando foi enviada,
  o tamanho e a prosa inicial numa linha, por exemplo `4m ago    14 lines  You're right — I can launch…`. Palavras
  digitadas filtram pelo conteúdo, dígitos pelo número da resposta. Escolher uma linha deixa `/reply N` no prompt; aperte Enter
  para citá-la.
- Digite `>` no começo de qualquer linha do prompt para citar linhas isoladas. Um menu lista as linhas distintas de todas as
  respostas, da mais nova à mais antiga, cada uma precedida da idade da resposta; palavras digitadas o estreitam, e as primeiras 50 correspondências são mostradas. Linhas
  vazias e de cercas de código ficam de fora. Selecionar uma linha insere `> line` e vai para uma linha nova, então outro `>`
  cita a seguinte. Um `>` digitado no meio de uma linha, como em `->` ou `a > b`, continua texto comum.
- Enquanto um menu tem correspondências, o Enter pega a entrada destacada. Esc fecha o menu.

As linhas citadas ficam apagadas no prompt e na mensagem enviada.

```text
/reply
/reply 3
/reply parser fix
```

### `/done [INSTRUCTIONS]`

Força a compressão do contexto da conversa **ignorando todos os limites automáticos, cooldowns e guardas de custo**, depois avisa
os plugins conectados que a sessão recomeça. Use para recuperar contexto manualmente depois de terminar uma unidade de trabalho.

- A compressão forçada não preserva skills injetadas, inclusive as carregadas por ambiente.
- Antes de compactar qualquer coisa, o octomind envia um aviso aos plugins conectados; depois de uma compactação bem-sucedida, recomeça a sessão do plugin. O próprio Octomind não extrai mais lições; veja [Aprendizado](../usage/13-learning.pt-br.md).
- Ele **não** mexe no plano ativo nem faz commit automático.

```text
/done
/done Now review the error handling.
```

## Mídia

### `/image [PATH]`

Anexa uma imagem para análise da IA. Com um caminho, anexa o arquivo de imagem daquele caminho; sem caminho, anexa uma imagem
da área de transferência (não faz nada se ela não tiver imagem). Exige um modelo com visão.

```text
/image screenshot.png
/image /path/to/diagram.jpg
/image
```

### `/video [PATH]`

Anexa um vídeo para análise da IA. Exige um modelo com vídeo. Sem caminho, retorna o status de nada anexado depois de
verificar o suporte do modelo. Os dois comandos de mídia informam o status do anexo, o caminho e eventuais erros; o anexo é enviado com
sua próxima mensagem.

```text
/video demo.mp4
```

### `/copy [SCOPE]`

Copia texto da sessão para a área de transferência. Sem argumento, copia a última resposta do assistente na íntegra. Um escopo seleciona
mais da sessão e a renderiza como blocos rotulados em markdown, na ordem da sessão:

| Escopo | Copia |
|-------|--------|
| `last` | A última resposta do assistente (padrão) |
| `assistant` | Toda mensagem do assistente |
| `user` | Toda mensagem do usuário |
| `all` | Mensagens do usuário e do assistente, intercaladas |

Chamadas e resultados de ferramenta e injeções gerenciadas pelo sistema nunca são copiados. Retorna sucesso e tamanho em bytes, ou
`copied: false` quando o escopo não seleciona nada ou a área de transferência do host não está disponível. Um escopo desconhecido retorna um erro
listando os válidos.

```text
/copy
/copy all
```

## MCP e ferramentas

### `/mcp [ACTION]`

Inspeciona servidores MCP e suas ferramentas. O comando de sessão `/mcp` não adiciona, ativa, desativa nem remove servidores; ele tem exatamente estes seis subcomandos:

| Ação | Descrição |
|--------|-------------|
| `/mcp` ou `/mcp info` | Padrão: status dos servidores mais ferramentas com descrições curtas |
| `/mcp list` | Nomes de ferramentas agrupados por servidor |
| `/mcp full` | Detalhes completos das ferramentas, incluindo parâmetros |
| `/mcp health` | Verifica agora todo servidor externo do papel ativo. Reinicia um servidor stdio morto e reconecta um servidor HTTP sem conexão ativa, com o mesmo cooldown e limite de falhas do monitor em segundo plano |
| `/mcp dump` | Despeja todas as ferramentas com nome, descrição e schemas de parâmetros |
| `/mcp validate` | Valida os schemas de parâmetros das ferramentas |

Qualquer outro subcomando retorna `Invalid MCP subcommand`.

> O gerenciamento de servidores em execução — adicionar, ativar, desativar ou remover — é feito pela **ferramenta MCP** `mcp` (que o modelo pode chamar), não por este comando com barra.

```text
/mcp full
/mcp health
/mcp validate
```

## Comandos

### `/run [COMMAND] [INPUT...]`

Executa um comando personalizado definido na seção de configuração `[[commands]]`. Sem argumento, lista os comandos disponíveis no
papel atual. O texto opcional no fim é a entrada; senão, usa a mensagem de tarefa real mais recente do usuário. Retorna o
nome do comando, o status de execução e o resultado.

Antes de executar, o `/run` roda as verificações de gasto de sessão e de requisição. Uma verificação interativa de limite de sessão pode perguntar
se deve continuar; uma recusa, um limite de requisição excedido ou um erro de verificação impedem a execução.

```text
/run reduce
/run reduce Summarize the current implementation decisions
```

> **Workflows de várias etapas** estão disponíveis tanto pelo shell com `octomind workflow <file.toml>` quanto dentro de uma sessão com `/workflow <name> <input>` para workflows de tap. Veja [Workflows](../usage/09-workflows.pt-br.md) para os dois pontos de entrada.

### `/prompt [NAME]`

Injeta no inbox da sessão um template de prompt definido na seção de configuração `[[prompts]]`; ele é entregue
**na íntegra** como mensagem de usuário na próxima iteração do loop. Sem argumento, lista os prompts disponíveis. Hoje não há
substituição de variáveis no template.

```text
/prompt review
/prompt explain
```

### `/plan [ACTION]`

Exibe o plano de tarefa estruturado que o runtime possui.

| Uso | Descrição |
|-------|-------------|
| `/plan` ou `/plan show` | Mostra o plano atual com o progresso e o conhecimento crítico retido da compressão |

**Nota**: `/plan` só exibe. O modelo não tem ferramenta de plano. Um plano só existe quando um plugin o cria, avança,
revisa ou termina; sem plugin, `/plan` informa que não há plano.

```text
/plan
```

### `/skill [NAME|PAGE|PATTERN [PAGE]]`

Navegue manualmente pelas skills de todos os agentes de tap instalados. Alterne uma skill de tap de outro namespace pelo
`namespace/name` listado; isso só carrega as instruções. A ativação automática e os pré-carregamentos na inicialização continuam
restritos ao dono. Veja [Skills](../usage/15-skills.pt-br.md).

| Uso | Descrição |
|-------|-------------|
| `/skill` | Lista todas as skills (ativas primeiro, depois em ordem alfabética), 15 por página |
| `/skill <name>` | Alterna uma skill pelo nome listado. Nomes desconhecidos retornam `Skill not found`. |
| `/skill <namespace>/<name>` | Alterna uma skill de tap de outro namespace no modo só instruções. |
| `/skill <page>` | Mostra a página N da lista de skills |
| `/skill *pattern*` | Filtra skills por padrão glob |
| `/skill *pattern* <page>` | Mostra a página N da lista filtrada |

```text
/skill
/skill 1
/skill *review*
/skill *review* 2
```

Use o nome exato listado de uma skill para alterná-la, por exemplo:

```text
/skill code-review
```

Este exemplo exige que `code-review` apareça na sua lista de skills.

### `/schedule [SUBCOMMAND] [ARGS]`

Controle direto da ferramenta MCP embutida `schedule` — agenda uma mensagem para ser injetada como mensagem de usuário num horário
futuro ou na próxima ociosidade. São as mesmas operações da ferramenta MCP, comandadas pelo chat. Veja [Tarefas
agendadas](../use-cases/07-scheduled-tasks.pt-br.md) para o caso de uso mais amplo.

| Uso | Descrição |
|-------|-------------|
| `/schedule` ou `/schedule list` | Lista todas as entradas pendentes com IDs, horários de disparo e contagem regressiva |
| `/schedule remove <id>` | Cancela uma entrada agendada (atalhos: `rm`, `delete`, `del`) |
| `/schedule add message="<text>"` | Agenda um disparo único para a próxima ociosidade (padrão `when="idle"`) |
| `/schedule add when="<when>" message="<text>" [every="<interval>"] [description="<label>"]` | Agenda uma entrada nova |
| `/schedule edit <id> [when="..."] [message="..."] [every="..."] [description="..."]` | Atualiza uma entrada existente (use `every="none"` para tirar a repetição) |
| `/schedule help` ou `/schedule ?` | Mostra o uso na própria tela |
| `/schedule message="Check progress"` | Forma curta de `add`; um `key=value` inicial implica adição. |

Tokens key=value aceitam aspas no estilo do shell, então valores com várias palavras funcionam: `when="in 1h 30m"`, `message='hello world'`.
Formatos aceitos em `when`: `idle` (dispara na próxima ociosidade — sem taps nem jobs em segundo plano rodando), `now` (dispara na hora),
relativo (`in 5m`, `in 1h30m`, `in 90s`), hora do dia (`15:30`, `3:30pm`, `9am` — amanhã se já passou) ou absoluto
(`2030-03-30 15:30`). `every` aceita `idle` (dispara em toda ociosidade) ou a mesma sintaxe de duração do `when` relativo
(`10m`, `1h`, `1h30m`). Quando `when` e `every` são omitidos em `add`, `when` é `idle` por padrão.

Exemplos:

```text
/schedule add message="summarize what we just did"
/schedule add when="idle" message="run lint and report results"
/schedule add every="idle" message="remind me to commit"
/schedule add when="now" message="say the date" every="5m"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup reminder" every="1h" description="daily"
/schedule edit abc12345 when="in 1h"
/schedule remove abc12345
```

Troque `abc12345` por um ID retornado por `/schedule list`. A resposta do schedule inclui um ID ou mensagem de erro para
cada operação; as entradas vivem no processo/sessão atual.

## Comandos de plugins

Um plugin pode registrar comandos com barra ao conectar. Eles aparecem em `/help` numa seção `plugin` e na
lista de comandos que os clientes ACP recebem. Um comando de plugin com o mesmo nome de um embutido tem prioridade. O Octomind envia os argumentos
ao plugin e mostra o texto que ele responde; o que o comando faz é problema do plugin.

Com o plugin Besydr padrão, `/learning` lista, mostra e exclui as lições que o Besydr guardou e gerencia as
regras e skills que ele gerou (`/learning evolution`). O Octomind não tem mais um `/learning` embutido. Os
subcomandos e seus efeitos são documentados pelo Besydr: [Aprendizado](https://besydr.com/docs/learning). Sem um
plugin conectado, o comando não existe.

O Besydr também registra `/board`, que mostra os quadros compartilhados do projeto: `/board` lista os quadros,
`/board <board>` lista as entradas (`page <n>` para páginas seguintes) e `/board <board> <id>` imprime entradas completas.

## Perguntas comuns

- **Por que não há `/learning`?** O comando é fornecido pelo plugin Besydr, então só existe enquanto o Besydr estiver
  conectado à sessão. Veja [Aprendizado](../usage/13-learning.pt-br.md).
- **Por que a mídia ainda não foi enviada?** Os anexos ficam na fila para a próxima mensagem do usuário; envie texto depois de anexar.
- **Por que copy ou analyze falham remotamente?** A área de transferência e o loopback pertencem ao host do Octomind. Use
  a interface de anexos/área de transferência do seu cliente, ou `/share` quando a intenção for enviar o log.
- **Por que `/plan show` não muda uma tarefa?** Os argumentos de plano são ignorados: este comando só exibe o estado em execução.
- **Por que o Enter colocou uma linha de resposta no lugar do meu texto com `>`?** Enquanto o menu do `>` tem correspondências, o Enter pega a
  linha destacada. Aperte Esc para fechar o menu antes, e então o Enter envia a mensagem.
- **Por que `/reply` não preenche a entrada do meu editor?** Só o prompt da CLI é preenchido. Clientes ACP e WebSocket recebem
  a citação como dado e decidem o que fazer com ela.

## Mapa do código

Inventário: [commands.rs](../../src/session/chat/commands.rs). Despacho e variantes de saída:
[commands/mod.rs](../../src/session/chat/session/commands/mod.rs); os handlers individuais ficam ao lado. Adaptadores
de transporte: [main_loop.rs](../../src/session/chat/session/main_loop.rs), [acp/commands.rs](../../src/acp/commands.rs),
[acp/agent.rs](../../src/acp/agent.rs), [websocket/server.rs](../../src/websocket/server.rs).

## Veja também

- [Referência da CLI](01-cli-reference.pt-br.md)
- [Referência de configuração](03-config-reference.pt-br.md)
- [Variáveis de ambiente](04-environment-variables.pt-br.md)
- [Guia de aprendizado](../usage/13-learning.pt-br.md)
