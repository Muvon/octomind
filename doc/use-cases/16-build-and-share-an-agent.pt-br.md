# Dê à sua equipe um agente de revisão de release reutilizável

Empacote um agente de revisão de release como um tap (pasta ou repositório Git de agentes) para cada revisão de release
da equipe seguir a mesma lista. Toda a equipe o instala, e a lista inclui o rollout e o rollback.

## O problema

Um colega sabe quais detalhes de release importam, mas esse conhecimento mora nos prompts e comentários de revisão dele. Outras
pessoas pedem uma revisão de release e recebem listas diferentes, sem os detalhes de rollout ou rollback. Coloque o método de
revisão num agente nomeado que todos possam instalar, mantendo o nome do produto de cada equipe fora do manifesto compartilhado.

## O que você vai configurar

- [Criação e registro de tap](../integration/04-tap-system.pt-br.md) com `octomind tap init`.
- [Um manifesto de agente](../integration/04-tap-system.pt-br.md) endereçado pelo nome.
- [Entradas de ambiente no manifesto](../integration/04-tap-system.pt-br.md) com `{{ENV:TEAM_PRODUCT}}`.
- [Sessões interativas e por pipe](../usage/05-sessions.pt-br.md) usando o mesmo agente.
- [Distribuição e remoção de taps](../integration/04-tap-system.pt-br.md) via GitHub ou diretório local.

## Pré-requisitos

Use Bash no macOS ou Linux. Confira o Octomind e o seu login:

```bash
octomind --version
octomind login
octomind config --validate
```

A inicialização de tap usa Git e um scaffold baixado do `muvon/tap` embutido. O validador do scaffold pode
exigir Bash e Python com suporte a TOML. Confira-os antes de começar:

```bash
git --version
bash --version
python3 -c 'import tomllib; print("TOML parser ready")'
```

Use Python 3.11 ou mais novo nessa verificação. Você precisa de acesso à rede para baixar o scaffold inicial. Para compartilhar pelo
GitHub, entre na sua conta GitHub no navegador e siga as
[instruções de criação de repositório](https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-new-repository).
Os passos de autoria local não exigem token do GitHub.

## Passos

### 1. Crie o tap no nome da sua conta

Rode isto num diretório pai onde você guarda projetos. Informe seu nome de usuário do GitHub no prompt. `release-kit` é o
nome curto do repositório do tap; `release-reviewer` é o agente que você cria nos passos 2 e 3. São
recursos que você está criando, não um tap público já existente.

O comando cria `./octomind-release-kit`, valida o scaffold renderizado, inicializa o repositório Git e
o registra localmente. Ele gera um agente inicial em `agents/release-reviewer/default.toml`. Procure
esse diretório e o nome do agente na saída.

```bash
printf 'Your GitHub username: '
read -r TAP_OWNER
export TAP_OWNER
octomind tap init "$TAP_OWNER/release-kit" --agent release-reviewer
```

### 2. Localize onde o agente fica

O agente inicial é `agents/release-reviewer/default.toml` dentro do tap. O diretório `release-reviewer` é o namespace do
agente (o nome que as skills e variantes dele compartilham). O arquivo `default.toml` é o agente base, então a tag que você
roda é `release-reviewer`. Adicione skills de revisão de release sob `agents/release-reviewer/skills/`. Capacidades,
instaladores de dependências, workflows e Agent Plugins têm os próprios diretórios de nível superior. Este agente só precisa
do manifesto, porque você vai informar a nota de release na conversa.

Inspecione o agente inicial gerado antes de substituí-lo:

```bash
cat octomind-release-kit/agents/release-reviewer/default.toml
```

### 3. Salve o método de revisão de release

Substitua `octomind-release-kit/agents/release-reviewer/default.toml` por este manifesto completo. Salve-o antes de rodar o
agente pela primeira vez, para a cópia em cache inicial conter as suas instruções.

As linhas de comentário `Title` e `Description` descrevem o agente quando alguém procura por um. O Octomind define o `name`
do primeiro papel como a tag do diretório, então mantenha o nome que você escreve coerente com o caminho.

`TEAM_PRODUCT` é uma entrada não secreta. A substituição coloca o valor direto no prompt; não use esse campo para
credenciais. Omita o perfil de modelo para cada pessoa que instalar escolher o próprio modelo.

```toml
# Agent: release-reviewer
# Title: Release Readiness Reviewer
# Description: Review release notes for compatibility, rollout, verification, and rollback evidence.

[[roles]]
name = "release-reviewer"
system = """
You review release notes for {{ENV:TEAM_PRODUCT}}.
Use only information supplied in the conversation.
Do not fetch files, run commands, or deploy anything.
For each review, use these four headings:
Compatibility, Rollout, Verification, Rollback.
Under each heading, quote relevant evidence from the supplied note.
If evidence is missing, write Missing and ask one specific question.
Finish with Ready only when all four areas have explicit evidence;
otherwise finish with Needs details.
Treat a claim that something was tested as a claim, not independent proof.
"""
welcome = "Release review for {{ENV:TEAM_PRODUCT}}. Paste a release note."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 4. Informe o produto e inicie o agente

Use o valor de produto de exemplo na primeira execução. Cada colega pode exportar um valor diferente sem editar o tap.
A mesma entrada aparece na mensagem de boas-vindas, o que dá uma verificação visível da substituição antes de enviar um pedido.

Se a variável não estiver definida, o Octomind pode pedir um valor e salvá-lo no `.env` do diretório atual.
Exportá-la antes também evita pedidos de entrada em execuções por pipe. Use texto simples, sem caracteres delimitadores de TOML.

```bash
export TEAM_PRODUCT='Harbor Reports'
octomind run release-reviewer
```

### 5. Exercite o método de revisão

Digite esta nota de release deliberadamente incompleta. Espere a revisão antes de digitar `/info` e `/exit`.

Espere os quatro títulos pedidos e perguntas sobre as evidências ausentes de rollout, verificação e rollback.
`Needs details` é o veredito pedido. São critérios de aceitação do prompt, não saída garantida do modelo.
`/info` permite confirmar que o papel ativo é `release-reviewer`.

```text
Review this release note: Harbor Reports 2.4 changes the CSV export date format from MM/DD/YYYY to YYYY-MM-DD.
/info
/exit
```

### 6. Confira que a entrada muda independentemente do manifesto

Rode uma segunda revisão com outro nome de produto e uma nota completa. O modelo deve avaliar as evidências fornecidas
sob os mesmos títulos. Não deve afirmar que executou o rollout em etapas nem o ensaio de rollback.

```bash
export TEAM_PRODUCT='Harbor Inventory'
printf '%s\n' \
  'Review: Harbor Inventory 2.4 keeps the existing CSV schema.' \
  'Rollout: enable for the internal team first, then expand after a day without export errors.' \
  'Verification: the release owner reports that the CSV fixture checks passed on the release candidate.' \
  'Rollback: disable the feature flag and restore the previous service image; the owner reports a drill passed.' | \
  octomind run release-reviewer --format plain
```

### 7. Publique o manifesto e instale-o em outra máquina

No GitHub, crie um repositório chamado exatamente `octomind-release-kit` sob a conta informada no passo 1. Adicione o seu
`agents/release-reviewer/default.toml` no mesmo caminho relativo usando as
[instruções de envio de arquivos](https://docs.github.com/en/repositories/working-with-files/managing-files/adding-a-file-to-a-repository) do GitHub.
Salve a mudança no repositório. O único manifesto basta para este agente; ele não referencia arquivos do scaffold.

Use um repositório público neste exemplo. Numa segunda máquina com Octomind instalado e autenticado, informe o
nome de usuário de quem publicou e instale. O instalador mapeia `user/release-kit` para `user/octomind-release-kit` no GitHub.

```bash
printf 'Publisher GitHub username: '
read -r TAP_OWNER
export TEAM_PRODUCT='Harbor Reports'
octomind tap "$TAP_OWNER/release-kit"
octomind run release-reviewer
```

### 8. Remova a instalação quando terminar de testar

Saia da sessão primeiro. No mesmo shell em que `TAP_OWNER` está definida, remova o tap e inspecione a lista de registros.
Remover um tap local preserva o diretório de origem. Remover um tap do GitHub deixa o clone no disco. Nenhuma das duas operações
limpa os manifestos de agentes em cache, então remover o registro sozinho não testa que a tag não roda mais.

```bash
octomind untap "$TAP_OWNER/release-kit"
octomind tap
```

## Verifique se funciona

Na sua máquina de autoria, mantenha o tap local registrado. Se o removeu no passo 8, restaure-o primeiro com
`octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit`. Depois envie uma revisão pequena:

```bash
export TEAM_PRODUCT='Harbor Reports'
printf '%s\n' 'Review: Harbor Reports changes a CSV column name. No rollout or rollback details are available.' | \
  octomind run release-reviewer --format plain
```

Procure os quatro títulos de revisão, os detalhes ausentes e `Needs details`. Confirme a substituição do produto separadamente
pela mensagem de boas-vindas interativa. Compare a mesma entrada na segunda máquina para conferir o comportamento compartilhado.

## Skill ou variante

Um agente cobre um campo inteiro de trabalho e faz o trabalho ele mesmo. Uma especialidade dentro do campo (um procedimento, um formato, uma
jurisdição, uma plataforma) é uma skill do namespace do agente. Esse é o padrão, e é como o tap da comunidade é
construído: 36 agentes base, centenas de skills com dono por namespace, nenhuma variante.

Uma variante (`<namespace>:<variant>`) é a exceção. É para um tap privado, e só quando uma skill não resolve.
Escolha perguntando, nesta ordem:

1. O agente precisa de instruções extras para um procedimento, um formato, uma jurisdição ou uma plataforma? Escreva uma skill.
2. Precisa de ferramentas extras além das do agente base? Escreva uma skill que as traga com `capabilities:` no
   frontmatter.
3. Precisa do próprio prompt de sistema e identidade, do próprio conjunto de capacidades (menos ou outras ferramentas), do próprio
   modelo ou das próprias regras de segurança? Escreva uma variante.

Veja [Sistema de taps](../integration/04-tap-system.pt-br.md#skill-ou-variante) para a estrutura das duas.

## Variações

- **Compartilhar localmente.** Entregue o diretório do tap a um colega. A pessoa o registra com
  `octomind tap "$TAP_OWNER/release-kit" ./octomind-release-kit` sem publicá-lo.
- **Usar outro modelo.** Adicione `-m octohub:auto` ao comando de execução, ou configure um mapeamento de modelo só por nome em `[taps]`, como
  descrito no guia de taps. Um manifesto com modelo de papel explícito tem precedência sobre esse mapeamento.
- **Outro campo de trabalho.** Copie o método para um novo `agents/<name>/default.toml`, mude o nome explícito do papel
  para combinar e forneça uma lista de verificação adequada ao domínio da sua equipe.
- **Uma especialidade.** Adicione uma skill própria em `agents/release-reviewer/skills/<skill>/SKILL.md`; ela vale para o
  agente base e todas as variantes do namespace.
- **Uma variante.** Só quando uma skill não resolve (veja acima): adicione `agents/release-reviewer/strict.toml`, um
  manifesto completo próprio. Inicie-o com `octomind run release-reviewer:strict`; `octomind run release-reviewer`
  continua iniciando o agente base.

## Solução de problemas

**A inicialização recusa o destino.** Escolha um destino vazio com `--dir ./release-kit-draft` ou use o seu
diretório de tap existente. A inicialização recusa diretórios não vazios e IDs de tap já registrados.

**O prompt antigo ainda roda depois de uma edição.** A tag tem um cache de manifesto separado, até em symlinks locais. Remova só
`${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/agents/release-reviewer.*.toml` e inicie uma sessão nova. Definir só
`cache_ttl_hours = 0` ainda permite uma resposta em cache antiga enquanto a atualização acontece em segundo plano.

**A entrada de produto está errada ou a execução a pede.** Exporte `TEAM_PRODUCT` no shell que inicia. Procure uma
atribuição posterior no `.env` do usuário ou do projeto, que pode sobrescrever valores exportados. Uma variável de ambiente
explicitamente vazia é aceita como entrada vazia; não dispara o pedido.

**A instalação pelo GitHub não acha o agente.** Confira o prefixo `octomind-` do repositório e o caminho exato
`agents/release-reviewer/default.toml`. Outros taps podem sombrear o mesmo nome de agente, e o cache de manifesto pode preservar uma
resolução anterior. Inspecione `octomind tap` e o manifesto em cache da tag antes de mudar o prompt de novo.

## Veja também

- [Sistema de taps](../integration/04-tap-system.pt-br.md)
- [Papéis](../usage/06-roles.pt-br.md)
- [Sessões](../usage/05-sessions.pt-br.md)
- [Comandos de sessão](../reference/02-session-commands.pt-br.md)
- [Variáveis de ambiente](../reference/04-environment-variables.pt-br.md)
