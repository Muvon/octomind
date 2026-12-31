# Servidor WebSocket para sesiones remotas de agentes de IA

Usa el servidor WebSocket de Octomind para ejecutar sesiones remotas de agentes de IA desde clientes web, bots y automatizaciones con tramas JSON. Esta guía
cubre la configuración del servidor, ejemplos de cliente y la solución de problemas.

## Inicio rápido

```bash
# Start server
octomind server --host 127.0.0.1 --port 8080

# Connect with websocat
websocat ws://127.0.0.1:8080
```

Al conectar, el servidor envía una trama `status` de bienvenida. Crea o reanuda tu sesión, espera su estado de sesión y luego
envía un prompt. En `websocat`, introduce estos objetos JSON en líneas separadas:

```json
{"type":"session","request_id":"create-1","session_id":"my-session"}
```

Después de `Session created: my-session` o `Session resumed: my-session`:

```json
{"type":"message","request_id":"message-1","session_id":"my-session","content":"Explain src/main.rs"}
```

Una trama `session` deja la sesión lista y arranca la tarea en segundo plano que entrega los resultados programados y delegados.
`message` y `command` también pueden cargar directamente una sesión existente, pero nunca crean una que no exista.

## Arrancar el servidor

```bash
octomind server --host 127.0.0.1 --port 8080 --sandbox
```

| Opción | Valor predeterminado | Descripción |
|------|---------|-------------|
| `TAG` | `default` (`assistant`) | Nombre del agente (p. ej. `developer`) o del rol local |
| `--host` | `127.0.0.1` | Dirección de escucha |
| `--port`, `-p` | `8080` | Puerto. `0` elige uno libre; la línea de arranque `WebSocket server started on ws://<addr>` imprime la dirección enlazada |
| `--sandbox` | config `sandbox` (`false`) | Restringe las escrituras en disco al directorio de trabajo actual y a unas pocas rutas más, como `~/.local/share`, `~/.npm` y las carpetas temporales |
| `--allow-origin` | ninguno | Origen de navegador autorizado a conectar. Repetible |

| Entorno | Descripción |
|-------------|-------------|
| `OCTOMIND_SERVER_TOKEN` | Secreto compartido que cada handshake debe presentar como `Authorization: Bearer <token>`; sin definir = sin autenticación. Solo por entorno, así que nunca aparece en `ps` |
| `OCTOMIND_MEDIA_ROOT` | Desde dónde se leen los adjuntos de `message` (por defecto `/home/octo/.octomind/media`) |

En Unix, confirma que el proceso en ejecución es Octomind 0.80.2 o posterior; las versiones antiguas pueden terminar con SIGHUP.
Después envía `kill -HUP <pid>` al proceso del servidor tras guardar la configuración. Las conexiones siguen abiertas y los turnos en curso
conservan su configuración; las sesiones nuevas y los turnos siguientes usan los cambios aceptados. La dirección de escucha, los orígenes permitidos y
el token de conexión siguen requiriendo un reinicio. Consulta [recarga de configuración](../usage/03-configuration.es.md#recargar-un-proceso-en-marcha-unix).

## Autenticación

Quien embeba el servidor para sí (una app de escritorio, un editor) debería definir `OCTOMIND_SERVER_TOKEN` con un
secreto aleatorio por ejecución y enviarlo en cada conexión:

```bash
OCTOMIND_SERVER_TOKEN="$(openssl rand -hex 16)" octomind server --port 0
```

```
GET / HTTP/1.1
Authorization: Bearer <OCTOMIND_SERVER_TOKEN>
```

Un handshake sin el token correcto se rechaza con `HTTP 401` antes de la trama de bienvenida. La comprobación de `Origin` de abajo se ejecuta
primero: una página cuyo origen no esté en `--allow-origin` se rechaza con `403` envíe lo que envíe, y un
origen permitido sigue necesitando el token o recibe `401`.

## Orígenes de navegador

El servidor comprueba los orígenes de navegador durante el handshake, porque escuchar solo en loopback no impide que una página web
de tu navegador se conecte. Una conexión aceptada puede usar las herramientas configuradas y leer las respuestas de la sesión.

Por eso el servidor rechaza cualquier handshake con una cabecera `Origin` no listada en `--allow-origin`, con `HTTP
403` antes de la trama de bienvenida:

```bash
octomind server --allow-origin http://localhost:3000 --allow-origin https://dashboard.example.com
```

Los orígenes se comparan exactamente como los envía el navegador (esquema, host y puerto; sin barra final). Los clientes nativos
(`websocat`, el ejemplo en Python de abajo y clientes configurados sin cabecera Origin) no envían `Origin` y
conectan sin configuración.

## Un único principal por proceso

El servidor no tiene noción de usuario. Un proceso sirve una identidad: la configuración, los procesos de servidores MCP y los tokens OAuth son
globales del proceso y los comparten todas las sesiones, así que las llamadas de herramientas de cualquier sesión salen con las mismas credenciales.
`session_id` es solo un nombre, no una contraseña: cualquier conexión puede reanudar cualquier sesión.

Para servir a varios usuarios, ejecuta un proceso por usuario y da a cada uno un `OCTOMIND_DATA_DIR` distinto. Eso separa
su configuración, estado OAuth, sesiones, registros y cachés en todas las plataformas admitidas. Los medios usan una raíz aparte, así que define
también `OCTOMIND_MEDIA_ROOT` al compartir un host. Usa identidades de sistema operativo o contenedores distintos cuando necesites
aislar el sistema de archivos; el directorio de sockets del runtime depende del usuario del sistema, no de `OCTOMIND_DATA_DIR`.

```bash
OCTOMIND_DATA_DIR="$HOME/.octomind-alice" OCTOMIND_MEDIA_ROOT="$HOME/.octomind-alice/media" \
  octomind server --port 8081
```

## Registros

Los registros se escriben en `logs/websocket-debug.log` bajo `OCTOMIND_DATA_DIR`. Sin esa anulación, la raíz de datos es
`~/.local/share/octomind` en macOS/Linux y `%LOCALAPPDATA%/octomind` en Windows. El archivo se abre al arrancar. El `log_level`
de la configuración es `"info"` por defecto; `RUST_LOG` anula el filtro de rastreo. El filtro asigna actualmente
los valores no reconocidos, incluido el `"none"` de la configuración, a `info`; usa `RUST_LOG=off` para desactivar el rastreo.

```bash
RUST_LOG=debug octomind server
```

Para dejar configurado el registro de depuración, define esta clave de primer nivel en `config/config.toml` bajo la raíz de datos:

```toml
log_level = "debug"
```

## Protocolo

La comunicación usa mensajes JSON sobre WebSocket.

### Del cliente al servidor

**Creación de sesión** (con nombre automático):

```json
{
  "type": "session",
  "request_id": "req-003"
}
```

**Creación de sesión** (con nombre o reanudación):

```json
{
  "type": "session",
  "request_id": "req-004",
  "session_id": "my-session",
  "cwd": "/home/me/projects/app",
  "role": "developer",
  "capabilities": ["elicitation_v1"]
}
```

`session_id` es opcional. Omítelo para crear una sesión con nombre automático. Si das un nombre, el servidor reanuda la sesión en disco
en `sessions/<session_id>.jsonl.zst` bajo el directorio de datos si existe; si no, crea una sesión nueva
con ese nombre. La respuesta `status` distingue ambos casos: `"Session created: <id>"` frente a `"Session resumed: <id>"` (un
mensaje `session` nunca hace una llamada a la IA).

`cwd` es opcional: un directorio absoluto existente en el que se ejecuta la sesión. Todo lo que octomind resuelve a partir del directorio
de trabajo lo sigue: `AGENTS.md`, `.agents/` (salvaguardas, habilidades, herramientas) y el id de proyecto por el que los servidores MCP acotan su
estado. No se guarda con la sesión, así que envíalo en cada enlace. Un servidor puede alojar sesiones en muchos
directorios a la vez; con `--sandbox`, las escrituras siguen confinadas al directorio de arranque del servidor (más las rutas habituales
de datos y temporales), así que mantén los directorios de sesión bajo él.

`role` es opcional: una etiqueta de agente o nombre de rol bajo el que se ejecuta una sesión **creada** por este enlace, en lugar del rol
del servidor. La etiqueta se resuelve (y se arrancan sus servidores MCP) solo para esta sesión y queda fijada en ella: una reanudación posterior la
conserva. Una sesión reanudada mantiene el rol con el que ya corre diga lo que diga el enlace; cámbialo con el comando `role`.
Un rol que no se resuelve devuelve un `error` y no crea nada.

`engine` es opcional: otro programa para escribir código, instalado en la máquina del servidor, que ejecuta una sesión
**creada** por este enlace, como `claude`. Consulta [Motores externos](#motores-externos).

`resume` es opcional: `{"stream": "<id>", "after": <stream_seq>}` de un cliente que leía la salida de esta sesión
y perdió la conexión. Consulta [Posición del flujo y reanudación](#posición-del-flujo-y-reanudación).

`max_cost` es opcional: un límite de gasto en USD, mayor que `0`, para cada turno por separado. Pasado el límite, el turno se detiene antes de la
siguiente solicitud al modelo y su frame `cost` lleva `end_reason`. El siguiente `message` se responde con un límite nuevo. En esta sesión
sustituye a `max_request_spending_threshold`. Envíelo en cada bind: un bind sin él quita el límite. No se interrumpe una solicitud ya en curso,
incluida la ejecución de un agente delegado.

`skills` es opcional: nombres de skills activas desde el primer mensaje. Volver a hacer el bind con los mismos nombres las mantiene activas. Un
nombre que no se puede cargar rechaza el bind con `Skill <name> not found`.

Un bind que se une a un turno en curso no cambia `max_cost` ni las skills. Una sesión que ejecuta un programa externo (campo `engine`) rechaza
ambos campos.

`capabilities` es opcional: lo que este cliente implementa. Envíalo en cada enlace.

- `elicitation_v1`: el cliente responde a las preguntas de los servidores MCP (ver [Elicitación MCP](#elicitación-mcp) abajo). Sin
  ella la sesión las declina. Pertenece a la conexión que posee la salida de la sesión.
- `commands_v1`: el ack del enlace lista en `commands` los comandos de barra que la sesión puede ejecutar (ver abajo).

Un enlace con `resume` toma la salida de la sesión: desde entonces cada trama que produzca la sesión va a esta
conexión, incluido el resto de un turno que inició otra. Un enlace sin `resume` la toma solo cuando ninguna
conexión viva la posee (el propietario se desconectó); si no, la salida se queda donde está hasta que esta conexión envíe un `message`
o `command`, cuyo turno leerá entonces.

**Cancelar**: detiene el turno en curso de la sesión:

```json
{"type": "cancel", "request_id": "req-005", "session_id": "my-session"}
```

El servidor lee las tramas `cancel` mientras corre un turno, en cualquier conexión, y las confirma al instante. El turno se detiene como
con Ctrl+C y termina con su trama `cost` habitual, que lleva `"cancelled": true` (sin trama `error`). También
detiene un turno que la sesión inició por sí sola (una programación, un resultado delegado). Sin turno en curso, el ack es la única
respuesta.

**Cerrar**: descarga una sesión de la memoria del servidor:

```json
{"type": "close", "request_id": "req-006", "session_id": "my-session"}
```

**Respuesta de elicitación**: responde a la pregunta de un servidor MCP (ver [Elicitación MCP](#elicitación-mcp)):

```json
{"type": "elicitation_response", "request_id": "req-007", "session_id": "my-session", "id": "e1", "result": {"action": "accept", "content": {"size": "L"}}}
```

Un servidor de larga duración mantiene en memoria cada sesión enlazada. `close` descarta la sesión y todo su estado de ámbito
de sesión (incluidas sus programaciones y trabajos en segundo plano) y responde con un `status` cuyo `data` es
`{"command_type": "close", "was_loaded": true|false}`. El registro de la sesión queda en disco, así que un enlace `session` posterior la reanuda.
Se rechaza con un `error` de ocupado mientras la sesión ejecuta un turno.

Las tramas `message` y `command` requieren una sesión establecida. Enviar una para un `session_id` que no está ni en memoria
ni en disco devuelve:

```json
{
  "type": "error",
  "message": "Session not found: my-session. Send a \"session\" message first to create or resume a session."
}
```

El servidor nunca crea automáticamente una sesión a partir de una trama `message`/`command`.

**Mensaje**: envía entrada del usuario:

```json
{
  "type": "message",
  "request_id": "req-001",
  "session_id": "my-session",
  "content": "Explain the auth module"
}
```

**Mensaje de comando**: ejecuta un comando de sesión:

```json
{
  "type": "command",
  "request_id": "req-002",
  "session_id": "my-session",
  "command": "mcp",
  "args": ["list"]
}
```

`request_id` es opcional en toda trama del cliente. Si está, el servidor lo devuelve en la trama `ack` inmediata y en los
errores de validación, para que los clientes correlacionen las entradas aceptadas y rechazadas sin depender solo del orden.

**Mensaje con adjuntos**: medios subidos fuera de banda y referenciados por un ID opaco:

```json
{
  "type": "message",
  "session_id": "my-session",
  "content": "What is wrong with this screenshot?",
  "attachments": [
    {"id": "AbCdEf0123456789GhIjKlMn", "kind": "image", "media_type": "image/png", "name": "screenshot.png", "size": 1234}
  ]
}
```

`attachments` es opcional. `content` puede estar vacío cuando hay al menos un adjunto. `kind` es `image`, `video`
o `audio`. `id` son exactamente 24 caracteres alfanuméricos ASCII y nunca se interpreta como ruta: el servidor localiza el
archivo en la raíz de medios (`OCTOMIND_MEDIA_ROOT`, por defecto `/home/octo/.octomind/media`) cuyo nombre empieza por `<id>.`. Quien
escribe debe guardar el archivo como `<id>.<ext>` (la extensión es obligatoria, porque la necesita la detección de formato y para que
el archivo siga navegable en una interfaz de archivos) y debe haber exactamente uno; cero o varias coincidencias
producen un error. El archivo debe ser un archivo normal (los enlaces simbólicos se rechazan). Antes de abrir ningún archivo, el servidor comprueba
que el modelo de la sesión admite la modalidad pedida (visión para `image`, vídeo para `video`) y si no rechaza el mensaje
entero con una trama `error`. De los adjuntos `audio` solo se valida que sean legibles y aún no se reenvían
al modelo.

Para preparar el ejemplo de imagen, pon un PNG real llamado `screenshot.png` en tu directorio actual y empieza con una
raíz de medios que controles (el `size` del JSON de arriba es metadato ilustrativo; el servidor lee el archivo real):

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/AbCdEf0123456789GhIjKlMn.png"
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" octomind server
```

`command` es el nombre del comando de barra **sin** la `/` inicial (consulta [Comandos de
sesión](../reference/02-session-commands.es.md) para la lista completa). `args` es opcional. El canal de comandos solo acepta
comandos reconocidos: uno desconocido devuelve una trama `error`; **no** se trata como texto libre para la IA. Para eso usa una
trama `message`.

El comando `done` (`/done`) comprime la conversación y responde con una trama `status` con datos (`"Conversation
compressed"` o `"Nothing to compress"`). Con argumentos, procesa después su texto unido como un mensaje de usuario
posterior:

```json
{"type":"command","session_id":"my-session","command":"done","args":["Summarize the remaining work"]}
```

**Observar**: convierte la conexión en observadora de solo lectura de todas las sesiones del servidor (ver [Conexiones observadoras](#conexiones-observadoras)):

```json
{"type": "observe", "sessions": [{"session_id": "my-session", "stream": "3f9a0c6e2b7d41e8a5c09d6f1b2e7a34", "after": 41}]}
```

`sessions` es opcional: una marca por sesión que indica dónde dejó de leer una conexión observadora anterior. `observe` se
responde con una trama `observing`, no con un `ack`.

### Concurrencia

Una conexión procesa una trama del cliente cada vez; las enviadas mientras una se ejecuta esperan y se ejecutan en orden después. Las
excepciones son `cancel`, `run_log`, `elicitation_response`, `oauth_response` y `oauth_start`: todas se atienden al instante, incluso durante
una trama en ejecución.
`run_log` no adquiere el bloqueo de la sesión padre.
Entre conexiones, un bloqueo por sesión rechaza un `message` o `command` mientras la sesión procesa otra
petición o trabajo de la bandeja:

```json
{
  "type": "error",
  "message": "Session 'my-session' is busy processing another request. Please wait.",
  "request_id": "req-001"
}
```

El error de ocupado devuelve el `request_id` de la trama rechazada (se omite si no lo tenía).

Cuando todo el servidor tiene demasiadas peticiones en curso (consulta [Límites del transporte](#límites-del-transporte)), el
mensaje es `WebSocket server is busy processing another request. Please wait.` y el error lleva
`"code": "server_busy"`. La trama rechazada no se ejecutó; vuelve a enviarla más tarde.

Espera a que termine antes de enviar la siguiente petición. Los turnos de IA terminan con `cost`, también cuando fallan (antes llega una trama
`error`) o se detienen; los comandos terminan con un `status` con `data`, o con un `error`. `done` con argumentos envía
su estado de comando antes del turno de IA posterior, así que espera también al `cost` de ese turno. Un `message` rechazado antes de que empiece
su turno (sesión desconocida u ocupada, adjunto ilegible) termina con un `error` con su `request_id` y sin trama
de costo. Usa conexiones separadas para trabajo concurrente en distintas sesiones.

Un turno no depende de la conexión que lo inició. Si ese cliente se desconecta, el turno sigue y sus
tramas se retienen para el siguiente enlace de la sesión (ver [Posición del flujo y reanudación](#posición-del-flujo-y-reanudación)); hasta que
termine, las demás tramas de la sesión reciben el error de ocupado. Una conexión posee la salida de una sesión a la vez: aquella cuyo
`message` o `command` inició el turno actual, salvo que un enlace posterior la haya tomado (ver `resume` arriba). Los turnos en segundo plano
(programaciones, resultados delegados) se emiten a ese propietario, o solo se retienen cuando ninguna conexión posee la salida.

### Del servidor al cliente

El servidor envía un `ack` genérico antes de despachar una trama JSON validada, con estas excepciones: `session` se
confirma después de que el enlace tenga éxito o falle, así que su ack puede informar la posición del flujo; `observe` recibe `observing`;
`oauth_response` y `oauth_start` se atienden al instante sin `ack` genérico. Un `ack` confirma la recepción, no una ejecución correcta:

```json
{
  "type": "ack",
  "request_id": "req-001",
  "message_type": "message",
  "session_id": "my-session",
  "status": "received"
}
```

`request_id` y `session_id` se omiten cuando la entrada no los incluía. El JSON mal formado y los fallos de validación
no producen `ack`; producen una trama `error`, salvo las peticiones `run_log` decodificadas, cuyos fallos de validación
usan una respuesta `run_log` con un campo `error`. Si una trama decodificada falla la validación del protocolo, su error devuelve el `request_id`. Los errores de una trama `message` también; algunos errores de comando, incluidos los de comando desconocido, lo omiten. Los flujos de respuesta no
devuelven los ID de petición; la trama `cost` que cierra un turno de `message` sí (ver Seguimiento de costos).

El `ack` de una trama `session` lleva además `capabilities`, omitido en los demás acks:

- `message_attachments_v1`: las tramas `message` pueden incluir `attachments`.
- `session_control_v1`: el servidor acepta tramas `cancel` y `close` y un `role` de enlace, y devuelve el
  `request_id` de una petición en la trama de costo que cierra su turno.
- `run_events_v1`: las ejecuciones `tap` delegadas tienen su propio flujo de eventos en vivo y reproducción con `run_log`.
- `stream_resume_v1`: la salida de la sesión lleva `stream_seq`, y un enlace puede hacer `resume` (abajo).
- `elicitation_v1`: los servidores MCP pueden pedir datos al usuario a mitad de una llamada de herramienta (abajo). Un cliente se adhiere listando
  `"capabilities": ["elicitation_v1"]` en su enlace `session`; sin ello la sesión declina toda elicitación.
- `commands_v1`: un cliente que la liste en su enlace `session` recibe `commands` en el ack de ese enlace: los comandos de barra
  que la sesión puede ejecutar, en el orden de `/help`, cada uno `{"name", "description", "hint"?}`. `name` no lleva `/` inicial y es lo que
  lleva una trama `command` (los comandos propios se listan como `run <name>`). `hint` es la forma del argumento, como
  `[provider:model]`, y solo falta cuando el comando no admite argumento. Los comandos que actúan sobre la terminal propia de la CLI
  (`copy`, `reply`, `clear`, `new`, `image`, `video`, `analyze`, `exit`) se dejan fuera. La lista sigue la configuración con la que corre
  la sesión, así que léela en el ack de cada enlace. Sin la capacidad el ack no lleva `commands`.
- `observe_v1`: el servidor acepta una trama `observe` y convierte esa conexión en observadora de solo lectura (ver
  [Conexiones observadoras](#conexiones-observadoras)). También se lista en la trama `observing`.
- `engine_<id>_v1`: una por cada [motor externo](#motores-externos) instalado en esta máquina, como `engine_claude_v1`.
  También se lista en la trama `observing`.

```json
{"type":"ack","message_type":"session","session_id":"my-session","status":"received","capabilities":["…","commands_v1"],"commands":[{"name":"help","description":"Show this help message"},{"name":"model","description":"View or change current AI model","hint":"[provider:model]"}],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":0}
```

#### Reintentos del proveedor

Una trama `retry` identifica una petición al modelo que falló mientras el turno espera para reintentar. `purpose` es `main` o
`compression` (decisiones y resúmenes de compresión). `provider` y `model` identifican la petición
enviada por Octomind; los alias de proxy como `octohub:auto` se resuelven en el servicio remoto. `attempt` cuenta los reintentos, empezando
en 1, y `max_retries` excluye la petición original. `reason` es una causa breve como `HTTP 503`,
`connection error` o el genérico `request failed`; no contiene cuerpo de respuesta ni credenciales.
Los clientes pueden mostrar `message` directamente. Una trama de reintento no termina el turno.

```json
{"type":"retry","purpose":"compression","provider":"octohub","model":"auto","attempt":1,"max_retries":1,"delay_ms":30000,"reason":"request failed","message":"Model request failed [compression, octohub:auto] (request failed) — retrying in 30s, retry 1/1","session_id":"my-session","stream_seq":7}
```

#### Posición del flujo y reanudación

Una sesión cargada en el proceso del servidor posee un **flujo** de salida, identificado por un id hexadecimal opaco que cambia cuando el
proceso se reinicia o la sesión se cierra y se vuelve a cargar. Cada trama que produce la sesión (`assistant`, `thinking`,
`tool_use`, `tool_result`, `cost`, `status`, `error`, `mcp_notification`, `skill`, `evolution`, `injected`, `retry`, `elicitation`)
lleva un `stream_seq` de primer nivel: 1, 2, 3… por flujo, sin huecos, incluidas las tramas producidas sin ninguna conexión
enlazada. Las que solo responden a una trama del cliente en esa conexión no llevan ninguno: `ack`, `run_log`, el `status` propio del
enlace, la respuesta de `close` y los errores que rechazan una trama antes de que empiece su turno (ocupado, `Session not found`, adjunto
incorrecto, `Internal error`, entrada mal formada o inválida).
`run_event` mantiene su propio `seq` por ejecución.

```json
{"type":"assistant","content":"The auth module validates credentials.","session_id":"my-session","stream_seq":7}
```

El ack de un enlace correcto informa del flujo y del `stream_seq` más alto asignado hasta ahora (0 si no hay):

```json
{"type":"ack","request_id":"bind-2","message_type":"session","session_id":"my-session","status":"received","capabilities":["message_attachments_v1","session_control_v1","run_events_v1","stream_resume_v1","elicitation_v1","commands_v1","observe_v1"],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":7,"resumed":true}
```

El ack de un enlace fallido no lleva `stream` ni `stream_seq`. El servidor retiene las tramas más recientes de cada flujo, hasta 2 MiB
y 4096 tramas por flujo (se descartan primero las más antiguas; la más nueva se conserva siempre, por grande que sea). Un cliente que perdió la conexión vuelve a enlazar
con `"resume": {"stream": "<id>", "after": <last stream_seq it received>}`. Si el flujo coincide, siguen retenidas todas las tramas
posteriores a ese punto y caben en una reproducción (8 MiB y 4096 tramas, la mitad de los límites de salida de la conexión,
así que una sola trama retenida mayor que eso nunca se reproduce), el ack lleva `"resumed": true` y esas tramas lo siguen de inmediato, en orden e
idénticas byte a byte al primer envío, antes del `status` del enlace y de cualquier trama nueva; después el flujo continúa en vivo,
incluido el resto de un turno en marcha. Si no, el ack lleva `"resumed": false`, no se reproduce nada y el
cliente recarga su estado desde su propio almacén. `resumed` solo está presente cuando el enlace pidió reanudar.

Un turno de IA correcto llega como un **flujo** de tramas: cero o más tramas `thinking`, `tool_use`, `tool_result` y
`assistant`, terminado por una trama `cost` final que marca el fin del turno.

Una llamada `code` (modo código, ver [herramientas MCP](../usage/07-mcp-tools.es.md#llamar-herramientas-externas-desde-scripts-herramienta-code)) va
seguida de una trama `tool_use` y una `tool_result` por cada llamada de herramienta que haga su script, enviadas cuando cada llamada empieza y
termina. Su `tool_id` es `<code tool_id>:<n>`, donde `n` cuenta las llamadas en el orden en que el script las inició.

**Respuesta del asistente:**

```json
{
  "type": "assistant",
  "content": "The auth module validates credentials and creates sessions.",
  "session_id": "my-session"
}
```

`step` es un campo opcional de assistant que usa la salida JSONL de flujos externos; las respuestas normales de sesión por WebSocket lo
omiten.

**Contenido de razonamiento** (modelos con razonamiento extendido):

```json
{
  "type": "thinking",
  "content": "I will inspect the available tools first.",
  "session_id": "my-session"
}
```

**Ejecuciones de agentes delegadas (`run_events_v1`):**

Tras enlazar la sesión padre con una trama `session`, cada conexión enlazada a ella recibe tramas `run_event` de los agentes
`tap(action="run")`. Llegan al instante, tanto durante turnos del padre como entre ellos, incluso después de
`cost` con `pending_work: true`. Los clientes desconectados no detienen la grabación; reconecta, enlaza y pide una reproducción.
El razonamiento, texto y herramientas del hijo de tap ya no llegan como tramas `thinking`, `assistant`, `tool_use` o
`tool_result` normales del padre. La salida propia del padre y la entrega posterior del hijo a la bandeja conservan sus formas.
La salida de tap en CLI, JSONL y ACP no cambia.

```json
{"type":"run_event","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","seq":17,"event":{"kind":"assistant","content":"Checking the implementation…"}}
```

`seq` empieza en 1 para cada ID de ejecución y aumenta con cada evento emitido. Reanudar el mismo ID continúa su
secuencia. `event` tiene una de estas formas:

```json
{"kind":"prompt","content":"Review the implementation"}
{"kind":"assistant","content":"Response chunk"}
{"kind":"thinking","content":"Reasoning chunk"}
{"kind":"tool_use","tool":"read","tool_id":"call-1","params":{"path":"src/main.rs"}}
{"kind":"tool_result","tool_id":"call-1","content":"File contents","success":true}
{"kind":"usage","cost":0.12,"input_tokens":1200,"output_tokens":300}
{"kind":"status","status":"running"}
{"kind":"status","status":"failed","error":"Failure details"}
```

El estado es `running` al lanzar y `done`, `failed` o `cancelled` al terminar. `error` es opcional. Los eventos de prompt
contienen la tarea enviada al hijo en el turno inicial y en cada reanudación. Los resultados de herramienta solo incluyen actualizaciones finales.
El uso refleja los metadatos acumulados `octomind.usage` del hijo. Una actualización que no se pueda asignar a un evento de ejecución se
registra y se omite; no detiene la ejecución ni impide que sigan emitiéndose eventos.

Pide la reproducción sin esperar a que termine un turno del padre:

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","request_id":"log-1"}
```

Una petición válida recibe el `ack` habitual y después:

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","status":"running","source":"live","seq":3,"truncated":false,"events":[{"kind":"status","status":"running"},{"kind":"prompt","content":"Review the implementation"},{"kind":"assistant","content":"Checking…"}],"request_id":"log-1"}
```

Mientras la ejecución corre en el registro de este padre, `source` es `live`. Los fragmentos consecutivos de assistant o thinking se
fusionan en la instantánea. Su búfer está limitado a 4 MiB de contenido o 4096 eventos por ejecución; los eventos más antiguos se descartan si hace falta y
`truncated` pasa a `true`. Un evento final libera el búfer en vivo. Una reanudación abre un búfer nuevo para ese turno.

La instantánea en vivo y su `seq` se capturan de forma atómica con la emisión de eventos. Mientras la reproducción está pendiente, guarda en
búfer las tramas `run_event` entrantes de esa ejecución. Instala la instantánea, descarta las tramas en búfer o en vivo con `seq <=` el
`seq` de la respuesta y aplica en orden las de número mayor. Así se evitan huecos y fragmentos duplicados aunque los eventos
lleguen antes que la respuesta. Con `truncated: true`, la instantánea omite expresamente contenido antiguo.

Si no, `source` es `disk`: el cargador de sesiones existente lee `<sessions dir>/<run_id>.jsonl.zst`. Los mensajes almacenados de usuario,
asistente, razonamiento, llamada y resultado de herramienta se asignan a los eventos correspondientes; los mensajes de sistema y los marcadores
se omiten. La reproducción desde disco refleja la conversación restaurada por el cargador (incluidos los límites de compresión y restauración),
con los mismos límites de contenido y eventos que las instantáneas en vivo. Una respuesta recortada lleva `truncated: true`.
Los mensajes de herramienta persistidos no tienen hoy campo de éxito, así que los eventos `tool_result` de disco omiten `success`; los clientes no deben
interpretar su ausencia como éxito. El estado viene del registro del padre cuando se conoce; si no,
`unknown`; `role` se omite si se desconoce. `seq` es la última secuencia observada de un registro de ejecución conservado, o 0 sin
él. `request_id` se devuelve cuando se envía. Cuando la sesión registró uso, un evento final `usage` lleva sus totales
(el costo incluye las subdelegaciones de la propia ejecución); una sesión sin uso registrado no emite ninguno.

Con `"summary":true`, la respuesta tiene los mismos campos pero `events` contiene solo el último evento `usage` (vacío cuando no se
conoce ninguno) y `truncated` es `false`. Los servidores anteriores a ese campo lo ignoran y envían el registro completo.

Los ID de ejecución deben coincidir con la forma generada `tap-<role-slug>-<6 lowercase hex digits>`. Los fallos de validación y reproducción usan una
respuesta `run_log` con un campo `error`, nunca una trama `error` de turno. Los ID inválidos se rechazan sin `ack`;
las peticiones válidas reciben un `ack` antes de la reproducción. Las respuestas fallidas devuelven el ID de sesión, el de ejecución y el ID de petición opcional,
omiten `role` y tienen esta forma:

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-missing-000000","status":"unknown","source":"disk","seq":0,"truncated":false,"events":[],"error":"run not found: tap-missing-000000","request_id":"log-1"}
```

Las respuestas correctas omiten `error`. Cuando no existen ni datos en vivo ni archivo de sesión, el mensaje de error es
`run not found: <id>`. Los fallos de reproducción no marcan como fallido un turno abierto del padre.

**Ejecución de herramientas:**

```json
{
  "type": "tool_use",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "params": {"action": "list"},
  "session_id": "my-session"
}
```

**Resultado de herramienta:**

```json
{
  "type": "tool_result",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "content": "No capabilities installed in any tap.",
  "success": true,
  "session_id": "my-session"
}
```

**Seguimiento de costos**: todos los contadores y el costo son acumulados de la sesión, no solo de esta petición:

```json
{
  "type": "cost",
  "session_tokens": 9500,
  "session_cost": 0.0,
  "input_tokens": 5000,
  "output_tokens": 1000,
  "cache_read_tokens": 3000,
  "cache_write_tokens": 500,
  "reasoning_tokens": 0,
  "session_id": "my-session"
}
```

`session_cost` es siempre un número. Una solicitud cuyo precio no se conoce cuenta como `0`, y el evento lleva entonces
`unpriced: true`.

`end_reason` solo aparece en un turno detenido por el `max_cost` del bind. Su valor es `cost_limit`.

`pending_work: true` indica que el turno dejó trabajo que emitirá por sí solo un turno posterior; `cancelled: true` indica que una
trama `cancel` detuvo el turno. Ambos se omiten cuando son falsos.

`request_id` devuelve el id de la trama del cliente cuyo turno cierra este costo. Los costos de turnos que la sesión ejecuta por sí sola
(trabajo inyectado vaciado antes de un `message`, o un turno de bandeja en segundo plano) no lo llevan, así que un cliente identifica
exactamente el final de su petición en lugar de contar tramas de costo. Cada turno cierra con su propio costo: uno que falló envía primero su trama `error`,
uno detenido por `cancel` no envía trama `error`.

**Estado:**

```json
{
  "type": "status",
  "message": "Command '/mcp list' executed successfully",
  "session_id": "my-session",
  "data": { "command_type": "mcp" }
}
```

Tanto `session_id` como `data` son opcionales. El estado de bienvenida al conectar omite `session_id`. Los estados de finalización
de comandos siempre incluyen `data`, con metadatos del comando (en comandos simples atendidos) o con el resultado JSON estructurado del comando
(p. ej. `mcp list`, `info`). Así los clientes distinguen la finalización de un comando de las tramas de estado de conexión y
sesión.

**Error:**

```json
{
  "type": "error",
  "message": "session_id cannot be empty",
  "request_id": "req-001"
}
```

`request_id` aparece solo cuando el servidor puede asociar el error con un ID dado por el cliente.

**Notificación MCP:**

```json
{
  "type": "mcp_notification",
  "server": "filesystem",
  "method": "notifications/tools/list_changed",
  "params": {},
  "tool_id": "call_123"
}
```

`tool_id` es opcional y aparece cuando un token de progreso MCP puede asociarse a una llamada de herramienta.

**Ciclo de vida de habilidades:**

```json
{
  "type": "skill",
  "action": "activate",
  "name": "programming-rust",
  "trigger": "file(Cargo.toml)",
  "session_id": "my-session"
}
```

**Ciclo de vida de evolución de comportamiento fundamentada** (la trama sigue definida, pero el código actual de octomind no la produce):

```json
{
  "type": "evolution",
  "action": "promoted",
  "id": "evo-schema-check-a1b2c3d4",
  "name": "evolved-schema-check-a1b2c3",
  "kind": "validator",
  "state": "active",
  "scope": { "project": "octomind", "domain": "developer" },
  "session_id": "my-session"
}
```

La evolución es un evento aparte y no un `status` con `data`, porque los clientes existentes tratan los estados con datos
como finalización de comando.

**Mensaje inyectado**: un mensaje añadido a la sesión por algo distinto del usuario, emitido justo antes de que la IA
lo procese:

```json
{
  "type": "injected",
  "source_kind": "schedule",
  "source_label": "schedule abc12345",
  "content": "Run the test suite",
  "session_id": "my-session"
}
```

`source_kind` es uno de: `schedule`, `monitor`, `background_job`, `tap_run`, `skill`,
`skill_validator`, `inject`, `webhook`, `guardrail_hook`, `guardrail_validator`.

Después de cargar una sesión (por un enlace, o por un `message` o `command` de una sesión en disco), el servidor ejecuta un
monitor en segundo plano para ella hasta que se descargue (`close`, `/exit`). Vigila la bandeja de la sesión (programaciones,
agentes en segundo plano, webhooks, resultados delegados). Se disparan **de forma asíncrona, sin prompt del usuario**, y producen
tramas `injected` seguidas del flujo normal `thinking`/`tool_use`/`tool_result`/`assistant`/`cost`. El monitor
pertenece a la sesión, no a una conexión: una programación temporizada o por inactividad, o un resultado delegado que llega después de que todos
los clientes se desconectaran, se ejecuta igual y sus tramas van al flujo de la sesión. Un cliente que enlace después con `resume`
las lee; un [observador](#conexiones-observadoras) las recibe en vivo. Los clientes deben atender tramas del servidor en
cualquier momento, no solo como respuesta directa a un `message`.

#### Elicitación MCP

Cuando un servidor MCP envía `elicitation/create`, un cliente enlazado con `elicitation_v1` recibe una trama
`elicitation`. `params` es la petición propia de MCP, sin cambios (`"mode":"form"` con `message` y `requestedSchema`, o modo URL).
`tool_id` está presente cuando la pregunta pertenece a una llamada de herramienta conocida.

```json
{"type":"elicitation","session_id":"my-session","id":"e1","server":"forms","tool_id":"call-1","params":{"mode":"form","message":"Pick a size","requestedSchema":{"type":"object","properties":{"size":{"type":"string"}}}}}
```

Responde con un `elicitation_response` que lleve el mismo `id` y el resultado propio de MCP (`action` es `accept`, `decline` o
`cancel`; `content` acompaña a `accept`):

```json
{"type":"elicitation_response","session_id":"my-session","id":"e1","result":{"action":"accept","content":{"size":"L"}}}
```

La respuesta se confirma y se aplica al instante, incluso con el turno de la sesión en marcha. Un `id` sin pregunta
pendiente (ya respondida, o su llamada de herramienta terminó) recibe una trama `error` con el `request_id` de la respuesta y
`"code": "elicitation_gone"`; compara el código, ya que los proxies pueden reescribir el texto del error:

```json
{"type":"error","message":"no pending elicitation 'e1'","request_id":"req-007","code":"elicitation_gone"}
```

Las preguntas las responde la conexión que posee la salida de la sesión (ver `resume` arriba) cuando su último enlace
listó `elicitation_v1`; si no, la sesión las declina. Cuando una conexión capaz toma la salida, el
servidor reenvía todas las tramas `elicitation` sin responder tras el ack del enlace y las tramas reanudadas, así que los clientes deduplican por
`id`. Una pregunta termina (respondida como `cancel`) cuando termina su llamada de herramienta, cuando ninguna conexión viva posee ya
la salida o cuando se cierra la sesión. Un cliente debe cerrar cualquier formulario abierto cuando llegue la trama `cost` del turno.

#### OAuth de navegador para MCP

Una API de confianza activa esta opción para la conexión WebSocket propietaria en su enlace de sesión:

```json
{"type":"session","session_id":"my-session","capabilities":["oauth_v1"],"oauth_redirect_uri":"https://octomind.run/oauth/callback"}
```

Pasa el callback real del navegador: HTTPS, o HTTP en loopback para desarrollo local. No se permiten credenciales, query
ni fragmento. No uses una redirección elegida por un navegador no fiable. Mantenla igual al volver a enlazar la sesión
cargada. Sin la capacidad, el comportamiento de inicio de sesión no cambia.

Una petición, incluida una de un tap anidado, se envía a todas las conexiones que enlazaron la sesión principal con `oauth_v1`, sea cual sea la que posee su salida, y cualquiera de ellas puede responder. Abre `url` tal como viene;
`via` es opcional e identifica la ejecución de tap de origen cuando se conoce.

```json
{"type":"oauth_request","session_id":"my-session","id":"opaque-id","server":"calendar","resource":"https://calendar.example/mcp","url":"https://provider.example/authorize?...","via":"tap-run-id"}
```

Responde durante el arranque o un turno activo con el estado devuelto y exactamente uno de `code` y `error`. Para omitir,
envía `"error":"access_denied"` y el estado de la URL de la petición. Si no hay nadie a quien preguntar, envía
`"error":"interaction_required"`: el trabajo sigue sin el servidor y el intento termina como `cancelled`.

```json
{"type":"oauth_response","session_id":"my-session","id":"opaque-id","state":"provider-state","code":"provider-code"}
{"type":"oauth_result","session_id":"my-session","id":"opaque-id","server":"calendar","status":"connected"}
```

Los estados de resultado son `connected`, `cancelled`, `failed` y `expired`. El intento espera hasta cinco minutos.
Las respuestas OAuth mal formadas, inválidas, de estado erróneo, ya consumidas o caducadas reciben un
`error` privado con código `oauth_gone` en el socket que responde, sin consumir ninguna petición pendiente.
Su `request_id` es el `id` OAuth de la respuesta, no un ID de turno. Se omite salvo que el
ID tenga entre 1 y 128 caracteres, todos letras ASCII, dígitos, puntos, guiones bajos o guiones.
Durante una desconexión, la autorización sigue usando la ruta de navegador negociada y espera a un propietario capaz.
Un propietario capaz que vuelve a enlazar recibe las peticiones sin responder y hasta 32 resultados de los últimos 60 segundos.
Deduplica por `id`; un resultado reenviado contiene solo la sesión, el ID de petición, el nombre del servidor y el estado. Estas tramas privadas no están
en la reproducción del flujo, ni se escriben en registros de chat o tap, ni se envían a observadores. PKCE y el intercambio de tokens se quedan en el
intento de origen; los tokens nunca cruzan este protocolo.

El usuario también puede iniciar sesión más tarde, sin ningún turno en marcha. Guarda `server` y `resource` (la dirección del
servidor MCP, opcional) de la petición y envíalos con un `id` propio cuando el ack del enlace incluya `oauth_start_v1`:

```json
{"type":"oauth_start","session_id":"my-session","id":"client-id","server":"calendar","resource":"https://calendar.example/mcp"}
```

No se llama a ningún modelo. El servidor responde con un `oauth_request` con tu `id` y después con su `oauth_result`; si ya hay
un token válido, solo llega el resultado. Si aún espera una petición para el mismo servidor, se reenvía esa con su propio
`id`. El siguiente turno de la sesión encuentra las herramientas del servidor. Un `error` con código `oauth_unavailable` y tu
`id` como `request_id` significa que el inicio de sesión no puede empezar aquí: la trama no es válida, la sesión no está
cargada, o esta conexión no la enlazó con `oauth_v1`.

#### Motores externos

Una sesión puede ejecutarla otro programa para escribir código en lugar del propio octomind. El programa trabaja con su propio
inicio de sesión, sus propios modelos y sus propias herramientas. [Motores externos](06-outside-engines.es.md) tiene un cliente completo, el inicio de sesión de cada programa
y las diferencias entre ellos. Indica el programa en `engine` al crear la sesión:

```json
{"type":"session","session_id":"my-session","engine":"claude","cwd":"/home/me/projects/app","role":"developer"}
```

| `engine` | Programa | Comandos que deben estar en `PATH` |
|----------|---------|--------------------------------|
| `octomind` (también si falta) | el propio octomind | ninguno |
| `claude` | Claude Code | `claude` |
| `codex` | Codex | `codex-acp` |
| `antigravity` | Antigravity | `agy` |
| `opencode` | OpenCode | `opencode` |
| `pi` | Pi, no en Windows | `pi-acp` y `pi` |

Una sesión conserva para siempre su motor y su `cwd`. Envía el mismo `engine` en cada enlace: se rechaza un enlace que lo omite
o que nombra otro. El programa tiene acceso completo a la máquina y nunca pide permiso. octomind añade a sus instrucciones el
texto `system` del rol y le ofrece las herramientas de los servidores MCP del rol, pero ninguna de las propias de octomind.

Las tramas son las descritas arriba, con estas diferencias:

- `cost` lleva los tokens que informa el programa. `session_cost` es siempre `0`, porque la persona paga al fabricante del
  programa.
- Cuando el programa empieza un turno por sí solo, por ejemplo al terminar un comando en segundo plano, lo abre una trama
  `injected` con `source_kind` `background_job`.
- Mientras corre un turno, cada minuto llega un `status` sin `data`, también si el programa calla.
- Una pregunta del programa a la persona es una trama `elicitation`.
- Los únicos comandos son `model` y `effort`. En la respuesta, `new_model` es el id de modelo del propio programa, y está vacío
  mientras el programa usa el que trae por defecto. Tras el `cost` de un turno, un estado `model` dice qué modelo respondió, si
  eso es nuevo.

El programa arranca con el primer mensaje. El servidor termina el que lleva más tiempo inactivo cuando la memoria de la máquina
no permite más, y termina también un programa que no reacciona a `cancel` en cinco segundos. El mensaje siguiente continúa la
conversación desde los archivos del propio programa.

Los errores de una sesión así llevan un `code`. Tras un error durante un turno llega su `cost`, como siempre.

| `code` | Significado |
|--------|---------|
| `engine_unavailable` | octomind no conoce este motor, o su programa no está instalado |
| `engine_sign_in` | La persona tiene que iniciar sesión en el programa o darle una clave |
| `engine_limit` | Se agotó la cuenta de la persona con el fabricante del programa |
| `engine_session_lost` | El programa ya no tiene esta conversación |
| `engine_failed` | Cualquier otra cosa, con las palabras del programa |

#### Conexiones observadoras

Un observador registra lo que hacen las sesiones del servidor sin dirigir ninguna: una conexión observadora ve la
salida de todas las sesiones, incluidos los turnos que corren sin cliente enlazado. Envía `observe` una vez, antes de que la conexión enlace
ninguna sesión (después de un enlace se rechaza con `observe must come before any session bind on a connection`, porque una
conexión que posee la salida de una sesión o responde sus preguntas no puede dejar de hacerlo); la conexión es observadora
durante toda su vida. Cualquier otra trama del cliente en ella (`session`, `message`, `cancel`, un segundo `observe`…) se responde con
`{"type":"error","message":"observer connections are read-only"}` y la conexión sigue abierta. Un observador nunca posee la
salida de una sesión, nunca responde elicitaciones y no cuenta como cliente enlazado. Puede haber cualquier número de observadores
conectados; cada uno recibe todo.

Tramas que el servidor envía a un observador:

1. `observing`, siempre primero, con las mismas `capabilities` que lista un ack de enlace (incluida `observe_v1`):

   ```json
   {"type":"observing","capabilities":["message_attachments_v1","…","observe_v1"]}
   ```

2. Por cada flujo abierto en el servidor, `stream_open` y luego la reproducción de ese flujo. Un flujo que se abre después (se carga una
   sesión) envía `stream_open` con `last_seq` 0 y `gap` falso antes de su primera trama:

   ```json
   {"type":"stream_open","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","last_seq":41,"gap":false}
   ```

3. `observed`, por cada trama que numera un flujo de sesión, reproducida o en vivo. `frame` es exactamente la trama que lee un cliente
   enlazado, con `stream_seq` incluido:

   ```json
   {"type":"observed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","frame":{"type":"assistant","content":"Done.","session_id":"my-session","stream_seq":42}}
   ```

4. `stream_closed`, cuando se descarga la sesión (`close`, `/exit`). Cargarla de nuevo abre un flujo nuevo:

   ```json
   {"type":"stream_closed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34"}
   ```

Las tramas de una sesión llegan en orden, y la reproducción se une a las tramas en vivo sin huecos ni duplicados. La reproducción
sale de la misma retención de 2 MiB que usa un enlace `resume`:

- Una marca de la sesión con el **mismo** `stream` reproduce las tramas retenidas con `stream_seq` mayor que `after`.
  `gap` es `true` cuando la trama retenida más antigua tiene un número superior a `after + 1`: la retención descartó tramas que el observador nunca
  vio, así que registra que se perdió la salida entre `after` y el primer `stream_seq` reproducido.
- Sin marca, o con una marca de otro `stream` (la sesión se recargó o el servidor se reinició), se reproducen todas las tramas
  retenidas. `gap` es `true` cuando el `stream_seq` retenido más antiguo es mayor que 1.

Un `observe` reproduce como máximo 8 MiB y 4096 tramas en total, la mitad de los límites de salida de la conexión, así que la reproducción siempre
cabe. Un flujo cuyas tramas no caben reproduce solo las más nuevas y pone `gap` en `true` (igual que un flujo que no recibe
ninguna). Las tramas omitidas no se reproducen después: registra el rango como perdido, igual que las descartadas por la retención. Por tanto,
una sola trama retenida mayor que todo el presupuesto nunca se reproduce a un observador.

Un observador tiene los mismos límites de salida que cualquier conexión. Al que no puede seguir el ritmo se le desconecta; se reconecta con
sus marcas. Las tramas que responden a una sola trama del cliente (`ack`, `run_log`, estados de enlace) pertenecen a la conexión que hizo
la petición y nunca se observan.

## Ejemplos de cliente

### JavaScript/TypeScript

```typescript
// Start the server with --allow-origin matching your page's origin.
const ws = new WebSocket('ws://127.0.0.1:8080');
let sessionId = '';
let promptSent = false;

ws.onopen = () => {
  ws.send(JSON.stringify({
    type: 'session',
    request_id: 'create-1',
    session_id: 'my-session'
  }));
};

ws.onmessage = (event) => {
  const msg = JSON.parse(event.data);
  switch (msg.type) {
    case 'status':
      if (msg.session_id && !promptSent) {
        sessionId = msg.session_id;
        promptSent = true;
        ws.send(JSON.stringify({
          type: 'message',
          request_id: 'message-1',
          session_id: sessionId,
          content: 'Explain the auth module'
        }));
      }
      break;
    case 'assistant':
      console.log('AI:', msg.content);
      break;
    case 'tool_use':
      console.log('Tool:', msg.tool, msg.params);
      break;
    case 'cost':
      console.log('Turn complete; session tokens:', msg.session_tokens);
      break;
    case 'error':
      console.error('Error:', msg.message);
      break;
  }
};
```

### Python

Instala primero la dependencia del cliente:

```bash
python3 -m pip install websockets
```

```python
import asyncio
import json
import websockets

async def main():
    async with websockets.connect('ws://127.0.0.1:8080') as ws:
        # Create session
        await ws.send(json.dumps({
            'type': 'session',
            'session_id': 'my-session'
        }))

        while True:
            msg = json.loads(await ws.recv())
            if msg['type'] == 'error':
                raise RuntimeError(msg['message'])
            if msg['type'] == 'status' and msg.get('session_id'):
                session_id = msg['session_id']
                break

        # Send message
        await ws.send(json.dumps({
            'type': 'message',
            'session_id': session_id,
            'content': 'Explain the auth module'
        }))

        # Process responses
        async for message in ws:
            msg = json.loads(message)
            if msg['type'] == 'assistant':
                print(f"AI: {msg['content']}")
            elif msg['type'] == 'cost':
                break
            elif msg['type'] == 'error':
                raise RuntimeError(msg['message'])

asyncio.run(main())
```

## Preguntas frecuentes

| Síntoma | Qué comprobar |
|---------|---------------|
| El handshake del navegador devuelve 403 | Arranca con un `--allow-origin` que coincida con el origen exacto de la página, como arriba. |
| Llega un `ack` pero no hay texto del asistente | Un comando se completa con `status.data`; atiende también las tramas `error` finales. |
| La sesión está ocupada | Espera a que termine en la otra conexión o a que acabe el trabajo en segundo plano. |
| Un adjunto falta o no se admite | Revisa la raíz de medios configurada, el nombre de archivo con ID único y las modalidades del modelo. |
| Llegan eventos con la interfaz inactiva | El trabajo de la bandeja produce flujos no solicitados; sigue recibiendo tramas. |
| Se declina la pregunta de una herramienta MCP | Enlaza con `"capabilities": ["elicitation_v1"]` y responde las tramas `elicitation`. |
| Se rechaza una subida binaria | Envía tramas de texto JSON; guarda los medios fuera de banda y envía referencias de adjuntos. |

El servidor no tiene TLS. `OCTOMIND_SERVER_TOKEN` autentica a todos los clientes; sin él, cualquier proceso local puede conectar.
Usa un proxy TLS autenticado para despliegues remotos y una frontera de proceso por identidad.

## Validación

- `message.session_id` y `command.session_id` deben ser cadenas no vacías; `session.session_id` es opcional y se
  pasa a la preparación de la sesión cuando está
- `session_id` debe ser un nombre simple: se rechaza cualquier cosa con `/` o `\`, y los nombres `.` y `..`

- `content` no puede estar vacío salvo que el mensaje lleve al menos un adjunto
- `request_id` es opcional, pero si se da no puede estar vacío ni superar 256 bytes
- El `content` de un mensaje está limitado a 10MB
- El `id` de un adjunto debe tener exactamente 24 caracteres alfanuméricos ASCII
- Los comandos deben ser cadenas no vacías (sin `/` inicial)
- `args` de un comando es opcional
- `session.cwd`, si está, debe ser una ruta absoluta a un directorio existente
- `session.role`, si está, no puede estar vacío
- `session.resume`, si está, necesita un `stream` no vacío y un `after` numérico
- `cancel.session_id`, `close.session_id` y `run_log.session_id` no pueden estar vacíos
- `elicitation_response.session_id` y `elicitation_response.id` no pueden estar vacíos; `result.action` es `accept`,
  `decline` o `cancel`
- `run_log.run_id` debe ser un ID de ejecución de tap generado

Una trama JSON mal formada devuelve un `error` cuyo mensaje empieza por `Invalid JSON:` y la conexión **sigue abierta**;
lo mismo vale para los fallos de validación, así que los clientes pueden recuperarse y seguir enviando.

### Límites del transporte

Aparte de la validación de contenido, la capa de transporte impone:

- **Tamaño máximo de trama y mensaje: 10MB.** La capa WebSocket rechaza las tramas o mensajes mayores.
- **Entrada pendiente: 256 tramas o 10 MiB por conexión.** El exceso recibe un error con su `request_id` cuando se
  aporta. Las tramas ya en cola conservan su orden; la cancelación y las respuestas de elicitación siguen disponibles.
- **Cola de salida: 8192 tramas en búfer o 16 MiB por conexión**, con el límite de bytes cubriendo también la trama que se escribe. Un cliente
  que supere cualquiera de los dos se desconecta; su turno en marcha continúa y retiene la salida para reanudar el flujo.
- **64 conexiones abiertas**, con un plazo de handshake de 10 segundos. Las demás conexiones esperan capacidad. Una conexión que
  se cierra durante un turno libera su plaza antes de que el turno termine.
- **64 peticiones en curso.** Un mensaje, un comando o la preparación de una sesión cuenta hasta que termina, aunque su cliente
  se desconecte. Al llegar al límite, una petición nueva se rechaza con `server_busy`. Enlazar una sesión ya cargada sigue
  funcionando, salvo que sea su primer enlace con `oauth_redirect_uri`.
- **128 sesiones cargadas.** Las sesiones existentes pueden reconectar con la capacidad llena. Cargar otra requiere una trama `close` de
  una sesión inactiva; solo desconectarse conserva disponibles el estado de sesión y las entregas en segundo plano.
- **Las tramas sin enmascarar se rechazan.** Según la especificación, las tramas del cliente deben ir enmascaradas; los clientes estándar lo hacen solos.
- **Ping/Pong:** el servidor responde a las tramas `Ping` del cliente con `Pong` para mantener viva la conexión, también mientras
  corre un turno.
- **Cierre:** a una trama `Close` del cliente se le responde con la trama de cierre del servidor antes de terminar el socket.

Los procesos de agente WebSocket y ACP que usen el mismo directorio de ejecución del sistema comparten un único propietario del modelo de embeddings. Los demás
procesos se conectan a ese propietario sin cargar pesos. La caché de vectores de cada proceso guarda como máximo 8192 vectores;
el servicio admite 16 clientes concurrentes, limita las líneas de protocolo a 8 MiB y divide las peticiones en lotes de 256 textos.
Si un propietario sale, un cliente reelige tras un fallo de transporte y reenvía una vez la inferencia de solo lectura.

## Ver también

- [Protocolo ACP](02-acp-protocol.es.md): transporte stdio alternativo.
- [Código del protocolo](../../src/protocol.rs) y [código del servidor](../../src/websocket/server.rs).
- [Opciones de la CLI](../../src/commands/server.rs), [rutas](../../src/directories.rs) y [filtro
  de registro](../../src/logging/tracing_setup.rs).

- [Salida estructurada](../usage/11-structured-output.es.md): el modo de salida JSONL comparte este mismo esquema `ServerMessage`.
- [Comandos de sesión](../reference/02-session-commands.es.md): los comandos utilizables por el canal `command`.
