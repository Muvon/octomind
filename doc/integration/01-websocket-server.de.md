# WebSocket-Server für entfernte KI-Agentensitzungen

Nutze den WebSocket-Server von Octomind, um entfernte KI-Agentensitzungen aus Web-Clients, Bots und Automatisierungstools über
JSON-Frames zu betreiben. Diese Anleitung behandelt die Einrichtung des Servers, Client-Beispiele und die Fehlerbehebung.

## Schnellstart

```bash
# Start server
octomind server --host 127.0.0.1 --port 8080

# Connect with websocat
websocat ws://127.0.0.1:8080
```

Beim Verbinden sendet der Server ein Begrüßungs-Frame `status`. Lege deine Sitzung an oder setze sie fort, warte auf ihren
Sitzungsstatus und sende dann einen Prompt. In `websocat` gibst du diese JSON-Objekte als einzelne Zeilen ein:

```json
{"type":"session","request_id":"create-1","session_id":"my-session"}
```

Nach `Session created: my-session` oder `Session resumed: my-session`:

```json
{"type":"message","request_id":"message-1","session_id":"my-session","content":"Explain src/main.rs"}
```

Ein `session`-Frame macht die Sitzung bereit und startet die Hintergrundaufgabe, die geplante und delegierte Ergebnisse
zustellt. `message` und `command` können eine vorhandene Sitzung auch direkt laden, legen aber nie eine fehlende an.

## Den Server starten

```bash
octomind server --host 127.0.0.1 --port 8080 --sandbox
```

| Flag | Standard | Beschreibung |
|------|---------|-------------|
| `TAG` | `default` (`assistant`) | Agentenname (z. B. `developer`) oder Name einer lokalen Rolle |
| `--host` | `127.0.0.1` | Bind-Adresse |
| `--port`, `-p` | `8080` | Port. `0` wählt einen freien Port; die Startzeile `WebSocket server started on ws://<addr>` gibt die gebundene Adresse aus |
| `--sandbox` | Konfiguration `sandbox` (`false`) | Schreibzugriffe auf das aktuelle Arbeitsverzeichnis und wenige andere Pfade wie `~/.local/share`, `~/.npm` und Temp-Ordner beschränken |
| `--allow-origin` | keiner | Browser-Origin, der sich verbinden darf. Wiederholbar |

| Umgebung | Beschreibung |
|-------------|-------------|
| `OCTOMIND_SERVER_TOKEN` | Gemeinsames Geheimnis, das jeder Handshake als `Authorization: Bearer <token>` vorlegen muss; nicht gesetzt = keine Authentifizierung. Nur Umgebung, damit es nie in `ps` erscheint |
| `OCTOMIND_MEDIA_ROOT` | Von wo `message`-Anhänge gelesen werden (Standard `/home/octo/.octomind/media`) |

Unter Unix stelle sicher, dass der laufende Prozess Octomind 0.80.2 oder neuer ist; ältere Versionen können bei SIGHUP enden.
Sende dann nach dem Speichern der Konfiguration `kill -HUP <pid>` an den Serverprozess. Verbindungen bleiben offen, laufende
Züge behalten ihre Konfiguration; neue Sitzungen und folgende Züge nutzen die übernommenen Änderungen. Listener-Adresse,
erlaubte Origins und Verbindungs-Token brauchen weiter einen Neustart. Siehe [Konfiguration neu laden](../usage/03-configuration.de.md#einen-laufenden-prozess-neu-laden-unix).

## Authentifizierung

Ein Einbetter, der den Server für sich selbst startet (eine Desktop-App, ein Editor), sollte `OCTOMIND_SERVER_TOKEN` auf ein
zufälliges Geheimnis je Lauf setzen und es bei jeder Verbindung mitsenden:

```bash
OCTOMIND_SERVER_TOKEN="$(openssl rand -hex 16)" octomind server --port 0
```

```
GET / HTTP/1.1
Authorization: Bearer <OCTOMIND_SERVER_TOKEN>
```

Ein Handshake ohne das richtige Token wird vor dem Begrüßungs-Frame mit `HTTP 401` abgelehnt. Die `Origin`-Prüfung unten läuft
zuerst: eine Browserseite, deren Origin nicht in `--allow-origin` steht, wird mit `403` abgelehnt, egal was sie sendet, und ein
erlaubter Origin braucht trotzdem das Token, sonst bekommt er `401`.

## Browser-Origins

Der Server prüft Browser-Origins beim Handshake, weil das Lauschen nur auf Loopback eine Webseite in deinem Browser nicht
daran hindert, sich zu verbinden. Eine angenommene Verbindung kann die konfigurierten Tools nutzen und Sitzungsantworten lesen.

Der Server lehnt daher jeden Handshake mit einem `Origin`-Header, der nicht in `--allow-origin` steht, vor dem Begrüßungs-Frame
mit `HTTP 403` ab:

```bash
octomind server --allow-origin http://localhost:3000 --allow-origin https://dashboard.example.com
```

Origins werden exakt verglichen, so wie der Browser sie sendet (Schema, Host und Port; ohne abschließenden Schrägstrich). Native
Clients — `websocat`, das Python-Beispiel unten und Clients ohne konfigurierten Origin-Header — senden keinen `Origin`-Header und
verbinden sich ohne Konfiguration.

## Eine Identität je Prozess

Der Server kennt keine Nutzer. Ein Prozess bedient eine Identität: Konfiguration, MCP-Serverprozesse und OAuth-Token sind
prozessweit und von allen Sitzungen geteilt, alle Tool-Aufrufe jeder Sitzung gehen also mit denselben Zugangsdaten raus.
`session_id` ist nur ein Name, kein Passwort: jede Verbindung kann jede Sitzung fortsetzen.

Um mehrere Nutzer zu bedienen, betreibe einen Prozess je Nutzer und gib jedem ein eigenes `OCTOMIND_DATA_DIR`. Das trennt auf
jeder unterstützten Plattform Konfiguration, OAuth-Zustand, Sitzungen, Logs und Caches. Medien nutzen ein eigenes Wurzelverzeichnis,
setze also beim Teilen eines Hosts auch `OCTOMIND_MEDIA_ROOT`. Brauchst du Dateisystem-Isolation, nimm eigene OS-Identitäten oder
Container; das Laufzeit-Socket-Verzeichnis hängt am OS-Nutzer, nicht an `OCTOMIND_DATA_DIR`.

```bash
OCTOMIND_DATA_DIR="$HOME/.octomind-alice" OCTOMIND_MEDIA_ROOT="$HOME/.octomind-alice/media" \
  octomind server --port 8081
```

## Protokollierung

Logs werden nach `logs/websocket-debug.log` unter `OCTOMIND_DATA_DIR` geschrieben. Ohne diese Überschreibung ist das
Datenverzeichnis `~/.local/share/octomind` auf macOS/Linux und `%LOCALAPPDATA%/octomind` unter Windows. Die Datei wird beim Start
geöffnet. Die Konfiguration `log_level` steht standardmäßig auf `"info"`; `RUST_LOG` überschreibt den Tracing-Filter. Der Filter
bildet unbekannte Werte, auch das konfigurierte `"none"`, derzeit auf `info` ab; zum Abschalten des Tracings nutze `RUST_LOG=off`.

```bash
RUST_LOG=debug octomind server
```

Um Debug-Logging dauerhaft zu konfigurieren, setze diesen Schlüssel auf oberster Ebene in `config/config.toml` im
Datenverzeichnis:

```toml
log_level = "debug"
```

## Protokoll

Die Kommunikation nutzt JSON-Nachrichten über WebSocket.

### Client an Server

**Sitzung anlegen** (automatisch benannt):

```json
{
  "type": "session",
  "request_id": "req-003"
}
```

**Sitzung anlegen** (benannt oder fortsetzen):

```json
{
  "type": "session",
  "request_id": "req-004",
  "session_id": "my-session",
  "cwd": "/home/me/projects/app",
  "role": "developer",
  "capabilities": ["elicitation_v1"]
}
```

`session_id` ist optional. Lass sie weg, um eine automatisch benannte Sitzung anzulegen. Gibst du einen Namen an, setzt der Server
die Sitzung auf der Disk unter `sessions/<session_id>.jsonl.zst` im Datenverzeichnis fort, falls sie existiert, sonst legt er eine
neue mit diesem Namen an. Die `status`-Antwort unterscheidet beides: `"Session created: <id>"` oder `"Session resumed: <id>"` (eine
`session`-Nachricht löst nie einen KI-Aufruf aus).

`cwd` ist optional: ein vorhandenes absolutes Verzeichnis, in dem die Sitzung läuft. Alles, was octomind aus dem Arbeitsverzeichnis
auflöst, folgt ihm — `AGENTS.md`, `.agents/` (Guardrails, Skills, Tools) und die Projekt-ID, nach der MCP-Server ihren Zustand
ordnen. Es wird nicht mit der Sitzung gespeichert, sende es also bei jedem Bind. Ein Server kann Sitzungen in vielen Verzeichnissen
gleichzeitig hosten; mit `--sandbox` bleiben Schreibzugriffe auf das Startverzeichnis des Servers beschränkt (plus die üblichen
Daten- und Temp-Pfade), halte Sitzungsverzeichnisse also darunter.

`role` ist optional: ein Agenten-Tag oder Rollenname, unter dem eine durch diesen Bind **angelegte** Sitzung läuft, statt der Rolle
des Servers. Das Tag wird nur für diese Sitzung aufgelöst (und seine MCP-Server gestartet) und an sie gebunden — ein späteres
Fortsetzen behält es. Eine fortgesetzte Sitzung behält die Rolle, unter der sie schon läuft, egal was der Bind sagt; wechsle sie mit
dem Befehl `role`. Eine nicht auflösbare Rolle liefert `error` und legt nichts an.

`engine` ist optional: ein anderes Programmierprogramm auf dem Rechner des Servers, das eine durch diesen Bind
**angelegte** Sitzung ausführt, zum Beispiel `claude`. Siehe [Fremde Engines](#fremde-engines).

`resume` ist optional: `{"stream": "<id>", "after": <stream_seq>}` von einem Client, der die Ausgabe dieser Sitzung gelesen und
die Verbindung verloren hat. Siehe [Stream-Position und Fortsetzen](#stream-position-und-fortsetzen).

`max_cost` ist optional: eine Ausgabengrenze in USD, größer als `0`, für jeden Zug einzeln. Nach der Grenze stoppt der Zug vor der nächsten
Modellanfrage, und sein `cost`-Frame trägt `end_reason`. Die nächste `message` wird mit neuer Grenze beantwortet. Für diese Sitzung ersetzt sie
`max_request_spending_threshold`. Sende sie bei jedem Bind: ein Bind ohne sie hebt die Grenze auf. Eine bereits laufende Anfrage, auch der Lauf
eines delegierten Agenten, wird nicht unterbrochen.

`skills` ist optional: Namen von Skills, die ab der ersten Nachricht aktiv sind. Ein erneuter Bind mit denselben Namen lässt sie aktiv. Ein Name,
der nicht geladen werden kann, weist den Bind mit `Skill <name> not found` ab.

Ein Bind, der sich an einen laufenden Zug anhängt, ändert weder `max_cost` noch die Skills. Eine Sitzung, die von einem fremden Programm (Feld
`engine`) ausgeführt wird, weist beide Felder ab.

`capabilities` ist optional: was dieser Client umsetzt. Sende es bei jedem Bind.

- `elicitation_v1`: der Client beantwortet Fragen von MCP-Servern (siehe [MCP-Elicitation](#mcp-elicitation) unten). Ohne das
  lehnt die Sitzung sie ab. Es gehört zu der Verbindung, der die Ausgabe der Sitzung gehört.
- `commands_v1`: das Ack des Binds listet in `commands` die Slash-Befehle, die die Sitzung ausführen kann (siehe unten).

Ein Bind mit `resume` übernimmt die Ausgabe der Sitzung: von da an geht jedes Frame der Sitzung an diese Verbindung, auch der Rest
eines Zuges, den eine andere Verbindung gestartet hat. Ein Bind ohne `resume` übernimmt sie nur, wenn keine lebende Verbindung sie
besitzt (der Besitzer ist getrennt); sonst bleibt die Ausgabe, wo sie ist, bis diese Verbindung `message` oder `command` sendet,
deren Zug sie dann liest.

**Cancel** — den laufenden Zug der Sitzung stoppen:

```json
{"type": "cancel", "request_id": "req-005", "session_id": "my-session"}
```

Der Server liest `cancel`-Frames während eines Zuges, auf jeder Verbindung, und bestätigt sie sofort. Der Zug stoppt wie bei
Ctrl+C und endet mit seinem üblichen `cost`-Frame mit `"cancelled": true` (kein `error`-Frame). Er stoppt auch einen von der Sitzung
selbst gestarteten Zug (Zeitplan, delegiertes Ergebnis). Läuft kein Zug, ist das Ack die einzige Antwort.

**Close** — eine Sitzung aus dem Serverspeicher entladen:

```json
{"type": "close", "request_id": "req-006", "session_id": "my-session"}
```

**Elicitation-Antwort** — die Frage eines MCP-Servers beantworten (siehe [MCP-Elicitation](#mcp-elicitation)):

```json
{"type": "elicitation_response", "request_id": "req-007", "session_id": "my-session", "id": "e1", "result": {"action": "accept", "content": {"size": "L"}}}
```

Ein lang laufender Server hält jede gebundene Sitzung im Speicher. `close` entfernt die Sitzung samt allem sitzungsbezogenen
Zustand (auch Zeitpläne und Hintergrundarbeit) und antwortet mit einem `status`, dessen `data`
`{"command_type": "close", "was_loaded": true|false}` ist. Das Sitzungslog bleibt auf der Disk, ein späterer `session`-Bind setzt
sie also fort. Abgelehnt mit einem busy-`error`, solange die Sitzung einen Zug ausführt.

`message`- und `command`-Frames brauchen eine bestehende Sitzung. Für eine `session_id`, die weder im Speicher noch auf der Disk
ist, kommt zurück:

```json
{
  "type": "error",
  "message": "Session not found: my-session. Send a \"session\" message first to create or resume a session."
}
```

Aus einem `message`- oder `command`-Frame legt der Server nie automatisch eine Sitzung an.

**Message** — Nutzereingabe senden:

```json
{
  "type": "message",
  "request_id": "req-001",
  "session_id": "my-session",
  "content": "Explain the auth module"
}
```

**Befehlsnachricht** — Sitzungsbefehl ausführen:

```json
{
  "type": "command",
  "request_id": "req-002",
  "session_id": "my-session",
  "command": "mcp",
  "args": ["list"]
}
```

`request_id` ist bei jedem Client-Frame optional. Ist sie da, spiegelt der Server sie im sofortigen `ack`-Frame und in
Validierungsfehlern, Clients können angenommene und abgelehnte Eingaben so zuordnen, ohne sich nur auf die Reihenfolge zu verlassen.

**Nachricht mit Anhängen** — Medien, die separat hochgeladen und per opaker ID referenziert werden:

```json
{
  "type": "message",
  "session_id": "my-session",
  "content": "What is wrong with this screenshot?",
  "attachments": [
    {"id": "AbCdEf0123456789GhIjKlMn", "kind": "image", "media_type": "image/png", "name": "screenshot.png", "size": 1234}
  ]
}
```

`attachments` ist optional. `content` darf leer sein, wenn mindestens ein Anhang dabei ist. `kind` ist `image`, `video` oder
`audio`. `id` sind exakt 24 alphanumerische ASCII-Zeichen und wird nie als Pfad gedeutet: der Server sucht im Medienverzeichnis
(`OCTOMIND_MEDIA_ROOT`, Standard `/home/octo/.octomind/media`) die Datei, deren Name mit `<id>.` beginnt. Der Schreiber muss die
Datei als `<id>.<ext>` speichern — die Endung ist Pflicht, weil die Formaterkennung sie braucht und damit die Datei in einer
Dateiansicht durchsuchbar bleibt — und es muss genau eine solche Datei geben; null oder mehrere Treffer erzeugen einen Fehler.
Die Datei muss eine reguläre Datei sein (Symlinks werden abgelehnt). Bevor irgendeine Datei geöffnet wird, prüft der Server, ob
das Modell der Sitzung die verlangte Modalität unterstützt (Vision für `image`, Video für `video`), und lehnt sonst die ganze
Nachricht mit einem `error`-Frame ab. `audio`-Anhänge werden nur auf Lesbarkeit geprüft und noch nicht an das Modell weitergegeben.

Für das Bildbeispiel lege ein echtes PNG namens `screenshot.png` in dein aktuelles Verzeichnis und starte dann mit einem von dir
kontrollierten Medienverzeichnis (die `size` im JSON oben ist nur eine beispielhafte Metadatenangabe; der Server liest die echte Datei):

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/AbCdEf0123456789GhIjKlMn.png"
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" octomind server
```

`command` ist der Name des Slash-Befehls **ohne** führendes `/` (die vollständige Liste steht unter [Sitzungsbefehle](../reference/02-session-commands.de.md)).
`args` ist optional. Der Befehlskanal nimmt nur bekannte Befehle an: ein unbekannter Befehl liefert ein `error`-Frame — er wird
**nicht** als Freitext-Eingabe für die KI behandelt. Dafür nutze ein `message`-Frame.

Der Befehl `done` (`/done`) komprimiert das Gespräch und antwortet mit einem datentragenden `status`-Frame
(`"Conversation compressed"` oder `"Nothing to compress"`). Mit Argumenten verarbeitet er danach ihren zusammengefügten Text als
folgende Nutzernachricht:

```json
{"type":"command","session_id":"my-session","command":"done","args":["Summarize the remaining work"]}
```

**Observe** — die Verbindung zum Nur-Lese-Beobachter jeder Sitzung auf dem Server machen (siehe [Beobachter-Verbindungen](#beobachter-verbindungen)):

```json
{"type": "observe", "sessions": [{"session_id": "my-session", "stream": "3f9a0c6e2b7d41e8a5c09d6f1b2e7a34", "after": 41}]}
```

`sessions` ist optional: eine Marke je Sitzung, wo eine frühere Beobachter-Verbindung aufgehört hat zu lesen. `observe` wird mit
einem `observing`-Frame beantwortet, nicht mit `ack`.

### Nebenläufigkeit

Eine Verbindung verarbeitet ein Client-Frame nach dem anderen; während eines laufenden gesendete Frames warten und laufen danach der
Reihe nach. Ausnahmen sind `cancel`, `run_log`, `elicitation_response`, `oauth_response` und `oauth_start`: alle werden sofort behandelt, auch
während eines laufenden Frames. `run_log` erwirbt keine Sperre der Elternsitzung. Über Verbindungen hinweg lehnt eine Sperre je
Sitzung ein `message` oder `command` ab, solange diese Sitzung eine andere Anfrage oder Inbox-Arbeit verarbeitet:

```json
{
  "type": "error",
  "message": "Session 'my-session' is busy processing another request. Please wait.",
  "request_id": "req-001"
}
```

Der busy-Fehler spiegelt die `request_id` des abgelehnten Frames (fehlt, wenn das Frame keine hatte).

Laufen auf dem ganzen Server zu viele Anfragen (siehe [Transportgrenzen](#transportgrenzen)), lautet die Meldung
`WebSocket server is busy processing another request. Please wait.`, und der Fehler trägt `"code": "server_busy"`. Das
abgelehnte Frame wurde nicht ausgeführt; sende es später erneut.

Warte auf den Abschluss, bevor du die nächste Anfrage sendest. KI-Züge enden mit `cost`, auch wenn sie scheitern (zuerst kommt ein
`error`-Frame) oder gestoppt werden; Befehle enden mit einem `status` mit `data` oder einem `error`. `done` mit Argumenten sendet
seinen Befehlsstatus vor dem folgenden KI-Zug, warte also auch auf dessen `cost`. Eine vor Zugbeginn abgelehnte `message`
(unbekannte oder belegte Sitzung, unlesbarer Anhang) endet mit einem `error` mit ihrer `request_id` und ohne Kosten-Frame. Nutze für
gleichzeitige Arbeit an verschiedenen Sitzungen eigene Verbindungen.

Ein Zug hängt nicht von der Verbindung ab, die ihn gestartet hat. Trennt sich dieser Client, läuft der Zug weiter, und seine Frames
werden für den nächsten Bind der Sitzung gehalten (siehe [Stream-Position und Fortsetzen](#stream-position-und-fortsetzen)); bis er
endet, bekommen andere Frames für die Sitzung den busy-Fehler. Die Ausgabe einer Sitzung gehört jeweils einer Verbindung: der, deren
`message` oder `command` den aktuellen Zug gestartet hat, sofern kein späterer Bind sie übernommen hat (siehe `resume` oben).
Hintergrundzüge (Zeitpläne, delegierte Ergebnisse) strömen an diesen Besitzer oder werden nur gehalten, wenn keine Verbindung die
Ausgabe besitzt.

### Server an Client

Der Server sendet vor dem Verarbeiten eines geprüften JSON-Frames ein allgemeines `ack`, mit diesen Ausnahmen: `session` wird nach
Erfolg oder Scheitern des Binds bestätigt, sein Ack kann also die Stream-Position melden; `observe` bekommt `observing`;
`oauth_response` und `oauth_start` werden sofort ohne allgemeines `ack` behandelt. Ein `ack` bestätigt den Empfang, nicht die erfolgreiche Ausführung:

```json
{
  "type": "ack",
  "request_id": "req-001",
  "message_type": "message",
  "session_id": "my-session",
  "status": "received"
}
```

`request_id` und `session_id` fehlen, wenn die Eingabe sie nicht enthielt. Fehlerhaftes JSON und Validierungsfehler erzeugen kein
`ack`, sondern ein `error`-Frame, außer bei dekodierten `run_log`-Anfragen, deren Validierungsfehler eine `run_log`-Antwort mit
Feld `error` nutzen. Scheitert ein dekodiertes Frame an der Protokollprüfung, spiegelt sein Fehler `request_id`. Fehler eines
`message`-Frames spiegeln sie ebenfalls; manche Befehlsfehler, auch bei unbekannten Befehlen, lassen sie weg. Antwortströme spiegeln
keine Anfrage-IDs; das `cost`-Frame, das einen `message`-Zug abschließt, schon (siehe Kostenerfassung).

Das `ack` eines `session`-Frames trägt zusätzlich `capabilities`, was bei anderen Acks fehlt:

- `message_attachments_v1` — `message`-Frames dürfen `attachments` enthalten.
- `session_control_v1` — der Server akzeptiert `cancel`- und `close`-Frames und eine `role` beim Bind und spiegelt die
  `request_id` einer Anfrage im Kosten-Frame, das ihren Zug schließt.
- `run_events_v1` — delegierte `tap`-Läufe haben einen eigenen Live-Ereignisstrom und `run_log`-Wiedergabe.
- `stream_resume_v1` — die Sitzungsausgabe trägt `stream_seq`, und ein Bind darf `resume` (unten).
- `elicitation_v1` — MCP-Server können den Nutzer mitten im Tool-Aufruf um Eingaben bitten (unten). Ein Client meldet sich an,
  indem er `"capabilities": ["elicitation_v1"]` in seinem `session`-Bind aufführt; ohne das lehnt die Sitzung jede Elicitation ab.
- `commands_v1` — ein Client, der es in seinem `session`-Bind aufführt, bekommt im Ack dieses Binds `commands`: die Slash-Befehle,
  die die Sitzung ausführen kann, in der Reihenfolge von `/help`, je `{"name", "description", "hint"?}`. `name` hat kein führendes
  `/` und ist das, was ein `command`-Frame trägt (eigene Befehle stehen als `run <name>`). `hint` ist die Argumentform wie
  `[provider:model]` und fehlt nur, wenn der Befehl kein Argument nimmt. Befehle, die auf das eigene Terminal der CLI wirken
  (`copy`, `reply`, `clear`, `new`, `image`, `video`, `analyze`, `exit`), sind ausgelassen. Die Liste folgt der Konfiguration, unter der
  die Sitzung läuft, lies sie also aus jedem Bind-Ack. Ohne die Fähigkeit hat das Ack keine `commands`.
- `observe_v1` — der Server akzeptiert ein `observe`-Frame und macht die Verbindung zum Nur-Lese-Beobachter (siehe
  [Beobachter-Verbindungen](#beobachter-verbindungen)). Es steht auch im `observing`-Frame.
- `engine_<id>_v1` — eine je [fremder Engine](#fremde-engines), die auf diesem Rechner installiert ist, zum Beispiel
  `engine_claude_v1`. Sie steht auch im `observing`-Frame.

```json
{"type":"ack","message_type":"session","session_id":"my-session","status":"received","capabilities":["…","commands_v1"],"commands":[{"name":"help","description":"Show this help message"},{"name":"model","description":"View or change current AI model","hint":"[provider:model]"}],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":0}
```

#### Wiederholungen beim Anbieter

Ein `retry`-Frame kennzeichnet eine gescheiterte Modellanfrage, während der Zug auf den nächsten Versuch wartet. `purpose` ist
`main` oder `compression` (Komprimierungsentscheidungen und Zusammenfassungen). `provider` und `model` benennen die von Octomind
gesendete Anfrage; Proxy-Aliase wie `octohub:auto` werden beim Anbieter aufgelöst. `attempt` zählt Wiederholungen ab 1, und
`max_retries` schließt die ursprüngliche Anfrage aus. `reason` ist eine kurze Ursache wie `HTTP 503`, `connection error` oder das
allgemeine `request failed`; er enthält keinen Antwortkörper und keine Zugangsdaten. Clients können `message` direkt anzeigen. Ein
Retry-Frame beendet den Zug nicht.

```json
{"type":"retry","purpose":"compression","provider":"octohub","model":"auto","attempt":1,"max_retries":1,"delay_ms":30000,"reason":"request failed","message":"Model request failed [compression, octohub:auto] (request failed) — retrying in 30s, retry 1/1","session_id":"my-session","stream_seq":7}
```

#### Stream-Position und Fortsetzen

Eine im Serverprozess geladene Sitzung besitzt einen Ausgabe-**Stream**, erkennbar an einer opaken Hex-ID, die sich beim Neustart des
Prozesses oder beim Schließen und erneuten Laden ändert. Jedes Frame der Sitzung — `assistant`, `thinking`, `tool_use`,
`tool_result`, `cost`, `status`, `error`, `mcp_notification`, `skill`, `evolution`, `injected`, `retry`, `elicitation` — trägt oben
ein `stream_seq`: 1, 2, 3 … je Stream, ohne Lücken, auch für Frames, die ohne gebundene Verbindung entstehen. Frames, die nur ein
Client-Frame auf dieser Verbindung beantworten, tragen keines: `ack`, `run_log`, der eigene `status` des Binds, die `close`-Antwort
und Fehler, die ein Frame vor Zugbeginn ablehnen (busy, `Session not found`, schlechter Anhang, `Internal error`, fehlerhafte oder
ungültige Eingabe). `run_event` behält seine eigene `seq` je Lauf.

```json
{"type":"assistant","content":"The auth module validates credentials.","session_id":"my-session","stream_seq":7}
```

Das Ack eines erfolgreichen Binds meldet den Stream und die höchste bisher vergebene `stream_seq` (0, wenn keine):

```json
{"type":"ack","request_id":"bind-2","message_type":"session","session_id":"my-session","status":"received","capabilities":["message_attachments_v1","session_control_v1","run_events_v1","stream_resume_v1","elicitation_v1","commands_v1","observe_v1"],"stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","stream_seq":7,"resumed":true}
```

Das Ack eines gescheiterten Binds trägt weder `stream` noch `stream_seq`. Der Server hält die neuesten Frames jedes Streams, bis
2 MiB und 4096 Frames je Stream (die ältesten fallen zuerst; das neueste wird immer behalten, wie groß auch immer). Ein Client mit
verlorener Verbindung bindet erneut mit `"resume": {"stream": "<id>", "after": <zuletzt empfangene stream_seq>}`. Passt der Stream,
ist jedes Frame nach diesem Punkt noch gehalten, und passen diese Frames in eine Wiedergabe (8 MiB und 4096 Frames, die halben
Ausgangsgrenzen der Verbindung, ein größeres gehaltenes Einzel-Frame wird also nie wiedergegeben), trägt das Ack `"resumed": true`,
und die Frames folgen sofort, in Reihenfolge und byte-identisch zum ersten Senden, vor dem `status` des Binds und jedem neuen Frame;
danach läuft der Stream live weiter, samt dem Rest eines laufenden Zuges. Sonst trägt das Ack `"resumed": false`, nichts wird
wiedergegeben, und der Client lädt seinen Zustand aus eigenem Speicher neu. `resumed` steht nur da, wenn der Bind fortsetzen wollte.

Ein erfolgreicher KI-Zug kommt als **Stream** von Frames: null oder mehr `thinking`-, `tool_use`-, `tool_result`- und
`assistant`-Frames, abgeschlossen durch ein letztes `cost`-Frame, das das Ende des Zuges markiert.

Auf einen `code`-Aufruf (Code-Modus, siehe [MCP-Tools](../usage/07-mcp-tools.de.md#externe-tools-aus-skripten-aufrufen-tool-code))
folgen ein `tool_use`- und ein `tool_result`-Frame für jeden Tool-Aufruf seines Skripts, gesendet beim Start und Ende jedes Aufrufs.
Ihre `tool_id` ist `<code tool_id>:<n>`, wobei `n` die Aufrufe in der Startreihenfolge des Skripts zählt.

**Antwort des Assistenten:**

```json
{
  "type": "assistant",
  "content": "The auth module validates credentials and creates sessions.",
  "session_id": "my-session"
}
```

`step` ist ein optionales Assistant-Feld der JSONL-Ausgabe externer Workflows; gewöhnliche WebSocket-Sitzungsantworten lassen es weg.

**Denkinhalt** (Modelle mit erweitertem Denken):

```json
{
  "type": "thinking",
  "content": "I will inspect the available tools first.",
  "session_id": "my-session"
}
```

**Delegierte Agentenläufe (`run_events_v1`):**

Nach dem Binden der Elternsitzung mit einem `session`-Frame erhält jede gebundene Verbindung `run_event`-Frames für
`tap(action="run")`-Agenten. Sie kommen sofort an, während und zwischen Eltern-Zügen, auch nach `cost` mit `pending_work: true`.
Getrennte Clients stoppen die Aufzeichnung nicht; neu verbinden, binden und eine Wiedergabe anfordern. Denken, Text und Tools von
Tap-Kindern kommen nicht mehr als normale Eltern-Frames `thinking`, `assistant`, `tool_use` oder `tool_result` an. Die eigene Ausgabe
der Elternsitzung und die spätere Inbox-Rückgabe des Kind-Agenten behalten ihre Formen. Die Tap-Ausgabe in CLI, JSONL und ACP ist
unverändert.

```json
{"type":"run_event","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","seq":17,"event":{"kind":"assistant","content":"Checking the implementation…"}}
```

`seq` beginnt bei 1 je Lauf-ID und steigt mit jedem gesendeten Ereignis. Das Fortsetzen derselben Lauf-ID führt die Folge fort.
`event` hat eine dieser Formen:

```json
{"kind":"prompt","content":"Review the implementation"}
{"kind":"assistant","content":"Response chunk"}
{"kind":"thinking","content":"Reasoning chunk"}
{"kind":"tool_use","tool":"read","tool_id":"call-1","params":{"path":"src/main.rs"}}
{"kind":"tool_result","tool_id":"call-1","content":"File contents","success":true}
{"kind":"usage","cost":0.12,"input_tokens":1200,"output_tokens":300}
{"kind":"status","status":"running"}
{"kind":"status","status":"failed","error":"Failure details"}
```

Der Status ist beim Start `running` und beim Ende `done`, `failed` oder `cancelled`. `error` ist optional. Prompt-Ereignisse
enthalten die an das Kind gesendete Aufgabe beim ersten und jedem fortgesetzten Zug. Tool-Ergebnisse enthalten nur Endzustände. Usage
spiegelt die kumulierten `octomind.usage`-Metadaten des Kindes. Ein Update, das sich keinem Laufereignis zuordnen lässt, wird
protokolliert und übersprungen; es stoppt weder den Lauf noch spätere Ereignisse.

Fordere die Wiedergabe an, ohne auf das Ende eines Eltern-Zuges zu warten:

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","request_id":"log-1"}
```

Eine gültige Anfrage erhält das übliche `ack`, dann:

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-developer-red-door","role":"developer","status":"running","source":"live","seq":3,"truncated":false,"events":[{"kind":"status","status":"running"},{"kind":"prompt","content":"Review the implementation"},{"kind":"assistant","content":"Checking…"}],"request_id":"log-1"}
```

Solange der Lauf im Register dieses Elternprozesses läuft, ist `source` `live`. Aufeinanderfolgende Assistant- oder Thinking-Stücke
werden im Snapshot zusammengefasst. Sein Puffer ist auf 4 MiB Inhalt oder 4096 Ereignisse je Lauf begrenzt; die ältesten fallen
nötigenfalls weg, und `truncated` wird `true`. Ein Endereignis gibt den Live-Puffer frei. Ein Fortsetzen beginnt einen frischen
Puffer für diesen Zug.

Der Live-Snapshot und seine `seq` werden atomar mit dem Senden der Ereignisse erfasst. Puffere während der ausstehenden Wiedergabe
eingehende `run_event`-Frames dieses Laufs. Setze den Snapshot ein, verwirf gepufferte und live Frames mit `seq <=` der `seq` der
Antwort und wende dann Frames mit höheren Nummern der Reihe nach an. So entstehen keine Lücken oder doppelten Stücke, selbst wenn
Ereignisse vor der Antwort kommen. Bei `truncated: true` lässt der Snapshot ausdrücklich älteren Inhalt aus.

Sonst ist `source` `disk`: der vorhandene Sitzungslader liest `<sessions dir>/<run_id>.jsonl.zst`. Gespeicherte Nutzer-,
Assistant-, Thinking-, Tool-Call- und Tool-Result-Nachrichten werden auf die entsprechenden Ereignisse abgebildet; Systemnachrichten
und Marker werden übersprungen. Die Disk-Wiedergabe spiegelt das wiederhergestellte Gespräch des Laders (auch Grenzen von
Komprimierung und Wiederherstellung), mit denselben Grenzen für Inhalt und Ereignisse wie Live-Snapshots. Eine gekappte Antwort setzt
`truncated: true`. Gespeicherte Tool-Nachrichten haben derzeit kein Erfolgsfeld, `tool_result`-Ereignisse von der Disk lassen
`success` also weg; Clients dürfen das Fehlen nicht als Erfolg deuten. Der Status kommt, wenn bekannt, aus dem Register des
Elternprozesses, sonst `unknown`; `role` fehlt, wenn unbekannt. `seq` ist die zuletzt beobachtete Folge eines behaltenen
Lauf-Eintrags oder 0 ohne Eintrag. `request_id` wird gespiegelt, wenn angegeben. Hat die Sitzung Nutzung erfasst, trägt ein letztes
`usage`-Ereignis ihre Summen (die Kosten enthalten die eigenen Unterdelegationen des Laufs); eine Sitzung ohne erfasste Nutzung sendet
keines.

Mit `"summary":true` hat die Antwort dieselben Felder, aber `events` enthält nur das letzte `usage`-Ereignis (leer, wenn keines
bekannt ist), und `truncated` ist `false`. Server, die das Feld noch nicht kennen, ignorieren es und senden das volle Log.

Lauf-IDs müssen die erzeugte Form `tap-<role-slug>-<6 lowercase hex digits>` haben. Validierungs- und Wiedergabefehler nutzen eine
`run_log`-Antwort mit Feld `error`, nie ein `error`-Frame auf Zug-Ebene. Ungültige IDs werden ohne `ack` abgelehnt; gültige Anfragen
erhalten vor der Wiedergabe ein `ack`. Gescheiterte Antworten spiegeln Sitzungs-ID, Lauf-ID und optional die Anfrage-ID, lassen `role`
weg und haben diese Form:

```json
{"type":"run_log","session_id":"my-session","run_id":"tap-missing-000000","status":"unknown","source":"disk","seq":0,"truncated":false,"events":[],"error":"run not found: tap-missing-000000","request_id":"log-1"}
```

Erfolgreiche Antworten lassen `error` weg. Gibt es weder Live-Daten noch eine Sitzungsdatei, lautet die Fehlermeldung
`run not found: <id>`. Wiedergabefehler markieren einen offenen Eltern-Zug nicht als gescheitert.

**Tool-Ausführung:**

```json
{
  "type": "tool_use",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "params": {"action": "list"},
  "session_id": "my-session"
}
```

**Tool-Ergebnis:**

```json
{
  "type": "tool_result",
  "tool": "capability",
  "tool_id": "call_123",
  "server": "runtime",
  "content": "No capabilities installed in any tap.",
  "success": true,
  "session_id": "my-session"
}
```

**Kostenerfassung** — alle Zähler und Kosten sind für die Sitzung kumuliert, nicht nur für diese Anfrage:

```json
{
  "type": "cost",
  "session_tokens": 9500,
  "session_cost": 0.0,
  "input_tokens": 5000,
  "output_tokens": 1000,
  "cache_read_tokens": 3000,
  "cache_write_tokens": 500,
  "reasoning_tokens": 0,
  "session_id": "my-session"
}
```

`session_cost` ist immer eine Zahl. Eine Anfrage, deren Preis unbekannt ist, zählt als `0`, und das Ereignis trägt dann
`unpriced: true`.

`end_reason` erscheint nur bei einem Zug, den `max_cost` aus dem Bind gestoppt hat. Der Wert ist `cost_limit`.

`pending_work: true` heißt, der Zug hat Arbeit hinterlassen, die von selbst einen Folgezug streamen wird; `cancelled: true` heißt, ein
`cancel`-Frame hat den Zug gestoppt. Beides fehlt, wenn falsch.

`request_id` spiegelt die ID des Client-Frames, dessen Zug diese Kosten abschließen. Kosten von Zügen, die die Sitzung selbst
ausführt — vor einer `message` eingefügte Arbeit oder ein Hintergrund-Inbox-Zug —, tragen keine, ein Client erkennt das Ende seiner
Anfrage also exakt, statt Kosten-Frames zu zählen. Jeder Zug schließt mit eigenen Kosten: ein gescheiterter sendet zuerst sein
`error`-Frame, ein durch `cancel` gestoppter sendet keines.

**Status:**

```json
{
  "type": "status",
  "message": "Command '/mcp list' executed successfully",
  "session_id": "my-session",
  "data": { "command_type": "mcp" }
}
```

`session_id` und `data` sind beide optional. Der Begrüßungsstatus beim Verbinden lässt `session_id` weg. Abschlussstatus von Befehlen
enthalten immer `data`, entweder Befehls-Metadaten (bei einfach behandelten Befehlen) oder das strukturierte JSON-Ergebnis des
Befehls (z. B. `mcp list`, `info`). So unterscheiden Clients den Befehlsabschluss von Verbindungs- und Sitzungsstatus-Frames.

**Fehler:**

```json
{
  "type": "error",
  "message": "session_id cannot be empty",
  "request_id": "req-001"
}
```

`request_id` erscheint nur, wenn der Server den Fehler einer vom Client gelieferten ID zuordnen kann.

**MCP-Benachrichtigung:**

```json
{
  "type": "mcp_notification",
  "server": "filesystem",
  "method": "notifications/tools/list_changed",
  "params": {},
  "tool_id": "call_123"
}
```

`tool_id` ist optional und erscheint, wenn sich ein MCP-Fortschrittstoken einem Tool-Aufruf zuordnen lässt.

**Skill-Lebenszyklus:**

```json
{
  "type": "skill",
  "action": "activate",
  "name": "programming-rust",
  "trigger": "file(Cargo.toml)",
  "session_id": "my-session"
}
```

**Lebenszyklus der begründeten Verhaltensentwicklung** (das Frame ist noch definiert, der aktuelle octomind-Code erzeugt es aber nicht):

```json
{
  "type": "evolution",
  "action": "promoted",
  "id": "evo-schema-check-a1b2c3d4",
  "name": "evolved-schema-check-a1b2c3",
  "kind": "validator",
  "state": "active",
  "scope": { "project": "octomind", "domain": "developer" },
  "session_id": "my-session"
}
```

Evolution ist ein eigenes Ereignis statt eines `status` mit `data`, weil bestehende Clients datentragende Status als
Befehlsabschluss behandeln.

**Eingefügte Nachricht** — eine Nachricht, die nicht der Nutzer in die Sitzung gebracht hat, gesendet kurz bevor die KI sie verarbeitet:

```json
{
  "type": "injected",
  "source_kind": "schedule",
  "source_label": "schedule abc12345",
  "content": "Run the test suite",
  "session_id": "my-session"
}
```

`source_kind` ist eines von: `schedule`, `monitor`, `background_job`, `tap_run`, `skill`, `skill_validator`,
`inject`, `webhook`, `guardrail_hook`, `guardrail_validator`.

Nach dem Laden einer Sitzung — durch Bind oder durch `message` bzw. `command` für eine Sitzung auf der Disk — betreibt der Server
einen Hintergrundmonitor dafür, bis die Sitzung entladen wird (`close`, `/exit`). Er beobachtet die Sitzungs-Inbox (Zeitpläne,
Hintergrund-Agenten, Webhooks, delegierte Ergebnisse). Diese feuern **asynchron ohne Nutzer-Prompt** und erzeugen
`injected`-Frames, gefolgt vom normalen Stream aus `thinking`, `tool_use`, `tool_result`, `assistant` und `cost`. Der Monitor gehört
zur Sitzung, nicht zu einer Verbindung: ein zeitgesteuerter oder Leerlauf-Zeitplan oder ein delegiertes Ergebnis, das nach der Trennung
aller Clients eintrifft, läuft trotzdem, und seine Frames gehen auf den Stream der Sitzung. Ein Client, der später mit `resume` bindet,
liest sie; ein [Beobachter](#beobachter-verbindungen) erhält sie live. Clients sollten Server-Frames jederzeit behandeln, nicht nur als
direkte Antwort auf eine `message`.

#### MCP-Elicitation

Sendet ein MCP-Server `elicitation/create`, erhält ein mit `elicitation_v1` gebundener Client ein `elicitation`-Frame. `params` ist die
eigene Anfrage des MCP, unverändert (`"mode":"form"` mit `message` und `requestedSchema` oder URL-Modus). `tool_id` ist da, wenn die
Frage zu einem bekannten Tool-Aufruf gehört.

```json
{"type":"elicitation","session_id":"my-session","id":"e1","server":"forms","tool_id":"call-1","params":{"mode":"form","message":"Pick a size","requestedSchema":{"type":"object","properties":{"size":{"type":"string"}}}}}
```

Antworte mit einer `elicitation_response` mit derselben `id` und dem eigenen Ergebnis des MCP (`action` ist `accept`, `decline` oder
`cancel`; `content` begleitet `accept`):

```json
{"type":"elicitation_response","session_id":"my-session","id":"e1","result":{"action":"accept","content":{"size":"L"}}}
```

Die Antwort wird sofort bestätigt und angewandt, auch während der Zug der Sitzung läuft. Eine `id` ohne offene Frage (schon
beantwortet oder Tool-Aufruf beendet) bekommt ein `error`-Frame, das die `request_id` der Antwort spiegelt, mit
`"code": "elicitation_gone"` — prüfe den Code, da Proxys den Fehlertext umschreiben können:

```json
{"type":"error","message":"no pending elicitation 'e1'","request_id":"req-007","code":"elicitation_gone"}
```

Fragen beantwortet die Verbindung, der die Ausgabe der Sitzung gehört (siehe `resume` oben), wenn ihr letzter Bind
`elicitation_v1` aufführte; sonst lehnt die Sitzung sie ab. Übernimmt eine fähige Verbindung die Ausgabe, sendet der Server nach dem
Bind-Ack und allen wiedergegebenen Frames jedes unbeantwortete `elicitation`-Frame erneut, Clients deduplizieren also nach `id`. Eine
Frage endet — als `cancel` beantwortet —, wenn ihr Tool-Aufruf endet, wenn keine lebende Verbindung mehr die Ausgabe besitzt oder wenn
die Sitzung geschlossen wird. Ein Client sollte offene Formulare schließen, wenn das `cost`-Frame des Zuges ankommt.

#### MCP-Browser-OAuth

Eine vertrauenswürdige API meldet die besitzende WebSocket-Verbindung beim Sitzungs-Bind an:

```json
{"type":"session","session_id":"my-session","capabilities":["oauth_v1"],"oauth_redirect_uri":"https://octomind.run/oauth/callback"}
```

Übergib den echten Browser-Callback: HTTPS oder HTTP auf Loopback für lokale Entwicklung. Zugangsdaten, Query und Fragment sind nicht
erlaubt. Nutze keine von einem nicht vertrauenswürdigen Browser gewählte Weiterleitung. Halte sie unverändert, wenn du die geladene
Sitzung neu bindest. Ohne die Fähigkeit ist das Anmeldeverhalten unverändert.

Eine Anfrage, auch aus einem verschachtelten Tap, geht an jede Verbindung, die die Hauptsitzung mit `oauth_v1` gebunden hat, gleich wem ihre Ausgabe gehört; jede davon darf antworten. Öffne `url` wie angegeben; `via` ist optional
und benennt den ursprünglichen Tap-Lauf, wenn bekannt.

```json
{"type":"oauth_request","session_id":"my-session","id":"opaque-id","server":"calendar","resource":"https://calendar.example/mcp","url":"https://provider.example/authorize?...","via":"tap-run-id"}
```

Antworte während des Starts oder eines aktiven Zuges mit dem zurückgegebenen State und genau einem von `code` und `error`. Zum
Überspringen sende `"error":"access_denied"` und den State aus der Anfrage-URL. Ist niemand da, den man fragen kann, sende
`"error":"interaction_required"`: Die Arbeit geht ohne den Server weiter, und der Versuch endet als `cancelled`.

```json
{"type":"oauth_response","session_id":"my-session","id":"opaque-id","state":"provider-state","code":"provider-code"}
{"type":"oauth_result","session_id":"my-session","id":"opaque-id","server":"calendar","status":"connected"}
```

Die Ergebnisstatus sind `connected`, `cancelled`, `failed` und `expired`. Der Versuch wartet bis zu fünf Minuten. Fehlerhafte, ungültige,
mit falschem State, verbrauchte und abgelaufene OAuth-Antworten bekommen auf dem antwortenden Socket einen privaten
`error` mit Code `oauth_gone`, ohne eine offene Anfrage zu verbrauchen. Seine `request_id` ist die OAuth-`id` aus der Antwort, keine
Zug-ID. Sie fehlt, wenn die ID nicht aus 1–128 ASCII-Buchstaben, Ziffern, Punkten, Unterstrichen oder Bindestrichen besteht. Während
einer Trennung nutzt die Autorisierung weiter die ausgehandelte Browser-Route und wartet auf einen fähigen Besitzer. Ein fähiger
Besitzer, der erneut bindet, erhält unbeantwortete Anfragen und bis zu 32 Ergebnisse der letzten 60 Sekunden. Dedupliziere nach `id`; ein
erneut gesendetes Ergebnis enthält nur Sitzung, Anfrage-ID, Servername und Status. Diese privaten Frames sind nicht in der Stream-Wiedergabe, werden
nicht in Chat- oder Tap-Logs geschrieben und nicht an Beobachter gesendet. PKCE und Token-Austausch bleiben im ursprünglichen Versuch;
Token überqueren dieses Protokoll nie.

Der Nutzer kann sich auch später anmelden, ohne dass ein Zug läuft. Behalte `server` und `resource` (die Adresse des MCP-Servers,
optional) aus der Anfrage und sende sie mit einer eigenen `id`, wenn das Bind-Ack `oauth_start_v1` nennt:

```json
{"type":"oauth_start","session_id":"my-session","id":"client-id","server":"calendar","resource":"https://calendar.example/mcp"}
```

Dabei wird kein Modell aufgerufen. Der Server antwortet mit einem `oauth_request` unter deiner `id` und danach mit dem
`oauth_result`; gibt es schon einen gültigen Token, kommt nur das Ergebnis. Wartet für denselben Server noch eine Anfrage, wird
stattdessen diese unter ihrer eigenen `id` erneut gesendet. Der nächste Zug der Sitzung findet die Tools des Servers. Ein `error` mit
Code `oauth_unavailable` und deiner `id` als `request_id` heißt, dass die Anmeldung hier nicht beginnen kann: Das Frame ist ungültig,
die Sitzung ist nicht geladen, oder diese Verbindung hat sie nicht mit `oauth_v1` gebunden.

#### Fremde Engines

Statt octomind selbst kann ein anderes Programmierprogramm eine Sitzung ausführen. Es arbeitet mit seiner eigenen Anmeldung,
seinen eigenen Modellen und seinen eigenen Tools. [Fremde Engines](06-outside-engines.de.md) enthält einen vollständigen Client, die Anmeldung jedes Programms
und die Unterschiede zwischen ihnen. Nenne das Programm in `engine`, wenn du die Sitzung anlegst:

```json
{"type":"session","session_id":"my-session","engine":"claude","cwd":"/home/me/projects/app","role":"developer"}
```

| `engine` | Programm | Befehle, die im `PATH` liegen müssen |
|----------|---------|--------------------------------|
| `octomind` (auch ohne Angabe) | octomind selbst | keine |
| `claude` | Claude Code | `claude` |
| `codex` | Codex | `codex-acp` |
| `antigravity` | Antigravity | `agy` |
| `opencode` | OpenCode | `opencode` |
| `pi` | Pi, nicht unter Windows | `pi-acp` und `pi` |

Eine Sitzung behält ihre Engine und ihr `cwd` für immer. Sende bei jedem Bind dieselbe `engine`: Ein Bind, der sie weglässt oder
eine andere nennt, wird abgelehnt. Das Programm hat vollen Zugriff auf den Rechner und fragt nie um Erlaubnis. octomind fügt
seinen Anweisungen den `system`-Text der Rolle hinzu und bietet ihm die Tools der MCP-Server der Rolle an, aber keine von
octominds eigenen Tools.

Die Frames sind die oben beschriebenen, mit diesen Unterschieden:

- `cost` enthält die Tokens, die das Programm meldet. `session_cost` ist immer `0`, denn die Person bezahlt den Hersteller des
  Programms.
- Beginnt das Programm selbst einen Zug, etwa nachdem ein Befehl im Hintergrund zu Ende ist, eröffnet ihn ein
  `injected`-Frame mit `source_kind` `background_job`.
- Während ein Zug läuft, kommt jede Minute ein `status` ohne `data`, auch wenn das Programm schweigt.
- Eine Frage des Programms an die Person ist ein `elicitation`-Frame.
- Die einzigen Befehle sind `model` und `effort`. `new_model` in der Antwort ist die Modell-ID des Programms und leer, solange
  das Programm seine Voreinstellung nutzt. Nach dem `cost` eines Zugs sagt ein `model`-Status, welches Modell geantwortet hat,
  wenn das neu ist.

Das Programm startet mit der ersten Nachricht. Der Server beendet das am längsten untätige, wenn der Speicher des Rechners
nicht mehr zulässt, und auch ein Programm, das auf `cancel` nicht innerhalb von fünf Sekunden reagiert. Die nächste Nachricht
setzt das Gespräch aus den eigenen Dateien des Programms fort.

Fehler einer solchen Sitzung tragen einen `code`. Auf einen Fehler während eines Zugs folgt wie üblich dessen `cost`.

| `code` | Bedeutung |
|--------|---------|
| `engine_unavailable` | octomind kennt diese Engine nicht, oder ihr Programm ist nicht installiert |
| `engine_sign_in` | Die Person muss sich im Programm anmelden oder ihm einen Schlüssel geben |
| `engine_limit` | Das eigene Konto der Person beim Hersteller des Programms ist aufgebraucht |
| `engine_session_lost` | Das Programm hat dieses Gespräch nicht mehr |
| `engine_failed` | Alles andere, in den Worten des Programms |

#### Beobachter-Verbindungen

Ein Beobachter zeichnet auf, was die Sitzungen des Servers tun, ohne eine zu steuern: eine Beobachter-Verbindung sieht die Ausgabe
jeder Sitzung, auch Züge, die ohne gebundenen Client laufen. Sende `observe` einmal, bevor die Verbindung eine Sitzung bindet (nach
einem Bind wird es mit `observe must come before any session bind on a connection` abgelehnt, weil eine Verbindung, der die Ausgabe
einer Sitzung gehört oder die ihre Fragen beantwortet, damit nicht aufhören kann); die Verbindung bleibt für ihre Lebensdauer
Beobachter. Jedes andere Client-Frame darauf (`session`, `message`, `cancel`, ein zweites `observe`, …) wird mit
`{"type":"error","message":"observer connections are read-only"}` beantwortet, und die Verbindung bleibt offen. Ein Beobachter besitzt
nie die Ausgabe einer Sitzung, beantwortet nie Elicitations und zählt nicht als gebundener Client. Beliebig viele Beobachter können
verbunden sein; jeder bekommt alles.

Frames, die der Server einem Beobachter sendet:

1. `observing`, immer zuerst, mit denselben `capabilities` wie in einem Bind-Ack (auch `observe_v1`):

   ```json
   {"type":"observing","capabilities":["message_attachments_v1","…","observe_v1"]}
   ```

2. Für jeden offenen Stream auf dem Server `stream_open`, dann die Wiedergabe dieses Streams. Ein später geöffneter Stream (eine
   Sitzung wird geladen) sendet `stream_open` mit `last_seq` 0 und `gap` false vor seinem ersten Frame:

   ```json
   {"type":"stream_open","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","last_seq":41,"gap":false}
   ```

3. `observed`, für jedes Frame, das ein Sitzungs-Stream nummeriert, wiedergegeben oder live. `frame` ist das exakte Frame, das ein
   gebundener Client liest, samt `stream_seq`:

   ```json
   {"type":"observed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34","frame":{"type":"assistant","content":"Done.","session_id":"my-session","stream_seq":42}}
   ```

4. `stream_closed`, wenn die Sitzung entladen wird (`close`, `/exit`). Erneutes Laden öffnet einen neuen Stream:

   ```json
   {"type":"stream_closed","session_id":"my-session","stream":"3f9a0c6e2b7d41e8a5c09d6f1b2e7a34"}
   ```

Die Frames einer Sitzung kommen in Reihenfolge an, und die Wiedergabe schließt ohne Lücke und Duplikat an die Live-Frames an. Die Wiedergabe stammt aus demselben 2-MiB-Puffer, den ein `resume`-Bind nutzt:

- Eine Marke für die Sitzung mit **demselben** `stream` gibt die gehaltenen Frames mit `stream_seq` größer als `after` wieder. `gap` ist
  `true`, wenn das älteste gehaltene Frame über `after + 1` nummeriert ist: der Puffer hat Frames verworfen, die der Beobachter nie sah,
  halte also fest, dass die Ausgabe zwischen `after` und der ersten wiedergegebenen `stream_seq` verloren ist.
- Keine Marke oder eine Marke mit anderem `stream` (Sitzung neu geladen oder Server neu gestartet) gibt jedes gehaltene Frame wieder.
  `gap` ist `true`, wenn die älteste gehaltene `stream_seq` über 1 liegt.

Ein `observe` gibt insgesamt höchstens 8 MiB und 4096 Frames wieder, die Hälfte der Ausgangsgrenzen der Verbindung, die Wiedergabe
passt also immer. Ein Stream, dessen Frames nicht passen, gibt nur seine neuesten wieder und setzt `gap` auf `true` (ebenso ein Stream,
der gar keine bekommt). Ausgelassene Frames werden nicht später wiedergegeben: halte den Bereich als verloren fest, genau wie bei Frames, die der Puffer verworfen hat. Ein einzelnes gehaltenes Frame, das größer als das ganze Budget ist, wird einem Beobachter also nie
wiedergegeben.

Ein Beobachter hat dieselben Ausgangsgrenzen wie jede Verbindung. Wer nicht mithält, wird getrennt und verbindet sich mit seinen
Marken neu. Frames, die ein Client-Frame beantworten (`ack`, `run_log`, Bind-Status), gehören zur anfragenden Verbindung und werden nie
beobachtet.

## Client-Beispiele

### JavaScript/TypeScript

```typescript
// Start the server with --allow-origin matching your page's origin.
const ws = new WebSocket('ws://127.0.0.1:8080');
let sessionId = '';
let promptSent = false;

ws.onopen = () => {
  ws.send(JSON.stringify({
    type: 'session',
    request_id: 'create-1',
    session_id: 'my-session'
  }));
};

ws.onmessage = (event) => {
  const msg = JSON.parse(event.data);
  switch (msg.type) {
    case 'status':
      if (msg.session_id && !promptSent) {
        sessionId = msg.session_id;
        promptSent = true;
        ws.send(JSON.stringify({
          type: 'message',
          request_id: 'message-1',
          session_id: sessionId,
          content: 'Explain the auth module'
        }));
      }
      break;
    case 'assistant':
      console.log('AI:', msg.content);
      break;
    case 'tool_use':
      console.log('Tool:', msg.tool, msg.params);
      break;
    case 'cost':
      console.log('Turn complete; session tokens:', msg.session_tokens);
      break;
    case 'error':
      console.error('Error:', msg.message);
      break;
  }
};
```

### Python

Installiere zuerst die Client-Abhängigkeit:

```bash
python3 -m pip install websockets
```

```python
import asyncio
import json
import websockets

async def main():
    async with websockets.connect('ws://127.0.0.1:8080') as ws:
        # Create session
        await ws.send(json.dumps({
            'type': 'session',
            'session_id': 'my-session'
        }))

        while True:
            msg = json.loads(await ws.recv())
            if msg['type'] == 'error':
                raise RuntimeError(msg['message'])
            if msg['type'] == 'status' and msg.get('session_id'):
                session_id = msg['session_id']
                break

        # Send message
        await ws.send(json.dumps({
            'type': 'message',
            'session_id': session_id,
            'content': 'Explain the auth module'
        }))

        # Process responses
        async for message in ws:
            msg = json.loads(message)
            if msg['type'] == 'assistant':
                print(f"AI: {msg['content']}")
            elif msg['type'] == 'cost':
                break
            elif msg['type'] == 'error':
                raise RuntimeError(msg['message'])

asyncio.run(main())
```

## Häufige Fragen

| Symptom | Was du prüfst |
|---------|---------------|
| Browser-Handshake liefert 403 | Starte mit `--allow-origin`, das exakt zum Origin der Seite passt, wie oben. |
| Ein `ack` kommt, aber kein Assistant-Text | Ein Befehl schließt mit `status.data` ab; behandle auch terminale `error`-Frames. |
| Sitzung ist belegt | Warte, bis die andere Verbindung oder die Hintergrundarbeit fertig ist. |
| Anhang fehlt oder wird nicht unterstützt | Prüfe das konfigurierte Medienverzeichnis, den eindeutigen ID-Dateinamen und die Modalität des Modells. |
| Ereignisse kommen, während die Oberfläche ruht | Inbox-Arbeit erzeugt unaufgeforderte Streams; empfange weiter Frames. |
| Die Frage eines MCP-Tools wird abgelehnt | Binde mit `"capabilities": ["elicitation_v1"]` und beantworte `elicitation`-Frames. |
| Binär-Upload wird abgelehnt | Sende JSON-Text-Frames; speichere Medien separat und sende Anhang-Referenzen. |

Der Server hat kein TLS. `OCTOMIND_SERVER_TOKEN` authentifiziert jeden Client; ohne es kann sich jeder lokale Prozess verbinden. Nutze
für entfernten Betrieb einen authentifizierten TLS-Proxy und je Identität eine Prozessgrenze.

## Validierung

- `message.session_id` und `command.session_id` müssen nicht leere Zeichenketten sein; `session.session_id` ist optional und geht, falls
  vorhanden, an den Sitzungsaufbau
- `session_id` muss ein reiner Name sein: alles mit `/` oder `\` sowie die Namen `.` und `..` wird abgelehnt

- `content` darf nicht leer sein, außer die Nachricht trägt mindestens einen Anhang
- `request_id` ist optional, muss aber, wenn angegeben, nicht leer und höchstens 256 Byte lang sein
- Der `content` einer Nachricht ist auf 10MB begrenzt
- Die Anhang-`id` muss exakt 24 alphanumerische ASCII-Zeichen sein
- Befehle müssen nicht leere Zeichenketten sein (ohne führendes `/`)
- Die Befehls-`args` sind optional
- `session.cwd` muss, falls vorhanden, ein absoluter Pfad zu einem vorhandenen Verzeichnis sein
- `session.role` muss, falls vorhanden, nicht leer sein
- `session.resume` braucht, falls vorhanden, einen nicht leeren `stream` und ein numerisches `after`
- `cancel.session_id`, `close.session_id` und `run_log.session_id` dürfen nicht leer sein
- `elicitation_response.session_id` und `elicitation_response.id` dürfen nicht leer sein; `result.action` ist `accept`, `decline` oder
  `cancel`
- `run_log.run_id` muss eine erzeugte Tap-Lauf-ID sein

Ein fehlerhaftes JSON-Frame liefert einen `error`, dessen Nachricht mit `Invalid JSON:` beginnt, und die Verbindung **bleibt offen** —
ebenso bei Validierungsfehlern, Clients können sich also erholen und weiter senden.

### Transportgrenzen

Unabhängig von der Inhaltsprüfung setzt die Transportschicht durch:

- **Maximale Frame- und Nachrichtengröße: 10MB.** Größere Frames bzw. Nachrichten lehnt die WebSocket-Schicht ab.
- **Ausstehende Eingabe: 256 Frames oder 10 MiB je Verbindung.** Überschüssige Eingabe bekommt einen Fehler mit ihrer `request_id`, sofern
  angegeben. Schon eingereihte Frames behalten ihre Reihenfolge; Abbruch und Elicitation-Antworten bleiben verfügbar.
- **Ausgangswarteschlange: 8192 gepufferte Frames oder 16 MiB je Verbindung**, wobei die Bytegrenze auch das gerade geschriebene Frame
  einschließt. Ein Client, der eine Grenze überschreitet, wird getrennt; sein laufender Zug geht weiter und hält die Ausgabe zum
  Fortsetzen des Streams.
- **64 offene Verbindungen** mit 10 Sekunden Frist für den Handshake. Weitere Verbindungen warten auf Kapazität. Eine Verbindung,
  die während eines Zugs schließt, gibt ihren Platz frei, bevor der Zug endet.
- **64 laufende Anfragen.** Eine laufende Nachricht, ein Befehl oder das Einrichten einer Sitzung zählt bis zum Ende, auch wenn der
  Client die Verbindung trennt. Ist die Grenze erreicht, wird eine neue Anfrage mit `server_busy` abgelehnt. Eine bereits geladene
  Sitzung lässt sich weiterhin binden, außer es ist ihr erster Bind mit `oauth_redirect_uri`.
- **128 geladene Sitzungen.** Bestehende Sitzungen können sich auch bei voller Auslastung neu verbinden. Das Laden einer weiteren braucht
  ein `close`-Frame für eine ruhende Sitzung; bloßes Trennen behält Sitzungszustand und Hintergrundrückgaben.
- **Unmaskierte Frames werden abgelehnt.** Laut Spezifikation müssen Client-Frames maskiert sein; Standard-Clients tun das automatisch.
- **Ping/Pong:** Der Server beantwortet `Ping`-Frames des Clients mit `Pong`, um die Verbindung offen zu halten — auch während ein Zug läuft.
- **Close:** Auf ein `Close`-Frame des Clients antwortet der Server mit einem eigenen Close-Frame, bevor der Socket endet.

WebSocket- und ACP-Agentenprozesse mit demselben OS-Laufzeitverzeichnis teilen einen Besitzer des Embedding-Modells. Andere Prozesse
verbinden sich mit ihm, ohne Gewichte zu laden. Der Vektor-Cache jedes Prozesses fasst höchstens 8192 Vektoren; der Dienst lässt 16
gleichzeitige Clients zu, begrenzt Protokollzeilen auf 8 MiB und teilt Anfragen in Batches zu 256 Texten. Endet ein Besitzer, wählt ein
Client bei einem Transportfehler neu und schickt die reine Lese-Inferenz einmal erneut.

## Siehe auch

- [ACP-Protokoll](02-acp-protocol.de.md) — alternativer stdio-Transport.
- [Protokoll-Quellcode](../../src/protocol.rs) und [Server-Quellcode](../../src/websocket/server.rs).
- [CLI-Flags](../../src/commands/server.rs), [Pfade](../../src/directories.rs) und [Logging-Filter](../../src/logging/tracing_setup.rs).

- [Strukturierte Ausgabe](../usage/11-structured-output.de.md) — der JSONL-Ausgabemodus nutzt dasselbe `ServerMessage`-Schema.
- [Sitzungsbefehle](../reference/02-session-commands.de.md) — die über den `command`-Kanal nutzbaren Befehle.
