# Continue corrigindo uma mudança até ela passar na revisão

Monte um loop finito de implementação, revisão independente e correção que continua trabalhando até a mudança passar na
revisão.

## O problema

Você pede a um agente que implemente uma mudança, depois descobre casos faltando na revisão e precisa copiar o feedback para outro
prompt. Uma segunda correção pode introduzir um defeito novo. Você quer que implementação, revisões independentes e rodadas de correção
sigam uma rota explícita com um ponto de parada finito.

## O que você vai configurar

- [Workflows em grafo](../usage/09-workflows.pt-br.md) com arestas condicionais e `max_transitions`.
- [Papéis separados](../usage/06-roles.pt-br.md) para editar e revisar os mesmos arquivos.
- [Ferramentas MCP externas](../usage/07-mcp-tools.pt-br.md) fornecidas pelo Octofs.
- [Saída JSONL](../usage/11-structured-output.pt-br.md) para inspecionar cada veredito.

## Pré-requisitos

Use Bash no macOS ou Linux. Instale o Python 3 e o
[Octofs pelo guia de instalação dele](https://github.com/Muvon/octofs#installation).
O Octofs fornece ferramentas de sistema de arquivos e shell; o Octomind não as traz como ferramentas embutidas.

```bash
bash --version
python3 --version
octofs --version
octofs mcp --help
octomind --version
octomind login
```

A verificação de login deve informar `already signed in`; senão, conclua o fluxo no navegador. O workflow usa
`octohub:auto`. Rode este exercício num diretório novo: as etapas de implementação e correção vão escrever um módulo Python ali.

## Passos

### 1. Crie o exercício e identifique o executável do Octofs

O comando do servidor vai usar uma variável de ambiente obrigatória. Isto resolve o executável instalado sem presumir
um caminho de instalação. Mantenha este terminal aberto para os comandos restantes:

```bash
mkdir review-loop-demo
cd review-loop-demo
export TUTORIAL_OCTOFS_BIN="$(command -v octofs)"
test -x "$TUTORIAL_OCTOFS_BIN"
octomind config --show
```

### 2. Registre o servidor e os dois papéis

Salve este acréscimo completo de configuração como `~/.local/share/octomind/config/tutorial-review-loop.toml` no macOS/Linux.
Se você sobrescreve o caminho de dados ou de configuração, salve-o ao lado da configuração base ativa.
O argumento `mcp` é o [ponto de entrada stdio documentado do Octofs](https://github.com/Muvon/octofs#quick-start).

```toml
[[roles]]
name = "tutorial-implement"
system = """
Implement the supplied request in the current directory using the available
tools. Read existing files first. Change only slug.py. Never change tests.
Run python3 -m unittest -v test_slug.py and report its actual result.
Do not claim a successful check unless you ran it successfully.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view", "tutorial-fs:text_edit", "tutorial-fs:shell"]

[[roles]]
name = "tutorial-review"
system = """
Review the actual current files against the supplied request. Use view to
read them. You cannot execute tests: distinguish source inspection from
reported test results. Follow the requested output format. For reviews,
return actionable issues, or exactly NO ISSUES. For evaluation, use PASS or FIX.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view"]

[[mcp.servers]]
name = "tutorial-fs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS_BIN}}"
args = ["mcp"]
timeout_seconds = 60
tools = ["view", "text_edit", "shell"]
```

### 3. Salve as verificações de comportamento

Salve `test_slug.py` em `review-loop-demo/`. A implementação precisa converter letras ASCII para minúsculas, trocar cada sequência de
caracteres que não são alfanuméricos ASCII por um hífen e remover hifens no começo e no fim.

```python
import unittest
from slug import slugify

class SlugTests(unittest.TestCase):
    def test_words(self):
        self.assertEqual(slugify("Hello World"), "hello-world")

    def test_punctuation(self):
        self.assertEqual(slugify("  Ship...It!! "), "ship-it")

    def test_empty(self):
        self.assertEqual(slugify(""), "")
        self.assertEqual(slugify(" !!! "), "")

    def test_digits_and_non_ascii(self):
        self.assertEqual(slugify("Release 42"), "release-42")
        self.assertEqual(slugify("café"), "caf")

if __name__ == "__main__":
    unittest.main()
```

### 4. Salve o grafo limitado

Salve `review-loop.toml` em `review-loop-demo/`. Cada folha usa uma sessão nova. Os revisores leem a árvore de trabalho atual
a cada visita, então uma correção é visível sem depender de um resumo anterior da implementação.

```toml
name = "slug-review-loop"
entry = "implement"
max_transitions = 12
max_cost = 3.0

[[steps]]
name = "implement"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Implement and test this request:\n{{input}}"

[[steps]]
name = "reviews"
parallel = true
min_success = 2
max_parallel = 2

[[steps.run]]
name = "correctness"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review correctness against:\n{{input}}"

[[steps.run]]
name = "edge_cases"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review boundary cases and unnecessary complexity:\n{{input}}"

[[steps]]
name = "verdict"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = """
Evaluate both reviews against the request. If both report NO ISSUES and
neither has an actionable concern, return exactly PASS with no other text.
Otherwise return FIX followed by every valid actionable issue. Never include
a standalone PASS line in a rejection.
Request: {{input}}
Reviews: {{reviews}}
"""

[[steps]]
name = "fix"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Apply valid review issues and rerun the tests.\nRequest: {{input}}\nVerdict: {{verdict}}"

[[edges]]
from = "implement"
to = "reviews"

[[edges]]
from = "reviews"
to = "verdict"

[[edges]]
from = "verdict"
to = "$end"
when = { matches = "(?m)^PASS\\s*$" }

[[edges]]
from = "verdict"
to = "fix"

[[edges]]
from = "fix"
to = "reviews"
```

### 5. Valide as rotas e inspecione o acesso às ferramentas

As arestas (as rotas entre etapas) que saem de uma etapa são testadas na ordem do arquivo. A primeira correspondência tem precedência; a aresta incondicional final é o fallback obrigatório.
Sem `when.output`, a correspondência examina o nó que acabou de concluir, aqui `verdict`.

O `(?m)^PASS\s*$` do template corresponde a uma linha `PASS` sozinha em qualquer ponto da resposta, inclusive numa rejeição longa.
Diferencia maiúsculas de minúsculas e não entende o sentido do veredito. Por isso o prompt do avaliador proíbe uma linha
`PASS` na rejeição. Se você definir `contains` e `matches`, qualquer um dos testes pode escolher a aresta; eles não são combinados com E.

Confira que o plano mostra o modo grafo, a entrada `implement`, a saída condicional e o fallback para `fix`:

```bash
octomind config --validate
octomind workflow review-loop.toml --dry-run
octomind run tutorial-review
```

Inspecione as ferramentas ativas. Em `tutorial-fs`, o revisor deve ver só `view`; depois saia da sessão de inspeção:

```text
/mcp full
/exit
```

### 6. Rode o ciclo de implementação e revisão

O contador mede as execuções de nós de nível superior, incluindo visitas repetidas. Uma primeira passagem bem-sucedida custa três
visitas: `implement`, `reviews`, `verdict`. Cada ciclo de correção acrescenta mais três. Os revisores paralelos contam como um nó do
grafo, embora cada um faça as próprias chamadas de modelo. Esgotar o limite sai com erro; não é uma revisão aceita.

Rode de `review-loop-demo/` para todo filho ver os mesmos arquivos. O limite de custo é conferido depois do trabalho concluído,
não como um teto rígido em requisições em andamento:

```bash
printf '%s\n' \
  'Create slug.py exporting slugify(text). Lowercase ASCII letters; replace runs outside a-z and 0-9' \
  'with one hyphen; trim edge hyphens. Use only the standard library. Preserve test_slug.py.' \
  | octomind workflow review-loop.toml --format jsonl > review.jsonl
```

## Verifique se funciona

Rode as verificações independentes. Espere quatro testes passando e `OK`; depois inspecione a última resposta do avaliador. A verificação
exata de `PASS` abaixo é mais estrita que a regex multilinha do template do workflow.

```bash
python3 -m unittest -v test_slug.py && python3 - <<'PY'
import json
from pathlib import Path
with Path("review.jsonl").open(encoding="utf-8") as stream:
    events = [json.loads(line) for line in stream]
verdicts = [e["content"] for e in events if e["type"] == "assistant" and e["step"] == "verdict"]
if not verdicts or verdicts[-1].strip() != "PASS":
    raise SystemExit(f"Expected a final PASS verdict, got {verdicts!r}")
if events[-1]["type"] != "cost":
    raise SystemExit("Missing final cost event")
print(f"Accepted after {len(verdicts)} evaluation(s)")
PY
```

## Variações

- **Exija um veredito na resposta inteira.** Troque o padrão da aresta por `\APASS\s*\z`, codificado numa string literal TOML
  como `'\APASS\s*\z'`. As âncoras absolutas da regex do Rust impedem que uma linha `PASS` dentro de outro texto corresponda.
- **Permita um único ciclo de correção.** Defina `max_transitions` como `6`: três nós na primeira passagem e três numa correção.
  O workflow falha se o sexto nó ainda encaminhar para outra correção.
- **Use as verificações do seu repositório.** Mude o papel, o pedido e os prompts dos revisores juntos, incluindo o escopo de edição
  permitido e o comando exato de teste. Mantenha o acesso a arquivos dos revisores separado das ferramentas do editor.

## Solução de problemas

**O servidor não inicia.** Exporte de novo `TUTORIAL_OCTOFS_BIN` no terminal que inicia o workflow e confira-o com
`test -x "$TUTORIAL_OCTOFS_BIN"`. O marcador `{{ENV:TUTORIAL_OCTOFS_BIN}}` precisa resolver para um caminho de executável não vazio.

**O grafo atinge o limite.** Leia os vereditos salvos e corrija o problema recorrente antes de rodar de novo. Aumentar o
limite permite mais trabalho, mas não prova progresso. Arquivos escritos antes da falha continuam no diretório.

**O grafo aceita uma rejeição que contém PASS.** Use a variação de regex de resposta inteira e inspecione o veredito completo.
A correspondência é textual; não consegue inferir que o texto ao redor contradiz a linha que correspondeu.

**O agente diz que os testes passaram, mas a sua verificação falha.** Trate o comando de teste local como o resultado observável. Inspecione
`slug.py` e a saída da ferramenta; não equipare um veredito de modelo ou uma saída bem-sucedida de workflow à execução dos testes.

## Veja também

- [Workflows](../usage/09-workflows.pt-br.md)
- [Papéis](../usage/06-roles.pt-br.md)
- [Ferramentas MCP](../usage/07-mcp-tools.pt-br.md)
- [Saída estruturada](../usage/11-structured-output.pt-br.md)
