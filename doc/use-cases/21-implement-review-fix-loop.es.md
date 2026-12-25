# Seguir corrigiendo un cambio hasta que pase la revisión

Construye un bucle finito de implementación, revisión independiente y corrección que siga trabajando hasta que el cambio pase la
revisión.

## El problema

Pides a un agente que implemente un cambio, descubres casos sin cubrir al revisar y tienes que copiar los comentarios en otro
prompt. Un segundo arreglo puede introducir un defecto nuevo. Quieres que la implementación, las revisiones independientes y las pasadas de corrección
sigan una ruta explícita con un punto de parada finito.

## Qué vas a preparar

- [Flujos por grafo](../usage/09-workflows.es.md) con aristas condicionales y `max_transitions`.
- [Roles separados](../usage/06-roles.es.md) para editar y para revisar los mismos archivos.
- [Herramientas MCP externas](../usage/07-mcp-tools.es.md) de Octofs.
- [Salida JSONL](../usage/11-structured-output.es.md) para inspeccionar cada veredicto.

## Requisitos previos

Usa Bash en macOS o Linux. Instala Python 3 y
[Octofs con su propia guía de instalación](https://github.com/Muvon/octofs#installation).
Octofs aporta las herramientas de sistema de archivos y shell; Octomind no las trae integradas.

```bash
bash --version
python3 --version
octofs --version
octofs mcp --help
octomind --version
octomind login
```

La comprobación de sesión debe informar `already signed in`; si no, completa su flujo del navegador. El flujo usa
`octohub:auto`. Haz este ejercicio en un directorio nuevo: los pasos de implementación y corrección escribirán allí un módulo de Python.

## Pasos

### 1. Crear el ejercicio e identificar el ejecutable de Octofs

El comando del servidor usará una variable de entorno obligatoria. Esto resuelve tu ejecutable instalado sin suponer
una ruta de instalación. Deja abierta esta terminal para los comandos siguientes:

```bash
mkdir review-loop-demo
cd review-loop-demo
export TUTORIAL_OCTOFS_BIN="$(command -v octofs)"
test -x "$TUTORIAL_OCTOFS_BIN"
octomind config --show
```

### 2. Registrar el servidor y dos roles

Guarda este añadido de configuración completo como `~/.local/share/octomind/config/tutorial-review-loop.toml` en macOS/Linux.
Si anulas la ruta de datos o de configuración, guárdalo junto a tu configuración base activa.
El argumento `mcp` es el [punto de entrada stdio documentado de Octofs](https://github.com/Muvon/octofs#quick-start).

```toml
[[roles]]
name = "tutorial-implement"
system = """
Implement the supplied request in the current directory using the available
tools. Read existing files first. Change only slug.py. Never change tests.
Run python3 -m unittest -v test_slug.py and report its actual result.
Do not claim a successful check unless you ran it successfully.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view", "tutorial-fs:text_edit", "tutorial-fs:shell"]

[[roles]]
name = "tutorial-review"
system = """
Review the actual current files against the supplied request. Use view to
read them. You cannot execute tests: distinguish source inspection from
reported test results. Follow the requested output format. For reviews,
return actionable issues, or exactly NO ISSUES. For evaluation, use PASS or FIX.
"""
welcome = ""

[roles.mcp]
server_refs = ["tutorial-fs"]
allowed_tools = ["tutorial-fs:view"]

[[mcp.servers]]
name = "tutorial-fs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS_BIN}}"
args = ["mcp"]
timeout_seconds = 60
tools = ["view", "text_edit", "shell"]
```

### 3. Guardar las comprobaciones de comportamiento

Guarda `test_slug.py` en `review-loop-demo/`. La implementación debe pasar a minúsculas las letras ASCII, sustituir cada secuencia de
caracteres no alfanuméricos ASCII por un guion y quitar los guiones al principio y al final.

```python
import unittest
from slug import slugify

class SlugTests(unittest.TestCase):
    def test_words(self):
        self.assertEqual(slugify("Hello World"), "hello-world")

    def test_punctuation(self):
        self.assertEqual(slugify("  Ship...It!! "), "ship-it")

    def test_empty(self):
        self.assertEqual(slugify(""), "")
        self.assertEqual(slugify(" !!! "), "")

    def test_digits_and_non_ascii(self):
        self.assertEqual(slugify("Release 42"), "release-42")
        self.assertEqual(slugify("café"), "caf")

if __name__ == "__main__":
    unittest.main()
```

### 4. Guardar el grafo acotado

Guarda `review-loop.toml` en `review-loop-demo/`. Cada nodo hoja usa una sesión nueva. Los revisores leen el árbol de trabajo actual
en cada visita, así que un arreglo se ve sin depender de un resumen anterior de la implementación.

```toml
name = "slug-review-loop"
entry = "implement"
max_transitions = 12
max_cost = 3.0

[[steps]]
name = "implement"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Implement and test this request:\n{{input}}"

[[steps]]
name = "reviews"
parallel = true
min_success = 2
max_parallel = 2

[[steps.run]]
name = "correctness"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review correctness against:\n{{input}}"

[[steps.run]]
name = "edge_cases"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = "Read slug.py and test_slug.py. Review boundary cases and unnecessary complexity:\n{{input}}"

[[steps]]
name = "verdict"
role = "tutorial-review"
model = "octohub:auto"
timeout = 300
prompt = """
Evaluate both reviews against the request. If both report NO ISSUES and
neither has an actionable concern, return exactly PASS with no other text.
Otherwise return FIX followed by every valid actionable issue. Never include
a standalone PASS line in a rejection.
Request: {{input}}
Reviews: {{reviews}}
"""

[[steps]]
name = "fix"
role = "tutorial-implement"
model = "octohub:auto"
timeout = 300
prompt = "Apply valid review issues and rerun the tests.\nRequest: {{input}}\nVerdict: {{verdict}}"

[[edges]]
from = "implement"
to = "reviews"

[[edges]]
from = "reviews"
to = "verdict"

[[edges]]
from = "verdict"
to = "$end"
when = { matches = "(?m)^PASS\\s*$" }

[[edges]]
from = "verdict"
to = "fix"

[[edges]]
from = "fix"
to = "reviews"
```

### 5. Validar las rutas e inspeccionar el acceso a herramientas

Las aristas (las rutas entre pasos) que salen de un paso se prueban en el orden del archivo. Gana la primera coincidencia; la arista incondicional final es su respaldo obligatorio.
Sin `when.output`, la coincidencia examina el nodo recién completado, aquí `verdict`.

El `(?m)^PASS\s*$` de la plantilla coincide con una línea `PASS` sola en cualquier parte de la respuesta, incluso en un rechazo más largo.
Distingue mayúsculas y no entiende el sentido del veredicto. Por eso el prompt del evaluador prohíbe una línea `PASS`
en los rechazos. Si indicas `contains` y `matches`, cualquiera de las dos pruebas puede elegir la arista; no se combinan con AND.

Comprueba que el plan muestra modo grafo, entrada `implement`, la salida condicional y el respaldo a `fix`:

```bash
octomind config --validate
octomind workflow review-loop.toml --dry-run
octomind run tutorial-review
```

Mira las herramientas activas. Para `tutorial-fs`, el revisor debe ver solo `view`; después sal de la sesión de inspección:

```text
/mcp full
/exit
```

### 6. Ejecutar el ciclo de implementación y revisión

El contador mide las ejecuciones de nodos de nivel superior, incluidas las visitas repetidas. Una primera pasada correcta cuesta tres
visitas: `implement`, `reviews`, `verdict`. Cada ciclo de arreglo suma tres más. Los revisores en paralelo cuentan como un nodo
del grafo, aunque cada uno hace sus llamadas al modelo. Agotarlo sale con error; no es una revisión aceptada.

Ejecuta desde `review-loop-demo/` para que todos los hijos vean los mismos archivos. El umbral de costo se comprueba tras el trabajo completado,
no como tope estricto de las peticiones en curso:

```bash
printf '%s\n' \
  'Create slug.py exporting slugify(text). Lowercase ASCII letters; replace runs outside a-z and 0-9' \
  'with one hyphen; trim edge hyphens. Use only the standard library. Preserve test_slug.py.' \
  | octomind workflow review-loop.toml --format jsonl > review.jsonl
```

## Comprobar que funciona

Ejecuta las comprobaciones independientes. Espera cuatro pruebas superadas y `OK`; después mira la última respuesta del evaluador. Su comprobación
`PASS` exacta de abajo es más estricta que la regex multilínea de la plantilla del flujo.

```bash
python3 -m unittest -v test_slug.py && python3 - <<'PY'
import json
from pathlib import Path
with Path("review.jsonl").open(encoding="utf-8") as stream:
    events = [json.loads(line) for line in stream]
verdicts = [e["content"] for e in events if e["type"] == "assistant" and e["step"] == "verdict"]
if not verdicts or verdicts[-1].strip() != "PASS":
    raise SystemExit(f"Expected a final PASS verdict, got {verdicts!r}")
if events[-1]["type"] != "cost":
    raise SystemExit("Missing final cost event")
print(f"Accepted after {len(verdicts)} evaluation(s)")
PY
```

## Variaciones

- **Exigir un veredicto de respuesta completa.** Sustituye el patrón de la arista por `\APASS\s*\z`, codificado en una cadena literal de TOML
  como `'\APASS\s*\z'`. Las anclas absolutas de regex de Rust impiden que coincida una línea `PASS` incrustada en otra prosa.
- **Permitir un ciclo de arreglo.** Pon `max_transitions` en `6`: tres nodos de la primera pasada y tres para una corrección.
  El flujo falla si su sexto nodo aún enruta a otro arreglo.
- **Usar las comprobaciones de tu repositorio.** Cambia juntos el rol, la petición y los prompts de revisores, incluidos el alcance de edición
  permitido y el comando de prueba exacto. Mantén el acceso a archivos de los revisores separado de las herramientas del editor.

## Solución de problemas

**El servidor no arranca.** Vuelve a exportar `TUTORIAL_OCTOFS_BIN` en la terminal que lanza el flujo y compruébalo con
`test -x "$TUTORIAL_OCTOFS_BIN"`. El marcador `{{ENV:TUTORIAL_OCTOFS_BIN}}` debe resolverse a una ruta ejecutable no vacía.

**El grafo llega a su límite.** Lee los veredictos guardados y arregla el problema recurrente antes de repetir. Subir el
límite permite más trabajo pero no demuestra progreso. Los archivos escritos antes del fallo siguen en el directorio.

**El grafo acepta un rechazo que contiene PASS.** Usa la variante de regex de respuesta completa e inspecciona el veredicto entero.
La coincidencia es textual; no puede inferir que la prosa de alrededor contradice la línea coincidente.

**El agente dice que las pruebas pasaron pero tu comprobación falla.** Toma el comando de prueba local como el resultado observable. Inspecciona
`slug.py` y la salida de las herramientas; no equipares un veredicto del modelo ni la salida correcta del flujo con la ejecución de las pruebas.

## Ver también

- [Flujos de trabajo](../usage/09-workflows.es.md)
- [Roles](../usage/06-roles.es.md)
- [Herramientas MCP](../usage/07-mcp-tools.es.md)
- [Salida estructurada](../usage/11-structured-output.es.md)
