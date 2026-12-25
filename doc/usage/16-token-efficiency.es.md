# Eficiencia de tokens: reduce el uso y el costo de tokens del LLM

Usa esta guía para gastar menos tokens del LLM: acota los esquemas de herramientas con capacidades bajo demanda e inspecciona el contexto que
envías. Cubre la activación en ejecución, el desalojo de herramientas (volver a descargarlas) y los límites de esos mecanismos.

## Primeros pasos

Empieza con un rol que tenga las herramientas de runtime, inspecciona su superficie actual y pide la capacidad que necesites:

```bash
octomind run developer
```

```text
/mcp full
Use the capability tool to list the database tools available to this role.
```

Las capacidades son paquetes de taps instalados. Cargar menos paquetes opcionales puede reducir el contexto de esquemas de herramientas; lo que
se ahorra depende de los esquemas reales. Los servidores estáticos del rol quedan fuera del desalojo en ejecución.

## Configurar la activación

Son ajustes de nivel raíz; ponlos antes de cualquier tabla TOML en tu configuración existente:

```toml
auto_capabilities = true
mcp_response_tokens_threshold = 20000
max_session_tokens_threshold = 300000
```

| Ajuste | Valor de fábrica | Uso |
|---------|----------------:|-----|
| `auto_capabilities` | `true` | Compara la intención nueva del usuario con los disparadores de capacidades antes de las peticiones |
| `mcp_response_tokens_threshold` | `20000` | Limita el contexto de cada resultado de herramienta |
| `max_session_tokens_threshold` | `300000` | Techo de contexto de sesión configurado, acotado además por la capacidad del modelo |

Para comprimir el historial, consulta [Compresión](08-compression.es.md). La condensación de resultados de herramientas demasiado grandes la hace el plugin
Besydr, no Octomind; ver [Plugin Besydr](14-supervisor.es.md) y la [mecánica de Besydr](https://besydr.com/docs/mechanics).
Desalojar capacidades no reduce el texto anterior de la conversación.

### Anatomía de una capacidad

Cada capacidad son dos tipos de archivo:

- **`config.toml`**: metadatos de la capacidad, comunes a todos los proveedores. Contiene el array **obligatorio** `triggers = [...]`
  (las frases que guían la activación automática y `discover`) y un array `domains = [...]` **opcional** (los espacios de nombres
  que pueden cargarla; un espacio es la etiqueta del agente sin su `:<variant>`). Si falta `config.toml` o no tiene un array `triggers` de cadenas no vacío, la capacidad no
  se resuelve.
- **`<provider>.toml`**: el cableado MCP específico del proveedor: `[[mcp.servers]]`, `server_refs`, `allowed_tools` y `[deps]`.
  El nombre del proveedor sale del mapa `[capabilities]` de la configuración (`<name> = "<provider>"`) y por defecto es el literal
  `default`, así que el archivo de respaldo es `default.toml`.

Los disparadores van en `config.toml`, nunca en el archivo de proveedor. Por ejemplo, en un tap local tuyo, crea
`project-tools/capabilities/project-read/config.toml`. Primero crea su directorio:

```bash
mkdir -p project-tools/capabilities/project-read
```

```toml
triggers = ["read project files", "inspect repository contents", "find the source file"]
domains = ["developer"]
```

Con un ejecutable `octofs` instalado en PATH, `project-tools/capabilities/project-read/default.toml` puede contener:

```toml
[roles.mcp]
server_refs = ["project-files"]
allowed_tools = ["project-files:view"]

[[mcp.servers]]
name = "project-files"
type = "stdio"
command = "octofs"
args = ["mcp"]
timeout_seconds = 30
tools = []
```

Aquí `[roles.mcp]` es el esquema del archivo de proveedor de la capacidad; no es una declaración de rol en tu configuración. Registra
el directorio del tap con esos archivos y empieza una sesión nueva:

```bash
octomind tap myorg/project-tools ./project-tools
octomind run developer
```

Las referencias por nombre pueden ir sin prefijo (`project-read`), fijadas al tap base (`octomind/memory-read`) o a la organización de un tap
conectado (`myorg/project-read`). Gana el primer tap conectado de esa organización. Las anulaciones de proveedor
en `[capabilities]` usan el nombre sin prefijo, incluso en referencias fijadas. Para elegir explícitamente el proveedor `default.toml`
del ejemplo:

```toml
[capabilities]
project-read = "default"
```

## La herramienta `capability`

Una herramienta MCP integrada de `runtime`. El servidor `runtime` aloja `mcp`, `skill` y `capability`; `orchestration`
aloja `tap`, `schedule` y `monitor`; `core` expone `recall` con condiciones. Planificar no es una herramienta: lo hace un plugin
(ver [Plugin Besydr](14-supervisor.es.md)).

| Acción | Descripción |
|--------|-------------|
| `list` | Muestra todas las capacidades instaladas (del dominio actual). Las activas van marcadas. |
| `discover` | Búsqueda semántica: `intent="read project files"` puntúa por similitud de disparadores, descarta lo que quede en o bajo un suelo de ruido de coseno 0.2 y devuelve hasta 5. |
| `enable` | Registra y conecta los servidores MCP de una capacidad. Las herramientas quedan disponibles en las siguientes peticiones al modelo. |
| `disable` | Quita la activación en ejecución y sus aportaciones de herramientas; los servidores compartidos o estáticos siguen activos. |

Pasa un objeto de argumentos por llamada a la herramienta MCP `capability`. Los ejemplos de activar y desactivar usan la capacidad local
`project-read` de arriba:

```json
{"action":"list"}
```

```json
{"action":"discover","intent":"read the project source files"}
```

```json
{"action":"enable","name":"project-read"}
```

```json
{"action":"disable","name":"project-read"}
```

`enable` y `disable` son idempotentes. El autoactivador y la precarga por entorno usan este registro de ejecución. Las capacidades declaradas por
habilidades usan otra ruta de carga de servidores y recuento de referencias. El límite de cuatro capacidades activas en modo
directo (`mcp.code_mode = false`, ver [Desalojo LRU](#desalojo-lru)) no las gobierna. LRU significa usada menos recientemente.

**Dominios.** El listado, el descubrimiento y la activación nueva por nombre se limitan al *dominio* de la sesión actual: el nombre
de la etiqueta del rol activo sin su `:<variant>` (por ejemplo, `developer` en `developer:acme`). Una capacidad con lista `domains` no vacía solo
es visible para roles de esos dominios; una lista vacía significa universal. `list` y `discover` omiten en silencio las de fuera
del dominio, y `enable` **falla en seco** en una (con un error que nombra el rol que habría que ejecutar). Ver [Filtrado por
dominio](#filtrado-por-dominio) más abajo.

### Qué hace en realidad «activar»

Para cada bloque `[[mcp.servers]]` del `<provider>.toml` de la capacidad resuelta:

1. Se calcula un filtro de herramientas por servidor a partir de `allowed_tools` de la capacidad: los prefijos de espacio (`playwright:*`) se
  quitan dejando nombres sin prefijo (`*`); se descartan los patrones de otros servidores.
2. Se bifurca según si el servidor ya está en la configuración **estática** del rol:
   - **Ya estático** (lo trajo `capabilities = [...]` del manifiesto del agente en el arranque): el servidor ya
     corre, así que no se vuelve a registrar. En cambio se amplía el filtro efectivo por servidor del rol con
     `runtime_overlay::set_capability_extras` y se registran las herramientas nombradas de la capacidad en el mapa global para que el despacho las
     encamine. Como el servidor es del rol, el desalojo nunca lo cierra: solo se quitan las herramientas añadidas por la capa de
     esta capacidad.
   - **Totalmente dinámico** (la capacidad trajo el servidor en ejecución): se registra en el registro dinámico y
     `dynamic::enable_server` lo conecta, obtiene su lista de herramientas, aplica el filtro y registra las resultantes.
3. La capacidad se anota en el conjunto activo con sus registros `(server, tools)`. Solo el modo directo anota `last_used`.

Las capacidades sin bloque `[[mcp.servers]]` pero con lista `[deps].require` no vacía son capacidades de toolchain (p. ej.
`programming-nodejs`): activarlas ejecuta los instaladores de dependencias y esa *es* la activación. Se registran en el registro activo con una lista de servidores vacía.

## Activación automática determinista

Preguntar al modelo «¿necesitas una herramienta de base de datos?» antes de cada turno gastaría un turno de enrutado en cada mensaje. En su lugar,
Octomind codifica en un embedding el mensaje del usuario y lo compara con los disparadores escritos a mano del `config.toml` de cada capacidad.
No hay LLM en el bucle de enrutado.

### Cuándo se ejecuta

Dentro de `prepare_for_api_call`, al preparar la petición (la activación en sí requiere intención nueva del usuario):

```text
user message arrives
  → skill activation
  → optional input pipe
  → prepare_for_api_call
       ├─ compression check
       ├─ if config.auto_capabilities:    ← master toggle (default true)
       │     auto_activate_capabilities   ← here
       └─ system message caching
  → API call
```

`auto_capabilities = true` en `default.toml` es el interruptor maestro de toda esta ruta. Ponlo a `false` para desactivar la
ruta automática previa a la petición. Las llamadas `enable` por nombre, la precarga por entorno, las capacidades declaradas por habilidades y la acción explícita de intención
de capacidad de `tap` siguen siendo rutas de activación aparte. Esta última acepta este objeto de argumentos en la herramienta MCP `tap`
y evalúa habilidades y capacidades para el prompt dado:

```json
{"action":"capability","prompt":"read the project source files"}
```

No hace nada, en silencio, cuando:

- `config.auto_capabilities` es `false` (toda la llamada depende del interruptor maestro).
- El último mensaje de la sesión no es un mensaje nuevo del usuario (p. ej. a mitad de un bucle de herramientas).
- El mensaje del usuario limpio tiene menos de `MIN_INTENT_NON_WS_CHARS` (8) caracteres que no sean espacios: los asentimientos
  cortos como `ok` o `do it` se suprimen porque producen embeddings ruidosos que pueden superar el umbral
  contra un disparador ajeno por casualidad.
- El modelo de embeddings local (`muvon/octomind-embed`) aún no está listo (se descarga en el primer arranque).
- Ninguna capacidad inactiva elegible tiene disparadores y todas las variables de entorno obligatorias.
- Ninguna puntuación supera el filtro.

### Cómo decide

```text
1. Strip XML blocks (skill injections, <log> pastes, <instructions>, etc.)
   from the user message so pasted content does not drive matches.

2. Bail if the cleaned intent has < 8 non-whitespace chars.

3. Drop out-of-domain capabilities (current role's domain), then keep
   only inactive ones whose required environment variables are set.

4. Embed the (cleaned) intent once.

5. For each remaining capability:
     - Embed its triggers (cached by content hash; free after first turn).
     - Score = mean of top-3 cosines between intent and trigger vectors.

6. Margin gate:
     activate iff   top1 >= 0.68   AND   top1 - top2 >= 0.05.

7. On a hit, register + enable the capability's MCP servers directly.
   Subsequent model requests receive the changed tool surface.
```

| Constante | Valor | Propósito |
|----------|-------|---------|
| `AUTO_ACTIVATE_THRESHOLD` | `0.68` | Media mínima de los 3 mejores cosenos para activar automáticamente. |
| `AUTO_ACTIVATE_MARGIN` | `0.05` | Separación exigida entre el primero y el segundo. Evita activar a un competidor casi empatado. |
| `AUTO_ACTIVATE_TOP_K` | `3` | Número de disparadores promediados por capacidad. La media de los mejores K suaviza un disparador ruidoso y premia a los alineados con quien escribió la capacidad. |

Son constantes en compilación de `src/mcp/runtime/capability.rs`; los casos de enrutado están en
`src/mcp/runtime/capability_inline_tests.rs`.

### Por qué importa el margen

Dos capacidades de base de datos pueden superar el umbral y estar demasiado cerca para elegir con seguridad. El control del margen
hace que el sistema **se abstenga** en esos casos. El usuario (o el agente en un turno posterior con `capability(action="discover")`)
aporta la señal que desempata.

### Por qué disparadores y no descripciones

Las descripciones se escriben para personas y tienden a un lenguaje abstracto del dominio ("PostgreSQL adapter for relational
queries"). Los mensajes de los usuarios son concretos y de acción ("I want to look at the slow query in our Postgres prod").
Los disparadores de ejemplo escritos a mano ("query a postgres database", "EXPLAIN ANALYZE a slow postgres query", "look at the
postgres schema") suenan como lo que escriben los usuarios, así que la media de los K mejores cosenos sobre ellos encaja mejor con
un mensaje.

## Filtrado por dominio

Una capacidad puede declarar `domains = [...]` opcional en su `config.toml`. El **dominio de la sesión** es el espacio de nombres de
la etiqueta del rol activo: el agente `developer` y sus variantes corren en el dominio `developer`. La regla del filtro es sencilla:

- `domains` **vacío** → universal. Disponible en todos los roles (típico de utilidades tipo sistema de archivos).
- `domains` **no vacío** → la capacidad solo está disponible cuando el dominio de la sesión está en la lista.

La herramienta de capacidades filtra por dominio en estas rutas; la carga de servidores declarada por habilidades es otra ruta:

- `capability(action="list")` y `capability(action="discover")` omiten en silencio las de fuera del dominio.
- La activación automática filtra las de fuera del dominio *antes* de codificar sus disparadores, así que un mensaje `developer`
  nunca puede activar por accidente una capacidad del dominio `medical`.
- `capability(action="enable")` **falla en seco** con una de fuera del dominio, con un error como `Capability 'X' is bound to
  domains ["medical"]; current domain is 'developer'. Run the matching role (e.g. octomind run doctor) to
  access it.`
- La carga de arranque `OCTOMIND_CAPABILITIES` (abajo) pasa por la misma ruta `enable`, así que también se filtra.

Cuando no hay ningún dominio (arranque temprano, llamadas fuera de sesión), solo sobreviven las universales: la lectura estricta
de «una capacidad restringida por dominio necesita un contexto de dominio conocido».

## Desalojo LRU

Con `mcp.code_mode = true` (por defecto), las herramientas externas siguen en el catálogo de scripts hasta desactivarlas o terminar la sesión.
Un índice largo se colapsa en una lista de servidores con `search_tools`; activar otra capacidad no desaloja ninguna.

Con `mcp.code_mode = false`, las herramientas externas se envían como definiciones directas. El conjunto activo tiene un tope blando de cuatro capacidades
de ejecución: activar una quinta desactiva la **usada hace más tiempo**. No hay temporizador de inactividad.

### Servidores compartidos y estáticos

Las capacidades pueden compartir un servidor con filtros de herramientas disjuntos. Desactivar una quita sus nombres de herramientas anotados y mantiene activo
un servidor referenciado. Los nombres solapados no garantizan una propiedad separada por herramienta.

Cada `CapState` anota `server_tools: Vec<(String, Vec<String>)>`: la lista precisa de nombres de herramientas sin prefijo que *esta*
capacidad registró en cada servidor. El desalojo (y el `disable` explícito) calculan un recuento de referencias sobre el conjunto
activo:

- **desactivar servidor = true** → el servidor *no* está en la configuración estática del rol **y** ninguna otra capacidad activa lo referencia.
  Se marca desactivado, se vacía su caché de funciones y se dan de baja las herramientas anotadas. Esta ruta no
  garantiza que el proceso termine de inmediato.
- **desactivar servidor = false** → otra capacidad activa aún referencia el servidor, **o** está declarado en la configuración estática
  del rol. Solo se quitan de `TOOL_MAP` las herramientas de **esta capacidad**; el servidor sigue activo y su proceso
  corriendo.

Así, un servidor de la configuración estática del rol **nunca se desmonta** por desalojo ni `disable`: `kill = !static_owned
&& refcount == 0`. La capacidad solo aportó un filtro superpuesto y algunas entradas del mapa de herramientas a un servidor que el rol
ya posee; esas herramientas añadidas se quitan y el servidor sigue activo.

La decisión es por par (capacidad, servidor) y se calcula de forma atómica bajo un único cerrojo de escritura del registro, así que los recuentos nunca
ven un estado parcial. Esto permite a quien crea taps dividir una capacidad grande en subcapacidades (`filesystem` +
`filesystem-edit`, `memory` + `memory-knowledge`, `codesearch` + `codesearch-structural` + `codesearch-graph`)
conservando los servidores que referencian otros paquetes, aunque todos apunten al mismo binario de servidor MCP.

### Qué significa «usado recientemente»

En modo directo, el despacho renueva la antigüedad tras activar:

- Cada ejecución cuyo resultado exterior del despachador es `Ok(McpToolResult)` comprueba si la herramienta viene de una
  capacidad respaldada por un servidor dinámico.
- Si es así, el `last_used` de la primera entrada de capacidad que coincida pasa a `Instant::now()`.
- Un error a nivel de herramienta es también un `Ok(McpToolResult { is_error: true, ... })`, así que renueva igual. Solo un
  `Err` exterior de enrutado o ejecución omite el toque.

El toque es un recorrido del registro activo de la sesión. El uso de un servidor compartido toca la primera entrada que coincida, no
necesariamente todas las capacidades de ese servidor; el despacho solo estático no renueva este gancho de servidores dinámicos.

### Secuencia de desalojo

Cuando llega una activación nueva al tope blando, el registro quita la entrada usada hace más tiempo, limpia su
capa de servidor estático y desactiva sus herramientas anotadas. Después sigue la activación nueva. La activación de solo dependencias usa
el mismo paso de desalojo. Desactivar herramientas no desinstala paquetes de dependencias.

### Límites

- **Idempotente bajo el tope.** No hace nada, a bajo costo, hasta llenar los `MAX_ACTIVE_CAPS` huecos.
- **Un desalojo por activación.** Coincide con el patrón de llamadas (cada activación nueva se hace sitio); no hace falta
  bucle.
- **Solo por demanda.** Sin temporizador ni limpieza por inactividad. Una capacidad sin usar con 4/4 sigue activa para siempre
  hasta que una quinta activación desaloje la menos usada.
- **Tolerante a fallos.** Un fallo al desactivar un servidor se registra pero no bloquea la activación nueva. En el peor caso, la
  capacidad sale del conjunto activo y un servidor sigue activo: preferible a negarse a activar.
- **Los servidores estáticos están protegidos.** Un servidor declarado en la configuración estática del rol nunca se mata por desalojo ni
  `disable`, ni siquiera con recuento 0: solo se quitan de `TOOL_MAP` las herramientas añadidas por la capa de la capacidad.
- **Las capacidades precargadas en el arranque no se siguen.** Todo lo resuelto desde el manifiesto del agente al arrancar se fusiona en la
  configuración efectiva del rol y se comporta como un servidor MCP normal. El registro LRU solo gobierna las activadas en ejecución.

## Notas de funcionamiento

- **Registros.** La activación automática registra en `info` (`· capability auto-activated: 'X' (score 0.NN) — servers: [...]`). El desalojo
  registra en `info` (`capability LRU evicted: 'X' (N server-tool-group(s) processed)`). El calentamiento del modelo de embeddings y las
  omisiones silenciosas (incluidas las de intención demasiado corta y de dominio) registran en `debug`.
- **Descubrir lo instalado.** `capability(action="list")` muestra todo lo disponible en el dominio actual con
  las activas marcadas. `capability(action="discover", intent="read project files")` ordena las del dominio por similitud de
  disparadores, descarta puntuaciones en o bajo el suelo de ruido de 0.2 y devuelve hasta 5. `discover` usa solo embeddings: no hay
  respaldo por palabras clave, así que da error si el modelo de embeddings aún se descarga.
- **Las habilidades pueden traer capacidades.** Las declaradas por habilidades cargan servidores por su propia ruta de recuento, fuera
  del LRU de ejecución. Ver [Habilidades](15-skills.es.md#carga-automática-de-capacidades).
- **Carga forzada en el arranque.** `OCTOMIND_CAPABILITIES=project-read octomind run developer` activa a la fuerza las
  capacidades listadas al empezar la sesión. Cada elemento separado por comas debe ser un nombre de capacidad instalada o una referencia
  cualificada por tap admitida; no hay resolución difusa, por nombre de herramienta ni de proveedor. La activación sigue pasando por las
  comprobaciones de entorno y dominio y, en modo directo, el LRU; los fallos se registran y se omiten.
- **Interruptor maestro.** `auto_capabilities = true` (por defecto en `default.toml`) controla toda la ruta de activación automática;
  ponlo en `false` para desactivar esa ruta previa a la petición.
- **`MAX_ACTIVE_CAPS = 4`** es una constante en compilación de `src/mcp/runtime/capability.rs`. Acota solo las capacidades activadas en ejecución
  en modo directo; el número exacto de herramientas expuestas sigue dependiendo del esquema de cada servidor vivo.
- **Reactivación en la siguiente coincidencia.** Las capacidades desalojadas pueden reactivarse de inmediato si el siguiente mensaje del usuario o una
  llamada `enable` las pide. El desalojo quita el estado de activación y herramientas; los embeddings de disparadores siguen en caché.

## Intuición del costo en tokens

En modo directo, cada turno lleva las definiciones de las herramientas activas. En modo código, las externas aportan al
índice de `code` en vez de añadir una definición por herramienta.

Compara la superficie y el uso durante tu sesión:

```text
/mcp full
/usage
/info
```

Muestran las herramientas disponibles y el uso medido; no predicen un ahorro fijo de tokens por capacidad. El tope blando de cuatro
entradas cubre las capacidades activadas en ejecución de una sesión en modo directo, no todas las herramientas. Los servidores
estáticos y los cargados por habilidades pueden exponer más.

## Preguntas frecuentes

**¿Por qué no se activó nada?** Usa una petición concreta, mira las puntuaciones en depuración y comprueba el dominio y las variables de entorno
obligatorias. Las coincidencias casi empatadas se abstienen; nombra una capacidad conocida para activarla explícitamente. `discover` necesita embeddings;
`list` y `enable` por nombre no necesitan puntuación de similitud.

```text
/loglevel debug
Read the project source files using the project-read capability.
/mcp full
/loglevel info
```

**¿Cómo precargo la capacidad de ejemplo?** Tras registrar el tap de arriba:

```bash
OCTOMIND_CAPABILITIES=project-read octomind run developer
```

Una capacidad cargada por entorno cuenta para el LRU de ejecución solo en modo directo. Las capacidades del manifiesto del agente pasan a ser servidores estáticos del rol.

## Dónde mirar (mapa del código)

| Asunto | Archivo |
|---------|------|
| Registro activo, desalojo, puntuación, activación automática | [src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) |
| Gancho de toque en el despacho de herramientas | [src/mcp/mod.rs](../../src/mcp/mod.rs) (junto a `try_execute_tool_call`) |
| Punto de llamada de la activación automática | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs) → `prepare_for_api_call` |
| Activar, desactivar y dar de baja servidores | [src/mcp/runtime/dynamic.rs](../../src/mcp/runtime/dynamic.rs) |
| Ampliación de filtros de servidores estáticos | [src/config/runtime_overlay.rs](../../src/config/runtime_overlay.rs) → `set_capability_extras` |
| Filtro de dominio | [src/agent/registry.rs](../../src/agent/registry.rs) → `cap_available_in_domain`; [src/mcp/runtime/capability.rs](../../src/mcp/runtime/capability.rs) → `filter_caps_by_domain` |
| Modelo de embeddings | [src/embeddings/mod.rs](../../src/embeddings/mod.rs) (`muvon/octomind-embed`, modelo local interno vía octolib) |
| Análisis del TOML de capacidades (`config.toml` + `<provider>.toml`) | [src/agent/registry.rs](../../src/agent/registry.rs) → `read_capability_config`, `parse_capability_toml`, `list_all_capabilities` |
| Interruptor maestro / filtro de intención | [src/session/chat/session/api_prep.rs](../../src/session/chat/session/api_prep.rs); [src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) → `MIN_INTENT_NON_WS_CHARS` |
| Disposición de un tap (directorio de capacidades) | [doc/integration/04-tap-system.md](../../doc/integration/04-tap-system.es.md) |

## Ver también

- [Referencia de herramientas MCP](07-mcp-tools.es.md): referencia completa de las herramientas integradas.
- [Habilidades](15-skills.es.md): las habilidades pueden declarar capacidades que cargar.
- [Sistema de taps](../integration/04-tap-system.es.md): dónde viven las capacidades en disco.
- [Roles](06-roles.es.md): superficie base de herramientas de cada rol antes de activar en ejecución.
