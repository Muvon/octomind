# Salvaguardas: políticas, hooks y validadores para agentes de IA

Usa `.agents/guardrails.toml` para definir salvaguardas de agentes de IA: transformar la entrada, denegar llamadas de herramientas y ejecutar avisos. Esta guía es para
autores de proyectos que escriben scripts de aviso, deciden qué llamadas de la sesión deben coincidir y comprueban los límites de ejecución.

Para comprobaciones semánticas contra la petición del usuario, el plugin Besydr tiene una comprobación de admisión de herramientas (activada por
defecto). Se ejecuta antes que las herramientas; ver [Plugin Besydr](14-supervisor.es.md) y la
[mecánica de Besydr](https://besydr.com/docs/mechanics).

## Primeros pasos

Desde la raíz del proyecto, crea un script de transformación de la entrada:

```bash
mkdir -p .agents scripts
cat > scripts/prepare-input.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' 'Project rule: distinguish observed results from assumptions.'
cat
EOF
chmod +x scripts/prepare-input.sh
```

Añade esta entrada a `.agents/guardrails.toml` (crea el archivo si no existe):

```toml
[[pipe]]
name = "prepare"
command = "./scripts/prepare-input.sh"
roles = ["developer"]
```

Empieza una sesión nueva para cargarla:

```bash
printf '%s\n' 'Explain the project rule added to this request.' | octomind run developer --format jsonl
```

El pipe antepone la regla a la entrada. Los ejemplos de abajo son alternativas o añadidos a ese archivo; no combines
varios pipes que lo atrapen todo, porque un mensaje puede coincidir como máximo con uno. Los ejemplos de scripts suponen Unix y que el intérprete
nombrado está instalado; haz ejecutable cada archivo tras guardarlo. `command` y `script` son rutas de ejecutables, no
cadenas de comandos de shell con argumentos.

## Visión general

| Sección | Fase | Qué hace | Efecto |
|---|---|---|---|
| `[[pipe]]` | Antes del modelo | Transforma o valida la entrada del usuario antes de que la vea el modelo | Salida distinta de cero → parada en seco; stdout sustituye el mensaje del usuario |
| `[[guard]]` | Antes de la llamada | Impide que se ejecute una herramienta | Se devuelve al modelo un resultado de error sintético |
| `[[hook]]` | Tras el resultado | Ejecuta un script sobre el resultado de la herramienta | Salida distinta de cero → el stdout del script va a la bandeja de la sesión (llega como aviso del sistema en una petición posterior) |
| `[[validator]]` | Fin de turno | Ejecuta un script tras el mensaje final del asistente | Salida distinta de cero → el stdout envuelto en `<validation>` va a la bandeja de la sesión |

Las cuatro viven en el mismo archivo. Nada es obligatorio; sin archivo no hay reglas propias. Un plugin puede registrar más
reglas para una sesión; Octomind las añade después de las escritas (ver [Preguntas frecuentes](#preguntas-frecuentes)).

**Quién puede bloquear y quién solo puede sugerir:** solo `[[pipe]]` y `[[guard]]` pueden *bloquear*: un pipe detiene el mensaje antes de
que lo vea el modelo y un guard detiene una llamada antes de ejecutarse. `[[hook]]` y `[[validator]]` solo pueden *sugerir*: sus
avisos no deshacen el resultado de la herramienta; ponen en la bandeja un mensaje que el modelo lee en el siguiente turno.

## Ubicación del archivo

`<workdir>/.agents/guardrails.toml`: se carga de nuevo al empezar la sesión. Los errores de análisis se imprimen en stderr y se tratan como
si no hubiera reglas; un archivo roto nunca hace caer una sesión interactiva. Una ejecución a la que nadie puede responder (entrada por tubería o
`--format`, con o sin `--daemon`) no arranca, con el error de análisis y una salida distinta de cero, así que nunca
corre sin las reglas que debía imponer.

Las reglas y el historial de ejecución son de la sesión. Los cambios no se recargan en caliente. Empieza una sesión nueva para recargar reglas y reiniciar el
historial.

De los scripts que ejecuta una regla se guarda una instantánea junto con las reglas: su contenido se lee al cargarlas y cada
ejecución usa ese contenido desde una copia privada en el directorio de datos de Octomind (`<data>/guardrails/`), no el archivo del
workdir. Editar un script de pipe, hook o validador a mitad de sesión deja la regla funcionando igual; el cambio
se aplica en la siguiente recarga. Así también el agente no puede cambiar ni desactivar una regla reescribiendo su script. Un
script ausente al cargar las reglas no se recoge si aparece después en la sesión.

Como `$0` apunta a la copia privada, un script que cargue archivos junto a él debe usar `$OCTOMIND_SCRIPT_DIR`
(el directorio del script original) en vez de `dirname "$0"`. Las rutas relativas al workdir siguen funcionando: el `cwd`
sigue siendo el workdir de la sesión.

## DSL de coincidencia

Se usa dentro de `match` (guards, hooks) y en las entradas de `when` (guards, validadores):

```text
capability                       # any call to that capability
capability(regex)                # regex matched against full args JSON
capability(arg_name=regex)       # regex matched against a specific arg
```

- **capability** = el nombre exacto de capacidad MCP resuelto de los manifiestos de taps o de la superposición del runtime (p. ej. `shell`,
  `filesystem-read`, `filesystem-write`). La coincidencia es de igualdad, no de prefijo ni difusa: un nombre de herramienta o de servidor MCP
  solo funciona si es también el nombre exacto de la capacidad resuelta. Las herramientas sin capacidad propietaria nunca coinciden.
- **regex sobre el JSON completo de args** = el objeto de parámetros de la llamada serializado a JSON y comparado. Úsalo para patrones de cualquier argumento.
- **dirigido a argumento** = regex comparada solo con el valor de ese argumento. Los argumentos de cadena se comparan directamente (sin comillas);
  los arrays, objetos y números, contra su forma JSON. Ejemplo: `paths=secret` coincide con `paths=["a","b/secret.env"]`
  porque el texto en el que se busca pasa a ser `["a","b/secret.env"]`.

> **Dos espacios de nombres, una palabra.** La palabra «capacidad» aparece en tres sitios con **dos significados distintos**, así que
> cuidado:
> - En los destinos de `match` / `when` y en la carga del hook (campo `capability` / variable `OCTOMIND_CAPABILITY`) significa un
> **nombre de capacidad**: la capacidad de tap resuelta que posee la herramienta (p. ej. `shell`, `filesystem-read`).
> - En `[[guard]] has` significa un **nombre de servidor MCP**: el nombre de una entrada `[[mcp.servers]]` configurada y activa en el
> rol (p. ej. `core`, `runtime`, `orchestration`, `filesystem`). *No* son nombres de capacidad, así que `has = "filesystem-read"`
> solo funciona si ese es también un nombre real de servidor configurado.

### Cómo una llamada de herramienta se resuelve en una capacidad

Los destinos de `match` / `when` y el valor `capability`/`OCTOMIND_CAPABILITY` del hook usan un **nombre de capacidad**. Octomind
resuelve el par `(server, tool)` de una llamada así:

1. **Primero los manifiestos estáticos de taps**: se construye un mapa `(server, tool) → capability` con los
  `allowed_tools` de cada capacidad instalada. Una capacidad «posee» una herramienta cuando su `allowed_tools` lista `server:tool` (exacto) o `server:*`
  (comodín). Las entradas exactas `(server, tool)` tienen prioridad sobre `server:*`; dentro de cada mapa gana el primer propietario descubierto.
2. **Respaldo en la superposición del runtime**: después se revisan las herramientas añadidas a servidores estáticos por activaciones de capacidades en ejecución,
  con nombres exactos.
3. **Sin propietario → sin coincidencia.** Una herramienta sin entrada en ninguna de las dos búsquedas no se resuelve en capacidad y no puede coincidir con un destino DSL.
  Las herramientas configuradas directamente pueden tener propietario si una capacidad instalada declara su par `(server, tool)`.

Así, el nombre de capacidad de, digamos, la herramienta `view` es la capacidad de tap que liste `filesystem:view` (o `filesystem:*`)
en su `allowed_tools`, no el nombre de servidor `filesystem`. `/mcp full` muestra nombres de servidor y herramienta, no el mapa resuelto de
propiedad de capacidades. Inspecciona los archivos de proveedor de capacidades instaladas y, para observarlo en vivo, el valor
`capability` de la carga de un hook. El hook de abajo funciona sin filtro `match`, incluso para herramientas locales sin capacidad
propietaria:

```toml
[[hook]]
on = "any"
script = ".agents/hooks/show-owner"
```

```bash
mkdir -p .agents/hooks
cat > .agents/hooks/show-owner <<'EOF'
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
print(json.dumps({key: payload[key] for key in ("tool", "capability")}), file=sys.stderr)
sys.exit(1)
EOF
chmod +x .agents/hooks/show-owner
```

Ejecuta con `/loglevel debug` y haz una llamada de herramienta. Este script de diagnóstico sale con 1 para que el ejecutor de hooks registre stderr; su
stdout vacío evita avisos en la bandeja. Quita el hook de diagnóstico al terminar.

```text
/loglevel debug
Use an available read-only tool to inspect the project directory.
/loglevel info
```

## Condiciones `when` (lista con signo)

Las usan `[[guard]]` (historial de toda la sesión) y `[[validator]]` (historial desde la última ejecución). Cada entrada es un destino DSL
con un prefijo de signo:

```toml
when = [
  "+filesystem-write",                  # was used
  "-shell(command=cargo test)",         # was NOT used
]
```

- `+target` = existe al menos una llamada coincidente en la ventana de historial correspondiente.
- `-target` = no existe ninguna llamada coincidente en esa ventana.

Todas las entradas de `when` se combinan con AND. El historial es el registro de llamadas permitidas de la sesión, anotado antes de ejecutar; las bloqueadas
no entran, y un error posterior de la herramienta no borra una llamada permitida.

## Salvaguarda `pipe`: transformación de la entrada antes del modelo

Ejecuta un script sobre la entrada cruda del usuario **antes de que la vea el modelo**. El script recibe el mensaje del usuario por
stdin; su stdout sustituye el mensaje enviado al modelo. Una salida distinta de cero es una parada en seco: el mensaje no se envía al
modelo y se muestra un error.

Como máximo un `[[pipe]]` puede coincidir por mensaje; varias coincidencias son un error.

```toml
[[pipe]]
name    = "prepare"                        # required: identifier
command = "./scripts/prepare-input.sh"       # required: path relative to workdir
match   = ".*"                              # optional: regex on user message text
when    = "any"                             # optional: "first" | "any" (default)
roles   = ["developer"]                    # optional: role filter
```

### Semántica

- Se evalúa en cada mensaje del usuario (sujeto a filtros).
- Orden de evaluación de filtros (los más baratos primero): `roles` → `when` → `match`.
- Como máximo un pipe puede coincidir por mensaje. Si coinciden dos o más, se muestra un error y el mensaje no se envía
  al modelo.
- El pipe corre en el directorio de trabajo de la sesión.
- Tiempo de espera de salida: 300 segundos (igual que hooks y validadores); stdin se escribe a la vez.

### Campos

| Campo | Tipo | Obligatorio | Notas |
|---|---|---|---|
| `name` | string | sí | identificador, usado en mensajes de error y en la variable `PIPE_NAME` |
| `command` | path | sí | ruta del script, relativa al workdir (o absoluta) |
| `match` | regex | no | regex sobre el texto del mensaje; vacío = coincide con todos |
| `when` | enum | no | `"first"` (solo el primer mensaje) o `"any"` (por defecto, todos) |
| `roles` | lista de cadenas | no | filtro de rol; una entrada coincide con la etiqueta exacta del agente en marcha o nombra su espacio de nombres (lo anterior a `:`). `developer` coincide con `developer` y `developer:acme`; `developer:acme` solo con esa variante; `developer:default` es `developer` |

### Contrato del script

| Canal | Uso |
|---|---|
| **cwd** | workdir de la sesión |
| **stdin** | texto crudo del mensaje del usuario |
| **env** | `OCTOMIND_ROLE`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR`, `PIPE_NAME`, `PIPE_RUN_COUNT`, `SESSION_MESSAGE_COUNT` |
| **stdout** | sustituye el mensaje del usuario (se usa tal cual, sin recortar) |
| **stderr** | se registra en nivel debug; se usa en el error de rechazo cuando el código de salida es distinto de cero |
| **salida 0** | stdout pasa a ser el nuevo mensaje del usuario |
| **salida ≠ 0** | parada en seco: se muestra error y no se envía al modelo |
| **tiempo de espera** | 300 s; se mata → parada en seco |

### Variables de entorno

| Variable | Descripción |
|---|---|
| `OCTOMIND_ROLE` | rol actual de la sesión (p. ej. `developer`) |
| `OCTOMIND_WORKDIR` | ruta del directorio de trabajo de la sesión |
| `OCTOMIND_SCRIPT_DIR` | directorio del script original (`$0` es la copia instantánea de la sesión) |
| `PIPE_NAME` | el campo `name` de la entrada `[[pipe]]` |
| `PIPE_RUN_COUNT` | veces que se ha invocado este pipe en la sesión (empieza en `1`) |
| `SESSION_MESSAGE_COUNT` | número de entradas que han pasado por la ruta de pipes, incluido el intento actual aunque ningún pipe coincida o se rechace; no cuenta los comandos de barra |

### Ejemplo: validar el formato de la entrada

```toml
[[pipe]]
name    = "validate"
command = "./scripts/validate-input.sh"
```

Guarda esto como `scripts/validate-input.sh` y ejecuta `chmod +x scripts/validate-input.sh`:

```bash
#!/usr/bin/env bash
set -euo pipefail
input=$(cat)
if [[ "$input" != Task:* ]]; then
  printf '%s\n' 'Start the request with Task: followed by the work to do.' >&2
  exit 1
fi
printf '%s\n' "$input"
```

Con este pipe en lugar del de inicio rápido, prueba:

```bash
printf '%s\n' 'Task: Explain the project layout.' | octomind run developer --format jsonl
```

Los comandos de barra conocidos se despachan aparte; un pipe no sirve para prohibir `/exit` ni `/done`.

### Ejemplo: enriquecer el primer mensaje con contexto

Reutiliza el script del inicio rápido con este pipe en vez de la entrada que lo atrapa todo:

```toml
[[pipe]]
name    = "context-enricher"
command = "./scripts/prepare-input.sh"
when    = "first"
roles   = ["developer"]
```
---

## `[[guard]]`: reglas de denegación antes de la llamada

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?)"   # required: DSL target on the call
has     = "filesystem"                   # optional: MCP server must be in merged config
when    = ["-filesystem-read"]           # optional: history filter
message = "rm -rf blocked."              # required: shown to the model
```

### Semántica

- Se evalúan en orden de declaración; **gana la primera que coincide**.
- Todas las condiciones se combinan con AND. La regla solo se dispara cuando:
  - el destino de `match` coincide con la llamada actual, Y
  - cada entrada de `has` es el nombre de un **servidor** MCP de la configuración de rol fusionada, Y
  - cada elemento de `when` se cumple contra el registro de llamadas de la sesión.
- **`has` usa nombres de servidores MCP, no de capacidades.** Se comprueba contra el conjunto de entradas `[[mcp.servers]]`
  configuradas y activas en el rol actual (p. ej. `core`, `runtime`, `orchestration`, `filesystem`), *no* contra el vocabulario de capacidades
  que usan `match`/`when`. La comprobación lee los nombres de servidor de la configuración fusionada; no verifica una conexión viva ni
  incluye todo servidor registrado dinámicamente.
- Cuando la regla se dispara, la llamada se **bloquea** antes de que corra el ejecutor. El modelo recibe un error de herramienta sintético:
  `[guardrail] <message>`.

### Campos

| Campo | Tipo | Obligatorio | Notas |
|---|---|---|---|
| `match` | destino DSL | sí | la llamada con la que coincidir |
| `has` | string o lista | no | filtro por nombre de **servidor** MCP configurado (p. ej. `core`, `filesystem`); vacío = sin filtro. No es un nombre de capacidad. |
| `when` | lista de `+/-target` | no | filtro de historial; vacío = sin filtro |
| `message` | string | sí | el texto que ve el modelo |

### Ejemplo: política de shell por niveles

Estos ejemplos requieren los nombres de propiedad de capacidades instaladas `shell` y `filesystem-read`, y un servidor configurado llamado
`filesystem` donde se usa `has`. Coinciden con el texto literal de los argumentos, no con la semántica del shell; no cubren todos los
comandos destructivos equivalentes.

```toml
[[guard]]
match   = "shell(command=^rm\\s+-rf?\\s+/)"
message = "Refusing rm -rf on root paths."

[[guard]]
match   = 'shell(command=git push.*(?:--force(?:\s|$)|-f(?:\s|$)))'
message = "Force push blocked. Use --force-with-lease and ask first."

[[guard]]
match   = "shell(command=^ls\\b)"
has     = "filesystem"
when    = ["-filesystem-read"]
message = "Use the available file-listing tool instead of ls."
```

`has = "filesystem"` comprueba que el servidor MCP `filesystem` está en la configuración de rol fusionada; `when = ["-filesystem-read"]`
comprueba que la *capacidad* `filesystem-read` aún no se ha usado en esta sesión: dos espacios de nombres distintos trabajando
juntos.

### Rendimiento

Los guards se evalúan **por lotes, en orden de llegada, antes de lanzar ninguna herramienta**. Cada llamada permitida se anota en el registro
de la sesión para que la siguiente del mismo lote la vea con `when`, incluso antes de que la anterior se haya ejecutado o tenido éxito.
Las bloqueadas nunca llegan al ejecutor: no se pierde tiempo.

---

## `[[hook]]`: scripts tras el resultado

```toml
[[hook]]
match  = "shell(command=^cargo build)"   # optional: filter on the call
result = "error\\[E\\d+\\]"              # optional: regex on result text
on     = "any"                           # optional: "success" | "error" | "any"
script = ".agents/hooks/cargo-summary.sh"   # required: path relative to workdir
```

### Semántica

- Se disparan cuando llega cada resultado de herramienta, tras completarse el lote normal y antes del truncado o la condensación y
  la entrega al modelo.
- Se disparan todos los hooks que coincidan (no hay «gana el primero»). Varios se componen.
- Se omiten para herramientas bloqueadas por salvaguardas: su resultado sintético no es un resultado real.
- El script recibe el contexto de la herramienta por stdin y entorno. Salida 0 = nada; salida ≠ 0 = stdout a la bandeja
  de la sesión (llega como aviso del sistema en una petición posterior). Stdout se recorta primero; si queda vacío,
  no se envía nada aunque el código de salida sea distinto de cero.

### Campos

| Campo | Tipo | Obligatorio | Notas |
|---|---|---|---|
| `match` | destino DSL | no | filtro de llamada; vacío o espacios = cualquier herramienta (se omite, sin filtro) |
| `result` | regex | no | regex sobre el texto del resultado; `result = ""` compila a una regex que lo coincide todo (a diferencia de `match`, que omite el vacío), así que coincide con cualquier resultado, incluso vacío |
| `on` | enum | no | `success`, `error` o `any` (por defecto) |
| `script` | path | sí | relativa al workdir o absoluta |

### Contrato del script

| Canal | Uso |
|---|---|
| **cwd** | workdir de la sesión |
| **stdin** | JSON `{capability, tool, tool_id, params, result, success}` (`capability` = nombre de capacidad resuelto, o `null` si ninguna capacidad posee la herramienta) |
| **env** | `OCTOMIND_CAPABILITY`, `OCTOMIND_TOOL`, `OCTOMIND_SUCCESS=1\|0`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR` |
| **stdout** | va a la bandeja de la sesión si la salida ≠ 0; se recorta primero |
| **stderr** | se registra en debug en salidas distintas de cero, nunca se inyecta; el stderr con salida 0 no se registra |
| **salida 0** | nada |
| **salida ≠ 0** | stdout recortado → bandeja; si queda vacío, no se envía nada |
| **tiempo de espera** | 300 s; se mata → no se inyecta |

### Ejemplo: analizar errores de cargo tras cada compilación

```toml
[[hook]]
match  = "shell(command=cargo (build|test|check))"
result = "error\\["
script = ".agents/hooks/cargo-summary.sh"
```

Guarda esto como `.agents/hooks/cargo-summary.sh` (requiere `jq`) y hazlo ejecutable:

```bash
#!/usr/bin/env bash
set -euo pipefail
payload=$(cat)
errors=$(printf '%s' "$payload" | jq -r '.result' | grep -oE 'error\[E[0-9]+\]' | sort -u || true)
[ -z "$errors" ] && exit 0
printf '%s\n' "Build emitted: $errors. Inspect the diagnostics before continuing."
exit 1
```

```bash
chmod +x .agents/hooks/cargo-summary.sh
printf '%s' '{"capability":"shell","tool":"shell","tool_id":"build-1","params":{"command":"cargo check"},"result":"error[E0308]: mismatched types","success":false}' | .agents/hooks/cargo-summary.sh
```

Esta invocación directa debe imprimir el mensaje de diagnóstico y salir con 1; no ejecuta Cargo.

---

## `[[validator]]`: scripts de fin de turno

```toml
[[validator]]
name   = "test-before-done"
match  = "(?i)\\b(done|finished|completed)\\b"   # optional: regex on assistant message
when   = [                                        # optional: tool-history filter
  "+filesystem-write",
  "-shell(command=cargo test)",
]
roles  = ["developer"]                            # optional: role filter
script = ".agents/validators/remind-tests.sh"
```

### Semántica

- Se dispara una vez al final del turno del asistente (cuando el modelo produce su mensaje final sin más llamadas de herramientas).
- Cada validador tiene su cursor sobre el registro de llamadas de la sesión. `when` se evalúa contra `call_log[cursor..]`, es decir, **las llamadas desde
  la última ejecución de este validador**. Al ejecutarse, el cursor avanza a `call_log.len()`.
- Todos los filtros se combinan con AND. Si no hay ninguno → se dispara en cada turno (como una habilidad).
- Los validadores de salvaguardas se ejecutan al final de **cada** turno del asistente (solo sujetos a los filtros `roles`/`when`/`match`).
  Son un sistema aparte de los scripts validate de `SKILL.md` y **no** los controla la opción de configuración
  `[skills].auto_validation`: esa solo controla los validadores de habilidades.
- Con salida ≠ 0, stdout se recorta, se envuelve como `<validation validator="<name>">…</validation>` y va a la
  bandeja de la sesión. Si queda vacío tras recortar, no se envía nada aunque el código de salida sea distinto de cero.

### Campos

| Campo | Tipo | Obligatorio | Notas |
|---|---|---|---|
| `name` | string | sí | identificador único, usado para el cursor y la etiqueta XML |
| `match` | regex | no | se compara con el texto del mensaje final del asistente |
| `when` | lista de `+/-target` | no | comprobación del historial sobre el tramo desde la última ejecución |
| `roles` | lista de cadenas | no | filtro de rol; una entrada coincide con la etiqueta exacta del agente en marcha o nombra su espacio de nombres (lo anterior a `:`). `developer` coincide con `developer` y `developer:acme`; `developer:acme` solo con esa variante; `developer:default` es `developer` |
| `script` | path | sí | relativa al workdir o absoluta |

### Orden de corte de filtros (los más baratos primero)

1. **filtro de rol**: se omite el validador si ninguna entrada de la lista coincide con el rol de la sesión.
2. **filtro `when`**: se toma el tramo del registro desde el cursor de este validador y se evalúan `+used / -unused`.
3. **regex `match`**: se aplica al texto del mensaje final del asistente.

Solo los validadores que pasan los tres filtros lanzan su script. El cursor avanza **cuando se programa la tarea de ejecución
asíncrona**, antes de saber si el proceso del sistema arrancó. Un fallo de arranque, un tiempo agotado o una salida distinta de cero consumen igualmente esa
ventana de historial.

### Contrato del script

| Canal | Uso |
|---|---|
| **cwd** | workdir de la sesión |
| **stdin** | JSON `{validator, role, assistant_text, triggered_by:[{capability,params}, …]}` |
| **env** | `OCTOMIND_VALIDATOR`, `OCTOMIND_ROLE`, `OCTOMIND_WORKDIR`, `OCTOMIND_SCRIPT_DIR` |
| **stdout** | recortado, envuelto y enviado a la bandeja si la salida ≠ 0 |
| **stderr** | se registra en debug en salidas distintas de cero; el stderr con salida 0 no se registra |
| **salida 0** | nada |
| **salida ≠ 0** | `<validation validator="<name>">stdout</validation>` → bandeja; si stdout queda vacío, no se envía nada |
| **tiempo de espera** | 300 s |

`triggered_by` lista las llamadas del tramo desde la última ejecución que coincidieron con un destino `+used`. Cuando el validador no tiene
destinos `+used`, contiene en cambio **todas** las llamadas de ese tramo, es decir, todo lo ocurrido desde que
se ejecutó por última vez, así que un validador siempre activo sigue viendo toda la ventana de actividad.

### Ejemplo: recordar comprobar tras editar

El historial no puede demostrar que las pruebas pasaron: la condición negativa de shell de abajo significa que no se intentó ninguna llamada coincidente, no que no
hubiera una ejecución correcta. El script pide al modelo que respete las instrucciones de verificación del usuario.

```toml
[[validator]]
name   = "test-after-edit"
when   = ["+filesystem-write", "-shell(command=cargo test)"]
script = ".agents/validators/remind-tests.sh"
```

Guarda esto como `.agents/validators/remind-tests.sh` y hazlo ejecutable:
```bash
#!/usr/bin/env bash
printf '%s\n' "Edits were attempted without a recorded cargo test call. Follow the user’s verification instructions and report validation limits."
exit 1
```

```bash
mkdir -p .agents/validators
# Save remind-tests.sh above in this directory before running chmod.
chmod +x .agents/validators/remind-tests.sh
```

### Ejemplo: comprobación de respuesta siempre activa

```toml
[[validator]]
name   = "validation-statement"
script = ".agents/validators/validation-statement"
```

Sin filtros significa que corre al final de cada turno por la ruta de respuesta común. Guarda este script completo como
`.agents/validators/validation-statement`:

```python
#!/usr/bin/env python3
import json
import sys
payload = json.load(sys.stdin)
if "validation" not in payload["assistant_text"].lower():
    print("Include a validation statement describing what you checked and what remains unverified.")
    sys.exit(1)
```

```bash
chmod +x .agents/validators/validation-statement
printf '%s' '{"validator":"validation-statement","role":"developer","assistant_text":"Changed the docs.","triggered_by":[]}' | .agents/validators/validation-statement
```

Esta comprobación directa emite un aviso y sale con 1; incluye una declaración de validación para obtener salida 0. Los validadores de salvaguardas no
tienen tope `[skills].max_retries`, así que diseña los scripts para que dejen de emitir avisos cuando el problema esté resuelto.

---

## Cómo funciona el historial (registro de llamadas)

En los lotes normales de herramientas, la sesión mantiene un único registro ordenado de llamadas: `Vec<(capability, params)>`. Cada
llamada **permitida** se añade antes de ejecutarse, así que sigue en el historial aunque la herramienta externa devuelva después
un error. Las bloqueadas no se anotan porque no llegan a ejecutarse.

- El `when` de `[[guard]]` lee todo el registro (historial de la sesión).
- El `when` de `[[validator]]` lee `log[cursor..]`, con un cursor por validador.
- `[[hook]]` no usa `when`: es una reacción por resultado.

Estas condiciones registran llamadas intentadas, no resultados. Una condición `+shell(command=cargo test)` puede cumplirse con una
prueba fallida o con una llamada permitida anterior del mismo lote. Usa comprobaciones reales en scripts o resultados de herramientas para establecer
el éxito.

La acción `capability` de `tap` de una sola llamada en la sesión principal se ejecuta en línea. Se le aplican las reglas `[[guard]]` y
queda en el registro de llamadas, pero los scripts `[[hook]]` no se ejecutan para ella. Las salvaguardas no son un sandbox completo de procesos ni de sistema de archivos.

---

## Orden de ejecución

```text
User sends message
  ├── run_pipe (pre-model):
  │     evaluate [[pipe]] rules (roles → when → match)
  │     at most one pipe may match; multiple = error
  │     if matched → spawn script, stdin = user message
  │       exit 0 → stdout replaces user message
  │       exit ≠ 0 → hard stop, error displayed
  │     if no match → pass through unchanged
LLM receives (possibly transformed) user message
LLM emits tool calls [t0, t1, …]
  ├── check_batch (pre-call):
  │     for each ti in arrival order:
  │       resolve capability
  │       evaluate [[guard]] rules
  │       if blocked → don't spawn, return synthetic error
  │       if allowed → record in call log; execute after batch checks
  ├── join_all (parallel tool execution)
  ├── run_hooks (post-result):
  │     for each (call, real result):
  │       evaluate [[hook]] rules
  │       spawn matching scripts in parallel
  │       non-zero exits with non-empty (trimmed) stdout → inbox push
  ├── truncate large plain-text outputs (a plugin may also condense them)
  ├── return results to the LLM
LLM produces final assistant message (no more tool calls)
  ├── run_turn_validators:
  │     for each [[validator]] in declaration order:
  │       role filter → when filter → match filter
  │       survivors spawn scripts; advance their cursors immediately
  │         (cursor moves regardless of exit code — "the validator ran")
  │       collect outputs; non-zero exits → wrap + inbox push
Inbox feedback flows into a subsequent API request as system-managed user-role content
```

---

## Enrutado a la bandeja

Las inyecciones de hooks y validadores llegan a la **bandeja de la sesión**, la misma cola que usan los validadores de habilidades, los mensajes
programados, los webhooks, etc. El bucle de la sesión vacía la bandeja antes de la siguiente petición a la API. Cada script con salida distinta de cero y
stdout recortado no vacío produce una entrada; se vuelcan en el orden en que se encolaron.

Clases de origen de la bandeja (el campo `source_kind` de la salida JSONL/WebSocket) que emiten las salvaguardas:

| Origen | Cuándo |
|---|---|
| `guardrail_hook` | un script `[[hook]]` salió con código distinto de cero (con stdout recortado no vacío) |
| `guardrail_validator` | un script `[[validator]]` salió con código distinto de cero (con stdout recortado no vacío) |

Estos dos valores permiten distinguir las inyecciones de salvaguardas de los demás orígenes que comparten la cola:
`skill_validator`, `schedule`, `monitor`, `background_job`, `webhook`, `tap_run`, `skill` e `inject`. Filtra el flujo JSONL/WebSocket
por `source_kind` para ver solo la salida de salvaguardas. Consulta [Servidor
WebSocket](../integration/01-websocket-server.es.md) para el esquema completo de salida estructurada.

---

## Consejos para escribir reglas

- **Empieza permisivo y aprieta con el tiempo.** Un `[[guard]]` erróneo bloquea trabajo real; un `[[validator]]` erróneo solo molesta.
  Prefiere validadores mientras iteras.
- **Usa `+used / -unused` para reglas condicionales, no `[[guard]]` separados.** Componer dos reglas con `when` es más claro
  que tres reglas sin historial.
- **Mantén los scripts rápidos.** Los de hooks y validadores corren de forma síncrona en el límite del turno; un script de 30 segundos es una
  pausa de 30 segundos. El límite de 300 s es un respaldo, no un objetivo.
- **stdout = el mensaje, stderr = depuración.** Si inyectas ruido, consume contexto del modelo y puede provocar
  otra respuesta. El aviso lo gestiona el sistema; no es una instrucción nueva del usuario. Sé preciso.
- **Comprueba primero el comportamiento del script.** Usa los ejemplos directos por stdin de arriba y después observa las inyecciones reales en la sesión. Por
  ejemplo, con el validador de declaración de validación instalado:

```bash
printf '%s\n' 'Reply with the single word Hello.' | octomind run developer --format jsonl \
  | jq 'select(.type == "injected") | select(.source_kind == "guardrail_validator")'
```

Esto comprueba los eventos de aviso, no si un guard denegó una herramienta. Los guards devuelven errores de herramienta en lugar de eventos inyectados de
hook o validador, y la elección de herramientas del modelo puede variar.

---

## Diferencias con las habilidades

| | Validadores de habilidades (`programming-rust`, etc.) | Salvaguardas (`[[validator]]`) |
|---|---|---|
| Origen | `<tap>/agents/<namespace>/skills/<name>/validate` | `.agents/guardrails.toml` (proyecto) |
| Disparo | habilidad activa y validación activada | declarado en el archivo de salvaguardas |
| Estado | activación automática de habilidades | cursor por validador en el registro de llamadas |
| Filtro | siempre que la habilidad esté activa | `roles` + `when` + `match` |
| Controlado por `[skills].auto_validation` | sí: la opción activa o desactiva los scripts validate | no: los validadores de salvaguardas siempre corren al final del turno |
| Envoltorio | `<validation skill="…">` | `<validation validator="…">` |

Comparten la ruta de la bandeja y el patrón de activación por fallo, pero viven en capas distintas: las habilidades se reutilizan
entre proyectos y las salvaguardas son política local del proyecto.

## Preguntas frecuentes

**¿Por qué no se cargó la regla?** En una sesión interactiva, un error de análisis desactiva entero el archivo escrito
(las ejecuciones no interactivas se niegan a arrancar). Revisa la sintaxis TOML, el escape de regex, las entradas `when` con signo y que los
nombres de pipes y validadores sean únicos. Empieza una sesión nueva e inspecciona la salida de depuración:

```bash
octomind config --log-level debug
octomind run developer
```

**¿Por qué no coincide una regla de denegación?** Su destino es un nombre de capacidad resuelto, no un nombre de herramienta. Usa el hook de propiedad
de arriba; las herramientas sin propietario necesitan un hook sin filtro u otro mecanismo de imposición. `has` comprueba la pertenencia a servidores de la
configuración, y un filtro `roles` coincide con la etiqueta del agente o su espacio de nombres.

**¿Por qué no hay aviso de un script?** Los hooks y validadores solo inyectan stdout no vacío con salida distinta de cero. Un tiempo agotado o un fallo
de arranque no inyecta avisos de reparación. Comprueba los permisos de ejecución y la ruta del script. El hijo directo se mata al
agotarse el tiempo; no se garantiza limpiar procesos descendientes.

**¿Las reglas generadas sobrescriben este archivo?** No. Un plugin puede registrar reglas para una sesión y Octomind las añade
después de las escritas. El plugin Besydr lo hace con sus reglas generadas, activadas por defecto; gestiónalas
con su comando `/learning evolution`. Consulta [Aprendizaje](13-learning.es.md).

## Referencia del código

| Superficie | Código |
|---------|--------|
| Esquema del archivo y coincidencia | [src/config/guardrails.rs](../../src/config/guardrails.rs) |
| Estado de sesión, propiedad e historial | [src/session/guardrails.rs](../../src/session/guardrails.rs) |
| Ejecución de pipes | [src/session/pipe.rs](../../src/session/pipe.rs) |
| Hooks y validadores | [src/session/hooks.rs](../../src/session/hooks.rs) |
| Orden de lotes y enrutado a la bandeja | [src/session/chat/response/tool_execution.rs](../../src/session/chat/response/tool_execution.rs), [src/session/inbox.rs](../../src/session/inbox.rs) |
| Reglas registradas por plugins | [src/session/guardrails.rs](../../src/session/guardrails.rs) (`sync_plugin_rules`) |

## Ver también

- [Habilidades](15-skills.es.md)
- [Herramientas locales](17-local-tools.es.md)
- [Eficiencia de tokens](16-token-efficiency.es.md)
- [Aprendizaje entre sesiones](13-learning.es.md)
- [Servidor WebSocket](../integration/01-websocket-server.es.md)
- [Referencia de configuración](../reference/03-config-reference.es.md)
