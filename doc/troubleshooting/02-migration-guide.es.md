# Guía de migración: actualizar Octomind y su configuración

Usa esta guía al actualizar una instalación de Octomind o al portar una configuración escrita a mano al esquema actual,
la versión 32. Cubre los cambios en la configuración de modelos y herramientas y la recuperación cuando una actualización no carga.

## Copia de seguridad y actualización

La carga de la configuración puede actualizar el archivo seleccionado antes de que se ejecute ningún comando, incluidos `config --show` y
`config --validate`. Haz primero una copia de todo el directorio de configuración para incluir los archivos hermanos.
En Linux/macOS, con la ubicación estándar:

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
cp -R "$migration_config_dir" "${migration_config_dir}.before-upgrade"
octomind config --upgrade
octomind config --validate
```

Elige un destino de copia libre si `.before-upgrade` ya existe. La cadena de migración registrada actualiza
los archivos antiguos al esquema `35`; una versión ausente se trata como `0`. Crea una copia antes de sustituir el archivo
seleccionado de forma atómica e imprime la ruta de la copia. Solo transforma los campos de sus pasos de migración: un
sello de versión actualizado no demuestra que una configuración histórica tenga todos los campos hoy obligatorios.

No edites `version` para forzar u omitir una migración. `--upgrade` no repara archivos que ya están al día.

### Ubicación del archivo de configuración

| Ajuste | Qué selecciona |
|---|---|
| Predeterminada en Linux/macOS | `~/.local/share/octomind/config/config.toml` |
| Predeterminada en Windows | `octomind\config\config.toml` de Local AppData |
| `OCTOMIND_DATA_DIR` | Raíz de datos para configuración, sesiones, credenciales, registros y otro estado persistente |
| `OCTOMIND_CONFIG_PATH` | Archivo de configuración que cargar y autoactualizar; su directorio padre aporta los TOML hermanos |

No se buscan ubicaciones de configuración antiguas. Para migrar un archivo guardado en otro sitio, define su ruta completa.
Por ejemplo, si tu archivo antiguo es `~/.config/octomind/config.toml`:

```bash
cp -R "$HOME/.config/octomind" "$HOME/.config/octomind.before-upgrade"
OCTOMIND_CONFIG_PATH="$HOME/.config/octomind/config.toml" octomind config --validate
```

Ese arranque autoactualiza el archivo seleccionado antes de validar la configuración fusionada. El manejador explícito
`config --upgrade` apunta a `<data-root>/config/config.toml` aunque `OCTOMIND_CONFIG_PATH` seleccione
otro archivo; usa el comando de validación de arriba para una ruta propia. El `.env` de usuario sigue en
`<data-root>/config/`.

### Dividir una configuración monolítica

El cargador fusiona primero `config.toml`, después los demás `*.toml` en orden alfabético y los `mcp-*.toml`
al final. Las tablas se fusionan de forma recursiva; las entradas con el mismo nombre en arrays como `[[roles]]` y `[[mcp.servers]]` se sustituyen
enteras por la última. Los arrays escalares como `server_refs` se sustituyen.

Guarda las copias fuera de ese directorio o con un sufijo distinto de `.toml`. Mueve las entradas de servidor completas a un
`mcp-servers.toml` hermano, por ejemplo:

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []
```

Esto sustituye cualquier entrada `runtime` anterior. La cadena de actualización por versiones se ejecuta sobre el archivo seleccionado, no sobre
cada hermano; revisa también las capas en busca de claves antiguas, roles duplicados y tipos de servidor.

## Perfil de modelo y formato de proveedor

La versión `12` mueve la antigua cadena raíz de modelo y los ajustes planos de generación a `[model]`.
Este ejemplo completo mantiene una elección explícita de proveedor y modelo:

```toml
[model]
name = "openrouter:anthropic/claude-sonnet-4-6"
reasoning_effort = "medium"
max_tokens = 32768
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

Todos los nombres de modelo requieren el formato `provider:model`. Octomind hace peticiones para dos fines propios, la
conversación principal y la compresión; un rol puede sustituir el perfil principal:

| Perfil | Propósito y herencia |
|---|---|
| `[model]` | Base principal completa obligatoria |
| `[roles.model]` | Anulación parcial para las peticiones principales de ese rol; lo omitido hereda el principal |
| `[compression.model]` | Decisiones y resúmenes de compresión; lo omitido hereda el principal |

La migración a la versión `12` renombra `[compression.decision]` a `[compression.model]` y su clave `model` a `name`.
Los ajustes de modelo del supervisor que anidó en `[supervisor.model]` desaparecieron con el supervisor en la versión 32;
ver [Referencia de la versión 32](#versión-32-el-supervisor-pasó-a-ser-un-plugin). El bloque de compresión migrado rellena los
parámetros ausentes desde la plantilla; revisa esos valores explícitos si querías que siguieran los cambios del perfil principal.

Para compartir los ajustes principales cambiando solo el nombre del modelo de compresión, sustituye el bloque existente por:

```toml
[compression.model]
name = "octohub:auto"
```

Las asignaciones de taps y los campos `model` de los pasos de flujos siguen siendo cadenas, no tablas de perfil. Una anulación de tap en la configuración es así:

```toml
[taps]
"developer" = "octohub:auto"
```

Los perfiles principal y de compresión de fábrica usan `octohub:auto`. La migración no exige sustituir
una elección de modelo intencionada por ese valor. Autentica el modelo predeterminado con:

```bash
octomind login
```

Consulta [Proveedores](../usage/04-providers.es.md) para las credenciales de cada proveedor.

### Las claves de API solo van en el entorno

Las credenciales de proveedores se leen del entorno. Quita los bloques de proveedor antiguos con `api_key` después
de pasar las credenciales a tu entorno. `octomind login` guarda `OCTOHUB_API_KEY` en el `.env` de usuario;
`config --api-key` solo informa de que las claves en archivos de configuración no se admiten. Para otro proveedor, sustituye por la
clave que te dio:

```bash
export OPENROUTER_API_KEY="your-provider-issued-key"
```

Los valores del `.env` del proyecto sustituyen a los del `.env` de usuario, que sustituyen al entorno del proceso. Consulta
[Problemas habituales](01-common-issues.es.md#clave-no-encontrada) si una clave antigua sigue ganando.

## Configuración de roles

Sustituye las tablas antiguas de rol con nombre por una entrada `[[roles]]` completa. Para un rol local con los servidores integrados:

```toml
[[roles]]
name = "developer"
system = "You are the project developer. Work in {{CWD}}."
welcome = ""

[roles.model]
name = "openrouter:anthropic/claude-sonnet-4-6"

[roles.mcp]
server_refs = ["core", "orchestration", "runtime"]
allowed_tools = ["core:*", "orchestration:*", "runtime:*"]
```

| Ajuste antiguo | Acción actual |
|---|---|
| Tablas con nombre como `[developer]` | Usa `[[roles]]` con `name`, `system` y `welcome` |
| `enabled` del rol | Quítalo; los roles definidos son seleccionables |
| `enable_layers` o `workflow` del rol | Quítalo; usa la CLI externa de flujos para orquestar varios pasos |
| Ajustes planos de modelo del rol | Pon las anulaciones admitidas en `[roles.model]` |
| `enabled` de MCP | Selecciona servidores con `[roles.mcp].server_refs` y concede herramientas con `allowed_tools` |

Arranca el rol local de arriba con:

```bash
octomind run developer
```

El `default` raíz es `assistant` en la plantilla y se aplica cuando `run`, `acp` o `server` no reciben etiqueta.
Para que tu nuevo rol local sea el predeterminado, define esto antes de cualquier cabecera de tabla:

```toml
default = "developer"
```

## Configuración MCP

Usa entradas de servidor explícitas en lugar de las listas antiguas `[mcp].enabled` o `providers`:

```toml
[mcp]
allowed_tools = []

[[mcp.servers]]
name = "core"
type = "builtin"
timeout_seconds = 30
tools = []
```

Cada servidor tiene su tipo, tiempo de espera y lista de herramientas. Selecciona los estáticos con `server_refs` o una coincidencia exacta de
`auto_bind`. Un `allowed_tools` de rol vacío significa sin filtrado; una lista no vacía necesita las concesiones correspondientes.

### Traslado del espacio de nombres runtime

La superficie integrada actual se reparte en tres servidores:

| Servidor | Herramientas actuales |
|---|---|
| `core` | `recall`, anunciada cuando la atención de compresión o su gobierno están activados |
| `runtime` | `mcp`, `skill`, `capability` |
| `orchestration` | `tap`, `schedule`, `monitor` |

No existe la herramienta MCP `plan`. El plan lo define un plugin y `/plan` lo muestra.
Añade los bloques de servidor que falten a una configuración escrita a mano; ya están en la plantilla:

```toml
[[mcp.servers]]
name = "runtime"
type = "builtin"
timeout_seconds = 30
tools = []

[[mcp.servers]]
name = "orchestration"
type = "builtin"
timeout_seconds = 30
tools = []
```

El ejemplo de rol local de arriba concede estos servidores. Quita las referencias y concesiones de los que no necesites.
Para delegar, concede `orchestration:tap` explícitamente. La configuración v36 quita el envoltorio ACP de fábrica;
las entradas `[[agents]]` propias requieren migración manual a roles de tap. Inspecciona las herramientas en una sesión nueva:

```text
/mcp list
/plan
```

### Filesystem es externo; los servidores de proceso usan `stdio`

`filesystem` no es integrado. La configuración predeterminada no tiene entrada de servidor para él; la configuración de taps o capacidades puede
aportar un servidor externo. El `server_refs` de un rol por sí solo no crea ese servidor.

Si tu configuración declara `filesystem` como `type = "builtin"`, quita ese bloque cuando el tap elegido aporte el
servidor. Si la configuración del servidor es tuya y tienes `octofs` instalado, sustitúyelo por:

```toml
[[mcp.servers]]
name = "filesystem"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
auto_bind = ["developer"]
```

Usa el nombre de rol exacto en `auto_bind`; para el rol local de arriba, cámbialo a `["developer"]`.
Los servidores enlazados automáticamente reciben además un comodín cuando la lista de permitidos del rol no está vacía.

El tipo de servidor TOML es `"stdio"`, nunca `"stdin"`. La cadena de actualización no reescribe tipos de servidor ni sustituye
declaraciones de filesystem integrado. Consulta [Problemas habituales](01-common-issues.es.md#no-se-encuentra-una-herramienta) para el cableado estático de roles.

## Configuración de comandos

Pon los comandos que invoca el usuario en `[[commands]]`. Esta es la entrada `reduce` de fábrica; sustituye una entrada obsoleta
en vez de añadir otra con el mismo nombre:

```toml
[[commands]]
name = "reduce"
description = "Compress session history for cost optimization during ongoing work"
command = "octomind acp reduce"
input_mode = "all"
output_mode = "replace"
output_role = "assistant"
```

`[[layers]]` ya no existe. Borra las entradas antiguas: `octomind config --validate` las informa como claves desconocidas y sale con 1.
El `command` selecciona un proceso ACP y un rol; el modelo, el prompt de sistema y los ajustes MCP pertenecen a ese rol.
La plantilla incluye el rol `reduce` usado arriba.

| Campo | Requisito |
|---|---|
| `name`, `description`, `command` | Cadenas obligatorias |
| `input_mode`, `output_mode`, `output_role` | Obligatorios; aquí todo el historial se sustituye por la salida del asistente |
| `workdir` | Opcional; por defecto `"."` |

Quita los campos antiguos `builtin`, `enabled`, `enable_tools`, `model` y `max_tokens`. Ejecuta el comando
dentro de una sesión con:

```text
/run reduce
```

### Migración de la configuración de flujos

`[[workflows]]` en la configuración principal y los campos `workflow` de rol no son el esquema de flujos actual.
Porta las definiciones antiguas a archivos independientes con [Flujos de trabajo](../usage/09-workflows.es.md).
Puedes ejecutar un archivo desde el shell con `octomind workflow <file.toml>` o usar `/workflow <name> <input>`
dentro de una sesión para flujos de taps. Cuando tengas guardado un archivo independiente como `workflow.toml` en tu proyecto:

```bash
octomind workflow workflow.toml --dry-run
printf '%s\n' 'Review the project and summarize the findings.' | octomind workflow workflow.toml --format jsonl
```

`--dry-run` valida la definición e imprime un plan sin ejecutar pasos. Ejecutar requiere stdin no vacío;
`--format jsonl` expone en stdout los resultados de los pasos y el costo total. Guarda los archivos de flujos fuera del directorio de configuración,
donde todo `.toml` se trataría como configuración.

## CLI y comandos de sesión

`octomind run` recibe una etiqueta opcional, no un argumento de mensaje. Para portar una invocación de un solo uso, pasa el prompt por tubería:

```bash
printf '%s\n' 'Explain this project.' | octomind run --format plain
```

| Superficie | Comportamiento actual |
|---|---|
| `/save` | No admitido; las sesiones se guardan solas, también al salir normalmente de la CLI |
| `/skill` | Lista habilidades; un número elige página, `*` filtra, un nombre exacto activa o desactiva |
| `/plan` | Muestra de solo lectura el plan que definió un plugin; sin plugin no hay plan |
| `/done` | Fuerza la compresión en un límite de tarea explícito |
| `/help` | Muestra la lista de comandos de sesión |

Para descubrir e inspeccionar:

```text
/help
/skill
/skill 2
/skill *review*
/plan
```

Para activar o desactivar una habilidad, sustituye `NAME` por un nombre exacto devuelto por `/skill`:

```text
/skill NAME
```

Consulta [Comandos de sesión](../reference/02-session-commands.es.md) para la superficie completa.

## Dudas habituales al actualizar

### ¿Por qué falla la validación antes de que corra `--upgrade`?

La CLI carga y valida la configuración antes de despachar el comando. Un TOML no válido o un archivo hermano incompatible puede
detenerla ahí. Arregla el archivo que nombra el error, compara los campos obligatorios con
[la plantilla](../../config-templates/default.toml) y vuelve a intentarlo:

```bash
octomind config --validate
```

Un archivo ya sellado `35` no se migra de nuevo. No bajes su versión para reparar campos ausentes; restaura los
campos que falten desde la plantilla en sus tablas. En particular, pon las claves escalares de compresión antes de las cabeceras anidadas
`[compression.attention]` o `[compression.model]`.

### ¿Por qué perdió ajustes un rol o un servidor?

Una entrada de array posterior con el mismo nombre sustituye entera la anterior. Inspecciona todos los `.toml` hermanos, sobre todo
`mcp-*.toml`, y conserva completa la entrada de rol o servidor ganadora. Después inspecciona la configuración cargada y una sesión nueva:

```bash
octomind config --show
octomind run
```

```text
/mcp full
```

### ¿Cómo recupero la configuración anterior?

Usa la copia del directorio hecha antes de actualizar. En Linux/macOS, tras detener las sesiones que puedan guardar configuración,
aparta el directorio actualizado y coloca la copia de seguridad en su sitio (elige un destino `.after-upgrade` libre):

```bash
migration_config_dir="${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config"
mv "$migration_config_dir" "${migration_config_dir}.after-upgrade"
cp -R "${migration_config_dir}.before-upgrade" "$migration_config_dir"
```

En una ubicación propia, usa el directorio que copiaste. Arrancar el binario actual contra la configuración antigua restaurada
la vuelve a actualizar. Una configuración más nueva que el esquema admitido por el binario se rechaza; usa un binario
compatible o su copia correspondiente en vez de cambiar el número de versión.

## Referencia de migración de compresión y supervisor

Estas son las transformaciones que implementa la cadena registrada; no hace falta aplicarlas a mano a una
configuración principal antigua compatible:

| Versión de destino | Transformación |
|---|---|
| `3` | Añade `compression.analysis_findings_max_tokens` y la configuración de atención si faltan |
| `4` | Sustituye `compression.pressure_levels` por `threshold` |
| `5` | Añade los ajustes que falten de control y plan del supervisor |
| `6` | Quita ajustes obsoletos de pistas de compresión |
| `7` | Quita jueces obsoletos del supervisor, control de delegación, mandos del detector y ajustes de presupuesto de control y plan |
| `8` | Quita `compression.decision.ignore_cost` |
| `9` | Añade `supervisor.condense.adaptive` (valor de plantilla `false`) |
| `10` | Quita `backend`, `store` y `retrieve` del aprendizaje; el aprendizaje del supervisor usa archivos |
| `11` | Añade `supervisor.learning.evolution.enabled` (valor de plantilla `false`) |
| `12` | Anida los perfiles de modelo y quita los ajustes de modelo separados del subsistema supervisor |
| `18` | Añade los umbrales de control en sombra de `supervisor.learning.evolution` (`min_samples`, `noise_margin`, `cost_allowance`, `cost_per_gain`, `max_trial_uses`) |
| `14`–`17`, `19` | Pasos retirados de inserción de la tabla de evaluación; la versión 22 traduce los valores antiguos existentes |
| `20` | Añade la sección de calibración de tiempos |
| `21` | Añade la sección opcional de retrospectiva |
| `22` | Mueve el enrutado de evaluación a `[decision]`; combina con OR los seis interruptores antiguos del supervisor en `decision.supervisor` |
| `27` | Añade la sección opcional de consejo |
| `32` | Quita `[supervisor]` y `[decision]`, mueve `max_identical_rounds` a la raíz y añade la entrada del plugin Besydr; ver abajo |
| `35` | Reescribe las etiquetas retiradas de taps de la comunidad a los agentes actuales (por ejemplo `content:editor` a `writer`) en `default`, claves de `[taps]`, `roles` de plugins y `auto_bind` de MCP, en `config.toml` y en los demás `.toml` junto a él; las demás etiquetas, incluida una variante de un tap privado como `acme:reviewer`, quedan como están. Imprime una línea por etiqueta reescrita. Quita además un rol local `assistant` igual al que traía la plantilla antigua (uno modificado se conserva, con un aviso de que oculta al agente de tap) y añade `registry.tap` y `registry.ref` desde la plantilla |

La versión `22` conserva los valores y comentarios antiguos de modelo, recall, habilidades, capacidades y compresión.
Los interruptores antiguos authorizer, condense, distill, plan, gate y evolution pasan a ser un solo flag `supervisor`: cualquiera
en verdadero activa las decisiones elegibles del supervisor y la calificación de evolución. Las marcas obligatorias ausentes vienen de la plantilla;
los valores mal formados y las tablas antiguas y nuevas en conflicto abortan la actualización antes de escribir nada. Se rechazan las tablas antiguas sin migrar en
los límites de archivo único, anulación de directorio o manifiesto de agente. Un `decision.model` vacío o ausente desactiva
el enrutado; los cinco booleanos siguen siendo obligatorios y las claves de decisión desconocidas se rechazan.

La versión `4` conserva un umbral existente; si no, toma el umbral más bajo de los niveles de presión antiguos, o el
valor de plantilla cuando no hay umbral antiguo.

El disparador de compresión de fábrica es `120000` tokens. Para restaurar el ajuste de compresión actual, actualiza esta clave en su
tabla existente; es un fragmento, no una configuración completa:

```toml
[compression]
threshold = 120000
```

### Versión 32: el supervisor pasó a ser un plugin

Antes de la versión 32 octomind tenía un supervisor integrado: la comprobación de finalización, la autorización de herramientas, las lecciones aprendidas de
las sesiones, la condensación de salidas largas de herramientas, un gestor de planes y habilidades y reglas generadas. Ese código ya no está en
octomind. [Besydr](https://besydr.com/docs), un programa aparte, hace ese trabajo como plugin. La actualización a la versión 32
hace lo siguiente en `config.toml`:

| Cambio | Detalle |
|---|---|
| Se quitan `[supervisor]`, todas las tablas `[supervisor.*]` y `[decision]` | Octomind ya no las lee. |
| Las tablas quitadas se guardan | Sin cambios, comentarios incluidos, en `besydr-carry/supervisor.toml` dentro del directorio de configuración, junto a `config.toml`. Besydr lee ese archivo una vez, en su primera ejecución, y pasa los ajustes a su propio archivo de configuración. El archivo solo se escribe cuando la configuración antigua tenía alguna de las dos tablas. Durante la actualización se imprime un mensaje con la ruta. |
| `max_identical_rounds` pasa a la raíz | Se conserva el valor de `supervisor.max_identical_rounds`; octomind sigue deteniendo por sí mismo las rondas de herramientas repetidas. |
| Se añade una entrada de `plugins` llamada `besydr` | Salvo que ya haya un plugin con ese nombre. Si tenías `supervisor.enabled = false`, la entrada recibe `enabled = false`. |

Besydr se instala solo en el primer uso: cuando no se encuentra el programa `besydr`, octomind lo descarga de la versión firmada
que nombra la entrada y nunca lo actualiza por su cuenta. Besydr importa en su primera ejecución las lecciones que octomind aprendió antes.
El comando `/learning` viene ahora del plugin y el comando oculto `octomind distill` ya no existe.
El comando `octomind evaluate` se ha eliminado. Octomind no tiene modelo de evaluación propio; Besydr responde los juicios.

Para seguir usando octomind como un bucle de agente simple, pon `enabled = false` en la entrada `besydr` o bórrala; consulta
[Plugins](../usage/14-supervisor.es.md) y [Referencia de configuración](../reference/03-config-reference.es.md#plugins).

## Ver también

- [Problemas habituales](01-common-issues.es.md): solución de problemas de credenciales, MCP, sesiones y transportes
- [Configuración](../usage/03-configuration.es.md): disposición y fusión de la configuración
- [Referencia de configuración](../reference/03-config-reference.es.md): campos y valores predeterminados actuales
- [Herramientas MCP](../usage/07-mcp-tools.es.md): configurar servidores y acceso a herramientas
- [Flujos de trabajo](../usage/09-workflows.es.md): definiciones de flujos independientes
