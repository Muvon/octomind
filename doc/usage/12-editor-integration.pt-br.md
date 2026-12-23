# Integração com editores: Neovim, Zed e JetBrains via ACP

Use este guia para conectar um editor ou cliente compatível com ACP, como Neovim, Zed ou JetBrains, ao Octomind como agente de
código. Ele cobre o comando de inicialização, a configuração de sessão, a injeção de MCP, o conteúdo de prompt suportado e a solução de problemas.

## Primeiros passos

| Editor | Como inicia agentes ACP | Seção |
|--------|----------------------------|---------|
| Neovim | Subprocesso configurado por plugin | [Neovim](#neovim) |
| Zed | Agente ACP externo nativo | [Zed](#zed) |
| IDEs JetBrains | Agente ACP externo do AI Assistant | [IDEs JetBrains](#ides-jetbrains) |

O Octomind roda como agente ACP sobre stdio usando JSON-RPC:

```bash
octomind acp assistant
```

Configure seu cliente com o executável `octomind` e os argumentos `acp`, `assistant`. O editor o inicia como
subprocesso e conversa por JSON-RPC no stdio. O tracing normal do ACP vai para arquivos no subdiretório `logs/`
do diretório de dados. Mantenha o stdout reservado para o JSON-RPC; confira o status de saída do processo e o stderr em falhas antes de o log do ACP
inicializar.

O papel/tag posicional é opcional. Quando omitido, o agente usa o papel padrão da configuração (o padrão distribuído
é `assistant`). `TAG` pode ser:

- um **nome de papel local** da configuração, ou
- um **agente de tap** endereçado pela tag: `<namespace>` para o agente base de um namespace (por exemplo, `developer`), ou `<namespace>:<variant>` para uma variante de um tap privado (por exemplo, `acme:reviewer`).

Um papel local com o mesmo nome de um agente de tap tem prioridade. `<namespace>:default` é o agente base `<namespace>`.

Para um papel de tap, inicie:

```bash
octomind acp developer
```

Omitir a tag usa o `default` da configuração, que é `assistant`. Nomes de agentes
de tap precisam resolver em manifestos instalados/buscados. O tap padrão embutido é `muvon/tap`.

Cada sessão ACP também inicia um monitor de inbox em segundo plano. Ele processa agendamentos, monitores, execuções de tap,
jobs destacados, skills, feedback de guardrail e resultados de agentes em segundo plano enfileirados internamente, sem esperar um prompt do usuário; eles chegam
ao editor como trechos de mensagem do lado do usuário. O ACP não inicia os ouvintes de `octomind send` nem de webhook, que são de
`octomind run`.

## Configurar o comando de inicialização

| Flag | Descrição |
|------|-------------|
| `TAG` | Nome de agente (por exemplo, `developer`) ou de papel local. Omita para o padrão da configuração. |
| `--readonly` | Oferece e roda só ferramentas cuja anotação MCP `readOnlyHint` é true. Uma ferramenta sem dica conta como mutável, então a sessão não tem shell e não pode delegar. O modo é fixo na sessão e restaurado na retomada. Isso restringe as ferramentas que o modelo pode chamar; scripts que você mesmo configurou (scripts `validate` de skills, scripts de guardrail, hooks) ainda rodam. |
| `--name`, `-n` | Nome de sessão preferido para a próxima requisição `new_session` |
| `--resume`, `-r` | Retoma uma sessão específica pelo nome no próximo `new_session` |
| `--resume-recent` | Retoma a sessão mais recente do diretório de trabalho atual |
| `--model`, `-m` | Sobrescreve o nome do modelo nas sessões iniciadas por este agente (execução > papel > tap > `[model]` principal) |
| `--sandbox` | Aplica o sandbox da plataforma usando o diretório de trabalho de inicialização; veja a referência de configuração |

Para uma sessão nomeada ou um alvo de retomada, passe as flags correspondentes na lista de argumentos do editor:

```bash
octomind acp assistant --name editor-review
octomind acp --resume editor-review
octomind acp --resume-recent
```

Para sobrescrever o modelo ou pedir sandbox:

```bash
octomind acp assistant --model octohub:auto --sandbox
```

`--name`, `--resume` e `--resume-recent` são consumidas pela primeira requisição `session/new`. As opções de modelo valem para
sessões criadas ou carregadas durante a vida do processo ACP. Inicie o processo no diretório do projeto;
`session/new` também fornece um diretório de trabalho da sessão.

Os formatos de configuração de plugins de editor não são implementados neste repositório. Na configuração de agente externo do cliente, use
o executável e a lista de argumentos acima; os exemplos de protocolo abaixo definem o lado do Octomind da conexão.

## Neovim

> Os trechos do lado do editor abaixo são ilustrativos. O formato de configuração de plugins muda com o tempo; confirme na documentação atual de cada plugin.

### CodeCompanion.nvim

O CodeCompanion não traz um adaptador `octomind` embutido, então você configura o Octomind como adaptador ACP personalizado. Ajuste conforme a versão do CodeCompanion instalada.

```lua
require("codecompanion").setup({
  adapters = {
    octomind = function()
      return require("codecompanion.adapters").extend("octomind", {
        command = "octomind",
        args = { "acp", "assistant" },
      })
    end,
  },
  strategies = {
    chat = { adapter = "octomind" },
    inline = { adapter = "octomind" },
  },
})
```

Para escolher outro agente de tap, troque `assistant` pelo nome, como
`developer`; `{ "acp" }` usa o padrão da configuração, `assistant`.

### avante.nvim

```lua
require("avante").setup({
  provider = "octomind",
  vendors = {
    octomind = {
      command = "octomind",
      args = { "acp", "assistant" },
    },
  },
})
```

## Zed

O Zed tem suporte nativo a ACP e configura agentes ACP externos em `agent_servers`; uma entrada de agente personalizado leva
`"type": "custom"` mais `command`, `args` e `env`. Adicione ao seu `settings.json` do Zed:

```json
{
  "agent_servers": {
    "Octomind": {
      "type": "custom",
      "command": "octomind",
      "args": ["acp", "assistant"],
      "env": {}
    }
  }
}
```

Troque `assistant` por outro nome de agente, como `developer`, ou tire o segundo argumento para usar o padrão configurado.
Veja a documentação de agentes externos do Zed para o schema oficial.

## IDEs JetBrains

Suportado pelo plugin AI Assistant. Configure um agente ACP externo:

1. Abra **Settings > Tools > AI Assistant**
2. Adicione um agente externo
3. Defina o comando: `octomind acp assistant` (troque `assistant` por outro agente, como `developer`, ou omita para
   o padrão configurado)

Veja a documentação de agentes externos do JetBrains AI Assistant para o schema oficial.

## Criar e retomar sessões

Um cliente ACP inicializa a conexão e depois cria uma sessão. Estas requisições JSON-RPC são enviadas em linhas separadas;
espere cada resposta antes de enviar a próxima. Troque `/absolute/project` pelo caminho real do projeto:

```jsonl
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{}}}
{"jsonrpc":"2.0","id":2,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[]}}
```

Use o `sessionId` retornado nas requisições seguintes; `session-id-from-new` abaixo significa esse valor:

```json
{"jsonrpc":"2.0","id":3,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Explain the project structure."}]}}
```

O agente anuncia suporte a `loadSession`. Um cliente pode restaurar direto um ID salvo:

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"session-id-from-new","cwd":"/absolute/project","mcpServers":[]}}
```

## Injeção de servidores MCP

Editores podem injetar servidores MCP adicionais na sessão do Octomind pelas requisições ACP `session/new` e `session/load`.
Comportamento:

- **Escopo por sessão**: servidores injetados são mesclados num snapshot de configuração por sessão e adicionados ao
  `server_refs` do papel só nessa sessão. Sua configuração base nunca é alterada.
- **Transportes suportados**: só `stdio` e `HTTP`. O agente anuncia suporte a MCP via HTTP (`mcp_capabilities.http =
  true`) na inicialização, então os clientes oferecem servidores HTTP.
- **Transportes não suportados**: `SSE` e qualquer transporte desconhecido são pulados (registrados em log, não conectados).
- **Timeout**: servidores injetados usam 30 segundos por operação; o progresso de ferramenta renova o prazo de ociosidade, com um teto
  absoluto de 20 vezes esse valor.
- **Credenciais**: o conversor atual copia comando/args do stdio e nome/URL do HTTP, mas ignora as entradas `env` do stdio
  e os `headers` do HTTP do ACP. Configure credenciais na configuração do Octomind ou no ambiente do processo pai.
- **Colisões de nome**: um servidor de configuração existente tem precedência; a injeção não substitui um servidor de mesmo nome. Os filtros de ferramentas do papel
  continuam valendo, então só adicionar uma referência a servidor não garante que as ferramentas dele fiquem visíveis.

Num servidor HTTP local que já escuta na porta 3000:

```json
{"jsonrpc":"2.0","id":5,"method":"session/new","params":{"cwd":"/absolute/project","mcpServers":[{"type":"http","name":"local_api","url":"http://localhost:3000/mcp","headers":[]}]}}
```

Inspecione as ferramentas resultantes com `/mcp full`. Veja [Ferramentas MCP](07-mcp-tools.pt-br.md) para exemplos de servidor TOML autenticado.

## Anexar arquivos, imagens e vídeo

O ACP aceita blocos de texto, recursos de texto embutidos (arquivos citados com @), links de arquivos locais, imagens em base64 inline e
recursos blob embutidos cujo tipo MIME começa com `video/`. Todas as imagens e vídeos de um prompt são anexados.
Áudio e outros recursos blob continuam sem suporte.

O texto embutido entra como um bloco cercado rotulado com a URI, na ordem do texto ao redor no prompt:

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/src/main.rs","text":"fn main() {}"}}
```

Um link de recurso só é lido como texto UTF-8 se o caminho resolvido estiver dentro do diretório de trabalho da sessão:

```json
{"type":"resource_link","name":"main.rs","uri":"file:///absolute/project/src/main.rs"}
```

Links fora desse diretório (inclusive escapes por symlink), links remotos, arquivos ausentes, diretórios e UTF-8 inválido
geram uma nota curta no prompt. O Octomind não busca links de recursos remotos. Textos embutidos e os lidos por link dividem o limite de tokens
por prompt que os resultados de ferramenta têm, `mcp_response_tokens_threshold` (padrão `20000`). O que passar é cortado com
um aviso.

Como exemplo concreto de imagem, este prompt JSON-RPC anexa um PNG de um pixel:

```json
{"jsonrpc":"2.0","id":6,"method":"session/prompt","params":{"sessionId":"session-id-from-new","prompt":[{"type":"text","text":"Describe this image."},{"type":"image","mimeType":"image/png","data":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4//8/AAX+Av4N70a4AAAAAElFTkSuQmCC"}]}}
```

Para vídeo, monte um bloco de recurso com os bytes em base64 do seu arquivo:

```json
{"type":"resource","resource":{"uri":"file:///absolute/project/clip.mp4","mimeType":"video/mp4","blob":"BASE64_VIDEO_BYTES"}}
```

Troque `BASE64_VIDEO_BYTES` pelos dados de vídeo codificados e coloque o bloco em `session/prompt.params.prompt` junto do
texto. A URI rotula o recurso; o handler consome `blob`. O modelo escolhido precisa suportar a mídia que você envia.

## Comandos com barra disponíveis

O agente ACP hoje anuncia **26 nomes de comandos** durante a sessão. Os nomes são enviados **sem a `/` inicial** —
o cliente a acrescenta ao exibir:

`help`, `role`, `model`, `done`, `info`, `clear`, `copy`, `context`, `list`, `session`, `run`, `workflow`, `mcp`,
`plan`, `prompt`, `image`, `video`, `loglevel`, `report`, `skill`, `effort`, `schedule`, `agents`, `usage`, `login`,
`exit`

Notas:

- O menu omite alguns comandos registrados e também inclui dois nomes sem suporte. Comandos como
  `/share`, `/analyze`, `/rename`, `/reply` e `/status` não são anunciados pelo ACP. `/reply` ainda roda quando digitado,
  mas retorna a citação como texto JSON em vez de preencher a entrada do editor.
- `/done` tem tratamento especial no ACP: comprime a conversa e informa o resultado. Se você passar instruções
  no fim (`/done <instructions>`), o agente comprime primeiro, envia o status da compressão e depois processa as
  instruções como um prompt normal.
- Dois nomes anunciados não estão ligados ao despachante compartilhado de comandos: `session` e `agents`. O ACP os informa
  como sem suporte se chamados. Use `session/new`/`session/load` do ACP para gerenciar sessões no cliente e `/status agents`
  para atividade.
- `/workflow` roda workflows de tap pelo nome: `/workflow` sozinho os lista, `/workflow <name>` mostra a definição sem
  rodá-lo, e `/workflow <name> <input>` o roda e retorna a saída e o custo ao terminar. Arquivos de workflow
  em disco ainda rodam pela CLI `octomind workflow`.
- `/effort` aceita `low`, `medium`, `high`, `xhigh` ou `max` (a dica de entrada anunciada só mostra os três primeiros).
- Editores que aceitam entrada arbitrária com barra podem enviar outros comandos registrados mesmo ausentes do menu;
  comandos desconhecidos recebem uma resposta de sem suporte em vez de chegar ao modelo.

Para clientes que aceitam entrada arbitrária com barra:

```text
/info
/mcp full
/status agents
/effort high
/done Review the next requirement.
```

A descrição anunciada de `/done` menciona auto-commit, mas o handler comprime a conversa (e, com um plugin que aprende com as sessões, inicia a extração de lições); ele não
faz commit de mudanças. `/done` com instruções no fim é exclusivo do caminho de prompt.

### Execução programática de comandos

Além do menu de comandos com barra, clientes podem chamar comandos por programa pelo método de extensão ACP
`_octomind/command`. A requisição leva `{ session_id, command, args }`
e a resposta retorna `{ success, output, error }` com saída JSON estruturada. O valor de `command` precisa incluir a
barra inicial:

```json
{"jsonrpc":"2.0","id":7,"method":"_octomind/command","params":{"session_id":"session-id-from-new","command":"/mcp","args":["list"]}}
```

Inspecione `output.command_type` e os dados específicos do comando, além do `success` externo: um comando tratado pode retornar
um erro na saída estruturada. O método de extensão não aplica o comportamento de acompanhamento de `/done <instructions>`
do caminho de prompt.

## Relatório de custo e uso

Enquanto a sessão roda, o agente emite uma notificação `SessionInfoUpdate` com um payload `_meta["octomind.usage"]` na
notificação de sessão, com `session_tokens`, `session_cost`, `input_tokens`, `output_tokens`, `cache_read_tokens`,
`cache_write_tokens` e `reasoning_tokens`. Clientes que repassam `_meta` podem mostrar custo e uso de tokens ao vivo.
O bloco de uso tem este formato (valores ilustrativos):

```json
{"octomind.usage":{"session_tokens":1200,"session_cost":0.01,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":0,"cache_write_tokens":0,"reasoning_tokens":0}}
```

## Seleção de ferramentas por papel

O papel escolhido controla os servidores MCP pedidos e os filtros de ferramentas; isso é configuração, não uma fronteira de segurança
isolada. Defina papéis locais com `[[roles]]` e valores exatos de `name`. Veja [Papéis](06-roles.pt-br.md) para a configuração e a
[Referência de configuração](../reference/03-config-reference.pt-br.md#configurações-de-nível-raiz) para restrições de processo.

## Solução de problemas

**Agente não encontrado:** garanta que o editor encontre o executável e que o papel pedido resolva. Confira a disponibilidade da
CLI:

```bash
command -v octomind
octomind acp --help
```

**Sem resposta / travado:**

- No perfil `octohub:auto` distribuído, rode `octomind login`; num modelo de provedor direto, garanta que a variável de
  credencial chegue ao processo do editor
- O editor pode precisar herdar variáveis de ambiente do shell
- Confira `~/.local/share/octomind/logs/acp-debug.log` em busca de erros de execução

**Ferramentas indisponíveis:**

- Verifique se o papel tem `server_refs` e `allowed_tools` corretos
- Confira `~/.local/share/octomind/logs/acp-errors.jsonl` para detalhes estruturados de erro

**O agente nem inicia:**

- Falhas na inicialização do tracing/coletor de erros do ACP usam `acp-init-errors.log`. Falhas anteriores de configuração/papel ainda podem chegar ao
  stderr; capture o status de saída do filho e o stderr no cliente.

Os caminhos acima são os padrões do macOS/Linux. O Windows usa `%LOCALAPPDATA%/octomind/logs/`; `OCTOMIND_DATA_DIR` move
toda a árvore de dados. Num shell usando o local padrão:

```bash
octomind login
tail -n 50 "$HOME/.local/share/octomind/logs/acp-debug.log"
tail -n 20 "$HOME/.local/share/octomind/logs/acp-errors.jsonl"
```

**Por que uma requisição espera enquanto um resultado em segundo plano é processado?** Prompts, comandos de extensão e trabalho de inbox compartilham
locks de exclusão por sessão. Rodam em série numa sessão.

## Referência do código

- [Flags de inicialização](../../src/commands/acp.rs)
- [Sessões, conteúdo de prompt, menu e injeção de MCP](../../src/acp/agent.rs)
- [Extensão de comandos](../../src/acp/commands.rs)
- [Inicialização de logs](../../src/acp/mod.rs)
- [Caminhos de dados](../../src/directories.rs)

## Veja também

- [Protocolo ACP](../integration/02-acp-protocol.pt-br.md) — handshake completo, capacidades e ciclo de vida da sessão
- [Servidor WebSocket](../integration/01-websocket-server.pt-br.md) — transporte de integração alternativo
- [Referência da CLI](../reference/01-cli-reference.pt-br.md) — referência completa de comandos e flags do `octomind`
- [Comandos de sessão](../reference/02-session-commands.pt-br.md) — todos os comandos interativos de sessão
