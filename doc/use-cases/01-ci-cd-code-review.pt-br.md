# Revisão de código por IA automatizada em pipelines de CI/CD

Use este guia para adicionar revisões do Octomind a um pipeline de CI. Cobre prompts via stdin, resultados
estruturados e um gate em shell para PRs.

## Primeiros passos

Instale o Octomind pelo [guia de instalação](../usage/01-installation.pt-br.md) e disponibilize `git` e `jq` no
runner de CI. Autentique-se localmente e guarde a `OCTOHUB_API_KEY` gerada no gerenciador de segredos do CI:

```bash
octomind login
```

A saída do login mostra o arquivo que contém a chave. O modelo principal distribuído é `octohub:auto`; injete o segredo como
`OCTOHUB_API_KEY` no ambiente do runner. `run` recebe como argumento posicional só uma tag de papel ou tap; o prompt
vem do stdin.

## Escolha o formato de saída

Saiba estas duas coisas antes de escrever o script:

1. **`--format plain` é para pessoas lerem, não para scripts.** A resposta do assistente vem envolvida em réguas horizontais `─────`
   e com markdown renderizado por padrão; o estilo de terminal é aplicado quando o ambiente de saída suporta. Não é uma
   entrada para o `jq`.
2. **`--format jsonl` é a saída que o seu script consegue interpretar.** Emite um *stream* de objetos JSON marcados por tipo, um por linha —
   `assistant`, `cost` e (quando ocorrem) `thinking`, `tool_use`, `tool_result`, `status`. NÃO é um único objeto
   JSON. Para obter a resposta do modelo, filtre as linhas `assistant` do stream.

> **Saída estruturada:** `octomind run --schema <PATH>` carrega um JSON Schema e exige que o modelo resolvido suporte
> saída restrita por schema. `--format jsonl` continua controlando o transporte: a resposta do modelo aparece em eventos `assistant`
> dentro do stream JSONL. A imposição estrita do schema é pedida ao provedor.

> **Nota sobre agentes:** os comandos abaixo usam o agente de tap `developer`. Ele vem no tap padrão embutido
> `muvon/tap`, que é clonado no primeiro uso e depois atualizado em segundo plano. Veja [Sistema de
> taps](../integration/04-tap-system.pt-br.md).

### Básico: revisar a partir do stdin

Faça checkout do topo do pull request e busque o branch de destino. Os exemplos usam `origin/main`. Troque pela sua
ref de destino se for diferente. Num checkout raso, busque histórico suficiente para o Git achar o ancestral comum. Os três pontos
em `git diff origin/main...HEAD` comparam esse ancestral com `HEAD`, então mudanças feitas só no branch de destino ficam
fora da revisão.

No modo não interativo, o Octomind lê a mensagem **inteira** do stdin — um único stream. Não combine um pipe com uma
here-string (`<<<`); só um deles chega ao stdin, e o outro é descartado em silêncio. Monte o prompt inteiro, diff
incluído, e passe-o uma única vez por pipe:

```bash
# Feed the prompt + diff to Octomind and print a human-readable review
diff=$(git diff origin/main...HEAD) &&
  printf 'Review this diff for bugs and security issues. Cite files and lines.\n\n%s' "$diff" \
    | octomind run developer --format plain
```

A saída de `--format plain` vem emoldurada e pode ter estilo de terminal, o que serve para uma pessoa lendo o log. Use JSONL
ao extrair a resposta por programa.

## Configurar uma revisão estruturada

Crie um arquivo de schema, passe-o com `--schema`, rode com `--format jsonl` e depois extraia o payload final `assistant` do
stream:

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["summary", "issues", "approval"],
  "properties": {
    "summary": {"type": "string"},
    "issues": {
      "type": "array",
      "items": {
        "type": "object",
        "additionalProperties": false,
        "required": ["file", "line", "severity", "description"],
        "properties": {
          "file": {"type": "string"},
          "line": {"type": "integer", "minimum": 0},
          "severity": {"type": "string", "enum": ["error", "warning", "info"]},
          "description": {"type": "string"}
        }
      }
    },
    "approval": {"type": "string", "enum": ["approve", "request_changes"]}
  }
}
```

Salve isso como `review-schema.json` na raiz do repositório. Salve o script a seguir como `ci-review.sh`:

```bash
#!/bin/bash
# ci-review.sh
set -euo pipefail

diff=$(git diff origin/main...HEAD)

# Run non-interactively. jsonl is a stream of type-tagged objects, one per line.
stream=$(printf 'Review this diff for issues. Return the requested structured review.\n\n%s' "$diff" \
  | octomind run developer --schema review-schema.json --format jsonl)

# Assistant events contain complete responses. Select the last one and fail on missing/invalid JSON.
review=$(printf '%s\n' "$stream" | jq -esc '
  [.[] | select(.type == "assistant") | .content] | last | fromjson
  | if (.approval == "approve" or .approval == "request_changes") and (.issues | type == "array")
    then . else error("missing review fields") end
  | if all(.issues[]; type == "object" and (.severity | . == "error" or . == "warning" or . == "info"))
    then . else error("missing or invalid issue severity") end')

# Read the checked fields used by this gate.
approval=$(echo "$review" | jq -r '.approval')
errors=$(echo "$review" | jq '[.issues[] | select(.severity == "error")] | length')

echo "Review: $approval ($errors errors)"

if [ "$approval" = "request_changes" ] || [ "$errors" -gt 0 ]; then
  echo "$review" | jq '.issues[]'
  exit 1
fi
```

## Rodar a barreira de CI

Rode o script na raiz do repositório. Configure o job de CI para falhar se o script sair com um código de saída diferente de zero.

```bash
bash ci-review.sh
```

O script sai com 1 num pedido de mudança ou num problema de severidade `error`. `set -euo pipefail` também faz falhas de comando,
de provedor e de leitura de JSON derrubarem o job. Uma revisão `--format plain` sozinha, para pessoas, não bloqueia por
achados.

Para uma revisão em várias etapas, veja [workflows de desenvolvimento personalizados](03-custom-development-workflow.pt-br.md).

## Logs de CI limpos

Para manter a saída do CI organizada:

- O modo não interativo (`--format plain`/`jsonl` com stdin por pipe) não mostra spinner nem animações — eles só aparecem num
  terminal interativo.
- Defina `log_level = "none"` na configuração (ou `octomind config --log-level none`) para suprimir logs informativos.
- Restrinja escritas no sistema de arquivos com a flag `--sandbox` (ou `sandbox = true` na configuração). A política do SO permite a
  árvore de trabalho e os caminhos de estado/temporários específicos da plataforma descritos pela implementação do sandbox. O Octomind pode usar
  as ferramentas de arquivo e shell configuradas, não só o diff que você passa por pipe.

```bash
octomind config --log-level none
printf 'Review the current checkout for bugs. Do not edit files.\n' \
  | octomind run developer --sandbox --format jsonl
```

O sandbox restringe escritas em sistemas Linux/macOS suportados; permite caminhos de estado além do checkout. Ele não
torna o checkout somente leitura. Plataformas não suportadas avisam e seguem sem restrições de escrita; o Linux também pode
seguir sem imposição quando o Landlock não está disponível.

## Perguntas comuns

- **Por que o stdin parece vazio?** Envie por pipe um prompt não vazio. Um diff pode ser vazio, então inclua a instrução mesmo quando nenhum
  arquivo mudou. `--format` com stdin de terminal falha, a menos que você use o modo daemon.
- **Por que o `jq` falha?** Leia o JSONL como stream, selecione a última resposta `assistant` e depois interprete o `content` dela.
  Não concatene respostas separadas do assistente nem alimente o `jq` com a saída plain emoldurada.
- **Por que a requisição com schema falha?** O modelo resolvido precisa suportar saída estruturada, e o provedor precisa aceitar
  o seu schema. `--schema` lê um objeto JSON de um arquivo; não transforma o transporte plain em JSONL.

## Veja também

- [Referência de configuração](../reference/03-config-reference.pt-br.md)
- [Sistema de taps](../integration/04-tap-system.pt-br.md)
- [Workflows de desenvolvimento personalizados](03-custom-development-workflow.pt-br.md)
