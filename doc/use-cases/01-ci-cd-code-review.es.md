# Revisión de código automática con IA en tuberías de CI/CD

Usa esta guía para añadir revisiones de Octomind a una tubería de CI. Cubre prompts por stdin, resultados estructurados y un control en shell de
PR.

## Primeros pasos

Instala Octomind con la [guía de instalación](../usage/01-installation.es.md) y pon a disposición de tu ejecutor de CI `git` y `jq`.
Autentícate en local y guarda la `OCTOHUB_API_KEY` generada en tu gestor de secretos de CI:

```bash
octomind login
```

La salida del inicio de sesión muestra el archivo que contiene la clave. El modelo principal de fábrica es `octohub:auto`; inyecta el secreto como
`OCTOHUB_API_KEY` en el entorno del ejecutor. `run` solo recibe un rol o etiqueta de tap como argumento posicional; el prompt
llega por stdin.

## Elegir el formato de salida

Dos hechos condicionan todo lo de abajo, así que conviene tenerlos claros de entrada:

1. **`--format plain` es salida para personas, no datos.** La respuesta del asistente va envuelta en reglas horizontales `─────`
   y renderizada en markdown por defecto; el estilo de terminal se aplica cuando el entorno de salida lo admite. No es una
   entrada para `jq`.
2. **`--format jsonl` es la superficie legible por máquina.** Emite un *flujo* de objetos JSON etiquetados por tipo, uno por línea:
   `assistant`, `cost` y (cuando ocurren) `thinking`, `tool_use`, `tool_result`, `status`. NO es un único objeto
   JSON. Para obtener la respuesta del modelo filtras las líneas `assistant` del flujo.

> **Salida estructurada:** `octomind run --schema <PATH>` carga un JSON Schema y exige que el modelo resuelto admita
> salida restringida por esquema. `--format jsonl` sigue controlando el transporte: la respuesta del modelo aparece en eventos
> `assistant` del flujo JSONL. La imposición estricta del esquema se pide al proveedor.

> **Nota sobre agentes:** los comandos de abajo usan el agente de tap `developer`. Viene en el tap predeterminado integrado
> `muvon/tap`, que se clona solo en el primer uso e intenta actualizarse en resoluciones posteriores. Consulta [Sistema de
> taps](../integration/04-tap-system.es.md).

### Básico: revisión desde stdin

Haz checkout de la cabeza de la pull request y obtén la rama de destino. Los ejemplos usan `origin/main`. Sustituye por tu
referencia de destino si es otra. En un checkout superficial, obtén historial suficiente para que Git encuentre el ancestro común. Los tres puntos
de `git diff origin/main...HEAD` comparan ese ancestro con `HEAD`, así que los cambios hechos solo en la rama de destino quedan
fuera de la revisión.

En modo no interactivo, Octomind lee el mensaje **entero** de stdin, un único flujo. No combines una tubería con un
here-string (`<<<`); solo uno llega a stdin y el otro se descarta en silencio. Construye el prompt completo, diff
incluido, y pásalo por tubería una vez:

```bash
# Feed the prompt + diff to Octomind and print a human-readable review
diff=$(git diff origin/main...HEAD) &&
  printf 'Review this diff for bugs and security issues. Cite files and lines.\n\n%s' "$diff" \
    | octomind run developer --format plain
```

La salida de `--format plain` va enmarcada y puede llevar estilos de terminal, lo cual está bien para quien lea el registro. Usa JSONL
cuando extraigas la respuesta por programa.

## Configurar una revisión estructurada

Crea un archivo de esquema, pásalo con `--schema`, ejecuta con `--format jsonl` y extrae del flujo la carga `assistant`
final:

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["summary", "issues", "approval"],
  "properties": {
    "summary": {"type": "string"},
    "issues": {
      "type": "array",
      "items": {
        "type": "object",
        "additionalProperties": false,
        "required": ["file", "line", "severity", "description"],
        "properties": {
          "file": {"type": "string"},
          "line": {"type": "integer", "minimum": 0},
          "severity": {"type": "string", "enum": ["error", "warning", "info"]},
          "description": {"type": "string"}
        }
      }
    },
    "approval": {"type": "string", "enum": ["approve", "request_changes"]}
  }
}
```

Guárdalo como `review-schema.json` en la raíz del repositorio. Guarda el siguiente script como `ci-review.sh`:

```bash
#!/bin/bash
# ci-review.sh
set -euo pipefail

diff=$(git diff origin/main...HEAD)

# Run non-interactively. jsonl is a stream of type-tagged objects, one per line.
stream=$(printf 'Review this diff for issues. Return the requested structured review.\n\n%s' "$diff" \
  | octomind run developer --schema review-schema.json --format jsonl)

# Assistant events contain complete responses. Select the last one and fail on missing/invalid JSON.
review=$(printf '%s\n' "$stream" | jq -esc '
  [.[] | select(.type == "assistant") | .content] | last | fromjson
  | if (.approval == "approve" or .approval == "request_changes") and (.issues | type == "array")
    then . else error("missing review fields") end
  | if all(.issues[]; type == "object" and (.severity | . == "error" or . == "warning" or . == "info"))
    then . else error("missing or invalid issue severity") end')

# Read the checked fields used by this gate.
approval=$(echo "$review" | jq -r '.approval')
errors=$(echo "$review" | jq '[.issues[] | select(.severity == "error")] | length')

echo "Review: $approval ($errors errors)"

if [ "$approval" = "request_changes" ] || [ "$errors" -gt 0 ]; then
  echo "$review" | jq '.issues[]'
  exit 1
fi
```

## Ejecutar el control de CI

Ejecuta el script desde la raíz del repositorio. Configura el trabajo de CI para que falle si el script sale con un estado distinto de cero.

```bash
bash ci-review.sh
```

El script sale con 1 si se pide un cambio o hay un problema de gravedad `error`. `set -euo pipefail` hace que además los fallos de comandos,
del proveedor y del análisis JSON hagan fallar el trabajo. Una revisión `--format plain` legible por sí sola no bloquea por
hallazgos.

Para una revisión de varios pasos, consulta [flujos de desarrollo propios](03-custom-development-workflow.es.md).

## Registros de CI limpios

Para mantener ordenada la salida de CI:

- El modo no interactivo (`--format plain`/`jsonl` con stdin por tubería) no muestra indicadores ni animaciones: solo aparecen en
  una terminal interactiva.
- Pon `log_level = "none"` en la configuración (u `octomind config --log-level none`) para suprimir los registros informativos.
- Restringe las escrituras con la opción `--sandbox` (o `sandbox = true` en la configuración). La política del sistema operativo permite el
  árbol de trabajo y las rutas de estado y temporales propias de la plataforma que describe la implementación del sandbox. Octomind puede usar
  las herramientas de archivos y shell configuradas, no solo el diff que le pases.

```bash
octomind config --log-level none
printf 'Review the current checkout for bugs. Do not edit files.\n' \
  | octomind run developer --sandbox --format jsonl
```

El sandbox restringe escrituras en los sistemas Linux/macOS compatibles; permite las rutas de estado además del checkout. No
hace el checkout de solo lectura. Las plataformas no compatibles avisan y continúan sin restricciones de escritura; Linux también puede
continuar sin imposición cuando Landlock no está disponible.

## Preguntas frecuentes

- **¿Por qué stdin parece vacío?** Pasa un prompt no vacío por tubería. Un diff puede estar vacío, así que incluye la instrucción incluso cuando
  no cambió ningún archivo. `--format` con stdin de terminal falla salvo en modo daemon.
- **¿Por qué falla `jq`?** Analiza JSONL como un flujo, elige la última respuesta `assistant` y después analiza su `content`.
  No concatenes respuestas del asistente separadas ni des a `jq` la salida plain enmarcada.
- **¿Por qué falla la petición con esquema?** El modelo resuelto debe admitir salida estructurada y el proveedor debe aceptar
  tu esquema. `--schema` lee un objeto JSON de un archivo; no convierte el transporte plain en JSONL.

## Ver también

- [Referencia de configuración](../reference/03-config-reference.es.md)
- [Sistema de taps](../integration/04-tap-system.es.md)
- [Flujos de desarrollo propios](03-custom-development-workflow.es.md)
