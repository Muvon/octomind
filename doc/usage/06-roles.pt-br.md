# Papéis e permissões de ferramentas para agentes de IA

Configure papéis para escolher prompts de sistema, modelos e concessões de ferramentas de um agente de IA, e confira
as permissões efetivas. Este guia é para quem cria papéis locais ou inspeciona as permissões efetivas de um agente de
tap.

## Como os papéis funcionam

Toda sessão roda com um papel. O papel determina:

- **Prompt de sistema** — instruções para a IA
- **Acesso a servidores MCP** — quais servidores de ferramentas estão disponíveis
- **Permissões de ferramentas** — quais ferramentas específicas podem ser usadas
- **Perfil de modelo** — sobrescritas opcionais de `[roles.model]` herdadas de `[model]`

> **Papel ou agente de tap.** Um **papel** é uma entrada `[[roles]]` simples da sua configuração, endereçada pelo nome (por exemplo,
> `helper`). Um **agente de tap** é um manifesto pronto publicado num tap (um registro de agentes), endereçado pelo nome
> (por exemplo, `developer`). Um nome sem papel correspondente na configuração é resolvido pelo registro,
> que busca o manifesto e o mescla sobre a sua configuração. Um papel da configuração com o mesmo nome de um agente de tap tem prioridade sobre ele. A tag de um agente de tap é `<namespace>` (o agente base de um namespace, como `developer`) ou `<namespace>:<variant>` (uma variante de um tap privado, como `acme:reviewer`; uma especialidade é uma skill, veja [Skill ou variante](../integration/04-tap-system.pt-br.md#skill-ou-variante)). Veja [Sistema de taps](../integration/04-tap-system.pt-br.md) para
> os detalhes.

## Papéis distribuídos na configuração e agentes de tap

Vale saber o que existe de fábrica. A configuração padrão traz três papéis simples, e o tap padrão
(`muvon/tap`, que resolve para o repositório do GitHub `github.com/muvon/octomind-tap`) fornece agentes de tap endereçados pelo nome:

| Tipo | Identificador | O que é |
|------|------------|------------|
| Papel de configuração | `task_refiner` | Refinamento de consulta sem referências explícitas a servidores |
| Papel de configuração | `task_researcher` | Auxiliar de pesquisa que concede `view` explicitamente quando `filesystem` resolve |
| Papel de configuração | `reduce` | Resumo/redução sem referências explícitas a servidores |
| Agente de tap | `assistant` | O `default` da configuração; prompt e ferramentas vêm do manifesto resolvido |
| Agente de tap | `developer` | Exemplo de agente de desenvolvimento; prompt e ferramentas vêm do manifesto resolvido |

```bash
octomind run                       # The config default, the tap agent assistant
octomind run developer             # Tap agent developer
octomind run task_refiner          # Plain config role
```

Informe o nome exato do agente; curingas não funcionam. Depois de iniciar, confira quais ferramentas a sessão tem:

```text
/role
/mcp list
```

## Definir papéis personalizados

Adicione esta entrada de papel completa em `roles.toml`, ao lado do `config.toml` gerado. Use `[[roles]]` com um `name`, não uma
tabela com o nome do papel. Escolha um nome simples e único; veja [Prioridade de papéis](#prioridade-de-papéis) para colisões.

```toml
[[roles]]
name = "helper"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Working in {{CWD}} (Role: {{ROLE}})"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

```bash
octomind config --validate
octomind run helper
```

### Campos do papel

`name`, `system` e `welcome` definem o papel. `[roles.model]` é opcional; todo campo dentro dele herda de
`[model]` quando omitido.

| Campo | Tipo | Obrigatório | Descrição |
|-------|------|----------|-------------|
| `name` | string | sim | Identificador do papel |
| `system` | string | sim | Prompt de sistema (aceita [variáveis de template](../reference/04-environment-variables.pt-br.md#variáveis-de-template)) |
| `welcome` | string | sim | Mensagem de boas-vindas no início da sessão |
| `model` | tabela | não | Perfil parcial de modelo; campos omitidos herdam de `[model]` |
| `mcp` | tabela | não | Se presente, inclua `server_refs` e `allowed_tools`; se ausente, os dois começam vazios |

`[roles.model]` aceita todo campo da tabela `[model]` principal.

**Prioridade de resolução do modelo.** Quando mais de uma fonte define um modelo, o Octomind usa a primeira nesta ordem:

```text
runtime override  >  role model profile  >  tap name mapping  >  [model]
```

O `[roles.model]` de um papel pode sobrescrever qualquer subconjunto do perfil completo. Campos ausentes herdam pela cadeia;
omitir o bloco usa o perfil herdado sem mudanças. Para a história completa da escolha de modelo, veja
[Provedores](04-providers.pt-br.md).

Para execução em várias etapas fora de uma sessão, veja [Workflows](09-workflows.pt-br.md).

## Permissões de ferramentas

### Referências a servidores

`server_refs` lista as concessões explícitas de servidores. Por exemplo, substitua a tabela MCP do papel `helper` por:

```toml
[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:recall"]
```

`server_refs` vazio remove as concessões explícitas, mas servidores com `auto_bind` exato ainda entram no papel. Sessões interativas
da CLI também recebem `schedule` e `monitor` de `orchestration`, mesmo quando o papel não tem referências a servidores. Essa
adição interativa não concede `tap`.

Uma entrada de `server_refs` que cita um servidor ausente do registro global é **descartada em silêncio** (só gera um
log de debug: `referenced by role but not found in global registry`). Veja a nota sobre `filesystem` abaixo.

### Ferramentas permitidas

`allowed_tools` controla ferramentas dentro dos servidores referenciados explicitamente. Esta tabela alternativa usa só servidores declarados
no template padrão:

```toml
[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = [
  "core:*",              # recall, when attention or governance is enabled
  "orchestration:*",     # tap, schedule, monitor
  "runtime:mcp",         # only mcp from runtime (schedule belongs to orchestration)
]
```

Veja [Configuração](03-configuration.pt-br.md#servidores-mcp) para os quatro servidores embutidos e seus grupos de ferramentas.

`filesystem` não é declarado no registro padrão de servidores. Forneça-o pela configuração MCP externa ou por uma capacidade de tap
antes de usar os exemplos abaixo. Os nomes das ferramentas pertencem ao schema desse servidor externo; inspecione-os antes de
escolher um filtro:

```text
/mcp list
/mcp full
```

**Sintaxe dos padrões:**

- `"server:*"` — todas as ferramentas de um servidor
- `"server:prefix_*"` — correspondência de prefixo dentro de um servidor (por exemplo, `filesystem:sh*` corresponde a `shell`)
- `"server:tool_name"` — uma ferramenta específica
- `"tool_name"` (sem dois-pontos) — forma de retrocompatibilidade: corresponde a esse nome de ferramenta em **todos** os servidores referenciados
- Array vazio `[]` — sem filtro no nível do papel; o filtro `tools` de cada servidor registrado ainda vale

Uma lista de permissões de papel não vazia sem
nenhum padrão correspondente descarta um servidor referenciado explicitamente. Um filtro de papel substitui o filtro `tools` desse servidor, então
`server:*` expõe todas as ferramentas dele mesmo que a entrada do registro tivesse um filtro mais estreito.

### Permissões efetivas

Um papel não recorre a uma lista de permissões global. Ao incluir `[roles.mcp]`, informe os dois campos:

```toml
[roles.mcp]
server_refs = []
allowed_tools = []
```

Concessões de ferramentas não são um sandbox do SO. O `monitor` interativo pode executar comandos; ferramentas de runtime e a ativação automática de capacidades
podem acrescentar ferramentas. Executáveis do projeto em `.agents/tools/` também são adicionados independentemente das listas de permissões do papel
quando a sessão tem servidores MCP. Inspecione `/mcp list` depois de ativações ou mudanças de papel.

Para desativar a ativação automática de capacidades, edite esta chave raiz antes de todos os cabeçalhos de tabela:

```toml
auto_capabilities = false
```

Isso não remove ferramentas de sessão interativa nem ferramentas locais do projeto. Veja [Ferramentas MCP](07-mcp-tools.pt-br.md) para o
conjunto de ferramentas em execução.

## Servidores com auto-bind

Servidores MCP podem se anexar automaticamente a papéis específicos. Por exemplo, salve isto como `mcp-core.toml` no diretório de configuração para
substituir a definição existente do servidor `core` e ligá-lo ao nome exato do agente:

```toml
[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`auto_bind` corresponde ao nome do papel por string **exata**.

O servidor ligado é adicionado automaticamente ao `server_refs` do papel, mesmo sem estar listado. Há uma segunda parte, fácil de
passar despercebida:

- Nas referências de servidor recém-adicionadas, se o papel usa um `allowed_tools` **restrito** (lista não vazia), o auto-bind
  também acrescenta `"<server>:*"` a `allowed_tools`, mantendo os consumidores coerentes com o servidor adicionado.
- Se `allowed_tools` está **vazio** (sem restrição), nenhum ajuste é preciso — tudo do servidor ligado já é
  permitido.

Se uma referência explícita foi excluída pelo filtro do papel, o auto-bind pode adicionar o servidor de volta. O filtro `tools` do próprio servidor
ainda vale para a definição ligada automaticamente. Inspecione o resultado:

```bash
octomind run developer
```

```text
/mcp list
```

## Papéis de exemplo

Adicione estas entradas em `roles.toml`. Elas supõem que você registrou um servidor `filesystem` que expõe `view` e
`text_edit`; use a [configuração de servidor externo](03-configuration.pt-br.md#servidores-mcp) com esse nome de servidor e o executável
que você instalou. Elas demonstram concessões de servidor, não um sandbox completo.

### Acesso completo de desenvolvedor

```toml
[[roles]]
name = "developer"
system = """
You are an expert software developer.
Working directory: {{CWD}}
Git status: {{GIT_STATUS}}
"""
welcome = "Developer role ready in {{CWD}}"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

### Analista com concessão de view

```toml
[[roles]]
name = "analyst"
system = "You analyze code and provide insights. Do not modify files."
welcome = "Analyst role ready."

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view"]
```

### Redator de documentação

```toml
[[roles]]
name = "docs"
system = "You write clear documentation."
welcome = "Docs role ready."

[roles.model]
name = "openai:gpt-5.6-luna"

[roles.mcp]
server_refs = ["filesystem"]
allowed_tools = ["filesystem:view", "filesystem:text_edit"]
```


## Usar papéis personalizados

Depois de adicionar os exemplos e configurar o servidor filesystem, inicie cada um pelo nome local:

```bash
octomind run developer
octomind run analyst
octomind run docs
```

O exemplo `docs` exige uma credencial da OpenAI. Não há um papel simples `developer` na configuração distribuída; o exemplo
acima o cria, e um papel local tem precedência sobre um agente de tap de mesmo nome. Sem esse papel, `octomind run developer`
inicia o agente de tap `developer`.

### Trocar de papel no meio da sessão

Estes nomes sem prefixo se referem explicitamente às entradas locais de `[[roles]]` dos exemplos acima:

```text
/role
/role analyst
```

Um `/role` bem-sucedido reconstrói o prompt de sistema, reinicializa o MCP, aplica o perfil de modelo resolvido do novo papel
e salva o papel na sessão. A configuração global fica inalterada. A aplicação do perfil pode substituir
uma escolha anterior de `/model` ou `/effort`; reaplique esses comandos depois de trocar, se precisar.

### Prioridade de papéis

Dois casos distintos — não os confunda:

1. **Colisão de nome entre manifesto e configuração.** Quando um manifesto de tap contém uma entrada `[[roles]]` cujo `name` duplica um
  papel já definido na configuração base, o papel **base (da configuração) tem precedência** e o papel homônimo do manifesto é
  ignorado (o merge de manifesto deduplica por nome, a base tem precedência).
2. **Um papel local com o mesmo nome de um agente de tap tem prioridade.** `octomind run developer` então inicia seu papel local
  `developer`, não o agente de tap. Use um nome que nenhum agente de tap tenha quando quiser os dois.

> **Nomes simples de papel desconhecidos são rejeitados.** Nomes informados pelo usuário são validados antes da configuração da sessão ou da troca com `/role`,
> a menos que o nome seja de um agente de tap como `developer` (um papel local
> com o mesmo nome tem precedência). Uma tag com `:` que nenhum tap tem falha com um erro que lista as variantes do namespace dela, ou diz que nenhum tap instalado a tem. Escreva os nomes de papéis locais exatamente.

## Solução de problemas

**Por que falta uma ferramenta?** Confira se o servidor está registrado, referenciado ou ligado por auto-bind e se corresponde à lista de permissões.
Depois inspecione o status de conexão e os schemas:

```text
/mcp health
/mcp full
```

**Por que há ferramentas com `server_refs` vazio?** Verifique o auto-bind, a adição interativa de `schedule`/`monitor`,
as capacidades automáticas e as ferramentas locais do projeto. Concessões explícitas vazias não descrevem todo o runtime.

**Por que editar um papel remove configurações antigas?** Quando vários arquivos de configuração definem um papel com o mesmo nome,
a última entrada substitui as anteriores por inteiro. Repita os campos obrigatórios. Com manifestos de tap é o contrário: um papel ou
servidor MCP que a sua configuração já tem com o mesmo nome é mantido. Valide depois de editar:

```bash
octomind config --validate
```

## Veja também

- [Configuração](03-configuration.pt-br.md)
- [Provedores de IA](04-providers.pt-br.md)
- [Sessões](05-sessions.pt-br.md)
- [Ferramentas MCP](07-mcp-tools.pt-br.md)
- [Sistema de taps](../integration/04-tap-system.pt-br.md)
