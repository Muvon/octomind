# Habilidades de agente: habilidades con activación automática y validadores

Usa las habilidades para cargar instrucciones reutilizables y recursos de apoyo en una sesión de Octomind, con activación y
validadores opcionales. Esta guía explica cómo usarlas y cómo escribir sus reglas de activación y metadatos.

## Primeros pasos

Crea una habilidad de proyecto desde la raíz del proyecto y empieza una sesión nueva para que su grupo de activación automática la incluya:

```bash
mkdir -p .agents/skills/project-review
cat > .agents/skills/project-review/SKILL.md <<'EOF'
---
name: project-review
description: Review project changes with explicit evidence and validation limits.
domains: developer
rules:
  - content(review)
---
Report each finding with its file path, the observed behavior, and the smallest correction.
Separate source inspection from checks you actually ran. Do not claim a test passed without its result.
EOF
octomind run developer
```

Actívala a mano, o envía una petición nueva como `Review the current changes and report concrete findings.`:

```text
/skill
/skill project-review
```

Escribir `/skill project-review` otra vez la desactiva. Los `domains:` y `rules:` de esta habilidad de proyecto no restringen
la activación manual. Usa una referencia cualificada `namespace/name` para cargar instrucciones de una habilidad de tap de otro agente.

## Cómo funcionan las habilidades

Una habilidad es un directorio con un archivo `SKILL.md` (metadatos en el frontmatter y cuerpo de instrucciones). Al activarse, el
cuerpo se inyecta en el contexto de la sesión y da a la IA conocimiento del dominio.

> ¿No conoces los taps? Las habilidades se distribuyen sobre todo mediante taps. Consulta [Sistema de taps](../integration/04-tap-system.es.md) para
> añadir uno (por ejemplo, registra tu tap local con `octomind tap myorg/my-skills ./my-skills`) antes de que haya
> ninguna habilidad de tap disponible.

### Ubicaciones de las habilidades

Para nombres sin prefijo, Octomind descubre las habilidades en este orden, con deduplicación por el `name` del frontmatter en la que **gana la primera**:

1. **Taps** (máxima prioridad): `<tap>/agents/<namespace>/skills/<name>/SKILL.md` del espacio de nombres de la sesión actual
2. **Directorio universal del proyecto**: `<workdir>/.agents/skills/<name>/SKILL.md`
3. **Directorio universal global**: `~/.agents/skills/<name>/SKILL.md`
4. **Plugins de agente**: habilidades bajo las raíces de plugins descubiertas (`plugins/<plugin>/skills/<name>/SKILL.md`)
5. **Habilidades que registra un plugin**: por ejemplo, las que el plugin Besydr genera a partir de sesiones pasadas; siempre con la menor prioridad

Al arrancar, Octomind mueve las habilidades que queden en `~/.config/agents/skills/` a `~/.agents/skills/`; deja en la carpeta antigua las que ya existan por nombre y registra el conflicto.

Para dar una especialidad a un agente, añade una habilidad, no un agente nuevo; una variante es la excepción (ver [Habilidad o variante](../integration/04-tap-system.es.md#habilidad-o-variante)).
Un espacio de nombres es un directorio `agents/<namespace>/` de un tap. Su agente base tiene la etiqueta `<namespace>` y sus variantes
`<namespace>:<variant>`; ver [Sistema de taps](../integration/04-tap-system.es.md#estructura-de-un-tap). Las listas manuales muestran habilidades de taps
de todos los espacios de nombres de agentes instalados. Usa un nombre sin prefijo para una del espacio actual y
`namespace/name` para una de otro. Una carga entre espacios inyecta solo las instrucciones: no activa
las capacidades de la habilidad, no expone sus recursos ni ejecuta su validador. Ejecuta o delega en su propietario
si la tarea requiere sus herramientas. Las cargas entre espacios se limpian al cambiar de espacio. El antiguo directorio de nivel superior
`<tap>/skills/` no se busca; mueve esas habilidades bajo su espacio propietario y quita `domains:`.

Un paquete de habilidades en cualquiera de los directorios universales funciona sin tap. Las habilidades de plugin permiten listado y carga manual o por entorno,
pero el grupo de activación automática solo mira hoy en los taps, los directorios universales y las habilidades que registra un plugin.
[Las habilidades por MCP](07-mcp-tools.es.md#skill-gestión-de-habilidades-de-taps) las descubre aparte la herramienta `skill`
y requieren aprobación interactiva para cargarse. La propiedad de espacios de tap no se aplica a habilidades locales, de plugin o MCP.

## Configuración

La plantilla incluida tiene esta sección `[skills]`. Todos los campos salvo `activation_advice` son obligatorios. Edita la
sección existente en lugar de sustituir tu configuración por un fragmento parcial:

```toml
[skills]
auto_activation = true       # enable/disable auto-activation via declarative rules
activation_advice = true     # suggest relevant skills when none activated and the model can use the skill tool
auto_validation = false      # enable/disable auto-validation via validate scripts (default: false)
activation_timeout = 3       # reserved (rules are in-process, no timeout needed)
validation_timeout = 60      # seconds per script; 0 uses a one-hour timeout
max_retries = 3              # per-skill failure cap; 0 disables the cap
```

## Activar habilidades

**1. Variable de entorno**: precarga habilidades al arrancar la sesión:
```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

**2. Activación automática**: las `rules:` declarativas del frontmatter se evalúan contra el proyecto y el mensaje (p. ej. existe
`Cargo.toml` y el usuario menciona Rust). En una habilidad de tap, el directorio propietario limita esas reglas a
su espacio. Una habilidad de proyecto o global necesita una entrada `domains:` que coincida o `"*"` para entrar en el grupo de
activación automática. La activación automática por entrada del usuario omite las ya activas; la ruta de intención de capacidades del runtime
también puede evaluar reglas de habilidades.

**3. Manual**: con el comando `/skill` o la herramienta MCP `skill`:
```text
/skill project-review
```

Para la herramienta MCP `skill` que usa la IA, usa este objeto de argumentos para activarla a mano:

```json
{"action":"use","name":"project-review"}
```

**4. Paso de flujo de trabajo**: pon `skills = ["spec-authoring"]` en un paso con `role = "developer"` para precargar la
habilidad de tap de ese espacio. Un paso de flujo no puede cargar una habilidad de tap de otro espacio.

### Estructura del directorio de una habilidad

```text
<name>/
  SKILL.md      # Required: metadata (frontmatter) + instructions (body)
  validate      # Optional: validation script (exit 0 = valid, stderr = error)
  scripts/      # Optional: executable scripts the skill references
  references/   # Optional: supplementary documentation
  assets/       # Optional: templates, config files, resources
```

Al activarse, los archivos directos de `scripts/`, `references/` y `assets/` (no los anidados) se
listan (con rutas absolutas) en una sección `## Skill Resources` añadida al bloque inyectado, para que la IA pueda
abrirlos bajo demanda con `shell`/`view`.

## Formato de SKILL.md

### Frontmatter

Este ejemplo es para una habilidad del directorio `.agents/skills/` de proyecto o global. Omite `domains:` en habilidades de tap.

```yaml
---
name: project-rust
description: "Rust conventions, idiomatic patterns, and cargo tooling. Auto-activates in Rust projects."
license: Apache-2.0
compatibility: "Requires cargo and rustc."
domains: developer
allowed-tools: shell text_edit
rules:
  - file(Cargo.toml)
  - content(rust)
  - content(rust) file(Cargo.toml)
---
```

El analizador de Octomind lee exactamente estas claves: `name`, `description`, `compatibility`, `license`, `allowed-tools`,
`capabilities`, `domains` y `rules`. Cualquier otra (incluida `title` de la especificación AgentSkills) se ignora en silencio:
añadirla no hace nada. La habilidad solo se carga si están **`name` y `description`**; si falta alguno,
se omite por completo.

| Campo | Obligatorio | Descripción |
|-------|----------|-------------|
| `name` | sí | Por convención, nombre en minúsculas con guiones. Es el identificador. Debe ser igual al nombre del directorio para activarse por nombre (`use`/`forget`/activación automática buscan `skills/<name>/` y comprueban que coincide el `name` del frontmatter). Las habilidades de tap además lo necesitan para aparecer en las listas de `/skill` y `skill`. |
| `description` | sí | Qué hace la habilidad y cuándo usarla. |
| `capabilities` | no | Capacidades que cargar solas al activarse. Separadas por espacios o `["git", "memory"]`. |
| `domains` | no | Espacios de nombres para la activación automática de habilidades de proyecto o globales: la etiqueta del agente sin su `:<variant>`. Las de tap ignoran este campo; manda el directorio propietario. |
| `allowed-tools` | no | Nombres de herramientas esperados separados por espacios, no concesiones de permiso. El listado y `use` de la herramienta MCP `skill` avisan de las que faltan; la lista del comando de barra no muestra ese aviso. |
| `license` | no | Nombre de la licencia (p. ej. `Apache-2.0`). |
| `compatibility` | no | Requisitos de entorno en texto libre (los muestra la lista de habilidades MCP). |
| `rules` | no | Reglas declarativas de activación. Cada línea `- ` es un grupo OR; las comprobaciones separadas por espacios en una línea son AND. Vacío = sin coincidencias declarativas. |

El analizador es un pequeño lector de frontmatter por líneas, no un cargador YAML general. Mantén los metadatos en una línea; usa
valores separados por espacios o arrays en línea en `domains` y `capabilities`. Evita comentarios en línea en los valores: `domains:
developer # review` incluiría tokens de dominio de más. Las claves desconocidas se ignoran; no se validan las longitudes de nombre y descripción ni las convenciones
de nombres.

### Cuerpo

El cuerpo tras el frontmatter contiene las instrucciones, como en el ejemplo completo `project-review` de arriba. Mantén las acciones
concretas y pon el material de apoyo largo en `references/` para que el agente lo lea cuando haga falta.

## Reglas declarativas de activación

El campo `rules:` del frontmatter de SKILL.md define cuándo debe activarse sola una habilidad. Las reglas se evalúan en el proceso (sin
lanzar scripts) con cada mensaje nuevo del usuario que lleve intención suficiente (ver [Condiciones de activación](#condiciones-de-activación)
más abajo).

### Lógica

- Cada línea `- ` es un **grupo OR**: si **alguno** coincide, la habilidad se activa.
- Las comprobaciones separadas por espacios en una línea son **AND**: **todas** deben coincidir para que el grupo se active.
- `rules:` vacío u omitido significa sin coincidencias declarativas.

```yaml
rules:
  - content(rust) file(Cargo.toml)
  - content(cargo) bin(cargo)
```

### Tipos de comprobación

| Comprobación | Sintaxis | Descripción |
|-------|--------|-------------|
| `file` | `file(pattern)` | Existe el archivo o glob en el directorio de trabajo. Ejemplo: `file(Cargo.toml)`, `file(*.go)` |
| `content` | `content(word)` | Coincidencia por palabra completa, sin distinguir mayúsculas, en el mensaje del usuario. Ejemplo: `content(rust)` coincide con "rust" pero no con "thrust" |
| `grep` | `grep(pattern)` o `grep(pattern, glob)` | Busca en el contenido de archivos del directorio de trabajo (respeta .gitignore). Un glob con `/` se compara con la ruta desde el directorio de trabajo; sin `/`, con el nombre del archivo. Ejemplo: `grep(fn main)`, `grep(fn main, *.rs)`, `grep(fn main, src/**/*.rs)` |
| `env` | `env(VAR)` o `env(VAR=val)` | La variable de entorno está definida y no vacía, o vale lo indicado. Ejemplo: `env(CI)`, `env(CI=true)` |
| `match` | `match(regex)` | Coincidencia regex con el contenido del mensaje. Ejemplo: `match(\brust\b)` |
| `bin` | `bin(name)` | El ejecutable se encuentra en PATH con las reglas de búsqueda de la plataforma. Ejemplo: `bin(cargo)`, `bin(node)` |
| `session` | `session(pattern)` | Coincidencia por subcadena, sin distinguir mayúsculas, con el nombre de la sesión. Ejemplo: `session(octomind)` coincide con "260421-octomind-a1b2" |
| `workdir` | `workdir(pattern)` | Coincidencia por subcadena, sin distinguir mayúsculas, con la ruta del directorio de trabajo. Ejemplo: `workdir(rust)` coincide con "/home/dev/rust-project" |
| `semantic` | `semantic(phrase)` o `semantic(phrase, threshold)` | Coincidencia por coseno de embeddings locales entre `phrase` y el mensaje (con `muvon/octomind-embed`). Se dispara con coseno ≥ threshold (por defecto `0.68`). Ejemplo: `semantic(deploying to production)` puede coincidir con paráfrasis cuando su puntuación llegue al umbral. |

### Contexto de evaluación

- **`file`**, **`grep`**, **`workdir`**: se evalúan contra el directorio de trabajo del proyecto.
- **`content`**, **`match`**, **`semantic`**: contra el texto del mensaje del usuario.
- **`env`**: contra las variables de entorno.
- **`bin`**: contra el PATH del sistema.
- **`session`**: contra el nombre de la sesión actual.
- Las habilidades ya activas se omiten.

### Condiciones de activación

La activación automática se salta algunos mensajes, para que una palabra suelta no arranque servidores MCP que no necesitas:

- **Filtro de intención**: el mensaje del usuario debe tener **al menos 8 caracteres que no sean espacios** (tras quitar XML). Los asentimientos
  cortos como `try`, `ok`, `do it` o `fix bug` nunca activan habilidades (ni capacidades).
- **Eliminación de bloques XML**: los bloques `<tag>...</tag>` (contenido `<skill>` inyectado, avisos `<validation>`, registros pegados,
  etiquetas de sistema) se quitan del mensaje antes de evaluar `content`/`match`/`semantic`, para que el contexto inyectado
  no provoque falsos positivos.
- **Abstención semántica por empate**: cuando todos los grupos que coinciden contienen una comprobación `semantic(...)`, la habilidad debe ganar por un margen
  de **0.05** de coseno sobre el siguiente candidato semántico del grupo de activación; si dos habilidades casi empatan,
  **ninguna** se activa. Un grupo coincidente sin comprobación semántica salta este margen; añadir `file(...)` a
  un grupo semántico no lo salta. Las comprobaciones `semantic` valen `false` cuando el modelo de embeddings no está listo.

### Ámbito por dominio

Las habilidades de proyecto y globales usan `domains:` para limitar qué espacios evalúan sus reglas:

```yaml
domains: developer devops
```

- La coincidencia usa el espacio de la etiqueta del rol: `developer` y `developer:acme` coinciden ambas con
  `domains: developer`. `domains: "*"` coincide con cualquier espacio.
- Omitir `domains:` deja la habilidad de proyecto o global fuera del grupo de activación automática, pero no
  impide la activación manual ni la precarga explícita.
- Las habilidades de tap derivan su ámbito de activación automática y precarga de `agents/<namespace>/skills/`. Un campo `domains:`
  en una habilidad de tap no cambia ese ámbito. Las referencias cualificadas entre espacios son solo para cargas manuales.

## Variable de entorno: OCTOMIND_SKILLS

Precarga habilidades al arrancar la sesión. Los valores son nombres exactos separados por comas:

```bash
export OCTOMIND_SKILLS=project-review
octomind run developer
```

- Las habilidades se cargan al arrancar y se marcan como cargadas por entorno; una compresión `/done` correcta omite sus bloques inyectados,
  mientras la compresión automática conserva los de las habilidades activas
- No se evalúan reglas declarativas para las cargadas por entorno
- Usa nombres sin prefijo. En habilidades de tap solo es elegible el espacio actual. Las de proyecto, globales y otras fuentes que no son de tap
  mantienen su precedencia habitual de búsqueda.
- Los nombres desconocidos se omiten con un aviso
- A `OCTOMIND_SKILLS` no se le aplica búsqueda por alias, subcadena, glob ni semántica
- Las ya activas no se reinyectan

## Script de validación

Un script ejecutable opcional llamado `validate` en el directorio de la habilidad (`<tap>/agents/<namespace>/skills/<name>/validate` en una de tap) comprueba la respuesta del asistente. La validación automática
solo busca hoy en directorios de taps: un validador en un directorio universal o de plugin no se ejecuta por esta ruta,
y una carga manual entre espacios no inscribe el validador. Activa `[skills].auto_validation` para usarlo.

**Protocolo:**

- Se ejecuta solo sobre el mensaje final del asistente (fin de turno)
- En Unix el script debe ser ejecutable; Windows pasa los scripts por Git Bash
- `argv[1]` = `"assistant"` (siempre: el script recibe la respuesta del asistente)
- `stdin` = el contenido del mensaje del asistente
- Corre en el directorio de trabajo del proyecto
- **salida 0** = la salida es válida (también reinicia el contador de reintentos de esa habilidad)
- Un **fallo (reintento + aviso al LLM)** requiere **salida distinta de cero Y salida capturada no vacía**. La salida capturada es
  stderr, o stdout cuando stderr está vacío. Una salida distinta de cero sin nada en stderr ni stdout **no produce aviso**
  y **no** incrementa el contador de reintentos, así que no escribas un `exit 1` mudo esperando que el modelo se corrija.

Por ejemplo, copia la habilidad `project-review` anterior en el espacio `developer` de un tap local y añade este validador. Comprueba que la respuesta declare los
límites de su validación y emite un aviso accionable si falla:

```bash
mkdir -p my-skills/agents/developer/skills/project-review
sed '/^domains:/d' .agents/skills/project-review/SKILL.md > my-skills/agents/developer/skills/project-review/SKILL.md
cat > my-skills/agents/developer/skills/project-review/validate <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
if grep -qi 'validation' ; then
  exit 0
fi
printf '%s\n' 'Include a validation statement saying what you inspected or ran.' >&2
exit 1
EOF
chmod +x my-skills/agents/developer/skills/project-review/validate
octomind tap myorg/my-skills ./my-skills
```

Activa la validación en la configuración existente y empieza una sesión nueva:

```toml
[skills]
auto_validation = true
```

```bash
OCTOMIND_SKILLS=project-review octomind run developer
```

El modelo recibe otro turno para arreglarlo. Los reintentos los limita `max_retries` de `[skills]`.

## Carga automática de capacidades

Cuando una habilidad declara nombres de capacidades de tus taps instalados, por ejemplo:

```yaml
capabilities: git memory
```

La activación:

1. Resuelve las capacidades nombradas y los archivos de proveedor elegidos de los taps.
2. Omite las capacidades a las que les falten variables de entorno obligatorias, y activa igualmente el cuerpo de la habilidad.
3. Ejecuta los scripts de instalación de una capacidad que aporta un comando en vez de un servidor, como hace `capability enable`.
   Si fallan, la habilidad se activa sin esa capacidad y el resultado lo dice.
4. Activa los servidores que la respaldan solo con las herramientas que permite cada capacidad, y anota los servidores que cargó la habilidad para
   liberarlos después. Un servidor compartido por dos capacidades conserva las herramientas que expone y añade las que permita la siguiente.
5. En un servidor que el rol ya ejecuta, pone a disposición las herramientas que concede la capacidad mientras la habilidad esté activa, aunque
   la lista de herramientas del rol las oculte. Un rol cuyo manifiesto concede pares exactos `server:tool` no recibe nada más.

Olvidar una habilidad resta esas referencias de servidores y quita las herramientas que concedió en servidores del rol, salvo las
que otra capacidad o habilidad activa siga concediendo. Un servidor compartido se desactiva o elimina cuando se libera la última referencia registrada.
Esto es distinto del LRU en modo directo de la herramienta de capacidades y no ejecuta su filtro de dominio. Las habilidades de plugin pueden
cargar además los servidores del `mcp.json` del plugin.

Con capacidades `memory`/`codesearch` instaladas que tengan estos archivos de proveedor, sustituye el proveedor en la configuración:

```toml
[capabilities]
memory = "octobrain"
codesearch = "octocode"
```

Para los metadatos de capacidades, el enrutado semántico, las referencias cualificadas por tap y `OCTOMIND_CAPABILITIES`, consulta [Eficiencia
de tokens](16-token-efficiency.es.md).

## Comando /skill

Lista o alterna habilidades de forma interactiva en la sesión:

| Comando | Efecto |
|---------|--------|
| `/skill` | Lista primero las activas y luego alfabético; 15 por página |
| `/skill 2` | Muestra la página dos, si existe |
| `/skill *review*` | Filtra nombres y descripciones con un patrón `*` sin distinguir mayúsculas |
| `/skill *review* 2` | Muestra la página dos de la lista filtrada |
| `/skill project-review` | Alterna el nombre exacto de la habilidad |
| `/skill developer/spec-authoring` | Alterna las instrucciones de esa habilidad de tap desde fuera de `developer` |

```text
/skill
/skill *review*
/skill *review* 2
/skill project-review
```

El autocompletado con Tab sugiere nombres sin prefijo y referencias de tap cualificadas tras `/skill `.

### Herramienta MCP `skill`

La herramienta `skill` para la IA expone tres acciones: `list`, `use` y `forget`. `list` acepta opcionalmente
`pattern` (filtro por subcadena en nombre o descripción), `offset` y `limit` (por defecto `20`) para paginar. Pasa
uno de estos objetos de argumentos a la herramienta `skill`:

```json
{"action":"list","pattern":"review","offset":0,"limit":20}
```

```json
{"action":"forget","name":"project-review"}
```

## Lista de comprobación para escribir habilidades

No hay herramienta de lint incluida. Al escribir una habilidad, verifica a mano:

- `SKILL.md` tiene un frontmatter válido con `name` y `description` (si falta alguno, la habilidad se descarta en silencio).
- El `name` del frontmatter coincide con el nombre del directorio (necesario para `use`/`forget`/activación automática).
- Si incluyes un script `validate`, hazlo ejecutable (`chmod +x`): uno no ejecutable no arranca al
  final del turno.
- Un script `validate` que deba corregir al modelo tiene que salir con código distinto de cero **y** escribir en stderr o stdout; un `exit 1` mudo
  no produce aviso.

## Preguntas frecuentes

**¿Por qué mi regla no se activó?** Comprueba que la habilidad está en una ubicación automática admitida y que su nombre coincide con el del
directorio. En una de tap, revisa `agents/<namespace>/skills/` frente al espacio de la sesión. En una de proyecto o global,
comprueba que `domains:` contiene el espacio o `*`. Reinicia tras añadir una habilidad y envía una petición de al menos
ocho caracteres que no sean espacios. Usa `/skill project-review` para probar la carga manual por separado.

**¿Por qué no se ejecutó la validación?** Está desactivada por defecto y el ejecutor solo busca en taps. Revisa el bit ejecutable en
Unix. `validation_timeout = 0` significa una hora en la implementación actual, no una espera ilimitada. Los tiempos agotados y errores de arranque
se registran en depuración; no generan avisos de reparación al modelo.

```text
/loglevel debug
/skill
Review the current changes and include a validation statement.
/loglevel info
```

**¿Por qué faltan herramientas tras activar?** `allowed-tools` no instala ni autoriza herramientas. La carga de capacidades puede
fallar u omitir variables de entorno obligatorias ausentes mientras el cuerpo de la habilidad sí se activa. Mira el resultado de `list`/`use` de la
herramienta `skill` para la IA y la configuración de capacidades instaladas.

## Referencia del código

| Superficie | Código |
|---------|--------|
| Metadatos, descubrimiento y acciones de la herramienta | [src/mcp/runtime/skill.rs](../../src/mcp/runtime/skill.rs) |
| Activación, carga por entorno y validadores | [src/mcp/runtime/skill_auto.rs](../../src/mcp/runtime/skill_auto.rs) |
| Comando de barra | [src/session/chat/session/commands/skill.rs](../../src/session/chat/session/commands/skill.rs) |
| Valores predeterminados y configuración | [config-templates/default.toml](../../config-templates/default.toml), [src/config/mod.rs](../../src/config/mod.rs) |
| Límite de compresión | [src/session/chat/conversation_compression/mod.rs](../../src/session/chat/conversation_compression/mod.rs) |

## Ver también

- [Sistema de taps](../integration/04-tap-system.es.md)
- [Herramientas MCP](07-mcp-tools.es.md)
- [Aprendizaje entre sesiones](13-learning.es.md)
- [Eficiencia de tokens](16-token-efficiency.es.md)
- [Referencia de configuración](../reference/03-config-reference.es.md)
