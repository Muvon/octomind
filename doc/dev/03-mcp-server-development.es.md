# Desarrollo de servidores MCP: crea un servidor MCP integrado en Rust

Añade un servidor MCP integrado en Rust al ampliar el propio Octomind, desde las definiciones de herramientas y el enrutado hasta la
verificación. Esta guía para contribuidores cubre también la activación por rol, el manejo de errores y un ejemplo completo.

## Cuándo añadir un servidor nuevo

Añade un servidor integrado cuando necesites:

- Integración profunda con el interior de Octomind (estado de sesión, configuración)
- Funcionalidad que no tiene sentido como proceso externo
- Herramientas que requieren acceso al coordinador MCP

Para herramientas externas, usa un servidor `stdio` o `http` configurado; consulta [Herramientas MCP](../usage/07-mcp-tools.es.md). Para un script
del proyecto, consulta [Herramientas locales](../usage/17-local-tools.es.md).

> Terminología: el código define una herramienta con la estructura `McpFunction` (un `name`, una `description` y unos `parameters` en
> JSON Schema), y llama `McpToolCall` a la invocación en ejecución, que devuelve un `McpToolResult`. «Función» es la
> definición estática; «herramienta» es la superficie invocable en ejecución.

> La referencia más pequeña para copiar: lee `src/mcp/core/functions.rs`, `src/mcp/core/recall.rs` y cómo se conecta el servidor `core`
> en `src/mcp/mod.rs`. La planificación la hace un plugin y no es un ejemplo de definición de herramienta.

## Servidores integrados

Tres servidores integrados vienen de fábrica como entradas `[[mcp.servers]]` en `config-templates/default.toml` (`core`,
`orchestration`, `runtime`):

| Servidor | Ubicación | Herramientas |
|--------|----------|-------|
| `core` | `src/mcp/core/` | `recall` cuando la atención o su gobierno están activados; `context` en una sesión delegada |
| `orchestration` | `src/mcp/orchestration/` | `tap`, `schedule`, `monitor` |
| `runtime` | `src/mcp/runtime/` | `mcp`, `skill`, `capability` |

Los roles incluidos hacen referencia a `filesystem`, pero no está declarado en el array de servidores predeterminado. Las herramientas externas vienen
del tap o capacidad resueltos o de tu configuración; revisa sus esquemas descubiertos en lugar de suponer una lista fija
de herramientas (`src/agent/registry.rs`, `src/mcp/server.rs`).

## Guía paso a paso

### 1. Crea el módulo del servidor

El ejemplo de abajo añade `text_metrics`, que expone `text_length` para contar los valores escalares Unicode de una cadena. Estos
nombres son código de ejemplo por implementar, no herramientas existentes.

```text
src/mcp/
  text_metrics/
    mod.rs        # Function definitions + execute fn
```

Empieza cada archivo Rust nuevo con la cabecera Apache 2.0 del repositorio.

### 2. Implementa `get_all_functions()`

Devuelve una lista de definiciones `McpFunction`. El campo `parameters` es un JSON Schema construido con `serde_json::json!`.
`get_recall_function()` en `src/mcp/core/recall.rs` es el ejemplo actual más pequeño:

```rust
use crate::mcp::McpFunction;
use serde_json::json;

pub fn get_all_functions() -> Vec<McpFunction> {
    vec![McpFunction {
        name: "text_length".to_string(),
        description: "Count Unicode scalar values in a non-empty string.".to_string(),
        freeform: None,
        parameters: json!({
            "type": "object",
            "properties": {
                "text": {
                    "type": "string",
                    "description": "The text to count",
                    "minLength": 1
                }
            },
            "required": ["text"],
            "additionalProperties": false
        }),
    }]
}
```

Si tu lista de funciones depende de la configuración, recibe `&Config` directamente como se muestra en [Funciones que dependen
de la configuración](#funciones-que-dependen-de-la-configuración).

### 3. Registra el listado, el enrutado y el mapa de herramientas

Añade una declaración de módulo y **tres** ramas de match: listado y ejecución en `src/mcp/mod.rs`, y la asignación en
`src/mcp/tool_map.rs`. Conectar solo el listado o solo la ejecución deja una herramienta no disponible o no enrutable.

**(a)** Declara el módulo junto a las demás líneas `pub mod` (`src/mcp/mod.rs`):

```rust
pub mod text_metrics;
```

**(b)** Añade una rama de listado en `server_functions_for` para que la herramienta se ofrezca al modelo. Para un servidor sin estado,
usa el ayudante de caché `get_filtered_server_functions`:

```rust
"text_metrics" => {
    get_filtered_server_functions("text_metrics", &allowed, text_metrics::get_all_functions)
}
```

**(c)** Añade una rama de ejecución en `route_builtin_tool` (`src/mcp/mod.rs`) que delegue en tu función de ejecución y
convierta un error duro en un resultado de error suave:

```rust
"text_metrics" => {
    let result = text_metrics::execute_tool(call)
        .await
        .map_err(|e| format!("text_metrics tool failed: {}", e));
    match result {
        Ok(mut r) => {
            r.tool_id = call.tool_id.clone();
            Ok(r)
        }
        Err(msg) => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            msg,
        )),
    }
}
```

**(d)** Añade la rama integrada en `build_tool_server_map_impl` en `src/mcp/tool_map.rs`:

```rust
"text_metrics" => crate::mcp::get_filtered_server_functions(
    "text_metrics",
    server.tools(),
    crate::mcp::text_metrics::get_all_functions,
),
```

Ambos mapas usan el primer servidor configurado cuando un nombre de herramienta está duplicado. Elige un nombre distinto para evitar colisiones
(`build_tool_server_map` y `build_tool_server_map_impl`).

### 4. Implementa la ejecución de la herramienta

Las funciones de ejecución reciben `&McpToolCall` (con `tool_name`, `parameters` y `tool_id`) y normalmente
`&Config`. Devuelven `anyhow::Result<McpToolResult>`. Lee los parámetros de `call.parameters`:

```rust
use crate::mcp::{McpToolCall, McpToolResult};
use anyhow::Result;

pub async fn execute_tool(call: &McpToolCall) -> Result<McpToolResult> {
    match call.tool_name.as_str() {
        "text_length" => {
            let text = match call.parameters.get("text").and_then(|v| v.as_str()) {
                Some(v) if !v.is_empty() => v,
                // Soft (user-facing) failure: return Ok(error result), do NOT bail with Err.
                _ => return Ok(McpToolResult::error(
                    call.tool_name.clone(),
                    call.tool_id.clone(),
                    "text must be a non-empty string".to_string(),
                )),
            };

            Ok(McpToolResult::success(
                call.tool_name.clone(),
                call.tool_id.clone(),
                text.chars().count().to_string(),
            ))
        }
        other => Ok(McpToolResult::error(
            call.tool_name.clone(),
            call.tool_id.clone(),
            format!("Unknown tool: {}", other),
        )),
    }
}
```

Referencias existentes para las firmas exactas:

- `pub async fn execute_recall(call: &McpToolCall) -> Result<McpToolResult>` (`src/mcp/core/recall.rs`)
- `pub async fn execute_tap_command(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  (`src/mcp/orchestration/tap.rs`)
- `pub async fn execute_runtime_tool(call: &McpToolCall, config: &Config) -> Result<McpToolResult>`
  (`src/mcp/runtime/mod.rs`)

**Contrato de manejo de errores:**

- **Fallos suaves o visibles para el usuario** (parámetro ausente, entrada incorrecta, rechazo de la herramienta): devuelve
  `Ok(McpToolResult::error(name, tool_id, msg))`. El modelo ve el texto del error y puede reintentar.
- **Los fallos inesperados del manejador** también deben convertirse en `Ok(McpToolResult::error(...))` en el límite del manejador.
  `route_builtin_tool` envuelve defensivamente un `Err` devuelto, pero la implementación de una herramienta no debe apoyarse en ese recurso
  para los fallos normales.

### 5. Registra la configuración

Registra tu servidor en `config-templates/default.toml` cuando lo incluyas de fábrica. Para una ejecución de desarrollo, añade lo siguiente a un
`mcp-text-metrics.toml` hermano en tu directorio de configuración después de compilar el manejador nuevo. `auto_bind` lo activa para la
etiqueta de rol exacta que se muestra:

```toml
[[mcp.servers]]
name = "text_metrics"
type = "builtin"
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

`tools = []` significa que se exponen **todas** las herramientas de este servidor. Un array no vacío filtra por nombre exacto o por patrón de
prefijo con `*` al final (`is_tool_allowed_by_patterns`), p. ej. `tools = ["text_*"]`. Activar una capacidad en ejecución
(la herramienta `capability` con `action = "enable"`) puede desbloquear herramientas que este filtro oculta.

Como alternativa, enlaza el servidor mediante `server_refs` y `allowed_tools` de un rol. Añade este rol nuevo a un
`roles.toml` hermano en tu directorio de configuración:

```toml
[[roles]]
name = "text_counter"
system = "Use text_length to count the supplied text."
welcome = "Send text to count."

[roles.mcp]
server_refs = ["text_metrics"]
allowed_tools = ["text_metrics:*"]
```

```bash
octomind run text_counter
```

Declarar un servidor por sí solo no lo activa para todos los roles. No añadas una entrada `[[roles]]` duplicada parcial:
las entradas con el mismo nombre reemplazan el rol entero.

```bash
octomind config --validate
octomind run developer
```

En esa sesión:

```text
/mcp
Use text_length to count the characters in "hello".
```

El manejador recibe esta forma interna de `McpToolCall` y devuelve el texto `5`:

```json
{"tool_name":"text_length","parameters":{"text":"hello"},"tool_id":"demo-1"}
```

### 6. Muestra pistas ante un mal uso (opcional)

No hay una tabla estática de pistas que declarar. Para orientar al modelo cuando usa mal una herramienta, emite una pista de forma imperativa
desde tu función de ejecución:

```rust
if crate::mcp::tool_map::get_server_for_tool("text_length").is_some() {
    crate::mcp::hint_accumulator::push_hint(
        "Use text_length when you need a Unicode scalar count of supplied text.",
    );
}
```

Las pistas son de ámbito de sesión, se deduplican y la capa de sesión las vacía una vez por ronda de herramientas (`drain_hints()`), e
inyectan como un único mensaje con rol de usuario, así que guían al modelo sin contaminar las cadenas de resultados individuales
(`src/mcp/hint_accumulator.rs`).

## Cumplimiento del protocolo

Todas las herramientas deben seguir el protocolo MCP:

- Devuelve `McpToolResult::error(...)` en lugar de hacer panic.
- Valida todos los parámetros con mensajes de error claros.
- Maneja con elegancia parámetros ausentes, vacíos o de tipo erróneo.
- Las herramientas de larga duración pueden aceptar un token de cancelación. Si no, la cancelación la aplica de forma central
  `try_execute_tool_call`, que enfrenta tu future contra la
  señal de cancelación mediante `tokio::select!`. `execute_recall` y `execute_tap_command` no reciben token.
- `McpToolResult` es un envoltorio interno con `tool_name`, `tool_id` y un `CallToolResult` de rmcp anidado.
  Devuelve lo que construyen los ayudantes de éxito y error; el resultado de protocolo anidado lleva bloques de contenido y un `isError` opcional.
  El despacho integrado es dentro del proceso, así que este envoltorio no es en sí una respuesta JSON-RPC externa.

### Devolver metadatos junto al texto

Para adjuntar metadatos estructurados a un resultado con éxito, usa `McpToolResult::success_with_metadata(name, tool_id, text,
json_value)`. Los metadatos se guardan como `structured_content` del resultado; `extract_content()` los añade al texto como
un bloque `[Metadata: ...]` (`src/mcp/mod.rs`). Por ejemplo, esto puede sustituir el retorno de éxito dentro de `text_length`:

```rust
Ok(McpToolResult::success_with_metadata(
    call.tool_name.clone(),
    call.tool_id.clone(),
    text.chars().count().to_string(),
    serde_json::json!({"unit": "unicode_scalar", "count": text.chars().count()}),
))
```

## Pruebas

Construye un `McpToolCall` real y pásalo a tu función de ejecución. Mantén los cuerpos de las pruebas en un archivo hermano, según la
convención del repositorio. El módulo de producción solo lo declara:

```rust
#[cfg(test)]
#[path = "text_metrics_tests.rs"]
mod tests;
```

En `text_metrics_tests.rs`, antepón la misma cabecera de licencia y comprueba tanto el trabajo correcto como los parámetros inválidos.
`is_error()` es un método:

```rust
use super::*;
use crate::mcp::McpToolCall;

#[tokio::test]
async fn counts_unicode_scalars() {
    let call = McpToolCall {
        tool_name: "text_length".to_string(),
        parameters: serde_json::json!({"text": "aé"}),
        tool_id: "test-id".to_string(),
    };
    let result = execute_tool(&call).await.unwrap();
    assert!(!result.is_error());
    assert!(matches!(
        &result.result.content[0],
        rmcp::model::ContentBlock::Text(text) if text.text == "2"
    ));
    assert_eq!(result.tool_id, "test-id");
}

#[tokio::test]
async fn invalid_text_is_a_tool_error() {
    for parameters in [
        serde_json::json!({}),
        serde_json::json!({"text": ""}),
        serde_json::json!({"text": 42}),
    ] {
        let call = McpToolCall {
            tool_name: "text_length".to_string(),
            parameters,
            tool_id: "test-id".to_string(),
        };
        let result = execute_tool(&call).await.unwrap();
        assert!(result.is_error());
        assert_eq!(result.extract_content(), "text must be a non-empty string");
    }
}
```

Después de añadir el módulo de ejemplo y la conexión, ejecuta:

```bash
cargo test mcp::text_metrics::tests
cargo check --all-targets --all-features
```

Verifica también que la herramienta aparezca y se enrute con el rol configurado usando el ejemplo de sesión anterior; las pruebas unitarias
del manejador por sí solas no ejercitan las tres ramas de registro.

## Preguntas frecuentes

| Síntoma | Comprueba |
|---------|-------|
| La herramienta nunca aparece | Ambas ramas de listado, `server_refs`/`auto_bind` del rol y los filtros de herramientas |
| La herramienta listada no se ejecuta | `route_builtin_tool` y `build_tool_server_map_impl` |
| Atiende la llamada el servidor equivocado | Nombres de herramienta duplicados; gana el primer servidor configurado |
| Falta `recall` | La atención y su gobierno están desactivados, o el rol excluye `core` |
| Un servidor externo no arranca | Comando o URL, sustituciones de entorno ausentes y el stderr capturado |

Usa los diagnósticos de sesión antes de cambiar el enrutado:

```text
/mcp
/loglevel debug
```

## Patrones de referencia

### Funciones que dependen de la configuración

Consulta `core::get_all_functions(config)` para ver una lista de herramientas que depende de la configuración.

### Caché de funciones

Las listas de funciones integradas sin estado se memorizan con `get_filtered_server_functions(...)`, que guarda en caché por
clave `server_type` + herramientas permitidas en `INTERNAL_FUNCTION_CACHE` (`src/mcp/mod.rs`). Las listas actuales de `runtime` y
`orchestration` usan esta caché. Los servidores que dependen de la configuración (como `core`) la omiten y llaman a
`get_all_functions(config)` cada vez. `clear_function_cache()` vacía la caché para pruebas o cambios de configuración.

### Tiempos de espera y cancelación

`timeout_seconds` es un campo del servidor, no `config.timeout`. Las llamadas MCP externas usan un plazo de inactividad que renuevan las notificaciones
de progreso en `src/mcp/client.rs`. El enrutado integrado aporta cancelación, pero no envuelve automáticamente cada
manejador en ese tiempo de espera del servidor. Las llamadas externas tienen además un tope absoluto de veinte veces el tiempo de inactividad. Ambos quedan en
pausa mientras el usuario responde a una elicitación de la llamada (ver más abajo). Un integrado que posee una operación larga debe implementar su
plazo y devolver un error suave al vencer; copia su duración de la configuración resuelta del servidor.

Este envoltorio es un ejemplo completo alrededor del manejador anterior; llámalo desde la rama de ejecución si necesitas esa política:

```rust
pub async fn execute_with_timeout(
    call: &crate::mcp::McpToolCall,
    config: &crate::config::Config,
) -> anyhow::Result<crate::mcp::McpToolResult> {
    use crate::mcp::McpToolResult;
    let Some(server) = config.get_server_config("text_metrics") else {
        return Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics is not configured".into(),
        ));
    };
    match tokio::time::timeout(
        std::time::Duration::from_secs(server.timeout_seconds()),
        execute_tool(call),
    ).await {
        Ok(result) => result,
        Err(_) => Ok(McpToolResult::error(
            call.tool_name.clone(), call.tool_id.clone(), "text_metrics timed out".into(),
        )),
    }
}
```

### Comprobaciones de propiedad de sesión para herramientas dinámicas

Si añades herramientas dinámicas o registradas en ejecución (p. ej. herramientas de servidores dinámicos), ten en cuenta que
`execute_tool_without_cancellation` (`src/mcp/mod.rs`) aplica la propiedad de sesión: el mapa global de herramientas puede contener herramientas
registradas por otras sesiones, así que en un contexto de sesión verifica que una herramienta dinámica esté definida en la configuración o
pertenezca a la sesión actual, y si no devuelve un error "belongs to another session". Las herramientas integradas estáticas
(`recall`, `tap`, `schedule`, etc.) y las locales del proyecto bajo el servidor sintético `local` omiten esta comprobación.

### Captura del stderr del servidor

En servidores stdio, las líneas de stderr se vuelcan a un mapa privado `SERVER_STDERR` (`Arc<RwLock<HashMap<String,
StderrBuffer>>>` en `src/mcp/process.rs`) mediante tareas lectoras en segundo plano y se muestran en los diagnósticos de inicialización. No
hay un accesor público `get_server_stderr`.

### Progreso de la inicialización

Para mostrar el progreso de inicio en la interfaz, pasa un callback a `initialize_servers_for_role_with_callback(config,
Some(&callback))` (`src/mcp/mod.rs`). Recibe `McpInitProgress::Starting { servers }` antes de inicializar y
`McpInitProgress::Completed { server, success, function_count }` cuando termina cada servidor externo. Los integrados no necesitan
arrancar un proceso. Por ejemplo, dentro de una función async que devuelve `anyhow::Result<()>`:

```rust
let callback = |progress: crate::mcp::McpInitProgress| {
    crate::log_debug!("MCP initialization: {:?}", progress);
};
crate::mcp::initialize_servers_for_role_with_callback(config, Some(&callback)).await?;
```

### Contexto de sesión para servidores externos

Los servidores externos reciben la sesión que llama en `capabilities.experimental.session` (`build_client_info` en
`src/mcp/client.rs`). Las conexiones modernas (2026-07-28) lo llevan en el `_meta` de cada petición; las antiguas lo llevan
una sola vez en `initialize`. Una conexión a un servidor la comparten todas las sesiones del proceso, así que cada llamada de herramienta y
cada `tools/list` sustituyen el valor de la conexión por el contexto de la sesión que llama.

Las listas de herramientas se guardan en caché por servidor (`FUNCTION_CACHE` en `src/mcp/server.rs`) hasta que el servidor se reinicie o envíe
`tools/list_changed`. Una lista que el servidor marca `cacheScope: private` se pide una vez por sesión y se descarta en
`cleanup_session`; cualquier otra lista se pide una vez y la comparten todas las sesiones.

| Campo | Valor |
|-------|-------|
| `role` | Nombre del rol (`developer` para el agente `developer`) |
| `project` | `octolib::utils::path_to_id(workdir)`: 16 caracteres hex con el hash del remoto git normalizado, o de la ruta canónica si no lo hay. Una clave estable, no para mostrar |
| `session_id` | ID de sesión de Octomind; vacío fuera de una sesión |
| `workdir` | El directorio ancla de la sesión (absoluto), no la anulación actual de `workdir` |
| `git` | Si `workdir` es él mismo la raíz de un repositorio git (no de un repositorio padre) |
| `shell` | Si la sesión puede llamar ahora a la herramienta `shell` de este servidor (booleano). `false` cuando el filtro de herramientas del rol para este servidor deja fuera `shell`. Ofrece funciones que ejecutan comandos (el parámetro `check` de octofs en herramientas de edición) solo cuando sea `true`. Una conexión antigua envía el valor que tenía al conectar |
| `context_epoch` | Generación del contexto de modelo de la sesión (entero sin signo, solo conexiones modernas). Cambia cuando el modelo pierde resultados de herramientas que se le sirvieron: compactación, recortes en el sitio, reescrituras de historial con `/run`, resultados descartados por una cancelación, (re)inicialización de la sesión. Los valores no se repiten |
| `script` | `true` en una llamada de herramienta hecha por un script de modo código (solo conexiones modernas). El modelo solo ve lo que imprime el script, así que no cuentes ese resultado como visto por el modelo |

Reglas para autores de servidores:

- Resuelve el contexto en cada petición e indexa el estado de sesión por `session_id`. Nunca lo apliques una vez por conexión: la
  siguiente petición puede ser de otra sesión.
- Usa `project` cuando baste una clave estable opaca. Para una clave legible (`github.com/org/repo`, o
  `local/<parent>/<dir>` sin remoto), deriva `octolib::utils::path_to_scope(workdir)`; ambas funciones leen el
  mismo remoto git, así que las dos claves siempre nombran el mismo proyecto.
- Trata la ausencia de `experimental.session` como un cliente sin sesiones (Claude Code, otros hosts) y usa como respaldo
  la raíz propia del servidor.
- Si la lista de herramientas depende de la sesión (parámetros o valores permitidos que difieren por sesión), marca el resultado de
  `tools/list` como `cacheScope: private`. Una lista pública se muestra a todas las sesiones.
- Si un resultado se responde en relación con lo que el servidor devolvió antes (vistas delta de octofs: «sin cambios desde tu
  última vista»), guarda ese estado por `session_id` y descártalo cuando cambie `context_epoch`: puede que el modelo ya no lo
  tenga. Sin `context_epoch` (conexiones antiguas, otros hosts) nunca respondas en relación con un resultado anterior.

Octobrain (ámbito de memoria de `path_to_scope(workdir)`, lista de herramientas privada con los repositorios de la sesión), octofs
(workdir y caché de vistas por sesión) y octocode (el directorio de cada sesión servido como `mcp --auto`) siguen estas
reglas.

### Elicitación

A la `elicitation/create` de un servidor externo responde quien responda por la sesión que hizo la llamada de herramienta
(`src/mcp/elicitation.rs`). Cada punto de entrada registra ese respondedor con `set_answerer`, porque difiere según
el punto de entrada y el cliente: la CLI interactiva registra `Answerer::Terminal` (preguntas en la
caja de entrada mediante `src/session/chat/elicitation.rs`); el servidor WebSocket deja que siga la propiedad de la salida (`SessionStream::set_owner` en
`src/websocket/stream.rs`): `Answerer::Client` mientras el enlace de la conexión propietaria listó `elicitation_v1`, ninguno
si no, y sin propietario vivo las preguntas abiertas de la sesión terminan; el agente ACP registra `Client` cuando el
`initialize` del cliente anunció `clientCapabilities.elicitation`. Una pregunta `Client` sale como `ServerMessage::Elicitation`
por el canal de notificaciones de la sesión (ACP la traduce a su propia `elicitation/create`), espera en una tabla de pendientes y
se responde con `resolve`. `cleanup_session` resuelve las preguntas abiertas de una sesión como `cancel`; las sesiones sin
respondedor declinan.

Enrutar una pregunta a su sesión (`calls_awaiting_elicitation` en `src/mcp/client.rs`) usa `IN_FLIGHT_CALLS`, el
registro de rondas `tools/call` en curso indexado por servidor e id de petición:

- **Los servidores 2026-07-28** devuelven la pregunta como una ronda `input_required` de la propia llamada, así que se responde en la
  tarea y sesión de la llamada (`fulfill_input_requests`), entre rondas, sin temporizador de ronda corriendo.
- **Los servidores antiguos sobre Streamable HTTP** la envían por el flujo de respuesta de su llamada; rmcp la etiqueta con el
  id de petición de esa llamada (`InboundStreamOrigin::OutboundRequest`).
- **Los servidores antiguos sobre stdio** no llevan ninguna asociación (SEP-2260 no define ningún campo para ello en el mensaje): la pregunta se enruta solo cuando
  todas las llamadas en curso de ese servidor pertenecen a una sesión; si no, se declina.

Una llamada hecha dentro de `with_non_interactive` (una tarea MCP desacoplada) nunca pregunta a nadie. Mientras una pregunta está abierta,
el contador `awaiting_user` de su llamada retiene tanto el plazo de inactividad como el tope absoluto; cuando la ronda termina, su token `ended`
retira la pregunta aunque el servidor nunca la cancele. Las capacidades siguen la misma regla:
las capacidades por petición ofrecen `elicitation` solo cuando la sesión que llama tiene respondedor; un handshake antiguo, que
habla por toda la conexión compartida, la ofrece cuando el proceso llama a `accept_elicitations` (CLI interactiva,
`octomind server`, `octomind acp`). A los servidores antiguos se les ofrece el protocolo 2025-11-25.

## Ver también

- [Arquitectura](02-architecture.es.md)
- [Compilar desde el código](01-building-from-source.es.md)
- [Herramientas MCP](../usage/07-mcp-tools.es.md)
- [Herramientas locales](../usage/17-local-tools.es.md)
- [Referencia de configuración](../reference/03-config-reference.es.md)
