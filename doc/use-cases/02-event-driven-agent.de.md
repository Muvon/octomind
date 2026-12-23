# Ereignisgesteuerte Webhooks: einen KI-Agenten auf GitHub-Ereignisse laufen lassen

Mit dieser Anleitung verbindest du externe HTTP-Ereignisse, etwa GitHub-Webhooks, mit einer dauerhaften Octomind-Sitzung, die einen KI-Agenten
ausführt. Sie behandelt Webhook-Skripte, den Start des Daemons, manuelle Nachrichten und die Fehlersuche bei der Zustellung.

## Loslegen

Die Shell-Beispiele verlangen Bash, `jq` und ein installiertes, authentifiziertes Octomind. Starte in dem Checkout, den der Agent ansehen soll; der
Empfang eines Webhooks holt oder aktualisiert diesen Checkout nicht.

### Architektur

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

Die **Inbox** ist die Warteschlange offener Ereignisse des Daemons. Endet ein Hook-Skript mit 0 und nicht leerer Ausgabe, wird dieses stdout der
Sitzung als **nächste Nutzernachricht** hinzugefügt — die KI antwortet im nächsten Zug, als hättest du es interaktiv getippt. Der Daemon verarbeitet
jedes externe Ereignis als eigenen Nutzerzug, sobald es vorn in der Schlange steht.

## Ein Hook-Skript schreiben

Lege `hooks/github-push.sh` im Checkout mit folgendem Inhalt an:

```bash
mkdir -p hooks
```

Der Vertrag ist einfach und entscheidet sich am **Exit-Code** des Skripts:

- **Exit 0 mit nicht leerem stdout** — das getrimmte stdout wird als nächste Nutzernachricht eingespeist (der Listener antwortet `200 ok`).
- **Exit 0 mit leerem stdout** — nichts wird eingespeist; der Listener antwortet `204 No Content`.
- **Exit ungleich null** — nichts wird eingespeist; der Listener antwortet `500` und protokolliert das stderr des Skripts auf Fehlerstufe.

Für ein bewusst ignoriertes Ereignis ende mit `0` ohne Ausgabe, damit der Absender `204` bekommt. Behalte Exit ungleich null für echte
Skriptfehler, die `500` liefern und beim Absender Wiederholung oder Alarm auslösen können.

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

Mache es ausführbar:

```bash
chmod +x ./hooks/github-push.sh
```

## Den Hook konfigurieren

Füge diesen Block in eine `.toml`-Datei im Konfigurationsverzeichnis von Octomind ein: `$OCTOMIND_DATA_DIR/config`, wenn überschrieben, sonst
`~/.local/share/octomind/config` unter Linux/macOS oder `%LOCALAPPDATA%/octomind/config` unter Windows. Relative Skriptpfade werden ab dem
Arbeitsverzeichnis des Prozesses aufgelöst.

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/github-push.sh"
timeout = 30
```

Jeder Hook braucht einen **eindeutigen `name`** und eine **eindeutige `bind`-Adresse**. `bind` muss eine numerische IP mit Port sein (z. B.
`127.0.0.1:9876`), `script` darf nicht leer sein, und `timeout` muss zwischen 1 und 3600 Sekunden liegen (Standard 30). Octomind prüft das beim
Start und startet bei Verstoß nicht. Ein aktiviertes Skript muss existieren, eine Datei sein und unter Unix ausführbar.

## Den Daemon starten

```bash
printf 'Wait for events and review the local checkout when requested.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl --hook github-push
```

`--daemon` hält eine nicht interaktive Sitzung bereit für Inbox-Arbeit. Nutze `--format jsonl` für maschinenlesbare Ausgabe. Mit Terminal-stdin
kannst du den ersten Prompt weglassen; mit Nicht-Terminal-stdin (auch `/dev/null`) verlangt der Start wie oben einen nicht leeren Prompt. `--name` ist
optional, gibt Absendern aber einen vorhersagbaren Sitzungsnamen; ein wiederverwendeter Name setzt den Verlauf fort.

## Ein Ereignis zustellen

Sende diese lokale Testnutzlast aus einem anderen Terminal. Eine Antwort `200` bestätigt das Einreihen, nicht den Abschluss des KI-Reviews:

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

Der Listener behandelt schlichtes HTTP-POST; er prüft keine Webhook-Signaturen und bietet kein TLS. Für einen externen Absender lege Authentifizierung
und TLS in deinen Ingress-Proxy und leite geprüfte Anfragen an diesen Loopback-Listener weiter. Das Skript erhält die Anfrage-Header, falls du die
Absenderprüfung dort umsetzt.

### Mehrere Hooks

Du kannst mehrere konfigurierte Hooks aktivieren, indem du `--hook` wiederholst. Füge zum Beispiel einen zweiten Listener mit demselben Skript hinzu
(den Block `github-push` oben nur einmal behalten):

```toml
[[hooks]]
name = "github-push-secondary"
bind = "127.0.0.1:9877"
script = "./hooks/github-push.sh"
timeout = 15
```

Stoppe den ersten Daemon, bevor du diesen Ersatz startest, denn beide aktivieren den Listener auf Port 9876:

```bash
printf 'Wait for push events.\n' \
  | octomind run developer --name code-monitor --daemon --format jsonl \
      --hook github-push --hook github-push-secondary
```

### Nachrichten von Hand einspeisen

Neben Webhooks kannst du Nachrichten direkt einspeisen:

```bash
echo "Summarize what happened in the last hour" | octomind send --name code-monitor
```

`octomind send` verbindet sich mit der laufenden Sitzung über einen Unix-Socket je Sitzung (`<run_dir>/<stem>.sock`, lange Namen gekürzt und
gehasht) oder unter Windows über eine Named Pipe (`\\.\pipe\octomind-<name>`). Er funktioniert nur, **solange ein Daemon bzw. eine Sitzung dieses
Namens läuft** — sonst scheitert er mit `no running session named '<name>'`. Die Nachricht darf nicht leer sein, und `send` liest bei Erfolg `ok` oder
einen Fehlerstring zurück. (Du kannst die Nachricht auch als Argument statt über stdin übergeben.) Die CLI druckt eine Sendebestätigung, nicht die
KI-Antwort:

```bash
octomind send --name code-monitor 'Summarize the events received so far.'
```

Unter Unix ist `run_dir` `$XDG_RUNTIME_DIR/octomind`, falls gesetzt, sonst das System-Temp-Verzeichnis plus `octomind-<uid>`. Es ist host-lokal und
liegt nicht unter `OCTOMIND_DATA_DIR`.

### Auf Hintergrundarbeit reagieren

Ergebnisse von Hintergrundagenten und Tap-Läufen kommen ebenfalls über die Inbox; siehe
[Delegation an mehrere Agenten](05-multi-agent-delegation.de.md). Sie sind vom System verwaltete Fortsetzungen und können gebündelt werden. Webhooks und
`send` tragen getrennte Nutzerzüge. JSONL gibt für jede Inbox-Nachricht ein Ereignis `injected` mit `source_kind`, `source_label`, `content` und
`session_id` aus.

## Häufige Fragen

- **Warum meldet der Start, es gebe keine Eingabe?** Nutze den gepipten Start-Prompt oben, wenn stdin kein Terminal ist.
- **Warum scheitert der Hook vor dem Lauschen?** Prüfe, ob der gewählte Hook existiert, das Skript ausführbar ist und sein Port frei ist. Nur mit `--hook` genannte Hooks werden aktiviert.
- **Warum kam HTTP 200 vor einem Review?** Es bestätigt, dass die Skriptausgabe in die In-Memory-Inbox kam. Das ist weder eine dauerhafte Zustellquittung noch ein Signal, dass die KI fertig ist; offene Inbox-Nachrichten überleben das Prozessende nicht.
- **Warum scheiterte ein Zug, während der Daemon weiterlief?** Der Daemon protokolliert fehlgeschlagene API-Antworten und hört weiter zu; Einzelläufe geben diese Fehler zurück. Fehler bei Einrichtung oder Vorbereitung können den Daemon trotzdem beenden.
- **Wo sind die geänderten Dateien?** Der Agent kann seine konfigurierten Tools auf dem lokalen Checkout nutzen. Der Beispiel-Webhook liefert nur Metadaten und synchronisiert keine Quelldateien.

## Umgebung des Hook-Skripts

Dein Skript bekommt reichlich Kontext über Umgebungsvariablen:

| Variable | Beispiel |
|----------|---------|
| `HOOK_NAME` | `github-push` |
| `HOOK_METHOD` | `POST` |
| `HOOK_PATH` | `/` (der Pfad, an den der Absender gepostet hat) |
| `HOOK_QUERY` | `repo=foo&action=push` (roher Query-String, leer ohne) |
| `HOOK_CONTENT_TYPE` | `application/json` |
| `HOOK_SESSION` | `code-monitor` |
| `HOOK_HEADER_X_GITHUB_EVENT` | `push` |

Der Listener bedient alle Pfade — er verlangt nur die Methode `POST` —, `HOOK_PATH` zeigt also die vom Absender genutzte URL. Jeder Anfrage-Header mit
als Text dekodierbarem Wert steht zudem als `HOOK_HEADER_<NAME>` bereit (groß geschrieben, Bindestriche zu Unterstrichen).

Damit routest du verschiedene Ereignisarten in einem Skript:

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

## HTTP-Antworten

Der Listener liefert einen Statuscode, den der Webhook-Absender für Wiederholungs- und Gesundheitslogik nutzen kann:

| Status | Bedeutung |
|--------|---------|
| `200` | Skript endete mit 0 und Ausgabe; Nachricht eingespeist (Body `ok`) |
| `204` | Skript endete mit 0 und leerer Ausgabe; nichts eingespeist |
| `400` | Anfrage-Body nicht lesbar |
| `405` | Anfrage war kein `POST` |
| `413` | Anfrage-Body größer als 10 MiB; das Skript läuft nicht |
| `500` | Skript endete ungleich null, ließ sich nicht starten oder hatte einen IO-Fehler |
| `504` | Skript überschritt seinen `timeout` |

Ein Skript-Exit ungleich null gibt dem Absender `500` (Body `Script error (exit N)`) und protokolliert das stderr auf Fehlerstufe — ein `500` bei
deinem Webhook-Anbieter heißt also meist, dass das Skript scheiterte oder bewusst abbrach, nicht dass Octomind ausgefallen ist.

## Siehe auch

- [CLI-Referenz](../reference/01-cli-reference.de.md)
- [Eigene Hooks](09-custom-hooks.de.md)
- [Delegation an mehrere Agenten](05-multi-agent-delegation.de.md)
