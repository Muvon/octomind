# Problemas habituales y solución de errores

Usa estas comprobaciones cuando fallen la instalación, la autenticación, la configuración, las herramientas MCP o las sesiones de
Octomind. La guía cubre también las restricciones del sandbox y los problemas de arranque de ACP/WebSocket.

## Instalación

### No se encuentra el binario

```text
octomind: command not found
```

Asegúrate de que el binario está en tu PATH:

```bash
command -v octomind
# If you installed the binary in ~/.local/bin:
export PATH="$HOME/.local/bin:$PATH"
octomind --version
```

### Permiso denegado

Si descargaste el binario en `~/.local/bin`, hazlo ejecutable:

```bash
chmod +x "$HOME/.local/bin/octomind"
```

### Arquitectura incorrecta

Descarga el binario correcto para tu plataforma. En Linux/macOS, comprueba la arquitectura:

```bash
uname -m
```

- `x86_64` / `amd64`: Intel/AMD
- `arm64` / `aarch64`: Apple Silicon / ARM

## Claves de API

### Inicio de sesión predeterminado en OctoHub

Los perfiles de modelo principal y de compresión que trae la configuración usan
`octohub:auto`, un modelo del hub de Octomind. Inicia sesión en él:

```bash
octomind login
```

Un inicio de sesión correcto guarda tu clave del hub de Octomind como
`OCTOHUB_API_KEY` en el `.env` de usuario de Octomind. Usa `octomind login --force`
para sustituir un inicio de sesión existente. En una máquina sin navegador, imprime la URL de confirmación:

```bash
octomind login --force --no-browser
```

### Clave no encontrada

Ante un error de autenticación de un proveedor, revisa las variables que nombra la configuración incluida:

| Proveedor | Variable de credencial |
|---|---|
| OctoHub | `OCTOHUB_API_KEY` (la escribe `octomind login`) |
| OpenRouter | `OPENROUTER_API_KEY` |
| OpenAI | `OPENAI_API_KEY` |
| Anthropic | `ANTHROPIC_API_KEY` |
| DeepSeek | `DEEPSEEK_API_KEY` |
| Google | `GOOGLE_APPLICATION_CREDENTIALS` (ruta del JSON de credenciales) |
| Amazon | `AWS_ACCESS_KEY_ID` |
| Cloudflare | `CLOUDFLARE_API_KEY` |

Por ejemplo, sustituye por la clave que te dio tu proveedor:

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

Consulta [Variables de entorno](../reference/04-environment-variables.es.md) para la configuración específica de cada proveedor.
El orden de carga es entorno del proceso → `<data-root>/config/.env` → `.env` del directorio de arranque; los valores posteriores ganan.
`OCTOMIND_CONFIG_PATH` no mueve el `.env` de usuario. Si un inicio de sesión nuevo sigue sin surtir efecto,
comprueba si el `.env` del proyecto sustituye `OCTOHUB_API_KEY`.

Revisa la configuración actual:

```bash
octomind config --show
```

### Formato de modelo no válido

Definir un modelo sin prefijo de proveedor se rechaza, por ejemplo:

```text
model must be in provider:model format
```

Usa un nombre con proveedor al definir el modelo:

```bash
octomind config --model octohub:auto
```

Para la forma actual del perfil TOML y las reglas de herencia, consulta
[Perfil de modelo y formato de proveedor](02-migration-guide.es.md#perfil-de-modelo-y-formato-de-proveedor).

## Configuración

### Falla la validación de la configuración

```bash
octomind config --validate
```

Las causas habituales son campos obligatorios ausentes, TOML no válido o valores fuera de rango. Compara tu archivo con
[la plantilla predeterminada](../../config-templates/default.toml). La validación incluye:

| Campo | Valores aceptados |
|---|---|
| `name` de cada perfil de modelo resuelto | Un nombre que acepte la fábrica de proveedores |
| `max_session_tokens_threshold` | Como máximo `2000000`; `0` desactiva el límite configurado |
| `timeout_seconds` de servidor MCP | `1`–`3600` segundos |
| `timeout` de webhook | `1`–`3600` segundos |

### La configuración no se carga

Inspecciona los ajustes cargados:

```bash
octomind config --show
```

En Linux/macOS la ruta predeterminada es `~/.local/share/octomind/config/config.toml`.
Consulta [Rutas y registros](#rutas-y-registros) para Windows y las anulaciones de la raíz de datos.
El encabezado de ruta de `config --show` muestra siempre la predeterminada bajo la raíz de datos; no confirma un
`OCTOMIND_CONFIG_PATH` propio. Para verificar una selección propia, define la ruta explícitamente al validar como se muestra abajo.

Octomind fusiona `config.toml` con los demás archivos `*.toml` del mismo
directorio: primero `config.toml`, el resto alfabéticamente y después las anulaciones `mcp-*.toml` por orden alfabético.
Una copia de seguridad `.toml` olvidada puede por tanto cambiar los ajustes cargados. Las entradas de array con el mismo nombre, como roles y
servidores, se sustituyen por la última entrada, no se fusionan campo a campo.

Cambia la ruta del archivo de configuración (es la ruta completa a un archivo `.toml`, no a un
directorio; su directorio padre se usa para fusionar los `*.toml` hermanos):

```bash
OCTOMIND_CONFIG_PATH="$HOME/.local/share/octomind/config/config.toml" octomind config --validate
```

Las configuraciones antiguas se actualizan al arrancar, antes de validar. Para copias de seguridad, actualizaciones manuales y recuperación cuando la carga
falla, sigue la [Guía de migración](02-migration-guide.es.md).

## Herramientas MCP

### No se encuentra una herramienta

Selecciona los servidores estáticos con `server_refs` o una coincidencia exacta de `auto_bind`.
Las sesiones interactivas de CLI reciben además `schedule` y `monitor`; esa concesión implícita no añade `tap`.
Las herramientas MCP y las capacidades en ejecución pueden añadir herramientas durante una sesión. La configuración incluida declara tres servidores
integrados: `core`, `orchestration` y `runtime`. `filesystem` es un servidor complementario externo, no integrado;
una referencia de rol no lo configura por sí sola. Revisa la superficie de herramientas resuelta:

```text
/mcp list
/mcp full
```

Con `octocode` instalado, añade este servidor y este rol propio a un `reviewer.toml` hermano en tu directorio de configuración:

```toml
# Define the server (this stdio example is from default.toml)
[[mcp.servers]]
name = "octocode"
type = "stdio"
command = "octocode"
args = ["mcp", "--path=."]
timeout_seconds = 240
tools = []

# Reference it from a complete custom role
[[roles]]
name = "octocode-reviewer"
system = "Use the configured tools to inspect and review this project."
welcome = ""
[roles.mcp]
server_refs = ["octocode"]
allowed_tools = ["octocode:*"]
```

Arranca el rol propio:

```bash
octomind run octocode-reviewer
```

Como alternativa, añade `auto_bind = ["developer"]` dentro del bloque del servidor para asociarlo a ese nombre de rol exacto. Los servidores enlazados automáticamente reciben un comodín de servidor cuando la lista de permitidos
del rol no está vacía.

`server_refs` controla qué servidores estáticos ve el rol. Una lista
`allowed_tools` vacía no restringe nada; cuando no está vacía, debe además
conceder cada herramienta deseada o un comodín de servidor que coincida.

### El servidor no responde

Inspecciona la capa MCP:

| Comando | Uso |
|---|---|
| `/mcp` o `/mcp info` | Visión general de servidores |
| `/mcp list` | Nombres de herramientas |
| `/mcp full` | Detalles y esquemas de herramientas |
| `/mcp health` | Comprobaciones de estado de servidores |
| `/mcp dump` | Definiciones de herramientas para inspección |
| `/mcp validate` | Validación de esquemas de parámetros |

```text
/mcp health
/mcp list
/mcp validate
```

Para errores de arranque o handshake, activa el [registro de depuración](#modo-de-depuración) antes de reiniciar la sesión.

En servidores stdio, comprueba que el comando está en PATH (sustituye por el binario
de tu servidor):

```bash
which octocode
```

### Permiso de herramienta denegado

Revisa `allowed_tools` en la configuración de tu rol:

| Patrón | Significado |
|---|---|
| `"core:*"` | Todas las herramientas disponibles de `core` |
| `"filesystem:view"` | Solo `view` del servidor `filesystem` configurado |
| `[]` | Sin filtro de lista sobre los servidores seleccionados |

Usa el ejemplo de rol propio de arriba para conceder `octocode:*`. Para ver qué esquemas llegaron realmente a la sesión:

```text
/mcp full
```

## Taps y agentes

### Agente no encontrado

Los agentes de tap se identifican por su etiqueta: `developer`, el agente base del espacio de nombres `developer`, o `acme:reviewer`, una
variante del espacio `acme`. Si no se encuentra una etiqueta, lista los taps activos y confirma que existe el archivo de agente
`agents/<name>/default.toml` (para una variante, `agents/<namespace>/<variant>.toml`). Un archivo `agents/<name>.toml`
directamente bajo `agents/` no es un agente; el error indica la ruta que debe tener. Una variante desconocida lista los agentes
que tiene su espacio de nombres.

```bash
octomind tap            # list active taps (no URL = list mode)
```

El tap predeterminado integrado (`muvon/tap`) está siempre presente como último recurso,
pero resolver una etiqueta sigue requiriendo que su manifiesto y sus dependencias estén disponibles.
Para un repositorio tuyo, sustituye por su propietario y nombre de tap reales:

```bash
octomind tap myorg/my-agents     # clones github.com/myorg/octomind-my-agents
octomind untap myorg/my-agents   # remove a tap
```

### Peticiones de marcadores del manifiesto

La primera vez que ejecutas un agente de tap, su manifiesto puede pedir valores
`{{INPUT:KEY}}`. Las respuestas se guardan en `<data-root>/inputs.toml` y se reutilizan.
`{{ENV:KEY}}` en el propio manifiesto lee el entorno; si no está definida, la pide y guarda la respuesta en el
`.env` del directorio de arranque. Se acepta un valor de entorno vacío explícito. Una capacidad de la lista nunca pide nada: mientras
alguna clave que referencie su cableado esté sin definir o vacía, octomind la omite y el agente funciona sin sus herramientas; define la clave
y empieza una sesión nueva para cargarla. `{{CWD}}` es el directorio de trabajo en ejecución.

Si una ejecución delegada informa de una entrada ausente, ejecuta ese rol de forma interactiva una vez para aportar los valores de su manifiesto:

```bash
octomind run developer
```

Usa la etiqueta exacta del error si nombra un rol distinto.

## Sesiones

### La sesión no se reanuda

Las sesiones se guardan en `<data-root>/sessions/`. Desde una sesión interactiva, comprueba:

```text
/list
```

Reanuda por nombre:

```bash
octomind run --resume my-session
```

Si no recuerdas el nombre, reanuda la sesión más reciente del directorio de trabajo
actual:

```bash
octomind run --resume-recent
```

`--resume` sin más abre un selector de sesiones en una terminal; las ejecuciones con tubería requieren un nombre de sesión.
Sin una etiqueta de rol explícita, reanudar restaura el rol guardado:

```bash
octomind run --resume
```

### Falla la entrada por tubería

`run` admite un rol o etiqueta opcional, no un argumento de mensaje. Pasa el prompt por tubería; `--format` acepta `plain` o `jsonl`:

```bash
printf '%s\n' 'Explain the project structure.' | octomind run --format plain
```

Una tubería vacía falla con `No input provided via stdin`. Con stdin de terminal, `--format` requiere entrada por tubería
salvo que uses también `--daemon`.

### Uso elevado de tokens

Vigílalo con:

```text
/info
```

Usa `/done` para forzar la compresión al cambiar de tarea. El comando `/run reduce` que viene incluido es una alternativa
que sustituye el historial de la sesión por la salida de su rol ACP:

```text
/done
```

```text
/run reduce
```

La compresión automática ya está activada en la plantilla. Para restaurar su disparador de fábrica, pon esta clave en la tabla
`[compression]` existente, antes de tablas anidadas como `[compression.model]`:

```toml
[compression]
threshold = 120000
```

`0` desactiva la compresión automática; `/done` sigue saltándose sus protecciones de umbral y enfriamiento. Las comprobaciones automáticas se ejecutan en los
límites de llamadas a la API y de resultados de herramientas; que se alcance el disparador no garantiza que la compresión se ejecute enseguida. Consulta
[Compresión](../usage/08-compression.es.md) para el comportamiento completo.

### No se puede enviar a una sesión en marcha

`send` requiere una sesión viva, no solo un archivo de sesión guardado. Arranca un daemon con nombre desde una terminal:

```bash
octomind run --daemon --format jsonl -n my-daemon
```

Después, en otra terminal de la misma máquina:

```bash
octomind send -n my-daemon "Summarize your current status."
```

`--daemon` por sí solo sigue siendo interactivo cuando stdin es una terminal. Con stdin por tubería, `--format` es opcional, pero el
prompt inicial no puede estar vacío:

```bash
printf '%s\n' 'Wait for my next request.' | octomind run --daemon --format jsonl -n my-daemon
```

Las sesiones interactivas de CLI arrancan también un escuchador de mensajes. Si falta el socket o falla la conexión, comprueba el
nombre de la sesión, que el proceso siga en marcha y que ambas terminales usen el mismo directorio de ejecución.
En Unix, los sockets están en `$XDG_RUNTIME_DIR/octomind` (si no está vacío) o en `<system tmp>/octomind-<uid>`.
Los nombres de sesión largos se acortan y se resumen con hash para caber en el límite de la ruta del socket; usa `send` en vez de construir la ruta.
Windows usa `\\.\pipe\octomind-<name>`.

## Transportes

### La conexión WebSocket del navegador devuelve 403

Un handshake con cabecera `Origin` debe coincidir exactamente con un origen permitido. Los clientes nativos sin esa cabecera
quedan exentos. Para una aplicación de navegador servida en `http://localhost:3000`:

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin http://localhost:3000
```

Repite `--allow-origin` para más orígenes. Consulta [Servidor WebSocket](../integration/01-websocket-server.es.md)
para el protocolo del cliente.

### ACP no muestra un prompt interactivo

ACP sirve un protocolo de cliente por stdio; para una sesión de CLI interactiva usa `run`. Para un cliente ACP,
configura esta invocación del ejecutable:

```bash
octomind acp
```

Si el cliente no consigue inicializarse, activa el registro de depuración antes de arrancarlo e inspecciona los archivos de registro ACP de abajo.
Consulta [Protocolo ACP](../integration/02-acp-protocol.es.md) para los mensajes del protocolo.

## Problemas de plataforma y sandbox

El sandbox (`--sandbox` o `sandbox = true` en la raíz) se aplica a `run`, `server` y `acp`:

```bash
octomind run --sandbox
```

Ejecútalo desde el directorio del proyecto que quieres modificar.

| Plataforma | Política del sistema de archivos |
|---|---|
| Linux (Landlock) | Las lecturas no se restringen; las escrituras se conceden al cwd, el directorio de ejecución (sockets de inyección, archivos PID) y, cuando existen, `~/.local/share`, `<config_dir>/octolib`, `~/.npm`, `/tmp`, `$TMPDIR`, `/dev/null`, `/dev/zero`, `/dev/full`, `/dev/tty` y `/dev/pts`. |
| macOS (Seatbelt) | Escrituras: cwd, `~/.local/share`, `<config_dir>/octolib`, el directorio de ejecución, `~/.npm`, `/dev`, `/tmp`, `/private/tmp`, `/private/var/folders`. |
| Windows | Las peticiones de sandbox registran un aviso y continúan sin restricciones de escritura del sistema operativo. |

macOS deniega además la lectura de `~/.ssh`, `~/.gnupg`, `~/.aws`, `~/.kube`, `~/.config/gcloud`, `~/.azure` y
`~/.config/op`. En Linux esas rutas solo están protegidas contra escritura cuando quedan fuera de los directorios concedidos; arrancar
desde tu directorio home concede escritura en todo él. Un `OCTOMIND_DATA_DIR` propio fuera de las
rutas permitidas no recibe permiso de escritura automáticamente.

### Linux: el sandbox no funciona

Landlock requiere el kernel 5.13 o posterior:

```bash
uname -r  # Check kernel version
```

En kernels más antiguos Octomind no falla. Funciona con restricciones parciales, o sin ninguna si el kernel no aplica
Landlock. El registro de nivel info dice cuál de los dos casos es.

### macOS: permisos del sandbox

Seatbelt puede bloquear ciertas operaciones (incluida la lectura de los directorios de credenciales
de arriba). Revisa la ruta del archivo configurado y mueve la salida escribible del proyecto bajo el cwd.
La invocación de sandbox anterior reproduce las mismas restricciones para los procesos MCP hijos.

### Windows: problemas de rutas

La raíz de datos predeterminada sale de Local AppData de Windows, con respaldo en
`%USERPROFILE%\AppData\Local\octomind`. Asegúrate de escapar las barras invertidas en las rutas TOML o usa cadenas literales.
Por ejemplo, dentro de un bloque de servidor MCP stdio existente:

```toml
command = 'C:\Tools\octocode.exe'
```

## Modo de depuración

Activa el registro detallado:

```text
/loglevel debug
```

Para diagnosticar el arranque, define el campo raíz en tu configuración existente antes de reiniciar la CLI, el cliente ACP o el servidor:

```toml
log_level = "debug"
```

### Rutas y registros

`<data-root>` es `~/.local/share/octomind` en Linux/macOS y el directorio `octomind` de Local AppData
en Windows. `OCTOMIND_DATA_DIR` sustituye esta raíz. Los sockets de ejecución siguen en el directorio temporal o de ejecución de la máquina.

| Estado | Ubicación |
|---|---|
| Configuración | `<data-root>/config/config.toml`; `OCTOMIND_CONFIG_PATH` selecciona otro archivo y su directorio hermano |
| Credenciales compartidas | `<data-root>/config/.env` |
| Sesiones | `<data-root>/sessions/` |
| Entradas de manifiestos | `<data-root>/inputs.toml` |
| Registros de la CLI | Salida de la terminal |
| Registros WebSocket | `<data-root>/logs/websocket-debug.log` |
| Registros ACP | `<data-root>/logs/acp-debug.log` |
| Errores ACP | `<data-root>/logs/acp-errors.jsonl` |

Para una raíz de datos aparte, defínela antes de arrancar Octomind:

```bash
export OCTOMIND_DATA_DIR="$HOME/octomind-state"
octomind config --show
```

Lee los registros ACP en Linux/macOS con:

```bash
tail -n 100 "${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/logs/acp-debug.log"
```

## Ver también

- [Variables de entorno](../reference/04-environment-variables.es.md): lista completa de claves de API por proveedor
- [Herramientas MCP](../usage/07-mcp-tools.es.md): configurar servidores y herramientas MCP
- [Herramientas locales](../usage/17-local-tools.es.md): herramientas ejecutables del proyecto en `.agents/tools/`
- [Compresión](../usage/08-compression.es.md): cómo funciona la compresión automática del contexto
- [Guía de migración](02-migration-guide.es.md): actualizaciones, copias de seguridad y recuperación
