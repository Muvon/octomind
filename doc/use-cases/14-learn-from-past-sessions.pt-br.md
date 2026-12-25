# Leve as correções do projeto para a próxima sessão

Guarde as correções do projeto como lições duradouras que o plugin Besydr acrescenta a trabalhos relacionados em futuras sessões do Octomind. Uma configuração nova já lista o Besydr por padrão.

## O problema

Você corrige a abordagem de um agente na segunda-feira, abre uma sessão nova na sexta e recebe o mesmo erro outra vez. A conversa
antiga contém a correção, mas o novo pedido não. Você precisa de um registro duradouro da regra e de um jeito
de ver se esse registro de fato chega ao modelo quando um trabalho relacionado começa.

## O que você vai configurar

- [Aprendizado entre sessões](../usage/13-learning.pt-br.md), fornecido pelo plugin Besydr: extração de lições, armazenamento e
  recuperação. Veja a [página de aprendizado do Besydr](https://besydr.com/docs/learning).
- [`/done` e `/learning`](../reference/02-session-commands.pt-br.md) para extração e inspeção de registros. `/learning`
  existe enquanto o plugin estiver conectado.
- Um [diretório de configuração e um papel local](../usage/03-configuration.pt-br.md) separados, para um exercício repetível.

## Pré-requisitos

Use um shell Unix no macOS ou Linux e Python 3.11 ou mais recente. Você precisa do binário instalado do Octomind e do seu login
já feito. Este exercício usa `octohub:auto` e não exige um servidor MCP de memória externo.

```bash
octomind --version
octomind login
python3 --version
```

Um login já existente informa que você já entrou. Mantenha o terminal e a sessão abertos enquanto a extração
termina; `/done` agenda um trabalho em segundo plano em vez de esperar cada operação de memória.

## Passos

### 1. Crie um projeto com identidade estável

Lições com escopo usam o nome da pasta raiz do repositório (o nome do próprio diretório de trabalho, fora de um repositório) e
o nome do papel. Use o mesmo diretório e o mesmo papel
nas duas sessões. Não coloque a regra em `AGENTS.md` durante este exercício: isso também a forneceria na inicialização e
tornaria ambíguo o experimento de recuperação.

```bash
mkdir "$HOME/octomind-learning-demo"
cd "$HOME/octomind-learning-demo"
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. Confira se o Besydr está conectado e o aprendizado ligado

O Octomind não aprende mais sozinho; quem faz isso é o plugin Besydr. Uma configuração nova já o lista, então nada aqui precisa
ser ligado. Confira se a configuração gerada lista o plugin e se a entrada dele não tem `enabled = false`:

```bash
grep besydr .octomind-config/config.toml
```

Quando o programa `besydr` não está instalado, o Octomind o baixa no primeiro uso. O Besydr lê a chave do hub do Octomind
que `octomind login` armazena. O aprendizado vem ligado por padrão na configuração do próprio Besydr
(`[learning] enabled = true`), e as regras geradas (`[learning.evolution]`), que transformam lições em skills e guardrails,
também; veja a [configuração do Besydr](https://besydr.com/docs/configuration). Defina
`[learning.evolution] enabled = false` ali para limitar este exercício a lições.

Salve `.octomind-config/90-learning.toml`. Estas tabelas completas de sobrescrita são mescladas com a configuração gerada.

```toml
auto_capabilities = false

[[roles]]
name = "memory_demo"
system = "Answer the user's project questions. Distinguish stated rules, observed evidence, and assumptions."
welcome = "Project learning exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

Valide e inicie a primeira sessão. O papel é local e definido explicitamente acima; nenhum tap de desenvolvimento é necessário.

```bash
octomind config --validate
octomind run memory_demo
```

### 3. Declare a correção como uma regra duradoura do usuário

Envie a primeira linha como uma mensagem e espere a resposta. Depois envie a segunda linha.
A regra nomeia este repositório para que o extrator tenha evidência do escopo de projeto. Lições curtas exigem uma citação
literal de um usuário real e uma verificação de sustentação separada; o conselho do próprio agente não vira regra do usuário.

```text
In this repository, preserve public API names unless I explicitly request a rename. This is a standing project rule.
Apply that rule to a proposed cleanup of customer_label. Explain the constraint without editing files.
```

### 4. Termine a tarefa e inspecione a extração

Digite `/done` depois da resposta. O Octomind comprime a conversa e avisa o plugin Besydr antes de remover
qualquer coisa; o Besydr então começa a extrair lições em segundo plano.

Use `/learning list` de novo depois que o trabalho em segundo plano terminar. Pode não haver registro novo: a extração rejeita
material sem sustentação ou não reutilizável. Não interprete o retorno do comando como prova de que uma lição foi guardada.

```text
/done
/learning list
```

Encontre a nova regra na lista sem filtro. O exemplo abaixo inspeciona a linha 1; troque pelo número atual da linha sem filtro
se a sua regra aparecer em outro lugar. `show` recarrega a lista sem filtro, então números de linha filtrados não são seguros.
Procure o corpo da regra, o caminho do arquivo, o escopo, a sessão de origem e os identificadores de evidência.

```text
/learning list
/learning show 1
```

### 5. Localize os registros no disco

Depois de inspecionar a regra guardada, saia da sessão. Espere a extração terminar antes: o Besydr também extrai
quando uma sessão termina normalmente, mas fechar o terminal abruptamente pode encerrar o cliente antes de ele informar o fim.

```text
/exit
```

No macOS e no Linux, o diretório de dados padrão do Besydr é `~/.local/share/besydr`. Neste exercício, as lições com escopo ficam
em `learning/octomind-learning-demo/memory_demo/`; as lições globais ficam em `learning/_/`.
`BESYDR_DATA_DIR` muda o diretório de dados do Besydr. `OCTOMIND_DATA_DIR` e a sobrescrita do caminho de configuração usada aqui
não o mudam.

Rode este comando para imprimir os diretórios reais e os caminhos dos registros Markdown ativos, sem presumir os nomes de arquivo gerados:

```bash
python3 - <<'PY'
import os
from pathlib import Path

root = Path(os.environ.get("BESYDR_DATA_DIR", str(Path.home() / ".local/share/besydr")))
scoped = root / "learning" / Path.cwd().name / "memory_demo"
global_rules = root / "learning" / "_"
for directory in (scoped, global_rules):
    print(directory)
    for record in sorted(directory.glob("*.md")):
        print(" ", record.name)
PY
```

### 6. Abra uma sessão nova e observe a recuperação

Comece no mesmo diretório, com o mesmo caminho de configuração exportado. Não use uma flag de retomada: o experimento
precisa de uma conversa nova. Os registros com escopo guardados agora podem ser recuperados para o mesmo projeto e papel.

```bash
octomind run memory_demo
```

Pergunte sobre o mesmo trabalho sem repetir a regra em si. A resposta deve preservar `customer_label`, a menos que uma renomeação
seja pedida explicitamente. Depois confira `/info`: com o Besydr conectado, ele lista linhas extras com o que o Besydr fez nesta
sessão.

```text
I want to tidy customer_label and its callers. What constraint from our previous project discussion applies?
/info
```

### 7. Distinga um registro guardado de um registro recuperado

`/learning list` mostra o armazenamento. A recuperação é outra coisa: antes de cada pedido seu, o Besydr escolhe lições e as acrescenta
ao contexto do agente. As lições são classificadas pela semelhança de significado com o seu pedido. O primeiro pedido de uma
sessão também pode usar palavras-chave de busca, quando o modelo de embeddings ainda não está carregado ou a verificação de
relevância está desligada. Cada novo conjunto substitui o anterior.

O conjunto tem no máximo 2.000 tokens estimados, dos quais as lições globais podem usar no máximo 512. Entram lições inteiras,
nunca cortadas, então uma lição guardada e relevante ainda pode ficar de fora por causa da classificação ou do espaço.

Use um novo pedido relacionado para olhar a seleção outra vez:

```text
/learning list
Review whether a cleanup of customer_label should change its exported name under the project's prior rule.
/info
```

## Verifique se funciona

Na segunda sessão, inspecione o registro sem filtro e dispare mais um pedido relacionado:

```text
/learning list
/learning show 1
Which remembered project rule governs renaming customer_label during cleanup?
```

Use o índice real sem filtro, se não for 1. Uma regra guardada com procedência mostra que o armazenamento funcionou. Uma resposta que
mantém `customer_label` é compatível com a recuperação, mas não a prova: o modelo pode chegar à mesma resposta sem ajuda.
Uma lição que o Besydr deixa de fora por falta de espaço ou de relevância conta como uma checagem de recuperação malsucedida, mesmo que
o armazenamento tenha dado certo.

## Variações

- Para uma preferência válida para todo o usuário, declare explicitamente que ela se aplica a todos os projetos. O extrator decide o escopo
  de forma conservadora; inspecione `scope` em vez de presumir que a regra virou global.
- Use um papel de desenvolvimento existente para trabalho de verdade. O agente `developer` usa `developer` como sua pasta de
  lições; trocar de `memory_demo` não leva as lições com escopo deste exercício para essa pasta.
- Em sessões mais longas, a extração também pode começar quando o Octomind comprime por conta própria. O Besydr extrai
  depois que a compressão é concluída; não há configuração que force toda conversa a virar uma lição.

## Solução de problemas

**Nenhuma lição aparece depois de /done.** Mantenha o processo aberto, espere a extração e liste de novo. Confirme que a entrada do plugin
`besydr` não está desativada, que `[learning] enabled` é true na configuração do Besydr e que a conversa
contém uma regra de usuário explícita e reutilizável.
O extrator e o verificador podem rejeitar uma candidata corretamente; não existe uma operação garantida de “guarde esta frase”.

**A lição existe, mas a próxima sessão a ignora.** Confira a chave do projeto (a pasta que contém `.git`) e o papel
base. A recuperação é limitada por relevância e espaço; fatos do projeto são recuperados como suposições a verificar, não como fatos
estabelecidos.

**A linha mostrada não é a correspondência filtrada.** Rode `/learning list` sem padrão e inspecione o índice atual da linha
desejada. Atualizações em segundo plano podem mudar a ordem. `show` e `delete` usam a lista ativa atual sem filtro.

**Registros antigos sumiram da lista ativa.** A retenção pode movê-los para o diretório `.archive/` do escopo.
Os registros frios são mantidos no disco e considerados por meio de uma recuperação lexical limitada. O comando explícito
`/learning clear` apaga os registros ativos e frios do papel/projeto atual; os registros globais não são tocados.

## Veja também

- [Aprendizado entre sessões](../usage/13-learning.pt-br.md)
- [Plugin Besydr](../usage/14-supervisor.pt-br.md)
- [Comandos de sessão](../reference/02-session-commands.pt-br.md)
- [Configuração](../usage/03-configuration.pt-br.md)
