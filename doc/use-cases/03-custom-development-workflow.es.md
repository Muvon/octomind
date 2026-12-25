# Flujo de desarrollo con IA propio

Usa esta guía para construir un flujo de desarrollo propio que afine una petición, investigue el checkout e implemente un
arreglo. Cubre pasos secuenciales y un bucle de revisión acotado para quien escribe TOML de flujos locales.

## Primeros pasos

Usa la CLI externa `octomind workflow <file.toml>` para encadenar varias invocaciones independientes de `octomind run`. Cada paso
es su propia sesión con su rol, modelo y herramientas. Las salidas pasan entre pasos con la sustitución `{{step_name}}`.

Ejecuta archivos de flujo independientes desde el shell con el subcomando `workflow`. Dentro de una sesión,
`/workflow <name> <input>` ejecuta un flujo de tap. Consulta [Flujos de trabajo](../usage/09-workflows.es.md) para ambas entradas.
Instala y autentica Octomind antes de ejecutar los ejemplos:

```bash
octomind login
```

> Este caso cubre pasos **secuenciales** y el paso de **bucle**. Los flujos admiten además pasos **paralelos** y
> **condicionales**, y **enrutado por grafo** (un grafo de control acotado `[[edges]]` con `entry` y
> `max_transitions`): consulta [Flujos de trabajo](../usage/09-workflows.es.md) para ellos, además de la referencia completa de `retries`,
> `timeout`, `model` y la sustitución de variables.

### Arquitectura

```text
echo "fix the login bug" | octomind workflow dev.toml
    |
    v
[refine]        Clarify the request and identify likely files
    |
    v
[research]      Read code, search patterns, gather context
    |
    v
[execute]       Produce the fix with full understanding
    |
    v
stderr (each step's response + per-step stats + totals)
```

## Configurar el flujo

Guarda esto como `dev.toml` en tu checkout. Su bloque de contexto lee `AGENTS.md`; cambia esa ruta por el archivo de instrucciones de tu
proyecto si hace falta. Las etiquetas de rol se resuelven con los taps configurados, con `muvon/tap` como respaldo integrado
(se clona en el primer uso y después se actualiza en segundo plano). Puedes poner etiquetas instaladas o
roles locales `[[roles]]` definidos explícitamente. El paso de ejecución muestra una anulación de modelo de Anthropic y requiere `ANTHROPIC_API_KEY`
y acceso a ese modelo; omite su línea `model` para usar el modelo del rol resuelto.

```toml
name   = "dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = """
Refine this request into a clear, actionable task. Guess which files might
be relevant, labeling guesses. Do not edit files. If already clear, return unchanged. Respond ONLY with the
refined task.

Request:
{{input}}
"""

[[steps]]
name    = "research"
role    = "developer"
session = "fresh"
workdir = "."                          # relative to the directory running the workflow
timeout = 300                          # seconds; 0 = no timeout (default)
prompt  = """
Gather the key context for this task. Search relevant files, read
implementations needed to verify behavior, and note conventions. Do not edit files. Output:
- Starting Points: key files/functions
- Patterns: code conventions
- Context: dependencies / related components

Task:
{{refine}}

Working directory: {{CWD}}
Project instructions:
<context>AGENTS.md</context>
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
model   = "anthropic:claude-sonnet-4-6"     # main model name override
retries = 1                                # one extra attempt on failure
prompt  = """
Implement the task using the gathered context.

Task:
{{refine}}

Context:
{{research}}
"""
```

Los ejemplos usan estos campos opcionales de paso secuencial (los valores predeterminados vienen de `src/workflow/schema.rs`, no de la configuración global):

| Campo | Predeterminado | Qué hace |
|-------|---------|--------------|
| `session` | `"fresh"` | `"fresh"` = sesión nueva; `"continue"` = reanuda la misma sesión entre iteraciones |
| `model` | _(el del rol)_ | Anulación `provider:model` pasada como `--model`; no puede estar vacía si se define |
| `timeout` | `0` | Segundos antes de matar el subproceso; `0` = sin límite. Agotarlo cuenta como fallo |
| `retries` | `0` | Intentos extra cuando el paso falla (intentos totales = `retries + 1`) |
| `workdir` | Hereda el cwd del flujo | Directorio del subproceso; las rutas relativas se resuelven desde el proceso del flujo, no desde su archivo TOML |

Un paso **falla** cuando su subproceso `octomind run` sale con código distinto de cero, no produce salida del asistente o agota su `timeout`.
Agotados todos los intentos, el flujo entero se detiene y sale con código distinto de cero y `step '<name>' failed after <N>
attempts: <reason>`.

## Ejecutar e inspeccionar resultados

```bash
octomind workflow dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow dev.toml
```

El texto acumulado del asistente de cada paso se muestra en stderr, junto con tiempos, costo y tokens. Varios eventos
del asistente de un subproceso se unen con saltos de línea. La ejecución simple de un flujo deja stdout vacío. Para capturar
salida legible por máquina, ejecuta:

```bash
printf 'Fix the login bug: valid credentials return 401.\n' \
  | octomind workflow dev.toml --format jsonl > results.jsonl 2> progress.log &&
  jq -ers '.[] | select(.type == "assistant" and .step == "execute") | .content' results.jsonl
```

Si `execute` falla, `results.jsonl` puede aún contener la respuesta de `research`. Con `&&`, `jq` solo corre si el
flujo tiene éxito. El filtro selecciona la respuesta de `execute`.

El JSONL del flujo emite las respuestas de los pasos completados con su nombre `step`, seguidas de un evento `cost` agregado. `--dry-run`
valida e imprime un plan sin leer stdin ni lanzar sesiones; no verifica el acceso al proveedor ni el éxito
de la tarea.

> **Los prompts de pasos resuelven tres clases de `{{var}}`:** `{{input}}` (stdin), cualquier salida anterior `{{step_name}}` y
> marcadores integrados (`{{DATE}}`, `{{CWD}}`, `{{GIT_STATUS}}`, …). La validación previa (`src/workflow/validate.rs`,
> también con `--dry-run`) rechaza **cualquier otra** `{{var}}` antes de ejecutar el flujo. También puedes incluir un archivo con
> un bloque `<context>path</context>` / `<context>path:start:end</context>`. Consulta [Flujos → Sustitución
> de variables](../usage/09-workflows.es.md#sustitución-de-variables).

## Añadir un bucle de validación acotado

Guarda esta alternativa como `validated-dev.toml` para añadir un ciclo de investigador y probador. Ambos subpasos mantienen una sesión continua
con `session = "continue"`, así que cada iteración del bucle construye sobre la anterior en vez de empezar de cero:

```toml
name   = "validated_dev"

[[steps]]
name    = "refine"
role    = "developer"
session = "fresh"
prompt  = "Refine: {{input}}"

[[steps]]
name           = "verify"
loop           = true
max_iterations = 3
exit_when      = { output = "tester", matches = '^\s*READY\s*$' }

  [[steps.run]]
  name    = "research"
  role    = "developer"
  session = "continue"
  prompt  = "Gather context for: {{refine}}"

  [[steps.run]]
  name    = "tester"
  role    = "developer"
  session = "continue"
  prompt  = """
Is the gathered context sufficient to proceed?
- Yes  → reply READY
- No   → state what's missing

Context:
{{research}}
"""

[[steps]]
name    = "execute"
role    = "developer"
session = "fresh"
prompt  = "Implement: {{refine}}\n\nContext:\n{{research}}"
```

Ejecútalo con:

```bash
octomind workflow validated-dev.toml --dry-run
printf 'Fix the login bug: valid credentials return 401.\n' | octomind workflow validated-dev.toml
```

Las sesiones continuas se comportan así:

- **La iteración 1** ejecuta `research` con el prompt con plantilla (`Gather context for: <refined task>`) y después `tester` con
  el suyo.
- **Iteración 2 en adelante**: para cada paso de sesión continua, `octomind` intenta primero ejecutar `/done` (sin garantía de éxito) para comprimir el
  contexto previo y después **sustituye el prompt con plantilla por la salida cruda del paso anterior más reciente**. Así, en la segunda ronda
  `research` no vuelve a recibir `Gather context for: …`; recibe el último veredicto de `tester` y reacciona a él. Del mismo modo,
  `tester` reacciona a la salida nueva de `research`. La sesión ya tiene la tarea completa, así que cada ronda solo le aporta
  la señal más nueva.
- Tras cada iteración se evalúa `exit_when`. El bucle se detiene en cuanto la salida de `tester` es `READY`, admitiendo
  espacios alrededor. La regex anclada evita coincidir con `NOT READY`.

La reutilización del nombre de sesión continua se **limita a una invocación de `octomind workflow`**: sus nombres
(`wf-<workflow>-<step>-<uuid>`) se generan de nuevo en cada ejecución; su historial guardado no se borra automáticamente.
Para la referencia completa de este comportamiento, consulta [Flujos → Modos de sesión](../usage/09-workflows.es.md#modos-de-sesión).

Alcanzar `max_iterations` sin coincidencia muestra un aviso y pasa a `execute` con las últimas salidas. Es un bucle de refinado acotado,
no un control de aprobación obligatorio. Usa [enrutado condicional o por grafo](../usage/09-workflows.es.md#tipos-de-paso)
cuando la implementación deba depender de un veredicto.

## Preguntas frecuentes

- **¿Por qué está vacío stdout?** Los flujos simples escriben en stderr. Usa el comando JSONL de arriba para recoger la salida de los pasos.
- **¿Por qué el investigador recibió la respuesta del probador?** Al reutilizarse, un paso continuo recibe la salida del paso anterior más
  reciente en vez de su plantilla original. Cada paso con nombre conserva su propia conversación; no la comparten.
- **¿Por qué un paso repitió cambios en archivos?** Los reintentos repiten los pasos fallidos; no deshacen efectos en el sistema de archivos. El
  ejemplo permite un reintento de `execute`, así que úsalo solo cuando sea aceptable repetir trabajo parcial.
- **¿Por qué se rechaza una variable?** Los prompts secuenciales pueden referenciar `input`, salidas completadas y marcadores
  integrados. `--dry-run` detecta referencias adelantadas no disponibles y condiciones de bucle mal formadas antes de empezar.

## Propósito y anulaciones de modelo

Octomind usa dos modelos: **main**, que hace el trabajo, y **compression**, que acorta la conversación. Los pasos de un
flujo son subprocesos `octomind run` normales, así que el `model` opcional de un paso cambia solo el modelo principal de ese
subproceso, no el de compresión. Por defecto ambos son `octohub:auto`, servido por el hub de Octomind tras
`octomind login`. El flujo de arriba sustituye el modelo principal en un paso para mostrar cómo se hace.

Octomind elige el modelo principal de un paso en este orden (gana el primero):

1. **`model = "provider:model"` por paso**: el que se muestra arriba. Sustituye solo el nombre del modelo y conserva todos los
   demás parámetros resueltos.
2. El modelo que declara el rol o agente de tap del paso (una entrada `[[roles]]` simple o el rol del manifiesto de un agente
   de tap).
3. Una entrada de `[taps]` que asigne un nombre de modelo a la etiqueta del agente.
4. La sección `[model]`, que tu configuración debe tener.

## Ver también

- [Referencia de flujos](../usage/09-workflows.es.md)
- [Revisión de código en CI/CD](01-ci-cd-code-review.es.md)
- [Delegación multiagente](05-multi-agent-delegation.es.md)
