# Compresión del contexto y gestión de la ventana de contexto

Configura e inspecciona la compresión del contexto, que gestiona la ventana de las sesiones largas de Octomind con
plegados automáticos y límites de tarea. Un plegado es una pasada de compresión. Esta guía explica también el contexto que se conserva y la recuperación del archivo.

## Primeros pasos

La compresión está activada por defecto en `120000` tokens. Inicia una sesión e inspecciona su contexto con `/info`; usa `/done`
cuando termines una tarea y quieras comprimir su historial antes de la siguiente:

```bash
octomind run
```

```text
/info
/done
/info
```

## Visión general

A medida que las sesiones crecen, suben los costos de tokens y se llenan las ventanas de contexto. El sistema de compresión:

1. Vigila el uso de tokens frente a umbrales configurables
2. Decide si comprimir ahorraría dinero (economía consciente de la caché)
3. Vacía los intercambios antiguos en un resumen generado por IA y vuelve a inyectar la intención más reciente
4. Conserva el conocimiento crítico entre compresiones

Dos funciones trabajan junto a la compresión automática:

- **El techo de contexto**: el menor entre `max_session_tokens_threshold` (configuración raíz, por defecto `300000`) y la
  ventana utilizable del modelo de la sesión; al llegar a su margen de seguridad se pide un plegado forzado (ver [El techo estricto](#el-techo-estricto)).
- **Mantenimiento de la caché**: un subsistema opcional que mantiene caliente la caché de prompts durante la inactividad (ver [Mantenimiento de
  la caché](#configurar-el-mantenimiento-de-la-caché)).

## Configuración

```toml
# Root config field — the user half of the hard compression ceiling (0 = model window only)
max_session_tokens_threshold = 300000

[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000

# The baseline compression trigger, in absolute tokens (0 = compression disabled).
# Depth is NOT configured — it is computed per cycle from the measured session
# growth rate and the context ceiling.
threshold = 120000
plan = true

[compression.model]
name = "openai:gpt-5.6-luna"
reasoning_effort = "none"
max_tokens = 32000
max_retries = 1
retry_timeout = 30
request_timeout_seconds = 300
```

El ejemplo usa una anulación explícita del modelo de compresión; el nombre de fábrica es `octohub:auto`.

| Campo | Valor de fábrica | Propósito |
|-------|-----------------|---------|
| `compression.threshold` | `120000` | Disparador automático blando; `0` desactiva el plegado automático |
| `compression.idle` | `true` | Comprime antes de un mensaje nuevo cuando la caché de prompts ha caducado y eso ahorra dinero |
| `compression.plan` | `true` | Considera un plegado temprano una vez cuando un plugin avanza un plan existente a su siguiente tarea |
| `compression.knowledge_retention` | `25` | Máximo de entradas de conocimiento crítico en rotación |
| `compression.analysis_findings_max_tokens` | `6000` | Presupuesto de hallazgos retenidos; `0` desactiva este canal |
| `compression.attention.enabled` | `false` | Activa resúmenes PACT con atribución |
| `compression.attention.validator` | `true` | Valida la atribución del resumen |
| `compression.attention.telemetry` | `true` | Escribe diagnósticos locales de compresión |
| `compression.attention.governance.enabled` | `true` | Conserva y verifica el contexto de gobierno propiedad del runtime |
| `compression.attention.governance.verify_hash` | `true` | Verifica el gobierno antes de confirmar un plegado |

Completar un plan es una pista de momento, no una orden de plegar: siguen aplicándose las comprobaciones habituales de costo, enfriamiento y seguridad.
Una terminal interactiva muestra un aviso cuando se ejecuta esa comprobación temprana; el aviso no significa que haya habido plegado.
Empezar, revisar o terminar un plan no pide compresión. Pon `plan = false` para mantener la
política automática habitual sin esta pista; no cambia cómo gestiona los planes el plugin.

Para activar resúmenes PACT con atribución, define estas tablas después de los campos escalares de `[compression]`; sustituye las tablas
existentes en vez de definir la misma dos veces:

```toml
[compression.attention]
enabled = true
validator = true
telemetry = true

[compression.attention.governance]
enabled = true
verify_hash = true
```

Consulta la [Referencia de configuración](../reference/03-config-reference.es.md#compression) para todos los campos.

## Modelo de compresión

Octomind tiene dos propósitos de modelo persistentes: el principal `[model]` y
`[compression.model]`. El perfil de compresión hace tanto la decisión como la generación del resumen; no es
un tercer propósito de modelo. El perfil de fábrica usa `octohub:auto` y los campos omitidos heredan de `[model]`.

## Configurar el mantenimiento de la caché

Cuando te ausentas tras una respuesta de la IA, o mientras corre una herramienta larga, el TTL de la caché de prompts cuenta atrás y el siguiente turno
puede fallar la caché. El mantenimiento de la caché envía pings de precalentado (`max_tokens: 0`, solo lectura de caché, sin salida) contra una
instantánea congelada de la conversación. Pon este campo raíz antes de cualquier cabecera de tabla:

```toml
cache_keepalive_enabled = true  # opt in; shipped default is false
```

- Solo se hacen pings a modelos cuyo proveedor devuelva una política de mantenimiento de la caché; el runtime omite los demás.
- A través de `octohub:` el hub decide por vía: un ping va solo al proveedor que sirvió la conversación, y una
  vía (una ruta hacia un proveedor de modelos) que no se pueda precalentar responde con una respuesta de cero lecturas y costo cero, lo que termina
  el mantenimiento de la caché. Requiere
  octohub >= 0.16.3.
- El **intervalo de ping es 0.9 × el TTL de la marca de caché más reciente** (270s para la caché de conversación de 5m), no un valor
  de configuración.
- El número de pings de una espera se calcula por precio, no se configura. Un ping cuesta una lectura de caché del prompt; dejar
  caducar la caché cuesta reescribir la cola de la conversación (las herramientas y el prompt de sistema siguen calientes en su caché de 1h).
  El n-ésimo ping se envía solo mientras la probabilidad de que la espera termine en el siguiente intervalo supere costo del ping / reescritura
  ahorrada. Esa probabilidad se aprende por sesión de sus propias esperas (respuestas, trabajo en segundo plano como ejecuciones de tap o trabajos de shell o agente,
  y herramientas, cada uno por separado, con más peso a las recientes, incluidas las cortadas por salida o desconexión).
  Los pings no superan la espera más larga de ese tipo vista; la primera más larga paga una reescritura y amplía
  el registro. Cada presupuesto queda dentro del límite del alquiler de esquís `(cache_write − cache_read) / cache_read × tail share`;
  hasta medir tres esperas de un tipo se limita a dos pings.
- Un despertar programado conocido se cubre exactamente cuando compensa.
- No se envía ping cuando la siguiente petición va a comprimir o recortar la conversación: el prompt en caché no se
  volvería a leer.
- Un ping que falla la caché detiene el mantenimiento de la caché.
- Un ping que el proveedor limita por tasa (HTTP 429) detiene el mantenimiento de la caché de esa espera: la cuota se comparte con las peticiones
  reales.
- Los pings solo se lanzan cuando la instantánea tiene un mensaje en caché (si no, no hay nada que mantener caliente).
- Cada ping se cobra solo al costo de la sesión; no cuenta como llamada a la API ni como tokens de prompt.
- `/info` muestra los pings enviados, su costo y el último presupuesto con su base (arranque en frío, aprendido, despertar conocido,
  prefijo sustituido).

## Monitorización

Usa `/info` para ver las estadísticas de compresión. Valores ilustrativos tras tres plegados:

```text
compression
  runs               3 · 3 conversation
  messages removed   128
  tokens saved       45,000
  avg ratio          81.8%
```

- `runs`: recuento total, desglosado por tipo de compresión (solo si > 0).
- `messages removed`: mensajes vaciados acumulados en todas las compresiones.
- `tokens saved`: tokens recuperados acumulados.
- `avg ratio`: una heurística saturante, `tokens_saved / (tokens_saved + 10000)` en porcentaje, no una proporción de compresión
  literal.

Cuando existe, el bloque informa además los tokens de entrada y salida del modelo de compresión, el rendimiento y el costo. No
informa ahorro monetario; el ahorro de tokens por sí solo no demuestra que un plegado haya ahorrado dinero.

## Ajustar la compresión

Empieza con el umbral de fábrica. Si los resúmenes interrumpen contexto útil demasiado a menudo, súbelo en tu configuración:

```toml
[compression]
threshold = 100000
```

El techo de la ventana del modelo sigue limitando el margen disponible. Para desactivar los plegados automáticos en un flujo de sesiones cortas:

```toml
[compression]
threshold = 0
```

`/done` manual sigue disponible. La comprobación final del techo de contexto puede aún rechazar una petición demasiado grande.

## Solución de problemas

**La compresión no se dispara:**

- Comprueba que `compression.threshold` no sea cero y que se haya superado.
- Un `max_session_tokens_threshold` a cero quita el techo configurado; la ventana utilizable del modelo sigue aplicándose.
- Usa `/info` para ver el recuento de tokens actual frente a tus umbrales.

**Compresión demasiado agresiva:**

- Sube `compression.threshold`; la profundidad se calcula y no hay clave `target_ratio`.

**La compresión no reduce contexto repetido:**

- Revisa el perfil `[compression.model]` si produce resúmenes pobres
- Sube los umbrales para comprimir con menos frecuencia

**El contexto sigue superando el techo:** el runtime recorta los resultados de herramientas guardados demasiado grandes antes de pagar un plegado y
comprueba de nuevo el contexto materializado antes de enviarlo. Una petición actual protegida puede seguir siendo demasiado grande. Acórtala,
reduce la salida de herramientas o elige un modelo con más contexto utilizable; subir el umbral blando no lo arregla.

```text
/info
/loglevel debug
```

Los registros de depuración explican la elegibilidad de la línea de disparo, la viabilidad y la economía del plegado; `/info` muestra los resultados acumulados.

## Referencia de compresión

### Disparadores por tokens

La compresión es elegible cuando el contexto completo (mensajes + prompt de sistema + definiciones de herramientas + margen de seguridad) supera
la **línea de disparo**: `compression.threshold`, rebajada automáticamente cuando la ventana del modelo es pequeña para que aún quepan al menos 5
llamadas de API de crecimiento medido bajo el techo.

La compresión por inactividad no espera a la línea de disparo. Cuando envías un mensaje después de que haya caducado la caché de prompts
del modelo de la sesión, Octomind comprime primero si eso ahorra dinero. `compression.idle = false` o `threshold = 0` lo desactiva.

**Profundidad calculada.** Cuánto profundiza cada compresión no se configura. El controlador elige el objetivo de tokens tras comprimir
directamente de la dinámica medida de la sesión:

```text
target_after = fire_line − runway × growth
```

- `growth`: crecimiento medido del contexto completo por llamada a la API desde el último punto de control de compresión, incluidos resultados de herramientas e
  inyecciones del runtime; antes del primer plegado usa el crecimiento acumulado de toda la sesión, con el crecimiento de la salida como mínimo
- `runway`: la escalera autónoma por turno, `5 × 2^consecutive_compressions`

El objetivo se acota entre el tamaño más profundo y el más suave posibles (la proporción resultante siempre cae en **[2.0, 16.0]**)
y debe quedar al menos a 5 llamadas de crecimiento bajo la línea de disparo: una compresión que volvería a dispararse de inmediato se rechaza
antes de pagar una llamada. El efecto: una sesión caliente (mucho crecimiento, largo horizonte previsto) comprime a fondo y consigue un tramo
largo sin compresiones; una sesión que se apaga puede recibir un plegado más suave.

(La compresión forzada con `/done` salta el controlador y usa el 2.0x fijo y más suave: es un límite de tarea, así que no hay
dinámica de sesión que proyectar a la siguiente; ver [Forzada frente a
automática](#compresión-forzada-frente-a-automática).)

### El techo estricto

El techo de contexto es el menor entre `max_session_tokens_threshold` (configuración raíz, por defecto `300000`) y la ventana física del
modelo de la sesión menos el presupuesto reservado para la respuesta (`max_tokens`). Con la compresión automática activada, un plegado
se **fuerza** un margen de horizonte antes (cuando el recuento del contexto completo más 5 llamadas de crecimiento medido alcanza el
techo; el margen se aplica cuando se han medido al menos 5 llamadas desde el último plegado; antes solo cuenta el techo
sin margen) para que las siguientes rondas no rebasen la ventana. Un plegado forzado salta el control de amortización, el
enfriamiento por fallo y el veto del modelo de compresión, corre en línea y usa la proporción más profunda permitida (**16.0x**). Si la
propia llamada de plegado falla dentro del margen, el error aparece en la petición en vez de reintentarse ronda tras ronda.

### Línea de disparo y horizonte adaptativos

Dentro de un turno autónomo, cada compresión correcta incrementa `consecutive_compressions`. La línea blanda de disparo
sigue `ceiling − (ceiling − threshold) × 0.75^k` (cada plegado suma un cuarto del margen que queda bajo el techo
estricto) y el horizonte tranquilo deseado sigue `5 × 2^k` llamadas a la API: 5, 10, 20, 40, etc. Un turno real nuevo del usuario
reinicia `k`; `/done` forzado también lo reinicia tras el plegado. Los rechazos que ya costaron una llamada fijan un enfriamiento sin subir la línea de disparo.

Antes de aplicar el tope del techo, la línea se sube al menos a la última marca posterior a una compresión más cinco llamadas de
crecimiento medido. El tope del techo puede bajarla por debajo del umbral configurado. Si el rango está vacío o ni un plegado de `16.0x`
quedaría útilmente bajo la línea, la función retorna sin hacer ninguna llamada de pago. Un plegado en segundo plano rechazado, fallido,
cancelado o descartado fija por separado `fold_cooldown_until_call` durante un horizonte; el techo estricto
salta ese enfriamiento.

### Control de amortización

Tras la línea de disparo, un plegado tiene que ahorrar más de lo que cuesta. Hay dos casos:

- **Límite de turno real** (entre un mensaje del usuario y su primera llamada a la API): tras las comprobaciones de elegibilidad y viabilidad,
  el control económico acepta el plegado sin exigir amortización.
- **A mitad de turno**: el plegado debe amortizarse con el trabajo que predice el ritmo propio de la sesión.

```text
expected_calls = (median_calls_per_turn − calls_this_turn)⁺ + median_calls_per_turn × turns_seen
                 (never below calls_this_turn; first turn: calls_this_turn)
fold iff expected_calls ≥ runway
     and (current − target_after) × cache_read × expected_calls
         ≥ sent × folder_input + summary × folder_output + target_after × cache_write
```

- `median_calls_per_turn` sale de los últimos 16 turnos reales completados (`turn_call_counts`); `turns_seen` es el
  número de turnos registrados en ese historial acotado, usado como estimación de trabajo futuro.
- `runway` es la escalera autónoma (5, 10, 20 … por plegado consecutivo dentro del turno), así que cada plegado adicional en un turno necesita un
  horizonte previsto más largo.
- La línea de disparo es también una escalera por turno hacia el techo: el k-ésimo plegado consecutivo correcto en un turno la deja
  en `ceiling − (ceiling − threshold) × 0.75^k`, con tope de un margen de seguridad bajo el techo, así que un único turno largo obtiene
  120k → 165k → 199k → 224k de margen bajo un techo de 300k en lugar de volver a plegar en la misma marca. Un turno real del usuario
  reinicia el nivel.
- El cálculo de amortización usa la contabilidad del proveedor cuando existe y, si no, pesos internos conservadores de respaldo.
- `sent` se estima como el 45% del rango comprimible; `summary` como ese rango dividido por 16, limitado por
  el presupuesto de salida del modelo de compresión cuando no es cero.

Estas estimaciones guían los plegados a mitad de turno; no saben cuántas llamadas necesitará realmente la tarea.

### Plegados en segundo plano

Un plegado automático fuera del margen del techo no bloquea al agente. El prompt se construye con el rango vaciado, la
llamada de decisión y resumen corre en una tarea aparte y el agente sigue trabajando; el resumen se aplica en un límite de ronda
posterior, y solo al rango exacto del que se calculó (una huella de contenido de los mensajes vaciados: un rango
cambiado descarta el resumen). Hay un único plegado en vuelo.

- **Fin de turno**: un plegado terminado se aplica antes de guardar la sesión (solo sustituye, nunca continúa por sí mismo). Uno que aún
  corre queda aparcado y se recoge en la siguiente ronda; el fin de turno no lo espera. Cuando una ejecución de un solo uso sale
  antes, Octomind entrega el plegado a un proceso hijo para que una reanudación posterior pueda recogerlo.
- **Margen del techo**: se espera el plegado pendiente y su resultado se aplica sin veto; si no hay ninguno, el
  disparador corre en línea y forzado (ver [El techo estricto](#el-techo-estricto)).
- **Enfriamiento por fallo**: un plegado que falla, se cancela o se descarta suspende los intentos no forzados durante un horizonte de llamadas
  (5, 10, 20… en la escalera) en vez de reintentar en la siguiente ronda. Un modelo de compresión lento o roto recibe por tanto
  un intento por horizonte, nunca uno por llamada.

### Compresión forzada frente a automática

El comando `/done` dispara la **compresión forzada**, que se comporta distinto de la automática:

| Comportamiento | Forzada (`/done`) | Automática |
|----------|------------------|-----------|
| Enfriamiento por fallo | Se salta | Se aplica fuera del margen del techo |
| Control de amortización | Se salta | Se impone fuera del margen del techo |
| Comprobación de viabilidad ("no bajará del umbral") | Se salta | Se impone fuera del margen del techo |
| Veto de la IA | Forzada: la IA no puede negarse | La IA puede negarse fuera del margen del techo |
| Mín. de mensajes de conversación | 3 | 5 normalmente; 3 cuando lo fuerza el techo |
| Proporción de compresión | La más suave fija, `2.0x` | Calculada con el crecimiento y el horizonte, acotada a `2.0x`–`16.0x`; los plegados de techo usan `16.0x` |
| Contador de plegados consecutivos tras éxito | Se reinicia a 0 | Se incrementa |
| Propósito | Límite de sesión: pizarra limpia | Optimización de costo a mitad de sesión |

Fíjate en que `/done` es **menos** agresivo en proporción que una compresión automática de alta presión: usa la proporción
fija más suave (2.0x) sin ajuste adaptativo. Su carácter de «pizarra limpia» viene de saltarse los controles y reiniciar
`consecutive_compressions` a 0 registrando el tamaño real del contexto tras comprimir, así que la siguiente tarea empieza
sin deuda de compresión acumulada, no de una proporción mayor.

### Conservación de habilidades

Las habilidades inyectadas en el contexto se tratan distinto según el disparador:

| Disparador | Cómo se conservan las habilidades |
|---------|----------------------------|
| Automático (por umbral) | Se conservan todas las activas: su contenido sigue en el contexto |
| `/done` (forzado) | No se conserva ninguna habilidad inyectada, incluidas las cargadas por entorno |
| `skill(forget)` | Sin compresión inmediata: la habilidad sale de la lista activa y su contenido obsoleto se excluye de forma natural en la siguiente compresión automática |

**Por qué `/done` es distinto:** marca un límite de tarea. La siguiente empieza desde un estado comprimido limpio y activa
o inyecta solo las habilidades que necesita.

**Por qué `skill(forget)` no fuerza la compresión:** no hace falta comprimir de inmediato. El contenido de la habilidad olvidada
desaparece en la siguiente compresión automática, porque ya no está en la lista activa.

### Conservación del contexto

La selección del rango es estructural. El ancla que se mantiene es el último mensaje del preámbulo inmutable justo antes del primer
mensaje que plantea la tarea; el andamiaje de sistema, bienvenida e `<instructions>` queda fuera del vaciado, mientras que las tareas antiguas del usuario,
los resúmenes anteriores y los envoltorios de continuación previos pueden plegarse en el nuevo resumen.

La compresión automática conserva byte a byte el intercambio vivo. Cuando lo más reciente es una petición nueva del usuario, mantiene la
respuesta del asistente anterior más esa petición y los mensajes de control intermedios. A mitad de tarea, mantiene el último
paso del asistente y el tráfico de herramientas que le sigue. `/done` es la excepción deliberada y puede plegar todo el límite de tarea.

El rango vaciado se sustituye por los mensajes de habilidades activas conservadas, el resumen generado y, cuando hace falta, un sobre
de continuación con la respuesta exacta anterior del asistente y la petición del usuario. El resumen conserva las tareas antiguas del usuario y el
plan activo. La compresión automática normal requiere al menos cinco mensajes de conversación en el rango candidato; los plegados
forzados (incluidos `/done` y los de techo), tres.

### Archivo sin pérdidas y recuperación

Puedes recuperar el texto comprimido. Los mensajes vaciados se escriben en archivos JSONL por sesión y (cuando la maquinaria
PACT de atención y gobierno está activa; el gobierno lo está por defecto) cada vaciado escribe además un índice auxiliar de
**ID de bloque** direccionados por contenido (`b:<hex>`). El resumen vivo cita identificadores de sesión estables como `block17`. Los plegados
repetidos reutilizan el mismo identificador para el mismo bloque; recall sigue verificando el bloque subyacente y acepta los ID canónicos
de resúmenes antiguos. El archivo y su mapa de nombres local de sesión quedan en disco.

Con la **herramienta `recall`**, el modelo pasa hasta 2 ID de bloque citados por llamada y recibe su texto original
con etiquetas de rol (sin espacios alrededor). El contenido recuperado llega como un resultado normal de herramienta (añadido al
final, sin reescribir nunca el historial) y está sujeto al `mcp_response_tokens_threshold` global. Si la sesión aún no tiene registro de
bloques, o el ID es desconocido, la herramienta devuelve un error en vez de adivinar o recorrer un archivo no citado.

Por ejemplo, el modelo llama a `recall` con un ID de bloque real copiado del resumen actual:

```json
{"ids": ["block17"]}
```

El ID de ejemplo muestra el formato y debe sustituirse. Los archivos están en `sessions/archive/<session-name>/`, con
mensajes en `<compression-id>.jsonl` y auxiliares `.blocks.jsonl`. Con atención o gobierno activos, los plegados opcionales se abortan
si falla la verificación del archivo; los forzados pueden seguir tras un fallo de almacenamiento, con recall no disponible en ese
ciclo. Un fallo de verificación del gobierno nunca se salta.

### Retención de conocimiento

Cada compresión puede extraer conocimiento crítico (decisiones, restricciones, preferencias). Las entradas nuevas se añaden y la
lista se recorta por FIFO a las N más recientes (configurable con `knowledge_retention`, por defecto 25): las más antiguas se descartan
al superar el límite. Aparte, `analysis_findings_max_tokens` (por defecto `6000`) acota los hallazgos retenidos por
relevancia, actualidad y diversidad; `0` desactiva ese canal.

**Aprendizaje intermedio.** Octomind avisa a cada plugin antes de que un plegado descarte mensajes y después de aplicarlo. Con el plugin
Besydr, cada compresión automática correcta puede iniciar una extracción de lecciones de los mensajes previos al plegado, así que los turnos que el plegado descarta
también enseñan, incluso en una ejecución autónoma de una sola vez, que tiene un único mensaje de usuario por mucho que trabaje. Es
asíncrono y nunca bloquea la compresión. Consulta [Aprendizaje](13-learning.es.md).

## Referencia del código

- [Valores predeterminados](../../config-templates/default.toml)
- [Disparador y plegados en segundo plano](../../src/session/chat/conversation_compression/mod.rs)
- [Cálculos del controlador](../../src/session/chat/conversation_compression/decision.rs)
- [Archivo y sustitución del contexto](../../src/session/chat/conversation_compression/apply.rs)
- [Política de mantenimiento de la caché](../../src/session/cache_keepalive.rs)

## Ver también

- [Referencia de configuración](../reference/03-config-reference.es.md)
- [Herramientas MCP y recall](07-mcp-tools.es.md)
- [Aprendizaje](13-learning.es.md)
- [Eficiencia de tokens](16-token-efficiency.es.md)
