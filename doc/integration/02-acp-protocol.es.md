# Protocolo ACP: ejecuta Octomind como agente de Agent Client Protocol

El Agent Client Protocol (ACP) permite que Octomind funcione como subagente JSON-RPC sobre stdio para integrarse con editores y
delegar entre agentes.

En esta página, Octomind es el agente que ejecuta otro programa. Para la dirección contraria, en la que Octomind ejecuta Claude Code,
Codex y otros programas para tu app, consulta [Motores externos](06-outside-engines.es.md).

ACP ofrece:

- Comunicación JSON-RPC sobre stdio
- Ejecución de herramientas con resultados en streaming
- Compatibilidad con comandos de barra (conjunto anunciado) más un método programático de [comandos de extensión](#comandos-de-extensión)
- Inyección de servidores MCP desde el host (Stdio/HTTP)
- Gestión del ciclo de vida de las sesiones
- Informe de [costo y uso de tokens](#canal-lateral-de-costo-y-uso-de-tokens) fuera de banda mediante `_meta`

## Arrancar un agente ACP

```bash
octomind acp --name editor-session
```

| Opción | Descripción |
|------|-------------|
| `TAG` | Nombre de agente o de rol. Omítelo para `default` (valor de fábrica `assistant`). |
| `--readonly` | Ofrece y ejecuta solo herramientas cuya anotación MCP `readOnlyHint` sea verdadera; una herramienta sin ella cuenta como mutable. Una sesión de solo lectura no puede delegar. El modo se fija para la sesión y se restaura al reanudar. |
| `--name`, `-n` | Nombre de sesión preferido para el siguiente `new_session` |
| `--resume`, `-r` | Reanuda una sesión concreta por nombre en `new_session` |
| `--resume-recent` | Reanuda en `new_session` la sesión más reciente del directorio de trabajo |
| `--model`, `-m` | Sustituye el modelo en todas las sesiones |
| `--effort` | Sustituye el nivel de razonamiento en todas las sesiones: `none`, `low`, `medium`, `high`, `xhigh` o `max` |
| `--sandbox` | Restringe las escrituras en disco al directorio de trabajo actual y a unas pocas rutas más, como `~/.local/share`, `~/.npm` y las carpetas temporales |

El agente lee mensajes JSON-RPC por stdin y escribe las respuestas en stdout. El runtime ACP inicializado envía
los diagnósticos a archivos en el directorio de datos:

| Archivo | Contenido |
|------|----------|
| `acp-debug.log` | Salida de rastreo de la sesión ACP (controlada por `RUST_LOG` / `log_level` de la configuración) |
| `acp-errors.jsonl` | Destino de errores JSONL estructurado para analizar errores de protocolo por programa |
| `acp-init-errors.log` | Respaldo para fallos *antes* de que funcione el registro (inicialización del rastreo o del destino de errores). Se escribe directamente sin formato. |

El directorio de datos es `OCTOMIND_DATA_DIR`, o `~/.local/share/octomind` en macOS/Linux y `%LOCALAPPDATA%/octomind` en
Windows; los archivos anteriores viven en su directorio `logs/`. Reserva stdout exclusivamente para JSON-RPC. Captura stderr aparte,
porque los fallos de la CLI o del arranque pueden escribir ahí antes de que empiece el registro ACP.

```bash
RUST_LOG=debug octomind acp --name editor-session 2>acp-startup.log
```

En Unix, confirma que el proceso en ejecución es Octomind 0.80.2 o posterior; las versiones antiguas pueden terminar con SIGHUP.
Después envía `kill -HUP <pid>` al proceso ACP tras guardar la configuración. La conexión stdio sigue abierta y
el trabajo en curso continúa. Las sesiones nuevas y el siguiente turno usan los cambios aceptados. Una sesión existente recibe una actualización de
razonamiento del agente cuando aplica la [recarga](../usage/03-configuration.es.md#recargar-un-proceso-en-marcha-unix); revisa el registro ACP
por si hay recargas rechazadas.

> El servidor WebSocket y el agente ACP parten de los mismos eventos internos, así que las llamadas de herramientas llevan la
> misma información. ACP las envía como notificaciones `session/update`. Consulta [Servidor WebSocket](01-websocket-server.es.md) para los eventos.

Por ejemplo, reanuda una sesión con nombre y sustituye su modelo:

```bash
octomind acp assistant --resume editor-session --model octohub:auto
```

O reanuda la sesión más reciente del directorio que indique el host:

```bash
octomind acp --resume-recent --sandbox
```

## Inyección de servidores MCP

Los hosts pueden inyectar servidores MCP adicionales al crear una sesión (`session/new` o `session/load`). Los inyectados
quedan disponibles para esa sesión junto a los configurados, lo que permite a los editores aportar a la IA herramientas propias del proyecto (p. ej.
servidores de lenguaje o bases de datos del proyecto).

Semántica de la inyección:

- **Transportes**: se aceptan servidores `Stdio` y `HTTP` (tiempo de espera fijo de 30s, filtro de herramientas por servidor vacío; los filtros
  de herramientas del rol siguen aplicándose). `SSE` y los transportes desconocidos se omiten en silencio con una línea de registro.

- **Por sesión**: la inyección no cambia tu archivo de configuración ni la configuración base. Los procesos MCP y el registro
  de herramientas siguen compartidos dentro del proceso del agente, así que esto no separa credenciales ni procesos.

- **Sin duplicados por nombre**: no se vuelve a añadir un servidor cuyo nombre ya existe.
- **Campos ignorados**: el `env` de Stdio y los `headers` HTTP inyectados no se copian a la configuración de servidor de Octomind. Dispón las
  credenciales en el entorno del agente o en un servidor MCP configurado.

Para un servidor MCP HTTP existente que escucha en local, la carga de creación es:

```json
{"jsonrpc":"2.0","id":9,"method":"session/new","params":{"cwd":"/tmp","mcpServers":[{"type":"http","name":"project-tools","url":"http://127.0.0.1:9000/mcp","headers":[]}]}}
```

## Flujo del protocolo

Cada paso indica quién actúa: **(host)** = el editor o cliente padre, **(agent)** = Octomind.

1. **(host)** Arranca `octomind acp [TAG]` como subproceso.
2. **(host → agent)** `initialize`: el host envía sus capacidades; el agente responde con `ProtocolVersion::LATEST`, sus
  capacidades, su identidad y un marcador de extensión `octomind.dev` (ver [Capacidades del agente](#capacidades-del-agente)).

3. **(host → agent)** `authenticate`: solo hace falta cuando un prompt falla con `auth_required` (`-32000`), lo que pasa
  cuando el modelo de la sesión es `octohub:*`, `OCTOHUB_API_KEY` no está definida y `OCTOHUB_API_URL` no apunta a un
  hub autoalojado. Sin iniciar sesión, las sesiones se abren igual y los comandos de barra siguen funcionando; solo se rechazan
  los prompts que llegan a un modelo. `initialize` anuncia un método, `octomind-login`; `authenticate` con él abre el navegador para el
  flujo de dispositivo de `octomind login` y vuelve cuando se confirma el código. Los demás proveedores toman las credenciales del entorno
  o la configuración del agente.

4. **(host → agent)** Creación de sesión: `session/new` empieza una sesión nueva; `session/load` reanuda desde disco un id de sesión
  concreto. Consulta [detalles de creación de sesión](02-acp-protocol.es.md) para la diferencia de comportamiento.

5. **(host ↔ agent)** Intercambio de mensajes: el host envía `session/prompt`; el agente transmite las respuestas como notificaciones
  `session/update`.

6. **(agent → host)** Ejecución de herramientas: el agente anuncia las llamadas como actualizaciones `ToolCall` y transmite los resultados
  `ToolCallUpdate`.

7. **(host → agent)** Cancelación: el host envía `session/cancel`; el prompt en curso devuelve `StopReason::Cancelled`.
8. **(host)** Apagado: cierra stdin después de enviar tu última petición. El agente espera el trabajo en segundo plano finito y los
  turnos de bandeja resultantes antes de cerrar stdout y volver. Sigue leyendo stdout hasta EOF. No hay un RPC de apagado
  específico.

### Ejemplo de intercambio de mensajes

Usa este cliente en Python desde el directorio de tu proyecto. Arranca el agente, espera cada respuesta, imprime las actualizaciones y
usa el ID de sesión devuelto. Cada línea lleva un objeto JSON en UTF-8. Mantén stdin abierto hasta que lleguen las respuestas
pendientes.

```python
import json
import os
import subprocess

agent = subprocess.Popen(
    ["octomind", "acp", "--name", "editor-session"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8", bufsize=1,
)

def request(number, method, params):
    agent.stdin.write(json.dumps({
        "jsonrpc": "2.0", "id": number, "method": method, "params": params
    }) + "\n")
    agent.stdin.flush()
    for line in agent.stdout:
        message = json.loads(line)
        if message.get("id") == number:
            if "error" in message:
                raise RuntimeError(message["error"])
            return message["result"]
        print(json.dumps(message))
    raise RuntimeError("ACP closed before replying")

try:
    request(1, "initialize", {"protocolVersion": 1, "clientCapabilities": {}})
    session = request(2, "session/new", {"cwd": os.getcwd(), "mcpServers": []})
    session_id = session["sessionId"]
    print(request(3, "session/prompt", {
        "sessionId": session_id,
        "prompt": [{"type": "text", "text": "Explain src/main.rs"}],
    }))
finally:
    agent.stdin.close()
    for line in agent.stdout:
        print(line, end="")
    agent.wait()
```

En los ejemplos de carga siguientes, sustituye `editor-session` por el `sessionId` que devolvió la petición de creación de tu host.
Para reanudar esa sesión guardada, envía:

```json
{"jsonrpc":"2.0","id":4,"method":"session/load","params":{"sessionId":"editor-session","cwd":"/tmp","mcpServers":[]}}
```

Define `cwd` con el directorio absoluto del proyecto que quieres que use la sesión.

### Canal lateral de costo y uso de tokens

No se usa la variante estándar `UsageUpdate` de ACP. En su lugar, el uso de tokens y costo se entrega fuera de banda como una
notificación `SessionInfoUpdate` con un objeto `octomind.usage` en el `_meta` de la notificación:

```json
{"jsonrpc":"2.0","method":"session/update",
 "params":{"sessionId":"editor-session",
   "update":{"sessionUpdate":"session_info_update"},
   "_meta":{"octomind.usage":{
     "session_tokens": 12000,
     "session_cost": 0.0,
     "input_tokens": 9000,
     "output_tokens": 3000,
     "cache_read_tokens": 0,
     "cache_write_tokens": 0,
     "reasoning_tokens": 0,
     "unpriced": false
   }}}}
```

`session_cost` cuenta las solicitudes cuyo precio se conoce. El objeto lleva además `"unpriced": true` cuando no se conoce el precio de alguna
solicitud, para que un agente padre sepa que el importe está incompleto.

Tras un prompt de IA normal, el agente emite además metadatos de notificación:

```json
{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"editor-session","update":{"sessionUpdate":"session_info_update"},"_meta":{"octomind.verified":false,"octomind.pending_work":false}}}
```

`octomind.verified` es verdadero solo cuando un plugin informó de que el trabajo quedó verificado al final de su último turno; sin ningún
plugin es falso, y con plugins que no dieron veredicto se omite. No demuestra que se cumplieran todos los requisitos de la tarea. `octomind.pending_work` indica
trabajo asíncrono pendiente y aparece también en el `_meta` del resultado correcto del prompt; `end_turn` por sí solo no significa que
el trabajo en segundo plano haya terminado. El monitor de la bandeja emite también este campo tras vaciar su trabajo, así que un cliente que mantenga
la entrada abierta puede observar cuándo ese trabajo queda inactivo.

Los clientes que conservan el `_meta` de ACP pueden leer esta extensión; los que lo descartan siguen recibiendo las actualizaciones
normales de sesión, pero no estos datos de uso.

El objeto `_meta` `octomind.evolution` sigue definido para los cambios del ciclo de vida de comportamiento fundamentado, con campos de acción, id, nombre, tipo, estado y ámbito,
pero el código actual de octomind no produce estos eventos.

### Creación de sesión: `new_session` frente a `load_session`

Ambas llamadas ejecutan la sesión en modo de salida `websocket`, fusionan los servidores MCP que inyecte el cliente (ver [Inyección de
servidores MCP](#inyección-de-servidores-mcp)) y lanzan un [monitor de bandeja en segundo plano](#monitor-de-bandeja-en-segundo-plano). Se diferencian en
cómo eligen la sesión:

- **`session/new`** crea una sesión nueva y, en la **primera** llamada, consume las anulaciones de un solo uso de la CLI `--name` /
  `--resume` / `--resume-recent`. Tras esa primera llamada vuelven a sus valores predeterminados; las siguientes llamadas a `session/new`
  las ignoran.

- **`session/load`** siempre reanuda el id de sesión concreto que aporta el cliente, leído de disco. No toca
  las anulaciones de un solo uso.

El valor de `--model` se aplica a **todas** las sesiones creadas o cargadas durante la vida del agente.

### Contenido del prompt

Los bloques de contenido de `session/prompt` se asignan así:

- Los bloques de **texto** y el texto de recursos se unen con saltos de línea en su orden original.
- Los **recursos de texto incrustados** (incluidos los archivos mencionados con @ en el editor) se convierten en bloques delimitados etiquetados con su URI.
- Los **enlaces a recursos** con URI locales `file://` se leen como texto UTF-8 solo cuando su ruta canónica está dentro del
  directorio de trabajo de la sesión. Se rechazan el recorrido de rutas y los enlaces simbólicos fuera de él. Las URI no admitidas, los archivos
  inexistentes, los directorios y el UTF-8 inválido producen una nota breve en el prompt en lugar de descartarse en silencio.
- Los bloques de **imagen** se adjuntan todos como imágenes en base64 en línea (usando el `mimeType` de cada bloque).
- Los bloques de **recurso** con un recurso blob de tipo MIME `video/*` se adjuntan como vídeo (ACP no tiene bloque de vídeo
  nativo). Se conservan todos los vídeos, en orden. El audio y otros recursos blob se ignoran.

El texto incrustado y el enlazado comparten un presupuesto por prompt: `mcp_response_tokens_threshold`, el mismo tope de tokens que recibe
cada resultado de herramienta (por defecto `20000`; `0` lo desactiva). El texto que excede el presupuesto se corta con un aviso, y las lecturas de archivos se detienen en el
presupuesto restante. Los bloques de texto ordinarios y los adjuntos de medios no se truncan.

Para adjuntar una imagen o un vídeo locales, indenta este código dentro del bloque `try` del cliente en Python, antes de `finally`
(elige un modelo que admita la modalidad):

```python
import base64
from pathlib import Path

image_data = base64.b64encode(Path("screenshot.png").read_bytes()).decode("ascii")
print(request(6, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Describe this screenshot"},
        {"type": "image", "mimeType": "image/png", "data": image_data},
    ],
}))
video_data = base64.b64encode(Path("clip.mp4").read_bytes()).decode("ascii")
print(request(7, "session/prompt", {
    "sessionId": session_id,
    "prompt": [
        {"type": "text", "text": "Summarize this clip"},
        {"type": "resource", "resource": {
            "uri": "file:///tmp/clip.mp4", "mimeType": "video/mp4", "blob": video_data,
        }},
    ],
}))
```

Los prompts que solo tienen recursos se procesan con normalidad. Si el prompt no tiene contenido admitido, el agente devuelve de inmediato
`StopReason::EndTurn`.

## Casos de uso

### Integración con editores

Para las configuraciones de arranque en editores, consulta [Integración con editores](../usage/12-editor-integration.es.md).

> Nota de compatibilidad: el uso y los datos de extensión se entregan mediante el `_meta` de ACP. Los clientes que reenvían `_meta` los ven;
> los que lo eliminan siguen funcionando, pero no muestran esos campos.

### Delegación entre agentes

En una ejecución de tap, Octomind actúa como **cliente ACP**:

1. Fija el manifiesto seleccionado al nuevo ID de ejecución y arranca un agente ACP con ese enlace. Un rol de configuración local no puede sustituir el manifiesto seleccionado.
2. Envía `initialize` (con `protocolVersion: 1`); **no** llama a `authenticate`.
3. Envía `session/new` con una lista `mcpServers` vacía.
4. Envía `session/prompt` con la tarea como un único bloque de texto.
5. Acumula el texto de cada `agent_message_chunk` en el resultado y reenvía los eventos `session/update` intermedios
  (razonamiento, llamadas y resultados de herramientas) al destino de notificaciones del padre para que el usuario vea en vivo el progreso
  del subagente.

6. Espera el trabajo asíncrono pendiente cuando `octomind.pending_work` es verdadero y devuelve el texto acumulado (mostrando cualquier
  error de `session/prompt` en lugar de una cadena vacía).

`initialize` tiene un tiempo de espera de 30 segundos: un agente responde en cuanto conoce su rol. `session/new` no tiene un límite
fijo, porque arranca los servidores MCP del rol y cada uno tiene su propio `timeout_seconds`; la espera termina cuando el
agente responde, sale o se cancela la ejecución. Los binarios ACP propios deben responder a ambas peticiones antes de poder recibir
la tarea.

El agente de una ejecución de tap, y el de una entrada `[[commands]]` cuyo `command` es `octomind acp <role>`, se ejecuta dentro
del propio proceso de la sesión: en un hilo propio, con los mismos mensajes ACP enviados por una tubería en memoria en lugar de stdio.
No arranca ningún proceso y se reutilizan los servidores MCP que la sesión ya tiene en marcha. Aun así se arranca un proceso hijo cuando vería
algo que el proceso de la sesión no ve:

- el comando nombra otro programa, o un binario de octomind con otro nombre de archivo;
- el agente está en sandbox (`--sandbox`, o `sandbox = true` en su configuración) o se arranca con `--resume-recent`;
- su `workdir` no es el directorio en el que corre el proceso de la sesión, así que cargaría otro `.env`;
- su rol configura un servidor MCP que ya corre en el proceso de la sesión con el mismo nombre y otro
  comando, URL o entorno;
- ya se sirve otro agente en el proceso de la sesión con el mismo nombre de sesión.

Un agente servido así escribe su registro en `acp-debug.log`, como un proceso de agente, y nunca pregunta en la
terminal: un valor `{{INPUT:KEY}}` ausente hace fallar la ejecución nombrando la clave. Dos cosas difieren de un proceso hijo.
Un servidor MCP que arranca el agente sigue en marcha hasta que sale el proceso de la sesión, así que una ejecución posterior lo reutiliza. Y las compilaciones de
versión abortan ante un panic, así que un panic dentro del agente también termina el proceso de la sesión.

En las ejecuciones de agentes de tap, `tap(action="send", session="RUN_ID", prompt="...")` encola otro `session/prompt` ordinario
en la conexión hija existente. Los prompts se ejecutan en secuencia en la misma sesión hija. El padre mantiene la entrada abierta
mientras haya un prompt o trabajo en segundo plano activo, y después vacía los prompts aceptados antes de cerrar la entrada y devolver la
respuesta combinada. El resultado de `send` confirma que se encoló, no que terminó.

## Monitor de bandeja en segundo plano

Las sesiones ACP lanzan automáticamente una tarea en segundo plano que vigila las programaciones y la bandeja de la sesión para mensajes encolados
internamente, como trabajo programado, agentes en segundo plano, ejecuciones de tap, habilidades, monitores, trabajos desacoplados y avisos de salvaguardas.
ACP no arranca los escuchadores de `octomind send` ni de webhooks que usa `octomind run`. Cuando llega un mensaje:

1. El monitor adquiere la sesión (mediante un bloqueo de exclusión por sesión, así que nunca compite con un prompt de usuario concurrente).
2. Muestra el mensaje inyectado al cliente como un `UserMessageChunk` precedido de su etiqueta de origen, p. ej. `[schedule
  abc12345] run the test suite`.

3. Procesa el mensaje por toda la canalización de IA (llamadas de herramientas, streaming, etc.).
4. Transmite la respuesta de vuelta al cliente ACP.
5. Devuelve la sesión al grupo.

La ruta del prompt también muestra el trabajo de bandeja encolado como fragmentos de usuario etiquetados por origen antes del nuevo prompt.

El monitor no hace sondeo. Encola las programaciones vencidas y las de inactividad, y luego espera al siguiente temporizador de
programación o a un mensaje nuevo en la bandeja. Termina cuando se destruye la sesión.

## Elicitación MCP

Cuando un servidor MCP pide datos al usuario a mitad de una llamada de herramienta, Octomind lo reenvía al cliente como una petición
ACP `elicitation/create`, con ámbito de la sesión y de la llamada que la originó. Esto requiere que el cliente
anuncie `clientCapabilities.elicitation` en `initialize`: con la capacidad `form` se reenvían las peticiones de formulario;
las de URL necesitan además la capacidad `url`. Sin la capacidad, la elicitación se declina. La respuesta del cliente,
`accept` (con contenido), `decline` o `cancel`, vuelve al servidor MCP sin cambios.

## Comandos de extensión

Además de los comandos de barra enviados como prompts, un host puede invocar comandos de sesión por programa mediante el método de
extensión ACP `octomind/command`.

> El `_` inicial forma parte del nombre del método en el protocolo. El agente compara `_octomind/command`.

En el protocolo, incluye el guion bajo inicial y una barra inicial en el comando (a diferencia de los comandos WebSocket):

```json
{"jsonrpc":"2.0","id":8,"method":"_octomind/command","params":{"session_id":"editor-session","command":"/mcp","args":["list"]}}
```

**Petición** (`CommandRequest`):

| Campo | Tipo | Notas |
|-------|------|-------|
| `session_id` | string | Sesión en la que ejecutar el comando |
| `command` | string | Comando a ejecutar, p. ej. `/info` |
| `args` | string[] | Argumentos opcionales (por defecto `[]`) |

**Respuesta** (`CommandResponse`):

| Campo | Tipo | Notas |
|-------|------|-------|
| `success` | bool | Si el comando se ejecutó correctamente |
| `output` | JSON \| null | Salida estructurada del comando, si la hay |
| `error` | string \| null | Mensaje de error cuando `success` es falso |

Por ejemplo, un comando atendido puede devolver:

```json
{"jsonrpc":"2.0","id":8,"result":{"success":true,"output":null,"error":null}}
```

El resultado del comando se asigna a la respuesta así:

| Resultado del comando | Respuesta |
|----------------|----------|
| Atendido | `success: true`, `output: null`, `error: null` |
| Atendido con salida | `success: true`, `output` = el JSON del comando |
| Salir, o un cambio de sesión como `/new` | `success: true`, `output` = `{ "action": "exit" }` |
| Tratado como entrada de usuario (comando desconocido) | `success: false`, `error` = `"Unknown command: <command>"` |

`/done` por el método de extensión solo comprime: ignora los `args` finales. Envía `/done` en `session/prompt` cuando quieras
que se procesen las instrucciones finales. Los demás comandos de sesión, como `/status`, funcionan por cualquiera de los dos canales:

```json
{"jsonrpc":"2.0","id":10,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/status agents"}]}}
```

## Cancelación

Una notificación `session/cancel` le dice a la sesión indicada que detenga la operación en curso. El prompt pendiente devuelve
entonces `StopReason::Cancelled` en lugar de `StopReason::EndTurn`. El agente corre en un solo hilo, así que la parada solo tiene
efecto cuando la operación en curso vuelve a quedarse esperando (por ejemplo, a la red).

Envía la cancelación sin ID de petición JSON-RPC mientras corre un prompt:

```json
{"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":"editor-session"}}
```

Los prompts y los comandos de extensión de una misma sesión esperan en el mismo bloqueo de exclusión. La cancelación señala la operación
activa; los fallos de API pueden seguir devolviendo un error JSON-RPC en lugar de un resultado cancelado correcto.

## Preguntas frecuentes

| Síntoma | Qué comprobar |
|---------|---------------|
| El comando aparece en el editor pero ahí no hace nada | `/clear` y `/copy` actúan en la máquina del agente. `/new` solo informa de una petición de salida. |
| El host espera para siempre tras `/exit` | `/exit` solo informa de la intención; cierra el stdin del subproceso para terminar ACP. |
| El webhook no recibe peticiones | ACP no tiene la opción `--hook` ni arranca escuchador HTTP; usa el daemon de run. |
| No se encuentra el método de extensión | En el protocolo, usa `_octomind/command` y `/info` u otro comando con barra. |
| No hay datos de uso ni de verificación | Conserva `params._meta` en las notificaciones y `result._meta` en los resultados. |
| No hay respuesta de arranque | Revisa los tres archivos de registro anteriores y el stderr de arranque capturado. |

## Capacidades del agente

La respuesta `initialize` anuncia:

- **Versión del protocolo**: `ProtocolVersion::LATEST` (la más nueva que admite el crate `agent_client_protocol` incluido).

- **Identidad del agente**: `agentInfo` = `{ name: "octomind", version: <crate version> }`.
- **Gestión de sesiones**: `loadSession: true`: se admiten tanto `session/new` como `session/load` (reanudar por id de
  sesión).

- **Prompt**: `image: true` (imágenes en base64 en línea) y `embeddedContext: true` (recursos de texto incrustados y vídeo;
  ver [Contenido del prompt](#contenido-del-prompt)).

- **MCP**: `http: true`: se anuncia el transporte HTTP para que los clientes ofrezcan servidores MCP HTTP. SSE **no** se admite y
  esos servidores se omiten en silencio.

- **Cancelación**: se pueden cancelar los prompts en curso.
- **Comandos de extensión**: `_meta["octomind.dev"] = { commands: true }` indica que se admite el método de extensión
  `octomind/command` (ver [Comandos de extensión](#comandos-de-extensión)).

## Comandos de barra anunciados

Después de crear una sesión, el agente envía un `AvailableCommandsUpdate` con los comandos de barra que el cliente puede ofrecer.
Los nombres se envían **sin** la `/` inicial (el cliente la antepone al mostrarlos). Este es el conjunto anunciado por ACP y es
distinto del conjunto completo de comandos de la CLI interactiva:

| Comando | Pista de entrada | Descripción |
|---------|-----------|-------------|
| `help` | — | Muestra los comandos disponibles |
| `role` | `<role_name>` | Ver o cambiar el rol actual |
| `model` | `<provider:model>` | Ver o cambiar el modelo de IA actual |
| `done` | — | Fuerza la compresión del contexto; con un plugin que aprenda de las sesiones, inicia además la extracción de lecciones en segundo plano |
| `info` | — | Muestra el desglose de tokens y costo de la sesión |
| `clear` | — | Limpia la pantalla |
| `copy` | `[last\|assistant\|user\|all]` | Copia la última respuesta al portapapeles |
| `context` | `[all\|assistant\|user\|tool\|large]` | Muestra el contexto de la sesión |
| `list` | `[page]` | Lista las sesiones disponibles |
| `new` | `[title]` | Solo informa de una petición de salida; crea sesiones con `session/new` |
| `rename` | `[title]` | Define el título visible de la sesión (sin título, lo borra) |
| `reply` | `[N\|words]` | Devuelve una respuesta anterior como texto citado |
| `run` | `<command_name>` | Ejecuta una capa de comando |
| `workflow` | `<workflow_name> [input]` | Lista los flujos de tap o ejecuta uno |
| `mcp` | `[info\|list\|full\|health\|dump\|validate]` | Gestión de servidores MCP |
| `plan` | — | Muestra el plan actual |
| `prompt` | `[template_name]` | Gestiona plantillas de prompts |
| `image` | `<path>` | Adjunta una imagen al siguiente mensaje |
| `video` | `<path>` | Adjunta un vídeo al siguiente mensaje |
| `loglevel` | `[none\|info\|debug]` | Define el nivel de registro |
| `report` | `[day\|week\|month] [here]` | Genera un informe detallado de uso de la sesión; `day`, `week` y `month` cubren las sesiones de CLI interactiva por día y proyecto, `here` solo el proyecto actual |
| `skill` | `[name\|pattern\|page]` | Lista, filtra o activa habilidades |
| `effort` | `[none\|low\|medium\|high\|xhigh\|max]` | Ver o cambiar el nivel de razonamiento |
| `schedule` | `[list\|add\|remove\|edit] [<id>] [when=...] [message=...] [every=...]` | Programa un mensaje para inyectarse en el futuro |
| `status` | `[agents\|monitors\|jobs]` | Muestra los agentes activos, los trabajos MCP y los monitores de comandos |
| `share` | — | Sube la sesión e imprime una URL para compartir |
| `analyze` | — | Imprime la URL de un visor web de la sesión; solo funciona en la máquina del agente |
| `usage` | — | Muestra el gasto y las cuotas de la cuenta de Octomind con sesión iniciada |
| `login` | — | Inicia el flujo de acceso a la cuenta de Octomind |
| `exit` | — | Informa de que se pidió salir; el host sigue encargándose de apagar el subproceso |

Los comandos de barra se envían como texto ordinario de `session/prompt`, según la especificación ACP. El agente intercepta cualquier prompt que empiece
por `/` *antes* de la canalización de IA, lo ejecuta con el manejador de comandos de sesión y transmite el resultado como un
`agent_message_chunk`. `/done` (opcionalmente con instrucciones finales, p. ej. `/done now write tests`) se intercepta
primero: comprime la conversación, envía un fragmento de estado y, si hay instrucciones finales, continúa
y las procesa como un prompt normal.

Por ejemplo, pide información de MCP por el canal de prompts:

```json
{"jsonrpc":"2.0","id":5,"method":"session/prompt","params":{"sessionId":"editor-session","prompt":[{"type":"text","text":"/mcp list"}]}}
```

Usa la referencia de [Comandos de sesión](../reference/02-session-commands.es.md) para ejemplos de argumentos. Los plugins pueden añadir sus
propios comandos a la lista. `/done` comprime la conversación, y un plugin que aprenda de las sesiones inicia además la extracción
de lecciones. `clear` y `copy` se ejecutan en la máquina del agente: no limpian tu editor ni copian a su portapapeles.
`/reply` devuelve la respuesta citada como texto JSON; no puede rellenar la entrada del editor.

## Contexto de sesión enviado a los servidores MCP

Esto **no** forma parte del handshake ACP con el host. Es información de cliente que Octomind envía a los servidores
MCP. Las peticiones MCP modernas la llevan en cada petición (cada llamada de herramienta nombra su propia sesión, incluso en una
conexión compartida); el respaldo antiguo la lleva en `initialize`. En ambos casos, `capabilities.experimental.session` tiene
esta forma:

```json
{
  "capabilities": {
    "experimental": {
      "session": {
        "role": "developer",
        "spec": "general",
        "project": "3f9a2c71d04b8e65",
        "session_id": "editor-session",
        "workdir": "/home/me/my-project",
        "git": true,
        "shell": true,
        "context_epoch": 1760697600000000000
      }
    }
  }
}
```

`project` es el `octolib::utils::path_to_id` con hash de `workdir`, `workdir` es el directorio ancla de la sesión,
`git` indica si `workdir` es él mismo la raíz de un repositorio git, `shell` indica si la sesión puede llamar a la herramienta `shell`
de ese servidor, y `context_epoch` (solo peticiones modernas) cambia
cada vez que el modelo pierde resultados de herramientas que se le sirvieron. Los detalles de los campos y las reglas que siguen los servidores están en
[Desarrollo de servidores MCP](../dev/03-mcp-server-development.es.md#contexto-de-sesión-para-servidores-externos).

## Ver también

- [Implementación de ACP](../../src/acp/agent.rs), [despacho de extensiones](../../src/acp/commands.rs) y [opciones
  de la CLI](../../src/commands/acp.rs).

- [Manejadores de comandos compartidos](../../src/session/chat/session/commands/mod.rs) y [cliente de subproceso
  ACP](../../src/acp/driver.rs).

- [Servidor WebSocket](01-websocket-server.es.md): transporte de tramas JSON y formas de eventos compartidas.
- [Modo daemon y hooks de webhooks](03-daemon-and-hooks.es.md): inyección externa con `run`.
- [Integración con editores](../usage/12-editor-integration.es.md): configuración del editor.
- [Comandos de sesión](../reference/02-session-commands.es.md): argumentos y ejemplos de comandos.
