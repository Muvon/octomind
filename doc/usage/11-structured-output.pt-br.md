# Saída estruturada: JSON Schema e JSONL para respostas de LLM

Use este guia para consumir a atividade de uma sessão do Octomind como JSONL e pedir respostas do modelo no formato de um JSON Schema. As respostas são legíveis por máquina, para uso em scripts e clientes.

As duas opções fazem coisas diferentes: `--format jsonl` imprime o que a sessão faz como eventos JSON; `--schema`
pede ao modelo que responda no formato do seu JSON Schema. WebSocket e ACP expõem a atividade pelos próprios protocolos.

## Primeiros passos com JSONL

O comando `run` tem a flag `--format` com dois valores aceitos:

- `plain` — saída de terminal formatada para pessoas (o padrão).
- `jsonl` — um objeto JSON por linha (JSON Lines) no stdout.

Qualquer outro valor é rejeitado pelo parser de argumentos antes de a sessão iniciar.

Definir `--format jsonl` coloca o Octomind no modo não interativo: ele lê o prompt do **stdin** e transmite a
sessão como JSONL.

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

Omitir a tag usa o padrão configurado (distribuído como `assistant`):

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

Notas:

- Entre os subcomandos que atendem sessões, `--format` pertence a `run`; `server` e `acp` usam os próprios protocolos. O
  comando `workflow` à parte também aceita `--format`, em que só `jsonl` produz eventos no stdout.
- Em execuções comuns de disparo único, `--format` exige stdin por pipe. Sem `--format`, um stdin redirecionado também inicia uma
  execução não interativa, com saída em texto. Um pipe vazio é rejeitado. `--format jsonl --daemon` pode iniciar sem
  prompt inicial quando o stdin é um terminal.
- O padrão é `assistant` (um agente de tap do tap padrão embutido `muvon/tap`); a configuração original
  também traz os papéis locais `task_refiner`, `task_researcher` e `reduce`. (Veja a [Referência da
  CLI](../reference/01-cli-reference.pt-br.md) para o conjunto completo de flags e [Papéis](06-roles.pt-br.md) para os nomes.)

## O que o stream JSONL contém

Cada linha contém um objeto JSON. Os eventos de sessão usam `type`. Um comando com barra enviado por pipe pode
retornar um resultado com `command_type` no nível superior em vez de `type`. A tabela lista os eventos de sessão.

| `type` | Significado | Campos principais |
|--------|---------|-----------|
| `assistant` | Texto da resposta do assistente | `content`, `session_id` |
| `thinking` | Conteúdo de raciocínio/pensamento do modelo (separado da resposta) | `content`, `session_id` |
| `tool_use` | O agente vai chamar uma ferramenta | `tool`, `tool_id`, `server`, `params`, `session_id` |
| `tool_result` | Resultado de uma chamada de ferramenta | `tool`, `tool_id`, `server`, `content`, `success`, `session_id` |
| `cost` | Contabilidade de tokens/custo | `session_tokens`, `session_cost`, `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`, `session_id` |
| `status` | Status ou informação não crítica | `message`, `session_id?`, `data?` |
| `error` | Mensagem de erro | `message`, `request_id?` |
| `retry` | Uma chamada ao modelo que falhou está prestes a ser repetida; o turno não terminou | `purpose`, `provider`, `model`, `attempt`, `max_retries`, `delay_ms`, `reason`, `message`, `session_id?` |
| `mcp_notification` | Notificação repassada de um servidor MCP | `server`, `method`, `params`, `tool_id?` |
| `skill` | Evento do ciclo de vida de skill (`activate` / `use` / `forget`) | `action`, `name`, `trigger?`, `session_id` |
| `evolution` | Evento do ciclo de vida de comportamento gerado | `action`, `id`, `name`, `kind`, `state`, `scope`, `session_id` |
| `injected` | Mensagem que não é do usuário injetada no loop (schedule, monitor, agente/job em segundo plano, tap run, skill, webhook, guardrail, …) | `source_kind`, `source_label`, `content`, `session_id` |

`session_cost` é sempre um número. Uma requisição cujo preço é desconhecido conta como `0`, e o evento traz então
`unpriced: true`.

O transporte WebSocket também envia `ack` para um frame de cliente válido, incluindo os identificadores de correlação da requisição e de sessão.
Um `run --format jsonl` por pipe não tem frame WebSocket de entrada a confirmar.

Eventos ilustrativos de uma execução `jsonl` (um objeto por linha física):

```jsonl
{"type":"status","message":"Session created: my-session","session_id":"my-session"}
{"type":"tool_use","tool":"mcp","tool_id":"call_abc","server":"runtime","params":{"action":"list"},"session_id":"my-session"}
{"type":"tool_result","tool":"mcp","tool_id":"call_abc","server":"runtime","content":"No MCP servers configured or registered.","success":true,"session_id":"my-session"}
{"type":"assistant","content":"No additional MCP servers were found.","session_id":"my-session"}
{"type":"cost","session_tokens":1234,"session_cost":0.0,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":30,"cache_write_tokens":4,"reasoning_tokens":0,"session_id":"my-session"}
```

Para transmitir toda mensagem do assistente, filtre com `jq` (instale o `jq` à parte):

```bash
echo "Summarize recent changes" | octomind run --format jsonl \
  | jq -r 'select(.type == "assistant") | .content'
```

Para só a mensagem final do assistente de uma execução de disparo único concluída, colete os eventos e selecione o último:

```bash
printf '%s\n' 'Summarize recent changes' | octomind run --format jsonl \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content // empty'
```

Isso espera o EOF, então use o filtro em streaming em sessões daemon. Confira o status de saída do produtor, além de eventos
`error`; falhas antes da inicialização da sessão podem aparecer no stderr.

### Comandos com barra enviados por pipe

Use os dois campos para classificar as linhas. Para uma nova sessão `notes` com uma solicitação ao modelo, este
exemplo imprime `assistant`, `cost`, `cost` e depois `list` e `effort`.

```bash
echo 'hello' | octomind run --format jsonl --name notes > notes.jsonl
jq -r '.type // .command_type' notes.jsonl
echo '/list' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
echo '/effort' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
```

Os dois comandos terminam após imprimir o resultado, então não espere um evento `cost` no final. O WebSocket envia
os resultados em `status.data`. Veja alguns campos dos resultados da CLI:

```jsonl
{"command_type":"list","sessions":[{"name":"notes"}],"total_sessions":1}
{"command_type":"effort","new_effort":"medium","changed":false}
```

### Como ler o custo total da sessão

Uma execução avulsa pode emitir outro evento `cost` ao sair. Leia o arquivo até o fim e use o último valor de
`session_cost` de cada `session_id`. Não some os valores acumulados. Para a única sessão acima, use este filtro:

```bash
jq -s 'map(select(.type == "cost")) | last.session_cost // empty' notes.jsonl
```

Se a solicitação custa US$ 0,01, duas leituras de `0.01` ainda indicam um total de US$ 0,01. Após `--resume`,
subtraia o total anterior para estimar o custo do novo turno (`0.02 - 0.01 = 0.01` USD).

## Imposição do schema (`--schema`)

Salve este schema como `todos.schema.json`:

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["todos"],
  "properties": {
    "todos": {"type": "array", "items": {"type": "string"}}
  }
}
```

Passe o arquivo ao `octomind run` para pedir respostas com esse formato:

```bash
printf '%s\n' 'List three follow-up tasks for a completed deployment' | octomind run --format jsonl --schema todos.schema.json
```

- O schema é anexado às requisições ao modelo durante todo o processo, inclusive acompanhamentos depois de ferramentas e turnos do daemon.
  Os eventos de atividade mantêm o formato externo usual; uma string em `assistant.content` leva a resposta do modelo.
- O provedor do seu modelo precisa informar suporte a saída estruturada, ou a execução falha na inicialização. Essa
  informação vem da biblioteca de provedores com que o Octomind é compilado; ela não garante que toda rota imponha o schema.
- Como `--model`, o schema é uma **sobrescrita em execução** — não é persistido com a sessão, então passe-o de novo ao
  retomar.
- O arquivo precisa ser JSON válido com um objeto na raiz; o Octomind não compila o schema inteiro na carga. Há um
  exemplo pronto em [`config-templates/todos.schema.json`](../../config-templates/todos.schema.json).
- `--schema` existe só em `octomind run` — as mensagens de início de sessão de WebSocket e ACP não aceitam schema.

Uma resposta bem-sucedida no formato do schema ainda vem embrulhada como evento:

```json
{"type":"assistant","content":"{\"todos\":[\"Check logs\",\"Verify health\",\"Record the release\"]}","session_id":"deployment"}
```

Decodifique a resposta à parte do envelope do evento:

```bash
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content | fromjson'
```

Ao retomar, informe o schema de novo:

```bash
printf '%s\n' 'List remaining tasks' | octomind run --name deployment --format jsonl --schema todos.schema.json
```

Valide as respostas contra o seu schema na sua própria aplicação. A verificação na inicialização e a leitura do JSON não
garantem que toda resposta satisfaz o schema.

A compressão faz essa verificação à parte: se o provedor diz que impõe schemas para o modelo, a compressão envia um JSON
schema estrito; senão, pede XML e o lê localmente. Veja [Compressão de
contexto](08-compression.pt-br.md) para a configuração.

## Clientes bidirecionais

Inicie um dos modos de servidor para um cliente que precisa enviar turnos adicionais:

```bash
octomind server --host 127.0.0.1 --port 8080
```

Ou deixe um cliente ACP iniciar:

```bash
octomind acp
```

O WebSocket usa a mesma família de eventos do JSONL. Envie um frame de sessão, espere o status e depois envie uma mensagem de usuário:

```jsonl
{"type":"session","request_id":"create-1","session_id":"deployment"}
{"type":"message","request_id":"turn-1","session_id":"deployment","content":"Summarize the deployment status"}
```

Um `ack` confirma a aceitação de um frame válido, não a conclusão do trabalho dele. Use `request_id` para correlacionar confirmações/erros
e `session_id` para eventos de sessão. Conexões de navegador exigem um `--allow-origin` correspondente:

```bash
octomind server --allow-origin http://localhost:3000
```

O ACP mapeia a atividade para atualizações de sessão nativas e suporta requisições `_octomind/command`. Veja [Integração com
editores](12-editor-integration.pt-br.md) para um payload de comando completo. Nenhum transporte aceita schema na criação
de sessão.

## Perguntas comuns

**Por que a resposta ainda é uma string?** `--schema` molda a resposta dentro de `assistant.content`; leia essa string como
JSON. O envelope do evento não muda.

**Por que a inicialização rejeita meu schema?** Verifique se o arquivo é legível, é JSON válido e tem um objeto no nível superior. Se
o modelo informar que não suporta saída estruturada, escolha um compatível com `--model`.

**Por que um pipeline pareceu bem-sucedido depois de o Octomind falhar?** No Bash, ative `pipefail` para que um filtro depois não
esconda um produtor que falhou:

```bash
set -o pipefail
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -c 'select(.type == "assistant")'
```

## Referência do código

- [CLI e stdin](../../src/commands/run.rs)
- [Payloads de eventos](../../src/protocol.rs)
- [Carga de schema e filtro de capacidade](../../src/session/completion.rs)
- [Escolha JSON/XML na compressão](../../src/session/chat/conversation_compression/ai.rs)

## Veja também

- [Referência da CLI](../reference/01-cli-reference.pt-br.md)
- [Workflows](09-workflows.pt-br.md)
- [Compressão de contexto](08-compression.pt-br.md)
- [Integração com editores](12-editor-integration.pt-br.md)
- [Servidor WebSocket](../integration/01-websocket-server.pt-br.md)
