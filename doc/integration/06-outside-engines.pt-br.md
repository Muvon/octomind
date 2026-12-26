# Motores externos: um cliente para Claude Code, Codex e outros

Escreva um cliente e deixe seu app ou bot conversar com seis programas de programação, do Claude Code e Codex ao Octomind, com as mesmas
mensagens JSON. O `octomind server` executa uma sessão no Octomind ou no Claude Code, Codex, Antigravity, OpenCode ou Pi, e seu cliente
não precisa conhecer as diferenças.

Um **motor** é o programa que pensa e faz o trabalho em uma sessão. Um **motor externo** é um dos cinco que não são o
Octomind. Esta página é para quem constrói um cliente. As mensagens em si estão em
[Servidor WebSocket](01-websocket-server.pt-br.md#motores-externos); para adicionar outro programa, leia
[Adicionar um motor](../dev/06-adding-an-engine.pt-br.md).

## O que seu cliente recebe

```mermaid
flowchart LR
    client["Your app or bot"] <-->|"JSON messages<br/>over WebSocket"| server["octomind server"]
    server --> own["Octomind's own engine"]
    server <--> claude["Claude Code"]
    server <--> codex["Codex"]
    server <--> antigravity["Antigravity"]
    server <--> opencode["OpenCode"]
    server <--> pi["Pi"]
```

Com qualquer motor, seu cliente pode:

- enviar uma mensagem e ler a resposta enquanto ela é escrita (`assistant`), o que o programa pensa (`thinking`) e cada
  comando, alteração de arquivo ou chamada de ferramenta com seu resultado (`tool_use`, `tool_result`);
- parar um turno (`cancel`). Um **turno** é tudo entre uma mensagem e o quadro `cost` que o encerra;
- mostrar à pessoa uma pergunta do programa e devolver a resposta (`elicitation`, `elicitation_response`);
- enviar imagens junto de uma mensagem (`attachments`);
- continuar a conversa depois, mesmo após reiniciar o servidor, usando o mesmo `session_id`;
- ler ou mudar o modelo e o esforço de raciocínio (`command` com `model` ou `effort`);
- dar ao programa ferramentas suas (veja [Suas próprias ferramentas e instruções](#suas-próprias-ferramentas-e-instruções)).

O programa é o do próprio fabricante, sem alterações. Ele usa seus próprios modelos, suas próprias ferramentas e seus próprios arquivos. O Octomind o inicia,
repassa as mensagens e traduz o que ele diz.

## Instalação

Instale os programas que quiser na máquina que executa o `octomind server`, para o mesmo usuário. O servidor os encontra no
`PATH` dele e procura de novo a cada conexão, então um programa recém-instalado não exige reinício.

| Motor | Instalação | Versão com que nossos testes foram gravados |
|-------|------------|---------------------------------------------|
| `claude` | `npm install -g @anthropic-ai/claude-code` | 2.1.358 |
| `codex` | `npm install -g @agentclientprotocol/codex-acp` | 2.18.0 |
| `antigravity` | [Antigravity CLI](https://antigravity.google/docs/cli/acp), como `agy` | 1.6.4 |
| `opencode` | `npm install -g opencode-ai` | 1.19.6 |
| `pi` | `npm install -g @earendil-works/pi-coding-agent pi-acp` | 1.11.0, com `pi-acp` 0.0.36 |

`codex-acp` e `pi-acp` são adaptadores: pequenos programas que dão ao Codex e ao Pi um protocolo que outro programa consegue falar.
O `codex-acp` traz sua própria cópia do Codex. Instale também o `@openai/codex` se quiser o comando `codex` para entrar na
conta. O Pi não funciona como motor no Windows.

## Login e pagamento

Quem usa o programa paga o fabricante dele, por um plano ou por uma chave de API. O Octomind não acrescenta nada a essa conta e
não consegue vê-la: `session_cost` é sempre `0`.

Faça login uma vez em um terminal nessa máquina, como o usuário que executa o servidor. Toda sessão do servidor passa a usar esse
login. Ou coloque uma chave no ambiente do `octomind server` e reinicie-o.

| Motor | Login em um terminal | Chave no ambiente |
|-------|----------------------|-------------------|
| `claude` | `claude auth login` | `ANTHROPIC_API_KEY` |
| `codex` | `codex login` | `CODEX_API_KEY` ou `OPENAI_API_KEY` |
| `antigravity` | `agy login --no-browser` | `GEMINI_API_KEY` |
| `opencode` | `opencode auth login` | a variável do provedor de modelos que você usa |
| `pi` | `pi auth login <provider>` | a variável do provedor de modelos que você usa |

Uma chave do Codex é repassada a cada início, e o Codex a guarda no arquivo de login dele. Quando a variável some, o Octomind
desconecta o Codex de novo, mas não mexe em um login que a própria pessoa fez.

Os fabricantes têm regras para produtos construídos sobre seus programas. Leia-as antes de publicar. Em 25 de dezembro de 2026:

- A Anthropic pede que cada usuário final entre com a própria chave ou plano, e que você não pague nem revenda o uso do Claude
  em nome dele ([página legal do Claude Code](https://code.claude.com/docs/en/legal-and-compliance)).
- A OpenAI afirma que o login pelo Codex app server, que o `codex-acp` executa, "has never been permitted for
  commercial or hosted services" (nunca foi permitido para serviços comerciais ou hospedados) ([Codex app server](https://learn.chatgpt.com/docs/app-server)).
- O Google permite executar o Antigravity sem modificações pelas interfaces suportadas e proíbe compartilhar o acesso de uma
  pessoa entre vários usuários ([termos do Antigravity](https://antigravity.google/terms)).

## Um cliente completo

Este cliente precisa do Node.js 22 ou mais novo e de nenhum pacote. Ele lista os motores instalados, abre uma sessão no que você
indicar, envia uma mensagem, imprime o texto e os passos, faz a você as perguntas do programa e para o turno com Ctrl+C.

Salve-o como `engine-client.mjs`:

```js
// engine-client.mjs: talk to any coding program that octomind server can run.
import { createInterface } from 'node:readline/promises';

const server = process.env.OCTOMIND_URL ?? 'ws://127.0.0.1:8080';
const [engine, content] = process.argv.slice(2);

// An observer connection learns what is installed without creating a session.
const installed = await new Promise((resolve, reject) => {
  const ws = new WebSocket(server);
  ws.onerror = () => reject(new Error(`no octomind server at ${server}`));
  ws.onopen = () => ws.send(JSON.stringify({ type: 'observe' }));
  ws.onmessage = ({ data }) => {
    const { type, capabilities } = JSON.parse(data);
    if (type !== 'observing') return;
    ws.close();
    resolve(capabilities.flatMap((name) => name.match(/^engine_(.+)_v1$/)?.[1] ?? []));
  };
});
if (!content || !installed.includes(engine)) {
  console.log('usage: node engine-client.mjs <engine> "<message>"\ninstalled:', installed.join(', ') || 'none');
  process.exit(1);
}

const session_id = `example-${engine}`; // the same id continues the same conversation
const terminal = createInterface({ input: process.stdin, output: process.stdout });
const ws = new WebSocket(server);
const send = (frame) => ws.send(JSON.stringify({ session_id, ...frame }));
let running = false; // a turn is open
let answered = false; // our message has its answer
let questions = 0; // forms the person has not filled in yet
let exitCode = 0;
const leaveWhenDone = () => { if (answered && !running && !questions) process.exit(exitCode); };
const stop = () => (running ? send({ type: 'cancel' }) : process.exit(exitCode));
terminal.on('SIGINT', stop); // Ctrl+C while the terminal reads a line
process.on('SIGINT', stop);

async function ask({ id, params }) {
  questions += 1;
  console.log(`\n? ${params.message}`);
  const given = {};
  for (const [name, field] of Object.entries(params.requestedSchema?.properties ?? {})) {
    const choices = field.oneOf ?? field.items?.anyOf ?? [];
    choices.forEach((choice, index) => console.log(`  ${index + 1}. ${choice.title}`));
    const line = await terminal.question(`${field.title ?? name}: `);
    const pick = (text) => choices[text - 1]?.const ?? text.trim();
    if (line) given[name] = field.type === 'array' ? line.split(',').map(pick) : pick(line);
  }
  const accepted = Object.keys(given).length > 0;
  send({ type: 'elicitation_response', id, result: accepted ? { action: 'accept', content: given } : { action: 'decline' } });
  questions -= 1;
  // An answer given after the turn starts another one, whose cost frame ends the program.
  if (!accepted) leaveWhenDone();
}

ws.onopen = () => send({ type: 'session', engine, cwd: process.cwd(), capabilities: ['elicitation_v1'] });
ws.onclose = () => process.exit(1);
ws.onmessage = ({ data }) => {
  const frame = JSON.parse(data);
  if (frame.type === 'ack' && frame.stream) { // only a session that is open has a stream
    running = true;
    send({ type: 'message', request_id: 'turn-1', content });
  }
  if (frame.type === 'injected') running = true; // the program goes on by itself
  if (frame.type === 'assistant') process.stdout.write(frame.content);
  if (frame.type === 'tool_use') console.log(`\n> ${frame.tool} ${JSON.stringify(frame.params)}`);
  if (frame.type === 'tool_result') console.log(`  ${frame.success ? 'done' : 'failed'}: ${frame.content}`);
  if (frame.type === 'elicitation') ask(frame);
  if (frame.type === 'error') {
    exitCode = 1;
    console.error(`\n${frame.code ?? 'error'}: ${frame.message}`);
    // A refused request has no place in the stream, and no cost frame follows it.
    if (!frame.stream_seq && frame.code !== 'elicitation_gone') process.exit(exitCode);
  }
  if (frame.type === 'cost') {
    console.log(`\n${frame.cancelled ? 'stopped' : 'turn over'}, tokens so far: ${frame.session_tokens}`);
    running = false;
    answered ||= frame.request_id === 'turn-1';
    if (frame.cancelled) process.exit(exitCode);
    leaveWhenDone();
  }
};
```

Inicie o servidor e depois o cliente na pasta em que o programa deve trabalhar:

```bash
octomind server --port 8080
```

```bash
node engine-client.mjs
node engine-client.mjs claude "Which files are in this folder?"
```

O primeiro comando imprime os motores instalados:

```text
usage: node engine-client.mjs <engine> "<message>"
installed: claude, codex, opencode, pi
```

Um turno com um passo fica assim. O texto vem de um teste com um substituto no lugar do modelo:

```text
I will run it.
> Bash {"command":"echo out-line; echo err-line >&2; pwd","description":"Run a test command"}
  done: out-line
err-line
/tmp/work
It ran.
turn over, tokens so far: 13084
```

Quatro coisas neste cliente são fáceis de errar:

- **A lista de motores vem do `observe`.** O quadro `observing` lista `engine_<id>_v1` para cada motor instalado.
  A resposta a um quadro `session` também os lista, mas esse quadro cria uma sessão.
- **O quadro `cost` encerra um turno, não o último texto.** Um turno que falha envia primeiro `error` e depois `cost`. Só um pedido
  recusado antes de o turno começar não tem `cost`. O `error` dele não tem `stream_seq`.
- **Uma pergunta pode durar mais que o turno.** O Codex pode seguir sem a resposta e encerrar o turno. Uma resposta enviada depois inicia
  outro turno, que abre com um quadro `injected` e termina com um quadro `cost` sem `request_id`.
- **`thinking` substitui, `assistant` acrescenta.** Cada quadro `thinking` de um motor externo traz o pensamento atual até ali,
  cortado nos últimos 2 KB. Este cliente deixa os pensamentos de fora.

O cliente recusa perguntas sem formulário, como um pedido para abrir uma página web. Ele também termina quando a conexão
cai. Um app deve conectar de novo e enviar `resume`; veja
[Posição e retomada do stream](01-websocket-server.pt-br.md#posição-e-retomada-do-stream).

Se o servidor tiver um token (`OCTOMIND_SERVER_TOKEN`), envie-o ao conectar. Este segundo argumento funciona no Node.js;
os navegadores não o têm:

```js
new WebSocket(server, { headers: { Authorization: `Bearer ${token}` } });
```

## Suas próprias ferramentas e instruções

Informe um [papel](../usage/06-roles.pt-br.md) no campo `role` do quadro `session`. O programa recebe duas coisas dele: o texto
`system` do papel, somado às instruções do próprio programa, e as ferramentas dos servidores MCP do papel. **MCP** é o
Model Context Protocol, um jeito comum de oferecer ferramentas a um modelo.

```toml
[[mcp.servers]]
name = "tickets"
type = "stdio"
command = "node"
args = ["/srv/app/tickets-mcp.mjs"]
timeout_seconds = 900
tools = []

[[roles]]
name = "support"
system = "Look up the ticket before you change code."
welcome = ""

[roles.mcp]
server_refs = ["tickets"]
allowed_tools = ["tickets:*"]
```

O Octomind faz as chamadas ele mesmo e não entrega ao programa as configurações dos seus servidores MCP. Em `tool_use`, essa chamada tem
o nome da ferramenta e o nome do seu servidor em `server`. Uma chamada das ferramentas do próprio programa traz ali o id do motor.
As ferramentas embutidas do Octomind não são oferecidas a motores externos.

## Diferenças entre os motores

| | Claude Code | Codex | Antigravity | OpenCode | Pi |
|---|---|---|---|---|---|
| Nomes em `tool` | os próprios, como `Bash` | `shell`, `view`, `edit`, `agent` | `shell`, `view`, `edit`, `agent`, `update_plan` | os próprios, como `bash` | os próprios, como `bash` |
| Perguntas à pessoa | o turno espera | pode durar mais que o turno | o turno espera | nenhuma vista nos testes | nenhuma vista nos testes |
| Turnos que ele inicia sozinho | após trabalho em segundo plano | após uma resposta tardia | após terminar um servidor que ficou rodando | não informados | não informados |
| Contagem de tokens em `cost` | sim | sim | sim | sim | sempre 0 nos testes |
| Chamada mais longa de uma ferramenta sua | sem limite definido | 15 minutos | 3 minutos | 15 minutos | 15 minutos |
| Memória após um turno curto | 140 a 145 MB | 250 a 300 MB | cerca de 270 MB | 420 a 620 MB | 116 a 132 MB |

- O Codex e o Antigravity descrevem os passos do jeito deles, então o Octomind dá nomes curtos aos mais comuns. Passos não listados
  mantêm o nome dado pelo programa.
- Com o Claude Code, `cost` traz `"pending_work": true` enquanto um subagente ainda trabalha. Outro turno virá.
- Para suas ferramentas, o `timeout_seconds` do servidor MCP também vale. Só uma configuração da pessoa pode aumentar os 3
  minutos do Antigravity.
- `/model` e `/effort` aceitam o que o programa oferece e recusam o resto pelo nome. Quais esforços existem depende do
  modelo.
- Medimos a memória em 25 de dezembro de 2026 no Linux.

## Erros

| Erro | O que seu app deve fazer |
|------|--------------------------|
| `engine_unavailable` | Nada foi criado. Diga qual programa falta ou ofereça outro motor. |
| `engine_sign_in` | Peça à pessoa para fazer login nessa máquina e envie a mensagem de novo. A próxima mensagem reinicia o programa, e ele lê o novo login. Uma chave alterada exige reiniciar o servidor. |
| `engine_limit` | Mostre a mensagem e não tente de novo por conta própria: a conta da própria pessoa se esgotou. |
| `engine_session_lost` | Inicie uma nova sessão com um novo `session_id`. O programa apagou a conversa, e toda mensagem seguinte aqui falha do mesmo jeito. |
| `engine_failed` | Mostre a mensagem, que traz as palavras do programa. A sessão continua utilizável. |
| `elicitation_gone` | Feche o formulário: ninguém mais espera essa resposta. |
| sem `code`, "is busy processing another request" | Espere e envie de novo. Isso também acontece por alguns segundos após uma parada, enquanto um programa que não reagiu está sendo encerrado. |

Erros sem `code` também podem ser sobre o pedido, como um anexo que está faltando.

## Limites

- **Acesso total.** O programa executa comandos e altera arquivos sem perguntar, com os direitos do usuário do servidor.
  Ele também recebe o ambiente do servidor, exceto `OCTOHUB_API_KEY`, `OCTOHUB_API_URL` e `OCTOMIND_SERVER_TOKEN`. Qualquer um
  que consiga conectar pode usá-lo. Defina `OCTOMIND_SERVER_TOKEN` e execute um servidor por pessoa, em um contêiner se a
  máquina guardar qualquer outra coisa. Veja
  [Um único principal por processo](01-websocket-server.pt-br.md#um-único-principal-por-processo).
- **Um motor e uma pasta por sessão.** Os dois são fixados quando a sessão é criada. Envie o mesmo `engine` em todo
  quadro `session`. Para mudar qualquer um deles, inicie uma nova sessão.
- **Sem vídeos.** Imagens funcionam em todos os motores; uma mensagem com vídeo é recusada.
- **Programas em execução.** Cada conversa aberta tem seu próprio programa. O Octomind reserva para eles metade da memória da máquina
  e conta 640 MiB para cada um, então uma máquina com 4 GiB executa três. Onde não é possível ler a memória (macOS e Windows),
  o limite é quatro. Então ele encerra o que está ocioso há mais tempo; a conversa dele continua com a próxima mensagem.
  Programas que estão trabalhando nunca são encerrados por isso, mesmo acima do limite.
- **Início.** Um programa que não fica pronto após 120 segundos faz o turno falhar com `engine_failed`.
- **Passos longos.** Um texto maior que 64 KiB em um passo mantém o começo e o fim, com uma nota de quanto foi omitido.
- **Recursos do Octomind que não se aplicam.** Compressão, plugins, skills, agendamentos e limites de gasto pertencem ao
  motor do próprio Octomind. Um motor externo usa o que ele mesmo tem.

## Veja também

- [Servidor WebSocket](01-websocket-server.pt-br.md): todas as mensagens, o token, retomada e observação.
- [Adicionar um motor](../dev/06-adding-an-engine.pt-br.md): como conectar outro programa.
- [Protocolo ACP](02-acp-protocol.pt-br.md): a direção oposta, em que um editor ou outro agente executa o Octomind.
- [Papéis](../usage/06-roles.pt-br.md) e [Ferramentas MCP](../usage/07-mcp-tools.pt-br.md): instruções e ferramentas para uma sessão.
