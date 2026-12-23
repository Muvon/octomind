# Webhooks orientados a eventos: rode um agente de IA em eventos do GitHub

Use este guia para conectar eventos HTTP externos, como webhooks do GitHub, a uma sessão persistente do Octomind que roda um
agente de IA. Ele cobre scripts de webhook, inicialização do daemon, mensagens manuais e solução de problemas de entrega.

## Primeiros passos

Os exemplos de shell exigem Bash, `jq` e um Octomind instalado e autenticado. Comece no checkout que o agente deve
inspecionar; receber um webhook não busca nem atualiza esse checkout.

### Arquitetura

```text
GitHub/Slack/PagerDuty
    |
    | HTTP POST
    v
Webhook Hook (HTTP listener on port 9876)
    |
    | stdin: raw HTTP body
    v
Hook Script (github-push.sh)
    |
    | stdout: message for AI (only on exit 0)
    v
Daemon Session Inbox
    |
    v
AI processes event, takes action
```

O **inbox** é a fila de eventos pendentes do daemon. Quando um script de hook sai com 0 e saída não vazia, esse stdout é
adicionado à sessão como a **próxima mensagem de usuário** — a IA responde a ela no próximo turno, como se você a tivesse digitado
de forma interativa. O daemon processa cada evento externo como um turno de usuário separado quando ele chega ao início da fila.

## Escreva um script de hook

Crie `hooks/github-push.sh` no checkout com o conteúdo abaixo:

```bash
mkdir -p hooks
```

O contrato é simples e decidido pelo **código de saída** do script:

- **Exit 0 com stdout não vazio** — o stdout aparado é injetado como a próxima mensagem de usuário (o ouvinte responde `200
  ok`).
- **Exit 0 com stdout vazio** — nada é injetado; o ouvinte responde `204 No Content`.
- **Código de saída diferente de zero** — nada é injetado; o ouvinte responde `500` e registra o stderr do script em nível de erro.

Num evento ignorado de propósito, saia com `0` sem imprimir nada, para o remetente receber `204`. Reserve o código de saída diferente
de zero para falhas do script, que retornam `500` e podem disparar a política de nova tentativa ou alerta do remetente.

```bash
#!/bin/bash
# ./hooks/github-push.sh
set -euo pipefail

payload=$(cat)

repo=$(echo "$payload" | jq -r '.repository.full_name')
branch=$(echo "$payload" | jq -r '.ref' | sed 's|refs/heads/||')
pusher=$(echo "$payload" | jq -r '.pusher.name')
commits=$(echo "$payload" | jq -r '.commits | length')

# Only react to main branch
if [ "$branch" != "main" ]; then
  exit 0  # Empty stdout = nothing injected (sender gets HTTP 204)
fi

# Show up to 20 distinct paths across all commits in the payload
files=$(printf '%s' "$payload" |
  jq -r '.commits[] | (.added[]?, .modified[]?, .removed[]?)' |
  sort -u | sed -n '1,20p')

cat <<EOF
Push to $repo/$branch by $pusher ($commits commits).

Changed files:
$files

Please:
1. Review the changes for potential issues
2. Check if any tests might be affected
3. Summarize the changes in 2-3 sentences
EOF
```

Torne-o executável:

```bash
chmod +x ./hooks/github-push.sh
```

## Configure o hook

Adicione este bloco a um arquivo `.toml` no diretório de configuração do Octomind: `$OCTOMIND_DATA_DIR/config` quando sobrescrito, senão
`~/.local/share/octomind/config` no Linux/macOS ou `%LOCALAPPDATA%/octomind/config` no Windows. Caminhos relativos de script
resolvem a partir do diretório de trabalho do processo.

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/github-push.sh"
timeout = 30
```

Cada hook precisa de um **`name` único** e um **endereço `bind` único**. `bind` precisa ser um IP e porta numéricos (por exemplo,
`127.0.0.1:9876`), `script` não pode ser vazio, e `timeout` precisa ficar entre 1 e 3600 segundos (padrão 30). O Octomind
valida isso na inicialização e se recusa a iniciar se alguma regra for violada. Um script ativado precisa existir, ser um arquivo e
ser executável no Unix.

## Inicie o daemon

```bash
printf 'Wait for events and review the local checkout when requested.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl --hook github-push
```

`--daemon` mantém uma sessão não interativa esperando trabalho no inbox. Use `--format jsonl` para saída legível por máquina.
Com stdin de terminal, você pode omitir o prompt inicial; com stdin que não é terminal (inclusive `/dev/null`), a inicialização exige um
prompt não vazio, como acima. `--name` é opcional, mas dá aos remetentes um nome de sessão previsível; reutilizá-lo retoma o
histórico existente.

## Entregue um evento

Envie este fixture local de outro terminal. Uma resposta `200` confirma o enfileiramento, não a conclusão da revisão da IA:

```bash
curl -i http://127.0.0.1:9876/ \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' \
  --data '{
    "repository":{"full_name":"example/project"}, "ref":"refs/heads/main",
    "pusher":{"name":"ci"},
    "commits":[{
      "added":["src/lib.rs"], "modified":["src/main.rs"], "removed":["src/old.rs"]
    }]
  }'
```

O ouvinte implementa tratamento simples de POST HTTP; não verifica assinaturas de webhook nem fornece TLS. Para um remetente
externo, coloque autenticação e TLS no seu proxy de entrada e encaminhe requisições verificadas a este ouvinte de loopback. O
script recebe os cabeçalhos da requisição se você implementar a verificação do remetente ali.

### Vários hooks

Você pode ativar vários hooks configurados repetindo `--hook`. Por exemplo, adicione um segundo ouvinte usando o mesmo
script (mantenha o bloco `github-push` acima uma vez):

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/github-push.sh"
timeout = 15
```

Pare o primeiro daemon antes de iniciar este substituto, porque os dois ativam o ouvinte na porta 9876:

```bash
printf 'Wait for push events.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl \
      --hook github-push --hook github-push-secondary
```

### Injetar mensagens à mão

Além dos webhooks, você pode injetar mensagens direto:

```bash
echo "Summarize what happened in the last hour" | octomind send --name code-monitor
```

`octomind send` se conecta à sessão em execução por um socket Unix por sessão (`<run_dir>/<stem>.sock`, com nomes longos
encurtados e com hash) ou, no Windows, um named pipe (`\\.\pipe\octomind-<name>`). Só funciona **enquanto um daemon/sessão
com esse nome estiver vivo** — se não houver sessão assim em execução, falha com `no running session named '<name>'`. A mensagem
não pode ser vazia, e `send` lê de volta `ok` no sucesso ou uma string de erro. (Você pode passar a mensagem como argumento
em vez de enviá-la por pipe no stdin.) A CLI imprime um recibo de envio, não a resposta da IA:

```bash
octomind send --name code-monitor 'Summarize the events received so far.'
```

No Unix, `run_dir` é `$XDG_RUNTIME_DIR/octomind` quando definida, senão o diretório temporário do sistema mais `octomind-<uid>`.
É local do host e não fica sob `OCTOMIND_DATA_DIR`.

### Reagir a trabalho em segundo plano

Resultados de agentes e taps em segundo plano também chegam pelo inbox; veja [delegação
entre vários agentes](05-multi-agent-delegation.pt-br.md). São continuações gerenciadas pelo sistema e podem ser agrupadas. Webhooks
e `send` levam turnos de usuário separados. O JSONL emite um evento `injected` com `source_kind`, `source_label`, `content` e
`session_id` para cada mensagem do inbox.

## Perguntas comuns

- **Por que a inicialização diz que nenhuma entrada foi fornecida?** Use o prompt inicial por pipe acima quando o stdin não é um terminal.
- **Por que o hook falha antes de escutar?** Confira se o hook escolhido existe, se o script é executável e se a
  porta está livre. Só os hooks nomeados com `--hook` são ativados.
- **Por que o HTTP 200 chegou antes da revisão?** Ele confirma que a saída do script entrou no inbox em memória. Não é
  um recibo durável de entrega nem um sinal de conclusão da IA; mensagens pendentes do inbox não sobrevivem à saída do processo.
- **Por que um turno falhou com o daemon de pé?** O daemon registra falhas de resposta da API e continua escutando;
  execuções de disparo único retornam esses erros. Erros de configuração ou preparo ainda podem encerrar o daemon.
- **Onde estão os arquivos alterados?** O agente pode usar as ferramentas configuradas no checkout local. O webhook de exemplo só
  fornece metadados e não sincroniza arquivos de código.

## Ambiente do script de hook

Seu script recebe contexto rico por variáveis de ambiente:

| Variável | Exemplo |
|----------|---------|
| `HOOK_NAME` | `github-push` |
| `HOOK_METHOD` | `POST` |
| `HOOK_PATH` | `/` (o caminho para o qual o remetente fez POST) |
| `HOOK_QUERY` | `repo=foo&action=push` (query string bruta da URL, vazia se não houver) |
| `HOOK_CONTENT_TYPE` | `application/json` |
| `HOOK_SESSION` | `code-monitor` |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` |

O ouvinte atende todos os caminhos — só exige que o método seja `POST` — então `HOOK_PATH` reflete a URL que o
remetente usou. Todo cabeçalho de requisição com valor decodificável em texto também é exposto como `HOOK_HEADER_<NAME>` (em maiúsculas,
hifens trocados por sublinhados).

Use-os para rotear tipos diferentes de evento num único script:

```bash
#!/bin/bash
event="$HOOK_HEADER_X_GITHUB_EVENT"
payload=$(cat)   # read the HTTP body once — stdin can only be consumed a single time

case "$event" in
  push)
    echo "Code pushed: $(echo "$payload" | jq -r '.commits | length') commits"
    ;;
  pull_request)
    echo "PR $(echo "$payload" | jq -r '.action'): $(echo "$payload" | jq -r '.pull_request.title')"
    ;;
  *)
    exit 0  # Unknown event: empty stdout, nothing injected (HTTP 204)
    ;;
esac
```

## Respostas HTTP

O ouvinte retorna um código de status que o remetente do webhook pode usar na lógica de nova tentativa e saúde:

| Status | Significado |
|--------|---------|
| `200` | O script saiu com 0 e saída; mensagem injetada (corpo `ok`) |
| `204` | O script saiu com 0 e saída vazia; nada injetado |
| `400` | O corpo da requisição não pôde ser lido |
| `405` | A requisição não era `POST` |
| `413` | Corpo da requisição maior que 10 MiB; o script não roda |
| `500` | O script saiu com código diferente de zero, ou não iniciou / teve erro de IO |
| `504` | O script passou do `timeout` |

Um código de saída diferente de zero no script retorna `500` ao remetente (corpo `Script error (exit N)`) e registra o stderr do script em
nível de erro — então um 500 que você vê no provedor de webhooks em geral significa que o script de hook falhou ou abortou de propósito, não que o
Octomind caiu.

## Veja também

- [Referência da CLI](../reference/01-cli-reference.pt-br.md)
- [Hooks personalizados](09-custom-hooks.pt-br.md)
- [Delegação entre vários agentes](05-multi-agent-delegation.pt-br.md)
