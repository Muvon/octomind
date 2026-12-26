# Aplique as convenções do projeto sem repeti-las a cada sessão

Empacote convenções do projeto como instruções permanentes, skills reutilizáveis e verificações executáveis que valem em toda sessão relevante.

## O problema

Você vive corrigindo as mesmas mudanças: nomes de funções auxiliares no estilo errado, código de domínio importando bibliotecas de transporte,
e o agente chama de pronta uma implementação apenas plausível. Repetir as regras em cada prompt leva tempo e ainda
deixa lacunas. Você precisa de instruções permanentes do projeto, uma skill que ative no trabalho relevante e uma verificação executável.

## O que você vai configurar

- Instruções [`AGENTS.md` do projeto](../usage/03-configuration.pt-br.md) carregadas no início da sessão.
- Uma [skill com dono por namespace e regras de ativação por conteúdo](../usage/15-skills.pt-br.md).
- Um [tap local](../integration/04-tap-system.pt-br.md) (uma pasta de agentes e skills que o Octomind carrega) com a skill
  e o validator dela, um script que verifica o resultado.
- [Inspeção e alternância com `/skill`](../reference/02-session-commands.pt-br.md).
- Um [servidor MCP](../usage/07-mcp-tools.pt-br.md) configurado explicitamente para ler arquivos e rodar comandos.

## Pré-requisitos

Use macOS ou Linux, um shell Unix e Python 3.11 ou mais novo:

```bash
octomind --version
octomind login
python3 --version
```

Instale o Octofs pelas [instruções de instalação](https://github.com/muvon/octofs#installation) dele.
Confira o executável e exporte o caminho descoberto para o valor `{{ENV:TUTORIAL_OCTOFS}}` da configuração:

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

Nenhum pacote remoto de skills é necessário. Você escreve o tap local e a skill dele abaixo.

## Passos

### 1. Crie o projeto e as instruções permanentes

O fixture tem uma função de rótulo de cliente que preserva, errado, os espaços ao redor. A fronteira do projeto
é simples: `domain.py` contém funções puras, e os nomes usam snake_case.

```bash
mkdir "$HOME/octomind-conventions-demo"
cd "$HOME/octomind-conventions-demo"
mkdir -p project-tap/agents/conventions/skills/customer-domain
cat > domain.py <<'EOF'
def customer_label(customer_name):
    return customer_name
EOF
cat > AGENTS.md <<'EOF'
Keep domain.py independent of transport, database, and filesystem code.
Preserve the public customer_label(customer_name) function.
Change only domain.py for this exercise. Do not weaken check_conventions.py.
Run python3 check_conventions.py after your final edit and report its result.
EOF
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. Escreva uma definição executável das convenções

Esta verificação inspeciona cada nome de função e parâmetro, rejeita imports no módulo de domínio e verifica o comportamento do
rótulo de cliente. Ela confere o arquivo resultante, então uma resposta final bem escrita não a satisfaz sozinha.

A execução inicial precisa falhar, porque `customer_label("  Ada  ")` retorna espaços ao redor.

```bash
cat > check_conventions.py <<'EOF'
import ast
from pathlib import Path
import re
import runpy
import sys

def check():
    tree = ast.parse(Path("domain.py").read_text())
    for node in ast.walk(tree):
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            raise ValueError("domain.py must remain import-free")
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.name):
                raise ValueError("function names must use snake_case")
        if isinstance(node, ast.arg):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.arg):
                raise ValueError("parameter names must use snake_case")
    namespace = runpy.run_path("domain.py")
    label = namespace["customer_label"]
    if label("  Ada  ") != "Ada":
        raise ValueError("customer_label must strip surrounding whitespace")
    if label(customer_name="Ada Lovelace") != "Ada Lovelace":
        raise ValueError("customer_label must preserve internal spaces")

try:
    check()
except Exception as error:
    print(f"CONVENTIONS FAIL: {error}")
    sys.exit(1)
print("CONVENTIONS PASS")
EOF
python3 check_conventions.py
```

### 3. Escreva a skill e a regra de ativação

Salve `project-tap/agents/conventions/skills/customer-domain/SKILL.md` com o conteúdo exato abaixo.
O diretório e o nome no frontmatter precisam coincidir. `name` e `description` são obrigatórios.

O caminho da skill a liga ao namespace `conventions`, igual ao nome do papel local que você vai criar.
Omita `domains:` na skill de tap. As duas verificações numa mesma linha de regra são E:
`domain.py` precisa existir e o novo pedido do usuário precisa conter a palavra `customer`. Linhas de regra separadas seriam OU.

```markdown
---
name: customer-domain
description: Implement customer domain functions with the project's naming and dependency conventions.
rules:
  - file(domain.py) content(customer)
---
Keep domain.py import-free. Put transport and persistence work outside this module.
Use snake_case for every function name and parameter.
Preserve customer_label(customer_name); strip surrounding whitespace and keep internal spaces.
Read the current implementation before editing it.
Run python3 check_conventions.py after the final edit.
Report the observed result. Do not claim a check passed from reading its source.
```

Confira se salvou um arquivo não vazio no caminho de descoberta:

```bash
test -s project-tap/agents/conventions/skills/customer-domain/SKILL.md
```

### 4. Adicione o validator da skill dentro do tap

Salve o script com o comando abaixo. Validators de skill recebem `assistant` como primeiro argumento e o texto final
do assistente no stdin. Este validator consome esse texto e depois confere o projeto real.

Quando ele sai com código diferente de zero e imprime um erro no stderr (ou no stdout, se o stderr estiver vazio), o
Octomind devolve esse texto ao agente para corrigir. Exit 0 zera o contador de falhas da skill. O `skill-validation.json`
mostra qual verificação rodou.

```bash
cat > project-tap/agents/conventions/skills/customer-domain/validate <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

sys.stdin.read()
run = subprocess.run([sys.executable, "check_conventions.py"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("skill-validation.json").write_text(
    json.dumps({"exit_code": run.returncode, "output": output}, indent=2)
)
if run.returncode:
    print(output or "The convention check failed without output.", file=sys.stderr)
    sys.exit(1)
EOF
chmod +x project-tap/agents/conventions/skills/customer-domain/validate
printf 'Proposed change.\n' | project-tap/agents/conventions/skills/customer-domain/validate assistant
```

### 5. Ative a ativação e a validação automáticas

Salve `.octomind-config/90-conventions.toml`. Esta tabela `[skills]` completa liga os dois mecanismos com um
timeout de script de 60 segundos e um teto de três falhas por skill. O campo de timeout de ativação é reservado; a
regra de arquivo/conteúdo mostrada é avaliada no próprio processo.

```toml
auto_capabilities = false

[skills]
auto_activation = true
auto_validation = true
activation_timeout = 3
validation_timeout = 60
max_retries = 3

[[roles]]
name = "conventions"
system = "Follow project instructions and active skills. Make the requested change and verify the result."
welcome = "Convention exercise ready."

[roles.mcp]
server_refs = ["octofs"]
allowed_tools = ["octofs:shell", "octofs:view"]

[[mcp.servers]]
name = "octofs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS}}"
args = ["mcp"]
timeout_seconds = 300
tools = []
```

Registre `project-tap` como um tap local com o nome `tutorial/conventions`. O Octomind hoje só roda validators de skills que
estão em taps. O mesmo script em `.agents/skills` não rodaria.

```bash
octomind tap tutorial/conventions ./project-tap
octomind config --validate
octomind run conventions
```

### 6. Confira a ativação automática e faça o reparo

Envie o pedido como uma única mensagem. A ativação automática precisa de ao menos oito caracteres que não são espaço, e esta
regra precisa da palavra `customer`. Quando a skill ativa, as instruções dela são adicionadas ao contexto do modelo.

Depois da resposta, `/skill` deve mostrar `customer-domain` como ativa. Procure a saída da ferramenta da verificação de convenções
e depois inspecione o resultado salvo do validator em "Verifique se funciona".

```text
/mcp full
Fix the customer label function so it strips surrounding whitespace and preserves internal spaces.
/skill
/exit
```

### 7. Confira a ativação manual numa sessão nova

Inicie o papel de novo. As instruções do `AGENTS.md` do projeto carregam independentemente da ativação de skills.

```bash
octomind run conventions
```

Antes de enviar uma tarefa, ligue a skill exata e liste-a. A ativação manual não avalia as regras. Na sessão `conventions`, use o nome sozinho para ativar a skill com o validator.
Digitar a mesma alternância exata de novo a desliga. Listar com `/skill` não alterna nada.

```text
/skill customer-domain
/skill
Explain the active naming and dependency rules, then run python3 check_conventions.py without editing files.
/exit
```

## Verifique se funciona

Rode a verificação independente e inspecione o registro gravado pelo validator da skill. Espere `CONVENTIONS PASS` e
um `exit_code` salvo igual a `0`. A entrada ativa em `/skill` prova o carregamento; o arquivo JSON prova que o script rodou.

```bash
python3 check_conventions.py
python3 -c 'import json; r=json.load(open("skill-validation.json")); print(r["exit_code"]); print(r["output"])'
```

## Variações

- Em skills só de instruções, use `.agents/skills/customer-domain/SKILL.md` e omita o validator. Skills de projeto
  suportam ativação automática com `domains: conventions` no frontmatter; a busca automática de validator
  ainda exige um tap.
- Pré-carregue a skill registrada com `OCTOMIND_SKILLS=customer-domain octomind run conventions`. Isso pula as regras de
  ativação e usa nomes exatos de skills separados por vírgula.
- Troque a verificação de conteúdo por `content(review)` para ativar em pedidos de revisão, ou adicione uma segunda linha de regra
  para outro gatilho. Mantenha a skill de tap sob o namespace do papel (a tag antes de qualquer `:`).

## Solução de problemas

**A skill é listada, mas nunca ativa.** Confira o diretório dono, a regra e a coincidência entre nome do diretório e do frontmatter.
Reinicie depois de adicionar a skill. A ativação automática pula mensagens com menos de oito caracteres que não são
espaço, como "ok".

**O validator nunca roda.** Mantenha `validate` dentro do tap registrado, ative `auto_validation` e torne o script
executável. `/loglevel debug` mostra erros de início e timeout; esses erros não geram feedback de correção sozinhos.

**O agente para de receber correções.** Depois de três falhas registradas, o validator de skill deste exemplo para de
tentar de novo. Corrija o problema de base e inicie uma sessão nova. Um código de saída diferente de zero sem saída capturada não produz feedback.

**Carrega o corpo de outra skill.** Taps têm precedência sobre os diretórios de skills de projeto e globais pelo nome no frontmatter. Use um
nome de skill único e igual ao diretório. O metadado `allowed-tools` não concederia permissões MCP.

## Veja também

- [Configuração e instruções do projeto](../usage/03-configuration.pt-br.md)
- [Skills](../usage/15-skills.pt-br.md)
- [Sistema de taps](../integration/04-tap-system.pt-br.md)
- [Comandos de sessão](../reference/02-session-commands.pt-br.md)
- [Ferramentas MCP](../usage/07-mcp-tools.pt-br.md)
