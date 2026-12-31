# Configuración: modelos, roles y MCP en TOML

Configura en TOML los modelos, roles, herramientas y límites de ejecución de Octomind, con las ubicaciones de archivos, la fusión y las anulaciones.
Esta guía es para quien mantiene su propia configuración TOML y necesita conocer el orden de fusión.

## Crear e inspeccionar la configuración

Octomind crea la configuración predeterminada automáticamente cuando no existe ninguna configuración TOML. También puedes crearla o
inspeccionarla explícitamente:

```bash
octomind config             # create config.toml when absent
octomind config --show      # display key effective settings
octomind config --validate  # validate the merged configuration
octomind config --upgrade   # run the current migration explicitly
octomind configure          # interactive provider, credentials, and model setup
```

En el primer arranque interactivo de `octomind` u `octomind run` sin configuración, el asistente ofrece el hub de Octomind, tu propio
proveedor o saltar antes de escribir la plantilla. `octomind configure` edita solo los nombres de los modelos principal y de compresión
conservando comentarios y demás ajustes; las credenciales se guardan aparte en el `.env` de usuario. Si eliges tu propio proveedor, también ofrece configurar los modelos de Besydr, el programa que revisa el trabajo del agente, cuando Besydr está instalado.

La plantilla predeterminada está incrustada en el binario desde `config-templates/default.toml`. Las configuraciones antiguas se actualizan
automáticamente al cargar; una migración escribe una copia con versión junto al original antes de sustituirlo.

## Ubicación de los archivos

| Plataforma | Directorio de datos | Archivo de configuración principal |
|----------|----------------|------------------|
| macOS | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Linux | `~/.local/share/octomind/` | `~/.local/share/octomind/config/config.toml` |
| Windows | `%LOCALAPPDATA%/octomind/` | `%LOCALAPPDATA%/octomind/config/config.toml` |

El directorio de datos contiene además las sesiones guardadas, los registros, la caché y los taps. Dos variables de entorno
reubican la configuración y el estado:

| Variable | Efecto |
|----------|--------|
| `OCTOMIND_DATA_DIR` | Sustituye el directorio de datos de la plataforma para la configuración y el resto del estado persistente |
| `OCTOMIND_CONFIG_PATH` | Selecciona un archivo de configuración principal concreto; su padre pasa a ser el directorio de fusión de varios archivos |

Para una instalación persistente aparte, define el directorio de datos antes de arrancar Octomind:

```bash
OCTOMIND_DATA_DIR="$HOME/.local/share/octomind-demo" octomind config --show
```

Para cargar una configuración alternativa existente, usa su ruta absoluta. Se cargan también todos los TOML que la acompañan:

```bash
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

`OCTOMIND_CONFIG_PATH` no mueve las credenciales: el `.env` de usuario sigue en `<data-dir>/config/`. Los sockets y archivos PID
locales usan el directorio temporal o de ejecución del sistema, no `OCTOMIND_DATA_DIR`.

Con una ruta de configuración propia, `config --show` sigue etiquetando su salida con la ruta estándar y
`config --upgrade` apunta a esa ruta. La carga normal migra automáticamente el archivo propio elegido.

## Ajustes básicos

Los ajustes raíz de fábrica empiezan así. Edita estas claves existentes antes de cualquier cabecera de tabla TOML; no las añadas
debajo de `[model]`. Deja `version` en manos del sistema de migración.

```toml
version = 41
log_level = "info"
default = "assistant"
sandbox = false
telemetry = true
commit_attribution = "Co-Authored-By: Octomind <345424151+octomindat3am@users.noreply.github.com>"

mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
cache_keepalive_enabled = false

enable_markdown_rendering = true
markdown_theme = "default"
max_session_spending_threshold = 0.0
max_request_spending_threshold = 0.0
max_identical_rounds = 10
auto_capabilities = true
```

El valor `default` es la etiqueta que se usa cuando `octomind run` no recibe ninguna. `assistant` es el agente asistente global del tap integrado
`muvon/tap`. Un rol local en `[[roles]]` con el mismo nombre que un agente de tap tiene prioridad.

Lista los temas y elige uno con:

```bash
octomind config --list-themes
octomind config --markdown-theme dark
```

Para todos los campos raíz y sus reglas de validación, consulta la [Referencia de configuración](../reference/03-config-reference.es.md).

## Perfiles de modelo y propósitos

El propio Octomind llama a un modelo para dos cosas:

| Propósito | Configuración | Se usa para |
|---------|---------------|----------|
| `main` | `[model]` | La conversación de la sesión activa y el mantenimiento de su caché |
| `compression` | `[compression.model]` | Decisiones y resúmenes de compresión de la conversación |

`[model]` define todos los campos y los demás perfiles parten de él:

```toml
[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

`[compression.model]` y `[roles.model]` aceptan los mismos campos como anulaciones parciales; lo omitido hereda de
`[model]`. La plantilla incluida da a la compresión su propio perfil completo, con nombre `octohub:auto`. Un plugin como
Besydr elige sus modelos en su propia configuración, no aquí. Los dos modelos de Besydr son `octohub:auto` por defecto, que requiere iniciar sesión en el hub; cuando eliges tu propio proveedor, `octomind configure` ofrece configurarlos.

Los nombres de modelo deben usar `provider:model`. En la CLI interactiva, la precedencia del nombre de modelo es:

```text
runtime override > active role profile > tap model mapping > main [model]
```

Por ejemplo, tras configurar la credencial del proveedor:

```bash
octomind run -m 'openai:gpt-5.6-sol'
```

Esto cambia el nombre del modelo de la sesión. La compresión conserva su propio perfil; configúralo también al
dejar el hub de Octomind. Consulta [Proveedores de IA](04-providers.es.md#usa-tus-propias-claves).

## Roles y etiquetas

Un nombre selecciona una entrada local `[[roles]]` o, si no, un agente de tap con ese nombre. La etiqueta de un agente de tap es `<namespace>` para el agente base de un espacio de nombres (`developer`) o `<namespace>:<variant>` para una variante de un tap privado (`acme:reviewer`); `<namespace>:default` es el agente base. Consulta [Roles](06-roles.es.md)
para ejemplos completos, herencia de perfiles y permisos de herramientas.

## Servidores MCP

El registro predeterminado declara tres servidores MCP integrados:

| Servidor | Grupo de herramientas |
|--------|------------|
| `core` | `recall` cuando la atención de compresión o su gobierno están activados |
| `orchestration` | Herramientas de tap, programación y monitorización |
| `runtime` | Gestión de MCP, habilidades y capacidades |

Los servidores externos usan `http` o `stdio`. Para stdio, define `PROJECT_MCP_COMMAND` con la ruta absoluta del ejecutable de tu servidor MCP
instalado; este ejemplo supone que habla MCP por stdio sin argumentos. Añade a `args` los que necesite.
Exporta la ruta en el shell desde el que arrancarás Octomind (sustituye la ruta que aportes):

```bash
export PROJECT_MCP_COMMAND="/path/to/installed/mcp-server"
```

Guarda esta definición como `mcp-project.toml` en el directorio de configuración:

```toml
[[mcp.servers]]
name = "project_tools"
type = "stdio"
command = "{{ENV:PROJECT_MCP_COMMAND}}"
args = []
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Después arranca el rol correspondiente e inspecciona el servidor:

```bash
octomind run developer
```

```text
/mcp
```

`auto_bind` coincide con nombres de rol exactos. Para una referencia recién añadida,
añade además una concesión `project_tools:*` cuando el rol tiene una lista de permitidos no vacía. Registrar por sí solo no activa un servidor;
usa `auto_bind` o el `server_refs` del rol. Los valores de cabeceras HTTP admiten `{{ENV:KEY}}`; sin una cabecera
`Authorization` explícita, el cliente HTTP puede
usar el descubrimiento de autorización de MCP. Consulta [Herramientas MCP](07-mcp-tools.es.md) y la [Referencia de
configuración](../reference/03-config-reference.es.md#mcp) para configurar HTTP.

## Configuración en varios archivos

Octomind fusiona todos los archivos `*.toml` del directorio de configuración elegido:

1. `config.toml` se carga primero.
2. Los demás TOML normales se cargan por orden alfabético.
3. Los archivos `mcp-*.toml` se cargan al final; `mcp.toml` es un archivo normal.
4. Las tablas se fusionan de forma recursiva y los escalares posteriores sustituyen a los anteriores.
5. Los arrays de tablas se concatenan; las entradas con el mismo `name` se deduplican conservando la última.
6. Los demás arrays se sustituyen por el valor posterior.

Así, un archivo como `mcp-project.toml` es una anulación explícita de un servidor del mismo nombre declarado antes. La última
entrada de array con el mismo nombre sustituye la entrada entera, así que repite todos los campos obligatorios de servidor o rol. Solo el nombre literal
`config.toml` tiene prioridad, incluso con `OCTOMIND_CONFIG_PATH` definido.

Por ejemplo, pon esta anulación parcial en `settings.toml` junto a `config.toml` y valida el resultado fusionado:

```toml
log_level = "debug"

[model]
reasoning_effort = "high"
```

```bash
octomind config --validate
```

## Recargar un proceso en marcha (Unix)

Antes de enviar SIGHUP, confirma que el proceso en marcha es Octomind 0.80.2 o posterior. Las versiones anteriores pueden terminar
con SIGHUP. Si no puedes confirmar la versión en marcha, no envíes la señal.

Tras guardar los archivos de configuración, envía SIGHUP al proceso de Octomind:

```bash
kill -HUP <pid>
```

Al recibir SIGHUP, `octomind run` (interactivo y como daemon), `octomind acp` y `octomind server`
vuelven a leer el directorio de configuración original en el orden de fusión habitual, con las
anulaciones `-c` originales. Recargar no crea ni migra archivos ni relee `.env`.
Si el proceso rechaza una recarga, informa del motivo en stderr o en los registros del servicio
y mantiene activa la última configuración aceptada. Corrige los archivos y envía la señal otra vez.
Los modelos de rol predeterminados y configurados que cambien, las anulaciones de modelo `[taps]`
nuevas o cambiadas y los modelos de compresión explícitos nuevos o cambiados (`name` de `[compression.model]`)
deben pasar la misma comprobación local de credenciales que una sesión nueva. Quitar una anulación de modelo de tap
o de compresión explícita requiere reiniciar, porque el modelo al que
se recurre entonces puede depender de la definición de agente cargada al arrancar.
Las selecciones sin cambios no se vuelven a comprobar al publicar, y no se contacta
con ningún proveedor. Con la configuración repartida en archivos, termina de escribirlos todos antes de enviar la señal.

El mismo proceso sigue en marcha y las sesiones y conexiones WebSocket existentes
siguen abiertas. Las sesiones nuevas y la siguiente petición o turno de bandeja usan los cambios aceptados,
como modelos predeterminados, límites de petición y comandos configurados. Los turnos en curso
conservan su configuración.

Una sesión existente muestra un aviso cuando aplica la recarga, no cuando llega la señal.
La CLI lo escribe en stderr; JSONL y WebSocket envían una trama `status`,
y ACP envía una actualización de pensamiento del agente. El aviso nombra el modelo nuevo si cambió,
o el modelo que se mantuvo y por qué si la sesión no pudo cambiar. En la CLI, ese aviso
se resalta en amarillo cuando el color está activado.

Las transcripciones existentes conservan sus mensajes iniciales de sistema y bienvenida. Las elecciones de modelo
explícitas de sesión (incluidas `--model` y `/model`) y los modelos restaurados
de disco se conservan, igual que las anulaciones `/loglevel` de WebSocket (incluso al
cambiar de rol) y los modos de salida estructurada de WebSocket y ACP. Si un perfil nuevo
no puede imponer el esquema JSON de una sesión existente o su modelo de sustitución no supera
la validación de credenciales, la sesión mantiene su modelo y ajustes de petición
anteriores y adopta los demás ajustes recargables. Una recarga compatible posterior puede
actualizar el perfil. Los clientes WebSocket que usan `commands_v1` reciben un menú de comandos actualizado
en su siguiente enlace de sesión, no cuando llega la señal.

Reinicia para cambiar la pertenencia a roles o el rol predeterminado, las entradas de servidores MCP
(incluidas URL, comandos, herramientas y tiempos de espera), los permisos de herramientas de rol o globales,
el modo código, las asignaciones de capacidades o concesiones automáticas, o los interruptores de atención y gobierno
que afectan a las herramientas. El sandbox, las definiciones de plugins, la telemetría, el origen del tap
integrado, la dirección de escucha WebSocket, los orígenes permitidos y el token de conexión son
ajustes de arranque. Los cambios en `skills.auto_activation`, las definiciones de webhooks
(`[[hooks]]`) o `max_session_tokens_threshold` requieren también reiniciar; una recarga
que contenga alguno se rechaza entera. Recargar no reinicia las conexiones MCP
existentes ni reconstruye sus mapas de herramientas. Windows no admite esta señal.

## Anulaciones de taps y capacidades

`[capabilities]` elige un archivo de proveedor dentro de un tap. Cuando una capacidad no tiene anulación, su nombre de proveedor es
`default`:

```toml
[capabilities]
codesearch = "octocode"
```

`[taps]` cambia solo el nombre del modelo de un agente de tap; el resto del perfil de modelo principal se sigue heredando hasta que el perfil
del rol activo lo sustituya:

```toml
[taps]
"developer" = "ollama:glm-5.3"
```

Estos ejemplos requieren el archivo de proveedor de capacidad elegido en un tap y el modelo elegido en Ollama. Aplica cualquiera de las
anulaciones a la tabla existente y ejecuta:

```bash
octomind run developer
```

El tap integrado y la revisión que se sirve se definen con `tap` y `ref` de `[registry]`; consulta la [Referencia de configuración](../reference/03-config-reference.es.md).

## Instrucciones del proyecto y variables de plantilla

Cuando existe `AGENTS.md` en el directorio de trabajo, Octomind carga su contenido no vacío en una sesión nueva como instrucciones
del proyecto y expande los mismos marcadores que usan los textos `system` y `welcome` de los roles.

Por ejemplo, pon este texto en el `AGENTS.md` de tu proyecto:

```text
Working directory: {{CWD}}
Explain your proposed changes before editing files. Preserve unrelated changes.
```

| Marcador | Valor |
|-------------|-------|
| `{{CWD}}` | Directorio de trabajo actual |
| `{{ROLE}}` | Rol activo, o `unknown` cuando no se aportó rol a la expansión |
| `{{DATE}}` | Fecha y zona horaria actuales |
| `{{SHELL}}` | Información del shell actual |
| `{{OS}}` | Información del sistema operativo |
| `{{BINARIES}}` | Herramientas de desarrollo detectadas |
| `{{GIT_STATUS}}` | Estado de Git, o cadena vacía si no está disponible |
| `{{GIT_TREE}}` | Árbol de archivos del proyecto, o cadena vacía si no está disponible |
| `{{README}}` | Contenido del README raíz, o cadena vacía si no está disponible |
| `{{SYSTEM}}` | Información combinada de shell, SO, directorio y herramientas |
| `{{CONTEXT}}` | Contexto combinado de README, estado de Git y árbol de archivos |

Inspecciona los valores del contexto con:

```bash
octomind vars            # list names
octomind vars --preview  # preview values (-p)
octomind vars --expand   # print full values (-e)
```

`octomind vars` informa además de `{{HOME}}`, pero `{{HOME}}` no se expande en prompts de rol ni en `AGENTS.md`.
En cambio, la expansión de prompts de rol admite `{{ROLE}}`, mientras que el comando `vars` por sí solo no tiene rol activo que
listar.

## Solución de problemas

**¿Por qué se ignora un cambio de configuración?** Revisa los archivos posteriores del directorio de fusión y si la clave está bajo la
cabecera de tabla correcta. Valida tras editar:

```bash
octomind config --validate
octomind config --show
```

**¿Por qué mi credencial exportada pierde frente a otro valor?** El orden de carga es entorno del shell, `<data-dir>/config/.env` de usuario
y después el `.env` del directorio de trabajo; cada archivo posterior sustituye valores anteriores. Consulta [Proveedores de
IA](04-providers.es.md#precedencia-de-archivos-de-entorno) para ejemplos.

## Ver también

- [Referencia de configuración](../reference/03-config-reference.es.md): referencia completa de campos
- [Variables de entorno](../reference/04-environment-variables.es.md): variables de ejecución y credenciales
- [Proveedores de IA](04-providers.es.md): pasarelas de modelos y configuración de proveedores
- [Compresión](08-compression.es.md): comportamiento y configuración de la compresión
- [Plugin Besydr](14-supervisor.es.md): la lista `plugins` y lo que Besydr hace por octomind
- [Flujos de trabajo](09-workflows.es.md): configuración de flujos externos
