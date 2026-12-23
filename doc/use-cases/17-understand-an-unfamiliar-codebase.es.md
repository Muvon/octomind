# Construir un mapa con fuentes de un código desconocido

Construye un mapa de un código desconocido respaldado por las fuentes, desde los puntos de entrada y la propiedad del estado hasta las pruebas y una ruta de ejecución.

## El problema

Te unes a un equipo con un repositorio heredado y tienes que hacer un cambio antes de entender cómo encaja. El
README describe el producto, pero no dice por dónde entran las peticiones, qué código posee el estado ni qué pruebas
importan. Usa una conversación persistente para pasar del árbol de archivos a una ruta de ejecución concreta, separando la
evidencia del código de las conjeturas.

## Qué vas a preparar

- [Instrucciones de proyecto y variables de plantilla](../usage/03-configuration.es.md) en `AGENTS.md`.
- [Inspección de variables](../reference/01-cli-reference.es.md) con `octomind vars`.
- [Un rol propio](../usage/06-roles.es.md) con una [herramienta local de lectura de archivos](../usage/17-local-tools.es.md).
- [Inspección de contexto y modelo](../reference/02-session-commands.es.md) con `/context` y `/info`.
- [Una sesión con nombre](../usage/05-sessions.es.md) que puedes reanudar durante la incorporación.

## Requisitos previos

Usa Bash en macOS o Linux desde la raíz del repositorio que quieres entender. El repositorio debe tener ya
archivos fuente seguidos por Git y un `README.md`. Comprueba tus herramientas y tu inicio de sesión:

```bash
octomind --version
octomind login
git --version
bash --version
command -v cat chmod
```

Confirma el checkout y el README antes de empezar. `git ls-files` debe imprimir rutas fuente:

```bash
git status --short
git ls-files
test -s README.md
```

Necesitas permiso para enviar el contenido de este repositorio al proveedor configurado. Para una configuración local, usa
antes [Mantener el código privado en sesiones con modelos locales](18-private-code-with-local-models.es.md). El recorrido siguiente usa
tu configuración y credenciales de Octomind.

## Pasos

### 1. Inspeccionar el contexto que puede recoger Octomind

Ejecuta los comandos de variables en la raíz del repositorio. `{{README}}` viene del `README.md` del directorio de trabajo.
`{{GIT_TREE}}` se construye con la lista de archivos seguidos por Git; no incluye archivos sin seguimiento ni su contenido.

La vista expandida debe contener el texto de tu README y rutas seguidas reconocibles. Arregla un directorio equivocado o un
README vacío antes de continuar.

```bash
octomind vars
octomind vars --expand
```

### 2. Guardar las instrucciones de incorporación

Guarda este bloque en `<repository-root>/AGENTS.md`. Si el archivo ya existe, añade el bloque en tu editor conservando
las instrucciones del equipo. Guárdalo antes de abrir la sesión nueva.

Octomind carga `AGENTS.md` como mensaje de instrucciones al arrancar la sesión y expande sus variables. Poner el objetivo y las
reglas de evidencia aquí evita repetirlos en cada pregunta. Estas instrucciones guían al modelo; no imponen un límite de
permisos sobre el sistema de archivos.

```markdown
Onboarding instructions:

Explain this repository to a developer who has not worked on it before.
Do not edit files or run builds, tests, migrations, or deployment commands.
Use read_project_file to inspect tracked text files when you need source evidence.
Cite the path and line number for implementation claims.
Separate README claims, source observations, and unverified behavior.
If you cannot establish a fact, say what file or runtime check would settle it.
Explain unfamiliar project terms when you first use them.

Tracked project files:
{{GIT_TREE}}

Project overview:
{{README}}
```

### 3. Dar al rol una forma de leer el código

Crea `<repository-root>/.agents/tools/read_project_file`. Este envoltorio comprueba que una ruta esté seguida antes de leerla
y añade números de línea para las citas. Su único argumento es una ruta relativa a la raíz del proyecto.

Resérvala para texto fuente. Un archivo generado enorme o un binario no son contexto útil de incorporación. El envoltorio es un
lector cómodo, no un sandbox de seguridad; los symlinks seguidos pueden apuntar fuera.

```bash
mkdir -p .agents/tools
cat > .agents/tools/read_project_file <<'EOF'
#!/usr/bin/env bash
# @description Read a tracked text file with line numbers to support repository explanations.
# @param *path string Path of a tracked text file relative to the repository root.

set -euo pipefail
path="${OCTOMIND_PARAM_PATH:?path is required}"
git ls-files --error-unmatch -- "$path" >/dev/null
cat -n "$OCTOMIND_WORKDIR/$path"
EOF
chmod +x .agents/tools/read_project_file
```

### 4. Guardar un rol para explicaciones con evidencia

Localiza el directorio de configuración activo. Este comando cubre tanto el directorio de datos predeterminado como un
`OCTOMIND_CONFIG_PATH` explícito. Ejecútalo en el shell que usarás para el resto de comandos:

```bash
tutorial_config_file="${OCTOMIND_CONFIG_PATH:-${OCTOMIND_DATA_DIR:-$HOME/.local/share/octomind}/config/config.toml}"
tutorial_config_dir="$(dirname "$tutorial_config_file")"
printf '%s\n' "$tutorial_config_dir/onboarding.toml"
```

Guarda la siguiente declaración de rol completa en la ruta `onboarding.toml` impresa. Usa un archivo nuevo; si ya tienes
uno con ese nombre, elige otro nombre `.toml` sin usar en el mismo directorio. Octomind fusiona estos archivos con la
configuración principal. La referencia `core` usa un servidor integrado y mantiene activa la ruta de listado de herramientas MCP para el descubrimiento.

```toml
[[roles]]
name = "onboarding"
system = """
Help a new teammate understand the current repository.
Read source before explaining implementation details.
Use short explanations and cite file paths with line numbers.
Follow the project onboarding instructions.
"""
welcome = "Ask about one execution path. Working directory: {{CWD}}"

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 5. Abrir una sesión con nombre e inspeccionar su contexto inicial

Valida la configuración fusionada y arranca la sesión. Usa un nombre nuevo en tu primer recorrido:

```bash
octomind config --validate
octomind run onboarding --name legacy-map
```

### 6. Comprobar qué recibió de verdad el agente

Escribe cada comando por separado. `/info` identifica el rol `onboarding`, el modelo y el nombre de sesión. `/context user` debe
contener las instrucciones expandidas, con el README y el árbol seguido. `/mcp full` debe contener
`read_project_file` con un argumento de cadena `path` obligatorio.

La vista de contexto inspecciona los mensajes guardados. No lee archivos nuevos solo porque pidas ver el contexto.

```text
/info
/context user
/mcp full
```

### 7. Pedir el mapa de repositorio útil más pequeño

Empieza por orientarte en vez de pedir al agente que explique cada archivo. Envía este mensaje y espera la respuesta.
Quieres tres rutas para inspeccionar a continuación, con una distinción clara entre lo que dice el README y lo que demuestra el código.

```text
I am new to this repository. From the README and tracked tree, explain its purpose in five sentences.
Then identify three files worth reading first and explain why. Label filename-based guesses as guesses.
Use read_project_file to inspect the most likely entry point before describing how execution begins.
```

### 8. Seguir una ruta de ejecución y cuestionar la explicación

Envía estas preguntas de una en una esperando cada respuesta. La primera acota el alcance; la segunda comprueba una rama
que las visiones generales suelen omitir; la tercera conecta la explicación con las pruebas.

El repositorio determina las respuestas. No aceptes nombres de archivo inventados ni que las pruebas pasaron cuando esta sesión
solo ha leído su código.

```text
Choose one common operation shown by the entry point. Read its implementation and follow it to its result.
Explain the callers, state changes, and return value. Cite path:line for every link in the chain.
What happens when that operation receives invalid input? Read the relevant branch before answering.
Which tracked tests cover this operation? Read their assertions and distinguish coverage from a passing test run.
```

### 9. Guardar el punto de parada y reanudarlo

Pide un traspaso compacto en la conversación y sal. Espera el traspaso antes de escribir `/exit`:

```text
Summarize the execution path we established, the source files we read, and three unresolved questions.
Suggest the next file to read. Do not modify files or execute tests.
/exit
```

Reanuda desde la misma raíz del repositorio. Omitir el rol al reanudar conserva el guardado de la sesión:

```bash
octomind run --resume legacy-map
```

## Comprobar que funciona

En la sesión reanudada, inspecciona su identidad y los resultados de herramientas registrados:

```text
/info
/context tool
```

Busca la sesión `legacy-map`, el rol `onboarding` y los resultados de lectura de archivos de la conversación anterior. Haz una pregunta
de seguimiento sobre la ruta elegida; el traspaso debe seguir disponible en la conversación. Comprueba una línea citada
contra el archivo real en tu editor antes de usar la explicación para hacer un cambio.

## Variaciones

- **Otro subsistema.** Arranca `octomind run onboarding --name billing-map` y céntrate en otra operación. Un nombre
  ya usado reanuda esa conversación en vez de empezar una en blanco.
- **Contexto de arranque más corto.** Deja el README en `AGENTS.md` y quita `{{GIT_TREE}}` cuando el árbol seguido sea demasiado
  grande. Aporta un conjunto pequeño de rutas relevantes en tu primera pregunta.
- **Volver al trabajo reciente.** Usa `octomind run --resume-recent` desde el mismo directorio de trabajo, o
  `octomind run --resume` sin más para el selector interactivo.

## Solución de problemas

**El árbol está vacío o falta un archivo.** `{{GIT_TREE}}` usa `git ls-files`. Comprueba que estés en el checkout correcto
y que el archivo esté seguido. Un archivo sin seguimiento hay que aportarlo aparte; el lector exige además rutas seguidas.

**Las instrucciones nuevas no aparecen.** Guarda `AGENTS.md` en la raíz del directorio de trabajo de la sesión y empieza una
sesión con nombre nueva. No supongas que editar el archivo reescribe una conversación existente. Usa `/context user` para verificar el texto cargado.

**El agente no puede leer el código.** Mira `/mcp full`, comprueba el bit ejecutable del envoltorio y confirma que el rol
`onboarding` sigue referenciando el servidor `core`. Que falte la llamada de herramienta es distinto de una llamada que falló porque
la ruta pedida no está seguida.

**La explicación suena segura pero no tiene evidencia.** Pide al agente que lea el archivo citado y cite las líneas
relevantes. Un README describe el comportamiento previsto y el cuerpo de una prueba describe una aserción; ninguno demuestra un resultado
actual en ejecución. Deja las conclusiones sin respaldo en las preguntas abiertas del traspaso.

## Ver también

- [Configuración](../usage/03-configuration.es.md)
- [Referencia de la CLI](../reference/01-cli-reference.es.md)
- [Roles](../usage/06-roles.es.md)
- [Herramientas locales](../usage/17-local-tools.es.md)
- [Comandos de sesión](../reference/02-session-commands.es.md)
- [Sesiones](../usage/05-sessions.es.md)
