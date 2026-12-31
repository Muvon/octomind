# Servidor WebSocket para sessões remotas de agentes de IA

Use o servidor WebSocket do Octomind para rodar sessões remotas de agentes de IA por clientes web, bots e automações
via quadros JSON. Este guia cobre a configuração do servidor, exemplos de clientes e solução de problemas.

## Início rápido

```bash
# Start server
octomind server --host 127.0.0.1 --port 8080

# Connect with websocat
websocat ws://127.0.0.1:8080
```

Ao conectar, o servidor envia um quadro `status` de boas-vindas. Crie ou retome sua sessão, espere o status da sessão e então
envie um prompt. No `websocat`, digite estes objetos JSON em linhas separadas:

```json
{"type":"session","request_id":"create-1","session_id":"my-session"}
```

Depois de `Session created: my-session` ou `Session resumed: my-session`:

```json
{"type":"message","request_id":"message-1","session_id":"my-session","content":"Explain src/main.rs"}
```

Um quadro `session` prepara a sessão e inicia a tarefa em segundo plano que entrega os resultados agendados e delegados.
`message` e `command` também podem carregar direto uma sessão existente, mas nunca criam uma que não existe.

## Iniciar o servidor

```bash
octomind server --host 127.0.0.1 --port 8080 --sandbox
```

| Flag | Padrão | Descrição |
|------|---------|-------------|
| `TAG` | `default` (`assistant`) | Nome do agente (por exemplo, `developer`) ou de um papel local |
| `--host` | `127.0.0.1` | Endereço de escuta |
| `--port`, `-p` | `8080` | Porta. `0` escolhe uma porta livre; a linha de inicialização `WebSocket server started on ws://<addr>` mostra o endereço usado |
| `--sandbox` | configuração `sandbox` (`false`) | Restringe a escrita no sistema de arquivos ao diretório de trabalho atual e a alguns outros caminhos, como `~/.local/share`, `~/.npm` e pastas temporárias |
| `--allow-origin` | nenhum | Origem de navegador autorizada a conectar. Pode repetir |

| Ambiente | Descrição |
|-------------|-------------|
| `OCTOMIND_SERVER_TOKEN` | Segredo compartilhado que todo handshake precisa apresentar como `Authorization: Bearer <token>`; sem definir = sem autenticação. Só por ambiente, então nunca aparece no `ps` |
| `OCTOMIND_MEDIA_ROOT` | De onde os anexos de `message` são lidos (padrão `/home/octo/.octomind/media`) |

No Unix, confirme que o processo em execução é o Octomind 0.80.2 ou mais novo; versões antigas podem encerrar com SIGHUP.
Depois envie `kill -HUP <pid>` ao processo do servidor após salvar a configuração. As conexões ficam abertas e turnos em andamento
mantêm a configuração; sessões novas e turnos seguintes usam as mudanças aceitas. O endereço de escuta, as origens permitidas e o
token de conexão ainda exigem reinício. Veja [recarregar a configuração](../usage/03-configuration.pt-br.md#recarregar-um-processo-em-execução-unix).

## Autenticação

Quem embute o servidor e o inicia para si (um app desktop, um editor) deve definir `OCTOMIND_SERVER_TOKEN` com um segredo
aleatório por execução e enviá-lo em toda conexão:

```bash
OCTOMIND_SERVER_TOKEN="$(openssl rand -hex 16)" octomind server --port 0
```

```
GET / HTTP/1.1
Authorization: Bearer <OCTOMIND_SERVER_TOKEN>
```

Um handshake sem o token certo é recusado com `HTTP 401` antes do quadro de boas-vindas. A verificação de `Origin` abaixo roda
primeiro: uma página de navegador cuja origem não está em `--allow-origin` é recusada com `403` envie o que enviar, e uma
origem permitida ainda precisa do token, ou recebe `401`.

## Origens de navegador

O servidor verifica as origens de navegador durante o handshake, porque só escutar em loopback não impede que uma página
web no seu navegador se conecte. Uma conexão aceita pode usar as ferramentas configuradas e ler respostas de sessões.

Por isso o servidor recusa qualquer handshake com um cabeçalho `Origin` não listado em `--allow-origin`, com `HTTP
403` antes do quadro de boas-vindas:

```bash
octomind server --allow-origin http://localhost:3000 --allow-origin https://dashboard.example.com
```

As origens são comparadas exatamente, como o navegador as envia (esquema, host e porta; sem barra final). Clientes nativos —
`websocat`, o exemplo em Python abaixo e clientes configurados sem cabeçalho Origin — não enviam cabeçalho `Origin` e
conectam sem configuração.

## Um único principal por processo

O servidor não tem noção de usuário. Um processo serve uma identidade: configuração, processos de servidores MCP e tokens OAuth são
globais ao processo e compartilhados por todas as sessões, então toda chamada de ferramenta de toda sessão sai com as mesmas credenciais.
`session_id` é só um nome, não uma senha: qualquer conexão pode retomar qualquer sessão.

Para atender vários usuários, rode um processo por usuário e dê a cada processo um `OCTOMIND_DATA_DIR` separado. Isso separa
configuração, estado OAuth, sessões, logs e caches em todas as plataformas suportadas. A mídia usa uma raiz separada, então defina
`OCTOMIND_MEDIA_ROOT` também ao compartilhar um host. Use identidades de SO ou contêineres separados quando precisar de isolamento
de sistema de arquivos; o diretório de socket do runtime é indexado pelo usuário do SO, não por `OCTOMIND_DATA_DIR`.

```bash
OCTOMIND_DATA_DIR="$HOME/.octomind-alice" OCTOMIND_MEDIA_ROOT="$HOME/.octomind-alice/media" \
  octomind server --port 8081
```

## Logs

Os logs são gravados em `logs/websocket-debug.log` sob `OCTOMIND_DATA_DIR`. Sem essa sobrescrita, a raiz de dados é
`~/.local/share/octomind` no macOS/Linux e `%LOCALAPPDATA%/octomind` no Windows. O arquivo é aberto na inicialização. A configuração
`log_level` é `"info"` por padrão; `RUST_LOG` sobrescreve o filtro de tracing. Hoje o filtro de tracing mapeia valores
não reconhecidos, incluindo a configuração `"none"`, para `info`; use `RUST_LOG=off` para desativar o tracing.

```bash
RUST_LOG=debug octomind server
```

Para configurar o log de debug de forma persistente, defina esta chave de nível superior em `config/config.toml` sob a raiz de dados:

```toml
log_level = "debug"
```

## Protocolo

A comunicação usa mensagens JSON por WebSocket.

### Do cliente para o servidor

**Criação de sessão** (nome automático):

```json
{
  "type": "session",
  "request_id": "req-003"
}
```

**Criação de sessão** (com nome ou retomada):

```json
{
  "type": "session",
  "request_id": "req-004",
  "session_id": "my-session",
  "cwd": "/home/me/projects/app",
  "role": "developer",
  "capabilities": ["elicitation_v1"]
}
```

`session_id` é opcional. Omita-o para criar uma sessão com nome automático. Se você der um nome, o servidor retoma a sessão em disco
em `sessions/<session_id>.jsonl.zst` no diretório de dados, se existir; senão, cria uma sessão nova
com esse nome. A resposta `status` distingue as duas: `"Session created: <id>"` contra `"Session resumed: <id>"` (uma
mensagem `session` nunca faz uma chamada de IA).

`cwd` é opcional: um diretório absoluto existente onde a sessão roda. Tudo o que o octomind resolve a partir do diretório de trabalho
o segue — `AGENTS.md`, `.agents/` (guardrails, skills, ferramentas) e o id de projeto pelo qual os servidores MCP delimitam o
estado. Ele não é guardado com a sessão, então envie-o em todo bind. Um servidor pode hospedar sessões em muitos
diretórios ao mesmo tempo; com `--sandbox`, as escritas continuam restritas ao diretório de inicialização do próprio servidor (mais os caminhos
usuais de dados e temporários), então mantenha os diretórios de sessão abaixo dele.

`role` é opcional: uma tag de agente ou nome de papel sob o qual roda uma sessão **criada** por este bind, em vez do papel do
servidor. A tag é resolvida (e seus servidores MCP iniciados) só para esta sessão e fica fixada nela — uma retomada posterior a
mantém. Uma sessão retomada mantém o papel em que já roda, diga o bind o que disser; troque-o com o comando `role`.
Um papel que não resolve retorna um `error` e não cria nada.

`engine` é opcional: outro programa de programação instalado na máquina do servidor que executa uma sessão **criada** por este
bind, como `claude`. Veja [Motores externos](#motores-externos).

`resume` é opcional: `{"stream": "<id>", "after": <stream_seq>}` de um cliente que estava lendo a saída desta sessão
e perdeu a conexão. Veja [Posição e retomada do stream](#posição-e-retomada-do-stream).

`max_cost` é opcional: um limite de gasto em USD, maior que `0`, para cada turno separadamente. Passado o limite, o turno para antes da próxima
requisição ao modelo e seu frame `cost` leva `end_reason`. A próxima `message` é respondida com um limite novo. Nesta sessão ele substitui
`max_request_spending_threshold`. Envie-o em cada bind: um bind sem ele remove o limite. Uma requisição já em andamento, inclusive a execução de
um agente delegado, não é interrompida.

`skills` é opcional: nomes de skills ativas desde a primeira mensagem. Fazer o bind de novo com os mesmos nomes as mantém ativas. Um nome que não
pode ser carregado recusa o bind com `Skill <name> not found`.

Um bind que se anexa a um turno em execução não altera `max_cost` nem as skills. Uma sessão executada por um programa externo (campo `engine`)
recusa os dois campos.

`capabilities` é opcional: o que este cliente implementa. Envie em todo bind.

- `elicitation_v1`: o cliente responde às perguntas de servidores MCP (veja [elicitação MCP](#elicitação-mcp) abaixo). Sem
  isso, a sessão as recusa. Pertence à conexão que for dona da saída da sessão.
- `commands_v1`: o ack do bind lista em `commands` os comandos com barra que a sessão pode rodar (veja abaixo).

Um bind com `resume` assume a saída da sessão: dali em diante, todo quadro que a sessão produz vai para esta
conexão, incluindo o resto de um turno que outra conexão começou. Um bind sem `resume` só a assume quando nenhuma conexão
ativa a possui (o dono desconectou); senão, a saída fica onde está até esta conexão enviar um `message`
ou `command`, cujo turno ela passa a ler.

**Cancelar** — para o turno em execução da sessão:

```json
{"type": "cancel", "request_id": "req-005", "session_id": "my-session"}
```

O servidor lê quadros `cancel` enquanto um turno roda, em qualquer conexão, e os confirma na hora. O turno para como
pararia com Ctrl+C e termina com o quadro `cost` usual, que leva `"cancelled": true` (sem quadro `error`). Ele também
para um turno que a sessão iniciou sozinha (um agendamento, um resultado delegado). Sem turno rodando, o ack é a única
resposta.

**Fechar** — descarrega uma sessão da memória do servidor:

```json
{"type": "close", "request_id": "req-006", "session_id": "my-session"}
```

**Resposta de elicitação** — responda à pergunta de um servidor MCP (veja [elicitação MCP](#elicitação-mcp)):

```json
{"type": "elicitation_response", "request_id": "req-007", "session_id": "my-session", "id": "e1", "result": {"action": "accept", "content": {"size": "L"}}}
```

Um servidor de longa duração mantém em memória toda sessão vinculada. `close` descarta a sessão e todo o estado dela
(incluindo agendamentos e trabalho em segundo plano) e responde com um `status` cujo `data` é
`{"command_type": "close", "was_loaded": true|false}`. O log da sessão fica no disco, então um bind `session` posterior a retoma.
É recusado com um `error` de ocupado enquanto a sessão roda um turno.

Quadros `message` e `command` exigem uma sessão estabelecida. Enviar um para um `session_id` que não está na memória
nem no disco retorna:

```json
{
  "type": "error",
  "message": "Session not found: my-session. Send a \"session\" message first to create or resume a session."
}
```

O servidor nunca cria uma sessão automaticamente a partir de um quadro `message`/`command`.

**Mensagem** — envia entrada do usuário:

```json
{
  "type": "message",
  "request_id": "req-001",
  "session_id": "my-session",
  "content": "Explain the auth module"
}
```

**Mensagem de comando** — executa um comando de sessão:

```json
{
  "type": "command",
  "request_id": "req-002",
  "session_id": "my-session",
  "command": "mcp",
  "args": ["list"]
}
```

`request_id` é opcional em todo quadro do cliente. Quando presente, o servidor o ecoa no quadro `ack` imediato e em
erros de validação, para os clientes correlacionarem entradas aceitas/rejeitadas sem depender só da ordem.

**Mensagem com anexos** — mídia enviada fora de banda e referenciada por ID opaco:

```json
{
  "type": "message",
  "session_id": "my-session",
  "content": "What is wrong with this screenshot?",
  "attachments": [
    {"id": "AbCdEf0123456789GhIjKlMn", "kind": "image", "media_type": "image/png", "name": "screenshot.png", "size": 1234}
  ]
}
```

`attachments` é opcional. `content` pode ficar vazio quando há ao menos um anexo. `kind` é `image`, `video`
ou `audio`. `id` tem exatamente 24 caracteres ASCII alfanuméricos e nunca é interpretado como caminho: o servidor localiza o
arquivo na raiz de mídia (`OCTOMIND_MEDIA_ROOT`, padrão `/home/octo/.octomind/media`) cujo nome começa com `<id>.`. Quem
grava precisa salvar o arquivo como `<id>.<ext>` — a extensão é obrigatória, porque a detecção de formato precisa dela e para o
arquivo continuar navegável numa interface de arquivos — e precisa haver exatamente um arquivo assim; zero ou várias correspondências
geram erro. O arquivo precisa ser um arquivo comum (symlinks são rejeitados). Antes de abrir qualquer arquivo, o servidor verifica
se o modelo da sessão suporta a modalidade pedida (visão para `image`, vídeo para `video`) e, caso contrário, rejeita a mensagem
inteira com um quadro `error`. Anexos `audio` são validados só quanto à leitura e ainda não são encaminhados
ao modelo.

Para preparar o exemplo de imagem, coloque um PNG de verdade chamado `screenshot.png` no diretório atual e inicie com uma
raiz de mídia sob seu controle (o `size` no JSON acima é metadado ilustrativo; o servidor lê o arquivo real):

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/AbCdEf0123456789GhIjKlMn.png"
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" octomind server
```

`command` é o nome do comando com barra **sem** o `/` inicial (veja [Comandos de
sessão](../reference/02-session-commands.pt-br.md) para a lista completa). `args` é opcional. O canal de comandos só aceita
comandos reconhecidos: um comando desconhecido retorna um quadro `error` — ele **não** é tratado como entrada de texto livre para a IA. Use um
quadro `message` para isso.

O comando `done` (`/done`) comprime a conversa e responde com um quadro `status` com dados (`"Conversation
compressed"` ou `"Nothing to compress"`). Com argumentos, depois processa o texto unido deles como uma mensagem de usuário
de acompanhamento:

```json
{"type":"command","session_id":"my-session","command":"done","args":["Summarize the remaining work"]}
```

**Observar** — torna a conexão um observador somente leitura de todas as sessões do servidor (veja [Conexões observadoras](#conexões-observadoras)):

```json
{"type": "observe", "sessions": [{"session_id": "my-session", "stream": "3f9a0c6e2b7d41e8a5c09d6f1b2e7a34", "after": 41}]}
```

`sessions` é opcional: uma marca por sessão dizendo onde uma conexão observadora anterior parou de ler. `observe` é
respondido por um quadro `observing`, não por um `ack`.

### Concorrência

Uma conexão processa um quadro de cliente por vez; quadros enviados enquanto um roda esperam e rodam depois, na ordem. As
exceções são `cancel`, `run_log`, `elicitation_response`, `oauth_response` e `oauth_start`: todos são tratados na hora, mesmo durante
um quadro em execução.
`run_log` não adquire o lock da sessão pai.
Entre conexões, um lock por sessão rejeita um `message` ou `command` enquanto a sessão processa outra
requisição ou trabalho de inbox:

```json
{
  "type": "error",
  "message": "Session 'my-session' is busy processing another request. Please wait.",
  "request_id": "req-001"
}
```

O erro de ocupado ecoa o `request_id` do quadro rejeitado (omitido quando o quadro não tinha).

Quando o servidor inteiro tem requisições demais em andamento (veja [Limites de transporte](#limites-de-transporte)), a mensagem é
`WebSocket server is busy processing another request. Please wait.` e o erro leva `"code": "server_busy"`. O
quadro recusado não foi executado; envie-o de novo mais tarde.

Espere a conclusão antes de enviar a próxima requisição. Turnos de IA terminam com `cost`, inclusive quando falham (um quadro `error`
vem antes) ou são parados; comandos terminam com um `status` contendo `data`, ou um `error`. `done` com argumentos envia
o status do comando antes do turno de IA de acompanhamento, então espere também o `cost` desse turno. Um `message` recusado antes de o
turno começar (sessão desconhecida ou ocupada, anexo ilegível) termina com um `error` levando o `request_id` e nenhum
quadro de custo. Use conexões separadas para trabalho simultâneo em sessões diferentes.

Um turno não depende da conexão que o iniciou. Se esse cliente desconectar, o turno continua rodando e os
quadros são guardados para o próximo bind da sessão (veja [Posição e retomada do stream](#posição-e-retomada-do-stream)); até ele
terminar, outros quadros para a sessão recebem o erro de ocupado. Uma conexão por vez é dona da saída de uma sessão: aquela cujo
`message` ou `command` iniciou o turno atual, a menos que um bind posterior a tenha assumido (veja `resume` acima). Turnos em segundo plano
(agendamentos, resultados delegados) são transmitidos a esse dono, ou só guardados quando nenhuma conexão é dona da saída.

### Do servidor para o cliente

O servidor envia um `ack` genérico antes de despachar um quadro JSON validado, com estas exceções: `session` é
confirmado depois que o bind dá certo ou falha, para o ack informar a posição do stream; `observe` recebe `observing`;
`oauth_response` e `oauth_start` são tratados na hora, sem `ack` genérico. Um `ack` confirma o recebimento, não a execução com sucesso:

```json
{
  "type": "ack",
  "request_id": "req-001",
  "message_type": "message",
  "session_id": "my-session",
  "status": "received"
}
```

`request_id` e `session_id` são omitidos quando a entrada não os incluiu. JSON malformado e falhas de validação não
produzem `ack`; produzem um quadro `error` no lugar, exceto requisições `run_log` decodificadas, cujas falhas de validação
usam uma resposta `run_log` com um campo `error`. Se um quadro decodificado falhar na validação de protocolo, o erro ecoa o `request_id`. Erros de um quadro `message` também o ecoam; alguns erros de comando, inclusive de comando desconhecido, o omitem. Streams de resposta não
ecoam IDs de requisição; o quadro `cost` que fecha um turno de `message` sim (veja Acompanhamento de custo).

O `ack` de um quadro `session` leva também `capabilities`, omitido em outros acks:

- `message_attachments_v1` — quadros `message` podem incluir `attachments`.
- `session_control_v1` — o servidor aceita quadros `cancel` e `close` e um `role` no bind, e ecoa o
  `request_id` de uma requisição no quadro de custo que fecha o turno.
- `run_events_v1` — execuções `tap` delegadas têm stream de eventos ao vivo próprio e replay por `run_log`.
- `stream_resume_v1` — a saída da sessão leva `stream_seq`, e um bind pode usar `resume` (abaixo).
- `elicitation_v1` — servidores MCP podem pedir entrada ao usuário no meio de uma chamada de ferramenta (abaixo). O cliente adere listando
  `"capabilities": ["elicitation_v1"]` no bind `session`; sem isso, a sessão recusa toda elicitação.
- `commands_v1` — um cliente que o liste no bind `session` recebe `commands` no ack desse bind: os comandos com barra
  que a sessão pode rodar, na ordem do `/help`, cada um `{"name", "description", "hint"?}`. `name` não tem o `/` inicial e é o que
  um quadro `command` leva (comandos personalizados são listados como `run <name>`). `hint` é o formato do argumento, como
  `[provider:model]`, e só falta quando o comando não aceita argumento. Comandos que agem no terminal da própria CLI
  (`copy`, `reply`, `clear`, `new`, `image`, `video`, `analyze`, `exit`) ficam de fora. A lista segue a configuração sob a
  qual a sessão roda, então leia-a no ack de todo bind. Sem a capacidade, o ack não tem `commands`.
- `observe_v1` — o servidor aceita um quadro `observe` e transforma essa conexão em um observador somente leitura (veja
  [Conexões observadoras](#conexões-observadoras)). Também aparece no quadro `observing`.
- `engine_<id>_v1` — uma para cada [motor externo](#motores-externos) instalado nesta máquina, como `engine_claude_v1`. Também
  aparece no quadro `observing`.

```json
{"type":"ack","message_type":"session","session_id":"my-session","status":"received","capabilities":["…","commands_v1"],"commands":[{"name":"help","description":"Show this help message"},{"name":"model","description":"View or change current AI model","hint":"[provider:model]"}],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":0}
```

#### Novas tentativas do provedor

Um quadro `retry` identifica uma requisição ao modelo que falhou enquanto o turno espera para tentar de novo. `purpose` é `main` ou
`compression` (decisões e resumos de compressão). `provider` e `model` identificam a requisição
enviada pelo Octomind; apelidos de proxy como `octohub:auto` são resolvidos na origem. `attempt` conta as tentativas, a partir
de 1, e `max_retries` exclui a requisição original. `reason` é uma causa curta como `HTTP 503`,
`connection error` ou o genérico `request failed`; não contém corpo de resposta nem credenciais.
Os clientes podem exibir `message` direto. Um quadro retry não encerra o turno.

```json
{"type":"retry","purpose":"compression","provider":"octohub","model":"auto","attempt":1,"max_retries":1,"delay_ms":30000,"reason":"request failed","message":"Model request failed [compression, octohub:auto] (request failed) — retrying in 30s, retry 1/1","session_id":"my-session","stream_seq":7}
```

#### Posição e retomada do stream

Uma sessão carregada no processo do servidor tem um **stream** de saída, identificado por um id hex opaco que muda quando o
processo reinicia ou a sessão é fechada e carregada de novo. Todo quadro que a sessão produz — `assistant`, `thinking`,
`tool_use`, `tool_result`, `cost`, `status`, `error`, `mcp_notification`, `skill`, `evolution`, `injected`, `retry`, `elicitation` —
leva um `stream_seq` de nível superior: 1, 2, 3 … por stream, sem lacunas, inclusive quadros produzidos sem nenhuma conexão
vinculada. Quadros que respondem a um quadro de cliente só naquela conexão não levam nenhum: `ack`, `run_log`, o `status`
do próprio bind, a resposta de `close` e erros que recusam um quadro antes de o turno começar (ocupado, `Session not found`, um anexo
ruim, `Internal error`, entrada malformada ou inválida).
`run_event` mantém o próprio `seq` por execução.

```json
{"type":"assistant","content":"The auth module validates credentials.","session_id":"my-session","stream_seq":7}
```

O ack de um bind bem-sucedido informa o stream e o maior `stream_seq` atribuído até ali (0 se nenhum):

```json
{"type":"ack","request_id":"bind-2","message_type":"session","session_id":"my-session","status":"received","capabilities":["message_attachments_v1","session_control_v1","run_events_v1","stream_resume_v1","elicitation_v1","commands_v1","observe_v1"],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":7,"resumed":true}
```

O ack de um bind que falhou não leva `stream` nem `stream_seq`. O servidor guarda os quadros mais novos de cada stream, até 2 MiB
e 4096 quadros por stream (os mais antigos saem primeiro; o mais novo sempre é mantido, por maior que seja). Um cliente que perdeu a conexão vincula de novo
com `"resume": {"stream": "<id>", "after": <último stream_seq recebido>}`. Quando o stream bate, todos os quadros
depois desse ponto ainda estão guardados e cabem em um replay (8 MiB e 4096 quadros, metade dos limites de saída
da conexão, então um único quadro guardado maior que isso nunca é reproduzido), o ack leva `"resumed": true` e esses quadros vêm logo em seguida, na ordem e
byte a byte iguais ao primeiro envio, antes do `status` do bind e de qualquer quadro novo; depois o stream segue ao vivo,
incluindo o resto de um turno em execução. Caso contrário, o ack leva `"resumed": false`, nada é reproduzido e o
cliente recarrega o estado do próprio armazenamento. `resumed` só aparece quando o bind pediu retomada.

Um turno de IA bem-sucedido chega como um **stream** de quadros: zero ou mais `thinking`, `tool_use`, `tool_result` e
`assistant`, encerrados por um quadro `cost` final que marca o fim do turno.

Uma chamada `code` (code mode, veja [ferramentas MCP](../usage/07-mcp-tools.pt-br.md#chamar-ferramentas-externas-a-partir-de-scripts-ferramenta-code)) é
seguida por um quadro `tool_use` e um `tool_result` para cada chamada de ferramenta que o script faz, enviados conforme cada chamada começa e
termina. O `tool_id` deles é `<code tool_id>:<n>`, com `n` contando as chamadas na ordem em que o script as iniciou.

**Resposta do assistente:**

```json
{
  "type": "assistant",
  "content": "The auth module validates credentials and creates sessions.",
  "session_id": "my-session"
}
```

`step` é um campo opcional do assistente usado pela saída JSONL de workflows externos; respostas comuns de sessão WebSocket o omitem.

**Conteúdo de pensamento** (modelos com pensamento estendido):

```json
{
  "type": "thinking",
  "content": "I will inspect the available tools first.",
  "session_id": "my-session"
}
```

**Execuções de agentes delegados (`run_events_v1`):**

Depois de vincular o pai com um quadro `session`, toda conexão vinculada a ele recebe quadros `run_event` dos
agentes `tap(action="run")`. Eles chegam na hora, tanto durante turnos do pai quanto entre eles, inclusive depois de
um `cost` com `pending_work: true`. Clientes desconectados não interrompem a gravação; reconecte, vincule e peça um replay.
Pensamento, texto e ferramentas do filho de um tap não chegam mais como quadros `thinking`, `assistant`, `tool_use` ou
`tool_result` simples do pai. A saída do próprio pai e a devolução final do agente filho pelo inbox mantêm os formatos.
A saída de tap em CLI, JSONL e ACP não muda.

```json
{"type":"run_event","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","seq":17,"event":{"kind":"assistant","content":"Checking the implementation…"}}
```

`seq` começa em 1 para cada ID de execução e incrementa a cada evento emitido. Retomar o mesmo ID continua a
sequência. `event` tem um destes formatos:

```json
{"kind":"prompt","content":"Review the implementation"}
{"kind":"assistant","content":"Response chunk"}
{"kind":"thinking","content":"Reasoning chunk"}
{"kind":"tool_use","tool":"read","tool_id":"call-1","params":{"path":"src/main.rs"}}
{"kind":"tool_result","tool_id":"call-1","content":"File contents","success":true}
{"kind":"usage","cost":0.12,"input_tokens":1200,"output_tokens":300}
{"kind":"status","status":"running"}
{"kind":"status","status":"failed","error":"Failure details"}
```

O status é `running` no início e `done`, `failed` ou `cancelled` no término. `error` é opcional. Eventos de prompt
contêm a tarefa enviada ao filho no turno inicial e em todo turno retomado. Resultados de ferramenta incluem só atualizações terminais.
O uso reflete os metadados `octomind.usage` acumulados do filho. Uma atualização que não possa ser mapeada para um evento de execução é
registrada e pulada; não para a execução nem impede os eventos seguintes de serem transmitidos.

Peça um replay sem esperar um turno do pai terminar:

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","request_id":"log-1"}
```

Uma requisição válida recebe o `ack` usual e depois:

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","status":"running","source":"live","seq":3,"truncated":false,"events":[{"kind":"status","status":"running"},{"kind":"prompt","content":"Review the implementation"},{"kind":"assistant","content":"Checking…"}],"request_id":"log-1"}
```

Enquanto a execução roda no registro deste pai, `source` é `live`. Pedaços consecutivos de assistente ou pensamento são
aglutinados no snapshot. O buffer é limitado a 4 MiB de conteúdo ou 4096 eventos por execução; os mais antigos são descartados quando necessário e
`truncated` vira `true`. Um evento terminal libera o buffer ao vivo. Uma retomada começa um buffer novo para aquele turno.

O snapshot ao vivo e o `seq` são capturados atomicamente com a emissão de eventos. Enquanto o replay estiver pendente, armazene
os quadros `run_event` recebidos daquela execução. Instale o snapshot, descarte os quadros em buffer/ao vivo com `seq <=` o `seq`
da resposta, depois aplique em ordem os quadros com números maiores. Isso evita lacunas e pedaços duplicados mesmo que eventos
cheguem antes da resposta. Com `truncated: true`, o snapshot omite explicitamente o conteúdo mais antigo.

Caso contrário, `source` é `disk`: o carregador de sessões existente lê `<sessions dir>/<run_id>.jsonl.zst`. Mensagens armazenadas de usuário,
assistente, pensamento, chamada e resultado de ferramenta viram os eventos correspondentes; mensagens de sistema e marcadores
são pulados. O replay do disco reflete a conversa restaurada pelo carregador (incluindo limites de compressão/restauração),
com os mesmos limites de conteúdo e eventos dos snapshots ao vivo. Uma resposta cortada define `truncated: true`.
Mensagens de ferramenta persistidas hoje não têm campo de sucesso, então eventos `tool_result` de disco omitem `success`; os clientes não devem
interpretar a ausência como sucesso. O status vem do registro do pai quando conhecido; senão,
`unknown`; `role` é omitido quando desconhecido. `seq` é a última sequência observada de um registro de execução retido, ou 0 sem
nenhum. `request_id` é ecoado quando informado. Quando a sessão registrou uso, um evento `usage` final leva os totais
(o custo inclui as subdelegações da própria execução); uma sessão sem uso registrado não emite nenhum.

Com `"summary":true`, a resposta tem os mesmos campos, mas `events` contém só o último evento `usage` (vazio quando
não há nenhum conhecido) e `truncated` é `false`. Servidores anteriores ao campo o ignoram e enviam o log completo.

IDs de execução precisam seguir o formato gerado `tap-<role-slug>-<6 dígitos hex minúsculos>`. Falhas de validação e de replay usam uma
resposta `run_log` com um campo `error`, nunca um quadro `error` de turno. IDs inválidos são rejeitados sem `ack`;
requisições válidas recebem um `ack` antes do replay. Respostas de falha ecoam o ID da sessão, o ID da execução e o ID de requisição opcional,
omitem `role` e têm este formato:

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-missing-000000","status":"unknown","source":"disk","seq":0,"truncated":false,"events":[],"error":"run not found: tap-missing-000000","request_id":"log-1"}
```

Respostas de sucesso omitem `error`. Quando não há dados ao vivo nem arquivo de sessão, a mensagem de erro é
`run not found: <id>`. Falhas de replay não marcam um turno aberto do pai como falho.

**Execução de ferramenta:**

```json
{
  "type": "tool_use",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "params": {"action": "list"},
  "session_id": "my-session"
}
```

**Resultado de ferramenta:**

```json
{
  "type": "tool_result",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "content": "No capabilities installed in any tap.",
  "success": true,
  "session_id": "my-session"
}
```

**Acompanhamento de custo** — todos os contadores e o custo são acumulados da sessão, não só desta requisição:

```json
{
  "type": "cost",
  "session_tokens": 9500,
  "session_cost": 0.0,
  "input_tokens": 5000,
  "output_tokens": 1000,
  "cache_read_tokens": 3000,
  "cache_write_tokens": 500,
  "reasoning_tokens": 0,
  "session_id": "my-session"
}
```

`session_cost` é sempre um número. Uma requisição cujo preço é desconhecido conta como `0`, e o evento traz então
`unpriced: true`.

`end_reason` só aparece em um turno interrompido pelo `max_cost` do bind. O valor é `cost_limit`.

`pending_work: true` diz que o turno deixou trabalho que vai transmitir sozinho um turno de acompanhamento; `cancelled: true` diz que um
quadro `cancel` parou o turno. Os dois são omitidos quando falsos.

`request_id` ecoa o id do quadro do cliente cujo turno este custo fecha. Custos de turnos que a sessão roda sozinha —
trabalho injetado drenado antes de um `message`, ou um turno de inbox em segundo plano — não levam nenhum, então o cliente identifica
o fim exato da sua requisição em vez de contar quadros de custo. Todo turno fecha com o próprio custo: um que falhou envia antes o quadro
`error`, um que um `cancel` parou não envia quadro `error`.

**Status:**

```json
{
  "type": "status",
  "message": "Command '/mcp list' executed successfully",
  "session_id": "my-session",
  "data": { "command_type": "mcp" }
}
```

`session_id` e `data` são opcionais. O status de boas-vindas da conexão omite `session_id`. Status de conclusão de comando
sempre incluem `data`, com metadados do comando (para comandos simples tratados) ou o resultado JSON
estruturado do comando (por exemplo, `mcp list`, `info`). Assim os clientes distinguem a conclusão de comando dos quadros de status
de conexão/sessão.

**Erro:**

```json
{
  "type": "error",
  "message": "session_id cannot be empty",
  "request_id": "req-001"
}
```

`request_id` só aparece quando o servidor consegue associar o erro a um ID fornecido pelo cliente.

**Notificação MCP:**

```json
{
  "type": "mcp_notification",
  "server": "filesystem",
  "method": "notifications/tools/list_changed",
  "params": {},
  "tool_id": "call_123"
}
```

`tool_id` é opcional e aparece quando um token de progresso MCP pode ser associado a uma chamada de ferramenta.

**Ciclo de vida de skill:**

```json
{
  "type": "skill",
  "action": "activate",
  "name": "programming-rust",
  "trigger": "file(Cargo.toml)",
  "session_id": "my-session"
}
```

**Ciclo de vida de evolução de comportamento fundamentada** (o quadro ainda está definido, mas o código atual do octomind não o produz):

```json
{
  "type": "evolution",
  "action": "promoted",
  "id": "evo-schema-check-a1b2c3d4",
  "name": "evolved-schema-check-a1b2c3",
  "kind": "validator",
  "state": "active",
  "scope": { "project": "octomind", "domain": "developer" },
  "session_id": "my-session"
}
```

A evolução é um evento dedicado, não um `status` com `data`, porque clientes existentes tratam status com dados
como conclusão de comando.

**Mensagem injetada** — uma mensagem adicionada à sessão por algo que não é o usuário, emitida logo antes de a IA
processá-la:

```json
{
  "type": "injected",
  "source_kind": "schedule",
  "source_label": "schedule abc12345",
  "content": "Run the test suite",
  "session_id": "my-session"
}
```

`source_kind` é um de: `schedule`, `monitor`, `background_job`, `tap_run`, `skill`,
`skill_validator`, `inject`, `webhook`, `guardrail_hook`, `guardrail_validator`.

Depois que uma sessão é carregada — por um bind, ou por um `message` ou `command` para uma sessão em disco — o servidor roda um
monitor em segundo plano para ela, até a sessão ser descarregada (`close`, `/exit`). Ele observa o inbox da sessão (agendamentos,
agentes em segundo plano, webhooks, resultados delegados). Eles disparam **de forma assíncrona, sem nenhum prompt do usuário**, produzindo
quadros `injected` seguidos pelo stream normal de `thinking`/`tool_use`/`tool_result`/`assistant`/`cost`. O monitor
pertence à sessão, não a uma conexão: um agendamento programado ou por ociosidade, ou um resultado delegado que chegue depois de todos
os clientes desconectarem, ainda roda, e os quadros vão para o stream da sessão. Um cliente que vincular depois com `resume`
os lê; um [observador](#conexões-observadoras) os recebe ao vivo. Os clientes devem tratar quadros do servidor que cheguem a
qualquer momento, não só em resposta direta a um `message`.

#### Elicitação MCP

Quando um servidor MCP envia `elicitation/create`, um cliente que vinculou com `elicitation_v1` recebe um quadro
`elicitation`. `params` é a própria requisição do MCP, sem mudanças (`"mode":"form"` com `message` e `requestedSchema`, ou modo URL).
`tool_id` está presente quando a pergunta pertence a uma chamada de ferramenta conhecida.

```json
{"type":"elicitation","session_id":"my-session","id":"e1","server":"forms","tool_id":"call-1","params":{"mode":"form","message":"Pick a size","requestedSchema":{"type":"object","properties":{"size":{"type":"string"}}}}}
```

Responda com um `elicitation_response` levando o mesmo `id` e o resultado do próprio MCP (`action` é `accept`, `decline` ou
`cancel`; `content` acompanha `accept`):

```json
{"type":"elicitation_response","session_id":"my-session","id":"e1","result":{"action":"accept","content":{"size":"L"}}}
```

A resposta é confirmada e aplicada na hora, mesmo com o turno da sessão rodando. Um `id` sem pergunta
pendente (já respondida, ou a chamada de ferramenta terminou) recebe um quadro `error` ecoando o `request_id` da resposta, com
`"code": "elicitation_gone"` — compare o código, já que proxies podem reescrever o texto do erro:

```json
{"type":"error","message":"no pending elicitation 'e1'","request_id":"req-007","code":"elicitation_gone"}
```

As perguntas são respondidas pela conexão dona da saída da sessão (veja `resume` acima), quando o bind mais recente dela
listou `elicitation_v1`; senão a sessão as recusa. Quando uma conexão capaz assume a saída, o
servidor reenvia todo quadro `elicitation` sem resposta depois do ack do bind e de quaisquer quadros retomados, então os clientes deduplicam por
`id`. Uma pergunta termina — respondida como `cancel` — quando a chamada de ferramenta termina, quando nenhuma conexão ativa é
mais dona da saída, ou quando a sessão é fechada. O cliente deve fechar qualquer formulário aberto quando chegar o quadro `cost` do turno.

#### OAuth no navegador para MCP

Uma API confiável habilita a conexão WebSocket dona no bind de sessão:

```json
{"type":"session","session_id":"my-session","capabilities":["oauth_v1"],"oauth_redirect_uri":"https://octomind.run/oauth/callback"}
```

Passe o callback real do navegador: HTTPS, ou HTTP em loopback no desenvolvimento local. Credenciais, query e fragmento
não são permitidos. Não use um redirect escolhido por um navegador não confiável. Mantenha-o igual ao revincular a sessão
carregada. Sem a capacidade, o comportamento de login existente não muda.

Uma requisição, inclusive de um tap aninhado, é enviada a toda conexão que vinculou a sessão principal com `oauth_v1`, seja qual for a dona da saída, e qualquer uma delas pode responder. Abra `url` como foi dada;
`via` é opcional e identifica a execução de tap de origem quando conhecida.

```json
{"type":"oauth_request","session_id":"my-session","id":"opaque-id","server":"calendar","resource":"https://calendar.example/mcp","url":"https://provider.example/authorize?...","via":"tap-run-id"}
```

Responda durante a inicialização ou um turno ativo com o state retornado e exatamente um entre `code` e `error`. Para pular,
envie `"error":"access_denied"` e o state da URL da requisição. Quando não há ninguém a quem perguntar, envie
`"error":"interaction_required"`: o trabalho segue sem o servidor e a tentativa termina como `cancelled`.

```json
{"type":"oauth_response","session_id":"my-session","id":"opaque-id","state":"provider-state","code":"provider-code"}
{"type":"oauth_result","session_id":"my-session","id":"opaque-id","server":"calendar","status":"connected"}
```

Os status de resultado são `connected`, `cancelled`, `failed` e `expired`. A tentativa espera até cinco minutos.
Respostas OAuth malformadas, inválidas, de state errado, já consumidas ou expiradas recebem um
`error` privado com código `oauth_gone` no socket que respondeu, sem consumir nenhuma requisição pendente.
O `request_id` dele é o `id` OAuth da resposta, não um ID de turno. É omitido a menos que o
ID tenha de 1 a 128 letras ASCII, dígitos, pontos, sublinhados ou hifens.
Durante uma desconexão, a autorização ainda usa a rota de navegador negociada e espera um dono capaz.
Um dono capaz que vincule de novo recebe as requisições sem resposta e até 32 resultados dos últimos 60 segundos.
Deduplique por `id`; um resultado reenviado contém só a sessão, o ID da requisição, o nome do servidor e o status. Esses quadros privados não entram no
replay de stream, não são gravados nos logs de chat ou de tap, nem enviados a observadores. PKCE e troca de tokens ficam na
tentativa de origem; tokens nunca cruzam este protocolo.

O usuário também pode fazer login depois, sem nenhum turno em andamento. Guarde `server` e `resource` (o endereço do servidor MCP,
opcional) da requisição e envie-os com um `id` seu quando o ack do bind listar `oauth_start_v1`:

```json
{"type":"oauth_start","session_id":"my-session","id":"client-id","server":"calendar","resource":"https://calendar.example/mcp"}
```

Nenhum modelo é chamado. O servidor responde com um `oauth_request` com o seu `id` e depois com o `oauth_result`; se já existe um
token válido, só o resultado chega. Se uma requisição para o mesmo servidor ainda espera, ela é reenviada com o próprio
`id`. O próximo turno da sessão encontra as ferramentas do servidor. Um `error` com código `oauth_unavailable` e o seu `id`
como `request_id` significa que o login não pode começar aqui: o quadro é inválido, a sessão não está carregada, ou esta
conexão não a vinculou com `oauth_v1`.

#### Motores externos

Uma sessão pode ser executada por outro programa de programação em vez do próprio octomind. O programa trabalha com seu próprio
login, seus próprios modelos e suas próprias ferramentas. [Motores externos](06-outside-engines.pt-br.md) traz um cliente completo, o login de cada programa
e as diferenças entre eles. Informe o programa em `engine` ao criar a sessão:

```json
{"type":"session","session_id":"my-session","engine":"claude","cwd":"/home/me/projects/app","role":"developer"}
```

| `engine` | Programa | Comandos que precisam estar no `PATH` |
|----------|---------|--------------------------------|
| `octomind` (também quando ausente) | o próprio octomind | nenhum |
| `claude` | Claude Code | `claude` |
| `codex` | Codex | `codex-acp` |
| `antigravity` | Antigravity | `agy` |
| `opencode` | OpenCode | `opencode` |
| `pi` | Pi, não no Windows | `pi-acp` e `pi` |

Uma sessão mantém para sempre seu motor e seu `cwd`. Envie o mesmo `engine` em todo bind: um bind que o omite ou informa outro é
recusado. O programa tem acesso total à máquina e nunca pede permissão. O octomind acrescenta às instruções dele o texto `system`
do papel e oferece as ferramentas dos servidores MCP do papel, mas nenhuma das ferramentas do próprio octomind.

Os quadros são os descritos acima, com estas diferenças:

- `cost` traz os tokens que o programa informa. `session_cost` é sempre `0`, porque a pessoa paga ao fabricante do programa.
- Quando o programa começa um turno por conta própria, por exemplo depois que um comando em segundo plano termina, um quadro
  `injected` com `source_kind` `background_job` o abre.
- Enquanto um turno roda, um `status` sem `data` chega a cada minuto, mesmo com o programa em silêncio.
- Uma pergunta do programa à pessoa é um quadro `elicitation`.
- Os únicos comandos são `model` e `effort`. Na resposta, `new_model` é o id de modelo do próprio programa, e fica vazio enquanto
  o programa usa o padrão dele. Depois do `cost` de um turno, um status `model` diz qual modelo respondeu, se isso for novidade.

O programa começa com a primeira mensagem. O servidor encerra o que está ocioso há mais tempo quando a memória da máquina não
permite mais, e encerra também um programa que não reage a `cancel` em cinco segundos. A mensagem seguinte continua a conversa a
partir dos arquivos do próprio programa.

Os erros de uma sessão assim trazem um `code`. Um erro durante um turno é seguido do `cost` dele, como sempre.

| `code` | Significado |
|--------|---------|
| `engine_unavailable` | O octomind não conhece este motor, ou o programa dele não está instalado |
| `engine_sign_in` | A pessoa precisa entrar na conta do programa ou dar uma chave a ele |
| `engine_limit` | A conta da pessoa com o fabricante do programa se esgotou |
| `engine_session_lost` | O programa não tem mais esta conversa |
| `engine_failed` | Qualquer outra coisa, nas palavras do programa |

#### Conexões observadoras

Um observador registra o que as sessões do servidor fazem sem comandar nenhuma: uma conexão observadora vê a saída de todas
as sessões, incluindo turnos que rodam sem nenhum cliente vinculado. Envie `observe` uma vez, antes de a conexão vincular
qualquer sessão (depois de um bind é recusado com `observe must come before any session bind on a connection`, porque uma
conexão que é dona da saída de uma sessão ou responde às perguntas dela não pode deixar de fazer isso); a conexão é observadora
por toda a vida. Qualquer outro quadro de cliente nela (`session`, `message`, `cancel`, um segundo `observe`, …) é respondido com
`{"type":"error","message":"observer connections are read-only"}` e a conexão continua aberta. Um observador nunca é dono da
saída de uma sessão, nunca responde a elicitações e não conta como cliente vinculado. Pode haver qualquer número de observadores
conectados; cada um recebe tudo.

Quadros que o servidor envia a um observador:

1. `observing`, sempre primeiro, com as mesmas `capabilities` que um ack de bind lista (incluindo `observe_v1`):

   ```json
   {"type":"observing","capabilities":["message_attachments_v1","…","observe_v1"]}
   ```

2. Para cada stream aberto no servidor, `stream_open` e depois o replay desse stream. Um stream que abra depois (uma sessão
   é carregada) envia `stream_open` com `last_seq` 0 e `gap` false antes do primeiro quadro:

   ```json
   {"type":"stream_open","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","last_seq":41,"gap":false}
   ```

3. `observed`, para cada quadro que um stream de sessão numera, reproduzido ou ao vivo. `frame` é exatamente o quadro que um cliente
   vinculado lê, com `stream_seq`:

   ```json
   {"type":"observed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","frame":{"type":"assistant","content":"Done.","session_id":"my-session","stream_seq":42}}
   ```

4. `stream_closed`, quando a sessão é descarregada (`close`, `/exit`). Carregá-la de novo abre um stream novo:

   ```json
   {"type":"stream_closed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34"}
   ```

Os quadros de uma sessão chegam em ordem, e o replay se junta aos quadros ao vivo sem lacuna nem duplicata. O replay
vem do mesmo buffer de 2 MiB que um bind `resume` usa:

- Uma marca da sessão com o **mesmo** `stream` reproduz os quadros guardados com `stream_seq` maior que `after`.
  `gap` é `true` quando o quadro guardado mais antigo tem número acima de `after + 1`: o buffer descartou quadros que o observador nunca
  viu, então registre que a saída entre `after` e o primeiro `stream_seq` reproduzido foi perdida.
- Sem marca, ou com marca de um `stream` diferente (a sessão foi recarregada ou o servidor reiniciou), todos os quadros guardados são
  reproduzidos. `gap` é `true` quando o `stream_seq` mais antigo guardado está acima de 1.

Um `observe` reproduz no máximo 8 MiB e 4096 quadros ao todo, metade dos limites de saída da conexão, então o replay sempre
cabe. Um stream cujos quadros não cabem reproduz só os mais novos e define `gap` como `true` (assim como um stream que não recebe
nenhum). Os quadros que ficaram de fora não são reproduzidos depois: registre o intervalo como perdido, exatamente como nos quadros que o buffer descartou. Um
único quadro guardado maior que o orçamento inteiro, portanto, nunca é reproduzido a um observador.

Um observador tem os mesmos limites de saída de qualquer conexão. Um que não acompanhe é desconectado; ele reconecta com
as marcas. Quadros que respondem a um quadro de cliente (`ack`, `run_log`, status de bind) pertencem à conexão que enviou a
requisição e nunca são observados.

## Exemplos de clientes

### JavaScript/TypeScript

```typescript
// Start the server with --allow-origin matching your page's origin.
const ws = new WebSocket('ws://127.0.0.1:8080');
let sessionId = '';
let promptSent = false;

ws.onopen = () => {
  ws.send(JSON.stringify({
    type: 'session',
    request_id: 'create-1',
    session_id: 'my-session'
  }));
};

ws.onmessage = (event) => {
  const msg = JSON.parse(event.data);
  switch (msg.type) {
    case 'status':
      if (msg.session_id && !promptSent) {
        sessionId = msg.session_id;
        promptSent = true;
        ws.send(JSON.stringify({
          type: 'message',
          request_id: 'message-1',
          session_id: sessionId,
          content: 'Explain the auth module'
        }));
      }
      break;
    case 'assistant':
      console.log('AI:', msg.content);
      break;
    case 'tool_use':
      console.log('Tool:', msg.tool, msg.params);
      break;
    case 'cost':
      console.log('Turn complete; session tokens:', msg.session_tokens);
      break;
    case 'error':
      console.error('Error:', msg.message);
      break;
  }
};
```

### Python

Instale primeiro a dependência do cliente:

```bash
python3 -m pip install websockets
```

```python
import asyncio
import json
import websockets

async def main():
    async with websockets.connect('ws://127.0.0.1:8080') as ws:
        # Create session
        await ws.send(json.dumps({
            'type': 'session',
            'session_id': 'my-session'
        }))

        while True:
            msg = json.loads(await ws.recv())
            if msg['type'] == 'error':
                raise RuntimeError(msg['message'])
            if msg['type'] == 'status' and msg.get('session_id'):
                session_id = msg['session_id']
                break

        # Send message
        await ws.send(json.dumps({
            'type': 'message',
            'session_id': session_id,
            'content': 'Explain the auth module'
        }))

        # Process responses
        async for message in ws:
            msg = json.loads(message)
            if msg['type'] == 'assistant':
                print(f"AI: {msg['content']}")
            elif msg['type'] == 'cost':
                break
            elif msg['type'] == 'error':
                raise RuntimeError(msg['message'])

asyncio.run(main())
```

## Perguntas comuns

| Sintoma | O que verificar |
|---------|---------------|
| O handshake do navegador retorna 403 | Inicie com `--allow-origin` igual à origem exata da página, como acima. |
| Chega um `ack`, mas nenhum texto do assistente | Um comando termina com `status.data`; trate também quadros `error` terminais. |
| A sessão está ocupada | Espere a conclusão na outra conexão ou o trabalho em segundo plano terminar. |
| O anexo está ausente ou não é suportado | Verifique a raiz de mídia configurada, o nome único do arquivo por ID e o suporte à modalidade no modelo. |
| Chegam eventos com a interface ociosa | O trabalho do inbox produz streams não solicitados; continue recebendo quadros. |
| A pergunta de uma ferramenta MCP é recusada | Vincule com `"capabilities": ["elicitation_v1"]` e responda aos quadros `elicitation`. |
| Um upload binário é rejeitado | Envie quadros de texto JSON; armazene a mídia fora de banda e envie referências de anexo. |

O servidor não tem TLS. `OCTOMIND_SERVER_TOKEN` autentica todos os clientes; sem ele, qualquer processo local pode conectar.
Use um proxy TLS autenticado em implantações remotas e uma fronteira de processo por identidade.

## Validação

- `message.session_id` e `command.session_id` precisam ser strings não vazias; `session.session_id` é opcional e é
  passado à preparação da sessão quando presente
- `session_id` precisa ser um nome simples: qualquer coisa com `/` ou `\`, e os nomes `.` e `..`, são rejeitados

- `content` não pode ser vazio, a menos que a mensagem leve ao menos um anexo
- `request_id` é opcional, mas quando fornecido não pode ser vazio nem passar de 256 bytes
- O `content` de uma mensagem é limitado a 10MB
- O `id` de anexo precisa ter exatamente 24 caracteres ASCII alfanuméricos
- Comandos precisam ser strings não vazias (sem o `/` inicial)
- `args` de comando é opcional
- `session.cwd`, quando presente, precisa ser um caminho absoluto de um diretório existente
- `session.role`, quando presente, não pode ser vazio
- `session.resume`, quando presente, precisa de um `stream` não vazio e um `after` numérico
- `cancel.session_id`, `close.session_id` e `run_log.session_id` não podem ser vazios
- `elicitation_response.session_id` e `elicitation_response.id` não podem ser vazios; `result.action` é `accept`,
  `decline` ou `cancel`
- `run_log.run_id` precisa ser um ID de execução de tap gerado

Um quadro JSON malformado retorna um `error` com mensagem que começa com `Invalid JSON:` e a conexão **continua aberta** —
o mesmo vale para falhas de validação, então os clientes podem se recuperar e continuar enviando.

### Limites de transporte

Além da validação de conteúdo, a camada de transporte aplica:

- **Tamanho máximo de quadro e mensagem: 10MB.** Quadros/mensagens maiores são rejeitados pela camada WebSocket.
- **Entrada pendente: 256 quadros ou 10 MiB por conexão.** O excesso recebe um erro com o `request_id` quando
  informado. Quadros já na fila mantêm a ordem; cancelamento e respostas de elicitação continuam disponíveis.
- **Fila de saída: 8192 quadros em buffer ou 16 MiB por conexão**, com o limite de bytes cobrindo também o quadro sendo gravado. Um cliente
  que ultrapasse qualquer limite é desconectado; o turno em execução continua e guarda a saída para a retomada do stream.
- **64 conexões abertas**, com prazo de handshake de 10 segundos. Outras conexões esperam capacidade. Uma conexão que fecha
  durante um turno libera seu lugar antes de o turno terminar.
- **64 requisições em andamento.** Uma mensagem, um comando ou a preparação de uma sessão conta até terminar, mesmo que o cliente
  se desconecte. No limite, uma nova requisição é recusada com `server_busy`. O bind de uma sessão já carregada continua
  funcionando, a menos que seja o primeiro dela com `oauth_redirect_uri`.
- **128 sessões carregadas.** Sessões existentes podem reconectar mesmo na capacidade. Carregar outra exige um quadro `close` de
  uma sessão ociosa; só desconectar mantém o estado da sessão e as devoluções em segundo plano disponíveis.
- **Quadros sem máscara são rejeitados.** Pela especificação, quadros de cliente precisam ser mascarados; clientes padrão fazem isso sozinhos.
- **Ping/Pong:** o servidor responde a quadros `Ping` do cliente com `Pong` para manter a conexão viva — também enquanto um
  turno roda.
- **Close:** um quadro `Close` do cliente é respondido com o quadro de fechamento do próprio servidor antes de o socket terminar.

Processos de agente WebSocket e ACP que usam o mesmo diretório de runtime do SO compartilham um único dono do modelo de embedding. Outros
processos conectam a esse dono sem carregar pesos. O cache de vetores de cada processo guarda no máximo 8192 vetores;
o serviço admite 16 clientes simultâneos, limita linhas de protocolo a 8 MiB e divide requisições em lotes de 256 textos.
Se um dono sair, o cliente reelege após uma falha de transporte e reenvia uma vez a inferência somente leitura.

## Veja também

- [Protocolo ACP](02-acp-protocol.pt-br.md) — transporte stdio alternativo.
- [Código do protocolo](../../src/protocol.rs) e [código do servidor](../../src/websocket/server.rs).
- [Flags da CLI](../../src/commands/server.rs), [caminhos](../../src/directories.rs) e [filtro
  de logs](../../src/logging/tracing_setup.rs).

- [Saída estruturada](../usage/11-structured-output.pt-br.md) — o modo de saída JSONL compartilha este mesmo schema `ServerMessage`.
- [Comandos de sessão](../reference/02-session-commands.pt-br.md) — os comandos usáveis pelo canal `command`.
