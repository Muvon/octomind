# Referencia de configuración: campos TOML de Octomind y valores predeterminados

Usa esta referencia al editar la configuración TOML de Octomind o diagnosticar un error de carga, con cada campo y su
valor predeterminado. Cubre la plantilla completa incluida, los campos opcionales que se analizan y los ajustes de modelo, rol,
herramientas y plugins.

## Primeros pasos

```bash
octomind config
octomind config --show
octomind config --validate
```

La ruta predeterminada es `~/.local/share/octomind/config/config.toml` en macOS/Linux y
`%LOCALAPPDATA%\octomind\config\config.toml` en Windows. Consulta [Variables de entorno](04-environment-variables.es.md) para
las anulaciones de rutas y credenciales. `--show` muestra ajustes seleccionados, no un volcado TOML completo. El arranque puede crear o
migrar la configuración incluso con comandos de inspección. Usa [default.toml](../../config-templates/default.toml) como
archivo de partida completo.

Las tablas de abajo siguen el orden de la plantilla. «Predeterminado» significa el valor que trae esa plantilla, no permiso para omitir una
clave obligatoria. Los ejemplos son fragmentos para fusionar en ese archivo completo; sustituye una tabla existente en vez de declararla
dos veces. Los arrays de entradas con nombre requieren sustituciones completas al redefinir un nombre.

## Configuración en varios archivos

Octomind admite repartir la configuración en archivos. Se fusionan todos los `*.toml` del directorio de configuración:

1. `config.toml` se carga primero
2. Los demás `*.toml` se cargan en orden alfabético
3. Las tablas se fusionan en profundidad; los arrays de tablas se concatenan; los arrays escalares como `allowed_tools` se sustituyen
4. Las entradas de array con el mismo `name` se deduplican (gana la última entrada entera; no es un parche por campos)
5. Los archivos posteriores sustituyen los valores escalares

Esto permite organizar la configuración por temas (p. ej. `mcp-github.toml`, `commands-custom.toml`).

**Caso especial: archivos de anulación `mcp-*.toml`**

Los archivos que coinciden con `mcp-*.toml` se cargan **DESPUÉS** de todos los demás `*.toml`, sin importar su posición
alfabética. Así pueden sustituir con seguridad servidores MCP del mismo nombre definidos antes en archivos como `mcp.toml`.

Sin este trato especial, `mcp.toml` quedaría lexicográficamente después de `mcp-github.toml` y sobrescribiría en silencio
cualquier anulación de servidor.

Este mecanismo lo usa la acción `persist` de la herramienta `mcp` que puede llamar el modelo, que escribe en
`<config_dir>/mcp-<name>.toml` con `auto_bind = ["<role>"]` cuando está activado. Persistir un servidor desactivado omite `auto_bind`;
queda definido, pero no se activa solo en el siguiente arranque.

El `OCTOMIND_CONFIG_PATH` elegido determina el directorio que se fusiona y la ruta principal de migración y guardado; no
limita la carga a un archivo. El archivo llamado literalmente `config.toml` sigue ordenándose primero. Las modificaciones ordinarias se guardan en la
ruta cargada; `config --upgrade` y las etiquetas de ruta mostradas usan el estándar `<data>/config/config.toml`. Si no existe ningún TOML,
la carga crea la configuración predeterminada incrustada. Los archivos existentes deben aportar entre todos los campos obligatorios; no
se superponen automáticamente sobre la plantilla.

Para una configuración dividida, pon lo siguiente en `model-local.toml` junto a `config.toml`:

```toml
[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## Ajustes de primer nivel

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `version` | u32 | `41` | Versión de la configuración. No la modifiques. Se usa para actualizaciones automáticas. |
| `log_level` | string | `"info"` | Nivel de registro: `"none"`, `"info"`, `"debug"` |
| `default` | string | `"assistant"` | Agente predeterminado de `run`, `acp` y `server` sin argumento. Ver nota abajo. |
| `sandbox` | bool | `false` | Restringe escrituras en `run`, `acp` y `server`; esos comandos aceptan también `--sandbox`. |
| `telemetry` | bool | `true` | Telemetría de uso, anónima salvo que hayas iniciado sesión en el Octomind hub. La sustituye en cada ejecución `OCTOMIND_TELEMETRY`, y antes que ambos `DO_NOT_TRACK=1`. Ver [Telemetría](04-environment-variables.es.md#telemetría) para la lista exacta de campos. |
| `commit_attribution` | string | `"Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"` | Trailer de Git que el agente añade a los commits que escribe, salvo que el usuario diga otra cosa sobre la atribución. `""` = sin trailer ni instrucción en el prompt de sistema. |

> **Sobre el valor `default`:** `"assistant"` es un **agente de tap** que trae el tap predeterminado integrado `muvon/tap` (que corresponde al repositorio de GitHub `github.com/muvon/octomind-tap`), *no* un rol definido en este archivo. Es el asistente global. Un nombre se resuelve primero contra tus `[[roles]]` locales, así que un rol local con el mismo nombre que un agente de tap tiene prioridad; si no, arranca el agente de tap con ese nombre. El valor es una etiqueta: `<namespace>` para el agente base de un espacio de nombres, o `<namespace>:<variant>` para una variante de un tap privado; `<namespace>:default` es el agente base.

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"
```

## Rendimiento y límites

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `mcp_response_tokens_threshold` | usize | `20000` | Límite estricto de tokens de respuesta MCP. Las respuestas que lo superan se truncan. Es también el presupuesto compartido por prompt de los recursos de texto incrustados y enlaces a archivos de ACP. `0` = sin límite. |
| `max_session_tokens_threshold` | usize | `300000` | Límite de seguridad de contexto completo, recortado además por la ventana del modelo menos la reserva de salida. `0` quita este límite configurado, no el techo del modelo. Máximo `2,000,000`; un desbordamiento irrecuperable da error antes de la petición al proveedor. |
| `cache_keepalive_enabled` | bool | `false` | Mantiene caliente la caché de prompts con pings mientras la sesión espera una respuesta o una herramienta larga. El intervalo es 0.9 × el TTL de la marca de caché más reciente (270s para la caché de conversación de 5m). Cada ping es un precalentado de caché (`max_tokens: 0`, solo lectura de caché, sin salida). El número de pings por espera se calcula con el precio del modelo y las esperas propias de la sesión (respuestas, trabajo en segundo plano y herramientas aprendidas por separado), acotado a `(cache_write − cache_read) / cache_read × tail share` pings, a dos pings hasta que se midan tres esperas de un tipo y a la espera más larga vista de ese tipo; un despertar programado conocido se cubre cuando compensa. No se envía ping cuando la siguiente petición va a comprimir o recortar la conversación, y un ping que falla la caché o recibe límite de tasa detiene el mantenimiento de la caché. `/info` informa los pings enviados, su costo y el último presupuesto. Solo se hacen pings a proveedores con política de mantenimiento de la caché; a través de `octohub:` (>= 0.16.3) el hub precalienta solo la vía que sirvió la conversación, cuando su proveedor tiene política. |

```toml
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false
```

## Interfaz de usuario

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `enable_markdown_rendering` | bool | `true` | Formatea las respuestas de la IA con renderizado markdown. |
| `markdown_theme` | string | `"default"` | Tema: `"default"`, `"dark"`, `"light"`, `"ocean"`, `"solarized"`, `"monokai"` |
| `max_session_spending_threshold` | f64 | `0.0` | USD gastados desde el último punto de control aceptado; la CLI interactiva pregunta si continuar y con tubería/ACP/WebSocket se rechaza. `0.0` = sin límite. |
| `max_request_spending_threshold` | f64 | `0.0` | Límite de gasto por petición. Detiene la ejecución al superarlo. `0.0` = sin límite. |
| `max_identical_rounds` | usize | `10` | Parada dura para bucles de herramientas desbocados: cuando tantas rondas seguidas repiten llamadas y resultados ya vistos desde el último resultado nuevo (otra vez la ronda anterior o un ciclo por unas pocas), el turno termina con un aviso en lugar de otra petición al modelo. `0` = desactivado. Obligatorio en el archivo; la actualización a la versión 32 lo añade con el valor del antiguo `supervisor.max_identical_rounds`. |

```toml
enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
```

## Activación automática de capacidades

| Campo | Tipo | Predeterminado | Descripción |
|---|---|---|---|
| `auto_capabilities` | bool | `true` | Activa capacidades automáticamente con los mensajes del usuario. Desactívalo para exigir llamadas manuales `capability(action="enable")`. |

```toml
# Root keys must precede the first table header.
auto_capabilities = true
```

## `plugins`

Un plugin es un programa aparte que participa en el bucle del agente. Octomind le envía un evento en puntos fijos (inicio de
sesión, cada prompt, antes y después de las llamadas de herramientas, el fin de un turno, etc.) y aplica los efectos con los que
responde. La lista es opcional; ausente o vacía significa un bucle de agente simple. Consulta [Plugins](../usage/14-supervisor.es.md)
para saber cómo octomind los arranca y supervisa.

La plantilla incluida `config-templates/default.toml` tiene `plugins = []`. Una configuración **nueva**, creada en el primer arranque o con
`octomind config`, lista una entrada, Besydr (un array en línea, porque las claves raíz deben ir antes de la primera cabecera de tabla):

```toml
plugins = [
	{ name = "besydr", type = "stdio", command = "besydr", args = ["connect"], install_manifest = "https://cdn.besydr.com/latest.json", install_key = "uU5IoojVdfJZj5/fU4JQE8CXnmYXNBGo5nyLgWcNNrw=" },
]
```

Si `besydr` no está instalado, octomind lo descarga en el primer uso desde la versión firmada que nombra la entrada y nunca
lo actualiza por su cuenta. Para funcionar sin él, pon `enabled = false` en la entrada o quítala. Las entradas también pueden
escribirse como tablas `[[plugins]]`, por ejemplo en un archivo de configuración dividido.

| Campo | Tipo | Predeterminado | Descripción |
|---|---|---|---|
| `name` | string | obligatorio | Nombre único, usado en avisos y registros. Un nombre duplicado es un error de validación. |
| `type` | enum | obligatorio | `"stdio"` (octomind arranca el programa y habla por su entrada y salida estándar), `"socket"` (un socket Unix local; no admitido en Windows) o `"http"` (octomind envía cada mensaje por POST a una URL). |
| `command` | string | ausente | Programa que arrancar. Obligatorio para `stdio`; en `socket` se arranca solo cuando nada responde en `path`. |
| `args` | string array | `[]` | Argumentos de `command`. |
| `path` | string | ausente | Ruta del socket. Obligatorio para `socket`. |
| `url` | string | ausente | Endpoint, que empiece por `http://` o `https://`. Obligatorio para `http`. |
| `headers` | string map | `{}` | Cabeceras de petición extra para `http`. Los valores admiten `{{ENV:KEY}}`. |
| `enabled` | bool | `true` | Pon `false` para conservar la entrada sin arrancar el plugin. |
| `roles` | string array | `[]` | Roles a los que se aplica; vacío significa todos. Una entrada coincide con la etiqueta exacta del agente en marcha o nombra su espacio de nombres, así que `developer` cubre también `developer:acme`. |
| `timeout_seconds` | u64 | ausente | Límite superior en segundos de lo que octomind espera la respuesta a un evento sin saber del plugin, de `1` a `3600`. Un plugin declara ese tiempo por evento (30 segundos para los que no declare y para el handshake); con esto definido, se aplica el valor menor. |
| `install_manifest` | string | ausente | URL `https://` de un manifiesto de versión firmado. Cuando `command` no está instalado, octomind descarga de ahí el programa para esta máquina. Solo para `stdio` y `socket`; requiere `command` e `install_key`. |
| `install_key` | string | ausente | Clave pública Ed25519 (base64 de 32 bytes) con la que debe firmarse el manifiesto. Requiere `install_manifest`; cada uno es inválido sin el otro. |

Las claves desconocidas de una entrada se rechazan. Cuando un plugin no puede arrancarse o no responde, octomind sigue sin él
y muestra un aviso. Tras 3 eventos seguidos fallidos o sin respuesta, pausa el plugin 30 segundos y lo vuelve a probar.
Cada intento fallido duplica la pausa, hasta un máximo de 10 minutos (ver
[Fallos](../integration/05-plugins.es.md#fallos)). Los ajustes propios de Besydr están en su archivo de configuración, no aquí: consulta
[la configuración de Besydr](https://besydr.com/docs/configuration).

## `[model]`

El perfil completo del modelo principal y la base de la herencia. Los perfiles persistentes de rol y compresión usan los
mismos campos; las anulaciones de taps y flujos que solo cambian el nombre conservan los parámetros heredados.

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `name` | string | `"octohub:auto"` | Identificador de modelo con proveedor |
| `reasoning_effort` | enum | `"medium"` | `"none"`, `"low"`, `"medium"`, `"high"`, `"xhigh"` o `"max"`. `"none"` pide no razonar y apaga el razonamiento donde el proveedor tiene interruptor (Alibaba, DeepSeek, Z.AI, OpenRouter, OpenAI); es el valor predeterminado de `[compression.model]`, cuya salida es un resumen, no una decisión |
| `max_tokens` | u32 | `32768` | Máximo de tokens de salida; `0` usa el comportamiento del proveedor |
| `max_retries` | u32 | `1` | Reintentos al proveedor |
| `retry_timeout` | u64 | `30` | Base del retroceso exponencial en segundos |
| `request_timeout_seconds` | u64 | `300` | Plazo total por intento de petición HTTP/WebSocket; `0` lo desactiva |
| `stream_timeout_seconds` | u64 | `0` | Límite de inactividad de respuesta SSE/WebSocket; `0` lo desactiva; nunca amplía el plazo total |
| `request_transport` | enum | `"websocket"` | `"websocket"` o `"http"`. Se aplica solo a modelos `octohub:` y `chatgpt:`; los demás proveedores lo ignoran. Obligatorio en el archivo; la migración v26 lo añade como `"websocket"` |

`request_transport` se aplica a toda llamada a modelos `octohub:` y `chatgpt:`, incluidas las de compresión
que lo hereden. Pon `request_transport = "http"` para no usarlo. Los errores de WebSocket no recurren en silencio
a HTTP ni reproducen una petición. La biblioteca deriva la URL WebSocket de Octohub de la URL base HTTP(S) existente,
conservando hosts y puertos privados; no hace falta otro ajuste de endpoint.

Llamadas WebSocket a ChatGPT: cada evento de respuesta recibido o ping/pong reinicia el temporizador de inactividad; esperar la
conexión de la sesión no lo consume. El establecimiento de la conexión tiene su propio plazo.

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
stream_timeout_seconds = 0
request_transport = "websocket"
```

## `[capabilities]`

Mapa de nombre de capacidad a anulación de proveedor. Lo usan los agentes de tap para enviar capacidades concretas a distintos proveedores.

```toml
[capabilities]
codesearch = "octocode"  # uses capabilities/codesearch/octocode.toml
```

Tipo: mapa de cadenas a cadenas; por defecto `{}`. Cada clave apunta a un archivo TOML de proveedor dentro del directorio `capabilities/`
del tap.

## `[taps]`

Mapa cadena a cadena, por defecto `{}`, de etiqueta de agente de tap a nombre de modelo. Una clave es una etiqueta (`"acme:reviewer"`) o un espacio de nombres
(`"acme"`, el agente base y toda variante sin clave propia); una etiqueta exacta prevalece sobre su espacio de nombres. Cambia
solo `name`; los demás parámetros vienen del perfil principal antes de cualquier anulación de rol.

```toml
[taps]
"developer" = "ollama:glm-5.3"
"assistant" = "openai:gpt-5.6-luna"
```

**Prioridad (gana la más alta):** anulación explícita en ejecución > `[roles.model]` del rol activo > asignación por nombre de tap >
`[model]`.

1. Opción `--model` de la CLI (si se da)
2. El `model` que declara el rol o manifiesto del agente (para `developer`, el modelo de rol del manifiesto)
3. Perfil `[model]` principal: su `name` se sustituye por la asignación de tap que coincida, si la hay

`[taps]` solo se aplica a agentes de tap. Los roles simples resuelven `[roles.model]` directamente contra `[model]`.

## `[[roles]]`

Define roles propios que sustituyen o amplían los agentes de los taps.

| Campo | Tipo | Obligatorio | Descripción |
|-------|------|----------|-------------|
| `name` | string | sí | Identificador del rol (p. ej. `"developer"`, `"assistant"`) |
| `system` | string | sí | Prompt de sistema. Admite variables de plantilla. |
| `welcome` | string | sí | Mensaje de bienvenida al empezar la sesión. Admite variables de plantilla; usa `""` para no mostrar nada. |

Las entradas de rol incluidas están abajo; las cadenas `system` completas están en la plantilla enlazada. Ninguna de estas tres
declara una anulación de modelo. `system` y `welcome` son cadenas obligatorias, sin valor genérico para un rol nuevo.

| Nombre | Propósito de system / welcome | `server_refs` | `allowed_tools` |
|---|---|---|---|
| `task_refiner` | Afina la petición real del usuario; bienvenida `""`. | `[]` | `[]` |
| `task_researcher` | Reúne contexto acotado; bienvenida `""`. | `["filesystem"]` | `["view"]` |
| `reduce` | Conserva el historial de arquitectura; bienvenida `""`. | `[]` | `[]` |

### `[roles.model]`

Perfil de modelo parcial opcional del rol. Cada campo omitido hereda su valor de `[model]`. El ejemplo de abajo
cambia solo el nombre y el nivel de razonamiento.

### `[roles.mcp]`

Configuración MCP del rol. Omitir toda la tabla da listas vacías; si la tabla está, ambas listas son
obligatorias. Los valores de fábrica varían según el rol, como se ve arriba.

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `server_refs` | string[] | `[]` | Nombres de servidores MCP que activar para este rol |
| `allowed_tools` | string[] | `[]` | Patrones de acceso a herramientas. Vacío = todas. Admite comodines: `"core:*"`, `"filesystem:view"` |

```toml
[[roles]]
name = "assistant"
system = """
You are helpful and knowledgeable assistant.
Working directory: {{CWD}}
"""
welcome = "Hello! Ready to code. Working in {{CWD}} (Role: {{ROLE}})"

[roles.model]
name = "openai:gpt-5.6-sol"
reasoning_effort = "high"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime", "filesystem"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*", "filesystem:*"]
```

## `[mcp]`

Configuración global de MCP (Model Context Protocol).

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `allowed_tools` | string[] | `[]` | Límite exterior de herramientas para todos los roles y todos los servidores que actives durante una sesión; un servidor sin ninguna herramienta permitida nunca arranca. Vacío = sin límite. |
| `code_mode` | bool | `true` | Activado: las herramientas MCP externas (stdio/http) no se envían al modelo como definiciones; la herramienta integrada `code` las lista por firma y el modelo las llama desde scripts, en toda sesión conceda lo que conceda el rol. Desactivado: cada herramienta se envía como definición y no existe la herramienta `code`. |
| `async_yield_seconds` | integer | `0` | Cuántos segundos puede correr una llamada a un servidor MCP, una herramienta del proyecto o `code` antes de que su ronda se responda sin ella. La llamada sigue como trabajo de la sesión y su resultado llega al modelo al terminar. `0` = desactivado: una llamada retiene su turno hasta volver, y una tarea de servidor que devuelva la llamada de una sesión corre igualmente como trabajo en segundo plano. Ver [Llamadas de herramientas de larga duración](../usage/07-mcp-tools.es.md#llamadas-de-herramientas-de-larga-duración). |
| `async_max_wait_seconds` | integer | `600` | Lo máximo que una llamada `wait` espera el resultado de una llamada en marcha, en segundos (1 a 86400). Solo se lee cuando `async_yield_seconds` no es `0`. |

### `[[mcp.servers]]`

Definiciones de servidores MCP. Se admiten tres tipos: `builtin`, `http`, `stdio`.

**Servidores integrados** (declarados en la plantilla; se activan mediante referencias de rol o `auto_bind` exacto, sin proceso
externo):

| Servidor | Herramientas | Descripción |
|--------|-------|-------------|
| `core` | `recall` (cuando la atención o el gobierno están activados) | Recuperación de memoria de sesión; el gobierno está activado por defecto |
| `orchestration` | `tap`, `schedule`, `monitor` | Delegación, mensajes programados y monitorización de flujos de eventos |
| `runtime` | `mcp`, `skill`, `capability` | Cambiar servidores, habilidades y capacidades durante una sesión |

> **`filesystem` no se declara aquí.** Es un servidor `stdio` externo respaldado por octofs y aportado por capacidades de taps. La disponibilidad de herramientas viene del servidor externo instalado. `/mcp full` muestra los esquemas autoritativos del servidor instalado.

### Campos comunes de servidor

| Campo | Tipo | Obligatorio | Descripción |
|-------|------|----------|-------------|
| `name` | string | sí | Identificador único del servidor |
| `type` | string | sí | `"builtin"`, `"http"` o `"stdio"` |
| `timeout_seconds` | u64 | sí | Tiempo de espera por operación; el progreso de la llamada reinicia este plazo de inactividad y queda en pausa mientras el usuario responde una elicitación MCP (plantilla: 30) |
| `tools` | string[] | sí | Filtro de herramientas. Vacío = todas. Admite comodines como `"github_*"`. |
| `auto_bind` | string[] | no; ausente | Nombres de rol exactos para los que incluir automáticamente este servidor. |

### Campos de servidor HTTP

| Campo | Tipo | Obligatorio | Descripción |
|-------|------|----------|-------------|
| `url` | string | sí | URL del endpoint del servidor |
| `headers` | string map | no; `{}` | Cabeceras enviadas en cada petición. Los valores admiten marcadores `{{ENV:KEY}}`. Una cabecera `Authorization` configurada desactiva el descubrimiento OAuth. |

> **Autenticación:** configura una cabecera `Authorization` estática para tokens bearer o claves de API. Sin ella, Octomind usa MCP Authorization Discovery (RFC 9728), se registra mediante CIMD/DCR y se autentica con PKCE.

### Campos de servidor stdio

| Campo | Tipo | Obligatorio | Descripción |
|-------|------|----------|-------------|
| `command` | string | sí | Ejecutable que arrancar |
| `args` | string[] | sí | Argumentos del comando; usa `[]` si no hay |
| `env` | string map | no; `{}` | Entradas de entorno del proceso hijo; los valores admiten `{{ENV:KEY}}` |
| `cwd` | string | no; ausente | Directorio de trabajo del hijo; si se omite hereda el de Octomind (los plugins pueden fijar su raíz) |

La plantilla declara `core`, `runtime` y `orchestration`, cada uno con `type = "builtin"`, `timeout_seconds =
30` y `tools = []`. Las entradas HTTP/stdio son ejemplos comentados, no valores activos. Los tiempos deben estar entre 1 y 3600 segundos.
Los servidores enlazados automáticamente ganan además `server_refs` y, si hay restricciones, un permiso `server:*` en el rol fusionado. Los ejecutables
de `.agents/tools/` también se convierten en herramientas; no declaras un servidor para ellos.

```toml
[mcp]
allowed_tools = []
code_mode = true

[[mcp.servers]]
name = "search"
type = "http"
url = "http://localhost:9000/mcp"
headers = { Authorization = "Bearer {{ENV:MY_MCP_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]

[[mcp.servers]]
name = "files"
type = "stdio"
command = "octofs"
args = []
env = { PROJECT_LABEL = "demo" }
cwd = "."
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

El ejemplo HTTP necesita tu endpoint en marcha y `MY_MCP_TOKEN`; el stdio necesita `octofs` instalado. Inspecciona lo que
está realmente activado dentro de una sesión:

```text
/mcp full
```

## `[[hooks]]`

Escuchadores HTTP de webhooks que pasan las cargas por scripts e inyectan su salida en las sesiones.

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `name` | string | obligatorio | Identificador único del hook |
| `bind` | string | obligatorio | Dirección del servidor HTTP (p. ej. `"0.0.0.0:9876"`) |
| `script` | string | obligatorio | Ruta al script ejecutable |
| `timeout` | u64 | `30` | Tiempo de espera del script en segundos (1-3600) |

```toml
[[hooks]]
name = "github-push"
bind = "0.0.0.0:9876"
script = "/tmp/octomind-hook.sh"
timeout = 30
```

La plantilla no tiene hooks activos. Para probar el ejemplo, crea su script, añade el TOML anterior, arranca y envía una
carga (el último comando va en otra terminal):

```bash
printf '#!/bin/sh\ncat\n' > /tmp/octomind-hook.sh
chmod +x /tmp/octomind-hook.sh
echo "Wait for webhook messages" | octomind run --name hooks-demo --daemon --format jsonl --hook github-push
curl --data 'Summarize the current task status' http://127.0.0.1:9876/
```

## `[[commands]]`

Comandos de sesión propios que se lanzan con `/run <name>`. Cada entrada delega en un rol por ACP: el modelo, el prompt
de sistema y la configuración MCP están en `[[roles]]`, no aquí. `name` es lo que escribes después de `/run`. Consulta la tabla de
campos de abajo, incluidos los obligatorios `input_mode` / `output_mode` / `output_role`.

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

La plantilla trae solo el comando `reduce` mostrado arriba. Ejecútalo dentro de una sesión existente:

```text
/run reduce
```

> Los **flujos de IA de varios pasos** ya no se definen en esta configuración. Usa la CLI externa: `octomind workflow <file.toml>`; consulta [doc/usage/09-workflows.md](../usage/09-workflows.es.md).

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `name` | string | obligatorio | Nombre del comando, escrito tras `/run` |
| `description` | string | obligatorio | Descripción legible (se usa en la ayuda y MCP) |
| `command` | string | obligatorio | Comando ACP que ejecutar: `"octomind acp <role_name>"` (se sirve dentro del proceso de la sesión) u otro programa que hable ACP por stdio (se arranca como proceso hijo) |
| `workdir` | string | `"."` | Directorio de trabajo (relativo al de la sesión). El único campo opcional. |
| `input_mode` | string | **obligatorio** | Cómo se alimenta la entrada: `"last"`, `"all"`, `"summary"` |
| `output_mode` | string | **obligatorio** | Cómo afecta la salida a la sesión: `"none"`, `"append"`, `"replace"`, `"last"`, `"restart"` |
| `output_role` | string | **obligatorio** | Rol de los mensajes de salida: `"assistant"`, `"user"` |

> `input_mode`, `output_mode` y `output_role` **no tienen valor predeterminado**: la carga de la configuración falla si se omite alguno. Solo `workdir` es opcional.

## Migrar agentes antiguos

La versión 36 quita el ejemplo `[[agents]]` de fábrica. Los comandos ACP propios y los retornos síncronos de herramientas no tienen
equivalente automático: conserva su comando y workdir, migra a quienes los llaman y después elimina las entradas.
No se añade ningún permiso de tap automáticamente. Para delegar por roles, consulta [roles de tap](../use-cases/05-multi-agent-delegation.es.md).

## `[[prompts]]`

Plantillas de prompt reutilizables accesibles con `/prompt <name>`.

| Campo | Tipo | Obligatorio | Descripción |
|-------|------|----------|-------------|
| `name` | string | sí | Identificador del prompt |
| `description` | string | no | Texto opcional mostrado en la lista de `/prompt` |
| `prompt` | string | sí | Texto del prompt inyectado en la sesión |

```toml
[[prompts]]
name = "review"
description = "Request code review with focus on best practices"
prompt = """Please review the code above focusing on:
- Code quality and best practices
- Security considerations
- Performance implications"""
```

La plantilla trae `review`, `explain`, `optimize`, `test` y `debug`, cada uno con su descripción y su texto
en [default.toml](../../config-templates/default.toml). No hay valor genérico para `name` ni `prompt`;
`description` queda ausente si se omite. El texto se inyecta literalmente, sin sustituir variables.

```text
/prompt review
```

## `[skills]`

Activación y validación automáticas de habilidades.

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `auto_activation` | bool | `true` | Activa la activación declarativa por reglas (comprueba en cada mensaje del usuario) |
| `activation_advice` | bool | `true` | Sugiere habilidades relevantes cuando no se activó ninguna y el modelo puede usar la herramienta `skill` |
| `auto_validation` | bool | `false` | Activa la ejecución de scripts de validación al final de los turnos del asistente |
| `activation_timeout` | u64 | `3` | Reservado. Las reglas se evalúan en el proceso (no hace falta tiempo de espera) |
| `validation_timeout` | u64 | `60` | Segundos por script de validación. `0` = sin límite |
| `max_retries` | u32 | `3` | Máximo de reintentos de validación por habilidad antes de rendirse |

```toml
[skills]
auto_activation = true
activation_advice = true
auto_validation = false
activation_timeout = 3
validation_timeout = 60
max_retries = 3
```

> **Alcance de `auto_validation`:** esta marca controla solo los scripts `validate` declarados en los archivos `SKILL.md`. **No** controla el sistema aparte de `[[validator]]` de salvaguardas en `.agents/guardrails.toml`: esos validadores de fin de turno se ejecutan siempre, sea cual sea este ajuste.

## `[timing]`

Calibración por persona de la estimación de tiempo humano y energía de `/report`. Los valores predeterminados son suposiciones iniciales; consulta
[Tiempo humano y energía](../usage/05-sessions.es.md#tiempo-humano-y-energía) para el modelo, sus fuentes y el
procedimiento de calibración. Las velocidades de lectura, revisión y escritura y los umbrales de avisos son valores de investigación fijos en
[timing.rs](../../src/session/timing.rs), no configuración.

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `think_overhead_min` | f64 | `1.5` | Tiempo de pensar añadido a la estimación de lectura y escritura de cada turno, en minutos |
| `deliberation_factor` | f64 | `2.0` | Tope del tiempo activo antes de una entrada, como múltiplo de la estimación del turno |
| `attention_window_min` | f64 | `30.0` | Minutos tras tu última entrada en los que una ejecución de agente acumula tiempo de espera |
| `review_weight` | f64 | `2.0` | Energía por minuto leyendo código, respecto al diálogo, escribir especificaciones y comprobar comportamientos (peso 1) |
| `wait_weight` | f64 | `0.25` | Energía por minuto de espera atendida |
| `switch_cost_dhe` | f64 | `0.05` | Costo de energía de un cambio entre sesiones paralelas, en DHE |

```toml
[timing]
think_overhead_min = 1.5
deliberation_factor = 2.0
attention_window_min = 30.0
review_weight = 2.0
wait_weight = 0.25
switch_cost_dhe = 0.05
```

Las configuraciones anteriores a la versión de esquema 20 ganan esta sección al actualizar; los valores ya presentes se conservan.

## `[compression]`

Sistema de compresión automática del contexto.

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `knowledge_retention` | usize | `25` | Máximo de entradas de conocimiento crítico que se conservan entre compresiones |
| `analysis_findings_max_tokens` | usize | `6000` | Presupuesto estricto de tokens para hallazgos de análisis retenidos; `0` desactiva la retención |
| `threshold` | usize | `120000` | Disparador base de la compresión automática en tokens; `0` desactiva las comprobaciones automáticas, aunque `/done` puede forzarla |
| `idle` | bool | `true` | Cuando envías un mensaje después de que haya caducado la caché de prompts del proveedor, comprime primero si el cálculo de costo dice que ahorra dinero |
| `plan` | bool | `true` | Después de que un plugin confirme una tarea completa y quede otra en el plan, considera un plegado temprano con las comprobaciones habituales de costo y seguridad |

El disparador se adapta dentro de un turno largo: cada compresión lo eleva geométricamente, con tope bajo el techo utilizable,
y tu siguiente mensaje lo restablece. Por eso la compresión puede esperar más allá de `threshold`.

> **La profundidad se calcula, no se configura.** Cuando la compresión es elegible, cuánto profundiza cada una se deriva en cada ciclo del ritmo de crecimiento medido de la sesión y el techo de contexto: el menor entre `max_session_tokens_threshold` (ver Rendimiento y límites) y la ventana utilizable del modelo de sesión. La proporción resultante siempre cae en [2.0, 16.0].

### `[compression.attention]`

Registro opcional de estilo PACT alrededor de la compresión: anota de dónde salió cada evidencia y protege el estado de la
tarea actual.

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `enabled` | bool | `false` | Activa la selección y el renderizado de evidencias causales etiquetadas por procedencia |
| `validator` | bool | `true` | Rechaza compactaciones opcionales cuyas unidades plegadas tengan atribución inválida |
| `telemetry` | bool | `true` | Guarda un registro de la decisión de compresión, sin contenido, junto al archivo sin pérdidas |

### `[compression.attention.governance]`

| Campo | Tipo | Predeterminado | Descripción |
|---|---|---|---|
| `enabled` | bool | `true` | Conserva los fijados de tarea y el frente activo del runtime durante la compactación. |
| `verify_hash` | bool | `true` | Comprueba los hashes de gobierno antes de confirmar la compactación. |

```toml
[compression.attention]
enabled = false
validator = true
telemetry = true

[compression.attention.governance]
enabled = true
verify_hash = true
```

Mantén las claves escalares de `[compression]` antes de las cabeceras anidadas `[compression.attention]` y `[compression.model]`; TOML asigna
los escalares posteriores a la tabla anidada más reciente.

### `[compression.model]`

Modelo usado para las decisiones de compresión y la generación de resúmenes.

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `name` | string | `"octohub:auto"` | Nombre del modelo de compresión |
| `reasoning_effort` | enum | `"none"` | Anulación del nivel de razonamiento; la compresión produce resúmenes, no decisiones, así que el valor de fábrica desactiva el razonamiento donde se admite |
| `max_tokens` | u32 | `32000` | Máximo de tokens para decisión y resumen |
| `max_retries` | u32 | `1` | Reintentos |
| `retry_timeout` | u64 | `30` | Base del retroceso de reintentos (segundos) |
| `request_timeout_seconds` | u64 | `300` | Plazo total por intento de petición HTTP/WebSocket; `0` lo desactiva |
| `stream_timeout_seconds` | u64 | `0` | Límite de inactividad SSE/WebSocket; `0` lo desactiva; nunca amplía el plazo total |
| `request_transport` | enum | `"websocket"` | `"websocket"` o `"http"` (solo octohub y chatgpt) |

```toml
[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
idle = true
plan = true

[compression.model]
name = "octohub:auto"
reasoning_effort = "none"
max_tokens = 32000
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

## Campos analizados ausentes de la plantilla activa

Octomind también lee los campos de abajo, aunque la plantilla no los define. Rellena él mismo `role_map`,
`runtime_output_mode`, `working_directory` y `config_path` durante la ejecución; no puedes definirlos en TOML.

| Ruta | Tipo | Si se omite | Significado |
|---|---|---|---|
| `system` raíz | optional string | Ausente | Prompt serializado antiguo; los prompts de sesión siguen saliendo de los roles. Solo se menciona en comentarios de la plantilla; ponlo antes de cualquier tabla. |
| `roles.model` | perfil parcial o cadena de modelo | Hereda el perfil principal | Se aceptan todos los campos de `[model]`; los roles de la plantilla lo omiten. |
| `mcp.servers.auto_bind` | optional string array | Sin enlace automático | Activación por rol o etiqueta exactos. |
| `mcp.servers.env` (stdio) | string map | `{}` | Anulaciones de entorno del hijo. |
| `mcp.servers.cwd` (stdio) | optional string | Hereda el directorio de trabajo | Directorio del proceso hijo. |
| `commands.workdir` | string | `"."` | Directorio de ejecución relativo al de la sesión. |
| `compression.decision` antiguo | perfil parcial | Solo se usa si falta `compression.model` | La normalización de carga lo asigna a `[compression.model]`; una cadena `model` anidada pasa a `name`. |
| Campos planos antiguos de modelo en raíz o rol | Mismos tipos que `[model]` | Rellenan huecos del perfil anidado | `reasoning_effort`, `max_tokens`, `max_retries`, `retry_timeout`, `request_timeout_seconds`, `stream_timeout_seconds`, `request_transport`. |
| `registry.cache_ttl_hours` | u64 | `24` | Intervalo de refresco de manifiestos, descrito abajo. |
| `registry.tap`, `registry.ref` | string | obligatorio; la plantilla los define | Tap integrado y la revisión que se sirve, descritos abajo. |

La cadena raíz `model` y los parámetros planos históricos son entradas de migración y normalización, no el formato de salida de la versión 12;
usa `[model]`. Los tipos de compatibilidad `ProvidersConfig`/`OpenRouterConfig` de `src/config/providers.rs`
no son campos del `Config` cargado; no permiten guardar credenciales en TOML.

`temperature`, `top_p` y `top_k` están obsoletos desde la versión 34 de la configuración. Se ignoran y se informan como
obsoletos al cargar; `octomind config --upgrade` los quita y se eliminarán en una versión futura.

## `[registry]`

Controla la caché de los manifiestos de agentes obtenidos de los taps. Los orígenes del registro se gestionan con `octomind tap
<user/repo> [path]` y `octomind untap <user/repo>`.

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `cache_ttl_hours` | u64 | `24` | Cuánto se guarda en caché un manifiesto de tap antes de volver a comprobar. |
| `tap` | string | ninguno; obligatorio, la plantilla pone `"muvon/tap"` | El tap integrado, en forma `user/repo`. Siempre se carga, después de los que añadas con `octomind tap`, y no puede añadirse ni quitarse con ese comando. |
| `ref` | string | ninguno; obligatorio, lo define la plantilla | Rama, etiqueta o commit del tap integrado que se sirve. Los taps que añadas siguen su rama predeterminada. Octomind no tiene respaldo integrado para ninguna de las dos claves; las escribe la actualización de configuración. |

Los manifiestos obtenidos se guardan en `<data>/agents/<tag>.<source>.toml`, con el `:` de una etiqueta de variante escrito como `_`, donde `<source>` es el tap y, en el tap integrado, también el `ref`. Dentro del TTL se sirve el manifiesto en caché
de inmediato. Una vez superado el TTL, Octomind sigue usando la copia en caché y obtiene la última versión en
segundo plano. Consulta [Sistema de taps](../integration/04-tap-system.es.md) para el comportamiento del registro.

```toml
[registry]
cache_ttl_hours = 24
tap = "muvon/tap"
ref = "<branch|tag|commit>"
```

## Salvaguardas (`.agents/guardrails.toml`)

Este archivo de proyecto aparte lo analiza `src/config/guardrails.rs`; ninguna de estas claves va en la configuración principal. Cada
tabla es un array opcional, vacío por defecto. La guía de funcionamiento completa y ejemplos de scripts están en
[Salvaguardas](../usage/18-guardrails.es.md).

| Tabla | Claves obligatorias (cadena) | Claves opcionales (tipo; predeterminado) | Significado |
|---|---|---|---|
| `[[pipe]]` | `name`, `command` | `match` (cadena regex; ausente), `when` (`first`/`any`; `any`), `roles` (array de cadenas; `[]`) | Transforma la entrada antes del modelo. |
| `[[guard]]` | `match`, `message` | `has` (cadena o array de cadenas; `[]`), `when` (array de cadenas; `[]`) | Deniega llamadas de herramientas coincidentes según condiciones de capacidad o historial. |
| `[[hook]]` | `script` | `match` (cadena objetivo; ausente), `result` (cadena regex; ausente), `on` (`success`/`error`/`any`; `any`) | Procesa resultados de herramientas. |
| `[[validator]]` | `name`, `script` | `match` (regex del mensaje final; ausente), `when` (array de cadenas; `[]`), `roles` (array de cadenas; `[]`) | Valida turnos del asistente. |

Las condiciones `when` de guards y validadores usan `+target` (usado) o `-target` (no usado). Un filtro de rol aquí coincide con la etiqueta exacta del agente en marcha
o nombra su espacio de nombres (`developer` cubre `developer:acme`). El `auto_bind` de MCP de la configuración principal sigue siendo solo por coincidencia exacta. El `[[hook]]` de proyecto es distinto del
escuchador HTTP `[[hooks]]` de la configuración principal.

```toml
# .agents/guardrails.toml
[[guard]]
match = 'shell(command=^rm\s+-rf)'
message = "Recursive force deletion is blocked in this project."
```

## Variables de plantilla

Estas variables se sustituyen en los campos `system` y `welcome` de los roles al expandir el prompt:

| Variable | Descripción |
|----------|-------------|
| `{{CWD}}` | Directorio de trabajo actual |
| `{{ROLE}}` | Nombre del rol activo |
| `{{DATE}}` | Fecha actual |
| `{{SHELL}}` | Shell del usuario |
| `{{OS}}` | Sistema operativo |
| `{{BINARIES}}` | Herramientas binarias disponibles |
| `{{GIT_STATUS}}` | Estado del repositorio Git |
| `{{GIT_TREE}}` | Árbol de archivos del proyecto |
| `{{README}}` | Contenido del README.md de la raíz del proyecto |
| `{{CONTEXT}}` | Paquete de contexto del proyecto (README, estado Git, árbol rastreado) |
| `{{SYSTEM}}` | Información actual del sistema (shell, SO, directorio de trabajo, binarios) |

> **`{{HOME}}` no se sustituye aquí.** Solo lo resuelve el listado del comando `octomind vars`, no los prompts `system`/`welcome`. Usar `{{HOME}}` en un prompt de rol deja el texto literal: usa una ruta absoluta o `{{CWD}}`.

```bash
octomind vars --preview
```

```toml
[[roles]]
name = "brief"
system = "Answer briefly. Working directory: {{CWD}}. Role: {{ROLE}}."
welcome = "Ready in {{CWD}}"

[roles.mcp]
server_refs = []
allowed_tools = []
```

```bash
octomind run brief
```

## Preguntas frecuentes

- **¿Por qué una anulación perdió campos?** Las entradas de array con el mismo nombre sustituyen entera la entrada anterior. Copia el
  rol, servidor o comando completo antes de cambiarlo; las tablas escalares como `[model]` se fusionan en profundidad.
- **¿Por qué falta una herramienta?** Revisa `server_refs` del rol, las etiquetas `auto_bind` exactas, `tools` del servidor y `allowed_tools` del rol,
  y después mira `/mcp full`. Una referencia de rol de la plantilla no instala un servidor externo.
- **¿Por qué se ignora un ajuste de compresión?** Las claves raíz de compression deben ir antes de sus cabeceras de tabla anidadas.
  Usa `[compression.model]`; `[compression.decision]` es solo un alias de carga antiguo cuando falta la tabla actual.
- **¿Por qué la validación rechazó una configuración corta?** Las configuraciones existentes son estrictas, no capas parciales sobre los
  valores integrados. Parte de la plantilla completa y divídela si hace falta.

## Mapa del código

Valores predeterminados y prompts largos: [default.toml](../../config-templates/default.toml). Carga y fusión:
[loading.rs](../../src/config/loading.rs), [merge.rs](../../src/config/merge.rs). Esquemas:
[config/mod.rs](../../src/config/mod.rs), [model.rs](../../src/config/model.rs), [roles.rs](../../src/config/roles.rs),
[mcp.rs](../../src/config/mcp.rs), [plugins.rs](../../src/config/plugins.rs),
[layer_trait.rs](../../src/session/layers/layer_trait.rs).

## Ver también

- [Referencia de la CLI](01-cli-reference.es.md)
- [Comandos de sesión](02-session-commands.es.md)
- [Variables de entorno](04-environment-variables.es.md)
- [Guía de configuración](../usage/03-configuration.es.md)
