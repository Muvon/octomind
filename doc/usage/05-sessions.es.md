# Sesiones: reanudar y conservar las conversaciones del agente

Inicia, reanuda e inspecciona desde la terminal las conversaciones con el agente de IA Octomind y consérvalas entre
ejecuciones. La guía cubre también las ejecuciones por tubería, el funcionamiento en segundo plano, los ajustes guardados y las entradas para clientes
ACP y WebSocket.

## Iniciar sesiones

```bash
# Default agent (assistant)
octomind run

# A tap agent from the registry
octomind run developer

# Read-only session: only tools marked read-only run
octomind run developer --readonly

# Named session
octomind run --name feature-auth

# Main-purpose model override
octomind run -m anthropic:claude-sonnet-4-6
```

Sin argumento, `octomind run` usa el `default` configurado, que es `assistant`. Un nombre se refiere a un rol de tu
configuración o, si no, a un agente de tap con ese nombre: `developer` arranca el agente `developer`. Un rol de tu configuración con el
mismo nombre que un agente de tap tiene prioridad. Una etiqueta es `<namespace>`, el agente base de un espacio de nombres (`developer`), o
`<namespace>:<variant>`, una variante de un tap privado (`acme:reviewer`); `<namespace>:default` es el agente base.

## Sesiones de solo lectura

`octomind run <name> --readonly` (y `octomind acp <name> --readonly`) inicia una sesión en la que solo se ofrecen y pueden ejecutarse herramientas cuya anotación MCP `readOnlyHint` sea verdadera. Una herramienta sin indicación cuenta como modificadora, y los ejecutores de shell declaran `readOnlyHint: false`, así que la sesión no tiene shell. No puede delegar, y `/run` y `/workflow` se rechazan. Los scripts que configuraste siguen ejecutándose: hooks, validadores y pipes de salvaguardas, scripts `validate` de habilidades, y plugins. El modo limita las herramientas que puede llamar el modelo, no esos scripts. En modo código solo las herramientas de solo lectura están en el catálogo.

El modo queda fijado durante la vida de la sesión y se restaura al reanudarla, con o sin la opción. Pasar `--readonly` al reanudar una sesión con escritura la convierte en solo lectura a partir de entonces.

## Reanudar sesiones

```bash
# Resume by name
octomind run --resume feature-auth

# Resume most recent
octomind run --resume-recent

# Pick a recent session interactively
octomind run --resume
```

En el selector, pulsa Enter para reanudar la sesión seleccionada. Esc cierra Octomind sin error, sin iniciar una
sesión, crear un registro de sesión ni enviar solicitudes al modelo. Si no hay sesiones guardadas, `--resume` inicia
una nueva directamente.

`--name feature-auth` reanuda esa sesión si ya existe. Sin etiqueta explícita, una sesión reanudada conserva su
rol guardado; una etiqueta explícita selecciona otro rol. `--resume-recent` busca entre las sesiones del directorio de
trabajo actual. `--resume` sin más requiere una terminal interactiva; los scripts deben dar un nombre de sesión.

Lista las sesiones guardadas, 15 por página:

```text
/list
/list 2
```

Empieza una sesión nueva en mitad de una conversación:

```text
/new
/new Auth Refactor
```

`/new Auth Refactor` da a la sesión nueva un título visible. Para retitular la sesión actual sin cambiar el nombre
que usan `--resume` o `send`, usa `/rename`; sin argumento borra el título:

```text
/rename Auth Refactor
/rename
```

## Formatos de salida

| Modo | Comportamiento |
|------|----------|
| Interactivo (sin `--format`, TTY) | Sesión de terminal con colores, markdown y animaciones |
| `--format plain` | Lee un prompt de stdin y se ejecuta sin interacción; una tubería en stdin selecciona el renderizado no interactivo |
| `--format jsonl` | Se ejecuta sin interacción y siempre emite JSON Lines estructurado, haya TTY o no. Ideal para automatizar. |

Pasa un prompt no vacío por tubería, no como argumento posicional:

```bash
printf '%s\n' 'Explain the authentication module.' | octomind run developer --format plain
printf '%s\n' 'List the project entry points.' | octomind run --format jsonl > session-events.jsonl
```

Una tubería en stdin también selecciona el modo no interactivo sin `--format`. JSONL es un flujo de eventos, no un único resultado
JSON. La detección de terminal en modo plain usa stdin; no es una opción de quitar colores sin condiciones.

Para respuestas finales restringidas por esquema, consulta [Salida estructurada](11-structured-output.es.md), con ejemplos de `--schema`.

## Modo daemon

Mantén una sesión viva en segundo plano para que otros procesos puedan inyectarle mensajes:

```bash
printf '%s\n' 'Wait for further instructions.' | \
  octomind run --name ci-watcher --daemon --format jsonl > ci-watcher.jsonl 2> ci-watcher.err &
```

Envíale mensajes con `octomind send`:

```bash
echo "Check build status" | octomind send --name ci-watcher
octomind send --name ci-watcher "Summarize your progress."
```

El `&` del shell manda este proceso a segundo plano; `--daemon` lo mantiene escuchando tras un turno. Espera a que termine el arranque antes de
enviar. Un `send` correcto confirma la entrega del mensaje, no que el modelo haya terminado. Un stdin que no sea TTY debe
contener un prompt incluso en modo daemon; `/dev/null` produce un error de entrada vacía.

Con stdin de terminal, `--daemon --format jsonl` puede arrancar sin prompt inicial. `--daemon` sin `--format` en una
terminal entra en la ruta de entrada interactiva. Para uso desatendido, prefiere el ejemplo explícito con tubería de arriba.

Consulta [Daemon y hooks](../integration/03-daemon-and-hooks.es.md) para la integración con webhooks.

## Comandos de sesión

Octomind ejecuta los comandos de barra que conoce. Algunos, como `/done`, `/run` y `/prompt`, pueden llamar a un modelo.
En la CLI, un comando desconocido llega al modelo como entrada normal. Consulta la [Referencia de comandos de
sesión](../reference/02-session-commands.es.md) para los argumentos de cada comando.

| Superficie | Comandos y ejemplos concretos |
|---------|--------------------------------|
| Ciclo de vida | `/help`, `/exit`, `/quit`, `/clear`, `/list 2`, `/new Auth Refactor`, `/rename Auth Refactor` |
| Monitorización | `/status`, `/info`, `/report`, `/loglevel debug` |
| Modelo y comportamiento | `/model octohub:auto`, `/role assistant`, `/effort high`, `/prompt` |
| Contexto y compresión | `/done`, `/context tool`, `/context large` |
| Responder | `/reply`, `/reply 2`, `/reply parser fix`, `>` al principio de una línea del prompt |
| Medios y portapapeles | `/image screenshot.png`, `/video demo.mp4`, `/copy all` |
| Herramientas y planificación | `/mcp`, `/run`, `/plan`, `/skill`, `/schedule` |
| Cuenta, aprendizaje y visualización | `/usage`, `/login`, `/share`, `/analyze`; con el plugin Besydr además `/learning list` |

`/?` es un alias de `/help`.

`/status` es el panel de actividad: la vista por defecto es concisa y solo de lo activo en agentes, trabajos MCP en segundo plano y
monitores de comandos. Usa `/status agents`, `/status monitors` o `/status jobs` para ver cada categoría entera. El estado se limita
al proceso y sesión actuales.

Por ejemplo, inspecciona las herramientas disponibles, el plan actual y la actividad en segundo plano:

```text
/mcp
/plan
/status agents
/status monitors
/status jobs
```

`/run`, `/prompt`, `/skill` y `/schedule` sin argumentos listan sus entradas disponibles. `/plan` muestra el plan;
solo un plugin puede cambiarlo. `/share` sube el registro para que lo veas en un enlace. `/analyze` sirve el registro desde
localhost al visor del navegador, así que no se sube nada.

`/workflow` lista los flujos de taps; `/workflow <name> <input>` ejecuta uno: invoca `octomind workflow <name> --format jsonl` con la entrada por stdin y devuelve la salida del último paso. Consulta [Flujos de trabajo](09-workflows.es.md) para el formato de archivo y ejemplos de CLI.

## Contestar una parte de una respuesta

Usa `/reply` para contestar punto por punto una respuesta anterior del asistente. Empieza tu siguiente prompt con esa respuesta como cita
markdown; borra las líneas que no necesites y escribe tu respuesta debajo:

```text
/reply
```

El prompt contiene entonces, por ejemplo, tras recortar:

```text
> Fixed the parser and added a regression test.
> Should I also update the CLI docs?

Yes, update the docs too.
```

`/reply 2` cita la respuesta anterior a la última y `/reply parser fix` cita la última que contenga esas palabras.
Pulsa Tab después de `/reply ` para elegir en un menú: cada fila muestra cuándo se envió la respuesta, su longitud y cómo
empieza, así que eliges por contenido y no por número.

Para citar líneas sueltas en vez de una respuesta entera, escribe `>` al principio de una línea del prompt. Un menú lista líneas de respuestas
recientes, de la más nueva a la más antigua; escribe palabras para acotarlo y pulsa Enter para insertar la línea resaltada. Escribe `>` otra vez para la
siguiente y luego tu respuesta. Esc cierra el menú. Consulta [`/reply`](../reference/02-session-commands.es.md#reply-nwords)
para el comportamiento completo.

## Control de costos

Sigue el uso de tokens y el gasto:

```text
/info
/report
```

`/info` muestra:

- Recuentos de tokens (entrada, salida, en caché, razonamiento)
- Costo acumulado de la sesión; `/report` da el desglose de uso detallado
- Costo y tokens que usó la sesión en las últimas 24 horas, los últimos 7 días y el mes natural actual
- Ahorro estimado por caché
- Promedios de tokens por herramienta, por respuesta, por petición (entrada) y por compresión (cada uno solo si no es cero)
- Estadísticas de marcas de caché (marcas de sistema, herramientas y contenido, tokens sin caché)
- Estadísticas de compresión (cuando ha habido alguna)
- Tiempos de petición y turno, más un bloque de filas de cada plugin que responda a la petición de estado

El desglose propio del plugin sobre llamadas a modelos también se guarda con el registro de costo de la sesión, bajo `supervisor_accounting`.

Edita estas claves raíz antes de cualquier cabecera de tabla para definir umbrales en USD (ambos por defecto `0.0`, desactivados):

```toml
max_session_spending_threshold = 5.0
max_request_spending_threshold = 1.0
```

El umbral de sesión pregunta a un usuario de terminal si continuar y reinicia su punto de control al aceptar; la entrada por tubería y
ACP/WebSocket declinan automáticamente. El umbral de petición detiene el trabajo restante de la petición actual. Estas comprobaciones usan
el gasto registrado, así que una llamada al proveedor puede superar un umbral antes de la siguiente comprobación.

## Tiempo humano y energía

`/report` estima además lo que la sesión te costó a *ti*: las horas de parte que ocupó y la energía mental que consumió.
`/report day`, `/report week` y `/report month` lo suman en tus sesiones de CLI interactiva desde la medianoche local, el lunes
o el día 1 del mes, por día y por proyecto; añade `here` para contar solo el proyecto actual.

```text
/report
/report day
/report week here
/report month
```

Por petición, `human` es el tiempo que la petición te ocupó, `DHE` su energía en equivalentes de hora profunda (1 DHE es una hora
de programación profunda anterior a la IA; el presupuesto diario es de 4 DHE), `lines` cuántas líneas cambió su ejecución y `read` cuánto del
tiempo de lectura de esas líneas gastaste antes de tu siguiente mensaje: `unread` en la última respuesta. Las líneas bajo la tabla reparten tu
tiempo en revisión de código, comprobaciones de diálogo y comportamiento y espera, y listan las señales de aviso.

### Por qué dos cifras

Cuando un agente escribe el código, tu trabajo pasa de escribir a especificar y revisar, y el tiempo deja de ser un buen
indicador del esfuerzo: una hora revisando la salida de un agente cansa más que una hora programando a mano, y una hora esperando a un
agente cansa mucho menos. Los partes necesitan las horas (**tiempo**); tu límite de carga necesita el desgaste (**energía**). Un día puede
registrar 8 horas y alcanzar el presupuesto diario de energía al mediodía.

Los autoinformes no son fiables aquí (en un ensayo aleatorizado, los desarrolladores fueron un 19% más lentos con IA creyendo ser
un 20% más rápidos, METR 2025), así que ambas cifras se calculan desde el registro de la sesión en vez de preguntarse.

### Cómo se estima el tiempo

Cada mensaje auténtico del usuario inicia un turno. La ejecución del agente dura hasta su último mensaje de asistente o herramienta antes de tu siguiente
entrada; los comandos de barra y los mensajes de sistema inyectados no son turnos.

1. **Estimación del turno.** Leer el texto visible de la ejecución anterior a 238 palabras/min (Brysbaert 2019), revisar sus líneas
   cambiadas a 6.7 líneas/min, unas 400 líneas/h (Cohen 2006), y escribir tu entrada a 52 palabras/min (Dhakal et al. 2018),
   más `think_overhead_min`.
2. El **tiempo activo** antes de una entrada es el hueco desde que terminó la ejecución anterior, con tope de `deliberation_factor` × la
   estimación: un hueco mayor significa que estabas fuera o en otra cosa; uno corto (entrada pegada) se queda corto. La primera entrada de
   una sesión se mide desde que se abrió. Tras la última ejecución se suma la lectura de su texto, ya cuando
   ejecutas `/report` justo después de la respuesta; sus líneas cambiadas quedan `unread` hasta tu siguiente mensaje.
3. **Solapamiento.** La atención es de un solo hilo. Cuando se solapan los intervalos activos de sesiones paralelas, esos minutos se
   reparten a partes iguales entre las sesiones.
4. **Espera.** El tiempo sin ningún intervalo activo mientras hay una ejecución en curso cuenta como espera, pero solo durante
   `attention_window_min` tras tu última entrada a esa sesión. Una ejecución autónoma larga te cuesta su lanzamiento y su
   revisión, no su duración. El tiempo sin ninguna de las dos cosas es inactivo y no cuenta.

El tiempo de una sesión es su tiempo activo más la espera, y el total del día nunca cuenta un minuto dos veces. Los periodos se calculan
día a día, porque el presupuesto de energía y los avisos son diarios. El proyecto es el nombre del directorio en el nombre de la sesión
(`YYMMDD-<project>-HHMM-<id>`); una sesión iniciada con un `--name` propio es su propio proyecto.

### Revisión de código o comprobación de comportamiento

Lo que lees se mide, no se supone. El tiempo antes de tu siguiente mensaje cubre primero leer el texto del agente,
decidir y escribir (con el margen de `deliberation_factor`); solo el tiempo que sobra cuenta como lectura del código cambiado,
hasta lo que tarda a 400 líneas/h. Una respuesta corta tras un gran cambio es una **comprobación de comportamiento** (confías en el resultado, lo ejecutas
o lees el resumen) y muestra un `read` bajo; una larga es una **revisión de código** y muestra hasta el 100%. Sabes cuál
hiciste; el informe muestra ambas partes lado a lado y no marca nada por elegir una comprobación de comportamiento.

### Cómo se estima la energía

Los minutos leyendo código pesan `review_weight`; el diálogo, escribir especificaciones y comprobar comportamientos pesan 1; la espera atendida pesa
`wait_weight`. Cada cambio entre sesiones paralelas sin una pausa de 10 minutos cuesta `switch_cost_dhe`.

Revisar pesa más que escribir porque validar salidas es trabajo de vigilancia: la detección cae en 15–30 minutos y
el trabajo es exigente y estresante, no pasivo (Mackworth 1948; Warm, Parasuraman & Matthews 2008). Vigilar
un sistema automatizado suele ser más difícil que hacer tú la tarea (Bainbridge 1983). La IA generativa traslada el esfuerzo de
producir a verificar (Lee et al. 2025), la carga de verificación explica en parte el estrés y la fatiga que se acumulan entre
tareas con asistentes de programación (When Help Hurts, CHI 2026), y supervisar herramientas de IA por encima de tu capacidad produce una
fatiga mental propia ("AI brain fry", Bedard et al. 2026).

El presupuesto de 4 DHE sigue las aproximadamente 4 horas diarias que sostienen los profesionales de élite en la práctica deliberada (Ericsson,
Krampe & Tesch-Römer 1993). Con los pesos predeterminados, 1.5 h de especificación más 1.25 h de revisión lo alcanzan.

### Avisos

| Aviso | Se muestra cuando | Base |
|------|------------|-------|
| `rubber-stamp` (fila) | Una ejecución cambió 50+ líneas y tu siguiente mensaje llegó en menos del 30% del tiempo que cuesta solo leer el texto del agente y contestar | La atención a la salida del agente cae según avanza la tarea (Catalan et al. 2026) |
| Bloque profundo | Intervalos activos encadenados sin pausa de 10 minutos durante más de 90 minutos | Sesiones de revisión de 60–90 minutos (Cohen 2006); las pausas de 10 minutos reinician la acumulación de estrés (Microsoft WorkLab 2021) |
| Sobre presupuesto | La energía supera 4 DHE | Ericsson, Krampe & Tesch-Römer 1993 |

Un rubber-stamp no es una comprobación de comportamiento: significa que se aprobó un cambio grande antes de que se pudiera leer siquiera su resumen,
que es cuando la fatiga deja pasar errores.

### Calibrar

Las velocidades de lectura, revisión y escritura y los umbrales de avisos son valores de investigación fijos. Las seis claves de `[timing]` (ver
[Referencia de configuración](../reference/03-config-reference.es.md#timing)) son suposiciones iniciales que hay que ajustar a cada persona:

1. Durante 5–10 días laborables, apunta a mano el tiempo por tarea con un cronómetro que cambies en cada cambio de tarea, y registra una
   puntuación de fatiga al final del día (NASA-TLX o una nota de 1 a 10).
2. Ajusta `think_overhead_min`, `deliberation_factor` y `attention_window_min` hasta que los tiempos de `/report day`
   coincidan con el registro; apunta a un error mediano por tarea inferior al 15%.
3. Deja el peso de diálogo y especificación en 1 y ajusta `review_weight`, `wait_weight` y `switch_cost_dhe` contra las
   puntuaciones de fatiga.

### Limitaciones

- El trabajo fuera de las sesiones (leer documentación, revisar en el IDE, reuniones) es invisible.
- Las líneas cambiadas son las filas de las ediciones del agente tal como las informa un editor por id de línea (`text_edit` y `batch_edit` de octofs).
  Los diffs que el agente solo lee, como `git diff` en un shell, no cuentan, y los archivos escritos por `shell` o
  creados enteros son invisibles.
- Las velocidades de lectura y escritura son medias de población; el código complejo se lee a menos de 400 líneas/h.
- `/report day` cuenta solo las sesiones que condujo una persona desde la CLI interactiva. Las ejecuciones de tap, los pasos de flujos, los prompts
  de un solo uso de `octomind run` y las sesiones ACP/WebSocket quedan fuera porque sus prompts suelen venir de otro agente;
  eso excluye también a una persona escribiendo en un editor ACP. Las sesiones usadas por última vez antes de existir esta marca también quedan fuera.
- Los pesos de energía son hipótesis, no medidas, y una sola cifra mezcla la carga ejecutiva (revisión, especificación) con otros
  tipos de fatiga.
- La estimación está pensada para autoinforme y normas de equipo. Usada para vigilar minuto a minuto, cambiaría el comportamiento
  y dejaría de medir lo que dice medir.

### Referencias

- Bainbridge, L. (1983). Ironies of automation. *Automatica*, 19(6), 775–779.
- Bedard, J., Kropp, M., Hsu, M., Karaman, O. T., Hawes, J., & Kellerman, G. R. (2026, March). When using AI leads to
  "brain fry". *Harvard Business Review*. <https://hbr.org/2026/03/when-using-ai-leads-to-brain-fry>
- Brysbaert, M. (2019). How many words do we read per minute? A review and meta-analysis of reading rate. *Journal of
  Memory and Language*, 109, 104047.
- Catalan, C. R., Dizon, L. M., Monderin, P. N., & Kuang, E. (2026). "I'm not reading all of that": Understanding
  software engineers' level of cognitive engagement with agentic coding assistants. CHI 2026 Workshop on Tools for
  Thought. <https://arxiv.org/abs/2603.14225>
- Cohen, J. (2006). *Best Kept Secrets of Peer Code Review*. SmartBear Software (Cisco case study).
- Dhakal, V., Feit, A. M., Kristensson, P. O., & Oulasvirta, A. (2018). Observations on typing from 136 million
  keystrokes. *CHI 2018*.
- Ericsson, K. A., Krampe, R. T., & Tesch-Römer, C. (1993). The role of deliberate practice in the acquisition of expert
  performance. *Psychological Review*, 100(3), 363–406.
- Lee, H.-P., et al. (2025). The impact of generative AI on critical thinking: Self-reported reductions in cognitive
  effort and confidence effects from a survey of knowledge workers. *CHI 2025*.
- Mackworth, N. H. (1948). The breakdown of vigilance during prolonged visual search. *Quarterly Journal of Experimental
  Psychology*, 1(1), 6–21.
- METR (2025). Measuring the impact of early-2025 AI on experienced open-source developer productivity.
  <https://arxiv.org/abs/2507.09089>
- Microsoft WorkLab (2021). Research proves your brain needs breaks.
- Warm, J. S., Parasuraman, R., & Matthews, G. (2008). Vigilance requires hard mental work and is stressful. *Human
  Factors*, 50(3), 433–441.
- When help hurts: Verification load and fatigue with AI coding assistants (2026). *CHI 2026*.
  <https://doi.org/10.1145/3772318.3791176>

## Ajustar modelo y comportamiento

Unos pocos comandos cambian ajustes de ejecución sin tocar tu configuración global:

- `/model <provider:model>` cambia el modelo activo y **lo guarda en el archivo de sesión**, así que reanudar lo restaura.
  No cambia tu configuración global.
- `/effort <level>` define el nivel de razonamiento de la sesión (`none`, `low`, `medium`, `high`, `xhigh`, `max`) y también lo guarda
  en el archivo de sesión. Refleja el campo de configuración `reasoning_effort` y lo ignoran los modelos sin razonamiento. Consulta
  [Configuración](03-configuration.es.md).
- `/loglevel <none|info|debug>` cambia el nivel de registro solo de la sesión en marcha. **Nunca** se guarda en el
  archivo de sesión ni en la configuración global.

```text
/model octohub:auto
/effort high
/loglevel debug
```

## Multimodal (visión)

Adjunta imágenes para que la IA las analice:

```text
/image screenshot.png
Explain the error shown in this screenshot.
```

Usa la ruta de una imagen existente. Con una imagen copiada en el portapapeles del sistema, adjúntala sin ruta:

```text
/image
Describe this image.
```

Formatos de imagen admitidos: PNG, JPEG, GIF, WebP. Las imágenes mayores de 5 MiB se rechazan y se redimensionan
automáticamente para caber en 1568x1568.

Adjunta vídeos:

```text
/video demo.mp4
Summarize the actions in this video.
```

Usa la ruta de un vídeo existente. `/video` requiere una ruta; sin argumento no adjunta nada tras comprobar la capacidad del modelo.
Formatos de vídeo admitidos: mp4, mov, avi, webm, mkv, m4v, 3gp. Los vídeos mayores de 100 MiB se rechazan. En modo interactivo,
`Ctrl+V` también puede adjuntar un archivo de vídeo copiado o una imagen del portapapeles.

Los adjuntos quedan en cola para tu **siguiente** mensaje en lugar de enviarse al momento, y la compatibilidad con visión y vídeo depende del
modelo activo. Usa `/model` para comprobarlo o cambiar a un modelo con visión.

## Gestión del contexto

A medida que las sesiones crecen, gestiona el contexto para controlar los costos:

| Comando | Efecto |
|---------|--------|
| `/done` | Fuerza la compresión del contexto; con el plugin Besydr inicia además la extracción de lecciones |
| `/context` | Ve el contexto actual (igual que `/context all`) |
| `/context all` | Muestra todos los mensajes |
| `/context assistant` | Muestra solo mensajes del asistente |
| `/context user` | Muestra solo mensajes del usuario |
| `/context tool` | Muestra solo mensajes de herramientas |
| `/context large` | Muestra mensajes cuyo contenido supere 1000 bytes UTF-8 |

Un filtro no reconocido devuelve un error que lista los válidos.

La compresión automática también se ejecuta según crecen las sesiones. Consulta [Compresión](08-compression.es.md).

```text
/context large
/done
/learning list    # only with the Besydr plugin
```

`/done` se salta los umbrales de compresión automática y mantiene la sesión abierta. Con el plugin Besydr, la extracción de lecciones se ejecuta
de forma asíncrona sobre la transcripción previa a la compresión; la lista de aprendizaje puede no actualizarse al instante.

## Instrucciones del proyecto

Consulta [Configuración](03-configuration.es.md#instrucciones-del-proyecto-y-variables-de-plantilla) para el cargador de `AGENTS.md` y un
ejemplo de instrucciones de proyecto.

## Conectar un cliente ACP o WebSocket

Configura un cliente ACP para lanzar este comando por stdio:

```bash
octomind acp developer --name editor-session
```

ACP crea sesiones cuando el cliente las pide. Consulta [Protocolo ACP](../integration/02-acp-protocol.es.md) para el ciclo de vida del
cliente. Para arrancar un servidor WebSocket para un cliente:

```bash
octomind server developer --host 127.0.0.1 --port 8080
```

Los clientes de navegador deben tener su origen exacto permitido, por ejemplo:

```bash
octomind server --allow-origin http://localhost:3000
```

Consulta [Servidor WebSocket](../integration/01-websocket-server.es.md) para las cargas JSON de sesión y mensajes. La disponibilidad
de comandos y sus efectos en el ciclo de vida dependen del transporte; las transcripciones interactivas de esta guía apuntan a la CLI.

## Almacenamiento de sesiones

Las sesiones se guardan en `~/.local/share/octomind/sessions/` (en Windows, `%LOCALAPPDATA%\octomind\sessions\`). Cada
sesión es un archivo de registro JSONL de solo anexado y comprimido con zstd, con nombre `<session_name>.jsonl.zst`. Cada línea es una
trama zstd independiente que registra mensajes de conversación, llamadas de herramientas, instantáneas de costo y tokens y marcas de compresión, así que el archivo
crece con la sesión en lugar de reescribirse.

`OCTOMIND_DATA_DIR` cambia el directorio de datos padre. Los procesos de ejecución, monitores y conexiones MCP deben
inicializarse de nuevo al reiniciar; guardar una conversación no conserva los procesos en marcha.

`octomind run` y `/new` generan nombres como `261226-project-1539-red-power` con el formato
`YYMMDD-<basename>-HHMM-<word>-<word>`. `basename` es el nombre del directorio de trabajo. Usa `--name` para elegir
el nombre. Los scripts pueden pasar a `--resume` el `session_id` devuelto. Los nombres antiguos no cambian y siguen
siendo válidos.

Al copiar o mover sesiones, incluye `sessions/handles/` (los contadores de asignación) y `sessions/archive/`
(los mensajes archivados, índices y mapas de nombres de bloque). Son estado persistente, no cachés desechables.

Para inspeccionar una sesión guardada, reanúdala y abre el visor local:

```bash
octomind run --resume feature-auth
```

```text
/analyze
```

Si tienes `zstd` instalado, descomprime el registro antes de pasarlo a herramientas de texto (ruta predeterminada en Unix):

```bash
zstd -dc ~/.local/share/octomind/sessions/feature-auth.jsonl.zst
```

## Solución de problemas

**¿Por qué se detuvo la respuesta?** Mira `/info` para el gasto registrado y `/status` para el trabajo activo. Para cancelar una operación
en curso, pulsa `Ctrl+C`; para salir de la entrada interactiva, usa `/exit` o `Ctrl+D`.

**¿Por qué `send` dice que no hay sesión en marcha?** Un archivo de sesión guardado no basta. Inicia o reanuda primero la sesión
con nombre, espera a que se inicialice y envía desde el mismo entorno de máquina y usuario.

**¿Por qué se rechaza un adjunto?** Comprueba la ruta, el tamaño y la compatibilidad de imagen o vídeo del modelo activo. Adjunta primero y después envía
tu texto; adjuntar por sí solo no pide respuesta.

## Ver también

- [Roles](06-roles.es.md)
- [Referencia de comandos de sesión](../reference/02-session-commands.es.md)
- [Compresión](08-compression.es.md)
- [Daemon y hooks](../integration/03-daemon-and-hooks.es.md)
