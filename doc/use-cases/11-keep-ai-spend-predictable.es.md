# Poner puntos de control de gasto en cada tarea

Define puntos de control de gasto por petición y por sesión en cada tarea para que todas las tareas de agente tengan un costo visible y
predecible en Octomind.

## El problema

Empiezas una tarea pequeña, dejas al agente trabajando y descubres que los reintentos y las continuaciones de herramientas costaron más de lo que
esperabas. Un único saldo de cuenta no dice qué petición causó la subida. Necesitas un umbral de petición,
un punto de control de sesión y una forma de comparar los costos de cada tarea.

## Qué vas a preparar

- [Umbrales de gasto e inspección de la configuración](../reference/03-config-reference.es.md).
- [Perfiles de modelo por rol](../usage/06-roles.es.md) y [asignaciones de modelo por tap](../integration/04-tap-system.es.md).
- [`/usage`, `/info` y `/report`](../reference/02-session-commands.es.md) para la contabilidad de cuenta y sesión.
- [Ajustes de mantenimiento de la caché](../usage/08-compression.es.md) que evitan pings en reposo en este ejemplo.
- Una [herramienta local](../usage/17-local-tools.es.md) para un punto de control pequeño y observable tras herramientas.

## Requisitos previos

Usa un shell Unix con Python 3.11 o posterior. El ejemplo usa `octohub:auto` y tu inicio de sesión de Octomind.
Git es necesario la primera vez que se resuelve un tap. Comprueba cada requisito:

```bash
octomind --version
octomind login
python3 --version
git --version
```

Si ya iniciaste sesión, te lo indica. No hace falta ningún servidor MCP externo: crearás la única herramienta de
proyecto que usa el recorrido.

## Pasos

### 1. Crear una configuración aparte para el ejercicio

Mantén abierta esta terminal durante los pasos. La anulación de entorno elige una configuración generada completa bajo
el proyecto de demostración; no mueve tu inicio de sesión guardado. Los archivos de configuración de ese directorio se fusionan.

```bash
mkdir "$HOME/octomind-spend-demo"
cd "$HOME/octomind-spend-demo"
mkdir -p .agents/tools spend-tap/agents/spend-brief
export OCTOMIND_CONFIG_PATH="$PWD/.octomind-config/config.toml"
octomind config --validate
octomind config --show
```

### 2. Definir los puntos de control y perfiles de modelo

Guarda el bloque completo como `.octomind-config/90-budget.toml`. Las claves raíz deben ir antes de cualquier cabecera de tabla.
Los valores en USD son umbrales del ejercicio, no estimaciones de lo que costará una tarea concreta.

La línea `plugins` sustituye la entrada `besydr` generada por una desactivada: el plugin hace sus propias llamadas al modelo, que
se mezclarían en la comparación. Las entradas se fusionan por `name` y gana la última.

El umbral de sesión pregunta si continuar cuando el costo acumulado desde su último punto de control alcanza $1.
Aceptar reinicia ese punto. El umbral de petición detiene la ejecución en un límite comprobado una vez acumulados $0.10
desde que empezó la petición actual del usuario. Poner cualquiera en `0.0` lo desactiva.

```toml
max_session_spending_threshold = 1.0
max_request_spending_threshold = 0.10
cache_keepalive_enabled = false
auto_capabilities = false
plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]

[model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 1024
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[taps]
"spend-brief" = "octohub:auto"

[[roles]]
name = "budget"
system = "Answer briefly. When asked to call budget_probe, call it once and report its result."
welcome = "Budget exercise ready."

[roles.model]
name = "octohub:auto"
reasoning_effort = "medium"
max_tokens = 512
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

### 3. Añadir un agente de tap con su propia asignación de modelo

Guarda `spend-tap/agents/spend-brief/default.toml`. Es un tap local que escribes tú, así que no se supone ningún agente remoto sin publicar.
Su manifiesto omite un perfil de modelo de rol: la asignación `[taps]` de arriba elige su nombre de modelo y hereda los demás
parámetros del perfil principal. El rol simple `budget` tiene en cambio su perfil de 512 tokens de salida.

```toml
[[roles]]
name = "spend_brief"
system = "Give concise answers. Use budget_probe once when the user requests it."
welcome = "Brief-answer exercise ready."

[roles.mcp]
server_refs = ["core"]
allowed_tools = ["core:*"]
```

Registra el tap y valida. Una anulación `--model` en ejecución gana a la selección por rol; el nombre de modelo del rol gana a
la asignación del tap; la asignación del tap gana al nombre del modelo principal. Ambos ejemplos usan la pasarela con sesión iniciada.

```bash
octomind tap tutorial/spend ./spend-tap
octomind config --validate
```

### 4. Instalar el sondeo del punto de control

Este script no tiene dependencias externas. Su nombre de archivo pasa a ser el de la herramienta bajo el servidor sintético `local`.
La primera petición al modelo puede pedir esta herramienta; procesar su resultado llega a las comprobaciones de gasto antes de otra
llamada al modelo.

```bash
cat > .agents/tools/budget_probe <<'EOF'
#!/usr/bin/env python3
# @description Return a fixed marker for the spending checkpoint exercise.

print("PROBE OK")
EOF
chmod +x .agents/tools/budget_probe
.agents/tools/budget_probe
octomind run budget
```

### 5. Comparar el uso de la cuenta con peticiones individuales

Envía cada línea por separado y espera la respuesta antes de la siguiente. `/usage` obtiene el gasto y las cuotas de tu cuenta de Octomind;
no es un total por sesión ni resume facturas de cuentas de proveedores independientes.
`/info` incluye costo y tokens de la sesión. `/report` lee el registro de la sesión y agrupa costos y uso de herramientas por petición.

Busca las dos peticiones en el informe. Los importes exactos dependen de la contabilidad real del proveedor; no se espera
una cifra fija. El mantenimiento de la caché está desactivado y el plugin Besydr apagado para esta comparación aislada.

```text
/mcp full
/usage
Call budget_probe once, then report its result in one sentence.
Explain the difference between a request threshold and a session threshold in two sentences.
/info
/report
/exit
```

### 6. Observar un umbral de petición bajo

Guarda `.octomind-config/99-probe.toml`. Su nombre posterior anula el umbral de petición del paso 2.
Este umbral positivo diminuto hace que la primera ronda de herramientas con costo sea candidata a detenerse antes de su continuación.
No hace gratis la primera llamada al modelo ni la limita de antemano.

```toml
max_request_spending_threshold = 0.000000001
```

Empieza una sesión nueva para que se cargue la configuración:

```bash
octomind config --validate
octomind run budget
```

Si la primera llamada registra costo positivo y llama la herramienta, busca
`REQUEST SPENDING THRESHOLD EXCEEDED` y el aviso de continuación cancelada. Una respuesta solo de texto o un registro de costo
cero no demuestran que se disparara el punto de control. Inspecciona el esquema de la herramienta y repite la petición explícita.

```text
Call budget_probe exactly once. Wait for its result before answering.
/report
/exit
```

### 7. Restaurar el umbral de petición de trabajo

Sustituye `.octomind-config/99-probe.toml` por este documento de anulación raíz completo:

```toml
max_request_spending_threshold = 0.10
```

Ejecuta el agente de tap para una tarea no interactiva. El argumento opcional es un nombre de agente; el mensaje llega por stdin.

```bash
printf '%s\n' 'Call budget_probe once and report its result.' | octomind run spend-brief --format plain
```

## Comprobar que funciona

Valida la configuración fusionada y después inspecciona los ajustes guardados y el resumen de arranque:

```bash
octomind config --validate
python3 -c 'import tomllib; print(tomllib.load(open(".octomind-config/99-probe.toml", "rb")))'
octomind config --show
```

Busca una configuración válida y `max_request_spending_threshold` igual a `0.1` en la salida de Python.
`config --show` es un resumen seleccionado, no un volcado TOML completo: no imprime todos los campos de presupuesto ni de mantenimiento de la caché.
Con una ruta de configuración propia, la ruta mostrada puede seguir siendo la predeterminada; sigue usando la ruta exportada arriba.
El aviso de umbral del paso 6 es la comprobación de comportamiento, y `/report` aporta los costos observados.

Estos umbrales usan los costos ya registrados en los puntos de control. Las peticiones en curso pueden pasarse, y una sola respuesta
final puede no llegar a una comprobación de continuación. No son reservas prepagadas por tarea. El trabajo en segundo plano de un plugin
y los servicios externos independientes tampoco forman parte de un tope compartido.

## Variaciones

- Con tu propia credencial de OpenAI, comprueba `test -n "$OPENAI_API_KEY"` y usa `openai:gpt-5.6-sol` como nombre del modelo del
  rol o en la asignación `"spend-brief"`. Sigue la [preparación del proveedor](../usage/04-providers.es.md); compara los informes medidos.
- Quita la anulación `plugins` para volver a ejecutar el plugin Besydr en tareas que necesiten comprobaciones de finalización e incluye
  sus llamadas al modelo en tu comparación de gasto. Ver [Supervisor](../usage/14-supervisor.es.md).
- Activa `cache_keepalive_enabled = true` solo si quieres refrescos de caché en proveedores compatibles; el presupuesto de pings se
  deriva del precio del modelo y se detiene por sí mismo. Se omiten los proveedores sin política de mantenimiento de la caché.

## Solución de problemas

**La factura supera el umbral.** La comprobación usa el costo acumulado, no una cotización de la siguiente petición. Baja el umbral,
reduce los límites de salida e inspecciona las continuaciones de herramientas y los servicios aparte. No lo uses como tope de facturación del proveedor.

**El tap usa un modelo distinto al esperado.** Comprueba el rol resuelto con `/role` y `/info`. El perfil de modelo de rol del
manifiesto puede anular `[taps]` y `--model` puede anular ambos. Las asignaciones de tap aceptan solo cadenas de nombre de modelo.

**No hay uso de cuenta.** Vuelve a ejecutar `octomind login` si `/usage` informa que no has iniciado sesión. Las claves de proveedor
independientes pueden ejecutar sesiones sin cuenta de Octomind, pero sus facturas quedan fuera de este comando.

**El mantenimiento de la caché no envía pings.** Requiere un proveedor elegible, una instantánea de conversación usable y tiempo en reposo
suficiente antes del límite finito. Activarlo no garantiza aciertos de caché ni ahorro; compara los informes reales de sesión.

## Ver también

- [Referencia de configuración](../reference/03-config-reference.es.md)
- [Roles](../usage/06-roles.es.md)
- [Sistema de taps](../integration/04-tap-system.es.md)
- [Comandos de sesión](../reference/02-session-commands.es.md)
- [Compresión y mantenimiento de la caché](../usage/08-compression.es.md)
- [Herramientas locales](../usage/17-local-tools.es.md)
- [Proveedores](../usage/04-providers.es.md)
