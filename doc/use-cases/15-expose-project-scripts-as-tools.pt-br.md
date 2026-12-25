# Deixe o agente rodar as verificações do projeto do jeito certo

Exponha scripts do projeto como ferramentas locais tipadas: agentes de código com IA passam a rodar o build, os testes
e o release certos no repositório.

## O problema

Sua equipe já tem scripts de build, teste e release, mas uma sessão nova de agente não sabe os nomes nem os
argumentos deles. Você vive explicando os mesmos comandos, e o agente às vezes usa um comando de teste genérico que
deixa de fora as verificações do projeto. Dê ao seu script uma descrição descobrível e argumentos tipados para o agente chamá-lo
direto.

## O que você vai configurar

- [Ferramentas locais](../usage/17-local-tools.pt-br.md) descobertas em `.agents/tools/` no diretório de trabalho.
- [Descrições de ferramenta e schemas de argumentos](../usage/17-local-tools.pt-br.md) gerados dos cabeçalhos dos scripts.
- [Inspeção MCP](../reference/02-session-commands.pt-br.md) com `/mcp list` e `/mcp full`.
- [Sessões por pipe](../usage/05-sessions.pt-br.md) para repetir a mesma verificação no terminal.

## Pré-requisitos

Use macOS ou Linux com Bash e os utilitários de linha de comando usuais. Confira o binário e o shell:

```bash
octomind --version
bash --version
command -v mkdir cat chmod test printf
```

Entre no hub do Octomind, o serviço de modelos que a configuração padrão usa. Se você não estiver conectado, este comando
inicia um login pelo navegador; caso contrário, informa que você já está conectado:

```bash
octomind login
```

Você vai usar o agente padrão `assistant` do tap embutido e o seu modelo configurado. Confira a configuração antes de criar
arquivos:

```bash
octomind config --validate
```

Procure `Configuration is valid.` O script de exemplo não precisa de servidor MCP externo nem de gerenciador de pacotes.

## Passos

### 1. Crie um projeto pequeno com um script de verificação de verdade

Rode estes comandos no Bash a partir de um diretório onde você guarda experimentos. Use um diretório novo para o exemplo não
sobrescrever scripts de um projeto existente. A verificação confere que o README do projeto existe e tem conteúdo.

```bash
mkdir octomind-tools-lab
cd octomind-tools-lab
mkdir -p scripts .agents/tools
printf '%s\n' '# Tools lab' 'A project with a bespoke documentation check.' > README.md
cat > scripts/check.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail

suite="${1:?suite is required}"
verbose="${2:-false}"

if [[ "$suite" != "docs" ]]; then
  printf 'Unsupported suite: %s; choose docs\n' "$suite" >&2
  exit 2
fi

if [[ ! -s README.md ]]; then
  printf 'README.md is missing or empty\n' >&2
  exit 1
fi

if [[ "$verbose" == "true" ]]; then
  printf 'Checked README.md from the project root\n'
fi
printf 'PASS: docs\n'
EOF
bash scripts/check.sh docs true
```

### 2. Envolva o script numa ferramenta local

Salve o invólucro a seguir em `octomind-tools-lab/.agents/tools/project_check`. O nome do arquivo vira o nome da ferramenta.
Use letras, dígitos, sublinhados ou hifens; não acrescente extensão `.sh` ao nome da ferramenta.

O bloco contíguo de comentários fornece o schema. `*suite` torna o argumento string obrigatório. `verbose` é um booleano
opcional. O script ainda confere as próprias entradas; um schema não substitui a validação no script.

```bash
cat > .agents/tools/project_check <<'EOF'
#!/usr/bin/env bash
# @description Run the project's documentation checks. Use suite docs; report the real exit result.
# @param *suite string Check suite to run. The supported value is docs.
# @param verbose boolean Include the names of checked files. Defaults to false.

set -euo pipefail
: "${OCTOMIND_PARAM_SUITE:?suite is required}"

exec bash scripts/check.sh \
  "$OCTOMIND_PARAM_SUITE" \
  "${OCTOMIND_PARAM_VERBOSE:-false}"
EOF
chmod +x .agents/tools/project_check
```

### 3. Confira o invólucro antes de pedir a um modelo que o use

O Octomind roda o invólucro com o diretório de trabalho da sessão como diretório atual. Os argumentos chegam tanto como um objeto
JSON no stdin quanto como variáveis de ambiente `OCTOMIND_PARAM_<UPPERCASE_NAME>`. Este invólucro usa a forma por ambiente.

O stdout de sucesso vira o resultado da ferramenta. Um código de saída diferente de zero produz um resultado de erro; o stderr é incluído com um
marcador `[stderr]`. Nesta verificação direta no shell, espere duas linhas: `Checked README.md from the project root` e depois
`PASS: docs`.

```bash
OCTOMIND_PARAM_SUITE=docs OCTOMIND_PARAM_VERBOSE=true ./.agents/tools/project_check
```

### 4. Inspecione a ferramenta descoberta

Inicie a sessão a partir de `octomind-tools-lab`, onde fica `.agents/tools/`. Um script em outro diretório de trabalho
não vira ferramenta desta sessão.

```bash
octomind run assistant
```

### 5. Leia o schema e chame a verificação

Digite as entradas a seguir separadamente no prompt do Octomind. `/mcp list` deve incluir `project_check` sob `local`.
`/mcp full` deve mostrar a descrição, a string obrigatória `suite` e o booleano opcional `verbose`.

A última entrada é o seu pedido ao modelo. As palavras dele podem variar; a saída de sucesso do script é `PASS: docs`.
Confira a atividade real da ferramenta antes de aceitar o resumo do agente.

```text
/mcp list
/mcp full
Call project_check with suite "docs" and verbose true. Report its output and whether it succeeded.
```

### 6. Confirme que falhas do script chegam ao agente

Peça um conjunto não suportado. O invólucro o repassa ao script, que escreve `Unsupported suite: missing; choose
docs` no stderr e sai com status 2. O agente deve relatar uma verificação que falhou, não afirmar que os docs passaram.

Termine com `/exit` para voltar ao shell depois da resposta.

```text
Call project_check with suite "missing". Do not change any files; report the tool's error.
/exit
```

### 7. Repita a chamada bem-sucedida sem sessão interativa

Passe o prompt pelo stdin. O argumento posicional do `run` é o papel, não a mensagem. Esta chamada usa o
mesmo diretório de trabalho e descobre o mesmo invólucro.

```bash
printf '%s\n' 'Call project_check with suite "docs" and verbose true. Report the result.' | \
  octomind run assistant --format plain
```

## Verifique se funciona

Inicie outra sessão em `octomind-tools-lab`:

```bash
octomind run assistant
```

Inspecione o schema e peça uma chamada:

```text
/mcp full
Call project_check with suite "docs" and verbose false.
```

Procure `project_check`, os dois parâmetros e um resultado bem-sucedido contendo `PASS: docs`. Uma frase que afirma
sucesso sem chamada de ferramenta não verifica descoberta nem execução.

## Variações

- **Script de teste existente.** Troque a chamada `exec bash scripts/check.sh` do invólucro pelo script documentado da sua equipe
  e pelos argumentos suportados. Mantenha os valores de parâmetro entre aspas e preserve o status de saída do script.
- **Script de build ou implantação.** Crie um invólucro executável separado, com nome e descrição próprios. Se o seu
  script de implantação tiver um modo de simulação documentado, exponha-o explicitamente antes de habilitar implantações de verdade.
- **Argumentos estruturados.** Use os tipos de cabeçalho `array` ou `object` e leia o JSON do stdin no script. Valores complexos
  também são strings JSON nas variáveis de ambiente correspondentes.
- **Automação.** Use o comando por pipe do passo 7 num job que já tenha as credenciais do Octomind e o checkout do
  projeto. Escolha `--format jsonl` quando o consumidor precisar de eventos de sessão estruturados.

## Solução de problemas

**A ferramenta não aparece em `/mcp list`.** Confira o diretório de trabalho da sessão, o bit de execução e o nome do arquivo.
O cabeçalho precisa de um `@description` não vazio. Mantenha todas as tags de cabeçalho juntas, acima da primeira linha em branco depois que o cabeçalho
começa ou de uma instrução executável. Só as primeiras 80 linhas são lidas. O agente padrão `assistant` tem servidores MCP; um
papel personalizado sem servidores MCP não recebe ferramentas locais.

**O script vê um argumento vazio.** Use `OCTOMIND_PARAM_SUITE`, não `SUITE`. Parâmetros opcionais podem faltar, então
forneça os padrões deles no invólucro. Mantenha a verificação de argumento obrigatório, mesmo que o cabeçalho marque `suite` como obrigatório.

**O invólucro funciona à mão, mas não acha os arquivos do projeto na sessão.** Caminhos relativos resolvem a partir do diretório de trabalho
da sessão, não de `.agents/tools/`. Inicie o Octomind na raiz do projeto ou use a variável de ambiente `OCTOMIND_WORKDIR`
fornecida dentro do invólucro.

**Um script longo estoura o tempo.** A execução de ferramentas locais tem timeout de 300 segundos. Divida a operação em verificações limitadas ou
use o seu sistema de jobs existente para trabalhos mais longos. Um comentário `timeout` no cabeçalho do script não configura esse limite.

## Veja também

- [Ferramentas locais](../usage/17-local-tools.pt-br.md)
- [Ferramentas MCP](../usage/07-mcp-tools.pt-br.md)
- [Comandos de sessão](../reference/02-session-commands.pt-br.md)
- [Sessões](../usage/05-sessions.pt-br.md)
