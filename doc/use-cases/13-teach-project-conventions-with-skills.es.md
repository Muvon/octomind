# Aplicar las convenciones del proyecto sin repetirlas en cada sesión

Empaqueta las convenciones del proyecto como instrucciones permanentes, habilidades reutilizables y comprobaciones ejecutables en cada sesión relevante.

## El problema

Sigues corrigiendo los mismos cambios: los nombres de ayudantes usan el estilo equivocado, el código de dominio importa bibliotecas de transporte
y el agente da por terminada una implementación verosímil. Repetir las reglas en cada prompt cuesta tiempo y aun así
deja huecos. Necesitas instrucciones de proyecto permanentes, una habilidad que se active en el trabajo relevante y una comprobación ejecutable.

## Qué vas a preparar

- [Instrucciones de proyecto `AGENTS.md`](../usage/03-configuration.es.md) cargadas al arrancar la sesión.
- Una [habilidad propiedad de un espacio de nombres con reglas de activación por contenido](../usage/15-skills.es.md).
- Un [tap local](../integration/04-tap-system.es.md) (una carpeta de agentes y habilidades que Octomind carga) con la habilidad
  y su validador, un script que comprueba el resultado.
- [Inspección y conmutación con `/skill`](../reference/02-session-commands.es.md).
- Un [servidor MCP](../usage/07-mcp-tools.es.md) configurado explícitamente para leer archivos y ejecutar comandos.

## Requisitos previos

Usa macOS o Linux, un shell Unix y Python 3.11 o posterior:

```bash
octomind --version
octomind login
python3 --version
```

Instala Octofs con sus [instrucciones de instalación](https://github.com/muvon/octofs#installation).
Comprueba el ejecutable y exporta su ruta para el valor de configuración `{{ENV:TUTORIAL_OCTOFS}}`:

```bash
command -v octofs
octofs --version
export TUTORIAL_OCTOFS="$(command -v octofs)"
```

No hace falta ningún paquete remoto de habilidades. Abajo escribes tú el tap local y su habilidad.

## Pasos

### 1. Crear el proyecto y sus instrucciones permanentes

El ejemplo tiene una función de etiqueta de cliente que conserva por error los espacios alrededor. El límite del proyecto
es simple: `domain.py` contiene funciones puras y los nombres usan snake_case.

```bash
mkdir "$HOME/octomind-conventions-demo"
cd "$HOME/octomind-conventions-demo"
mkdir -p project-tap/agents/conventions/skills/customer-domain
cat > domain.py <<'EOF'
def customer_label(customer_name):
    return customer_name
EOF
cat > AGENTS.md <<'EOF'
Keep domain.py independent of transport, database, and filesystem code.
Preserve the public customer_label(customer_name) function.
Change only domain.py for this exercise. Do not weaken check_conventions.py.
Run python3 check_conventions.py after your final edit and report its result.
EOF
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
```

### 2. Escribir una definición ejecutable de las convenciones

Esta comprobación inspecciona cada nombre de función y parámetro, rechaza importaciones en el módulo de dominio y comprueba el
comportamiento de la etiqueta. Comprueba el archivo resultante, así que una respuesta final bien escrita no puede satisfacerla sola.

La primera ejecución debe fallar porque `customer_label("  Ada  ")` devuelve espacios alrededor.

```bash
cat > check_conventions.py <<'EOF'
import ast
from pathlib import Path
import re
import runpy
import sys

def check():
    tree = ast.parse(Path("domain.py").read_text())
    for node in ast.walk(tree):
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            raise ValueError("domain.py must remain import-free")
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.name):
                raise ValueError("function names must use snake_case")
        if isinstance(node, ast.arg):
            if not re.fullmatch(r"[a-z][a-z0-9_]*", node.arg):
                raise ValueError("parameter names must use snake_case")
    namespace = runpy.run_path("domain.py")
    label = namespace["customer_label"]
    if label("  Ada  ") != "Ada":
        raise ValueError("customer_label must strip surrounding whitespace")
    if label(customer_name="Ada Lovelace") != "Ada Lovelace":
        raise ValueError("customer_label must preserve internal spaces")

try:
    check()
except Exception as error:
    print(f"CONVENTIONS FAIL: {error}")
    sys.exit(1)
print("CONVENTIONS PASS")
EOF
python3 check_conventions.py
```

### 3. Escribir la habilidad y su regla de activación

Guarda `project-tap/agents/conventions/skills/customer-domain/SKILL.md` con el contenido exacto de abajo.
El directorio y el nombre del frontmatter deben coincidir. Tanto `name` como `description` son obligatorios.

La ruta de la habilidad la ata al espacio de nombres `conventions`, que coincide con el nombre del rol local que crearás.
Omite `domains:` en la habilidad del tap. Las dos comprobaciones de una línea de regla se combinan con AND:
`domain.py` debe existir y la nueva petición del usuario debe contener la palabra `customer`. Líneas de regla separadas serían OR.

```markdown
---
name: customer-domain
description: Implement customer domain functions with the project's naming and dependency conventions.
rules:
  - file(domain.py) content(customer)
---
Keep domain.py import-free. Put transport and persistence work outside this module.
Use snake_case for every function name and parameter.
Preserve customer_label(customer_name); strip surrounding whitespace and keep internal spaces.
Read the current implementation before editing it.
Run python3 check_conventions.py after the final edit.
Report the observed result. Do not claim a check passed from reading its source.
```

Comprueba que guardaste un archivo no vacío en la ruta de descubrimiento:

```bash
test -s project-tap/agents/conventions/skills/customer-domain/SKILL.md
```

### 4. Añadir el validador de la habilidad dentro del tap

Guarda el script con el comando de abajo. Los validadores de habilidades reciben `assistant` como primer argumento y el texto
final del asistente por stdin. Este validador consume ese texto y después comprueba el proyecto real.

Cuando sale con un código distinto de cero e imprime un error en stderr (o en stdout, si stderr está vacío), Octomind devuelve ese
texto al agente para que lo arregle. La salida 0 reinicia el contador de fallos de la habilidad. `skill-validation.json` muestra
qué comprobación corrió.

```bash
cat > project-tap/agents/conventions/skills/customer-domain/validate <<'EOF'
#!/usr/bin/env python3
from pathlib import Path
import json
import subprocess
import sys

sys.stdin.read()
run = subprocess.run([sys.executable, "check_conventions.py"], capture_output=True, text=True)
output = run.stdout + run.stderr
Path("skill-validation.json").write_text(
    json.dumps({"exit_code": run.returncode, "output": output}, indent=2)
)
if run.returncode:
    print(output or "The convention check failed without output.", file=sys.stderr)
    sys.exit(1)
EOF
chmod +x project-tap/agents/conventions/skills/customer-domain/validate
printf 'Proposed change.\n' | project-tap/agents/conventions/skills/customer-domain/validate assistant
```

### 5. Habilitar la activación y la validación automáticas

Guarda `.octomind-config/90-conventions.toml`. Esta tabla `[skills]` completa activa ambos mecanismos con un
tiempo de espera de script de 60 segundos y un tope de tres fallos por habilidad. El campo de tiempo de activación está reservado; la regla
de archivo y contenido mostrada se evalúa en el propio proceso.

```toml
auto_capabilities = false

[skills]
auto_activation = true
auto_validation = true
activation_timeout = 3
validation_timeout = 60
max_retries = 3

[[roles]]
name = "conventions"
system = "Follow project instructions and active skills. Make the requested change and verify the result."
welcome = "Convention exercise ready."

[roles.mcp]
server_refs = ["octofs"]
allowed_tools = ["octofs:shell", "octofs:view"]

[[mcp.servers]]
name = "octofs"
type = "stdio"
command = "{{ENV:TUTORIAL_OCTOFS}}"
args = ["mcp"]
timeout_seconds = 300
tools = []
```

Registra `project-tap` como tap local con el nombre `tutorial/conventions`. Octomind ejecuta hoy validadores solo para las
habilidades de los taps. El mismo script bajo `.agents/skills` no se ejecutaría.

```bash
octomind tap tutorial/conventions ./project-tap
octomind config --validate
octomind run conventions
```

### 6. Comprobar la activación automática y hacer la reparación

Envía la petición como un solo mensaje. La activación automática necesita al menos ocho caracteres que no sean espacios, y esta
regla necesita la palabra `customer`. Cuando la habilidad se activa, sus instrucciones se añaden al contexto del modelo.

Tras la respuesta, `/skill` debe mostrar `customer-domain` como activa. Busca la salida de la herramienta de la comprobación de convenciones
y luego inspecciona el resultado guardado del validador en «Comprobar que funciona».

```text
/mcp full
Fix the customer label function so it strips surrounding whitespace and preserves internal spaces.
/skill
/exit
```

### 7. Comprobar la activación manual en una sesión nueva

Arranca de nuevo el rol. Las instrucciones `AGENTS.md` del proyecto se cargan con independencia de la activación de habilidades.

```bash
octomind run conventions
```

Antes de enviar una tarea, activa la habilidad exacta y después lístala. La activación manual no evalúa las reglas. En la sesión `conventions`, usa el nombre sin prefijo para activar la habilidad con su validador.
Escribir de nuevo la misma conmutación la desactiva. Listar con `/skill` no conmuta nada.

```text
/skill customer-domain
/skill
Explain the active naming and dependency rules, then run python3 check_conventions.py without editing files.
/exit
```

## Comprobar que funciona

Ejecuta la comprobación independiente e inspecciona el registro que escribió el validador. Espera `CONVENTIONS PASS` y
un `exit_code` guardado de `0`. La entrada activa en `/skill` demuestra la carga; el archivo JSON, que el script corrió.

```bash
python3 check_conventions.py
python3 -c 'import json; r=json.load(open("skill-validation.json")); print(r["exit_code"]); print(r["output"])'
```

## Variaciones

- Para habilidades solo de instrucciones, usa `.agents/skills/customer-domain/SKILL.md` y omite el validador. Las habilidades de proyecto
  admiten activación automática con `domains: conventions` en su frontmatter; la búsqueda automática de validadores
  sigue requiriendo un tap.
- Precarga la habilidad registrada con `OCTOMIND_SKILLS=customer-domain octomind run conventions`. Salta las reglas
  de activación y usa nombres de habilidades exactos separados por comas.
- Sustituye la comprobación de contenido por `content(review)` para activar en peticiones de revisión, o añade una segunda línea de regla para
  otro disparador. Mantén la habilidad del tap bajo el espacio de nombres del rol (la etiqueta antes de cualquier `:`).

## Solución de problemas

**La habilidad aparece listada pero nunca se activa.** Comprueba su directorio propietario, la regla y que el directorio y el nombre del frontmatter coincidan.
Reinicia tras añadirla. La activación automática se salta los mensajes con menos de ocho caracteres que no sean espacios,
como «ok».

**El validador nunca corre.** Deja `validate` dentro del tap registrado, activa `auto_validation` y haz el script
ejecutable. `/loglevel debug` muestra errores de arranque y tiempos agotados; esos errores no generan por sí solos avisos de reparación.

**El agente deja de recibir correcciones.** Tras tres fallos registrados, el validador de este ejemplo deja de
reintentar. Arregla el problema de fondo y empieza una sesión nueva. Una salida distinta de cero sin salida capturada no produce aviso.

**Se carga un cuerpo de habilidad distinto.** Los taps ganan a los directorios de habilidades de proyecto y globales por el nombre del frontmatter. Usa un nombre
de habilidad único e idéntico a su directorio. Los metadatos `allowed-tools` no concederían permisos MCP.

## Ver también

- [Configuración e instrucciones del proyecto](../usage/03-configuration.es.md)
- [Habilidades](../usage/15-skills.es.md)
- [Sistema de taps](../integration/04-tap-system.es.md)
- [Comandos de sesión](../reference/02-session-commands.es.md)
- [Herramientas MCP](../usage/07-mcp-tools.es.md)
