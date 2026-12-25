# Daemon-Modus und Webhook-Hooks: einen KI-Agenten im Hintergrund betreiben

Betreibe Octomind als dauerhafte Daemon-Sitzung, die auf externe Ereignisse reagiert, und reihe Arbeit mit `octomind send` oder
HTTP-Webhook-Hooks ein. Diese Anleitung richtet sich an Autoren von Automatisierungen.

## Daemon-Modus

Starte aus einem Terminal eine Sitzung, die nach der Verarbeitung am Leben bleibt und eingefügte Nachrichten annimmt:

```bash
octomind run --name ci-watcher --daemon --format jsonl
```

| Flag | Zweck |
|------|---------|
| `--name` | Optional. Ohne die Angabe bekommt die Sitzung einen automatisch erzeugten Namen. Gib einen stabilen Namen an, wenn du mit `octomind send` Nachrichten einfügen willst. |
| `--daemon` | Die Sitzung nach dem ersten Zug am Leben halten und auf eingefügte Nachrichten warten. |
| `--format <plain\|jsonl>` | Nicht-interaktive Ausgabe wählen, wenn stdin ein Terminal ist. Für programmatische Verbraucher ist `jsonl` empfohlen; `plain` geht auch. |
| `--hook <NAME>` | Einen konfigurierten Webhook-Listener aktivieren. Wiederholbar. |

`--daemon` wirkt in der nicht-interaktiven Schleife. Eine Sitzung ist nicht-interaktiv, wenn du irgendeinen `--format`-Wert übergibst
oder stdin kein TTY ist. Aus einem Terminal übergib also
`--format plain` oder `--format jsonl`; mit gepiptem stdin ist `--format` optional.

Gib für eine Pipeline, einen Dienst oder einen Hintergrund-Shelljob einen nicht leeren Start-Prompt an. Der Prozess liest stdin bis EOF,
bevor er die Listener startet; `/dev/null` und leere Pipes scheitern auch mit `--daemon`. `--daemon` hält den Prozess am Leben, koppelt
ihn aber nicht vom Terminal ab:

```bash
printf '%s\n' 'Wait for CI events and summarize each event.' | \
  octomind run --name ci-watcher --daemon --format jsonl >ci-watcher.jsonl 2>ci-watcher.log &
ci_watcher_pid=$!
```

Wenn du mit diesem Hintergrundprozess fertig bist, stoppe ihn aus derselben Shell:

```bash
kill -TERM "$ci_watcher_pid"
```

Unter Unix räumt SIGTERM die MCP-Server auf und endet mit Status 130. Das ist eine Prozessbeendigung, keine Aufforderung, den aktuellen
KI-Zug abzuschließen; es kann eine IPC-Datei zum Aufräumen beim nächsten Bind zurücklassen.

Ohne `--daemon` wartet ein nicht-interaktiver Lauf trotzdem auf ausstehende Zeitpläne, Monitore mit Timeout, abgekoppelte
Shelljobs und Tap-Läufe und endet, wenn sie erledigt sind. Auf einen dauerhaften Monitor wartet er nicht. Mit `--daemon` wird
ein fehlgeschlagener Modellaufruf gemeldet und der Daemon hört weiter, Start- und einige andere Fehler beenden den Prozess
aber trotzdem.

### Andere langlebige Hintergrundsitzungen

`octomind run --daemon` ist nicht der einzige langlebige Einstieg — `octomind server` (WebSocket) und `octomind acp` betreiben
ebenfalls dauerhafte Sitzungen. Sie erreichen dich aber anders:

- **`octomind server`** — ein WebSocket-Server (siehe [WebSocket-Server](01-websocket-server.de.md)). Clients senden Nachrichten über die
  WebSocket-Verbindung; es gibt keinen Inject-Socket und keine `--hook`-Unterstützung.

- **`octomind acp`** — die Brücke zum Agent Client Protocol. Der ACP-Client steuert die Sitzung über stdio; `octomind acp` hat kein
  `--hook`-Flag und stellt keinen `octomind send`-Socket bereit.

Alle Einstiege teilen dieselbe interne Nachrichtenwarteschlange, aber nur `octomind run` bindet die unten beschriebenen externen Listener für
`octomind send` und `--hook`-Webhooks.

Unter Unix stelle sicher, dass der laufende Prozess Octomind 0.80.2 oder neuer ist; ältere Versionen können bei SIGHUP enden.
Sende nach dem Speichern der Konfiguration `kill -HUP <pid>` an den Daemon-Prozess. Der Daemon und jeder laufende Zug laufen weiter;
der nächste Inbox-Zug nutzt die übernommenen Änderungen. Ein abgelehntes Neuladen behält die letzte akzeptierte Konfiguration, und
Änderungen an Webhook-Definitionen (`[[hooks]]`) brauchen einen Neustart. Siehe [Konfiguration neu laden](../usage/03-configuration.de.md#einen-laufenden-prozess-neu-laden-unix).

### Nachrichten senden

Füge eine Nachricht per Name in eine laufende Sitzung ein. Übergib sie als Argument oder pipe sie über stdin:

```bash
# As an argument
octomind send --name ci-watcher "Check the build status"

# Or piped from stdin
echo "Check the build status" | octomind send --name ci-watcher
```

Ein erfolgreiches send heißt, dass die Nachricht eingereiht ist, nicht dass die KI geantwortet hat; die Antwort liest du in der
Daemon-Ausgabe. Der Listener antwortet mit `ok\n` bei Erfolg oder `error: ...\n` bei Fehlschlag, und `send` endet bei einem
Fehler mit Status ungleich null. Läuft keine Sitzung dieses Namens, scheitert `send` sofort. Der Endpunkt im Fehler hängt von
deinem Laufzeitverzeichnis und deiner Nutzer-ID ab:

```text
no running session named 'ci-watcher' (socket not found at "/tmp/octomind-1000/ci-watcher.sock")
```

### IPC-Endpunkte

Jede laufende Sitzung stellt je Name einen IPC-Endpunkt bereit, mit dem sich `octomind send` verbindet:

| Plattform | Endpunkt | Extra |
|----------|----------|-------|
| Unix (macOS/Linux) | Unix-Socket unter `$XDG_RUNTIME_DIR/octomind/<name>.sock` (Fallback: `<system tmp>/octomind-<uid>/<name>.sock`) | PID steht in `<name>.pid` |
| Windows | Named Pipe `\\.\pipe\octomind-<name>` | — |

Lange Unix-Socket-Namen werden gekürzt und mit einem Hash versehen, damit sie in die Pfadgrenze der Plattform passen; `send` leitet
denselben Dateinamen ab. Führe den Sender als derselbe OS-Nutzer mit derselben Laufzeitumgebung aus. `OCTOMIND_DATA_DIR` verlegt diese
hostlokalen Endpunkte nicht. Vermeide zwei laufende `run`-Prozesse mit demselben Sitzungsnamen.

Diese Dateien entstehen beim Sitzungsstart und werden beim Beenden automatisch entfernt (ein nach einem Absturz verwaister Socket wird
beim nächsten Bind entfernt). Die eingefügte Nachricht wird getrimmt; eine leere wird mit `error: empty message` abgelehnt.

## Webhook-Hooks

Ein Hook ist ein HTTP-Listener. Er übergibt jeden Anfragekörper an dein Skript und fügt die Ausgabe des Skripts als Nachricht
in die Sitzung ein.

### Konfiguration

Das folgende Bash-Beispiel braucht `jq` und legt ein lokales ausführbares Skript an. Führe es in dem Verzeichnis aus, aus dem du den
Daemon startest:

```bash
mkdir -p hooks
cat >hooks/process-github-push.sh <<'SH'
#!/bin/bash
set -euo pipefail
jq -er '"New push to \(.repository.full_name) (\(.ref | sub("^refs/heads/"; ""))) by \(.pusher.name): \(.commits | length) commit(s). Please review the changes."'
SH
chmod +x hooks/process-github-push.sh
```

Füge diesen Eintrag in deine `config/config.toml` im Octomind-Datenverzeichnis ein (`OCTOMIND_DATA_DIR` oder
`~/.local/share/octomind` auf macOS/Linux und `%LOCALAPPDATA%/octomind` unter Windows). Relative Skriptpfade lösen sich ab dem
Startverzeichnis des Prozesses auf; nutze bei Dienst-Deployments einen absoluten Pfad.

```toml
[[hooks]]
name = "github-push"
bind = "127.0.0.1:9876"
script = "./hooks/process-github-push.sh"
timeout = 30
```

| Feld | Typ | Standard | Beschreibung |
|-------|------|---------|-------------|
| `name` | string | erforderlich | Eindeutige Hook-Kennung (von `--hook` referenziert). Muss über `[[hooks]]` eindeutig sein. |
| `bind` | string | erforderlich | HTTP-Listener `address:port`. Muss als Socket-Adresse lesbar und über `[[hooks]]` eindeutig sein. |
| `script` | string | erforderlich | Pfad zum ausführbaren Skript |
| `timeout` | u64 | 30 | Skript-Timeout in Sekunden (muss > 0 sein, max. 3600) |

> **Prüfung beim Start.** Die Konfigurationsprüfung lehnt doppelte Hook-Namen, doppelte Bind-Adressen, leere oder ungültige
> Bind-Adressen und Timeouts außerhalb von `1..=3600` ab. Beim Aktivieren wird ein Hook vor dem Binden erneut geprüft: die
> Bind-Adresse muss lesbar sein, das Skript muss existieren und eine reguläre Datei sein und unter Unix ausführbar (`chmod +x`).
> Jeder Fehlschlag bricht den Sitzungsstart ab, ein fehlendes `chmod +x` ist also ein Startfehler, kein stilles Nichtstun.

### Hooks aktivieren

```bash
octomind run --name ci-watcher --daemon --format jsonl --hook github-push
```

Um zwei Listener zu aktivieren, füge zuerst einen weiteren Konfigurationseintrag mit eindeutigem Namen und Bind-Adresse hinzu:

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

Diese Startbeispiele setzen Terminal-stdin voraus. Nutze für einen Hintergrunddienst die oben gezeigte nicht leere Pipeline. Nur `run`
startet diese Listener; siehe den Vergleich der Transporte oben.

### Skript-Schnittstelle

Nur **POST**-Anfragen rufen das Skript auf. Andere werden mit `405` abgelehnt, *bevor* das Skript gestartet wird, `HOOK_METHOD` (siehe
unten) ist also praktisch immer `POST`.

Kommt ein POST an:

| Kanal | Inhalt |
|---------|---------|
| **stdin** | Roher HTTP-Anfragekörper |
| **stdout** | Nachricht, die in die Sitzung eingefügt wird (bei Exit 0) |
| **stderr** | Fehlerinfo (bei Exit ungleich null protokolliert) |

**Exit-Codes:**

- `0` — Erfolg. stdout wird **getrimmt** (Leerraum am Anfang und Ende entfernt) und als Nutzernachricht eingefügt. Ist stdout **nach
  dem Trimmen leer, wird nichts eingefügt**, und der Listener liefert `204` — auch bei Exit 0.

- Ungleich null — Fehlschlag. stderr wird protokolliert, und der Listener liefert `500`.

### HTTP-Antwortvertrag

Externe Sender (GitHub, Slack usw.) können diese Statuscodes deuten:

| Status | Bedeutung |
|--------|---------|
| `200 ok` | Skript erfolgreich; getrimmtes stdout in die Sitzung eingefügt |
| `204` | Skript erfolgreich, aber leere Ausgabe; nichts eingefügt |
| `400` | Anfragekörper konnte nicht gelesen werden |
| `413` | Anfragekörper größer als 10 MiB (Skript nicht ausgeführt) |
| `405` | Nicht-POST abgelehnt (Skript nicht ausgeführt) |
| `500` | Skript ließ sich nicht starten, hatte einen I/O-Fehler oder endete ungleich null |
| `504` | Skript überschritt `timeout` Sekunden und wurde beendet |

> **Debugging: „Warum wurde meine Nachricht nicht eingefügt?“** Protokolliert dein Sender `204`, lief das Skript sauber, gab aber (nach dem
> Trimmen) nichts aus — prüfe, ob es wirklich eine Nachricht ausgibt. Ein `405` heißt, die Anfrage erreichte den Listener, war aber kein
> POST.

### Umgebungsvariablen

Für Hook-Skripte verfügbar:

| Variable | Beschreibung |
|----------|-------------|
| `HOOK_NAME` | Hook-Kennung |
| `HOOK_METHOD` | HTTP-Methode — immer `POST` (Nicht-POST erreicht das Skript nie) |
| `HOOK_PATH` | Anfragepfad |
| `HOOK_QUERY` | Query-String |
| `HOOK_CONTENT_TYPE` | Content-Type-Header |
| `HOOK_SESSION` | Sitzungsname |
| `HOOK_HEADER_*` | Jeder HTTP-Header (großgeschrieben, Bindestriche zu Unterstrichen) |

### Eine GitHub-Push-Nutzlast testen

Sende bei laufendem Daemon aus einem anderen Terminal ein lokales Testereignis:

```bash
curl -i 'http://127.0.0.1:9876/push?source=local' \
  -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' \
  --data '{"repository":{"full_name":"example/demo"},"ref":"refs/heads/main","pusher":{"name":"alice"},"commits":[{"id":"abc123"}]}'
```

Erwarte HTTP `200` mit `ok`, gefolgt von einem eingefügten Zug in der Daemon-Ausgabe. Das Skript liest den eigenen Header als
`HOOK_HEADER_X_GITHUB_EVENT`, den Pfad als `HOOK_PATH=/push` und die Query als `HOOK_QUERY=source=local`. Alle Pfade nehmen POST an;
einen Routenfilter gibt es nicht. Der Listener prüft keine Webhook-Signaturen und bietet weder TLS noch Authentifizierung. Dieses lokale
Beispiel prüft keine Signatur; ergänze das in deinem Skript oder Proxy, bevor du entfernte Ereignisse annimmst. Ein Hook-`200` heißt, dass die
Nachricht eingereiht ist, nicht dass die KI fertig ist.

## Einheitliche Inbox

Jede eingefügte Nachricht landet in der Inbox, einer Warteschlange, die jede Sitzung für sich hat. Eine neue Nachricht weckt
eine untätige Sitzung.

**Nachrichtenquellen:**

- **Schedule** — geplante Nachrichten aus dem Tool `schedule`
- **Monitor** — begrenzte Ausgabe-Batches aus dem Tool `monitor`
- **BackgroundJob** — fertige abgekoppelte Shelljobs
- **TapRun** — fertige Tap-Lauf-Jobs
- **Skill** — Skill-Aktivierungen, die Inhalt einfügen müssen
- **SkillValidator** — Ergebnisse der Skill-Validierung
- **Inject** — externes Einfügen über `octomind send`
- **Webhook** — HTTP-Webhook-Anfragen
- **GuardrailHook** — Ausgabe eines Guardrail-Skripts `[[hook]]` nach dem Ergebnis (siehe
  [Guardrails](../usage/18-guardrails.de.md))

- **GuardValidator** — Ausgabe eines Guardrail-`[[validator]]` am Zugende (siehe [Guardrails](../usage/18-guardrails.de.md))

Zwischen den Zügen nimmt Octomind Nachrichten vom Anfang der Warteschlange. Aufeinanderfolgende Ergebnisse aus
Hintergrundarbeit können sich einen KI-Zug teilen; jede Nachricht aus `send` oder einem Webhook bekommt einen eigenen Zug.
Während eines Zuges kann Octomind ein Hintergrundergebnis von weiter hinten in der Warteschlange aufgreifen und deine neuen
Nachrichten warten lassen. Ausstehende Ausgabe desselben Monitors wird zusammengeführt und in der Größe begrenzt. Verlass dich
also weder auf einen Zug je Ereignis noch auf die strikte Ankunftsreihenfolge.

## Häufige Fragen

| Symptom | Was du prüfst |
|---------|---------------|
| `No input provided via stdin` | Pipe einen nicht leeren Start-Prompt; leeres stdin wird auch beim Daemon abgelehnt. |
| `send` findet die Sitzung nicht | Nutze eine laufende `run`-Sitzung, den exakten Namen, denselben OS-Nutzer und dasselbe Laufzeitverzeichnis. |
| Hook scheitert beim Start | Prüfe eindeutigen Namen und Bind, ein vorhandenes ausführbares Skript und einen freien Port. |
| HTTP `204` | Das Skript gab nur Leerraum oder nichts aus; gib die Nachricht aus, die eingefügt werden soll. |
| HTTP `405` | Sende POST, wie im `curl --data`-Beispiel oben. |
| HTTP `500` oder `504` | Prüfe stderr des Skripts und das Timeout; es deckt die Skript-I/O ab, nicht den Upload des Anfragekörpers. |
| HTTP `200`, aber noch keine KI-Antwort | Die Nachricht ist eingereiht; prüfe den Daemon-Stream und die laufende Arbeit. |

## Siehe auch

- [Run-Flags](../../src/commands/run.rs), [Listener-Start](../../src/session/chat/session/main_loop.rs) und [send-Befehl](../../src/commands/send.rs).

- [HTTP-Hook-Implementierung](../../src/session/webhook_listener.rs), [Hook-Prüfung](../../src/config/validation.rs) und
  [Inbox-Bündelung](../../src/session/inbox.rs).

- [Eigene Hooks](../use-cases/09-custom-hooks.de.md) — weitere Beispiele für Hook-Skripte.
- [WebSocket-Server](01-websocket-server.de.md) — entfernte Sitzungen über WebSocket.
- [ACP-Protokoll](02-acp-protocol.de.md) — stdio-Sitzungen und Inbox-Updates im Hintergrund.
- [Guardrails](../usage/18-guardrails.de.md) — Guardrail-Skripte, getrennt von den HTTP-`[[hooks]]`.
