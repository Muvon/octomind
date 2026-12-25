# Web-Dashboard-Integration: einen KI-Agenten über WebSocket einbetten

Mit dieser Anleitung verbindest du ein Browser-Dashboard mit dem WebSocket-Server von Octomind und bettest einen KI-Agenten in dein Web-Frontend
ein. Sie behandelt Sitzungsaufbau, Abschluss von Anfragen, Medienverweise und die Grenzen beim Deployment für Frontend-Entwickler.

## Den Server starten

Starte aus dem Checkout, an dem der Assistent arbeiten soll, mit konfigurierten Anbieter-Zugangsdaten.

```bash
octomind server --host 127.0.0.1 --port 8080
```

`--host` ist standardmäßig `127.0.0.1` und `--port` (kurz `-p`) `8080`, `octomind server` ohne Argumente bindet also an `ws://127.0.0.1:8080`. Das
optionale Positionsargument `TAG` wählt einen Tap-Agenten wie `assistant` oder `developer`; ohne Angabe gilt `default` auf oberster Ebene. Ein schlichter Name
löst nur auf, wenn er ausdrücklich unter lokalen `[[roles]]` definiert ist; unbekannte lokale Rollen und fehlende Tap-Agenten lassen Auflösung oder
Sitzungsstart scheitern.

```bash
octomind server -p 8080
```

Weil das Dashboard aus einem Browser verbindet, musst du den Origin der Seite auf die Positivliste setzen — der Server weist jeden Handshake mit
nicht gelistetem Header `Origin` ab:

```bash
octomind server -p 8080 --allow-origin http://localhost:3000
```

Gib `--allow-origin` einmal je Origin an. Warum das nicht optional ist, steht unter
[Browser-Origins](../integration/01-websocket-server.de.md#browser-origins).

Für einen Produktions-Proxy auf demselben Host, der `https://ai.yourcompany.com` bedient, halte das Backend auf dem Loopback:

```bash
octomind server --host 127.0.0.1 --port 8080 --allow-origin https://ai.yourcompany.com
```

> Der Server setzt die exakte Positivliste der Browser-Origins durch, bietet aber weder Nutzerauthentifizierung noch Autorisierung oder TLS. Jeder erlaubte Client, der den Socket erreicht, kann Sitzungen mit den geteilten Zugangsdaten des Prozesses steuern. Setze nicht lokale Deployments hinter einen Reverse-Proxy, der TLS und Authentifizierung liefert.

## Einen Produktions-Proxy konfigurieren

Dieses nginx-Beispiel setzt voraus, dass Zertifikat, Passwortdatei und Frontend-Build an den gezeigten Pfaden liegen. Ersetze Domain und Pfade durch
deine Werte. Liefere die Seite vom oben erlaubten Origin aus; der Browser verbindet zu `wss://ai.yourcompany.com/ws`.

```nginx
# /etc/nginx/sites-available/octomind
server {
    listen 443 ssl;
    server_name ai.yourcompany.com;

    ssl_certificate /etc/letsencrypt/live/ai.yourcompany.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/ai.yourcompany.com/privkey.pem;

    auth_basic "Octomind";
    auth_basic_user_file /etc/nginx/octomind.htpasswd;

    # WebSocket proxy
    location /ws {
        proxy_pass http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host $host;
        proxy_read_timeout 3600s;
        proxy_send_timeout 3600s;
    }

    # Static frontend
    location / {
        root /var/www/dashboard;
        try_files $uri /index.html;
    }
}
```

## Aus JavaScript verbinden

Führe das auf einer Seite aus, die vom erlaubten Origin kommt. Jeder Aufruf legt eine neue Sitzung an, außer du übergibst einen gespeicherten Namen.
Er behandelt eine Vordergrundanfrage je Verbindung; halte für Sitzungen, die Hintergrundarbeit planen oder delegieren, einen langlebigen
Ereignisempfänger offen. Das Schließen eines Sockets ist keine Abbruchanfrage im Protokoll.

```javascript
function askOctomind(url, question, requestedSession) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    let activeSession = '';
    let promptSent = false;
    let settled = false;
    const parts = [];
    const timer = setTimeout(() => finish(new Error('Timed out waiting for the server')), 600000);

    function finish(error) {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      ws.close();
      if (error) reject(error);
      else resolve({ sessionId: activeSession, answer: parts.join('\n') });
    }

    ws.onopen = () => ws.send(JSON.stringify({
      type: 'session', request_id: 'session-1', session_id: requestedSession,
    }));

    ws.onmessage = (event) => {
      try {
        const msg = JSON.parse(event.data);
        if (msg.type === 'error') {
          finish(new Error(msg.message));
          return;
        }
        // The welcome has no session_id; ack is receipt, not completed setup.
        if (msg.type === 'status' && msg.session_id && !msg.data && !promptSent) {
          activeSession = msg.session_id;
          promptSent = true;
          ws.send(JSON.stringify({
            type: 'message', request_id: 'question-1',
            session_id: activeSession, content: question,
          }));
        } else if (msg.session_id === activeSession) {
          if (msg.type === 'assistant') parts.push(msg.content);
          if (msg.type === 'tool_use') console.log('tool:', msg.tool, msg.params);
          if (msg.type === 'injected') console.log('inbox:', msg.source_label, msg.content);
          if (msg.type === 'cost' && promptSent) finish();
        }
      } catch (error) {
        finish(error);
      }
    };
    ws.onerror = () => finish(new Error('WebSocket connection failed'));
    ws.onclose = () => finish(new Error('Connection closed before completion'));
  });
}

askOctomind('ws://127.0.0.1:8080', 'Explain how authentication works')
  .then(console.log)
  .catch(console.error);
```

## Sitzungsbefehle ausführen

Sende auf einer bestehenden Verbindung nur den Befehlsnamen ohne `/`. Für eine Sitzung `dev-session`:

```json
{"type":"command","request_id":"info-1","session_id":"dev-session","command":"info","args":[]}
```

Warte auf ein `status` mit `data`, um einen Befehl wie `info` abzuschließen; Befehle senden in der Regel kein `cost`. Der Zug einer
Nachricht endet mit `cost`, nach einem `error`, falls er gescheitert ist; eine vor ihrem Zug abgelehnte Nachricht bekommt nur
`error`. `request_id` erscheint bei Bestätigungen, einigen Fehlern und dem `cost`-Frame, der deinen Zug beendet, nicht bei
`assistant`- oder Befehlsstatus-Ereignissen. Verfolge eine offene Operation je Verbindung und nimm nicht an, dass jeder Fehler
eine Korrelations-ID hat.

## Medienverweise senden

Eine `session`-Bestätigung kündigt `message_attachments_v1` an. Lade Medien über dein eigenes Backend hoch, bevor du eine atomare `message` mit Text
und Anhangsverweisen sendest; dieser Server hat keinen Upload-Endpunkt. Die Medienwurzel ist `OCTOMIND_MEDIA_ROOT` (Standard
`/home/octo/.octomind/media`), unabhängig von `OCTOMIND_DATA_DIR`.

Um mit einem lokalen Bild zu testen, nutze eine vorhandene `screenshot.png` (höchstens 5 MiB). Stoppe den früheren Server und starte ihn mit derselben
Medienwurzel neu:

```bash
mkdir -p "$HOME/.octomind-media"
cp screenshot.png "$HOME/.octomind-media/ABCDEFGHIJKLMNOPQRSTUVWX.png"
wc -c < screenshot.png
OCTOMIND_MEDIA_ROOT="$HOME/.octomind-media" \
  octomind server --allow-origin http://localhost:3000
```

Sende nach dem Aufbau von `dev-session` dieses Frame und ersetze `size` durch die Byte-Zahl der Datei:

```json
{
  "type": "message",
  "request_id": "image-1",
  "session_id": "dev-session",
  "content": "Explain this screenshot.",
  "attachments": [{
    "id": "ABCDEFGHIJKLMNOPQRSTUVWX",
    "kind": "image",
    "media_type": "image/png",
    "name": "screenshot.png",
    "size": 1024
  }]
}
```

Die ID muss genau 24 ASCII-Buchstaben bzw. -Ziffern sein und genau eine reguläre Datei (kein Symlink) namens `ID.extension` treffen. Das Modell muss
Vision für Bilder bzw. Video für Videos unterstützen. Audioverweise werden auf Lesbarkeit geprüft, aber nicht ans Modell weitergegeben. Alle Details
zur Nutzlast stehen im [Anhangsvertrag](../integration/01-websocket-server.de.md#client-an-server).

## Mehrere Sitzungen betreiben

Nutze getrennte Verbindungen für gleichzeitige Vordergrundarbeit, denn eine Verbindung bearbeitet eine Anfrage nach der anderen. Der
Helfer oben öffnet je Aufruf eine Verbindung und lässt den Sitzungsnamen weg, um getrennte Sitzungen zu bekommen:

```javascript
Promise.all([
  askOctomind('ws://127.0.0.1:8080', 'Review the auth module'),
  askOctomind('ws://127.0.0.1:8080', 'Suggest tests for the API'),
]).then(console.log).catch(console.error);
```

Über Verbindungen hinweg liefert eine Nachricht oder ein Befehl auf eine gesperrte Sitzung einen Fehler „busy“. Warte den Abschluss ab, bevor du
dieselbe Sitzung erneut bedienst. Trennen löscht den Sitzungsverlauf nicht; übergib eine zurückgegebene `sessionId` als drittes Argument des Helfers,
um sie fortzusetzen. Sitzungs-IDs sind keine Grenzen der Nutzerautorisierung: alle Clients teilen Zugangsdaten, Dateisystemzugriff und
konfigurierte Tools des Serverprozesses.

## Häufige Fragen

- **Warum liefert der Browser-Handshake 403?** Erlaube den exakten Origin der Seite samt Schema und Port. Native Clients ohne Header `Origin` umgehen diese Prüfung; eine Positivliste authentifiziert sie nicht.
- **Warum kam eine Bestätigung vor einem Fehlschlag?** `ack` heißt, eine geparste, geprüfte Eingabe wurde empfangen, nicht, dass ihre Sitzung existiert, eine Sperre erhielt oder die Ausführung gelang. Ungültiges JSON oder semantische Prüffehler bekommen kein `ack`.
- **Warum ist eine Antwort unvollständig?** Behandle `error`, frühes Schließen des Sockets und einen Client-Timeout. Ein `assistant`-Ereignis enthält einen Block der Antwort, nicht unbedingt ein Token. Lies bei Sitzungen, die Hintergrundarbeit ausführen, weiter Ereignisse.
- **Warum trennte eine große Nutzlast die Verbindung?** Frame-/Nachrichtengrenzen und Inhaltsprüfung nutzen beide 10 MiB. Die serialisierte Hülle zählt zum Transportlimit; zu große Frames können die Verbindung ohne Anwendungsfehler schließen.

## Protokollnachrichten

| Richtung | Typ | Zweck |
|-----------|------|---------|
| Client -> Server | `session` | Sitzung anlegen oder fortsetzen (kein KI-Aufruf). Ohne `session_id` legt der Server eine automatisch benannte an; mit `session_id` setzt er sie fort, wenn sie auf der Disk existiert, sonst legt er eine mit dem Namen an. Optionales `resume` (`stream`, `after`) spielt die Ausgabe nach, die eine abgebrochene Verbindung verpasst hat, und übernimmt die Ausgabe der Sitzung. |
| Client -> Server | `message` | Nutzereingabe senden (Feld `content`, max. 10 MiB; optional `attachments`) |
| Client -> Server | `command` | Sitzungsbefehl ausführen (Feld `command`, Name ohne führendes `/`; optionales Array `args`) |
| Server -> Client | `ack` | Empfangsbestätigung, wenn eine geparste, geprüfte Client-Eingabe gelesen wurde (`message_type`, optional `request_id`, optional `session_id`, `status = "received"`; Sitzungs-Acks kündigen auch `capabilities` an und, sobald gebunden, `stream` und dessen `stream_seq`, plus `resumed`, wenn Fortsetzen verlangt wurde). Fehlerhafte Eingabe liefert stattdessen `error`. |
| Server -> Client | `assistant` | Antworttext der KI (`content`) |
| Server -> Client | `thinking` | Extended Thinking (`content`, falls das Modell es unterstützt) |
| Server -> Client | `tool_use` | Aufgerufenes Tool (`tool`, `tool_id`, `server`, `params`) |
| Server -> Client | `tool_result` | Ergebnis der Tool-Ausführung (`tool`, `tool_id`, `server`, `content`, `success`) |
| Server -> Client | `cost` | Kumulierter Verbrauch und Kosten der Sitzung; beendet den Zug einer Nachricht (auch einen gescheiterten oder abgebrochenen) und jeden Zug, den die Sitzung von selbst startet |
| Server -> Client | `status` | Freier Statustext in `message` (z. B. Willkommensgruß, `Session created: <id>` / `Session resumed: <id>`, Befehlshinweise, `Session ended`, `Conversation compressed`). Status zum Abschluss eines Befehls tragen `data`; Nachrichtenzüge enden mit `cost`. Optional mit `session_id`. |
| Server -> Client | `error` | Fehlertext in `message`, auf manchen Wegen mit `request_id`; nicht garantiert |
| Server -> Client | `mcp_notification` | Von einem MCP-Server weitergeleitete Meldung (`server`, `method`, `params`, optional `tool_id`) |
| Server -> Client | `skill` | Lebenszyklus-Ereignis eines Skills (`action` = activate/use/forget, `name`, optional `trigger`) |
| Server -> Client | `evolution` | Lebenszyklus-Ereignis belegten Verhaltens (`action`, `id`, `name`, `kind`, `state`, `scope`); definiert, wird derzeit aber nicht gesendet |
| Server -> Client | `injected` | Inbox-Eingabe, die ins Gespräch kommt (`source_kind` = schedule/monitor/background_job/tap_run/skill/skill_validator/inject/webhook/guardrail_hook/guardrail_validator, `source_label`, `content`); unmittelbar vor der KI-Antwort gesendet, damit die UI zeigt, was sie auslöste |

Jedes Frame einer Sitzung trägt außerdem `stream_seq` (1, 2, 3 … je Stream), ein neu verbundenes Dashboard kann also mit `resume` binden und nur das
Verpasste anzeigen.

Alle Felder stehen in der [WebSocket-Referenz](../integration/01-websocket-server.de.md).

## Siehe auch

- [Referenz des WebSocket-Servers](../integration/01-websocket-server.de.md)
- [Sitzungsbefehle](../reference/02-session-commands.de.md)
- [Ereignisgesteuerte Webhooks](02-event-driven-agent.de.md)
