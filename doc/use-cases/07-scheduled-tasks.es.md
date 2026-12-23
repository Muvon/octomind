# Tareas de agente de IA programadas y mensajes con temporizador

Usa la herramienta integrada `schedule` o el comando `/schedule` para recordatorios, comprobaciones periódicas y trabajo de seguimiento en una sesión
en marcha. Esta guía cubre la programación interactiva, el funcionamiento como daemon y la reanudación de programaciones guardadas.

## Primeros pasos

Inicia una sesión interactiva y añade directamente un recordatorio:

```bash
octomind run --name project-monitor
```

```text
/schedule add when="in 5m" message="Remind me to check the build" description="Build reminder"
/schedule
```

Los roles interactivos de CLI reciben siempre las herramientas `schedule` y `monitor` del servidor `orchestration`. Las sesiones no interactivas, ACP
y WebSocket usan las concesiones normales de su rol; el rol `assistant` de la plantilla incluye `orchestration:*`.
`/schedule` despacha directamente al planificador, sin requerir que la IA llame una herramienta.

Para la herramienta de la IA, `command="add"` requiere `message`. Omitir `when` y `every` equivale a una ejecución puntual en la siguiente
inactividad. Un `every` por tiempo, como `"10m"`, requiere además `when` para indicar el primer disparo.

## Programar trabajo de seguimiento

Las siguientes transcripciones ilustran prompts y argumentos de herramientas de la IA, no comandos de shell literales. Un mensaje programado
entra en la bandeja de la sesión y se procesa cuando el bucle de respuesta puede; no interrumpe una respuesta del modelo en curso.
Conserva los metadatos de origen de la programación y no sustituye la tarea humana activa.

### Básico: dispararse en la siguiente inactividad (por defecto)

La programación más simple no tiene hora: se dispara en cuanto la sesión queda inactiva (sin taps en marcha, trabajos de
shell desacoplados ni trabajos de agentes en segundo plano):

```text
> When you're done with the current work, summarize everything we did today

AI calls: schedule(command="add",
          message="Summarize all changes made in this session today",
          description="Daily summary")

# 'when'/'every' omitted -> defaults to when="idle"
# Fires once the session becomes idle, then is removed
```

### Básico: recordatorios con temporizador

```text
> Schedule a reminder in 30 minutes to check the CI build

AI calls: schedule(command="add", when="in 30m",
          message="Check the CI build status and report any failures",
          description="CI build check")

# 30 minutes later, the message fires automatically
# AI processes it: reads CI status, reports results
```

### Programación por hora del día

```text
> At 3pm, summarize everything we've done today

AI calls: schedule(command="add", when="3:00pm",
          message="Summarize all changes made in this session today",
          description="Daily summary")
```

Si la hora de hoy ya pasó, se dispara mañana.

### Fecha y hora absolutas

```text
> On March 30th at 10am, remind me to deploy the release

AI calls: schedule(command="add", when="2030-03-30 10:00",
          message="Time to deploy the release. Run the deployment checklist.",
          description="Release deployment")
```

### Repetir en cada inactividad

Usa `every="idle"` para dispararse en **cada** inactividad, no solo la primera:

```text
AI calls: schedule(command="add", every="idle",
          message="Remind me to commit; remove this schedule once I have committed.",
          description="Commit nudge")
# Re-fires each time the session returns to idle, until removed
```

La programación por inactividad no puede combinarse con una hora de reloj: pasar un `when` por tiempo (p. ej. `"in 5m"`) junto con
`every="idle"`, o un `every` por tiempo junto con `when="idle"`, se rechaza con un error. Usa la palabra idle en
ambos campos, u omite el que no necesites.

### Comprobaciones recurrentes

Usa `every` para una repetición nativa en vez de pedir al modelo que cree una entrada puntual nueva en cada disparo:

```json
{
  "command": "add",
  "when": "in 10m",
  "every": "10m",
  "message": "Check the CI build status. Report failures. If the build is finished, list schedules and remove the entry described as CI watch.",
  "description": "CI watch"
}
```

El rol necesita herramientas que puedan inspeccionar tu servicio de CI. La programación aporta el mensaje de seguimiento, no esas herramientas.
Las repeticiones mantienen un ID estable y continúan hasta quitarlas o convertirlas en puntuales. Si el procesado se retrasa, el siguiente
disparo salta los intervalos perdidos en vez de lanzar una ráfaga para ponerse al día. Incluye una condición de parada en toda tarea recurrente.

Para salida en vivo de un proceso, usa la herramienta `monitor` en vez de un temporizador; ver [Agente por eventos](02-event-driven-agent.es.md).
Los trabajos de shell desacoplados ya entregan su finalización por la bandeja.

## Gestionar programaciones

Usa los ID que devuelve `list`; los de esta transcripción son ejemplos que debes sustituir por los tuyos.

```text
> What's scheduled?

AI calls: schedule(command="list")
# Shows all pending entries with IDs, trigger times, and countdown

> Cancel the deployment reminder

AI calls: schedule(command="remove", id="abc12345")

> Push the build check back to 20 minutes

AI calls: schedule(command="edit", id="def67890", when="in 20m")

> Stop the daily standup reminder from repeating, but keep its next firing

AI calls: schedule(command="edit", id="ghi13579", every="none")
# every="none" (or every="off") clears the interval, turning a recurring entry into a one-shot
```

### Control directo: comando de barra `/schedule`

Las mismas operaciones están como comando de sesión, así que puedes listar, añadir, editar y quitar programaciones sin pasar
por la IA:

```text
/schedule
/schedule add message="summarize what we just did"
/schedule add when="in 5m" message="check the build"
/schedule add when="9am" message="standup" every="24h" description="daily"
/schedule add every="idle" message="Remind me to commit; remove this schedule once I have committed."
/schedule edit abc12345 when="in 1h"
/schedule edit abc12345 every="none"
/schedule remove abc12345
```

Los valores de varias palabras van entrecomillados (`when="in 1h 30m"`, `message='hello world'`). Consulta [Comandos de
sesión](../reference/02-session-commands.es.md) para la referencia completa.

## Mantener un daemon en marcha

Combínalo con el modo daemon para flujos automatizados de larga duración. Si sigues el inicio rápido, sal de la
sesión interactiva antes de reutilizar su nombre:

```text
/exit
```

```bash
# Keep this process running; send follow-up messages from another terminal.
printf '%s\n' 'Wait for my monitoring instructions.' | \
  octomind run assistant --name project-monitor --daemon --format jsonl
```

Después envíale un mensaje de preparación por el socket de la sesión con `octomind send`:

```bash
octomind send --name project-monitor \
  'Schedule a reminder in 30 minutes, repeating every 30 minutes, to review project progress. Stop when I ask.'
```

La IA puede añadir una entrada con `when="in 30m"` y `every="30m"`. Una sesión `--daemon` sigue viva sin importar la
cola de programaciones, así que sigue disparando entradas indefinidamente. Consulta [Daemon y hooks](../integration/03-daemon-and-hooks.es.md)
para saber cómo `octomind send` llega a una sesión en marcha.

## Persistencia y preguntas frecuentes

**¿Correrán las programaciones tras cerrar Octomind?** No. Los cambios y disparos intentan escribir un `SCHEDULE_SNAPSHOT`
en el registro comprimido `.jsonl.zst` de la sesión. Reanudar restaura la última instantánea legible, pero nada corre mientras el
proceso está parado. Reanuda por nombre:

```bash
octomind run --resume project-monitor
```

**¿Por qué no sale una ejecución por tubería?** Sin `--daemon`, una ejecución no interactiva espera mientras queden programaciones, monitores, ejecuciones de tap,
agentes en segundo plano o trabajos de shell desacoplados. Una programación recurrente puede por tanto mantenerla viva indefinidamente.
Las sesiones interactivas y los daemons siguen vivos con independencia de la cola de programaciones. Quita las repeticiones no deseadas con el
ID de `/schedule` o `schedule(command="list")`.

**¿Por qué se rechaza `every="10m"`?** Añade `when="in 10m"` para el primer disparo. No combines una hora de reloj con
`every="idle"`, ni `when="idle"` con un intervalo por tiempo. Usa `24h` para un día; `1d`, `1w` y `10min` no son válidos.

**¿Por qué una repetición idle no deja de lanzar prompts?** Puede dispararse otra vez tras asentarse su propia respuesta; es un bucle autónomo,
no un temporizador. Quítala o usa `edit ... every="none"` para dejar solo su siguiente disparo en inactividad.

**¿Puedo cambiar una entrada por tiempo a idle?** El manejador `edit` actual acepta horas e intervalos numéricos,
pero no cambia el modo de disparo ni acepta `when="idle"`/`every="idle"`. Quita la entrada y vuelve a añadirla:

```text
/schedule remove abc12345
/schedule add when="idle" message="Summarize the completed work"
```

**¿Qué zona horaria se usa?** La local del proceso en marcha. Una hora del día ya pasada se mueve a mañana; una
fecha absoluta pasada ya está vencida. Las horas locales que no puedan resolverse de forma única se rechazan.

ACP y WebSocket tienen también monitores de programaciones y bandeja que entregan entradas por tiempo e idle. Mantén viva su conexión o proceso de sesión;
programar no es un servicio cron externo.

## Referencia del formato de tiempo

| Formato | Ejemplo | Descripción |
|--------|---------|-------------|
| Inactividad | `idle` | Se dispara la próxima vez que la sesión esté inactiva (sin taps, trabajos de shell ni agentes) |
| Inmediato | `now` | Se dispara en el siguiente tic del planificador |
| Relativo | `in 5m` | Minutos desde ahora |
| Relativo | `in 2h` | Horas desde ahora |
| Relativo | `in 1h30m` | Horas y minutos combinados |
| Relativo | `in 90s` | Segundos desde ahora |
| Relativo | `in 2h 30m 10s` | Combinación completa (espacios opcionales) |
| Hora de hoy | `9am` | Hora suelta en formato de 12 horas (minutos y segundos a 0) |
| Hora de hoy | `15:30` | Formato de 24 horas (mañana si ya pasó) |
| Hora de hoy | `3:30pm` | Formato de 12 horas (mañana si ya pasó) |
| Absoluto | `2030-03-30 15:30` | Fecha y hora exactas |

Las duraciones relativas solo aceptan **h** (horas), **m** (minutos) y **s** (segundos), en cualquier combinación (`90s`, `10m`,
`1h30m`, `2h 30m 10s`). No hay unidad de día ni semana: `1d` no es válido.

El campo `every` de las entradas repetitivas usa la misma gramática `h`/`m`/`s` (p. ej. `every="10m"`,
`every="1h30m"`); se dispara primero en `when` y después se repite a ese intervalo. `every="idle"` repite en cada inactividad.

Implementación: [comandos y entrega de programaciones](../../src/mcp/orchestration/schedule/core.rs), [análisis de tiempos y
repeticiones](../../src/mcp/orchestration/schedule/storage.rs) y [análisis del comando
de barra](../../src/session/chat/session/commands/schedule.rs).

## Ver también

- [Comandos de sesión](../reference/02-session-commands.es.md)
- [Daemon y hooks](../integration/03-daemon-and-hooks.es.md)
- [Agente por eventos](02-event-driven-agent.es.md)
- [Desarrollo de larga duración](08-long-running-development.es.md)
