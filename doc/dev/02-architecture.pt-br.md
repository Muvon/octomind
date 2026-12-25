# Arquitetura do runtime de agentes de IA Octomind

Este guia para contribuidores rastreia uma requisição da configuração da CLI por sessões, ferramentas MCP e plugins
no runtime do Octomind. Ele mapeia as fronteiras do runtime que você precisa preservar ao mudar o código.

## Pontos de entrada e preparação da sessão

`src/main.rs` interpreta o subcomando do clap e carrega a `Config` antes de despachar para `src/commands/`. O `octomind` sem argumentos usa
os argumentos padrão de `run`.

| Modo | Handler do comando | Preparação da sessão |
|------|-----------------|---------------|
| CLI interativa ou com pipe | `src/commands/run.rs` | `src/session/chat/session/main_loop.rs` |
| WebSocket | `src/commands/server.rs` | `src/websocket/server.rs` |
| ACP stdio | `src/commands/acp.rs` | `src/acp/agent.rs` |
| Workflow externo | `src/commands/workflow.rs` | processos filhos `octomind run --format jsonl` comandados por `src/workflow/proc.rs` |

Todos os transportes passam o papel e um `SessionMode` a `init_session_services` em `src/session/context.rs`, dentro de
`with_session_id`. Os chamadores são `init_session_runtime` da CLI (interativa e com pipe), `new_session` e
`load_session` do ACP (não `initialize`), e o bind e a recarga do disco do WebSocket. Adicione estado indexado por sessão ali e
libere-o em `cleanup_session`, não num único transporte. Trabalho de sessão iniciado em outra task também precisa entrar em `with_session_id`.

A elicitação MCP é a exceção: cada transporte define quem responde com base em como o usuário pode responder. A
CLI interativa a define de novo nas trocas de sessão. Veja [elicitação MCP](03-mcp-server-development.pt-br.md#elicitação)
para a posse, o roteamento e a limpeza do respondente.

O caminho `run` da CLI é dono do ouvinte IPC do `octomind send` e dos ouvintes de webhook configurados. ACP e WebSocket
usam os próprios transportes e iniciam monitores de inbox para eventos assíncronos de agendamento e de jobs.

Inicie uma sessão ou escolha um transporte com estes pontos de entrada (rode cada um separadamente):

```bash
octomind login
octomind run --name architecture-notes
printf '%s\n' 'Explain the session initialization contract.' | octomind run --format jsonl
octomind acp
octomind server --host 127.0.0.1 --port 8080
```

`run` aceita um argumento posicional de papel/tag, não um argumento de mensagem. Prompts por pipe vêm do stdin; `--format plain`
e `--format jsonl` selecionam explicitamente a saída não interativa. O ACP espera um cliente que fale o protocolo stdio; o
comando WebSocket escuta clientes em vez de ler um prompt no terminal. Para definições de workflow, veja
[Workflows](../usage/09-workflows.pt-br.md).

### ACP hospedado e execuções sem respostas

Uma execução de tap ou uma entrada ACP em `[[commands]]` passa por `run_acp_command` em `src/acp/driver.rs`. O `open_peer` dele
usa `AcpCommand::parse` e `Agent::start` em `src/acp/hosted.rs` para servir o próprio comando ACP deste binário em
outra thread por um pipe em memória quando veria o mesmo ambiente. O mesmo driver inicia um processo
filho para outro executável, sandboxing, `--resume-recent`, um diretório de trabalho diferente, um ID de agente já
hospedado, ou configurações de lançamento conflitantes para um servidor MCP conectado de mesmo nome (`runs_with_other_launch`).

Agentes hospedados compartilham o processo, não a sessão: usam mapas de ferramentas locais à sessão e telemetria de sessão servida.
Mantenha escritas do ACP em flags do processo inteiro fora do host: `initialize` verifica `on_agent_thread()`, e
`is_hosted()` também reconhece tasks de sessão fora dessa thread. Os diagnósticos do hospedado vão para
`acp-debug.log`. O panic de um agente hospedado em modo release aborta o processo inteiro, e as conexões MCP dele ficam abertas
até o processo sair.

`no_reply_section` em `src/session/prompt.rs` injeta `<delegated_run>` para agentes comandados pelo Octomind, incluindo
agentes hospedados e de tap, ou `<autonomy>` para outras execuções não interativas ou JSONL, incluindo etapas de workflow.
CLI interativa, WebSocket e sessões ACP comuns de IDE não recebem nenhuma das duas. A flag de delegação vem da identidade do cliente
ACP em `initialize` ou de `is_hosted()` (veja `is_delegated` em `src/agent/inputs.rs`).
As duas seções compartilham `NO_REPLY_RULES`. Mude e teste essas regras entre modelos no runtime, não em prompts de tap,
skills ou etapas de workflow; esses devem especificar apenas ações que exigem aprovação explícita e
qualquer padrão específico do domínio quando não se pode pedir aprovação.

## Configuração e papéis

`Config::load` em `src/config/loading.rs` escolhe o caminho da configuração, atualiza o arquivo quando necessário e mescla todos os arquivos
TOML do diretório. `config.toml` carrega primeiro, os irmãos comuns em seguida em ordem alfabética, e os arquivos `mcp-*.toml` por último.
Tabelas fazem merge profundo; arrays de tabelas são concatenados e mantêm a última entrada inteira de cada `name`; arrays escalares substituem
os anteriores. Depois vêm a desserialização, a construção do mapa de papéis e a validação. `OCTOMIND_CONFIG_PATH` seleciona um arquivo e
o diretório dele, não uma carga isolada de um só arquivo.

`Config::get_merged_config_for_role` em `src/config/merge.rs` seleciona os servidores referenciados pelo papel ou obtidos por correspondência via
`auto_bind` de string exata. Uma lista `allowed_tools` não vazia no papel filtra os `server_refs` explícitos. Para servidores adicionados
por `auto_bind`, a resolução pode acrescentar `"<server>:*"` a essa lista, mas isso não contorna o filtro `tools` do próprio servidor
nem a allowlist global `[mcp].allowed_tools`. Mantenha o filtro global separado entre merges.
Descarte um servidor quando os filtros não lhe concederem nenhuma ferramenta; uma lista `tools` vazia no servidor significa *todas*, não *nenhuma*.

Papéis da CLI interativa normalmente recebem um overlay para `schedule` e `monitor`; os caminhos com pipe, ACP e WebSocket mantêm
o merge comum do papel. Quando um papel escrito tem um mapa imutável de concessões de ferramenta para servidor, nem auto-binding,
remesclagem nem overlays podem ampliar essas concessões.

Por exemplo, adicione este papel a um `roles.toml` ao lado, no seu diretório de configuração. A definição completa do papel é necessária ao
substituir uma entrada de mesmo nome; os nomes precisam corresponder exatamente.

```toml
[[roles]]
name = "architecture_reader"
system = "Explain the supplied architecture text. State what the text does not establish."
welcome = "Paste the source or question to inspect."

[roles.model]
max_tokens = 8192

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind config --validate
octomind run architecture_reader
```

### Finalidades de modelo

O Octomind faz requisições a modelos para duas finalidades, representadas por `ModelPurpose` em `src/providers.rs`. O enum ainda tem a
variante `Supervisor`, que faz parte do contrato com o hub do Octomind; nenhum código do octomind a envia hoje.

| Finalidade | Dono da configuração | Chamadores típicos |
|---------|---------------------|-----------------|
| Main | `[model]`, com perfil de papel e nome em execução como sobrescritas | requisições normais de sessão e de etapas de workflow |
| Compression | `[compression.model]` | compressão da conversa |

O perfil `[model]` completo é a base de herança. As tabelas de papel e `[compression.model]`
são sobrescritas parciais. O padrão distribuído para as duas finalidades é `octohub:auto`, autenticado por `octomind login`
como mostrado acima. `src/config/model.rs` resolve campos ausentes nas sobrescritas contra o perfil principal; o padrão explícito
da compressão vem de `config-templates/default.toml`. Um plugin como o Besydr usa as próprias configurações de modelo.

## Ativação MCP e roteamento de ferramentas

O runtime roteia estes servidores embutidos:

| Servidor | Conjunto de ferramentas |
|--------|--------------|
| `core` | Code mode (`code` e busca no catálogo); `recall` quando a atenção ou a governança de atenção está ativada; `context` em uma sessão delegada |
| `orchestration` | `tap`, `schedule`, `monitor` |
| `runtime` | gerenciamento de `mcp`, `skill`, `capability` |
| `local` | Ferramentas executáveis do projeto em `<workdir>/.agents/tools/` |

`initialize_servers_for_role_with_callback` inicia os servidores stdio e HTTP configurados e informa o progresso.
`tool_map::initialize_tool_map` mapeia então cada nome de ferramenta visível para a configuração do servidor. Uma chamada passa por
`execute_tool_call` e `try_execute_tool_call`; chamadas embutidas chegam a `route_builtin_tool`, enquanto as externas são
encaminhadas por `mcp::server::execute_tool_call`.

Existem dois inventários. `get_available_functions` devolve toda ferramenta chamável e serve ao roteamento e à exibição.
`get_model_functions` devolve o que é enviado ao modelo. Com `[mcp] code_mode` ativado (o padrão), são as ferramentas embutidas
e, quando a sessão tem ferramentas externas, `code`. Os nomes das ferramentas externas formam um catálogo na descrição de `code`.
Quando esse catálogo passa de `mcp_response_tokens_threshold` tokens (20000 por padrão; `0` remove o limite),
`src/mcp/code/mod.rs` envia no lugar uma lista de servidores e adiciona a ferramenta `search_tools`; scripts também podem
consultar um servidor com `help("server")`. As chamadas de ferramenta de um script voltam a passar por
`execute_tool_call`, então guardrails e a checagem `tool.before` valem para cada uma.

Servidores MCP dinâmicos atualizam o mapa de ferramentas em execução. Os registros deles são indexados por sessão quando há um contexto de sessão
ativo, e as checagens de execução rejeitam uma ferramenta dinâmica de outra sessão. Ferramentas executáveis locais do projeto
em `<workdir>/.agents/tools/` usam o servidor sintético `local` e são revalidadas contra o workdir atual.

## Contexto de sessão e entrada assíncrona

`src/session/context.rs` indexa por ID de sessão o inbox, o estado de execuções de tap, skills, agendamentos, papéis privados de tap,
servidores MCP dinâmicos e outros serviços do runtime. Isso impede que sessões ACP e WebSocket simultâneas compartilhem suas
filas lógicas mesmo onde as conexões MCP subjacentes são compartilhadas. `target_tool_map` em `src/mcp/tool_map.rs`
pode compartilhar o mapa do processo para configurações iguais; sessões hospedadas e sessões com configurações de ferramentas diferentes
usam os próprios mapas.

A entrada externa assíncrona chega a `src/session/inbox.rs` como um `InboxMessage` com origem tipada, como agendamento,
monitor, agente/job em segundo plano, execução de tap, skill, injeção, webhook, hook de guardrail ou validador. Notas de plugins têm
caminhos separados; nem todas são mensagens de inbox. Os loops do daemon da CLI, do ACP e do WebSocket esvaziam a fila e rodam
o mesmo pipeline de resposta de IA para cada turno injetado.

Para um daemon da CLI, deixe o primeiro comando rodando e envie de outro terminal:

```bash
printf '%s\n' 'Wait for the next request.' | octomind run --name architecture-demo --daemon --format jsonl
```

```bash
octomind send --name architecture-demo 'Explain which session services are initialized.'
```

Sockets IPC no Unix ficam em `$XDG_RUNTIME_DIR/octomind` ou no diretório temporário do sistema com sufixo de UID; o Windows
usa named pipes. Eles são locais ao host, mesmo que os dados persistentes sejam compartilhados (`src/directories.rs`,
`src/commands/send.rs`).

### Turnos do usuário e chamadas de ferramenta assíncronas

Um turno trata primeiro os comandos com barra, depois roda a ativação de skills para a entrada do usuário antes de o prompt chegar aos
guardrails, pipe, workflows e camadas. Mantenha `run_activation` nos dois loops da CLI, no `prompt` do ACP, no
`handle_user_message` do WebSocket e nos turnos de usuário do inbox em `add_inbox_batch`. Capacidades de tap inline também ativam skills.
Comece em `src/session/chat/session/api_executor.rs` para requisições ao modelo e em `src/session/chat/response.rs` para o
processamento de resposta, o loop de ferramentas e `run_validators`.

Chamadas de ferramenta elegíveis que passem de `mcp.async_yield_seconds` podem continuar como jobs em segundo plano (`0`,
o padrão, desativa isso).
`src/session/chat/response/async_calls.rs` é dono da lógica de ceder, repassar, recibo de execução e `wait`.
Os resultados ficam em `src/session/background_jobs.rs` e voltam à transcrição por
`add_late_tool_results` em `src/session/chat/response/tool_execution.rs`. `project_async_results` em
`src/providers.rs` os molda para provedores com e sem suporte assíncrono nativo.

### Canais de saída

Os sinks de saída em `src/session/output.rs` usam `ServerMessage` de `src/protocol.rs` do núcleo, independente da feature
`server`:

- `SilentSink` descarta eventos estruturados porque a renderização da CLI é feita à parte.
- `JsonlSink` serializa uma mensagem do servidor por linha no stdout.
- `WebSocketSink` encaminha mensagens do servidor por um canal.

O ACP traduz os mesmos eventos internos em notificações ACP `session/update` e metadados de extensão, em vez de
serializar o JSON do WebSocket no stdout.

## Persistência e compressão

Cada sessão usa um log JSONL compactado com zstd, somente de acréscimo, resolvido por `src/session/logger.rs`.
`src/session/persistence.rs` reproduz resumos, mensagens, registros de comando, pontos de compressão/restauração e o conhecimento
retido. Os módulos de plano e de agendamento restauram os próprios snapshots do mesmo log.

O orquestrador de compressão é `check_and_compress_conversation` em `src/session/chat/conversation_compression/`.
Execuções automáticas normalmente esperam o contexto passar de um nível de tokens que o Octomind adapta (a linha de disparo).
Uma tarefa de plano concluída, ou um cache de prompt expirado quando você envia uma mensagem nova, pode iniciar uma antes.
Um cooldown pode adiar uma execução, mas não além do limite de contexto. `/done` usa o mesmo motor com
`CompressionTrigger::Done`. Uma compressão bem-sucedida grava um `COMPRESSION_POINT`, guarda o novo estado, mantém uma
quantidade limitada de conhecimento crítico e normalmente mantém um arquivamento sem perdas do que o resumo deixa de fora.
PACT é o modo de compressão que `compression.attention.enabled` ou `compression.attention.governance.enabled` ativa (o
segundo vem ativado por padrão). Em `conversation_compression/apply.rs`, uma compressão PACT opcional aborta se a
verificação do arquivamento falhar; uma forçada pode continuar após uma falha de armazenamento, sem recuperação exata
naquele ciclo.

Na sessão interativa `architecture-notes` acima, termine a tarefa, comprima a conversa e saia:

```text
/done
/exit
```

```bash
octomind run --resume architecture-notes
```

`/done` tem tanto interceptação no prompt da CLI/ACP quanto um handler de comando compartilhado para mensagens de extensão ACP e de comando
do WebSocket. Veja [Compressão](../usage/08-compression.pt-br.md) para o comportamento visível ao usuário.

### Plugins e observabilidade

Supervisionar e aprender não fazem parte do octomind. Um plugin é um programa separado para o qual o octomind envia eventos (início de
sessão, cada prompt, antes e depois de chamadas de ferramenta, o fim de um turno) e cujas respostas ele aplica; o host é
`src/plugins/` e a entrada de configuração é `src/config/plugins.rs`. Uma configuração nova lista um plugin, o Besydr. As partes que o octomind
manteve do antigo supervisor embutido são `src/session/accounting/`, `src/session/self_report.rs`,
`src/session/recite.rs`, `src/session/notice.rs`, `src/session/repeat_guard.rs`, `src/mcp/tool_shape.rs`,
`src/acp/handback.rs` e `src/plugins/workdir.rs`. Veja [plugin Besydr](../usage/14-supervisor.pt-br.md) e
[Aprendizado](../usage/13-learning.pt-br.md) para o lado do usuário.

O Octomind mantém a parada rígida `max_identical_rounds`, guardrails, compressão e estado do plano (mostrado por `/plan`).
Não deduza o conteúdo de um destino de observabilidade a partir de outro:

- **Contabilidade:** `src/session/accounting/` acompanha o gasto feito em nome de uma sessão por plugins e pela compressão
  em segundo plano, mostrado em `/info` e na seção `supervisor_accounting` do registro de custo.
- **Persistência:** `SessionInfo` em `src/session/mod.rs` é o registro persistido da sessão. Só adicione uma métrica ali
  se ela precisar sobreviver a um reinício; use `#[serde(default)]` e cubra a retomada. Estado efêmero pode ficar indexado por sessão.
- **Telemetria:** `Event` em `src/telemetry.rs` define o schema anônimo de transmissão. Use `record_count` com uma variante fixa de
  `Count`, não uma string da configuração do usuário. Uma linha `SessionScope::Served` leva as contagens da sessão local da task
  em `record_session`; a linha `Process` leva o resto. Para um campo novo, verifique o produtor e a allowlist de campos do
  receptor em `../octomind-api/app/src/Telemetry/EventModel.php`. Audite a saída da CLI e a troca de sessão, a desconexão
  do ACP, o fechamento do WebSocket, a saída e o desligamento do servidor, e a telemetria de workflow (`record_workflow`).
  O hook de panic grava uma linha de erro com `error_kind = "panic"` e um `location` só de código-fonte em
  `telemetry-crashes.jsonl` para a próxima execução enviar; nunca registre ali um caminho de usuário.

```text
/info
```

## Solução de problemas e fronteiras de erro

- As camadas de comando e preparação usam `anyhow::Result` com erros contextuais.
- Falhas de parâmetro e de ferramenta MCP retornam `Ok(McpToolResult::error(...))` para o modelo receber um erro de ferramenta recuperável.
- O roteamento/cancelamento central pode retornar um `Err` duro, que o pipeline de resposta mostra na fronteira do transporte.
- O ACP reserva stdout e stderr para o tráfego do protocolo; tracing e erros estruturados de protocolo vão para arquivos no
  diretório de logs do Octomind.

Quando faltar uma ferramenta, inspecione os `server_refs` do papel, a tag exata de `auto_bind` e `allowed_tools`, depois o mapeamento
em `src/mcp/tool_map.rs`. Dentro de uma sessão, comece com:

```text
/mcp
/loglevel debug
```

Ao adicionar estado de sessão, encontre todos os caminhos de inicialização e limpeza antes de editar:

```bash
rg -n 'init_session_services|cleanup_session' src/session src/acp src/websocket
```

## Organização do código

```text
src/
  main.rs                         CLI parsing and subcommand dispatch
  commands/                       run, login, server, acp, tap, send, workflow
  config/                         TOML loading, merge, validation, migrations, roles
  agent/                          tap registry, manifests, capabilities, dependencies
  acp/                            ACP stdio agent and extension commands
  protocol.rs                     shared JSONL, WebSocket and ACP event frames
  websocket/                      WebSocket transport and server
  engine/                         outside coding programs that can run a WebSocket session
  workflow/                       external workflow schema, validation, execution
  mcp/
    mod.rs                        initialization and builtin/external tool routing
    tool_map.rs                   process and per-session tool-to-server maps
    process.rs                    external process state and notification bridges
    server.rs                     stdio and HTTP MCP clients
    core/                         recall and local project tools
    code/                         code mode and catalog search
    orchestration/                tap, schedule, monitor
    runtime/                      mcp, skill, capability management
    oauth/                        OAuth discovery, PKCE, callback, token storage
  session/
    context.rs                    session-keyed service registries
    persistence.rs                session replay and listing
    logger.rs                     compressed JSONL event log
    inbox.rs                      injected-message queue and source labels
    inject_listener.rs            octomind send IPC endpoint
    webhook_listener.rs           HTTP POST → script → inbox
    output.rs                     silent, JSONL, and WebSocket sinks
    chat/
      response.rs                 response and tool-call processing
      conversation_compression/   compression gate, summary, archive, knowledge
      session/                     setup, loops, commands, API preparation/execution
  plugins/                        plugin host: protocol, transports, install, per-session state
  sandbox/                        Linux Landlock and macOS Seatbelt policies
  logging/                        CLI/ACP/WebSocket tracing and ACP error sink
  providers.rs                    octolib adapter and model-purpose tagging
  directories.rs                 data, config, session, log, and runtime paths
```

Os testes geralmente ficam em arquivos `*_tests.rs` vizinhos e são anexados com uma declaração de módulo
`#[path = "..."]` explícita.

## Principais dependências

- `octolib`: implementações de provedores, metadados de modelos e embeddings locais
- `rmcp`: clientes MCP e tipos do protocolo
- `agent-client-protocol`: tipos ACP e loop de conexão stdio
- `tokio`: runtime assíncrono, tasks, processos, rede e canais
- `clap`: parsing da CLI
- `serde`, `serde_json` e `toml`: serialização de configuração e protocolo
- `hyper`: servidor HTTP de webhooks
- `tokio-tungstenite`: transporte WebSocket
- `crossterm`: caixa de entrada do terminal interativo (teclas brutas, colagem entre colchetes, redesenho das linhas ativas)

## Veja também

- [Compilar do código-fonte](01-building-from-source.pt-br.md)
- [Desenvolvimento de servidores MCP](03-mcp-server-development.pt-br.md)
- [Adicionar um motor](06-adding-an-engine.pt-br.md)
- [Referência de configuração](../reference/03-config-reference.pt-br.md)
- [Integração ACP](../integration/02-acp-protocol.pt-br.md)
- [Servidor WebSocket](../integration/01-websocket-server.pt-br.md)
