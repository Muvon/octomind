# Ferramentas locais: transforme scripts do projeto em ferramentas MCP

Use ferramentas locais para expor scripts do projeto como ações MCP sem adicionar configuração de servidor MCP, cobrindo cabeçalhos
de script, entradas e saídas. Este guia também cobre a descoberta e o tratamento de falhas.

## Início rápido

```bash
mkdir -p .agents/tools
cat > .agents/tools/echo <<'EOF'
#!/usr/bin/env bash
# @description Echo a message back, optionally uppercased.
# @param *message string The text to echo
# @param uppercase boolean Uppercase the output

set -euo pipefail
: "${OCTOMIND_PARAM_MESSAGE:?message is required}"

if [[ "${OCTOMIND_PARAM_UPPERCASE:-false}" == "true" ]]; then
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE" | tr '[:lower:]' '[:upper:]'
else
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE"
fi
EOF
chmod +x .agents/tools/echo

octomind run developer
```

Na sessão, o modelo agora vê `echo` sob o servidor `local`. Rode `/mcp list` (ou `/mcp full` para os schemas de
parâmetros) para confirmar que foi descoberta:

```text
/mcp full
Call the echo tool with message "hello" and uppercase true.
```

Os argumentos da ferramenta `echo` são:

```json
{"message":"hello","uppercase":true}
```

O resultado bem-sucedido é `HELLO`. Para testar o script direto, sem modelo:

```bash
printf '%s' '{"message":"hello","uppercase":true}' | \
  OCTOMIND_PARAM_MESSAGE=hello OCTOMIND_PARAM_UPPERCASE=true .agents/tools/echo
```

## Contrato do arquivo

| Aspecto | Regra |
|---|---|
| **Caminho** | `<workdir>/.agents/tools/<tool-name>` (sem extensão) |
| **Nome da ferramenta** | O nome do arquivo. Precisa corresponder a `[A-Za-z0-9_-]+`. Nomes começando com `-` ou `.` também são pulados, assim como quaisquer outros caracteres inválidos (por exemplo, uma extensão com `.`). |
| **Executável** | No Unix, precisa de `chmod +x`; arquivos não executáveis são pulados (registrado em debug). Em plataformas não Unix (por exemplo, Windows), a verificação do bit de execução é ignorada — todo arquivo existente é tratado como executável e o SO decide se pode rodar. |
| **Shebang** | A linha 1 pode ser um shebang `#!...`. É pulada na leitura do cabeçalho. Use um shebang de interpretador em scripts de texto no Unix; o spawn direto no Windows não fornece um adaptador Bash/shebang. |
| **Cabeçalho** | Bloco de comentários no início. Os prefixos `#`, `//`, `--` são reconhecidos. A leitura para no código, na primeira linha em branco depois de começarem os comentários, ou após 80 linhas. |

Use uma linguagem com prefixo de comentário suportado e interpretador instalado. Os exemplos abaixo usam Bash, Python e
Node; a execução direta do script depende da sua plataforma.

## Schema do cabeçalho

```bash
#!/usr/bin/env bash
# @description Short summary the model sees in the tool list. Continuation
# lines without an @ tag continue the tag above them, @description or
# @param — keep multi-line descriptions readable.
# @param *target string Path to operate on
# @param force boolean Overwrite if the destination exists
# @param count integer Number of iterations
```

### Tags

| Tag | Obrigatória | Notas |
|---|---|---|
| `@description` (ou `@desc`) | sim | Texto livre. Linhas de continuação (sem `@` no início) são acrescentadas. |
| `@param NAME TYPE DESC` (ou `@arg`) | repetível | Declara um parâmetro. Veja abaixo. Linhas de continuação (sem `@` no início) são acrescentadas à descrição. |

Tags desconhecidas são ignoradas com um log de debug, para o formato poder crescer sem quebrar ferramentas existentes.

### Sintaxe de parâmetros

```text
@param [*]NAME TYPE DESCRIPTION...
```

- **Obrigatório** — prefixe o nome com `*` (por exemplo, `*target`). Espelha como o octomind renderiza parâmetros obrigatórios na saída de `/mcp full`.
  O `*` precisa estar colado ao nome: `*target`, não `* target`.
- **Opcional** — sem prefixo. É o padrão.
- **TYPE** — um de `string`, `number`, `integer`, `boolean`, `array`, `object`. Aliases comuns (`str`→string,
  `int`→integer, `num`/`float`→number, `bool`→boolean, `list`→array, `obj`/`map`→object) são normalizados. Um tipo omitido ou
  desconhecido vira `string`.
- **DESCRIPTION** — tudo depois do tipo, unido com espaços simples. Aparece na documentação de parâmetros da ferramenta.

Um `*` sozinho sem nome (por exemplo, `@param * string ...`) ou uma linha `@param` vazia é pulado em silêncio (registrado em debug).
Se um parâmetro parecer sumir, confira se o nome está bem formado.

Exemplo com todas as variações:

```bash
# @param *target string  Required path argument
# @param force boolean   Optional flag (no * prefix)
# @param count integer   Optional, default behavior left to the script
# @param tags array      Optional list, JSON-encoded on stdin
```

### Geração do schema

O cabeçalho é convertido numa definição de ferramenta JSON-Schema padrão:

```json
{
  "name": "echo",
  "description": "Echo a message back, optionally uppercased.",
  "parameters": {
    "type": "object",
    "properties": {
      "message":   {"type": "string",  "description": "The text to echo"},
      "uppercase": {"type": "boolean", "description": "Uppercase the output"}
    },
    "required": ["message"]
  }
}
```

O schema diz ao modelo quais valores enviar. O executor local não valida campos obrigatórios nem tipos antes de
iniciar o script: valide as entradas no próprio script. Parâmetros opcionais não têm padrões gerados; arrays não têm
schema de itens, e objetos não têm schema aninhado neste formato de cabeçalho.

## Convenção de chamada

Quando o modelo chama a ferramenta, o octomind inicia o script com:

| Canal | Contém |
|---|---|
| **stdin** | Objeto JSON de todos os parâmetros (`{"message":"hi","uppercase":true}`). Uma escrita, depois EOF. |
| **env `OCTOMIND_PARAM_<UPPER>`** | Cada parâmetro como variável de ambiente separada. Strings/números/booleanos viram a forma natural em texto; arrays/objetos são convertidos em JSON; `null` vira string vazia. Só as chaves informadas são atribuídas. |
| **env `OCTOMIND_TOOL_NAME`** | O nome da ferramenta, caso um binário trate várias. |
| **env `OCTOMIND_WORKDIR`** | O diretório de trabalho da sessão (também o `cwd`). |
| **stdout** | Conteúdo do resultado mostrado ao modelo. |
| **stderr** | Stderr que não seja só espaços é anexado ao resultado sob um marcador `[stderr]` — mesmo numa execução bem-sucedida (exit 0). Use o stderr só para conteúdo que você quer que o modelo veja; não vaze ali conversa de progresso. |
| **código de saída** | Diferente de zero → erro de ferramenta. A mensagem é `local tool '<name>' exited with status <code>`, seguida (quando não vazios) de um bloco `[stderr]` e depois de um bloco `[stdout]` separado. |

Escolha o estilo de entrada que combina com a linguagem. Scripts Bash costumam ler variáveis de ambiente; scripts Python costumam ler o JSON do stdin.
O payload JSON e as variáveis dos parâmetros informados chegam a cada chamada. O filho também herda o ambiente do pai,
então evite exportar `OCTOMIND_PARAM_*` globalmente. Nenhum argumento posicional é fornecido.

### Exemplo em Bash (por env)

Salve isto como `.agents/tools/greet` e torne executável, como no início rápido.

```bash
#!/usr/bin/env bash
# @description Greet someone politely.
# @param *who string Person to greet
# @param shout boolean Yell the greeting
set -euo pipefail
greeting="Hello, ${OCTOMIND_PARAM_WHO}"
if [[ "${OCTOMIND_PARAM_SHOUT:-false}" == "true" ]]; then
  greeting="$(printf '%s' "$greeting" | tr '[:lower:]' '[:upper:]')!"
fi
printf '%s\n' "$greeting"
```

### Exemplo em Python (JSON no stdin)

Salve isto como `.agents/tools/sum-values`:

```python
#!/usr/bin/env python3
# @description Sum a list of integers.
# @param *values array JSON list of integers, e.g. [1,2,3]
import json
import sys
params = json.load(sys.stdin)
values = params.get("values")
if not isinstance(values, list) or any(type(value) is not int for value in values):
    print("values must be a list of integers", file=sys.stderr)
    sys.exit(1)
print(sum(values))
```

Por exemplo, depois de salvar:

```bash
chmod +x .agents/tools/sum-values
printf '%s' '{"values":[1,2,3]}' | .agents/tools/sum-values
```

O resultado é `6`.

### Exemplo em Node

Salve isto como `.agents/tools/capitalize` e torne executável:

```javascript
#!/usr/bin/env node
// @description Capitalize a string.
// @param *text string Input text
let buf = '';
process.stdin.on('data', d => buf += d);
process.stdin.on('end', () => {
  const { text } = JSON.parse(buf || '{}');
  if (typeof text !== 'string') {
    console.error('text must be a string');
    process.exitCode = 1;
    return;
  }
  console.log(text.toUpperCase());
});
```

```bash
chmod +x .agents/tools/greet .agents/tools/capitalize
printf '%s' '{"text":"hello"}' | .agents/tools/capitalize
```

## Descoberta e ciclo de vida

- **Quando**: sempre que o Octomind reconstrói a lista de funções disponíveis, e de novo ao rotear/executar uma ferramenta local.
  A descoberta é um `read_dir` mais a leitura de cabeçalhos; não há cache.
- **Onde**: o **diretório de trabalho atual da sessão**. Se a ferramenta workdir mudar o diretório no meio da sessão, a
  lista de ferramentas do turno seguinte reflete o novo local.
- **Sempre ativas**: anexadas automaticamente à lista de ferramentas de todo papel. Não há entrada `[[mcp.servers]]` a adicionar nem
  filtro `allowed_tools` — ferramentas locais são independentes de papel por decisão de design (mesmo formato de `OCTOMIND_SKILLS`, mas comandado pela
  presença de arquivos, não por env).
- **Conflitos de nome**: se uma ferramenta local tem o mesmo nome de uma de um dos servidores do papel, o início da sessão falha
  com `Duplicate tool names` e nomeia as duas fontes; renomeie o script. Se o nome coincide com o de uma ferramenta adicionada durante a
  sessão, a adicionada tem precedência. Você não consegue sequestrar `shell` por acidente ao nomear um script `shell`.
- **Recarga a quente**: edite e salve — a execução relê o script; a próxima reconstrução da lista de funções anuncia o schema
  atualizado. Sem reiniciar a sessão.

## Erros e casos de borda

| Sintoma | Causa | Correção |
|---|---|---|
| A ferramenta não aparece sob o servidor `local` em `/mcp` | Não executável (Unix) | `chmod +x .agents/tools/<name>` |
| A ferramenta não aparece sob o servidor `local` em `/mcp` | Cabeçalho sem `@description` | Adicione a linha; o log de debug mostra `parse … failed: missing @description` |
| A ferramenta não aparece sob o servidor `local` em `/mcp` | Nome de arquivo com `.` (por exemplo, `mytool.sh`) ou começando com `-`/`.` | Tire a extensão e a pontuação inicial — `mytool` |
| A saída tem caracteres de substituição | Stdout binário/não UTF-8 é decodificado com perdas | Retorne texto UTF-8; JSON é opcional |
| A ferramenta estoura o tempo | Timeout de 300 segundos esperando a saída depois da entrega no stdin; não configurável em ferramentas locais | Deixe o script mais rápido ou divida em várias chamadas |
| Valores de parâmetros parecem errados | O script presumiu presença/tipo sem validar | Marque campos obrigatórios no schema e valide as entradas no script |

O timer de 300 segundos envolve a espera pela saída, não as novas tentativas de spawn nem a escrita no stdin. Em timeout/cancelamento, o
filho direto é morto no drop; a limpeza da árvore de processos descendentes não é garantida. Mantenha os scripts limitados e leia o stdin quando
aceitar payloads JSON grandes.

Para ver por que certos arquivos foram pulados na descoberta, aumente o nível de log com `log_level = "debug"` na configuração, o
comando de sessão `/loglevel debug` ou a configuração de tracing. `--log-level` pertence a `octomind config` e persiste
a configuração.

```text
/loglevel debug
/mcp full
/loglevel info
```

Para persistir o log de debug em inícios posteriores:

```bash
octomind config --log-level debug
```

## Notas de segurança

Ferramentas locais são **código arbitrário em disco** — por definição, rodam com os mesmos privilégios do octomind. A intenção é
"quem escreveu o projeto criou esses scripts e os commitou no repositório". Trate `.agents/tools/` como os `scripts:` do
`package.json` ou um `Makefile`: confie na origem.

Se você baixar um projeto de terceiros que traz ferramentas locais, audite-as antes de deixar o modelo chamá-las.
A descoberta só anuncia schemas; um script de ferramenta escolhido então roda com os privilégios do processo do Octomind.

## Comparação

| Necessidade | Use |
|---|---|
| Injetar *instruções* de domínio no contexto | [Skills](15-skills.pt-br.md) |
| *Ação* pontual específica do projeto (publicar, rodar lint, buscar dados internos) | **Ferramentas locais** |
| Ferramenta reutilizável entre projetos, com schema, prompts e lógica de várias etapas | Escreva um tap com um servidor MCP |
| Ferramenta que precisa de um processo duradouro | Servidor MCP externo `stdio`/`http`, configurado em `[[mcp.servers]]` |

## Referência do código

| Área | Código |
|---------|--------|
| Cabeçalho, schema, descoberta, execução | [src/mcp/core/local_tool.rs](../../src/mcp/core/local_tool.rs) |
| Registro e roteamento | [src/mcp/tool_map.rs](../../src/mcp/tool_map.rs), [src/mcp/mod.rs](../../src/mcp/mod.rs) |
| Comandos de inspeção e log | [src/session/chat/session/commands/mcp.rs](../../src/session/chat/session/commands/mcp.rs), [src/commands/config.rs](../../src/commands/config.rs) |

## Veja também

- [Skills](15-skills.pt-br.md)
- [Ferramentas MCP](07-mcp-tools.pt-br.md)
- [Guardrails](18-guardrails.pt-br.md)
- [Sistema de taps](../integration/04-tap-system.pt-br.md)
