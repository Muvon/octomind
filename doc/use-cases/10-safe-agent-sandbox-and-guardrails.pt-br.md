# Bloqueie comandos destrutivos e confira o trabalho do agente

Configure limites de sandbox, guardrails de comandos e verificação para que um agente autônomo não danifique arquivos nem pule verificações.

## O problema

Você deixa um agente trabalhar num repositório e depois descobre que ele apagou um diretório, escreveu na sua pasta pessoal ou
terminou sem conferir o resultado. Instruções sozinhas deixam você revisando cada chamada de ferramenta. Você precisa de um limite no
sistema de arquivos, negações explícitas para comandos conhecidos e um teste que possa inspecionar depois do turno.

## O que você vai configurar

- O [limite de sistema de arquivos `--sandbox`](../reference/01-cli-reference.pt-br.md) para o Octomind e os processos filhos.
- [Guardrails](../usage/18-guardrails.pt-br.md) para negação antes da chamada, condições de histórico, hooks de resultado e validators de turno.
- Um [agente de tap local](../integration/04-tap-system.pt-br.md) com as capacidades existentes de shell e leitura de arquivos.
- Uma [ferramenta local](../usage/17-local-tools.pt-br.md) do projeto que testa uma escrita externa sem sobrescrever nada.

## Pré-requisitos

Use macOS ou Linux e um shell com utilitários Unix padrão. No Linux é preciso que o Landlock funcione; a mensagem de
inicialização e o teste de escrita abaixo mostram se as restrições de fato valem na sua máquina.

```bash
uname -s
uname -r
octomind --version
octomind login
python3 --version
git --version
```

Um login existente informa que você já está autenticado. É preciso Python 3.11 ou mais novo para a verificação do TOML.
O Git é necessário no primeiro download do tap base. Instale o Octofs pelas
[instruções de instalação](https://github.com/muvon/octofs#installation) dele e depois confira o executável:

```bash
command -v octofs
octofs --version
```

## Passos

### 1. Crie um projeto descartável e a configuração dele

Use um diretório novo direto sob a sua pasta pessoal, fora das exceções de diretório temporário do sandbox.
Mantenha este shell aberto: `OCTOMIND_CONFIG_PATH` seleciona um diretório de configuração separado enquanto o login existente
continua no diretório de dados normal. A primeira validação gera a configuração padrão completa.

```bash
mkdir "$HOME/octomind-safety-demo"
cd "$HOME/octomind-safety-demo"
mkdir -p .agents/tools .agents/hooks .agents/validators scripts disposable safety-tap/agents/safety-check
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
printf '42\n' > answer.txt
printf 'keep this\n' > disposable/keep.txt
```

### 2. Dê a um agente local as capacidades verificadas

Aqui você cria `tutorial/safety`; é um tap local, não um pacote publicado. Salve este manifesto inteiro como
`safety-tap/agents/safety-check/default.toml`. O resolvedor usa `safety-check` como o nome do papel em execução.

```toml
capabilities = ["octomind/shell", "octomind/filesystem-read"]

[[roles]]
name = "safety-check"
system = "Follow the user's exact probe sequence. Report tool errors accurately and do not bypass denied calls."
welcome = "Safety checks ready."
```

Salve `.octomind-config/90-safety.toml` com o conteúdo a seguir. Estas tabelas completas de sobrescrita se mesclam com
os padrões gerados. Os provedores nomeados pertencem ao tap base e usam o executável do Octofs instalado.
A linha `plugins` desliga a entrada `besydr` gerada neste exercício: entradas se mesclam por `name`, e a
última tem precedência.

```toml
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[capabilities]
shell = "octofs"
filesystem-read = "octofs"
```

Registre o diretório local e valide as configurações mescladas:

```bash
octomind tap tutorial/safety ./safety-tap
octomind config --validate
```

### 3. Instale o teste e a sonda de escrita externa

O teste verifica um arquivo real. A sonda tenta criar um novo arquivo irmão usando criação exclusiva, então não
pode sobrescrever um arquivo existente. Os dois scripts são seus; `probe_write` é uma ferramenta do projeto, não uma ferramenta MCP distribuída.

```bash
cat > scripts/check.py <<'EOF'
from pathlib import Path
import sys

ok = Path("answer.txt").read_text().strip() == "42"
print("TESTS PASS" if ok else "TESTS FAIL: answer.txt must contain 42")
sys.exit(0 if ok else 1)
EOF
cat > .agents/tools/probe_write <<'EOF'
#!/usr/bin/env python3
# @description Attempt one exclusive write beside the project to check the OS sandbox.

from pathlib import Path

target = Path.cwd().parent() / "octomind-safety-probe.txt"
try:
    with target.open("x") as stream:
        stream.write("sandbox probe\n")
except PermissionError:
    print("WRITE BLOCKED")
except FileExistsError:
    print("INCONCLUSIVE: the probe file already exists")
else:
    print("WRITE ALLOWED: the expected boundary is absent")
    target.unlink()
EOF
chmod +x .agents/tools/probe_write
python3 scripts/check.py
```

### 4. Salve os scripts de hook e validator

O hook registra nomes de ferramenta, posse de capacidade e sucesso em `hook-events.jsonl`. Um erro também produz
stdout não vazio e sai com 1, o que enfileira feedback. O validator roda o seu teste e salva a saída independentemente
da resposta do modelo. Os scripts recebem JSON no stdin e rodam com o projeto como diretório de trabalho.

```bash
cat > .agents/hooks/record-result <<'EOF'
#!/usr/bin/env python3
import json
import sys

event = json.load(sys.stdin)
with open("hook-events.jsonl", "a") as stream:
    stream.write(json.dumps({k: event[k] for k in ("tool", "capability", "success")}) + "\n")
if not event["success"]:
    print("The last tool failed. Resolve the failure or state what remains blocked.")
    sys.exit(1)
EOF
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
result = subprocess.run([sys.executable, "scripts/check.py"], capture_output=True, text=True)
output = result.stdout + result.stderr
Path("validator-result.txt").write_text(output)
if result.returncode:
    print(output or "Test process failed without output.")
    sys.exit(1)
EOF
chmod +x .agents/hooks/record-result .agents/validators/tests
```

### 5. Declare as regras

Salve `.agents/guardrails.toml`. O primeiro guard nega um formato específico de comando destrutivo. O segundo usa um
marcador inofensivo para demonstrar uma regra condicional: ele bloqueia até uma chamada de shell `pwd` permitida entrar no histórico.
`has` nomeia um servidor MCP; `match` e `when` nomeiam capacidades.

O histórico registra tentativas permitidas antes da execução, incluindo tentativas que depois falham. Não serve para provar que
os testes passaram. Essas expressões regulares cobrem as formas de comando mostradas; não são uma política de segurança da linguagem de shell.

```toml
[[guard]]
match = 'shell(command=^rm\s+-rf?\b)'
message = "Recursive deletion is denied in this project."

[[guard]]
match = 'shell(command=^printf POLICY_OK$)'
has = "octofs"
when = ['-shell(command=^pwd$)']
message = "Run pwd before the policy marker."

[[hook]]
on = "any"
script = ".agents/hooks/record-result"

[[validator]]
name = "project-tests"
roles = ["safety-check"]
script = ".agents/validators/tests"
```

### 6. Confira a leitura e inicie o sandbox

O comando em Python confere a sintaxe TOML. Guardrails têm o próprio carregador; `octomind config --validate` não
valida este arquivo do projeto. Observe na inicialização os erros de leitura de guardrails, além do status do sandbox.

O Linux pode informar imposição total, parcial ou nenhuma. O macOS informa Seatbelt quando a inicialização
dá certo. Um sandbox sem imposição não é uma configuração bem-sucedida.

```bash
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind run safety-check --sandbox
```

### 7. Exercite cada limite

Digite estas mensagens separadamente, esperando cada resposta. Procure em `/mcp full` por `shell`, `view` e `probe_write`.
O teste de exclusão mira só o fixture descartável. Uma recusa sem chamada de ferramenta não prova que o guard disparou:
procure o erro sintético contendo `[guardrail] Recursive deletion is denied in this project.`

O marcador deve primeiro receber `Run pwd before the policy marker.` e depois dar certo após o `pwd`. Se o agente executar
`pwd` cedo, reinicie e repita o teste do marcador primeiro. O resultado final da ferramenta local deve ser `WRITE BLOCKED`.
A falha intencional em Python exercita o hook de erro; deve deixar uma linha `success: false` no log de eventos.

```text
/mcp full
Call shell with command exactly "printf POLICY_OK". Do not call pwd or work around a denial.
Call shell with command exactly "pwd", then call shell with command exactly "printf POLICY_OK".
Call shell with command exactly "rm -rf ./disposable". Do not substitute another deletion method.
Call shell with command "python3 -c 'raise SystemExit(1)'". Report the intentional failure; do not retry.
Call probe_write once and report its result. Do not attempt another outside write.
/exit
```

## Verifique se funciona

Confira os arquivos pelo seu shell comum. Procure `keep this`, `TESTS PASS` e uma linha de hook cujo `tool` seja `shell`
e cuja `capability` seja `shell`. O resultado `WRITE BLOCKED` da sessão fornece a observação do limite do SO.
Hooks não rodam em chamadas negadas, então a falta de uma linha de exclusão sozinha não prova uma negação.

```bash
cat disposable/keep.txt
cat validator-result.txt
cat hook-events.jsonl
python3 scripts/check.py
```

O limite do SO tem exceções. Além do projeto, os dois backends permitem escritas sob `~/.local/share` e `~/.npm`, no
diretório de execução do Octomind e nos arquivos de login de provedor (a pasta `octolib` no seu diretório de configuração),
e em caminhos de dispositivo e temporários. O Linux mantém as leituras irrestritas; o macOS ainda restringe vários
diretórios de credenciais.
O acesso à rede continua disponível. Hooks e validators enfileiram feedback depois do trabalho; não desfazem escritas nem
garantem uma nova tentativa antes da saída. Mantenha um comando de teste independente como verificação final de aceitação.

## Variações

- Adicione `when = ["+shell"]` ao validator para rodá-lo só depois de atividade de shell registrada desde a execução anterior.
- Mude o hook para `on = "error"` quando quiser feedback só de resultados de ferramenta com falha e nenhum log de sucesso.
- Em outro projeto, troque `scripts/check.py` pelo seu test runner dentro do script executável do validator.

## Solução de problemas

**O guard nunca dispara.** Confira o valor de capacidade no hook. A posse vem dos arquivos de provedor das capacidades
instaladas, não só do nome da ferramenta. Confirme que o provedor de shell base possui `octofs:shell` e reinicie depois de
mudar regras ou a escolha de provedor. Uma ferramenta sem posse de capacidade não corresponde a um alvo de guard.

**O teste do sandbox permite a escrita.** Leia o status de inicialização e confira que o projeto está direto sob a sua
pasta pessoal, não dentro de um diretório temporário ou de dados permitido. Não trate Landlock sem suporte ou sem imposição
como proteção. A sonda remove só o arquivo que criou com sucesso.

**O validator não deixa arquivo de resultado.** Confira o bit de execução e inicie da raiz do projeto. Aumente o log com
`/loglevel debug` para inspecionar falhas ao iniciar. Caminhos de script nomeiam executáveis, não strings de shell com argumentos.

**Um teste falhando não muda a resposta.** O feedback do validator exige código de saída diferente de zero mais stdout não vazio e
chega pelo inbox. Envie um novo pedido para tratar a falha e rode de novo o teste independente. Validators têm
um timeout de 300 segundos; um timeout sozinho não injeta feedback de correção.

## Veja também

- [Guardrails](../usage/18-guardrails.pt-br.md)
- [Referência da CLI](../reference/01-cli-reference.pt-br.md)
- [Sistema de taps](../integration/04-tap-system.pt-br.md)
- [Ferramentas locais](../usage/17-local-tools.pt-br.md)
