# Referencia de variables de entorno

Usa esta referencia al configurar credenciales, reubicar el estado o diagnosticar el arranque y el comportamiento de scripts con
variables de entorno. Lista las variables que Octomind lee por sí mismo (en `src/`), las que lee su biblioteca de modelos y
las que solo usan la compilación y las pruebas.

## Primeros pasos

```bash
octomind login
octomind run
```

Para una clave de proveedor que gestiones tú, guarda su valor real en el entorno o en `.env` y selecciona un modelo
correspondiente. `octomind config` muestra la presencia y el origen de las credenciales sin mostrar la clave.

## Compatibilidad con archivos .env

Octomind carga archivos `.env` al arrancar, como alternativa a exportar variables en tu shell. Es
útil para las claves de API:

```bash
# .env
OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
```

Se cargan dos ubicaciones de `.env`, por orden de precedencia (gana la posterior):

1. **De usuario**: `<config_dir>/.env` en el directorio de configuración compartido (bajo `OCTOMIND_DATA_DIR` o la raíz de datos estándar, independiente de `OCTOMIND_CONFIG_PATH`). Compartido entre todos los proyectos.
2. **Local del proyecto**: `./.env` en el directorio de trabajo actual. Sustituye al de usuario.

Las variables de entorno del sistema son la base; ambos archivos `.env` las sustituyen.

Comportamientos clave:

- **`.env` sustituye al entorno del sistema.** Cuando una variable está definida en ambos, gana el valor de `.env`.
- **El `.env` del proyecto sustituye al de usuario.** Una clave definida en el directorio de trabajo gana sobre la misma en el directorio compartido.
- **Los valores vacíos se tratan como «no definidos».** Una variable vacía (o solo espacios) se informa como `NotFound` al detectar el origen de claves de API, pero aun así sobrescribe un valor anterior. No todos los proveedores tienen por qué tratar las cadenas vacías como ausentes.
- **Seguimiento del origen.** Las filas de estado de credenciales de `octomind config` muestran si cada variable vino del entorno del sistema (`System`) o de un archivo `.env` (`DotEnv`). Octomind compara los valores antes y después de cargar `.env`, así que
  un valor `.env` idéntico sigue informándose con el origen original del entorno.

`YOUR_PROVIDER_KEY` es la credencial que obtienes de ese proveedor. El análisis de `.env` ocurre antes de cargar la CLI y la configuración;
los errores de análisis imprimen un aviso y detienen los pasos dotenv restantes. Define `OCTOMIND_DATA_DIR` en el entorno de lanzamiento si
quieres que elija la ubicación del `.env` de usuario.

## Claves de API

Todas las claves de API se leen de variables de entorno por seguridad. **No pongas nunca claves de API en los archivos de configuración**: el comando `octomind
config --api-key provider:key` se rechaza a propósito en ejecución ("API keys can no longer be set in config
file for security reasons") y te dice que exportes la variable de entorno correspondiente.

Las variables de proveedor las lee octolib, la biblioteca de modelos que usa Octomind (versión 0.62.3, mediante
[providers.rs](../../src/providers.rs)). Los nombres de abajo son explícitos para cada proveedor, no una regla universal de
prefijo en mayúsculas. Las claves se leen durante las comprobaciones de credenciales y las peticiones. Las anulaciones de URL
se leen al construir las peticiones, salvo los ajustes de backends CLI, que se capturan al construir ese backend.

### Credenciales de proveedores

Obligatorias salvo que la fila diga otra cosa; una credencial sin definir no se hereda de otro proveedor.

| Variable | Prefijo de modelo | Cuándo se lee / efecto |
|---|---|---|
| `OPENROUTER_API_KEY` | `openrouter` | Credencial de OpenRouter. |
| `OPENAI_API_KEY` | `openai` | Credencial de OpenAI; ver la salvedad de OAuth abajo. |
| `ANTHROPIC_API_KEY` | `anthropic` | Credencial de Anthropic; ver la salvedad de OAuth abajo. |
| `DEEPSEEK_API_KEY` | `deepseek` | Credencial de DeepSeek. |
| `GOOGLE_STUDIO_API_KEY` | `google-studio` | Credencial de Google AI Studio. |
| `GOOGLE_VERTEX_CREDENTIAL_FILE` | `google-vertex` | Ruta JSON de cuenta de servicio no vacía, preferida sobre la variable estándar de Google. |
| `GOOGLE_APPLICATION_CREDENTIALS` | `google-vertex` | Ruta JSON de cuenta de servicio de respaldo. También la muestra la inspección de configuración de Octomind. |
| `AWS_BEARER_TOKEN_BEDROCK` | `amazon` | Token bearer de Bedrock no vacío; este adaptador no usa claves de acceso SigV4. |
| `AWS_ACCESS_KEY_ID` | Solo inspección | La leen las filas de estado de `octomind config`; definirla no autentica el adaptador Bedrock actual. |
| `CLOUDFLARE_API_KEY` | `cloudflare` | Token de Workers AI. |
| `CLOUDFLARE_ACCOUNT_ID` | `cloudflare` | Identificador de cuenta obligatorio al formar una petición. |
| `CEREBRAS_API_KEY` | `cerebras` | Credencial de Cerebras. |
| `GROQ_API_KEY` | `groq` | Credencial de Groq. |
| `TOGETHER_API_KEY` | `together` | Credencial de Together. |
| `FIREWORKS_API_KEY` | `fireworks` | Credencial de Fireworks. |
| `NVIDIA_API_KEY` | `nvidia` | Credencial de NVIDIA. |
| `MINIMAX_API_KEY` | `minimax` | Credencial de MiniMax. |
| `MOONSHOT_API_KEY` | `moonshot`, `kimi` | Credencial compartida del prefijo canónico y el alias. |
| `XAI_API_KEY` | `xai` | Credencial de xAI. |
| `ZAI_API_KEY` | `zai` | Credencial de Z.AI. |
| `BYTEPLUS_API_KEY` | `byteplus` | Credencial de BytePlus. |
| `ALIBABA_API_KEY` | `alibaba` | Credencial de Alibaba. |
| `FEATHERLESS_API_KEY` | `featherless` | Credencial de Featherless. |
| `HETZNER_API_KEY` | `hetzner` | Credencial de Hetzner. |
| `OPENCODE_API_KEY` | `opencode-zen`, `opencode-go` | Credencial compartida de ambos adaptadores OpenCode. |
| `INCEPTION_API_KEY` | `inception` | Credencial de Inception Labs. |
| `META_API_KEY` | `meta` | Credencial de la Meta Model API; si falta usa `MODEL_API_KEY`. |
| `TINKER_API_KEY` | `tinker` | Credencial de Tinker. |
| `WEBWRIGHT_API_KEY` | `webwright` | Credencial de WebWright. |
| `ISOQUANT_API_KEY` | `isoquant` | Credencial de Isoquant. |
| `REFLECTION_API_KEY` | `reflection` | Credencial de Reflection. |
| `XIAOMI_API_KEY` | `xiaomi` | Credencial de Xiaomi MiMo. |
| `OCTOHUB_API_KEY` | `octohub` | Credencial de la pasarela; `octomind login` la escribe en el `.env` compartido y en el proceso actual. La búsqueda de cuenta también la lee para migrar lo antiguo. |
| `OLLAMA_API_KEY` | `ollama` | Opcional; si se omite queda una credencial vacía. |
| `LOCAL_API_KEY` | `local` | Opcional; si se omite queda una credencial vacía. |

```bash
export OPENROUTER_API_KEY="YOUR_PROVIDER_KEY"
echo "Explain this project" | octomind run --model openrouter:anthropic/claude-sonnet-4 --format plain
```

### Variables de OAuth

| Variable | Cuándo se lee / efecto |
|---|---|
| `OPENAI_OAUTH_ACCESS_TOKEN` | La ruta de peticiones OAuth de OpenAI de octolib tiene prioridad sobre la clave de API. |
| `OPENAI_OAUTH_ACCOUNT_ID` | La exige su ruta de peticiones junto con el token OAuth de OpenAI. |
| `ANTHROPIC_OAUTH_ACCESS_TOKEN` | La ruta OAuth de Anthropic de octolib tiene prioridad sobre la clave de API. |

Antes de que arranque una sesión de CLI, Octomind comprueba que haya una clave de API, y esa comprobación falla cuando está definida
alguna variable de token de acceso OAuth. Así que una configuración solo con OAuth no puede arrancar `octomind run`, aunque el
proveedor admita OAuth. Para usar una clave de API, quita el token en conflicto tanto de `.env` como del entorno de lanzamiento:

```bash
unset OPENAI_OAUTH_ACCESS_TOKEN ANTHROPIC_OAUTH_ACCESS_TOKEN
octomind config
```

### Enrutado de proveedores y anulación de endpoints

Cada variable de URL sustituye la URL de petición predeterminada del adaptador salvo que su fila diga «URL base». Déjala sin definir para usar el
endpoint integrado. No existe un `GOOGLE_API_URL` genérico ni un respaldo universal `<PREFIX>_API_URL`.

| Variable | Cuándo se lee / efecto |
|---|---|
| `GOOGLE_VERTEX_PROJECT_ID` | Un valor no vacío sustituye `project_id` del JSON de la cuenta de servicio en la URL Vertex predeterminada. |
| `GOOGLE_VERTEX_LOCATION` | Región de la URL Vertex predeterminada; sin definir o en blanco es `us-central1`. |
| `AWS_BEDROCK_REGION` | Región de la URL Bedrock predeterminada; sin definir es `us-east-1`. |
| `OPENROUTER_API_URL` | Endpoint de peticiones de OpenRouter. |
| `OPENAI_API_URL` | Endpoint de peticiones de OpenAI. |
| `ANTHROPIC_API_URL` | Endpoint de peticiones de Anthropic. |
| `GOOGLE_VERTEX_API_URL` | Endpoint Vertex completo; omite la construcción de URL con proyecto y región. |
| `GOOGLE_STUDIO_API_URL` | Endpoint de Google AI Studio. |
| `AWS_BEDROCK_API_URL` | Endpoint de Bedrock; sustituye la construcción por región. |
| `CLOUDFLARE_API_URL` | Anulación completa del endpoint de Workers AI; la URL predeterminada se construye con `CLOUDFLARE_ACCOUNT_ID`. |
| `CEREBRAS_API_URL` | Endpoint de Cerebras. |
| `GROQ_API_URL` | Endpoint de Groq. |
| `FIREWORKS_API_URL` | Endpoint de Fireworks. |
| `NVIDIA_API_URL` | Endpoint de NVIDIA. |
| `MINIMAX_API_URL` | Endpoint de MiniMax. |
| `ZAI_API_URL` | Endpoint de Z.AI. |
| `BYTEPLUS_API_URL` | Endpoint de BytePlus. |
| `ALIBABA_API_URL` | Endpoint de Alibaba. |
| `FEATHERLESS_API_URL` | Endpoint de Featherless. |
| `HETZNER_API_URL` | Endpoint de Hetzner. |
| `OPENCODE_ZEN_API_URL` | Endpoint de OpenCode Zen. |
| `OPENCODE_GO_API_URL` | Endpoint de OpenCode Go. |
| `XAI_API_URL` | Endpoint Responses de xAI. |
| `OCTOHUB_API_URL` | URL base de OctoHub. |
| `OLLAMA_API_URL` | Endpoint de chat de Ollama compatible con OpenAI. |
| `LOCAL_API_URL` | Endpoint de chat autoalojado compatible con OpenAI. |
| `INCEPTION_API_URL` | Endpoint de peticiones de Inception Labs. |
| `META_API_URL` | Endpoint de peticiones de la Meta Model API. |
| `TINKER_API_URL` | Endpoint de peticiones de Tinker. |
| `WEBWRIGHT_API_URL` | Endpoint de peticiones de WebWright. |
| `DEEPSEEK_API_URL` | Endpoint de DeepSeek. |
| `MOONSHOT_API_URL` | Endpoint de Moonshot. |
| `TOGETHER_API_URL` | Endpoint de Together. |
| `ISOQUANT_API_URL` | Endpoint de Isoquant. |
| `REFLECTION_API_URL` | Endpoint de Reflection. |
| `XIAOMI_API_URL` | Endpoint de Xiaomi MiMo. |
| `ALIBABA_WORKSPACE_ID` | Espacio de trabajo de Alibaba; sin `ALIBABA_API_URL`, y salvo que `ALIBABA_API_MODE=openai`, selecciona el endpoint Anthropic Messages del espacio de trabajo. |
| `<PREFIX>_API_MODE` | `anthropic` u `openai`, el protocolo que se usa; otros valores se rechazan. Se lee para `alibaba`, `deepseek`, `isoquant`, `local`, `minimax`, `moonshot`, `tinker`, `xiaomi` y `zai`. |
| `LOCAL_ANTHROPIC_MODELS` | IDs de modelos `local:` separados por comas que usan siempre el protocolo Anthropic Messages. |

Para tu servicio local en marcha (sustituye el modelo por uno que sirva):

```bash
export LOCAL_API_URL="http://127.0.0.1:8080/v1/chat/completions"
octomind run --model local:my-model
```

### Variables de backend del metaproveedor CLI

`cli:BACKEND/MODEL` ejecuta un programa instalado. Octomind no comprueba credenciales para `cli`; el programa
externo gestiona su propia autenticación. El nombre normalizado del backend va en mayúsculas en los nombres de variable.

| Variable | Comportamiento por defecto o de anulación al construir el backend |
|---|---|
| `CLI_<BACKEND>_COMMAND` | Ejecutable; normalmente el nombre del backend (`cursor` usa `cursor-agent`). |
| `CODEX_COMMAND` | Respaldo antiguo del ejecutable de Codex tras `CLI_CODEX_COMMAND`; por defecto `codex`. |
| `CLI_<BACKEND>_EXTRA_ARGS` | Vacío; argumentos extra separados por espacios, sin análisis de comillas del shell. |
| `CLI_<BACKEND>_MODEL_FLAG` | `-m`; opción genérica del modelo del backend. |
| `CLI_<BACKEND>_PROMPT_FLAG` | `-p`; opción genérica del prompt del backend. |
| `CLI_CODEX_REASONING_EFFORT`, `CODEX_REASONING_EFFORT` | Gana la primera; `low`, `medium`, `high`; sin definir o inválido es `high`. |
| `CLI_CODEX_SKIP_GIT_CHECK`, `CODEX_SKIP_GIT_CHECK` | Cualquier valor verdadero activa la omisión; por defecto falso. Verdaderos: `1`, `true`, `yes`, `on`, sin distinguir mayúsculas. |

```bash
export CLI_CODEX_COMMAND="codex"
export CLI_CODEX_REASONING_EFFORT="high"
octomind run --model cli:codex/gpt-5
```

## Configuración de Octomind

| Variable | Descripción |
|----------|-------------|
| `OCTOMIND_DATA_DIR` | Sustituye el directorio con el estado duradero de Octomind: configuración, sesiones, registros, caché. Los sockets de ejecución locales y las cachés de modelos de dependencias van aparte. Se lee siempre que se resuelve una ruta de datos. Por defecto: `~/.local/share/octomind` (Linux/macOS) o `%LOCALAPPDATA%\octomind` (Windows). Redirigir `HOME` no funciona en Windows, así que esta es la forma portable de ejecutar octomind contra un directorio de estado desechable. |
| `OCTOMIND_CONFIG_PATH` | Se lee al arrancar para elegir la ruta principal de carga, migración y guardado. El valor es la ruta al TOML principal; su directorio padre pasa a ser el directorio de configuración de la fusión (se fusionan todos los `*.toml`). Archivo predeterminado: `~/.local/share/octomind/config/config.toml` (Linux/macOS) o `%LOCALAPPDATA%\octomind\config\config.toml` (Windows). |
| `OCTOMIND_SKILLS` | **Nombres de habilidad exactos** separados por comas para precargar al empezar la sesión. Sin alias, globs ni búsqueda semántica; los nombres desconocidos fallan uno a uno. En cambio, una etapa de workflow o un bind de WebSocket que nombra una skill falla con `Skill <name> not found`. |
| `OCTOMIND_CAPABILITIES` | **Nombres exactos de capacidades instaladas** separados por comas para activar a la fuerza al empezar. Sin alias de proveedor o herramienta ni coincidencia difusa; los filtros de dominio y de entorno siguen aplicándose. |
| `OCTOMIND_RUN_LEDGER` | Lo define `octomind workflow` para sus etapas: ruta del libro privado de costos de la ejecución. Los procesos hijos lo heredan y añaden el costo de cada respuesta del modelo. No se define a mano. |
| `OCTOMIND_RUN_STEP` | Se define junto con `OCTOMIND_RUN_LEDGER`: para qué etapa del workflow trabaja un proceso, para que la ejecución informe el costo por etapa. |
| `OCTOMIND_SERVER_TOKEN` | Secreto compartido que cada handshake WebSocket debe presentar como `Authorization: Bearer <token>`. Solo por entorno, así que no aparece en `ps`; sin definir desactiva la autenticación. Ver [Servidor WebSocket](../integration/01-websocket-server.es.md). |
| `OCTOMIND_API_URL` | Se lee en las llamadas de cuenta, inicio de sesión o telemetría; por defecto `https://api.octomind.run`. Sustituye la URL base del plano de control, no el enrutado de modelos. |
| `OCTOMIND_PANEL_URL` | Se lee al construir enlaces de inicio de sesión; sustituye el prefijo anterior a `/app` por la URL de panel configurada. Sin definir, o URL sin `/app`, quedan igual. |
| `OCTOMIND_MEDIA_ROOT` | Se lee al resolver cada adjunto; directorio donde el servidor WebSocket busca exactamente un archivo cuyo nombre empiece por `<id>.`. Por defecto: `/home/octo/.octomind/media`. Ver [Servidor WebSocket](../integration/01-websocket-server.es.md). |
| `OCTOMIND_SHARE_URL` | Se lee al compartir o analizar; URL base del visor web que usan `/share` (endpoint de subida) y `/analyze` (enlace del visor). Por defecto `https://octomind.run`. Cámbiala solo para apuntar a una instancia autoalojada o un servidor local de desarrollo. |
| `OCTOMIND_TELEMETRY` | Se lee al iniciar la telemetría. Pon `0`/`false`/`off`/`no` para desactivar la telemetría de uso en esta ejecución, `log` para imprimir la carga en stderr en lugar de enviarla, o cualquier otro valor para forzarla sin importar la configuración. Sin definir = sigue `telemetry` de la configuración (activada por defecto). Ver [Telemetría](#telemetría). |
| `DO_NOT_TRACK` | El estándar de exclusión entre herramientas ([consoledonottrack.com](https://consoledonottrack.com)). Se lee al iniciar la telemetría. Cualquier valor recortado distinto de vacío/`0`/`false` (sin distinguir mayúsculas en `false`) la desactiva, y se respeta **antes** que `OCTOMIND_TELEMETRY` y la configuración. |
| `RUST_LOG` | Filtro de rastreo (sintaxis estándar de `tracing`/`env_logger`, p. ej. `RUST_LOG=debug` o `RUST_LOG=octomind=debug`). Al iniciar el registro en modo CLI (incluido `run --daemon`), definirla activa el suscriptor de rastreo en stderr (sin definir = solo las macros de registro en color). En modos ACP/WebSocket sustituye el filtro derivado de `log_level` para el archivo de depuración de cada modo. |

```bash
OCTOMIND_DATA_DIR=/tmp/octomind-demo octomind config
OCTOMIND_CONFIG_PATH=./octomind-config/config.toml octomind config --validate
RUST_LOG=octomind=debug octomind run
OCTOMIND_API_URL=http://127.0.0.1:8000 OCTOMIND_PANEL_URL=http://127.0.0.1:5173 octomind login --no-browser
OCTOMIND_MEDIA_ROOT=/srv/octomind/media octomind server
OCTOMIND_SHARE_URL=http://127.0.0.1:5173 octomind run
```

Para precargar, elige nombres instalados reales con `/skill` de la sesión y el descubrimiento de capacidades. Por ejemplo, si
`code-review` y `filesystem` están instalados y son elegibles:

```bash
OCTOMIND_SKILLS=code-review OCTOMIND_CAPABILITIES=filesystem octomind run developer
```

## Telemetría

Octomind informa del uso para que podamos decidir qué mejorar en la CLI. Los informes son anónimos, salvo que hayas iniciado
sesión en el Octomind hub; en ese caso quedan vinculados a tu cuenta. La telemetría está **activada por defecto**.
Desactívala con `DO_NOT_TRACK=1`, `OCTOMIND_TELEMETRY=0` o `telemetry = false` en la configuración.
Excluirse es local e instantáneo: no se hace ninguna petición para anunciarlo y no se guarda nada en búfer.

La primera ejecución cuyo stderr sea una terminal imprime una vez un aviso de tres líneas: qué se envía, cómo desactivarlo y cómo
ver la carga. Un archivo llamado `telemetry-notice` en el directorio de configuración registra que se mostró.

Para ver exactamente qué se enviaría, ejecuta cualquier comando con `OCTOMIND_TELEMETRY=log`. La carga JSON se imprime en
stderr al salir y no se hace ninguna petición. `DO_NOT_TRACK=1` sigue ganando: con él, no se registra ni imprime nada.

**Qué se envía**: una fila `start` por invocación, una `session` cuando termina una sesión o flujo, y una `error`
cuando un comando falla o el programa entra en panic:

- nombre del subcomando y los **nombres** de opciones largas usadas (nunca sus valores)
- versión de la CLI, sistema operativo, arquitectura, origen de instalación (brew/cargo/docker/source/binary), variante de versión
  (`full`, `tui`, `server`, `headless`), si corre dentro de WSL y cuántos plugins activa la configuración
- si la ejecución es interactiva, en CI, con sesión iniciada o la primera
- forma de la sesión: etiqueta de agente, proveedor e id de modelo, duración, turnos, número de llamadas
  de herramientas, recuentos de tokens (entrada, salida, lectura y escritura de caché, razonamiento, ahorrados por compresión), costo,
  número de compresiones, de servidores MCP, marcas de reanudación/sandbox/solo lectura y cuántas veces la interrumpiste con Ctrl+C
- cómo terminó la sesión: `ok`, `stopped` cuando la terminó un umbral de gasto, o `error` con un tipo fijo (los
  tipos de proveedor de abajo, o `io`, `parse`, `other`). Solo una ejecución con tubería y un flujo se archivan como `error`: una
  sesión interactiva, ACP o WebSocket sobrevive a un turno fallido, que se cuenta en los fallos de proveedor
- tiempo esperando al modelo, tiempo ejecutando herramientas y número y tiempo total de los turnos que iniciaste
- cuántas ejecuciones de subagentes inició la sesión
- **recuentos** de estos eventos dentro de una sesión, con nombres fijos: un subagente servido en este proceso o arrancado como
  proceso, un servidor MCP que no arrancó, una llamada de herramienta que rechazó una salvaguarda, un hook o validador de salvaguarda cuya
  salida llegó al modelo, un script de validación de habilidad que falló, una habilidad o capacidad activada, un turno terminado por el
  límite de rondas idénticas y una respuesta vacía del modelo que se volvió a pedir
- **recuentos** de llamadas por herramienta, de **fallos** por herramienta y por comando de barra. Los nombres de herramientas integradas se envían tal cual; cualquier otra (MCP)
  se reduce a una categoría fija como `ext:github`, porque los nombres de herramientas MCP
  vienen de tu configuración
- **recuentos** de fallos de proveedor por tipo fijo (`rate_limit`, `overloaded`, `auth`,
  `context_length`, `server`, `timeout`, `network`): solo recuentos, nunca el
  mensaje del proveedor
- para `octomind workflow`: el `name` declarado del flujo (la etiqueta dentro del
  archivo, nunca la ruta desde la que se cargó), número de pasos, totales y si falló
- en un panic: el lugar del propio código de Octomind donde se lanzó, como archivo y línea, como
  `src/acp/hosted.rs:332` (en una dependencia, `tokio-1.54.1/src/runtime/park.rs:7`), con el subcomando y el
  tiempo desde el arranque. El mensaje del panic no se envía
- un id de instalación local aleatorio, generado en tu máquina y sin vínculo con ninguna identidad. Si
  has iniciado sesión, el evento se atribuye a tu cuenta.

**Qué nunca se envía**: tu código, prompts, respuestas del modelo, rutas de archivos, argumentos de herramientas, comandos de shell, valores
de entorno, nombres o remotos de repositorios y mensajes de error. Los fallos se informan solo como un identificador fijo (`network`,
`timeout`, `io`, `parse`, `panic`, `other`); un panic añade la ubicación de código descrita arriba.

Las claves exactas en el protocolo son:

| Objeto | Claves |
|---|---|
| Lote | `v`, `machine_id`, `version`, `os`, `arch`, `install`, `events` |
| Identidad del evento | `name`, `ts`, `command`, `flags`, `kind`, `agent`, `provider`, `model`, `outcome`, `error_kind`, `location` |
| Medidas del evento | `duration_ms`, `turns`, `tool_calls`, `tokens_in`, `tokens_out`, `tokens_cached`, `tokens_reasoning`, `cost_micro`, `compressions`, `mcp_servers`, `api_ms`, `tool_ms`, `user_turns`, `turn_ms`, `tokens_cache_write`, `tokens_saved`, `agent_runs`, `plugins`, `cancels` |
| Recuentos del evento | `tools`, `tool_errors`, `commands`, `api_errors`, `counts` |
| Estado del evento | `build`, `wsl`, `readonly`, `resumed`, `sandbox`, `tty`, `ci`, `signed_in`, `first_run` |

Las claves de `counts` son `agent_hosted`, `agent_process`, `mcp_start_failed`, `guardrail_block`, `hook_note`,
`validator_note`, `skill_validation_failed`, `skill`, `capability`, `stop_identical_rounds` y `empty_retry`.

Los campos opcionales vacíos o por defecto se omiten; el costo es un entero en micro-USD.

Todo lo que se transmite es un campo con nombre de una estructura en `src/telemetry.rs`; los identificadores declarados de agente, modelo y flujo
son cadenas. La contabilidad local no forma parte de ese esquema. Los eventos se
guardan en memoria y se envían una vez al salir con un tiempo de espera de 2 segundos (el vaciado puede sumar hasta ese tiempo a la salida) y
los fallos solo se registran en depuración.

Un panic termina el programa antes de poder enviar nada, así que su fila se escribe en `telemetry-crashes.jsonl` en el directorio
de datos y la envía la siguiente ejecución. Como mucho esperan ahí las 10 más nuevas. Una ejecución con la telemetría desactivada no envía nada
y borra el archivo.

`complete` y `compact` omiten la inicialización de telemetría. Los recuentos de herramientas, comandos y eventos se guardan por sesión, así que un
proceso que sirve varias (el servidor WebSocket, un agente ACP, un agente alojado en el proceso de otra sesión,
una ejecución interactiva tras `/new`) informa los recuentos propios de cada sesión y el tiempo desde que la cargó. El
servidor WebSocket registra una fila de sesión cuando un cliente la cierra o la termina con un comando, y la envía de inmediato.
Ante Ctrl+C o SIGTERM registra una fila por cada sesión que aún tenga, cierra sus servidores MCP y envía lo que tenga
en búfer antes de salir con estado 0; un segundo Ctrl+C o SIGTERM lo termina al instante con estado 130. Una sesión a
mitad de un turno en ese momento no se informa, ni tampoco lo que el servidor contó fuera de cualquier sesión, como
un servidor MCP que falló al arrancar el servidor. Las filas de arranque además
leen `CI` (verdadera según la misma regla que `DO_NOT_TRACK`) y `GITHUB_ACTIONS` (cualquier valor Unicode presente, incluso vacío);
definen el campo `ci` y no cambian el funcionamiento de la sesión.

```bash
DO_NOT_TRACK=1 octomind run
OCTOMIND_TELEMETRY=0 octomind run
OCTOMIND_TELEMETRY=log octomind run   # print the payload, send nothing
```

## Script de instalación

Variables que usa `install.sh` en entornos automatizados o de CI.

| Variable | Descripción |
|----------|-------------|
| `GITHUB_TOKEN` | Token de la API de GitHub para peticiones de instalación autenticadas |
| `GH_TOKEN` | Variable alternativa de token (convención de GitHub CLI) |
| `OCTOMIND_INSTALL_DIR` | Sustituye el directorio de instalación (por defecto: `~/.local/bin/`) |
| `OCTOMIND_VERSION` | Instala una versión concreta en lugar de la última |

```bash
OCTOMIND_INSTALL_DIR="$HOME/.local/bin" bash install.sh
```

Ejecútalo desde un checkout del código; `GITHUB_TOKEN`, `GH_TOKEN` y `OCTOMIND_VERSION` son valores que aportas tú cuando hagan falta.
Son entradas del instalador, no lecturas del runtime en Rust.

## Específico de OpenRouter

Estas cabeceras de atribución controlan cómo OpenRouter identifica y clasifica la aplicación.

| Variable | Predeterminado | Descripción |
|----------|---------|-------------|
| `OPENROUTER_APP_TITLE` | `"Octomind"` | Título de la aplicación enviado a OpenRouter |
| `OPENROUTER_HTTP_REFERER` | `"https://octomind.run"` | Referer HTTP enviado a OpenRouter |
| `OPENROUTER_APP_CATEGORIES` | `"cli-agent"` | Categorías de aplicación de OpenRouter separadas por comas (`X-OpenRouter-Categories`) |

Normalmente no las defines tú: Octomind las pone a los valores de la lista al arrancar (durante la carga de `.env`,
que se ejecuta siempre aunque no haya archivo `.env`) **solo si no están ya definidas**.
Exporta tu propio valor para sustituir el valor predeterminado.

```bash
OPENROUTER_APP_TITLE="My Octomind setup" OPENROUTER_HTTP_REFERER="https://example.org" octomind run
```

## Variables de plantilla

Los marcadores de prompts de rol y `octomind vars` se documentan en [Referencia de
configuración](03-config-reference.es.md#variables-de-plantilla); no son variables de entorno del proceso.

## Variables de entorno de hooks de webhooks

Disponibles para los scripts de hooks al procesar webhooks entrantes.

| Variable | Descripción |
|----------|-------------|
| `HOOK_NAME` | Nombre del hook que se activó |
| `HOOK_METHOD` | Método HTTP, siempre `POST` porque los demás se rechazan antes de ejecutar el script |
| `HOOK_PATH` | Ruta de la petición |
| `HOOK_QUERY` | Cadena de consulta |
| `HOOK_CONTENT_TYPE` | Valor de la cabecera Content-Type |
| `HOOK_SESSION` | Nombre de la sesión a la que está enganchado el hook |
| `HOOK_HEADER_*` | Cada cabecera HTTP como `HOOK_HEADER_<NAME>` (en mayúsculas, guiones como guiones bajos) |

Para un script de procesado de webhooks, el cuerpo sin procesar llega por stdin. Este ejecutable imprime un mensaje para inyectar:

```bash
#!/bin/sh
printf 'Webhook %s received at %s\n' "$HOOK_NAME" "$HOOK_PATH"
cat
```

Configura su ruta con `[[hooks]].script`; consulta la configuración ejecutable en [Referencia de configuración](03-config-reference.es.md#hooks).

## Variables de scripts de herramientas locales y salvaguardas

Son contratos de proceso hijo que define Octomind, no configuración de arranque:

| Variable | Superficie de scripts |
|----------|----------------|
| `OCTOMIND_TOOL_NAME` | Nombre de la herramienta local del proyecto |
| `OCTOMIND_PARAM_<NAME>` | Un parámetro de herramienta local, con el nombre en mayúsculas; los valores complejos son cadenas JSON |
| `OCTOMIND_WORKDIR` | Herramientas locales, pipes, hooks, validadores y monitores; workdir de la sesión actual |
| `OCTOMIND_SCRIPT_DIR` | Pipes, hooks y validadores de salvaguardas; directorio del script original, ya que `$0` es la copia instantánea de la sesión |
| `OCTOMIND_ROLE` | Pipes y validadores de salvaguardas; rol actual |
| `PIPE_NAME`, `PIPE_RUN_COUNT`, `SESSION_MESSAGE_COUNT` | Identidad y contadores por sesión de `[[pipe]]` de salvaguardas |
| `OCTOMIND_CAPABILITY`, `OCTOMIND_TOOL`, `OCTOMIND_SUCCESS` | Metadatos de llamada de `[[hook]]` de salvaguardas; success es `1` o `0` |
| `OCTOMIND_VALIDATOR` | Nombre del `[[validator]]` de salvaguardas |
| `OCTOMIND_MONITOR_ID` | Identificador del comando monitor integrado |

Usa los metadatos exportados dentro del script correspondiente, por ejemplo en una herramienta local:

```bash
#!/bin/sh
printf 'Tool %s in %s\n' "$OCTOMIND_TOOL_NAME" "$OCTOMIND_WORKDIR"
```

Los hijos stdio de MCP heredan el entorno del proceso; las entradas `env` explícitas del servidor sustituyen los valores heredados. Consulta [Herramientas
MCP](../usage/07-mcp-tools.es.md).

## Nombres de entorno dinámicos

| Superficie | Cuándo se lee / comportamiento de anulación |
|---|---|
| Marcadores de tap `{{ENV:KEY}}` | Durante la resolución del agente se lee la variable; los valores sin definir pueden pedirse de forma interactiva, añadirse al `./.env` del directorio de arranque y guardarse en el proceso; se acepta un valor vacío explícito. |
| `command`, `args`, `env` de MCP stdio o `headers` HTTP con `{{ENV:KEY}}` | Se resuelven con el entorno padre antes de arrancar o conectar. Las dependencias ausentes o vacías bloquean la activación de la capacidad. Las entradas explícitas del hijo sustituyen los valores heredados. |
| Predicados de regla de habilidad `env(KEY)` / `env(KEY=value)` | Al evaluar las reglas se compara la variable con el valor exacto indicado, o se exige que exista y no esté vacía cuando no se indica. |
| Inspección del origen de credenciales | `octomind config` registra todas las variables de entorno Unicode antes de cargar `.env` y lee las claves que necesita para el estado; no define ningún otro ajuste. |

```toml
[[mcp.servers]]
name = "private-api"
type = "http"
url = "http://127.0.0.1:9000/mcp"
headers = { Authorization = "Bearer {{ENV:PRIVATE_API_TOKEN}}" }
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Define `PRIVATE_API_TOKEN` con la credencial de tu servidor antes de conectar; el nombre de la clave lo elige esta configuración.

## Variables de ejecución y plataforma

| Variable | Efecto |
|----------|--------|
| `XDG_RUNTIME_DIR` | En Unix coloca los sockets y archivos PID de sesión en `$XDG_RUNTIME_DIR/octomind`; si no, Octomind usa un directorio temporal del sistema por usuario. |
| `KITTY_WINDOW_ID` | Indica que se admiten gráficos de Kitty para mostrar imágenes en línea. |
| `TERM` | Un valor que contenga `kitty` selecciona también el protocolo de imágenes de Kitty. |
| `TERM_PROGRAM` | `ghostty`/`WezTerm` eligen gráficos Kitty; `iTerm.app`/`Tabby`/`vscode` eligen el protocolo de imágenes iTerm2. |
| `SHELL` | Se lee para la información del sistema del prompt; sin definir muestra `unknown`. No elige el ejecutor de dependencias de taps. |
| `ProgramFiles`, `ProgramFiles(x86)` | El arranque de scripts de dependencias en Windows busca `Git/bin/bash.exe` en esos directorios antes de recurrir a `bash` del PATH. |
| `HOME`, `LOCALAPPDATA` | Entradas de plataforma de la biblioteca de directorios para las rutas de datos y home; `HOME` además se guarda y restaura directamente en las pruebas de habilidades. |
| `TMPDIR` | Entrada del directorio temporal en macOS/Unix; afecta a los archivos de ejecución y las instantáneas de extracción mediante `std::env::temp_dir()`. |
| `PATH` | Búsqueda de ejecutables de subprocesos y dependencias; las pruebas del código lo guardan y restauran, y lo lee el proveedor CLI. |
| `CODEX_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY` | Claves de API de los motores `codex` y `antigravity`; sin ninguna, el motor usa su propio inicio de sesión. Ver [Motores externos](../integration/06-outside-engines.es.md). |
| `WSL_DISTRO_NAME` | Su presencia marca una fila de telemetría como procedente de WSL. |

Estas entradas se leen al resolver un directorio, ejecutable, prompt o protocolo de imágenes, no como anulaciones TOML.
La presencia de `KITTY_WINDOW_ID` gana sobre `TERM`, que gana sobre `TERM_PROGRAM`. No hay lecturas de `HF_HUB_CACHE` ni
`HF_HOME` de Octomind en `src/`; el cargador de Hugging Face fijado en octolib pone `HF_HOME` en su caché de modelos compartida. No te apoyes
en esos nombres antiguos documentados para mover los pesos de embeddings de Octomind. Las descargas de modelos son aparte de la caché de
vectores en `OCTOMIND_DATA_DIR/cache/embeddings`.

```bash
XDG_RUNTIME_DIR=/tmp octomind run --name runtime-demo
```

En Unix usa `/tmp/octomind` con comprobaciones de propiedad y permisos de directorio privado.

## Variables solo de compilación y pruebas

Están en `src/` pero no son ajustes de la CLI en producción. Definirlas no ejecuta un benchmark ni una prueba.

| Variable | Cuándo se lee / por defecto / propósito |
|---|---|
| `CARGO_PKG_VERSION` | `env!` en compilación; incrustada en la versión de la CLI, la marca, la información de implementación ACP/MCP, la del cliente de cuenta y la telemetría. La aporta Cargo. |
| `CARGO_MANIFEST_DIR` | `env!` en compilación en las pruebas; localiza los datos de prueba del repositorio. |
| `OCTOMIND_ACP_TEST_FIXTURE` | Una marca no vacía selecciona el fixture ACP de proceso hijo; normalmente ausente. |
| `OCTOMIND_RESOLVER_PROBE` | Marca temporal de prueba del resolvedor; se guarda y restaura para verificar el aislamiento de dependencias. |
| `GIT_DIR`, `GIT_WORK_TREE` | Se guardan y restauran en las pruebas de plugins para aislar comprobaciones de Git; no son anulaciones de configuración de Octomind. |

Las guardas de entorno de las pruebas también leen, guardan y restauran nombres arbitrarios elegidos por las pruebas, incluidas las variables de ejecución y proveedor
de arriba. Esos nombres y valores no añaden opciones de configuración de producción.

## Preguntas frecuentes

- **¿Por qué perdió una clave exportada?** Ambos archivos `.env` sustituyen lo exportado. Revisa el del proyecto en último lugar; incluso una
  asignación vacía oculta el valor anterior.
- **¿Por qué una ruta de configuración propia no carga su `.env`?** La carga de dotenv de usuario usa siempre el directorio de configuración
  compartido estándar bajo la raíz de datos. `OCTOMIND_CONFIG_PATH` solo elige el comportamiento de carga y guardado TOML.
- **¿Por qué Bedrock dice que falta una clave aunque la configuración muestre AWS definido?** La fila de estado comprueba
  `AWS_ACCESS_KEY_ID`; el proveedor requiere `AWS_BEARER_TOKEN_BEDROCK`.
- **¿Por qué falla OAuth antes de la primera petición?** Octomind necesita una clave de API antes de que arranque una sesión; ver la salvedad de OAuth.
- **¿Por qué desactivar la telemetría sigue dejando archivos locales?** Excluirse de la telemetría no desactiva los registros de sesión,
  la contabilidad local ni los archivos de compresión.

## Mapa del código

Lecturas directas: [env_source.rs](../../src/config/env_source.rs), [loading.rs](../../src/config/loading.rs),
[directories.rs](../../src/directories.rs), [account.rs](../../src/account.rs), [telemetry.rs](../../src/telemetry.rs),
[client.rs](../../src/mcp/client.rs), [skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) (`OCTOMIND_SKILLS`),
[skill.rs](../../src/mcp/runtime/skill.rs) (predicados `env(KEY)` de habilidades),
[capability.rs](../../src/mcp/runtime/capability.rs). Delegación y comprobación previa de proveedores:
[providers.rs](../../src/providers.rs), [setup.rs](../../src/session/chat/session/setup.rs). Los nombres y variables de proveedores se
comprobaron en el código fijado `octolib 0.62.3`, `src/llm/factory.rs` y `src/llm/providers/*.rs`
(incluido `cli/mod.rs`). El comportamiento de la caché de modelos está
en su `src/embedding/provider/huggingface/mod.rs` y `src/storage.rs`.

## Ver también

- [Referencia de la CLI](01-cli-reference.es.md)
- [Comandos de sesión](02-session-commands.es.md)
- [Referencia de configuración](03-config-reference.es.md)
- [Guía de proveedores](../usage/04-providers.es.md)
