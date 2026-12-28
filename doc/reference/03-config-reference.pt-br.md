# Referência de configuração: campos e padrões do TOML do Octomind

Use esta referência ao editar a configuração TOML do Octomind ou diagnosticar um erro de carga, com todo campo e seu
padrão. Ela cobre o template distribuído completo, os campos opcionais interpretados e as configurações de modelo, papel, ferramentas e
plugins.

## Primeiros passos

```bash
octomind config
octomind config --show
octomind config --validate
```

O caminho padrão é `~/.local/share/octomind/config/config.toml` no macOS/Linux e
`%LOCALAPPDATA%\octomind\config\config.toml` no Windows. Veja [Variáveis de ambiente](04-environment-variables.pt-br.md) para
sobrescritas de caminho e credenciais. `--show` exibe configurações selecionadas, não um despejo TOML completo. A inicialização pode criar ou
migrar a configuração mesmo em comandos de inspeção. Use [default.toml](../../config-templates/default.toml) como o
arquivo inicial completo.

As tabelas abaixo seguem a ordem do template. “Padrão” é o valor distribuído nesse modelo, não uma permissão para omitir uma
chave obrigatória. Os exemplos são fragmentos para mesclar nesse arquivo completo; substitua uma tabela existente em vez de declará-la
duas vezes. Arrays de entradas nomeadas exigem substituições completas ao sobrescrever um nome.

## Configuração em vários arquivos

O Octomind suporta configuração dividida em arquivos. Todos os `*.toml` do diretório de configuração são mesclados:

1. `config.toml` é carregado primeiro
2. Os outros `*.toml` são carregados em ordem alfabética
3. Tabelas fazem merge profundo; arrays de tabelas são concatenados; arrays escalares como `allowed_tools` são substituídos
4. Entradas de array com o mesmo `name` são deduplicadas (a última entrada inteira tem precedência; não é um remendo de campos)
5. Valores escalares são sobrescritos pelos arquivos posteriores

Isso permite organizar a configuração por assunto (por exemplo, `mcp-github.toml`, `commands-custom.toml`).

**Caso especial: arquivos de sobrescrita `mcp-*.toml`**

Arquivos que correspondem ao padrão `mcp-*.toml` são carregados **DEPOIS** de todos os outros `*.toml`, seja qual for a posição
alfabética. Assim eles sobrescrevem de forma confiável servidores MCP de mesmo nome definidos em arquivos anteriores como `mcp.toml`.

Sem esse tratamento especial, `mcp.toml` ficaria lexicograficamente depois de `mcp-github.toml` e sobrescreveria em silêncio
quaisquer sobrescritas de servidor.

Esse mecanismo é usado pela ação `persist` da ferramenta `mcp`, chamável pelo modelo, que grava em
`<config_dir>/mcp-<name>.toml` com `auto_bind = ["<role>"]` quando ativado. Persistir um servidor desativado omite `auto_bind`;
ele continua definido, mas não é ativado automaticamente na próxima inicialização.

O `OCTOMIND_CONFIG_PATH` selecionado determina o diretório a mesclar e o caminho principal de migração/gravação; ele não
limita a carga a um arquivo. O arquivo chamado literalmente `config.toml` ainda vem primeiro. Modificações comuns são salvas no
caminho carregado; `config --upgrade` e os rótulos de caminho exibidos usam o padrão `<data>/config/config.toml`. Se não houver
nenhum TOML, a carga cria a configuração padrão embutida. Arquivos existentes precisam fornecer juntos os campos obrigatórios; eles
não são sobrepostos automaticamente ao template.

Para uma configuração dividida, coloque o seguinte em `model-local.toml` ao lado de `config.toml`:

```toml
[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## Configurações de nível raiz

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `version` | u32 | `41` | Versão da configuração. Não modifique. Usada em atualizações automáticas. |
| `log_level` | string | `"info"` | Verbosidade dos logs: `"none"`, `"info"`, `"debug"` |
| `default` | string | `"assistant"` | Agente padrão de `run`, `acp` e `server` sem argumento. Veja a nota abaixo. |
| `sandbox` | bool | `false` | Restringe escritas em `run`, `acp` e `server`; esses comandos também aceitam `--sandbox`. |
| `telemetry` | bool | `true` | Telemetria de uso, anônima a menos que você esteja logado no Octomind hub. Sobrescrita por execução com `OCTOMIND_TELEMETRY`, e por `DO_NOT_TRACK=1` antes dos dois. Veja [Telemetria](04-environment-variables.pt-br.md#telemetria) para a lista exata de campos. |
| `commit_attribution` | string | `"Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"` | Trailer do Git que o agente acrescenta aos commits que escreve, a menos que o usuário diga outra coisa sobre atribuição. `""` = sem trailer e sem instrução no prompt de sistema. |

> **Sobre o valor `default`:** `"assistant"` é um **agente de tap** distribuído pelo tap padrão embutido `muvon/tap` (que resolve para o repositório do GitHub `github.com/muvon/octomind-tap`) — *não* um papel definido neste arquivo. É o assistente global. Um nome resolve primeiro contra seus `[[roles]]` locais, então um papel local com o mesmo nome de um agente de tap tem prioridade; senão, inicia o agente de tap com esse nome. O valor é uma tag: `<namespace>` para o agente base de um namespace, ou `<namespace>:<variant>` para uma variante de um tap privado; `<namespace>:default` é o agente base.

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"
```

## Desempenho e limites

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `mcp_response_tokens_threshold` | usize | `20000` | Limite rígido de tokens de resposta MCP. Respostas que passam são truncadas. Também é o orçamento compartilhado por prompt para recursos de texto embutidos e links de arquivo do ACP. `0` = ilimitado. |
| `max_session_tokens_threshold` | usize | `300000` | Limite de segurança de contexto cheio, ainda limitado pela janela do modelo menos a reserva de saída. `0` remove este limite configurado, não o teto do modelo. Máximo `2,000,000`; um estouro irrecuperável dá erro antes de requisitar o provedor. |
| `cache_keepalive_enabled` | bool | `false` | Mantém o cache de prompt aquecido com pings enquanto a sessão espera uma resposta ou uma execução longa de ferramenta. O intervalo é 0,9 × o TTL do marcador de cache mais novo (270s para o cache de conversa de 5m). Cada ping é um pré-aquecimento de cache (`max_tokens: 0`, só leitura de cache, sem saída). A quantidade de pings por espera é precificada a partir dos preços do modelo e das próprias esperas da sessão (respostas, trabalho em segundo plano e execuções de ferramenta aprendidas separadamente), limitada por `(cache_write − cache_read) / cache_read × tail share` pings, a dois pings até três esperas de um tipo serem medidas, e pela maior espera desse tipo já vista; um despertar agendado conhecido é atravessado quando compensa. Nenhum ping é enviado quando a próxima requisição vai comprimir ou cortar a conversa de qualquer forma, e um ping que erre o cache ou seja limitado por taxa para o keepalive. `/info` informa os pings enviados, o custo e o último orçamento. Só provedores com política de keepalive recebem pings; via `octohub:` (>= 0.16.3), o hub pré-aquece só a faixa que atendeu a conversa, quando o provedor dela tem política. |

```toml
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false
```

## Interface do usuário

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `enable_markdown_rendering` | bool | `true` | Formata as respostas da IA com renderização de markdown. |
| `markdown_theme` | string | `"default"` | Tema: `"default"`, `"dark"`, `"light"`, `"ocean"`, `"solarized"`, `"monokai"` |
| `max_session_spending_threshold` | f64 | `0.0` | USD gastos desde o último ponto aceito; a CLI interativa pergunta se continua, pipe/ACP/WebSocket recusam. `0.0` = sem limite. |
| `max_request_spending_threshold` | f64 | `0.0` | Limite de gasto por requisição. Para a execução quando excedido. `0.0` = sem limite. |
| `max_identical_rounds` | usize | `10` | Parada rígida para loops de ferramenta descontrolados: quando esta quantidade de rodadas seguidas repete chamadas e resultados já vistos desde o último resultado novo (a rodada anterior de novo, ou um ciclo de poucas), o turno termina com um aviso em vez de outra requisição ao modelo. `0` = desligado. Obrigatório no arquivo; a atualização para a versão 32 o adiciona com o valor do antigo `supervisor.max_identical_rounds`. |

```toml
enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
```

## Ativação automática de capacidades

| Campo | Tipo | Padrão | Descrição |
|---|---|---|---|
| `auto_capabilities` | bool | `true` | Ativa capacidades automaticamente nas mensagens do usuário. Desative para exigir chamadas manuais de `capability(action="enable")`. |

```toml
# Root keys must precede the first table header.
auto_capabilities = true
```

## `plugins`

Um plugin é um programa separado que participa do loop do agente. O Octomind lhe envia um evento em pontos fixos (início de
sessão, cada prompt, antes e depois de chamadas de ferramenta, o fim de um turno e assim por diante) e aplica os efeitos da resposta. A lista é opcional; uma lista ausente ou vazia significa um loop de agente simples. Veja [Plugins](../usage/14-supervisor.pt-br.md)
para como o octomind os inicia e supervisiona.

O `config-templates/default.toml` distribuído tem `plugins = []`. Uma configuração **nova**, criada na primeira execução ou pelo
`octomind config`, lista uma entrada, o Besydr (um array inline, porque chaves raiz precisam vir antes do primeiro cabeçalho de tabela):

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

Se o `besydr` não estiver instalado, o octomind o baixa no primeiro uso da release assinada que a entrada nomeia e nunca o
atualiza sozinho. Para rodar sem ele, defina `enabled = false` na entrada ou remova a entrada. As entradas também podem ser
escritas como tabelas `[[plugins]]`, por exemplo num arquivo de configuração dividida.

| Campo | Tipo | Padrão | Descrição |
|---|---|---|---|
| `name` | string | obrigatório | Nome único, usado em avisos e logs. Um nome duplicado é erro de validação. |
| `type` | enum | obrigatório | `"stdio"` (o octomind inicia o programa e conversa pela entrada e saída padrão), `"socket"` (um socket unix local; não suportado no Windows) ou `"http"` (o octomind faz POST de cada mensagem para uma URL). |
| `command` | string | ausente | Programa a iniciar. Obrigatório em `stdio`; em `socket`, só é iniciado quando nada responde em `path`. |
| `args` | array de strings | `[]` | Argumentos de `command`. |
| `path` | string | ausente | Caminho do socket. Obrigatório em `socket`. |
| `url` | string | ausente | Endpoint, começando com `http://` ou `https://`. Obrigatório em `http`. |
| `headers` | mapa de strings | `{}` | Cabeçalhos extras de requisição em `http`. Os valores aceitam `{{ENV:KEY}}`. |
| `enabled` | bool | `true` | Defina `false` para manter a entrada sem iniciar o plugin. |
| `roles` | array de strings | `[]` | Papéis a que o plugin se aplica; vazio significa todos. Uma entrada corresponde exatamente à tag do agente em execução, ou nomeia o namespace dele, então `developer` também cobre `developer:acme`. |
| `timeout_seconds` | u64 | ausente | Limite superior em segundos de quanto o octomind espera a resposta de um evento sem ouvir o plugin, de `1` a `3600`. Um plugin declara esse tempo por evento (30 segundos num evento que não declara e no handshake); com este campo definido, vale o menor valor. |
| `install_manifest` | string | ausente | URL `https://` de um manifesto de release assinado. Quando `command` não está instalado, o octomind baixa dele o programa para esta máquina. Só em `stdio` e `socket`; exige `command` e `install_key`. |
| `install_key` | string | ausente | Chave pública Ed25519 (base64 de 32 bytes) com que o manifesto precisa ser assinado. Exige `install_manifest`; um é inválido sem o outro. |

Chaves desconhecidas numa entrada são rejeitadas. Quando um plugin não pode ser iniciado ou não responde, o octomind segue sem ele
e mostra um aviso. Depois de 3 eventos seguidos com falha ou sem resposta, ele pausa o plugin por 30 segundos e tenta de
novo. Cada tentativa que falha dobra a pausa, até 10 minutos (veja
[Falhas](../integration/05-plugins.pt-br.md#falhas)). As configurações do próprio Besydr ficam no arquivo de configuração do Besydr, não aqui: veja
a [configuração do Besydr](https://besydr.com/docs/configuration).

## `[model]`

O perfil completo do modelo principal e a base de herança. Os perfis persistentes de papel e de compressão usam os
mesmos campos; sobrescritas só de nome de tap/workflow mantêm os parâmetros herdados.

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `name` | string | `"octohub:auto"` | Identificador de modelo qualificado pelo provedor |
| `reasoning_effort` | enum | `"medium"` | `"none"`, `"low"`, `"medium"`, `"high"`, `"xhigh"` ou `"max"`. `"none"` não pede raciocínio algum e desliga o pensamento onde o provedor tem um interruptor (Alibaba, DeepSeek, Z.AI, OpenRouter, OpenAI); é o padrão de `[compression.model]`, cuja saída é um resumo, não uma decisão |
| `max_tokens` | u32 | `32768` | Máximo de tokens de saída; `0` usa o comportamento do provedor |
| `max_retries` | u32 | `1` | Novas tentativas ao provedor |
| `retry_timeout` | u64 | `30` | Base do backoff exponencial em segundos |
| `request_timeout_seconds` | u64 | `300` | Prazo total por tentativa de requisição HTTP/WebSocket; `0` o desativa |
| `stream_timeout_seconds` | u64 | `0` | Limite de inatividade da resposta SSE/WebSocket; `0` o desativa; nunca estende o prazo total |
| `request_transport` | enum | `"websocket"` | `"websocket"` ou `"http"`. Vale só para modelos `octohub:` e `chatgpt:`; os outros provedores ignoram. Obrigatório no arquivo; a migração v26 o adiciona como `"websocket"` |

`request_transport` vale para toda chamada a modelos `octohub:` e `chatgpt:`, inclusive as de
compressão que o herdam. Defina `request_transport = "http"` para não usá-lo. Erros de WebSocket não caem silenciosamente para
HTTP nem repetem uma requisição. A biblioteca deriva a URL WebSocket do Octohub a partir da URL base HTTP(S) existente,
preservando hosts e portas privados; não é preciso configurar um endpoint separado.

Chamadas WebSocket do ChatGPT: cada evento de resposta ou ping/pong recebido zera o timer de inatividade; esperar por uma
conexão de sessão não o consome. O estabelecimento da conexão tem um prazo separado.

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
stream_timeout_seconds = 0
request_transport = "websocket"
```

## `[capabilities]`

Mapa de nome de capacidade para sobrescrita de provedor. Usado por agentes de tap para direcionar capacidades específicas a provedores diferentes.

```toml
[capabilities]
codesearch = "octocode"  # uses capabilities/codesearch/octocode.toml
```

Tipo: mapa de strings para strings; padrão `{}`. Cada chave aponta para um arquivo TOML de provedor no diretório `capabilities/`
do tap.

## `[taps]`

Mapa de string para string, padrão `{}`, de tag de agente de tap para nome de modelo. Uma chave é uma tag (`"acme:reviewer"`) ou um namespace
(`"acme"`, o agente base e toda variante sem chave própria); uma tag exata tem precedência sobre o namespace. Muda
só `name`; todos os outros parâmetros vêm do perfil principal, antes de qualquer sobrescrita independente de papel.

```toml
[taps]
"developer" = "ollama:glm-5.3"
"assistant" = "openai:gpt-5.6-luna"
```

**Prioridade (a mais alta tem precedência):** sobrescrita explícita em execução > o `[roles.model]` do papel ativo > o mapeamento de nome do tap >
`[model]`.

1. Flag `--model` da CLI (se informada)
2. O `model` que o papel/manifesto do agente declara (para `developer`, o modelo do papel no manifesto)
3. Perfil `[model]` principal — o `name` é substituído pelo mapeamento de tap correspondente, quando houver

`[taps]` vale só para agentes de tap. Papéis simples resolvem `[roles.model]` direto contra `[model]`.

## `[[roles]]`

Defina papéis personalizados que sobrescrevem ou estendem agentes fornecidos por tap.

| Campo | Tipo | Obrigatório | Descrição |
|-------|------|----------|-------------|
| `name` | string | sim | Identificador do papel (por exemplo, `"developer"`, `"assistant"`) |
| `system` | string | sim | Prompt de sistema. Aceita variáveis de template. |
| `welcome` | string | sim | Mensagem de boas-vindas no início da sessão. Aceita variáveis de template; use `""` para não ter banner. |

As entradas de papel distribuídas estão abaixo; as strings `system` padrão completas estão no template com link. Nenhuma dessas três
declara uma sobrescrita de modelo. `system` e `welcome` são strings obrigatórias, sem padrão genérico para um papel novo.

| Nome | Finalidade do system padrão / welcome | `server_refs` padrão | `allowed_tools` padrão |
|---|---|---|---|
| `task_refiner` | Refina o pedido real do usuário; welcome `""`. | `[]` | `[]` |
| `task_researcher` | Reúne contexto focado; welcome `""`. | `["filesystem"]` | `["view"]` |
| `reduce` | Retém o histórico arquitetural; welcome `""`. | `[]` | `[]` |

### `[roles.model]`

Perfil parcial opcional de modelo para o papel. Todo campo omitido herda o valor de `[model]`. O exemplo abaixo
muda só o nome e o esforço.

### `[roles.mcp]`

Configuração MCP do papel. Omitir a tabela inteira dá listas vazias; se a tabela estiver presente, as duas listas são
obrigatórias. Os valores distribuídos variam por papel, como mostrado acima.

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `server_refs` | string[] | `[]` | Nomes de servidores MCP a ativar neste papel |
| `allowed_tools` | string[] | `[]` | Padrões de acesso a ferramentas. Vazio = todas. Aceita curingas: `"core:*"`, `"filesystem:view"` |

```toml
[[roles]]
name = "assistant"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Ready to code. Working in {{CWD}} (Role: {{ROLE}})"

[roles.model]
name = "openai:gpt-5.6-sol"
reasoning_effort = "high"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

## `[mcp]`

Configuração global do MCP (Model Context Protocol).

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `allowed_tools` | string[] | `[]` | Limite externo de ferramentas para todo papel e todo servidor que você ativar durante uma sessão; um servidor sem nenhuma ferramenta permitida nunca inicia. Vazio = sem limite. |
| `code_mode` | bool | `true` | Ligado: ferramentas MCP externas (stdio/http) não são enviadas ao modelo como definições de ferramenta; a ferramenta embutida `code` as lista por assinatura e o modelo as chama por scripts, em toda sessão, conceda o papel o que conceder. Desligado: toda ferramenta é enviada como definição e não há ferramenta `code`. |
| `async_yield_seconds` | inteiro | `0` | Quantos segundos uma chamada a um servidor MCP, uma ferramenta de projeto ou `code` pode rodar antes de a rodada ser respondida sem ela. A chamada segue como um job da sessão e o resultado chega ao modelo quando termina. `0` = desligado: uma chamada segura o turno até retornar, e uma task de servidor que a chamada de uma sessão retorna roda como job em segundo plano de qualquer forma. Veja [Chamadas de ferramenta demoradas](../usage/07-mcp-tools.pt-br.md#chamadas-de-ferramenta-demoradas). |
| `async_max_wait_seconds` | inteiro | `600` | O máximo que uma chamada `wait` segura pelo resultado de uma chamada em execução, em segundos (1 a 86400). Lido só quando `async_yield_seconds` não é `0`. |

### `[[mcp.servers]]`

Definições de servidores MCP. Três tipos suportados: `builtin`, `http`, `stdio`.

**Servidores embutidos** (declarados no template; ativados por referências de papel ou `auto_bind` exato, sem processo
externo):

| Servidor | Ferramentas | Descrição |
|--------|-------|-------------|
| `core` | `recall` (quando a atenção ou a governança está ativada) | Recuperação da memória da sessão; a governança vem ligada |
| `orchestration` | `tap`, `schedule`, `monitor` | Delegação, mensagens agendadas e monitoramento de streams de eventos |
| `runtime` | `mcp`, `skill`, `capability` | Muda servidores, skills e capacidades durante uma sessão |

> **`filesystem` não é declarado aqui.** É um servidor `stdio` externo apoiado no octofs e fornecido por capacidades de tap. A disponibilidade das ferramentas vem do servidor externo instalado. `/mcp full` mostra os schemas oficiais do servidor instalado.

### Campos comuns de servidor

| Campo | Tipo | Obrigatório | Descrição |
|-------|------|----------|-------------|
| `name` | string | sim | Identificador único do servidor |
| `type` | string | sim | `"builtin"`, `"http"` ou `"stdio"` |
| `timeout_seconds` | u64 | sim | Timeout por operação; o progresso de uma chamada renova este prazo de ociosidade, e ele fica suspenso enquanto o usuário responde a uma elicitação MCP (template: 30) |
| `tools` | string[] | sim | Filtro de ferramentas. Vazio = todas. Aceita curingas como `"github_*"`. |
| `auto_bind` | string[] | não; ausente | Nomes exatos de papel que incluem este servidor automaticamente. |

### Campos de servidor HTTP

| Campo | Tipo | Obrigatório | Descrição |
|-------|------|----------|-------------|
| `url` | string | sim | URL do endpoint do servidor |
| `headers` | mapa de strings | não; `{}` | Cabeçalhos enviados em toda requisição. Os valores aceitam marcadores `{{ENV:KEY}}`. Um cabeçalho `Authorization` configurado desativa a descoberta OAuth. |

> **Autenticação:** configure um cabeçalho `Authorization` estático para bearer tokens ou chaves de api. Sem ele, o Octomind usa a MCP Authorization Discovery (RFC 9728), registra-se via CIMD/DCR e autentica com PKCE.

### Campos de servidor stdio

| Campo | Tipo | Obrigatório | Descrição |
|-------|------|----------|-------------|
| `command` | string | sim | Executável a rodar |
| `args` | string[] | sim | Argumentos do comando; use `[]` quando não houver |
| `env` | mapa de strings | não; `{}` | Entradas do ambiente filho; os valores aceitam marcadores `{{ENV:KEY}}` |
| `cwd` | string | não; ausente | Diretório de trabalho do filho; omitido, herda o do Octomind (plugins podem definir a raiz deles) |

O template declara `core`, `runtime` e `orchestration`, cada um com `type = "builtin"`, `timeout_seconds =
30` e `tools = []`. Entradas HTTP/stdio são exemplos comentados, não padrões ativos. Os timeouts precisam ser de 1 a 3600 segundos.
Servidores vinculados automaticamente também ganham `server_refs` e, quando restritos, uma permissão `server:*` no papel mesclado. Executáveis
em `.agents/tools/` também viram ferramentas; você não declara um servidor para elas.

```toml
[mcp]
allowed_tools = []
code_mode = true

[[mcp.servers]]
name = "search"
type = "http"
url = "http://localhost:9000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]

[[mcp.servers]]
name = "files"
type = "stdio"
command = "octofs"
args = []
env = { PROJECT_LABEL = "demo" }
cwd = "."
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

O exemplo HTTP precisa do seu endpoint rodando e de `MY_MCP_TOKEN`; o exemplo stdio precisa do `octofs` instalado. Inspecione o
conjunto de ferramentas realmente ativado dentro de uma sessão:

```text
/mcp full
```

## `[[hooks]]`

Ouvintes de webhook HTTP que passam payloads por scripts e injetam a saída em sessões.

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `name` | string | obrigatório | Identificador único do hook |
| `bind` | string | obrigatório | Endereço do servidor HTTP (por exemplo, `"0.0.0.0:9876"`) |
| `script` | string | obrigatório | Caminho do script executável |
| `timeout` | u64 | `30` | Timeout do script em segundos (1-3600) |

```toml
[[hooks]]
name = "github-push"
bind = "0.0.0.0:9876"
script = "/tmp/octomind-hook.sh"
timeout = 30
```

Nenhum hook está ativo no template. Para testar o exemplo, crie o script, adicione o TOML acima, depois inicie e envie um
payload (o último comando vai em outro terminal):

```bash
printf '#!/bin/sh\ncat\n' > /tmp/octomind-hook.sh
chmod +x /tmp/octomind-hook.sh
echo "Wait for webhook messages" | octomind run --name hooks-demo --daemon --format jsonl --hook github-push
curl --data 'Summarize the current task status' http://127.0.0.1:9876/
```

## `[[commands]]`

Comandos personalizados de sessão acionados com `/run <name>`. Cada entrada delega a um papel por ACP — o modelo real, o prompt
de sistema e a configuração MCP ficam em `[[roles]]`, não aqui. `name` é o token que você digita depois de `/run`. Veja a tabela de
campos abaixo, incluindo os obrigatórios `input_mode` / `output_mode` / `output_role`.

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

O template traz só o comando `reduce` mostrado acima. Rode-o dentro de uma sessão existente:

```text
/run reduce
```

> **Workflows de IA de várias etapas** não são mais definidos nesta configuração. Use a CLI externa: `octomind workflow <file.toml>` — veja [doc/usage/09-workflows.md](../usage/09-workflows.pt-br.md).

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `name` | string | obrigatório | Nome do comando, digitado depois de `/run` |
| `description` | string | obrigatório | Descrição legível (usada na ajuda, MCP) |
| `command` | string | obrigatório | Comando ACP a executar: `"octomind acp <role_name>"` (servido dentro do processo da sessão), ou outro programa que fale ACP no stdio (iniciado como processo filho) |
| `workdir` | string | `"."` | Diretório de trabalho (relativo ao workdir da sessão). O único campo opcional. |
| `input_mode` | string | **obrigatório** | Como a entrada é fornecida: `"last"`, `"all"`, `"summary"` |
| `output_mode` | string | **obrigatório** | Como a saída afeta a sessão: `"none"`, `"append"`, `"replace"`, `"last"`, `"restart"` |
| `output_role` | string | **obrigatório** | Papel das mensagens de saída: `"assistant"`, `"user"` |

> `input_mode`, `output_mode` e `output_role` **não têm padrão** — a carga da configuração falha se algum for omitido. Só `workdir` é opcional.

## Migrar agentes legados

A versão 36 remove o exemplo padrão `[[agents]]`. Comandos ACP personalizados e retornos síncronos de ferramenta não têm
equivalente automático: preserve o comando e o workdir deles, migre os chamadores e depois remova as entradas.
Nenhuma permissão de tap é adicionada automaticamente. Para delegação por papel, veja [papéis de tap](../use-cases/05-multi-agent-delegation.pt-br.md).

## `[[prompts]]`

Templates de prompt reutilizáveis acessíveis por `/prompt <name>`.

| Campo | Tipo | Obrigatório | Descrição |
|-------|------|----------|-------------|
| `name` | string | sim | Identificador do prompt |
| `description` | string | não | Texto opcional mostrado na lista do `/prompt` |
| `prompt` | string | sim | Texto do prompt injetado na sessão |

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""
```

O template traz `review`, `explain`, `optimize`, `test` e `debug`, cada um com a própria descrição e o texto do prompt
em [default.toml](../../config-templates/default.toml). Não há padrão genérico para `name` nem `prompt`;
`description` fica ausente quando omitida. O texto é injetado na íntegra, sem substituição de variáveis.

```text
/prompt review
```

## `[skills]`

Ativação e validação automáticas de skills.

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `auto_activation` | bool | `true` | Habilita a ativação declarativa por regras (verificada a cada mensagem do usuário) |
| `activation_advice` | bool | `true` | Sugere skills relevantes quando nenhuma foi ativada e o modelo pode usar a ferramenta `skill` |
| `auto_validation` | bool | `false` | Ativa a execução de scripts validate no fim dos turnos do assistente |
| `activation_timeout` | u64 | `3` | Reservado. As regras são avaliadas no próprio processo (sem timeout) |
| `validation_timeout` | u64 | `60` | Segundos por script validate. `0` = ilimitado |
| `max_retries` | u32 | `3` | Máximo de tentativas de validação por skill antes de desistir |

```toml
[skills]
auto_activation = true
activation_advice = true
auto_validation = false
activation_timeout = 3
validation_timeout = 60
max_retries = 3
```

> **Escopo de `auto_validation`:** esta flag controla só os scripts `validate` declarados dentro dos arquivos `SKILL.md`. Ela **não** controla o sistema separado de `[[validator]]` de guardrail em `.agents/guardrails.toml` — esses validadores de fim de turno rodam sem condições, seja qual for esta configuração.

## `[timing]`

Calibração por pessoa da estimativa de tempo humano e energia no `/report`. Os padrões são palpites iniciais; veja
[Tempo e energia humanos](../usage/05-sessions.pt-br.md#tempo-e-energia-humanos) para o modelo, suas fontes e o procedimento
de calibração. Velocidades de leitura, revisão e digitação e os limites de alerta são valores fixos de pesquisa em
[timing.rs](../../src/session/timing.rs), não configuração.

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `think_overhead_min` | f64 | `1.5` | Tempo de pensamento somado à estimativa de leitura + digitação de cada turno, em minutos |
| `deliberation_factor` | f64 | `2.0` | Teto do tempo ativo antes de uma entrada, como múltiplo da estimativa do turno |
| `attention_window_min` | f64 | `30.0` | Minutos depois da sua última entrada em que uma execução de agente rende tempo de espera |
| `review_weight` | f64 | `2.0` | Energia por minuto de leitura de código, em relação a diálogo, escrita de spec e verificações de comportamento (peso 1) |
| `wait_weight` | f64 | `0.25` | Energia por minuto de espera acompanhada |
| `switch_cost_dhe` | f64 | `0.05` | Custo em energia de uma troca entre sessões paralelas, DHE |

```toml
[timing]
think_overhead_min = 1.5
deliberation_factor = 2.0
attention_window_min = 30.0
review_weight = 2.0
wait_weight = 0.25
switch_cost_dhe = 0.05
```

Configurações anteriores à versão 20 do schema ganham esta seção na atualização; valores já presentes são mantidos.

## `[compression]`

Sistema automático de compressão de contexto.

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `knowledge_retention` | usize | `25` | Máximo de entradas de conhecimento crítico retidas entre compressões |
| `analysis_findings_max_tokens` | usize | `6000` | Orçamento rígido de tokens para os achados de análise retidos; `0` desativa a retenção |
| `threshold` | usize | `120000` | Gatilho automático base de compressão em tokens; `0` desativa as verificações automáticas, mas `/done` ainda pode forçar a compressão |
| `idle` | bool | `true` | Quando você envia uma mensagem depois que o cache de prompt do provedor expirou, comprime antes se o cálculo de custo disser que isso economiza dinheiro |
| `plan` | bool | `true` | Depois que um plugin confirma uma tarefa como concluída e outra do plano permanece, considera uma compactação antecipada sob as verificações normais de custo e segurança |

O gatilho se adapta dentro de um turno longo: cada compressão o eleva geometricamente, com teto abaixo do limite
utilizável, e sua próxima mensagem o zera. Então a compressão pode esperar além de `threshold`.

> **A profundidade é calculada, não configurada.** Quando a compressão se torna possível, a profundidade de cada uma é derivada por ciclo a partir da taxa medida de crescimento da sessão e do teto de contexto — o menor entre `max_session_tokens_threshold` (veja Desempenho e limites) e a janela utilizável do modelo da sessão. A proporção derivada sempre fica em [2.0, 16.0].

### `[compression.attention]`

Contabilidade opcional no estilo PACT em torno da compressão: registra de onde veio cada evidência e protege o estado
da tarefa atual.

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `enabled` | bool | `false` | Ativa a seleção e renderização de evidências causais rotuladas por procedência |
| `validator` | bool | `true` | Rejeita compactações opcionais cujas unidades compactadas têm atribuição inválida |
| `telemetry` | bool | `true` | Persiste um registro de decisão de compressão sem conteúdo ao lado do arquivo sem perdas |

### `[compression.attention.governance]`

| Campo | Tipo | Padrão | Descrição |
|---|---|---|---|
| `enabled` | bool | `true` | Preserva os pins de tarefa do runtime e a fronteira ativa na compactação. |
| `verify_hash` | bool | `true` | Confere os hashes de governança antes de confirmar a compactação. |

```toml
[compression.attention]
enabled = false
validator = true
telemetry = true

[compression.attention.governance]
enabled = true
verify_hash = true
```

Mantenha as chaves escalares de `[compression]` antes dos cabeçalhos aninhados `[compression.attention]` e `[compression.model]`; o TOML atribui
escalares posteriores à tabela aninhada mais recente.

### `[compression.model]`

Modelo usado nas decisões de compressão e na geração de resumos.

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `name` | string | `"octohub:auto"` | Nome do modelo de compressão |
| `reasoning_effort` | enum | `"none"` | Sobrescrita do esforço de pensamento; a compressão produz resumos, não decisões, então o padrão distribuído desativa o raciocínio onde houver suporte |
| `max_tokens` | u32 | `32000` | Máximo de tokens para decisão + resumo |
| `max_retries` | u32 | `1` | Novas tentativas |
| `retry_timeout` | u64 | `30` | Base do backoff de tentativas (segundos) |
| `request_timeout_seconds` | u64 | `300` | Prazo total por tentativa de requisição HTTP/WebSocket; `0` o desativa |
| `stream_timeout_seconds` | u64 | `0` | Limite de inatividade da resposta SSE/WebSocket; `0` o desativa; nunca estende o prazo total |
| `request_transport` | enum | `"websocket"` | `"websocket"` ou `"http"` (só octohub e chatgpt) |

```toml
[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
idle = true
plan = true

[compression.model]
name = "octohub:auto"
reasoning_effort = "none"
max_tokens = 32000
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

## Campos interpretados ausentes das configurações ativas do template

O Octomind também lê os campos abaixo, embora o template não os defina. Ele preenche sozinho `role_map`,
`runtime_output_mode`, `working_directory` e `config_path` durante a execução; você não pode defini-los no TOML.

| Caminho | Tipo | Comportamento se omitido | Significado |
|---|---|---|---|
| `system` na raiz | string opcional | Ausente | Prompt serializado legado; os prompts de sessão ainda vêm dos papéis. Mencionado só em comentários do template; coloque-o antes de qualquer tabela. |
| `roles.model` | perfil parcial ou string de modelo | Herda o perfil principal | Todos os campos de `[model]` são aceitos; os papéis do template o omitem. |
| `mcp.servers.auto_bind` | array opcional de strings | Sem vínculo automático | Ativação por correspondência exata de papel/tag. |
| `mcp.servers.env` em stdio | mapa de strings | `{}` | Sobrescritas do ambiente filho. |
| `mcp.servers.cwd` em stdio | string opcional | Herda o diretório de trabalho | Diretório do processo filho. |
| `commands.workdir` | string | `"."` | Diretório de execução relativo ao workdir da sessão. |
| `compression.decision` legado | perfil parcial | Usado só se `compression.model` estiver ausente | A normalização na carga o mapeia para `[compression.model]`; uma string `model` aninhada vira `name`. |
| Campos planos legados de modelo na raiz/papel | Mesmos tipos de parâmetro de `[model]` | Preenchem lacunas do perfil aninhado | `reasoning_effort`, `max_tokens`, `max_retries`, `retry_timeout`, `request_timeout_seconds`, `stream_timeout_seconds`, `request_transport`. |
| `registry.cache_ttl_hours` | u64 | `24` | Intervalo de atualização de manifestos, descrito abaixo. |
| `registry.tap`, `registry.ref` | string | obrigatórios; o template os define | Tap embutido e a revisão dele a servir, descritos abaixo. |

A string `model` na raiz e os parâmetros planos históricos de modelo são entradas de migração/normalização, não o formato de saída
da versão 12; use `[model]`. Os tipos de compatibilidade `ProvidersConfig`/`OpenRouterConfig` em `src/config/providers.rs`
não são campos da `Config` carregada; eles não habilitam o armazenamento de credenciais em TOML.

`temperature`, `top_p` e `top_k` estão obsoletos desde a versão 34 da configuração. São ignorados e informados como
obsoletos na carga; `octomind config --upgrade` os remove, e eles serão retirados numa versão futura.

## `[registry]`

Controla o cache de manifestos de agentes buscados nos taps. As próprias fontes do registro são gerenciadas com `octomind tap
<user/repo> [path]` e `octomind untap <user/repo>`.

| Campo | Tipo | Padrão | Descrição |
|-------|------|---------|-------------|
| `cache_ttl_hours` | u64 | `24` | Por quanto tempo um manifesto de tap buscado fica em cache antes de ser verificado de novo. |
| `tap` | string | nenhum; obrigatório, o template define `"muvon/tap"` | O tap embutido, no formato `user/repo`. Está sempre carregado, depois dos taps que você adiciona com `octomind tap`, e não pode ser adicionado nem removido com esse comando. |
| `ref` | string | nenhum; obrigatório, definido pelo template de configuração | Branch, tag ou commit do tap embutido a servir. Os taps que você adiciona seguem o branch padrão deles. O Octomind não tem fallback embutido para nenhuma das duas chaves; a atualização da configuração as grava. |

Manifestos buscados ficam em cache em `<data>/agents/<tag>.<source>.toml`, com o `:` de uma tag de variante escrito como `_`, em que `<source>` é o tap, e, no tap embutido, também a `ref`. Dentro do TTL, o manifesto em cache é servido
na hora. Depois que ele fica mais antigo que o TTL, o Octomind ainda usa a cópia em cache e busca a versão mais nova em
segundo plano. Veja [Sistema de taps](../integration/04-tap-system.pt-br.md) para o comportamento do registro.

```toml
[registry]
cache_ttl_hours = 24
tap = "muvon/tap"
ref = "<branch|tag|commit>"
```

## Guardrails (`.agents/guardrails.toml`)

Este arquivo separado do projeto é interpretado por `src/config/guardrails.rs`; nenhuma dessas chaves pertence à configuração principal. Cada
tabela é um array opcional, vazio por padrão. O guia completo de operação e exemplos de script estão em
[Guardrails](../usage/18-guardrails.pt-br.md).

| Tabela | Chaves obrigatórias (string) | Chaves opcionais (tipo; padrão) | Significado |
|---|---|---|---|
| `[[pipe]]` | `name`, `command` | `match` (string regex; ausente), `when` (`first`/`any`; `any`), `roles` (array de strings; `[]`) | Transforma a entrada antes do modelo. |
| `[[guard]]` | `match`, `message` | `has` (string ou array de strings; `[]`), `when` (array de strings; `[]`) | Nega chamadas de ferramenta correspondentes, sujeito a condições de capacidade/histórico. |
| `[[hook]]` | `script` | `match` (string alvo; ausente), `result` (string regex; ausente), `on` (`success`/`error`/`any`; `any`) | Processa resultados de ferramenta. |
| `[[validator]]` | `name`, `script` | `match` (string regex da mensagem final; ausente), `when` (array de strings; `[]`), `roles` (array de strings; `[]`) | Valida turnos do assistente. |

Condições `when` em guards/validators usam `+target` (usado) ou `-target` (não usado). Um filtro de papel aqui corresponde exatamente à tag do agente em execução,
ou nomeia o namespace dele (`developer` cobre `developer:acme`). O `auto_bind` MCP da configuração principal continua só por correspondência exata. O `[[hook]]` de projeto é diferente do
ouvinte HTTP `[[hooks]]` da configuração principal.

```toml
# .agents/guardrails.toml
[[guard]]
match = 'shell(command=^rm\s+-rf)'
message = "Recursive force deletion is blocked in this project."
```

## Variáveis de template

Estas variáveis são substituídas nos campos `system` e `welcome` dos papéis no momento da expansão do prompt:

| Variável | Descrição |
|----------|-------------|
| `{{CWD}}` | Diretório de trabalho atual |
| `{{ROLE}}` | Nome do papel ativo |
| `{{DATE}}` | Data atual |
| `{{SHELL}}` | Shell do usuário |
| `{{OS}}` | Sistema operacional |
| `{{BINARIES}}` | Ferramentas binárias disponíveis |
| `{{GIT_STATUS}}` | Status do repositório git |
| `{{GIT_TREE}}` | Árvore de arquivos do projeto |
| `{{README}}` | Conteúdo do README.md na raiz do projeto |
| `{{CONTEXT}}` | Pacote de contexto do projeto (README, status do Git, árvore rastreada) |
| `{{SYSTEM}}` | Informações atuais do sistema (shell, SO, diretório de trabalho, binários) |

> **`{{HOME}}` não é substituído aqui.** Ele só é resolvido pela listagem do comando `octomind vars`, não nos prompts `system`/`welcome`. Usar `{{HOME}}` num prompt de papel deixa o texto literal no lugar — use um caminho absoluto ou `{{CWD}}`.

```bash
octomind vars --preview
```

```toml
[[roles]]
name = "brief"
system = "Answer briefly. Working directory: {{CWD}}. Role: {{ROLE}}."
welcome = "Ready in {{CWD}}"

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind run brief
```

## Perguntas comuns

- **Por que uma sobrescrita perdeu campos?** Entradas de array com o mesmo nome substituem a entrada anterior inteira. Copie o
  papel/servidor/comando completo antes de mudá-lo; tabelas escalares como `[model]` fazem merge profundo.
- **Por que falta uma ferramenta?** Confira os `server_refs` do papel, as tags exatas de `auto_bind`, as `tools` do servidor e os
  `allowed_tools` do papel, depois inspecione `/mcp full`. Uma referência de papel no template não instala um servidor externo.
- **Por que uma configuração de compressão é ignorada?** As chaves raiz de compressão precisam vir antes dos cabeçalhos das tabelas aninhadas.
  Use `[compression.model]`; `[compression.decision]` é só um alias legado de carga quando a tabela atual está ausente.
- **Por que a validação rejeitou uma configuração curta?** Configurações existentes são estritas, não sobreposições esparsas sobre padrões
  embutidos. Comece pelo template completo e divida-o depois, se precisar.

## Mapa do código

Padrões e strings longas de prompt: [default.toml](../../config-templates/default.toml). Carga e merge:
[loading.rs](../../src/config/loading.rs), [merge.rs](../../src/config/merge.rs). Schemas:
[config/mod.rs](../../src/config/mod.rs), [model.rs](../../src/config/model.rs), [roles.rs](../../src/config/roles.rs),
[mcp.rs](../../src/config/mcp.rs), [plugins.rs](../../src/config/plugins.rs),
[layer_trait.rs](../../src/session/layers/layer_trait.rs).

## Veja também

- [Referência da CLI](01-cli-reference.pt-br.md)
- [Comandos de sessão](02-session-commands.pt-br.md)
- [Variáveis de ambiente](04-environment-variables.pt-br.md)
- [Guia de configuração](../usage/03-configuration.pt-br.md)
