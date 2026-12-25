# Adicionar um motor: conecte outro programa de programação ao Octomind

Conecte um programa de programação para que todo cliente do `octomind server` possa executar sessões nele. Um programa que fala o
Agent Client Protocol precisa de um arquivo Rust, uma linha de tabela, conversas gravadas e testes; nenhum cliente muda.

Um **motor** é o programa que responde uma sessão. O Octomind é um e comanda cinco motores externos: Claude Code,
Codex, Antigravity, OpenCode e Pi. O que um cliente vê deles está em
[Motores externos](../integration/06-outside-engines.pt-br.md).

O **Agent Client Protocol (ACP)** é JSON-RPC sobre a entrada e a saída de um programa. Aqui o Octomind é o cliente e o
programa é o agente. Quando um editor executa `octomind acp`, é o contrário; esse código fica em `src/acp/` e não tem
nada a ver com esta página.

## Como as partes se encaixam

```mermaid
flowchart LR
    client["App"] <-->|"WebSocket frames"| session["Session<br/>engine_session.rs"]
    session <-->|"requests, events"| driver["Driver<br/>acp/ or claude.rs"]
    driver <-->|"the program's own protocol<br/>over stdin and stdout"| program["Coding program"]
    session --> translate["Translator<br/>translate.rs"]
    program -->|"starts"| pipe["octomind engine-tools"]
    pipe <-->|"local socket"| tools["Tool server<br/>tools.rs"]
```

| Parte | Arquivo | O que ela sabe |
|-------|---------|----------------|
| Tabela de motores | `src/engine/mod.rs` | Id, nome e programas de cada motor, e qual driver o executa. Também define o que passa entre sessão e driver: `Launch`, `Request` e `Event` |
| Processo | `src/engine/process.rs` | Iniciar e encerrar um programa, seu ambiente, a última linha da saída de erro |
| Driver ACP | `src/engine/acp/mod.rs` | O protocolo comum a todos os programas ACP |
| Dialeto | `src/engine/acp/<id>.rs` | O que um programa ACP faz do próprio jeito |
| Driver do Claude Code | `src/engine/claude.rs` | O stream de linhas JSON próprio do Claude Code |
| Tradutor | `src/engine/translate.rs` | Transforma eventos nos quadros que os clientes conhecem. Junta texto e encurta passos longos |
| Servidor de ferramentas | `src/engine/tools.rs` | Entrega ao programa as ferramentas dos servidores MCP da sessão |
| Sessão | `src/websocket/engine_session.rs` | Turnos, parada, retomada, programas ociosos, o registro em disco |

Só um driver ou um dialeto pode saber qual programa está rodando. Se um programa novo parece exigir mudança no tradutor
ou na sessão, o evento que ele informa provavelmente é o errado.

Um turno funciona assim:

1. A sessão inicia o programa com um `Launch`: pasta, instruções, servidor de ferramentas, modelo, esforço e o id da
   conversa a continuar, se houver.
2. Ela envia `Request::Prompt`.
3. O driver informa `Event`s: `Text`, `Thought`, `Step`, `Question`. Um `Step` é sempre enviado inteiro, como está no momento.
4. `Event::TurnEnded` fecha o turno com um resultado e os tokens. A sessão envia o quadro `cost`.

O driver envia `Event::Conversation` quando o programa já tem a conversa em disco. A partir daí a sessão pode encerrar
o programa a qualquer momento e continuar depois por esse id.

As ferramentas chegam a todo programa do mesmo jeito. O programa inicia `octomind engine-tools` como um servidor MCP local. Esse
comando só repassa bytes ao servidor em execução, que faz a chamada. O endereço dele e um token secreto estão no
ambiente dele.

## O que um programa precisa saber fazer

| Requisito | Por quê |
|-----------|---------|
| Receber mensagens no stdin e responder no stdout, por mais de um turno | Um programa atende uma conversa até ficar ocioso e sua memória ser necessária |
| Trabalhar sem pedir permissão, por uma flag, uma configuração ou um modo | Pode não haver ninguém para responder. Se mesmo assim ele perguntar, a pessoa recebe a pergunta |
| Aceitar um servidor MCP local e instruções extras no início | Ambos pertencem à sessão. Não podem ser gravados nas configurações da própria pessoa |
| Avisar quando um turno termina | Todo cliente espera o quadro `cost` |
| Parar um turno em até 5 segundos | Depois disso o Octomind encerra o programa |
| Continuar uma conversa em um novo processo, por um id | Programas ociosos são encerrados, e servidores reiniciam |
| Distinguir a falta de login e uma conta esgotada de outros erros | Os clientes oferecem uma saída diferente para cada caso |
| Estar pronto para a primeira mensagem em até 120 segundos | Depois disso o turno falha |
| Sair quando o stdin dele fecha | Ele ganha 3 segundos, depois seus processos são encerrados |

Um programa sem um desses requisitos ainda pode funcionar se uma opção ou um pequeno adaptador compensar. O Pi não tem como receber
ferramentas e instruções por ACP, então `acp/pi.rs` o inicia por um script lançador que as adiciona.

## Passos para um programa que fala ACP

### 1. Escreva o dialeto

Crie `src/engine/acp/<id>.rs` com um tipo que implemente `Dialect` e declare o módulo no topo de
`src/engine/acp/mod.rs`. `opencode.rs` é o mais curto para começar. Quatro métodos não têm padrão:

| Método | O que retornar |
|--------|----------------|
| `prepare` | Adiciona argumentos, ambiente e arquivos ao comando. Se o programa precisar de um arquivo enquanto roda, retorne o `TempPath` dele: o arquivo é apagado quando o programa termina. `instructions_file` em `src/engine/mod.rs` grava nossas instruções em um |
| `effort_option` | O id da configuração do programa para o esforço de raciocínio |
| `describe` | Nome, servidor MCP e argumentos de um passo. Retorne `octo` (`SERVER_NAME`) como servidor das nossas ferramentas, para os clientes verem o verdadeiro |
| `failure_kind` | `SignIn`, `Limit` ou `SessionLost` para um erro informado pelo programa, ou `None` |

Os clientes podem mostrar um rótulo próprio para nomes que conhecem. Por isso o Codex e o Antigravity informam `shell`, `view`,
`edit` e `agent` para o que for um desses; o Claude Code, o OpenCode e o Pi mantêm os próprios nomes de ferramentas.

Sobrescreva os outros só onde uma gravação mostrar que o padrão está errado:

| Método | Sobrescreva quando o programa |
|--------|-------------------------------|
| `takes_system_prompt` | aceita instruções no pedido que abre a conversa |
| `session_meta` | quer algo próprio em `_meta` desse pedido |
| `sign_in` | precisa ser informado para usar uma chave do ambiente |
| `startup_text` | cumprimenta com um texto sobre si mesmo antes da primeira resposta |
| `can_resume` | tem `session/load` mas não `session/resume` |
| `full_access_mode` | obtém acesso total por um modo de sessão |
| `output_meta`, `raw_output` | põe a saída de um passo em outro lugar que não o conteúdo dele |
| `exit_code` | informa como concluído um comando que falhou |
| `was_stopped` | informa como concluído um comando que foi interrompido |
| `failure_in_text` | informa um erro como parte da resposta |
| `output_includes_thought` | conta pensamentos como tokens de saída |
| `turn_running` | avisa quando um turno que ele mesmo iniciou começa e termina |
| `own_turn_silence` | inicia esses turnos sem avisar |
| `outlives_turn` | encerra o turno enquanto um passo continua |
| `unnamed_text_is_remark` | envia observações do adaptador como texto sem id de mensagem |

Explique em um comentário o porquê de cada sobrescrita. A próxima versão do programa pode torná-la desnecessária.

### 2. Adicione a linha

Adicione o motor a `ENGINES` em `src/engine/mod.rs`:

```rust
Engine {
	id: "opencode",
	name: "OpenCode",
	programs: &["opencode"],
	driver: Driver::Acp(&acp::opencode::OpenCode),
},
```

`id` trafega pela rede e vai para o registro da sessão, então não pode mudar depois. `name` é o que as pessoas leem nos erros.
A primeira entrada de `programs` é a iniciada; todas precisam estar no `PATH` para o motor contar como instalado. A
capacidade `engine_<id>_v1`, a verificação em `session` e os erros decorrem da linha.

### 3. Grave conversas

Os testes reproduzem conversas com o programa. Grave-as do próprio programa: o que um adaptador envia costuma
diferir da documentação dele.

Salve isto como `record.mjs`. Ele executa um programa e anota cada linha nos dois sentidos:

```js
// record.mjs: node record.mjs <transcript> <program> [arguments]
import { spawn } from 'node:child_process';
import { createWriteStream } from 'node:fs';
import { createInterface } from 'node:readline';

const [file, program, ...args] = process.argv.slice(2);
const transcript = createWriteStream(file, { flags: 'a' });
const child = spawn(program, args, { stdio: ['pipe', 'pipe', 'inherit'] });

function pass(from, to, direction) {
  const lines = createInterface({ input: from });
  lines.on('line', (line) => {
    transcript.write(`${direction} ${line}\n`);
    to.write(`${line}\n`);
  });
  lines.on('close', () => to.end());
}
pass(process.stdin, child.stdin, '>');
pass(child.stdout, process.stdout, '<');
child.on('exit', (code) => { process.exitCode = code ?? 1; });
```

Coloque um script com o nome do programa em uma pasta só dele, por exemplo `/tmp/record/codex-acp`, e torne-o executável:

```sh
#!/bin/sh
exec node /tmp/record.mjs /tmp/codex-shell.jsonl /usr/local/bin/codex-acp "$@"
```

Inicie o servidor com essa pasta em primeiro lugar no `PATH` e envie as mensagens com o
[cliente do guia de integração](../integration/06-outside-engines.pt-br.md#a-complete-client):

```bash
PATH="/tmp/record:$PATH" octomind server
```

No resultado, `>` marca uma linha que o Octomind enviou e `<` uma linha que voltou:

```text
> {"jsonrpc":"2.0","id":"…","method":"session/prompt","params":{"sessionId":"…","prompt":[{"type":"text","text":"steps"}]}}
< {"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"…","update":{"sessionUpdate":"tool_call",…}}}
```

Antes de adicionar uma gravação a `tests/fixtures/engines/`, leia-a linha por linha. Remova chaves, tokens, nomes de conta e
caminhos da sua máquina, e encurte listas longas como a de modelos. Mantenha as linhas de que o teste precisa, sem alterações e em ordem.

Os testes compartilhados em `src/engine/acp/mod_tests.rs` esperam estes arquivos para cada programa:

| Arquivo | O que foi pedido |
|---------|------------------|
| `<id>-shell.jsonl` | Executar `echo out-line; echo err-line >&2; pwd` |
| `<id>-fail.jsonl` | Executar um comando que escreve `boom` e sai com o código 3 |
| `<id>-edit.jsonl` | Escrever `notes.txt` com as linhas `one`, `two` e `three`, lê-lo e mudar uma linha |
| `<id>-mcp.jsonl` | Chamar a ferramenta `spike_echo` de um servidor MCP chamado `spike` com `{"text":"hello mcp"}` |
| `<id>-quota.jsonl` | Qualquer mensagem, com uma conta esgotada |

Grave também o que mais o programa faz: uma pergunta, um turno parado, uma chave recusada, um pensamento, um comando que continua
depois do turno. Para obter uma chave recusada ou uma conta vazia quando quiser, aponte o programa para um pequeno servidor local que responda
como a API do fabricante.

### 4. Adicione os testes

- Adicione o programa a `PROGRAMS` em `src/engine/acp/mod_tests.rs`. As cinco gravações acima passam a rodar para ele.
- Adicione um teste para cada método sobrescrito, com a gravação que o tornou necessário.
- Atualize a lista de ids em `src/engine/mod_tests.rs`.

```bash
cargo test engine
```

Os testes da própria sessão em `src/websocket/engine_session_tests.rs` usam `tests/fixtures/engine_stub.py`, um script
que faz as vezes do `claude` e do `codex-acp`. Um novo programa ACP não precisa de nada lá.

### 5. Experimente o programa

Execute um servidor compilado por você com o programa real e o cliente. Envie uma mensagem, deixe-o alterar um arquivo, pare-o durante um
comando, reinicie o servidor e envie outra mensagem à mesma sessão, chame uma ferramenta de um servidor MCP e inicie-o uma vez
sem login. Uma gravação não mostra nada do tempo das coisas nem do que um reinício faz.

## Um driver próprio

Um programa precisa de driver próprio quando o ACP não está disponível ou não é permitido. O Claude Code é o único caso até agora. O adaptador ACP
dele é construído sobre o Agent SDK da Anthropic, e a Anthropic não deixa outros produtos oferecerem login com um plano Claude
por [esse SDK](https://code.claude.com/docs/en/agent-sdk/overview) sem aprovação. Por isso o Octomind executa o próprio Claude Code,
no modo de streaming dele.

Um driver assim é um módulo ao lado de `claude.rs` com duas funções, uma variante de `Driver` e um braço para cada uma em
`Engine::run`:

- `prepare` adiciona argumentos, ambiente e arquivos ao comando.
- `converse` lê pedidos e a saída do programa até um deles acabar, e envia eventos.

Os eventos são os mesmos do ACP. O driver também precisa:

- falhar com `START_TIMEOUT` se o programa não ficar pronto;
- responder cada `Request::SetModel` e `Request::SetEffort` uma vez;
- informar `Event::TurnStarted` antes dos eventos de um turno que ninguém pediu;
- retornar `Ended::Silent` quando o programa fecha a saída. A sessão então mostra a última linha da saída de erro.

Se outros clientes também puderem usá-lo, escreva em vez disso um adaptador para ACP.

## Lista de verificação

- [ ] O dialeto ou driver é o único código que nomeia o programa.
- [ ] O acesso total é definido em todo início, também quando uma conversa continua.
- [ ] Nada é gravado nas configurações da própria pessoa, e o token do servidor de ferramentas não está nos argumentos de um
      comando: qualquer usuário da máquina consegue lê-los.
- [ ] Falta de login, conta esgotada e conversa perdida têm cada uma seu código.
- [ ] Um comando que falhou é um passo que falhou, com o código de saída.
- [ ] Uma parada encerra o turno em até 5 segundos, e a próxima mensagem funciona.
- [ ] Uma chamada a uma das nossas ferramentas pode levar minutos. Aumente o limite do programa, se houver um.
- [ ] A memória do programa após um turno foi medida. Se passar de 640 MiB, aumente `ENGINE_MEMORY_KIB` em
      `src/websocket/engine_session.rs`.
- [ ] As cinco gravações e os testes estão incluídos, sem dados privados.
- [ ] As tabelas em [Servidor WebSocket](../integration/01-websocket-server.pt-br.md#outside-engines) e
      [Motores externos](../integration/06-outside-engines.pt-br.md) incluem o programa.

## Veja também

- [Arquitetura](02-architecture.pt-br.md): onde os motores ficam na árvore de código.
- [Compilar do código-fonte](01-building-from-source.pt-br.md): builds, testes e verificações.
- [Servidor WebSocket](../integration/01-websocket-server.pt-br.md): os quadros que o tradutor produz.
- [Agent Client Protocol](https://agentclientprotocol.com): o site do próprio protocolo.
