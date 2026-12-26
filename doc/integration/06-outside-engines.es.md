# Motores externos: un solo cliente para Claude Code, Codex y otros

Escribe un solo cliente y tu app o bot hablará con seis programas para escribir código, de Claude Code y Codex a Octomind, con los mismos
mensajes JSON. `octomind server` ejecuta una sesión en Octomind o en Claude Code, Codex, Antigravity, OpenCode o Pi, y tu cliente no
necesita conocer las diferencias.

Un **motor** es el programa que piensa y hace el trabajo en una sesión. Un **motor externo** es uno de los cinco
que no son Octomind. Esta página es para quienes construyen un cliente. Los mensajes en sí están en
[Servidor WebSocket](01-websocket-server.es.md#motores-externos); para añadir otro programa, lee
[Añadir un motor](../dev/06-adding-an-engine.es.md).

## Lo que recibe tu cliente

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

Con cualquier motor tu cliente puede:

- enviar un mensaje y leer la respuesta a medida que se escribe (`assistant`), lo que el programa piensa (`thinking`) y cada
  comando, cambio de archivo o llamada a una herramienta con su resultado (`tool_use`, `tool_result`);
- detener un turno (`cancel`). Un **turno** es todo lo que hay entre un mensaje y la trama `cost` que lo cierra;
- mostrar a la persona una pregunta del programa y devolver la respuesta (`elicitation`, `elicitation_response`);
- enviar imágenes con un mensaje (`attachments`);
- continuar la conversación más tarde, también después de reiniciar el servidor, usando el mismo `session_id`;
- leer o cambiar el modelo y el nivel de razonamiento (`command` con `model` o `effort`);
- dar al programa herramientas tuyas (consulta [Tus propias herramientas e instrucciones](#tus-propias-herramientas-e-instrucciones)).

El programa es el del fabricante, sin cambios. Usa sus propios modelos, sus propias herramientas y sus propios archivos. Octomind lo arranca,
le pasa los mensajes y traduce lo que dice.

## Instalación

Instala los programas que quieras en la máquina que ejecuta `octomind server`, para el mismo usuario. El servidor los busca en
su `PATH` y vuelve a mirar en cada conexión, así que un programa recién instalado no requiere reiniciar.

| Motor | Instalación | Versión con la que se grabaron nuestras pruebas |
|--------|---------|--------------------------------------|
| `claude` | `npm install -g @anthropic-ai/claude-code` | 2.1.358 |
| `codex` | `npm install -g @agentclientprotocol/codex-acp` | 2.18.0 |
| `antigravity` | [Antigravity CLI](https://antigravity.google/docs/cli/acp), como `agy` | 1.6.4 |
| `opencode` | `npm install -g opencode-ai` | 1.19.6 |
| `pi` | `npm install -g @earendil-works/pi-coding-agent pi-acp` | 1.11.0, con `pi-acp` 0.0.36 |

`codex-acp` y `pi-acp` son adaptadores: pequeños programas que dan a Codex y a Pi un protocolo que otro programa puede hablar.
`codex-acp` trae su propia copia de Codex. Instala también `@openai/codex` si quieres el comando `codex` para iniciar
sesión. Pi no funciona como motor en Windows.

## Inicio de sesión y pago

La persona que usa el programa paga a su fabricante, con un plan o con una clave de API. Octomind no añade nada a esa factura y
no puede verla: `session_cost` es siempre `0`.

Inicia sesión una vez en un terminal de esa máquina, con el usuario que ejecuta el servidor. Todas las sesiones del servidor usan entonces ese
inicio de sesión. O pon una clave en el entorno de `octomind server` y reinícialo.

| Motor | Inicio de sesión en un terminal | Clave en el entorno |
|--------|-----------------------|------------------------|
| `claude` | `claude auth login` | `ANTHROPIC_API_KEY` |
| `codex` | `codex login` | `CODEX_API_KEY` o `OPENAI_API_KEY` |
| `antigravity` | `agy login --no-browser` | `GEMINI_API_KEY` |
| `opencode` | `opencode auth login` | la variable del proveedor de modelos que uses |
| `pi` | `pi auth login <provider>` | la variable del proveedor de modelos que uses |

Una clave de Codex se pasa en cada arranque, y Codex la guarda en su archivo de inicio de sesión. Cuando la variable desaparece, Octomind
vuelve a cerrar la sesión de Codex, pero no toca un inicio de sesión que haya hecho la persona.

Los fabricantes tienen reglas para los productos construidos sobre sus programas. Léelas antes de publicar. A 25 de diciembre de 2026:

- Anthropic pide que cada usuario final inicie sesión con su propia clave o plan, y que no pagues ni revendas el uso de
  Claude en su nombre ([página legal de Claude Code](https://code.claude.com/docs/en/legal-and-compliance)).
- OpenAI dice que iniciar sesión a través del app server de Codex, que es lo que ejecuta `codex-acp`, "has never been permitted for
  commercial or hosted services" (nunca se ha permitido para servicios comerciales o alojados) ([app server de Codex](https://learn.chatgpt.com/docs/app-server)).
- Google permite ejecutar Antigravity sin modificar a través de sus interfaces admitidas, y prohíbe compartir el acceso de una
  persona entre varios usuarios ([términos de Antigravity](https://antigravity.google/terms)).

## Un cliente completo

Este cliente necesita Node.js 22 o posterior y ningún paquete. Lista los motores instalados, abre una sesión en el que
indiques, envía un mensaje, imprime el texto y los pasos, te hace las preguntas del programa y detiene el turno con Ctrl+C.

Guárdalo como `engine-client.mjs`:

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

Arranca el servidor y después el cliente en la carpeta donde deba trabajar el programa:

```bash
octomind server --port 8080
```

```bash
node engine-client.mjs
node engine-client.mjs claude "Which files are in this folder?"
```

El primer comando imprime los motores instalados:

```text
usage: node engine-client.mjs <engine> "<message>"
installed: claude, codex, opencode, pi
```

Un turno con un paso tiene este aspecto. El texto es de una prueba con un sustituto del modelo:

```text
I will run it.
> Bash {"command":"echo out-line; echo err-line >&2; pwd","description":"Run a test command"}
  done: out-line
err-line
/tmp/work
It ran.
turn over, tokens so far: 13084
```

En este cliente hay cuatro cosas fáciles de hacer mal:

- **La lista de motores viene de `observe`.** La trama `observing` lista `engine_<id>_v1` por cada motor instalado.
  La respuesta a una trama `session` también los lista, pero esa trama crea una sesión.
- **La trama `cost` termina un turno, no el último texto.** Un turno fallido envía primero `error` y luego `cost`. Solo una petición
  rechazada antes de empezar su turno no tiene `cost`. Su `error` no lleva `stream_seq`.
- **Una pregunta puede durar más que su turno.** Codex puede seguir sin la respuesta y terminar el turno. Una respuesta enviada después empieza
  otro turno, que se abre con una trama `injected` y termina con una trama `cost` sin `request_id`.
- **`thinking` reemplaza, `assistant` añade.** Cada trama `thinking` de un motor externo contiene el pensamiento actual hasta ese momento,
  recortado a sus últimos 2 KB. Este cliente omite los pensamientos.

El cliente rechaza las preguntas que no contienen un formulario, como una petición de abrir una página web. También termina cuando se corta
la conexión. Una app debería volver a conectar y enviar `resume`; consulta
[Posición del flujo y reanudación](01-websocket-server.es.md#posición-del-flujo-y-reanudación).

Si el servidor tiene un token (`OCTOMIND_SERVER_TOKEN`), pásalo al conectar. Este segundo argumento funciona en Node.js;
los navegadores no lo tienen:

```js
new WebSocket(server, { headers: { Authorization: `Bearer ${token}` } });
```

## Tus propias herramientas e instrucciones

Indica un [rol](../usage/06-roles.es.md) en el campo `role` de la trama `session`. El programa recibe dos cosas de él: el
texto `system` del rol, añadido a las instrucciones propias del programa, y las herramientas de los servidores MCP del rol. **MCP** es el
Model Context Protocol, una forma común de ofrecer herramientas a un modelo.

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

Octomind hace las llamadas él mismo y no entrega al programa la configuración de tus servidores MCP. En `tool_use`, una llamada así tiene
el nombre de la herramienta y el nombre de tu servidor en `server`. Una llamada a las herramientas propias del programa tiene ahí el id del motor.
Las herramientas integradas de Octomind no se ofrecen a los motores externos.

## Diferencias entre los motores

| | Claude Code | Codex | Antigravity | OpenCode | Pi |
|---|---|---|---|---|---|
| Nombres en `tool` | los suyos, como `Bash` | `shell`, `view`, `edit`, `agent` | `shell`, `view`, `edit`, `agent`, `update_plan` | los suyos, como `bash` | los suyos, como `bash` |
| Preguntas a la persona | el turno espera | pueden durar más que el turno | el turno espera | ninguna en nuestras pruebas | ninguna en nuestras pruebas |
| Turnos que empieza solo | tras trabajo en segundo plano | tras una respuesta tardía | cuando termina un servidor que dejó en marcha | no se notifican | no se notifican |
| Recuento de tokens en `cost` | sí | sí | sí | sí | siempre 0 en nuestras pruebas |
| Llamada más larga a una de tus herramientas | sin límite fijado | 15 minutos | 3 minutos | 15 minutos | 15 minutos |
| Memoria tras un turno corto | de 140 a 145 MB | de 250 a 300 MB | unos 270 MB | de 420 a 620 MB | de 116 a 132 MB |

- Codex y Antigravity describen los pasos a su manera, así que Octomind da nombres cortos a los habituales. Los pasos que no aparecen
  conservan el nombre del programa.
- Con Claude Code, `cost` lleva `"pending_work": true` mientras un subagente sigue trabajando. Vendrá otro turno.
- A tus herramientas también se les aplica `timeout_seconds` del servidor MCP. Los 3 minutos de Antigravity solo puede subirlos un ajuste
  de la persona.
- `/model` y `/effort` aceptan lo que ofrece el programa y rechazan el resto por su nombre. Qué niveles de razonamiento existen depende del
  modelo.
- Medimos la memoria el 25 de diciembre de 2026 en Linux.

## Errores

| Error | Qué debe hacer tu app |
|-------|-------------------------|
| `engine_unavailable` | No se creó nada. Di qué programa falta u ofrece otro motor. |
| `engine_sign_in` | Pide a la persona que inicie sesión en esa máquina y vuelve a enviar el mensaje. El siguiente mensaje arranca el programa de nuevo, que lee el nuevo inicio de sesión. Una clave cambiada requiere reiniciar el servidor. |
| `engine_limit` | Muestra el mensaje y no reintentes por tu cuenta: se ha agotado la cuenta de la propia persona. |
| `engine_session_lost` | Empieza una sesión nueva con un `session_id` nuevo. El programa borró la conversación, y cualquier mensaje posterior aquí falla igual. |
| `engine_failed` | Muestra el mensaje, que tiene las palabras del propio programa. La sesión sigue siendo utilizable. |
| `elicitation_gone` | Cierra el formulario: ya nadie espera esta respuesta. |
| sin `code`, "is busy processing another request" | Espera y vuelve a enviar. También pasa durante unos segundos después de detener un turno, mientras se termina un programa que no reaccionó. |

Los errores sin `code` también pueden referirse a la petición, como un adjunto que falta.

## Límites

- **Acceso completo.** El programa ejecuta comandos y cambia archivos sin preguntar, con los permisos del usuario del servidor.
  También recibe el entorno del servidor, salvo `OCTOHUB_API_KEY`, `OCTOHUB_API_URL` y `OCTOMIND_SERVER_TOKEN`. Cualquiera
  que pueda conectarse puede usarlo. Define `OCTOMIND_SERVER_TOKEN` y ejecuta un servidor por persona, en un contenedor si la
  máquina guarda algo más. Consulta
  [Un único principal por proceso](01-websocket-server.es.md#un-único-principal-por-proceso).
- **Un motor y una carpeta por sesión.** Ambos se fijan al crear la sesión. Envía el mismo `engine` en cada
  trama `session`. Para cambiar cualquiera de los dos, empieza una sesión nueva.
- **Sin vídeos.** Las imágenes funcionan con todos los motores; un mensaje con un vídeo se rechaza.
- **Programas en marcha.** Cada conversación abierta tiene su propio programa. Octomind les reserva la mitad de la memoria de la máquina
  y cuenta 640 MiB para cada uno, así que una máquina con 4 GiB ejecuta tres. Donde no puede leer la memoria (macOS y Windows),
  el límite es cuatro. Después termina el que lleva más tiempo inactivo; su conversación continúa con el siguiente mensaje.
  Los programas que están trabajando nunca se terminan por esto, ni siquiera por encima del límite.
- **Arranque.** Un programa que no está listo tras 120 segundos hace fallar el turno con `engine_failed`.
- **Pasos largos.** Un texto de más de 64 KiB en un paso conserva el principio y el final, con una nota de cuánto se omitió.
- **Funciones de Octomind que no se aplican.** La compresión, los plugins, las habilidades, las programaciones y los límites de gasto pertenecen al
  motor propio de Octomind. Un motor externo usa lo que tiene él mismo.

## Ver también

- [Servidor WebSocket](01-websocket-server.es.md): todos los mensajes, el token, la reanudación y la observación.
- [Añadir un motor](../dev/06-adding-an-engine.es.md): cómo conectar otro programa.
- [Protocolo ACP](02-acp-protocol.es.md): la dirección contraria, en la que un editor u otro agente ejecuta Octomind.
- [Roles](../usage/06-roles.es.md) y [Herramientas MCP](../usage/07-mcp-tools.es.md): instrucciones y herramientas para una sesión.
