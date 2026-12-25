# Arquitectura del runtime de agentes de IA Octomind

Sigue una petición desde la configuración de la CLI por sesiones, herramientas MCP y plugins en Octomind: guía para contribuidores. Traza las
fronteras del runtime que debes conservar al cambiar código.

## Puntos de entrada y preparación de la sesión

`src/main.rs` analiza el subcomando de clap y carga `Config` antes de delegar en `src/commands/`. `octomind` a secas usa
los argumentos predeterminados de `run`.

| Modo | Manejador del comando | Preparación de la sesión |
|------|-----------------|---------------|
| CLI interactiva o con tubería | `src/commands/run.rs` | `src/session/chat/session/main_loop.rs` |
| WebSocket | `src/commands/server.rs` | `src/websocket/server.rs` |
| ACP stdio | `src/commands/acp.rs` | `src/acp/agent.rs` |
| Flujo de trabajo externo | `src/commands/workflow.rs` | procesos hijos `octomind run --format jsonl` dirigidos por `src/workflow/proc.rs` |

Todos los transportes pasan el rol y un `SessionMode` a `init_session_services` en `src/session/context.rs` dentro de
`with_session_id`. Los llamantes son `init_session_runtime` de la CLI (interactiva y con tubería), `new_session` y
`load_session` de ACP (no `initialize`), y el enlace y la recarga desde disco de WebSocket. Añade ahí el estado indexado por sesión y
libéralo en `cleanup_session`, no en un solo transporte. El trabajo de sesión que lances también debe entrar en `with_session_id`.

La elicitación de MCP es la excepción: cada transporte fija quién responde según cómo pueda contestar el usuario. La
CLI interactiva lo vuelve a fijar al cambiar de sesión. Consulta [elicitación MCP](03-mcp-server-development.es.md#elicitación)
para la propiedad, el enrutado y la limpieza de quien responde.

La ruta `run` de la CLI posee el escuchador IPC de `octomind send` y los escuchadores de webhooks configurados. ACP y WebSocket
usan sus propios transportes y lanzan monitores de la bandeja de entrada para eventos asíncronos de programación y de trabajos.

Inicia una sesión o elige un transporte con estos puntos de entrada (ejecuta cada uno por separado):

```bash
octomind login
octomind run --name architecture-notes
printf '%s\n' 'Explain the session initialization contract.' | octomind run --format jsonl
octomind acp
octomind server --host 127.0.0.1 --port 8080
```

`run` acepta como argumento posicional un rol o etiqueta, no un mensaje. Los prompts por tubería llegan por stdin; `--format plain`
y `--format jsonl` eligen explícitamente salida no interactiva. ACP espera un cliente que hable su protocolo stdio; el
comando WebSocket escucha clientes en lugar de leer un prompt de terminal. Para las definiciones de flujos, consulta
[Flujos de trabajo](../usage/09-workflows.es.md).

### ACP alojado y ejecuciones sin respuestas

Una ejecución de tap o una entrada ACP en `[[commands]]` pasa por `run_acp_command` en `src/acp/driver.rs`. Su `open_peer`
usa `AcpCommand::parse` y `Agent::start` de `src/acp/hosted.rs` para servir el comando ACP de este mismo binario en
otro hilo mediante una tubería en memoria cuando vería el mismo entorno. El mismo driver lanza un proceso
hijo para otro ejecutable, sandboxing, `--resume-recent`, un directorio de trabajo distinto, un ID de agente ya
alojado o ajustes de lanzamiento en conflicto para un servidor MCP conectado con el mismo nombre (`runs_with_other_launch`).

Los agentes alojados comparten el proceso, no la sesión: usan mapas de herramientas locales a la sesión y telemetría de sesión servida.
No escribas desde el host en flags globales del proceso vía ACP: `initialize` comprueba `on_agent_thread()`, y
`is_hosted()` también reconoce tareas de sesión fuera de ese hilo. El diagnóstico alojado va a
`acp-debug.log`. Un panic en modo release de un agente alojado aborta todo el proceso, y sus conexiones MCP siguen abiertas
hasta que el proceso termina.

`no_reply_section` en `src/session/prompt.rs` inyecta `<delegated_run>` para agentes dirigidos por Octomind, incluidos
los alojados y los de tap, o `<autonomy>` para otras ejecuciones no interactivas o JSONL, incluidos los pasos de flujos.
Las sesiones de CLI interactiva, WebSocket y ACP de IDE corrientes no reciben ninguno. El indicador de delegado viene de la identidad del
cliente ACP en `initialize` o de `is_hosted()` (consulta `is_delegated` en `src/agent/inputs.rs`).
Ambas secciones comparten `NO_REPLY_RULES`. Cambia y prueba esas reglas en varios modelos en el runtime, no en prompts de tap,
habilidades o pasos de flujos; estos solo deben especificar las acciones que requieren aprobación explícita y
cualquier valor predeterminado propio del dominio cuando no se pueda pedir aprobación.

## Configuración y roles

`Config::load` en `src/config/loading.rs` elige la ruta de configuración, actualiza ese archivo si hace falta y fusiona todos los
archivos TOML de su directorio. Primero se carga `config.toml`, luego los demás hermanos por orden alfabético y al final los `mcp-*.toml`.
Las tablas se fusionan en profundidad; los arrays de tablas se concatenan y conservan la última entrada completa de cada `name`; los arrays escalares reemplazan
a los anteriores. Después vienen la deserialización, la construcción del mapa de roles y la validación. `OCTOMIND_CONFIG_PATH` selecciona un archivo y
el directorio que lo contiene, con sus archivos hermanos, no una carga aislada de un solo archivo.

`Config::get_merged_config_for_role` en `src/config/merge.rs` selecciona los servidores a los que hace referencia el rol o que coinciden por
`auto_bind` de cadena exacta. Una lista `allowed_tools` no vacía del rol filtra los `server_refs` explícitos. Para servidores añadidos
por `auto_bind`, la resolución puede añadir `"<server>:*"` a esa lista, pero eso no salta el filtro `tools` propio del servidor
ni la lista de permitidos global `[mcp].allowed_tools`. Mantén separado el filtro global entre fusiones.
Descarta un servidor cuando los filtros no le concedan ninguna herramienta; una lista `tools` de servidor vacía significa *todas*, no *ninguna*.

Los roles de CLI interactiva normalmente reciben una capa para `schedule` y `monitor`; las rutas con tubería, ACP y WebSocket conservan
la fusión ordinaria del rol. Cuando un rol escrito tiene un mapa inmutable de concesiones de herramienta a servidor, ni el autoenlace,
ni las nuevas fusiones, ni las capas pueden ampliar esas concesiones.

Por ejemplo, añade este rol a un `roles.toml` hermano en tu directorio de configuración. Hace falta la definición completa del rol al
reemplazar una entrada con el mismo nombre; los nombres deben coincidir exactamente.

```toml
[[roles]]
name = "architecture_reader"
system = "Explain the supplied architecture text. State what the text does not establish."
welcome = "Paste the source or question to inspect."

[roles.model]
max_tokens = 8192

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind config --validate
octomind run architecture_reader
```

### Propósitos del modelo

Octomind hace peticiones a modelos con dos propósitos, representados por `ModelPurpose` en `src/providers.rs`. El enum aún tiene una
variante `Supervisor`, que forma parte del contrato con el hub de Octomind; ningún código de octomind la envía ya.

| Propósito | Dueño de la configuración | Llamantes habituales |
|---------|---------------------|-----------------|
| Principal | `[model]`, con perfil de rol y anulaciones del nombre en ejecución | peticiones normales de sesión y de pasos de flujo |
| Compresión | `[compression.model]` | compresión de la conversación |

El perfil completo `[model]` es la base de la herencia. Las tablas de rol y `[compression.model]`
son anulaciones parciales. El valor de fábrica para ambos propósitos es `octohub:auto`, autenticado mediante `octomind login`
como se mostró arriba. `src/config/model.rs` resuelve los campos que faltan contra el perfil principal; el valor
explícito de compresión viene de `config-templates/default.toml`. Un plugin como Besydr usa sus propios ajustes de modelo.

## Activación de MCP y enrutado de herramientas

El runtime enruta estos servidores integrados:

| Servidor | Herramientas expuestas |
|--------|--------------|
| `core` | Modo código (`code` y búsqueda en el catálogo); `recall` cuando la atención o su gobierno están activados; `context` en una sesión delegada |
| `orchestration` | `tap`, `schedule`, `monitor` |
| `runtime` | gestión de `mcp`, `skill` y `capability` |
| `local` | Herramientas ejecutables del proyecto en `<workdir>/.agents/tools/` |

`initialize_servers_for_role_with_callback` arranca los servidores stdio y HTTP configurados e informa del progreso.
Después `tool_map::initialize_tool_map` asigna cada nombre de herramienta visible a la configuración de su servidor. Una llamada fluye por
`execute_tool_call` y `try_execute_tool_call`; las integradas llegan a `route_builtin_tool` y las externas se
reenvían mediante `mcp::server::execute_tool_call`.

Existen dos inventarios. `get_available_functions` devuelve todas las herramientas invocables y sirve para enrutar y mostrar.
`get_model_functions` devuelve lo que se envía al modelo. Con `[mcp] code_mode` activado (por defecto) son las herramientas integradas
y, cuando la sesión tiene herramientas externas, `code`. Los nombres de las externas forman un catálogo en la descripción de `code`.
Cuando ese catálogo supera los `mcp_response_tokens_threshold` tokens (20000 por defecto; `0` quita el límite),
`src/mcp/code/mod.rs` envía en su lugar una lista de servidores y añade la herramienta `search_tools`; los scripts también pueden consultar un servidor con `help("server")`. Las llamadas de un script vuelven a pasar por
`execute_tool_call`, así que las salvaguardas y la comprobación `tool.before` se aplican a cada una.

Los servidores MCP dinámicos actualizan el mapa de herramientas en ejecución. Sus registros se indexan por sesión cuando hay un
contexto de sesión activo, y las comprobaciones de ejecución rechazan una herramienta dinámica de otra sesión. Las herramientas ejecutables locales del proyecto
en `<workdir>/.agents/tools/` usan el servidor sintético `local` y se revalidan contra el workdir actual.

## Contexto de sesión y entrada asíncrona

`src/session/context.rs` indexa por ID de sesión la bandeja de entrada, el estado de ejecuciones de tap, las habilidades, las programaciones, los roles privados de tap, los
servidores MCP dinámicos y otros servicios del runtime. Así las sesiones ACP y WebSocket concurrentes no comparten sus
colas lógicas aun cuando se compartan las conexiones MCP subyacentes. `target_tool_map` en `src/mcp/tool_map.rs`
puede compartir el mapa del proceso entre configuraciones coincidentes; las sesiones alojadas y las que tienen configuraciones de herramientas distintas
usan sus propios mapas.

La entrada externa asíncrona entra en `src/session/inbox.rs` como un `InboxMessage` con un origen tipado, como programación,
monitor, agente o trabajo en segundo plano, ejecución de tap, habilidad, inyección, webhook, hook de salvaguarda o validador. Las notas de plugins tienen
rutas aparte; no todas son mensajes de bandeja. Los bucles de daemon CLI, ACP y WebSocket vacían la cola y ejecutan
la misma canalización de respuesta de IA para cada turno inyectado.

Para un daemon CLI, deja el primer comando en marcha y envía desde otro terminal:

```bash
printf '%s\n' 'Wait for the next request.' | octomind run --name architecture-demo --daemon --format jsonl
```

```bash
octomind send --name architecture-demo 'Explain which session services are initialized.'
```

Los sockets IPC de Unix viven en `$XDG_RUNTIME_DIR/octomind` o en el directorio temporal del sistema con un sufijo de UID; Windows
usa canalizaciones con nombre. Son locales al host, aunque los datos persistentes se compartan (`src/directories.rs`,
`src/commands/send.rs`).

### Turnos de usuario y llamadas asíncronas de herramientas

Un turno atiende primero los comandos de barra y luego activa habilidades para la entrada del usuario antes de que el prompt llegue a las
salvaguardas, la tubería, los flujos y las capas. Mantén `run_activation` en ambos bucles de CLI, en `prompt` de ACP, en
`handle_user_message` de WebSocket y en los turnos de usuario de la bandeja en `add_inbox_batch`. Las capacidades de tap en línea también activan habilidades.
Empieza en `src/session/chat/session/api_executor.rs` para las peticiones al modelo y en `src/session/chat/response.rs` para
el procesado de respuestas, el bucle de herramientas y `run_validators`.

Las llamadas de herramientas elegibles que superen `mcp.async_yield_seconds` pueden seguir como trabajos en segundo plano (`0`, el valor por
defecto, lo desactiva).
`src/session/chat/response/async_calls.rs` posee la cesión, el traspaso, el recibo de ejecución y la lógica de `wait`.
Los resultados se guardan en `src/session/background_jobs.rs` y vuelven a la transcripción mediante
`add_late_tool_results` en `src/session/chat/response/tool_execution.rs`. `project_async_results` en
`src/providers.rs` les da forma para proveedores con y sin soporte asíncrono nativo.

### Superficies de salida

Los destinos de salida en `src/session/output.rs` usan `ServerMessage` del núcleo `src/protocol.rs`, independiente de la
función `server`:

- `SilentSink` descarta los eventos estructurados porque la CLI renderiza aparte.
- `JsonlSink` serializa un mensaje de servidor por línea de stdout.
- `WebSocketSink` reenvía los mensajes de servidor por un canal.

ACP traduce los mismos eventos internos a notificaciones ACP `session/update` y metadatos de extensión en lugar de
serializar JSON de WebSocket en stdout.

## Persistencia y compresión

Cada sesión usa un registro JSONL comprimido con zstd, de solo adición, que resuelve `src/session/logger.rs`.
`src/session/persistence.rs` reproduce resúmenes, mensajes, registros de comandos, puntos de compresión y restauración y conocimiento
retenido. Los módulos de plan y programación restauran por separado sus instantáneas desde el mismo registro.

El orquestador de compresión es `check_and_compress_conversation` en `src/session/chat/conversation_compression/`.
Las ejecuciones automáticas normalmente esperan hasta que el contexto supere un nivel de tokens que Octomind va adaptando (la línea de
disparo). Una tarea del plan terminada, o una caché de prompts caducada cuando envías un mensaje nuevo, pueden arrancar una
antes. Un enfriamiento puede retrasar una ejecución, aunque no más allá del límite de contexto. `/done` usa el mismo motor con
`CompressionTrigger::Done`. Una compresión con éxito escribe un `COMPRESSION_POINT`, guarda el nuevo estado, conserva una cantidad
limitada de conocimiento crítico y normalmente mantiene un archivo sin pérdidas con lo que el resumen deja fuera. PACT es el modo
de compresión que activan `compression.attention.enabled` o `compression.attention.governance.enabled` (el segundo está
activado por defecto). En `conversation_compression/apply.rs`, una compresión
PACT opcional aborta si falla la verificación del archivo; una forzada puede continuar tras un fallo de almacenamiento, sin
recuperación exacta en ese ciclo.

En la sesión interactiva `architecture-notes` de arriba, termina la tarea, comprime la conversación y sal:

```text
/done
/exit
```

```bash
octomind run --resume architecture-notes
```

`/done` tiene tanto intercepción de prompt en CLI/ACP como un manejador de comandos compartido para la extensión ACP y los mensajes de
comando de WebSocket. Consulta [Compresión](../usage/08-compression.es.md) para el comportamiento visible para el usuario.

### Plugins y observabilidad

La supervisión y el aprendizaje no forman parte de octomind. Un plugin es un programa aparte al que octomind envía eventos (inicio
de sesión, cada prompt, antes y después de las llamadas de herramientas, el fin de un turno) y cuyas respuestas aplica; el host es
`src/plugins/` y la entrada de configuración es `src/config/plugins.rs`. Una configuración nueva lista un plugin, Besydr. Las piezas que octomind
conservó del antiguo supervisor integrado son `src/session/accounting/`, `src/session/self_report.rs`,
`src/session/recite.rs`, `src/session/notice.rs`, `src/session/repeat_guard.rs`, `src/mcp/tool_shape.rs`,
`src/acp/handback.rs` y `src/plugins/workdir.rs`. Consulta [Plugin Besydr](../usage/14-supervisor.es.md) y
[Aprendizaje](../usage/13-learning.es.md) para la parte visible para el usuario.

Octomind conserva la parada dura `max_identical_rounds`, las salvaguardas, la compresión y el estado del plan (que muestra `/plan`).
No deduzcas el contenido de un destino de observabilidad a partir de otro:

- **Contabilidad:** `src/session/accounting/` sigue el gasto hecho en nombre de una sesión por plugins y por la compresión
  en segundo plano, mostrado en `/info` y en la sección `supervisor_accounting` del registro de costos.
- **Persistencia:** `SessionInfo` en `src/session/mod.rs` es el registro persistido de la sesión. Añade allí una métrica solo
  si debe sobrevivir a un reinicio; usa `#[serde(default)]` y cubre la reanudación. El estado efímero puede seguir indexado por sesión.
- **Telemetría:** `Event` en `src/telemetry.rs` define el esquema anónimo del protocolo. Usa `record_count` con una
  variante fija de `Count`, no una cadena de la configuración del usuario. Una fila `SessionScope::Served` toma los recuentos de la sesión
  local a su tarea en `record_session`; la fila `Process` toma el resto. Para un campo nuevo, comprueba el productor y la lista de campos permitidos
  del receptor en `../octomind-api/app/src/Telemetry/EventModel.php`. Audita la salida de la CLI y el cambio de sesión, la desconexión
  ACP, el cierre, salida y apagado del servidor WebSocket y la telemetría de flujos (`record_workflow`).
  El hook de panic escribe una fila de error con `error_kind = "panic"` y una `location` solo de código fuente en
  `telemetry-crashes.jsonl` para que la envíe la siguiente ejecución; nunca registres ahí una ruta del usuario.

```text
/info
```

## Solución de problemas y fronteras de error

- Las capas de comandos y preparación usan `anyhow::Result` con errores contextualizados.
- Los fallos de parámetros y herramientas MCP devuelven `Ok(McpToolResult::error(...))` para que el modelo reciba un error de herramienta recuperable.
- El enrutado central o la cancelación pueden devolver un `Err` duro, que la canalización de respuesta muestra en la frontera del transporte.
- ACP reserva stdout y stderr para el tráfico del protocolo; el rastreo y los errores de protocolo estructurados van a archivos en el
  directorio de registros de Octomind.

Cuando falte una herramienta, revisa los `server_refs` del rol, la etiqueta `auto_bind` exacta y `allowed_tools`, y después la asignación
en `src/mcp/tool_map.rs`. Dentro de una sesión, empieza con:

```text
/mcp
/loglevel debug
```

Al añadir estado de sesión, localiza todas las rutas de inicialización y limpieza antes de editar:

```bash
rg -n 'init_session_services|cleanup_session' src/session src/acp src/websocket
```

## Organización del código

```text
src/
  main.rs                         CLI parsing and subcommand dispatch
  commands/                       run, login, server, acp, tap, send, workflow
  config/                         TOML loading, merge, validation, migrations, roles
  agent/                          tap registry, manifests, capabilities, dependencies
  acp/                            ACP stdio agent and extension commands
  protocol.rs                     shared JSONL, WebSocket and ACP event frames
  websocket/                      WebSocket transport and server
  engine/                         outside coding programs that can run a WebSocket session
  workflow/                       external workflow schema, validation, execution
  mcp/
    mod.rs                        initialization and builtin/external tool routing
    tool_map.rs                   process and per-session tool-to-server maps
    process.rs                    external process state and notification bridges
    server.rs                     stdio and HTTP MCP clients
    core/                         recall and local project tools
    code/                         code mode and catalog search
    orchestration/                tap, schedule, monitor
    runtime/                      mcp, skill, capability management
    oauth/                        OAuth discovery, PKCE, callback, token storage
  session/
    context.rs                    session-keyed service registries
    persistence.rs                session replay and listing
    logger.rs                     compressed JSONL event log
    inbox.rs                      injected-message queue and source labels
    inject_listener.rs            octomind send IPC endpoint
    webhook_listener.rs           HTTP POST → script → inbox
    output.rs                     silent, JSONL, and WebSocket sinks
    chat/
      response.rs                 response and tool-call processing
      conversation_compression/   compression gate, summary, archive, knowledge
      session/                     setup, loops, commands, API preparation/execution
  plugins/                        plugin host: protocol, transports, install, per-session state
  sandbox/                        Linux Landlock and macOS Seatbelt policies
  logging/                        CLI/ACP/WebSocket tracing and ACP error sink
  providers.rs                    octolib adapter and model-purpose tagging
  directories.rs                 data, config, session, log, and runtime paths
```

Las pruebas suelen estar en archivos hermanos `*_tests.rs` y se enlazan con una declaración de módulo `#[path = "..."]`
explícita.

## Dependencias principales

- `octolib`: implementaciones de proveedores, metadatos de modelos y embeddings locales
- `rmcp`: clientes MCP y tipos del protocolo
- `agent-client-protocol`: tipos ACP y bucle de conexión stdio
- `tokio`: runtime asíncrono, tareas, procesos, red y canales
- `clap`: análisis de la CLI
- `serde`, `serde_json` y `toml`: serialización de configuración y protocolo
- `hyper`: servidor HTTP de webhooks
- `tokio-tungstenite`: transporte WebSocket
- `crossterm`: caja de entrada de terminal interactiva (teclas en bruto, pegado entre corchetes, redibujado de las filas activas)

## Ver también

- [Compilar desde el código](01-building-from-source.es.md)
- [Desarrollo de servidores MCP](03-mcp-server-development.es.md)
- [Añadir un motor](06-adding-an-engine.es.md)
- [Referencia de configuración](../reference/03-config-reference.es.md)
- [Integración ACP](../integration/02-acp-protocol.es.md)
- [Servidor WebSocket](../integration/01-websocket-server.es.md)
