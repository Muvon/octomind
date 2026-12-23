# Sistema de taps: compartilhe e instale agentes de IA reutilizáveis

Instale e crie agentes, skills, capacidades, workflows e plugins reutilizáveis do Octomind com taps, o sistema de pacotes
compartilháveis de agentes. Este guia cobre o gerenciamento de taps, a configuração de manifestos e o comportamento de cache
que você precisa conhecer ao desenvolver um tap.

## Gerenciar taps

### Listar taps

```bash
octomind tap
```

### Adicionar um tap

```bash
# From GitHub
octomind tap myorg/my-agents

# From local directory (symlink)
octomind tap myorg/my-agents ./octomind-my-agents
```

O diretório local precisa já existir. Use `./` ou um caminho absoluto para o destino do symlink resolver corretamente.

### Remover um tap

```bash
octomind untap myorg/my-agents
```

Remover um tap local apaga o registro e o symlink dele, preservando o diretório de origem. Remover um tap do GitHub deixa
o clone no disco. Nenhuma das duas operações limpa o cache separado de manifestos de agentes.

### Criar um tap novo

```bash
octomind tap init myorg/my-agents --agent my-agents
```

Gera um tap pronto para uso a partir do scaffold do tap padrão (`scaffolds/tap/` no tap embutido baixado localmente).
Em um só comando, ele:

1. Renderiza o scaffold em `./octomind-my-agents/` (mude com `--dir`), substituindo os marcadores `__TOKEN__` (como `__AGENT_NAME__`, o nome do agente inicial) nos
  caminhos e conteúdos dos arquivos. A renderização falha se algum token ficar sem resolver e recusa um destino não vazio.

2. Roda o comando opcional configurado em `[post_create] validate` no `scaffold.toml`, usando `sh -c`.
3. Inicializa um repositório Git.
4. Registra o diretório como um tap local.

`--agent` dá nome ao agente inicial e usa o nome do repositório por padrão. O nome tem letras minúsculas, dígitos e hifens,
começando por uma letra, portanto sem `:`. O agente inicial é gravado em `agents/<name>/default.toml`, e a tag dele é `<name>`.
Inicie-o com esse nome:

```bash
octomind run my-agents
```

Para escolher o diretório de saída e o agente inicial juntos:

```bash
octomind tap init myorg/review-tools --dir ./review-tools --agent review-tools
```

Use um ID de tap na sua própria conta do GitHub ao publicar. A instalação remota espera um repositório chamado
`octomind-<repo>`; para `myorg/my-agents`, é `myorg/octomind-my-agents`.

### Tap embutido

O tap padrão `muvon/tap` está sempre presente como **alternativa de menor prioridade**. Ele é clonado automaticamente no primeiro uso, e
não pode ser adicionado (`tap muvon/tap` é rejeitado) nem removido (`untap muvon/tap` é rejeitado).

A seção `[registry]` da sua configuração o nomeia e define a revisão a servir:

```toml
# In config.toml
[registry]
tap = "muvon/tap"   # built-in tap, in user/repo form
ref = "<branch|tag|commit>"   # revision of the built-in tap to serve
```

As duas chaves vêm da sua configuração; o Octomind não tem um padrão embutido para elas. A atualização da configuração as grava a partir do template. Os taps que você adiciona com `octomind tap` seguem o branch padrão.

## Prioridade dos taps

Numa busca de manifesto sem cache, a prioridade é:

1. Taps adicionados pelo usuário (na ordem em que foram adicionados)
2. Tap padrão embutido (`muvon/tap`)

Quando mais de um tap fornece o mesmo nome de agente, **o primeiro tap listado tem precedência** e uma linha de log em nível de debug é
emitida (`'…' found in multiple taps — using first match`). Skills também usam a busca em que o primeiro tem precedência. Referências
a capacidades só pelo nome em manifestos tentam primeiro o tap do próprio agente; referências fixadas e sobrescritas de provedor restringem ainda mais a
busca de capacidades, como descrito abaixo.

## Estrutura de um tap

Um tap é um repositório Git (ou diretório local) que contém:

```text
agents/
  namespace/
    default.toml         # Base agent (tag = namespace)
    variant.toml         # Variant (tag = namespace:variant)
    skills/
      skill-name/
        SKILL.md         # Owned skill, applies to the whole namespace
        scripts/         # Executable scripts
        references/      # Documentation files
        assets/          # Static files
deps/
  org/
    tool.sh              # Dependency install script (idempotent)
capabilities/
  capability-name/
    config.toml          # REQUIRED: triggers = [...] (drives auto-activation); optional domains = [...]
    default.toml         # Provider wiring (deps / server_refs / allowed_tools / mcp.servers)
    local.toml           # Alternate provider, selected via [capabilities] override
workflows/
  review.toml            # Public external workflow definition
plugins/
  plugin-name/           # Agent Plugin package discovered from the tap
```

Cada diretório em `agents/` é um **namespace**. O `default.toml` dele é o **agente base** do namespace, com a
tag `<namespace>`. Todo outro `<variant>.toml` é uma **variante**, com a tag `<namespace>:<variant>`. A tag
`<namespace>:default` é o agente base, e a forma canônica dela é `<namespace>`. Um namespace pode ter variantes e nenhum
`default.toml`. Uma skill em `agents/<namespace>/skills/` pertence a esse namespace. Veja [Skills](#skills).

> Há dois arquivos distintos quando você trabalha com taps: o **repositório do tap em disco** (a árvore acima — `agents/`,
> `deps/`, `capabilities/`, `workflows/` e `plugins/`) e o **seu `config.toml`** (onde ficam `[taps]`,
> `[capabilities]` e `[registry]`). Cada trecho TOML abaixo diz a qual arquivo pertence.

## Manifestos de agentes

Manifestos de agentes são arquivos TOML em `agents/<namespace>/default.toml` (o agente base) e
`agents/<namespace>/<variant>.toml` (uma variante). Namespace e variante têm cada um letras minúsculas, dígitos e
hifens, começando por uma letra. Um link simbólico em `agents/<namespace>/` não é listado como agente, mas um que aponte para um manifesto do mesmo
diretório pelo nome simples do arquivo (`chief.toml -> default.toml`) é um **alias**: assim um tap mantém um nome antigo de agente
funcionando. `<namespace>:chief` então inicia o agente por trás do link, uma sessão salva com o nome antigo retoma como
esse agente, e o log em nível info diz `` `<tag>` is an alias of `<target>`; using `<target>` ``. O autocompletar de tags e as listagens
de agentes deixam o alias de fora. Um link que aponte para fora do diretório não é alias, e um manifesto real com o mesmo
nome é um agente próprio e nunca é redirecionado. Um arquivo `agents/<name>.toml` direto em `agents/`
é um erro que nomeia o caminho que o arquivo precisa ter, `agents/<name>/default.toml`. Uma variante é um manifesto completo;
não herda nada do agente base. Para a descoberta, os comentários de cabeçalho `# Title:` e `# Description:`
são obrigatórios e alimentam o associação de agentes da ferramenta `tap` (são o corpus de embeddings). Eles
**não** são usados pelo autocompletar do `octomind run`, que deriva a tag só do nome do arquivo:

```toml
# agents/developer/default.toml
# Agent: developer
# Title: Developer
# Description: Review source code and explain implementation choices.

[[roles]]
name = "developer"
system = "Review source code and explain implementation choices. Working directory: {{CWD}}."
welcome = ""

[roles.mcp]
server_refs = ["core", "runtime", "orchestration"]
allowed_tools = ["core:*", "runtime:*", "orchestration:*"]
```

O `name` do papel é **sempre injetado à força a partir da tag** — o nome do agente é gravado no `name` da primeira entrada
`[[roles]]`, sobrescrevendo qualquer valor que você declare ali. Declare `name` para legibilidade, tratando a tag do nome do arquivo
como autoritativa. Os manifestos podem incluir quaisquer seções de configuração: papéis, comandos, servidores MCP etc.

`octomind run <tag>` inicia esse agente. `octomind run developer` inicia `agents/developer/default.toml`, e `octomind run acme:reviewer` inicia `agents/acme/reviewer.toml` de um tap privado. Uma variante desconhecida é um erro que lista os agentes do namespace. Uma especialidade de um agente é uma skill, e uma variante é a exceção; veja [Skill ou variante](#skill-ou-variante).

Se o papel precisar de ferramentas para gerenciar a própria configuração (`mcp` / `skill` / `capability`), inclua `"runtime"` em
`server_refs`. Inclua `"orchestration"` para `tap`, `schedule` ou `monitor`. O planejamento é feito por um plugin, não por uma ferramenta, e
`core` só é necessário para o `recall` condicional quando a atenção ou a governança de compressão está ativada.

## Skill ou variante

Um agente cobre uma área inteira de trabalho e faz o trabalho ele mesmo. Uma especialidade dentro da área (um procedimento, um formato, uma
jurisdição, uma plataforma) é uma skill do namespace do agente. Esse é o padrão, e é como o tap da comunidade
`muvon/tap` é montado: 34 agentes base, centenas de skills pertencentes aos namespaces, nenhuma variante.

Uma variante (`<namespace>:<variant>`) é a exceção. É para um tap privado, e só quando uma skill não resolve.
Escolha perguntando, nesta ordem:

1. O agente precisa de instruções extras para um procedimento, um formato, uma jurisdição ou uma plataforma? Escreva uma skill.
2. Precisa de ferramentas extras além das do agente base? Escreva uma skill que as traga com `capabilities:` no
   frontmatter.
3. Precisa de prompt de sistema e identidade próprios, de um conjunto próprio de capacidades (menos ou outras ferramentas), de
   modelo próprio ou de regras de segurança próprias? Escreva uma variante.

Uma variante é um manifesto completo, então tudo o que ela repete do agente base precisa ser mantido em dia à mão.

## Skills

Cada skill de tap fica em `agents/<namespace>/skills/<skill>/SKILL.md`. O namespace dono vem desse caminho
e inclui o agente base e todas as variantes. O Octomind ignora o antigo diretório `skills/` de nível superior do tap
e qualquer `domains:` no frontmatter de skills de tap. Mova cada skill antiga para o namespace dono e remova esse
campo; a filtro separado `domains` das capacidades não muda.

Regras, etapas de workflow, `OCTOMIND_SKILLS` e carregamentos só pelo nome ativam skills de tap apenas no namespace dono.
Listas manuais incluem todos os namespaces de taps instalados. Use `/skill <namespace>/<name>` ou a ferramenta `skill` com a
mesma referência para pegar emprestadas instruções de outro namespace sem ativar capacidades nem validadores.
Rode o especialista ou delegue a ele o trabalho que precise das ferramentas dele. Veja [Skills](../usage/15-skills.pt-br.md).

Skills **não são só de tap**. Elas são resolvidas (o primeiro tem precedência, sem duplicar por nome), em ordem, a partir de: taps, depois
`<workdir>/.agents/skills/`, depois `~/.agents/skills/`. As skills de Agent Plugins são buscadas em seguida, e depois as skills
que um plugin como o Besydr gera. Fontes posteriores não podem encobrir uma skill escrita já encontrada pelo nome.
A regra de posse do tap não muda essas fontes. [Skills sobre MCP](../usage/07-mcp-tools.pt-br.md#skill--gerenciamento-de-skills-de-taps)
são um mecanismo separado: a ferramenta `skill` as carrega de servidores conectados, não de diretórios de tap.

Uma skill pode declarar `capabilities: [...]` no frontmatter. A ativação completa carrega os servidores delas; um carregamento
manual entre namespaces não. Esquecer uma skill libera as referências de servidor que ela mantém; o conteúdo injetado antigo é
limpo na próxima compressão.

### Estrutura de uma skill

```text
agents/developer/skills/code-review/
  SKILL.md              # Instructions (injected into context)
  validate              # Optional: validation script
  scripts/
    lint.sh             # Executable scripts
    test.sh
  references/
    style-guide.md      # Documentation for AI to read
    patterns.md
  assets/
    config.json         # Static files
```

### Usar skills na sessão

Chamadas MCP de `skill` usam estes argumentos JSON. Primeiro liste as skills, depois use um nome instalado exato (aqui, `code-review`):

```json
{"action":"list"}
```

```json
{"action":"use","name":"code-review"}
```

```json
{"action":"forget","name":"code-review"}
```

Para instruções de escrita e exemplos completos de `SKILL.md`, veja [Skills](../usage/15-skills.pt-br.md).

Quando ativada, as instruções da skill e um catálogo de recursos com scripts, referências e assets são injetados no
contexto; os caminhos dos recursos são absolutos.

## Marcadores de manifesto

Os marcadores INPUT e ENV são resolvidos durante o [pipeline de resolução](#pela-cli), antes dos scripts de dependência e da
inicialização do MCP. CWD é resolvido depois, ao renderizar os prompts. Escape qualquer literal que não queira substituído dobrando
as chaves (`{{{{INPUT:KEY}}}}`).

- **`{{INPUT:KEY}}`** — armazenamento persistente de valores. É perguntado ao usuário **uma vez**, depois salvo em `inputs.toml` na
  raiz de dados e reutilizado em toda execução posterior. Use-o para credenciais/IDs que você quer digitar uma única vez. (O escopo não
  interativo do resolvedor falha com valores ausentes. Uma execução de tap servida dentro do processo da sessão está nesse escopo; um
  processo `octomind acp` iniciado sozinho não. Preencha os inputs antes de rodar sem supervisão.)

- **`{{ENV:KEY}}`** — variável de ambiente. Se `KEY` estiver definida, mesmo como string vazia, é usada direto; senão o
  usuário é perguntado e o valor é acrescentado a `./.env` no diretório atual (carregado automaticamente na próxima execução) e
  definido no processo atual.

- **`{{CWD}}`** — o diretório de trabalho atual em execução (resolvido pela camada de marcadores de prompt, por exemplo dentro de um prompt
  `system` de papel).

Quando um agente chama `tap(action="run", prompt=…)`, o runtime escolhe o agente de destino entre os agentes que o chamador pode alcançar:

- Um agente base com a capacidade `orchestration` alcança as variantes do próprio namespace, sem cabeçalho.
- O cabeçalho `# Uses:` de um agente base adiciona agentes: uma lista separada por vírgulas cujas entradas são `<namespace>`,
  `<namespace>:<variant>` ou `*` para todos os outros agentes, variantes incluídas. Um agente com o cabeçalho declara a
  capacidade `orchestration`. Uma entrada vazia, o próprio nome do agente ou um agente inexistente é um erro quando
  o agente carrega.
- Uma variante não tem cabeçalho `# Uses:` (o runtime não o lê) e só alcança cópias de si mesma.
- Um chamador que não é um agente de tap, como um papel da sua configuração local, alcança todos os agentes instalados.

```toml
# agents/assistant/default.toml
# Uses: *
```

No tap da comunidade, `assistant` é o único agente com `# Uses: *`; outros agentes com `orchestration` listam os agentes que assumem parte do trabalho deles. No checkout do tap, rode `grep -H '^# Uses:' agents/*/default.toml` para ver os handoffs atuais. Um agente que não alcança nenhum outro ainda pode iniciar cópias de si mesmo com `tap` (veja [De dentro de uma sessão](#de-dentro-de-uma-sessão--a-ferramenta-de-orquestração-tap)).

Por exemplo, use num manifesto um rótulo de projeto guardado e uma URL de serviço fornecida pelo ambiente:

```toml
# agents/service/default.toml
# Title: Service Reviewer
# Description: Review the service identified by your configured project label and URL.
[[roles]]
name = "service"
system = "Project {{INPUT:PROJECT_LABEL}} at {{ENV:SERVICE_URL}}. Working directory: {{CWD}}."
welcome = ""
```

Rode uma vez de forma interativa para responder `PROJECT_LABEL`; um `.env` existente é carregado na inicialização da CLI e sobrescreve os valores
do ambiente do processo, então mantenha o `SERVICE_URL` dele igual ao valor que você quer:

```bash
SERVICE_URL=http://127.0.0.1:9000 octomind run service
```

## Dependências (`[deps]`)

Manifestos de agentes (e arquivos de provedor de capacidades) declaram dependências de ferramentas externas em `[deps] require`:

```toml
# In an agent manifest or capability provider .toml (in the tap repo)
[deps]
require = ["local/git"]
```

Cada entrada é uma string `org/tool` que corresponde a um script em `<tap_root>/deps/<org>/<tool>.sh` (por exemplo, `local/git` →
`deps/local/git.sh`). Nomes sem barra não são rejeitados pela sintaxe; resolvem direto para `deps/<name>.sh` e só funcionam
se esse arquivo existir. Os scripts:

- Rodam em ordem, via `bash`, **em toda resolução** de uma tag de agente (não só na primeira execução) — precisam ser
  **idempotentes**: sair com `0` na hora se a ferramenta já estiver instalada, diferente de zero para abortar.
- Rodam **depois** da resolução dos marcadores `{{INPUT}}`/`{{ENV}}` e **antes** da inicialização do MCP.
- Contrato de execução: stdin nulo, stdout suprimido (reservado ao Octomind), stderr capturado e informado na
  mensagem de erro em caso de falha; exit `0` = ok, diferente de zero = abortar com erro.

Um script de verificação de dependência em `deps/local/git.sh` pode falhar com clareza quando o pré-requisito não está presente:

```bash
#!/bin/bash
if command -v git >/dev/null 2>&1; then
  exit 0
fi
printf '%s\n' 'Install Git and rerun the agent.' >&2
exit 1
```

## Capacidades

Uma capacidade descobrível em execução precisa de metadados e de pelo menos um arquivo de provider:

```text
capabilities/
  git-tools/
    config.toml      # REQUIRED: triggers = [...]; optional domains = [...]
    default.toml     # default provider wiring
    local.toml       # alternate provider
```

O `config.toml` leva os metadados compartilhados por todos os arquivos de provider:

| Chave | Requisito | Comportamento |
|-----|-------------|----------|
| `triggers` | Array não vazio | Frases usadas na ativação semântica automática; o carregamento em execução rejeita gatilhos ausentes/vazios. |
| `domains` | Array opcional de namespaces; vazio significa universal | A ativação em execução exige que o namespace do agente em execução esteja listado, como `developer` para `developer` e `developer:acme`. |

O filtro de domínio vale para a ativação automática em execução, `capability list`/`discover`/`enable` e
`OCTOMIND_CAPABILITIES`. A expansão estática de `capabilities = [...]` num manifesto de agente lê a ligação do provedor direto
e não aplica esse filtro de metadados. Cada arquivo de provedor leva `[deps]`, referências `[roles.mcp]` e filtros de
ferramentas, e definições opcionais `[[mcp.servers]]`.

Para `capabilities/git-tools/config.toml`:

```toml
triggers = ["inspect git history", "check repository changes"]
domains = ["developer"]
```

Salve os arquivos da capacidade no tap `octomind-my-agents` criado antes e mantenha o script `deps/local/git.sh`
do exemplo de dependência. Essas chaves de metadados são lidas pelo registro, não como configuração de nível superior do Octomind.
Crie o provedor padrão:

```toml
# capabilities/git-tools/default.toml
[deps]
require = ["local/git"]
```

Essa é uma capacidade só de dependência: ativá-la verifica se o Git está instalado e não expõe nenhuma ferramenta MCP extra.
Um provedor também pode vincular um servidor já configurado para expansão estática de manifestos:

```toml
# capabilities/runtime-control/default.toml
[roles.mcp]
server_refs = ["runtime"]
allowed_tools = ["runtime:*"]
```

`[roles.mcp]` aqui é um fragmento de provedor consumido pela expansão de manifesto, não uma declaração de papel. Num manifesto de agente,
mantenha `[[roles]]` com um `name` explícito. A ativação de capacidade em execução precisa de ligação concreta `[[mcp.servers]]` ou de
dependências a instalar; um fragmento só com referências serve à expansão estática de manifesto.

### Referenciar capacidades

Referências a capacidades — `capabilities = [...]` num manifesto de agente, `capabilities: [...]` no frontmatter de uma skill,
`capability(action="enable", name="git-tools")` e `OCTOMIND_CAPABILITIES` — aceitam as mesmas três formas:

- `git-tools` — procurada nos taps em ordem, o primeiro achado tem precedência (um manifesto de agente tenta primeiro o próprio tap).
- `octomind/git-tools` — procura só no tap base embutido; falha se ele não trouxer essa capacidade.
- `myorg/git-tools` — fixada no primeiro tap conectado cujo dono é `myorg`.

Fixar importa quando um tap de terceiros traz uma capacidade com o mesmo nome de uma da base: uma referência só pelo nome
resolve para o tap listado primeiro. Os scripts `[deps]` de uma capacidade fixada rodam no próprio tap dela, não no do
agente que a referencia. Sobrescritas de provedor (abaixo) e o registro de capacidades ativas são indexados pelo nome simples, então
`myorg/git-tools` e `git-tools` são a mesma capacidade depois de carregadas.

Por exemplo, substitua o `agents/developer/default.toml` anterior do seu tap local por este manifesto. Coloque as referências
a capacidades no nível superior, antes de qualquer cabeçalho de tabela:

```toml
# agents/developer/default.toml
# Title: Developer
# Description: Review source code after checking that Git is installed.
capabilities = ["myorg/git-tools"]

[[roles]]
name = "developer"
system = "Review source code and explain your findings."
welcome = ""
```

Para a ativação em execução, liste primeiro as capacidades disponíveis e escolha um nome exato:

```json
{"action":"list"}
```

```json
{"action":"enable","name":"myorg/git-tools"}
```

Para pedi-la na inicialização de um papel do domínio developer:

```bash
OCTOMIND_CAPABILITIES=myorg/git-tools octomind run developer
```

### Sobrescritas de provedor

Para escolher outro provedor, primeiro crie o arquivo dele. Este exemplo usa a mesma verificação de dependência:

```toml
# capabilities/git-tools/local.toml
[deps]
require = ["local/git"]
```

Depois selecione esse provedor em `config/config.toml`:

```toml
# In config.toml
[capabilities]
git-tools = "local"
```

Isso seleciona `capabilities/git-tools/local.toml` dentro do tap. Sem a sobrescrita, o nome do arquivo é `default.toml`.

## Sobrescritas de modelo

Defina um modelo preferido para agentes de tap específicos na sua configuração:

```toml
# In config.toml
[taps]
"my-agents" = "octohub:auto"
```

Uma chave é uma tag ou um namespace. `"acme:reviewer"` vale para essa variante; `"acme"` vale para o agente base e para
toda variante sem chave própria, e uma tag exata tem precedência sobre o namespace. Uma chave escrita sob um alias do agente vale depois da tag exata e
antes do namespace.

Isso substitui só o nome do modelo principal em `octomind run my-agents`; os demais parâmetros herdam `[model]`, a menos que
o papel os sobrescreva. Campos explícitos em execução têm precedência, depois o perfil de papel do manifesto, depois o mapeamento de nomes do tap, depois
`[model]`.

## Usar agentes de tap

### Pela CLI

Rode um agente de tap pelo nome:

```bash
octomind run my-agents
```

Isso usa o agente inicial criado acima. Descubra as tags instaladas na sua máquina com:

```bash
octomind complete run
```

`octomind run` sem argumento inicia o `default` da configuração, que é `assistant`. Se sua configuração definir um papel com o mesmo nome de um agente de tap, esse papel tem prioridade sobre o agente de tap. O mesmo vale para `octomind acp` e o comando `/role`. O parâmetro `role` de `tap(action="run")` seleciona um papel de tap instalado ou privado da sessão, nunca um papel da configuração local. Uma tag com `:` que nenhum tap tem é um erro: ele lista os agentes do namespace, ou diz que a tag não está em nenhum tap instalado.

Para definir um especialista privado da sessão, chame `tap(action="create")` e depois rode a tag de papel retornada. O especialista não tem ferramentas a menos que sejam concedidas explicitamente. `tap(action="persist")` o salva no tap pessoal sem pedir aprovação, e `tap(action="unpersist")` o exclui; veja o [exemplo de delegação](../use-cases/05-multi-agent-delegation.pt-br.md).

Para iniciar um agente numa sessão somente leitura (scripts configurados pelo usuário, como hooks de guardrail, ainda rodam; `/run` e `/workflow` são recusados), adicione `--readonly`; veja [Sessões somente leitura](../usage/05-sessions.pt-br.md#sessões-somente-leitura).

Quando um nome resolve para um agente de tap, o Octomind roda o pipeline de resolução completo:

1. **Buscar** o manifesto do agente correspondente nos taps (o primeiro tem precedência; em cache local — veja [Cache de
  manifestos](#cache-de-manifestos))

2. **Expandir capacidades** — todo `capabilities = [...]` declarado no manifesto é resolvido e mesclado (veja
  [Referenciar capacidades](#referenciar-capacidades)). Uma capacidade cuja ligação referencia um `{{ENV:KEY}}` não definido ou
  vazio é pulada com as dependências e os servidores, o mesmo filtro que a ativação automática aplica, então o agente começa
  sem essa ferramenta em vez de perguntar pela chave.

3. **Resolver marcadores** — `{{INPUT:KEY}}` (perguntado uma vez, em cache) e `{{ENV:KEY}}` (valor do ambiente, incluindo uma
  string explicitamente vazia, ou fallback perguntado do `.env`) são substituídos (veja [Marcadores de
  manifesto](#marcadores-de-manifesto))

4. **Rodar scripts de dependência** — todo script `[deps] require = [...]` roda antes da inicialização do MCP (veja
  [Dependências](#dependências-deps))

5. **Injetar a tag** como nome do papel (o nome do agente vira o `name` do papel)
6. **Mesclar** o manifesto na configuração e iniciar a sessão

Se um manifesto precisar de um valor ausente, a resolução pode perguntar no stderr antes de a sessão começar. Forneça as credenciais
antes de automatizar agentes ACP e execuções de tap; não espere que o stdin deles esteja disponível para digitar credenciais.

### De dentro de uma sessão — a ferramenta de orquestração `tap`

Dentro de uma sessão em execução, o modelo pode passar uma tarefa a outro agente usando a ferramenta `tap` do servidor embutido `orchestration`.
O runtime associa o prompt a um agente. O modelo também pode nomear um com `role`, o nome de um agente. Um agente pode iniciar cópias de si mesmo assim (`role` igual ao próprio nome, ou sem `role` quando não alcança nenhum outro agente), e `readonly: true` inicia uma cópia somente leitura.

O agente iniciado sabe que responde a outro agente, porque o octomind acrescenta uma seção `<delegated_run>` ao prompt de sistema
dele. Ninguém pode responder a ele no meio da execução, então ele não pergunta: faz a leitura mais razoável do pedido, termina
e declara suas suposições. Um passo reservado ao “sim” explícito do usuário (excluir, implantar, enviar, publicar, pagar) fica
sem fazer, a menos que o pedido nomeie esse passo exato, e a mensagem final o informa. A mensagem final começa pelo
resultado. Um pedido, portanto, leva a tarefa, as evidências e os critérios de aceitação, sem precisar de linhas como “não pergunte” ou
“devolva o resultado completo”. Execuções com pipe e JSONL, etapas de workflow incluídas, recebem as mesmas regras numa
seção `<autonomy>`.

Estes são objetos de argumentos JSON para chamadas MCP separadas:

```json
{"action": "run", "prompt": "Summarize the project instructions", "workdir": "/tmp"}
```

```json
{"action": "list"}
```

Use o `id` real retornado por `run` no lugar do ID ilustrativo abaixo:

```json
{"action": "stop", "session": "tap-my-agents-red-door"}
```

Depois que uma execução parar ou terminar, retome-a dentro da mesma sessão pai:

```json
{"action": "run", "session": "tap-my-agents-red-door", "prompt": "Summarize your conclusions"}
```

`model` sobrescreve opcionalmente o modelo do filho sem mudar o papel. Quando omitido, uma execução nova usa o modelo configurado e uma retomada mantém o modelo salvo.

`effort` sobrescreve opcionalmente o esforço de raciocínio do filho (`none`, `low`, `medium`, `high`, `xhigh` ou `max`). Quando omitido, uma execução nova usa o nível configurado do papel e uma retomada mantém o nível com que começou.

`workdir` usa o diretório da sessão pai por padrão. A retomada reutiliza o papel e o workdir originais e rejeita um
job já em execução. Os jobs são acompanhados na sessão pai, então `list` é uma lista de execuções, não o catálogo de papéis instalados.

Para ativar capacidades que correspondam a uma intenção na sessão atual, use a ação adicional de `capability`:

```json
{"action": "capability", "prompt": "Search the codebase for authentication handlers"}
```

Cada `run` retorna um id de execução no formato `tap-<role-with-dashes>-<word>-<word>` (por exemplo,
`tap-my-agents-red-door` para `my-agents`). Nunca há duas execuções com o mesmo par de palavras, e execuções vizinhas não
compartilham nenhuma palavra. Use esse id para `stop` uma execução ou retomá-la (passe-o como `session` num `run` seguinte).

Sem `role`, o `run` [compara o pedido](../usage/07-mcp-tools.pt-br.md#associação-de-agentes) primeiro com os cabeçalhos de agentes
alcançáveis, depois com uma mistura de cabeçalhos e metadados de skills próprias em todo o catálogo. Só um agente alcançável
pode vencer. O julgamento de um plugin não pode sobrepor o pontuador. Se nenhuma das passagens encontrar correspondência, o `run` não inicia nada e retorna
um erro que começa com `No agent was matched to this task.`, com os cabeçalhos alcançáveis mais próximos. Um `role` alcançável
nomeado explicitamente pula a associação. A associação precisa do modelo de embedding local. As execuções sempre rodam em
segundo plano; a resposta chega como mensagem de usuário no próximo turno. Veja [Ferramentas MCP —
`tap`](../usage/07-mcp-tools.pt-br.md#ferramenta-tap-rodar-agentes-de-taps) para o schema completo.

## Perguntas comuns

| Sintoma | O que verificar |
|---------|---------------|
| O clone do GitHub falha | O tap `user/repo` corresponde a `user/octomind-repo`; verifique esse repositório e suas credenciais do Git. |
| Edições locais não aparecem | Os symlinks são ao vivo, mas um cache de manifesto recente tem precedência. Verifique o arquivo em cache da tag. |
| Um agente removido ainda resolve | Remover um tap não apaga os manifestos em cache. |
| A descoberta falha nos metadados | Adicione comentários de cabeçalho `# Title:` e `# Description:` não vazios antes da primeira tabela TOML. |
| A execução em segundo plano espera antes da inicialização | Preencha os valores INPUT e ENV de forma interativa antes de usar o ACP. |
| Uma capacidade está indisponível | Verifique o arquivo de provedor selecionado, o nome/prefixo exato e o filtro de domínio em execução. |
| Uma sobrescrita de modelo parece ignorada | O nome de modelo explícito de um papel e a sobrescrita em execução têm prioridade sobre `[taps]`. |

Para experimentos curtos com cache, use isto em `config/config.toml`:

```toml
[registry]
cache_ttl_hours = 0
```

Um arquivo existente ainda é retornado antes da atualização em segundo plano. Para forçar uma leitura síncrona de um
manifesto editado localmente, remova só a cópia em cache dele:

```bash
# macOS/Linux default; set OCTOMIND_DATA_DIR here if you use another data root.
rm -f "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}"/agents/developer.*.toml
octomind run developer
```

## Armazenamento

Todos os caminhos abaixo são relativos à raiz de dados: `OCTOMIND_DATA_DIR` quando definido, senão `~/.local/share/octomind` no
macOS/Linux ou `%LOCALAPPDATA%/octomind` no Windows. Os registros de taps ficam em `taps.toml`; `[taps]` em
`config/config.toml` guarda sobrescritas de modelo, não a lista de fontes do registro. Os taps ficam em `taps/`. Um tap chamado `user/repo`
fica em `taps/<user>/octomind-<repo>/` — o primeiro segmento do caminho é o nome do usuário, e todo diretório de repositório recebe o prefixo
`octomind-`:

```text
taps/
  myorg/
    octomind-my-agents/   # git clone or symlink (tap myorg/my-agents)
  muvon/
    octomind-tap/         # built-in default (muvon/tap)
```

Taps do GitHub são clonados de `github.com/<user>/octomind-<repo>` (note o prefixo `octomind-` no nome do repositório) e são sincronizados
durante o carregamento completo dos taps, no máximo a cada 15 minutos e na hora na primeira execução de uma versão nova do octomind. A
descoberta no caminho crítico usa os dados de tap já locais, sem sincronizar. Taps locais são symlinks ao vivo, mas a resolução de agentes ainda usa o
cache separado de manifestos abaixo. O `muvon/tap` padrão é clonado automaticamente no primeiro uso.

O clone de um tap do GitHub é um espelho somente leitura: cada sincronização o redefine para o branch padrão de origem (o tap embutido: para `[registry] ref`), descartando edições locais,
commits locais e arquivos novos nele. Se uma sincronização do tap embutido falhar, o Octomind imprime uma linha no stderr (`Could not update tap …; the previous checkout is still in use`) e tenta de novo na próxima inicialização. Para personalizar agentes, use um tap local ou faça push para o repositório do tap.

A sincronização roda em segundo plano. Um nome de agente que o clone ainda não tenha espera a sincronização que essa execução
iniciou, por até 30 segundos, e é então procurado de novo; assim, um agente publicado desde a última sincronização resolve na
primeira tentativa.

### Cache de manifestos

Os manifestos de agentes buscados ficam em cache separado dos repositórios dos taps, em:

```text
agents/<tag>.<source>.toml
```

O `:` de uma tag de variante é escrito como `_`, então `acme:reviewer` fica em cache como `agents/acme_reviewer.<source>.toml`. `<source>` é o tap de onde veio o manifesto; para o tap embutido, ele também contém o `[registry] ref`, com caracteres que não sejam letras, dígitos, `-` e `.` escritos como `_`. Um manifesto em cache de outro tap ou ref é um arquivo diferente, então mudar `[registry] tap` ou `ref` nunca serve um antigo.

A vida do cache é controlada por `[registry] cache_ttl_hours` na configuração (padrão `24`):

```toml
# In config.toml
[registry]
cache_ttl_hours = 24
```

Quando um manifesto em cache está **recente**, é usado direto. Quando está **vencido mas presente**, a cópia em cache é retornada
na hora e atualizada em segundo plano — então uma edição pode ficar oculta até o vencimento e uma atualização em segundo plano
bem-sucedida. Mudar a prioridade dos taps ou remover um tap não invalida esse cache indexado por tag. Quando não há cache, o
manifesto é buscado de forma síncrona nos taps (o primeiro tem precedência) e gravado no cache.

As respostas persistidas de `{{INPUT:KEY}}` ficam ao lado do cache, em `inputs.toml` na raiz de dados.

> Uma tag `<name>@version` é aceita (o trecho `@version` é interpretado), mas hoje não é usada — a fixação de versão
> ainda não é aplicada.

## Veja também

- [Gerenciamento de taps](../../src/agent/taps.rs), [scaffolding](../../src/agent/tap_scaffold.rs) e [resolução
  de manifestos](../../src/agent/resolver.rs).

- [Leitura do registro e das capacidades](../../src/agent/registry.rs), [substituição de inputs](../../src/agent/inputs.rs),
  [scripts de dependência](../../src/agent/deps.rs) e [ferramenta tap](../../src/mcp/orchestration/tap.rs).

- [Ferramentas MCP](../usage/07-mcp-tools.pt-br.md) — argumentos das ferramentas tap, runtime e de agente.
- [Skills](../usage/15-skills.pt-br.md) — regras de escrita e ativação de skills.
- [Workflows](../usage/09-workflows.pt-br.md) — arquivos de workflow de tap e execução pela CLI.
- [Referência de configuração](../reference/03-config-reference.pt-br.md) — configurações de papel e modelo.
- [Protocolo ACP](02-acp-protocol.pt-br.md) — protocolo usado pelas execuções de tap, dentro do processo da sessão ou pelo stdio de um filho.
