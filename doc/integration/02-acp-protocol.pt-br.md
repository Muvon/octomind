# Protocolo ACP: rode o Octomind como um agente Agent Client Protocol

O Agent Client Protocol (ACP) permite que o Octomind rode como subagente JSON-RPC sobre stdio para integração com editores e
delegação entre agentes.

Nesta página o Octomind é o agente que outro programa executa. A direção oposta, em que o Octomind executa o Claude Code,
o Codex e outros programas para o seu app, está em [Motores externos](06-outside-engines.pt-br.md).

O ACP oferece:

- Comunicação JSON-RPC sobre stdio
- Execução de ferramentas com resultados em streaming
- Suporte a comandos com barra (conjunto anunciado) e um método programático de [comandos de extensão](#comandos-de-extensão)
- Injeção de servidores MCP pelo host (Stdio/HTTP)
- Gerenciamento do ciclo de vida da sessão
- Relato de [uso de custo/tokens](#canal-lateral-de-uso-de-custo-e-tokens) fora de banda via `_meta`

## Iniciar um agente ACP

```bash
octomind acp --name editor-session
```

| Flag | Descrição |
|------|-------------|
| `TAG` | Nome de agente ou de papel. Omita para `default` (o valor distribuído é `assistant`). |
| `--readonly` | Oferece e roda só ferramentas cuja anotação MCP `readOnlyHint` é true; uma ferramenta sem dica conta como mutável. Uma sessão somente leitura não pode delegar. O modo é fixo na sessão e restaurado na retomada. |
| `--name`, `-n` | Nome de sessão preferido para o próximo `new_session` |
| `--resume`, `-r` | Retoma uma sessão específica pelo nome no `new_session` |
| `--resume-recent` | Retoma a sessão mais recente do CWD no `new_session` |
| `--model`, `-m` | Sobrescreve o modelo em todas as sessões |
| `--effort` | Sobrescreve o esforço de raciocínio em todas as sessões: `none`, `low`, `medium`, `high`, `xhigh` ou `max` |
| `--sandbox` | Restringe a escrita no sistema de arquivos ao diretório de trabalho atual e a alguns outros caminhos, como `~/.local/share`, `~/.npm` e pastas temporárias |

O agente lê mensagens JSON-RPC do stdin e grava respostas no stdout. O runtime ACP inicializado envia
diagnósticos a arquivos no diretório de dados:

| Arquivo | Conteúdo |
|------|----------|
| `acp-debug.log` | Saída de tracing da sessão ACP (controlada por `RUST_LOG` / `log_level` da configuração) |
| `acp-errors.jsonl` | Destino estruturado de erros em JSONL para análise programática de erros de protocolo |
| `acp-init-errors.log` | Reserva para falhas que acontecem *antes* de o log estar de pé (inicialização de tracing / destino de erros). Gravado direto, sem formatação. |

O diretório de dados é `OCTOMIND_DATA_DIR`, ou `~/.local/share/octomind` no macOS/Linux e `%LOCALAPPDATA%/octomind` no
Windows; os arquivos acima ficam no diretório `logs/` dele. Deixe o stdout só para JSON-RPC. Capture o stderr à parte,
porque falhas de CLI/bootstrap podem escrever ali antes de o log ACP começar.

```bash
RUST_LOG=debug octomind acp --name editor-session 2>acp-startup.log
```

No Unix, confirme que o processo em execução é o Octomind 0.80.2 ou mais novo; versões antigas podem encerrar com SIGHUP.
Depois envie `kill -HUP <pid>` ao processo ACP após salvar a configuração. A conexão stdio continua aberta e
o trabalho em andamento segue. Sessões novas e o próximo turno usam as mudanças aceitas. Uma sessão existente recebe uma atualização de
pensamento do agente quando aplica a [recarga](../usage/03-configuration.pt-br.md#recarregar-um-processo-em-execução-unix); procure no log ACP
recargas rejeitadas.

> O servidor WebSocket e o agente ACP partem dos mesmos eventos internos, então as chamadas de ferramenta levam as mesmas
> informações. O ACP as envia como notificações `session/update`. Veja [Servidor WebSocket](01-websocket-server.pt-br.md)
> para os eventos.

Por exemplo, retome uma sessão nomeada e sobrescreva o modelo:

```bash
octomind acp assistant --resume editor-session --model octohub:auto
```

Ou retome a sessão mais recente do diretório informado pelo host:

```bash
octomind acp --resume-recent --sandbox
```

## Injeção de servidores MCP

Hosts podem injetar servidores MCP adicionais ao criar uma sessão (`session/new` ou `session/load`). Os servidores injetados
ficam disponíveis para essa sessão junto com os configurados, permitindo que editores forneçam à IA ferramentas específicas do projeto (por exemplo,
servidores de linguagem, bancos de dados do projeto).

Semântica da injeção:

- **Transportes**: são aceitos servidores `Stdio` e `HTTP` (timeout fixo de 30s, filtro de ferramentas por servidor vazio; os filtros
  de ferramentas do papel continuam valendo). `SSE` e transportes desconhecidos são pulados em silêncio com uma linha de log.

- **Por sessão**: a injeção não muda seu arquivo de configuração nem a configuração base. Os processos MCP e o registro de
  ferramentas continuam compartilhados dentro do processo do agente, então isso não separa credenciais nem processos.

- **Deduplicados por nome**: um servidor cujo nome já existe não é adicionado de novo.
- **Campos ignorados**: `env` de Stdio e `headers` de HTTP injetados não são copiados para a configuração do servidor no Octomind. Coloque
  as credenciais no ambiente do agente ou no servidor MCP configurado.

Para um servidor MCP HTTP já escutando localmente, o payload de criação é:

```json
{"jsonrpc":"2.0","id":9,"method":"session/new","params":{"cwd":"/tmp","mcpServers":[{"type":"http","name":"project-tools","url":"http://127.0.0.1:9000/mcp","headers":[]}]}}
```

## Fluxo do protocolo

Cada passo indica quem age — **(host)** = o editor/cliente pai, **(agente)** = Octomind.

1. **(host)** Inicia `octomind acp [TAG]` como subprocesso.
2. **(host → agente)** `initialize`: o host envia as capacidades; o agente responde com `ProtocolVersion::LATEST`, suas
  capacidades, a identidade do agente e um marcador de extensão `octomind.dev` (veja [Capacidades do agente](#capacidades-do-agente)).

3. **(host → agente)** `authenticate`: necessário só quando um prompt falha com `auth_required` (`-32000`), o que acontece
  quando o modelo da sessão é `octohub:*`, `OCTOHUB_API_KEY` não está definida e `OCTOHUB_API_URL` não aponta para um
  hub auto-hospedado. As sessões ainda abrem e os comandos com barra ainda rodam sem login; só os prompts que vão ao modelo são
  recusados. O `initialize` anuncia um método, `octomind-login`; `authenticate` com ele abre o navegador para o
  fluxo de dispositivo do `octomind login` e retorna quando o código é confirmado. Outros provedores pegam credenciais do ambiente/configuração
  do agente.

4. **(host → agente)** Criação de sessão: `session/new` começa uma sessão nova; `session/load` retoma uma sessão específica
  pelo id, do disco. Veja [detalhes da criação de sessão](02-acp-protocol.pt-br.md) para a diferença de comportamento.

5. **(host ↔ agente)** Troca de mensagens: o host envia `session/prompt`; o agente transmite respostas como notificações
  `session/update`.

6. **(agente → host)** Execução de ferramentas: o agente anuncia chamadas como atualizações `ToolCall` e transmite resultados
  `ToolCallUpdate`.

7. **(host → agente)** Cancelamento: o host envia `session/cancel`; o prompt em andamento retorna `StopReason::Cancelled`.
8. **(host)** Encerramento: feche o stdin depois de enviar a última requisição. O agente espera o trabalho em segundo plano finito e
  os turnos de inbox resultantes antes de fechar o stdout e retornar. Continue lendo o stdout até o EOF. Não há RPC
  de encerramento dedicado.

### Exemplo de troca de mensagens

Use este cliente Python no diretório do seu projeto. Ele inicia o agente, espera cada resposta, imprime as atualizações e
usa o ID de sessão retornado. Cada linha leva um objeto JSON em UTF-8. Mantenha o stdin aberto até as respostas
pendentes chegarem.

```python
import json
import os
import subprocess

agent = subprocess.Popen(
    ["octomind", "acp", "--name", "editor-session"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8", bufsize=1,
)

def request(number, method, params):
    agent.stdin.write(json.dumps({
        "jsonrpc": "2.0", "id": number, "method": method, "params": params
    }) + "\n")
    agent.stdin.flush()
    for line in agent.stdout:
        message = json.loads(line)
        if message.get("id") == number:
            if "error" in message:
                raise RuntimeError(message["error"])
            return message["result"]
        print(json.dumps(message))
    raise RuntimeError("ACP closed before replying")

try:
    request(1, "initialize", {"protocolVersion": 1, "clientCapabilities": {}})
    session = request(2, "session/new", {"cwd": os.getcwd(), "mcpServers": []})
    session_id = session["sessionId"]
    print(request(3, "session/prompt", {
        "sessionId": session_id,
        "prompt": [{"type": "text", "text": "Explain src/main.rs"}],
    }))
finally:
    agent.stdin.close()
    for line in agent.stdout:
        print(line, end="")
    agent.wait()
```

Nos próximos exemplos de payload, troque `editor-session` pelo `sessionId` retornado pela requisição de criação do seu host.
Para retomar essa sessão salva, envie:

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"editor-session","cwd":"/tmp","mcpServers":[]}}
```

Defina `cwd` como o diretório absoluto do projeto que a sessão deve usar.

### Canal lateral de uso de custo e tokens

A variante padrão `UsageUpdate` do ACP não é usada. Em vez dela, o uso de tokens e custo é entregue fora de banda como uma
notificação `SessionInfoUpdate` com um objeto `octomind.usage` no `_meta` da notificação:

```json
{"jsonrpc":"2.0","method":"session/update",
 "params":{"sessionId":"editor-session",
   "update":{"sessionUpdate":"session_info_update"},
   "_meta":{"octomind.usage":{
     "session_tokens": 12000,
     "session_cost": 0.0,
     "input_tokens": 9000,
     "output_tokens": 3000,
     "cache_read_tokens": 0,
     "cache_write_tokens": 0,
     "reasoning_tokens": 0,
     "unpriced": false
   }}}}
```

`session_cost` conta as requisições cujo preço é conhecido. O objeto também traz `"unpriced": true` quando o preço de alguma requisição é
desconhecido, para que um agente pai saiba que o valor está incompleto.

Depois de um prompt normal de IA, o agente também emite metadados de notificação:

```json
{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"editor-session","update":{"sessionUpdate":"session_info_update"},"_meta":{"octomind.verified":false,"octomind.pending_work":false}}}
```

`octomind.verified` é true só quando um plugin informou o trabalho como verificado no fim do último turno; sem nenhum
plugin é false, e com plugins que não deram veredito é omitido. Não é prova de que todo requisito da tarefa passou. `octomind.pending_work` indica
trabalho assíncrono pendente e também aparece no `_meta` do resultado de um prompt bem-sucedido; só `end_turn` não significa que
o trabalho em segundo plano terminou. O monitor de inbox também emite esse campo depois de esvaziar o trabalho, então um cliente que mantenha
a entrada aberta pode ver quando esse trabalho fica ocioso.

Clientes que preservam o `_meta` do ACP podem ler essa extensão; clientes que descartam o `_meta` ainda recebem as atualizações normais
de sessão, mas não esse payload de uso.

O objeto `_meta` `octomind.evolution` ainda é definido para mudanças de ciclo de vida de comportamento fundamentado, com os campos action/id/name/kind/state/scope,
mas o código atual do octomind não produz esses eventos.

### Criação de sessão: `new_session` contra `load_session`

As duas chamadas rodam a sessão no modo de saída `websocket`, mesclam os servidores MCP injetados pelo cliente (veja [Injeção de
servidores MCP](#injeção-de-servidores-mcp)) e iniciam um [monitor de inbox em segundo plano](#monitor-de-inbox-em-segundo-plano). Elas diferem em
como escolhem a sessão:

- **`session/new`** cria uma sessão nova e, na **primeira** chamada, consome as sobrescritas de uso único da CLI `--name` /
  `--resume` / `--resume-recent`. Depois dessa primeira chamada, elas voltam ao padrão; chamadas `session/new`
  seguintes as ignoram.

- **`session/load`** sempre retoma o id de sessão específico informado pelo cliente, lido do disco. Não toca nas
  sobrescritas de uso único.

O valor de `--model` vale para **toda** sessão criada ou carregada durante a vida do agente.

### Conteúdo do prompt

Os blocos de conteúdo de `session/prompt` são mapeados assim:

- Blocos de **texto** e texto de recursos são unidos com quebras de linha na ordem original.
- **Recursos de texto embutidos** (incluindo arquivos mencionados com @ no editor) viram blocos cercados rotulados com a URI.
- **Links de recurso** com URIs `file://` locais são lidos como texto UTF-8 só quando o caminho canônico está dentro do
  diretório de trabalho da sessão. Travessia e symlinks para fora desse diretório são rejeitados. URIs não suportadas, arquivos
  ausentes, diretórios e UTF-8 inválido produzem uma nota curta no prompt em vez de serem descartados em silêncio.
- Blocos de **imagem** são todos anexados como imagens base64 inline (usando o `mimeType` de cada bloco).
- Blocos de **recurso** que carregam um recurso blob com tipo MIME `video/*` são anexados como vídeo (o ACP não tem bloco de vídeo
  nativo). Todos os vídeos são mantidos, na ordem. Áudio e outros recursos blob são ignorados.

Texto embutido e vinculado compartilham um orçamento por prompt: `mcp_response_tokens_threshold`, o mesmo teto de tokens que todo resultado
de ferramenta recebe (padrão `20000`; `0` o desativa). O texto além do orçamento é cortado com um aviso, e as leituras de arquivo param no
orçamento restante. Blocos de texto comuns e anexos de mídia não são truncados.

Para anexar uma imagem ou vídeo local de verdade, indente este código dentro do bloco `try` do cliente Python, antes do `finally`
(escolha um modelo que suporte a modalidade):

```python
import base64
from pathlib import Path

image_data = base64.b64encode(Path("screenshot.png").read_bytes()).decode("ascii")
print(request(6, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Describe this screenshot"},
        {"type": "image", "mimeType": "image/png", "data": image_data},
    ],
}))
video_data = base64.b64encode(Path("clip.mp4").read_bytes()).decode("ascii")
print(request(7, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Summarize this clip"},
        {"type": "resource", "resource": {
            "uri": "file:///tmp/clip.mp4", "mimeType": "video/mp4", "blob": video_data,
        }},
    ],
}))
```

Prompts só com recursos são processados normalmente. Se o prompt não tiver conteúdo suportado, o agente retorna imediatamente
`StopReason::EndTurn`.

## Casos de uso

### Integração com editores

Para configurações de inicialização em editores, veja [Integração com editores](../usage/12-editor-integration.pt-br.md).

> Nota de compatibilidade: dados de uso e de extensão são entregues pelo `_meta` do ACP. Clientes que encaminham o `_meta` os veem;
> clientes que removem o `_meta` ainda funcionam, mas não mostram esses campos.

### Delegação entre agentes

Numa execução de tap, o Octomind age como o **cliente ACP**:

1. Fixa o manifesto selecionado ao ID da nova execução e inicia um agente ACP com esse vínculo. Um papel da configuração local não pode substituir o manifesto selecionado.
2. Envia `initialize` (com `protocolVersion: 1`) — ele **não** chama `authenticate`.
3. Envia `session/new` com uma lista `mcpServers` vazia.
4. Envia `session/prompt` levando a tarefa como um único bloco de texto.
5. Acumula o texto de todo `agent_message_chunk` no resultado e encaminha eventos `session/update` intermediários
  (pensamento, chamadas e resultados de ferramentas) ao destino de notificação do pai, para o usuário ver o progresso do subagente
  ao vivo.

6. Espera o trabalho assíncrono pendente quando `octomind.pending_work` é true e então retorna o texto acumulado (mostrando
  qualquer erro de `session/prompt` em vez de uma string vazia).

O `initialize` tem timeout de 30 segundos: um agente responde assim que sabe seu papel. O `session/new` não tem limite
fixo, porque inicia os servidores MCP do papel e cada um tem o próprio `timeout_seconds`; a espera termina quando o
agente responde, sai ou a execução é cancelada. Binários ACP personalizados precisam responder às duas requisições antes de receber
a tarefa.

O agente de uma execução de tap, e o de uma entrada `[[commands]]` cujo `command` é `octomind acp <role>`, roda dentro do
próprio processo da sessão: numa thread própria, com as mesmas mensagens ACP enviadas por um pipe em memória em vez de stdio.
Nenhum processo é iniciado, e os servidores MCP que a sessão já roda são reutilizados. Um processo filho ainda é iniciado quando ele
veria algo que o processo da sessão não vê:

- o comando nomeia outro programa, ou um binário octomind com outro nome de arquivo;
- o agente roda em sandbox (`--sandbox`, ou `sandbox = true` na configuração) ou foi iniciado com `--resume-recent`;
- o `workdir` dele não é o diretório em que o processo da sessão roda, então carregaria outro `.env`;
- o papel configura um servidor MCP que já roda no processo da sessão com o mesmo nome e outro
  comando, URL ou ambiente;
- outro agente já é servido no processo da sessão com o mesmo nome de sessão.

Um agente servido assim grava o log em `acp-debug.log`, como um processo de agente, e nunca pergunta no
terminal: um valor `{{INPUT:KEY}}` ausente faz a execução falhar nomeando a chave. Duas coisas diferem de um processo filho.
Um servidor MCP que o agente inicia continua rodando até o processo da sessão sair, então uma execução posterior o reutiliza. E os
builds de release abortam em panic, então um panic dentro do agente também encerra o processo da sessão.

Em execuções de agentes de tap, `tap(action="send", session="RUN_ID", prompt="...")` enfileira outro `session/prompt` comum
na conexão filha existente. Os prompts rodam em sequência na mesma sessão filha. O pai mantém a entrada aberta
enquanto há prompt ou trabalho em segundo plano, depois drena os prompts aceitos antes de fechar a entrada e retornar a
resposta combinada. O resultado de `send` confirma o enfileiramento, não a conclusão.

## Monitor de inbox em segundo plano

As sessões ACP iniciam automaticamente uma task em segundo plano que monitora agendamentos e o inbox da sessão em busca de
mensagens enfileiradas internamente, como trabalho agendado, agentes em segundo plano, execuções de tap, skills, monitores, jobs desanexados e feedback de guardrails.
O ACP não inicia o `octomind send` nem os ouvintes de webhook usados pelo `octomind run`. Quando chega uma mensagem:

1. O monitor adquire a sessão (por um lock de exclusão por sessão, então nunca compete com um prompt simultâneo do usuário).
2. Mostra a mensagem injetada ao cliente como um `UserMessageChunk` prefixado com o rótulo de origem, por exemplo `[schedule
  abc12345] run the test suite`.

3. Processa a mensagem pelo pipeline completo de IA (chamadas de ferramentas, streaming etc.).
4. Transmite a resposta de volta ao cliente ACP.
5. Devolve a sessão ao pool.

O caminho de prompt também mostra o trabalho de inbox enfileirado como blocos de usuário rotulados pela origem, antes do novo prompt do usuário.

O monitor não faz polling. Ele enfileira as entradas de agendamento vencidas e ociosas, depois espera pelo próximo timer de
agendamento ou por uma nova mensagem no inbox. Ele sai quando a sessão é destruída.

## Elicitação MCP

Quando um servidor MCP pede entrada ao usuário no meio de uma chamada de ferramenta, o Octomind a encaminha ao cliente como uma
requisição ACP `elicitation/create`, limitada à sessão e à chamada que a disparou. Isso exige que o cliente
anuncie `clientCapabilities.elicitation` no `initialize`: com a capacidade `form`, requisições de formulário são encaminhadas;
requisições de URL também precisam da capacidade `url`. Sem a capacidade, a elicitação é recusada. A resposta do cliente,
`accept` (com conteúdo), `decline` ou `cancel`, volta ao servidor MCP sem mudanças.

## Comandos de extensão

Além dos comandos com barra enviados como prompts, um host pode invocar comandos de sessão programaticamente pelo método de extensão ACP
`octomind/command`.

> O `_` inicial faz parte do nome do método na transmissão. O agente compara com `_octomind/command`.

Na transmissão, inclua o sublinhado inicial e uma barra inicial no comando (diferente dos comandos WebSocket):

```json
{"jsonrpc":"2.0","id":8,"method":"_octomind/command","params":{"session_id":"editor-session","command":"/mcp","args":["list"]}}
```

**Requisição** (`CommandRequest`):

| Campo | Tipo | Notas |
|-------|------|-------|
| `session_id` | string | Sessão em que o comando roda |
| `command` | string | Comando a executar, por exemplo `/info` |
| `args` | string[] | Argumentos opcionais (padrão `[]`) |

**Resposta** (`CommandResponse`):

| Campo | Tipo | Notas |
|-------|------|-------|
| `success` | bool | Se o comando executou com sucesso |
| `output` | JSON \| null | Saída estruturada do comando, quando houver |
| `error` | string \| null | Mensagem de erro quando `success` é false |

Por exemplo, um comando tratado pode retornar:

```json
{"jsonrpc":"2.0","id":8,"result":{"success":true,"output":null,"error":null}}
```

O resultado do comando vira a resposta assim:

| Resultado do comando | Resposta |
|----------------|----------|
| Tratado | `success: true`, `output: null`, `error: null` |
| Tratado com saída | `success: true`, `output` = o JSON do comando |
| Exit, ou uma troca de sessão como `/new` | `success: true`, `output` = `{ "action": "exit" }` |
| Tratado como entrada do usuário (comando desconhecido) | `success: false`, `error` = `"Unknown command: <command>"` |

`/done` pelo método de extensão só comprime: ele ignora os `args` finais. Envie `/done` em `session/prompt` quando quiser
que as instruções finais sejam processadas. Os outros comandos de sessão, como `/status`, funcionam por qualquer um dos canais:

```json
{"jsonrpc":"2.0","id":10,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/status agents"}]}}
```

## Cancelamento

Uma notificação `session/cancel` manda a sessão visada parar a operação em andamento. O prompt pendente então retorna
`StopReason::Cancelled` em vez de `StopReason::EndTurn`. O agente roda em uma única thread, então a parada só faz efeito
quando a operação em execução voltar a esperar (por exemplo, pela rede).

Envie o cancelamento sem ID de requisição JSON-RPC enquanto um prompt roda:

```json
{"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":"editor-session"}}
```

Prompts e comandos de extensão da mesma sessão esperam no mesmo lock de exclusão. O cancelamento sinaliza a operação
ativa; falhas de API ainda podem retornar um erro JSON-RPC em vez de um resultado cancelado bem-sucedido.

## Perguntas comuns

| Sintoma | O que verificar |
|---------|---------------|
| O comando aparece no editor, mas não faz nada ali | `/clear` e `/copy` agem na máquina do agente. `/new` só informa um pedido de saída. |
| O host espera para sempre depois de `/exit` | `/exit` informa a intenção; feche o stdin do subprocesso para encerrar o ACP. |
| O webhook não recebe requisições | O ACP não tem a flag `--hook` e não inicia ouvinte HTTP; use o daemon do run. |
| Método de extensão não encontrado | Envie `_octomind/command` na transmissão e `/info` ou outro comando com barra. |
| Sem dados de uso ou verificação | Preserve `params._meta` nas notificações e `result._meta` nos resultados. |
| Sem resposta na inicialização | Inspecione os três arquivos de log acima e o stderr de bootstrap capturado. |

## Capacidades do agente

A resposta de `initialize` anuncia:

- **Versão do protocolo**: `ProtocolVersion::LATEST` (a versão mais nova que o crate `agent_client_protocol` incluído
  suporta).

- **Identidade do agente**: `agentInfo` = `{ name: "octomind", version: <crate version> }`.
- **Gerenciamento de sessão**: `loadSession: true` — `session/new` e `session/load` (retomada pelo id de sessão) são
  suportados.

- **Prompt**: `image: true` (imagens base64 inline) e `embeddedContext: true` (recursos de texto embutidos e vídeo
  — veja [Conteúdo do prompt](#conteúdo-do-prompt)).

- **MCP**: `http: true` — o transporte HTTP é anunciado para os clientes oferecerem servidores MCP HTTP. SSE **não** é suportado e
  esses servidores são pulados em silêncio.

- **Cancelamento**: prompts em andamento podem ser cancelados.
- **Comandos de extensão**: `_meta["octomind.dev"] = { commands: true }` sinaliza suporte ao método de extensão
  `octomind/command` (veja [Comandos de extensão](#comandos-de-extensão)).

## Comandos com barra anunciados

Depois que uma sessão é criada, o agente envia um `AvailableCommandsUpdate` listando os comandos com barra que o cliente pode oferecer.
Os nomes são enviados **sem** o `/` inicial (o cliente o coloca na exibição). Este é o conjunto anunciado pelo ACP e é
distinto do conjunto completo de comandos da CLI interativa:

| Comando | Dica de entrada | Descrição |
|---------|-----------|-------------|
| `help` | — | Mostra os comandos disponíveis |
| `role` | `<role_name>` | Ver ou trocar o papel atual |
| `model` | `<provider:model>` | Ver ou trocar o modelo de IA atual |
| `done` | — | Força a compressão do contexto da conversa; com um plugin que aprende com as sessões, também inicia a extração de lições em segundo plano |
| `info` | — | Mostra o detalhamento de tokens e custo desta sessão |
| `clear` | — | Limpa a tela |
| `copy` | `[last\|assistant\|user\|all]` | Copia a última resposta para a área de transferência |
| `context` | `[all\|assistant\|user\|tool\|large]` | Mostra o contexto da sessão |
| `list` | `[page]` | Lista todas as sessões disponíveis |
| `new` | `[title]` | Só informa um pedido de saída; crie sessões com `session/new` |
| `rename` | `[title]` | Define o título de exibição da sessão (sem título, limpa) |
| `reply` | `[N\|words]` | Devolve uma resposta anterior como texto citado |
| `run` | `<command_name>` | Roda uma camada de comando |
| `workflow` | `<workflow_name> [input]` | Lista os workflows do tap ou roda um |
| `mcp` | `[info\|list\|full\|health\|dump\|validate]` | Gerenciamento de servidores MCP |
| `plan` | — | Mostra o plano atual |
| `prompt` | `[template_name]` | Gerencia templates de prompt |
| `image` | `<path>` | Anexa uma imagem à próxima mensagem |
| `video` | `<path>` | Anexa um vídeo à próxima mensagem |
| `loglevel` | `[none\|info\|debug]` | Define o nível de log |
| `report` | `[day\|week\|month] [here]` | Gera um relatório detalhado de uso desta sessão; `day`, `week` e `month` cobrem sessões interativas da CLI por dia e projeto, `here` só o projeto atual |
| `skill` | `[name\|pattern\|page]` | Lista, filtra ou alterna skills |
| `effort` | `[none\|low\|medium\|high\|xhigh\|max]` | Ver ou trocar o nível de esforço de raciocínio |
| `schedule` | `[list\|add\|remove\|edit] [<id>] [when=...] [message=...] [every=...]` | Agenda uma mensagem para ser injetada no futuro |
| `status` | `[agents\|monitors\|jobs]` | Mostra agentes ativos, jobs MCP e monitores de comando |
| `share` | — | Envia a sessão e mostra uma URL compartilhável |
| `analyze` | — | Mostra a URL de um visualizador web para a sessão; ela só funciona na máquina do agente |
| `usage` | — | Mostra gasto e cotas da conta Octomind conectada |
| `login` | — | Inicia o fluxo de login da conta Octomind |
| `exit` | — | Informa pedido de saída; o host continua dono do encerramento do subprocesso |

Os comandos com barra são enviados como texto comum de `session/prompt`, conforme a especificação ACP. O agente intercepta todo prompt que começa
com `/` *antes* do pipeline de IA, roda-o pelo handler de comandos de sessão e transmite o resultado como um
`agent_message_chunk`. `/done` (opcionalmente com instruções finais, por exemplo `/done now write tests`) é interceptado
primeiro: comprime a conversa, informa um bloco de status e — se houver instruções finais — segue
para processá-las como um prompt normal.

Por exemplo, peça informações de MCP pelo canal de prompt:

```json
{"jsonrpc":"2.0","id":5,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/mcp list"}]}}
```

Veja a referência de [Comandos de sessão](../reference/02-session-commands.pt-br.md) para exemplos de argumentos. Plugins podem
adicionar os próprios comandos à lista. `/done` comprime a conversa, e um plugin que aprende com as sessões também inicia a
extração de lições. `clear` e `copy` rodam na máquina do agente: eles não limpam seu editor nem copiam para a área de
transferência dele. `/reply` retorna a resposta citada como texto JSON; ele não consegue preencher a entrada do editor.

## Contexto de sessão passado a servidores MCP downstream

Isto **não** faz parte do handshake ACP com o host. São informações de cliente que o Octomind envia aos servidores MCP
downstream. Requisições MCP modernas as levam por requisição (cada chamada de ferramenta nomeia a própria sessão, mesmo numa conexão
compartilhada); o caminho legado as leva no `initialize`. Nos dois casos, `capabilities.experimental.session` tem
este formato:

```json
{
  "capabilities": {
    "experimental": {
      "session": {
        "role": "developer",
        "spec": "general",
        "project": "3f9a2c71d04b8e65",
        "session_id": "editor-session",
        "workdir": "/home/me/my-project",
        "git": true,
        "shell": true,
        "context_epoch": 1760697600000000000
      }
    }
  }
}
```

`project` é o `octolib::utils::path_to_id` com hash de `workdir`, `workdir` é o diretório âncora da sessão,
`git` diz se o próprio `workdir` é a raiz de um repositório git, `shell` diz se a sessão pode chamar a ferramenta
`shell` daquele servidor, e `context_epoch` (só requisições modernas) muda
sempre que o modelo perde resultados de ferramentas que recebeu. Os detalhes dos campos e as regras que os servidores seguem estão em
[Desenvolvimento de servidores MCP](../dev/03-mcp-server-development.pt-br.md#contexto-de-sessão-para-servidores-externos).

## Veja também

- [Implementação ACP](../../src/acp/agent.rs), [despacho de extensão](../../src/acp/commands.rs) e [flags
  da CLI](../../src/commands/acp.rs).

- [Handlers de comandos compartilhados](../../src/session/chat/session/commands/mod.rs) e [cliente
  de subprocesso ACP](../../src/acp/driver.rs).

- [Servidor WebSocket](01-websocket-server.pt-br.md) — transporte por quadros JSON e formatos de eventos compartilhados.
- [Modo daemon e hooks de webhook](03-daemon-and-hooks.pt-br.md) — injeção externa com `run`.
- [Integração com editores](../usage/12-editor-integration.pt-br.md) — configuração do editor.
- [Comandos de sessão](../reference/02-session-commands.pt-br.md) — argumentos e exemplos de comandos.
