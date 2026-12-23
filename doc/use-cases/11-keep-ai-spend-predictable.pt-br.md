# Coloque checkpoints de gasto em cada tarefa

Defina checkpoints de gasto por requisição e por sessão em torno de cada tarefa, para que toda tarefa de agente tenha um custo visível e previsível no
Octomind.

## O problema

Você inicia uma tarefa pequena e deixa o agente trabalhando, depois descobre que novas tentativas e rodadas de ferramentas custaram mais do que
esperava. Um saldo único da conta não diz qual requisição causou o aumento. Você precisa de um limite por requisição,
um checkpoint de sessão e uma forma de comparar o custo de tarefas individuais.

## O que você vai configurar

- [Limites de gasto e inspeção da configuração](../reference/03-config-reference.pt-br.md).
- [Perfis de modelo por papel](../usage/06-roles.pt-br.md) e [mapeamentos de modelo por tap](../integration/04-tap-system.pt-br.md).
- [`/usage`, `/info` e `/report`](../reference/02-session-commands.pt-br.md) para a contabilidade de conta e sessão.
- [Configurações de cache keepalive](../usage/08-compression.pt-br.md) que evitam pings ociosos neste exemplo.
- Uma [ferramenta local](../usage/17-local-tools.pt-br.md) para um checkpoint pequeno e observável de rodada de ferramenta.

## Pré-requisitos

Use um shell Unix com Python 3.11 ou mais novo. O exemplo usa `octohub:auto` e o seu login Octomind existente.
O Git é necessário ao resolver um tap pela primeira vez. Confira cada pré-requisito:

```bash
octomind --version
octomind login
python3 --version
git --version
```

Um login existente informa que você já está autenticado. Nenhum servidor MCP externo é necessário: você vai criar a
única ferramenta de projeto usada no passo a passo.

## Passos

### 1. Crie uma configuração separada para o exercício

Mantenha este terminal aberto durante os passos. A sobrescrita no ambiente seleciona uma configuração completa gerada
sob o projeto de demonstração; não move o seu login salvo. Os arquivos de configuração nesse diretório se mesclam.

```bash
mkdir "$HOME/octomind-spend-demo"
cd "$HOME/octomind-spend-demo"
mkdir -p .agents/tools spend-tap/agents/spend-brief
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
octomind config --show
```

### 2. Defina os checkpoints e os perfis de modelo

Salve o bloco inteiro como `.octomind-config/90-budget.toml`. Chaves raiz precisam vir antes de qualquer cabeçalho de tabela.
Os valores em USD abaixo são limites de exercício, não estimativas do custo de uma tarefa específica.

A linha `plugins` substitui a entrada `besydr` gerada por uma desativada: o plugin faz as próprias chamadas de modelo, que
se misturariam nesta comparação. Entradas se mesclam por `name`, e a última tem precedência.

O limite de sessão pergunta se deve continuar depois que o custo acumulado desde o último checkpoint chega a US$ 1.
Aceitar zera esse checkpoint. O limite de requisição interrompe a execução numa fronteira verificada depois de US$ 0,10
acumulados desde que a requisição atual do usuário começou. Definir qualquer limite como `0.0` o desativa.

```toml
max_session_spending_threshold = 1.0
max_request_spending_threshold = 0.10
cache_keepalive_enabled = false
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 1024
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[taps]
"spend-brief" = "octohub:auto"

[[roles]]
name = "budget"
system = "Answer briefly. When asked to call budget_probe, call it once and report its result."
welcome = "Budget exercise ready."

[roles.model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 512
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 3. Adicione um agente de tap com mapeamento de modelo independente

Salve `spend-tap/agents/spend-brief/default.toml`. É um tap local que você escreve, então não se presume nenhum agente remoto não publicado.
O manifesto omite um perfil de modelo de papel: o mapeamento `[taps]` acima escolhe o nome do modelo, e ele herda os demais parâmetros
do perfil principal. O papel simples `budget`, por sua vez, tem o próprio perfil de 512 tokens de saída.

```toml
[[roles]]
name = "spend_brief"
system = "Give concise answers. Use budget_probe once when the user requests it."
welcome = "Brief-answer exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

Registre o tap e valide. Uma sobrescrita `--model` em execução tem precedência sobre a escolha do papel; um nome de modelo do papel tem precedência sobre
o mapeamento de tap; o mapeamento de tap tem precedência sobre o nome do modelo principal. Os dois exemplos usam o gateway autenticado aqui.

```bash
octomind tap tutorial/spend ./spend-tap
octomind config --validate
```

### 4. Instale a sonda de checkpoint

Este script não tem dependências externas. O nome do arquivo vira o nome da ferramenta sob o servidor sintético `local`.
A primeira requisição ao modelo pode pedir essa ferramenta; processar o resultado dela atinge as verificações de gasto antes de outra
chamada de modelo.

```bash
cat > .agents/tools/budget_probe <<'EOF'
#!/usr/bin/env python3
# @description Return a fixed marker for the spending checkpoint exercise.

print("PROBE OK")
EOF
chmod +x .agents/tools/budget_probe
.agents/tools/budget_probe
octomind run budget
```

### 5. Compare o uso da conta com as requisições individuais

Envie cada linha separadamente e espere a resposta antes da próxima. `/usage` busca o gasto e as cotas
da sua conta Octomind; não é um total por sessão e não resume faturas de contas independentes de provedores.
`/info` inclui o custo e os tokens da sessão. `/report` lê o log da sessão e agrupa custos e uso de ferramentas por requisição.

Procure as duas requisições no relatório. Os valores exatos em dólares dependem da contabilidade real do provedor; nenhum valor fixo
é esperado. O keepalive está desativado, e o plugin Besydr está desligado nesta comparação isolada.

```text
/mcp full
/usage
Call budget_probe once, then report its result in one sentence.
Explain the difference between a request threshold and a session threshold in two sentences.
/info
/report
/exit
```

### 6. Observe um limite de requisição baixo

Salve `.octomind-config/99-probe.toml`. O nome de arquivo posterior sobrescreve o limite de requisição do passo 2.
Este limite positivo minúsculo torna a primeira rodada de ferramenta cobrada candidata a parar antes do acompanhamento.
Ele não torna a primeira chamada de modelo gratuita nem a limita de antemão.

```toml
max_request_spending_threshold = 0.000000001
```

Inicie uma sessão nova para a nova configuração carregar:

```bash
octomind config --validate
octomind run budget
```

Se a primeira chamada tiver um custo registrado positivo e chamar a ferramenta, procure
`REQUEST SPENDING THRESHOLD EXCEEDED` e o aviso de rodada de ferramenta cancelada. Uma resposta só de texto ou um registro de
custo zero não provam que este checkpoint disparou. Inspecione o schema da ferramenta e repita o pedido explícito da ferramenta.

```text
Call budget_probe exactly once. Wait for its result before answering.
/report
/exit
```

### 7. Restaure o limite de requisição de trabalho

Substitua `.octomind-config/99-probe.toml` por este documento completo de sobrescrita no nível raiz:

```toml
max_request_spending_threshold = 0.10
```

Rode o agente de tap numa tarefa não interativa. O argumento opcional é um nome de agente; a mensagem chega pelo stdin.

```bash
printf '%s\n' 'Call budget_probe once and report its result.' | octomind run spend-brief --format plain
```

## Verifique se funciona

Valide a configuração mesclada e depois inspecione as configurações salvas e o resumo de inicialização:

```bash
octomind config --validate
python3 -c 'import tomllib; print(tomllib.load(open(".octomind-config/99-probe.toml", "rb")))'
octomind config --show
```

Procure uma configuração válida e `max_request_spending_threshold` igual a `0.1` na saída do Python.
`config --show` é um resumo selecionado, não um despejo completo do TOML: não imprime todos os campos de orçamento ou keepalive.
Com um caminho de configuração personalizado, o caminho exibido ainda pode ser o padrão; continue usando o caminho exportado acima.
O aviso de limite do passo 6 é a verificação de comportamento, enquanto o `/report` fornece os custos observados por requisição.

Esses limites usam custos já registrados nos checkpoints. Requisições em andamento podem ultrapassá-los, e uma única resposta
final não precisa chegar a uma verificação de rodada de ferramenta. Não são reservas pré-pagas por tarefa. O trabalho em segundo plano de um plugin
e serviços externos independentes também não entram num teto rígido compartilhado.

## Variações

- Com a sua própria credencial da OpenAI, confira `test -n "$OPENAI_API_KEY"` e use `openai:gpt-5.6-sol` como o nome de modelo
  do papel ou o mapeamento `"spend-brief"`. Siga a [configuração de provedor](../usage/04-providers.pt-br.md); compare os relatórios medidos.
- Remova a sobrescrita `plugins` para rodar o plugin Besydr de novo em tarefas que precisem de verificações de conclusão e inclua as
  chamadas de modelo dele na comparação de gastos. Veja [Supervisor](../usage/14-supervisor.pt-br.md).
- Ative `cache_keepalive_enabled = true` só quando quiser renovações de cache em provedores suportados; o orçamento de pings é
  derivado do preço do modelo e para sozinho. Provedores sem política de keepalive são pulados.

## Solução de problemas

**A fatura passa do limite.** A verificação usa o custo acumulado, não uma cotação da próxima requisição. Reduza o limite,
diminua os limites de saída e inspecione as rodadas de ferramenta e os serviços separados. Não o use como teto de cobrança do provedor.

**O tap usa um modelo diferente do esperado.** Confira o papel resolvido com `/role` e `/info`. O perfil de modelo de papel de um
manifesto pode sobrescrever `[taps]`, e `--model` pode sobrescrever ambos. Mapeamentos de tap aceitam só strings de nome de modelo.

**Não há uso da conta.** Rode `octomind login` de novo se `/usage` informar que você não está autenticado. Chaves de provedor
independentes rodam sessões sem uma conta Octomind, mas as faturas dessas contas ficam fora deste comando.

**O keepalive não produz pings.** Ele exige um provedor elegível, um snapshot de conversa utilizável e tempo ocioso suficiente
antes do corte finito. Ativá-lo não garante acerto de cache nem economia; compare os relatórios reais de sessão.

## Veja também

- [Referência de configuração](../reference/03-config-reference.pt-br.md)
- [Papéis](../usage/06-roles.pt-br.md)
- [Sistema de taps](../integration/04-tap-system.pt-br.md)
- [Comandos de sessão](../reference/02-session-commands.pt-br.md)
- [Compressão e cache keepalive](../usage/08-compression.pt-br.md)
- [Ferramentas locais](../usage/17-local-tools.pt-br.md)
- [Provedores](../usage/04-providers.pt-br.md)
