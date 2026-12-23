# Monte, a partir do código, um mapa de uma base de código desconhecida

Construa, a partir do próprio código, um mapa de uma base de código desconhecida, dos pontos de entrada e da posse de estado até os testes e um caminho de execução.

## O problema

Você entra numa equipe com um repositório legado e precisa fazer uma mudança antes de entender como as peças se encaixam. O
README descreve o produto, mas não diz por onde as requisições entram, que código é dono do estado nem que testes
importam. Use uma conversa persistente para ir da árvore de arquivos a um caminho de execução concreto, separando a evidência do código
dos palpites.

## O que você vai configurar

- [Instruções do projeto e variáveis de template](../usage/03-configuration.pt-br.md) em `AGENTS.md`.
- [Inspeção de variáveis](../reference/01-cli-reference.pt-br.md) com `octomind vars`.
- [Um papel personalizado](../usage/06-roles.pt-br.md) com uma [ferramenta local de leitura de arquivos](../usage/17-local-tools.pt-br.md).
- [Inspeção de contexto e modelo](../reference/02-session-commands.pt-br.md) com `/context` e `/info`.
- [Uma sessão nomeada](../usage/05-sessions.pt-br.md) que você pode retomar durante a integração.

## Pré-requisitos

Use Bash no macOS ou Linux, na raiz do repositório que você quer entender. O repositório precisa já ter
arquivos de código rastreados e um `README.md`. Confira as ferramentas e o login:

```bash
octomind --version
octomind login
git --version
bash --version
command -v cat chmod
```

Confirme o checkout e o README antes de começar. `git ls-files` deve imprimir caminhos de código:

```bash
git status --short
git ls-files
test -s README.md
```

Você precisa de permissão para enviar o conteúdo deste repositório ao provedor configurado. Para uma configuração de provedor local, use
primeiro [Mantenha código privado em sessões com modelos locais](18-private-code-with-local-models.pt-br.md). O passo a passo a seguir usa
a sua configuração e as suas credenciais existentes do Octomind.

## Passos

### 1. Inspecione o contexto que o Octomind consegue coletar

Rode os comandos de variáveis na raiz do repositório. `{{README}}` vem do `README.md` do diretório de trabalho.
`{{GIT_TREE}}` é montada a partir da lista de arquivos rastreados do Git; não inclui arquivos de código não rastreados nem o conteúdo deles.

A visão expandida deve conter o texto do seu README e caminhos rastreados reconhecíveis. Resolva um diretório errado ou um README
vazio antes de continuar.

```bash
octomind vars
octomind vars --expand
```

### 2. Salve as instruções de integração

Salve este bloco em `<repository-root>/AGENTS.md`. Se o arquivo já existir, acrescente o bloco no editor preservando
as instruções da equipe. Salve-o antes de abrir a sessão nova.

O Octomind carrega `AGENTS.md` como uma mensagem de instruções no início da sessão e expande as variáveis. Manter o objetivo e
as regras de evidência aqui evita repeti-los em cada pergunta. Essas instruções orientam o modelo; não impõem um
limite de permissão no sistema de arquivos.

```markdown
Onboarding instructions:

Explain this repository to a developer who has not worked on it before.
Do not edit files or run builds, tests, migrations, or deployment commands.
Use read_project_file to inspect tracked text files when you need source evidence.
Cite the path and line number for implementation claims.
Separate README claims, source observations, and unverified behavior.
If you cannot establish a fact, say what file or runtime check would settle it.
Explain unfamiliar project terms when you first use them.

Tracked project files:
{{GIT_TREE}}

Project overview:
{{README}}
```

### 3. Dê ao papel um jeito de ler o código

Crie `<repository-root>/.agents/tools/read_project_file`. Este invólucro confere que um caminho é rastreado antes de lê-lo
e adiciona números de linha para citações. O único argumento é um caminho relativo à raiz do projeto.

Use esta ferramenta para texto de código. Um arquivo gerado enorme ou binário não é contexto útil de integração. O invólucro é um
leitor prático, não um sandbox de segurança; symlinks rastreados podem apontar para outro lugar.

```bash
mkdir -p .agents/tools
cat > .agents/tools/read_project_file <<'EOF'
#!/usr/bin/env bash
# @description Read a tracked text file with line numbers to support repository explanations.
# @param *path string Path of a tracked text file relative to the repository root.

set -euo pipefail
path="${OCTOMIND_PARAM_PATH:?path is required}"
git ls-files --error-unmatch -- "$path" >/dev/null
cat -n "$OCTOMIND_WORKDIR/$path"
EOF
chmod +x .agents/tools/read_project_file
```

### 4. Salve um papel para explicações baseadas em evidências

Localize o diretório de configuração ativo. Este comando trata tanto o diretório de dados padrão quanto um
`OCTOMIND_CONFIG_PATH` explícito. Rode-o no shell que você vai usar nos comandos restantes:

```bash
tutorial_config_file="${OCTOMIND_CONFIG_PATH:-${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config/config.toml}"
tutorial_config_dir="$(dirname "$tutorial_config_file")"
printf '%s\n' "$tutorial_config_dir/onboarding.toml"
```

Salve a declaração completa de papel a seguir no caminho `onboarding.toml` impresso. Use um arquivo novo; se já tiver
um com esse nome, escolha outro nome `.toml` livre no mesmo diretório. O Octomind mescla esses arquivos com a
configuração principal. A referência `core` usa um servidor embutido distribuído e mantém ativo o caminho da lista de ferramentas MCP para a descoberta.

```toml
[[roles]]
name = "onboarding"
system = """
Help a new teammate understand the current repository.
Read source before explaining implementation details.
Use short explanations and cite file paths with line numbers.
Follow the project onboarding instructions.
"""
welcome = "Ask about one execution path. Working directory: {{CWD}}"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 5. Abra uma sessão nomeada e inspecione o contexto inicial

Valide a configuração mesclada e inicie a sessão. Use um nome novo no primeiro passo a passo:

```bash
octomind config --validate
octomind run onboarding --name legacy-map
```

### 6. Confira o que o agente de fato recebeu

Digite cada comando separadamente. `/info` identifica o papel `onboarding`, o modelo e o nome da sessão. `/context user` deve
conter as instruções expandidas, incluindo o conteúdo do README e a árvore rastreada. `/mcp full` deve conter
`read_project_file` com um argumento string `path` obrigatório.

A exibição do contexto inspeciona mensagens armazenadas. Não lê arquivos novos só porque você pediu para ver o contexto.

```text
/info
/context user
/mcp full
```

### 7. Peça o menor mapa útil do repositório

Comece pela orientação em vez de pedir ao agente que explique cada arquivo. Envie esta mensagem e espere a resposta.
Você quer três caminhos para inspecionar em seguida, com uma distinção clara entre o que o README diz e o que o código prova.

```text
I am new to this repository. From the README and tracked tree, explain its purpose in five sentences.
Then identify three files worth reading first and explain why. Label filename-based guesses as guesses.
Use read_project_file to inspect the most likely entry point before describing how execution begins.
```

### 8. Siga um caminho de execução e desafie a explicação

Envie estas perguntas uma de cada vez, esperando cada resposta. A primeira restringe o escopo; a segunda verifica um ramo
que uma visão geral costuma deixar passar; a terceira liga a explicação aos testes.

O repositório determina as respostas. Não aceite nomes de arquivo inventados nem a afirmação de que os testes passaram quando esta sessão
só leu o código deles.

```text
Choose one common operation shown by the entry point. Read its implementation and follow it to its result.
Explain the callers, state changes, and return value. Cite path:line for every link in the chain.
What happens when that operation receives invalid input? Read the relevant branch before answering.
Which tracked tests cover this operation? Read their assertions and distinguish coverage from a passing test run.
```

### 9. Salve o ponto de parada e retome-o

Peça na conversa um resumo de passagem compacto e saia. Espere o resumo antes de digitar `/exit`:

```text
Summarize the execution path we established, the source files we read, and three unresolved questions.
Suggest the next file to read. Do not modify files or execute tests.
/exit
```

Retome a partir da mesma raiz do repositório. Omitir o papel na retomada preserva o papel salvo da sessão:

```bash
octomind run --resume legacy-map
```

## Verifique se funciona

Na sessão retomada, inspecione a identidade dela e os resultados de ferramenta registrados:

```text
/info
/context tool
```

Procure a sessão `legacy-map`, o papel `onboarding` e os resultados de leitura de arquivos da conversa anterior. Faça uma pergunta de
acompanhamento sobre o caminho escolhido; o resumo de passagem existente deve continuar disponível na conversa. Confira uma linha citada
contra o arquivo real no editor antes de usar a explicação para fazer uma mudança.

## Variações

- **Outro subsistema.** Inicie `octomind run onboarding --name billing-map` e foque numa operação diferente. Um nome
  já em uso retoma aquela conversa em vez de começar uma em branco.
- **Contexto inicial mais curto.** Mantenha o README em `AGENTS.md` e remova `{{GIT_TREE}}` quando a árvore rastreada for grande
  demais. Informe um pequeno conjunto de caminhos relevantes na primeira pergunta.
- **Voltar a um trabalho recente.** Use `octomind run --resume-recent` no mesmo diretório de trabalho, ou
  `octomind run --resume` sem argumento para o seletor interativo.

## Solução de problemas

**A árvore está vazia ou falta um arquivo.** `{{GIT_TREE}}` usa `git ls-files`. Confira se você está no checkout certo
e se o arquivo está rastreado. Um arquivo não rastreado precisa ser informado à parte; o leitor também exige caminhos rastreados.

**Instruções novas não aparecem.** Salve `AGENTS.md` na raiz do diretório de trabalho da sessão e inicie uma sessão nomeada nova.
Não presuma que editar o arquivo reescreve uma conversa existente. Use `/context user` para verificar o texto carregado.

**O agente não consegue ler o código.** Inspecione `/mcp full`, confira o bit de execução do invólucro e confirme que o papel
`onboarding` ainda referencia o servidor `core` distribuído. Uma chamada de ferramenta ausente é diferente de uma que falhou porque
o caminho pedido não é rastreado.

**A explicação soa segura, mas sem evidência.** Peça ao agente que leia o arquivo citado e transcreva as linhas
relevantes. Um README descreve o comportamento pretendido, e o corpo de um teste descreve uma asserção; nenhum prova um resultado
atual de runtime. Mantenha conclusões sem suporte nas perguntas em aberto do resumo de passagem.

## Veja também

- [Configuração](../usage/03-configuration.pt-br.md)
- [Referência da CLI](../reference/01-cli-reference.pt-br.md)
- [Papéis](../usage/06-roles.pt-br.md)
- [Ferramentas locais](../usage/17-local-tools.pt-br.md)
- [Comandos de sessão](../reference/02-session-commands.pt-br.md)
- [Sessões](../usage/05-sessions.pt-br.md)
