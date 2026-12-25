# Desenvolvimento de servidores MCP: crie um servidor MCP embutido em Rust

Adicione um servidor MCP embutido em Rust quando estiver estendendo o próprio Octomind, das definições de ferramentas e roteamento à
verificação. Este guia para quem contribui também cobre ativação por papel, tratamento de erros e um exemplo completo.

## Quando adicionar um servidor novo

Adicione um servidor embutido quando precisar de:

- Integração profunda com o interior do Octomind (estado da sessão, configuração)
- Funcionalidade que não faz sentido como processo externo
- Ferramentas que precisam de acesso ao coordenador MCP

Para ferramentas externas, use um servidor `stdio` ou `http` configurado; veja [Ferramentas MCP](../usage/07-mcp-tools.pt-br.md). Para um script
do projeto, veja [Ferramentas locais](../usage/17-local-tools.pt-br.md).

> Terminologia: o código define uma ferramenta com a struct `McpFunction` (um `name`, uma `description` e `parameters`
> em JSON Schema), e chama a invocação em execução de `McpToolCall`, que retorna um `McpToolResult`. “Function” é a
> definição estática; “tool” é o que se pode chamar em execução.

> A menor referência para copiar: leia `src/mcp/core/functions.rs`, `src/mcp/core/recall.rs` e como o servidor `core` é
> ligado em `src/mcp/mod.rs`. O planejamento é feito por um plugin e não é um exemplo de definição de ferramenta.

## Servidores embutidos

Três servidores embutidos vêm como entradas `[[mcp.servers]]` em `config-templates/default.toml` (`core`,
`orchestration`, `runtime`):

| Servidor | Local | Ferramentas |
|--------|----------|-------|
| `core` | `src/mcp/core/` | `recall` quando a atenção ou a governança de atenção está ativada; `context` em uma sessão delegada |
| `orchestration` | `src/mcp/orchestration/` | `tap`, `schedule`, `monitor` |
| `runtime` | `src/mcp/runtime/` | `mcp`, `skill`, `capability` |

`filesystem` é referenciado pelos papéis distribuídos, mas não é declarado no array padrão de servidores. Conjuntos de ferramentas externas vêm
do tap/capacidade resolvido ou da sua configuração; inspecione os schemas descobertos em vez de presumir uma lista
fixa de ferramentas (`src/agent/registry.rs`, `src/mcp/server.rs`).

## Guia passo a passo

### 1. Criar o módulo do servidor

O exemplo abaixo adiciona `text_metrics`, que expõe `text_length` para contar os valores escalares Unicode de uma string. Esses
nomes são código de exemplo a implementar, não ferramentas já existentes.

```text
src/mcp/
  text_metrics/
    mod.rs        # Function definitions + execute fn
```

Comece todo arquivo Rust novo com o cabeçalho Apache 2.0 do repositório.

### 2. Implementar `get_all_functions()`

Devolva uma lista de definições `McpFunction`. O campo `parameters` é um JSON Schema montado com `serde_json::json!`.
`get_recall_function()` em `src/mcp/core/recall.rs` é o menor exemplo atual:

```rust
use crate::mcp::McpFunction;
use serde_json::json;

pub fn get_all_functions() -> Vec<McpFunction> {
    vec![McpFunction {
        name: "text_length".to_string(),
        description: "Count Unicode scalar values in a non-empty string.".to_string(),
        freeform: None,
        parameters: json!({
            "type": "object",
            "properties": {
                "text": {
                    "type": "string",
                    "description": "The text to count",
                    "minLength": 1
                }
            },
            "required": ["text"],
            "additionalProperties": false
        }),
    }]
}
```

Se sua lista de funções depender da configuração, receba `&Config` direto, como mostrado em [Funções dependentes da
configuração](#funções-dependentes-da-configuração).

### 3. Registrar listagem, roteamento e mapa de ferramentas

Adicione uma declaração de módulo e **três** braços de match: listagem e execução em `src/mcp/mod.rs`, mais o mapeamento em
`src/mcp/tool_map.rs`. Ligar só a listagem ou só a execução deixa a ferramenta indisponível ou sem rota.

**(a)** Declare o módulo perto das outras linhas `pub mod` (`src/mcp/mod.rs`):

```rust
pub mod text_metrics;
```

**(b)** Adicione um braço de listagem em `server_functions_for` para que a ferramenta seja oferecida ao modelo. Para um servidor sem estado,
use o auxiliar de cache `get_filtered_server_functions`:

```rust
"text_metrics" => {
    get_filtered_server_functions("text_metrics", &allowed, text_metrics::get_all_functions)
}
```

**(c)** Adicione um braço de execução em `route_builtin_tool` (`src/mcp/mod.rs`) que despache para sua função de execução e
transforme um erro duro em um resultado de erro leve:

```rust
"text_metrics" => {
    let result = text_metrics::execute_tool(call)
        .await
        .map_err(|e| format!("text_metrics tool failed: {}", e));
    match result {
        Ok(mut r) => {
            r.tool_id = call.tool_id.clone();
            Ok(r)
        }
        Err(msg) => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            msg,
        )),
    }
}
```

**(d)** Adicione o braço embutido em `build_tool_server_map_impl` em `src/mcp/tool_map.rs`:

```rust
"text_metrics" => crate::mcp::get_filtered_server_functions(
    "text_metrics",
    server.tools(),
    crate::mcp::text_metrics::get_all_functions,
),
```

Os dois mapas usam o primeiro servidor configurado para um nome de ferramenta duplicado. Escolha um nome distinto para evitar colisões
(`build_tool_server_map` e `build_tool_server_map_impl`).

### 4. Implementar a execução da ferramenta

Funções de execução recebem o `&McpToolCall` (que leva `tool_name`, `parameters` e `tool_id`) e geralmente
`&Config`. Elas retornam `anyhow::Result<McpToolResult>`. Leia os parâmetros de `call.parameters`:

```rust
use crate::mcp::{McpToolCall, McpToolResult};
use anyhow::Result;

pub async fn execute_tool(call: &McpToolCall) -> Result<McpToolResult> {
    match call.tool_name.as_str() {
        "text_length" => {
            let text = match call.parameters.get("text").and_then(|v| v.as_str()) {
                Some(v) if !v.is_empty() => v,
                // Soft (user-facing) failure: return Ok(error result), do NOT bail with Err.
                _ => return Ok(McpToolResult::error(
                    call.tool_name.clone(),
                    call.tool_id.clone(),
                    "text must be a non-empty string".to_string(),
                )),
            };

            Ok(McpToolResult::success(
                call.tool_name.clone(),
                call.tool_id.clone(),
                text.chars().count().to_string(),
            ))
        }
        other => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            format!("Unknown tool: {}", other),
        )),
    }
}
```

Referências existentes com as assinaturas exatas:

- `pub async fn execute_recall(call: &McpToolCall) -> Result<McpToolResult>` (`src/mcp/core/recall.rs`)
- `pub async fn execute_tap_command(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  (`src/mcp/orchestration/tap.rs`)
- `pub async fn execute_runtime_tool(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  (`src/mcp/runtime/mod.rs`)

**Contrato de tratamento de erros:**

- **Falhas leves / voltadas ao usuário** (parâmetro ausente, entrada ruim, rejeição da ferramenta): retorne
  `Ok(McpToolResult::error(name, tool_id, msg))`. O modelo vê o texto do erro e pode tentar de novo.
- **Falhas inesperadas do handler** também devem virar `Ok(McpToolResult::error(...))` na fronteira do handler.
  `route_builtin_tool` envolve defensivamente um `Err` retornado, mas uma implementação de ferramenta não deve depender desse recurso
  para falhas normais.

### 5. Adicionar o registro na configuração

Registre seu servidor em `config-templates/default.toml` ao distribuí-lo. Para uma execução de desenvolvimento, adicione o seguinte a um
`mcp-text-metrics.toml` ao lado, no seu diretório de configuração, depois de compilar o novo handler. `auto_bind` o ativa para a
tag exata de papel mostrada:

```toml
[[mcp.servers]]
name = "text_metrics"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`tools = []` significa que **todas** as ferramentas deste servidor são expostas. Um array não vazio filtra por nome exato ou por padrão
de prefixo com `*` no final (`is_tool_allowed_by_patterns`), por exemplo `tools = ["text_*"]`. Ativar uma capacidade em tempo de
execução (a ferramenta `capability` com `action = "enable"`) pode liberar ferramentas que esse filtro oculta.

Como alternativa, vincule o servidor por `server_refs` e `allowed_tools` de um papel. Adicione este papel novo a um
`roles.toml` ao lado, no seu diretório de configuração:

```toml
[[roles]]
name = "text_counter"
system = "Use text_length to count the supplied text."
welcome = "Send text to count."

[roles.mcp]
server_refs = ["text_metrics"]
allowed_tools = ["text_metrics:*"]
```

```bash
octomind run text_counter
```

Só declarar um servidor não o ativa para todos os papéis. Não adicione uma entrada `[[roles]]` parcial duplicada:
entradas de mesmo nome substituem o papel inteiro.

```bash
octomind config --validate
octomind run developer
```

Nessa sessão:

```text
/mcp
Use text_length to count the characters in "hello".
```

O handler recebe este formato interno de `McpToolCall` e retorna o texto `5`:

```json
{"tool_name":"text_length","parameters":{"text":"hello"},"tool_id":"demo-1"}
```

### 6. Mostrar dicas de mau uso (opcional)

Não há tabela estática de dicas para declarar. Para orientar o modelo quando ele usa mal uma ferramenta, envie uma dica de forma imperativa
de dentro da sua função de execução:

```rust
if crate::mcp::tool_map::get_server_for_tool("text_length").is_some() {
    crate::mcp::hint_accumulator::push_hint(
        "Use text_length when you need a Unicode scalar count of supplied text.",
    );
}
```

As dicas são por sessão, sem duplicatas e esvaziadas uma vez por rodada de ferramentas pela camada de sessão (`drain_hints()`), depois
injetadas como uma única mensagem com papel de usuário — assim guiam o modelo sem poluir as strings de resultado de cada ferramenta
(`src/mcp/hint_accumulator.rs`).

## Conformidade com o protocolo

Todas as ferramentas precisam seguir o protocolo MCP:

- Retorne `McpToolResult::error(...)` em vez de dar panic.
- Valide todos os parâmetros com mensagens de erro claras.
- Trate com elegância parâmetros ausentes, vazios ou de tipo errado.
- Ferramentas demoradas podem aceitar um token de cancelamento. Caso contrário, o cancelamento é aplicado centralmente por
  `try_execute_tool_call`, que põe seu future para competir com o
  sinal de cancelamento via `tokio::select!`. `execute_recall` e `execute_tap_command` não recebem token.
- `McpToolResult` é um wrapper interno com `tool_name`, `tool_id` e um `CallToolResult` do rmcp aninhado.
  Retorne os auxiliares de sucesso/erro; o resultado de protocolo aninhado leva blocos de conteúdo e um `isError` opcional.
  O despacho embutido é no próprio processo, então este wrapper não é ele mesmo uma resposta JSON-RPC externa.

### Retornar metadados junto com texto

Para anexar metadados estruturados a um resultado de sucesso, use `McpToolResult::success_with_metadata(name, tool_id, text,
json_value)`. Os metadados ficam no `structured_content` do resultado; `extract_content()` os acrescenta ao texto como
um bloco `[Metadata: ...]` (`src/mcp/mod.rs`). Por exemplo, isto pode substituir o retorno de sucesso dentro de `text_length`:

```rust
Ok(McpToolResult::success_with_metadata(
    call.tool_name.clone(),
    call.tool_id.clone(),
    text.chars().count().to_string(),
    serde_json::json!({"unit": "unicode_scalar", "count": text.chars().count()}),
))
```

## Testes

Monte um `McpToolCall` de verdade e passe-o à sua função de execução. Mantenha o corpo dos testes em um arquivo vizinho, seguindo a
convenção do repositório. O módulo de produção só o declara:

```rust
#[cfg(test)]
#[path = "text_metrics_tests.rs"]
mod tests;
```

Em `text_metrics_tests.rs`, coloque o mesmo cabeçalho de licença e verifique tanto o trabalho bem-sucedido quanto parâmetros inválidos.
`is_error()` é um método:

```rust
use super::*;
use crate::mcp::McpToolCall;

#[tokio::test]
async fn counts_unicode_scalars() {
    let call = McpToolCall {
        tool_name: "text_length".to_string(),
        parameters: serde_json::json!({"text": "aé"}),
        tool_id: "test-id".to_string(),
    };
    let result = execute_tool(&call).await.unwrap();
    assert!(!result.is_error());
    assert!(matches!(
        &result.result.content[0],
        rmcp::model::ContentBlock::Text(text) if text.text == "2"
    ));
    assert_eq!(result.tool_id, "test-id");
}

#[tokio::test]
async fn invalid_text_is_a_tool_error() {
    for parameters in [
        serde_json::json!({}),
        serde_json::json!({"text": ""}),
        serde_json::json!({"text": 42}),
    ] {
        let call = McpToolCall {
            tool_name: "text_length".to_string(),
            parameters,
            tool_id: "test-id".to_string(),
        };
        let result = execute_tool(&call).await.unwrap();
        assert!(result.is_error());
        assert_eq!(result.extract_content(), "text must be a non-empty string");
    }
}
```

Depois de adicionar o módulo de exemplo e a ligação, rode:

```bash
cargo test mcp::text_metrics::tests
cargo check --all-targets --all-features
```

Verifique também se a ferramenta é listada e roteada pelo papel configurado usando o exemplo de sessão acima; testes unitários
do handler sozinhos não exercitam os três braços de registro.

## Perguntas comuns

| Sintoma | Verifique |
|---------|-------|
| A ferramenta nunca aparece | Os dois braços de listagem, `server_refs`/`auto_bind` do papel e os filtros de ferramentas |
| A ferramenta listada não executa | `route_builtin_tool` e `build_tool_server_map_impl` |
| O servidor errado trata a chamada | Nomes de ferramenta duplicados; o primeiro servidor configurado tem precedência |
| `recall` não aparece | Atenção e governança estão desativadas, ou o papel exclui `core` |
| O servidor externo não inicia | Comando/URL, substituições de ambiente ausentes e stderr capturado |

Use os diagnósticos da sessão antes de mudar o roteamento:

```text
/mcp
/loglevel debug
```

## Padrões de referência

### Funções dependentes da configuração

Veja `core::get_all_functions(config)` para uma lista de ferramentas que depende da configuração.

### Cache de funções

As listas de funções embutidas sem estado são memorizadas por `get_filtered_server_functions(...)`, que guarda em cache por
chave de `server_type` + ferramentas permitidas em `INTERNAL_FUNCTION_CACHE` (`src/mcp/mod.rs`). As listas atuais de `runtime` e
`orchestration` usam esse cache. Servidores dependentes de configuração (como `core`) o pulam e chamam
`get_all_functions(config)` toda vez. `clear_function_cache()` esvazia o cache para testes ou mudanças de configuração.

### Timeouts e cancelamento

`timeout_seconds` é um campo do servidor, não `config.timeout`. Chamadas MCP externas usam um prazo de ociosidade renovado por notificações
de progresso em `src/mcp/client.rs`. O roteamento embutido fornece cancelamento, mas não envolve automaticamente todo
handler nesse timeout do servidor. Chamadas externas também têm um teto absoluto de vinte vezes o timeout de ociosidade. Os dois ficam suspensos
enquanto o usuário responde a uma elicitação da chamada (veja abaixo). Um embutido que tenha uma operação longa precisa implementar o próprio
prazo e retornar um erro leve ao expirar; copie a duração da configuração resolvida do servidor.

Este wrapper é um exemplo completo em torno do handler acima; chame-o do braço de execução se precisar dessa política:

```rust
pub async fn execute_with_timeout(
    call: &crate::mcp::McpToolCall,
    config: &crate::config::Config,
) -> anyhow::Result<crate::mcp::McpToolResult> {
    use crate::mcp::McpToolResult;
    let Some(server) = config.get_server_config("text_metrics") else {
        return Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics is not configured".into(),
        ));
    };
    match tokio::time::timeout(
        std::time::Duration::from_secs(server.timeout_seconds()),
        execute_tool(call),
    ).await {
        Ok(result) => result,
        Err(_) => Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics timed out".into(),
        )),
    }
}
```

### Verificações de posse de sessão para ferramentas dinâmicas

Se você adicionar ferramentas dinâmicas ou registradas em execução (por exemplo, ferramentas de servidores dinâmicos), saiba que
`execute_tool_without_cancellation` (`src/mcp/mod.rs`) aplica a posse de sessão: o mapa global de ferramentas pode conter ferramentas
registradas por outras sessões, então, num contexto de sessão, ele verifica se uma ferramenta dinâmica é definida na configuração ou
pertence à sessão atual, retornando um erro "belongs to another session" caso contrário. Ferramentas embutidas estáticas
(`recall`, `tap`, `schedule` etc.) e ferramentas locais do projeto no servidor sintético `local` pulam essa verificação.

### Captura de stderr do servidor

Em servidores stdio, as linhas do stderr são drenadas para um mapa privado `SERVER_STDERR` (`Arc<RwLock<HashMap<String,
StderrBuffer>>>` em `src/mcp/process.rs`) por tasks leitoras em segundo plano e aparecem nos diagnósticos de inicialização. Não há
um acessor público `get_server_stderr`.

### Progresso da inicialização

Para mostrar o progresso da inicialização na interface, passe um callback a `initialize_servers_for_role_with_callback(config,
Some(&callback))` (`src/mcp/mod.rs`). Ele recebe `McpInitProgress::Starting { servers }` antes da inicialização e
`McpInitProgress::Completed { server, success, function_count }` quando cada servidor externo termina. Os embutidos não precisam
iniciar processos. Por exemplo, dentro de uma função async que retorna `anyhow::Result<()>`:

```rust
let callback = |progress: crate::mcp::McpInitProgress| {
    crate::log_debug!("MCP initialization: {:?}", progress);
};
crate::mcp::initialize_servers_for_role_with_callback(config, Some(&callback)).await?;
```

### Contexto de sessão para servidores externos

Servidores externos recebem a sessão chamadora em `capabilities.experimental.session` (`build_client_info` em
`src/mcp/client.rs`). Conexões modernas (2026-07-28) o levam no `_meta` de toda requisição; conexões legadas o levam
uma vez no `initialize`. Uma conexão com um servidor é compartilhada por todas as sessões do processo, então cada chamada de ferramenta e
cada `tools/list` sobrescreve o valor do momento da conexão com o contexto da sessão chamadora.

As listas de ferramentas ficam em cache por servidor (`FUNCTION_CACHE` em `src/mcp/server.rs`) até o servidor reiniciar ou enviar
`tools/list_changed`. Uma lista que o servidor marca como `cacheScope: private` é buscada uma vez por sessão e descartada em
`cleanup_session`; qualquer outra lista é buscada uma vez e compartilhada por todas as sessões.

| Campo | Valor |
|-------|-------|
| `role` | Nome do papel (`developer` para o agente `developer`) |
| `project` | `octolib::utils::path_to_id(workdir)`: 16 caracteres hex gerados do remoto git normalizado, ou do caminho canônico quando não há remoto. Uma chave estável, não para exibição |
| `session_id` | ID de sessão do Octomind; vazio fora de uma sessão |
| `workdir` | O diretório âncora da sessão (absoluto), não a sobrescrita atual de `workdir` |
| `git` | Se o próprio `workdir` é a raiz de um repositório git (não de um repositório pai) |
| `shell` | Se a sessão pode chamar a ferramenta `shell` deste servidor agora (booleano). `false` quando o filtro de ferramentas do papel para este servidor deixa `shell` de fora. Ofereça recursos que rodam comandos (o parâmetro `check` do octofs nas ferramentas de edição) só quando for `true`. Uma conexão legada envia o valor que tinha ao conectar |
| `context_epoch` | Geração do contexto de modelo da sessão (inteiro sem sinal, só conexões modernas). Muda sempre que o modelo perde resultados de ferramentas que recebeu: compactação, cortes no lugar, reescritas do histórico por `/run`, resultados descartados por cancelamento, (re)inicialização da sessão. Os valores nunca se repetem |
| `script` | `true` em uma chamada de ferramenta feita por um script do code mode (só conexões modernas). O modelo vê apenas o que o script imprime, então não conte esse resultado como visto pelo modelo |

Regras para quem escreve servidores:

- Resolva o contexto por requisição e indexe o estado da sessão por `session_id`. Nunca o aplique uma vez por conexão: a
  próxima requisição pode ser de outra sessão.
- Use `project` quando uma chave opaca e estável bastar. Para uma chave legível (`github.com/org/repo`, ou
  `local/<parent>/<dir>` sem remoto), derive `octolib::utils::path_to_scope(workdir)`; as duas funções leem o
  mesmo remoto git, então as duas chaves sempre nomeiam o mesmo projeto.
- Trate a ausência de `experimental.session` como um cliente sem sessões (Claude Code, outros hosts) e recorra
  à raiz do próprio servidor.
- Se a lista de ferramentas depende da sessão (parâmetros ou valores permitidos que mudam por sessão), marque o
  resultado de `tools/list` com `cacheScope: private`. Uma lista pública é mostrada a todas as sessões.
- Se um resultado é respondido em relação ao que o servidor retornou antes (visões delta do octofs: "sem mudanças desde sua
  última visualização"), guarde esse estado por `session_id` e descarte-o quando `context_epoch` mudar — o modelo pode não
  o ter mais. Sem `context_epoch` (conexões legadas, outros hosts), nunca responda em relação a um resultado anterior.

O Octobrain (escopo de memória de `path_to_scope(workdir)`, lista privada de ferramentas nomeando os repositórios da sessão), o octofs
(workdir e cache de visualização por sessão) e o octocode (o diretório de cada sessão servido como `mcp --auto`) seguem essas
regras.

### Elicitação

O `elicitation/create` de um servidor externo é respondido por quem responde pela sessão que fez a chamada de ferramenta
(`src/mcp/elicitation.rs`). Cada ponto de entrada registra esse respondente com `set_answerer`, porque ele difere por
ponto de entrada e por cliente: a CLI interativa registra `Answerer::Terminal` (perguntas feitas na
caixa de entrada por `src/session/chat/elicitation.rs`); o servidor WebSocket o faz seguir a posse da saída (`SessionStream::set_owner` em
`src/websocket/stream.rs`): `Answerer::Client` enquanto o bind da conexão dona listou `elicitation_v1`, nenhum
caso contrário, e sem dono ativo as perguntas abertas da sessão terminam; o agente ACP registra `Client` quando o
`initialize` do cliente anunciou `clientCapabilities.elicitation`. Uma pergunta `Client` sai como `ServerMessage::Elicitation`
no canal de notificação da sessão (o ACP a traduz para o próprio `elicitation/create`), espera numa tabela de pendências e
é respondida por `resolve`. `cleanup_session` resolve as perguntas abertas de uma sessão como `cancel`; sessões sem
respondente recusam.

O roteamento de uma pergunta para a sessão (`calls_awaiting_elicitation` em `src/mcp/client.rs`) usa `IN_FLIGHT_CALLS`, o
registro de rodadas `tools/call` em andamento indexado por servidor e id de requisição:

- **Servidores 2026-07-28** retornam a pergunta como uma rodada `input_required` da própria chamada, então ela é respondida na
  task e sessão da chamada (`fulfill_input_requests`), entre rodadas, sem timer de rodada rodando.
- **Servidores antigos por Streamable HTTP** a enviam no stream de resposta da chamada; o rmcp a marca com o
  id de requisição daquela chamada (`InboundStreamOrigin::OutboundRequest`).
- **Servidores antigos por stdio** não carregam associação (o SEP-2260 não define campo na transmissão): a pergunta só é roteada quando
  todas as chamadas em andamento naquele servidor são da mesma sessão; senão, é recusada.

Uma chamada feita dentro de `with_non_interactive` (uma task MCP desanexada) nunca pergunta a ninguém. Enquanto uma pergunta está aberta,
o contador `awaiting_user` da chamada suspende o prazo de ociosidade e o teto absoluto; quando a rodada termina, o token
`ended` retira a pergunta mesmo que o servidor nunca a cancele. As capacidades seguem a mesma regra:
capacidades por requisição oferecem `elicitation` só quando a sessão chamadora tem um respondente; um handshake legado, que
fala por toda a conexão compartilhada, a oferece quando o processo chama `accept_elicitations` (CLI interativa,
`octomind server`, `octomind acp`). A servidores legados se oferece o protocolo 2025-11-25.

## Veja também

- [Arquitetura](02-architecture.pt-br.md)
- [Compilar do código-fonte](01-building-from-source.pt-br.md)
- [Ferramentas MCP](../usage/07-mcp-tools.pt-br.md)
- [Ferramentas locais](../usage/17-local-tools.pt-br.md)
- [Referência de configuração](../reference/03-config-reference.pt-br.md)
