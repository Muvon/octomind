# Referencia de comandos de sesión: comandos de barra dentro de la sesión

Maneja una sesión de CLI o crea un cliente ACP o WebSocket con esta referencia: cada comando de barra, sus argumentos y
salida, y las diferencias entre transportes.

## Primeros pasos

```bash
octomind run
```

Escribe un comando por entrada. La mayoría separa por espacios; `/schedule` admite además argumentos `key=value`
entre comillas. No pegues comentarios de shell tras los comandos de barra: pasan a ser argumentos.

```text
/help
/model
/role
/info
```

En la CLI interactiva, escribe `!` para ver la etiqueta **Shell** y las sugerencias. Sigue escribiendo y pulsa Enter para ejecutar exactamente tu comando, p. ej. `!git status`.
Tab abre el selector de autocompletado (Enter elige, Esc cierra). Las rutas se completan en local; los nombres de comandos salen del zsh local cuando está instalado, sin plugins del usuario.
La ejecución usa la herramienta MCP `shell` habilitada del rol, incluida una concedida por una capacidad. No hay ningún servidor fijado en el código y escribir `!` no concede permiso de shell.
El comando y el resultado quedan en el contexto de la sesión para la siguiente petición al modelo; Enter no pide al modelo que responda.
Como toda entrada sin sangrado, el comando se guarda en el historial de la CLI. Usa comandos no interactivos, no editores de terminal.
Pon un espacio delante para enviar un `!` literal como chat. El texto multilínea, las imágenes Markdown y Ctrl+G nunca ejecutan un comando.

## Resumen de comandos

| Comando | Propósito |
|---------|---------|
| `/?` | Alias de `/help` |
| `/help` | Muestra la ayuda de la terminal y los comandos `/run` propios |
| `/exit` (`/quit`) | Sale de la sesión |
| `/clear` | Limpia la pantalla de la terminal |
| `/list [PAGE]` | Lista las sesiones guardadas |
| `/new [TITLE]` | Empieza una sesión nueva con nombres unificados (título opcional) |
| `/rename [TITLE]` | Define o borra el título de la sesión actual |
| `/info` | Muestra estadísticas de la sesión (tokens, costo, caché, compresión) |
| `/status [agents [ID]\|monitors\|jobs]` | Muestra la actividad de procesos actual de la sesión |
| `/report` | Informe de uso detallado por petición |
| `/usage` | Muestra el uso, las cuotas y el saldo de la cuenta de Octomind |
| `/login` | Inicia sesión en una cuenta de Octomind |
| `/share` | Sube el registro de la sesión e imprime la URL de compartir devuelta |
| `/analyze` | Abre la sesión en el visor web en local, sin subirla |
| `/copy [SCOPE]` | Copia la última respuesta o un ámbito: `last`, `assistant`, `user`, `all` |
| `/model [MODEL]` | Muestra o cambia el modelo (ejecución + archivo de sesión) |
| `/role [ROLE]` | Muestra o cambia el rol |
| `/effort [LEVEL]` | Muestra o define el nivel de razonamiento (ejecución + archivo de sesión) |
| `/loglevel [LEVEL]` | Define el nivel de registro (solo en ejecución) |
| `/context [FILTER]` | Inspecciona el contexto de la conversación |
| `/reply [N\|WORDS]` | Empieza el siguiente prompt citando una respuesta anterior del asistente, para contestarla punto por punto |
| `/done [INSTRUCTIONS]` | Fuerza la compresión del contexto |
| `/image [PATH]` | Adjunta una imagen (desde ruta o portapapeles) |
| `/video [PATH]` | Adjunta un vídeo |
| `/mcp [ACTION]` | Inspecciona los servidores y herramientas MCP |
| `/run [COMMAND] [INPUT...]` | Ejecuta un comando propio de la configuración `[[commands]]` |
| `/prompt [NAME]` | Inyecta una plantilla de prompt de la configuración `[[prompts]]` |
| `/plan [show]` | Muestra el plan estructurado actual |
| `/skill [NAME\|PAGE\|PATTERN]` | Lista o activa habilidades |
| `/schedule [SUBCOMMAND]` | Programa un mensaje inyectado futuro o recurrente |
| `/workflow [NAME [INPUT...]]` | Lista flujos de taps, muestra la definición de uno (solo nombre) o ejecuta uno con el resto de la línea como entrada |

Los comandos que registra un [plugin](../usage/14-supervisor.es.md) (por ejemplo `/learning` de Besydr) se listan después de
esta tabla; ver [Comandos de plugins](#commands-from-plugins).

## Compatibilidad de transportes

Todos los comandos del resumen llegan al despachador compartido por entrada de CLI, prompts ACP o
`_octomind/command` y mensajes WebSocket `type: "command"`. La tabla de abajo lista las excepciones al comportamiento idéntico;
los demás comandos ejecutan su manejador compartido en el servidor y devuelven su salida tipada. La CLI renderiza esa
salida como texto de terminal. Los prompts ACP la envían como texto JSON en un mensaje de agente; las extensiones ACP devuelven `success`,
`output` y `error`. WebSocket devuelve `status.data` con `command_type`. Una salida atendida puede contener ella misma un error
o `success: false`; inspecciónala, no solo el sobre del transporte.

| Comandos | CLI | ACP | Comando WebSocket |
|---|---|---|---|
| `/exit`, `/quit` | Sale del bucle. | Texto de petición de salida / `{ "action": "exit" }`; la sesión sigue registrada. | Guarda y quita la sesión; la conexión sigue abierta. |
| `/new [TITLE]` | Reinicializa una sesión nueva. | Define un nombre nuevo y devuelve una petición de salida; usa la creación de sesión ACP para una conversación nueva. | Define un nombre nuevo, guarda y quita la sesión; crea otra para continuar. |
| `/clear` | El renderizador limpia la terminal. | Devuelve éxito; el cliente decide cómo limpiar la interfaz. | Devuelve éxito; el cliente decide cómo limpiar la interfaz. |
| `/copy`, `/image`, `/video` | Usan portapapeles y archivos locales. | Usan el portapapeles y archivos del host del agente, no los del cliente. | Usan el portapapeles y archivos del host del servidor, no los del navegador. |
| `/reply [N\|WORDS]` | Empieza el siguiente prompt con la cita. | Devuelve la cita como texto JSON / `output`. | Devuelve la cita en `status.data`. |
| `/done [INSTRUCTIONS]` | Comprime y procesa las instrucciones si las hay. | La ruta de prompt continúa las instrucciones; la extensión solo comprime y no devuelve salida. | Comprime, informa el estado y procesa los argumentos unidos como mensaje. |
| `/analyze` | Imprime la URL del puente en loopback. | La URL apunta al loopback del host del agente. | La URL apunta al loopback del host del servidor. |

El descubrimiento ACP anuncia exactamente los comandos que el despachador enruta (`build_available_commands()` se
comprueba contra `COMMANDS` en `acp/agent_tests.rs`), así que un cliente puede fiarse de la lista anunciada, incluidos
`/reply`, `/new`, `/rename`, `/status`, `/share`, `/analyze` y `/workflow`. Los comandos de los plugins conectados se
anuncian también, una vez que el plugin responde a su handshake.

Para una sesión existente con ID `demo`, estos son sobres de comando completos:

```json
{"jsonrpc":"2.0","id":1,"method":"_octomind/command","params":{"session_id":"demo","command":"/context","args":["tool"]}}
```

```json
{"type":"command","session_id":"demo","command":"context","args":["tool"]}
```

Sustituye `demo` por el ID que devolvió la creación de la sesión. ACP incluye la barra; WebSocket la añade. Consulta [Protocolo
ACP](../integration/02-acp-protocol.es.md) y [Servidor WebSocket](../integration/01-websocket-server.es.md) para la
conexión y la creación de sesiones.

## Configurar la sesión actual

### `/model [MODEL]`

Muestra o cambia el modelo actual. Sin argumento muestra el actual. Con argumento cambia al modelo indicado en
formato `provider:model`. El cambio se aplica **en ejecución y se guarda en el archivo de sesión**; no modifica tu configuración
global.

```text
/model openai:gpt-5.6-sol
/model anthropic:claude-sonnet-4-6
/model octohub:auto
```

### `/role [ROLE]`

Muestra o cambia el rol actual. Sin argumento muestra el actual.

El argumento es:

- un **nombre de rol** definido en `[[roles]]` de tu configuración (se valida antes; un nombre desconocido se rechaza con `Invalid role`), o
- un **nombre de agente de tap** (p. ej. `developer`), que resuelve el manifiesto, los marcadores INPUT/ENV y los scripts de dependencias. Un rol de tu configuración con el mismo nombre gana.

Si tiene éxito, la sesión se guarda; si falla, se restauran el rol anterior y todo el perfil de modelo resuelto.

```text
/role developer
/role assistant
```

> La configuración predeterminada incluye los roles `task_refiner`, `task_researcher` y `reduce`. `developer` y `assistant` de arriba son agentes de tap.

### `/effort [LEVEL]`

Muestra o cambia el nivel de razonamiento. Sin argumento muestra el actual. Con argumento define el nivel
en: `low`, `medium`, `high`, `xhigh`, `max`. El cambio se **guarda en el archivo de sesión** (no en la configuración global) y
los modelos sin razonamiento lo ignoran.

```text
/effort high
/effort max
```

### `/loglevel [LEVEL]`

Sin argumento muestra el nivel actual y las opciones válidas. Con argumento cambia el nivel. Opciones: `none`,
`info`, `debug`. Es **solo de ejecución**: nunca se escribe en disco.

```text
/loglevel debug
```

La salida de depuración favorece un evento compacto por respuesta del proveedor, actualización de uso y despacho de herramienta. Los parámetros de herramientas se
serializan en una línea y se limitan a 200 tokens; no se imprimen las transiciones de animación ni las respuestas crudas completas del proveedor.

## Gestión de sesiones

### `/help`

Muestra los 30 comandos integrados con descripciones, los comandos `/run` propios y los de los plugins conectados en su propia
sección `plugin`.

```text
/help
```

### `/exit` / `/quit`

Sale de la sesión actual. `/quit` es un alias de `/exit`.

```text
/quit
```

### `/list [PAGE]`

Lista nombres, títulos, fechas de creación, modelos, totales de tokens, costos y marcas de sesión actual de las sesiones guardadas. Las páginas
tienen 15 sesiones; por defecto la 1. Una página cero, inválida o fuera de rango devuelve un error.

```text
/list 1
```

### `/new [TITLE]`

- `/new` (sin argumento) crea una sesión **nueva** con un nombre generado en el mismo formato que `octomind run`: `YYMMDD-basename-HHMM-sessionN`.
- `/new <title...>` crea una sesión nueva y le pone el título dado (como `/rename`). El título puede tener espacios (se unen todos los argumentos).

Este comando **no** muestra información de la sesión actual; usa [`/info`](#info) para eso.

```text
/new Authentication review
```

### `/rename [TITLE]`

Define el título visible de la sesión actual. Los argumentos se unen con espacios. `/rename` sin título lo borra;
el nombre de la sesión y el archivo de registro no cambian.

```text
/rename Authentication review
/rename
```

### `/clear`

Limpia la pantalla de la terminal.

```text
/clear
```

## Información y monitorización

### `/status [agents [ID]|monitors|jobs]`

La única superficie de actividad de procesos de la sesión actual. Los antiguos comandos `/agents` y `/monitor` se han
eliminado.

| Uso | Descripción |
|-------|-------------|
| `/status` | Vista concisa solo de lo activo: agentes, trabajos MCP en segundo plano y monitores de comandos |
| `/status agents` | Vista completa de agentes: lo que corre más las ejecuciones de tap guardadas completadas, fallidas, canceladas y sin adjuntar; conserva modelo, tokens, caché y costo cuando existen |
| `/status agents <id>` | Ficha detallada de una ejecución de tap |
| `/status monitors` | Configuración completa y tiempo transcurrido de los monitores de comandos activos |
| `/status jobs` | Estado en vivo completo y salida acotada de los trabajos MCP respaldados por recursos |

Las ejecuciones de tap llevan contabilidad de uso en vivo o persistida. `jobs` es genérico para los servidores MCP: una
herramienta debe devolver un `ResourceLink` estándar desde un servidor que anuncie la capacidad estándar `resources.subscribe`,
porque solo ese servidor puede avisar de que un trabajo terminó. Los enlaces de otros servidores son referencias simples y
no se rastrean. Octomind conserva el servidor de origen y trata la URI como opaca. La vista completa de trabajos hace una
llamada `resources/read` acotada por recurso activo. La finalización sigue siendo por eventos mediante `resources/updated` y se
inyecta automáticamente.

Todo el estado es local al proceso y con ámbito de sesión. Un proceso reanudado no puede volver a adjuntarse al trabajo del proceso
anterior.

```text
/status
/status agents
/status monitors
/status jobs
```

### `/info`

Muestra estadísticas completas de la sesión:

- Uso de tokens (entrada, salida, en caché, razonamiento)
- Costo total y del modelo principal, registrados por separado y conservados al reanudar
- Lo que usó la sesión en las últimas 24 horas, los últimos 7 días y el mes natural actual (hora local): costo total y
  del modelo principal y sus tokens, leídos de las instantáneas de uso del registro de la sesión. La terminal muestra
  costo y tokens de entrada, salida y lectura de caché. Los demás clientes reciben `usage_windows` con `last_24h`, `last_7d` y
  `this_month`, cada uno con `cost` y `main_cost` en dólares (`main_cost` es `null` cuando se desconoce) e
  `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`
- Historial guardado de agentes de tap y uso indicado; las ejecuciones históricas sin manejador vivo aparecen como sin adjuntar
- Ahorro por caché (tokens y estimación contable)
- Estadísticas de compresión (si hubo compresión)
- Un bloque por plugin conectado, con las filas de etiqueta y valor que informa. Besydr muestra ahí sus comprobaciones, lecciones
  y costo; consulta [la documentación de Besydr](https://besydr.com/docs).
- Un bloque `supervisor` con el desglose de costo propio del plugin, cuando alguno informa uno
- Información del modelo

```text
/info
```

Las sesiones antiguas que nunca registraron un costo separado del modelo principal lo muestran como desconocido.
Los recibos estructurados de tap recuperan los ID de ejecuciones históricas incluso tras comprimir el contexto;
los archivos de sesión hijos disponibles aportan su uso. Cargar o ver el historial de agentes
no vuelve a sumar su costo al total de la sesión.

### `/report`

Genera un informe de uso de la sesión con desglose por petición: costo, llamadas de herramientas, tiempo de tarea, IA y herramientas, y el
tiempo humano estimado (`human`) y la energía (`DHE`) que te costó cada petición. Una fila en la que se aprobó un diff grande más rápido
de lo que se puede leer se marca `⚠ rubber-stamp`. La línea de resumen muestra las horas de parte, la energía frente al presupuesto diario de 4 DHE
y las señales de aviso.

`/report day`, `/report week` y `/report month` suman tiempo humano y energía de las sesiones de CLI interactiva desde la medianoche
local, el lunes o el día 1 del mes, con totales por proyecto. `day` lista cada sesión; `week` y `month` listan
cada día con sus proyectos, marcando los días que superan el presupuesto de energía. Las sesiones solapadas se reparten en lugar de contarse
dos veces. Añade `here` para contar solo el proyecto actual.

```text
/report
/report day
/report week here
/report month
```

Consulta [Tiempo humano y energía](../usage/05-sessions.es.md#human-time-and-energy) para saber cómo funciona la estimación y cómo
calibrarla.

### `/usage`

Muestra las ventanas de gasto, el almacenamiento y el uso de red de la cuenta de Octomind con sesión iniciada. Es información de la cuenta;
`/info` es la contabilidad local de la sesión actual. Sin sesión iniciada, el comando devuelve un estado normal sin sesión
en lugar de fallar.

```text
/usage
```

### `/login`

Inicia el flujo de acceso de Octomind confirmado en el navegador. En clientes de tipo ACP devuelve al instante la URL de verificación y el
código mientras sondea en segundo plano; un proceso ya autenticado informa la cuenta sin iniciar otro
flujo. Al completarse actualiza la credencial OctoHub guardada que usa `octohub:auto`.

```text
/login
```

### `/share`

Sube el registro JSONL de la sesión actual al endpoint de compartir e imprime la URL devuelta que apunta al visor web
(`octomind.run/r/<id>`). El contenido subido es el registro JSONL guardado, incluidos mensajes, actividad de herramientas y
contabilidad.

La CLI **no** abre la URL automáticamente: hacer clic es decisión tuya.

```text
/share
```

La salida contiene la `url` devuelta por el servidor y el `id` de compartir; los asigna el servicio de compartir.

Anulaciones por entorno:

- `OCTOMIND_SHARE_URL`: dirige `/share` y `/analyze` a otro host (por defecto `https://octomind.run`). Úsalo solo para apuntar a una instancia autoalojada o a un servidor de desarrollo local.

### `/analyze`

Abre la sesión actual en el visor web **sin subir nada**. Se enlaza un pequeño servidor HTTP a `127.0.0.1` en
un puerto aleatorio; la URL impresa apunta a `octomind.run/analyze?b=127.0.0.1:<port>&t=<token>` para que el navegador obtenga el
JSONL directamente de tu máquina.

El puente:

- escucha solo en loopback: inalcanzable desde otras máquinas,
- protege las peticiones de datos de sesión con un token de 24 caracteres por invocación (reutilizable mientras el puente viva) enviado en la cabecera `X-Bridge-Token`,
- aborta el puente anterior cuando se vuelve a invocar `/analyze` (puerto y token nuevos cada vez),
- se cierra con el proceso `octomind`: no hay estado persistente ni subida.

```text
/analyze
```

La salida incluye la `url` del visor, el `port` aleatorio de loopback y un token en la salida estructurada. Abre la URL impresa en
la misma máquina que Octomind.

Usa `/analyze` para revisar de forma efímera y privada una sesión en curso; usa `/share` cuando quieras un enlace para enviar a
otra persona.

## Gestión del contexto

### `/context [FILTER]`

Ve el contexto de la sesión (historial de mensajes). Filtros:

- `all`: muestra todos los mensajes
- `assistant`: solo mensajes del asistente
- `user`: solo mensajes del usuario
- `tool`: solo mensajes con rol `tool`; los mensajes del asistente con llamadas de herramientas requieren `assistant` o `all`
- `large`: solo mensajes cuyo contenido supere 1000 bytes

Un valor de filtro no reconocido devuelve un error que lista los válidos.

```text
/context
/context tool
/context large
```

### `/reply [N|WORDS]`

Cita una respuesta anterior del asistente para contestarla punto por punto. Una respuesta es cualquier mensaje no vacío del asistente,
incluida la prosa de un mensaje que además llamó herramientas; nunca se citan llamadas ni salidas de herramientas. Las respuestas se
numeran de la más nueva a la más antigua:

| Forma | Cita |
|------|--------|
| `/reply` | La última respuesta (por defecto) |
| `/reply N` | La N-ésima más reciente; `1` es la última |
| `/reply WORDS` | La última que contenga todas las palabras, en cualquier caja y orden |

La CLI empieza el siguiente prompt con la respuesta como cita markdown (`> ` delante de cada línea, un `>` solo en las líneas
vacías) y una línea en blanco debajo. Borra las líneas citadas que no necesites, escribe tu respuesta debajo y pulsa Enter;
Ctrl+C descarta el borrador. Un número desconocido, o palabras que ninguna respuesta contenga, devuelven un error. Los demás clientes reciben
`command_type: "reply"` con `number`, `timestamp` (segundos Unix), `lines` y el texto `quote`; no se rellena nada
por ellos.

Elegir en la CLI:

- Pulsa Tab después de `/reply ` para un menú de respuestas, de la más nueva a la más antigua. Cada fila resume la respuesta: cuándo se envió, su
  longitud y su prosa inicial en una línea, por ejemplo `4m ago    14 lines  You're right — I can launch…`. Las palabras
  escritas filtran por contenido y los dígitos por número de respuesta. Al elegir una fila queda `/reply N` en el prompt; pulsa Enter
  para citarla.
- Escribe `>` al principio de cualquier línea del prompt para citar líneas sueltas. Un menú lista las líneas distintas de todas
  las respuestas, de la más nueva a la más antigua, cada una precedida de la antigüedad de su respuesta; las palabras escritas lo acotan y se muestran las primeras 50 coincidencias. Se omiten las líneas
  en blanco y las de delimitadores de código. Elegir una línea inserta `> line` y pasa a una línea nueva, así que otro `>`
  cita la siguiente. Un `>` escrito a mitad de línea, como en `->` o `a > b`, queda como texto normal.
- Mientras un menú tiene coincidencias, Enter toma la entrada resaltada. Esc cierra el menú.

Las líneas citadas aparecen atenuadas en el prompt y en el mensaje enviado.

```text
/reply
/reply 3
/reply parser fix
```

### `/done [INSTRUCTIONS]`

Fuerza la compresión del contexto de la conversación **saltándose todas las protecciones automáticas de umbral, enfriamiento y costo** y avisa a
los plugins conectados de que la sesión empieza de nuevo. Úsalo para recuperar contexto a mano tras terminar una unidad de trabajo.

- La compresión forzada no conserva ninguna habilidad inyectada, incluidas las cargadas por entorno.
- Antes de plegar nada, octomind envía un aviso a los plugins conectados; tras un plegado correcto reinicia la sesión del plugin. Octomind ya no extrae lecciones por sí mismo; consulta [Aprendizaje](../usage/13-learning.es.md).
- **No** toca el plan activo ni hace commit automático.

```text
/done
/done Now review the error handling.
```

## Medios

### `/image [PATH]`

Adjunta una imagen para que la analice la IA. Con ruta, adjunta ese archivo; sin ruta, adjunta una imagen
del portapapeles (no hace nada si no hay imagen). Requiere un modelo con visión.

```text
/image screenshot.png
/image /path/to/diagram.jpg
/image
```

### `/video [PATH]`

Adjunta un vídeo para que lo analice la IA. Requiere un modelo que admita vídeo. Sin ruta, devuelve un estado sin adjuntar tras
comprobar la compatibilidad del modelo. Ambos comandos de medios informan el estado del adjunto, la ruta y cualquier error; el adjunto se envía con
tu siguiente mensaje.

```text
/video demo.mp4
```

### `/copy [SCOPE]`

Copia texto de la sesión al portapapeles. Sin argumento copia literalmente la última respuesta del asistente. Un ámbito elige
más parte de la sesión y la renderiza como bloques markdown etiquetados en orden de sesión:

| Ámbito | Copia |
|-------|--------|
| `last` | La última respuesta del asistente (por defecto) |
| `assistant` | Todos los mensajes del asistente |
| `user` | Todos los mensajes del usuario |
| `all` | Mensajes de usuario y asistente, intercalados |

Nunca se copian llamadas ni resultados de herramientas ni inyecciones gestionadas por el sistema. Devuelve éxito y longitud en bytes, o
`copied: false` cuando el ámbito no selecciona nada o el portapapeles del host no está disponible. Un ámbito desconocido devuelve un error
con los válidos.

```text
/copy
/copy all
```

## MCP y herramientas

### `/mcp [ACTION]`

Inspecciona los servidores MCP y sus herramientas. El comando de sesión `/mcp` no puede añadir, activar, desactivar ni quitar servidores; tiene exactamente estos seis subcomandos:

| Acción | Descripción |
|--------|-------------|
| `/mcp` o `/mcp info` | Por defecto: estado de servidores y herramientas con descripciones breves |
| `/mcp list` | Nombres de herramientas agrupados por servidor |
| `/mcp full` | Detalle completo de herramientas, con parámetros |
| `/mcp health` | Comprueba ahora cada servidor externo del rol activo. Reinicia un servidor stdio muerto y reconecta un servidor HTTP sin conexión viva, con el mismo enfriamiento y límite de fallos que el monitor en segundo plano |
| `/mcp dump` | Vuelca todas las herramientas con nombre, descripción y esquemas de parámetros |
| `/mcp validate` | Valida los esquemas de parámetros de las herramientas |

Cualquier otro subcomando devuelve `Invalid MCP subcommand`.

> La gestión de servidores en ejecución (añadir, activar, desactivar o quitar) la hace la **herramienta MCP** `mcp` (que puede llamar el modelo), no este comando de barra.

```text
/mcp full
/mcp health
/mcp validate
```

## Comandos

### `/run [COMMAND] [INPUT...]`

Ejecuta un comando propio definido en la sección `[[commands]]`. Sin argumento, lista los disponibles para el
rol actual. El texto final opcional es la entrada; si no, usa el último mensaje de tarea real del usuario. Devuelve el
nombre del comando, el estado de ejecución y el resultado.

Antes de ejecutar, `/run` hace las comprobaciones de gasto de sesión y de petición. En una sesión interactiva, el límite de sesión puede preguntar
si continuar; una comprobación rechazada, el límite de petición superado o un error en la comprobación impiden la ejecución.

```text
/run reduce
/run reduce Summarize the current implementation decisions
```

> Los **flujos de trabajo de varios pasos** están disponibles desde el shell con `octomind workflow <file.toml>` y dentro de una sesión con `/workflow <name> <input>` para flujos de taps. Consulta [Flujos de trabajo](../usage/09-workflows.es.md) para ambos puntos de entrada.

### `/prompt [NAME]`

Inyecta en la bandeja de la sesión una plantilla de prompt definida en la sección `[[prompts]]`; se entrega
**literalmente** como mensaje de usuario en la siguiente vuelta del bucle. Sin argumento, lista los prompts disponibles. Hoy no
hay sustitución de variables de plantilla.

```text
/prompt review
/prompt explain
```

### `/plan [ACTION]`

Muestra el plan de tareas estructurado que gestiona el runtime.

| Uso | Descripción |
|-------|-------------|
| `/plan` o `/plan show` | Muestra el plan actual con el progreso y el conocimiento crítico retenido por la compresión |

**Nota**: `/plan` solo muestra. El modelo no tiene herramienta de plan. Un plan existe solo cuando un plugin lo crea, avanza,
revisa o termina; sin plugin, `/plan` informa de que no hay plan.

```text
/plan
```

### `/skill [NAME|PAGE|PATTERN [PAGE]]`

Explora a mano las habilidades de todos los agentes de tap instalados. Activa una habilidad de tap de otro espacio de nombres con su
`namespace/name` listado; esto carga solo instrucciones. La activación automática y las precargas de arranque se quedan
en su ámbito propietario. Consulta [Habilidades](../usage/15-skills.es.md).

| Uso | Descripción |
|-------|-------------|
| `/skill` | Lista todas las habilidades (primero las activas, luego alfabético), 15 por página |
| `/skill <name>` | Activa o desactiva una habilidad por su nombre listado. Uno desconocido devuelve `Skill not found`. |
| `/skill <namespace>/<name>` | Activa una habilidad de tap de otro espacio de nombres en modo solo instrucciones. |
| `/skill <page>` | Muestra la página N de la lista |
| `/skill *pattern*` | Filtra habilidades por patrón glob |
| `/skill *pattern* <page>` | Muestra la página N de la lista filtrada |

```text
/skill
/skill 1
/skill *review*
/skill *review* 2
```

Usa el nombre exacto listado para activarla, por ejemplo:

```text
/skill code-review
```

Este ejemplo requiere que `code-review` aparezca en tu lista de habilidades.

### `/schedule [SUBCOMMAND] [ARGS]`

Control directo de la herramienta MCP integrada `schedule`: programa un mensaje para inyectarlo como mensaje de usuario en un momento
futuro o en la siguiente inactividad. Las mismas operaciones que la herramienta MCP, pero desde la entrada del chat. Consulta [Tareas
programadas](../use-cases/07-scheduled-tasks.es.md) para el caso de uso más amplio.

| Uso | Descripción |
|-------|-------------|
| `/schedule` o `/schedule list` | Lista las entradas pendientes con ID, hora de disparo y cuenta atrás |
| `/schedule remove <id>` | Cancela una entrada programada (alias: `rm`, `delete`, `del`) |
| `/schedule add message="<text>"` | Programa una ejecución puntual en la siguiente inactividad (por defecto `when="idle"`) |
| `/schedule add when="<when>" message="<text>" [every="<interval>"] [description="<label>"]` | Programa una entrada nueva |
| `/schedule edit <id> [when="..."] [message="..."] [every="..."] [description="..."]` | Actualiza una entrada (usa `every="none"` para quitar una repetición) |
| `/schedule help` o `/schedule ?` | Muestra el uso |
| `/schedule message="Check progress"` | Forma abreviada de `add`; un `key=value` inicial implica añadir. |

Los elementos key=value aceptan comillas al estilo shell para valores de varias palabras: `when="in 1h 30m"`, `message='hello world'`.
Formatos de `when` admitidos: `idle` (se dispara en la siguiente inactividad: sin taps ni trabajos en segundo plano), `now` (inmediato),
relativo (`in 5m`, `in 1h30m`, `in 90s`), hora del día (`15:30`, `3:30pm`, `9am`; mañana si ya pasó) o absoluto
(`2030-03-30 15:30`). `every` admite `idle` (se dispara en cada inactividad) o la misma sintaxis de duración que el `when` relativo
(`10m`, `1h`, `1h30m`). Cuando se omiten `when` y `every` en `add`, `when` es `idle` por defecto.

Ejemplos:

```text
/schedule add message="summarize what we just did"
/schedule add when="idle" message="run lint and report results"
/schedule add every="idle" message="remind me to commit"
/schedule add when="now" message="say the date" every="5m"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup reminder" every="1h" description="daily"
/schedule edit abc12345 when="in 1h"
/schedule remove abc12345
```

Sustituye `abc12345` por un ID devuelto por `/schedule list`. La respuesta incluye un ID o mensaje de error para
cada operación; las entradas viven en el proceso y sesión actuales.

## Comandos de plugins

Un plugin puede registrar comandos de barra al conectarse. Aparecen en `/help` en una sección `plugin` y en la
lista de comandos que reciben los clientes ACP. Un comando de plugin con el mismo nombre que uno integrado pierde ante este. Octomind envía los argumentos
al plugin y muestra el texto que responde; lo que haga el comando es cosa del plugin.

Con el plugin Besydr predeterminado, `/learning` lista, muestra y borra las lecciones que Besydr ha guardado, y gestiona las
reglas y habilidades que generó (`/learning evolution`). Octomind ya no tiene un `/learning` integrado. Los
subcomandos y sus efectos los documenta Besydr: [Aprendizaje](https://besydr.com/docs/learning). Sin un
plugin conectado, el comando no existe.

Besydr registra además `/board`, que muestra los tableros compartidos del proyecto: `/board` lista los tableros,
`/board <board>` lista sus entradas (`page <n>` para las siguientes páginas) y `/board <board> <id>` imprime las entradas completas.

## Preguntas frecuentes

- **¿Por qué no existe `/learning`?** El comando lo aporta el plugin Besydr, así que solo existe mientras Besydr está
  conectado a la sesión. Consulta [Aprendizaje](../usage/13-learning.es.md).
- **¿Por qué todavía no se ha enviado el archivo multimedia?** Los adjuntos quedan en cola para el siguiente mensaje; envía texto después de adjuntar.
- **¿Por qué fallan copy o analyze en remoto?** El portapapeles y el loopback pertenecen al host de Octomind. Usa
  la interfaz de adjuntos y portapapeles de tu cliente, o `/share` cuando quieras subir el registro.
- **¿Por qué `/plan show` no cambia una tarea?** Los argumentos de plan se ignoran: el comando solo muestra el estado en ejecución.
- **¿Por qué Enter puso una línea de respuesta en lugar de mi texto con `>`?** Mientras el menú de `>` tiene coincidencias, Enter toma la
  línea resaltada. Pulsa Esc para cerrar el menú y entonces Enter envía el mensaje.
- **¿Por qué `/reply` no rellena la entrada de mi editor?** Solo se prerrellena el prompt de la CLI. Los clientes ACP y WebSocket reciben
  la cita como datos y deciden qué hacer con ella.

## Mapa del código

Inventario: [commands.rs](../../src/session/chat/commands.rs). Variantes de despacho y salida:
[commands/mod.rs](../../src/session/chat/session/commands/mod.rs); cada manejador está al lado. Adaptadores de
transporte: [main_loop.rs](../../src/session/chat/session/main_loop.rs), [acp/commands.rs](../../src/acp/commands.rs),
[acp/agent.rs](../../src/acp/agent.rs), [websocket/server.rs](../../src/websocket/server.rs).

## Ver también

- [Referencia de la CLI](01-cli-reference.es.md)
- [Referencia de configuración](03-config-reference.es.md)
- [Variables de entorno](04-environment-variables.es.md)
- [Guía de aprendizaje](../usage/13-learning.es.md)
