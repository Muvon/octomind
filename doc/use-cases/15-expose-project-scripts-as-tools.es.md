# Dejar que el agente ejecute bien las comprobaciones de tu proyecto

Expón los scripts del proyecto como herramientas locales tipadas para que los agentes de código usen las compilaciones, pruebas y publicaciones correctas.

## El problema

Tu equipo ya tiene scripts de compilación, pruebas y publicación, pero una sesión de agente nueva no conoce sus nombres ni
argumentos. Sigues explicando los mismos comandos y el agente a veces los sustituye por un comando de pruebas genérico que
se salta las comprobaciones del proyecto. Da a tu script una descripción descubrible y argumentos tipados para que el agente pueda llamarlo
directamente.

## Qué vas a preparar

- [Herramientas locales](../usage/17-local-tools.es.md) descubiertas en `.agents/tools/` de tu directorio de trabajo.
- [Descripciones y esquemas de argumentos](../usage/17-local-tools.es.md) generados desde las cabeceras de los scripts.
- [Inspección MCP](../reference/02-session-commands.es.md) con `/mcp list` y `/mcp full`.
- [Sesiones por tubería](../usage/05-sessions.es.md) para repetir la misma comprobación desde tu terminal.

## Requisitos previos

Usa macOS o Linux con Bash y las utilidades habituales de línea de comandos. Comprueba el binario y el shell:

```bash
octomind --version
bash --version
command -v mkdir cat chmod test printf
```

Inicia sesión en el hub de Octomind, el servicio de modelos que usa la configuración predeterminada. Si no tienes la sesión iniciada, este comando
arranca un inicio de sesión en el navegador; si no, informa de que ya la tienes:

```bash
octomind login
```

Usarás el agente predeterminado `assistant` del tap integrado y tu modelo configurado. Comprueba la configuración antes de crear archivos:

```bash
octomind config --validate
```

Busca `Configuration is valid.` El script de ejemplo no necesita servidor MCP externo ni gestor de paquetes.

## Pasos

### 1. Crear un proyecto pequeño con un script de comprobación real

Ejecuta estos comandos en Bash desde un directorio donde guardes experimentos. Usa un directorio nuevo para que el ejemplo no pueda
sobrescribir los scripts de un proyecto existente. La comprobación verificará que el README del proyecto exista y tenga contenido.

```bash
mkdir octomind-tools-lab
cd octomind-tools-lab
mkdir -p scripts .agents/tools
printf '%s\n' '# Tools lab' 'A project with a bespoke documentation check.' > README.md
cat > scripts/check.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail

suite="${1:?suite is required}"
verbose="${2:-false}"

if [[ "$suite" != "docs" ]]; then
  printf 'Unsupported suite: %s; choose docs\n' "$suite" >&2
  exit 2
fi

if [[ ! -s README.md ]]; then
  printf 'README.md is missing or empty\n' >&2
  exit 1
fi

if [[ "$verbose" == "true" ]]; then
  printf 'Checked README.md from the project root\n'
fi
printf 'PASS: docs\n'
EOF
bash scripts/check.sh docs true
```

### 2. Envolver el script como herramienta local

Guarda el siguiente envoltorio en `octomind-tools-lab/.agents/tools/project_check`. Su nombre de archivo pasa a ser el de la herramienta.
Usa letras, dígitos, guiones bajos o guiones; no añadas extensión `.sh` al nombre del archivo.

El bloque de comentarios contiguo aporta el esquema. `*suite` hace obligatorio el argumento de cadena. `verbose` es un booleano
opcional. El script sigue comprobando sus entradas; un esquema no sustituye la validación del script.

```bash
cat > .agents/tools/project_check <<'EOF'
#!/usr/bin/env bash
# @description Run the project's documentation checks. Use suite docs; report the real exit result.
# @param *suite string Check suite to run. The supported value is docs.
# @param verbose boolean Include the names of checked files. Defaults to false.

set -euo pipefail
: "${OCTOMIND_PARAM_SUITE:?suite is required}"

exec bash scripts/check.sh \
  "$OCTOMIND_PARAM_SUITE" \
  "${OCTOMIND_PARAM_VERBOSE:-false}"
EOF
chmod +x .agents/tools/project_check
```

### 3. Comprobar el envoltorio antes de pedir a un modelo que lo use

Octomind ejecuta el envoltorio con el directorio de trabajo de la sesión como directorio actual. Los argumentos llegan como objeto
JSON por stdin y como variables de entorno `OCTOMIND_PARAM_<UPPERCASE_NAME>`. Este envoltorio usa la forma de entorno.

Un stdout correcto es el resultado de la herramienta. Una salida distinta de cero produce un resultado de error; stderr se incluye con una
marca `[stderr]`. En esta comprobación directa en el shell, espera dos líneas: `Checked README.md from the project root` y
`PASS: docs`.

```bash
OCTOMIND_PARAM_SUITE=docs OCTOMIND_PARAM_VERBOSE=true ./.agents/tools/project_check
```

### 4. Inspeccionar la herramienta descubierta

Arranca la sesión desde `octomind-tools-lab`, donde está `.agents/tools/`. Un script en otro directorio de trabajo
no se convierte en herramienta de esta sesión.

```bash
octomind run assistant
```

### 5. Leer el esquema y llamar a la comprobación

Escribe las entradas siguientes por separado en el prompt de Octomind. `/mcp list` debe incluir `project_check` bajo `local`.
`/mcp full` debe mostrar su descripción, la cadena obligatoria `suite` y el booleano opcional `verbose`.

La última entrada es tu petición al modelo. Su redacción puede variar; la salida correcta del script es `PASS: docs`.
Comprueba la actividad real de la herramienta antes de aceptar el resumen del agente.

```text
/mcp list
/mcp full
Call project_check with suite "docs" and verbose true. Report its output and whether it succeeded.
```

### 6. Confirmar que los fallos del script llegan al agente

Pide una batería no admitida. Tu envoltorio lo reenvía al script, que escribe `Unsupported suite: missing; choose
docs` en stderr y sale con estado 2. El agente debe informar de una comprobación fallida, no afirmar que la documentación pasó.

Termina con `/exit` para volver al shell tras la respuesta.

```text
Call project_check with suite "missing". Do not change any files; report the tool's error.
/exit
```

### 7. Repetir la llamada correcta sin sesión interactiva

Pasa el prompt por stdin. El argumento posicional de `run` es el rol, no el mensaje. Esta invocación usa el
mismo directorio de trabajo y descubre el mismo envoltorio.

```bash
printf '%s\n' 'Call project_check with suite "docs" and verbose true. Report the result.' | \
  octomind run assistant --format plain
```

## Comprobar que funciona

Inicia otra sesión en `octomind-tools-lab`:

```bash
octomind run assistant
```

Inspecciona el esquema y pide una llamada:

```text
/mcp full
Call project_check with suite "docs" and verbose false.
```

Busca `project_check`, sus dos parámetros y un resultado de herramienta correcto que contenga `PASS: docs`. Una frase que afirme
éxito sin llamada de herramienta no verifica el descubrimiento ni la ejecución.

## Variaciones

- **Script de pruebas existente.** Sustituye la invocación `exec bash scripts/check.sh` del envoltorio por el script documentado de tu equipo
  y sus argumentos admitidos. Mantén entrecomillados los valores y conserva el estado de salida del script.
- **Script de compilación o despliegue.** Crea un envoltorio ejecutable aparte con nombre y descripción distintos. Si tu
  script de despliegue tiene un modo de simulación documentado, expón ese modo explícitamente antes de activar despliegues reales.
- **Argumentos estructurados.** Usa los tipos de cabecera `array` u `object` y analiza el JSON de stdin en tu script. Los valores complejos
  son también cadenas JSON en sus variables de entorno.
- **Automatización.** Usa el comando por tubería del paso 7 en un trabajo que ya tenga credenciales de Octomind y el checkout
  del proyecto. Elige `--format jsonl` cuando el consumidor necesite eventos de sesión estructurados.

## Solución de problemas

**Falta la herramienta en `/mcp list`.** Comprueba el directorio de trabajo de la sesión, el bit ejecutable y el nombre del archivo.
La cabecera necesita un `@description` no vacío. Mantén juntas todas las etiquetas de cabecera antes de la primera línea en blanco tras el inicio de la cabecera
o de la primera sentencia ejecutable. Solo se analizan las primeras 80 líneas. El agente predeterminado `assistant` tiene servidores MCP;
un rol propio sin servidores MCP no recibe herramientas locales.

**El script ve un argumento vacío.** Usa `OCTOMIND_PARAM_SUITE`, no `SUITE`. Los parámetros opcionales pueden faltar, así que
da sus valores predeterminados en el envoltorio. Conserva la comprobación del argumento obligatorio aunque la cabecera marque `suite` como requerido.

**El envoltorio funciona a mano pero no encuentra archivos del proyecto en la sesión.** Las rutas relativas se resuelven desde el directorio
de trabajo de la sesión, no desde `.agents/tools/`. Arranca Octomind en la raíz del proyecto o usa la variable de entorno
`OCTOMIND_WORKDIR` dentro de tu envoltorio.

**Un script largo agota el tiempo.** La ejecución de herramientas locales tiene un límite de 300 segundos. Divide la operación en comprobaciones acotadas o
usa tu sistema de trabajos para lo largo. Un comentario `timeout` en la cabecera del script no configura este límite.

## Ver también

- [Herramientas locales](../usage/17-local-tools.es.md)
- [Herramientas MCP](../usage/07-mcp-tools.es.md)
- [Comandos de sesión](../reference/02-session-commands.es.md)
- [Sesiones](../usage/05-sessions.es.md)
