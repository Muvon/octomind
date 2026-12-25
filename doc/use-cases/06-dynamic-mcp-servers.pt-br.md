# Servidores MCP dinâmicos: adicione servidores MCP em tempo de execução

Use a ferramenta embutida `mcp` para conectar e gerenciar servidores de ferramentas MCP numa sessão ativa quando
faltarem ferramentas no meio da tarefa. Este guia é para quem quer decidir quais conexões manter em sessões futuras.

## Primeiros passos

A ferramenta `mcp` fica no servidor MCP embutido `runtime`. Seu papel precisa incluir esse servidor e permitir `runtime:mcp` ou
`runtime:*`. No tap embutido, o agente `octomind` tem isso; o agente padrão `assistant` não tem.

```bash
octomind run octomind
```

Peça à IA que inspecione os servidores antes de adicionar um:

```text
List your MCP servers and tell me which are enabled.
```

A IA chama `mcp` com este objeto de argumentos JSON. Os exemplos JSON abaixo são argumentos de ferramenta, não comandos de shell nem
com barra.

```json
{
  "action": "list"
}
```

O resultado separa `Configured servers:` de `Dynamic servers:`. As linhas configuradas incluem o tipo do servidor e um
rótulo `active`; as dinâmicas mostram o estado ativado/desativado. Ambas incluem o filtro de ferramentas armazenado e o marcador de persistência.
O rótulo configurado `active` não é uma sondagem de saúde ao vivo; use `/mcp health` para diagnosticar conexões. Os inventários reais
dependem do seu papel, dos taps e da configuração.

## Conectar um servidor

`add` registra um servidor sem conectar; `enable` conecta, descobre as ferramentas e as expõe à IA. Registros
dinâmicos pertencem à sessão atual.

### Servidores stdio (ferramentas locais)

Com o `octocode` instalado e disponível no PATH do processo do Octomind, peça:

```text
Add a stdio MCP server named octocode using command octocode, args ["mcp", "--path=."],
and timeout_seconds 240. Then enable it and report the tool names returned by the server.
```

As chamadas `mcp` correspondentes são:

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240
}
```

```json
{
  "action": "enable",
  "name": "octocode"
}
```

Isto usa os argumentos de inicialização do Octocode mostrados no template de configuração padrão. Não presuma um número ou conjunto fixo de
ferramentas: use os nomes retornados por `enable` ou inspecione `/mcp list`.

`timeout_seconds` é opcional e vale **30** por padrão. Em chamadas de ferramenta, é um prazo de inatividade que zera a cada progresso MCP.
Aumente só quando um servidor não puder informar progresso nem retornar uma tarefa para trabalhos longos limitados.

### Servidores HTTP

Para um servidor MCP que você já roda em `http://localhost:3000/mcp`, use estes argumentos. Troque a URL pelo endpoint MCP
real do seu servidor; uma URL comum de API REST não basta.

```json
{
  "action": "add",
  "name": "my_http_server",
  "server_type": "http",
  "url": "http://localhost:3000/mcp"
}
```

```json
{
  "action": "enable",
  "name": "my_http_server"
}
```

A ferramenta dinâmica não aceita `headers`, `env` nem `cwd`. Se o servidor precisar de valores personalizados nesses campos, defina-o
em TOML. Por exemplo, coloque isto num arquivo `.toml` do diretório de configuração e reinicie com o papel correspondente.
Forneça `MY_MCP_TOKEN` no ambiente antes de iniciar o Octomind.

```toml
[[mcp.servers]]
name = "my_http_server"
type = "http"
url = "http://localhost:3000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["assistant"]
```

`auto_bind` corresponde exatamente ao nome completo do papel. Veja a [Referência de
configuração](../reference/03-config-reference.pt-br.md) para a configuração estática de servidores.

### Filtragem de ferramentas

Passe o filtro desejado ao `enable`, usando nomes reais do inventário do servidor. Por exemplo, se o servidor informar
`semantic_search`, isto expõe só essa ferramenta:

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_search"
  ]
}
```

Um `*` no fim corresponde a um prefixo de nome; `tools: []` expõe o inventário completo. Cada `enable` soma às ferramentas já
expostas, então, para estreitar o conjunto, desative o servidor com `disable` primeiro:

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": [
    "semantic_*"
  ]
}
```

```json
{
  "action": "enable",
  "name": "octocode",
  "tools": []
}
```

O caminho atual de conexão dinâmica aplica o filtro passado ao `enable`. Um valor de `tools` passado ao `add` é armazenado
na configuração do servidor, mas não é aplicado sozinho pelo `enable` dinâmico. Além disso, um filtro do `enable` não é gravado
de volta nessa configuração: `persist` salva a configuração registrada, não o filtro temporário. Para uma
restrição persistente, inclua `tools` quando registrar o servidor pela primeira vez e passe o mesmo filtro ao `enable`. Por
exemplo, use este `add` no lugar do irrestrito acima:

```json
{
  "action": "add",
  "name": "octocode",
  "server_type": "stdio",
  "command": "octocode",
  "args": [
    "mcp",
    "--path=."
  ],
  "timeout_seconds": 240,
  "tools": [
    "semantic_search"
  ]
}
```

Verifique o inventário da sessão seguinte depois de persistir.

## Persistir ou desconectar um servidor

Se um servidor se mostrar útil, persista-o:

```json
{
  "action": "persist",
  "name": "octocode"
}
```

Isto grava `mcp-octocode.toml` no diretório de configuração do Octomind. Também funciona em servidores carregados da configuração.

| Estado no momento do persist | `auto_bind` salvo |
|---|---|
| Ativado, com um papel atual | O nome exato do papel atual |
| Desativado | Limpo; `server_refs` explícitos no papel ainda podem selecionar o servidor |

O diretório de configuração é `~/.local/share/octomind/config` no macOS/Linux e `%LOCALAPPDATA%/octomind/config` no Windows.
Se `OCTOMIND_DATA_DIR` estiver definida, é `$OCTOMIND_DATA_DIR/config`. `persist` sempre grava ali, mesmo quando
`OCTOMIND_CONFIG_PATH` faz a inicialização carregar outro diretório. Use o diretório de dados normal ao testar a persistência:

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run octomind
```

Arquivos `mcp-*.toml` persistidos carregam depois dos arquivos de configuração comuns e sobrescrevem servidores de mesmo nome. Desativar um servidor só
afeta o conjunto de ferramentas ao vivo; não reescreve a configuração salva:

```json
{
  "action": "disable",
  "name": "octocode"
}
```

Para parar de usar o servidor e remover a sobrescrita salva, chame estes separadamente:

```json
{
  "action": "unpersist",
  "name": "octocode"
}
```

```json
{
  "action": "remove",
  "name": "octocode"
}
```

`unpersist` apaga só `mcp-octocode.toml`; não desconecta o servidor ativo nem remove declarações de outros
arquivos de configuração. `remove` cancela o registro de uma entrada dinâmica e limpa o processo, mas não apaga TOML salvo.

## Perguntas comuns

**Por que não posso digitar `/mcp add`?** A ferramenta `mcp` gerencia servidores. O comando `/mcp` para pessoas os inspeciona e suporta
só `info` (o padrão), `list`, `full`, `health`, `dump` e `validate`:

```text
/mcp
/mcp list
/mcp full
/mcp health
/mcp dump
/mcp validate
```

**Por que a ativação falhou ou não expôs ferramentas?** Confira o executável e os argumentos no stdio, ou o endpoint MCP real e
a autenticação no HTTP. Use `/mcp health` e `/mcp full`, e compare as strings do filtro com os nomes de ferramenta retornados. Se
o próprio `mcp` estiver faltando, confira o `server_refs` e o `allowed_tools` do papel quanto ao acesso a `runtime`. Um agente
de tap precisa da capacidade `runtime`.

**Por que o servidor voltou na sessão seguinte?** `disable` e `remove` não mudam a configuração salva. Remova a sobrescrita persistida
com `unpersist` e procure outras declarações ou referências explícitas de papel.

## Referência de gerenciamento MCP

| Ação | Argumentos além de `action` | Efeito |
|---|---|---|
| `list` | Nenhum | Mostra servidores configurados e dinâmicos com status |
| `add` | `name`, `server_type`; `command` no stdio, `url` no HTTP | Registra sem conectar; `args`, `tools`, `timeout_seconds` opcionais |
| `enable` | `name`, `tools` opcional | Conecta e ativa as ferramentas descobertas com o filtro informado |
| `disable` | `name` | Desativa as ferramentas mantendo o registro |
| `remove` | `name` | Remove um registro dinâmico; não edita arquivos de configuração |
| `persist` | `name` | Salva a configuração registrada, definindo ou limpando `auto_bind` |
| `unpersist` | `name` | Apaga a sobrescrita `mcp-<name>.toml` correspondente |

Para criar agentes durante uma sessão, use `tap` com `action="create"`; veja
[Delegação entre vários agentes](05-multi-agent-delegation.pt-br.md) para a configuração e a execução de agentes.

Implementação: [gerenciamento de servidores em execução](../../src/mcp/runtime/dynamic.rs), [inventário e
filtragem de ferramentas](../../src/mcp/server.rs) e [seleção de papel/servidor](../../src/config/mcp.rs).

## Veja também

- [Referência de configuração](../reference/03-config-reference.pt-br.md)
- [Comandos de sessão](../reference/02-session-commands.pt-br.md)
- [Delegação entre vários agentes](05-multi-agent-delegation.pt-br.md)
