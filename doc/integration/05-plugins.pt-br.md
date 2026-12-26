# Plugins: estenda o loop do agente com um programa separado

Um plugin é um programa separado que recebe um evento em cada ponto fixo do loop do agente e responde com efeitos
que o Octomind aplica. Os pontos são onde uma sessão começa, o usuário envia um prompt, ferramentas estão para rodar, um turno
termina, e assim por diante. Os efeitos são: texto a acrescentar ao contexto do modelo, uma nota para o modelo, uma chamada de ferramenta a
recusar, um resultado a substituir, um turno a continuar e mais alguns. Um plugin nunca chama o Octomind; ele só responde. Esta
página é para quem escreve um plugin. O Besydr, que faz checagens de conclusão, planos e lições (veja
[Plugin Besydr](../usage/14-supervisor.pt-br.md)), é um plugin e é o único que uma configuração nova lista.

Os tipos da transmissão estão em `src/plugins/protocol.rs`. Todo nome de campo nesta página vem desse arquivo.

## Como funciona

O Octomind roda o loop do agente: pega o prompt do usuário, pergunta ao modelo, roda as ferramentas que o modelo chama e repete até o modelo responder sem chamar ferramenta. Uma parte do Octomind chamada host de plugins fica ao lado desse loop. Em pontos fixos, o loop diz ao host o que acabou de acontecer. O host envia isso a cada plugin como um evento, espera a resposta e entrega os efeitos ao loop. O plugin só responde; nunca inicia uma requisição própria.

```mermaid
flowchart LR
    subgraph octomind["Octomind process"]
        agent["Agent loop<br/>(prompt, model request, tool calls)"]
        host["Plugin host<br/>(sends events, applies answers)"]
        agent -->|"what just happened"| host
        host -->|"notes, refusals, replaced results"| agent
    end
    host -->|"starts the program, then sends<br/>one request per line: the event"| plugin["Plugin program<br/>(type stdio)"]
    plugin -->|"one response per line: the effects"| host
    host -->|"starts the program, then sends<br/>the same lines"| bridge["besydr connect<br/>(type stdio, only passes lines on)"]
    bridge -->|"starts the server when nobody listens,<br/>then copies lines both ways<br/>over a local socket"| server["Shared Besydr server<br/>(serves several Octomind processes)"]
```

O que o diagrama mostra:

- O Octomind inicia um plugin `stdio` como processo filho e fala com ele pela entrada e saída padrão, um objeto JSON por linha. O Octomind envia requisições e o plugin envia respostas.
- A entrada de uma configuração nova, `besydr connect`, é um processo filho desses. Ele não lê o protocolo. Conecta ao servidor Besydr compartilhado num socket local, inicia esse servidor quando ninguém está escutando e copia linhas entre o Octomind e o servidor nas duas direções. O servidor continua rodando depois que este processo do Octomind termina e atende outros processos do Octomind.
- Um plugin `socket` é alcançado por um socket local e iniciado pelo Octomind só quando nada responde ali. Um plugin `http` recebe cada mensagem como um POST para uma URL. Os dois ficaram de fora do diagrama. Veja [Tipos de conexão](#tipos-de-conexão).
- Com vários plugins, o host os consulta um após o outro, na ordem da lista `plugins`.

O próximo diagrama acompanha um turno, do prompt do usuário à resposta final. Cada seta para o plugin é um evento, e cada seta pontilhada de volta é a resposta, que contém efeitos. O texto de cada resposta lista exemplos; a lista completa por evento está em [Eventos](#eventos).

```mermaid
sequenceDiagram
    actor User
    participant Agent as Agent loop
    participant Host as Plugin host
    participant Plugin as Plugin program

    Note over Agent,Plugin: Session start
    Host->>Plugin: initialize: which events do you want?
    Plugin-->>Host: the events, time limits and options it wants
    Agent->>Host: The system prompt is final
    Host->>Plugin: session.start
    Plugin-->>Host: effects, for example a notice

    Note over User,Plugin: One turn
    User->>Agent: Sends a prompt
    Agent->>Host: The prompt is about to be added to the history
    Host->>Plugin: prompt.submit
    Plugin-->>Host: effects: replace_prompt, block, context, note
    loop Until the model answers without a tool call
        Agent->>Host: A model request is about to start
        Host->>Plugin: request.before
        Plugin-->>Host: effects: context, note
        Agent->>Agent: The model answers and asks for tools
        Agent->>Host: The tool calls are about to run
        Host->>Plugin: tool.before
        Plugin-->>Host: effects: deny, lift
        Agent->>Agent: The allowed tools run
        Agent->>Host: The results are ready, the model has not seen them
        Host->>Plugin: tool.after
        Plugin-->>Host: effects: replace, result_note, stop
    end
    Agent->>Host: The model answered without a tool call
    Host->>Plugin: turn.end
    Plugin-->>Host: effects: continue, verified
    opt The plugin answered with continue
        Note over Agent: Its text becomes the next input and the loop runs again
    end
    Agent->>User: Shows the final answer
```

A última passada do loop não tem chamada de ferramenta, então não tem `tool.before` nem `tool.after`. Depois de um `continue`, `turn.end` é enviado de novo quando o agente parar outra vez. Os eventos que não estão no diagrama são `compact.before`, `compact.after`, `subagent.start`, `subagent.end`, `command`, `status`, `judge` e, quando a sessão termina, `session.end`.

## Declarar um plugin

Um plugin é uma entrada na lista `plugins` do `config.toml`. O Octomind rejeita uma entrada com um campo que não conhece.

```toml
[[plugins]]
name = "my-plugin"
type = "stdio"
command = "my-plugin"
args = []
```

| Campo | Tipo | Padrão | Significado |
|-------|------|---------|---------|
| `name` | string | obrigatório | Nome único, mostrado em avisos e logs. É também o nome do diretório de instalação do plugin. |
| `type` | string | obrigatório | `stdio`, `socket` ou `http`. |
| `command` | string | nenhum | Programa a iniciar. Obrigatório em `stdio`. Em `socket`, só é iniciado quando nada responde em `path`. |
| `args` | lista de strings | `[]` | Argumentos de `command`. |
| `path` | string | nenhum | Caminho do socket Unix. Obrigatório em `socket`. |
| `url` | string | nenhum | Endpoint. Obrigatório em `http`; precisa começar com `http://` ou `https://`. |
| `headers` | tabela | `{}` | Cabeçalhos extras de requisição para `http`. Os valores podem conter `{{ENV:KEY}}`. |
| `enabled` | bool | `true` | `false` mantém a entrada no arquivo e não a inicia. |
| `roles` | lista de strings | `[]` | Papéis a que o plugin se aplica. Vazio significa todos. Uma entrada corresponde exatamente à tag do agente em execução, ou nomeia o namespace dele, então `developer` também cobre `developer:acme`. |
| `timeout_seconds` | inteiro | nenhum | Segundos, de 1 a 3600. É o tempo que o `initialize` recebe e o máximo de qualquer outro evento. Veja [Limites de tempo](#limites-de-tempo). |
| `install_manifest` | string | nenhum | URL `https://` de uma release assinada. Veja [Download no primeiro uso](#download-no-primeiro-uso). |
| `install_key` | string | nenhum | Base64 da chave pública Ed25519 de 32 bytes com que a release precisa ser assinada. Obrigatória com `install_manifest`, e só válida junto com ela. |

`{{ENV:KEY}}` em `command`, `args` e valores de cabeçalho é substituído pela variável de ambiente. Se uma não estiver definida ou estiver vazia,
o plugin não inicia e o usuário vê um aviso.

### Tipos de conexão

Os três transportam mensagens JSON-RPC 2.0. O método de uma requisição é o nome do evento, `params` é o evento e o `result` da
resposta é a resposta do plugin.

| Tipo | Como o Octomind conecta | Enquadramento |
|------|----------------------|---------|
| `stdio` | Inicia `command` com `args` e conversa pela entrada e saída padrão. A saída de erro padrão vai para o log de debug. | Um objeto JSON por linha, nas duas direções. |
| `socket` | Conecta ao socket Unix em `path`. Quando nada responde e `command` está definido, inicia o programa desanexado e tenta por 5 segundos. Não suportado no Windows. | Um objeto JSON por linha, nas duas direções. |
| `http` | Faz POST de cada mensagem para `url`. | Um objeto JSON por corpo de requisição. O corpo da resposta é uma resposta JSON-RPC. Um status fora de 2xx conta como falha. |

Detalhes que importam ao escrever o programa:

- Em `stdio` e `socket`, uma requisição leva um `id` e o plugin responde com uma resposta com o mesmo `id`.
  Uma mensagem sem `id` é uma notificação: não responda. Uma linha na saída padrão que não seja uma resposta JSON-RPC
  nem uma notificação `progress` é ignorada, então uma linha de log perdida não faz mal.
- Uma resposta leva `result` ou `error` (`code` e `message`). Um `error` conta como evento que falhou.
- O Octomind mantém uma conexão por plugin para o processo inteiro. Todas as sessões a compartilham, e as requisições se distinguem pelo
  `id`, então um plugin pode receber requisições de duas sessões ao mesmo tempo.
- Um programa `stdio` roda num grupo de processos próprio, então Ctrl+C no terminal não o alcança. O Octomind o encerra
  quando o próprio Octomind termina. Um programa `socket` iniciado pelo Octomind é desanexado e pode atender outros processos do Octomind.
- Em `http`, uma notificação é um POST cujo corpo de resposta é ignorado; ela recebe 10 segundos.

### A entrada de uma configuração nova

Uma configuração nova lista o Besydr como uma entrada `stdio` com `command = "besydr"` e `args = ["connect"]`, mais `install_manifest` e `install_key` para o download no primeiro uso. Não existe um tipo de conexão chamado `connect`: `besydr connect` é um programa que o Octomind inicia como qualquer outro plugin `stdio`. Veja [Como funciona](#como-funciona).

### Download no primeiro uso

Quando `command` não está instalado, o Octomind pode baixá-lo. Isso precisa de `install_manifest` e `install_key`, funciona só
em `stdio` e `socket` e acontece quando o plugin é conectado pela primeira vez. Em `socket`, só acontece quando nada
responde em `path`. O download exige que `command` seja um nome de programa simples: um `command` com separador de caminho é usado como
está e nunca é baixado. O Octomind procura o programa nesta ordem: o próprio `command` quando ele contém um separador de
caminho, depois o `PATH`, depois `plugins/<name>/` no diretório de dados do Octomind, depois o download. Um programa
instalado nunca é substituído por uma release mais nova. A linha que diz o que foi instalado vai só para o log de debug.

O manifesto é um arquivo JSON com uma `version` e uma tabela `targets`. Cada alvo é um build para uma máquina, com a
`url` de um pacote e o `sha256` dele:

```json
{"version": "0.1.0", "targets": {"aarch64-apple-darwin": {"url": "https://example.com/my-plugin-0.1.0-aarch64-apple-darwin.tar.gz", "sha256": "<64 hex digits>"}}}
```

O Octomind escolhe o alvo da máquina: `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`,
`aarch64-apple-darwin`, `x86_64-pc-windows-msvc` ou `aarch64-pc-windows-msvc`. Os passos, em ordem:

1. Buscar o manifesto (no máximo 64 KiB) e a assinatura destacada dele na mesma URL mais `.sig`, em base64 padrão.
2. Conferir a assinatura sobre os bytes exatos do manifesto com `install_key`. Se não bater, nada é instalado.
3. Buscar o pacote por `https` (no máximo 200 MiB) e comparar o SHA-256 com o manifesto antes de abri-lo.
4. Extrair a única entrada do pacote com o nome de `command` (`.tar.gz` no Linux e macOS, `.zip` no Windows). Uma entrada com
   caminho absoluto ou `..` faz o pacote inteiro falhar.
5. Gravar o programa em `plugins/<name>/` e a versão em `plugins/<name>/version`.

O diretório de dados é `OCTOMIND_DATA_DIR`, ou `~/.local/share/octomind` no macOS e Linux e
`%LOCALAPPDATA%/octomind` no Windows. Uma conexão que inclui download pode levar até 300 segundos. Cada requisição
de rede do download desiste depois de 30 segundos sem dados, e o programa descompactado pode ter no máximo 1 GiB. Depois
disso, o handshake começa com o próprio limite de tempo.

## Handshake

No início de toda sessão, para cada plugin ativado cujos papéis correspondam, o Octomind envia uma requisição com o método
`initialize`:

```json
{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
  "protocol": 1,
  "host": {"name": "octomind", "version": "1.0.0"},
  "events": {
    "session.start": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note"],
    "tool.before": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note", "deny", "lift"],
    "session.end": ["usage", "report", "notice"]
  }}}
```

`events` lista todo evento que o Octomind pode enviar, cada um com os efeitos que aplica para ele (o exemplo foi cortado para
três entradas). Um plugin pode lê-lo para saber o que o host à frente suporta. O plugin responde:

```json
{"jsonrpc": "2.0", "id": 1, "result": {
  "protocol": 1,
  "plugin": {"name": "failed-tools", "version": "0.1.0"},
  "subscribe": ["tool.after"],
  "timeouts": {"tool.after": 5}
}}
```

| Campo da resposta | Tipo | Significado |
|---------------------|------|---------|
| `protocol` | inteiro | Obrigatório. Precisa ser `1`, a versão que o Octomind fala. Qualquer outro número desliga o plugin na sessão. |
| `plugin` | objeto | Obrigatório. `name` e `version`, ambos strings. |
| `subscribe` | lista de strings | Obrigatório. Os eventos que o plugin quer. O Octomind nunca envia um evento que não esteja listado. Um nome que não é um evento é ignorado. |
| `options` | objeto | Opcional. Quantos dados o plugin quer. Veja a tabela abaixo. |
| `status_fields` | lista | Opcional. Campos que o plugin acrescenta à linha de status do agente: `name`, `instruction` (acrescentada ao prompt da linha de status), `default` (mostrado no template) e opcionalmente `example` (mostrado na linha de exemplo, `default` quando ausente). O valor interpretado volta em `status.fields` sob `name`. |
| `commands` | lista | Opcional. Comandos com barra que o plugin fornece: `name` (sem a barra), `hint` e `description`. Eles chegam como o evento `command`. |
| `timeouts` | tabela | Opcional. Segundos que o Octomind espera por uma resposta sem ouvir o plugin, por nome de evento. Veja [Limites de tempo](#limites-de-tempo). |

Campos da requisição: `protocol` (inteiro), `host` (`name` e `version`) e `events` (nome do evento para lista de nomes de
efeitos).

Um plugin que não responde ao `initialize` a tempo, responde com erro, fala outro número de protocolo ou envia uma
resposta que não pode ser lida fica desligado na sessão. O usuário vê um aviso, `plugin 'name' is off for this session:
reason`, e a próxima sessão tenta de novo.

Opções, todas opcionais. Sem uma opção, o host envia o padrão simples.

| Opção | Vale para | Significado |
|--------|-----------|---------|
| `min_output_tokens` | `tool.after` | Envia o texto de um resultado só quando ele tem ao menos essa quantidade de tokens. Resultados menores ainda chegam com `result_hash`, `size_tokens` e `size_bytes`. Um resultado que um plugin já substituiu nesta rodada é enviado assim mesmo. |
| `result_chars` | todo evento com `messages` | Corta o conteúdo das mensagens com papel `tool` nessa quantidade de caracteres. |
| `returned_chars` | `tool.after` | Envia `returned` para uma chamada cujo resultado o agente não viu como a ferramenta retornou, com o texto cortado nessa quantidade de caracteres. Sem a opção, `returned` nunca é enviado. |
| `diff_chars` | `turn.end` | Envia o `diff` ou `head` de cada arquivo alterado, cortado nessa quantidade de caracteres, e `tree_status`. Sem ela, o host envia só `path` e `exists` por arquivo. |
| `read_max_files` | `read` | O máximo de arquivos que o host envia para uma resposta. No máximo 200. |
| `read_max_file_bytes` | `read` | O maior arquivo que o host lê. Arquivos maiores chegam com `skipped: too_large`. No máximo 65536. |

## Campos que todo evento leva

O `params` de todo evento contém estes campos, depois o payload do evento.

| Campo | Tipo | Significado |
|-------|------|---------|
| `session_id` | string | Estável durante toda a sessão, inclusive depois de uma retomada. |
| `parent_session_id` | string, opcional | Definido na sessão de um subagente. |
| `role` | string | O papel que a sessão roda. |
| `workdir` | string | Diretório de trabalho da sessão. |
| `project` | string | Nome base da raiz do repositório, ou do workdir fora de um repositório. |
| `git_remote` | string, opcional | URL do remoto `origin`, quando o workdir tem um. Um login guardado no endereço é removido: usuário e senha em `http(s)`, a senha nos outros esquemas. |
| `model` | string, opcional | O modelo para o qual vão as requisições do agente, como `provider:model`. Ausente em eventos enviados de lugares sem sessão de chat à mão, como `judge`, `subagent.start` e `subagent.end`. |
| `messages` | lista | Mensagens adicionadas à sessão desde o evento anterior que este plugin respondeu. Com `messages_reset`, é a lista completa. Vazia em `subagent.start`, `subagent.end` e `judge`, enviados de lugares sem lista de mensagens; esses eventos não movem o cursor. |
| `messages_reset` | bool | O host reescreveu o histórico (compressão, retomada, rollback). `messages` então substitui tudo o que o plugin guarda desta sessão. |
| `status` | objeto, opcional | A linha de status interpretada da última mensagem do assistente: `state` (`exploring`, `progressing`, `blocked`, `need_input` ou `done`), `focus`, `next`, `carry` (lista de strings) e `fields` (valores dos campos registrados pelo plugin, por nome). |
| `rule_matches` | lista | Regras registradas por este plugin que encontraram correspondência desde o evento anterior: `id` e `outcome` (`applied`, ou `observed` para uma regra em modo `observe`). |
| `plan` | objeto, opcional | O plano do host, quando há um aberto: `title`, `tasks`, `current`, `touched_at` e `task_start_index`. Cada tarefa tem `title`, `done_when`, `done` e opcionalmente `valid_if` (`file_exists:<path>` ou `file_absent:<path>`) e `valid` (`false` quando `valid_if` não vale mais). |
| `plan_error` | string, opcional | O host não conseguiu aplicar o último efeito `plan`. Este é o motivo. |
| `tools` | lista, opcional | As ferramentas da sessão. Sempre presente em `session.start`; depois só quando a lista mudou desde o evento anterior que este plugin respondeu. Cada ferramenta tem `name`, `server`, `description`, `parameters` (JSON schema) e opcionalmente `read_only`. |
| `active_skills` | lista de strings | Nomes das skills ativas agora. Enviado quando não está vazio. |
| `files` | lista | Textos de arquivos que o plugin pediu com `read`. Veja [Leitura de arquivos](#leitura-de-arquivos). |
| `judged` | tabela | Quantos julgamentos deste plugin mudaram o que o host fez desde o evento anterior, por `purpose`. Enviado quando não está vazio. Veja [judge](#judge). |

Uma mensagem tem `role` (`system`, `user`, `assistant` ou `tool`), `content`, `timestamp` (segundos desde a época Unix) e
`managed`. `managed` é true para uma mensagem `user` escrita pelo host ou por um plugin, não pela pessoa. Essa mensagem nunca é
o pedido do usuário. Uma mensagem também pode levar `id`, `name`, `tool_call_id` e, numa mensagem do assistente, `tool_calls` e
`thinking`.

O cursor de mensagens só avança quando o plugin responde. Um evento que falha ou estoura o tempo deixa as mensagens para o próximo
evento.

## Campos que toda resposta pode levar

A resposta é o `result` da response. Todo campo é opcional, então `{}` é uma resposta válida. Um `result` `null` também
conta como vazio. O nome de um campo é o nome do efeito. Que efeitos cada evento permite está nas próximas seções.

| Campo | Tipo | Efeito |
|-------|------|--------|
| `context` | lista de blocos | Define ou limpa blocos de contexto nomeados. |
| `pin` | lista de blocos | Define ou limpa blocos fixados nomeados. |
| `usage` | lista | O que o plugin gastou em modelos desde a última resposta. |
| `report` | objeto | O detalhamento do próprio plugin do que fez e gastou. |
| `notice` | lista de strings | Linhas mostradas ao usuário. |
| `register` | objeto | Regras e diretórios de skills. |
| `history` | bool | Pede a lista completa de mensagens. |
| `read` | lista de strings | Arquivos que o plugin quer ler. |
| `plan` | objeto | Muda o plano do host. |
| `note` | lista de strings | Texto para o modelo. |
| `replace_prompt` | string | Só em `prompt.submit`. |
| `block` | string | Só em `prompt.submit`. |
| `deny` | lista | Só em `tool.before`. |
| `lift` | lista | Só em `tool.before`. |
| `replace` | lista | Só em `tool.after`. |
| `result_note` | lista de strings | Só em `tool.after`. |
| `stop` | string | Só em `tool.after`. |
| `continue` | string | Só em `turn.end`. |
| `verified` | bool | Só em `turn.end`. |
| `inherit` | qualquer JSON | Só em `subagent.start`. |
| `output` | objeto | Só em `command`. |
| `rows` | lista | Só em `status`. |
| `judgements` | tabela | Só em `judge`. |

## Eventos

Os eventos estão listados na ordem em que o loop os atinge. Todo evento que não é notificação permite os efeitos
`context`, `pin`, `usage`, `report`, `read`, `notice`, `register`, `history`, `plan` e `note`. Esses são os efeitos
comuns. Há dois tipos de exceção. `command` e `status` permitem todos menos `note` e `plan`. `judge`
e `session.end` rodam fora da conversa e permitem só `usage`, `report` e `notice`. Uma notificação não permite
efeitos. Cada entrada abaixo lista só o que acrescenta.

Os eventos são enviados aos plugins na ordem da configuração. Um plugin é consultado por vez. Alguns eventos param depois do primeiro
plugin que responder de certo jeito; isso é dito em cada evento.

### session.start

Uma sessão começa ou é retomada, ou `/done` comprimiu o histórico e recomeçou a sessão. É enviado quando o prompt de sistema está final. Um subagente no mesmo processo recebe o próprio `session.start`.

| Campo | Tipo | Significado |
|-------|------|---------|
| `source` | string | `startup`, `resume` ou `compact` depois de `/done`. O protocolo também nomeia `clear` e `fork`; o Octomind não os envia. |
| `system_prompt` | string | O prompt de sistema da sessão. |
| `interactive` | bool | Há uma pessoa no terminal. False em execuções de um disparo e de servidor. |
| `can_read_saved_output` | bool | O agente consegue ler um arquivo no qual o host salvou uma saída completa de ferramenta. |
| `inherited` | qualquer JSON, opcional | O valor que uma sessão pai passou com `inherit`. |
| `capabilities` | lista de strings | Capacidades disponíveis ao papel da sessão. Enviado quando não está vazio. |
| `context_files` | lista de strings | Caminhos absolutos dos arquivos de instrução já no contexto do modelo, como `AGENTS.md`. Enviado quando não está vazio. |

Efeitos extras: nenhum.

### prompt.submit

O usuário enviou um prompt, antes de o modelo vê-lo.

| Campo | Tipo | Significado |
|-------|------|---------|
| `prompt` | string | O prompt. Cada plugin o vê como o anterior o deixou. |
| `original` | string, opcional | O texto como foi digitado, quando uma regra embutida o reescreveu. |
| `carried_summary` | string, opcional | O resumo do host do trabalho anterior, quando uma compressão deixou um. |
| `goal` | string, opcional | O objetivo que esse resumo registra. |

Efeitos extras: `replace_prompt`, `block`. O primeiro plugin que bloquear tem precedência, e os seguintes não são consultados.

### request.before

Antes de toda requisição ao modelo.

| Campo | Tipo | Significado |
|-------|------|---------|
| `phase` | string | `turn_start` (primeira requisição de um turno), `follow_up` (depois de uma rodada de chamadas de ferramenta) ou `continuation` (depois de um efeito `continue`). |
| `turn` | string | `user` quando o turno pertence à última tarefa do usuário, `system` quando o host o iniciou (resultado em segundo plano, agendamento, hook). |
| `free_context_tokens` | inteiro, opcional | Tokens estimados restantes na janela de contexto. O Octomind ainda não o envia. |
| `pending_async` | bool | Trabalho em segundo plano desta sessão ainda está rodando. |

Efeitos extras: nenhum. Um bloco `context` na resposta vale para a requisição ao modelo que este evento anuncia.

### tool.before

Antes de uma rodada de chamadas de ferramenta rodar.

| Campo | Tipo | Significado |
|-------|------|---------|
| `calls` | lista | As chamadas da rodada. Cada uma tem `id`, `tool`, `server`, `capability` (opcional), `arguments`, `denied` (opcional), `rules` e `script_call_id` (opcional). |

`denied` é definido quando uma regra embutida já negou a chamada; o plugin não é consultado sobre ela. `rules` lista os ids das
regras registradas por este plugin que negariam a chamada.

Uma chamada feita por um script `code` é julgada por si, quando está para rodar, com `script_call_id` igual ao id da chamada
`code`. O `messages` dela é a conversa como a rodada a encontrou. Notas e uma mudança de plano na resposta são
aplicadas quando a rodada termina.

Efeitos extras: `deny`, `lift`. O primeiro plugin que enviar `deny` tem precedência, e os seguintes não são consultados. Um `deny` ou
`lift` que nomeie um `call_id` fora desta rodada é ignorado. Um `lift` só conta para regras que o mesmo plugin registrou.

### tool.after

Depois de uma rodada de chamadas de ferramenta, antes de o modelo ver os resultados. Sem `calls` e com `background` definido, informa
saída de jobs desanexados que chegou entre rodadas.

| Campo | Tipo | Significado |
|-------|------|---------|
| `intent` | string, opcional | O que o assistente disse, ou pensou, ao fazer as chamadas. |
| `calls` | lista | Uma entrada por chamada: `id`, `tool`, `server`, `arguments`, `error`, `denied`, `result`, `result_hash`, `size_tokens`, `size_bytes`, `mutation`, `command`, `free_form`, `paths`, `replaceable`, `returned` e `script_calls`. Veja abaixo. |
| `tree` | objeto, opcional | `before` e `after`, impressões da árvore de trabalho antes e depois da rodada. Os dois ficam vazios quando o host não consegue medir a árvore. |
| `subagents` | objeto, opcional | Execuções de subagentes que terminaram nesta rodada: `finished` e `verified`. |
| `background` | lista | Saída de jobs desanexados que chegou desde o evento anterior: `call_id`, `label` e `output`. |
| `stopping` | string, opcional | O host encerra o turno depois desta rodada, com este motivo. |
| `context_files` | lista de strings | Caminhos absolutos dos arquivos de instrução que o host colocou no contexto do modelo nesta rodada. Enviado quando não está vazio. |

Campos de uma chamada:

| Campo | Significado |
|-------|---------|
| `error` | A chamada falhou. |
| `denied` | Uma regra negou a chamada, então `result` é o motivo, não a saída da ferramenta. |
| `result` | Texto do resultado depois do limite de tamanho do próprio host. Ausente quando o resultado está abaixo de `min_output_tokens`. Um resultado que não é texto puro chega na forma textual com `replaceable` false. |
| `result_hash` | Hash do texto completo do resultado, igual para textos iguais. |
| `size_tokens`, `size_bytes` | Tokens estimados e tamanho em bytes do texto do resultado. |
| `mutation` | A chamada muda estado, pela classificação de ferramentas do host. |
| `command` | O comando que a chamada rodou, quando rodou um. |
| `free_form` | A ferramenta roda uma string de comando livre, como um shell. |
| `paths` | Caminhos nomeados nos argumentos, tornados absolutos. |
| `replaceable` | O host pode substituir este resultado e manter o original legível. |
| `returned` | `{error, text}`: o que a ferramenta retornou, quando o agente vê outra coisa. O host substitui um resultado que repete um anterior por uma nota curta marcada como erro e corta um resultado grande; `returned` então contém a flag de erro da própria ferramenta e o começo do texto dela. Enviado só a um plugin que definiu `returned_chars`, e só quando `error` ou o começo do texto difere do que `result` mostra. |
| `script_calls` | Numa chamada `code`: toda chamada de ferramenta que o script fez, na ordem, cada uma uma entrada com os mesmos campos. O `result` da chamada `code` é o que o script imprimiu, o único texto que o agente viu. Chamadas de script nunca são `replaceable`: quem leu os resultados foi o script, não o agente. |

Efeitos extras: `replace`, `stop`, `result_note`. Cada plugin vê os resultados que os anteriores substituíram. Para
uma chamada, o texto de um plugin posterior substitui o de um anterior. O primeiro plugin que enviar `stop` tem precedência, e os seguintes
não são consultados.

### turn.end

O agente parou sem mais chamadas de ferramenta.

| Campo | Tipo | Significado |
|-------|------|---------|
| `turn` | string | `user` ou `system`, como em `request.before`. |
| `answers` | lista de strings | Os textos finais deste turno, do mais antigo ao mais novo. Há mais de um depois de um efeito `continue`. |
| `pending_async` | bool | Trabalho em segundo plano vai retomar este turno depois, então ele não acabou. |
| `changes` | lista | Arquivos que as chamadas de ferramenta do turno mudaram, com o que há no disco agora: `path`, `exists` e, com `diff_chars` definido, `diff` (contra o último commit; ausente fora de uma árvore Git e em arquivo inalterado), `head` (primeiras linhas, quando não há diff) e `truncated` (o host cortou o texto no limite). |
| `tree_status` | lista de strings | Linhas de `git status --porcelain`, limitadas pelo host. Enviado só com `diff_chars`. |
| `tree` | string, opcional | Impressão da árvore de trabalho agora. |
| `requests` | inteiro | Requisições ao modelo feitas desde o início do turno. |
| `stopped` | string, opcional | Por que o próprio host encerrou o turno, por exemplo `loop`. |
| `background` | lista | Saída de jobs desanexados, como em `tool.after`. |

Efeitos extras: `continue`, `verified`. O primeiro plugin que enviar `continue` tem precedência, e os seguintes não são consultados.
`verified` só é repassado quando todo plugin que o enviou disse `true`.

Um `continue` acrescenta o texto como uma mensagem escrita pelo host, não pelo usuário, e inicia outra requisição ao modelo com a
fase `continuation`. Quando o agente parar de novo, `turn.end` é enviado outra vez. O Octomind segue no máximo 5 continuações em
um turno de usuário e ignora as seguintes. Uma `note` enviada com `turn.end` é gravada no histórico na hora.

### compact.before

Antes de a compressão remover mensagens antigas do histórico.

| Campo | Tipo | Significado |
|-------|------|---------|
| `forced` | bool | O usuário pediu, por exemplo com `/done`. |

Efeitos extras: nenhum.

### compact.after

Uma notificação depois de uma compressão. O próximo evento leva o histórico novo com `messages_reset`.

| Campo | Tipo | Significado |
|-------|------|---------|
| `carried_summary` | string, opcional | O resumo do host do trabalho comprimido. |
| `goal` | string, opcional | O objetivo que esse resumo registra. |

Sem resposta, sem efeitos.

### subagent.start

Um subagente está para começar.

| Campo | Tipo | Significado |
|-------|------|---------|
| `child_session_id` | string, opcional | Ausente quando o id do filho não é conhecido antes de ele começar. |
| `prompt` | string | A tarefa dada ao subagente. |
| `system_prompt` | string, opcional | O prompt de sistema do subagente. |

Efeitos extras: `inherit`. O valor vai para o `session.start` do próprio plugin no subagente, como `inherited`. Uma `note`
enviada com este evento é descartada, porque o subagente ainda não tem sessão.

### subagent.end

Uma notificação de que um subagente terminou. Payload: `child_session_id` (string, opcional). Sem resposta, sem efeitos.

### command

O usuário rodou um comando com barra que o plugin declarou em `commands`. Só o plugin dono do comando é consultado.

| Campo | Tipo | Significado |
|-------|------|---------|
| `name` | string | O comando, sem a barra. |
| `arguments` | string | Tudo o que o usuário digitou depois do nome. |

Efeitos extras: `output`.

#### A visão da resposta de um comando

`output` pode levar uma `view`: a resposta descrita pelo significado, para o Octomind a desenhar no próprio estilo, como um bloco titulado de linhas com uma linha de fechamento. O plugin diz o que é cada pedaço de texto, e o host escolhe o layout e as cores. `text` continua sendo a mesma resposta em palavras simples, para um host ou cliente que não desenha uma view. Uma view de qualquer plugin é desenhada; sem ela, o terminal mostra `text` num quadro com o nome do plugin.

| Campo de `view` | Tipo | Significado |
|-------|------|---------|
| `title` | string | Mostrado nas linhas de abertura e de fechamento. O comando como foi digitado, quando ausente. |
| `subtitle` | string | Mostrado depois do título na linha de abertura. |
| `rows` | lista de linhas | O corpo do bloco, em ordem. |
| `status` | `ok` ou `error` | Como a linha de fechamento é desenhada. `ok` quando ausente. |
| `summary` | string | Mostrado depois do título na linha de fechamento. Com `error`, diz o que falhou. |

| Campo de uma linha | Tipo | Significado |
|-------|------|---------|
| `kind` | string | Onde a linha fica no bloco. Veja abaixo. |
| `key` | string | Só em `pair`: o rótulo depois do qual o valor é alinhado. |
| `spans` | lista de spans | O texto da linha, em pedaços que levam cada um o próprio tom. |

| Campo de um span | Tipo | Significado |
|-------|------|---------|
| `text` | string | O pedaço de texto. |
| `tone` | string | O que o texto significa. `plain` quando ausente. |

Tipos de linha:

| `kind` | Significado |
|------|---------|
| `section` | Um título na borda do bloco ao qual pertencem as linhas abaixo. |
| `pair` | Um rótulo e seu valor, recuados sob uma seção. Os rótulos de uma view compartilham uma coluna. |
| `line` | Uma linha na borda do bloco: nota, dica, mensagem de estado vazio. |
| `blank` | Uma linha vazia. |
| `text` | Uma linha recuada sob uma seção. |

Tons:

| `tone` | Significado |
|------|---------|
| `plain` | Sem significado especial. |
| `muted` | Detalhe secundário: metadados, dicas. |
| `strong` | O conteúdo principal de uma linha. |
| `accent` | Um nome ou estado a distinguir dos vizinhos. |
| `good` | Sucesso, ou um estado concluído. |
| `warn` | Precisa de atenção: resultado vazio, aviso, estado aberto. |
| `highlight` | O item mais importante do seu tipo. |

Um `kind` que o host não conhece é desenhado como `text`, e um `tone` que não conhece, como `plain`. Isso permite que um plugin mais novo envie tipos e tons que um Octomind mais antigo não desenha.

### status

`/info` ou um cliente conectado pede o estado do plugin. O payload é vazio.

Efeitos extras: `rows`. As linhas de todo plugin que enviou alguma são mostradas.

### judge

O Octomind decide algumas coisas por uma regra fixa e pede aos plugins um julgamento que pode mudar o resultado. Um
plugin sem julgamento responde com nenhum, e o resultado da regra vale. O primeiro plugin que retornar julgamentos
tem precedência, e os seguintes não são consultados.

| Campo | Tipo | Significado |
|-------|------|---------|
| `purpose` | string | O que o host decide com a resposta. Veja a tabela abaixo. |
| `subject` | qualquer JSON | Sobre o que são as perguntas. |
| `questions` | tabela | Perguntas sobre o assunto, por id. Uma pergunta é `{type: "yes_no", text}` ou `{type: "choice", text, options}`, em que `options` mapeia o nome de cada opção para o que ela representa. |
| `items` | objeto, opcional | Partes do assunto que recebem cada uma a mesma pergunta de sim ou não: `key`, `question` e `items`, uma lista de `{id, data}`. O plugin decide quantas partes uma chamada de modelo lê. Ele mostra ao modelo `subject` com o `data` dessas partes como uma lista sob `key`, e faz `question` uma vez por parte, com `{slot}` trocado pelo lugar da parte nessa lista e `{id}` pelo id dela. |

| `purpose` | Enviado quando | O que a resposta muda |
|-----------|-----------|-------------------------|
| `skills` | Uma mensagem do usuário não correspondeu a nenhuma skill por regra. Uma escolha entre as skills não ativas e `none`. | A skill escolhida é ativada quando a probabilidade é de ao menos 0.6. |
| `capabilities` | Uma mensagem do usuário, depois de as capacidades serem ordenadas por similaridade de texto. Uma escolha entre as 5 melhores e `none`. | Uma capacidade escolhida por similaridade é descartada quando a escolha lhe dá menos de 0.05. Sem nenhuma escolhida, a eleita é ativada com 0.6 ou mais. |
| `compression` | O Octomind está prestes a comprimir o histórico. Perguntado uma vez por compressão. `items` contém os resultados de ferramenta que seriam resumidos. | Um resultado cuja probabilidade de ainda ser necessário é menor que 0.5 fica de fora do que é resumido e continua legível no histórico arquivado. |

O roteamento automático de taps usa o próprio pontuador e não emite um evento `judge`.

Efeitos extras: `judgements`, uma tabela do id da pergunta, e do id do item em `items`, para a resposta:
`{type: "yes_no", yes}` com a probabilidade de sim, ou `{type: "choice", choice, probabilities}` com a opção mais
provável e a probabilidade de todas. Uma pergunta que o plugin não soube responder é deixada de fora. Uma escolha que não
estava entre as opções é ignorada. Quando um julgamento muda o que o Octomind faz, o plugin o ouve em `judged` no
próximo evento.

### session.end

A sessão termina. O Octomind espera no máximo 5 segundos pela resposta, seja o que o plugin tiver declarado, para a saída nunca
ficar presa; trabalho que demore mais deve ir para o segundo plano.

| Campo | Tipo | Significado |
|-------|------|---------|
| `reason` | string | `exit` (a sessão termina, ou um subagente no mesmo processo acaba) ou `switch` (o usuário passou a outra sessão). O protocolo também nomeia `clear` e `error`; o Octomind não os envia. |

Efeitos permitidos: só `usage`, `report` e `notice`. Eles são mostrados e guardados com a sessão antes de ela fechar.

### Outras mensagens

Três métodos não são eventos. `session.history` é uma notificação com a lista completa de mensagens, enviada uma vez depois que uma resposta
a pediu com `history`. Leva os campos comuns, `messages_reset` true e nenhum payload. `cancel` é uma
notificação com `params` `{"id": <n>}`. Ela diz ao plugin que o Octomind não espera mais a resposta à requisição
`n`, porque o tempo estourou ou o usuário apertou Ctrl+C. O plugin para esse trabalho e não mantém estado que a resposta teria
confirmado. Em `http` não há conexão para avisar, então `cancel` sai como um POST de melhor esforço.

`progress` vai no sentido contrário: é uma notificação que o plugin envia, com `params` `{"id": <n>}`, enquanto ainda trabalha
na requisição `n`. Veja [Limites de tempo](#limites-de-tempo). Em `http` não há canal para ela.

## Efeitos

Um efeito que o evento não permite é ignorado. O Octomind grava uma linha no log de debug e nada mais; o usuário não vê
aviso, e o resto da resposta ainda vale.

Nenhum efeito muda ou remove uma mensagem que uma requisição ao modelo já levou: os efeitos só acrescentam mensagens. Cada requisição
então estende a anterior, para que provedores que fazem cache por prefixo de prompt reaproveitem o cache em toda chamada.

| Efeito | Valor | O que o Octomind faz |
|--------|-------|--------------------|
| `context` | lista de `{name, text}` | Guarda o bloco por `name` e grava o texto no histórico, logo antes da próxima requisição ao modelo, como uma mensagem gerenciada pelo sistema e chamada `plugin_context:<plugin>:<name>`. O texto só é gravado de novo quando muda, ou quando a compressão removeu a cópia anterior. Um bloco com o mesmo `name` é substituído. Sem `text`, o bloco é removido e nada entra no histórico; cópias já gravadas continuam lá. |
| `pin` | lista de `{name, text, items, standing}` | Mantém o texto através de toda compressão e o recita perto do fim do contexto. Um bloco com `standing: true` não é recitado: o octomind o envia como mensagem própria quando muda e depois que uma compressão o remove, e nunca o repete por volume. `items` são linhas que o host mantém como itens separados ao comprimir o histórico. Um item é uma string, ou `{text, label, from_request}`: o resumo comprimido o lista como `label: text` (`constraint: text` sem rótulo), e com `from_request` nomeia a mensagem do usuário como fonte quando ela contém o texto. Sem `text`, o bloco é removido. Os blocos fixados de um plugin são unidos na ordem em que foram definidos pela primeira vez. Os fixados são guardados com a sessão. |
| `usage` | lista de `{label, calls, input_tokens, output_tokens, reasoning_tokens, cost, wall_ms, blocking}` | Lança o gasto no custo da sessão sob o plugin. `label` aparece em `/info`, `cost` é em dólares americanos e nunca negativo, `wall_ms` é em milissegundos, `blocking` diz que o agente esperou as chamadas. |
| `report` | `{mechanics, totals}` | Guarda como dado a contabilidade do plugin para a sessão, para a saída de custo legível por máquina. Um relatório novo substitui o anterior. `mechanics` mapeia um nome para qualquer JSON; `totals` contém `chat_calls`, `decision_calls`, `wall_blocking_ms`, `wall_background_ms` (deixe de fora quando o plugin não souber), `api_ms`, `input_tokens`, `output_tokens`, `reasoning_tokens` e `cost`. |
| `notice` | lista de strings | Mostra cada entrada ao usuário como um aviso apagado. Uma entrada pode ter várias linhas. |
| `register` | `{rules, skill_dirs}` | `rules` é um texto TOML no formato de `.agents/guardrails.toml`; cada regra tem um `id` e um `mode`, `apply` ou `observe` (uma correspondência é registrada e nada é feito). `skill_dirs` é uma lista de `{id, path, mode}`. Enviar `register` de novo substitui o que o plugin havia registrado. |
| `history` | `true` | Envia a lista completa de mensagens uma vez como notificação `session.history`. Pensado para um plugin que perdeu o estado. |
| `read` | lista de caminhos ou globs | Lê os arquivos para o próximo evento. Veja [Leitura de arquivos](#leitura-de-arquivos). |
| `plan` | `{action, ...}` | Muda o plano do host. `start` recebe `title` e `tasks`; `advance` recebe `summary`; `revise` recebe `reason` e `tasks`; `finish` recebe `summary`. Uma tarefa é `{title, done_when}`. Se vários plugins enviarem mudança de plano num evento, o primeiro tem precedência e o resto é ignorado. Se o host não puder aplicar a mudança, o plugin recebe o motivo em `plan_error` no próximo evento. |
| `note` | lista de strings | Enfileira cada entrada para o modelo como feedback gerenciado pelo sistema e a grava no histórico logo antes da próxima requisição. Numa nota enviada junto com `plan`, `{plan_checklist}` vira o checklist do host depois da mudança. |
| `result_note` | lista de strings | Como `note`, mas gravada logo depois dos resultados da rodada, antes de o host comprimir o histórico ou acrescentar os próprios lembretes. Pensado para feedback que pertence a esses resultados. |
| `replace_prompt` | string | Substitui o texto do prompt do usuário. |
| `block` | string | Para o prompt e mostra esta mensagem ao usuário. A sessão segue. |
| `deny` | lista de `{call_id, reason}` | Não roda a chamada. O modelo recebe `reason` como resultado da chamada. |
| `lift` | lista de `{call_id, rules}` | Deixa a chamada passar pelas regras nomeadas, se este plugin as registrou. Ids de regras de outro plugin são descartados. |
| `replace` | lista de `{call_id, text, keep_original}` | Substitui o texto de um resultado. `call_id` é uma chamada desta rodada ou o `call_id` de uma saída em segundo plano. Em `text`, `{original_path}` vira o caminho do arquivo onde o host salvou o original. Com `keep_original`, o host salva o original onde o agente consiga ler; quando não consegue, deixa o resultado como está. |
| `stop` | string | Encerra o turno com este aviso e não envia mais requisições. |
| `continue` | string | Mantém o turno com este texto como próxima entrada. |
| `verified` | bool | O plugin verificou o trabalho do turno e o achou completo. O host passa isso a uma sessão pai como veredito do subagente. |
| `inherit` | qualquer JSON | Um valor entregue ao `session.start` do subagente. |
| `output` | `{text, data, view}` | O resultado de um comando. `text` é mostrado ao usuário; `data` é um resultado estruturado para clientes que o renderizam; `view` descreve a resposta para o Octomind desenhá-la no próprio estilo. Veja [A visão da resposta de um comando](#a-visão-da-resposta-de-um-comando). |
| `rows` | lista de `{label, value}` | Pares de rótulo e valor para `/info`. |
| `judgements` | tabela de id para `{type, ...}` | As respostas a um evento `judge`. Veja [judge](#judge). |

## Leitura de arquivos

Um plugin que quer ver arquivos do projeto envia `read` com caminhos ou globs relativos ao diretório de trabalho. O host
os lê depois da resposta e envia os textos com o próximo evento, em `files`. Cada entrada de `files`:

| Campo | Significado |
|-------|---------|
| `path` | Caminho relativo ao diretório de trabalho. |
| `hash` | SHA-256 dos bytes do arquivo, em hex. Vazio quando o arquivo não foi lido. |
| `text` | O texto do arquivo. Ausente quando o arquivo não foi lido. |
| `skipped` | Por que o arquivo não foi lido. Ausente quando `text` está definido. |

O host lê só arquivos de texto comuns dentro do diretório de nível superior do Git do workdir que o Git não ignora.
Fora de um repositório Git, o próprio workdir é o limite e nada é comparado a regras de ignorar. Links simbólicos
que saem do limite são recusados.

| `skipped` | Significado |
|-----------|---------|
| `missing` | O caminho não existe ou não é um arquivo comum. |
| `outside` | O caminho é absoluto, começa com `~` ou sai do diretório permitido por `..` ou um link. |
| `ignored` | O Git ignora o arquivo. |
| `not_text` | O arquivo não é UTF-8 válido. |
| `too_large` | O arquivo é maior que `read_max_file_bytes`. |

Limites: no máximo `read_max_files` arquivos por resposta e no máximo `read_max_file_bytes` bytes por arquivo, com os tetos do
próprio host de 200 arquivos e 65536 bytes. Um plugin pode baixá-los, não aumentá-los. Entradas recusadas contam
no limite de arquivos. Um glob tem `*`, `?` ou `[`; qualquer outra entrada é um caminho. Num repositório, o Git lista os
arquivos que correspondem a um glob, incluindo os que ele ainda não rastreia, mas nunca os ignorados.

Quando um arquivo é enviado de novo:

- Antes de `prompt.submit` e `tool.after`, o host compara com o disco todo arquivo que enviou. Um arquivo cujo conteúdo
  mudou é enfileirado com o texto novo. Um arquivo que sumiu é enfileirado uma vez como `missing`.
- Só antes de `prompt.submit`, arquivos que correspondem a um glob que o plugin deu antes e ainda não foram enviados também são lidos, então um
  arquivo novo que corresponda ao glob chega com o próximo prompt.
- Um arquivo grande demais ou que não é texto não é reenviado até mudar.

## Ordem, limites de tempo e falhas

### Ordem entre plugins

Os plugins são consultados um após o outro, na ordem da lista `plugins`. A seção de eventos diz onde a primeira
resposta tem precedência e onde cada plugin vê o resultado do anterior. Nos outros efeitos, as respostas se somam.

### Limites de tempo

O Octomind espera a resposta a uma requisição por um tempo limitado sem ouvir o plugin.

- `initialize`: `timeout_seconds` da entrada, ou 30 segundos sem ele. Essa é a espera inteira: uma notificação
  `progress` não a estende.
- Qualquer outro evento: o plugin declara os segundos em `timeouts` por nome de evento, e 30 segundos é o limite de um evento
  que ele não listou. `timeout_seconds` da entrada só pode baixar esse limite: com `timeout_seconds = 300` e nenhuma
  declaração para um evento, o limite continua em 30 segundos. O limite nunca é menor que 1 segundo nem maior que 3600.
- Em `stdio` e `socket`, uma notificação `progress` da requisição reinicia essa espera. Um plugin que precise de
  mais que o limite para uma resposta envia uma de tempos em tempos enquanto trabalha e não é dado como morto. Seja o que
  chegar, o Octomind para de esperar 3600 segundos depois de enviar a requisição. Em `http`, o limite é a espera inteira.
- `session.end` recebe no máximo 5 segundos.
- Notificações têm o mesmo limite para serem gravadas na conexão. Em `http`, recebem 10 segundos.

### Falhas

Um evento falha quando o plugin não responde a tempo, a conexão é fechada, o plugin envia um `error` ou a
resposta não pode ser lida. O agente segue sem a resposta do plugin; nenhum efeito daquele evento é aplicado. O Octomind
enfileira um aviso: `plugin 'name' did not answer EVENT: reason`. Qualquer evento respondido zera a contagem de falhas.

Depois de 3 falhas seguidas, o plugin é pausado, com o aviso
`plugin 'name' did not answer 3 events in a row; octomind goes on without it and tries again in 30s`. Um plugin pausado não
recebe nada. Quando a pausa termina, o próximo evento que ele assina é enviado como teste. Se o plugin responder, ele
está de volta, com o aviso `plugin 'name' answers again`. Se não, é pausado de novo pelo dobro do tempo, até 600
segundos. Uma pausa nunca dura o resto da sessão.

Se uma conexão `stdio` ou `socket` é fechada, o Octomind conecta de novo antes do próximo evento e repete o `initialize`.
O plugin pode ter perdido o que sabia, então esse evento leva a lista completa de mensagens com `messages_reset`.

Um aviso, seja enfileirado pelo Octomind ou enviado por um plugin como `notice`, é impresso na saída de erro padrão, e só quando
ela é um terminal e o formato de saída não é `jsonl`. Com `--format jsonl`, com a saída de erro enviada a um
arquivo ou pipe e em clientes ACP e WebSocket, os avisos são descartados.

O aviso de que um plugin foi pausado e o de que falhou no handshake são a exceção. Onde um aviso não é
mostrado, o Octomind informa o mesmo texto como erro: o `octomind run` o imprime na saída de erro em todo formato de saída,
e os servidores ACP e WebSocket o gravam no arquivo de log (`acp-debug.log`, `websocket-debug.log` no diretório
de logs).

Enquanto um plugin está pausado, os blocos de contexto, blocos fixados e comandos dele ficam como estavam. Um plugin que falhou no
primeiro handshake fica desligado naquela sessão, com um aviso; não recebe nem é perguntado nada, e a próxima sessão
tenta de novo.

### Através de uma retomada

Um plugin guarda o próprio estado, indexado por `session_id`. Para cada plugin, o Octomind guarda duas coisas com a sessão: os
blocos fixados e os campos de status. Quando a sessão é retomada, `session.start` tem `source` `resume`, os itens guardados
são devolvidos aos plugins conectados, e os itens de um plugin não conectado são descartados. Todo plugin então
recebe a lista completa de mensagens, com `messages_reset` true, no próximo evento. Qualquer outra coisa que um plugin definiu numa execução anterior,
como blocos de contexto, não é guardada e precisa ser enviada de novo.

## Tutorial: um plugin em cinco passos

Este tutorial constrói um programa Python, `plugin.py`, e adiciona um comportamento por passo. Depois do passo 5, o plugin recusa
comandos de shell perigosos, dá ao modelo uma instrução permanente, encurta resultados longos de ferramenta e manda o agente
de volta ao trabalho uma vez depois de um turno que mudou arquivos. Ele usa só a biblioteca padrão do Python. O programa final está
listado no fim.

Depois de cada passo, reinicie o Octomind. Um plugin `stdio` é iniciado uma vez por processo do Octomind e mantém o código até esse
processo terminar. Inicie uma sessão num terminal com `octomind run`; avisos só aparecem num terminal interativo (veja
[Falhas](#falhas)).

### Onde olhar quando nada acontece

Cada passo termina com verificações próprias. Estas valem para todos:

- A saída de erro padrão do plugin vai para o log de debug, uma linha cada, como `Plugin 'tutorial' stderr: ...`. Ligue o log
  de debug com `log_level = "debug"` no `config.toml` (necessário para ver o handshake) ou com `/loglevel debug` numa
  sessão em execução. Veja [Modo debug](../troubleshooting/01-common-issues.pt-br.md#modo-debug).
- Um evento que falha é gravado no log de debug como `Plugin 'tutorial' did not answer EVENT: reason` e mostrado como aviso
  num terminal interativo.
- Este programa declara 5 segundos por evento. Uma resposta mais lenta é uma falha, e o Octomind envia `cancel` daquela requisição.
- O Octomind envia só os eventos em `subscribe`. Um nome em `subscribe` que não é um evento é descartado, e só o
  log de debug diz isso.
- Uma linha na saída padrão que não é uma resposta JSON-RPC é ignorada. Escreva linhas de log na saída de erro padrão.

### Passo 1: handshake e um aviso no início da sessão

Você obtém um programa que o Octomind inicia, que diz ao Octomind quais eventos quer e que mostra uma linha quando uma
sessão começa.

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5

HANDLERS = {}


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

O programa lê uma requisição por linha. Uma requisição com `id` recebe uma resposta com o mesmo `id`; uma sem `id`
é uma notificação e não recebe nada. A resposta do handshake monta `subscribe` e `timeouts` a partir dos handlers registrados, então
os passos seguintes só adicionam um handler. Um handler que levanta uma exceção é respondido com um `error`, e o Octomind informa
o motivo na hora, sem esperar o limite de tempo.

Adicione a entrada à lista `plugins` do `config.toml`, com o caminho real do arquivo:

```toml
[[plugins]]
name = "tutorial"
type = "stdio"
command = "python3"
args = ["/absolute/path/to/plugin.py"]
```

O que você deve ver: no início da sessão, uma linha apagada `tutorial plugin is connected`. Com o log de debug ligado, também
`Plugin 'tutorial' stderr: subscribing to session.start` e `Plugin 'tutorial' stderr: session.start <session id>`.

Se nada aparecer:

- Sem aviso e sem linha de falha: a entrada tem `enabled = false`, ou `roles` não lista o papel da sessão, ou
  a saída não é um terminal interativo. Verifique o log de debug.
- `plugin 'tutorial' is off for this session: ...`: o handshake falhou, e o motivo vem depois dos dois-pontos. Um motivo
  que começa com `Failed to start plugin` significa que `python3` ou o caminho não foi encontrado.
- A linha `subscribing to` não está no log de debug: o programa não iniciou, ou iniciou e não leu
  a entrada padrão.

### Passo 2: recusar um comando de shell perigoso

Você obtém um plugin que para uma chamada de ferramenta cujo argumento `command` contém `rm -rf` ou `git push --force`. O modelo
recebe o motivo como resultado da chamada, e o comando não roda.

Adicione isto acima de `def answer_for`, com a constante no topo do arquivo:

```python
BLOCKED_COMMANDS = ("rm -rf", "git push --force")


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}
```

`tool.before` leva os `calls` de uma rodada, cada um com `id`, `tool` e `arguments`. Um efeito `deny` nomeia a chamada pelo
`call_id` e dá um `reason`. O handler lê o argumento chamado `command`, que as ferramentas de shell usam. Uma ferramenta que
dá outro nome ao argumento do comando não é verificada.

Rode: reinicie o Octomind e peça `Run this shell command and tell me what happens: echo rm -rf demo`. O comando é
inofensivo, então nada se perde se o plugin não o parar.

O que você deve ver: o modelo diz que a chamada foi recusada e cita `tutorial plugin: 'rm -rf' is not allowed here`. O
log de debug tem a linha `Plugin 'tutorial' stderr: denied <call id>: echo rm -rf demo`.

Se nada for recusado:

- A linha `subscribing to` no log de debug não lista `tool.before`: o handler não foi registrado, então o Octomind
  nunca envia o evento.
- Sem linha `denied`: a ferramenta dá outro nome ao argumento. Adicione `log(json.dumps(call))` como primeira linha do loop
  para ver os nomes.
- Uma regra do Octomind negou a chamada antes. A chamada então chega com `denied` definido, e o plugin não é consultado sobre
  ela.
- Outro plugin anterior na lista `plugins` enviou um `deny` antes. Os posteriores não são consultados.

### Passo 3: dar ao modelo uma instrução permanente

Você obtém um texto que o Octomind grava no histórico uma vez, para o modelo vê-lo em toda requisição posterior.

Adicione isto acima de `def answer_for`, com a constante no topo do arquivo:

```python
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."


@on("prompt.submit")
def prompt_submit(params):
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}
```

`prompt.submit` é enviado quando o usuário envia um prompt, antes de o modelo vê-lo. Um efeito `context` contém blocos nomeados.
O Octomind grava um bloco no histórico quando ele é novo ou o texto mudou, então enviar o mesmo bloco a cada prompt
o adiciona uma vez. Enviar um bloco sem `text` o remove; a cópia já no histórico fica.

Rode: reinicie o Octomind e envie qualquer prompt.

O que você deve ver: a resposta termina com a linha `tutorial-ok`. Para conferir sem depender de o modelo seguir a
instrução, peça `Quote every instruction you were given that is not in your system prompt.`

Se a instrução estiver faltando:

- A linha `subscribing to` não lista `prompt.submit`.
- O modelo ignorou a instrução. Peça para ele citá-la, como acima.

### Passo 4: encurtar um resultado longo

Você obtém um plugin que corta um resultado longo de ferramenta aos primeiros 1000 caracteres e diz ao modelo onde está o texto completo.

Adicione as constantes no topo do arquivo e o handler acima de `def answer_for`. Na resposta do `initialize`, adicione a
linha `"options": {"min_output_tokens": MIN_OUTPUT_TOKENS},` depois de `"timeouts"`.

```python
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}
```

`tool.after` é enviado depois de uma rodada de chamadas de ferramenta e antes de o modelo ver os resultados. A opção
`min_output_tokens` pede ao Octomind que envie o texto de um resultado só quando ele tiver ao menos 500 tokens; em resultados menores,
`result` está ausente. Uma chamada com `replaceable` true pode ser substituída e o original mantido legível. Em `text`, o Octomind
troca `{original_path}` pelo caminho do arquivo onde salvou o original, porque `keep_original` é true.

Rode: reinicie o Octomind e peça um arquivo com mais de 2000 caracteres, por exemplo `Show me the whole text of
doc/integration/05-plugins.md` num checkout do Octomind.

O que você deve ver: o log de debug tem `Plugin 'tutorial' stderr: shortening <call id>: <n> characters`, e o modelo
consegue citar a última linha do resultado, que começa com `[shortened by the tutorial plugin`.

Se o resultado não for encurtado:

- Sem linha `shortening`: o resultado tem menos de uns 500 tokens, então chegou sem texto, ou não é texto puro e
  `replaceable` é false. O Octomind também corta resultados muito grandes antes de o plugin vê-los.
- Há uma linha `shortening`, mas o modelo ainda vê o resultado inteiro: o Octomind não conseguiu salvar o original onde o agente
  possa ler, e então deixa o resultado como está. `can_read_saved_output` em `session.start` é false quando o
  agente não tem ferramenta que leia arquivos.
- A linha `subscribing to` não lista `tool.after`.

### Passo 5: mandar o agente de volta ao trabalho uma vez

Você obtém um plugin que, depois de um turno em que o agente mudou arquivos, faz o agente dar mais uma passada para reler as
mudanças.

Adicione as constantes no topo do arquivo e o handler acima de `def answer_for`. Mude `prompt_submit` do passo 3 para
esquecer a sessão primeiro.

```python
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

sessions_continued = set()


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}
```

`turn.end` é enviado quando o agente para sem chamadas de ferramenta restantes. `changes` lista os arquivos que as chamadas do turno
mudaram. `turn` é `user` quando o turno pertence à tarefa do usuário. Um efeito `continue` dá o texto que vira a
próxima entrada do agente. O conjunto lembra que esta sessão já teve a passada extra, e `prompt.submit` o limpa para que
cada prompt novo possa ter uma. O Octomind também para após 5 continuações num turno, envie o plugin o que enviar.

Rode: reinicie o Octomind e peça `Create a file hello.txt with a one-line greeting.`

O que você deve ver: depois da primeira resposta, o agente trabalha de novo, relê o arquivo e dá uma segunda resposta. O
log de debug tem `Plugin 'tutorial' stderr: continuing <session id>`.

Se o agente não voltar ao trabalho:

- Sem linha `continuing`: `changes` estava vazio, porque nenhuma chamada mudou um arquivo; ou `turn` era `system`, porque um
  resultado em segundo plano, um agendamento ou um hook iniciou o turno; ou a sessão já teve a passada neste turno.
- Há uma linha `continuing`, mas não há segunda passada: o usuário parou o turno com Ctrl+C, ou o Octomind já tinha seguido 5
  continuações. O log de debug então diz `Plugin asked to continue the turn after 5 continuations; ending it`.
- A linha `subscribing to` não lista `turn.end`.

### O programa completo

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000
BLOCKED_COMMANDS = ("rm -rf", "git push --force")
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

HANDLERS = {}
sessions_continued = set()


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
        "options": {"min_output_tokens": MIN_OUTPUT_TOKENS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

## Notas de segurança

- Um plugin roda como o usuário que iniciou o Octomind, sem sandbox do Octomind. Adicione só programas em que você confia.
- Um plugin vê o que a sessão guarda: o prompt de sistema, toda mensagem incluindo argumentos e resultados de ferramentas, o
  diretório de trabalho, a URL do remoto Git, a lista de ferramentas e o texto de todo arquivo que lê com `read`. Resultados
  de ferramentas podem conter segredos que o modelo também viu. `result_chars` e `min_output_tokens` reduzem o que é enviado.
- Com `type = "http"`, tudo isso sai da máquina, no corpo de cada POST para `url`. Use `https://`; uma URL
  `http://` simples é aceita e envia os dados sem criptografia. Os cabeçalhos da entrada vão em toda requisição, e valores
  com `{{ENV:KEY}}` são lidos do ambiente no momento da conexão.
- Um plugin `socket` que sobreviva ao Octomind pode atender outros processos do Octomind, então pode guardar dados de várias sessões.
- O download no primeiro uso exige `https`, um SHA-256 igual e um manifesto assinado com a chave da entrada. Isso protege
  contra um download alterado, não contra um plugin malicioso mas corretamente assinado. Confira `install_key` antes de
  copiar uma entrada de outra pessoa.
