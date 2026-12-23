# Início rápido: comece a usar o agente de CLI Octomind

Instale o Octomind, escolha de onde vêm os modelos e inicie uma sessão interativa. Depois aprenda os comandos que você vai usar
no dia a dia.

## Comece com dois comandos

```bash
# Install
curl -fsSL https://octomind.run/install.sh | bash

# Start an interactive session in the current directory
octomind
```

O primeiro comando instala o binário. O segundo equivale a `octomind run`. No primeiro início interativo,
antes de haver configuração, ele pergunta de onde pegar os modelos:

| Escolha | O que acontece |
|--------|--------------|
| Hub do Octomind (recomendado) | Faz o login pelo navegador do `octomind login` e mantém `octohub:auto` nos três modelos. |
| Um provedor da lista | Pede a chave que faltar, com entrada oculta, salva no `.env` do usuário e deixa você escolher modelos. |
| `local` | Usa um servidor de modelos neste computador, em `localhost:11434` a menos que `LOCAL_API_URL` esteja definida. Não pede chave e lista os modelos que o servidor tem. |
| Skip for now | Grava a configuração padrão sem alterações (`octohub:auto`). |

Os provedores cuja chave já está no seu ambiente aparecem primeiro. Depois de escolher o modelo principal, a configuração pergunta se
a compressão também deve usá-lo; responda `n` para escolher um modelo mais barato para ela. Esc na primeira
tela funciona como Skip.

A inicialização então resolve o agente de tap padrão `assistant`. Rode `octomind configure` para trocar provedores ou modelos
depois. Execuções não interativas (entrada por pipe, `--format`, `--daemon`) criam a configuração padrão sem perguntar.

O primeiro uso de um agente de tap busca o manifesto e as dependências dele, então exige acesso à rede. Quando o prompt
aparecer, peça ao Octomind para inspecionar, explicar, mudar ou verificar o projeto no diretório em que você o iniciou.

## Use sua própria chave

O hub é opcional. Rode `octomind configure`, escolha seu provedor, informe a chave e escolha os modelos. Veja
[Provedores de IA](04-providers.pt-br.md#use-suas-próprias-chaves) para definir a chave e os modelos à mão.

## Experimente uma primeira tarefa

Digite um pedido no prompt da sessão:

```text
Explain how this project is structured and identify the best starting point for a new contributor.
```

O Octomind pode usar as ferramentas ativadas no papel ativo. Inspecione as ferramentas atuais antes de pedir edições de arquivo, comandos
de shell ou delegação; o manifesto buscado de um tap determina quais capacidades estão disponíveis:

```text
/mcp
```

## Comandos essenciais de sessão

| Comando | Finalidade |
|---------|---------|
| `/help` | Mostra os comandos disponíveis no papel ativo |
| `/info` | Mostra detalhes da sessão, tokens e custo |
| `/status [agents\|monitors\|jobs]` | Mostra a atividade em segundo plano |
| `/model <provider:model>` | Troca o modelo da sessão |
| `/image <path>` | Anexa uma imagem à próxima mensagem |
| `/done` | Força a compressão de contexto (com o plugin Besydr, também inicia a extração de lições) |
| `/clear` | Limpa o terminal |
| `/copy [scope]` | Copia a última resposta, ou `assistant`/`user`/`all` |
| `/reply [N]` | Cita uma resposta anterior no prompt para respondê-la ponto a ponto; `>` no começo da linha escolhe linhas isoladas |
| `/exit` | Sai da sessão; `Ctrl+D` também encerra a entrada interativa |

Por exemplo, inspecione uma sessão, termine uma tarefa e saia:

```text
/help
/info
/status
/done
/exit
```

Veja [Sessões](05-sessions.pt-br.md) para exemplos de troca de modelo e anexo de imagem.

## Escolha um papel ou agente de tap

O argumento posicional opcional de `octomind run` é uma tag:

- Um nome como `developer` inicia o agente de tap com esse nome nos taps configurados, a menos que uma entrada `[[roles]]` local tenha o mesmo nome; o papel local tem prioridade.
- Uma tag `<namespace>:<variant>` inicia uma variante de um tap privado, por exemplo `acme:reviewer`. Os taps agrupam agentes em namespaces: `developer` é o agente base do namespace `developer`, e `acme:default` é o agente base `acme`. Uma variante que não existe é um erro que lista as variantes do namespace. Uma especialidade é uma skill, e uma variante é a exceção: [Skill ou variante](../integration/04-tap-system.pt-br.md#skill-ou-variante).

```bash
# Configured default tag
octomind

# Registry agent
octomind run developer
```

Um nome seleciona um papel local configurado ou então um agente de tap. Veja [Papéis](06-roles.pt-br.md) para um exemplo completo de papel local e o [Sistema de
taps](../integration/04-tap-system.pt-br.md) para a resolução do registro.

## Nomeie e retome sessões

```bash
# Create a named session, or resume it when it already exists
octomind run --name my-feature

# Resume a named session
octomind run --resume my-feature

# Open the interactive recent-session picker
octomind run --resume

# Resume the most recent session for this working directory
octomind run --resume-recent
```

## Rode sem interação

`--format` muda o `octomind run` para operação conduzida pelo stdin. Use `plain` para texto ou `jsonl` para eventos. O argumento
posicional é a tag do agente, então envie o prompt pelo stdin:

```bash
echo "Explain the authentication module" | \
  octomind run developer --format plain

echo "List TODO items" | \
  octomind run developer --format jsonl
```

Stdin por pipe também seleciona a operação não interativa sem `--format`, com saída em texto. Stdin vazio é erro.

## Perguntas comuns

**Por que a inicialização precisa de rede?** A resolução de tap busca definições de agentes e pode rodar a configuração de dependências; as requisições ao
modelo também precisam de acesso ao provedor escolhido. Para um login que falhou numa máquina sem interface:

```bash
octomind login --no-browser
```

**Por que um comando diz que nenhuma entrada foi fornecida?** Uma execução não interativa precisa de um prompt não vazio no stdin:

```bash
printf '%s\n' 'Summarize this project.' | octomind run --format plain
```

## Veja também

- [Configuração](03-configuration.pt-br.md) — personalize modelos, papéis, ferramentas e limites
- [Provedores de IA](04-providers.pt-br.md) — escolha o OctoHub ou configure credenciais de provedor
- [Sessões](05-sessions.pt-br.md) — gerencie sessões interativas e persistentes
- [Ferramentas MCP](07-mcp-tools.pt-br.md) — entenda o conjunto de ferramentas disponíveis
