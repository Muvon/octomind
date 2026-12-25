# Modo daemon e hooks de webhook: rode um agente de IA em segundo plano

Rode o Octomind como uma sessão daemon persistente que reage a eventos externos, usando `octomind send` ou hooks de webhook HTTP
para enfileirar trabalho. Este guia é para quem cria automações.

## Modo daemon

Inicie, de um terminal, uma sessão que continua viva depois de processar, aceitando mensagens injetadas:

```bash
octomind run --name ci-watcher --daemon --format jsonl
```

| Flag | Finalidade |
|------|---------|
| `--name` | Opcional. Sem ele, a sessão recebe um nome gerado automaticamente. Dê um nome estável se quiser injetar mensagens com `octomind send`. |
| `--daemon` | Mantém a sessão viva depois do primeiro turno, esperando mensagens injetadas. |
| `--format <plain\|jsonl>` | Seleciona saída não interativa quando o stdin é um terminal. `jsonl` é recomendado para consumidores programáticos; `plain` também funciona. |
| `--hook <NAME>` | Ativa um ouvinte de webhook configurado. Pode repetir. |

`--daemon` tem efeito no loop não interativo. Uma sessão é não interativa quando você passa qualquer valor de `--format` ou
quando o stdin não é um TTY. A partir de um terminal,
portanto, passe `--format plain` ou `--format jsonl`; com stdin por pipe, `--format` é opcional.

Para um pipeline, serviço ou job de shell em segundo plano, forneça um prompt inicial não vazio. O processo lê o stdin até o EOF
antes de iniciar os ouvintes; `/dev/null` e pipes vazios falham mesmo com `--daemon`. `--daemon` mantém o processo vivo, mas
não o desanexa do seu terminal:

```bash
printf '%s\n' 'Wait for CI events and summarize each event.' | \
  octomind run --name ci-watcher --daemon --format jsonl >ci-watcher.jsonl 2>ci-watcher.log &
ci_watcher_pid=$!
```

Quando terminar com esse processo em segundo plano, pare-o no mesmo shell:

```bash
kill -TERM "$ci_watcher_pid"
```

No Unix, o SIGTERM limpa os servidores MCP e sai com status 130. É o encerramento do processo, não um pedido para terminar
o turno de IA atual; pode deixar um arquivo IPC para limpeza no próximo bind.

Sem `--daemon`, uma execução não interativa ainda espera agendamentos pendentes, monitores que têm um timeout, jobs de
shell desanexados e execuções de tap, e sai quando terminam. Ela não espera um monitor persistente. Com `--daemon`, uma
chamada ao modelo que falha é relatada e o daemon continua escutando, embora erros de inicialização e alguns outros ainda
encerrem o processo.

### Outras sessões de longa duração em segundo plano

`octomind run --daemon` não é o único ponto de entrada de longa duração — `octomind server` (WebSocket) e `octomind acp` também
rodam sessões persistentes. Mas eles chegam até você de outro jeito:

- **`octomind server`** — um servidor WebSocket (veja [Servidor WebSocket](01-websocket-server.pt-br.md)). Os clientes enviam mensagens
  pela conexão WebSocket; não há socket de injeção nem suporte a `--hook`.

- **`octomind acp`** — a ponte Agent Client Protocol. O cliente ACP comanda a sessão por stdio; `octomind acp`
  não tem a flag `--hook` e não expõe um socket do `octomind send`.

Todos os pontos de entrada usam a mesma fila de mensagens interna, mas só o `octomind run` abre o `octomind send` externo
e os ouvintes de webhook `--hook` descritos abaixo.

No Unix, confirme que o processo em execução é o Octomind 0.80.2 ou mais novo; versões antigas podem encerrar com SIGHUP.
Depois de salvar a configuração, envie `kill -HUP <pid>` ao processo daemon. O daemon e qualquer turno em andamento
continuam rodando; o próximo turno de inbox usa as mudanças aceitas. Uma recarga rejeitada mantém a última configuração aceita, e
mudanças nas definições de webhook (`[[hooks]]`) exigem reinício. Veja [recarregar a configuração](../usage/03-configuration.pt-br.md#recarregar-um-processo-em-execução-unix).

### Enviar mensagens

Injete uma mensagem numa sessão em execução pelo nome. Passe-a como argumento ou por pipe no stdin:

```bash
# As an argument
octomind send --name ci-watcher "Check the build status"

# Or piped from stdin
echo "Check the build status" | octomind send --name ci-watcher
```

Um envio bem-sucedido significa que a mensagem está na fila, não que a IA respondeu; leia a saída do daemon para ver a
resposta. O ouvinte responde com `ok\n` em caso de sucesso ou `error: ...\n` em caso de falha, e o `send` sai com código
diferente de zero em um erro. Se nenhuma sessão com esse nome estiver rodando, o `send` falha na hora. O endpoint no erro
depende do seu diretório de runtime e do ID de usuário:

```text
no running session named 'ci-watcher' (socket not found at "/tmp/octomind-1000/ci-watcher.sock")
```

### Endpoints IPC

Cada sessão em execução expõe um endpoint IPC por nome, ao qual o `octomind send` se conecta:

| Plataforma | Endpoint | Extra |
|----------|----------|-------|
| Unix (macOS/Linux) | Socket Unix em `$XDG_RUNTIME_DIR/octomind/<name>.sock` (reserva: `<system tmp>/octomind-<uid>/<name>.sock`) | PID gravado em `<name>.pid` |
| Windows | Named pipe `\\.\pipe\octomind-<name>` | — |

Nomes longos de socket Unix são encurtados e recebem um sufixo com hash para caber no limite de caminho da plataforma; o `send` deriva o mesmo
nome de arquivo. Rode o remetente como o mesmo usuário do SO, com o mesmo ambiente de runtime. `OCTOMIND_DATA_DIR` não muda o local
desses endpoints locais ao host. Evite dois processos `run` vivos com o mesmo nome de sessão.

Esses arquivos são criados no início da sessão e limpos automaticamente quando ela sai (um socket obsoleto de uma queda é removido
no próximo bind). A mensagem injetada é aparada; uma mensagem vazia é rejeitada com `error: empty message`.

## Hooks de webhook

Um hook é um ouvinte HTTP. Ele passa o corpo de cada requisição ao seu script e adiciona a saída do script à sessão como
uma mensagem.

### Configuração

O exemplo em Bash abaixo precisa de `jq` e cria um script executável local. Rode-o no diretório de onde você vai iniciar
o daemon:

```bash
mkdir -p hooks
cat >hooks/process-github-push.sh <<'SH'
#!/bin/bash
set -euo pipefail
jq -er '"New push to \(.repository.full_name) (\(.ref | sub("^refs/heads/"; ""))) by \(.pusher.name): \(.commits | length) commit(s). Please review the changes."'
SH
chmod +x hooks/process-github-push.sh
```

Adicione esta entrada ao seu `config/config.toml` no diretório de dados do Octomind (`OCTOMIND_DATA_DIR`, ou
`~/.local/share/octomind` no macOS/Linux e `%LOCALAPPDATA%/octomind` no Windows). Caminhos relativos de script são resolvidos a partir do
diretório em que o processo foi iniciado; use um caminho absoluto em implantações de serviço.

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/process-github-push.sh"
timeout = 30
```

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `name` | string | obrigatório | Identificador único do hook (referenciado por `--hook`). Precisa ser único entre os `[[hooks]]`. |
| `bind` | string | obrigatório | `address:port` do ouvinte HTTP. Precisa ser um endereço de socket válido e único entre os `[[hooks]]`. |
| `script` | string | obrigatório | Caminho do script executável |
| `timeout` | u64 | 30 | Timeout do script em segundos (precisa ser > 0, máximo 3600) |

> **Validação na inicialização.** A validação da configuração rejeita nomes de hook duplicados, endereços de bind duplicados, endereços
> vazios/inválidos e timeouts fora de `1..=3600`. Quando um hook é ativado, ele é validado de novo antes do bind: o endereço
> precisa ser válido, o script precisa existir e ser um arquivo comum e, no Unix, precisa ser executável (`chmod +x`). Qualquer
> falha aborta o início da sessão, então um `chmod +x` faltando é um erro de inicialização, e não algo que simplesmente não faz nada sem avisar.

### Ativar hooks

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push
```

Para ativar dois ouvintes, primeiro adicione outra entrada de configuração com nome e endereço de bind únicos:

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/process-github-push.sh"
timeout = 30
```

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push --hook github-push-secondary
```

Esses exemplos de inicialização presumem stdin de terminal. Use o pipeline não vazio mostrado acima para um serviço em segundo plano. Só
o `run` inicia esses ouvintes; veja a comparação de transportes acima.

### Interface do script

Só requisições **POST** chamam o script. Requisições que não sejam POST são rejeitadas com `405` *antes* de o script ser iniciado,
então `HOOK_METHOD` (veja abaixo) é na prática sempre `POST`.

Quando chega um POST:

| Canal | Conteúdo |
|---------|---------|
| **stdin** | Corpo bruto da requisição HTTP |
| **stdout** | Mensagem a injetar na sessão (em exit 0) |
| **stderr** | Informação de erro (registrada quando o código de saída é diferente de zero) |

**Códigos de saída:**

- `0` — sucesso. O stdout é **aparado** (espaços no início/fim removidos) e injetado como mensagem de usuário. Se o stdout
  ficar **vazio depois de aparado, nada é injetado** e o ouvinte retorna `204` — mesmo em exit 0.

- Diferente de zero — falha. O stderr é registrado e o ouvinte retorna `500`.

### Contrato da resposta HTTP

Remetentes externos (GitHub, Slack etc.) podem interpretar estes códigos de status:

| Status | Significado |
|--------|---------|
| `200 ok` | O script deu certo; o stdout aparado foi injetado na sessão |
| `204` | O script deu certo, mas a saída ficou vazia; nada injetado |
| `400` | Falha ao ler o corpo da requisição |
| `413` | Corpo da requisição maior que 10 MiB (script não executado) |
| `405` | Requisição não POST rejeitada (script não executado) |
| `500` | O script não iniciou, teve erro de E/S ou saiu com código de saída diferente de zero |
| `504` | O script passou de `timeout` segundos e foi morto |

> **Depurando “por que minha mensagem não foi injetada?”** Se o remetente registra um `204`, o script rodou bem, mas não imprimiu nada
> (depois de aparado) — confira se ele realmente imprime uma mensagem. Um `405` significa que a requisição chegou ao ouvinte, mas não era
> um POST.

### Variáveis de ambiente

Disponíveis para os scripts de hook:

| Variável | Descrição |
|----------|-------------|
| `HOOK_NAME` | Identificador do hook |
| `HOOK_METHOD` | Método HTTP — sempre `POST` (requisições não POST nunca chegam ao script) |
| `HOOK_PATH` | Caminho da requisição |
| `HOOK_QUERY` | Query string |
| `HOOK_CONTENT_TYPE` | Cabeçalho Content-Type |
| `HOOK_SESSION` | Nome da sessão |
| `HOOK_HEADER_*` | Cada cabeçalho HTTP (em maiúsculas, hifens viram sublinhados) |

### Testar um payload de push do GitHub

Com o daemon rodando, envie um evento de teste local de outro terminal:

```bash
curl -i 'http://127.0.0.1:9876/push?source=local' \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' \
  --data '{"repository":{"full_name":"example/demo"},"ref":"refs/heads/main","pusher":{"name":"alice"},"commits":[{"id":"abc123"}]}'
```

Espere HTTP `200` com `ok`, seguido de um turno injetado na saída do daemon. O script pode ler o cabeçalho personalizado como
`HOOK_HEADER_X_GITHUB_EVENT`, o caminho como `HOOK_PATH=/push` e a query como `HOOK_QUERY=source=local`. Todos os caminhos
aceitam POST; não há filtro de rota configurado. O ouvinte não valida assinaturas de webhook nem oferece
TLS/autenticação. Este exemplo local não faz validação de assinatura; adicione-a no seu script ou proxy antes de
aceitar eventos remotos. Um `200` do hook significa que a mensagem está na fila, não que a IA terminou.

## Inbox unificado

Toda mensagem injetada vai para o inbox, uma fila que cada sessão tem só para si. Uma mensagem nova acorda uma sessão
ociosa.

**Origens de mensagem:**

- **Schedule** — mensagens agendadas pela ferramenta `schedule`
- **Monitor** — lotes limitados de saída da ferramenta `monitor`
- **BackgroundJob** — jobs de shell desanexados concluídos
- **TapRun** — jobs de execução de tap concluídos
- **Skill** — ativações de skills que exigem injeção de conteúdo
- **SkillValidator** — resultados de validação de skills
- **Inject** — injeção externa via `octomind send`
- **Webhook** — requisições de webhook HTTP
- **GuardrailHook** — saída de um script `[[hook]]` de guardrail pós-resultado (veja
  [Guardrails](../usage/18-guardrails.pt-br.md))

- **GuardValidator** — saída de um `[[validator]]` de guardrail de fim de turno (veja [Guardrails](../usage/18-guardrails.pt-br.md))

Entre os turnos, o Octomind pega mensagens da frente da fila. Resultados de trabalho em segundo plano que vêm em sequência
podem dividir um turno de IA; cada mensagem de `send` ou webhook ganha um turno próprio. Durante um turno, o Octomind pode
pegar um resultado em segundo plano mais atrás na fila e deixar suas mensagens novas esperando. A saída pendente do mesmo
monitor é mesclada e tem tamanho limitado. Portanto, não conte com um evento por turno nem com ordem de chegada estrita.

## Perguntas comuns

| Sintoma | O que verificar |
|---------|---------------|
| `No input provided via stdin` | Passe por pipe um prompt inicial não vazio; stdin vazio é rejeitado mesmo para um daemon. |
| `send` não encontra a sessão | Use uma sessão `run` ativa, o nome exato, o mesmo usuário do SO e o mesmo diretório de runtime. |
| O hook falha na inicialização | Verifique nome/bind únicos, um script executável existente e uma porta livre. |
| HTTP `204` | O script emitiu só espaços ou nenhum stdout; imprima a mensagem que quer injetar. |
| HTTP `405` | Envie POST, como no exemplo `curl --data` acima. |
| HTTP `500` ou `504` | Inspecione o stderr do script e o timeout; o timeout cobre a E/S do script, não o envio do corpo da requisição. |
| HTTP `200`, mas ainda sem resposta da IA | A mensagem está na fila; inspecione o stream do daemon e o trabalho atual. |

## Veja também

- [Flags do run](../../src/commands/run.rs), [início dos ouvintes](../../src/session/chat/session/main_loop.rs) e [comando
  send](../../src/commands/send.rs).

- [Implementação do hook HTTP](../../src/session/webhook_listener.rs), [validação de hooks](../../src/config/validation.rs)
  e [agrupamento do inbox](../../src/session/inbox.rs).

- [Hooks personalizados](../use-cases/09-custom-hooks.pt-br.md) — mais exemplos de scripts de hook.
- [Servidor WebSocket](01-websocket-server.pt-br.md) — sessões remotas por WebSocket.
- [Protocolo ACP](02-acp-protocol.pt-br.md) — sessões stdio e atualizações de inbox em segundo plano.
- [Guardrails](../usage/18-guardrails.pt-br.md) — scripts de guardrail, distintos dos `[[hooks]]` HTTP.
