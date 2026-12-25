# Añadir un motor: conecta otro programa para escribir código a Octomind

Conecta un programa para escribir código para que todos los clientes de `octomind server` puedan ejecutar sesiones en él. Un programa que habla el
Agent Client Protocol necesita un archivo de Rust, una fila de tabla, conversaciones grabadas y pruebas; los clientes no cambian.

Un **motor** es el programa que responde en una sesión. Octomind es uno, y maneja cinco motores externos: Claude Code,
Codex, Antigravity, OpenCode y Pi. Lo que un cliente ve de ellos está en
[Motores externos](../integration/06-outside-engines.es.md).

El **Agent Client Protocol (ACP)** es JSON-RPC sobre la entrada y la salida de un programa. Aquí Octomind es el cliente y el
programa es el agente. Cuando un editor ejecuta `octomind acp`, es al revés; ese código está en `src/acp/` y no tiene
nada que ver con esta página.

## Cómo encajan las partes

```mermaid
flowchart LR
    client["App"] <-->|"WebSocket frames"| session["Session<br/>engine_session.rs"]
    session <-->|"requests, events"| driver["Driver<br/>acp/ or claude.rs"]
    driver <-->|"the program's own protocol<br/>over stdin and stdout"| program["Coding program"]
    session --> translate["Translator<br/>translate.rs"]
    program -->|"starts"| pipe["octomind engine-tools"]
    pipe <-->|"local socket"| tools["Tool server<br/>tools.rs"]
```

| Parte | Archivo | Qué sabe |
|------|------|---------------|
| Tabla de motores | `src/engine/mod.rs` | Id, nombre y programas de cada motor, y qué controlador lo ejecuta. También define lo que circula entre la sesión y el controlador: `Launch`, `Request` y `Event` |
| Proceso | `src/engine/process.rs` | Arrancar y terminar un programa, su entorno, la última línea de su salida de errores |
| Controlador ACP | `src/engine/acp/mod.rs` | El protocolo que comparten todos los programas ACP |
| Dialecto | `src/engine/acp/<id>.rs` | Lo que un programa ACP hace a su manera |
| Controlador de Claude Code | `src/engine/claude.rs` | El flujo propio de líneas JSON de Claude Code |
| Traductor | `src/engine/translate.rs` | Convertir eventos en las tramas que conocen los clientes. Une texto y acorta los pasos largos |
| Servidor de herramientas | `src/engine/tools.rs` | Servir al programa las herramientas de los servidores MCP de la sesión |
| Sesión | `src/websocket/engine_session.rs` | Turnos, detención, reanudación, programas inactivos, el registro en disco |

Solo un controlador o un dialecto puede saber qué programa se está ejecutando. Si un programa nuevo parece necesitar un cambio en el traductor
o en la sesión, probablemente el evento que notifica es el equivocado.

Un turno funciona así:

1. La sesión arranca el programa con un `Launch`: carpeta, instrucciones, servidor de herramientas, modelo, nivel de razonamiento y el id de la
   conversación que hay que continuar, si existe.
2. Envía `Request::Prompt`.
3. El controlador notifica `Event`s: `Text`, `Thought`, `Step`, `Question`. Un `Step` se envía siempre entero, tal como está ahora.
4. `Event::TurnEnded` cierra el turno con un resultado y los tokens. La sesión envía la trama `cost`.

El controlador envía `Event::Conversation` cuando el programa ya tiene la conversación en disco. A partir de ahí la sesión puede terminar
el programa en cualquier momento y continuar más tarde con ese id.

Las herramientas llegan a todos los programas de la misma forma. El programa arranca `octomind engine-tools` como servidor MCP local. Ese
comando solo pasa bytes al servidor en marcha, que hace la llamada. Su dirección y un token secreto están en su
entorno.

## Lo que un programa debe poder hacer

| Requisito | Por qué |
|-------------|-----|
| Recibir mensajes por stdin y responder por stdout, durante más de un turno | Un programa atiende una conversación hasta que está inactivo y se necesita su memoria |
| Trabajar sin pedir permiso, mediante una opción, un ajuste o un modo | Puede que no haya nadie para responder. Si pregunta igualmente, la persona recibe la pregunta |
| Aceptar un servidor MCP local e instrucciones adicionales al arrancar | Ambos pertenecen a la sesión. No deben escribirse en la configuración de la persona |
| Avisar cuando termina un turno | Todo cliente espera la trama `cost` |
| Detener un turno en menos de 5 segundos | Pasado ese tiempo, Octomind termina el programa |
| Continuar una conversación en un proceso nuevo, mediante un id | Los programas inactivos se terminan y los servidores se reinician |
| Distinguir de otros errores un inicio de sesión que falta y una cuenta agotada | Los clientes ofrecen una salida distinta para cada caso |
| Estar listo para el primer mensaje en menos de 120 segundos | Pasado ese tiempo, el turno falla |
| Salir cuando se cierra su stdin | Tiene 3 segundos; después se terminan sus procesos |

Un programa sin alguna de estas capacidades puede funcionar igualmente si una opción o un pequeño adaptador la suple. Pi no tiene forma de recibir
herramientas e instrucciones por ACP, así que `acp/pi.rs` lo arranca mediante un script lanzador que las añade.

## Pasos para un programa que habla ACP

### 1. Escribe el dialecto

Crea `src/engine/acp/<id>.rs` con un tipo que implemente `Dialect` y declara el módulo al principio de
`src/engine/acp/mod.rs`. `opencode.rs` es el más corto para empezar. Cuatro métodos no tienen implementación por defecto:

| Método | Qué devolver |
|--------|----------------|
| `prepare` | Añade argumentos, entorno y archivos al comando. Si el programa necesita un archivo mientras se ejecuta, devuelve su `TempPath`: el archivo se borra cuando el programa termina. `instructions_file` en `src/engine/mod.rs` escribe nuestras instrucciones en uno |
| `effort_option` | El id del ajuste del programa para el nivel de razonamiento |
| `describe` | Nombre, servidor MCP y argumentos de un paso. Devuelve `octo` (`SERVER_NAME`) como servidor de nuestras propias herramientas, para que los clientes vean el real |
| `failure_kind` | `SignIn`, `Limit` o `SessionLost` para un error que notifica el programa, o `None` |

Los clientes pueden mostrar una etiqueta propia para los nombres que conocen. Por eso Codex y Antigravity notifican `shell`, `view`,
`edit` y `agent` para lo que sea una de estas cosas; Claude Code, OpenCode y Pi conservan sus propios nombres de herramientas.

Sobrescribe los demás solo cuando una grabación muestre que el comportamiento por defecto es incorrecto:

| Método | Sobrescríbelo cuando el programa |
|--------|------------------------------|
| `takes_system_prompt` | acepta instrucciones en la petición que abre la conversación |
| `session_meta` | quiere algo propio en el `_meta` de esa petición |
| `sign_in` | hay que indicarle que use una clave del entorno |
| `startup_text` | saluda con un texto sobre sí mismo antes de su primera respuesta |
| `can_resume` | tiene `session/load` pero no `session/resume` |
| `full_access_mode` | obtiene acceso completo mediante un modo de sesión |
| `output_meta`, `raw_output` | pone la salida de un paso en un sitio distinto de su contenido |
| `exit_code` | notifica como completado un comando fallido |
| `was_stopped` | notifica como completado un comando detenido |
| `failure_in_text` | notifica un error como parte de la respuesta |
| `output_includes_thought` | cuenta los pensamientos como tokens de salida |
| `turn_running` | avisa cuando empieza y termina un turno que inició por sí solo |
| `own_turn_silence` | empieza esos turnos sin avisar |
| `outlives_turn` | termina su turno mientras un paso sigue en curso |
| `unnamed_text_is_remark` | envía comentarios de su adaptador como texto sin id de mensaje |

Explica el porqué en un comentario en cada método sobrescrito. La siguiente versión del programa puede hacerlo innecesario.

### 2. Añade la fila

Añade el motor a `ENGINES` en `src/engine/mod.rs`:

```rust
Engine {
	id: "opencode",
	name: "OpenCode",
	programs: &["opencode"],
	driver: Driver::Acp(&acp::opencode::OpenCode),
},
```

`id` viaja por el protocolo y al registro de la sesión, así que no puede cambiar después. `name` es lo que la gente lee en los errores.
La primera entrada de `programs` es la que se arranca; todas deben estar en `PATH` para que el motor cuente como instalado. La
capacidad `engine_<id>_v1`, la comprobación en `session` y los errores salen de la fila.

### 3. Graba conversaciones

Las pruebas reproducen conversaciones con el programa. Grábalas del propio programa: lo que envía un adaptador a menudo
difiere de su documentación.

Guarda esto como `record.mjs`. Ejecuta un programa y anota cada línea en ambas direcciones:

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

Pon un script con el nombre del programa en una carpeta propia, por ejemplo `/tmp/record/codex-acp`, y hazlo ejecutable:

```sh
#!/bin/sh
exec node /tmp/record.mjs /tmp/codex-shell.jsonl /usr/local/bin/codex-acp "$@"
```

Arranca el servidor con esa carpeta al principio de su `PATH` y envía los mensajes con el
[cliente de la guía de integración](../integration/06-outside-engines.es.md#a-complete-client):

```bash
PATH="/tmp/record:$PATH" octomind server
```

En el resultado, `>` marca una línea que envió Octomind y `<` una línea que volvió:

```text
> {"jsonrpc":"2.0","id":"…","method":"session/prompt","params":{"sessionId":"…","prompt":[{"type":"text","text":"steps"}]}}
< {"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"…","update":{"sessionUpdate":"tool_call",…}}}
```

Antes de añadir una grabación a `tests/fixtures/engines/`, léela línea por línea. Quita claves, tokens, nombres de cuenta y
rutas de tu máquina, y recorta las listas largas, como las de modelos. Conserva las líneas que necesita la prueba, sin cambios y en orden.

Las pruebas compartidas de `src/engine/acp/mod_tests.rs` esperan estos archivos para cada programa:

| Archivo | Qué se pidió |
|------|----------------|
| `<id>-shell.jsonl` | Ejecutar `echo out-line; echo err-line >&2; pwd` |
| `<id>-fail.jsonl` | Ejecutar un comando que escribe `boom` y sale con el código 3 |
| `<id>-edit.jsonl` | Escribir `notes.txt` con las líneas `one`, `two` y `three`, leerlo y cambiar una línea |
| `<id>-mcp.jsonl` | Llamar a la herramienta `spike_echo` de un servidor MCP llamado `spike` con `{"text":"hello mcp"}` |
| `<id>-quota.jsonl` | Cualquier mensaje, con una cuenta agotada |

Graba también lo demás que sepa hacer el programa: una pregunta, un turno detenido, una clave rechazada, un pensamiento, un comando que sigue
después del turno. Para conseguir a voluntad una clave rechazada o una cuenta vacía, apunta el programa a un pequeño servidor local que responda
como la API del fabricante.

### 4. Añade las pruebas

- Añade el programa a `PROGRAMS` en `src/engine/acp/mod_tests.rs`. Las cinco grabaciones anteriores pasan a ejecutarse para él.
- Añade una prueba por cada método que sobrescribas, con la grabación que lo hizo necesario.
- Actualiza la lista de ids en `src/engine/mod_tests.rs`.

```bash
cargo test engine
```

Las pruebas de la propia sesión en `src/websocket/engine_session_tests.rs` usan `tests/fixtures/engine_stub.py`, un script
que hace de `claude` y de `codex-acp`. Un programa ACP nuevo no necesita nada ahí.

### 5. Prueba el programa

Ejecuta un servidor compilado por ti con el programa real y el cliente. Envía un mensaje, deja que cambie un archivo, detenlo durante un
comando, reinicia el servidor y envía otro mensaje a la misma sesión, llama a una herramienta de un servidor MCP y arráncalo una vez
sin haber iniciado sesión. Una grabación no muestra nada de los tiempos ni nada de lo que hace un reinicio.

## Un controlador propio

Un programa necesita su propio controlador cuando ACP no está disponible o no está permitido. Claude Code es el único caso hasta ahora. Su adaptador
ACP está construido sobre el Agent SDK de Anthropic, y Anthropic no permite que otros productos ofrezcan sin aprobación un inicio de sesión con un plan de Claude
a través de [ese SDK](https://code.claude.com/docs/en/agent-sdk/overview). Así que Octomind ejecuta el propio Claude Code,
en su modo de streaming.

Un controlador así es un módulo junto a `claude.rs` con dos funciones, una variante de `Driver` y una rama para cada una en
`Engine::run`:

- `prepare` añade argumentos, entorno y archivos al comando.
- `converse` lee las peticiones y la salida del programa hasta que una de las dos termina, y envía eventos.

Los eventos son los mismos que para ACP. El controlador también debe:

- fallar con `START_TIMEOUT` si el programa no llega a estar listo;
- responder una vez a cada `Request::SetModel` y `Request::SetEffort`;
- notificar `Event::TurnStarted` antes de los eventos de un turno que nadie pidió;
- devolver `Ended::Silent` cuando el programa cierra su salida. La sesión muestra entonces la última línea de su salida de errores.

Escribe en su lugar un adaptador a ACP si otros clientes también pudieran usarlo.

## Lista de comprobación

- [ ] El dialecto o el controlador es el único código que nombra el programa.
- [ ] El acceso completo se activa en cada arranque, también cuando se continúa una conversación.
- [ ] No se escribe nada en la configuración de la persona, y el token del servidor de herramientas no está en los argumentos de un
      comando: cualquier usuario de la máquina puede leerlos.
- [ ] Un inicio de sesión que falta, una cuenta agotada y una conversación perdida dan cada uno su propio código.
- [ ] Un comando fallido es un paso fallido, con su código de salida.
- [ ] Una detención termina el turno en menos de 5 segundos, y el siguiente mensaje funciona.
- [ ] Una llamada a una de nuestras herramientas puede tardar minutos. Sube el límite del programa si tiene uno.
- [ ] Se ha medido la memoria del programa tras un turno. Si supera los 640 MiB, sube `ENGINE_MEMORY_KIB` en
      `src/websocket/engine_session.rs`.
- [ ] Las cinco grabaciones y las pruebas están incluidas, sin datos privados.
- [ ] Las tablas de [Servidor WebSocket](../integration/01-websocket-server.es.md#outside-engines) y
      [Motores externos](../integration/06-outside-engines.es.md) incluyen el programa.

## Ver también

- [Arquitectura](02-architecture.es.md): dónde están los motores en el árbol de código.
- [Compilar desde el código](01-building-from-source.es.md): compilaciones, pruebas y comprobaciones.
- [Servidor WebSocket](../integration/01-websocket-server.es.md): las tramas que produce el traductor.
- [Agent Client Protocol](https://agentclientprotocol.com): el sitio del propio protocolo.
