# Guardrails: políticas, hooks e validadores seguros para agentes de IA

Use `.agents/guardrails.toml` para criar guardrails de agentes de IA: transformar a entrada, negar chamadas de
ferramenta e rodar scripts de feedback. Este guia é para autores de projetos que configuram essas regras, incluindo
quais chamadas correspondentes negar, e conferem os limites de execução delas.

Para verificações semânticas contra o pedido do usuário, o plugin Besydr tem uma checagem de admissão de ferramentas (ativada
por padrão). Ela roda antes de as ferramentas executarem; veja [Plugin Besydr](14-supervisor.pt-br.md) e
[as mecânicas do Besydr](https://besydr.com/docs/mechanics).

## Primeiros passos

Na raiz do projeto, crie um script de transformação de entrada:

```bash
mkdir -p .agents scripts
cat > scripts/prepare-input.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' 'Project rule: distinguish observed results from assumptions.'
cat
EOF
chmod +x scripts/prepare-input.sh
```

Adicione esta entrada em `.agents/guardrails.toml` (crie o arquivo se não existir):

```toml
[[pipe]]
name = "prepare"
command = "./scripts/prepare-input.sh"
roles = ["developer"]
```

Comece uma sessão nova para carregá-la:

```bash
printf '%s\n' 'Explain the project rule added to this request.' | octomind run developer --format jsonl
```

O pipe coloca a regra antes da entrada. Os exemplos abaixo são alternativas ou acréscimos a esse arquivo; não combine
vários pipes que capturem tudo, porque uma mensagem pode corresponder a no máximo um. Os exemplos de script supõem Unix e o
interpretador citado instalado; torne cada arquivo executável depois de salvá-lo. `command` e `script` são caminhos de executáveis, não
strings de comando de shell com argumentos.

## Visão geral

| Seção | Fase | O que faz | Efeito colateral |
|---|---|---|---|
| `[[pipe]]` | Antes do modelo | Transforma ou valida a entrada do usuário antes de o modelo vê-la | Código de saída diferente de zero → parada total; o stdout substitui a mensagem do usuário |
| `[[guard]]` | Antes da chamada | Impede uma ferramenta de rodar | Resultado de erro sintético retornado ao modelo |
| `[[hook]]` | Depois do resultado | Roda um script sobre o resultado da ferramenta | Código de saída diferente de zero → stdout do script enviado ao inbox da sessão (entregue como feedback gerenciado pelo sistema numa requisição seguinte) |
| `[[validator]]` | Fim do turno | Roda um script depois da mensagem final do assistente | Código de saída diferente de zero → stdout envolvido em `<validation>` enviado ao inbox da sessão |

Os quatro ficam no mesmo arquivo. Nada é obrigatório; arquivo ausente = nenhuma regra escrita. Um plugin pode registrar mais
regras numa sessão; o Octomind as acrescenta depois das escritas (veja [Perguntas comuns](#perguntas-comuns)).

**Quem pode parar e quem só pode sugerir:** só `[[pipe]]` e `[[guard]]` podem *bloquear* — um pipe para a mensagem antes de
o modelo vê-la, um guard para uma chamada de ferramenta antes de rodar. `[[hook]]` e `[[validator]]` só podem *sugerir*: o
feedback deles não desfaz o resultado da ferramenta; eles põem uma mensagem no inbox que o modelo lê no turno seguinte.

## Local do arquivo

`<workdir>/.agents/guardrails.toml` — carregado do zero no início da sessão. Erros de leitura são impressos no stderr e tratados como
nenhuma regra escrita; um arquivo quebrado nunca derruba uma sessão interativa. Uma execução em que ninguém pode responder (entrada por pipe ou
`--format`, com ou sem `--daemon`) falha ao iniciar, com o erro de leitura e um código de saída diferente de zero, para nunca
rodar sem as regras que deveria impor.

Regras e histórico de execução são do escopo da sessão. Edições não são recarregadas a quente. Comece uma sessão nova para recarregar regras e zerar
o histórico.

Os scripts que uma regra roda são capturados junto com as regras: o conteúdo é lido quando as regras carregam, e cada
execução roda esse conteúdo a partir de uma cópia privada no diretório de dados do Octomind (`<data>/guardrails/`), não o arquivo do
workdir. Editar o script de um pipe, hook ou validator no meio da sessão, portanto, mantém a regra rodando sem mudanças; a edição
vale na próxima recarga. Isso também impede o agente de mudar ou desativar uma regra reescrevendo o script. Um
script ausente quando as regras carregam não é pego se aparecer depois na sessão.

Como `$0` aponta para a cópia privada, um script que carrega arquivos vizinhos precisa usar `$OCTOMIND_SCRIPT_DIR`
(o diretório do script original) em vez de `dirname "$0"`. Caminhos relativos ao workdir continuam funcionando: o `cwd`
ainda é o workdir da sessão.

## DSL de correspondência

Usada dentro de `match` (guards, hooks) e de entradas `when` (guards, validators):

```text
capability                       # any call to that capability
capability(regex)                # regex matched against full args JSON
capability(arg_name=regex)       # regex matched against a specific arg
```

- **capability** = o nome exato de capacidade MCP resolvido a partir de manifestos de tap ou da sobreposição de runtime (por exemplo, `shell`,
  `filesystem-read`, `filesystem-write`). A correspondência é por igualdade, não por prefixo ou aproximação: um nome de ferramenta ou de servidor MCP
  só funciona se também for o nome exato da capacidade resolvida. Ferramentas sem capacidade dona nunca correspondem.
- **regex no JSON completo dos argumentos** = o objeto params da chamada serializado em JSON e então comparado. Use para padrões em qualquer argumento.
- **direcionado a argumento** = regex comparada só contra o valor daquele argumento. Argumentos string são comparados direto (sem aspas);
  arrays/objetos/números são comparados contra a forma JSON. Exemplo: `paths=secret` corresponde a `paths=["a","b/secret.env"]`
  porque o texto pesquisado vira `["a","b/secret.env"]`.

> **Dois namespaces, uma palavra.** A palavra "capability" aparece em três lugares com **dois sentidos distintos**, então tenha
> cuidado:
> - Em alvos de `match` / `when` e no payload de hook (campo `capability` / env `OCTOMIND_CAPABILITY`), significa um
> **nome de capacidade** — a capacidade de tap resolvida que é dona da ferramenta (por exemplo, `shell`, `filesystem-read`).
> - Em `[[guard]] has`, significa um **nome de servidor MCP** — o nome de uma entrada `[[mcp.servers]]` configurada e ativa no
> papel (por exemplo, `core`, `runtime`, `orchestration`, `filesystem`). Esses *não* são nomes de capacidade, então `has = "filesystem-read"`
> só funciona se isso também for um nome de servidor configurado.

### Como uma chamada de ferramenta resolve para uma capacidade

Os alvos de `match` / `when` e o valor `capability`/`OCTOMIND_CAPABILITY` do hook usam todos um **nome de capacidade**. O Octomind
resolve o par `(server, tool)` de uma chamada para esse nome assim:

1. **Manifestos estáticos de tap primeiro** — um mapa `(server, tool) → capability` é montado a partir do
  `allowed_tools` de cada capacidade instalada. Uma capacidade "possui" uma ferramenta quando o `allowed_tools` lista `server:tool` (exato) ou `server:*`
  (curinga). Entradas exatas `(server, tool)` têm precedência sobre `server:*`; o primeiro dono descoberto tem precedência dentro de
  cada mapa.
2. **Fallback da sobreposição de runtime** — extras de ferramenta de servidores estáticos contribuídos pela ativação de capacidade em execução são verificados
  em seguida, usando nomes exatos.
3. **Sem dono → sem correspondência.** Uma ferramenta sem nenhuma das duas entradas não resolve para capacidade alguma e não corresponde a um alvo da DSL.
  Ferramentas configuradas direto ainda podem ter dono se uma capacidade instalada declarar o par `(server, tool)` delas.

Então o nome de capacidade da ferramenta `view`, digamos, é a capacidade de tap que lista `filesystem:view` (ou `filesystem:*`)
no `allowed_tools` — não o nome de servidor `filesystem`. `/mcp full` mostra nomes de servidor/ferramenta, não o mapa resolvido de
posse por capacidade. Inspecione os arquivos de provedor das capacidades instaladas e, numa observação ao vivo, o valor
`capability` do payload de um hook. O hook abaixo funciona sem filtro `match`, inclusive em ferramentas locais sem
capacidade dona:

```toml
[[hook]]
on = "any"
script = ".agents/hooks/show-owner"
```

```bash
mkdir -p .agents/hooks
cat > .agents/hooks/show-owner <<'EOF'
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
print(json.dumps({key: payload[key] for key in ("tool", "capability")}), file=sys.stderr)
sys.exit(1)
EOF
chmod +x .agents/hooks/show-owner
```

Rode com `/loglevel debug` e faça uma chamada de ferramenta. Este script de diagnóstico sai com 1 para o runner de hooks registrar o stderr; o
stdout vazio evita feedback no inbox. Remova o hook de diagnóstico ao terminar.

```text
/loglevel debug
Use an available read-only tool to inspect the project directory.
/loglevel info
```

## Condições `when` (lista com sinal)

Usadas por `[[guard]]` (histórico da sessão inteira) e `[[validator]]` (histórico desde a última execução). Cada entrada é um alvo da DSL
com um prefixo de sinal:

```toml
when = [
  "+filesystem-write",                  # was used
  "-shell(command=cargo test)",         # was NOT used
]
```

- `+target` = existe ao menos uma chamada correspondente na janela de histórico relevante.
- `-target` = não existe chamada correspondente na janela de histórico relevante.

Todos os itens de `when` são combinados com E. O histórico é o log de chamadas permitidas da sessão, registradas antes da execução; chamadas bloqueadas
não entram, e um erro posterior da ferramenta não apaga uma chamada permitida.

## Guardrail `pipe`: transformação da entrada antes do modelo

Roda um script correspondente sobre a entrada bruta do usuário **antes de o modelo vê-la**. O script recebe a mensagem no
stdin; o stdout substitui a mensagem enviada ao modelo. Um código de saída diferente de zero é uma parada total — a mensagem não é enviada ao
modelo e um erro é exibido.

No máximo um `[[pipe]]` pode corresponder a cada mensagem; várias correspondências são um erro.

```toml
[[pipe]]
name    = "prepare"                        # required: identifier
command = "./scripts/prepare-input.sh"       # required: path relative to workdir
match   = ".*"                              # optional: regex on user message text
when    = "any"                             # optional: "first" | "any" (default)
roles   = ["developer"]                    # optional: role filter
```

### Semântica

- Avaliado em toda mensagem do usuário (sujeito aos filtros).
- Ordem de avaliação dos filtros (do mais barato): `roles` → `when` → `match`.
- No máximo um pipe pode corresponder a cada mensagem. Se dois ou mais corresponderem, um erro é exibido e a mensagem não é enviada
  ao modelo.
- O pipe roda no diretório de trabalho da sessão.
- Timeout de espera pela saída: 300 segundos (igual a hooks e validators); o stdin é escrito ao mesmo tempo.

### Campos

| Campo | Tipo | Obrigatório | Notas |
|---|---|---|---|
| `name` | string | sim | identificador, usado em mensagens de erro e na variável `PIPE_NAME` |
| `command` | caminho | sim | caminho do script, relativo ao workdir (ou absoluto) |
| `match` | regex | não | regex no texto da mensagem do usuário; vazio = corresponde a todas as mensagens |
| `when` | enum | não | `"first"` (só a primeira mensagem) ou `"any"` (padrão, toda mensagem) |
| `roles` | lista de strings | não | filtro de papel; uma entrada corresponde exatamente à tag do agente em execução, ou nomeia o namespace dele (a parte antes de `:`). `developer` corresponde a `developer` e `developer:acme`; `developer:acme` corresponde só a essa variante; `developer:default` é `developer` |

### Contrato do script

| Canal | Uso |
|---|---|
| **cwd** | workdir da sessão |
| **stdin** | texto bruto da mensagem do usuário |
| **env** | `OCTOMIND_ROLE`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR`, `PIPE_NAME`, `PIPE_RUN_COUNT`, `SESSION_MESSAGE_COUNT` |
| **stdout** | substitui a mensagem do usuário (usado como está, sem aparar) |
| **stderr** | registrado em debug; usado no erro de rejeição quando o código de saída é diferente de zero |
| **exit 0** | o stdout vira a nova mensagem do usuário |
| **exit ≠ 0** | parada total — erro exibido, mensagem não enviada ao modelo |
| **timeout** | 300 s; morto → parada total |

### Variáveis de ambiente

| Variável | Descrição |
|---|---|
| `OCTOMIND_ROLE` | papel da sessão atual (por exemplo, `developer`) |
| `OCTOMIND_WORKDIR` | caminho do diretório de trabalho da sessão |
| `OCTOMIND_SCRIPT_DIR` | diretório do script original (`$0` é a cópia instantânea da sessão) |
| `PIPE_NAME` | o campo `name` da entrada `[[pipe]]` |
| `PIPE_RUN_COUNT` | quantas vezes este pipe foi chamado nesta sessão (começa em `1`) |
| `SESSION_MESSAGE_COUNT` | número de entradas que passaram pelo caminho de processamento de pipes, incluindo a tentativa atual mesmo se nenhum pipe corresponder ou ela for rejeitada; não é uma contagem de comandos com barra |

### Exemplo: validar o formato da entrada

```toml
[[pipe]]
name    = "validate"
command = "./scripts/validate-input.sh"
```

Salve isto como `scripts/validate-input.sh` e rode `chmod +x scripts/validate-input.sh`:

```bash
#!/usr/bin/env bash
set -euo pipefail
input=$(cat)
if [[ "$input" != Task:* ]]; then
  printf '%s\n' 'Start the request with Task: followed by the work to do.' >&2
  exit 1
fi
printf '%s\n' "$input"
```

Com este pipe no lugar do pipe do início rápido, tente:

```bash
printf '%s\n' 'Task: Explain the project layout.' | octomind run developer --format jsonl
```

Comandos com barra conhecidos são despachados à parte; um pipe não serve para proibir `/exit` ou `/done`.

### Exemplo: enriquecer a primeira mensagem com contexto

Reaproveite o script do início rápido com este pipe em vez da entrada que captura tudo:

```toml
[[pipe]]
name    = "context-enricher"
command = "./scripts/prepare-input.sh"
when    = "first"
roles   = ["developer"]
```
---

## `[[guard]]` — regras de negação antes da chamada

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"   # required: DSL target on the call
has     = "filesystem"                   # optional: MCP server must be in merged config
when    = ["-filesystem-read"]           # optional: history filter
message = "rm -rf blocked."              # required: shown to the model
```

### Semântica

- Avaliadas na ordem de declaração; **a primeira correspondência tem precedência**.
- Todas as condições combinadas com E. A regra só dispara quando:
  - o alvo de `match` casa a chamada atual, E
  - toda entrada de `has` é o nome de um **servidor** MCP na configuração mesclada do papel, E
  - todo item de `when` é satisfeito contra o log de chamadas da sessão.
- **`has` usa nomes de servidores MCP, não de capacidades.** É comparado com o conjunto de entradas `[[mcp.servers]]`
  configuradas e ativas no papel atual (por exemplo, `core`, `runtime`, `orchestration`, `filesystem`) — *não* contra o vocabulário de capacidades
  usado por `match`/`when`. A verificação lê os nomes de servidor da configuração mesclada; não verifica uma conexão ativa nem
  inclui todo servidor registrado dinamicamente.
- Quando a regra dispara, a chamada é **bloqueada** antes de o executor rodar. O modelo recebe um erro sintético de ferramenta:
  `[guardrail] <message>`.

### Campos

| Campo | Tipo | Obrigatório | Notas |
|---|---|---|---|
| `match` | alvo da DSL | sim | a chamada a corresponder |
| `has` | string ou lista | não | filtro por nome de **servidor** MCP configurado (por exemplo, `core`, `filesystem`); vazio = sem filtro. Não é nome de capacidade. |
| `when` | lista de `+/-target` | não | filtro de histórico; vazio = sem filtro |
| `message` | string | sim | o texto que o modelo vê |

### Exemplo: política de shell em níveis

Estes exemplos exigem os nomes de posse de capacidade instalada `shell` e `filesystem-read`, e um servidor configurado chamado
`filesystem` onde `has` é usado. Eles comparam o texto literal do argumento, não a semântica do shell; não cobrem todo
comando destrutivo equivalente.

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?\\s+/)"
message = "Refusing rm -rf on root paths."

[[guard]]
match   = 'shell(command=git push.*(?:--force(?:\s|$)|-f(?:\s|$)))'
message = "Force push blocked. Use --force-with-lease and ask first."

[[guard]]
match   = "shell(command=^ls\\b)"
has     = "filesystem"
when    = ["-filesystem-read"]
message = "Use the available file-listing tool instead of ls."
```

`has = "filesystem"` confere se o servidor MCP `filesystem` está na configuração mesclada do papel; `when = ["-filesystem-read"]`
confere se a *capacidade* `filesystem-read` ainda não foi usada nesta sessão — dois namespaces diferentes trabalhando
juntos.

### Desempenho

Os guards são avaliados **em lote, na ordem de chegada, antes de qualquer ferramenta iniciar**. Cada chamada permitida é registrada no log
da sessão, para que a próxima chamada do mesmo lote a veja via `when`, mesmo antes de a anterior ter executado ou tido sucesso.
Chamadas bloqueadas nunca chegam ao executor — nenhum tempo é desperdiçado.

---

## `[[hook]]` — scripts depois do resultado

```toml
[[hook]]
match  = "shell(command=^cargo build)"   # optional: filter on the call
result = "error\\[E\\d+\\]"              # optional: regex on result text
on     = "any"                           # optional: "success" | "error" | "any"
script = ".agents/hooks/cargo-summary.sh"   # required: path relative to workdir
```

### Semântica

- Dispara depois que cada resultado de ferramenta chega, depois de o lote comum de ferramentas terminar e antes do truncamento/condensação e
  da entrega ao modelo.
- Todos os hooks correspondentes disparam (sem "a primeira tem precedência"). Vários hooks se compõem.
- São pulados em ferramentas bloqueadas por guardrail — o resultado sintético não é um resultado de verdade.
- O script roda com o contexto da ferramenta no stdin e no ambiente. Exit 0 = nada; exit ≠ 0 = stdout enviado ao inbox
  da sessão (entregue como feedback gerenciado pelo sistema numa requisição seguinte). O stdout é aparado primeiro; se ficar vazio,
  nada é enviado, mesmo com código de saída diferente de zero.

### Campos

| Campo | Tipo | Obrigatório | Notas |
|---|---|---|---|
| `match` | alvo da DSL | não | filtro de chamada; vazio/espaços = qualquer ferramenta (ignorado, tratado como sem filtro) |
| `result` | regex | não | regex no texto do resultado; `result = ""` compila como uma regex que corresponde a tudo (diferente de `match`, que ignora o vazio), então corresponde a qualquer resultado, inclusive vazio |
| `on` | enum | não | `success`, `error` ou `any` (padrão) |
| `script` | caminho | sim | relativo ao workdir ou absoluto |

### Contrato do script

| Canal | Uso |
|---|---|
| **cwd** | workdir da sessão |
| **stdin** | JSON `{capability, tool, tool_id, params, result, success}` (`capability` = nome de capacidade resolvido, ou `null` se a ferramenta não pertence a nenhuma) |
| **env** | `OCTOMIND_CAPABILITY`, `OCTOMIND_TOOL`, `OCTOMIND_SUCCESS=1\|0`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR` |
| **stdout** | enviado ao inbox da sessão se exit ≠ 0; aparado primeiro |
| **stderr** | registrado em debug quando o código de saída é diferente de zero, nunca injetado; o stderr de exit 0 não é registrado |
| **exit 0** | nada |
| **exit ≠ 0** | stdout aparado → inbox; se vazio depois de aparar, nada é enviado |
| **timeout** | 300 s; morto → nada injetado |

### Exemplo: interpretar erros do cargo depois de cada build

```toml
[[hook]]
match  = "shell(command=cargo (build|test|check))"
result = "error\\["
script = ".agents/hooks/cargo-summary.sh"
```

Salve isto como `.agents/hooks/cargo-summary.sh` (exige `jq`) e torne executável:

```bash
#!/usr/bin/env bash
set -euo pipefail
payload=$(cat)
errors=$(printf '%s' "$payload" | jq -r '.result' | grep -oE 'error\[E[0-9]+\]' | sort -u || true)
[ -z "$errors" ] && exit 0
printf '%s\n' "Build emitted: $errors. Inspect the diagnostics before continuing."
exit 1
```

```bash
chmod +x .agents/hooks/cargo-summary.sh
printf '%s' '{"capability":"shell","tool":"shell","tool_id":"build-1","params":{"command":"cargo check"},"result":"error[E0308]: mismatched types","success":false}' | .agents/hooks/cargo-summary.sh
```

Esta chamada direta deve imprimir a mensagem de diagnóstico e sair com 1; ela não roda o Cargo.

---

## `[[validator]]` — scripts de fim de turno

```toml
[[validator]]
name   = "test-before-done"
match  = "(?i)\\b(done|finished|completed)\\b"   # optional: regex on assistant message
when   = [                                        # optional: tool-history filter
  "+filesystem-write",
  "-shell(command=cargo test)",
]
roles  = ["developer"]                            # optional: role filter
script = ".agents/validators/remind-tests.sh"
```

### Semântica

- Dispara uma vez no fim do turno do assistente (depois que o modelo produz a mensagem final, sem mais chamadas de ferramenta).
- Cursor por validator no log de chamadas da sessão. `when` é avaliado contra `call_log[cursor..]` — ou seja, **chamadas desde que
  este validator rodou pela última vez**. Ao rodar, o cursor avança para `call_log.len()`.
- Todos os filtros combinados com E. Nenhum definido → dispara em todo turno (como uma skill).
- Validators de guardrail rodam no fim de **todo** turno do assistente (sujeitos só aos filtros `roles`/`when`/`match`).
  São um sistema separado dos scripts validate de `SKILL.md` e **não** dependem da flag
  `[skills].auto_validation` — essa flag só controla validators de skills.
- Com exit ≠ 0, o stdout é aparado, envolvido em `<validation validator="<name>">…</validation>` e enviado ao
  inbox da sessão. Se o stdout ficar vazio depois de aparar, nada é enviado, mesmo com código de saída diferente de zero.

### Campos

| Campo | Tipo | Obrigatório | Notas |
|---|---|---|---|
| `name` | string | sim | identificador único, usado no cursor e na tag XML |
| `match` | regex | não | comparado contra o texto da mensagem final do assistente |
| `when` | lista de `+/-target` | não | verificação de histórico contra o trecho desde a última execução |
| `roles` | lista de strings | não | filtro de papel; uma entrada corresponde exatamente à tag do agente em execução, ou nomeia o namespace dele (a parte antes de `:`). `developer` corresponde a `developer` e `developer:acme`; `developer:acme` corresponde só a essa variante; `developer:default` é `developer` |
| `script` | caminho | sim | relativo ao workdir ou absoluto |

### Ordem de curto-circuito dos filtros (do mais barato)

1. **filtro de papel** — pula o validator inteiro se nenhuma entrada da lista corresponder ao papel da sessão atual.
2. **filtro `when`** — recorta o log de chamadas a partir do cursor deste validator e roda as verificações `+used / -unused`.
3. **regex `match`** — roda a regex sobre o texto da mensagem final do assistente.

Só validators que passam nos três filtros iniciam o script. O cursor avança **quando a task assíncrona de execução é
agendada**, antes de saber se o processo iniciou no SO. Uma falha ao iniciar, um timeout ou um código de saída diferente de zero ainda consomem essa
janela de histórico.

### Contrato do script

| Canal | Uso |
|---|---|
| **cwd** | workdir da sessão |
| **stdin** | JSON `{validator, role, assistant_text, triggered_by:[{capability,params}, …]}` |
| **env** | `OCTOMIND_VALIDATOR`, `OCTOMIND_ROLE`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR` |
| **stdout** | aparado, depois envolvido + enviado ao inbox se exit ≠ 0 |
| **stderr** | registrado em debug quando o código de saída é diferente de zero; o stderr de exit 0 não é registrado |
| **exit 0** | nada |
| **exit ≠ 0** | `<validation validator="<name>">stdout</validation>` → inbox; se o stdout ficar vazio depois de aparar, nada é enviado |
| **timeout** | 300 s |

`triggered_by` lista as chamadas do trecho desde a última execução que corresponderam a um alvo `+used`. Quando o validator não tem
alvos `+used` configurados, contém **toda** chamada do trecho — ou seja, tudo que aconteceu desde que este
validator rodou pela última vez — então um validator sempre ativo ainda vê a janela inteira de atividade.

### Exemplo: sugerir uma verificação depois de edições

O histórico não prova que os testes passaram: a condição negativa de shell abaixo significa que nenhuma chamada correspondente foi tentada, não que nenhuma
execução tenha tido sucesso. O script pede ao modelo que respeite as instruções de verificação do usuário.

```toml
[[validator]]
name   = "test-after-edit"
when   = ["+filesystem-write", "-shell(command=cargo test)"]
script = ".agents/validators/remind-tests.sh"
```

Salve isto como `.agents/validators/remind-tests.sh` e torne executável:
```bash
#!/usr/bin/env bash
printf '%s\n' "Edits were attempted without a recorded cargo test call. Follow the user’s verification instructions and report validation limits."
exit 1
```

```bash
mkdir -p .agents/validators
# Save remind-tests.sh above in this directory before running chmod.
chmod +x .agents/validators/remind-tests.sh
```

### Exemplo: verificação sempre ativa da resposta

```toml
[[validator]]
name   = "validation-statement"
script = ".agents/validators/validation-statement"
```

Sem filtros, ele roda no fim de todo turno pelo caminho compartilhado de resposta. Salve este script completo como
`.agents/validators/validation-statement`:

```python
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
if "validation" not in payload["assistant_text"].lower():
    print("Include a validation statement describing what you checked and what remains unverified.")
    sys.exit(1)
```

```bash
chmod +x .agents/validators/validation-statement
printf '%s' '{"validator":"validation-statement","role":"developer","assistant_text":"Changed the docs.","triggered_by":[]}' | .agents/validators/validation-statement
```

Esta verificação direta emite feedback e sai com 1; inclua uma declaração de validação para obter exit 0. Validators de guardrail não têm
o teto `[skills].max_retries`, então projete os scripts para pararem de emitir feedback quando o problema for resolvido.

---

## Como o histórico funciona (log de chamadas)

Nos lotes comuns de ferramentas, a sessão mantém um único log ordenado de chamadas: `Vec<(capability, params)>`. Toda
chamada de ferramenta **permitida** é acrescentada antes da execução, então fica no histórico mesmo que a ferramenta externa retorne
um erro depois. Chamadas bloqueadas não são registradas porque nunca executam.

- O `when` do `[[guard]]` lê o log inteiro (histórico da sessão).
- O `when` do `[[validator]]` lê `log[cursor..]`, com cursor por validator.
- `[[hook]]` não usa `when` — é uma reação por resultado.

Essas condições acompanham chamadas tentadas, não desfechos. Uma condição `+shell(command=cargo test)` pode ser satisfeita por um
teste que falhou ou por uma chamada permitida anterior no mesmo lote. Use verificações reais em scripts ou os resultados das ferramentas para
estabelecer sucesso.

A ação `capability` do `tap` em chamada única na sessão principal roda inline. As regras `[[guard]]` valem para ela e ela
entra no log de chamadas, mas os scripts `[[hook]]` não rodam para ela. Guardrails não são um sandbox completo de processos
ou de arquivos.

---

## Ordem de execução

```text
User sends message
  ├── run_pipe (pre-model):
  │     evaluate [[pipe]] rules (roles → when → match)
  │     at most one pipe may match; multiple = error
  │     if matched → spawn script, stdin = user message
  │       exit 0 → stdout replaces user message
  │       exit ≠ 0 → hard stop, error displayed
  │     if no match → pass through unchanged
LLM receives (possibly transformed) user message
LLM emits tool calls [t0, t1, …]
  ├── check_batch (pre-call):
  │     for each ti in arrival order:
  │       resolve capability
  │       evaluate [[guard]] rules
  │       if blocked → don't spawn, return synthetic error
  │       if allowed → record in call log; execute after batch checks
  ├── join_all (parallel tool execution)
  ├── run_hooks (post-result):
  │     for each (call, real result):
  │       evaluate [[hook]] rules
  │       spawn matching scripts in parallel
  │       non-zero exits with non-empty (trimmed) stdout → inbox push
  ├── truncate large plain-text outputs (a plugin may also condense them)
  ├── return results to the LLM
LLM produces final assistant message (no more tool calls)
  ├── run_turn_validators:
  │     for each [[validator]] in declaration order:
  │       role filter → when filter → match filter
  │       survivors spawn scripts; advance their cursors immediately
  │         (cursor moves regardless of exit code — "the validator ran")
  │       collect outputs; non-zero exits → wrap + inbox push
Inbox feedback flows into a subsequent API request as system-managed user-role content
```

---

## Roteamento do inbox

Injeções de hook e validator caem no **inbox da sessão** — a mesma fila usada por validators de skills, mensagens
agendadas, webhooks etc. O loop da sessão esvazia o inbox antes da próxima requisição de API. Cada script com código de saída diferente de zero e
stdout aparado não vazio gera uma entrada no inbox; as entradas são liberadas na ordem em que foram enfileiradas.

Tipos de origem no inbox (o campo `source_kind` na saída JSONL/WebSocket) emitidos por guardrails:

| Origem | Quando |
|---|---|
| `guardrail_hook` | um script `[[hook]]` saiu com código diferente de zero (com stdout aparado não vazio) |
| `guardrail_validator` | um script `[[validator]]` saiu com código diferente de zero (com stdout aparado não vazio) |

Esses dois valores permitem distinguir injeções de guardrail das outras origens do inbox que compartilham a mesma fila —
`skill_validator`, `schedule`, `monitor`, `background_job`, `webhook`, `tap_run`, `skill` e `inject`. Faça grep no stream JSONL/WebSocket
por `source_kind` para filtrar só a saída de guardrails. Veja [Servidor
WebSocket](../integration/01-websocket-server.pt-br.md) para o schema completo de saída estruturada.

---

## Dicas de autoria

- **Comece permissivo e aperte com o tempo.** Um `[[guard]]` errado bloqueia trabalho de verdade; um `[[validator]]` errado só incomoda.
  Prefira validators enquanto itera.
- **Use `+used / -unused` em regras condicionais, não `[[guard]]`s separados.** Compor duas regras com `when` é mais claro
  que três regras sem histórico.
- **Mantenha os scripts rápidos.** Scripts de hook e validator rodam de forma síncrona na fronteira do turno; um script de 30 segundos é uma
  pausa de 30 segundos. O timeout de 300 s é uma rede de segurança, não uma meta.
- **stdout = a mensagem, stderr = depuração.** Se você injeta ruído, isso consome contexto do modelo e pode disparar
  outra resposta. O feedback é gerenciado pelo sistema, não é uma instrução nova do usuário. Seja preciso.
- **Verifique o comportamento do script primeiro.** Use os exemplos de stdin direto acima e depois observe as injeções reais na sessão. Por
  exemplo, com o validator de declaração de validação instalado:

```bash
printf '%s\n' 'Reply with the single word Hello.' | octomind run developer --format jsonl \
  | jq 'select(.type == "injected") | select(.source_kind == "guardrail_validator")'
```

Isso verifica eventos de feedback, não se um guard negou uma ferramenta. Guards retornam erros de ferramenta em vez de eventos injetados de
hook/validator, e a escolha de ferramentas pelo modelo pode variar.

---

## Diferenças em relação a skills

| | Validators de skills (`programming-rust` etc.) | Guardrails (`[[validator]]`) |
|---|---|---|
| Origem | `<tap>/agents/<namespace>/skills/<name>/validate` | `.agents/guardrails.toml` (projeto) |
| Gatilho | skill ativa mais validação ativada | declarado no arquivo de guardrails |
| Estado | ativação automática de skills | cursor por validator no log de chamadas |
| Filtro | sempre, com a skill ativa | `roles` + `when` + `match` |
| Depende de `[skills].auto_validation` | sim — a flag ativa/desativa os scripts validate de skills | não — validators de guardrail sempre rodam no fim do turno |
| Envoltório | `<validation skill="…">` | `<validation validator="…">` |

Eles compartilham o caminho do inbox e o padrão de ativação por falha, mas ficam em camadas diferentes — skills são reutilizáveis
entre projetos, guardrails são política local do projeto.

## Perguntas comuns

**Por que a regra não carregou?** Numa sessão interativa, um erro de leitura desativa o arquivo escrito inteiro
(execuções não interativas se recusam a iniciar). Confira a sintaxe TOML, o escape de regex, as entradas `when` com sinal e
os nomes únicos de pipe/validator. Comece uma sessão nova e inspecione a saída de debug:

```bash
octomind config --log-level debug
octomind run developer
```

**Por que uma regra de negação não corresponde?** O alvo dela é um nome de capacidade resolvido, não um nome de ferramenta. Use o hook de posse
acima; ferramentas sem dono precisam de um hook sem filtro ou de outro mecanismo de imposição. `has` verifica a presença do servidor na
configuração, e um filtro `roles` casa a tag do agente ou o namespace dela.

**Por que o feedback do script não aparece?** Hooks/validators só injetam stdout não vazio quando o código de saída é diferente de zero. Um timeout ou falha ao
iniciar não injeta feedback de correção. Confira as permissões de execução e o caminho do script. O filho direto é morto no
timeout; a limpeza de processos descendentes não é garantida.

**Regras geradas sobrescrevem este arquivo?** Não. Um plugin pode registrar regras numa sessão, e o Octomind as acrescenta
depois das escritas. O plugin Besydr faz isso com as regras que gera, que vêm ativadas por padrão; gerencie-as
com o comando `/learning evolution` dele. Veja [Aprendizado](13-learning.pt-br.md).

## Referência do código

| Área | Código |
|---------|--------|
| Schema do arquivo e correspondência | [src/config/guardrails.rs](../../src/config/guardrails.rs) |
| Estado de sessão, posse, histórico | [src/session/guardrails.rs](../../src/session/guardrails.rs) |
| Execução de pipes | [src/session/pipe.rs](../../src/session/pipe.rs) |
| Hooks e validators | [src/session/hooks.rs](../../src/session/hooks.rs) |
| Ordenação de lotes e roteamento do inbox | [src/session/chat/response/tool_execution.rs](../../src/session/chat/response/tool_execution.rs), [src/session/inbox.rs](../../src/session/inbox.rs) |
| Regras registradas por plugins | [src/session/guardrails.rs](../../src/session/guardrails.rs) (`sync_plugin_rules`) |

## Veja também

- [Skills](15-skills.pt-br.md)
- [Ferramentas locais](17-local-tools.pt-br.md)
- [Eficiência de tokens](16-token-efficiency.pt-br.md)
- [Aprendizado entre sessões](13-learning.pt-br.md)
- [Servidor WebSocket](../integration/01-websocket-server.pt-br.md)
- [Referência de configuração](../reference/03-config-reference.pt-br.md)
