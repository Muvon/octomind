# Mantenha código privado em sessões com modelos locais usando Ollama

Configure sessões com modelos locais via Ollama que mantêm o código privado na sua máquina e tornam explícita qualquer troca para um modelo
na nuvem.

## O problema

Você precisa de ajuda para entender código privado, mas sua equipe não pode enviá-lo a um modelo hospedado. Você também pode querer que
explicações rotineiras usem a sua máquina em vez de uma API paga. Escolher um nome de modelo com cara de local não basta: o
endpoint, as requisições internas de modelo e qualquer troca posterior para um papel na nuvem, tudo isso importa.

## O que você vai configurar

- [Roteamento do provedor Ollama](../usage/04-providers.pt-br.md) por uma `OLLAMA_API_URL` local explícita.
- [Uma configuração isolada](../usage/03-configuration.pt-br.md) com um modelo principal local, um modelo local para
  compressão (encolher uma conversa longa) e o plugin Besydr desligado.
- [Escolha de modelo por papel](../usage/06-roles.pt-br.md) em conversas privadas e públicas.
- [Um mapeamento de modelo por tap](../integration/04-tap-system.pt-br.md) num agente escrito localmente.
- [Sobrescritas e inspeção em execução](../reference/02-session-commands.pt-br.md) com `-m` e `/info`.

## Pré-requisitos

Use Bash no macOS ou Linux. Confira o Octomind, o seu login existente para o exemplo de nuvem posterior e os utilitários usados para
configurar o tutorial:

```bash
octomind --version
octomind login
bash --version
git --version
python3 --version
curl --version
```

Instale o Ollama e baixe um modelo que a sua máquina consiga rodar usando a [documentação da CLI](https://docs.ollama.com/cli).
Escolha um modelo armazenado localmente, não um modelo na nuvem. Confira o comando instalado e a lista de modelos do servidor:

```bash
command -v ollama
ollama ls
curl --fail http://localhost:11434/api/tags
```

O último comando deve retornar um array `models` contendo o modelo escolhido, como documentado na
[API de listagem de modelos](https://docs.ollama.com/api/tags) do Ollama. A disponibilidade de modelos, a memória exigida e os recursos suportados
dependem da sua instalação. Você vai informar o nome instalado de verdade em vez de baixar um modelo fixo aqui.
A inicialização de taps também precisa do Git e de acesso inicial à rede para baixar o tap de fallback embutido.

## Passos

### 1. Desative os recursos de nuvem do Ollama

Siga as [instruções de desativação da nuvem](https://docs.ollama.com/faq) do Ollama num serviço existente e reinicie-o. Confirme
que os logs contêm `Ollama cloud disabled: true`. A configuração precisa chegar ao processo do servidor do Ollama, não só ao Octomind.

Se você roda o servidor à mão, pare primeiro a instância existente e inicie esta num terminal separado. Deixe-a
rodando enquanto continua no terminal original:

```bash
OLLAMA_NO_CLOUD=1 ollama serve
```

### 2. Escolha o modelo instalado e o endpoint local

Informe o nome do modelo exatamente como listado por `ollama ls`, sem o prefixo de provedor `ollama:`. O shell adiciona o prefixo para o
Octomind. Por exemplo, `ollama:glm-5.3` aparece no guia de provedores, mas só é utilizável se o seu servidor de fato puder
hospedar esse modelo. Escolha o modelo que você já tem.

Por padrão, os modelos `ollama:` enviam requisições para `https://ollama.com/v1/chat/completions`, que é a nuvem do
Ollama. Defina você mesmo a URL local completa de Chat Completions. O Ollama documenta essa API em
[compatibilidade com OpenAI](https://docs.ollama.com/api/openai-compatibility).

```bash
printf 'Installed local Ollama model name: '
read -r PRIVATE_OLLAMA_MODEL
test -n "$PRIVATE_OLLAMA_MODEL"
export PRIVATE_MODEL="ollama:$PRIVATE_OLLAMA_MODEL"
export OLLAMA_API_URL='http://localhost:11434/v1/chat/completions'
```

### 3. Crie uma configuração separada para estas sessões

Crie um diretório de experimento novo fora do seu repositório privado. O Octomind gera a configuração padrão completa
quando o diretório de configuração informado não tem arquivos TOML. O seu login existente continua disponível, porque isto muda só
o local da configuração, não o diretório de dados.

A validação inicial gera e confere os padrões; não envia um prompt de código. Mantenha este shell aberto, porque
os próximos comandos usam as variáveis de ambiente dele.

```bash
mkdir octomind-private-lab
cd octomind-private-lab
mkdir settings public
export OCTOMIND_CONFIG_PATH="$PWD/settings/config.toml"
octomind config --validate
unset OCTOMIND_CAPABILITIES OCTOMIND_SKILLS
```

### 4. Salve a configuração de roteamento de modelos

Salve esta sobreposição completa em `octomind-private-lab/settings/privacy.toml`. Ela se mescla com o `config.toml` gerado.
O passo seguinte troca o nome local de exemplo pela sua escolha real antes de qualquer conversa começar.

O modelo principal e o modelo de compressão ficam locais. O plugin Besydr está desligado: ele faz as próprias chamadas
de modelo, com os próprios modelos (`octohub:auto`, o hub do Octomind na nuvem, por padrão), e envia a eles texto da
sessão. O papel privado tem a própria tabela de modelo; o papel público usa o hub do Octomind. Referências de servidor
vazias e ativação automática desligada mantêm este exemplo focado em texto colado. Inicie-o neste diretório novo, sem
ferramentas nem instruções locais de projeto.

```toml
auto_capabilities = false
telemetry = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "ollama:glm-5.3"
reasoning_effort = "medium"
max_tokens = 4096
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[compression.model]
name = "ollama:glm-5.3"
max_tokens = 4096

[skills]
auto_activation = false
auto_validation = false

[taps]
"private-notes-review" = "ollama:glm-5.3"

[[roles]]
name = "private_review"
system = "Explain the code supplied in this conversation. Do not request external tools or delegate work."
welcome = "Local code discussion. Check /info before pasting code."

[roles.model]
name = "ollama:glm-5.3"

[roles.mcp]
server_refs = []
allowed_tools = []

[[roles]]
name = "public_brief"
system = "Write short explanations from public information supplied by the user."
welcome = "Cloud conversation: public information only."

[roles.model]
name = "octohub:auto"

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 5. Troque pelo seu modelo local e confirme o endpoint

Este script pequeno substitui todos os modelos locais de exemplo na sobreposição. As aspas em formato de string JSON também produzem uma string
básica TOML válida para um identificador de modelo comum. Ele grava só `settings/privacy.toml`.

Salve também um `.env` de projeto com o endpoint explícito. O Octomind carrega o `.env` do usuário depois dos valores exportados e o
`.env` do projeto por último. A atribuição do projeto evita que um endpoint antigo do usuário redirecione esta sessão.

```bash
python3 - <<'PY'
import json
import os
from pathlib import Path
path = Path('settings/privacy.toml')
text = path.read_text()
path.write_text(text.replace('"ollama:glm-5.3"', json.dumps(os.environ['PRIVATE_MODEL'])))
PY
printf '%s\n' 'OLLAMA_API_URL=http://localhost:11434/v1/chat/completions' > .env
octomind config --validate
```

### 6. Verifique uma resposta local antes de colar código privado

Use uma sessão nova. `-m` escolhe o modelo principal desta execução. A compressão continua usando o modelo da
sobreposição que você acabou de salvar.

```bash
octomind run private_review --name local-code-check -m "$PRIVATE_MODEL"
```

Digite cada entrada separadamente. `/info` deve mostrar o seu modelo `ollama:` e o papel `private_review`. Use primeiro este
exemplo inofensivo e inspecione de novo depois da resposta. A explicação correta é que o slice exclui o último item.

```text
/info
Explain this Python function: def total(items): return sum(items[:-1])
/info
/exit
```

### 7. Aplique um mapeamento só por nome a um agente de tap

Crie o seu próprio diretório de tap local e salve o manifesto abaixo em
`octomind-private-lab/octomind-private-notes/agents/private-notes-review/default.toml`. Este agente vem do arquivo que você
cria; não se presume que exista no tap embutido.

```bash
mkdir -p octomind-private-notes/agents/private-notes-review
```

O papel não tem `[roles.model]`, então a entrada `[taps]` em `privacy.toml` escolhe o modelo principal dele.
`PRIVATE_WORKSPACE` é um rótulo não secreto que o Octomind preenche quando carrega o manifesto.

```toml
# Title: Private Code Notes
# Description: Explain supplied code and record unresolved questions for a local workspace.

[[roles]]
name = "private-notes-review"
system = "Explain code supplied for {{ENV:PRIVATE_WORKSPACE}}. Use only conversation content."
welcome = "Local notes for {{ENV:PRIVATE_WORKSPACE}}. Check /info before adding code."

[roles.mcp]
server_refs = []
allowed_tools = []
```

### 8. Rode o agente mapeado

Registre o diretório como um tap local. `tutorial/private-notes` é só um registro local neste exemplo; não é preciso repositório
remoto. Confira `/info` na sessão resultante e digite `/exit` antes de continuar.

```bash
export PRIVATE_WORKSPACE='Private code lab'
octomind tap tutorial/private-notes ./octomind-private-notes
octomind run private-notes-review
```

### 9. Mantenha o trabalho na nuvem numa conversa pública nova

Rode o papel de nuvem a partir do diretório vazio `public`, com um processo e uma sessão novos. O caminho absoluto de configuração
continua apontando para as configurações do laboratório. Não retome uma conversa privada com sobrescrita de nuvem: o histórico dela pode ser enviado
ao novo provedor.

```bash
cd public
printf '%s\n' 'Explain what a CSV file is in two sentences.' | octomind run public_brief --format plain
cd ..
```

## Verifique se funciona

Inicie uma conversa local nova e inspecione-a antes e depois de um pedido inofensivo:

```bash
octomind run private_review -m "$PRIVATE_MODEL"
```

```text
/info
Reply with the word local.
/info
```

Procure o modelo `ollama:` que você escolheu. Num segundo terminal, `ollama ps` deve mostrar o modelo carregado no seu servidor.
Confira que `settings/privacy.toml` atribui o mesmo provedor local ao principal e à compressão e desativa a entrada do plugin
`besydr`. `/info` informa o modelo principal da sessão; não é uma auditoria de toda requisição interna nem prova de tráfego de rede
zero. Esta configuração controla o roteamento de modelos, não as permissões de rede do SO.

## Variações

- **Outro modelo instalado.** Mude os nomes de modelo local nos quatro lugares da sobreposição. Uma mudança só de `-m`
  não atualiza a compressão. Escolha um modelo com os recursos e o tamanho de contexto que o seu trabalho exige.
- **Besydr com modelos locais.** Os modelos do Besydr são definidos no arquivo de configuração dele, não no do Octomind: `[model] name`
  e `[decision] model` (veja [a configuração do Besydr](https://besydr.com/docs/configuration)). Aponte os dois para modelos `ollama:`
  e rode `besydr config`, que imprime os modelos que o Besydr vai usar, antes de remover a sobrescrita `plugins`.
  As configurações do Octomind não controlam para onde o Besydr envia texto.
- **Configuração só privada.** Remova a declaração do papel `public_brief` e as tabelas aninhadas para omitir o exemplo de
  nuvem. Mantenha local o modelo de compressão.
- **Voltar às configurações normais.** Num shell novo, o caminho de configuração exportado não existe. Neste shell, use
  `unset OCTOMIND_CONFIG_PATH` antes de uma nova execução para restaurar o local de configuração padrão.

## Solução de problemas

**A requisição vai para um endpoint na nuvem.** Confira as atribuições nos `.env` do projeto e do usuário, a
`OLLAMA_API_URL` completa e a mensagem de nuvem desativada no log do servidor do Ollama. Reinicie o servidor depois de mudar as configurações.

**O modelo falta ou falha durante uma requisição.** Compare o nome exato com `ollama ls`. A validação da configuração não
carrega os pesos do modelo nem prova compatibilidade de API. Confira os logs do Ollama, a memória disponível e os recursos de contexto
e saída estruturada suportados pelo modelo; requisições de compressão podem exigir mais que conclusão básica de texto.

**O mapeamento de tap parece ignorado.** Um modelo de papel explícito no manifesto tem precedência sobre `[taps]`; `-m` tem precedência
sobre ambos. O manifesto de exemplo omite o modelo de papel de propósito. Confira o manifesto em cache da tag se o editou depois
da primeira execução, seguindo o procedimento de cache do guia de taps.

**A primeira resposta local funciona, mas requisições posteriores usam outro modelo.** Inspecione o nome do modelo de compressão, eventuais sobrescritas
de papel, o diretório de configuração escolhido e se a entrada do plugin `besydr` está desativada. Nunca use `/model` para trocar uma
conversa privada para um provedor na nuvem. Comece o trabalho público numa conversa nova, sem instruções ou arquivos privados
no contexto.

## Veja também

- [Provedores](../usage/04-providers.pt-br.md)
- [Configuração](../usage/03-configuration.pt-br.md)
- [Papéis](../usage/06-roles.pt-br.md)
- [Sistema de taps](../integration/04-tap-system.pt-br.md)
- [Comandos de sessão](../reference/02-session-commands.pt-br.md)
- [Compressão](../usage/08-compression.pt-br.md)
- [Plugin Besydr](../usage/14-supervisor.pt-br.md)
