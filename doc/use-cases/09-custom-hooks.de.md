# Eigene Hooks: Webhook-Skripte für einen KI-Agenten

Mit skriptgestützten HTTP-Listenern machst du über eigene Webhook-Hooks externe Ereignisse zu Nachrichten für eine laufende Octomind-Sitzung. Diese
Anleitung ist für eigene Integrationen und behandelt Einrichtung, ausführbare Skripte, Anfragemetadaten und Fehlersuche.

> **`[[hooks]]` und `[[hook]]` — zwei verschiedene Systeme.** Dieses Dokument behandelt **HTTP-Webhook-Hooks** (`[[hooks]]`, Plural, in der Hauptkonfiguration): eine externe POST-Anfrage führt dein Skript aus, und bei **Exit 0 mit nicht leerem stdout** wird die Ausgabe in die Sitzung eingespeist. Das hat nichts mit dem Guardrail `[[hook]]` (Singular, in `.agents/guardrails.toml`) zu tun, der nach einem Tool-Ergebnis läuft und die **umgekehrte** Regel hat — ein **Exit ungleich null mit nicht leerem stdout** speist sein stdout ein. Für Richtlinien-Hooks nach Tool-Ergebnissen siehe [Guardrails](../usage/18-guardrails.de.md). Diese Seite behandelt nur die Webhook-Listener.

## Loslegen

Die Shell-Beispiele unten setzen ein Unix-artiges System und ein installiertes, konfiguriertes Octomind voraus. Lege ein minimales ausführbares
Skript in deinem Projekt an:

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

Füge dies in `hooks.toml` im Konfigurationsverzeichnis von Octomind ein. Unter macOS/Linux ist das Standardverzeichnis
`~/.local/share/octomind/config`, unter Windows `%LOCALAPPDATA%/octomind/config`. Ist `OCTOMIND_DATA_DIR` gesetzt, nutze dessen Unterverzeichnis
`config`. Ist `OCTOMIND_CONFIG_PATH` gesetzt, lege `hooks.toml` neben die gewählte Konfigurationsdatei.

```toml
[[hooks]]
name = "my-hook"
bind = "127.0.0.1:9876"
script = "./hooks/my-hook.sh"
timeout = 30
```

Starte aus dem Projektverzeichnis, das `hooks/` enthält. Relative Skriptpfade werden ab dem Arbeitsverzeichnis des Octomind-Prozesses aufgelöst;
nutze einen absoluten Skriptpfad, wenn ein Dienst anderswo startet.

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

Poste aus einem anderen Terminal ein Ereignis:

```bash
curl -i -X POST http://127.0.0.1:9876/events \
  -H 'Content-Type: text/plain' \
  --data-binary 'Build 42 passed.'
```

Erwarte HTTP `200` mit Body `ok`. Das bestätigt, dass die Skriptausgabe eingereiht wurde, nicht dass die KI fertig ist. Beobachte die laufende Sitzung
auf die Antwort.

## Hooks konfigurieren und aktivieren

Ein Hook besteht aus HTTP-Listener, ausführbarem Skript und Sitzungs-Inbox. Jede Anfrage geht diesen Weg:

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

Alles zwischen HTTP-Anfrage und dem, was die KI sieht, steuerst du.

**Der Listener nimmt nur POST an.** GET, PUT oder andere Methoden liefern `405 Method Not Allowed`, und dein Skript läuft nie. Das Skript kann den
Antwort-Body nicht setzen: stdout geht in die Sitzungs-Inbox. Braucht deine Ereignisquelle eine Challenge-Antwort, behandle sie in einem Adapter oder
Proxy vor der Weiterleitung an Octomind.

### Konfigurationsfelder

| Feld | Pflicht/Standard | Bedeutung |
|---|---|---|
| `name` | Erforderlich | Eindeutige Kennung, gewählt mit `--hook` |
| `bind` | Erforderlich | Numerische IP-Adresse mit Port, z. B. `127.0.0.1:9876`; kein Hostname |
| `script` | Erforderlich | Pfad zur ausführbaren Datei; direkt gestartet, ohne Shell-Befehlsparser |
| `timeout` | `30` Sekunden | Zeitlimit des Skripts; gültig `1`–`3600` |

Das Laden der Konfiguration prüft nicht leere Felder, eindeutige Hook-Namen und Bind-Strings, die Adresssyntax und den Timeout-Bereich aller
konfigurierten Hooks. Vor dem Binden jedes gewählten Hooks prüft der Start, dass sein Skript existiert und eine reguläre Datei ist; Unix verlangt
zusätzlich das Ausführbar-Bit. Nicht gewählte Hooks werden nicht so geprüft.

Aktiviere Hooks mit `octomind run --hook NAME`; wiederhole `--hook` für mehrere. Nur `run` hat dieses Flag und startet HTTP-Webhook-Listener.

### Den Listener am Leben halten

Hook-Listener starten in interaktiven und nicht interaktiven `octomind run`-Sitzungen und enden mit der Sitzung. Ein normaler nicht interaktiver Lauf
endet, sobald keine geplanten Einträge oder Hintergrundarbeit mehr da sind. Nutze `--daemon`, um ihn zwischen Webhook-Anfragen am Leben zu halten;
nach Prozessende ist der Listener weg, und neue HTTP-Verbindungen scheitern, statt eine Sitzung zu erreichen. Nutze `--daemon` für einen
unbeaufsichtigten Hook-gesteuerten Agenten.

Ist stdin ein Terminal, darf ein Daemon mit leerer Eingabe starten und im Leerlauf auf Hooks warten. **Ohne** TTY und ohne gepiptes stdin scheitert
der Lauf sofort mit `No input provided via stdin`. Leite also eine erste Nachricht hinein:

```bash
printf '%s\n' 'Standby for webhook events.' | \
  octomind run --name my-agent --daemon --format jsonl --hook my-hook
```

## Eingehende Ereignisse beobachten

Im Modus `--format jsonl` gibt jede entnommene Hook-Nachricht vor der Modellverarbeitung einen Eintrag `injected` aus. Für die Schnellstart-Anfrage,
zur Lesbarkeit formatiert (der echte JSONL-Eintrag ist eine Zeile):

```json
{
  "type": "injected",
  "source_kind": "webhook",
  "source_label": "webhook my-hook",
  "content": "External event from my-hook:\nBuild 42 passed.\nPlease summarize this event.",
  "session_id": "my-agent"
}
```

Mehrere wartende Inbox-Nachrichten können in einem KI-Zug zusammen verarbeitet werden. Nachgelagerte Konsumenten unterscheiden Hook-Züge von
Nutzerzügen per `"type":"injected"` mit `"source_kind":"webhook"`.

## Einen Ereignisadapter schreiben

Diese Skripte definieren beispielhafte Eingabeformen, die die lokalen POST-Befehle unten zeigen. Passe die Nutzlast deines Dienstes an diese Formen
an; Octomind liefert rohen Body und Metadaten, ohne dienstspezifische Ereignisse zu deuten. Speichere jedes Skript im vorhandenen Verzeichnis
`hooks/` und aktiviere es mit der Konfiguration für mehrere Hooks unten.

### Python: Adapter für einen Issue-Tracker

Speichere diese ausführbare Datei als `./hooks/jira.py`.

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

### Node.js: Adapter für Chat-Erwähnungen

Speichere diese ausführbare Datei als `./hooks/slack.js`.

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

### Bash: Adapter für Push-Ereignisse

Speichere diese ausführbare Datei als `./hooks/github-push.sh` für die Konfiguration mehrerer Hooks unten.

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

### Ruby: eigener Monitoring-Alarm

Speichere diese ausführbare Datei als `./hooks/alerts.rb`.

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

### Go: kompilierter Deployment-Adapter

Speichere Folgendes als `hooks/deploy.go`. Go-Quelltext kann kein Shebang enthalten; kompiliere ihn und konfiguriere die erzeugte ausführbare Datei
als `script` des Hooks:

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

## Mehrere Hooks ausführen

Die Beispiele in Python, Node.js, Bash und Ruby verlangen ihre Interpreter; der Bash-Adapter braucht außerdem `jq`. Mache die Skripte vor dem Start
ausführbar:

```bash
chmod +x hooks/jira.py hooks/slack.js hooks/github-push.sh hooks/alerts.rb
```

Füge diese Einträge in die `hooks.toml` deines Konfigurationsverzeichnisses ein. Jeder Skriptpfad ist relativ zum Startverzeichnis:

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

Ein KI-Agent, vier Ereignisquellen, jede mit eigenem Skript in eigener Sprache. Jeder Hook bindet einen eigenen Port (die `bind`-Adressen müssen
eindeutig sein). Die Ereignisse gehen ins selbe Gespräch, mit seinen normalen Grenzen für Kontext und Komprimierung. Skripte können gleichzeitig
laufen; verlasse dich nicht auf die HTTP-Ankunftsreihenfolge, um Seiteneffekte zu serialisieren.

### Jeden Adapter testen

Sende ein POST an die Bind-Adresse und beobachte den JSONL-Strom der Sitzung auf den eingespeisten Zug:

```bash
curl -X POST http://127.0.0.1:9001/ \
  -H 'Content-Type: application/json' \
  -d '{"ref":"refs/heads/main","commits":[{"message":"smoke test","author":{"name":"CI"},"modified":["README.md"]}]}'
```

Nutze passende Testdaten für die anderen drei Adapter:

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

Um den kompilierten Go-Adapter zu nutzen, füge seine Konfiguration hinzu und aktiviere ihn:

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

Ein `200` mit Body `ok` heißt, das Skript hat eine Nachricht eingespeist; `204` heißt, es endete mit 0 und leerem stdout (ausgefiltert); `500` heißt, es endete
ungleich null oder die Ausführung scheiterte (sieh in die Fehlerlogs). In der `--format jsonl`-Ausgabe des Agenten solltest du einen Eintrag
`injected` mit `source_kind` gleich `webhook` sehen.

## Muster für Skripte

### Früh filtern und eine vollständige Anfrage ausgeben

Ende mit null ohne stdout, um ein Ereignis sauber zu ignorieren. Schicke Diagnosefehler nach stderr und behalte stdout für die Nachricht, die die KI
verarbeiten soll. Setze bei einem Skript, das nur Push-Ereignisse annimmt, dies vor die Verarbeitung des Bodys:

```bash
[ "${HOOK_HEADER_X_GITHUB_EVENT:-}" = "push" ] || exit 0
```

Die Adapter oben enthalten die Ereigniskennung, relevante Details und eine konkrete Anfrage. Das Ausgeben eines Chat-Ereignisses sendet keine Antwort an
den Chat-Dienst; konfiguriere die nötigen Tools und verlange die Zustellung ausdrücklich, falls du sie brauchst.

### Eine Signatur vor dem Ausgeben prüfen

Der Listener authentifiziert Anfragen nicht selbst. Für einen Adapter, dessen Vertrag ein SHA-256-HMAC in `X-Hub-Signature-256` nutzt, scheitert
dieses vollständige Python-Skript, wenn das Geheimnis fehlt oder die Signatur ungültig ist. Es liest den Body einmal, prüft genau diese Bytes und
parst sie dann:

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

Speichere es als `hooks/signed.py`, mache es ausführbar und gib dem Octomind-Prozess dein gemeinsames `WEBHOOK_SECRET`. `WEBHOOK_SECRET` definiert
dieses Skript, es ist kein Konfigurationsfeld von Octomind. Für einen lokalen Test können beide Terminals das folgende ausdrückliche Testgeheimnis
nutzen:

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

Im sendenden Terminal:

```bash
export WEBHOOK_SECRET='local-test-only'
body='{"message":"Build 42 passed"}'
signature=$(printf '%s' "$body" | python3 -c \
  'import hashlib,hmac,os,sys; print("sha256="+hmac.new(os.environ["WEBHOOK_SECRET"].encode(),sys.stdin.buffer.read(),hashlib.sha256).hexdigest())')
curl -i -X POST http://127.0.0.1:9006/ \
  -H 'Content-Type: application/json' \
  -H "X-Hub-Signature-256: $signature" --data-binary "$body"
```

### Mehr Verarbeitungszeit fürs Skript

Erhöhe beim kompilierten Deployment-Adapter bei Bedarf den Timeout des bestehenden Eintrags:

```toml
[[hooks]]
name = "deploy"
bind = "127.0.0.1:9005"
script = "./hooks/deploy"
timeout = 120
```

Ersetze den früheren `deploy`-Eintrag; hänge kein Duplikat an. Der Timeout umfasst das Schreiben auf stdin und das Warten auf Ausgabe, nicht die
Antwort der KI oder den vorherigen Upload des HTTP-Bodys. Bei Ablauf liefert der Listener `504` und beendet das direkte Kind; das Aufräumen vom Skript
gestarteter Nachfahren ist nicht garantiert.

## Häufige Fragen

**Warum meldet der Start `No input provided via stdin`?** Ein Daemon-Start ohne TTY braucht einen nicht leeren gepipten Prompt. Nutze den
vollständigen Startbefehl unter „Loslegen“.

**Warum scheiterte der Start vor dem Lauschen?** Prüfe, ob der gewählte Hook-Name existiert, sein Skript ausführbar ist, der Interpreter installiert
und die numerische Bind-Adresse frei ist. Namen und Bind-Strings müssen in der Konfiguration eindeutig sein.

**Warum stoppte der Listener?** Listener leben mit der `run`-Sitzung. Nutze `--daemon` für einen unbeaufsichtigten Prozess, der zwischen Anfragen
warten muss; ein interaktives `run --hook` kann auch an seinem Prompt warten. Ein normaler nicht interaktiver Lauf kann enden, sobald Zeitpläne und
Hintergrundarbeit erschöpft sind.

**Warum ist in curl keine KI-Antwort?** Die HTTP-Antwort bestätigt Skriptausführung und Einreihen in die Inbox. Lies die Sitzungsausgabe.
Hook-Skripte können weder Body noch Status der HTTP-Antwort selbst wählen.

**Warum wurde ein Ereignis übersprungen oder abgelehnt?** Leeres stdout bzw. nur Leerraum mit Exit null ergibt `204`. Exit ungleich null ergibt
`500` und protokolliert stderr. Ungültiges JSON ist Sache deines Skripts. Eine Deduplizierung wiederholter Zustellungen gibt es auf Listener-Ebene
nicht: setze sie im Adapter um, wenn dein Absender wiederholt.

Teste Filtern und Nur-POST-Regel am Schnellstart-Hook:

```bash
curl -i -X POST http://127.0.0.1:9876/events --data-binary ''
curl -i http://127.0.0.1:9876/events
```

Diese liefern, während der Listener läuft, `204` bzw. `405`.

## Referenz des Listeners

**An den Aufrufer gelieferte HTTP-Statuscodes:**

| Situation | Status | Eingespeist? |
|---|---|---|
| Nicht-POST-Methode | `405 Method Not Allowed` | nein — Skript läuft nicht |
| Body nicht lesbar | `400 Bad Request` | nein |
| Skript-Exit 0, nicht leeres stdout | `200 OK` (Body `ok`) | ja |
| Skript-Exit 0, leeres stdout bzw. nur Leerraum | `204 No Content` | nein — übersprungen |
| Skript-Exit ungleich null / Start gescheitert / IO-Fehler der Ausgabe | `500 Internal Server Error` | nein; Exit ungleich null protokolliert stderr, andere Fehler ihre Meldung |
| Skript lief länger als `timeout` | `504 Gateway Timeout` | nein |

### Umgebung der Anfrage

Das Skript erbt die Umgebung des Octomind-Prozesses plus diese anfragespezifischen Variablen:

| Variable | Beispiel | Beschreibung |
|----------|---------|-------------|
| `HOOK_NAME` | `jira-webhook` | Welcher Hook ausgelöst hat |
| `HOOK_METHOD` | `POST` | HTTP-Methode |
| `HOOK_PATH` | `/webhook/jira` | Anfragepfad |
| `HOOK_QUERY` | `token=abc` | Query-String |
| `HOOK_CONTENT_TYPE` | `application/json` | Header Content-Type |
| `HOOK_SESSION` | `my-agent` | Sitzungsname |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` | Jeder Header als `HOOK_HEADER_*` |

Damit routest du Ereignisarten in einem Skript, prüfst Signaturen oder filterst nach Quelle.

Header-Namen werden groß geschrieben, Bindestriche zu Unterstrichen: `X-Issue-Event` wird `HOOK_HEADER_X_ISSUE_EVENT`. Nur als Text darstellbare
Header-Werte werden exportiert. Jeder POST-Pfad wird angenommen; nutze `HOOK_PATH` und `HOOK_QUERY` im Skript zum Routen. `0.0.0.0` bindet alle
IPv4-Schnittstellen; die Beispiele binden den Loopback für lokale Aufrufer.

Implementierung: [HTTP-Listener und Skriptausführung](../../src/session/webhook_listener.rs),
[Konfigurationsprüfung](../../src/config/validation.rs) und
[Sitzungslebenszyklus der CLI](../../src/session/chat/session/main_loop.rs).

## Siehe auch

- [Daemon und Hooks](../integration/03-daemon-and-hooks.de.md)
- [Ereignisgesteuerter Agent](02-event-driven-agent.de.md)
- [Guardrails](../usage/18-guardrails.de.md)
- [Umgebungsvariablen](../reference/04-environment-variables.de.md)
