# Hooks personalizados: scripts de webhook para um agente de IA

Use ouvintes HTTP com scripts para transformar eventos externos em mensagens para uma sessão do Octomind em execução, por meio de hooks
de webhook personalizados. Este guia é para quem monta integrações próprias e cobre configuração, scripts executáveis, metadados
da requisição e solução de problemas.

> **`[[hooks]]` e `[[hook]]` — dois sistemas diferentes.** Este documento cobre os **hooks de webhook HTTP** (`[[hooks]]`, no plural, na
> configuração principal): uma requisição POST externa roda o seu script e, com **exit 0 e stdout não vazio**, a saída é
> injetada na sessão. Isso não tem relação com o `[[hook]]` de guardrail (no singular, em `.agents/guardrails.toml`),
> que roda depois de um resultado de ferramenta e tem a regra **invertida** — um **código de saída diferente de zero com stdout não vazio** injeta o
> stdout. Se você quer hooks de política após o resultado de ferramentas, veja [Guardrails](../usage/18-guardrails.pt-br.md). Esta página trata só
> dos ouvintes de webhook.

## Primeiros passos

Os exemplos de shell abaixo supõem um sistema tipo Unix e um Octomind instalado e configurado. Crie um script executável
mínimo no seu projeto:

```bash
mkdir -p hooks
cat > hooks/my-hook.sh <<'SH'
#!/bin/sh
set -eu
body=$(cat)
[ -n "$body" ] || exit 0
printf 'External event from %s:\n%s\nPlease summarize this event.\n' "$HOOK_NAME" "$body"
SH
chmod +x hooks/my-hook.sh
```

Adicione isto em `hooks.toml` no diretório de configuração do Octomind. No macOS/Linux, o diretório padrão é
`~/.local/share/octomind/config`; no Windows, é `%LOCALAPPDATA%/octomind/config`. Com `OCTOMIND_DATA_DIR` definida, use
o subdiretório `config` dela. Se `OCTOMIND_CONFIG_PATH` estiver definida, coloque `hooks.toml` ao lado do arquivo de configuração escolhido.

```toml
[[hooks]]
name = "my-hook"
bind = "127.0.0.1:9876"
script = "./hooks/my-hook.sh"
timeout = 30
```

Inicie a partir do diretório do projeto que contém `hooks/`. Caminhos relativos de script resolvem a partir do diretório de trabalho do processo do
Octomind; use um caminho absoluto quando um serviço iniciar em outro lugar.

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

De outro terminal, envie um evento:

```bash
curl -i -X POST http://127.0.0.1:9876/events \
  -H 'Content-Type: text/plain' \
  --data-binary 'Build 42 passed.'
```

Espere um HTTP `200` com corpo `ok`. Isso confirma que a saída do script foi enfileirada, não que a IA terminou de
processá-la. Acompanhe a resposta na sessão em execução.

## Configurar e ativar hooks

Um hook é um ouvinte HTTP, um script executável e um inbox de sessão. Cada requisição segue este caminho:

```text
External System (HTTP POST only)
    |
    v
Hook HTTP Listener (bind address:port)
    |
    | passes raw HTTP body to stdin
    | passes headers as HOOK_HEADER_* env vars
    | passes method, path, query as env vars
    v
Your Script (any language, any logic)
    |
    | exit 0 + non-empty stdout → inject message into AI session  (HTTP 200 "ok")
    | exit 0 + empty stdout      → skipped                        (HTTP 204)
    | exit non-zero              → not injected; stderr logged at error level (HTTP 500)
    v
AI Agent Session (processes message with its configured role and tool grants)
```

Você controla tudo entre a requisição HTTP e o que a IA vê.

**O ouvinte só aceita POST.** Um GET, PUT ou qualquer outro método retorna `405 Method Not Allowed` e o seu script
nunca roda. O script não pode definir o corpo da resposta: o stdout vai para o inbox da sessão. Se a origem dos eventos exigir uma
resposta de desafio, trate isso num adaptador ou proxy antes de encaminhar os eventos ao Octomind.

### Campos de configuração

| Campo | Obrigatório/padrão | Significado |
|---|---|---|
| `name` | Obrigatório | Identificador único escolhido por `--hook` |
| `bind` | Obrigatório | Endereço IP numérico e porta, como `127.0.0.1:9876`; não um hostname |
| `script` | Obrigatório | Caminho de arquivo executável; chamado direto, sem um parser de comandos de shell |
| `timeout` | `30` segundos | Limite de execução do script; faixa válida `1`–`3600` |

O carregamento da configuração valida campos não vazios, nomes e strings de bind únicos, sintaxe de endereço e faixa de timeout em
todos os hooks configurados. Antes de cada hook escolhido fazer bind, a inicialização confere que o script existe e é um arquivo comum; no Unix,
também exige o bit de execução. Hooks não escolhidos não passam por essa verificação no sistema de arquivos.

Ative hooks com `octomind run --hook NAME`; repita `--hook` para escolher vários. Só o `run` tem essa flag e inicia
ouvintes de webhook HTTP.

### Manter o ouvinte vivo

Os ouvintes de hook iniciam em sessões `octomind run` interativas e não interativas e param quando a sessão termina. Uma
execução não interativa normal sai quando não restam entradas agendadas nem trabalho em segundo plano. Use `--daemon` para mantê-la
viva entre requisições de webhook; depois que o processo sai, o ouvinte some e novas conexões HTTP falham em vez de
chegar a uma sessão. Use `--daemon` num agente desassistido movido por hooks.

Com stdin de terminal, um daemon pode iniciar com entrada vazia e ficar ocioso esperando hooks. **Sem** TTY e sem stdin por
pipe, a execução falha de imediato com `No input provided via stdin`. Então passe uma mensagem inicial por pipe:

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

## Observar os eventos recebidos

No modo `--format jsonl`, cada mensagem de hook retirada da fila emite um registro `injected` antes do processamento pelo modelo. Para a
requisição do início rápido, mostrada formatada para leitura (o registro JSONL real ocupa uma linha):

```json
{
  "type": "injected",
  "source_kind": "webhook",
  "source_label": "webhook my-hook",
  "content": "External event from my-hook:\nBuild 42 passed.\nPlease summarize this event.",
  "session_id": "my-agent"
}
```

Várias mensagens pendentes no inbox podem ser processadas juntas num turno da IA. Consumidores a jusante podem filtrar por
`"type":"injected"` com `"source_kind":"webhook"` para distinguir turnos movidos por hook dos turnos de usuário.

## Escrever um adaptador de eventos

Estes scripts definem formatos de entrada de exemplo, mostrados pelos comandos POST locais abaixo. Adapte o payload do seu serviço a esses
formatos; o Octomind fornece o corpo bruto e os metadados sem interpretar eventos específicos de serviço. Salve cada script no
diretório `hooks/` existente e use a configuração de vários hooks abaixo para ativá-lo.

### Python: adaptador de rastreador de issues

Salve este executável como `./hooks/jira.py`.

```python
#!/usr/bin/env python3
"""Process the issue-event input shape documented below."""
import json
import os
import sys

payload = json.load(sys.stdin)
event = os.environ.get("HOOK_HEADER_X_ISSUE_EVENT", "")

if event == "issue_created":
    issue = payload["issue"]
    key = issue["key"]
    summary = issue["fields"]["summary"]
    description = issue["fields"].get("description", "No description")
    priority = (issue["fields"].get("priority") or {}).get("name", "Unspecified")
    assignee = (issue["fields"].get("assignee") or {}).get("displayName", "Unassigned")

    print(f"""New issue {key} ({priority}): {summary}
Assigned to: {assignee}

Description:
{description}

Please:
1. Analyze if this issue relates to any recent code changes
2. Identify the relevant source files
3. Suggest an implementation approach if it's a feature, or root cause if it's a bug""")

elif event == "issue_updated":
    changelog = payload.get("changelog", {}).get("items", [])
    status_change = next((c for c in changelog if c["field"] == "status"), None)
    if status_change and status_change["toString"] == "In Review":
        key = payload["issue"]["key"]
        print(f"Issue {key} moved to In Review. Please review the associated code changes.")
    else:
        sys.exit(0)  # Ignore other updates (empty stdout -> HTTP 204)
else:
    sys.exit(0)  # Ignore unknown events (empty stdout -> HTTP 204)
```

### Node.js: adaptador de menção em chat

Salve este executável como `./hooks/slack.js`.

```javascript
#!/usr/bin/env node
const payload = JSON.parse(require('fs').readFileSync(0, 'utf8'));

// Only react to app mentions
if (payload.event?.type !== 'app_mention') {
  process.exit(0);
}

const user = payload.event.user;
const text = payload.event.text.replace(/<@[A-Z0-9]+>/g, '').trim();
const channel = payload.event.channel;

console.log(`Chat request from <@${user}> in #${channel}:

${text}

Summarize the request concisely. Do not send a reply to the chat service.`);
```

### Bash: adaptador de evento de push

Salve este executável como `./hooks/github-push.sh` para a configuração de vários hooks abaixo.

```bash
#!/bin/bash
set -euo pipefail
# Requires jq. Minimal hook: extract essentials, let the AI figure out the rest

payload=$(cat)
branch=$(printf '%s' "$payload" | jq -r '.ref | sub("^refs/heads/"; "")')

# Only care about main and develop
case "$branch" in
  main|develop) ;;
  *) exit 0 ;;
esac

commits=$(printf '%s' "$payload" | jq -r '.commits[] | "- \(.message) (\(.author.name))"')
files=$(printf '%s' "$payload" | jq -r '.commits[] | (.added[]?, .modified[]?, .removed[]?)' | sort -u)

echo "Push to $branch:
$commits

Files changed:
$files

Review these changes for issues."
```

### Ruby: alerta de monitoramento personalizado

Salve este executável como `./hooks/alerts.rb`.

```ruby
#!/usr/bin/env ruby
require 'json'

payload = JSON.parse($stdin.read)
severity = payload['severity']
service = payload['service']
message = payload['message']
metrics = payload['metrics'] || {}

# Only alert on warning and critical
exit 0 unless %w[warning critical].include?(severity)

puts <<~MSG
  #{severity.upcase} alert from #{service}: #{message}

  Metrics: #{metrics.map { |k, v| "#{k}=#{v}" }.join(', ')}

  Please:
  1. Check the #{service} source code for potential causes
  2. Look at recent changes that might have caused this
  3. Suggest immediate mitigation steps
MSG
```

### Go: adaptador de implantação compilado

Salve o seguinte como `hooks/deploy.go`. Código Go não pode ter shebang; compile-o e configure o executável
resultante como o `script` do hook:

```bash
go build -o hooks/deploy hooks/deploy.go
```

```go
package main

import (
    "encoding/json"
    "fmt"
    "io"
    "os"
)

type DeployEvent struct {
    Environment string `json:"environment"`
    Version     string `json:"version"`
    Status      string `json:"status"`
    Services    []struct {
        Name   string `json:"name"`
        Health string `json:"health"`
    } `json:"services"`
}

func main() {
    data, err := io.ReadAll(os.Stdin)
    if err != nil {
        fmt.Fprintln(os.Stderr, err)
        os.Exit(1)
    }
    var event DeployEvent
    if err := json.Unmarshal(data, &event); err != nil {
        fmt.Fprintln(os.Stderr, err)
        os.Exit(1)
    }

    if event.Status != "completed" {
        return // Ignore incomplete deployments: empty stdout produces HTTP 204.
    }

    unhealthy := []string{}
    for _, s := range event.Services {
        if s.Health != "healthy" {
            unhealthy = append(unhealthy, s.Name)
        }
    }

    if len(unhealthy) > 0 {
        fmt.Printf("Deploy %s to %s completed but %d services unhealthy: %v\n",
            event.Version, event.Environment, len(unhealthy), unhealthy)
        fmt.Println("\nInvestigate the unhealthy services and suggest fixes.")
    } else {
        fmt.Printf("Deploy %s to %s successful. All %d services healthy.\n",
            event.Version, event.Environment, len(event.Services))
        fmt.Println("\nRun a quick smoke test on the key API endpoints.")
    }
}
```

## Rodar vários hooks

Os exemplos em Python, Node.js, Bash e Ruby exigem os respectivos interpretadores; o adaptador Bash também precisa de `jq`.
Marque os scripts como executáveis antes de iniciar:

```bash
chmod +x hooks/jira.py hooks/slack.js hooks/github-push.sh hooks/alerts.rb
```

Adicione estas entradas ao `hooks.toml` do diretório de configuração. Cada caminho de script é relativo ao diretório de inicialização:

```toml
[[hooks]]
name = "github"
bind = "127.0.0.1:9001"
script = "./hooks/github-push.sh"
timeout = 30

[[hooks]]
name = "jira"
bind = "127.0.0.1:9002"
script = "./hooks/jira.py"
timeout = 30

[[hooks]]
name = "monitoring"
bind = "127.0.0.1:9003"
script = "./hooks/alerts.rb"
timeout = 15

[[hooks]]
name = "slack"
bind = "127.0.0.1:9004"
script = "./hooks/slack.js"
timeout = 10
```

```bash
printf '%s\n' 'Standby for adapter events.' | \
  octomind run --name ops-agent --daemon --format jsonl \
  --hook github \
  --hook jira \
  --hook monitoring \
  --hook slack
```

Um agente de IA, quatro origens de evento, cada uma com o próprio script na própria linguagem. Cada hook faz bind numa porta distinta (os
endereços `bind` precisam ser únicos). Os eventos entram na mesma conversa, sujeita aos limites normais de contexto e
compressão. Os scripts podem rodar ao mesmo tempo; não dependa da ordem de chegada HTTP para serializar efeitos colaterais.

### Testar cada adaptador

Envie um POST ao endereço de bind e procure o turno injetado no stream JSONL da sessão:

```bash
curl -X POST http://127.0.0.1:9001/ \
  -H 'Content-Type: application/json' \
  -d '{"ref":"refs/heads/main","commits":[{"message":"smoke test","author":{"name":"CI"},"modified":["README.md"]}]}'
```

Use fixtures correspondentes nos outros três adaptadores:

```bash
curl -i -X POST http://127.0.0.1:9002/ \
  -H 'Content-Type: application/json' -H 'X-Issue-Event: issue_created' \
  -d '{"issue":{"key":"APP-42","fields":{"summary":"Login fails","description":"Login returns 500","assignee":null}}}'
curl -i -X POST http://127.0.0.1:9004/ \
  -H 'Content-Type: application/json' \
  -d '{"event":{"type":"app_mention","user":"U42","channel":"C42","text":"Review the latest changes"}}'
curl -i -X POST http://127.0.0.1:9003/ \
  -H 'Content-Type: application/json' \
  -d '{"severity":"warning","service":"api","message":"Latency increased","metrics":{"p95_ms":800}}'
```

Para usar o adaptador Go compilado, adicione a configuração dele e ative-o:

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 30
```

```bash
printf '%s\n' 'Standby for deployment events.' | \
  octomind run --name deploy-agent --daemon --format jsonl --hook deploy
```

```bash
curl -i -X POST http://127.0.0.1:9005/ \
  -H 'Content-Type: application/json' \
  -d '{"environment":"staging","version":"1.2.3","status":"completed","services":[{"name":"api","health":"unhealthy"}]}'
```

Um `200` com corpo `ok` significa que o script injetou uma mensagem; um `204` significa que saiu com 0 e stdout vazio (filtrado);
um `500` significa que o script saiu com código diferente de zero ou a execução falhou (veja os logs de erro). Na saída `--format jsonl`
do agente, você deve ver um registro `injected` com `source_kind` igual a `webhook`.

## Padrões de projeto de scripts

### Filtre cedo e imprima um pedido completo

Saia com zero sem stdout para ignorar um evento de forma limpa. Envie erros de diagnóstico ao stderr e reserve o stdout para a
mensagem que a IA deve processar. Num script que só aceita eventos de push, coloque isto antes de processar o corpo:

```bash
[ "${HOOK_HEADER_X_GITHUB_EVENT:-}" = "push" ] || exit 0
```

Os adaptadores acima incluem a identidade do evento, os detalhes relevantes e um pedido concreto. Imprimir um evento de chat não
envia uma resposta a esse serviço de chat; configure as ferramentas necessárias e peça a entrega explicitamente, se precisar.

### Valide uma assinatura antes de imprimir

O ouvinte não autentica requisições por conta própria. Para um adaptador cujo contrato usa um HMAC SHA-256 em
`X-Hub-Signature-256`, este script Python completo falha quando o segredo está ausente ou a assinatura é inválida. Ele lê
o corpo uma vez, verifica exatamente esses bytes e depois os interpreta:

```python
#!/usr/bin/env python3
import hashlib
import hmac
import json
import os
import sys

secret = os.environ.get("WEBHOOK_SECRET")
if not secret:
    sys.exit("WEBHOOK_SECRET is required")
body = sys.stdin.buffer.read()
signature = os.environ.get("HOOK_HEADER_X_HUB_SIGNATURE_256", "")
expected = "sha256=" + hmac.new(secret.encode(), body, hashlib.sha256).hexdigest()
if not hmac.compare_digest(signature, expected):
    sys.exit("Invalid webhook signature")
payload = json.loads(body)
print(f"Verified event: {payload['message']}\nPlease summarize it.")
```

Salve como `hooks/signed.py`, torne executável e forneça o seu `WEBHOOK_SECRET` compartilhado ao processo do Octomind.
`WEBHOOK_SECRET` é definida por este script, não é um campo de configuração do Octomind. Num teste local, os dois terminais podem usar o
segredo de teste explícito abaixo:

```bash
chmod +x hooks/signed.py
export WEBHOOK_SECRET='local-test-only'
```

```toml
[[hooks]]
name = "signed"
bind = "127.0.0.1:9006"
script = "./hooks/signed.py"
timeout = 30
```

```bash
printf '%s\n' 'Standby for signed events.' | \
  octomind run --name signed-agent --daemon --format jsonl --hook signed
```

No terminal que envia:

```bash
export WEBHOOK_SECRET='local-test-only'
body='{"message":"Build 42 passed"}'
signature=$(printf '%s' "$body" | python3 -c \
  'import hashlib,hmac,os,sys; print("sha256="+hmac.new(os.environ["WEBHOOK_SECRET"].encode(),sys.stdin.buffer.read(),hashlib.sha256).hexdigest())')
curl -i -X POST http://127.0.0.1:9006/ \
  -H 'Content-Type: application/json' \
  -H "X-Hub-Signature-256: $signature" --data-binary "$body"
```

### Dar mais tempo de processamento ao script

No adaptador de implantação compilado, aumente o timeout da entrada existente, se precisar:

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 120
```

Substitua a entrada `deploy` anterior; não acrescente uma duplicata. O timeout cobre a escrita no stdin do script e a espera pela
saída, não a resposta da IA nem o envio anterior do corpo HTTP. Ao expirar, o ouvinte retorna `504` e mata o
processo filho direto; não garante a limpeza de descendentes iniciados pelo script.

## Perguntas comuns

**Por que a inicialização diz `No input provided via stdin`?** A inicialização de um daemon sem TTY precisa de um prompt não vazio por pipe. Use o
comando completo com pipe em Primeiros passos.

**Por que a inicialização falhou antes de escutar?** Confira se o nome do hook escolhido existe, se o script é executável, se o
interpretador está instalado e se o endereço numérico de bind está livre. Nomes e strings de bind precisam ser únicos na configuração.

**Por que o ouvinte parou?** Os ouvintes vivem com a sessão do `run`. Use `--daemon` num processo desassistido que precise
esperar entre requisições; um `run --hook` interativo também pode esperar no prompt. Uma execução não interativa normal pode sair
quando os agendamentos pendentes e o trabalho em segundo plano se esgotam.

**Por que o curl não mostra resposta da IA?** A resposta HTTP confirma a execução do script e a inserção no inbox. Leia a
saída da sessão. Scripts de hook não podem escolher o corpo nem o status da resposta HTTP.

**Por que um evento foi pulado ou rejeitado?** Stdout vazio/só com espaços e exit zero produz `204`. Um código de saída diferente de zero
produz `500` e registra o stderr. JSON inválido é responsabilidade do seu script. Não há deduplicação de reenvios no nível do
ouvinte: implemente-a no adaptador se o remetente de eventos repetir requisições.

Teste a filtragem e a regra de só POST contra o hook do início rápido:

```bash
curl -i -X POST http://127.0.0.1:9876/events --data-binary ''
curl -i http://127.0.0.1:9876/events
```

Eles retornam `204` e `405`, respectivamente, enquanto esse ouvinte está rodando.

## Referência do ouvinte

**Códigos de status HTTP retornados a quem chama:**

| Situação | Status | Injetado? |
|---|---|---|
| Método diferente de POST | `405 Method Not Allowed` | não — script não roda |
| Corpo não pôde ser lido | `400 Bad Request` | não |
| Script com exit 0, stdout não vazio | `200 OK` (corpo `ok`) | sim |
| Script com exit 0, stdout vazio/só espaços | `204 No Content` | não — pulado |
| Script com código de saída diferente de zero / não iniciou / erro de IO na saída | `500 Internal Server Error` | não; códigos de saída diferentes de zero registram o stderr, outras falhas registram o erro |
| Script rodou mais que o `timeout` | `504 Gateway Timeout` | não |

### Ambiente da requisição

O script herda o ambiente do processo do Octomind, mais estas variáveis específicas da requisição:

| Variável | Exemplo | Descrição |
|----------|---------|-------------|
| `HOOK_NAME` | `jira-webhook` | Qual hook disparou |
| `HOOK_METHOD` | `POST` | Método HTTP |
| `HOOK_PATH` | `/webhook/jira` | Caminho da requisição |
| `HOOK_QUERY` | `token=abc` | Query string |
| `HOOK_CONTENT_TYPE` | `application/json` | Cabeçalho Content-Type |
| `HOOK_SESSION` | `my-agent` | Nome da sessão |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` | Qualquer cabeçalho como `HOOK_HEADER_*` |

Use-as para rotear tipos diferentes de evento num único script, validar assinaturas ou filtrar pela origem.

Os nomes de cabeçalho vão para maiúsculas e hifens viram sublinhados: `X-Issue-Event` vira `HOOK_HEADER_X_ISSUE_EVENT`. Só
são exportados os valores de cabeçalho representáveis como texto. Qualquer caminho de POST é aceito; use `HOOK_PATH` e `HOOK_QUERY` no seu
script se precisar rotear. `0.0.0.0` escuta em todas as interfaces IPv4; os exemplos usam loopback para chamadas locais.

Implementação: [ouvinte HTTP e execução de scripts](../../src/session/webhook_listener.rs), [validação
da configuração](../../src/config/validation.rs) e [ciclo de vida da sessão na CLI](../../src/session/chat/session/main_loop.rs).

## Veja também

- [Daemon e hooks](../integration/03-daemon-and-hooks.pt-br.md)
- [Agente orientado a eventos](02-event-driven-agent.pt-br.md)
- [Guardrails](../usage/18-guardrails.pt-br.md)
- [Variáveis de ambiente](../reference/04-environment-variables.pt-br.md)
