# Referencia de la CLI: comandos, opciones y parámetros de Octomind

Lanza sesiones, configura Octomind y automatiza flujos desde tu shell. Esta referencia cubre cada comando, opción y
argumento, incluidos los ocultos.

## Sinopsis

```bash
octomind [COMMAND]
octomind COMMAND --help
```

La mayoría de las opciones van después de su subcomando. La opción global `-c/--config` puede ir antes o después de un subcomando;
los interruptores booleanos son `false` por defecto, los valores opcionales quedan sin definir y las opciones repetibles son una lista vacía salvo que se
indique otra cosa.

El subcomando es opcional. `octomind` a secas se comporta como `octomind run` con la etiqueta predeterminada configurada.

| Comando | Propósito |
|---------|---------|
| `run` | Inicia una sesión de IA interactiva o no interactiva (el comando principal). |
| `login` | Inicia sesión en una cuenta de Octomind o en una suscripción de ChatGPT. |
| `configure` | Elige de forma interactiva proveedor, credenciales y modelos principal y de compresión. |
| `server` | Arranca un servidor WebSocket para sesiones remotas. Ver [Servidor WebSocket](../integration/01-websocket-server.es.md). |
| `acp` | Funciona como agente de Agent Client Protocol por stdio para integrarse con editores. Ver [Protocolo ACP](../integration/02-acp-protocol.es.md). |
| `config` | Crea, valida, muestra o actualiza la configuración. Ver [Referencia de configuración](03-config-reference.es.md). |
| `tap` | Añade un tap de registro (origen de agentes), lista los activos o crea uno nuevo con `tap init`. |
| `untap` | Quita un tap añadido antes. |
| `vars` | Muestra las variables de marcador y sus valores resueltos. |
| `send` | Inyecta un mensaje en una sesión con nombre en marcha. |
| `workflow` | Lista flujos de taps o ejecuta uno por nombre o archivo TOML local. Ver [Flujos de trabajo](../usage/09-workflows.es.md). |
| `completion` | Genera scripts de autocompletado del shell. |
| `complete` | Oculto: imprime los candidatos de autocompletado en caché. |
| `help [COMMAND]...` | Ayuda generada por Clap, incluidos comandos anidados como `help tap init`. |

### Anulaciones globales de configuración

Usa `-c/--config KEY=VALUE` para sustituir un valor de configuración existente en una invocación. `KEY` es una ruta con puntos y la
opción puede repetirse. Los valores se analizan como valores TOML cuando es posible; si no, se tratan como cadenas. Las claves
desconocidas y las rutas a través de arrays son errores. No se admiten índices de array. Las anulaciones no se guardan en el archivo de configuración
y no pueden combinarse con los subcomandos `config` o `configure`.

```bash
octomind -c max_identical_rounds=0 run
octomind run -c max_identical_rounds=0 -c log_level=debug
```

El archivo de configuración global está en `~/.local/share/octomind/config/config.toml` en macOS y Linux
(`%LOCALAPPDATA%\octomind\config\config.toml` en Windows). Cambia la ruta de carga con `OCTOMIND_CONFIG_PATH`, o
reubica el árbol de datos con `OCTOMIND_DATA_DIR`. Consulta [Variables de entorno](04-environment-variables.es.md) para ver cómo la carga y el
guardado usan estas rutas.

### Recarga de configuración (Unix)

En Unix, confirma que el proceso en ejecución es Octomind 0.80.2 o posterior; las versiones antiguas pueden terminar con SIGHUP.
Tras guardar la configuración, usa `kill -HUP <pid>` sobre un `octomind run`, `octomind acp` u `octomind server` en marcha.
El mismo proceso continúa y los turnos en curso conservan su configuración. Los cambios aceptados se aplican a sesiones nuevas y al siguiente
turno; los rechazados dejan activa la última configuración aceptada. Windows no admite esta señal. Consulta
[recarga de configuración](../usage/03-configuration.es.md#recargar-un-proceso-en-marcha-unix) para los ajustes que requieren reinicio.

### Resolución de TAG

`run`, `server` y `acp` aceptan un `TAG` opcional:

- Un **nombre de rol**: se compara con los `[[roles]]` de tu configuración. Un rol con el mismo nombre que un agente de tap tiene prioridad.
- Un **nombre de agente de tap** (p. ej. `developer`): se resuelve con tus [taps](../integration/04-tap-system.es.md) instalados; el agente base de un espacio de nombres `<name>` es el archivo `agents/<name>/default.toml` de un tap. Lo mismo vale para `acp` y el comando `/role`. El parámetro `role` de la herramienta `tap` solo alcanza agentes de tap, así que un rol de configuración nunca gana ahí.
- Una **variante** `<namespace>:<variant>` (p. ej. `acme:reviewer`): el archivo `agents/<namespace>/<variant>.toml` de un tap privado. `<namespace>:default` es el agente base `<namespace>`. Una variante que ningún tap tiene es un error que lista los agentes del espacio de nombres. La variante es la excepción; una especialidad es una habilidad ([Habilidad o variante](../integration/04-tap-system.es.md#habilidad-o-variante)).
- Omitido: usa la etiqueta `default` de la configuración.

Prioridad de resolución del modelo, de mayor a menor: anulación explícita en ejecución > perfil de rol > asignación por nombre de tap > el
`[model]` principal obligatorio.

Solo `run` y `workflow` aceptan `--format`. Ambos admiten únicamente `plain` o `jsonl`; clap rechaza cualquier
otro valor.

## `octomind configure`

Una pantalla lista primero el hub de Octomind (recomendado), luego cada proveedor admitido y al final «Skip for now». Escribe para
filtrar, Enter para elegir, Esc funciona como Skip. La configuración del hub reutiliza `octomind login` y pone en `octohub:auto`
tanto el modelo principal como el de compresión. Los proveedores cuya clave ya existe salen primero. En un proveedor directo, el asistente pide
con entrada oculta su clave y cualquier otra variable obligatoria que falte (una entrada vacía vuelve a preguntar) y ofrece una
lista de modelos filtrable con una fila «other» para escribir un ID de modelo. Las listas de OpenRouter y Ollama Cloud se obtienen de
sus catálogos públicos; si falla, escribes el ID. Tras el modelo principal, pregunta `Use <model> for compression too? It shortens long conversations; a cheaper model often fits. [Y/n]`; Enter lo deja para ambos, `n` abre un selector para el modelo de compresión.

```bash
octomind configure
```

Solo cambian `[model].name` y `[compression.model].name` en el archivo de configuración elegido;
los comentarios y demás ajustes se conservan. Las configuraciones nuevas usan la plantilla incrustada. Las credenciales van al
`<data-dir>/config/.env` del usuario, con permisos solo del propietario en Unix, y nunca a `config.toml`.
Omitir deja igual una configuración existente; en la primera ejecución escribe la plantilla predeterminada. El resumen final muestra cada
modelo, proveedor y si su clave está presente.

Besydr, el programa que revisa el trabajo del agente, usa dos modelos propios, `octohub:auto` por defecto, que necesitan el hub. Después de que elijas tu propio proveedor, y solo si Besydr está instalado, el asistente explica qué es Besydr, muestra la línea de `besydr config --check` y pregunta `Set up Besydr's models now? [y/N]`; `y` ejecuta `besydr configure`, Enter lo salta. El hub y Omitir no preguntan nada. Cuando la configuración tiene un plugin `besydr` activado, el resumen incluye una fila `besydr`: `on` con el modelo, `off` con el motivo, `not installed yet`, o `unknown` si la comprobación falla.
Usa `octomind configure` de nuevo, `/model provider:model` para una sola sesión, o edita la ruta de configuración mostrada.

La pantalla también aparece antes de crear una configuración que falta en el primer lanzamiento interactivo de `octomind` u `octomind run`.
Tanto stdin como stdout deben ser terminales, sin `--format` ni `--daemon`. Otros comandos y las ejecuciones no interactivas
mantienen el comportamiento actual de configuración por defecto sin preguntar. `configure` explícito exige ambos terminales;
para automatizar, usa `octomind config --model provider:model` y edita `config.toml`.

## `octomind login`

Inicia sesión en el hub de Octomind: confirmas un código en el navegador y Octomind guarda tu clave del hub en su archivo `.env`.

| Opción | Descripción |
|------|-------------|
| `--force` | Vuelve a iniciar sesión aunque la máquina ya tenga sesión de cuenta. |
| `--no-browser` | Imprime la URL de confirmación en lugar de intentar abrirla. |

```bash
octomind login
octomind login --force --no-browser
```

Usa `octomind login chatgpt` para iniciar sesión con una cuenta de ChatGPT. Los modelos con el prefijo `chatgpt:` usan el
plan de ChatGPT de la cuenta conectada:

```bash
octomind login chatgpt
octomind run -m 'chatgpt:<model>'
```

Añade `--force` para iniciar sesión de nuevo o `--no-browser` para imprimir la URL de autorización en lugar de abrirla. Consulta la
[referencia de proveedores](../usage/04-providers.es.md#referencia-de-proveedores) para el prefijo `chatgpt:`.

## `octomind config [OPTIONS]`

Crea, valida, muestra o actualiza la configuración. Sin opciones, crea una configuración predeterminada si no
existe ninguna; si ya existe, el comando en sí no cambia nada.

Octomind carga la configuración antes de ejecutar el subcomando, así que incluso `--show` o `--validate` pueden crearla o migrarla.

**Opciones que modifican** (aplican cambios y guardan en la ruta de configuración cargada):

| Opción | Descripción |
|------|-------------|
| `--model MODEL` | Define el modelo de primer nivel (formato `provider:model`). |
| `--log-level <none\|info\|debug>` | Define el nivel de registro (sin distinguir mayúsculas); otro valor es un error. |
| `--mcp-providers <a,b,c>` | **Sustituye** la lista de servidores MCP: borra todos los configurados y añade cada nombre como servidor `builtin` (tiempo de espera 30s). |
| `--mcp-server <name,key=value,...>` | Añade o actualiza un servidor MCP. Ver [detalles del formato de `--mcp-server`](01-cli-reference.es.md) abajo. |
| `--system TEXT` | Escribe o restablece el campo antiguo `system` de primer nivel. Los prompts de sesión actuales salen de `[[roles]].system`, así que mejor edita el rol. |
| `--markdown-enable BOOL` | Activa o desactiva el renderizado de markdown. |
| `--markdown-theme THEME` | Define el tema de markdown (debe ser uno de los de `--list-themes`). |

**Opciones de inspección y mantenimiento:**

| Opción | Descripción |
|------|-------------|
| `--show` | Muestra un resumen seleccionado (modelo, registro, renderizado, roles, credenciales y MCP), no el TOML completo. |
| `--validate` | Valida la configuración sin hacer cambios. |
| `--list-themes` | Lista los temas de markdown disponibles. |
| `--upgrade` | Actualiza y reescribe el archivo de configuración estándar cuando hace falta migrar. |

**Nota sobre `--api-key`:** el analizador acepta un argumento `--api-key provider:key`, pero la ruta de modificación lo rechaza en
ejecución: las claves de API nunca pueden guardarse en el archivo de configuración por seguridad. Define la variable de entorno del
proveedor; [Variables de entorno](04-environment-variables.es.md) lista las variables de credenciales y trae un ejemplo.

`--list-themes`, `--show`, `--validate` y `--upgrade` se ejecutan solas: combinar una con otra de ellas o con una
opción que modifica (incluida `--api-key`) se rechaza como error de uso. Las opciones con valor toman uno. `--markdown-enable` requiere
`true` o `false`; `--system default` borra el prompt antiguo.

```bash
octomind config --model octohub:auto --log-level debug
octomind config --markdown-enable true --markdown-theme dark
octomind config --system default
octomind config --mcp-providers core,runtime,orchestration
octomind config --upgrade
```

`--api-key PROVIDER:KEY` no tiene forma corta y toma una cadena; usa credenciales de entorno en su lugar.

### Formato de `--mcp-server`

`--mcp-server name,key=value,...`: el primer elemento separado por comas es el nombre del servidor; el resto son pares `key=value`:

| Clave | Significado |
|-----|---------|
| `type` | `http`, `stdio` o `builtin` (por defecto `http`). |
| `url` | URL del endpoint: **obligatoria** para `http`. |
| `command` | Ejecutable que lanzar: **obligatorio** para `stdio`. |
| `args` | Argumentos separados por espacios para un comando `stdio`. |
| `timeout` / `timeout_seconds` | Tiempo de espera por operación en segundos (por defecto `30`); el progreso de la llamada reinicia el plazo de inactividad, y el plazo queda en pausa mientras el usuario responde una elicitación MCP. |

El nombre no puede estar en blanco y cada opción debe contener `=`. Solo el primer `=` separa clave y valor, así que `url=http://localhost:9000/mcp?mode=read` y `args=--mode=read` conservan sus valores. La entrada mal formada se informa y no se guarda nada.

```bash
# HTTP server
octomind config --mcp-server "search,url=http://localhost:9000,timeout=60"

# stdio server
octomind config --mcp-server "files,type=stdio,command=octofs"
```

**Ejemplos:**

```bash
# Create a default config (only if none exists; otherwise reports
# the current state with no changes — it does NOT regenerate).
octomind config

# Show current settings
octomind config --show

# Validate config
octomind config --validate

# List themes
octomind config --list-themes
```

## `octomind run [TAG]`

Inicia una sesión de IA interactiva o no interactiva.

| Opción | Corta | Descripción |
|------|-------|-------------|
| `TAG` | | Nombre de rol o etiqueta de agente de tap (p. ej. `developer`, o `acme:reviewer` para una variante de un tap privado). Si se omite usa el `default` de la configuración (`assistant`). |
| `--name NAME` | `-n` | Crea una sesión con nombre o la reanuda si ya existe. |
| `--resume [SESSION]` | `-r` | Reanuda por nombre; en un TTY interactivo, `--resume` a secas abre el selector de sesiones recientes |
| `--resume-recent` | | Reanuda la sesión más reciente del directorio actual |
| `--format FORMAT` | | Modo de salida: solo `plain` o `jsonl`; otros valores se rechazan. Sin definir por defecto, equivale a `plain`. |
| `--model MODEL` | `-m` | Sustituye el modelo (formato `provider:model`) |
| `--readonly` | | Inicia una sesión de solo lectura: solo se ofrecen y pueden ejecutarse herramientas cuya anotación MCP `readOnlyHint` sea verdadera. Una sin ella cuenta como mutable, y los ejecutores de shell declaran `readOnlyHint: false`, así que no hay shell. La sesión no puede delegar, y `/run` y `/workflow` se rechazan. El modo dura toda la sesión y se restaura al reanudarla, con o sin la opción; `--readonly` al reanudar una sesión con escritura la deja de solo lectura desde entonces. En modo código el catálogo de herramientas lista solo las de lectura. Restringe las herramientas que puede llamar el modelo; los scripts que configuraste (scripts `validate` de habilidades, scripts de salvaguardas, hooks) se siguen ejecutando. |
| `--daemon` | | Mantiene viva la sesión para mensajes inyectados. Combínala con `--format jsonl` para uso sin interfaz; en un TTY sigue admitiendo interacción. |
| `--sandbox` | | Restringe las escrituras al directorio de trabajo. Ver [Sandbox](#sandbox). |
| `--hook NAME` | | Activa hooks de webhooks por nombre (definidos en `[[hooks]]`). Repetible. Ver [Daemon y hooks](../integration/03-daemon-and-hooks.es.md). |
| `--schema PATH` | | Ruta a un archivo con un **objeto** JSON Schema. Obliga a que la salida del modelo lo cumpla (salida estructurada). El modelo resuelto debe admitirla o la ejecución falla de inmediato. Ver nota abajo. |

**Interactividad y `--format`:** `--format` está sin definir por defecto. Si se omite y stdin es un TTY, la sesión es
**interactiva**. Si se da `--format` (`plain` o `jsonl`) **o** stdin viene por tubería, es
**no interactiva** y lee la entrada de stdin. Internamente, un formato sin definir equivale a `plain`.

`run` no tiene argumento de mensaje: su único argumento posicional es `TAG`. Con `--format`, una ejecución sin daemon requiere
stdin por tubería no vacío; un TTY da error. Reanudar sin etiqueta explícita restaura el rol guardado.

**Modo daemon:** `--daemon` mantiene viva la sesión tras un turno. Combínalo con `--format jsonl` para un flujo de eventos sin
interfaz. Conectado a un TTY sin `--format`, el arranque usa una entrada inicial vacía y la terminal sigue
interactiva. Inyecta más mensajes con [`octomind send --name <name>`](#octomind-send).

**Salida estructurada (`--schema`):** pasa la ruta de un archivo con un **objeto** JSON Schema para restringir la salida del modelo. El
esquema se aplica a cada respuesta del asistente durante la vida de la sesión (varios turnos, reanudaciones y modo
daemon), mientras las llamadas de herramientas siguen fluyendo con normalidad. Si el modelo resuelto no declara salida estructurada,
la ejecución falla antes de la petición al proveedor. El esquema es una anulación solo en ejecución y no se guarda, así que vuelve a pasarlo al
reanudar. Es más útil con `--format jsonl`. Hay un ejemplo listo en
[`config-templates/todos.schema.json`](../../config-templates/todos.schema.json).

**Ejemplos:**

```bash
# Interactive session with the default tap agent
octomind run

# Tap agent
octomind run developer

# Read-only session
octomind run developer --readonly

# Non-interactive: pipe message via stdin
echo "Explain the auth module" | octomind run --format plain

# Named session
octomind run --name feature-auth

# Resume session
octomind run --resume feature-auth
octomind run --resume-recent

# Daemon mode with webhook
echo "Wait for build events" | octomind run --name ci-watcher --daemon --format jsonl --hook github-push

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6

# Structured output — constrain replies to a JSON Schema (structured-output models only)
echo "List the top 3 TODOs" | octomind run developer --format jsonl --schema config-templates/todos.schema.json
```

## `octomind server [TAG]`

Arranca un servidor WebSocket para sesiones de IA remotas.

| Opción | Corta | Descripción |
|------|-------|-------------|
| `TAG` | | Nombre de rol o de agente de tap |
| `--host HOST` | | Dirección de escucha (por defecto: `127.0.0.1`) |
| `--port PORT` | `-p` | Puerto (por defecto: `8080`) |
| `--sandbox` | | Restringe las escrituras al directorio de trabajo. Ver [Sandbox](#sandbox). |
| `--allow-origin ORIGIN` | | Autoriza una cabecera `Origin` de navegador; repetible. Los orígenes no listados se rechazan; los clientes nativos sin `Origin` no necesitan entrada. |

**Ejemplos:**

```bash
octomind server
octomind server --host 0.0.0.0 --port 9090
octomind server developer --sandbox
octomind server --allow-origin http://localhost:3000
```

## `octomind acp [TAG]`

Funciona como agente de Agent Client Protocol por stdio (para integración con editores).

| Opción | Corta | Descripción |
|------|-------|-------------|
| `TAG` | | Nombre de rol o de agente de tap |
| `--readonly` | | Igual que `octomind run --readonly`: solo se ofrecen y ejecutan herramientas con `readOnlyHint` verdadero, y la sesión no puede delegar. |
| `--name NAME` | `-n` | Nombre de sesión (se usa cuando el cliente crea una) |
| `--resume SESSION` | `-r` | Reanuda una sesión concreta por nombre |
| `--resume-recent` | | Reanuda la sesión más reciente |
| `--model MODEL` | `-m` | Sustituye el modelo (formato `provider:model`) |
| `--effort LEVEL` | | Sustituye el nivel de razonamiento: `none`, `low`, `medium`, `high`, `xhigh` o `max`. Sin ella, las sesiones usan el nivel configurado del rol. Una sesión reanudada sin la opción conserva el nivel con el que empezó. |
| `--sandbox` | | Restringe las escrituras al directorio de trabajo. Ver [Sandbox](#sandbox). |

**Ejemplos:**

```bash
octomind acp
octomind acp developer --sandbox
octomind acp -m openai:gpt-5.6-luna
```

## `octomind tap [TAP] [PATH]`

Añade o lista taps de registro (orígenes de agentes al estilo Homebrew). Sustituye `myorg/my-tap` y la ruta local de abajo por tu propio
tap. `myorg/my-tap` se resuelve al repositorio `myorg/octomind-my-tap`.

| Argumento | Descripción |
|----------|-------------|
| `TAP` | Identificador del tap (formato `user/repo`). Omítelo para listar todos. |
| `PATH` | Ruta local opcional. Si se da, crea un enlace simbólico en lugar de clonar desde GitHub. |

**Ejemplos:**

```bash
# List all taps
octomind tap

# Add tap from GitHub
octomind tap myorg/my-tap

# Add local tap (symlink)
octomind tap myorg/my-tap /path/to/local/tap
```

## `octomind tap init <TAP>`

Crea un repositorio de tap nuevo a partir de la plantilla del tap predeterminado (`scaffolds/tap/` en
[muvon/octomind-tap](https://github.com/muvon/octomind-tap)). Renderiza la plantilla, la valida, ejecuta `git init` y
registra el directorio como tap local: el agente inicial se puede ejecutar de inmediato.

| Argumento | Descripción |
|----------|-------------|
| `TAP` | Identificador del tap nuevo (formato `user/repo`). |
| `--agent NAME` | Nombre del agente inicial: letras minúsculas, dígitos y guiones, sin `:`. Se escribe en `agents/<name>/default.toml`. Por defecto, el nombre del repositorio. |
| `--dir DIR` | Directorio de destino. Por defecto `./octomind-<repo>`. |

**Ejemplos:**

```bash
# Scaffold ./octomind-team, validate, git init, register as local tap
octomind tap init acme/team --agent team

# Then run the starter agent (team)
octomind run team

# Custom starter agent and destination
octomind tap init acme/team --agent legal --dir ~/work/acme-tap
```

El destino debe no existir o ser un directorio vacío. El renderizado falla si queda algún marcador de la plantilla sin resolver o falla el
comando de validación que declare la plantilla instalada.

## `octomind untap <TAP>`

Quita un tap añadido antes. `TAP` es obligatorio; usa un identificador de los que lista `octomind tap`.

```bash
octomind untap myorg/my-tap
```

## `octomind vars`

Muestra todas las variables de marcador y sus valores actuales.

| Opción | Corta | Descripción |
|------|-------|-------------|
| `--preview` | `-p` | Muestra una vista breve (hasta 3 líneas) de cada valor |
| `--expand` | `-e` | Muestra los valores expandidos completos |

Sin opciones, `vars` funciona en modo **lista** (nombres y descripciones). No puedes combinar `--preview` y `--expand`.

```bash
octomind vars
octomind vars --preview
octomind vars --expand
```

Muestra el conjunto de marcadores que informa `octomind vars`: `{{DATE}}`, `{{SHELL}}`, `{{OS}}`, `{{BINARIES}}`, `{{CWD}}`,
`{{HOME}}`, `{{SYSTEM}}` (información completa del sistema), `{{CONTEXT}}` (README + git status + árbol git), `{{GIT_STATUS}}`,
`{{GIT_TREE}}` y `{{README}}`. (`{{ROLE}}` se sustituye en los prompts de rol, pero **no** está entre los valores que lista `vars`.)

## `octomind send`

Inyecta un mensaje en una sesión con nombre en marcha.

Funciona con cualquier sesión en marcha que haya arrancado su escuchador de inyección (normalmente una lanzada con `--daemon`,
pero no solo). El mensaje llega a la sesión por un transporte según el sistema:

- **Unix:** un socket de dominio Unix en `<run_dir>/<stem>.sock` (los nombres largos se acortan y reciben como sufijo los ocho primeros dígitos de un SHA-256) (el directorio de ejecución es `$XDG_RUNTIME_DIR/octomind/`, o `<system tmp>/octomind-<uid>/` cuando la variable no está definida).
- **Windows:** una canalización con nombre `\\.\pipe\octomind-<name>`.

La sesión responde `ok` si se entrega; cualquier otra respuesta se trata como error y se informa.

| Opción | Corta | Descripción |
|------|-------|-------------|
| `--name NAME` | `-n` | Nombre de la sesión en marcha a la que enviar (obligatorio) |
| `MESSAGE` | | Texto del mensaje. Si se omite, se lee de stdin. |

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Check build status"
```

## `octomind workflow [NAME|FILE]`

Ejecuta un flujo de trabajo de varios pasos definido en un archivo TOML.

| Opción | Corta | Descripción |
|------|-------|-------------|
| `NAME|FILE` | | Nombre de flujo de un tap o ruta TOML local. Omítelo para listar los flujos de taps disponibles. |
| `--dry-run` | | Valida e imprime el plan de ejecución sin ejecutar pasos |
| `--format <FORMAT>` | | Solo `plain` o `jsonl`; otros valores se rechazan. `jsonl` emite en stdout un evento `assistant` por paso y un evento `cost` agregado al final |

Ejecutar un flujo lee la entrada de stdin; listar flujos y `--dry-run` no. Los flujos de taps públicos solo pueden referirse
a roles de taps públicos; los archivos locales no tienen esa restricción. Las respuestas por paso, el progreso, el costo
y las estadísticas de tokens se escriben en **stderr**. Al ejecutar un destino, **stdout** recibe salida solo con `--dry-run` (el
plan de ejecución) o `jsonl`. Listar sin destino también imprime en stdout. Con `--format jsonl`, stdout emite una línea
`{"type":"assistant","content":...,"step":"<name>","session_id":""}` **a medida que termina cada paso** (el resultado final
es simplemente la última) seguida de una línea `{"type":"cost",...}` con tokens y costo agregados. Son las mismas formas de evento
que emite `octomind run --format jsonl`, con un campo `step` extra que identifica el paso de origen (omitido en la
salida de `run`). Los flujos no tienen una única sesión reanudable, así que `session_id` está vacío. Consulta
[Flujos de trabajo](../usage/09-workflows.es.md).

Crea `myflow.toml` en tu directorio de trabajo con esta definición ejecutable de un paso:

```toml
name = "refine"

[[steps]]
name = "refine"
role = "task_refiner"
prompt = "{{input}}"
```

```bash
octomind workflow
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
octomind workflow myflow.toml --dry-run
```

## `octomind completion <SHELL>`

Genera scripts de autocompletado del shell.

| Argumento | Descripción |
|----------|-------------|
| `SHELL` | Shell de destino: `bash`, `zsh`, `fish`, `powershell`, `elvish` |

| Shell | Comando |
|-------|---------|
| Bash | `octomind completion bash > ~/.local/share/bash-completion/completions/octomind` |
| Zsh | `octomind completion zsh > ~/.zfunc/_octomind` |
| Fish | `octomind completion fish > ~/.config/fish/completions/octomind.fish` |
| PowerShell | `octomind completion powershell > octomind.ps1` |
| Elvish | `octomind completion elvish > octomind.elv` |

Crea el directorio de destino antes de redirigir la salida. Para Zsh:

```bash
mkdir -p ~/.zfunc
octomind completion zsh > ~/.zfunc/_octomind
```

Añade `~/.zfunc` al `fpath` de Zsh antes de `compinit` en tu configuración del shell.

Los scripts de **bash**, **zsh**, **fish** y **PowerShell** autocompletan las etiquetas de agente y los nombres de roles en `octomind run <TAB>`, los flujos de taps en
`octomind workflow <TAB>` y los taps instalados en `octomind untap <TAB>`. Obtienen los nombres del comando oculto
`complete`. El script de Elvish no autocompleta estos nombres.

## Comandos internos ocultos

La ayuda normal no los lista, pero puedes invocarlos. Octomind y tu shell los ejecutan por ti. `complete` lee datos de taps
en caché; un subcomando desconocido no imprime nada.

| Comando / argumento | Obligatorio / predeterminado | Significado |
|---|---|---|
| `complete SUBCOMMAND` | Obligatorio | `run` lista etiquetas de agente y roles configurados; `workflow` lista los flujos públicos; `untap` lista los taps instalados. |
| `compact --fold PATH --session-file PATH` | Ambos obligatorios | Un `run` de un solo uso lo arranca al salir para terminar en segundo plano una compresión pendiente. |
| `engine-tools` | Sin argumentos; solo en compilaciones con `server` | Un motor externo lo arranca para acceder a las herramientas de su sesión. |
| `acp --copy` | Desactivado | Lo pone una sesión que arranca una copia de sí misma; la copia no puede arrancar más copias. |
| `acp --bound-tap` | Desactivado; necesita `TAG` y `--name` | Lo pone una ejecución de tap para cargar exactamente el manifiesto fijado para esa ejecución. |

```bash
octomind complete run
octomind complete workflow
```

## Sandbox

Cuando está activo, el sandbox restringe las escrituras con Landlock en Linux o Seatbelt en macOS, conservando las excepciones de estado
y temporales que define cada backend. Está activo si **cualquiera** de los dos, el ajuste `sandbox` de la configuración **o** la opción `--sandbox`,
está definido, y se aplica solo a `run`, `server` y `acp`; los demás subcomandos ignoran ambos. Otras plataformas registran que
el sandbox no se admite.

```bash
octomind run developer --sandbox
```

## Códigos de salida

| Código | Significado |
|------|---------|
| `0` | Éxito. |
| `1` | El comando falló; el error se imprime en stderr. Un `run` sin daemon también sale con `1` cuando falla una llamada al proveedor. |
| `2` | Argumentos de línea de comandos inválidos (los informa el analizador antes de ejecutar nada). |
| `75` | Un `run` no interactivo se detuvo en un umbral de gasto (`max_request_spending_threshold` o `max_session_spending_threshold`). stderr termina con `Stopped: request spending threshold reached` o `Stopped: session spending threshold reached`. La sesión se guarda, así que puede reanudarse (`EX_TEMPFAIL`). |
| `130` | Se forzó la parada de una sesión `run`: un segundo Ctrl+C, o SIGTERM en Unix. El primer Ctrl+C solo cancela la operación actual. Un `server` también sale con `130` si una segunda petición de parada interrumpe su apagado. |

En un TTY interactivo, un umbral de gasto de sesión pregunta `Do you want to continue? (y/N)` en lugar de detener el
proceso con `75`.

## Preguntas frecuentes

- **¿Por qué `--format` rechaza el arranque?** Envía un prompt no vacío por tubería; un stdin vacío redirigido también falla en modo daemon.
- **¿Por qué falla `--resume` a secas en un script?** Indica un nombre de sesión; el selector requiere un TTY interactivo.
- **¿Por qué falla `send`?** La sesión receptora debe seguir en marcha con su escuchador de inyección activo. Una sesión
  solo guardada no puede recibir mensajes.
- **¿Por qué falla un hook?** Los nombres de `--hook` deben existir en `[[hooks]]`; consulta
  [Daemon y hooks](../integration/03-daemon-and-hooks.es.md) para una configuración completa.

## Ayuda y versión

| Opción | Corta | Descripción |
|------|-------|-------------|
| `--help` | `-h` | Ayuda raíz o del subcomando. |
| `--version` | `-V` | Opción de versión raíz; no la heredan los subcomandos. |

```bash
octomind --version
octomind help tap init
octomind run --help
```

## Mapa del código

Registro de la CLI: [main.rs](../../src/main.rs). Estructuras de argumentos y comportamiento: [run.rs](../../src/commands/run.rs),
[config.rs](../../src/commands/config.rs), [server.rs](../../src/commands/server.rs),
[acp.rs](../../src/commands/acp.rs), [tap.rs](../../src/commands/tap.rs), [untap.rs](../../src/commands/untap.rs),
[login.rs](../../src/commands/login.rs), [send.rs](../../src/commands/send.rs),
[vars.rs](../../src/commands/vars.rs),
[workflow.rs](../../src/commands/workflow.rs), [complete.rs](../../src/commands/complete.rs). Esquema de archivos de flujo: [schema.rs](../../src/workflow/schema.rs).
Rutas de estado: [directories.rs](../../src/directories.rs).

## Ver también

- [Comandos de sesión](02-session-commands.es.md)
- [Referencia de configuración](03-config-reference.es.md)
- [Variables de entorno](04-environment-variables.es.md)
- [Flujos de trabajo](../usage/09-workflows.es.md)
