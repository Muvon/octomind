# Modo daemon y hooks de webhooks: ejecuta un agente de IA en segundo plano

Ejecuta Octomind como sesión daemon persistente que reacciona a eventos externos, usando `octomind send` o hooks de webhooks HTTP
para encolar trabajo. Esta guía es para autores de automatizaciones.

## Modo daemon

Inicia desde una terminal una sesión que siga viva tras procesar y acepte mensajes inyectados:

```bash
octomind run --name ci-watcher --daemon --format jsonl
```

| Opción | Propósito |
|------|---------|
| `--name` | Opcional. Sin ella, la sesión recibe un nombre generado. Da un nombre estable si quieres inyectar mensajes con `octomind send`. |
| `--daemon` | Mantiene la sesión viva tras el primer turno, esperando mensajes inyectados. |
| `--format <plain\|jsonl>` | Elige salida no interactiva cuando stdin es una terminal. Se recomienda `jsonl` para consumidores por programa; `plain` también funciona. |
| `--hook <NAME>` | Activa un escuchador de webhooks configurado. Repetible. |

`--daemon` tiene efecto en el bucle no interactivo. Una sesión es no interactiva cuando pasas cualquier valor de `--format` o
cuando stdin no es un TTY. Por tanto, desde una terminal
pasa `--format plain` o `--format jsonl`; con stdin por tubería, `--format` es opcional.

En una tubería, un servicio o un trabajo de shell en segundo plano, da un prompt inicial no vacío. El proceso lee stdin hasta EOF
antes de arrancar los escuchadores; `/dev/null` y las tuberías vacías fallan incluso con `--daemon`. `--daemon` mantiene vivo el proceso pero
no lo desacopla de tu terminal:

```bash
printf '%s\n' 'Wait for CI events and summarize each event.' | \
  octomind run --name ci-watcher --daemon --format jsonl >ci-watcher.jsonl 2>ci-watcher.log &
ci_watcher_pid=$!
```

Cuando termines con ese proceso en segundo plano, detenlo desde el mismo shell:

```bash
kill -TERM "$ci_watcher_pid"
```

En Unix, SIGTERM limpia los servidores MCP y sale con estado 130. Es la terminación del proceso, no una petición de terminar
el turno de IA actual; puede dejar un archivo IPC que se limpia la próxima vez que se enlace el socket.

Sin `--daemon`, una ejecución no interactiva sigue esperando las programaciones, los monitores con tiempo límite, los trabajos de shell
desacoplados y las ejecuciones de tap pendientes, y sale cuando terminan. No espera a un monitor persistente. Con `--daemon`, una
llamada al modelo que falla se informa y el daemon sigue escuchando, aunque los errores de arranque y algunos otros sí terminan
el proceso.

### Otras sesiones de larga duración en segundo plano

`octomind run --daemon` no es el único punto de entrada duradero: `octomind server` (WebSocket) y `octomind acp` también
ejecutan sesiones persistentes, pero llegan a ti de otra forma:

- **`octomind server`**: un servidor WebSocket (ver [Servidor WebSocket](01-websocket-server.es.md)). Los clientes envían mensajes
  por la conexión WebSocket; no hay socket de inyección ni compatibilidad con `--hook`.

- **`octomind acp`**: el puente del Agent Client Protocol. El cliente ACP dirige la sesión por stdio; `octomind acp`
  no tiene la opción `--hook` ni expone un socket de `octomind send`.

Todos los puntos de entrada usan la misma cola interna de mensajes, pero solo `octomind run` enlaza el `octomind send` externo
y los escuchadores de webhooks `--hook` que se describen abajo.

En Unix, confirma que el proceso en ejecución es Octomind 0.80.2 o posterior; las versiones antiguas pueden terminar con SIGHUP.
Tras guardar la configuración, envía `kill -HUP <pid>` al proceso daemon. El daemon y cualquier turno en curso
siguen en marcha; el siguiente turno de bandeja usa los cambios aceptados. Una recarga rechazada conserva la última configuración aceptada, y
los cambios en las definiciones de webhooks (`[[hooks]]`) requieren un reinicio. Consulta [recarga de configuración](../usage/03-configuration.es.md#recargar-un-proceso-en-marcha-unix).

### Enviar mensajes

Inyecta un mensaje en una sesión en marcha por su nombre. Pásalo como argumento o por stdin:

```bash
# As an argument
octomind send --name ci-watcher "Check the build status"

# Or piped from stdin
echo "Check the build status" | octomind send --name ci-watcher
```

Un envío correcto significa que el mensaje está en cola, no que la IA haya respondido; lee la salida del daemon para ver la respuesta.
El escuchador responde con `ok\n` si va bien o `error: ...\n` si falla, y `send` sale con código distinto de cero si hay error. Si
no hay ninguna sesión en marcha con ese nombre, `send` falla de inmediato. El endpoint del error depende de tu directorio de
ejecución e ID de usuario:

```text
no running session named 'ci-watcher' (socket not found at "/tmp/octomind-1000/ci-watcher.sock")
```

### Endpoints IPC

Cada sesión en marcha expone un endpoint IPC por nombre al que se conecta `octomind send`:

| Plataforma | Endpoint | Extra |
|----------|----------|-------|
| Unix (macOS/Linux) | Socket Unix en `$XDG_RUNTIME_DIR/octomind/<name>.sock` (respaldo: `<system tmp>/octomind-<uid>/<name>.sock`) | PID escrito en `<name>.pid` |
| Windows | Canalización con nombre `\\.\pipe\octomind-<name>` | — |

Los nombres largos de sockets Unix se acortan y se les añade un hash para caber en el límite de rutas de la plataforma; `send` deriva el mismo
nombre de archivo. Ejecuta el emisor con el mismo usuario del sistema y el mismo entorno de ejecución. `OCTOMIND_DATA_DIR` no cambia
la ubicación de estos endpoints locales al host. Evita dos procesos `run` vivos con el mismo nombre de sesión.

Estos archivos se crean al iniciar la sesión y se limpian al salir (un socket obsoleto de una caída se elimina
en el siguiente enlace). El mensaje inyectado se recorta; uno vacío se rechaza con `error: empty message`.

## Hooks de webhooks

Un hook es un escuchador HTTP. Pasa el cuerpo de cada petición a tu script y añade la salida del script a la sesión como un
mensaje.

### Configuración

El siguiente ejemplo en Bash necesita `jq` y crea un script ejecutable local. Ejecútalo desde el directorio donde vayas a
lanzar el daemon:

```bash
mkdir -p hooks
cat >hooks/process-github-push.sh <<'SH'
#!/bin/bash
set -euo pipefail
jq -er '"New push to \(.repository.full_name) (\(.ref | sub("^refs/heads/"; ""))) by \(.pusher.name): \(.commits | length) commit(s). Please review the changes."'
SH
chmod +x hooks/process-github-push.sh
```

Añade esta entrada a tu `config/config.toml` en el directorio de datos de Octomind (`OCTOMIND_DATA_DIR`, o
`~/.local/share/octomind` en macOS/Linux y `%LOCALAPPDATA%/octomind` en Windows). Las rutas relativas de scripts se resuelven desde
el directorio de arranque del proceso; usa una ruta absoluta en despliegues como servicio.

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/process-github-push.sh"
timeout = 30
```

| Campo | Tipo | Predeterminado | Descripción |
|-------|------|---------|-------------|
| `name` | string | obligatorio | Identificador único del hook (al que se refiere `--hook`). Debe ser único entre los `[[hooks]]`. |
| `bind` | string | obligatorio | `address:port` del escuchador HTTP. Debe analizarse como dirección de socket y ser único entre los `[[hooks]]`. |
| `script` | string | obligatorio | Ruta al script ejecutable |
| `timeout` | u64 | 30 | Tiempo de espera del script en segundos (> 0, máximo 3600) |

> **Validación al arrancar.** La validación de la configuración rechaza nombres de hook duplicados, direcciones de enlace duplicadas, vacías o
> inválidas y tiempos fuera de `1..=3600`. Al activar un hook se valida de nuevo antes de enlazar: la dirección de
> enlace debe analizarse, el script debe existir y ser un archivo normal y en Unix ser ejecutable (`chmod +x`). Cualquier
> fallo aborta el inicio de la sesión, así que olvidar `chmod +x` es un error de arranque, no un no-op silencioso.

### Activar hooks

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push
```

Para activar dos escuchadores, añade antes otra entrada de configuración con un nombre y una dirección de enlace únicos:

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/process-github-push.sh"
timeout = 30
```

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push --hook github-push-secondary
```

Estos ejemplos de arranque suponen stdin de terminal. Usa la tubería no vacía de arriba para un servicio en segundo plano. Solo
`run` arranca estos escuchadores; consulta la comparación de transportes anterior.

### Interfaz del script

Solo las peticiones **POST** invocan el script. Las demás se rechazan con `405` *antes* de lanzar el script,
así que `HOOK_METHOD` (ver abajo) es en la práctica siempre `POST`.

Cuando llega un POST:

| Canal | Contenido |
|---------|---------|
| **stdin** | Cuerpo de la petición HTTP sin procesar |
| **stdout** | Mensaje que inyectar en la sesión (con salida 0) |
| **stderr** | Información de error (se registra con salida distinta de cero) |

**Códigos de salida:**

- `0`: éxito. stdout se **recorta** (espacios iniciales y finales) y se inyecta como mensaje de usuario. Si stdout
  queda **vacío tras recortarlo, no se inyecta nada** y el escuchador devuelve `204`, incluso con salida 0.

- Distinto de cero: fallo. Se registra stderr y el escuchador devuelve `500`.

### Contrato de respuesta HTTP

Los emisores externos (GitHub, Slack, etc.) pueden interpretar estos códigos:

| Estado | Significado |
|--------|---------|
| `200 ok` | El script tuvo éxito; su stdout recortado se inyectó en la sesión |
| `204` | El script tuvo éxito pero no produjo salida; no se inyectó nada |
| `400` | No se pudo leer el cuerpo de la petición |
| `413` | El cuerpo de la petición supera los 10 MiB (no se ejecuta el script) |
| `405` | Petición distinta de POST rechazada (no se ejecuta el script) |
| `500` | El script no se pudo lanzar, tuvo un error de E/S o salió con código distinto de cero |
| `504` | El script superó los segundos de `timeout` y se le terminó |

> **Depurar «¿por qué no se inyectó mi mensaje?»** Si tu emisor registra un `204`, el script se ejecutó bien pero no imprimió nada
> (tras recortar): comprueba que realmente imprima un mensaje. Un `405` significa que la petición llegó al escuchador pero no era
> un POST.

### Variables de entorno

Disponibles para los scripts de hooks:

| Variable | Descripción |
|----------|-------------|
| `HOOK_NAME` | Identificador del hook |
| `HOOK_METHOD` | Método HTTP: siempre `POST` (las demás peticiones nunca llegan al script) |
| `HOOK_PATH` | Ruta de la petición |
| `HOOK_QUERY` | Cadena de consulta |
| `HOOK_CONTENT_TYPE` | Cabecera Content-Type |
| `HOOK_SESSION` | Nombre de la sesión |
| `HOOK_HEADER_*` | Cada cabecera HTTP (en mayúsculas, guiones como guiones bajos) |

### Probar una carga de push de GitHub

Con el daemon en marcha, envía un evento de prueba local desde otra terminal:

```bash
curl -i 'http://127.0.0.1:9876/push?source=local' \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' \
  --data '{"repository":{"full_name":"example/demo"},"ref":"refs/heads/main","pusher":{"name":"alice"},"commits":[{"id":"abc123"}]}'
```

Espera un HTTP `200` con `ok`, seguido de un turno inyectado en la salida del daemon. El script puede leer la cabecera propia como
`HOOK_HEADER_X_GITHUB_EVENT`, la ruta como `HOOK_PATH=/push` y la consulta como `HOOK_QUERY=source=local`. Todas las rutas
aceptan POST; no hay filtro de rutas configurado. El escuchador no valida firmas de webhooks ni ofrece
TLS ni autenticación. Este ejemplo local no valida firmas; añádelo en tu script o proxy antes de
aceptar eventos remotos. Un `200` de un hook significa que el mensaje está en cola, no que la IA haya terminado.

## Bandeja unificada

Todos los mensajes inyectados van a la bandeja de entrada, una cola que cada sesión tiene para sí. Un mensaje nuevo despierta a
una sesión inactiva.

**Orígenes de mensajes:**

- **Schedule**: mensajes programados con la herramienta `schedule`
- **Monitor**: lotes de salida acotados de la herramienta `monitor`
- **BackgroundJob**: trabajos de shell desacoplados terminados
- **TapRun**: trabajos de ejecución de tap terminados
- **Skill**: activaciones de habilidades que requieren inyectar contenido
- **SkillValidator**: resultados de validación de habilidades
- **Inject**: inyección externa con `octomind send`
- **Webhook**: peticiones HTTP de webhooks
- **GuardrailHook**: salida de un script `[[hook]]` posterior al resultado de una salvaguarda (ver
  [Salvaguardas](../usage/18-guardrails.es.md))

- **GuardValidator**: salida de un `[[validator]]` de fin de turno de una salvaguarda (ver [Salvaguardas](../usage/18-guardrails.es.md))

Entre turnos, Octomind toma mensajes del principio de la cola. Los resultados de trabajo en segundo plano que van seguidos pueden
compartir un turno de IA; cada mensaje de `send` o de webhook tiene su propio turno. Durante un turno, Octomind puede recoger un
resultado en segundo plano que esté más atrás en la cola y dejar esperando tus mensajes nuevos. La salida pendiente del mismo
monitor se fusiona y tiene un tamaño máximo. Así que no cuentes con un evento por turno ni con un orden de llegada estricto.

## Preguntas frecuentes

| Síntoma | Qué comprobar |
|---------|---------------|
| `No input provided via stdin` | Envía por tubería un prompt inicial no vacío; stdin vacío se rechaza incluso en un daemon. |
| `send` no encuentra la sesión | Usa una sesión `run` viva, el nombre exacto, el mismo usuario y directorio de ejecución. |
| El hook falla al arrancar | Comprueba nombre y dirección únicos, un script ejecutable existente y un puerto libre. |
| HTTP `204` | El script emitió solo espacios o nada en stdout; imprime el mensaje que quieres inyectar. |
| HTTP `405` | Envía POST, como en el ejemplo con `curl --data` de arriba. |
| HTTP `500` o `504` | Revisa el stderr y el tiempo de espera del script; el tiempo cubre la E/S del script, no la subida del cuerpo. |
| HTTP `200`, pero aún sin respuesta de la IA | El mensaje está en cola; revisa el flujo del daemon y el trabajo actual. |

## Ver también

- [Opciones de run](../../src/commands/run.rs), [arranque de escuchadores](../../src/session/chat/session/main_loop.rs) y [comando
  send](../../src/commands/send.rs).

- [Implementación del hook HTTP](../../src/session/webhook_listener.rs), [validación de hooks](../../src/config/validation.rs)
  y [agrupado de la bandeja](../../src/session/inbox.rs).

- [Hooks propios](../use-cases/09-custom-hooks.es.md): más ejemplos de scripts de hooks.
- [Servidor WebSocket](01-websocket-server.es.md): sesiones remotas por WebSocket.
- [Protocolo ACP](02-acp-protocol.es.md): sesiones stdio y actualizaciones de bandeja en segundo plano.
- [Salvaguardas](../usage/18-guardrails.es.md): scripts de salvaguardas, distintos de los `[[hooks]]` HTTP.
