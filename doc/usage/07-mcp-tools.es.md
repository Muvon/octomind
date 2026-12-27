# Referencia de herramientas MCP: añade servidores MCP a tu agente CLI

Usa esta referencia para añadir servidores MCP a Octomind, un cliente MCP, y para inspeccionar las herramientas disponibles en la sesión
de tu agente CLI. Cubre los controles integrados, las capacidades de taps, los servidores MCP externos y las herramientas locales del proyecto.

## Primeros pasos

Inicia una sesión y después inspecciona su superficie real de herramientas:

```bash
octomind run
```

```text
/mcp list
/mcp full
```

`/mcp full` muestra los esquemas que anuncian tus servidores activados. Los ejemplos JSON de abajo son argumentos de la herramienta MCP
nombrada, no comandos de barra; donde se muestran varios objetos, haz una llamada de herramienta por objeto.

## Arquitectura

Octomind trae tres servidores MCP integrados (`core`, `orchestration`, `runtime`), más un servidor `local`
autodescubierto para scripts del proyecto:

| Servidor | Tipo | Descripción |
|--------|------|-------------|
| `core` | builtin | Recuperación de memoria de sesión (`recall` cuando la atención o el gobierno están activados, `context` en agentes arrancados por `tap`) y `code` (scripts que llaman herramientas externas; ver [abajo](#llamar-herramientas-externas-desde-scripts-herramienta-code)) |
| `orchestration` | builtin | Delegación (`tap`), mensajes o llamadas programadas (`schedule`) y flujos de eventos (`monitor`) |
| `runtime` | builtin | Cambiar la sesión en marcha: añadir servidores MCP (`mcp`), cargar habilidades (`skill`), activar capacidades (`capability`) |
| `local` | builtin | Herramientas de scripts con shebang locales del proyecto, autodescubiertas en `<workdir>/.agents/tools/`. Ver [Herramientas locales](17-local-tools.es.md). |

Las herramientas de sistema de archivos vienen de servidores externos como `octofs`; Octomind no las implementa. Para activarlas, usa una capacidad instalada
(un paquete con nombre de servidores MCP de un tap) o configura tú el servidor.

La planificación la hace un plugin (Besydr, cuando está instalado y activado) y no una herramienta MCP. Octomind guarda el estado del
plan que escribe el plugin y lo muestra con `/plan`. Ver [el plugin Besydr](14-supervisor.es.md).

Pueden añadirse más servidores con `[[mcp.servers]]` de tipo `http` o `stdio`.

## Configurar servidores MCP externos

### Añadir servidores HTTP

Sustituye el endpoint por la URL de tu servidor y define `CUSTOM_API_TOKEN` con su token emitido antes de arrancar Octomind. Añade
`auto_bind` o referencia el servidor desde tu rol para que sea visible.

```toml
[[mcp.servers]]
name = "custom_api"
type = "http"
url = "https://api.example.com/mcp"
headers = { Authorization = "Bearer {{ENV:CUSTOM_API_TOKEN}}" }  # optional
timeout_seconds = 30
tools = []
```

`headers` se envía en cada petición. Los valores pueden usar marcadores `{{ENV:KEY}}`; un servidor cuyos marcadores apunten a
variables sin definir o vacías no puede conectar y se registra como error de arranque. Cuando hay una cabecera `Authorization` configurada se usa tal cual
y el descubrimiento OAuth se desactiva para ese servidor; sin ella, Octomind ejecuta MCP Authorization Discovery (RFC 9728) e
intenta la autenticación OAuth cuando el servidor la requiere.

Define en el entorno, antes de arrancar, el token que emitió tu servidor:

```bash
export CUSTOM_API_TOKEN='token-issued-by-your-server'
octomind run
```

### Añadir servidores stdio

Este ejemplo requiere que tu módulo MCP de Python `my_mcp_server` esté instalado. `env` pasa valores al proceso hijo y
`cwd` define su directorio de trabajo. Sustituye estos valores propios del despliegue por los ajustes de tu servidor.

```toml
[[mcp.servers]]
name = "custom_tools"
type = "stdio"
command = "python"
args = ["-m", "my_mcp_server"]
env = { API_TOKEN = "{{ENV:CUSTOM_API_TOKEN}}" }
cwd = "."
timeout_seconds = 30
tools = []
```

En las llamadas de herramientas, `timeout_seconds` es un plazo de inactividad y no un límite de duración total: cada notificación de progreso MCP
lo reinicia. Las llamadas siguen acotadas por un tope absoluto de 20 veces este valor. Mientras respondes una pregunta del servidor sobre
la llamada (ver [Preguntas del servidor](#preguntas-del-servidor-elicitación)), ambos plazos se detienen: el plazo de inactividad se reinicia cuando
se cierra la pregunta y el tope absoluto se aplaza por el tiempo que estuvo abierta. Tras agotarse el tiempo, la finalización y los efectos
secundarios pueden ser desconocidos, así que inspecciona el estado antes de reintentar; para trabajos de larga duración, prefiere una operación más acotada, un flujo en segundo plano con monitor o
una tarea MCP.

### Preguntas del servidor (elicitación)

Un servidor MCP puede pedirte datos en mitad de una llamada: confirmar un reembolso, elegir un entorno, completar un
detalle ausente o abrir una página de acceso. Es la elicitación de MCP. Octomind la atiende donde haya una persona presente:

| Dónde corre la sesión | Cómo respondes |
|---|---|
| CLI interactiva (`octomind run`) | Un prompt en la terminal: una línea por campo, con comprobación de tipos, y después `Send? [Y/n]`. Ctrl+C cancela. Las preguntas con URL muestran la URL completa y su dominio y solo la abren cuando confirmas. |
| Cliente WebSocket (`octomind server`) | El cliente recibe una trama `elicitation` y la responde, si se enlazó con la capacidad `elicitation_v1` ([Servidor WebSocket](../integration/01-websocket-server.es.md)). |
| Cliente ACP (`octomind acp`) | Se reenvía como `elicitation/create` de ACP cuando el cliente anunció `clientCapabilities.elicitation` ([Protocolo ACP](../integration/02-acp-protocol.es.md)). |

La pregunta se **rechaza** sin preguntar a nadie cuando nadie puede responder: ejecuciones por tubería y con `--format`, subagentes y
tareas en segundo plano, clientes que no lo activaron explícitamente y llamadas que Octomind no puede atribuir a una sesión (ver abajo). Tu
respuesta (aceptar con los valores, rechazar o cancelar) vuelve al servidor sin cambios. Una pregunta abierta termina como
`cancel` cuando termina su llamada, cuando se cierra la sesión o cuando el cliente WebSocket que la respondía se desconecta sin que
otro tome el relevo.

Los servidores en MCP 2026-07-28 devuelven su pregunta como parte del resultado de la llamada, así que siempre llega a la sesión
correcta. Los más antiguos la envían mientras la llamada corre: por HTTP va ligada a la llamada a la que pertenece, pero por stdio no,
así que cuando hay llamadas de más de una sesión esperando al mismo servidor stdio (un daemon que sirve a varios
clientes), la pregunta se rechaza en lugar de adivinar. A los servidores antiguos Octomind les ofrece el protocolo 2025-11-25, el primero con
preguntas por URL.

### Enlace automático con roles

Usa etiquetas de rol exactas. Este ejemplo activa el servidor para cualquiera de los dos roles de la lista:

```toml
[[mcp.servers]]
name = "my_server"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = []
auto_bind = ["developer", "assistant"]
```

### Filtrado de herramientas

Usa los nombres que anuncia tu servidor; `search` y `get_record` de abajo son nombres de ejemplo.

```toml
# Only expose specific tools
[[mcp.servers]]
name = "local_api"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = ["search", "get_record"]

# Alternative wildcard filter: tools = ["get_*"]
```

### Archivos de anulación (mcp-*.toml)

Los archivos `mcp-*.toml` tienen un orden de carga especial: se cargan **después** de todos los demás `*.toml`,
sin importar el orden alfabético. Así pueden sustituir con seguridad servidores del mismo nombre.

**Caso de uso: conservar servidores dinámicos**

Cuando usas `mcp(action="persist", name="my_server")`, Octomind escribe:

- Archivo: `<config_dir>/mcp-my_server.toml`
- Contenido: la configuración completa del servidor; los activados reciben `auto_bind = ["<current_role>"]` y los desactivados lo vacían

En el siguiente arranque este archivo se carga después de todos los demás, así que:

1. Sobrescribe cualquier servidor llamado `my_server` (gana el último en entradas del mismo nombre)
2. Se enlaza automáticamente al rol que lo conservó si el servidor estaba activado al conservarlo

**Ejemplo de archivo de anulación conservado:**

```toml
[[mcp.servers]]
name = "my_server"
type = "http"
url = "http://localhost:3000/mcp"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Este servidor estará disponible automáticamente para el agente de tap `developer` en el siguiente arranque.

## Herramientas del servidor core

### Planificación mediante un plugin

No hay herramienta MCP `plan` que llame el modelo. Las tareas concretas se ejecutan directamente. El plan viene de un plugin como
Besydr, que cambia el plan que octomind guarda para la sesión. Usa este comando de sesión para inspeccionar la
lista actual:

```text
/plan
```

### `recall`: recuperar bloques de compresión archivados

`recall` solo se anuncia cuando la atención de compresión o su capa de gobierno están activados. Acepta `ids`, un array de
uno o dos identificadores de sesión como `block17` (o los antiguos `b:<hex>`) citados por las unidades comprimidas `<folded_state>`, los busca en el
archivo de la sesión actual y devuelve sus etiquetas de rol y el texto original (sin espacios alrededor). Los ID desconocidos y las
sesiones sin archivo devuelven errores; recuperar más requiere otra llamada. Copia un ID real de tu resumen en
esta carga:

```json
{"ids": ["block17"]}
```

El ID mostrado ilustra el formato; debes sustituirlo por un ID de bloque citado en tu propia sesión.

## Herramientas del servidor de orquestación

### `context`: buscar en la conversación detrás de una delegación

Un agente arrancado con `tap run` en el mismo espacio de trabajo puede buscar lo que vieron los agentes por encima de él: tus
decisiones anteriores, la discusión del asistente y evidencias seleccionadas. Pasa `query` y opcionalmente `scope` (`ancestors`, `parent` o `root`) y `limit`
(por defecto 5, máximo 12). Los resultados incluyen etiqueta de origen, profundidad del ancestro, referencia y extracto exacto.
Mira las marcas de cobertura léxica y semántica antes de considerar concluyente un resultado vacío.

La búsqueda ve la conversación de cada ancestro solo hasta el momento en que despachó la ejecución. Reanudar una ejecución
conserva ese corte. Usa `tap send` para
enviar instrucciones nuevas a un agente en marcha. Usa `recall` con un ID de bloque de compresión para recuperar material archivado exacto
de la sesión actual.

Si el padre cancela y elimina un turno, la búsqueda de ancestros lo excluye, incluso en concesiones existentes.

### Herramienta `tap`: ejecutar agentes de taps

Delega trabajo en un agente instalado mediante un tap (p. ej. `developer`). Cada agente trae su prompt de
sistema, preferencias de modelo y herramientas MCP. Usa `tap` para pasar una tarea concreta, vigilar lo que corre y detener una
ejecución. El runtime empareja el prompt con un agente. Quien llama también puede nombrar uno con `role`.

Un agente que declara la capacidad `orchestration` puede además arrancar copias de sí mismo: `role` con su propio nombre, o sin `role` cuando no alcanza ningún otro agente. Cada copia es una sesión nueva del mismo agente, sin memoria de la conversación de quien llama. Varias copias con escritura pueden correr a la vez en partes independientes, cada una con sus archivos. Una copia no puede arrancar más copias; su `run` devuelve un error que le dice que haga su parte ella misma.

**Parámetros:**

| Parámetro | Tipo / requisito | Significado |
|-----------|--------------------|---------|
| `action` | string, obligatorio | `run`, `create`, `persist`, `unpersist`, `list`, `stop`, `send`, `capability`, `workflow` |
| `prompt` | string | Tarea de `run` (el runtime la empareja con un agente), mensaje de usuario de `send` o intención de capacidad de `capability`. Obligatorio en esas acciones. |
| `role` | string | Agente que arrancar en un `run` nuevo sin emparejar: un nombre de agente (`developer`), entre los que quien llama puede alcanzar. Opcional. Se ignora al reanudar con `session`. Para `persist` y `unpersist`: la etiqueta que devolvió `create`. |
| `readonly` | boolean | Con `run`, `true` arranca el hijo en una sesión de solo lectura: solo se ofrecen y ejecutan herramientas con anotación MCP `readOnlyHint` verdadera, así que el hijo no tiene shell ni puede delegar. Opcional, por defecto `false`. Una ejecución mantiene el modo con que empezó: `true` junto con `session` en una ejecución que empezó con escritura es un error. |
| `session` | string | Id de ejecución (p. ej. `tap-developer-red-door`). Obligatorio en `stop` y `send`. En `run`, pásalo para reanudar una ejecución en vez de empezar otra. |
| `workdir` | string | Directorio de trabajo del rol. Opcional; por defecto el cwd actual de la sesión padre. |
| `name` | string | Slug en minúsculas que nombra el rol en `create`; nombre del flujo en `workflow`. |
| `description`, `system` | strings | Obligatorios en `create`: una descripción de una línea y el prompt de sistema. |
| `model` | string | Opcional. En `create`, define el modelo predeterminado del rol; omítelo para heredar el configurado. En `run`, sustituye el modelo de una sesión hija nueva o reanudada sin cambiar el rol. Omítelo al reanudar para mantener el modelo guardado. |
| `effort` | string | Opcional, solo `run`: `none`, `low`, `medium`, `high`, `xhigh` o `max`. Sustituye el nivel de razonamiento de una sesión hija nueva o reanudada. Omítelo para usar el nivel del rol; una ejecución reanudada mantiene el nivel con que empezó. |
| `tools` | array de strings | Nombres de herramientas opcionales para `create`. Sin `tools` no hay herramientas. Cada nombre debe ser una herramienta que el creador pueda llamar ahora; no se pueden conceder herramientas de los servidores de orquestación, runtime y local, ni `code`, `search_tools`, `context`. |
| `input` | string | Texto de entrada de `workflow` (obligatorio con `name`). |

| Acción | Descripción |
|--------|-------------|
| `create` | Define un especialista privado de la sesión actual y devuelve su etiqueta, `<namespace>:<name>`. Un rol de tap base crea en su espacio de nombres; un rol local de configuración crea en el espacio `personal`. Las variantes, copias y ejecuciones de solo lectura no pueden crear, guardar ni borrar roles. Volver a crear el mismo nombre en la sesión sustituye la definición. |
| `persist` | Guarda en el tap personal un rol creado en esta sesión, sin pedir aprobación (igual que `mcp persist`). Pasa la etiqueta que devolvió `create` como `role`. Guardar de nuevo sobrescribe la anterior. Las sesiones posteriores encuentran el rol guardado: `run` puede emparejarlo y `role` nombrarlo. Se rechaza cuando otro tap aporta esa etiqueta, cuando la etiqueta es un alias o cuando un archivo que pusiste a mano en el tap personal tiene ese nombre. |
| `unpersist` | Borra del tap personal un rol guardado con `persist`. Pasa su etiqueta como `role`. Solo se pueden borrar roles del espacio de nombres propio de quien llama; los archivos puestos a mano se dejan. |
| `run` | Empareja `prompt` con un agente y lo lanza en segundo plano (o reanuda una ejecución con `session`, que reutiliza el rol original sin emparejar). Con `role`, arranca ese agente sin emparejar. Devuelve `{id, role, title, workdir, message}` de inmediato e inyecta la respuesta más tarde. Si ningún agente coincide, no arranca nada y devuelve un error que lista los más cercanos. Ver [Emparejado de agentes](#emparejado-de-agentes). Reanudar una ejecución que aún procesa un turno anterior se rechaza con un error de ocupado; usa `send` para encolar un seguimiento mientras corre. |
| `send` | Encola un prompt de usuario para un agente en marcha que pertenezca a esta sesión. Vuelve de inmediato; el hijo procesa los prompts en orden en turnos posteriores, conservando conversación y trabajo actual. Requiere `session` y `prompt` no vacíos. Las ejecuciones terminadas se reanudan con `run`; los flujos no aceptan prompts. Una cola llena o una ejecución que está cerrando su entrada devuelven un error. |
| `list` | Muestra cada ejecución de la sesión: id, rol, workdir, estado (`running` / `done` / `failed` / `cancelled`) y hora de inicio. |
| `stop` | Cancela un rol en marcha por id. La ejecución se detiene en su siguiente punto de control. |
| `capability` | Activa las capacidades (paquetes de herramientas) que encajen con el prompt, como ocurre automáticamente con tus propios mensajes. |
| `workflow` | Ejecuta un flujo de tap instalado (`name` + `input`) en segundo plano; la salida del último paso se inyecta después. Sin `name`, lista los flujos instalados. `stop` con el id devuelto lo cancela. |

```jsonl
{"action": "run", "prompt": "Review src/main.rs and report concrete bugs."}
{"action": "run", "prompt": "Audit this auth module", "role": "developer"}
{"action": "list"}
{"action": "send", "session": "tap-developer-red-door", "prompt": "Also check cancellation before you finish."}
{"action": "stop", "session": "tap-developer-red-door"}
{"action": "run", "session": "tap-developer-red-door", "prompt": "Check the error handling too."}
```

Sustituye los ID de sesión de ejemplo por los que devuelven `run` o `list`.

#### Emparejado de agentes

Los candidatos son los agentes que quien llama puede alcanzar. Un agente base con la capacidad `orchestration` alcanza las variantes de su propio espacio de nombres. Su cabecera `# Uses:` añade agentes: una lista separada por comas de `<namespace>`, `<namespace>:<variant>` o `*` para todos los demás
agentes, variantes incluidas. La cabecera solo se lee en un agente base; una variante solo alcanza copias de sí misma. Un agente con la cabecera declara la capacidad `orchestration`; en el tap de la comunidad `assistant` tiene `# Uses: *` y los demás listan los agentes que asumen parte de su trabajo. Lee la cabecera `# Uses:` de quien llama para sus traspasos actuales. Un agente con la cabecera arranca una copia de sí mismo solo con `role` puesto a su nombre; un run sin `role` nunca elige a quien llama. Si quien llama no es un agente de tap, como un rol de tu configuración local, alcanza todos los agentes instalados.
El emparejado automático usa similitudes coseno del modelo de embeddings local:

1. Puntúa el título y la descripción de cada agente alcanzable. El ganador necesita una puntuación de al menos 0.70 y una ventaja de al menos 0.08 sobre el segundo alcanzable.
2. Si ninguna cabecera gana, puntúa de nuevo todos los agentes del catálogo: 30% de la cabecera más 70% de la mejor coincidencia con el título y descripción de una habilidad propia. Mantiene la puntuación de cabecera en agentes sin habilidades propias. Solo arranca un agente si es alcanzable, puntúa al menos 0.62 y aventaja a todos los demás del catálogo, incluidos los inalcanzables, por al menos 0.06. Un plugin no puede sustituir el resultado ni anular una abstención.

El enrutado solo compara metadatos; no carga ninguna habilidad. Si nada coincide, `run` no arranca nada y lista hasta cinco cabeceras alcanzables cercanas para diagnosticar. Cuando el usuario o las instrucciones de quien llama especifican un rol exacto, pásalo directamente, incluso tras no haber coincidencia. No hace falta que el nombre aparezca en las sugerencias; Tap comprueba la alcanzabilidad. No adivines un rol para forzar un traspaso. Un `role` fuera del alcance se rechaza con un error que lista los nombres que sí puede pasar. Quien
llama sin alcanzar ningún agente recibe `No agent matches this task. Do it with the tools you have, or report that it is
outside what you can do.`

**Ciclo de vida.** Las ejecuciones de tap duran lo que la sesión padre. Cuando esta sale, se cancelan todas las ejecuciones en curso.
El manifiesto de rol en disco no se ve afectado.

**Sin interacción.** Las ejecuciones de tap van en modo no interactivo, así que los marcadores `{{INPUT:KEY}}` / `{{ENV:KEY}}` que normalmente
pedirían por stdin devuelven un error estructurado. Resuelve los marcadores interactivos y aporta las variables de entorno obligatorias
antes de delegar:

```bash
octomind run developer
```

Las otras herramientas de orquestación son [`schedule`](#herramienta-schedule-mensajes-y-llamadas-de-herramientas-programados) y `monitor`. `monitor` ejecuta un
comando de flujo de eventos, acota y agrupa las inyecciones de salida y se inspecciona con `/status monitors`.

Las programaciones (`schedule1-2`), monitores (`monitor2`) y manifiestos de habilidades aprobados (`manifest3`) se nombran dentro de su
sesión. Una sesión guardada reserva un espacio de nombres de programación al abrirse: su segunda programación puede ser `schedule1-2`.
Reanudar conserva los ID de programaciones existentes y abre un espacio nuevo para entradas nuevas. Una tarea MCP nativa en segundo plano como
`job1-2` usa un número de proceso y otro de tarea; detenla desde la sesión que la lanzó. Los enlaces a recursos de servidores
conservan sus URI originales.

### Herramienta `schedule`: mensajes y llamadas de herramientas programados

La herramienta MCP `schedule` del agente programa un mensaje para inyectarlo más adelante o una llamada directa a una herramienta MCP en la sesión
actual, a una hora concreta o en la siguiente inactividad. El comando de barra para el usuario
[`/schedule`](../reference/02-session-commands.es.md#schedule-subcommand-args) sigue siendo solo de mensajes.

**Parámetros:**

| Parámetro | Tipo / requisito | Significado |
|-----------|--------------------|---------|
| `command` | string, obligatorio | `"add"`, `"list"`, `"remove"`, `"edit"` |
| `message` | string, exactamente una carga en `add` | texto exacto inyectado como mensaje de usuario cuando se dispara la entrada; excluyente con `tool_call` |
| `tool_call` | object, exactamente una carga en `add` | `{"name":"tool_name","arguments":{...}}`; ejecuta directamente una herramienta MCP activada, sin turno del modelo padre |
| `when` | string, opcional en `add` | cuándo dispararse. Por defecto `"idle"` cuando se omiten `when` y `every`. |
| `every` | string, opcional | intervalo de repetición; la entrada se reprograma tras cada disparo hasta quitarla |

**Formatos de `when`** (zona horaria local):

- `"idle"`: se dispara la próxima vez que la sesión quede inactiva (sin taps ni trabajos en segundo plano)
- `"now"` (se dispara en el siguiente tic del planificador)
- Relativo: `"in 5m"`, `"in 2h"`, `"in 1h30m"`, `"in 90s"`
- Hora de hoy: `"15:30"`, `"3:30pm"`, `"9am"` (las horas pasadas se disparan mañana)
- Exacto: `"2030-03-22 15:30"`

**Formato de `every`** (omítelo para una entrada puntual):

- `"idle"`: se dispara en cada paso a inactividad (con `when="idle"` u omitido)
- La misma sintaxis que el `when` relativo sin el prefijo `in`: `"10m"`, `"1h"`, `"1h30m"`
- Pasa `"none"` (u `"off"`) en `edit` para borrar un intervalo existente

| Comando | Parámetros obligatorios | Descripción |
|---------|----------------|-------------|
| `add` | exactamente uno de `message` o `tool_call` | Programa un mensaje o llamada. `when` por defecto es `"idle"`. `description` y `every` opcionales. |
| `list` | -- | Muestra las entradas pendientes con sus cargas y cuenta atrás |
| `remove` | `id` | Cancela disparos futuros por ID, no el trabajo ya lanzado |
| `edit` | `id` | Actualiza `when`, `description` o `every`; aportar `message` o `tool_call` sustituye la carga entera (nunca fusiona argumentos). Aporta como mucho una carga. Cambia `when` para alternar entre la activación por tiempo y por inactividad sin cambiar el ID. |

- De un temporizador de un solo uso a la próxima inactividad — `/schedule edit <id> when="idle"`
- De un temporizador periódico a cada inicio de inactividad — `/schedule edit <id> when="idle" every="idle"`
- De cada inicio de inactividad a cada 10 minutos — `/schedule edit <id> when="in 10m" every="10m"`

Al cambiar de modo una entrada periódica, ajusta `every` al nuevo modo o usa `every="none"` para cancelar la repetición. Si el intervalo es incompatible, la entrada queda intacta.

Las entradas puntuales se disparan una vez y se quitan; las repetitivas (`every` definido) se reprograman solas tras cada disparo.
Las entradas idle se disparan solo cuando el bucle de respuesta está inactivo Y no hay ejecuciones de tap ni trabajos de shell desacoplados,
así que los mensajes no interrumpen trabajo en curso. Las programaciones se guardan en el registro de la sesión y se restauran al reanudarla;
no se disparan mientras el proceso está parado.

Las llamadas directas deben estar disponibles en la sesión tanto al programarlas como al dispararse. Programar no se salta los
permisos ni las salvaguardas normales: se aplican al disparar. Las llamadas usan el directorio de trabajo capturado al programar, y los
resultados y errores llegan a la bandeja de la sesión. Las programaciones están ligadas a la sesión, no son cron del sistema. Las llamadas repetitivas omiten
tics mientras la misma programación está ocupada en vez de solaparse o encolarse; una ejecución `tap` lanzada cuenta
como ocupada hasta que termina. Quitar una programación detiene solo los disparos futuros; usa `tap(action="stop", session="<run-id>")`
para cancelar una ejecución ya lanzada.

Para un temporizador repetitivo, aporta `when` y `every`; si das únicamente el intervalo de tiempo, se rechaza. Da a los mensajes repetitivos una condición
de parada. Llama a `schedule`:

```jsonl
{"command": "add", "when": "in 10m", "every": "10m", "message": "Check the deployment status. If complete, remove this schedule using its ID from schedule list."}
{"command": "list"}
```

Con `tap` activado, programa una ejecución de agente directamente con los argumentos normales de `tap` anidados en
`tool_call.arguments`: no hay campos de programación propios de tap:

```json
{"command":"add","when":"in 5m","tool_call":{"name":"tap","arguments":{"action":"run","prompt":"Review auth"}}}
```

Usa `message` cuando el agente padre deba interpretar la tarea con el contexto de la conversación antes de elegir herramientas.

### `monitor`: flujos de eventos de larga duración

La herramienta de orquestación `monitor` tiene las acciones `start`, `list` y `stop`. `start` requiere un `command` en línea y
acepta opcionalmente `description`, `working_directory`, `flush_interval_seconds`, `max_batch_bytes`, `timeout_ms` y
`persistent`. El comando se ejecuta una vez con `sh -c`; stdout llega a la bandeja de la sesión en lotes acotados y agrupados,
stderr es de diagnóstico y una salida inesperada se inyecta una vez. Los monitores pertenecen a la sesión, nunca se
reinician solos y se detienen con un `stop` explícito o al limpiar la sesión.

| Opción de monitor | Predeterminado | Rango aceptado / significado |
|----------------|---------|--------------------------|
| `flush_interval_seconds` | `30` | `5`–`3600` segundos entre entregas |
| `max_batch_bytes` | `65536` | `1024`–`1048576` bytes conservados por lote |
| `timeout_ms` | `600000` | `1000`–`86400000` ms de vida |
| `persistent` | `false` | Ignora el plazo hasta un stop o la limpieza de la sesión |

Un monitor vive por defecto 600000 ms. `persistent = true` quita ese plazo, pero la limpieza de la sesión sigue deteniéndolo.
Para un archivo de registro existente, llama a `monitor` (requiere `sh` y `tail`):

```jsonl
{"action": "start", "command": "tail -n 0 -f /tmp/service.log", "flush_interval_seconds": 30, "persistent": true}
{"action": "list"}
```

Usa el ID devuelto para detenerlo:

```json
{"action": "stop", "id": "monitor-id-from-list"}
```

```text
/status monitors
```

## Herramientas del servidor runtime

Usa estas herramientas para añadir servidores o activar habilidades y capacidades durante una sesión.

### `mcp`: gestión dinámica de servidores MCP

Gestiona servidores MCP en ejecución sin editar la configuración.

**Parámetros:**

| Parámetro | Tipo / requisito | Significado |
|-----------|--------------------|---------|
| `action` | string, obligatorio | `"list"`, `"add"`, `"enable"`, `"disable"`, `"remove"`, `"persist"`, `"unpersist"` |

| Acción | Descripción |
|--------|-------------|
| `list` | Muestra todos los servidores con estado e información de persistencia |
| `add` | Registra un servidor nuevo (aún no conecta) |
| `enable` | Conecta y activa las herramientas de un servidor registrado. Acepta un array `tools` opcional como filtro de esa activación (sustituye el filtro registrado; vacío u omitido = todas las que anuncie el servidor). En un servidor ya activado, las herramientas que coincidan de nuevo se añaden a las que ya expone. |
| `disable` | Desactiva las herramientas del servidor (la configuración queda) |
| `remove` | Lo da de baja por completo |
| `persist` | Guarda la configuración del servidor en el directorio de configuración. Si está activado, lo enlaza al rol actual; si está desactivado, vacía `auto_bind` (el archivo queda, pero no se autocarga). |
| `unpersist` | Borra el archivo de configuración guardado |

**Parámetros de add:**

| Parámetro | Tipo / requisito | Significado |
|-----------|--------------------|---------|
| `name` | string | Nombre único del servidor |
| `server_type` | string | `"stdio"` o `"http"` |
| `command` | string | Ejecutable (para stdio) |
| `args` | array | Argumentos (para stdio) |
| `url` | string | Endpoint (para http) |
| `timeout_seconds` | number | Tiempo de espera por operación; el progreso de la llamada reinicia este plazo de inactividad, que queda en pausa mientras respondes una pregunta del servidor (por defecto: 30) |
| `tools` | array | Filtro de herramientas (vacío = todas, admite comodines como `"github_*"`). También lo acepta `enable` como filtro de esa activación. |

Para un servidor MCP HTTP local que ya escucha en este endpoint, llama a `mcp` en secuencia:

```jsonl
{"action": "add", "name": "local_api", "server_type": "http", "url": "http://localhost:3000/mcp"}
{"action": "enable", "name": "local_api"}
{"action": "persist", "name": "local_api"}
{"action": "disable", "name": "local_api"}
{"action": "unpersist", "name": "local_api"}
{"action": "remove", "name": "local_api"}
```

### `skill`: gestión de habilidades de taps

Gestiona habilidades locales, de taps, de Agent Plugin y de MCP. El catálogo manual incluye habilidades de taps de todos los espacios de nombres de agentes instalados. Usa el `namespace/name` listado para una de otro espacio. Eso carga solo instrucciones: sin capacidades, recursos incluidos ni validadores. La activación automática y las precargas de arranque siguen limitadas a su propietario.

**Parámetros:**

| Parámetro | Tipo / requisito | Significado |
|-----------|--------------------|---------|
| `action` | string, obligatorio | `"list"`, `"use"`, `"forget"` |
| `name` | string | Nombre de habilidad sin prefijo, referencia de tap de otro espacio (`namespace/name`) o referencia de habilidad MCP cualificada por servidor (obligatorio en `use` y para olvidar una habilidad local o de tap) |
| `resource` | string | URI de archivo auxiliar para `use` de habilidad MCP |
| `manifest` | string | Identificador de manifiesto devuelto por `use` de habilidad MCP, obligatorio para archivos auxiliares |
| `pattern` | string | Filtro por subcadena (para `list`) |
| `offset` | integer | Desplazamiento de paginación (por defecto: 0) |
| `limit` | integer | Máximo de resultados (por defecto: 20) |

Llama a `skill` para listar, activar y olvidar una habilidad instalada. Desde fuera de `developer`, por ejemplo:

```jsonl
{"action": "list", "pattern": "spec-authoring"}
{"action": "use", "name": "developer/spec-authoring"}
{"action": "forget", "name": "developer/spec-authoring"}
```

Activar inyecta instrucciones; olvidar quita la entrada activa y deja que la siguiente compresión automática limpie su
contenido antiguo.

En Skills over MCP (SEP-2640), `list` incluye habilidades de los servidores conectados y activados en la sesión. Pasa la
referencia cualificada por servidor, por ejemplo `docs:skill://release/SKILL.md`, a `use`. Octomind pide al usuario que apruebe
la habilidad y devuelve sus instrucciones verificadas como salida de herramienta. Para leer un archivo auxiliar, llama a `use` con el mismo
`name`, la URI del archivo como `resource` y el identificador `manifest` devuelto. Las habilidades MCP requieren un manifiesto estático y
una sesión que pueda responder elicitaciones. Se aplican los permisos de herramientas existentes de la sesión.

**Recursos de habilidades:** las habilidades pueden incluir subdirectorios `scripts/`, `references/` y `assets/`. Al activarse, se ofrece un
catálogo de recursos con rutas absolutas en las activaciones locales y del espacio propietario.

> **Nota:** el comando `/skill` y las precargas al arrancar cargan habilidades sin que el modelo llame a una herramienta.

Para forzar la carga de una habilidad instalada al arrancar la sesión, usa su nombre exacto:

```bash
OCTOMIND_SKILLS=code-review octomind run
```

Sustituye `code-review` por un nombre instalado; varios nombres van separados por comas.

### `capability`: descubrir y activar paquetes de dominio

Activa paquetes de servidores MCP («capacidades») bajo demanda. Las capacidades son grupos definidos en TOML de servidores MCP y filtros
de herramientas distribuidos por taps (`<tap>/capabilities/<name>/<provider>.toml`).

**Parámetros:**

| Parámetro | Tipo / requisito | Significado |
|-----------|--------------------|---------|
| `action` | string, obligatorio | `"list"`, `"discover"`, `"enable"`, `"disable"` |
| `name` | string | Nombre de la capacidad (obligatorio en `enable` y `disable`) |
| `intent` | string | Intención en texto libre para `discover` (p. ej. `"I need to query a database"`) |

| Acción | Descripción |
|--------|-------------|
| `list` | Muestra cada capacidad instalada con marca de activa |
| `discover` | Búsqueda semántica por intención: capacidades con coseno superior a 0.2, las 5 primeras |
| `enable` | Registra y conecta los servidores MCP de una capacidad (filtrada por dominio; ver abajo) |
| `disable` | Desconecta las herramientas de una capacidad (tiene en cuenta el recuento de referencias; ver abajo) |

Usa un nombre instalado que devuelva `list` en lugar de `database-postgres`:

```jsonl
{"action": "list"}
{"action": "discover", "intent": "I need to query a Postgres database"}
{"action": "enable", "name": "database-postgres"}
{"action": "disable", "name": "database-postgres"}
```

**`discover` requiere el modelo de embeddings.** El descubrimiento semántico codifica tu intención con el modelo de embeddings local
(muvon/octomind-embed). Si aún no está inicializado, `discover` devuelve un error en vez de degradarse: espera un
momento tras arrancar y reintenta. Los resultados se filtran a coseno > 0.2 y se limitan a los 5 primeros.

**`enable` se filtra por dominio.** Una capacidad cuyo manifiesto la liga a dominios concretos solo puede activarse cuando el
dominio actual de la sesión coincide; activar una ligada a otros dominios se rechaza con un error. Las capacidades sin lista
`domains` son universales y se activan en cualquier sitio.

**`disable` tiene en cuenta el recuento de referencias.** Cuando varias capacidades activas (o la configuración estática de un rol) referencian el mismo
servidor MCP subyacente, desactivar una solo quita las herramientas de *esa* capacidad: el servidor sigue corriendo para los
demás consumidores. El proceso del servidor solo se cierra del todo cuando era la última referencia y ninguna configuración de rol estática
lo posee.

**Activación automática.** Las capacidades también se autoactivan antes de cada llamada a la API cuando el mensaje del usuario coincide con fuerza
con los disparadores escritos de una capacidad (coincidencia semántica con embedding local, sin LLM en el bucle). La activación usa un
umbral de similitud de 0.68 con un margen de abstención por empate de 0.05 y considera las 3 puntuaciones de disparador más altas; el conjunto activo
se acota con desalojo LRU (tope blando de 4) solo cuando `mcp.code_mode = false`. Consulta [Eficiencia de
tokens](16-token-efficiency.es.md#activación-automática-determinista) para el algoritmo completo. En modo código, cuando las herramientas de una capacidad
coincidente ya se pueden llamar en los servidores externos configurados del rol, el runtime omite la activación.
Llama a esas herramientas en un script; una marca de capacidad inactiva no significa que sus herramientas no estén disponibles.

**Forzado en el arranque.** Usa `OCTOMIND_CAPABILITIES` para activar a la fuerza al arrancar una lista de capacidades separadas por comas.
Cada valor debe ser el directorio o nombre exacto de la capacidad instalada; esta ruta no hace descubrimiento
semántico, expansión de alias ni coincidencia difusa. Las capacidades forzadas siguen sujetas a los filtros de dominio y entorno. Para una
capacidad instalada llamada `database-postgres`:

```bash
OCTOMIND_CAPABILITIES=database-postgres octomind run
```

## Llamar herramientas externas desde scripts (herramienta `code`)

En lugar de una llamada JSON por paso, el modelo puede escribir un script corto que llame las herramientas de tus servidores
MCP externos (`stdio` o `http`), incluidos los añadidos en ejecución con la herramienta `mcp` o una capacidad. La herramienta `code`
ejecuta el script y devuelve solo lo que este imprime o retorna. `code` forma parte del servidor integrado
`core`.

**Qué se envía al modelo.** Las herramientas integradas (`recall`, `tap`, `mcp`, ...) se envían como siempre, más `code`. Las externas no
se envían como definiciones. La descripción de `code` lista cada una en una línea: cómo llamarla,
`server.tool({arg: type, ...})` con los campos de objetos anidados y elementos de lista, y después las primeras frases
de su descripción. El texto también explica por qué un script debe reunir varias llamadas: cada llamada a `code` vuelve a
enviar la conversación. Dentro de un script, `help("server")` y
`help("server.tool")` imprimen bajo demanda las descripciones completas. Si no hay ninguna herramienta externa listada (ninguna conectada, o todas mantenidas
como definiciones), `code` no se envía.

Cuando la lista sería más larga de lo que puede ser un resultado de herramienta (`mcp_response_tokens_threshold`, 20,000 tokens por defecto),
no se envía con cada petición. La descripción de `code` nombra entonces cada servidor con su número de herramientas, y se envía
con ella una segunda herramienta integrada, `search_tools`. Dado lo que debe hacer una herramienta, en palabras del modelo o por nombre,
imprime las cinco que mejor coinciden, listas para llamar en el siguiente script; `help("server")` dentro de un script lista
también las de un servidor. La coincidencia fusiona dos clasificaciones con reciprocal rank fusion: BM25 sobre el servidor, nombre,
descripción y nombres de argumentos de cada herramienta, que encuentra las palabras exactas que escribe un modelo, y la similitud coseno de embeddings del
modelo local de octomind, que encuentra una herramienta descrita con otras palabras ("remove a file" para `delete_path`).
Solo se listan y buscan las herramientas propias del rol. Igual que `code`, `search_tools` acompaña al modo código conceda lo que
conceda el rol, y no se envía mientras la lista entera quepa.

Cada llamada a una herramienta listada pasa por un script. Un modelo puede aún escribir esa llamada como herramienta propia, por el
nombre listado (`server.tool`) o por el nombre de la herramienta; octomind la convierte en la llamada `code` que significa,
`return await server.tool({...})`, antes de mostrarla o ejecutarla. El texto que deletrea un número, un booleano, null, una lista o un
objeto se lee primero como lo tipa el esquema de la herramienta, porque el modelo escribió la llamada sin el esquema; la comprobación de tipos
responde lo que siga sin encajar. Una llamada que nombra un servidor en vez de una herramienta se convierte en `help("server")`, que lista
sus herramientas. La primera vez que se llama así a una herramienta, el modelo recibe además su descripción completa, y
de nuevo después de que una compactación la quite.

**Ejemplo.** Lee dos archivos en paralelo y sustituye un archivo de configuración con texto de varias líneas escrito en el script:

```ts
const [a, b] = await Promise.all([
  files.read({ path: "src/a.rs" }),
  files.read({ path: "src/b.rs" }),
]);
print(`a: ${a.split("\n").length} lines, b: ${b.split("\n").length} lines`);
await files.write({ path: "notes.txt", content: `first line
second line` });
```

El servidor `files` y sus herramientas representan lo que expongan tus servidores. La llamada `code` recibe un parámetro, `script`;
no hay un segundo parámetro para texto.

**Reglas de los scripts.**
- TypeScript; JavaScript simple es válido. `await` y `return` de nivel superior funcionan.
- Todo lo que el script necesita va escrito dentro. El texto largo o de varias líneas (contenido de archivos, parches) es un literal de plantilla,
  `` `...` ``, con la comilla invertida y `${` escapadas dentro, como en cualquier literal de TypeScript.
- `await server.tool({...})` se resuelve como la salida de texto de la herramienta. Una herramienta que declara un `outputSchema` MCP se resuelve en
  su resultado estructurado, tipado según ese esquema; la lista muestra el tipo tras `->`. Una herramienta fallida lanza un
  `Error`, igual que una que declara esquema de salida pero no devuelve resultado estructurado. Una llamada de ese tipo
  que su servidor aún ejecuta en segundo plano lanza un error que nombra el trabajo, ya que todavía no tiene valor (ver
  [Llamadas de larga duración](#llamadas-de-herramientas-de-larga-duración)). `help` lista los campos de un resultado cuyo esquema los describe.
- El valor de la última expresión, o de `return`, es el resultado. `print(...)` le añade líneas. El texto se muestra tal cual,
  y cualquier otro valor como JSON, con una excepción: una lista de textos donde al menos uno ocupe varias líneas (los archivos que leyó un
  `Promise.all`) se muestra texto a texto, cada uno bajo una línea que indica su lugar, como `── 2 of 5 ──`.
- `Promise.all` ejecuta llamadas a la vez. `sleep(ms)` espera.
- Sin imports, archivos, red ni acceso a procesos. Las herramientas son la única salida.
- Límites: 256 MB de memoria de script, 1 MB de texto impreso y devuelto, una hora en total. Se detiene un script que calcule durante
  10 segundos sin llamar una herramienta, dormir ni terminar.

**Comprobaciones previas.** El compilador de TypeScript (versión 6.0.3) comprueba los tipos del script en modo estricto. El
compilador va incrustado en el binario de Octomind y corre en un motor QuickJS embebido, así que no hace falta Node.js. Una herramienta desconocida,
un argumento erróneo o ausente, un `await` olvidado o un resultado de texto usado como lista rechazan el script entero y no se
llama ninguna herramienta. Justo antes de cada llamada, los argumentos se comprueban otra vez contra el esquema JSON de la herramienta. Esto detecta
valores tipados `any` y entero frente a número.

Cada llamada de un script pasa las mismas salvaguardas y la comprobación de plugin `tool.before` que una llamada directa; los scripts solo corren
dentro de una sesión, donde viven esas comprobaciones. Si un script falla a medias, el error dice qué llamadas se ejecutaron. Al plugin
se le muestra la conversación tal como estaba al empezar la ronda y marca cada llamada así con `script_call_id`, el id de la
llamada `code`. Las notas o cambios de plan que devuelva para esa llamada se aplican al terminar la ronda.

**Qué ve de un script el resto de la sesión.** El resultado de `code` guarda un registro de cada llamada del script: la
herramienta, sus argumentos, si falló o fue denegada y su salida. La salida de una lectura se conserva solo cuando el script
la imprimió, porque el modelo nunca vio el resto. Con ello:
- la terminal muestra una línea por llamada bajo la llamada `code` (`▸ server.tool(arguments) ✓`);
- la compactación trata un archivo que un script leyó e imprimió, o editó, como uno que el modelo leyó o editó directamente;
- el evento de plugin `tool.after` lista cada llamada bajo su llamada `code` en `script_calls`. Un plugin solo puede sustituir la
  salida de la llamada `code`: el script, no el modelo, leyó el resultado de cada llamada.

Los clientes WebSocket, JSONL y ACP reciben cada llamada según ocurre: una trama `tool_use` cuando el script la inicia y una
`tool_result` con la salida completa cuando termina, como una llamada directa. Su `tool_id` es `<code call id>:<n>`, con `n`
contando las llamadas en el orden en que el script las inició, para que un cliente las muestre bajo su llamada `code`.

Se informa al servidor de qué llamadas hace un script: octomind envía `script: true` en el contexto de sesión de esas llamadas
(`experimental.session` en las capacidades del cliente). El resultado va al script y el modelo solo ve
lo que este imprime. `octofs` lo usa: un archivo que un script consulta no cuenta como visto por el modelo, así que la
vista posterior del propio modelo es completa. Todo lo demás es igual para un script, incluidos los ids de línea que `octofs` pone en
líneas numeradas de la salida de shell (`grep -n`, `nl -ba`): un script que imprima esas líneas entrega al modelo ids con los que
puede editar.

**Desactivar el modo código (`code_mode`).** `[mcp] code_mode` (por defecto `true`) se aplica a todas las sesiones: la principal,
agentes, capas y flujos. Activado, toda herramienta externa se alcanza por scripts, y `code` está presente siempre que la
sesión tenga una herramienta externa, digan lo que digan los servidores y `allowed_tools` del rol; `allowed_tools` sigue decidiendo qué
herramientas externas muestra la lista. Si dos herramientas de un servidor chocan en el nombre de script, la segunda se numera
(`get_item_2`). Desactivado, cada herramienta se envía al modelo como definición simple y no existe la herramienta `code`.

```toml
[mcp]
code_mode = false
```

**Límites conocidos.**
- El primer script de un proceso espera cerca de un segundo mientras carga el compilador. La carga empieza en segundo plano en cuanto
  una petición ofrece la herramienta `code`.

El compilador incrustado se reconstruye con `assets/typescript/vendor.sh` (versión fijada, verificada por checksum), que escribe
los archivos junto a él.

## Llamadas de herramientas de larga duración

Una llamada a un servidor MCP, una herramienta del proyecto o `code` puede durar más de lo que su ronda debe esperar. `[mcp]`
`async_yield_seconds` (por defecto `0`, desactivado) es cuánto puede correr una llamada antes de que la ronda se responda sin ella. La
llamada no se reinicia ni se recorta: sigue donde estaba, como trabajo de la sesión (visible en `/status`,
detenible con `monitor` como cualquier trabajo), y su resultado llega al modelo cuando termina.

Los trabajos no tienen límite de tiempo. Mientras uno corre, el modelo recibe una breve comprobación de estado con la última salida hacia los 3, 9, 21
y 45 minutos, cada pausa el doble de larga, y decide si el trabajo sigue teniendo sentido. Los trabajos que tocan casi a la vez
comparten una comprobación.

La llamada conserva su lugar en el orden del turno a través del traspaso: una escritura posterior espera a una escritura traspasada y una
lectura no observa ninguna.

El traspaso es igual para todos los proveedores: solo cambia lo que se le dice al modelo sobre la llamada en curso. El
ajuste está desactivado por defecto; para activarlo:

```toml
[mcp]
# Hand a call off after 10 s (the shipped default is 0: off)
async_yield_seconds = 10
```

Un servidor también puede responder una llamada con una tarea (trabajo que él mantiene en marcha) en vez de un resultado. Esa
tarea corre como trabajo de la sesión igual, incluso con `async_yield_seconds` en `0`: el resultado de la llamada nombra el
trabajo y el resultado de la tarea llega al modelo cuando termina.

Lo que se le dice al modelo depende de su proveedor.

**Un modelo que acepta resultados de herramientas asíncronos de forma nativa.** Solo un proveedor que informe que el modelo es capaz en ese
endpoint (la API propia de Anthropic lo hace, a través de su Models API) se responde como define
[Make tool calls async](https://platform.claude.com/docs/en/agents-and-tools/tool-use/make-tool-calls-async) de Anthropic:

- El primer resultado de la llamada es corto y dice que sigue en marcha; se envía con `tool_result_status: "running"`.
  Una petición ofrece la herramienta `wait` solo si ofrece además herramientas y ninguna se llama ya `wait`: la
  API rechaza ambas a la vez, así que la herramienta `wait` de un servidor conserva el nombre.
- `wait` se retiene mientras corre una llamada, hasta que llegue un resultado, el usuario envíe un mensaje, se cancele el turno o
  pasen `timeout_seconds`, lo que ocurra primero. La retención nunca supera `[mcp] async_max_wait_seconds` (por defecto
  `600`). Una llamada `wait` que no esté sola en su respuesta, o que no encuentre nada en marcha, se responde al instante.
- Cuando la llamada termina, su resultado se envía como un segundo resultado de la misma llamada, con `completed` o `failed`. Su
  contenido es lo que devolvió la herramienta, limitado como cualquier resultado.

**Cualquier otro modelo** recibe un resultado normal que nombra el trabajo y dice que la salida llegará como el siguiente mensaje.
Así ocurre, como entrega del trabajo: una vez, como texto.

El traspaso cubre una llamada `code` como una unidad; octomind nunca traspasa las llamadas que el script hace dentro. Una tarea de
servidor devuelta a una de esas llamadas corre como trabajo de la sesión, como en una llamada directa: la llamada se resuelve en el texto que nombra
el trabajo, el script continúa y el resultado de la tarea llega al modelo cuando termina. El resultado de `code` nombra cada trabajo
que sus llamadas dejaron en marcha, haya impreso o no el script el aviso. Una herramienta que declara esquema de salida
no tiene entonces resultado estructurado, así que su llamada lanza un error.

## Herramientas externas de sistema de archivos

Octomind carga los esquemas de herramientas externas al conectar. Este repositorio no define los contratos de parámetros de
`octofs` ni de otros servidores complementarios; inspecciona tu servidor instalado antes de llamar sus herramientas:

```text
/mcp full
/status jobs
```

`/status jobs` muestra además los trabajos de shell desacoplados descubiertos por enlaces a recursos MCP. Consulta [Herramientas
locales](17-local-tools.es.md) si quieres exponer tus propios scripts de proyecto.

## Vigilancia del estado

Los servidores MCP se vigilan automáticamente:

- Comprobaciones de estado cada 120 segundos en servidores externos (HTTP y stdio)
- Los servidores integrados se consideran siempre sanos
- Solo se reinician solos los procesos locales reiniciables: los servidores stdio. Los endpoints HTTP se comprueban pero Octomind no puede
  reiniciarlos (la configuración HTTP no tiene comando de arranque).
- Tres fallos de reinicio consecutivos marcan un servidor como fallido; los intentos se separan con 30 segundos de enfriamiento
- El monitor deja en paz un estado terminal `Failed`; no lo vuelve a sondear ni reiniciar automáticamente
- Usa `/mcp health` para comprobar al momento los servidores externos del rol activo. No es de solo lectura: aplica las
  mismas reglas que el monitor en segundo plano, así que reinicia un servidor stdio muerto (sujeto al enfriamiento y
  límite de fallos de arriba), reconecta un HTTP sin conexión viva y omite los `Failed`

## Preguntas frecuentes

**¿Por qué falta una herramienta configurada?** Revisa el rol activo, la etiqueta `auto_bind` exacta, `server_refs` y los filtros de herramientas. Un
servidor instalado no está necesariamente activado. Ejecuta:

```text
/role
/mcp list
/mcp full
/mcp health
```

**¿Por qué falló el descubrimiento?** Espera a que se inicialice el modelo de embeddings local y reintenta `discover`; `list` no
necesita coincidencia semántica. Revisa las variables de entorno que falten si se rechaza la activación de una capacidad.

**¿Dónde están los servidores conservados?** En el subdirectorio `config/` del directorio de datos. En macOS/Linux la ruta predeterminada es
`~/.local/share/octomind/config/`; en Windows, `%LOCALAPPDATA%/octomind/config/`. `OCTOMIND_DATA_DIR` mueve
ese árbol de datos. En `auto_bind` importan los nombres de rol exactos.

## Referencia del código

- [Herramientas integradas y enrutado](../../src/mcp/tool_map.rs)
- [Configuración MCP y valores predeterminados](../../src/config/mcp.rs)
- [Herramientas de runtime](../../src/mcp/runtime/mod.rs)
- [Programaciones y monitores](../../src/mcp/orchestration/mod.rs)
- [Ciclo de vida de servidores externos](../../src/mcp/health_monitor.rs)
- [Llamadas de herramientas de larga duración](../../src/session/chat/response/async_calls.rs)

## Ver también

- [Referencia de configuración](../reference/03-config-reference.es.md)
- [Comandos de sesión](../reference/02-session-commands.es.md)
- [Sistema de taps](../integration/04-tap-system.es.md)
- [Herramientas locales](17-local-tools.es.md)
