# Desenvolvimento de longa duração: retome sessões nomeadas de agentes de IA

Use sessões nomeadas e a retomada para continuar o desenvolvimento ao longo de vários períodos de trabalho, com o trabalho salvo e o crescimento
de contexto controlado. Este guia também explica o que uma sessão retomada consegue reconstruir.

## Iniciar e retomar uma tarefa

Sessões nomeadas persistem no disco o estado reconstruível da conversa. Retome a mesma sessão para continuar a tarefa; inicie uma
sessão diferente quando precisar de uma conversa independente.

### Dia 1: começar a tarefa

```bash
octomind run --name auth-refactor
```

No seu projeto, informe a tarefa e as restrições de forma explícita:

```text
Refactor the authentication module to support OAuth2. First inspect the current implementation,
identify the affected files, and propose a design. Wait for my approval before editing.
```

Encerre o período de trabalho com o comando de sessão:

```text
/exit
```

Mensagens e atualizações de estado são registradas enquanto você trabalha; uma saída normal também salva os metadados da sessão. Não conte com o
fechamento brusco do terminal para terminar trabalho em segundo plano nem extrair lições.

### Dia 2: retomar o contexto salvo

```bash
octomind run --resume auth-refactor
```

```text
Summarize the retained design decisions, inspect the current files for changes since our last sitting,
and continue with the implementation phase.
```

A conversa ativa é reconstruída a partir do log, incluindo checkpoints de compressão e conhecimento retido.
O histórico comprimido volta como resumos, não como todas as mensagens originais no contexto do modelo. Retomar sem
uma tag explícita restaura o papel salvo; informar uma tag escolhe esse papel de propósito.

### Dia 3: retomada rápida

Não lembra o nome exato da sessão? Use `--resume-recent`:

```bash
octomind run --resume-recent
```

Isto escolhe a sessão modificada mais recentemente cujo nome contém o nome base do diretório atual como um
**trecho delimitado por hifens**, como `-myproject-`. Um nome personalizado como `auth-refactor` pode não corresponder; use
`--resume auth-refactor` para ele. Diretórios com o mesmo nome base podem corresponder às mesmas sessões salvas.

Para um seletor interativo das sessões salvas, use `--resume` sem argumento (exige um terminal):

```bash
octomind run --resume
```

Ou liste todas as sessões:

```bash
octomind run
```

```text
/list
# Lists saved sessions with metadata including name, date, model, tokens, and cost.
# Paginated 15 per page — use "/list 2" for the next page.
```

## Configurar o gerenciamento de contexto

A compressão automática vem ativada no template padrão. Estes são os limites distribuídos, copiados do template; coloque
os campos de nível raiz antes de qualquer cabeçalho de tabela no arquivo de configuração:

```toml
max_session_tokens_threshold = 300000

[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
```

| Campo | Padrão | Significado |
|---|---|---|
| `max_session_tokens_threshold` | `300000` | Teto de contexto, limitado ainda pela janela do modelo menos a reserva de saída; `0` usa só o limite do modelo |
| `compression.threshold` | `120000` | Gatilho automático base em tokens absolutos; `0` desativa a elegibilidade automática |
| `compression.knowledge_retention` | `25` | Entradas de conhecimento crítico retidas; `0` desativa o corte dessas entradas |
| `compression.analysis_findings_max_tokens` | `6000` | Orçamento de tokens para achados de análise retidos; `0` desativa a retenção |

O gatilho base cresce geometricamente durante um turno autônomo longo e zera num turno de usuário genuinamente novo. A profundidade
e o momento da compressão também consideram o crescimento medido e a economia esperada. A compressão comum pode rodar em segundo plano
enquanto o agente trabalha; o resumo é aplicado numa fronteira de rodada posterior. Perto do teto de contexto, a compressão é forçada
e aguardada. Se o contexto restante ainda passar do teto utilizável, a requisição falha em vez de enviar um
prompt grande demais.

A compressão automática preserva a troca ativa e a orientação das skills ativas. `/done` usa o mesmo mecanismo de compressão
como uma fronteira explícita de tarefa: pode compactar a tarefa inteira e não preserva as skills injetadas. Nenhum dos dois caminhos garante
que todo detalhe sobreviva ao resumo. O modelo de compressão é configurado à parte em `[compression.model]`; veja
[Compressão de contexto](../usage/08-compression.pt-br.md) para o funcionamento completo.

## Operar uma sessão longa

Inspecione o uso e as mensagens atualmente no contexto:

```text
/info
/context
/context large
```

`/context large` filtra mensagens cujo texto passa de 1000 bytes. Inspeciona o contexto ativo, não o
log histórico inteiro.

### Terminar uma tarefa ou começar a próxima fase

```text
/done
```

`/done` força a compressão sem esperar os limites automáticos nem as proteções de custo. Em sessões da CLI, acrescente o próximo
pedido para comprimir primeiro e depois processar esse texto como uma nova mensagem de usuário:

```text
/done focus on the API layer and the migration plan
```

O texto no fim não orienta o resumo da compressão. `/done` sem nada retorna depois de comprimir; não sai da
sessão. O caminho de prompt do ACP também suporta instruções no fim; mensagens de comando do WebSocket e chamadas de comando de extensão do ACP
usam o tratador genérico e devem enviar o próximo prompt separado.

O comando `reduce` configurado é uma transformação ACP separada, independente da compressão automática:

```text
/run reduce
```

Use-o só se a entrada `reduce` estiver na sua configuração `[[commands]]`, como está no template padrão.

### Manter tarefas relacionadas em sessões separadas

Trabalhe em tarefas relacionadas em paralelo, com sessões separadas:

```bash
# Main feature work
octomind run --name auth-refactor

# Bug found during refactoring
octomind run --name auth-bugfix-csrf

# Tests for the new feature
octomind run --name auth-tests
```

`/list` inspeciona as sessões salvas; não troca de conversa. Saia da sessão atual e retome outra:

```text
/exit
```

```bash
octomind run --resume auth-bugfix-csrf
```

Para começar do zero dentro de uma sessão interativa, `/new` aceita um **título de exibição** opcional e gera um novo ID de
sessão. O título não é um nome de sessão retomável:

```text
/new Investigate the CSRF bug
```

Cada sessão tem estado de conversa independente. Não cria um branch Git nem isola arquivos da árvore de trabalho.

### Combinar com agentes

Em tarefas grandes, delegue pesquisas focadas e mantenha a sessão principal como o registro da tarefa. Com o agente
`context_gatherer` do template padrão configurado, peça:

```text
Use context_gatherer to inspect the authentication tests. Report what their assertions cover and identify
missing cases before we change the implementation.
```

Veja [Delegação entre vários agentes](05-multi-agent-delegation.pt-br.md) para a configuração de agentes, os argumentos das ferramentas e o comportamento de execução.

### Levar conhecimento entre sessões separadas

A compressão resume uma sessão. O plugin Besydr, que uma configuração nova lista por padrão, armazena lições
fundamentadas selecionadas para recuperação posterior entre sessões, incluindo registros de projeto e papel e regras globais do usuário.
O Octomind não faz isso sozinho: sem o plugin não há aprendizado, e as configurações dele ficam na configuração do Besydr,
não no `config.toml`.

`/done` avisa o plugin sobre a conversa antes de ela ser compactada, para a extração de lições poder partir das mensagens
originais. O Besydr também extrai quando uma sessão termina normalmente; fechar o terminal de forma brusca pode encerrar o cliente antes de ele
informar o fim da sessão, e então nada é extraído dela.

A recuperação acrescenta um conjunto limitado de lições ao contexto da requisição atual. Ela não copia o histórico inteiro de outra
sessão para a nova nem garante que toda lição seja recuperada. Com o plugin conectado, inspecione as lições armazenadas
depois da extração:

```text
/learning
/learning show 1
```

Use um índice retornado por `/learning`. Veja [Aprendizado entre sessões](../usage/13-learning.pt-br.md) e
a [página de aprendizado do Besydr](https://besydr.com/docs/learning) para saber como as lições são formadas, recuperadas e aposentadas.

## Solução de problemas de retomada e compressão

**Por que `/done` diz que não há nada a comprimir?** O intervalo candidato precisa de ao menos três mensagens de usuário/assistente
(a compressão comum precisa de cinco). São tamanhos mínimos de intervalo, não mensagens retidas no final. Uma conversa curta
ou um segundo `/done` depois de a tarefa já ter sido compactada podem não ter intervalo elegível.

**Por que minha sessão não foi encontrada?** `--resume NAME` exige uma sessão existente e legível. Use o ID exato de `/list`
ou do seletor, o mesmo `OCTOMIND_DATA_DIR` e `--resume` explícito em nomes personalizados. Para dados isolados:

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --name auth-refactor
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --resume auth-refactor
```

**Por que as ferramentas ou os jobs de ontem sumiram?** A retomada reconstrói o estado da conversa, não subprocessos vivos.
Restabeleça as conexões necessárias e confira de novo qualquer trabalho que estivesse rodando quando você parou. Persista a configuração MCP
dinâmica antes de sair se quiser que ela seja selecionada na próxima vez; veja [Servidores MCP dinâmicos](06-dynamic-mcp-servers.pt-br.md).

**Por que a IA precisa inspecionar um arquivo de novo?** O estado salvo da conversa e os resumos de compressão podem descrever um
checkout mais antigo. Peça que ela inspecione os arquivos atuais antes de continuar, especialmente depois de mudanças fora da sessão.

## Referência de persistência

Sessões são arquivos `.jsonl.zst` só de acréscimo (linhas JSON comprimidas com zstd) no diretório `sessions` do Octomind:

| Plataforma ou sobrescrita | Diretório |
|---|---|
| Padrão macOS/Linux | `~/.local/share/octomind/sessions/` |
| Padrão Windows | `%LOCALAPPDATA%/octomind/sessions/` |
| `OCTOMIND_DATA_DIR` definida | `$OCTOMIND_DATA_DIR/sessions/` |

A retomada reproduz registros de mensagens e marcadores como `SUMMARY`, `COMPRESSION_POINT`, `RESTORATION_POINT`,
`KNOWLEDGE_ENTRY` e `COMMAND`. Snapshots de plano e agendamento restauram os respectivos estados.

| Estado salvo | Comportamento na retomada |
|---|---|
| Mensagens, chamadas de ferramenta e resultados | Reconstrói a visão ativa após os marcadores de compressão/restauração |
| Contabilidade de tokens e custo | Restaura os metadados acumulados salvos e registros de uso mais novos |
| Conhecimento de compressão | Reproduz entradas de conhecimento retidas; resumos substituem intervalos comprimidos |
| Agendamentos | Restaura o último `SCHEDULE_SNAPSHOT` legível |
| Modelo e papel | Restaura o estado salvo, sujeito a sobrescritas explícitas na inicialização |
| Anexos de imagem/vídeo | Serializados com os registros de mensagem; a presença no contexto ativo segue a retenção das mensagens |

Jobs em execução e registros dinâmicos de servidores são estado de runtime. Salvar uma conversa não reinicia um processo em segundo
plano nem retoma a execução de um workflow interrompido.

Implementação: [reprodução de sessão](../../src/session/persistence.rs),
[compressão](../../src/session/chat/conversation_compression/mod.rs), [intervalos de
compressão](../../src/session/chat/conversation_compression/range.rs) e [configuração
padrão](../../config-templates/default.toml).

## Veja também

- [Sessões](../usage/05-sessions.pt-br.md)
- [Compressão de contexto](../usage/08-compression.pt-br.md)
- [Aprendizado adaptativo](../usage/13-learning.pt-br.md)
- [Servidores MCP dinâmicos](06-dynamic-mcp-servers.pt-br.md)
- [Delegação entre vários agentes](05-multi-agent-delegation.pt-br.md)
