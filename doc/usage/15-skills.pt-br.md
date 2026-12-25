# Skills de agente: skills com ativação automática e validadores

Use skills para carregar instruções reutilizáveis e recursos de apoio numa sessão de agente do Octomind, com regras de ativação
e validadores opcionais. Este guia cobre o uso de skills e a escrita dos metadados.

## Primeiros passos

Crie uma skill de projeto na raiz do projeto e comece uma sessão nova para que o conjunto de ativação automática a inclua:

```bash
mkdir -p .agents/skills/project-review
cat > .agents/skills/project-review/SKILL.md <<'EOF'
---
name: project-review
description: Review project changes with explicit evidence and validation limits.
domains: developer
rules:
  - content(review)
---
Report each finding with its file path, the observed behavior, and the smallest correction.
Separate source inspection from checks you actually ran. Do not claim a test passed without its result.
EOF
octomind run developer
```

Ative-a à mão ou envie um pedido novo, como `Review the current changes and report concrete findings.`:

```text
/skill
/skill project-review
```

Digitar `/skill project-review` de novo a desliga. Os `domains:` e `rules:` dessa skill de projeto não restringem a
ativação manual. Use uma referência qualificada `namespace/name` para carregar instruções da skill de tap de outro agente.

## Como as skills funcionam

Uma skill é um diretório com um arquivo `SKILL.md` (metadados no frontmatter + corpo de instruções). Quando ativada, o
corpo de instruções é injetado no contexto da sessão, dando à IA conhecimento específico de domínio.

> Novo nos taps? Skills costumam ser distribuídas por taps. Veja [Sistema de taps](../integration/04-tap-system.pt-br.md) para saber como
> adicionar um (por exemplo, registre seu tap local com `octomind tap myorg/my-skills ./my-skills`) antes que qualquer skill de tap
> fique disponível.

### Locais das skills

Em nomes simples, o Octomind descobre skills nesta ordem, com deduplicação em que **o primeiro tem precedência**, pelo `name` do frontmatter:

1. **Taps** (prioridade máxima) — `<tap>/agents/<namespace>/skills/<name>/SKILL.md` do namespace da sessão atual
2. **Diretório universal do projeto** — `<workdir>/.agents/skills/<name>/SKILL.md`
3. **Diretório universal global** — `~/.agents/skills/<name>/SKILL.md`
4. **Plugins de agente** — skills sob as raízes de plugins descobertas (`plugins/<plugin>/skills/<name>/SKILL.md`)
5. **Skills que um plugin registra** — por exemplo, skills que o plugin Besydr gera a partir de sessões anteriores; sempre com a menor prioridade

Quando o Octomind inicia, ele move as skills que ainda estiverem em `~/.config/agents/skills/` para `~/.agents/skills/`, deixando na pasta antiga qualquer skill cujo nome já exista ali e registrando o conflito em log.

Para dar uma especialidade a um agente, adicione uma skill, não um agente novo; uma variante é a exceção (veja [Skill ou variante](../integration/04-tap-system.pt-br.md#skill-ou-variante)).
Um namespace é um diretório `agents/<namespace>/` de um tap. O agente base dele tem a tag `<namespace>` e as variantes
têm `<namespace>:<variant>`; veja [Sistema de taps](../integration/04-tap-system.pt-br.md#estrutura-de-um-tap). Listas manuais mostram skills
de tap de todos os namespaces de agentes instalados. Use um nome simples para uma skill do namespace atual e
`namespace/name` para uma de outro. Um carregamento entre namespaces injeta só as instruções: não
ativa as capacidades da skill, não expõe recursos empacotados nem roda o validador dela. Rode ou delegue ao dono
se a tarefa exigir as ferramentas dele. Carregamentos entre namespaces são limpos ao trocar de namespace. O diretório
`<tap>/skills/` legado de nível superior não é pesquisado; mova essas skills para o namespace dono e remova `domains:`.

Um pacote de skills em qualquer diretório universal funciona sem tap. Skills de plugin suportam listagem e carregamento manual/por ambiente,
mas a ativação automática hoje procura só em taps, diretórios universais e nas skills que um plugin registra.
[Skills over MCP](07-mcp-tools.pt-br.md#skill--gerenciamento-de-skills-de-taps) são descobertas à parte pela ferramenta `skill`
e exigem aprovação interativa para carregar. A posse por namespace de tap não se aplica a skills locais, de plugin ou MCP.

## Configuração

O template distribuído tem esta seção `[skills]`. Todo campo, exceto `activation_advice`, é obrigatório. Edite a seção
existente em vez de substituir sua configuração por um trecho parcial:

```toml
[skills]
auto_activation = true       # enable/disable auto-activation via declarative rules
activation_advice = true     # suggest relevant skills when none activated and the model can use the skill tool
auto_validation = false      # enable/disable auto-validation via validate scripts (default: false)
activation_timeout = 3       # reserved (rules are in-process, no timeout needed)
validation_timeout = 60      # seconds per script; 0 uses a one-hour timeout
max_retries = 3              # per-skill failure cap; 0 disables the cap
```

## Ativar skills

**1. Variável de ambiente** — pré-carregue skills no início da sessão:
```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

**2. Ativação automática** — `rules:` declarativas no frontmatter correspondem ao contexto do projeto e da mensagem (por exemplo,
`Cargo.toml` existe e o usuário menciona Rust). Numa skill de tap, o diretório dono restringe essas regras ao
namespace dele. Uma skill de projeto ou global precisa de uma entrada `domains:` correspondente ou `"*"` para entrar no conjunto de ativação
automática. A ativação automática por entrada do usuário pula skills já ativas; o caminho de intenção de capacidade do runtime
também pode avaliar regras de skill.

**3. Manual** — com o comando `/skill` ou a ferramenta MCP `skill`:
```text
/skill project-review
```

Na ferramenta MCP `skill` voltada à IA, use este objeto de argumentos para ativação manual:

```json
{"action":"use","name":"project-review"}
```

**4. Etapa de workflow** — defina `skills = ["spec-authoring"]` numa etapa com `role = "developer"` para pré-carregar a
skill de tap daquele namespace. Uma etapa de workflow não pode carregar uma skill de tap de outro namespace.

### Estrutura do diretório de skill

```text
<name>/
  SKILL.md      # Required: metadata (frontmatter) + instructions (body)
  validate      # Optional: validation script (exit 0 = valid, stderr = error)
  scripts/      # Optional: executable scripts the skill references
  references/   # Optional: supplementary documentation
  assets/       # Optional: templates, config files, resources
```

Quando uma skill é ativada, os arquivos imediatos em `scripts/`, `references/` e `assets/` (não os aninhados) são
listados (com caminhos absolutos) numa seção `## Skill Resources` anexada ao bloco de skill injetado, para que a IA possa
abri-los sob demanda via `shell`/`view`.

## Formato do SKILL.md

### Frontmatter

Este exemplo é para uma skill no diretório `.agents/skills/` do projeto ou global. Omita `domains:` em skills de tap.

```yaml
---
name: project-rust
description: "Rust conventions, idiomatic patterns, and cargo tooling. Auto-activates in Rust projects."
license: Apache-2.0
compatibility: "Requires cargo and rustc."
domains: developer
allowed-tools: shell text_edit
rules:
  - file(Cargo.toml)
  - content(rust)
  - content(rust) file(Cargo.toml)
---
```

O parser do Octomind lê exatamente estas chaves: `name`, `description`, `compatibility`, `license`, `allowed-tools`,
`capabilities`, `domains` e `rules`. Qualquer outra chave (inclusive o `title` da especificação AgentSkills) é ignorada em silêncio —
adicioná-la não faz nada. A skill só é carregada se **`name` e `description` estiverem presentes**; se algum faltar,
a skill é ignorada por inteiro.

| Campo | Obrigatório | Descrição |
|-------|----------|-------------|
| `name` | sim | Por convenção, use um nome em minúsculas com hifens. Usado como identificador da skill. Precisa ser igual ao nome do diretório para poder ser ativada pelo nome (`use`/`forget`/ativação automática procuram `skills/<name>/` e verificam se o `name` do frontmatter bate). Skills de tap também exigem essa correspondência para aparecer nas listas de `/skill` e `skill`. |
| `description` | sim | O que a skill faz e quando usá-la. |
| `capabilities` | não | Capacidades a carregar automaticamente quando a skill ativa. Separadas por espaço ou `["git", "memory"]`. |
| `domains` | não | Namespaces da ativação automática de projeto/global: a tag do agente sem o `:<variant>`. Skills de tap ignoram este campo; o diretório dono é que vale. |
| `allowed-tools` | não | Nomes de ferramentas esperadas separados por espaço, não concessões de permissão. Os resultados de list/use da ferramenta MCP `skill` avisam sobre ferramentas ausentes; a lista do comando com barra não mostra esse aviso de compatibilidade. |
| `license` | não | Nome da licença (por exemplo, `Apache-2.0`). |
| `compatibility` | não | Requisitos de ambiente em texto livre (mostrados pela lista de skills MCP). |
| `rules` | não | Regras declarativas de ativação. Cada linha `- ` é um grupo OU; verificações separadas por espaço numa linha são E. Vazio = nenhuma correspondência declarativa. |

O parser é um pequeno leitor de frontmatter por linhas, não um carregador YAML geral. Mantenha os metadados em uma linha; use
valores separados por espaço ou arrays inline em `domains` e `capabilities`. Evite comentários inline nos valores: `domains:
developer # review` incluiria tokens de domínio extras. Chaves desconhecidas são ignoradas; tamanhos de name/description e
convenções de nomes não são validados.

### Corpo

O corpo depois do frontmatter contém as instruções, como no exemplo completo `project-review` acima. Deixe as ações
concretas e coloque material de apoio mais longo em `references/` para o agente ler quando precisar.

## Regras declarativas de ativação

O campo `rules:` no frontmatter do SKILL.md define quando uma skill deve se ativar. As regras são avaliadas no próprio processo (sem
iniciar scripts) a cada mensagem nova do usuário que carregue intenção suficiente (veja [Filtro de ativação](#filtro-de-ativação)
abaixo).

### Lógica

- Cada linha `- ` é um **grupo OU** — se **qualquer** grupo corresponder, a skill é ativada.
- Verificações separadas por espaço numa linha são **E** — **todas** precisam corresponder para o grupo ativar.
- `rules:` vazio ou omitido significa nenhuma correspondência declarativa.

```yaml
rules:
  - content(rust) file(Cargo.toml)
  - content(cargo) bin(cargo)
```

### Tipos de verificação

| Verificação | Sintaxe | Descrição |
|-------|--------|-------------|
| `file` | `file(pattern)` | Arquivo ou glob existe no diretório de trabalho. Exemplo: `file(Cargo.toml)`, `file(*.go)` |
| `content` | `content(word)` | Correspondência de palavra inteira, sem diferenciar maiúsculas, na mensagem do usuário. Exemplo: `content(rust)` corresponde a "rust", não a "thrust" |
| `grep` | `grep(pattern)` ou `grep(pattern, glob)` | Busca no conteúdo de arquivos do diretório de trabalho (respeita o .gitignore). Um glob com `/` corresponde ao caminho a partir do diretório de trabalho; sem ele, corresponde ao nome do arquivo. Exemplo: `grep(fn main)`, `grep(fn main, *.rs)`, `grep(fn main, src/**/*.rs)` |
| `env` | `env(VAR)` ou `env(VAR=val)` | Variável de ambiente definida e não vazia, ou igual a um valor. Exemplo: `env(CI)`, `env(CI=true)` |
| `match` | `match(regex)` | Regex contra o conteúdo da mensagem do usuário. Exemplo: `match(\brust\b)` |
| `bin` | `bin(name)` | Executável encontrável no PATH pelas regras da plataforma. Exemplo: `bin(cargo)`, `bin(node)` |
| `session` | `session(pattern)` | Substring, sem diferenciar maiúsculas, no nome da sessão atual. Exemplo: `session(octomind)` corresponde a "260421-octomind-a1b2" |
| `workdir` | `workdir(pattern)` | Substring, sem diferenciar maiúsculas, no caminho do diretório de trabalho. Exemplo: `workdir(rust)` corresponde a "/home/dev/rust-project" |
| `semantic` | `semantic(phrase)` ou `semantic(phrase, threshold)` | Cosseno de embedding local entre `phrase` e a mensagem do usuário (via `muvon/octomind-embed`). Dispara quando o cosseno ≥ limite (padrão `0.68`). Exemplo: `semantic(deploying to production)` pode corresponder a paráfrases quando a pontuação atinge o limite. |

### Contexto de avaliação

- **`file`**, **`grep`**, **`workdir`** — avaliados contra o diretório de trabalho do projeto.
- **`content`**, **`match`**, **`semantic`** — avaliados contra o texto da mensagem do usuário.
- **`env`** — avaliado contra as variáveis de ambiente.
- **`bin`** — avaliado contra o PATH do sistema.
- **`session`** — avaliado contra o nome da sessão atual.
- Skills já ativas são puladas.

### Filtro de ativação

A ativação automática pula algumas mensagens, para que uma palavra solta não inicie servidores MCP de que você não precisa:

- **Filtro de intenção** — a mensagem do usuário precisa ter **ao menos 8 caracteres não vazios** (depois de remover XML). Respostas
  curtas como `try`, `ok`, `do it` ou `fix bug` nunca disparam ativação automática de skill (ou capacidade).
- **Remoção de blocos XML** — blocos `<tag>...</tag>` (conteúdo `<skill>` injetado, feedback `<validation>`, logs colados,
  tags de sistema) são removidos da mensagem antes de qualquer avaliação `content`/`match`/`semantic`, para que o contexto injetado
  não cause falsos positivos.
- **Abstenção semântica em empate** — quando todo grupo de regras correspondente contém um `semantic(...)`, ele precisa vencer por uma margem
  de **0.05** de cosseno sobre o próximo melhor candidato semântico do conjunto de ativação; se duas skills quase empatam,
  **nenhuma** ativa. Um grupo que corresponde sem verificação semântica ignora essa margem; adicionar `file(...)` a
  um grupo semântico não a ignora. Verificações `semantic` avaliam como `false` quando o modelo de embedding não está pronto.

### Escopo por domínio

Skills de projeto e globais usam `domains:` para limitar quais namespaces avaliam as regras:

```yaml
domains: developer devops
```

- A correspondência usa o namespace da tag do papel: `developer` e `developer:acme` correspondem a
  `domains: developer`. `domains: "*"` corresponde a qualquer namespace.
- Omitir `domains:` deixa uma skill de projeto ou global fora do conjunto de ativação automática, mas não
  impede a ativação manual nem o pré-carregamento explícito.
- Skills de tap derivam o escopo de ativação automática e pré-carregamento de `agents/<namespace>/skills/`. Um campo `domains:`
  numa skill de tap não muda esse escopo. Referências qualificadas entre namespaces são só para carregamento manual.

## Variável de ambiente: OCTOMIND_SKILLS

Pré-carregue skills no início da sessão. Os valores são nomes exatos de skills separados por vírgula:

```bash
export OCTOMIND_SKILLS=project-review
octomind run developer
```

- As skills são carregadas na inicialização e marcadas como carregadas por ambiente; uma compressão `/done` bem-sucedida omite os blocos injetados delas,
  enquanto a compressão automática preserva os blocos de skills ativas
- Regras declarativas não são avaliadas para skills carregadas por ambiente
- Use nomes simples. Em skills de tap, só o namespace atual é elegível. Fontes de projeto, globais e outras que não são de tap
  mantêm a precedência usual.
- Nomes desconhecidos são pulados com um aviso
- Nenhuma busca por alias, substring, glob ou semântica é aplicada a `OCTOMIND_SKILLS`
- Skills já ativas não são reinjetadas

## Script validate

Um script executável opcional chamado `validate` no diretório da própria skill (`<tap>/agents/<namespace>/skills/<name>/validate` numa skill de tap) verifica a resposta do assistente. A validação automática
hoje pesquisa só diretórios de tap: um validador num diretório universal ou plugin não é executado por esse caminho,
e um carregamento manual entre namespaces não registra um validador. Ative `[skills].auto_validation` para usá-lo.

**Protocolo:**

- Roda só na mensagem final do assistente (fim do turno)
- No Unix o script precisa ser executável; o Windows roteia scripts pelo Git Bash
- `argv[1]` = `"assistant"` (sempre — o script recebe a resposta do assistente)
- `stdin` = o conteúdo da mensagem do assistente
- Roda no diretório de trabalho do projeto
- **exit 0** = a saída é válida (também zera o contador de tentativas da skill)
- **falha (nova tentativa + feedback ao LLM)** exige **código de saída diferente de zero E saída capturada não vazia**. A saída capturada é
  o stderr, ou o stdout quando o stderr está vazio. Um código de saída diferente de zero sem nada no stderr/stdout **não gera feedback**
  e **não** incrementa o contador — então não escreva um `exit 1` silencioso esperando que o modelo seja corrigido.

Por exemplo, copie a skill `project-review` de antes para o namespace `developer` de um tap local e adicione este validador. Ele verifica se a resposta declara os
limites de validação e emite feedback acionável na falha:

```bash
mkdir -p my-skills/agents/developer/skills/project-review
sed '/^domains:/d' .agents/skills/project-review/SKILL.md > my-skills/agents/developer/skills/project-review/SKILL.md
cat > my-skills/agents/developer/skills/project-review/validate <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
if grep -qi 'validation' ; then
  exit 0
fi
printf '%s\n' 'Include a validation statement saying what you inspected or ran.' >&2
exit 1
EOF
chmod +x my-skills/agents/developer/skills/project-review/validate
octomind tap myorg/my-skills ./my-skills
```

Ative a validação na configuração existente e comece uma sessão nova:

```toml
[skills]
auto_validation = true
```

```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

O modelo ganha outro turno para corrigir o problema. As tentativas são limitadas por `max_retries` na configuração `[skills]`.

## Carregamento automático de capacidades

Quando uma skill declara nomes de capacidades dos seus taps instalados, por exemplo:

```yaml
capabilities: git memory
```

A ativação então:

1. Resolve as capacidades nomeadas e os arquivos de provedor escolhidos nos taps.
2. Pula capacidades com variáveis de ambiente obrigatórias ausentes, ainda ativando o corpo da skill.
3. Roda os scripts de instalação de uma capacidade que traz um comando em vez de um servidor, como o `capability enable` faz.
   Se falharem, a skill ativa sem essa capacidade e o resultado informa isso.
4. Ativa os servidores de apoio só com as ferramentas que cada capacidade permite e registra os servidores carregados pela skill para
   liberação posterior. Um servidor que duas capacidades compartilham mantém as ferramentas que expõe e acrescenta as que a seguinte permite.
5. Num servidor que o papel já roda, disponibiliza as ferramentas que a capacidade concede enquanto a skill está ativa, mesmo
   quando a lista de ferramentas do papel as esconde. Um papel cujo manifesto concede pares exatos `server:tool` não recebe nada a mais.

Esquecer uma skill decrementa essas referências a servidores e remove as ferramentas que ela concedeu em servidores do papel, exceto as que
outra capacidade ou skill ativa ainda concede. Um servidor compartilhado é desativado/removido quando a última referência rastreada é
liberada. Isso é separado do LRU do modo direto da ferramenta capability e não roda o filtro de domínio dela. Skills de plugin também podem
carregar os servidores do `mcp.json` do plugin.

Para capacidades `memory`/`codesearch` instaladas com estes arquivos de provedor, sobrescreva o provedor na configuração:

```toml
[capabilities]
memory = "octobrain"
codesearch = "octocode"
```

Para metadados de capacidade, roteamento semântico, referências qualificadas por tap e `OCTOMIND_CAPABILITIES`, veja [Eficiência de
tokens](16-token-efficiency.pt-br.md).

## Comando /skill

Liste ou alterne skills de forma interativa durante uma sessão:

| Comando | Efeito |
|---------|--------|
| `/skill` | Lista skills ativas primeiro, depois em ordem alfabética; 15 por página |
| `/skill 2` | Mostra a página dois, se houver |
| `/skill *review*` | Filtra nomes/descrições por um padrão `*` sem diferenciar maiúsculas |
| `/skill *review* 2` | Mostra a página dois da lista filtrada |
| `/skill project-review` | Alterna o nome exato da skill |
| `/skill developer/spec-authoring` | Alterna as instruções daquela skill de tap de fora de `developer` |

```text
/skill
/skill *review*
/skill *review* 2
/skill project-review
```

O autocompletar com Tab sugere nomes simples e referências de tap qualificadas depois de `/skill `.

### Ferramenta MCP `skill`

A ferramenta `skill` voltada à IA expõe três ações: `list`, `use` e `forget`. A ação `list` aceita os parâmetros opcionais
`pattern` (filtro por substring em name/description), `offset` e `limit` (padrão `20`) para paginação. Passe
um destes objetos de argumentos à ferramenta `skill`:

```json
{"action":"list","pattern":"review","offset":0,"limit":20}
```

```json
{"action":"forget","name":"project-review"}
```

## Checklist de autoria

Não há ferramenta de lint distribuída. Ao escrever uma skill, confira à mão:

- O `SKILL.md` tem frontmatter válido com `name` e `description` (faltar um deles descarta a skill em silêncio).
- O `name` do frontmatter é igual ao nome do diretório da skill (exigido por `use`/`forget`/ativação automática).
- Se você distribuir um script `validate`, torne-o executável (`chmod +x`) — um script não executável não inicia no
  fim do turno.
- Um script `validate` que deva corrigir o modelo precisa sair com código diferente de zero **e** escrever no stderr/stdout; um `exit 1` silencioso
  não gera feedback.

## Perguntas comuns

**Por que minha regra não ativou?** Confira se a skill está num local automático suportado e se o nome bate com o
diretório. Numa skill de tap, confira `agents/<namespace>/skills/` contra o namespace da sessão. Numa skill de projeto ou global,
confira se `domains:` contém o namespace ou `*`. Reinicie depois de adicionar uma skill e envie um pedido com ao menos
oito caracteres não vazios. Use `/skill project-review` para testar o carregamento manual à parte.

**Por que a validação não rodou?** Ela vem desativada e o runner pesquisa só taps. Confira o bit de execução no
Unix. `validation_timeout = 0` significa uma hora na implementação atual, não espera ilimitada. Timeouts e erros de inicialização
são registrados em debug; não geram feedback de correção para o modelo.

```text
/loglevel debug
/skill
Review the current changes and include a validation statement.
/loglevel info
```

**Por que faltam ferramentas depois da ativação?** `allowed-tools` não instala nem autoriza ferramentas. O carregamento de capacidade pode
falhar ou pular variáveis de ambiente obrigatórias ausentes enquanto o corpo da skill ainda ativa. Inspecione o resultado de list/use da
ferramenta `skill` voltada à IA e a configuração de capacidades instalada.

## Referência do código

| Área | Código |
|---------|--------|
| Metadados, descoberta e ações da ferramenta | [src/mcp/runtime/skill.rs](../../src/mcp/runtime/skill.rs) |
| Ativação, carga por ambiente e validadores | [src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) |
| Comando com barra | [src/session/chat/session/commands/skill.rs](../../src/session/chat/session/commands/skill.rs) |
| Padrões e configuração | [config-templates/default.toml](../../config-templates/default.toml), [src/config/mod.rs](../../src/config/mod.rs) |
| Fronteira de compressão | [src/session/chat/conversation_compression/mod.rs](../../src/session/chat/conversation_compression/mod.rs) |

## Veja também

- [Sistema de taps](../integration/04-tap-system.pt-br.md)
- [Ferramentas MCP](07-mcp-tools.pt-br.md)
- [Aprendizado entre sessões](13-learning.pt-br.md)
- [Eficiência de tokens](16-token-efficiency.pt-br.md)
- [Referência de configuração](../reference/03-config-reference.pt-br.md)
