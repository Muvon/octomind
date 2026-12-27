# Salida estructurada: JSON Schema y JSONL para respuestas de LLM

Usa esta guía para consumir la actividad de una sesión de Octomind como JSONL y pedir al modelo respuestas con forma de JSON Schema. Las
respuestas salen en un formato legible por máquina, pensado para scripts y clientes.

Las dos opciones hacen cosas distintas: `--format jsonl` imprime lo que hace la sesión como eventos JSON; `--schema`
pide al modelo que responda con la forma de tu JSON Schema. WebSocket y ACP exponen la actividad con sus propios protocolos.

## Primeros pasos con JSONL

El comando `run` admite la opción `--format` con dos valores:

- `plain`: salida de terminal para personas (por defecto).
- `jsonl`: un objeto JSON por línea (JSON Lines) en stdout.

Cualquier otro valor lo rechaza el analizador de argumentos antes de que empiece la sesión.

`--format jsonl` pone Octomind en modo no interactivo: lee el prompt de **stdin** y emite la
sesión como JSONL.

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

Omitir la etiqueta usa el valor predeterminado configurado (de fábrica `assistant`):

```bash
echo "Summarize recent changes" | octomind run --format jsonl
```

Notas:

- Entre los subcomandos que sirven sesiones, `--format` es de `run`; `server` y `acp` usan sus protocolos. El
  comando `workflow` también acepta `--format`, donde solo `jsonl` produce eventos en stdout.
- En ejecuciones normales de una sola vez, `--format` requiere stdin por tubería. Sin `--format`, un stdin redirigido también inicia una
  ejecución no interactiva con salida plana. Una tubería vacía se rechaza. `--format jsonl --daemon` puede arrancar sin
  prompt inicial cuando stdin es una terminal.
- El valor predeterminado es `assistant` (un agente de tap del tap integrado `muvon/tap`); la configuración de fábrica
  trae además los roles locales `task_refiner`, `task_researcher` y `reduce`. (Consulta la [Referencia de la
  CLI](../reference/01-cli-reference.es.md) para las opciones completas y [Roles](06-roles.es.md) para los nombres.)

## Qué contiene el flujo JSONL

Cada línea contiene un objeto JSON. Los eventos de sesión usan `type`. Un comando de barra enviado por una tubería
puede devolver en su lugar un resultado con `command_type` en el nivel superior. La tabla recoge los eventos de
sesión.

| `type` | Significado | Campos clave |
|--------|---------|-----------|
| `assistant` | Texto de respuesta del asistente | `content`, `session_id` |
| `thinking` | Razonamiento del modelo (separado de la respuesta) | `content`, `session_id` |
| `tool_use` | El agente va a llamar una herramienta | `tool`, `tool_id`, `server`, `params`, `session_id` |
| `tool_result` | Resultado de una llamada | `tool`, `tool_id`, `server`, `content`, `success`, `session_id` |
| `cost` | Contabilidad de tokens y costo | `session_tokens`, `session_cost`, `input_tokens`, `output_tokens`, `cache_read_tokens`, `cache_write_tokens`, `reasoning_tokens`, `session_id` |
| `status` | Estado o información no crítica | `message`, `session_id?`, `data?` |
| `error` | Mensaje de error | `message`, `request_id?` |
| `retry` | Se va a reintentar una llamada al modelo que falló; el turno no ha terminado | `purpose`, `provider`, `model`, `attempt`, `max_retries`, `delay_ms`, `reason`, `message`, `session_id?` |
| `mcp_notification` | Notificación reenviada de un servidor MCP | `server`, `method`, `params`, `tool_id?` |
| `skill` | Evento del ciclo de vida de una habilidad (`activate` / `use` / `forget`) | `action`, `name`, `trigger?`, `session_id` |
| `evolution` | Evento del ciclo de vida de un comportamiento generado | `action`, `id`, `name`, `kind`, `state`, `scope`, `session_id` |
| `injected` | Un mensaje que no es del usuario inyectado en el bucle (programación, monitor, agente o trabajo en segundo plano, ejecución de tap, habilidad, webhook, salvaguarda, …) | `source_kind`, `source_label`, `content`, `session_id` |

`session_cost` es siempre un número. Una solicitud cuyo precio no se conoce cuenta como `0`, y el evento lleva entonces
`unpriced: true`.

El transporte WebSocket envía además `ack` por cada trama de cliente válida, con correlación de petición e identificadores de
sesión. Un `run --format jsonl` por tubería no tiene trama WebSocket entrante que confirmar.

Eventos ilustrativos de una ejecución `jsonl` (un objeto por línea física):

```jsonl
{"type":"status","message":"Session created: my-session","session_id":"my-session"}
{"type":"tool_use","tool":"mcp","tool_id":"call_abc","server":"runtime","params":{"action":"list"},"session_id":"my-session"}
{"type":"tool_result","tool":"mcp","tool_id":"call_abc","server":"runtime","content":"No MCP servers configured or registered.","success":true,"session_id":"my-session"}
{"type":"assistant","content":"No additional MCP servers were found.","session_id":"my-session"}
{"type":"cost","session_tokens":1234,"session_cost":0.0,"input_tokens":1000,"output_tokens":200,"cache_read_tokens":30,"cache_write_tokens":4,"reasoning_tokens":0,"session_id":"my-session"}
```

Para emitir cada mensaje del asistente, filtra con `jq` (instala `jq` aparte):

```bash
echo "Summarize recent changes" | octomind run --format jsonl \
  | jq -r 'select(.type == "assistant") | .content'
```

Para obtener solo el último mensaje del asistente de una ejecución de una sola vez terminada, recoge los eventos y elige el último:

```bash
printf '%s\n' 'Summarize recent changes' | octomind run --format jsonl \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content // empty'
```

Esto espera a EOF, así que en sesiones daemon usa el filtro en streaming. Comprueba el estado de salida del productor además de los
eventos `error`; los fallos anteriores a la inicialización de la sesión pueden salir por stderr.

### Comandos de barra por tubería

Usa ambos campos para clasificar las líneas. Para una sesión nueva `notes` con una solicitud al modelo, este
ejemplo imprime `assistant`, `cost`, `cost` y luego `list` y `effort`.

```bash
echo 'hello' | octomind run --format jsonl --name notes > notes.jsonl
jq -r '.type // .command_type' notes.jsonl
echo '/list' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
echo '/effort' | octomind run --format jsonl --resume notes | jq -r '.type // .command_type'
```

Ambos comandos terminan tras imprimir el resultado, así que no esperes un evento `cost` al final. WebSocket entrega
los resultados en `status.data`. Aquí se muestran solo algunos campos de los resultados de la CLI:

```jsonl
{"command_type":"list","sessions":[{"name":"notes"}],"total_sessions":1}
{"command_type":"effort","new_effort":"medium","changed":false}
```

### Cómo leer el costo total de la sesión

Una ejecución única puede emitir otro evento `cost` al salir. Lee el archivo hasta el final y toma el último valor de
`session_cost` de cada `session_id`. No sumes los valores acumulados. Para la única sesión del ejemplo basta este
filtro:

```bash
jq -s 'map(select(.type == "cost")) | last.session_cost // empty' notes.jsonl
```

Si la solicitud cuesta 0,01 USD, dos lecturas de `0.01` siguen indicando un total de 0,01 USD. Tras `--resume`,
resta el total anterior para estimar el costo del nuevo turno (`0.02 - 0.01 = 0.01` USD).

## Imposición de esquema (`--schema`)

Guarda este esquema como `todos.schema.json`:

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["todos"],
  "properties": {
    "todos": {"type": "array", "items": {"type": "string"}}
  }
}
```

Pasa el archivo a `octomind run` para pedir respuestas con esa forma:

```bash
printf '%s\n' 'List three follow-up tasks for a completed deployment' | octomind run --format jsonl --schema todos.schema.json
```

- El esquema se adjunta a las peticiones al modelo durante todo el proceso, incluidos los seguimientos tras herramientas y turnos de daemon.
  Los eventos de actividad conservan su forma exterior; una cadena `assistant.content` lleva la respuesta del modelo.
- El proveedor de tu modelo debe indicar que admite salida estructurada; si no, la ejecución falla al arrancar. Esa indicación
  viene de la biblioteca de proveedores con la que se compila Octomind; no garantiza que todas las rutas impongan el esquema.
- Igual que `--model`, el esquema es una **anulación en ejecución**: no se guarda con la sesión, así que pásalo de nuevo al
  reanudar.
- El archivo debe analizarse como JSON y tener un objeto en la raíz; Octomind no compila el esquema completo al cargar. Hay un
  ejemplo listo en [`config-templates/todos.schema.json`](../../config-templates/todos.schema.json).
- `--schema` existe solo en `octomind run`: los mensajes de inicio de sesión de WebSocket y ACP no aceptan esquema.

Una respuesta correcta con forma de esquema sigue envuelta como evento:

```json
{"type":"assistant","content":"{\"todos\":[\"Check logs\",\"Verify health\",\"Record the release\"]}","session_id":"deployment"}
```

Decodifica la respuesta aparte de su sobre de evento:

```bash
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -sr '[.[] | select(.type == "assistant")][-1].content | fromjson'
```

Al reanudar, vuelve a aportar el esquema:

```bash
printf '%s\n' 'List remaining tasks' | octomind run --name deployment --format jsonl --schema todos.schema.json
```

Valida las respuestas contra tu esquema en tu propia aplicación. La comprobación al arrancar y el análisis JSON no garantizan
que cada respuesta cumpla el esquema.

La compresión lo comprueba aparte: si el proveedor dice que impone esquemas con ese modelo, la compresión envía un esquema
JSON estricto; si no, pide XML y lo analiza en local. Consulta [Compresión
del contexto](08-compression.es.md) para la configuración.

## Clientes bidireccionales

Arranca cualquiera de los modos de servidor para un cliente que necesite enviar más turnos:

```bash
octomind server --host 127.0.0.1 --port 8080
```

O deja que un cliente ACP lance:

```bash
octomind acp
```

WebSocket usa la misma familia de eventos que JSONL. Envía una trama de sesión, espera su estado y después envía un mensaje de usuario:

```jsonl
{"type":"session","request_id":"create-1","session_id":"deployment"}
{"type":"message","request_id":"turn-1","session_id":"deployment","content":"Summarize the deployment status"}
```

Un `ack` confirma que se aceptó una trama válida, no que su trabajo haya terminado. Usa `request_id` para correlacionar confirmación y error
y `session_id` para los eventos de sesión. Las conexiones de navegador requieren un `--allow-origin` que coincida:

```bash
octomind server --allow-origin http://localhost:3000
```

ACP traduce la actividad a actualizaciones de sesión nativas y admite peticiones `_octomind/command`. Consulta [Integración con
editores](12-editor-integration.es.md) para una carga de comando completa. Ninguno de los dos transportes acepta un esquema al crear
la sesión.

## Preguntas frecuentes

**¿Por qué la respuesta sigue siendo una cadena?** `--schema` da forma a la respuesta dentro de `assistant.content`; analiza esa cadena como
JSON. El sobre del evento no cambia.

**¿Por qué el arranque rechaza mi esquema?** Comprueba que el archivo sea legible, JSON válido y un objeto en el nivel superior. Si
el modelo no informa compatibilidad con salida estructurada, elige uno compatible con `--model`.

**¿Por qué una tubería pareció tener éxito si Octomind falló?** En Bash, activa `pipefail` para que un filtro posterior no
oculte un productor que falla:

```bash
set -o pipefail
printf '%s\n' 'List deployment follow-up tasks' | octomind run --format jsonl --schema todos.schema.json \
  | jq -c 'select(.type == "assistant")'
```

## Referencia del código

- [CLI y stdin](../../src/commands/run.rs)
- [Cargas de eventos](../../src/protocol.rs)
- [Carga del esquema y comprobación de capacidad](../../src/session/completion.rs)
- [Selección JSON/XML en compresión](../../src/session/chat/conversation_compression/ai.rs)

## Ver también

- [Referencia de la CLI](../reference/01-cli-reference.es.md)
- [Flujos de trabajo](09-workflows.es.md)
- [Compresión del contexto](08-compression.es.md)
- [Integración con editores](12-editor-integration.es.md)
- [Servidor WebSocket](../integration/01-websocket-server.es.md)
