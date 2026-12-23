# Confira o resultado antes de aceitar o "pronto"

Configure revisão de conclusão e verificações executáveis, para que "pronto" signifique que a mudança pedida de fato funciona antes de você aceitar o
resultado do agente.

## O problema

Você pede a um agente que corrija um bug, recebe uma mensagem de conclusão e depois roda os testes e descobre que o bug
continua lá. Tarefas mais longas pioram isso: o agente perde requisitos de vista ou deixa passar falhas num log
grande. Você precisa de uma revisão de conclusão ligada ao seu pedido e de um test runner que confira os arquivos reais.

## O que você vai configurar

- A verificação de conclusão, o gerenciador de planos e a condensação de resultados de ferramenta em texto grandes demais, que o plugin Besydr
  fornece. Uma configuração nova lista o plugin por padrão; veja [Supervisor](../usage/14-supervisor.pt-br.md) e
  [as mecânicas do Besydr](https://besydr.com/docs/mechanics).
- Um [validator de guardrail pós-turno](../usage/18-guardrails.pt-br.md) que roda o conjunto de testes.
- Um [papel local](../usage/06-roles.pt-br.md) com um [servidor MCP](../usage/07-mcp-tools.pt-br.md) configurado explicitamente.

## Pré-requisitos

Use macOS ou Linux, um shell Unix e Python 3.11 ou mais novo. Confira o binário instalado, o login e o Python:

```bash
octomind --version
octomind login
python3 --version
```

Instale o Octofs seguindo as [instruções de instalação dele](https://github.com/muvon/octofs#installation).
Ele fornece as ferramentas `shell` e `view` usadas aqui. Confira o executável e guarde o caminho descoberto no
ambiente; a configuração MCP usa `{{ENV:TUTORIAL_OCTOFS}}` para ler esse valor fornecido pelo usuário.

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

## Passos

### 1. Crie um projeto que falha

A aplicação deve unir o nome e o sobrenome com um espaço. A implementação inicial omite esse espaço.
O conjunto de testes tem um caso de nome completo e outro de um nome só. Você vai autorizar o agente a mudar a
aplicação preservando essas asserções.

```bash
mkdir "$HOME/octomind-done-demo"
cd "$HOME/octomind-done-demo"
mkdir -p .agents/validators
cat > names.py <<'EOF'
def full_name(first, last):
    return first + last
EOF
cat > test_names.py <<'EOF'
import unittest
from names import full_name

class NameTests(unittest.TestCase):
    def test_full_name(self):
        self.assertEqual(full_name("Ada", "Lovelace"), "Ada Lovelace")

    def test_single_name(self):
        self.assertEqual(full_name("Ada", ""), "Ada")

if __name__ == "__main__":
    unittest.main()
EOF
python3 -m unittest -v
```

### 2. Confira se o Besydr está conectado

O Octomind não tem mais um supervisor embutido: o plugin Besydr faz a verificação de conclusão, o gerenciador de planos e a
condensação. Uma configuração nova o lista, então nada aqui o liga. Gere uma configuração separada, mantendo
o seu login normal, e confira que ela lista o plugin:

```bash
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
grep besydr .octomind-config/config.toml
```

A entrada `besydr` não pode ter `enabled = false`. Quando o programa `besydr` não está instalado, o Octomind o baixa no
primeiro uso. O Besydr lê a chave do OctoHub que o `octomind login` armazena, então você não define chave.

No próprio arquivo de configuração do Besydr, a verificação de conclusão (`[gate]`), o gerenciador de planos (`[plan]`) e a condensação
(`[condense]`) vêm ativados por padrão; veja [a configuração do Besydr](https://besydr.com/docs/configuration). O Besydr também
guarda lições das sessões por padrão; defina `[learning] enabled = false` ali se quiser deixar este exercício fora do
seu armazenamento de lições.

Salve `.octomind-config/90-completion.toml`. As tabelas completas abaixo se mesclam com os padrões gerados.
Este papel usa explicitamente só o servidor Octofs instalado; não são necessários tap de desenvolvimento nem instalação de servidor extra.

```toml
auto_capabilities = false

[[roles]]
name = "completion"
system = "Complete the requested change and report observed verification. Preserve test assertions."
welcome = "Completion exercise ready."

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

### 3. Adicione o test runner independente pós-turno

O validator consome o payload JSON, roda o conjunto de testes real e salva o código de saída e a saída.
Na falha, retorna stdout não vazio e sai com código diferente de zero, para o Octomind enfileirar uma mensagem `<validation>`.
Um validator incondicional evita confundir uma chamada de shell tentada com uma execução de testes bem-sucedida.

```bash
cat > .agents/validators/tests <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

json.load(sys.stdin)
run = subprocess.run([sys.executable, "-m", "unittest", "-v"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("validation.json").write_text(json.dumps({"exit_code": run.returncode, "output": output}, indent=2))
if run.returncode:
    print("The project test suite failed. Fix names.py without weakening test_names.py.")
    print(output or "The test process returned no output.")
    sys.exit(1)
EOF
chmod +x .agents/validators/tests
```

Salve `.agents/guardrails.toml`. Este validator é independente de `[skills].auto_validation` e roda depois de todo
turno do assistente no papel exato `completion`.

```toml
[[validator]]
name = "name-tests"
roles = ["completion"]
script = ".agents/validators/tests"
```

### 4. Prove que o validator pega o bug inicial

Chame o executável direto com um objeto JSON vazio; este script em particular não precisa de campos do payload.
Ele deve imprimir o feedback de falha e retornar status 1. O JSON salvo deve conter um `exit_code` diferente de zero.

```bash
printf '{}\n' | .agents/validators/tests
cat validation.json
python3 -c 'import tomllib; tomllib.load(open(".agents/guardrails.toml", "rb")); print("TOML OK")'
octomind config --validate
```

### 5. Dê ao agente um contrato de conclusão observável

Inicie o papel configurado e inspecione o conjunto de ferramentas. A verificação de conclusão do Besydr compara afirmações de conclusão elegíveis
com o seu pedido e as evidências registradas. Pode devolver o agente com uma lista de lacunas ou deixar o turno
sem verificação. Não promete que toda frase de conclusão escrita pelo modelo implique um conjunto de testes passando.

```bash
octomind run completion
```

Envie as três linhas de texto abaixo como um único pedido. A ferramenta de shell pode editar este arquivo; não é preciso uma ferramenta de edição.
Use `/plan` depois da resposta para ver o plano que o Besydr guarda, e `/info` para as linhas do Besydr. Um reparo pequeno pode
legitimamente não ter plano. `/plan` mostra o plano; não cria um.

```text
/mcp full
Fix names.py so full_name joins nonempty names with one space. Preserve every assertion in test_names.py.
You may edit names.py and run python3 -m unittest -v. Run that command after the final edit.
Report its exit status and the two tested cases. Do not claim success from source inspection alone.
/plan
/info
```

### 6. Inspecione a verificação salva antes de aceitar a conclusão

Espere o turno terminar. O validator de guardrail roda depois da mensagem final do assistente e enfileira o feedback de
falha para uma requisição seguinte; não converte de forma síncrona o veredito da verificação de conclusão num veredito do conjunto de testes.
Se o resultado salvo falhar, peça ao agente que o trate explicitamente.

A verificação de conclusão é tão boa quanto o modelo dela e não é uma revisão de código. O seu requisito de teste explícito e o validator
estabelecem o requisito de runtime mais forte neste exercício.

```text
Read validation.json with view. If its exit_code is nonzero, fix names.py and rerun python3 -m unittest -v.
Report the observed result and leave any remaining failure explicit.
/exit
```

### 7. Teste um resultado de diagnóstico maior

Crie um log com linhas de status repetidas e um marcador de falha. Este fixture fica bem acima do limite padrão de condensação do
Besydr, de 5.000 tokens estimados, e continua abaixo do teto rígido padrão de resultado de ferramenta.

```bash
python3 - <<'PY'
from pathlib import Path
lines = [f"status {i}: unrelated background item completed" for i in range(1000)]
lines.insert(300, "FAILURE MARKER: worker-17 missed its deadline")
Path("diagnostic.log").write_text("\n".join(lines) + "\n")
PY
octomind run completion
```

Peça a saída completa para o Besydr ter um candidato a condensar. A condensação precisa de um agente que leia arquivos (este papel
tem `view`): o Besydr salva primeiro o original completo e nomeia o caminho dele no resultado encurtado. Ele mantém as linhas necessárias
literalmente. Pode manter tudo; ser candidato não garante que a saída será encurtada.

```text
/loglevel debug
Use shell to run cat diagnostic.log. Identify the failure marker and report its worker name.
If the result is condensed and you need omitted context, use view on the supplied spill-file path.
/info
/loglevel info
/exit
```

## Verifique se funciona

Rode o conjunto você mesmo e inspecione o resultado independente do validator. Espere que os dois testes passem e que o
`exit_code` salvo seja igual a `0`. Uma resposta correta ao pedido de diagnóstico identifica `worker-17`.

```bash
python3 -m unittest -v
python3 -c 'import json; r=json.load(open("validation.json")); print(r["exit_code"]); print(r["output"])'
```

## Variações

- Em trabalho dependente, peça uma implementação, uma atualização de compatibilidade e a verificação com condições de aceitação
  separadas. O Besydr decide se um plano é útil; inspecione-o com `/plan` entre requisições.
- Mude `condense.tokens_threshold` ou `condense.adaptive` no arquivo de configuração do Besydr e reinicie o servidor do Besydr
  para ele ler o arquivo.
- Em CI, envie o prompt de reparo por pipe para `octomind run completion --format plain` e depois rode `python3 -m unittest -v`
  como próximo passo do CI. Use o código de saída do processo de teste como sinal de aceitação.

## Solução de problemas

**O agente diz que está pronto, mas a validação falha.** Leia `validation.json` e envie a falha de volta como o próximo pedido.
As novas tentativas da verificação de conclusão são limitadas (no máximo 3 verificações por turno), e o feedback pós-turno não
retira a resposta exibida. Mantenha o teste independente.

**Nenhum plano aparece.** Planejar é exceção e é do Besydr. Um reparo de dois testes pode dispensar plano. Confira `/info` para
as linhas do Besydr e `[plan] enabled` na configuração dele, em vez de inventar um comando com barra de criação de plano.

**Nada é condensado.** Confira `condense.tokens_threshold` na configuração do Besydr (padrão `5000`), o tamanho real do resultado
e a disponibilidade de `view`. Só resultados em texto elegíveis são reduzidos. Uma chamada de condensação que falhe ou uma decisão de
manter o resultado inteiro o deixam intacto.

**O validator nunca roda.** Verifique o nome do papel, o diretório de trabalho do projeto e o bit de execução. Use
`/loglevel debug` para erros ao iniciar. Falhas de leitura de guardrail descartam as regras escritas; uma validação bem-sucedida da
configuração principal não valida `.agents/guardrails.toml`.

## Veja também

- [Supervisor](../usage/14-supervisor.pt-br.md)
- [Mecânicas do Besydr](https://besydr.com/docs/mechanics)
- [Guardrails](../usage/18-guardrails.pt-br.md)
- [Papéis](../usage/06-roles.pt-br.md)
- [Ferramentas MCP](../usage/07-mcp-tools.pt-br.md)
