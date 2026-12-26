# Plugins: amplía el bucle del agente con un programa aparte

Un plugin es un programa aparte que recibe un evento en cada punto fijo del bucle del agente y responde con efectos
que Octomind aplica. Los puntos son donde empieza una sesión, el usuario envía un prompt, se van a ejecutar herramientas, termina un
turno, etc. Los efectos son: texto que añadir al contexto del modelo, una nota para el modelo, una llamada de herramienta que
rechazar, un resultado que sustituir, un turno que continuar y alguno más. Un plugin nunca llama a Octomind; solo responde. Esta
página es para quienes escriben un plugin. Besydr, que hace las comprobaciones de finalización, los planes y las lecciones (ver
[Plugin Besydr](../usage/14-supervisor.es.md)), es un plugin y es el único que lista una configuración nueva.

Los tipos del protocolo están en `src/plugins/protocol.rs`. Todos los nombres de campo de esta página salen de ese archivo.

## Cómo funciona

Octomind ejecuta el bucle del agente: toma el prompt del usuario, pregunta al modelo, ejecuta las herramientas que este llame y repite hasta que el modelo responde sin llamar herramientas. Una parte de Octomind llamada host de plugins está junto a ese bucle. En puntos fijos el bucle cuenta al host lo que acaba de pasar. El host lo envía a cada plugin como un evento, espera la respuesta y entrega los efectos al bucle. El plugin solo responde; nunca inicia una petición por su cuenta.

```mermaid
flowchart LR
    subgraph octomind["Octomind process"]
        agent["Agent loop<br/>(prompt, model request, tool calls)"]
        host["Plugin host<br/>(sends events, applies answers)"]
        agent -->|"what just happened"| host
        host -->|"notes, refusals, replaced results"| agent
    end
    host -->|"starts the program, then sends<br/>one request per line: the event"| plugin["Plugin program<br/>(type stdio)"]
    plugin -->|"one response per line: the effects"| host
    host -->|"starts the program, then sends<br/>the same lines"| bridge["besydr connect<br/>(type stdio, only passes lines on)"]
    bridge -->|"starts the server when nobody listens,<br/>then copies lines both ways<br/>over a local socket"| server["Shared Besydr server<br/>(serves several Octomind processes)"]
```

Lo que muestra el diagrama:

- Octomind arranca un plugin `stdio` como proceso hijo y habla con él por su entrada y salida estándar, un objeto JSON por línea. Octomind envía peticiones y el plugin envía respuestas.
- La entrada de una configuración nueva, `besydr connect`, es uno de esos procesos hijos. No lee el protocolo. Se conecta al servidor compartido de Besydr en un socket local, lo arranca cuando nadie escucha y copia líneas entre Octomind y el servidor en ambos sentidos. El servidor sigue en marcha cuando este proceso de Octomind termina y sirve también a otros.
- A un plugin `socket` se llega por un socket local, y Octomind solo lo arranca cuando nada responde allí. Un plugin `http` recibe cada mensaje como un POST a una URL. Ambos se omiten en el diagrama. Consulta [Tipos de conexión](#tipos-de-conexión).
- Con varios plugins, el host les pregunta uno tras otro, en el orden de la lista `plugins`.

El siguiente diagrama sigue un turno, desde el prompt del usuario hasta la respuesta final. Cada flecha hacia el plugin es un evento, y cada flecha punteada de vuelta es su respuesta, que contiene efectos. El texto de cada respuesta pone ejemplos; la lista completa por evento está en [Eventos](#eventos).

```mermaid
sequenceDiagram
    actor User
    participant Agent as Agent loop
    participant Host as Plugin host
    participant Plugin as Plugin program

    Note over Agent,Plugin: Session start
    Host->>Plugin: initialize: which events do you want?
    Plugin-->>Host: the events, time limits and options it wants
    Agent->>Host: The system prompt is final
    Host->>Plugin: session.start
    Plugin-->>Host: effects, for example a notice

    Note over User,Plugin: One turn
    User->>Agent: Sends a prompt
    Agent->>Host: The prompt is about to be added to the history
    Host->>Plugin: prompt.submit
    Plugin-->>Host: effects: replace_prompt, block, context, note
    loop Until the model answers without a tool call
        Agent->>Host: A model request is about to start
        Host->>Plugin: request.before
        Plugin-->>Host: effects: context, note
        Agent->>Agent: The model answers and asks for tools
        Agent->>Host: The tool calls are about to run
        Host->>Plugin: tool.before
        Plugin-->>Host: effects: deny, lift
        Agent->>Agent: The allowed tools run
        Agent->>Host: The results are ready, the model has not seen them
        Host->>Plugin: tool.after
        Plugin-->>Host: effects: replace, result_note, stop
    end
    Agent->>Host: The model answered without a tool call
    Host->>Plugin: turn.end
    Plugin-->>Host: effects: continue, verified
    opt The plugin answered with continue
        Note over Agent: Its text becomes the next input and the loop runs again
    end
    Agent->>User: Shows the final answer
```

La última pasada del bucle no tiene llamada de herramienta, así que no tiene `tool.before` ni `tool.after`. Tras un `continue`, `turn.end` se envía de nuevo cuando el agente vuelve a detenerse. Los eventos que no están en el diagrama son `compact.before`, `compact.after`, `subagent.start`, `subagent.end`, `command`, `status`, `judge` y, cuando la sesión termina, `session.end`.

## Declarar un plugin

Un plugin es una entrada de la lista `plugins` de `config.toml`. Octomind rechaza una entrada con un campo que no conoce.

```toml
[[plugins]]
name = "my-plugin"
type = "stdio"
command = "my-plugin"
args = []
```

| Campo | Tipo | Predeterminado | Significado |
|-------|------|---------|---------|
| `name` | string | obligatorio | Nombre único, mostrado en avisos y registros. Es también el nombre del directorio de instalación del plugin. |
| `type` | string | obligatorio | `stdio`, `socket` o `http`. |
| `command` | string | ninguno | Programa que arrancar. Obligatorio para `stdio`. Para `socket` se arranca solo cuando nada responde en `path`. |
| `args` | list of strings | `[]` | Argumentos de `command`. |
| `path` | string | ninguno | Ruta del socket Unix. Obligatorio para `socket`. |
| `url` | string | ninguno | Endpoint. Obligatorio para `http`; debe empezar por `http://` o `https://`. |
| `headers` | table | `{}` | Cabeceras de petición extra para `http`. Los valores pueden contener `{{ENV:KEY}}`. |
| `enabled` | bool | `true` | `false` mantiene la entrada en el archivo sin arrancarla. |
| `roles` | list of strings | `[]` | Roles a los que se aplica el plugin. Vacío significa todos. Una entrada coincide exactamente con la etiqueta del agente en marcha o nombra su espacio de nombres, así que `developer` cubre también `developer:acme`. |
| `timeout_seconds` | integer | ninguno | Segundos, de 1 a 3600. Es el tiempo que recibe `initialize` y el máximo para cualquier otro evento. Ver [Límites de tiempo](#límites-de-tiempo). |
| `install_manifest` | string | ninguno | URL `https://` de una versión firmada. Ver [Descarga en el primer uso](#descarga-en-el-primer-uso). |
| `install_key` | string | ninguno | Base64 de la clave pública Ed25519 de 32 bytes con la que debe estar firmada la versión. Obligatorio con `install_manifest` y solo válido junto con él. |

`{{ENV:KEY}}` en `command`, `args` y valores de cabecera se sustituye por la variable de entorno. Si alguna no está definida o está vacía,
el plugin no arranca y el usuario ve un aviso.

### Tipos de conexión

Los tres llevan mensajes JSON-RPC 2.0. El método de una petición es el nombre del evento, `params` es el evento y `result` de
la respuesta es la contestación.

| Tipo | Cómo conecta Octomind | Delimitación |
|------|----------------------|---------|
| `stdio` | Arranca `command` con `args` y habla por su entrada y salida estándar. La salida de error se escribe en el registro de depuración. | Un objeto JSON por línea, en ambos sentidos. |
| `socket` | Se conecta al socket Unix en `path`. Cuando nada responde y hay `command`, arranca el programa desacoplado y reintenta durante 5 segundos. No admitido en Windows. | Un objeto JSON por línea, en ambos sentidos. |
| `http` | Envía por POST cada mensaje a `url`. | Un objeto JSON por cuerpo de petición. El cuerpo de la respuesta es una respuesta JSON-RPC. Un estado distinto de 2xx cuenta como fallo. |

Detalles que importan al escribir el programa:

- En `stdio` y `socket`, una petición lleva un `id` y el plugin contesta con una respuesta con el mismo `id`.
  Un mensaje sin `id` es una notificación: no la contestes. Una línea en la salida estándar que no sea una respuesta JSON-RPC
  ni una notificación `progress` se ignora, así que una línea de registro suelta no hace daño.
- Una respuesta lleva `result` o `error` (`code` y `message`). Un `error` cuenta como evento fallido.
- Octomind mantiene una conexión por plugin durante todo el proceso. Todas las sesiones la comparten y las peticiones se distinguen por
  `id`, así que un plugin puede recibir a la vez peticiones de dos sesiones.
- Un programa `stdio` corre en su propio grupo de procesos, así que Ctrl+C en la terminal no le llega. Octomind lo termina
  cuando Octomind termina. Un programa `socket` arrancado por Octomind está desacoplado y puede servir a otros procesos de Octomind.
- En `http`, una notificación es un POST cuyo cuerpo de respuesta se ignora; recibe 10 segundos.

### La entrada de una configuración nueva

Una configuración nueva lista Besydr como entrada `stdio` con `command = "besydr"` y `args = ["connect"]`, además de `install_manifest` e `install_key` para la descarga en el primer uso. No existe un tipo de conexión llamado `connect`: `besydr connect` es un programa que Octomind arranca como cualquier otro plugin `stdio`. Ver [Cómo funciona](#cómo-funciona).

### Descarga en el primer uso

Cuando `command` no está instalado, Octomind puede descargarlo. Esto necesita `install_manifest` e `install_key`, funciona solo
para `stdio` y `socket`, y ocurre al conectar el plugin por primera vez. En `socket` solo ocurre cuando nada
responde en `path`. La descarga requiere que `command` sea un nombre de programa simple: un `command` con separador de rutas se usa tal
cual y nunca se descarga. Octomind busca el programa en este orden: el propio `command` cuando contiene un separador de
rutas, luego `PATH`, luego `plugins/<name>/` en el directorio de datos de Octomind y por último la descarga. Un programa ya
instalado nunca se sustituye por una versión más nueva. La línea que dice qué se instaló va solo al registro de depuración.

El manifiesto es un archivo JSON con una `version` y una tabla `targets`. Cada destino es una compilación para una máquina, con la
`url` de un archivo y su `sha256`:

```json
{"version": "0.1.0", "targets": {"aarch64-apple-darwin": {"url": "https://example.com/my-plugin-0.1.0-aarch64-apple-darwin.tar.gz", "sha256": "<64 hex digits>"}}}
```

Octomind elige el destino de la máquina: `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`,
`aarch64-apple-darwin`, `x86_64-pc-windows-msvc` o `aarch64-pc-windows-msvc`. Los pasos, en orden:

1. Obtener el manifiesto (como máximo 64 KiB) y su firma separada en la misma URL más `.sig`, en base64 estándar.
2. Comprobar con `install_key` la firma sobre los bytes exactos del manifiesto. Si no coincide, no se instala nada.
3. Descargar el archivo por `https` (como máximo 200 MiB) y comprobar su SHA-256 contra el manifiesto antes de abrirlo.
4. Extraer la única entrada del archivo llamada como `command` (`.tar.gz` en Linux y macOS, `.zip` en Windows). Una entrada con
   ruta absoluta o `..` hace fallar todo el archivo.
5. Escribir el programa en `plugins/<name>/` y su versión en `plugins/<name>/version`.

El directorio de datos es `OCTOMIND_DATA_DIR`, o `~/.local/share/octomind` en macOS y Linux y
`%LOCALAPPDATA%/octomind` en Windows. Una conexión que incluya una descarga puede tardar hasta 300 segundos. Cada petición de
red de la descarga se rinde tras 30 segundos sin datos, y el programa desempaquetado puede ocupar como máximo 1 GiB. Después
empieza el handshake con su propio límite de tiempo.

## Handshake

Al principio de cada sesión, para cada plugin activado cuyos roles coincidan, Octomind envía una petición con el método
`initialize`:

```json
{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
  "protocol": 1,
  "host": {"name": "octomind", "version": "1.0.0"},
  "events": {
    "session.start": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note"],
    "tool.before": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note", "deny", "lift"],
    "session.end": ["usage", "report", "notice"]
  }}}
```

`events` lista todos los eventos que Octomind puede enviar, cada uno con los efectos que aplica en él (el ejemplo está recortado a
tres entradas). Un plugin puede leerlo para saber qué admite el host que tiene delante. El plugin responde:

```json
{"jsonrpc": "2.0", "id": 1, "result": {
  "protocol": 1,
  "plugin": {"name": "failed-tools", "version": "0.1.0"},
  "subscribe": ["tool.after"],
  "timeouts": {"tool.after": 5}
}}
```

| Campo de la respuesta | Tipo | Significado |
|---------------------|------|---------|
| `protocol` | integer | Obligatorio. Debe ser `1`, la versión que habla Octomind. Cualquier otro número desactiva el plugin para la sesión. |
| `plugin` | object | Obligatorio. `name` y `version`, ambos cadenas. |
| `subscribe` | list of strings | Obligatorio. Los eventos que quiere el plugin. Octomind nunca envía uno que no esté listado. Un nombre que no sea un evento se ignora. |
| `options` | object | Opcional. Cuántos datos quiere el plugin. Ver la tabla de abajo. |
| `status_fields` | list | Opcional. Campos que el plugin añade a la línea de estado del agente: `name`, `instruction` (se añade al prompt de la línea de estado), `default` (se muestra en la plantilla) y opcionalmente `example` (se muestra en la línea de ejemplo; `default` si falta). El valor analizado vuelve en `status.fields` bajo `name`. |
| `commands` | list | Opcional. Comandos de barra que aporta el plugin: `name` (sin la barra), `hint` y `description`. Llegan como evento `command`. |
| `timeouts` | table | Opcional. Segundos que Octomind espera una respuesta sin saber del plugin, por nombre de evento. Ver [Límites de tiempo](#límites-de-tiempo). |

Campos de la petición: `protocol` (entero), `host` (`name` y `version`) y `events` (nombre de evento a lista de nombres de
efectos).

Un plugin que no responde a `initialize` a tiempo, responde con error, habla otro número de protocolo o envía una
respuesta ilegible queda desactivado para la sesión. El usuario ve un aviso, `plugin 'name' is off for this session:
reason`, y la siguiente sesión lo vuelve a intentar.

Opciones, todas opcionales. Sin una opción, el host envía el valor simple por defecto.

| Opción | Se aplica a | Significado |
|--------|-----------|---------|
| `min_output_tokens` | `tool.after` | Envía el texto de un resultado solo cuando tiene al menos estos tokens. Los más pequeños llegan igualmente con `result_hash`, `size_tokens` y `size_bytes`. Un resultado que un plugin ya sustituyó en esta ronda se envía de todos modos. |
| `result_chars` | todo evento con `messages` | Recorta a estos caracteres el contenido de los mensajes con rol `tool`. |
| `returned_chars` | `tool.after` | Envía `returned` para una llamada cuyo resultado el agente no vio tal como lo devolvió la herramienta, con su texto recortado a estos caracteres. Sin la opción, `returned` nunca se envía. |
| `diff_chars` | `turn.end` | Envía el `diff` o `head` de cada archivo cambiado, cortado en estos caracteres, y `tree_status`. Sin ella, el host envía solo `path` y `exists` por archivo. |
| `read_max_files` | `read` | El máximo de archivos que el host envía por respuesta. Como mucho 200. |
| `read_max_file_bytes` | `read` | El archivo más grande que lee el host. Los mayores llegan con `skipped: too_large`. Como mucho 65536. |

## Campos que lleva todo evento

`params` de cada evento contiene estos campos y después la carga del evento.

| Campo | Tipo | Significado |
|-------|------|---------|
| `session_id` | string | Estable durante toda la sesión, incluso tras reanudar. |
| `parent_session_id` | string, optional | Definido para la sesión de un subagente. |
| `role` | string | El rol con el que corre la sesión. |
| `workdir` | string | Directorio de trabajo de la sesión. |
| `project` | string | Nombre base de la raíz del repositorio, o del workdir fuera de un repositorio. |
| `git_remote` | string, optional | URL del remoto `origin`, cuando el workdir tiene uno. Se quita un inicio de sesión guardado en la dirección: usuario y contraseña en `http(s)`, la contraseña en otros esquemas. |
| `model` | string, optional | El modelo al que van las peticiones del agente, como `provider:model`. Falta en eventos enviados desde sitios sin sesión de chat a mano, como `judge`, `subagent.start` y `subagent.end`. |
| `messages` | list | Mensajes añadidos a la sesión desde el evento anterior que este plugin respondió. Con `messages_reset` es la lista completa. Vacío en `subagent.start`, `subagent.end` y `judge`, que se envían desde sitios sin lista de mensajes; estos eventos no mueven el cursor. |
| `messages_reset` | bool | El host reescribió su historial (compresión, reanudación, retroceso). `messages` sustituye entonces todo lo que el plugin tiene de la sesión. |
| `status` | object, optional | La línea de estado analizada del último mensaje del asistente: `state` (`exploring`, `progressing`, `blocked`, `need_input` o `done`), `focus`, `next`, `carry` (lista de cadenas) y `fields` (valores de los campos registrados por plugins, por nombre). |
| `rule_matches` | list | Reglas registradas por este plugin que coincidieron desde el evento anterior: `id` y `outcome` (`applied`, u `observed` para una regla en modo `observe`). |
| `plan` | object, optional | El plan del host, cuando hay uno abierto: `title`, `tasks`, `current`, `touched_at` y `task_start_index`. Cada tarea tiene `title`, `done_when`, `done` y opcionalmente `valid_if` (`file_exists:<path>` o `file_absent:<path>`) y `valid` (`false` cuando `valid_if` ya no se cumple). |
| `plan_error` | string, optional | El host no pudo aplicar el último efecto `plan`. Este es el motivo. |
| `tools` | list, optional | Las herramientas de la sesión. Siempre presente en `session.start`; después solo cuando la lista cambió desde el evento anterior que el plugin respondió. Cada una tiene `name`, `server`, `description`, `parameters` (JSON schema) y opcionalmente `read_only`. |
| `active_skills` | list of strings | Nombres de las habilidades activas ahora. Se envía cuando no está vacío. |
| `files` | list | Textos de archivos que el plugin pidió con `read`. Ver [Lecturas de archivos](#lecturas-de-archivos). |
| `judged` | table | Cuántos juicios de este plugin cambiaron lo que hizo el host desde el evento anterior, por `purpose`. Se envía cuando no está vacío. Ver [judge](#judge). |

Un mensaje tiene `role` (`system`, `user`, `assistant` o `tool`), `content`, `timestamp` (segundos desde la época Unix) y
`managed`. `managed` es verdadero en un mensaje `user` que escribió el host o un plugin, no la persona. Ese mensaje nunca es
la petición del usuario. Un mensaje puede llevar además `id`, `name`, `tool_call_id` y, en un mensaje de asistente, `tool_calls` y
`thinking`.

El cursor de mensajes solo avanza cuando el plugin responde. Un evento que falla o vence deja sus mensajes para el siguiente
evento.

## Campos que puede llevar toda respuesta

La respuesta es el `result` de la respuesta JSON-RPC. Todos los campos son opcionales, así que `{}` es válido. Un resultado `null` también
cuenta como vacío. El nombre de un campo es el nombre de su efecto. Las siguientes secciones dicen qué efectos admite cada evento.

| Campo | Tipo | Efecto |
|-------|------|--------|
| `context` | list of blocks | Define o borra bloques de contexto con nombre. |
| `pin` | list of blocks | Define o borra bloques fijados con nombre. |
| `usage` | list | Lo que el plugin gastó en modelos desde su última respuesta. |
| `report` | object | El desglose propio del plugin de lo que hizo y gastó. |
| `notice` | list of strings | Líneas mostradas al usuario. |
| `register` | object | Reglas y directorios de habilidades. |
| `history` | bool | Pide la lista completa de mensajes. |
| `read` | list of strings | Archivos que el plugin quiere leer. |
| `plan` | object | Cambia el plan del host. |
| `note` | list of strings | Texto para el modelo. |
| `replace_prompt` | string | Solo `prompt.submit`. |
| `block` | string | Solo `prompt.submit`. |
| `deny` | list | Solo `tool.before`. |
| `lift` | list | Solo `tool.before`. |
| `replace` | list | Solo `tool.after`. |
| `result_note` | list of strings | Solo `tool.after`. |
| `stop` | string | Solo `tool.after`. |
| `continue` | string | Solo `turn.end`. |
| `verified` | bool | Solo `turn.end`. |
| `inherit` | any JSON | Solo `subagent.start`. |
| `output` | object | Solo `command`. |
| `rows` | list | Solo `status`. |
| `judgements` | table | Solo `judge`. |

## Eventos

Los eventos se listan en el orden en que el bucle los alcanza. Todo evento que no es notificación admite los efectos
`context`, `pin`, `usage`, `report`, `read`, `notice`, `register`, `history`, `plan` y `note`. Son los efectos
comunes. Hay dos tipos de excepción. `command` y `status` admiten todos salvo `note` y `plan`. `judge`
y `session.end` se ejecutan fuera de la conversación y admiten solo `usage`, `report` y `notice`. Una notificación no admite
efectos. Cada entrada de abajo lista solo lo que añade.

Los eventos se envían a los plugins en el orden de la configuración. Se pregunta a un plugin cada vez. Algunos eventos se detienen tras el primer
plugin que responde de cierta forma; se indica en cada evento.

### session.start

Una sesión empieza o se reanuda, o `/done` comprimió su historial y la sesión volvió a empezar. Se envía cuando el prompt de sistema es definitivo. Un subagente en el mismo proceso recibe su propio `session.start`.

| Campo | Tipo | Significado |
|-------|------|---------|
| `source` | string | `startup`, `resume` o `compact` tras `/done`. El protocolo nombra además `clear` y `fork`; Octomind no los envía. |
| `system_prompt` | string | El prompt de sistema de la sesión. |
| `interactive` | bool | Hay una persona en la terminal. Falso en ejecuciones de un solo uso y de servidor. |
| `can_read_saved_output` | bool | El agente puede leer un archivo en el que el host guardó la salida completa de una herramienta. |
| `inherited` | any JSON, optional | El valor que una sesión padre pasó con `inherit`. |
| `capabilities` | list of strings | Capacidades disponibles para el rol de la sesión. Se envía cuando no está vacío. |
| `context_files` | list of strings | Rutas absolutas de los archivos de instrucciones ya presentes en el contexto del modelo, como `AGENTS.md`. Se envía cuando no está vacío. |

Efectos extra: ninguno.

### prompt.submit

El usuario envió un prompt, antes de que el modelo lo vea.

| Campo | Tipo | Significado |
|-------|------|---------|
| `prompt` | string | El prompt. Cada plugin ve el prompt como lo dejó el anterior. |
| `original` | string, optional | El texto tal como se escribió, cuando una regla integrada lo reescribió. |
| `carried_summary` | string, optional | El resumen del host del trabajo anterior, cuando una compresión dejó uno. |
| `goal` | string, optional | El objetivo que registra ese resumen. |

Efectos extra: `replace_prompt`, `block`. El primer plugin que bloquea gana y a los siguientes no se les pregunta.

### request.before

Antes de cada petición al modelo.

| Campo | Tipo | Significado |
|-------|------|---------|
| `phase` | string | `turn_start` (primera petición de un turno), `follow_up` (tras una ronda de llamadas de herramientas) o `continuation` (tras un efecto `continue`). |
| `turn` | string | `user` cuando el turno pertenece a la última tarea del usuario, `system` cuando lo inició el host (resultado en segundo plano, programación, hook). |
| `free_context_tokens` | integer, optional | Tokens estimados que quedan en la ventana de contexto. Octomind aún no lo envía. |
| `pending_async` | bool | Aún hay trabajo en segundo plano de esta sesión en marcha. |

Efectos extra: ninguno. Un bloque `context` de la respuesta se aplica a la petición al modelo que anuncia este evento.

### tool.before

Antes de ejecutar una ronda de llamadas de herramientas.

| Campo | Tipo | Significado |
|-------|------|---------|
| `calls` | list | Las llamadas de la ronda. Cada una tiene `id`, `tool`, `server`, `capability` (opcional), `arguments`, `denied` (opcional), `rules` y `script_call_id` (opcional). |

`denied` está definido cuando una regla integrada ya denegó la llamada; al plugin no se le pregunta por ella. `rules` lista los ids de
las reglas registradas por este plugin que denegarían la llamada.

Una llamada que hace un script `code` se juzga por separado, cuando va a ejecutarse, con `script_call_id` igual al id de la
llamada `code`. Sus `messages` son la conversación tal como la encontró la ronda. Las notas y un cambio de plan de la respuesta se
aplican al terminar la ronda.

Efectos extra: `deny`, `lift`. El primer plugin que envía un `deny` gana y a los siguientes no se les pregunta. Un `deny` o
`lift` que nombre un `call_id` fuera de esta ronda se ignora. Un `lift` solo cuenta para reglas registradas por el mismo plugin.

### tool.after

Tras una ronda de llamadas de herramientas, antes de que el modelo vea los resultados. Sin `calls` y con `background` definido, informa de
la salida de trabajos desacoplados que llegó entre rondas.

| Campo | Tipo | Significado |
|-------|------|---------|
| `intent` | string, optional | Lo que el asistente dijo, o pensó, al hacer las llamadas. |
| `calls` | list | Una entrada por llamada: `id`, `tool`, `server`, `arguments`, `error`, `denied`, `result`, `result_hash`, `size_tokens`, `size_bytes`, `mutation`, `command`, `free_form`, `paths`, `replaceable`, `returned` y `script_calls`. Ver abajo. |
| `tree` | object, optional | `before` y `after`, huellas del árbol de trabajo alrededor de la ronda. Ambas vacías cuando el host no puede medir el árbol. |
| `subagents` | object, optional | Ejecuciones de subagentes que terminaron en esta ronda: `finished` y `verified`. |
| `background` | list | Salida de trabajos desacoplados llegada desde el evento anterior: `call_id`, `label` y `output`. |
| `stopping` | string, optional | El host termina el turno tras esta ronda, con este motivo. |
| `context_files` | list of strings | Rutas absolutas de los archivos de instrucciones que el host puso en el contexto del modelo durante esta ronda. Se envía cuando no está vacío. |

Campos de una llamada:

| Campo | Significado |
|-------|---------|
| `error` | La llamada falló. |
| `denied` | Una regla denegó la llamada, así que `result` es el motivo y no la salida de la herramienta. |
| `result` | Texto del resultado tras el tope de tamaño del propio host. Falta cuando el resultado está por debajo de `min_output_tokens`. Un resultado que no es texto plano llega en forma de texto con `replaceable` falso. |
| `result_hash` | Hash del texto completo del resultado, igual para textos iguales. |
| `size_tokens`, `size_bytes` | Tokens estimados y longitud en bytes del texto del resultado. |
| `mutation` | La llamada cambia el estado, según la clasificación de herramientas del host. |
| `command` | El comando que ejecutó la llamada, cuando ejecutó alguno. |
| `free_form` | La herramienta ejecuta una cadena de comando libre, como un shell. |
| `paths` | Rutas nombradas en los argumentos, convertidas en absolutas. |
| `replaceable` | El host puede sustituir este resultado y mantener legible el original. |
| `returned` | `{error, text}`: lo que devolvió la herramienta cuando el agente ve otra cosa. El host sustituye un resultado que repite uno anterior por una nota breve marcada como error, y recorta los grandes; `returned` contiene entonces el indicador de error propio de la herramienta y el inicio de su texto. Se envía solo a un plugin que definió `returned_chars`, y solo cuando `error` o el inicio del texto difieren de lo que muestra `result`. |
| `script_calls` | En una llamada `code`: cada llamada de herramienta que hizo su script, en orden de llamada, como entradas con los mismos campos. El `result` de la llamada `code` es lo que imprimió el script, el único texto que vio el agente. Las llamadas de script nunca son `replaceable`: sus resultados los leyó el script, no el agente. |

Efectos extra: `replace`, `stop`, `result_note`. Cada plugin ve los resultados que sustituyeron los anteriores. Para
una llamada, el texto de un plugin posterior reemplaza al anterior. El primer plugin que envía un `stop` gana y a los siguientes
no se les pregunta.

### turn.end

El agente se detuvo sin más llamadas de herramientas.

| Campo | Tipo | Significado |
|-------|------|---------|
| `turn` | string | `user` o `system`, como en `request.before`. |
| `answers` | list of strings | Los textos finales de este turno, del más antiguo al más nuevo. Hay más de uno tras un efecto `continue`. |
| `pending_async` | bool | El trabajo en segundo plano reanudará este turno más tarde, así que no ha terminado. |
| `changes` | list | Archivos que cambiaron las llamadas del turno, con lo que hay ahora en disco: `path`, `exists` y, con `diff_chars`, `diff` (contra el último commit; falta fuera de un árbol Git y en un archivo sin cambios), `head` (primeras líneas, cuando no hay diff) y `truncated` (el host cortó el texto en su límite). |
| `tree_status` | list of strings | Líneas de `git status --porcelain`, limitadas por el host. Solo con `diff_chars`. |
| `tree` | string, optional | Huella del árbol de trabajo ahora. |
| `requests` | integer | Peticiones al modelo hechas desde que empezó el turno. |
| `stopped` | string, optional | Por qué el host terminó él mismo el turno, por ejemplo `loop`. |
| `background` | list | Salida de trabajos desacoplados, como en `tool.after`. |

Efectos extra: `continue`, `verified`. El primer plugin que envía un `continue` gana y a los siguientes no se les pregunta.
`verified` se transmite solo cuando todos los plugins que lo enviaron dijeron `true`.

Un `continue` añade su texto como un mensaje escrito por el host, no por el usuario, e inicia otra petición al modelo con la
fase `continuation`. Cuando el agente se detiene de nuevo, `turn.end` se vuelve a enviar. Octomind sigue como máximo 5 continuaciones en
un turno de usuario e ignora las posteriores. Una `note` enviada con `turn.end` se escribe en el historial de inmediato.

### compact.before

Antes de que la compresión quite del historial los mensajes más antiguos.

| Campo | Tipo | Significado |
|-------|------|---------|
| `forced` | bool | La pidió el usuario, por ejemplo con `/done`. |

Efectos extra: ninguno.

### compact.after

Una notificación tras una compresión. El siguiente evento lleva el nuevo historial con `messages_reset`.

| Campo | Tipo | Significado |
|-------|------|---------|
| `carried_summary` | string, optional | El resumen del host del trabajo comprimido. |
| `goal` | string, optional | El objetivo que registra ese resumen. |

Sin respuesta ni efectos.

### subagent.start

Un subagente está a punto de arrancar.

| Campo | Tipo | Significado |
|-------|------|---------|
| `child_session_id` | string, optional | Falta cuando el id del hijo no se conoce antes de arrancar. |
| `prompt` | string | La tarea dada al subagente. |
| `system_prompt` | string, optional | El prompt de sistema del subagente. |

Efectos extra: `inherit`. El valor va al `session.start` del propio plugin en el subagente, como `inherited`. Una `note`
enviada con este evento se descarta, porque el subagente aún no tiene sesión.

### subagent.end

Una notificación de que un subagente terminó. Carga: `child_session_id` (cadena, opcional). Sin respuesta ni efectos.

### command

El usuario ejecutó un comando de barra que el plugin declaró en `commands`. Solo se pregunta al plugin propietario del comando.

| Campo | Tipo | Significado |
|-------|------|---------|
| `name` | string | El comando, sin la barra. |
| `arguments` | string | Todo lo que el usuario escribió después del nombre. |

Efectos extra: `output`.

#### La vista de la respuesta de un comando

`output` puede llevar una `view`: la respuesta descrita por su significado, para que Octomind la dibuje en su propio estilo, como un bloque con título, filas y línea de cierre. El plugin declara qué es cada fragmento de texto y el host elige el diseño y los colores. `text` sigue siendo la misma respuesta en palabras simples, para un host o cliente que no dibuje vistas. Se dibuja la vista de cualquier plugin; sin ella, la terminal muestra `text` en un marco con el nombre del plugin.

| Campo de `view` | Tipo | Significado |
|-------|------|---------|
| `title` | string | Se muestra en la línea de apertura y en la de cierre. Si falta, el comando tal como se escribió. |
| `subtitle` | string | Se muestra tras el título en la línea de apertura. |
| `rows` | list of rows | El cuerpo del bloque, en orden. |
| `status` | `ok` or `error` | Cómo se dibuja la línea de cierre. `ok` si falta. |
| `summary` | string | Se muestra tras el título en la línea de cierre. Con `error` dice qué falló. |

| Campo de una fila | Tipo | Significado |
|-------|------|---------|
| `kind` | string | Dónde se coloca la fila en el bloque. Ver abajo. |
| `key` | string | Solo `pair`: la etiqueta tras la que se alinea el valor. |
| `spans` | list of spans | El texto de la fila, en trozos con su propio tono. |

| Campo de un tramo | Tipo | Significado |
|-------|------|---------|
| `text` | string | El trozo de texto. |
| `tone` | string | Qué significa el texto. `plain` si falta. |

Tipos de fila:

| `kind` | Significado |
|------|---------|
| `section` | Un encabezado en el borde del bloque al que pertenecen las filas siguientes. |
| `pair` | Una etiqueta y su valor, sangrados bajo una sección. Las etiquetas de una vista comparten columna. |
| `line` | Una línea en el borde del bloque: una nota, una pista, un mensaje de estado vacío. |
| `blank` | Una línea vacía. |
| `text` | Una línea sangrada bajo una sección. |

Tonos:

| `tone` | Significado |
|------|---------|
| `plain` | Sin significado especial. |
| `muted` | Detalle secundario: metadatos, pistas. |
| `strong` | El contenido principal de una fila. |
| `accent` | Un nombre o estado que hay que distinguir de los vecinos. |
| `good` | Éxito o estado terminado. |
| `warn` | Hay que mirarlo: resultado vacío, aviso, estado abierto. |
| `highlight` | El elemento más importante de su tipo. |

Un `kind` que el host no conozca se dibuja como `text`, y un `tone` desconocido como `plain`. Así un plugin más nuevo puede enviar tipos y tonos que un Octomind antiguo no dibuja.

### status

`/info` o un cliente conectado pide el estado del plugin. La carga está vacía.

Efectos extra: `rows`. Se muestran las filas de cada plugin que envió alguna.

### judge

Octomind decide algunas cosas con una regla fija y pide a sus plugins un juicio que puede cambiar el resultado. Un
plugin sin juicio responde sin ninguno y se mantiene el resultado de la regla. El primer plugin que devuelve juicios
gana y a los siguientes no se les pregunta.

| Campo | Tipo | Significado |
|-------|------|---------|
| `purpose` | string | Qué decide el host con la respuesta. Ver la tabla de abajo. |
| `subject` | any JSON | Sobre qué son las preguntas. |
| `questions` | table | Preguntas sobre el asunto, por id. Una pregunta es `{type: "yes_no", text}` o `{type: "choice", text, options}`, donde `options` asigna el nombre de cada opción a lo que representa. |
| `items` | object, optional | Partes del asunto que reciben cada una la misma pregunta de sí o no: `key`, `question` e `items`, una lista de `{id, data}`. El plugin decide cuántas partes lee una llamada al modelo. Muestra al modelo `subject` con los `data` de esas partes como lista bajo `key`, y hace `question` una vez por parte sustituyendo `{slot}` por su lugar en la lista y `{id}` por su id. |

| `purpose` | Se envía cuando | Qué cambia la respuesta |
|-----------|-----------|-------------------------|
| `skills` | Un mensaje de usuario no coincidió con ninguna habilidad por regla. Una elección entre las habilidades no activas y `none`. | La habilidad elegida se activa cuando su probabilidad es al menos 0.6. |
| `capabilities` | Un mensaje de usuario, después de ordenar las capacidades por similitud de texto. Una elección entre las 5 mejores y `none`. | Una capacidad elegida por similitud se descarta cuando la elección le da menos de 0.05. Sin ninguna elegida, la seleccionada se activa a partir de 0.6. |
| `compression` | Octomind está a punto de comprimir el historial. Se pregunta una vez por compresión. `items` contiene los resultados de herramientas que resumiría. | Un resultado cuya probabilidad de seguir siendo necesario esté por debajo de 0.5 queda fuera de lo que se resume y sigue legible en el archivo. |

El enrutado automático de taps usa su propio puntuador y no emite un evento `judge`.

Efectos extra: `judgements`, una tabla de id de pregunta, y de id de elemento en `items`, a la respuesta:
`{type: "yes_no", yes}` con la probabilidad de sí, o `{type: "choice", choice, probabilities}` con la opción más
probable y la probabilidad de cada una. Se omite una pregunta que el plugin no pudo responder. Una elección que no estaba
entre las opciones se ignora. Cuando un juicio cambia lo que hace Octomind, el plugin se entera en `judged` con su
siguiente evento.

### session.end

La sesión termina. Octomind espera como máximo 5 segundos la respuesta, declare lo que declare el plugin, para que salir nunca se
quede colgado; el trabajo que tarde más debe ir en segundo plano.

| Campo | Tipo | Significado |
|-------|------|---------|
| `reason` | string | `exit` (la sesión termina o un subagente del mismo proceso acaba) o `switch` (el usuario pasó a otra sesión). El protocolo nombra además `clear` y `error`; Octomind no los envía. |

Efectos permitidos: solo `usage`, `report` y `notice`. Se muestran y se guardan con la sesión antes de cerrarla.

### Otros mensajes

Tres métodos no son eventos. `session.history` es una notificación con la lista completa de mensajes, enviada una vez después de que una
respuesta la pida con `history`. Lleva los campos comunes, `messages_reset` verdadero y sin carga. `cancel` es una
notificación con `params` `{"id": <n>}`. Avisa al plugin de que Octomind ya no espera la respuesta a la petición
`n`, porque venció o el usuario pulsó Ctrl+C. El plugin detiene ese trabajo y no conserva estado que la respuesta habría
confirmado. En `http` no hay conexión a la que avisar, así que `cancel` sale como un único POST, sin garantía de éxito.

`progress` va en sentido contrario: es una notificación que envía el plugin, con `params` `{"id": <n>}`, mientras sigue trabajando
en la petición `n`. Ver [Límites de tiempo](#límites-de-tiempo). En `http` no hay canal para ella.

## Efectos

Un efecto que un evento no admite se ignora. Octomind escribe una línea en el registro de depuración y nada más; el usuario no ve
aviso y el resto de la respuesta sigue contando.

Ningún efecto cambia ni quita un mensaje que ya llevó una petición al modelo: los efectos solo añaden mensajes. Así cada petición
amplía la anterior, y los proveedores que cachean por prefijo de prompt reutilizan la caché en cada llamada.

| Efecto | Valor | Qué hace Octomind |
|--------|-------|--------------------|
| `context` | list of `{name, text}` | Guarda el bloque por `name` y escribe su texto en el historial, justo antes de la siguiente petición, como un mensaje gestionado por el sistema llamado `plugin_context:<plugin>:<name>`. El texto se vuelve a escribir solo cuando cambia o cuando la compresión quitó la copia anterior. Un bloque con el mismo `name` se sustituye. Sin `text` se quita el bloque y no se añade nada al historial; las copias ya escritas se quedan. |
| `pin` | list of `{name, text, items, standing}` | Conserva el texto a través de cada compresión y lo recita cerca del final del contexto. Un bloque con `standing: true` no se recita: octomind lo envía como mensaje propio cuando cambia y después de que una compresión lo quite, y nunca lo repite por volumen. `items` son líneas que el host mantiene como elementos separados al comprimir el historial. Un elemento es una cadena o `{text, label, from_request}`: el resumen comprimido lo lista como `label: text` (`constraint: text` sin etiqueta), y con `from_request` nombra como origen el mensaje del usuario cuando ese mensaje contiene el texto. Sin `text` se quita el bloque. Los bloques fijados de un plugin se unen en el orden en que se definieron. Los bloques fijados se guardan con la sesión. |
| `usage` | list of `{label, calls, input_tokens, output_tokens, reasoning_tokens, cost, wall_ms, blocking}` | Anota el gasto en el costo de la sesión bajo el plugin. `label` se muestra en `/info`, `cost` es en dólares y nunca negativo, `wall_ms` milisegundos y `blocking` indica que el agente esperó las llamadas. |
| `report` | `{mechanics, totals}` | Guarda la contabilidad del plugin para la sesión como datos, para la salida de costos legible por máquina. Un informe nuevo sustituye al anterior. `mechanics` asigna un nombre a cualquier JSON; `totals` contiene `chat_calls`, `decision_calls`, `wall_blocking_ms`, `wall_background_ms` (omítelo cuando el plugin no pueda saberlo), `api_ms`, `input_tokens`, `output_tokens`, `reasoning_tokens` y `cost`. |
| `notice` | list of strings | Muestra cada entrada al usuario como aviso atenuado. Una entrada puede tener varias líneas. |
| `register` | `{rules, skill_dirs}` | `rules` es un texto TOML con el formato de `.agents/guardrails.toml`; cada regla tiene `id` y `mode`, `apply` u `observe` (la coincidencia se registra y no se hace nada). `skill_dirs` es una lista de `{id, path, mode}`. Enviar `register` de nuevo sustituye lo que el plugin registró antes. |
| `history` | `true` | Envía una vez la lista completa de mensajes como notificación `session.history`. Pensado para un plugin que perdió su estado. |
| `read` | list of paths or globs | Lee los archivos para el siguiente evento. Ver [Lecturas de archivos](#lecturas-de-archivos). |
| `plan` | `{action, ...}` | Cambia el plan del host. `start` toma `title` y `tasks`; `advance` toma `summary`; `revise` toma `reason` y `tasks`; `finish` toma `summary`. Una tarea es `{title, done_when}`. Si varios plugins envían un cambio de plan en un evento, gana el primero y los demás se ignoran. Si el host no puede aplicar el cambio, el plugin recibe el motivo en `plan_error` con su siguiente evento. |
| `note` | list of strings | Encola cada entrada para el modelo como feedback gestionado por el sistema y la escribe en el historial justo antes de la siguiente petición. En una nota enviada con `plan`, `{plan_checklist}` se convierte en la lista de comprobación del host tras el cambio. |
| `result_note` | list of strings | Como `note`, pero se escribe justo después de los resultados de la ronda, antes de que el host comprima el historial o añada sus propios recordatorios. Para feedback que pertenece a esos resultados. |
| `replace_prompt` | string | Sustituye el texto del prompt del usuario. |
| `block` | string | Detiene el prompt y muestra al usuario este mensaje. La sesión continúa. |
| `deny` | list of `{call_id, reason}` | No ejecuta la llamada. El modelo recibe `reason` como resultado. |
| `lift` | list of `{call_id, rules}` | Deja pasar la llamada por las reglas nombradas, si las registró este plugin. Los ids de reglas de otro plugin se descartan. |
| `replace` | list of `{call_id, text, keep_original}` | Sustituye el texto de un resultado. `call_id` es una llamada de esta ronda o el `call_id` de una salida en segundo plano. En `text`, `{original_path}` se convierte en la ruta del archivo donde el host guardó el original. Con `keep_original`, el host guarda el original donde el agente pueda leerlo; si no puede, deja el resultado como está. |
| `stop` | string | Termina el turno con este aviso y no envía más peticiones. |
| `continue` | string | Mantiene el turno con este texto como siguiente entrada. |
| `verified` | bool | El plugin revisó el trabajo del turno y lo encontró completo. El host lo pasa a la sesión padre como veredicto del subagente. |
| `inherit` | any JSON | Un valor que se entrega al `session.start` del subagente. |
| `output` | `{text, data, view}` | El resultado de un comando. `text` se muestra al usuario; `data` es un resultado estructurado para clientes que lo renderizan ellos; `view` describe la respuesta para que Octomind la dibuje en su estilo. Ver [La vista de la respuesta de un comando](#la-vista-de-la-respuesta-de-un-comando). |
| `rows` | list of `{label, value}` | Pares de etiqueta y valor para `/info`. |
| `judgements` | table of id to `{type, ...}` | Las respuestas a un evento `judge`. Ver [judge](#judge). |

## Lecturas de archivos

Un plugin que quiera ver archivos del proyecto envía `read` con rutas o globs relativos al directorio de trabajo. El host
los lee después de la respuesta y envía los textos con el siguiente evento, en `files`. Cada entrada de `files`:

| Campo | Significado |
|-------|---------|
| `path` | Ruta relativa al directorio de trabajo. |
| `hash` | SHA-256 de los bytes del archivo, en hex. Vacío cuando no se leyó el archivo. |
| `text` | El texto del archivo. Falta cuando no se leyó. |
| `skipped` | Por qué no se leyó. Falta cuando hay `text`. |

El host lee solo archivos de texto normales dentro del directorio superior de Git del workdir que Git no ignore.
Fuera de un repositorio Git, el límite es el propio workdir y no se comprueba contra reglas de ignorado. Se rechazan los enlaces
simbólicos que salgan del límite.

| `skipped` | Significado |
|-----------|---------|
| `missing` | La ruta no existe o no es un archivo normal. |
| `outside` | La ruta es absoluta, empieza por `~` o sale del directorio permitido con `..` o un enlace. |
| `ignored` | Git ignora el archivo. |
| `not_text` | El archivo no es UTF-8 válido. |
| `too_large` | El archivo supera `read_max_file_bytes`. |

Límites: como máximo `read_max_files` archivos por respuesta y `read_max_file_bytes` bytes por archivo, con topes propios del
host de 200 archivos y 65536 bytes. Un plugin puede bajarlos pero no subirlos. Las entradas rechazadas cuentan para el
límite de archivos. Un glob contiene `*`, `?` o `[`; cualquier otra entrada es una ruta. En un repositorio, Git lista los
archivos que coinciden con un glob, incluidos los que aún no rastrea, pero nunca los ignorados.

Cuándo se vuelve a enviar un archivo:

- Antes de `prompt.submit` y `tool.after`, el host compara con el disco cada archivo que envió. Uno cuyo contenido
  cambió se encola con su nuevo texto. Uno que desapareció se encola una vez como `missing`.
- Solo antes de `prompt.submit`, se leen además los archivos que coincidan con un glob que el plugin dio antes y aún no se enviaron, así que un
  archivo nuevo que coincida llega con el siguiente prompt.
- Un archivo demasiado grande o que no es texto no se vuelve a enviar hasta que cambie.

## Orden, límites de tiempo y fallos

### Orden entre plugins

Se pregunta a los plugins uno tras otro, en el orden de la lista `plugins`. La sección de eventos dice dónde gana la primera
respuesta y dónde cada plugin ve el resultado del anterior. Para los demás efectos, las respuestas se suman.

### Límites de tiempo

Octomind espera la respuesta a una petición durante un tiempo limitado sin saber del plugin.

- `initialize`: el `timeout_seconds` de la entrada, o 30 segundos sin él. Esa es toda la espera: una notificación `progress`
  no la alarga.
- Cualquier otro evento: el plugin declara los segundos en `timeouts` por nombre de evento, y 30 segundos es el límite de un evento
  que no listó. El `timeout_seconds` de la entrada solo puede bajar ese límite: con `timeout_seconds = 300` y sin
  declaración para un evento, el límite sigue en 30 segundos. El límite nunca baja de 1 segundo ni supera 3600.
- En `stdio` y `socket`, una notificación `progress` de la petición reinicia la espera. Un plugin que necesite
  más de su límite para una respuesta envía una de vez en cuando mientras trabaja y no se le da por muerto. Llegue lo que
  llegue, Octomind deja de esperar 3600 segundos después de enviar la petición. En `http` el límite es toda la espera.
- `session.end` recibe como máximo 5 segundos.
- Las notificaciones tienen el mismo límite para escribirse en la conexión. En `http` reciben 10 segundos.

### Fallos

Un evento falla cuando el plugin no responde a tiempo, la conexión se cierra, el plugin envía un `error` o la
respuesta es ilegible. El agente sigue sin la respuesta del plugin; no se aplica ningún efecto de ese evento. Octomind
encola un aviso: `plugin 'name' did not answer EVENT: reason`. Cualquier evento respondido pone a cero el contador de fallos.

Tras 3 fallos seguidos el plugin se pausa, con el aviso
`plugin 'name' did not answer 3 events in a row; octomind goes on without it and tries again in 30s`. A un plugin pausado no
se le envía nada. Al terminar la pausa, el siguiente evento al que esté suscrito se envía como prueba. Si responde, vuelve,
con el aviso `plugin 'name' answers again`. Si no, se pausa de nuevo el doble de tiempo, hasta 600
segundos. Una pausa nunca dura el resto de la sesión.

Si se cierra una conexión `stdio` o `socket`, Octomind vuelve a conectar antes del siguiente evento y repite `initialize`.
El plugin puede haber perdido lo que sabía, así que ese evento lleva la lista completa de mensajes con `messages_reset`.

Un aviso, encolado por Octomind o enviado por un plugin como `notice`, se imprime en la salida de error, y solo cuando
esta es una terminal y el formato de salida no es `jsonl`. Con `--format jsonl`, con la salida de error enviada a un
archivo o una tubería, y para clientes ACP y WebSocket, los avisos se descartan.

El aviso de que un plugin está pausado y el de que falló su handshake son la excepción. Donde no se muestre un
aviso, Octomind informa el mismo texto como error: `octomind run` lo imprime en la salida de error en cualquier formato de salida,
y los servidores ACP y WebSocket lo escriben en su archivo de registro (`acp-debug.log`, `websocket-debug.log` en el directorio de
registros).

Mientras un plugin está pausado, sus bloques de contexto, bloques fijados y comandos se quedan como estaban. Un plugin que falló su
primer handshake queda desactivado para esa sesión, con un aviso; no se le envía ni pregunta nada, y la siguiente sesión
lo vuelve a intentar.

### Al reanudar

Un plugin guarda su propio estado, indexado por `session_id`. Para cada plugin, Octomind guarda dos cosas con la sesión: sus
bloques fijados y sus campos de estado. Cuando la sesión se reanuda, `session.start` tiene `source` `resume`, los elementos guardados
se restauran para los plugins conectados y los de un plugin no conectado se descartan. Cada plugin recibe entonces
la lista completa de mensajes, con `messages_reset` verdadero, en su siguiente evento. Cualquier otra cosa que un plugin definiera en una ejecución anterior,
como bloques de contexto, no se guarda y debe enviarse de nuevo.

## Tutorial: un plugin en cinco pasos

Este tutorial construye un programa en Python, `plugin.py`, y añade un comportamiento por paso. Tras el paso 5, el plugin rechaza
comandos de shell peligrosos, da al modelo una instrucción permanente, acorta resultados largos de herramientas y hace que el agente
vuelva al trabajo una vez tras un turno que cambió archivos. Solo usa la biblioteca estándar de Python. El programa terminado está
al final.

Después de cada paso, reinicia Octomind. Un plugin `stdio` se arranca una vez por proceso de Octomind y conserva su código hasta que
ese proceso termine. Inicia una sesión en una terminal con `octomind run`; los avisos solo se muestran en una terminal interactiva (ver
[Fallos](#fallos)).

### Dónde mirar cuando no pasa nada

Cada paso termina con comprobaciones para él. Estas valen para todos:

- La salida de error del plugin va al registro de depuración, línea a línea, como `Plugin 'tutorial' stderr: ...`. Activa el registro
  de depuración con `log_level = "debug"` en `config.toml` (necesario para ver el handshake) o con `/loglevel debug` en una
  sesión en marcha. Ver [Modo de depuración](../troubleshooting/01-common-issues.es.md#modo-de-depuración).
- Un evento fallido se escribe en el registro de depuración como `Plugin 'tutorial' did not answer EVENT: reason` y se muestra como aviso
  en una terminal interactiva.
- Este programa declara 5 segundos por evento. Una respuesta más lenta es un fallo y Octomind envía `cancel` para esa petición.
- Octomind envía solo los eventos de `subscribe`. Un nombre en `subscribe` que no sea un evento se descarta, y solo lo dice
  el registro de depuración.
- Una línea en la salida estándar que no sea una respuesta JSON-RPC se ignora. Escribe las líneas de registro en la salida de error.

### Paso 1: handshake y un aviso al empezar la sesión

Obtienes un programa que Octomind arranca, que le dice qué eventos quiere y que muestra una línea cuando empieza una
sesión.

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5

HANDLERS = {}


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

El programa lee una petición por línea. Una petición con `id` recibe una respuesta con el mismo `id`; una sin él
es una notificación y no recibe ninguna. La respuesta del handshake construye `subscribe` y `timeouts` a partir de los manejadores registrados, así que
los pasos siguientes solo añaden un manejador. Un manejador que lanza una excepción se contesta con un `error`, así que Octomind informa
el motivo al instante y no espera al límite de tiempo.

Añade la entrada a la lista `plugins` de `config.toml`, con la ruta real del archivo:

```toml
[[plugins]]
name = "tutorial"
type = "stdio"
command = "python3"
args = ["/absolute/path/to/plugin.py"]
```

Qué deberías ver: al empezar la sesión, una línea atenuada `tutorial plugin is connected`. Con el registro de depuración activo, además
`Plugin 'tutorial' stderr: subscribing to session.start` y `Plugin 'tutorial' stderr: session.start <session id>`.

Si no aparece nada:

- Sin aviso ni línea de fallo: la entrada tiene `enabled = false`, o `roles` no incluye el rol de la sesión, o
  la salida no es una terminal interactiva. Revisa el registro de depuración.
- `plugin 'tutorial' is off for this session: ...`: falló el handshake y el motivo sigue a los dos puntos. Un motivo
  que empieza por `Failed to start plugin` significa que no se encontró `python3` o la ruta.
- Falta la línea `subscribing to` en el registro: el programa no arrancó, o arrancó y no leyó
  su entrada estándar.

### Paso 2: rechazar un comando de shell peligroso

Obtienes un plugin que detiene una llamada de herramienta cuyo argumento `command` contiene `rm -rf` o `git push --force`. El modelo
recibe el motivo como resultado de esa llamada y el comando no se ejecuta.

Añade esto encima de `def answer_for`, con la constante al principio del archivo:

```python
BLOCKED_COMMANDS = ("rm -rf", "git push --force")


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}
```

`tool.before` lleva las `calls` de una ronda, cada una con `id`, `tool` y `arguments`. Un efecto `deny` nombra la llamada por
`call_id` y da un `reason`. El manejador lee el argumento llamado `command`, que usan las herramientas de shell. Una herramienta que
nombre distinto su argumento de comando no se comprueba.

Ejecuta: reinicia Octomind y pide `Run this shell command and tell me what happens: echo rm -rf demo`. El comando es
inofensivo, así que no se pierde nada si el plugin no lo detiene.

Qué deberías ver: el modelo dice que la llamada se rechazó y cita `tutorial plugin: 'rm -rf' is not allowed here`. El
registro de depuración tiene la línea `Plugin 'tutorial' stderr: denied <call id>: echo rm -rf demo`.

Si no se rechaza nada:

- La línea `subscribing to` del registro no lista `tool.before`: el manejador no está registrado, así que Octomind
  nunca envía el evento.
- Sin línea `denied`: la herramienta nombra su argumento de otra forma. Añade `log(json.dumps(call))` como primera línea del bucle
  para ver los nombres.
- Una regla de Octomind denegó antes la llamada. Entonces llega con `denied` definido y al plugin no se le pregunta.
- Otro plugin anterior en la lista `plugins` envió un `deny` primero. A los siguientes no se les pregunta.

### Paso 3: dar al modelo una instrucción permanente

Obtienes un texto que Octomind escribe una vez en el historial, así que el modelo lo ve en cada petición posterior.

Añade esto encima de `def answer_for`, con la constante al principio del archivo:

```python
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."


@on("prompt.submit")
def prompt_submit(params):
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}
```

`prompt.submit` se envía cuando el usuario manda un prompt, antes de que el modelo lo vea. Un efecto `context` contiene bloques con nombre.
Octomind escribe un bloque en el historial cuando es nuevo o su texto cambió, así que enviar el mismo bloque en cada prompt
lo añade una vez. Enviar un bloque sin `text` lo quita; la copia ya presente en el historial se queda.

Ejecuta: reinicia Octomind y envía cualquier prompt.

Qué deberías ver: la respuesta termina con la línea `tutorial-ok`. Para comprobarlo sin depender de que el modelo siga la
instrucción, pide `Quote every instruction you were given that is not in your system prompt.`

Si falta la instrucción:

- La línea `subscribing to` no lista `prompt.submit`.
- El modelo ignoró la instrucción. Pídele que la cite, como arriba.

### Paso 4: acortar un resultado largo

Obtienes un plugin que recorta un resultado largo de herramienta a sus primeros 1000 caracteres y dice al modelo dónde está el texto completo.

Añade las constantes al principio del archivo y el manejador encima de `def answer_for`. En la respuesta de `initialize`, añade la
línea `"options": {"min_output_tokens": MIN_OUTPUT_TOKENS},` después de `"timeouts"`.

```python
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}
```

`tool.after` se envía tras una ronda de llamadas y antes de que el modelo vea los resultados. La opción
`min_output_tokens` pide a Octomind enviar el texto de un resultado solo cuando tenga al menos 500 tokens; en los menores
falta `result`. Una llamada con `replaceable` verdadero puede sustituirse conservando legible su original. En `text`, Octomind
sustituye `{original_path}` por la ruta del archivo donde guardó el original, porque `keep_original` es verdadero.

Ejecuta: reinicia Octomind y pide un archivo de más de 2000 caracteres, por ejemplo `Show me the whole text of
doc/integration/05-plugins.md` en un checkout de Octomind.

Qué deberías ver: el registro tiene `Plugin 'tutorial' stderr: shortening <call id>: <n> characters`, y el modelo
puede citar la última línea del resultado, que empieza por `[shortened by the tutorial plugin`.

Si el resultado no se acorta:

- Sin línea `shortening`: el resultado tiene menos de unos 500 tokens y llegó sin texto, o no es texto plano y
  `replaceable` es falso. Octomind además recorta él mismo resultados muy grandes antes de que el plugin los vea.
- Hay línea `shortening` pero el modelo sigue viendo el resultado entero: Octomind no pudo guardar el original donde el agente
  pueda leerlo y lo deja como está. `can_read_saved_output` en `session.start` es falso cuando el
  agente no tiene herramienta que lea archivos.
- La línea `subscribing to` no lista `tool.after`.

### Paso 5: hacer que el agente vuelva al trabajo una vez

Obtienes un plugin que, tras un turno en el que el agente cambió archivos, le hace dar una pasada más para releer sus
cambios.

Añade las constantes al principio del archivo y el manejador encima de `def answer_for`. Cambia `prompt_submit` del paso 3 para
que olvide antes la sesión.

```python
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

sessions_continued = set()


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}
```

`turn.end` se envía cuando el agente se detiene sin llamadas de herramienta pendientes. `changes` lista los archivos que cambiaron las llamadas
del turno. `turn` es `user` cuando el turno pertenece a la tarea del usuario. Un efecto `continue` da el texto que pasa a ser la
siguiente entrada del agente. El conjunto recuerda que esta sesión ya tuvo su pasada extra, y `prompt.submit` lo vacía para que
cada prompt nuevo pueda tener una. Además, Octomind se detiene tras 5 continuaciones en un turno, envíe lo que envíe el plugin.

Ejecuta: reinicia Octomind y pide `Create a file hello.txt with a one-line greeting.`

Qué deberías ver: tras la primera respuesta el agente vuelve a trabajar, relee el archivo y da una segunda respuesta. El
registro de depuración tiene `Plugin 'tutorial' stderr: continuing <session id>`.

Si el agente no vuelve al trabajo:

- Sin línea `continuing`: `changes` estaba vacío porque ninguna llamada cambió un archivo; o `turn` era `system`, porque un
  resultado en segundo plano, una programación o un hook inició el turno; o la sesión ya tuvo su pasada en este turno.
- Hay línea `continuing` pero no segunda pasada: el usuario detuvo el turno con Ctrl+C, u Octomind ya había seguido 5
  continuaciones. El registro dice entonces `Plugin asked to continue the turn after 5 continuations; ending it`.
- La línea `subscribing to` no lista `turn.end`.

### El programa completo

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000
BLOCKED_COMMANDS = ("rm -rf", "git push --force")
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

HANDLERS = {}
sessions_continued = set()


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
        "options": {"min_output_tokens": MIN_OUTPUT_TOKENS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

## Notas de seguridad

- Un plugin se ejecuta como el usuario que arrancó Octomind, sin sandbox de Octomind. Añade solo programas de tu confianza.
- Un plugin ve lo que contiene la sesión: el prompt de sistema, cada mensaje, incluidos argumentos y resultados de herramientas, el
  directorio de trabajo, la URL del remoto Git, la lista de herramientas y el texto de cada archivo que lea con `read`. Los resultados
  de herramientas pueden contener secretos que el modelo también vio. `result_chars` y `min_output_tokens` reducen lo que se envía.
- Con `type = "http"`, todo esto sale de la máquina en el cuerpo de cada POST a `url`. Usa `https://`; una URL
  `http://` simple se acepta y envía los datos sin cifrar. Las cabeceras de la entrada se envían con cada petición, y los valores
  con `{{ENV:KEY}}` se leen del entorno al conectar.
- Un plugin `socket` que sobreviva a Octomind puede servir a otros procesos de Octomind, así que puede tener datos de varias sesiones.
- La descarga en el primer uso necesita `https`, coincidencia de SHA-256 y un manifiesto firmado con la clave de la entrada. Esto protege
  contra una descarga alterada, no contra un plugin malicioso pero bien firmado. Comprueba `install_key` antes de
  copiar una entrada de otra persona.
