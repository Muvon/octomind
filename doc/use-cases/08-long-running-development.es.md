# Desarrollo de larga duración: reanudar sesiones con nombre del agente de IA

Usa las sesiones con nombre y la reanudación para continuar el desarrollo en varias sentadas, con el trabajo guardado y el crecimiento del contexto
controlado. Esta guía explica además qué puede reconstruir una sesión reanudada.

## Iniciar y reanudar una tarea

Las sesiones con nombre guardan en disco un estado de conversación reconstruible. Reanuda la misma sesión para seguir su tarea; inicia
otra cuando necesites una conversación independiente.

### Día 1: empezar la tarea

```bash
octomind run --name auth-refactor
```

En tu proyecto, da la tarea y sus restricciones explícitamente:

```text
Refactor the authentication module to support OAuth2. First inspect the current implementation,
identify the affected files, and propose a design. Wait for my approval before editing.
```

Termina la sentada con el comando de sesión:

```text
/exit
```

Los mensajes y cambios de estado se registran mientras trabajas; una salida normal guarda además los metadatos de la sesión. No confíes en cerrar la
terminal de golpe para terminar trabajo en segundo plano o la extracción de lecciones.

### Día 2: reanudar el contexto guardado

```bash
octomind run --resume auth-refactor
```

```text
Summarize the retained design decisions, inspect the current files for changes since our last sitting,
and continue with the implementation phase.
```

La conversación activa se reconstruye desde el registro, incluidos los puntos de control de compresión y el conocimiento retenido.
El historial comprimido vuelve como resúmenes, no como cada mensaje original en el contexto del modelo. Reanudar sin etiqueta
explícita restaura el rol guardado; aportar una etiqueta elige ese otro rol a propósito.

### Día 3: reanudación rápida

¿No recuerdas el nombre exacto? Usa `--resume-recent`:

```bash
octomind run --resume-recent
```

Elige la sesión modificada más recientemente cuyo nombre contenga el nombre del directorio actual como un
**segmento delimitado por guiones**, como `-myproject-`. Un nombre propio como `auth-refactor` puede no coincidir; usa
`--resume auth-refactor` para él. Directorios con el mismo nombre base pueden coincidir con las mismas sesiones guardadas.

Para un selector interactivo de sesiones guardadas, usa `--resume` sin más (requiere una terminal):

```bash
octomind run --resume
```

O lista todas las sesiones:

```bash
octomind run
```

```text
/list
# Lists saved sessions with metadata including name, date, model, tokens, and cost.
# Paginated 15 per page — use "/list 2" for the next page.
```

## Configurar la gestión del contexto

La compresión automática está activada en la plantilla predeterminada. Estos son los límites de fábrica, copiados de la plantilla; pon los
campos de nivel raíz antes de cualquier cabecera de tabla en tu archivo de configuración:

```toml
max_session_tokens_threshold = 300000

[compression]
knowledge_retention = 25
analysis_findings_max_tokens = 6000
threshold = 120000
```

| Campo | Predeterminado | Significado |
|---|---|---|
| `max_session_tokens_threshold` | `300000` | Tope de contexto, acotado además por la ventana del modelo menos la reserva de salida; `0` usa solo el límite del modelo |
| `compression.threshold` | `120000` | Disparador automático base en tokens absolutos; `0` desactiva la elegibilidad automática |
| `compression.knowledge_retention` | `25` | Entradas de conocimiento crítico retenidas; `0` desactiva su recorte |
| `compression.analysis_findings_max_tokens` | `6000` | Presupuesto de tokens de hallazgos de análisis retenidos; `0` desactiva su retención |

El disparador base crece geométricamente durante un turno autónomo largo y se reinicia con un turno real nuevo del usuario. La profundidad y
el momento de la compresión tienen en cuenta además el crecimiento medido y el ahorro esperado. La compresión ordinaria puede correr en segundo plano
mientras el agente trabaja; el resumen se aplica en un límite de ronda posterior. Cerca del techo de contexto, la compresión se fuerza
y se espera. Si el contexto restante aún supera el techo utilizable, la petición falla en vez de enviar un
prompt demasiado grande.

La compresión automática conserva el intercambio vivo y la guía de las habilidades activas. `/done` usa la misma maquinaria
como límite de tarea explícito: puede plegar toda la tarea y no conserva las habilidades inyectadas. Ninguna ruta garantiza que
todos los detalles sobrevivan al resumen. El modelo de compresión se configura aparte en `[compression.model]`; consulta
[Compresión del contexto](../usage/08-compression.es.md) para la mecánica completa.

## Operar una sesión larga

Inspecciona el uso y los mensajes que están ahora en contexto:

```text
/info
/context
/context large
```

`/context large` filtra los mensajes cuyo texto supere 1000 bytes. Inspecciona el contexto activo, no todo el
registro histórico.

### Terminar una tarea o empezar la siguiente fase

```text
/done
```

`/done` fuerza la compresión sin esperar a los umbrales automáticos ni a las protecciones de costo. En sesiones de CLI, añade la siguiente
petición para comprimir primero y procesar después ese texto como un mensaje nuevo del usuario:

```text
/done focus on the API layer and the migration plan
```

El texto final no orienta el resumen de compresión. `/done` sin más vuelve tras comprimir; no sale de la
sesión. La ruta de prompts de ACP admite también instrucciones al final; los mensajes de comando WebSocket y las llamadas
de extensión de comandos ACP usan el manejador genérico y deben enviar el siguiente prompt por separado.

El comando configurado `reduce` es una transformación ACP aparte, independiente de la compresión automática:

```text
/run reduce
```

Úsalo solo si la entrada `reduce` está en tu configuración `[[commands]]`, como en la plantilla predeterminada.

### Separar tareas relacionadas en sesiones distintas

Trabaja en tareas relacionadas en paralelo con sesiones separadas:

```bash
# Main feature work
octomind run --name auth-refactor

# Bug found during refactoring
octomind run --name auth-bugfix-csrf

# Tests for the new feature
octomind run --name auth-tests
```

`/list` inspecciona las sesiones guardadas; no cambia de conversación. Sal de la sesión actual y reanuda otra:

```text
/exit
```

```bash
octomind run --resume auth-bugfix-csrf
```

Para empezar de cero dentro de una sesión interactiva, `/new` acepta un **título visible** opcional y genera un nuevo ID de sesión.
El título no es un nombre de sesión reanudable:

```text
/new Investigate the CSRF bug
```

Cada sesión tiene un estado de conversación independiente. No crea una rama de Git ni aísla los archivos del árbol de trabajo.

### Combinar con agentes

En tareas grandes, delega investigaciones concretas manteniendo la sesión principal como registro de la tarea. Con el agente
`context_gatherer` de la plantilla predeterminada configurado, pide:

```text
Use context_gatherer to inspect the authentication tests. Report what their assertions cover and identify
missing cases before we change the implementation.
```

Consulta [Delegación multiagente](05-multi-agent-delegation.es.md) para la preparación de agentes, los argumentos de herramientas y el comportamiento al ejecutar.

### Llevar conocimiento entre sesiones separadas

La compresión resume una sesión. El plugin Besydr, que una configuración nueva lista por defecto, guarda lecciones seleccionadas y
fundamentadas para recuperarlas en sesiones futuras, incluidos registros de proyecto y rol y reglas globales del usuario.
Octomind no lo hace por sí mismo: sin el plugin no hay aprendizaje, y sus ajustes están en la configuración de Besydr,
no en `config.toml`.

`/done` avisa al plugin de la conversación antes de plegarla, así que la extracción de lecciones puede partir de los mensajes
originales. Besydr extrae también cuando una sesión termina con normalidad; cerrar la terminal de golpe puede acabar con el cliente antes de que
informe el fin de su sesión, y entonces no se extrae nada de ella.

La recuperación añade al contexto de la petición actual un conjunto acotado de lecciones. No copia el historial completo de otra
sesión en la nueva ni garantiza que se recuperen todas. Con el plugin conectado, inspecciona las lecciones guardadas
tras la extracción:

```text
/learning
/learning show 1
```

Usa un índice que devuelva `/learning`. Consulta [Aprendizaje entre sesiones](../usage/13-learning.es.md) y la
[página de aprendizaje de Besydr](https://besydr.com/docs/learning) para saber cómo se forman, recuperan y retiran las lecciones.

## Problemas al reanudar y comprimir

**¿Por qué `/done` dice que no hay nada que comprimir?** Su rango candidato necesita al menos tres mensajes de usuario o asistente
(la compresión ordinaria, cinco). Son tamaños mínimos de rango, no mensajes retenidos al final. Una conversación corta o un segundo
`/done` después de que la tarea ya se plegara puede no tener rango elegible.

**¿Por qué no se encontró mi sesión?** `--resume NAME` requiere una sesión existente y legible. Usa el ID exacto de `/list`
o del selector, el mismo `OCTOMIND_DATA_DIR` y `--resume` explícito para nombres propios. Para datos aislados:

```bash
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --name auth-refactor
OCTOMIND_DATA_DIR="$PWD/.octomind-data" octomind run --resume auth-refactor
```

**¿Por qué faltan las herramientas o trabajos de ayer?** Reanudar reconstruye el estado de la conversación, no los subprocesos vivos.
Restablece las conexiones necesarias y revisa de nuevo el trabajo que corría al parar. Conserva la configuración MCP dinámica
antes de salir si quieres que se seleccione la próxima vez; ver [Servidores MCP dinámicos](06-dynamic-mcp-servers.es.md).

**¿Por qué la IA necesita inspeccionar otra vez un archivo?** El estado guardado y los resúmenes de compresión pueden describir un
checkout antiguo. Pídele que inspeccione los archivos actuales antes de continuar, sobre todo tras cambios fuera de la sesión.

## Referencia de persistencia

Las sesiones son archivos `.jsonl.zst` de solo anexado (líneas JSON comprimidas con zstd) en el directorio `sessions` de Octomind:

| Plataforma o anulación | Directorio |
|---|---|
| Predeterminado en macOS/Linux | `~/.local/share/octomind/sessions/` |
| Predeterminado en Windows | `%LOCALAPPDATA%/octomind/sessions/` |
| `OCTOMIND_DATA_DIR` definido | `$OCTOMIND_DATA_DIR/sessions/` |

Reanudar reproduce los registros de mensajes y marcas como `SUMMARY`, `COMPRESSION_POINT`, `RESTORATION_POINT`,
`KNOWLEDGE_ENTRY` y `COMMAND`. Las instantáneas de plan y programaciones restauran su estado.

| Estado guardado | Comportamiento al reanudar |
|---|---|
| Mensajes, llamadas y resultados de herramientas | Reconstruye la vista activa tras las marcas de compresión y restauración |
| Contabilidad de tokens y costo | Restaura los metadatos acumulados y los registros de uso más nuevos |
| Conocimiento de compresión | Reproduce las entradas retenidas; los resúmenes sustituyen los rangos comprimidos |
| Programaciones | Restaura el último `SCHEDULE_SNAPSHOT` legible |
| Modelo y rol | Restaura el estado guardado, sujeto a las anulaciones explícitas del arranque |
| Adjuntos de imagen y vídeo | Se serializan con sus mensajes; su presencia en el contexto activo sigue la retención del mensaje |

Los trabajos en marcha y los registros dinámicos de servidores son estado de ejecución. Guardar una conversación no reinicia un proceso
en segundo plano ni reanuda una ejecución de flujo interrumpida.

Implementación: [reproducción de sesiones](../../src/session/persistence.rs),
[compresión](../../src/session/chat/conversation_compression/mod.rs), [rangos
de compresión](../../src/session/chat/conversation_compression/range.rs) y [configuración
predeterminada](../../config-templates/default.toml).

## Ver también

- [Sesiones](../usage/05-sessions.es.md)
- [Compresión del contexto](../usage/08-compression.es.md)
- [Aprendizaje adaptativo](../usage/13-learning.es.md)
- [Servidores MCP dinámicos](06-dynamic-mcp-servers.es.md)
- [Delegación multiagente](05-multi-agent-delegation.es.md)
