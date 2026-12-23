# Hooks propios: scripts de webhooks para un agente de IA

Usa escuchadores HTTP con scripts para convertir eventos externos en mensajes para una sesión de Octomind en marcha mediante webhooks
propios. Esta guía es para quien construye integraciones propias con hooks de webhook y cubre la preparación, los scripts ejecutables,
los metadatos de petición y la solución de problemas.

> **`[[hooks]]` frente a `[[hook]]`: dos sistemas distintos.** Este documento trata los **hooks de webhook HTTP** (`[[hooks]]`, en plural, en
> la configuración principal): una petición POST externa ejecuta tu script y, con **salida 0 y stdout no vacío**, la salida se
> inyecta en la sesión. No tiene que ver con el `[[hook]]` de salvaguardas (en singular, en `.agents/guardrails.toml`),
> que corre tras un resultado de herramienta y tiene la regla **invertida**: una **salida distinta de cero con stdout no vacío** inyecta su
> stdout. Si quieres hooks de política tras el resultado de una herramienta, consulta [Salvaguardas](../usage/18-guardrails.es.md). Esta página trata solo
> los escuchadores de webhooks.

## Primeros pasos

Los ejemplos de shell suponen un sistema tipo Unix y un Octomind instalado y configurado. Crea un script ejecutable
mínimo en tu proyecto:

```bash
mkdir -p hooks
cat > hooks/my-hook.sh <<'SH'
#!/bin/sh
set -eu
body=$(cat)
[ -n "$body" ] || exit 0
printf 'External event from %s:\n%s\nPlease summarize this event.\n' "$HOOK_NAME" "$body"
SH
chmod +x hooks/my-hook.sh
```

Añade esto a `hooks.toml` en el directorio de configuración de Octomind. En macOS/Linux el directorio predeterminado es
`~/.local/share/octomind/config`; en Windows, `%LOCALAPPDATA%/octomind/config`. Con `OCTOMIND_DATA_DIR` definido, usa
su subdirectorio `config`. Si `OCTOMIND_CONFIG_PATH` está definido, pon `hooks.toml` junto a ese archivo de configuración.

```toml
[[hooks]]
name = "my-hook"
bind = "127.0.0.1:9876"
script = "./hooks/my-hook.sh"
timeout = 30
```

Arranca desde el directorio del proyecto que contiene `hooks/`. Las rutas relativas de scripts se resuelven desde el directorio de trabajo del proceso
de Octomind; usa una ruta absoluta cuando un servicio arranque desde otro sitio.

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

Desde otra terminal, envía un evento:

```bash
curl -i -X POST http://127.0.0.1:9876/events \
  -H 'Content-Type: text/plain' \
  --data-binary 'Build 42 passed.'
```

Espera un HTTP `200` con cuerpo `ok`. Confirma que la salida del script se encoló, no que la IA haya terminado
de procesarla. Mira la respuesta en la sesión en marcha.

## Configurar y activar hooks

Un hook es un escuchador HTTP, un script ejecutable y una bandeja de sesión. Cada petición sigue esta ruta:

```text
External System (HTTP POST only)
    |
    v
Hook HTTP Listener (bind address:port)
    |
    | passes raw HTTP body to stdin
    | passes headers as HOOK_HEADER_* env vars
    | passes method, path, query as env vars
    v
Your Script (any language, any logic)
    |
    | exit 0 + non-empty stdout → inject message into AI session  (HTTP 200 "ok")
    | exit 0 + empty stdout      → skipped                        (HTTP 204)
    | exit non-zero              → not injected; stderr logged at error level (HTTP 500)
    v
AI Agent Session (processes message with its configured role and tool grants)
```

Controlas todo lo que ocurre entre la petición HTTP y lo que ve la IA.

**El escuchador solo acepta POST.** Un GET, PUT u otro método devuelve `405 Method Not Allowed` y tu script no se
ejecuta. El script no puede definir el cuerpo de la respuesta: stdout va a la bandeja de la sesión. Si tu origen de eventos requiere una
respuesta de desafío, resuélvela en un adaptador o proxy antes de reenviar los eventos a Octomind.

### Campos de configuración

| Campo | Obligatorio / predeterminado | Significado |
|---|---|---|
| `name` | Obligatorio | Identificador único que selecciona `--hook` |
| `bind` | Obligatorio | Dirección IP numérica y puerto, como `127.0.0.1:9876`; no un nombre de host |
| `script` | Obligatorio | Ruta del archivo ejecutable; se invoca directamente, sin analizador de comandos de shell |
| `timeout` | `30` segundos | Límite de ejecución del script; rango válido `1`–`3600` |

La carga de la configuración valida campos no vacíos, nombres y cadenas bind únicos, la sintaxis de la dirección y el rango del tiempo en
todos los hooks configurados. Antes de que cada hook elegido se enlace, el arranque comprueba que su script exista y sea un archivo normal; Unix
requiere además el bit ejecutable. Los no elegidos no pasan esta comprobación del sistema de archivos.

Activa hooks con `octomind run --hook NAME`; repite `--hook` para elegir varios. Solo `run` tiene esta opción y arranca
escuchadores de webhooks HTTP.

### Mantener vivo el escuchador

Los escuchadores de hooks arrancan tanto en sesiones `octomind run` interactivas como no interactivas y se detienen cuando termina la sesión. Una
ejecución no interactiva normal sale cuando no quedan entradas programadas ni trabajo en segundo plano. Usa `--daemon` para
mantenerla viva entre peticiones de webhook; tras salir el proceso, el escuchador desaparece y las conexiones HTTP nuevas fallan en vez
de llegar a una sesión. Usa `--daemon` para un agente desatendido movido por hooks.

Cuando stdin es una terminal, un daemon puede arrancar con entrada vacía y esperar hooks. **Sin** TTY y sin stdin por
tubería, la ejecución falla de inmediato con `No input provided via stdin`. Así que pasa un mensaje inicial por tubería:

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

## Observar los eventos entrantes

En modo `--format jsonl`, cada mensaje de hook sacado de la cola emite un registro `injected` antes del procesado del modelo. Para la
petición del inicio rápido, mostrado con formato para leerlo (el registro JSONL real ocupa una línea):

```json
{
  "type": "injected",
  "source_kind": "webhook",
  "source_label": "webhook my-hook",
  "content": "External event from my-hook:\nBuild 42 passed.\nPlease summarize this event.",
  "session_id": "my-agent"
}
```

Varios mensajes pendientes de la bandeja pueden procesarse juntos en un turno de la IA. Los consumidores posteriores pueden buscar
`"type":"injected"` con `"source_kind":"webhook"` para distinguir los turnos movidos por hooks de los del usuario.

## Escribir un adaptador de eventos

Estos scripts definen formas de entrada de ejemplo, que muestran los comandos POST locales de abajo. Adapta la carga de tu servicio a
esas formas; Octomind aporta el cuerpo crudo y los metadatos sin interpretar eventos propios de cada servicio. Guarda cada script en
el directorio `hooks/` existente y usa la configuración de varios hooks de abajo para activarlo.

### Python: adaptador de un gestor de incidencias

Guarda este ejecutable como `./hooks/jira.py`.

```python
#!/usr/bin/env python3
"""Process the issue-event input shape documented below."""
import json
import os
import sys

payload = json.load(sys.stdin)
event = os.environ.get("HOOK_HEADER_X_ISSUE_EVENT", "")

if event == "issue_created":
    issue = payload["issue"]
    key = issue["key"]
    summary = issue["fields"]["summary"]
    description = issue["fields"].get("description", "No description")
    priority = (issue["fields"].get("priority") or {}).get("name", "Unspecified")
    assignee = (issue["fields"].get("assignee") or {}).get("displayName", "Unassigned")

    print(f"""New issue {key} ({priority}): {summary}
Assigned to: {assignee}

Description:
{description}

Please:
1. Analyze if this issue relates to any recent code changes
2. Identify the relevant source files
3. Suggest an implementation approach if it's a feature, or root cause if it's a bug""")

elif event == "issue_updated":
    changelog = payload.get("changelog", {}).get("items", [])
    status_change = next((c for c in changelog if c["field"] == "status"), None)
    if status_change and status_change["toString"] == "In Review":
        key = payload["issue"]["key"]
        print(f"Issue {key} moved to In Review. Please review the associated code changes.")
    else:
        sys.exit(0)  # Ignore other updates (empty stdout -> HTTP 204)
else:
    sys.exit(0)  # Ignore unknown events (empty stdout -> HTTP 204)
```

### Node.js: adaptador de menciones en un chat

Guarda este ejecutable como `./hooks/slack.js`.

```javascript
#!/usr/bin/env node
const payload = JSON.parse(require('fs').readFileSync(0, 'utf8'));

// Only react to app mentions
if (payload.event?.type !== 'app_mention') {
  process.exit(0);
}

const user = payload.event.user;
const text = payload.event.text.replace(/<@[A-Z0-9]+>/g, '').trim();
const channel = payload.event.channel;

console.log(`Chat request from <@${user}> in #${channel}:

${text}

Summarize the request concisely. Do not send a reply to the chat service.`);
```

### Bash: adaptador de eventos de push

Guarda este ejecutable como `./hooks/github-push.sh` para la configuración de varios hooks de abajo.

```bash
#!/bin/bash
set -euo pipefail
# Requires jq. Minimal hook: extract essentials, let the AI figure out the rest

payload=$(cat)
branch=$(printf '%s' "$payload" | jq -r '.ref | sub("^refs/heads/"; "")')

# Only care about main and develop
case "$branch" in
  main|develop) ;;
  *) exit 0 ;;
esac

commits=$(printf '%s' "$payload" | jq -r '.commits[] | "- \(.message) (\(.author.name))"')
files=$(printf '%s' "$payload" | jq -r '.commits[] | (.added[]?, .modified[]?, .removed[]?)' | sort -u)

echo "Push to $branch:
$commits

Files changed:
$files

Review these changes for issues."
```

### Ruby: alerta de monitorización propia

Guarda este ejecutable como `./hooks/alerts.rb`.

```ruby
#!/usr/bin/env ruby
require 'json'

payload = JSON.parse($stdin.read)
severity = payload['severity']
service = payload['service']
message = payload['message']
metrics = payload['metrics'] || {}

# Only alert on warning and critical
exit 0 unless %w[warning critical].include?(severity)

puts <<~MSG
  #{severity.upcase} alert from #{service}: #{message}

  Metrics: #{metrics.map { |k, v| "#{k}=#{v}" }.join(', ')}

  Please:
  1. Check the #{service} source code for potential causes
  2. Look at recent changes that might have caused this
  3. Suggest immediate mitigation steps
MSG
```

### Go: adaptador de despliegues compilado

Guarda lo siguiente como `hooks/deploy.go`. El código Go no puede llevar shebang; compílalo y configura el ejecutable
resultante como `script` del hook:

```bash
go build -o hooks/deploy hooks/deploy.go
```

```go
package main

import (
    "encoding/json"
    "fmt"
    "io"
    "os"
)

type DeployEvent struct {
    Environment string `json:"environment"`
    Version     string `json:"version"`
    Status      string `json:"status"`
    Services    []struct {
        Name   string `json:"name"`
        Health string `json:"health"`
    } `json:"services"`
}

func main() {
    data, err := io.ReadAll(os.Stdin)
    if err != nil {
        fmt.Fprintln(os.Stderr, err)
        os.Exit(1)
    }
    var event DeployEvent
    if err := json.Unmarshal(data, &event); err != nil {
        fmt.Fprintln(os.Stderr, err)
        os.Exit(1)
    }

    if event.Status != "completed" {
        return // Ignore incomplete deployments: empty stdout produces HTTP 204.
    }

    unhealthy := []string{}
    for _, s := range event.Services {
        if s.Health != "healthy" {
            unhealthy = append(unhealthy, s.Name)
        }
    }

    if len(unhealthy) > 0 {
        fmt.Printf("Deploy %s to %s completed but %d services unhealthy: %v\n",
            event.Version, event.Environment, len(unhealthy), unhealthy)
        fmt.Println("\nInvestigate the unhealthy services and suggest fixes.")
    } else {
        fmt.Printf("Deploy %s to %s successful. All %d services healthy.\n",
            event.Version, event.Environment, len(event.Services))
        fmt.Println("\nRun a quick smoke test on the key API endpoints.")
    }
}
```

## Ejecutar varios hooks

Los ejemplos de Python, Node.js, Bash y Ruby requieren sus intérpretes; el adaptador de Bash necesita además `jq`.
Marca los scripts como ejecutables antes de empezar:

```bash
chmod +x hooks/jira.py hooks/slack.js hooks/github-push.sh hooks/alerts.rb
```

Añade estas entradas a tu `hooks.toml` del directorio de configuración. Cada ruta de script es relativa al directorio de arranque:

```toml
[[hooks]]
name = "github"
bind = "127.0.0.1:9001"
script = "./hooks/github-push.sh"
timeout = 30

[[hooks]]
name = "jira"
bind = "127.0.0.1:9002"
script = "./hooks/jira.py"
timeout = 30

[[hooks]]
name = "monitoring"
bind = "127.0.0.1:9003"
script = "./hooks/alerts.rb"
timeout = 15

[[hooks]]
name = "slack"
bind = "127.0.0.1:9004"
script = "./hooks/slack.js"
timeout = 10
```

```bash
printf '%s\n' 'Standby for adapter events.' | \
  octomind run --name ops-agent --daemon --format jsonl \
  --hook github \
  --hook jira \
  --hook monitoring \
  --hook slack
```

Un agente de IA, cuatro fuentes de eventos, cada una con su script en su lenguaje. Cada hook se enlaza a un puerto distinto (las
direcciones `bind` deben ser únicas). Los eventos entran en la misma conversación, sujeta a sus límites normales de contexto y compresión.
Los scripts pueden correr a la vez; no dependas del orden de llegada HTTP para serializar efectos.

### Probar cada adaptador

Envía un POST a la dirección bind y busca el turno inyectado en el flujo JSONL de la sesión:

```bash
curl -X POST http://127.0.0.1:9001/ \
  -H 'Content-Type: application/json' \
  -d '{"ref":"refs/heads/main","commits":[{"message":"smoke test","author":{"name":"CI"},"modified":["README.md"]}]}'
```

Usa los ejemplos correspondientes para los otros tres adaptadores:

```bash
curl -i -X POST http://127.0.0.1:9002/ \
  -H 'Content-Type: application/json' -H 'X-Issue-Event: issue_created' \
  -d '{"issue":{"key":"APP-42","fields":{"summary":"Login fails","description":"Login returns 500","assignee":null}}}'
curl -i -X POST http://127.0.0.1:9004/ \
  -H 'Content-Type: application/json' \
  -d '{"event":{"type":"app_mention","user":"U42","channel":"C42","text":"Review the latest changes"}}'
curl -i -X POST http://127.0.0.1:9003/ \
  -H 'Content-Type: application/json' \
  -d '{"severity":"warning","service":"api","message":"Latency increased","metrics":{"p95_ms":800}}'
```

Para usar el adaptador Go compilado, añade su configuración y actívalo:

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 30
```

```bash
printf '%s\n' 'Standby for deployment events.' | \
  octomind run --name deploy-agent --daemon --format jsonl --hook deploy
```

```bash
curl -i -X POST http://127.0.0.1:9005/ \
  -H 'Content-Type: application/json' \
  -d '{"environment":"staging","version":"1.2.3","status":"completed","services":[{"name":"api","health":"unhealthy"}]}'
```

Un `200` con cuerpo `ok` significa que el script inyectó un mensaje; un `204`, que salió con 0 y stdout vacío (filtrado);
un `500`, que el script salió con código distinto de cero o falló la ejecución (revisa los registros de error). En la salida
`--format jsonl` del agente deberías ver un registro `injected` con `source_kind` igual a `webhook`.

## Patrones de diseño de scripts

### Filtrar pronto e imprimir una petición completa

Sal con cero sin stdout para ignorar limpiamente un evento. Envía los errores de diagnóstico a stderr y reserva stdout para el
mensaje que deba procesar la IA. Para un script que solo acepte eventos de push, pon esto antes de procesar su cuerpo:

```bash
[ "${HOOK_HEADER_X_GITHUB_EVENT:-}" = "push" ] || exit 0
```

Los adaptadores de arriba incluyen la identidad del evento, los detalles relevantes y una petición concreta. Imprimir un evento de chat no
envía una respuesta a ese servicio; configura las herramientas necesarias y pide explícitamente la entrega si la necesitas.

### Validar una firma antes de imprimir

El escuchador no autentica las peticiones. Para un adaptador cuyo contrato use un HMAC SHA-256 en
`X-Hub-Signature-256`, este script Python completo falla cuando falta el secreto o la firma no es válida. Lee
el cuerpo una vez, verifica exactamente esos bytes y después los analiza:

```python
#!/usr/bin/env python3
import hashlib
import hmac
import json
import os
import sys

secret = os.environ.get("WEBHOOK_SECRET")
if not secret:
    sys.exit("WEBHOOK_SECRET is required")
body = sys.stdin.buffer.read()
signature = os.environ.get("HOOK_HEADER_X_HUB_SIGNATURE_256", "")
expected = "sha256=" + hmac.new(secret.encode(), body, hashlib.sha256).hexdigest()
if not hmac.compare_digest(signature, expected):
    sys.exit("Invalid webhook signature")
payload = json.loads(body)
print(f"Verified event: {payload['message']}\nPlease summarize it.")
```

Guárdalo como `hooks/signed.py`, hazlo ejecutable y aporta tu `WEBHOOK_SECRET` compartido al proceso de Octomind.
`WEBHOOK_SECRET` lo define este script, no es un campo de configuración de Octomind. Para una prueba local, ambos terminales pueden usar el
secreto de prueba explícito de abajo:

```bash
chmod +x hooks/signed.py
export WEBHOOK_SECRET='local-test-only'
```

```toml
[[hooks]]
name = "signed"
bind = "127.0.0.1:9006"
script = "./hooks/signed.py"
timeout = 30
```

```bash
printf '%s\n' 'Standby for signed events.' | \
  octomind run --name signed-agent --daemon --format jsonl --hook signed
```

En la terminal emisora:

```bash
export WEBHOOK_SECRET='local-test-only'
body='{"message":"Build 42 passed"}'
signature=$(printf '%s' "$body" | python3 -c \
  'import hashlib,hmac,os,sys; print("sha256="+hmac.new(os.environ["WEBHOOK_SECRET"].encode(),sys.stdin.buffer.read(),hashlib.sha256).hexdigest())')
curl -i -X POST http://127.0.0.1:9006/ \
  -H 'Content-Type: application/json' \
  -H "X-Hub-Signature-256: $signature" --data-binary "$body"
```

### Dar más tiempo de procesado al script

Para el adaptador de despliegues compilado, aumenta el tiempo de espera de su entrada existente si hace falta:

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 120
```

Sustituye la entrada `deploy` anterior; no añadas un duplicado. El tiempo de espera cubre escribir el stdin del script y esperar la
salida, no la respuesta de la IA ni la subida previa del cuerpo HTTP. Al vencer, el escuchador devuelve `504` y mata el
proceso hijo directo; no garantiza limpiar los descendientes que lanzara el script.

## Preguntas frecuentes

**¿Por qué el arranque dice `No input provided via stdin`?** El arranque de un daemon sin TTY necesita un prompt no vacío por tubería. Usa el
comando completo de arranque por tubería de Primeros pasos.

**¿Por qué falló el arranque antes de escuchar?** Comprueba que exista el nombre de hook elegido, que su script sea ejecutable, que su
intérprete esté instalado y que la dirección bind numérica esté libre. Nombres y cadenas bind deben ser únicos en la configuración.

**¿Por qué se detuvo el escuchador?** Los escuchadores viven con la sesión `run`. Usa `--daemon` para un proceso desatendido que deba
esperar entre peticiones; un `run --hook` interactivo también puede esperar en su prompt. Una ejecución no interactiva normal puede salir
cuando se agoten sus programaciones pendientes y su trabajo en segundo plano.

**¿Por qué no hay respuesta de la IA en curl?** La respuesta HTTP confirma la ejecución del script y la inserción en la bandeja. Lee la
salida de la sesión. Los scripts de hooks no pueden elegir el cuerpo ni el estado de la respuesta HTTP.

**¿Por qué se omitió o rechazó un evento?** Stdout vacío o solo espacios más salida cero produce `204`. Una salida distinta de cero
produce `500` y registra stderr. Un JSON no válido es cosa de tu script. No hay deduplicación de reenvíos en el escuchador:
impleméntala en tu adaptador si tu emisor reintenta peticiones.

Prueba el filtrado y la regla de solo POST contra el hook del inicio rápido:

```bash
curl -i -X POST http://127.0.0.1:9876/events --data-binary ''
curl -i http://127.0.0.1:9876/events
```

Devuelven `204` y `405` respectivamente mientras ese escuchador está en marcha.

## Referencia del escuchador

**Códigos de estado HTTP devueltos a quien llama:**

| Situación | Estado | ¿Inyectado? |
|---|---|---|
| Método distinto de POST | `405 Method Not Allowed` | no: el script no se ejecuta |
| No se pudo leer el cuerpo | `400 Bad Request` | no |
| Salida 0 del script con stdout no vacío | `200 OK` (cuerpo `ok`) | sí |
| Salida 0 con stdout vacío o solo espacios | `204 No Content` | no: se omite |
| Salida distinta de cero / no arrancó / error de E/S de salida | `500 Internal Server Error` | no; las salidas distintas de cero registran stderr y los demás fallos su error |
| El script tardó más que `timeout` | `504 Gateway Timeout` | no |

### Entorno de la petición

El script hereda el entorno del proceso de Octomind más estas variables propias de la petición:

| Variable | Ejemplo | Descripción |
|----------|---------|-------------|
| `HOOK_NAME` | `jira-webhook` | Qué hook se activó |
| `HOOK_METHOD` | `POST` | Método HTTP |
| `HOOK_PATH` | `/webhook/jira` | Ruta de la petición |
| `HOOK_QUERY` | `token=abc` | Cadena de consulta |
| `HOOK_CONTENT_TYPE` | `application/json` | Cabecera Content-Type |
| `HOOK_SESSION` | `my-agent` | Nombre de la sesión |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` | Cualquier cabecera como `HOOK_HEADER_*` |

Úsalas para enrutar distintos tipos de eventos en un script, validar firmas o filtrar por origen.

Los nombres de cabecera van en mayúsculas y los guiones pasan a guiones bajos: `X-Issue-Event` es `HOOK_HEADER_X_ISSUE_EVENT`. Solo se
exportan los valores de cabecera representables como texto. Se acepta cualquier ruta POST; usa `HOOK_PATH` y `HOOK_QUERY` en tu
script si necesitas enrutar. `0.0.0.0` se enlaza a todas las interfaces IPv4; los ejemplos usan loopback para llamadas locales.

Implementación: [escuchador HTTP y ejecución de scripts](../../src/session/webhook_listener.rs), [validación
de la configuración](../../src/config/validation.rs) y [ciclo de vida de la sesión de CLI](../../src/session/chat/session/main_loop.rs).

## Ver también

- [Daemon y hooks](../integration/03-daemon-and-hooks.es.md)
- [Agente por eventos](02-event-driven-agent.es.md)
- [Salvaguardas](../usage/18-guardrails.es.md)
- [Variables de entorno](../reference/04-environment-variables.es.md)
