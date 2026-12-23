# Herramientas locales: convierte scripts del proyecto en herramientas MCP

Usa las herramientas locales para exponer scripts del proyecto como acciones MCP sin añadir configuración de servidores MCP, con sus cabeceras,
entradas y salidas. Esta guía cubre además el descubrimiento y el manejo de fallos.

## Inicio rápido

```bash
mkdir -p .agents/tools
cat > .agents/tools/echo <<'EOF'
#!/usr/bin/env bash
# @description Echo a message back, optionally uppercased.
# @param *message string The text to echo
# @param uppercase boolean Uppercase the output

set -euo pipefail
: "${OCTOMIND_PARAM_MESSAGE:?message is required}"

if [[ "${OCTOMIND_PARAM_UPPERCASE:-false}" == "true" ]]; then
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE" | tr '[:lower:]' '[:upper:]'
else
  printf '%s\n' "$OCTOMIND_PARAM_MESSAGE"
fi
EOF
chmod +x .agents/tools/echo

octomind run developer
```

En la sesión, el modelo ve ahora `echo` bajo el servidor `local`. Ejecuta `/mcp list` (o `/mcp full` para los esquemas
de parámetros) para confirmar que se descubrió:

```text
/mcp full
Call the echo tool with message "hello" and uppercase true.
```

Los argumentos de la herramienta `echo` son:

```json
{"message":"hello","uppercase":true}
```

Su resultado correcto es `HELLO`. Para probar el script directamente sin modelo:

```bash
printf '%s' '{"message":"hello","uppercase":true}' | \
  OCTOMIND_PARAM_MESSAGE=hello OCTOMIND_PARAM_UPPERCASE=true .agents/tools/echo
```

## Contrato del archivo

| Aspecto | Regla |
|---|---|
| **Ruta** | `<workdir>/.agents/tools/<tool-name>` (sin extensión) |
| **Nombre de herramienta** | El nombre del archivo. Debe coincidir con `[A-Za-z0-9_-]+`. Los que empiezan por `-` o `.` también se omiten, igual que cualquier otro carácter no válido (p. ej. una extensión con `.`). |
| **Ejecutable** | En Unix debe tener `chmod +x`; los no ejecutables se omiten (se registra en debug). En plataformas no Unix (p. ej. Windows) se salta la comprobación del bit ejecutable: cualquier archivo existente se trata como ejecutable y el sistema decide si puede correr. |
| **Shebang** | La línea 1 puede ser un shebang `#!...`. Se omite al analizar la cabecera. Usa un shebang de intérprete en scripts de texto de Unix; el lanzamiento directo en Windows no aporta adaptador de Bash o shebang. |
| **Cabecera** | Bloque de comentarios inicial. Se reconocen los prefijos `#`, `//`, `--`. El análisis se detiene en el código, en la primera línea en blanco tras empezar los comentarios o tras 80 líneas. |

Usa un lenguaje con un prefijo de comentario admitido y un intérprete instalado. Los ejemplos de abajo usan Bash, Python y
Node; la ejecución directa depende de tu plataforma.

## Esquema de la cabecera

```bash
#!/usr/bin/env bash
# @description Short summary the model sees in the tool list. Continuation
# lines without an @ tag continue the tag above them, @description or
# @param — keep multi-line descriptions readable.
# @param *target string Path to operate on
# @param force boolean Overwrite if the destination exists
# @param count integer Number of iterations
```

### Etiquetas

| Etiqueta | Obligatoria | Notas |
|---|---|---|
| `@description` (o `@desc`) | sí | Texto libre. Las líneas de continuación (sin `@` inicial) se le añaden. |
| `@param NAME TYPE DESC` (o `@arg`) | repetible | Declara un parámetro. Ver abajo. Las líneas de continuación (sin `@` inicial) se añaden a su descripción. |

Las etiquetas desconocidas se ignoran con un registro de depuración para que el formato pueda crecer sin romper herramientas existentes.

### Sintaxis de parámetros

```text
@param [*]NAME TYPE DESCRIPTION...
```

- **Obligatorio**: antepón `*` al nombre (p. ej. `*target`). Refleja cómo octomind muestra los parámetros obligatorios en la salida de `/mcp full`.
  El `*` debe ir pegado al nombre: `*target`, no `* target`.
- **Opcional**: sin prefijo. Es lo predeterminado.
- **TYPE**: uno de `string`, `number`, `integer`, `boolean`, `array`, `object`. Los alias comunes (`str`→string,
  `int`→integer, `num`/`float`→number, `bool`→boolean, `list`→array, `obj`/`map`→object) se normalizan. Un tipo omitido o
  desconocido recurre a `string`.
- **DESCRIPTION**: todo lo que sigue al tipo, unido con espacios simples. Aparece en la documentación de parámetros de la herramienta.

Un `*` suelto sin nombre (p. ej. `@param * string ...`) o una línea `@param` vacía se omiten en silencio (se registra en debug).
Si un parámetro parece desaparecer, comprueba que el nombre esté bien formado.

Ejemplo con todas las variantes:

```bash
# @param *target string  Required path argument
# @param force boolean   Optional flag (no * prefix)
# @param count integer   Optional, default behavior left to the script
# @param tags array      Optional list, JSON-encoded on stdin
```

### Generación del esquema

La cabecera se convierte en una definición estándar de herramienta JSON-Schema:

```json
{
  "name": "echo",
  "description": "Echo a message back, optionally uppercased.",
  "parameters": {
    "type": "object",
    "properties": {
      "message":   {"type": "string",  "description": "The text to echo"},
      "uppercase": {"type": "boolean", "description": "Uppercase the output"}
    },
    "required": ["message"]
  }
}
```

El esquema dice al modelo qué valores enviar. El ejecutor local no valida campos obligatorios ni tipos antes de
lanzar el script: valida las entradas dentro del propio script. Los parámetros opcionales no tienen valores predeterminados generados; los arrays no tienen
esquema de elementos y los objetos no tienen esquema anidado en este formato de cabecera.

## Convención de llamada

Cuando el modelo invoca la herramienta, octomind lanza el script con:

| Canal | Contiene |
|---|---|
| **stdin** | Objeto JSON con todos los parámetros (`{"message":"hi","uppercase":true}`). Una escritura y después EOF. |
| **env `OCTOMIND_PARAM_<UPPER>`** | Cada parámetro como variable de entorno. Cadenas, números y booleanos en su forma de texto natural; arrays y objetos como JSON; `null` como cadena vacía. Solo se asignan las claves aportadas. |
| **env `OCTOMIND_TOOL_NAME`** | El nombre de la herramienta, por si un binario gestiona varias. |
| **env `OCTOMIND_WORKDIR`** | El directorio de trabajo de la sesión (también el `cwd`). |
| **stdout** | Contenido del resultado que ve el modelo. |
| **stderr** | El stderr con contenido se añade al resultado bajo una marca `[stderr]`, incluso en una ejecución correcta (salida 0). Usa stderr solo para lo que quieras que vea el modelo; no viertas ahí mensajes de progreso. |
| **código de salida** | Distinto de cero → error de herramienta. El mensaje es `local tool '<name>' exited with status <code>`, seguido (si no está vacío) de un bloque `[stderr]` y otro `[stdout]`. |

Elige el estilo de entrada que encaje con el lenguaje. Los scripts de Bash suelen leer variables de entorno; los de Python, el JSON de stdin.
La carga JSON y las variables de parámetros aportadas llegan en cada llamada. El hijo hereda además el entorno padre,
así que evita exportar `OCTOMIND_PARAM_*` globalmente. No se pasan argumentos posicionales.

### Ejemplo en Bash (con variables de entorno)

Guarda esto como `.agents/tools/greet` y hazlo ejecutable, como en el inicio rápido.

```bash
#!/usr/bin/env bash
# @description Greet someone politely.
# @param *who string Person to greet
# @param shout boolean Yell the greeting
set -euo pipefail
greeting="Hello, ${OCTOMIND_PARAM_WHO}"
if [[ "${OCTOMIND_PARAM_SHOUT:-false}" == "true" ]]; then
  greeting="$(printf '%s' "$greeting" | tr '[:lower:]' '[:upper:]')!"
fi
printf '%s\n' "$greeting"
```

### Ejemplo en Python (JSON por stdin)

Guarda esto como `.agents/tools/sum-values`:

```python
#!/usr/bin/env python3
# @description Sum a list of integers.
# @param *values array JSON list of integers, e.g. [1,2,3]
import json
import sys
params = json.load(sys.stdin)
values = params.get("values")
if not isinstance(values, list) or any(type(value) is not int for value in values):
    print("values must be a list of integers", file=sys.stderr)
    sys.exit(1)
print(sum(values))
```

Por ejemplo, tras guardarlo:

```bash
chmod +x .agents/tools/sum-values
printf '%s' '{"values":[1,2,3]}' | .agents/tools/sum-values
```

El resultado es `6`.

### Ejemplo en Node

Guarda esto como `.agents/tools/capitalize` y hazlo ejecutable:

```javascript
#!/usr/bin/env node
// @description Capitalize a string.
// @param *text string Input text
let buf = '';
process.stdin.on('data', d => buf += d);
process.stdin.on('end', () => {
  const { text } = JSON.parse(buf || '{}');
  if (typeof text !== 'string') {
    console.error('text must be a string');
    process.exitCode = 1;
    return;
  }
  console.log(text.toUpperCase());
});
```

```bash
chmod +x .agents/tools/greet .agents/tools/capitalize
printf '%s' '{"text":"hello"}' | .agents/tools/capitalize
```

## Descubrimiento y ciclo de vida

- **Cuándo**: cada vez que Octomind reconstruye la lista de funciones disponibles, y de nuevo al enrutar o ejecutar una herramienta local.
  El descubrimiento es un `read_dir` más el análisis de cabeceras; no hay caché.
- **Dónde**: el **directorio de trabajo actual de la sesión**. Si la herramienta de workdir cambia de directorio a mitad de sesión, la
  lista de herramientas del siguiente turno refleja la nueva ubicación.
- **Siempre activas**: se añaden automáticamente a la lista de herramientas de todos los roles. No hay entrada `[[mcp.servers]]` que añadir ni
  filtro `allowed_tools`: las herramientas locales son independientes del rol a propósito (la misma forma que `OCTOMIND_SKILLS`, pero guiada por
  la presencia de archivos en vez del entorno).
- **Choques de nombres**: si una herramienta local se llama como una de un servidor del rol, el arranque de la sesión falla
  con `Duplicate tool names` y nombra ambos orígenes; renombra el script. Si el nombre coincide con una herramienta añadida durante la
  sesión, gana la añadida. No puedes secuestrar `shell` por accidente llamando `shell` a un script.
- **Recarga en caliente**: edita y guarda; la ejecución relee el script y la siguiente reconstrucción de la lista de funciones anuncia el
  esquema actualizado. No hace falta reiniciar la sesión.

## Errores y casos límite

| Síntoma | Causa | Arreglo |
|---|---|---|
| La herramienta no aparece bajo el servidor `local` en `/mcp` | No es ejecutable (Unix) | `chmod +x .agents/tools/<name>` |
| La herramienta no aparece bajo el servidor `local` en `/mcp` | A la cabecera le falta `@description` | Añade la línea; el registro de depuración muestra `parse … failed: missing @description` |
| La herramienta no aparece bajo el servidor `local` en `/mcp` | El nombre tiene `.` (p. ej. `mytool.sh`) o empieza por `-`/`.` | Quita la extensión y la puntuación inicial: `mytool` |
| La salida tiene caracteres de sustitución | El stdout binario o no UTF-8 se decodifica con pérdidas | Devuelve texto UTF-8; el JSON es opcional |
| La herramienta agota el tiempo | Límite de espera de salida de 300 segundos tras entregar stdin; no configurable en herramientas locales | Haz el script más rápido o divídelo en varias llamadas |
| Los valores de parámetros parecen erróneos | El script supuso presencia o tipo sin validar | Marca los campos obligatorios en el esquema y valida las entradas en el script |

El temporizador de 300 segundos cubre la espera de salida, no los reintentos de lanzamiento ni las escrituras en stdin. Al agotarse o cancelarse, el proceso
hijo directo se termina al liberar su manejador (drop); no se garantiza limpiar el árbol de procesos descendientes. Mantén los scripts acotados y lee stdin cuando
aceptes cargas JSON grandes.

Para ver por qué se omitieron archivos concretos en el descubrimiento, sube el nivel de registro con `log_level = "debug"` en la configuración, el
comando de sesión `/loglevel debug` o la configuración de rastreo. `--log-level` pertenece a `octomind config` y persiste
el ajuste.

```text
/loglevel debug
/mcp full
/loglevel info
```

Para persistir el registro de depuración en arranques posteriores:

```bash
octomind config --log-level debug
```

## Notas de seguridad

Las herramientas locales son **código arbitrario en disco**: por definición se ejecutan con los mismos privilegios que octomind. La intención es
que «el autor del proyecto escribió estos scripts y los subió al repositorio». Trata `.agents/tools/` como los
`scripts:` de `package.json` o un `Makefile`: confía en el origen.

Si descargas un proyecto de terceros que traiga herramientas locales, audítalas antes de dejar que el modelo las llame.
El descubrimiento solo anuncia esquemas; un script elegido se ejecuta con los privilegios del proceso de Octomind.

## Comparación

| Necesidad | Usa |
|---|---|
| Inyectar *instrucciones* de dominio en el contexto | [Habilidades](15-skills.es.md) |
| Una *acción* propia del proyecto (publicar, lint, obtener datos internos) | **Herramientas locales** |
| Herramienta reutilizable entre proyectos con esquema, prompts y lógica de varios pasos | Crea un tap con un servidor MCP |
| Herramienta que necesita un proceso de larga duración | Servidor MCP externo `stdio`/`http`, configurado en `[[mcp.servers]]` |

## Referencia del código

| Superficie | Código |
|---------|--------|
| Cabecera, esquema, descubrimiento y ejecución | [src/mcp/core/local_tool.rs](../../src/mcp/core/local_tool.rs) |
| Registro y enrutado | [src/mcp/tool_map.rs](../../src/mcp/tool_map.rs), [src/mcp/mod.rs](../../src/mcp/mod.rs) |
| Comandos de inspección y registro | [src/session/chat/session/commands/mcp.rs](../../src/session/chat/session/commands/mcp.rs), [src/commands/config.rs](../../src/commands/config.rs) |

## Ver también

- [Habilidades](15-skills.es.md)
- [Herramientas MCP](07-mcp-tools.es.md)
- [Salvaguardas](18-guardrails.es.md)
- [Sistema de taps](../integration/04-tap-system.es.md)
