# Comandos personalizados, agentes e templates de prompt

Adicione comandos personalizados, subagentes ACP e templates de prompt ao Octomind: defina-os num arquivo TOML no diretório de configuração.

## Primeiros passos

O comando `reduce` distribuído comprime o histórico da conversa pelo papel local `reduce`. Numa sessão existente:

```text
/run
/run reduce
```

No Unix, você pode [recarregar a configuração](03-configuration.pt-br.md#recarregar-um-processo-em-execução-unix) para carregar comandos que miram
papéis existentes. Se a mudança adiciona uma entrada `[[roles]]`, como `analysis` abaixo, a recarga inteira é rejeitada; reinicie o
Octomind. Um início novo fica assim:

```bash
octomind run assistant
```

Veja a [Referência de configuração](../reference/03-config-reference.pt-br.md) para os locais de configuração e as regras de carga.

## Tipos de extensão

- **Comandos** — etapas apoiadas em ACP acionadas de forma interativa com `/run <name>` (`[[commands]]`).
- **Agentes** — papéis de tap instalados ou privados da sessão, delegados via `orchestration:tap`.
- **Prompts** — templates de prompt reutilizáveis enfileirados com `/prompt <name>` (`[[prompts]]`).

Todos são definidos pelo usuário (ou fornecidos por um tap). A configuração padrão traz um comando (`reduce`) e um agente
(`context_gatherer`).

## Comandos personalizados

Comandos rodam com `/run <name> [input]` e executam via ACP (Agent Client Protocol). Modelo, prompt de sistema e acesso a ferramentas
MCP ficam na configuração `[[roles]]` — os comandos referenciam papéis pelo campo `command`.

Um comando escrito como `octomind acp <role>` roda dentro do próprio processo da sessão, então nada é iniciado para ele. Qualquer
outro programa é iniciado como processo filho e precisa falar ACP no stdio. Os casos em que `octomind acp` ainda ganha um
processo próprio estão listados em [Delegação de agentes](../integration/02-acp-protocol.pt-br.md#delegação-entre-agentes).

### Configuração

O exemplo abaixo é um comando personalizado ilustrativo — não vem por padrão e exige um papel `analysis`
correspondente em `[[roles]]` (veja o exemplo de papel abaixo):

```toml
[[commands]]
name = "analysis"
description = "Analyze the previous response and current request"
command = "octomind acp analysis"
input_mode = "last"
output_mode = "append"
output_role = "assistant"
```

`input_mode`, `output_mode` e `output_role` são **todos obrigatórios** — não têm padrão no serde, então omitir qualquer
um é erro de leitura do TOML. Só `workdir` tem padrão (`"."`).

### Modos de entrada

Como o comando recebe a entrada da conversa:

| Modo | Descrição |
|------|-------------|
| `"last"` | Entrada explícita mais a última resposta do assistente; com entrada vazia, a última resposta do assistente ou a última tarefa genuína do usuário |
| `"all"` | Transcrição cronológica sem mensagens de sistema, seguida da tarefa atual |
| `"summary"` | Texto do assistente concatenado, truncado em 2000 caracteres, mais a entrada atual e um pedido de resumo |

### Modos de saída

Como a saída do comando afeta a sessão:

| Modo | Descrição |
|------|-------------|
| `"none"` | Processamento intermediário, não modifica a sessão |
| `"append"` | Adiciona a saída como mensagem nova na sessão |
| `"replace"` | Mantém a primeira mensagem de sistema, reconstrói boas-vindas/instruções e insere todas as saídas do comando |
| `"last"` | Acrescenta à sessão só a última resposta (ignora várias saídas) |
| `"restart"` | Limpa todas as mensagens e insere só a última saída do comando |

### Campos do comando

| Campo | Tipo | Obrigatório | Descrição |
|-------|------|----------|-------------|
| `name` | string | sim | Nome do comando, digitado depois de `/run` |
| `description` | string | sim | Finalidade legível (mostrada na ajuda) |
| `command` | string | sim | Comando ACP a executar: `octomind acp <role_name>` |
| `workdir` | string | não | Diretório de trabalho (o único campo com padrão: `"."`). Caminhos relativos resolvem contra o diretório de trabalho da sessão. |
| `input_mode` | string | sim | `"last"`, `"all"` ou `"summary"` |
| `output_mode` | string | sim | `"none"`, `"append"`, `"replace"`, `"last"`, `"restart"` |
| `output_role` | string | sim | `"assistant"` ou `"user"` — papel das mensagens de saída. Sem padrão; precisa ser definido explicitamente. |

O campo `command` é separado por espaços em executável e argumentos; não é avaliado por um shell. Não
embuta aspas, pipes nem atribuições de ambiente do shell. Para uma lógica de inicialização complexa, aponte `command` para um executável wrapper que inicie o servidor ACP. Modelo, prompt de
sistema e acesso a ferramentas são resolvidos pelo papel filho ACP.

Exemplo de definição de papel (na configuração ou em taps) que o comando `analysis` acima miraria:
```toml
[[roles]]
name = "analysis"
system = "Analyze the supplied code or requirements. Identify assumptions, concrete risks, and next steps."
welcome = ""

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### Uso

```text
/run
/run analysis Check the assumptions in this design
```

`/run` resolve comandos por `Config::get_role_config`; o merge de configuração atual fornece o conjunto global de `[[commands]]`
aos papéis. O pai usa o conjunto de comandos resolvido do papel atual; o executável em `command` escolhe o papel filho.
Palavras adicionais depois do nome viram a entrada explícita. Sem elas, `/run` fornece a última tarefa genuína do usuário.
Verificações de gasto de sessão e de requisição podem recusar a execução antes de o filho iniciar.

## Agentes

Veja [Delegar trabalho a papéis de tap](../use-cases/05-multi-agent-delegation.pt-br.md) para criar, rodar e salvar um especialista.

## Templates de prompt

Prompts reutilizáveis enviados à sessão com `/prompt <name>`. O texto do prompt entra no inbox da sessão e é pego
pelo loop principal como uma **mensagem de usuário** comum no turno seguinte — então a IA responde a ele como um turno novo de usuário; não é
acrescentado em silêncio. O template é enviado literalmente: a substituição de variáveis de template de prompt (`{role}`, `{model}` etc.)
não está implementada hoje.

O campo `description` é opcional; os exemplos abaixo o definem, mas pode ser omitido.

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""

[[prompts]]
name = "explain"
description = "Ask for detailed explanation"
prompt = "Please provide a detailed explanation of the code/concept above."

[[prompts]]
name = "test"
description = "Request test cases"
prompt = """Please help create comprehensive tests:
- Unit test cases
- Edge cases and error conditions
- Integration test considerations"""
```

### Uso

```text
/prompt
/prompt review
```

## Perguntas comuns

**Por que meu comando não aparece no `/run`?** Coloque-o em `[[commands]]`. Se o papel de destino já existe, recarregue a
configuração no Unix ou reinicie o Octomind. Se você também adicionou uma entrada `[[roles]]`, a recarga inteira é rejeitada;
reinicie. Depois chame `/run` de novo para listar os comandos carregados.

**Por que um comando não inicia?** Confirme que o executável está instalado e que o papel resolve. Definir um comando não define um papel.

```bash
octomind acp analysis --help
```

Isso verifica a sintaxe da linha de comando; não inicia nem valida o papel personalizado. Inicie uma sessão e chame o
comando com uma entrada pequena para conferir a execução:

```text
/run analysis Summarize the assumptions in the previous answer
```

**Por que o replace removeu minha conversa?** `output_mode = "replace"` mantém a primeira mensagem de sistema, reconstrói
boas-vindas/instruções e substitui a conversa antiga pelas saídas do comando. Use `append` quando precisar manter a
conversa.

## Referência do código

- [Definições distribuídas](../../config-templates/default.toml)
- [Campos de comando e preparo da entrada](../../src/session/layers/layer_trait.rs)
- [Modos de saída de comando](../../src/session/chat/command_executor.rs)
- [Execução de agentes](../../src/acp/driver.rs)
- [Enfileiramento de prompts](../../src/session/chat/session/commands/prompt.rs)

## Veja também

- [Ferramentas MCP](07-mcp-tools.pt-br.md)
- [Compressão de contexto](08-compression.pt-br.md)
- [Workflows](09-workflows.pt-br.md)
- [Papéis](06-roles.pt-br.md)
- [Integração com editores](12-editor-integration.pt-br.md)
