# Webhooks por eventos: ejecutar un agente de IA ante eventos de GitHub

Usa esta guía para conectar eventos HTTP externos, como webhooks de GitHub, con una sesión persistente de Octomind que ejecuta un
agente de IA. Cubre los scripts de webhooks, el arranque del daemon, los mensajes manuales y la solución de problemas de entrega.

## Primeros pasos

Los ejemplos de shell requieren Bash, `jq` y un Octomind instalado y autenticado. Empieza en el checkout que deba
inspeccionar el agente; recibir un webhook no obtiene ni actualiza ese checkout.

### Arquitectura

```text
GitHub/Slack/PagerDuty
    |
    | HTTP POST
    v
Webhook Hook (HTTP listener on port 9876)
    |
    | stdin: raw HTTP body
    v
Hook Script (github-push.sh)
    |
    | stdout: message for AI (only on exit 0)
    v
Daemon Session Inbox
    |
    v
AI processes event, takes action
```

La **bandeja** es la cola de eventos pendientes del daemon. Cuando un script de hook sale con 0 y produce salida no vacía, ese stdout se
añade a la sesión como el **siguiente mensaje de usuario**: la IA le responde en su siguiente turno, como si lo hubieras escrito
de forma interactiva. El daemon procesa cada evento externo como un turno de usuario aparte cuando llega a la cabeza de la cola.

## Escribir un script de hook

Crea `hooks/github-push.sh` en el checkout con el contenido de abajo:

```bash
mkdir -p hooks
```

El contrato es sencillo y lo decide el **código de salida** del script:

- **Salida 0 con stdout no vacío**: el stdout recortado se inyecta como el siguiente mensaje de usuario (el escuchador responde `200
  ok`).
- **Salida 0 con stdout vacío**: no se inyecta nada; el escuchador responde `204 No Content`.
- **Salida distinta de cero**: no se inyecta nada; el escuchador responde `500` y registra el stderr del script en nivel de error.

Para un evento ignorado a propósito, sal con `0` sin imprimir nada para que el emisor reciba `204`. Reserva la salida
distinta de cero para fallos reales del script, que devuelven `500` y pueden activar la política de reintentos o alertas del emisor.

```bash
#!/bin/bash
# ./hooks/github-push.sh
set -euo pipefail

payload=$(cat)

repo=$(echo "$payload" | jq -r '.repository.full_name')
branch=$(echo "$payload" | jq -r '.ref' | sed 's|refs/heads/||')
pusher=$(echo "$payload" | jq -r '.pusher.name')
commits=$(echo "$payload" | jq -r '.commits | length')

# Only react to main branch
if [ "$branch" != "main" ]; then
  exit 0  # Empty stdout = nothing injected (sender gets HTTP 204)
fi

# Show up to 20 distinct paths across all commits in the payload
files=$(printf '%s' "$payload" |
  jq -r '.commits[] | (.added[]?, .modified[]?, .removed[]?)' |
  sort -u | sed -n '1,20p')

cat <<EOF
Push to $repo/$branch by $pusher ($commits commits).

Changed files:
$files

Please:
1. Review the changes for potential issues
2. Check if any tests might be affected
3. Summarize the changes in 2-3 sentences
EOF
```

Hazlo ejecutable:

```bash
chmod +x ./hooks/github-push.sh
```

## Configurar el hook

Añade este bloque a un archivo `.toml` del directorio de configuración de Octomind: `$OCTOMIND_DATA_DIR/config` si está redefinido; si no,
`~/.local/share/octomind/config` en Linux/macOS o `%LOCALAPPDATA%/octomind/config` en Windows. Las rutas relativas de scripts
se resuelven desde el directorio de trabajo del proceso.

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/github-push.sh"
timeout = 30
```

Cada hook necesita un **`name` único** y una **dirección `bind` única**. `bind` debe ser una IP numérica con puerto (por ejemplo,
`127.0.0.1:9876`), `script` no puede estar vacío y `timeout` debe estar entre 1 y 3600 segundos (por defecto 30). Octomind
los valida al arrancar y se niega a iniciar si se incumple alguna regla. Un script activado debe existir, ser un archivo y ser
ejecutable en Unix.

## Arrancar el daemon

```bash
printf 'Wait for events and review the local checkout when requested.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl --hook github-push
```

`--daemon` mantiene una sesión no interactiva esperando trabajo de la bandeja. Usa `--format jsonl` para salida legible por máquina.
Con stdin de terminal puedes omitir el prompt inicial; con stdin que no sea terminal (incluido `/dev/null`), el arranque requiere un
prompt no vacío, como arriba. `--name` es opcional, pero da a los emisores un nombre de sesión predecible; reutilizarlo reanuda
el historial existente.

## Entregar un evento

Envía este ejemplo local desde otra terminal. Una respuesta `200` confirma que se encoló, no que la revisión de la IA haya terminado:

```bash
curl -i http://127.0.0.1:9876/ \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' \
  --data '{
    "repository":{"full_name":"example/project"}, "ref":"refs/heads/main",
    "pusher":{"name":"ci"},
    "commits":[{
      "added":["src/lib.rs"], "modified":["src/main.rs"], "removed":["src/old.rs"]
    }]
  }'
```

El escuchador implementa un manejo de POST HTTP simple; no verifica firmas de webhooks ni ofrece TLS. Para un emisor
externo, pon la autenticación y TLS en tu proxy de entrada y reenvía las peticiones verificadas a este escuchador en loopback. El
script recibe las cabeceras de la petición si implementas ahí la verificación del emisor.

### Varios hooks

Puedes activar varios hooks configurados repitiendo `--hook`. Por ejemplo, añade un segundo escuchador con el mismo
script (conserva una vez el bloque `github-push` de arriba):

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/github-push.sh"
timeout = 15
```

Detén el primer daemon antes de arrancar este sustituto, porque ambos activan el escuchador en el puerto 9876:

```bash
printf 'Wait for push events.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl \
      --hook github-push --hook github-push-secondary
```

### Inyectar mensajes a mano

Además de los webhooks, puedes inyectar mensajes directamente:

```bash
echo "Summarize what happened in the last hour" | octomind send --name code-monitor
```

`octomind send` conecta con la sesión en marcha por un socket Unix por sesión (`<run_dir>/<stem>.sock`, con los nombres largos
acortados y resumidos con hash) o, en Windows, por un canal con nombre (`\\.\pipe\octomind-<name>`). Solo funciona **mientras esté vivo un daemon
o sesión con ese nombre**; si no hay ninguna en marcha, falla con `no running session named '<name>'`. El mensaje
no puede estar vacío, y `send` lee `ok` si va bien o una cadena de error. (Puedes pasar el mensaje como argumento
en vez de por stdin.) La CLI imprime un recibo de envío, no la respuesta de la IA:

```bash
octomind send --name code-monitor 'Summarize the events received so far.'
```

En Unix, `run_dir` es `$XDG_RUNTIME_DIR/octomind` si está definido; si no, el directorio temporal del sistema más `octomind-<uid>`.
Es local a la máquina y no está bajo `OCTOMIND_DATA_DIR`.

### Reaccionar a trabajo en segundo plano

Los resultados de agentes y taps en segundo plano también llegan por la bandeja; ver [delegación
multiagente](05-multi-agent-delegation.es.md). Son continuaciones gestionadas por el sistema y pueden agruparse. Los webhooks
y `send` llevan turnos de usuario separados. JSONL emite un evento `injected` con `source_kind`, `source_label`, `content` y
`session_id` por cada mensaje de la bandeja.

## Preguntas frecuentes

- **¿Por qué el arranque dice que no se dio entrada?** Usa el prompt de arranque por tubería de arriba cuando stdin no sea una terminal.
- **¿Por qué falla el hook antes de escuchar?** Comprueba que el hook elegido exista, que el script sea ejecutable y que su
  puerto esté libre. Solo se activan los hooks nombrados con `--hook`.
- **¿Por qué llegó el HTTP 200 antes de una revisión?** Confirma que la salida del script entró en la bandeja en memoria. No es
  un recibo de entrega duradero ni una señal de que la IA haya terminado; los mensajes pendientes no sobreviven a la salida del proceso.
- **¿Por qué falló un turno si el daemon siguió vivo?** El daemon registra los fallos de respuesta de la API y sigue escuchando;
  las ejecuciones de una sola vez devuelven esos errores. Los errores de preparación pueden aún terminar el daemon.
- **¿Dónde están los archivos cambiados?** El agente puede usar sus herramientas configuradas sobre el checkout local. El webhook de ejemplo solo
  aporta metadatos y no sincroniza archivos fuente.

## Entorno del script del hook

Tu script recibe mucho contexto por variables de entorno:

| Variable | Ejemplo |
|----------|---------|
| `HOOK_NAME` | `github-push` |
| `HOOK_METHOD` | `POST` |
| `HOOK_PATH` | `/` (la ruta a la que haya hecho POST el emisor) |
| `HOOK_QUERY` | `repo=foo&action=push` (cadena de consulta cruda, vacía si no hay) |
| `HOOK_CONTENT_TYPE` | `application/json` |
| `HOOK_SESSION` | `code-monitor` |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` |

El escuchador sirve todas las rutas (solo exige el método `POST`), así que `HOOK_PATH` refleja la URL que usó el emisor.
Cada cabecera de petición con un valor decodificable como texto se expone además como `HOOK_HEADER_<NAME>` (en mayúsculas,
guiones sustituidos por guiones bajos).

Úsalas para enrutar distintos tipos de eventos en un único script:

```bash
#!/bin/bash
event="$HOOK_HEADER_X_GITHUB_EVENT"
payload=$(cat)   # read the HTTP body once — stdin can only be consumed a single time

case "$event" in
  push)
    echo "Code pushed: $(echo "$payload" | jq -r '.commits | length') commits"
    ;;
  pull_request)
    echo "PR $(echo "$payload" | jq -r '.action'): $(echo "$payload" | jq -r '.pull_request.title')"
    ;;
  *)
    exit 0  # Unknown event: empty stdout, nothing injected (HTTP 204)
    ;;
esac
```

## Respuestas HTTP

El escuchador devuelve un código de estado que el emisor del webhook puede usar para reintentos y salud:

| Estado | Significado |
|--------|---------|
| `200` | El script salió con 0 con salida; mensaje inyectado (cuerpo `ok`) |
| `204` | El script salió con 0 sin salida; nada inyectado |
| `400` | No se pudo leer el cuerpo de la petición |
| `405` | La petición no era `POST` |
| `413` | Cuerpo de más de 10 MiB; el script no se ejecuta |
| `500` | El script salió con código distinto de cero, no arrancó o tuvo un error de E/S |
| `504` | El script superó su `timeout` |

Una salida distinta de cero del script devuelve `500` al emisor (cuerpo `Script error (exit N)`) y registra su stderr en nivel de error,
así que un 500 en tu proveedor de webhooks suele significar que el script del hook falló o abandonó a propósito, no que
Octomind esté caído.

## Ver también

- [Referencia de la CLI](../reference/01-cli-reference.es.md)
- [Hooks propios](09-custom-hooks.es.md)
- [Delegación multiagente](05-multi-agent-delegation.es.md)
