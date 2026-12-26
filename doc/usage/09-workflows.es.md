# Flujos de trabajo: flujos de agentes de IA multiagente y de varios pasos

Usa flujos de agentes de IA para ejecutar tareas repetibles de varios pasos desde archivos TOML locales o taps instalados, directamente en tu
terminal. Esta guía cubre la ejecución secuencial, en paralelo, en bucle, condicional y por grafo para automatizar desde la CLI.

## Primeros pasos

Guarda esto como `myflow.toml`. `assistant` es el agente predeterminado y viene con el tap integrado:

```toml
name = "summarize"

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize this in one sentence:\n{{input}}"
```

```bash
octomind workflow myflow.toml --dry-run
printf '%s\n' 'The deployment succeeded. Two checks remain.' | octomind workflow myflow.toml --format jsonl
```

Las ejecuciones reales muestran el progreso y las respuestas en stderr. Para un stdout estructurado usa `--format jsonl`; sin él, stdout queda
vacío. `--dry-run` imprime un plan sin leer stdin ni lanzar pasos.

Para preprocesar la entrada dentro de una sesión, consulta [Salvaguardas](18-guardrails.es.md#salvaguarda-pipe-transformación-de-la-entrada-antes-del-modelo).

## Concepto

```text
stdin ─► octomind workflow NAME|file.toml
                    │
                    ├── step "spec"      → octomind run (subprocess)
                    ├── step "developer" → octomind run (subprocess)  ─┐
                    └── step "tester"    → octomind run (subprocess)  ─┘  loop
                    │
                    ▼
        stderr: per-step responses + progress, cost, tokens, totals (human)
        stdout: empty by default · --format jsonl → per-step + cost events · --dry-run → plan
```

Un archivo de flujo es un documento TOML portable. No añades nada sobre él a la configuración principal. Sus roles y herramientas
requeridas ya deben resolverse. Cada paso
invoca `octomind run --format jsonl`, lee en streaming el registro de eventos JSONL, acumula el texto del asistente y los totales de costo y tokens,
y pasa la salida capturada al siguiente paso.

## Elegir un flujo

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml

# If research appears in the list, run that installed tap workflow
echo "research this topic" | octomind workflow research

# List public tap workflows
octomind workflow

# Validate + print execution plan without spawning anything
octomind workflow myflow.toml --dry-run
```

- El archivo local elegido o el flujo de tap obtenido se analiza como TOML y se valida antes de leer stdin. Por eso `--dry-run`
  nunca lee stdin. Los flujos de tap además se limitan a roles de taps públicos; los archivos locales, no.
- Una ejecución real requiere stdin (no `--dry-run`). Tanto un stdin de terminal (sin tubería) como una tubería vacía
  (vacía tras recortar) fallan con el mismo error: `workflow requires input via stdin`.
- stderr recibe el mensaje del asistente de cada paso (renderizado como markdown cuando `enable_markdown_rendering` está activo), líneas de
  progreso, estadísticas por paso, avisos y el total final: la vista para personas. **stdout está vacío por defecto**; pasa `--format
  jsonl` para un resultado legible por máquina en stdout (eventos `assistant` por paso y `cost` final; ver [Salida
  legible por máquina](#salida-legible-por-máquina-formato-jsonl)) o `--dry-run` para imprimir el plan.

## Formato del archivo

Guarda el siguiente ejemplo completo como `my-workflow.toml`. El `role` de un paso es un nombre de agente; los ejemplos usan
`developer`, o puedes poner un nombre local de `[[roles]]`. Un paso que necesite una especialidad lista las habilidades a precargar,
por ejemplo `skills = ["spec-authoring"]`. Los nombres de modelo mostrados son anulaciones explícitas, no
valores de fábrica; deben estar disponibles a través de tu proveedor configurado.

```toml
name        = "my-workflow"
description = "Specify, implement, review, and score a requested change"

# ── Sequential step (the default) ─────────────────────────────────────
[[steps]]
name    = "spec"
role    = "developer"   # any installed role or tap agent name
prompt  = """
User request:
{{input}}

Write a tight implementation spec.
"""
session = "fresh"               # "fresh" (default) | "continue"
timeout = 0                     # seconds; 0 = no timeout (default)
retries = 0                     # extra attempts on failure (default 0)
# model = "anthropic:claude-sonnet-4-6"   # optional main-purpose name override
# skills = ["code-review"]              # use an exact installed skill name
# capabilities = ["cron", "docker"]      # exact capability names, forwarded through OCTOMIND_CAPABILITIES

# ── Parallel block — sub-steps run concurrently ───────────────────────
[[steps]]
name     = "review"
parallel = true

  [[steps.run]]
  name   = "security"
  role   = "developer"
  prompt = "Security review of:\n{{spec}}"

  [[steps.run]]
  name   = "performance"
  role   = "developer"
  prompt = "Performance review of:\n{{spec}}"

# ── Loop block — generator/evaluator refine pattern ───────────────────
[[steps]]
name           = "refine"
loop           = true
max_iterations = 3                                       # default 10
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"            # see "Session modes" below
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nCode:\n{{developer}}\nReply NO ISSUES only when verification passes."

# ── Conditional block — branch on a pattern match ─────────────────────
[[steps]]
name        = "route"
conditional = true
condition   = { output = "spec", contains = "security" }
on_match    = ["deep-dive"]
on_no_match = ["quick-summary"]

  [[steps.run]]
  name   = "deep-dive"
  role   = "developer"
  prompt = "Deep analysis:\n{{spec}}"

  [[steps.run]]
  name   = "quick-summary"
  role   = "developer"
  prompt = "One-line summary:\n{{spec}}"

# ── Final step ────────────────────────────────────────────────────────
[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score 1-10:
{{developer}}

SCORE: <n>/10
"""
```

Ejecuta ese archivo tras guardarlo:

```bash
octomind workflow my-workflow.toml --dry-run
printf '%s\n' 'Build a JSON-to-CSV CLI in Rust' | octomind workflow my-workflow.toml
```

## Enrutado por grafo

Los flujos ordenados siguen siendo los predeterminados. Para conectar los mismos tipos de paso como un grafo de control de flujo acotado, declara `entry`,
`max_transitions` y `[[edges]]` ordenadas:

```toml
name            = "review-cycle"
entry           = "implement"
max_transitions = 12

[[steps]]
name   = "implement"
role   = "developer"
prompt = "Implement:\n{{input}}"

[[steps]]
name    = "review"
role    = "developer"
session = "continue"
prompt  = "Review the implementation. Reply PASS when complete."

[[steps]]
name    = "fix"
role    = "developer"
session = "continue"
prompt  = "Apply this review:\n{{review}}"

[[edges]]
from = "implement"
to   = "review"

[[edges]]
from = "review"
to   = "$end"
when = { contains = "PASS" }

[[edges]]
from = "review"
to   = "fix"       # required unconditional route, declared last

[[edges]]
from = "fix"
to   = "review"
```

Las aristas de un nodo se evalúan en el orden de declaración. Una arista condicional evalúa la salida del nodo que acaba de terminar, salvo que
`when.output` nombre otra salida disponible. Cada nodo necesita exactamente una arista incondicional, declarada la última; `$end` es el
destino terminal reservado. Se permiten ciclos, mientras `max_transitions` acota estrictamente el total de ejecuciones de nodos.

Todos los tipos de paso existentes son nodos del grafo, así que la composición no requiere sintaxis recursiva: un bloque paralelo puede enrutar
a un bucle, a un bloque condicional, a otro bloque paralelo o de vuelta a un nodo anterior. Si no hay `entry` ni `[[edges]]`,
el comportamiento por orden de declaración no cambia. Hay un ciclo de revisión paralela y arreglo listo para ejecutar en
[`config-templates/workflow-graph.toml`](../../config-templates/workflow-graph.toml).

## Sustitución de variables

El prompt de cada paso se expande en **tres pasadas**:

**Pasada 1: variables del flujo.** En cualquier parte de un prompt, `{{name}}` se sustituye por:

| Variable           | Valor                                                                  |
|--------------------|------------------------------------------------------------------------|
| `{{input}}`        | El contenido crudo de stdin (recortado)                                        |
| `{{step_name}}`    | La salida de texto completa de un paso ya completado (por nombre)          |
| `{{parallel_step}}`| El nombre de un **bloque** paralelo → las salidas de todos los subpasos unidas; el nombre de un subpaso expandido → las salidas de todas sus réplicas unidas (ver [Paralelo](#modo-parallel-true-activa-la-concurrencia)). En un **bloque paralelo dinámico** (con `match`), el nombre del bloque es la variable de bucle por elemento dentro de la plantilla y pasa a ser la salida unida del bloque al terminar el reparto (ver [Reparto dinámico](#reparto-dinámico-match)). |

Una `{{var}}` desconocida se deja **intacta** en esta pasada para que la siguiente pueda reclamarla como integrada.

**Pasada 2: marcadores integrados.** Después se expanden estos integrados, como en el chat (sin comillas, sueltos en
el prompt):

| Marcador      | Se expande a                                              |
|------------------|---------------------------------------------------------|
| `{{DATE}}`       | Fecha y hora actuales                                       |
| `{{CWD}}`        | Directorio de trabajo del proyecto                               |
| `{{SHELL}}`      | Shell detectado                                          |
| `{{OS}}`         | Sistema operativo                                        |
| `{{BINARIES}}`   | Binarios de desarrollo disponibles en PATH                    |
| `{{ROLE}}`       | El nombre de rol resuelto                                  |
| `{{SYSTEM}}`     | Resumen de información del sistema                                     |
| `{{CONTEXT}}`    | Paquete de contexto del proyecto                                  |
| `{{GIT_STATUS}}` | `git status` del directorio de trabajo                   |
| `{{GIT_TREE}}`   | Árbol de archivos rastreados por Git                                   |
| `{{README}}`     | Contenido del README del proyecto                                 |

> Las comprobaciones que se ejecutan antes del primer paso aceptan los integrados de arriba. Una `{{var}}` que no sea `{{input}}`, un nombre de paso declarado ni uno de estos integrados se rechaza como *variable desconocida* antes de que se ejecute ningún paso.

**Pasada 3: inclusión de archivos de contexto.** Cualquier bloque `<context>path</context>` o `<context>path:start:end</context>` se
sustituye por el contenido del archivo nombrado renderizado como XML (igual que hace el chat). Usa `path:start:end` para
incluir solo un rango de líneas. Como se ejecuta en cada prompt de paso, un paso puede además emitir un bloque `<context>src/main.rs</context>`
en *su propia* respuesta y el siguiente que interpole `{{that_step}}` recibirá el archivo incluido.

En los flujos ordenados, las referencias hacia delante (`{{later}}` desde un paso anterior) se rechazan antes de ejecutar. Los flujos
por grafo permiten salidas declaradas en cualquier orden de archivo, pero fallan en ejecución si la ruta elegida no las ha producido.
Los nombres de paso deben ser únicos en todo el archivo, subpasos incluidos. Los bloques `<context>` usan ángulos en vez de
`{{ }}`, así que no se tratan como referencias a variables.

Por ejemplo, añade este paso secuencial después de `spec` para incluir su salida y un archivo fuente:

```toml
[[steps]]
name = "source-review"
role = "developer"
prompt = "Review in {{CWD}}:\n{{spec}}\n<context>src/main.rs:1:40</context>"
```

## Tipos de paso

### Secuencial (por defecto)

Ejecuta `octomind run` una vez con el prompt resuelto. No hace falta opción: cualquier tabla `[[steps]]` sin
`parallel`/`loop`/`conditional = true` es secuencial.

Campos opcionales de cualquier paso secuencial (incluidos los subpasos de bloques paralelos, de bucle y condicionales):

| Campo | Predeterminado | Descripción |
|-------|---------|-------------|
| `session` | `"fresh"` | Política de reutilización de sesiones (ver [Modos de sesión](#modos-de-sesión)) |
| `timeout` | `0` | Segundos antes de matar el subproceso; 0 = sin límite |
| `retries` | `0` | Intentos extra ante salida distinta de cero o salida vacía |
| `model` | _(el del rol)_ | Sustituye el modelo principal de este paso; usa el formato `provider:model` (p. ej. `anthropic:claude-sonnet-4-6`). Se pasa al subproceso como `--model`. No puede estar vacío si se indica. |
| `workdir` | _(cwd del orquestador)_ | Directorio de trabajo del hijo; las rutas relativas se resuelven contra el cwd del orquestador. Debe existir y ser un directorio al ejecutar. |
| `skills` | _(entorno heredado)_ | Lista de habilidades que forzar en el subproceso antes de su primer turno. Se pasa como `OCTOMIND_SKILLS` (separadas por comas), el mismo mecanismo de entorno que usa una sesión interactiva. Una skill que no se puede cargar hace fallar la etapa con `Skill <name> not found`. |
| `capabilities` | _(entorno heredado)_ | Nombres exactos de capacidades instaladas que forzar antes del primer turno. Se pasa como `OCTOMIND_CAPABILITIES` (separadas por comas); sin alias ni coincidencia difusa. |
| `readonly` | `false` | Arranca el agente del paso con `--readonly`: solo se ofrecen y ejecutan herramientas con anotación MCP `readOnlyHint` verdadera, así que no tiene shell ni puede delegar. Debe ser `true` o `false`. |

### Modo `parallel`: true activa la concurrencia

Los subpasos corren a la vez y se reúnen antes de que el bloque termine. El siguiente paso de nivel superior empieza solo cuando todos
los subpasos terminan. Los subpasos no pueden referenciarse entre sí; solo el ámbito exterior.

Un campo `session = "continue"` en un subpaso paralelo se **ignora en silencio**: los subpasos paralelos siempre corren con una
sesión nueva. La reutilización de sesión continua se aplica a la ejecución secuencial, incluidas las iteraciones de bucle y las visitas repetidas en grafos.

**Campos del bloque** (en la tabla `[[steps]]` con `parallel = true`):

| Campo | Predeterminado | Descripción |
|-------|---------|-------------|
| `min_success` | _(todas)_ | Mínimo de réplicas (contadas en todo el bloque, tras expandir `count`) que deben tener éxito para que pase. Permite que un reparto tolere una rama inestable. Fuera de rango → error previo. |
| `max_parallel` | _(sin límite)_ | Tope de réplicas simultáneas (regulado por semáforo). Omítelo para lanzarlas todas. Debe ser ≥ 1. |

**Modelos o prompts distintos** son simplemente subpasos con nombre: cada uno lleva su `model` y `prompt`.
No hay un campo especial de «barrido de modelos»; copia un bloque `[[steps.run]]` por rama (los nombres son únicos, así que cada rama se puede
referenciar). El único campo de reparto es `count`, para repetir un subpaso idéntico:

| Campo | Predeterminado | Descripción |
|-------|---------|-------------|
| `count` | _(1)_ | Ejecuta este subpaso N veces **sin cambios** (mismo `role`, `model` y `prompt`). El muestreo puede dar salidas distintas; un agregador elige o combina la mejor (muestreo best-of-N). Es solo un atajo para copiar y pegar el bloque N veces. Debe ser ≥ 2. Válido **solo** en un subpaso paralelo; en otros sitios se rechaza. |

```toml
name = "parallel-candidates"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2          # two successes out of five replicas are enough
# max_parallel = 4       # optional concurrency cap

  # Same task on two different models → two named sub-steps.
  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve:\n{{input}}"

  # Best-of-3 with one model + prompt → use count instead of copy-pasting.
  [[steps.run]]
  name   = "sampler"
  role   = "developer"
  prompt = "Solve:\n{{input}}"
  count  = 3
```

**Variables de agregación.** Tras terminar un bloque paralelo quedan disponibles para los pasos posteriores dos clases de `{{var}}`:

- `{{<sub-step-name>}}`: un subpaso con `count` se resuelve en **las salidas de todas sus réplicas unidas** bajo cabeceras `── <name> #N ──`.
  Un subpaso simple se resuelve en su única salida cruda, como siempre.
- `{{<parallel-step-name>}}`: se resuelve en **la salida (agregada) de cada subpaso unida**, para que un agregador pueda
  referenciar el bloque entero en vez de listar cada rama.

Las réplicas fallidas (dentro de `min_success`) se omiten en ambas uniones.

### Reparto dinámico (`match`)

Todo lo anterior es **estático**: las ramas están fijas en el archivo. Para repartir un número de ramas **determinado en ejecución**
(p. ej. un paso planificador emite una lista y quieres una rama por elemento), añade una regex `match` al bloque paralelo. Su
presencia convierte el bloque al modo **dinámico**:

- `match` es una regex aplicada a la salida `source` nombrada explícitamente. Cada coincidencia es una rama.
- El bloque tiene **exactamente un** subpaso: la plantilla por elemento.
- El propio nombre del bloque es la **variable de bucle**. Dentro de la plantilla, `{{<block-name>}}` se resuelve en *el elemento
  de esta rama* (una tarea). La salida de cada rama se acumula bajo el **nombre del subpaso**, así que un paso posterior lee
  `{{<sub-step-name>}}` para obtener *todas las ramas unidas*.
- Texto del elemento = **grupo de captura 1** de la regex (la regex debe definir uno). Se recorta; las coincidencias vacías se descartan.
- El número de ramas se desconoce hasta la ejecución. `max_parallel` limita la concurrencia; `max_cost` también rige mientras las ramas se
  ejecutan (véase el presupuesto de costo); `min_success` es un recuento absoluto.

```toml
name = "dynamic-research"

[[steps]]
name   = "plan"
role   = "developer"
prompt = "Break this into independent research tasks, each wrapped in <task>…</task>:\n{{input}}"

[[steps]]
name         = "research"
parallel     = true
source       = "plan"
match        = "(?s)<task>(.*?)</task>"   # one branch per <task> block
max_parallel = 4
min_success  = 1
  [[steps.run]]
  name   = "researcher"
  role   = "developer"
  prompt = "Research this task thoroughly:\n{{research}}"     # {{research}} = THIS branch's one task

[[steps]]
name   = "summary"
role   = "developer"
prompt = "Synthesize all findings:\n\n{{researcher}}"         # {{researcher}} = every branch's output joined
```

`(?s)` permite que el cuerpo de una tarea ocupe varias líneas; `(.*?)` es no codicioso, así que cada `<task>…</task>` es un elemento. Los dos nombres
tienen papeles distintos durante el reparto: `{{research}}` (el bloque) es la variable de bucle (una tarea coincidente por rama), mientras que
`{{researcher}}` (el subpaso) acumula la salida de todas las ramas. Al terminar el bloque, tanto `{{researcher}}` como
la salida propia del bloque `{{research}}` contienen el resultado unido. Hay una copia lista en
[`config-templates/workflow-research.toml`](../../config-templates/workflow-research.toml).

### Bucle (`loop = true`)

Los subpasos se ejecutan en secuencia dentro de cada iteración. Entre iteraciones, `exit_when` se comprueba contra la salida del paso
nombrado:

- `exit_when = { output = "tester", contains = "NO ISSUES" }`: coincidencia por subcadena
- `exit_when = { output = "tester", matches = "^PASS" }`: coincidencia con regex de Rust
- omite `output` para probar la salida del paso más reciente

Si se alcanza `max_iterations` sin salir, el bucle termina con las salidas de la última iteración y un aviso en stderr
(el flujo **no** falla).

### Condicional (`conditional = true`)

`condition` prueba la salida de un paso anterior (misma forma que `exit_when`). Si coincide, se ejecutan los nombres de `on_match`; si no,
los de `on_no_match`. Los nombres de subpasos omitidos se resuelven como cadenas vacías en sustituciones posteriores.

Omitir `output` en la `condition` prueba el paso completado más reciente. Si **ningún** paso se ha completado aún (el
condicional es el primero), el flujo falla con `conditional step '<name>': no prior step output to test`.

## Modos de sesión

| Modo                          | Comportamiento                                                              |
|-------------------------------|------------------------------------------------------------------------|
| `session = "fresh"` (por defecto) | Sesión nueva en cada invocación; no se reutiliza el historial anterior. Los archivos de sesión y los efectos de herramientas pueden persistir.                 |
| `session = "continue"`        | Primera ejecución: sesión nueva cuyo ID se recuerda. Las ejecuciones posteriores (iteración 2+ del bucle o un reintento) a una ejecución correcta reutilizan la misma sesión, después de intentar enviarle `/done`. Un reintento antes de cualquier ejecución correcta empieza una sesión nueva. La reutilización automática se limita a esta invocación del flujo. |

**Regla del prompt en sesión continua:** en la *primera* ejecución se envía el prompt con plantilla. Tras una
invocación correcta, en las siguientes el prompt con plantilla se **sustituye** por la salida cruda del paso anterior más reciente:
la sesión ya tiene todo el contexto, así que solo necesita la señal más nueva a la que reaccionar. Esto permite que un bucle
generador/probador funcione sin volver a enviar toda la especificación en cada iteración.

Cada paso tiene su propio ID de sesión. En un bucle, `developer` y `tester` acumulan historiales independientes. El nombre
de sesión generado tiene la forma `wf-<sanitized-workflow-name>-<step-name>-runN` (nombres de flujo y paso saneados a caracteres ASCII
alfanuméricos y `-`; N se reserva en el directorio compartido de sesiones). El flujo recuerda estos nombres solo durante esta
invocación y no los reutiliza en una posterior. Esto no borra sus archivos de sesión guardados ni deshace
cambios en el sistema de archivos.

## Presupuesto de costo (`max_cost`)

`max_cost` es un límite estricto en USD para lo que gasta una ejecución del workflow. Cuando el costo de la ejecución lo alcanza, ninguna etapa
envía otra solicitud al modelo. Esto abarca las etapas secuenciales y paralelas, los reintentos, los bucles y todo lo que una etapa inicia, como
agentes delegados, compresión del historial y workflows anidados. Una solicitud ya en curso termina, así que la ejecución puede pasar el límite
en como máximo una solicitud por cada proceso que esté en marcha en ese momento.

Define una cantidad positiva en USD antes de cualquier tabla `[[steps]]`, por ejemplo:

```toml
name = "budgeted-summary"
max_cost = 1.0

[[steps]]
name = "summary"
role = "assistant"
prompt = "Summarize:\n{{input}}"
```

Si se omite `max_cost`, el workflow no tiene límite. `--dry-run` muestra el importe configurado.

Una ejecución detenida sale con un código distinto de cero. Una etapa detenida por el límite no se reintenta. Una ejecución cuya última solicitud
cae justo en el límite termina con normalidad.

Una solicitud a un modelo sin precio conocido cuenta como `0`, así que no acerca la ejecución al límite. El informe de la ejecución
lleva entonces `unpriced: true`.

Para contar el gasto entre procesos, el workflow lleva un libro de gastos: un archivo privado en un directorio temporal que se elimina al
terminar la ejecución. Cada proceso de etapa añade una línea por respuesta del modelo. El costo que informa un plugin también cuenta, pero el
límite no detiene las solicitudes propias del plugin. Consulte [Variables de entorno](../reference/04-environment-variables.es.md) para las
variables que pasan el libro a las etapas, y la [Referencia de configuración](../reference/03-config-reference.es.md) para los campos de gasto de
sesión.

## Reintentos y tiempos de espera

- `retries = N`: hasta N intentos adicionales ante un fallo (por defecto 0 ≙ un intento).
- Un paso «falla» cuando el subproceso sale con código distinto de cero **o** no produce salida del asistente.
- `timeout = S`: segundos antes de matar el subproceso (por defecto 0 ≙ sin límite). Agotarlo cuenta como fallo para la
  lógica de reintentos.
- Agotados todos los reintentos → el flujo sale con código distinto de cero y `step '<name>' failed after <N> attempts: <reason>`, donde
  `<reason>` es el fallo del último intento, p. ej. `failed exit code Some(1) (attempt N/N)`, `timed out after Ss (attempt
  N/N)`, `produced no assistant output (attempt N/N)` o un error de arranque que nombra el ejecutable fallido.

Para acotar cada intento, define estos campos en un paso secuencial antes de la siguiente tabla (sustituye los valores existentes):

```toml
timeout = 300
retries = 1
workdir = "."
```

Los marcadores de prompt y la expansión de `<context>` se ejecutan en el orquestador antes de arrancar el hijo; definir `workdir` cambia
el directorio del proceso hijo, no el directorio base usado en esa expansión inicial.

## Ejemplo completo

Guarda este bucle generador/probador como `gan.toml`; construye, revisa y puntúa:

```toml
name   = "gan"

[[steps]]
name   = "spec"
role   = "developer"
prompt = "User request:\n{{input}}\n\nWrite an implementation spec."

[[steps]]
name           = "refine"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", contains = "NO ISSUES" }

  [[steps.run]]
  name    = "developer"
  role    = "developer"
  session = "continue"
  prompt  = "Implement:\n{{spec}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = "Verify against spec:\n{{spec}}\n\nImplementation:\n{{developer}}\nReply NO ISSUES only when verification passes."

[[steps]]
name   = "evaluator"
role   = "developer"
prompt = """
Score this 1-10:
Spec: {{spec}}
Code: {{developer}}
Verdict: {{tester}}

SCORE: <n>/10
VERDICT: <PASS|FAIL>
"""
```

Ejecútalo:

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow gan.toml
```

### Reparto → agregación (entre modelos)

Guarda esto como `fanout.toml` para ejecutar la misma tarea en tres modelos en paralelo, tolerar un fallo y que un
agregador elija y sintetice la mejor respuesta. Cada rama es un subpaso con nombre y su propio `model`. Hay una
copia lista en [`config-templates/workflow-fanout.toml`](../../config-templates/workflow-fanout.toml).

```toml
name        = "fan-out-aggregate"
description = "Same task on three models in parallel, one judge synthesizes"

[[steps]]
name        = "candidates"
parallel    = true
min_success = 2                     # one model may fail; two is enough

  [[steps.run]]
  name   = "opus"
  role   = "developer"
  model  = "anthropic:claude-opus-4-8"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gpt"
  role   = "developer"
  model  = "openai:gpt-5"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

  [[steps.run]]
  name   = "gemini"
  role   = "developer"
  model  = "google:gemini-3-pro"
  prompt = "Solve this. Be complete and correct:\n{{input}}"

[[steps]]
name   = "judge"
role   = "developer"
prompt = """
Independent solutions to the same task, one per model:

{{candidates}}

Pick the strongest, fix any flaws, and produce one final answer.
"""
```

`{{candidates}}` (el nombre del bloque) se expande a las tres salidas unidas bajo cabeceras `── opus ──`, `── gpt ──`, `── gemini
──`; o referencia cada rama directamente como `{{opus}}` / `{{gpt}}` / `{{gemini}}`. Ejecútalo:

```bash
echo "JSON-to-CSV CLI in Rust" | octomind workflow fanout.toml
```

## Salida de progreso (stderr)

Todo el progreso va a **stderr**. La representación exacta depende de si stderr es una terminal:

- **Interactivo (stderr es TTY):** cada paso abre una caja `╭ <name>` y, mientras corre, un indicador animado muestra el
  último evento del flujo más un agregado atenuado en vivo (tiempo · costo · ⚒herramientas). Cuando el paso termina, el indicador
  se borra y la caja se cierra con `╰ ✓ <name>  …stats`.
- **Con tubería o redirigido:** sin indicador; los eventos se imprimen según llegan, detrás de un raíl `│ `. Ves
  `ToolUse` (`▸ tool · server` más parámetros), `Skill`, `Status`, `McpNotification`, `Retry` y `Error`. El texto del asistente,
  el razonamiento y los eventos de costo no se imprimen ahí; las llamadas fallidas aparecen en el contador `⚒N ✗F` de las
  estadísticas por paso y totales.

Una ejecución abreviada se ve así, sin color y sin la columna de contabilidad:

```text
workflow · my-workflow

╭ spec
│ ▸ shell · octofs
╰ ✓ spec  2.1s  · 1240 tok  · ⚒3

╭ developer  [1/3] refine
╰ ✓ developer  8.4s  · 3208 tok  · ⚒12

╭ tester  [1/3] refine
╰ ✓ tester  3.2s  · 1450 tok  · ⚒2
· loop 'refine' exit at iteration 1

╭ evaluator
╰ ✓ evaluator  1.8s  · 890 tok  · ⚒0

total · 15.5s  · 6788 tok  · ⚒17
```

- Los subpasos paralelos no muestran eventos en vivo; cada uno imprime una línea de resultado cuando termina el bloque.
- La cabecera es `workflow · <name>`; el pie real incluye duración, contabilidad agregada, tokens y número de herramientas.
- Dentro de un bucle, el título de la caja lleva un sufijo `[i/max] <loop-name>`.
- Un intento fallido cierra con `╰ ✗ <name>  <reason>` en vez de `╰ ✓ …`.
- El símbolo `⚒N` es el número de llamadas de herramientas; con fallos pasa a `⚒N ✗F` (F = llamadas fallidas).

**De dónde salen las cifras.** Las estadísticas vienen del flujo JSONL que emite `octomind run --format jsonl`: costo,
totales de tokens y seguimiento de herramientas por evento. El `cost`, `input_tokens` y `output_tokens` de cada paso salen de la carga del evento `cost`,
y el **total de tokens mostrado es `session_tokens`** (el total de toda la sesión que informa la ejecución), *no*
`input + output`. Las herramientas se cuentan en vivo: `⚒N` sube con cada evento `ToolUse` y `✗F` con cada
`ToolResult` fallido. La duración es el tiempo de reloj del subproceso. El pie suma duración, costo, tokens y
herramientas de todos los pasos.

> **Los pasos de sesión continua informan diferencias por invocación.** El subproceso de un paso `session = "continue"` informa el costo y los tokens *acumulados* de la sesión cada vez que la reanuda (cada iteración o reintento). Octomind resta lo que la sesión del paso ya había informado, para que la línea del paso y el total del pie no vuelvan a contar gasto ya indicado; sin esto, un bucle de refinado de N iteraciones inflaría el costo unas N veces (compuesto). Los pasos con sesión nueva y los paralelos son una sesión nueva en cada invocación y se informan tal cual.

## Salida legible por máquina: formato JSONL

Una ejecución simple no escribe nada en stdout: está pensada para mirarla en stderr. Para consumir el resultado
de un flujo desde un programa, pasa `--format jsonl`:

```bash
echo "build a JSON-to-CSV CLI in Rust" | octomind workflow myflow.toml --format jsonl
```

stdout lleva entonces JSON delimitado por líneas:

- Los pasos secuenciales emiten un evento `assistant` al terminar:
  `{"type":"assistant","content":"…","step":"<step-name>","session_id":""}`. En un paso final secuencial, su
  evento `assistant` es el resultado final. Si la ejecución termina en un bloque paralelo, el último evento contiene solo la salida del último
  subpaso; añade un agregador secuencial para emitir un resultado combinado. Cuando todas las ramas se reúnen, se emite un evento
  por subpaso (con la clave de su nombre) con su salida acumulada; no se emiten el agregado del bloque ni la
  variable de bucle de un bloque dinámico `match`.
- Al terminar el flujo con éxito, un único evento final `cost` con los totales agregados (`session_tokens`,
  `session_cost` y el desglose de tokens de entrada, salida, caché y razonamiento). Su `session_id` está vacío: un flujo no tiene una
  única sesión reanudable.
- Los eventos `workflow_report` llevan los mismos totales y una entrada por cada paso que ejecuta un modelo, en el orden del archivo:
  `{"name", "cost", "tokens", "result"}`. Se imprime uno cuando un paso empieza o termina, cada 5 segundos mientras crece el gasto y una
  vez al final, termine como termine la ejecución. El último indica además el motivo (`end_reason`: `finished`, `failed`, `cost_limit` o
  `canceled`). `result` es `pending`, `running`, `ok`, `failed`, `canceled`, `cost_limit` o `skipped`. Un paso que se ejecutó varias veces
  se suma, incluidos los intentos fallidos. Un coste es siempre un número: una solicitud sin precio conocido cuenta como `0`, y el evento
  y el paso llevan entonces `unpriced: true`.

Ante SIGTERM o SIGINT, el workflow detiene sus etapas, imprime el evento `workflow_report` y luego termina con esa señal. No se cuenta una solicitud que
seguía en curso cuando se detuvo su etapa. Un workflow que falla antes de empezar, por ejemplo con un archivo no válido, no imprime ningún
evento.

El progreso por paso sigue yendo a stderr en ambos modos. En una ejecución real, solo `jsonl` produce eventos de resultado en
stdout. `--format` solo acepta `plain` (por defecto) y `jsonl`.

## Ejecutar desde dentro de una sesión

Puedes arrancar un flujo de tap desde una sesión de dos maneras. Ambas ejecutan `octomind workflow <name> --format jsonl` con tu
entrada por stdin y el entorno de la sesión, y devuelven el texto `assistant` del último paso.

- `/workflow` lista los flujos de tap instalados, y `/workflow <name>` muestra la definición de uno. `/workflow <name> <input…>`
  lo ejecuta, y el comando no vuelve hasta que termina. Todo lo que sigue al nombre es la entrada, literal.
- La herramienta `tap`: `tap(action="workflow", name="<name>", input="…")` lo ejecuta como tap en segundo plano e inyecta el
  resultado en la bandeja de la sesión como la respuesta de un agente; `tap(action="workflow")` sin nombre los lista;
  `tap(action="stop", session=<id>)` mata uno en marcha. Ver [Herramientas MCP](07-mcp-tools.es.md#herramienta-tap-ejecutar-agentes-de-taps).

Aquí solo se resuelven por nombre los flujos de tap; las rutas TOML locales son una función solo de la CLI.

## Comprobar el plan de ejecución

`octomind workflow myflow.toml --dry-run` valida el archivo, resuelve el grafo de ejecución e imprime el plan en
**stdout**. (Ese plan es el único stdout que produce una ejecución *por defecto*; `--format jsonl` emite además eventos
`assistant` y `cost` por paso; ver arriba.) No lanza procesos `octomind run` ni lee stdin (la validación corre
antes del paso de stdin y `--dry-run` vuelve justo después). Úsalo para revisar un flujo antes de pagar
tokens.

```bash
octomind workflow myflow.toml --dry-run
```

## Buenas prácticas

1. **Mantén los prompts enfocados.** Cada paso es su propia sesión; no intentes meter una tarea de varias fases en uno.
2. **Usa `session = "continue"` en bucles de refinado.** Sustituir el prompt por la salida del paso anterior es lo que hace
   funcionar un bucle generador/probador.
3. **Define `max_iterations`** para acotar las iteraciones; usa además `max_cost` y tiempos de espera por paso.
4. **Define `timeout`** cuando un paso pueda colgarse en una dependencia externa.
5. **`--dry-run` antes de cada cambio** para pillar variables sin resolver y erratas.
6. **Elige modelos por paso a propósito** definiendo `model` solo donde un paso deba sustituir el rol resuelto.
7. **Vigila los totales.** Si un flujo cuesta más de lo que esperas, las estadísticas por paso en
   stderr muestran qué paso.
8. **Deja los nodos del grafo en el nivel superior.** Compón bloques paralelos, de bucle y condicionales con aristas en vez de anidar
   mucho la sintaxis.

## Fuera de alcance

No se admite a propósito (usa composición en el shell o llama a `octomind run` directamente):

- Inyección de variables `--var key=value` por CLI (stdin es la única entrada)
- Definiciones de flujos dentro de `default.toml` (solo archivo externo)
- Reutilización automática de nombres de sesión de flujo entre invocaciones
- Un campo dedicado de artefactos de flujo (un paso puede escribir archivos con sus herramientas)

## Preguntas frecuentes

**¿Por qué está vacío stdout?** Usa `--format jsonl`. Para capturar ambos canales por separado:

```bash
printf '%s\n' 'Summarize the deployment status' | octomind workflow myflow.toml --format jsonl > result.jsonl 2> progress.log
```

**¿Por qué falla una variable en un grafo?** El productor debe ejecutarse en la ruta elegida antes que el consumidor. El orden del
archivo por sí solo no garantiza disponibilidad en modo grafo.

**¿Por qué se detuvo el bucle sin éxito?** Alcanzar `max_iterations` emite un aviso y conserva las últimas salidas. Haz explícita
la marca de salida en el prompt del evaluador e inspecciona su veredicto.

**¿Por qué pasó el dry-run y falló la ejecución?** El dry-run comprueba la estructura; no ejecuta roles, no comprueba credenciales ni verifica que exista el `workdir` de un paso. Puede obtener un flujo de tap con nombre para resolverlo.

## Validación

Comprobaciones previas (todas fallan antes de ejecutar ningún paso):

- El archivo existe y es TOML válido.
- Nombres de paso únicos en todo el archivo.
- `'input'` está reservado (no puedes llamar `input` a un paso).
- Cada `{{var}}` referencia `input`, un marcador integrado (`{{DATE}}`, `{{CWD}}`, `{{CONTEXT}}`, `{{GIT_STATUS}}`,
  …) o una salida declarada. Los flujos ordenados requieren el productor antes en el orden de declaración; los de grafo fallan en
  ejecución si la ruta elegida llega a un consumidor antes de que haya corrido su productor.
- Un paso `parallel` estático tiene al menos 2 subpasos; `loop` tiene ≥1 subpaso y `exit_when`; `conditional` tiene `condition`
  y al menos uno de `on_match` / `on_no_match`.
- Los patrones regex de `matches` compilan.
- `model`, cuando se indica en un paso, no puede ser una cadena vacía.
- `max_cost`, si se define, es un número positivo finito.
- El modo grafo requiere `entry`, `max_transitions >= 1` y al menos una arista. Cada destino de arista debe existir o ser `$end`;
  cada nodo debe ser alcanzable y tener exactamente una ruta final incondicional; debe ser alcanzable al menos una ruta a `$end`.
- `count` solo aparece en subpasos paralelos y es ≥ 2.
- `min_success`, si se define, está entre 1 y el total de réplicas del bloque; `max_parallel`, si se define, es ≥ 1.
- `max_iterations` es ≥ 1.
- Un bloque paralelo con `match` (dinámico): `source` nombra una salida disponible, la regex compila, tiene **exactamente
  un** subpaso y su plantilla no usa `count`. `min_success` (si se define) es ≥ 1.

## Referencia del código

- [CLI](../../src/commands/workflow.rs)
- [Campos TOML de flujos](../../src/workflow/schema.rs)
- [Validación](../../src/workflow/validate.rs)
- [Enrutado, sesiones y contabilidad](../../src/workflow/run.rs)
- [Procesos hijos y entorno](../../src/workflow/proc.rs)

## Ver también

- [Comandos y agentes](10-commands-and-layers.es.md)
- [Salida estructurada](11-structured-output.es.md)
- [Salvaguardas](18-guardrails.es.md)
- [Sistema de taps](../integration/04-tap-system.es.md)
