# Plugins: die Agentenschleife mit einem eigenen Programm erweitern

Ein Plugin ist ein eigenes Programm, das an jedem festen Punkt der Agentenschleife ein Ereignis erhält und mit Effekten antwortet,
die Octomind anwendet. Die Punkte sind: eine Sitzung beginnt, der Nutzer sendet einen Prompt, Tools laufen gleich, ein Zug endet
und so weiter. Die Effekte sind: Text in den Modellkontext einfügen, eine Notiz für das Modell, einen Tool-Aufruf verweigern, ein
Ergebnis ersetzen, einen Zug fortsetzen und einige mehr. Ein Plugin ruft Octomind nie auf; es antwortet nur. Diese Seite ist für
Leute, die ein Plugin schreiben. Besydr, das Abschlussprüfungen, Pläne und Lehren
übernimmt (siehe [Besydr-Plugin](../usage/14-supervisor.de.md)), ist ein Plugin und das einzige, das eine neue Konfiguration
aufführt.

Die Typen des Übertragungsprotokolls stehen in `src/plugins/protocol.rs`. Jeder Feldname auf dieser Seite stammt aus dieser Datei.

## Wie es funktioniert

Octomind führt die Agentenschleife aus: es nimmt den Prompt des Nutzers, fragt das Modell, führt die vom Modell aufgerufenen Tools aus
und wiederholt das, bis das Modell ohne Tool-Aufruf antwortet. Ein Teil von Octomind, der Plugin-Host, sitzt neben dieser Schleife. An
festen Punkten sagt die Schleife dem Host, was gerade passiert ist. Der Host schickt das als Ereignis an jedes Plugin, wartet auf die
Antwort und gibt die Effekte an die Schleife. Das Plugin antwortet nur; es startet nie selbst eine Anfrage.

```mermaid
flowchart LR
    subgraph octomind["Octomind process"]
        agent["Agent loop<br/>(prompt, model request, tool calls)"]
        host["Plugin host<br/>(sends events, applies answers)"]
        agent -->|"what just happened"| host
        host -->|"notes, refusals, replaced results"| agent
    end
    host -->|"starts the program, then sends<br/>one request per line: the event"| plugin["Plugin program<br/>(type stdio)"]
    plugin -->|"one response per line: the effects"| host
    host -->|"starts the program, then sends<br/>the same lines"| bridge["besydr connect<br/>(type stdio, only passes lines on)"]
    bridge -->|"starts the server when nobody listens,<br/>then copies lines both ways<br/>over a local socket"| server["Shared Besydr server<br/>(serves several Octomind processes)"]
```

Was das Diagramm zeigt:

- Octomind startet ein `stdio`-Plugin als Kindprozess und spricht mit ihm über Standardein- und -ausgabe, ein JSON-Objekt je Zeile.
  Octomind sendet Anfragen, das Plugin Antworten.
- Der Eintrag einer neuen Konfiguration, `besydr connect`, ist ein solcher Kindprozess. Er liest das Protokoll nicht. Er verbindet sich
  über einen lokalen Socket mit dem gemeinsamen Besydr-Server, startet ihn, wenn niemand lauscht, und kopiert Zeilen zwischen Octomind
  und Server in beide Richtungen. Der Server läuft weiter, nachdem dieser Octomind-Prozess endet, und bedient auch andere.
- Ein `socket`-Plugin wird über einen lokalen Socket erreicht und von Octomind nur gestartet, wenn dort nichts antwortet. Ein
  `http`-Plugin bekommt jede Nachricht als POST an eine URL. Beide sind im Diagramm weggelassen. Siehe [Verbindungsarten](#verbindungsarten).
- Bei mehreren Plugins fragt der Host sie nacheinander, in der Reihenfolge der `plugins`-Liste.

Das nächste Diagramm folgt einem Zug vom Prompt des Nutzers zur Endantwort. Jeder Pfeil zum Plugin ist ein Ereignis, jeder gepunktete
Pfeil zurück seine Antwort mit Effekten. Der Text jeder Antwort nennt Beispiele; die vollständige Liste je Ereignis steht unter
[Ereignisse](#ereignisse).

```mermaid
sequenceDiagram
    actor User
    participant Agent as Agent loop
    participant Host as Plugin host
    participant Plugin as Plugin program

    Note over Agent,Plugin: Session start
    Host->>Plugin: initialize: which events do you want?
    Plugin-->>Host: the events, time limits and options it wants
    Agent->>Host: The system prompt is final
    Host->>Plugin: session.start
    Plugin-->>Host: effects, for example a notice

    Note over User,Plugin: One turn
    User->>Agent: Sends a prompt
    Agent->>Host: The prompt is about to be added to the history
    Host->>Plugin: prompt.submit
    Plugin-->>Host: effects: replace_prompt, block, context, note
    loop Until the model answers without a tool call
        Agent->>Host: A model request is about to start
        Host->>Plugin: request.before
        Plugin-->>Host: effects: context, note
        Agent->>Agent: The model answers and asks for tools
        Agent->>Host: The tool calls are about to run
        Host->>Plugin: tool.before
        Plugin-->>Host: effects: deny, lift
        Agent->>Agent: The allowed tools run
        Agent->>Host: The results are ready, the model has not seen them
        Host->>Plugin: tool.after
        Plugin-->>Host: effects: replace, result_note, stop
    end
    Agent->>Host: The model answered without a tool call
    Host->>Plugin: turn.end
    Plugin-->>Host: effects: continue, verified
    opt The plugin answered with continue
        Note over Agent: Its text becomes the next input and the loop runs again
    end
    Agent->>User: Shows the final answer
```

Der letzte Durchgang der Schleife hat keinen Tool-Aufruf, also weder `tool.before` noch `tool.after`. Nach einem `continue` wird
`turn.end` erneut gesendet, wenn der Agent wieder stoppt. Nicht im Diagramm sind die Ereignisse `compact.before`, `compact.after`,
`subagent.start`, `subagent.end`, `command`, `status`, `judge` und, beim Sitzungsende, `session.end`.

## Ein Plugin deklarieren

Ein Plugin ist ein Eintrag in der `plugins`-Liste der `config.toml`. Octomind lehnt einen Eintrag mit unbekanntem Feld ab.

```toml
[[plugins]]
name = "my-plugin"
type = "stdio"
command = "my-plugin"
args = []
```

| Feld | Typ | Standard | Bedeutung |
|-------|------|---------|---------|
| `name` | string | erforderlich | Eindeutiger Name, in Hinweisen und Logs gezeigt. Er ist auch der Name des Installationsverzeichnisses des Plugins. |
| `type` | string | erforderlich | `stdio`, `socket` oder `http`. |
| `command` | string | keiner | Zu startendes Programm. Für `stdio` erforderlich. Bei `socket` nur gestartet, wenn unter `path` nichts antwortet. |
| `args` | list of strings | `[]` | Argumente von `command`. |
| `path` | string | keiner | Unix-Socket-Pfad. Für `socket` erforderlich. |
| `url` | string | keine | Endpunkt. Für `http` erforderlich; muss mit `http://` oder `https://` beginnen. |
| `headers` | table | `{}` | Zusätzliche Anfrage-Header für `http`. Werte dürfen `{{ENV:KEY}}` enthalten. |
| `enabled` | bool | `true` | `false` behält den Eintrag in der Datei und startet ihn nicht. |
| `roles` | list of strings | `[]` | Rollen, für die das Plugin gilt. Leer heißt alle. Ein Eintrag passt exakt zum Tag des laufenden Agenten oder nennt seinen Namensraum, `developer` deckt also auch `developer:acme` ab. |
| `timeout_seconds` | integer | keiner | Sekunden, 1 bis 3600. Es ist die Zeit für `initialize` und das Maximum für jedes andere Ereignis. Siehe [Zeitgrenzen](#zeitgrenzen). |
| `install_manifest` | string | keiner | `https://`-URL eines signierten Releases. Siehe [Download beim ersten Einsatz](#download-beim-ersten-einsatz). |
| `install_key` | string | keiner | Base64 des 32-Byte-Ed25519-Public-Keys, mit dem das Release signiert sein muss. Mit `install_manifest` erforderlich und nur zusammen damit gültig. |

`{{ENV:KEY}}` in `command`, `args` und Header-Werten wird durch die Umgebungsvariable ersetzt. Ist eine nicht gesetzt oder leer, startet
das Plugin nicht, und der Nutzer sieht einen Hinweis.

### Verbindungsarten

Alle drei tragen JSON-RPC-2.0-Nachrichten. Die Methode einer Anfrage ist der Ereignisname, `params` ist das Ereignis, und `result` der
Antwort ist die Antwort.

| Typ | Wie Octomind verbindet | Rahmung |
|------|----------------------|---------|
| `stdio` | Startet `command` mit `args` und spricht über Standardein- und -ausgabe. Die Standardfehlerausgabe geht ins Debug-Log. | Ein JSON-Objekt je Zeile, in beide Richtungen. |
| `socket` | Verbindet sich mit dem Unix-Socket unter `path`. Antwortet nichts und ist `command` gesetzt, startet es das Programm abgekoppelt und versucht 5 Sekunden lang erneut. Unter Windows nicht unterstützt. | Ein JSON-Objekt je Zeile, in beide Richtungen. |
| `http` | Sendet jede Nachricht als POST an `url`. | Ein JSON-Objekt je Anfragekörper. Der Antwortkörper ist eine JSON-RPC-Antwort. Ein Status außerhalb 2xx zählt als Fehlschlag. |

Details, die beim Schreiben des Programms zählen:

- Über `stdio` und `socket` trägt eine Anfrage eine `id`, und das Plugin antwortet mit derselben `id`. Eine Nachricht ohne `id` ist eine
  Benachrichtigung: nicht beantworten. Eine Zeile auf der Standardausgabe, die weder JSON-RPC-Antwort noch `progress`-Benachrichtigung
  ist, wird ignoriert, eine verirrte Logzeile schadet also nicht.
- Eine Antwort trägt `result` oder `error` (`code` und `message`). Ein `error` zählt als gescheitertes Ereignis.
- Octomind hält je Plugin eine Verbindung für den ganzen Prozess. Alle Sitzungen teilen sie, und Anfragen werden über `id` unterschieden,
  ein Plugin kann also gleichzeitig Anfragen zweier Sitzungen erhalten.
- Ein `stdio`-Programm läuft in eigener Prozessgruppe, Ctrl+C im Terminal erreicht es also nicht. Octomind beendet es, wenn Octomind endet.
  Ein von Octomind gestartetes `socket`-Programm ist abgekoppelt und kann andere Octomind-Prozesse bedienen.
- Über `http` ist eine Benachrichtigung ein POST, dessen Antwortkörper ignoriert wird; sie bekommt 10 Sekunden.

### Der Eintrag einer neuen Konfiguration

Eine neue Konfiguration führt Besydr als `stdio`-Eintrag mit `command = "besydr"` und `args = ["connect"]`, dazu `install_manifest` und
`install_key` für den Download beim ersten Einsatz. Eine Verbindungsart namens `connect` gibt es nicht: `besydr connect` ist ein Programm,
das Octomind wie jedes andere `stdio`-Plugin startet. Siehe [Wie es funktioniert](#wie-es-funktioniert).

### Download beim ersten Einsatz

Ist `command` nicht installiert, kann Octomind es herunterladen. Das braucht `install_manifest` und `install_key`, funktioniert nur bei
`stdio` und `socket` und passiert beim ersten Verbinden. Bei `socket` nur, wenn unter `path` nichts antwortet. Der Download braucht `command`
als reinen Programmnamen: ein `command` mit Pfadtrenner wird wie angegeben genutzt und nie heruntergeladen. Octomind sucht das Programm in
dieser Reihenfolge: `command` selbst, wenn es einen Pfadtrenner enthält, dann `PATH`, dann `plugins/<name>/` im Octomind-Datenverzeichnis, dann
den Download. Ein installiertes Programm wird nie durch ein neueres Release ersetzt. Die Zeile, was installiert wurde, geht nur ins
Debug-Log.

Das Manifest ist eine JSON-Datei mit `version` und einer Tabelle `targets`. Jedes Target ist ein Build für einen Rechner, mit `url` eines
Archivs und seinem `sha256`:

```json
{"version": "0.1.0", "targets": {"aarch64-apple-darwin": {"url": "https://example.com/my-plugin-0.1.0-aarch64-apple-darwin.tar.gz", "sha256": "<64 hex digits>"}}}
```

Octomind wählt das Target des Rechners: `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`, `aarch64-apple-darwin`,
`x86_64-pc-windows-msvc` oder `aarch64-pc-windows-msvc`. Die Schritte der Reihe nach:

1. Das Manifest holen (höchstens 64 KiB) und seine abgetrennte Signatur von derselben URL plus `.sig`, Standard-Base64.
2. Die Signatur über die exakten Manifest-Bytes mit `install_key` prüfen. Passt sie nicht, wird nichts installiert.
3. Das Archiv über `https` holen (höchstens 200 MiB) und vor dem Öffnen seinen SHA-256 mit dem Manifest vergleichen.
4. Den einen Archiveintrag mit dem Namen von `command` entnehmen (`.tar.gz` auf Linux und macOS, `.zip` unter Windows). Ein Eintrag mit
   absolutem Pfad oder `..` lässt das ganze Archiv scheitern.
5. Das Programm nach `plugins/<name>/` und seine Version nach `plugins/<name>/version` schreiben.

Das Datenverzeichnis ist `OCTOMIND_DATA_DIR` oder `~/.local/share/octomind` auf macOS und Linux und `%LOCALAPPDATA%/octomind` unter
Windows. Eine Verbindung mit Download darf bis zu 300 Sekunden dauern. Jede Netzwerkanfrage des Downloads gibt nach 30 Sekunden ohne Daten
auf, und das entpackte Programm darf höchstens 1 GiB groß sein. Danach beginnt der Handshake mit eigener Zeitgrenze.

## Handshake

Zu Beginn jeder Sitzung sendet Octomind für jedes aktivierte Plugin, dessen Rollen passen, eine Anfrage mit der Methode `initialize`:

```json
{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
  "protocol": 1,
  "host": {"name": "octomind", "version": "1.0.0"},
  "events": {
    "session.start": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note"],
    "tool.before": ["context", "pin", "usage", "report", "read", "notice", "register", "history", "plan", "note", "deny", "lift"],
    "session.end": ["usage", "report", "notice"]
  }}}
```

`events` listet jedes Ereignis, das Octomind senden kann, jeweils mit den Effekten, die es dabei anwendet (das Beispiel ist auf drei
Einträge gekürzt). Ein Plugin kann daraus lernen, was der Host unterstützt. Das Plugin antwortet:

```json
{"jsonrpc": "2.0", "id": 1, "result": {
  "protocol": 1,
  "plugin": {"name": "failed-tools", "version": "0.1.0"},
  "subscribe": ["tool.after"],
  "timeouts": {"tool.after": 5}
}}
```

| Feld der Antwort | Typ | Bedeutung |
|---------------------|------|---------|
| `protocol` | integer | Erforderlich. Muss `1` sein, die Version, die Octomind spricht. Jede andere Zahl schaltet das Plugin für die Sitzung ab. |
| `plugin` | object | Erforderlich. `name` und `version`, beides Zeichenketten. |
| `subscribe` | list of strings | Erforderlich. Die gewünschten Ereignisse. Octomind sendet nie ein nicht aufgeführtes. Ein Name, der kein Ereignis ist, wird ignoriert. |
| `options` | object | Optional. Wie viele Daten das Plugin will. Siehe Tabelle unten. |
| `status_fields` | list | Optional. Felder, die das Plugin der Statuszeile des Agenten hinzufügt: `name`, `instruction` (an den Statuszeilen-Prompt angehängt), `default` (in der Vorlage gezeigt) und optional `example` (in der Beispielzeile, sonst `default`). Der geparste Wert kommt in `status.fields` unter `name` zurück. |
| `commands` | list | Optional. Slash-Befehle des Plugins: `name` (ohne Schrägstrich), `hint` und `description`. Sie kommen als Ereignis `command` an. |
| `timeouts` | table | Optional. Sekunden, die Octomind ohne Lebenszeichen auf eine Antwort wartet, je Ereignisname. Siehe [Zeitgrenzen](#zeitgrenzen). |

Felder der Anfrage: `protocol` (integer), `host` (`name` und `version`) und `events` (Ereignisname zu Liste der Effektnamen).

Ein Plugin, das `initialize` nicht rechtzeitig beantwortet, mit Fehler antwortet, eine andere Protokollzahl spricht oder eine unlesbare
Antwort sendet, ist für die Sitzung aus. Der Nutzer sieht einen Hinweis, `plugin 'name' is off for this session: reason`, und die nächste
Sitzung versucht es erneut.

Optionen, alle optional. Ohne Option sendet der Host den schlichten Standard.

| Option | Gilt für | Bedeutung |
|--------|-----------|---------|
| `min_output_tokens` | `tool.after` | Den Text eines Ergebnisses nur senden, wenn er mindestens so viele Token hat. Kleinere kommen trotzdem mit `result_hash`, `size_tokens` und `size_bytes`. Ein Ergebnis, das ein Plugin in dieser Runde schon ersetzt hat, wird dennoch gesendet. |
| `result_chars` | jedes Ereignis mit `messages` | Den Inhalt von Nachrichten der Rolle `tool` auf so viele Zeichen kürzen. |
| `returned_chars` | `tool.after` | `returned` für einen Aufruf senden, dessen Ergebnis der Agent nicht wie vom Tool geliefert sah, mit auf so viele Zeichen gekürztem Text. Ohne die Option wird `returned` nie gesendet. |
| `diff_chars` | `turn.end` | Je geänderter Datei `diff` oder `head`, auf so viele Zeichen gekürzt, und `tree_status` senden. Sonst sendet der Host je Datei nur `path` und `exists`. |
| `read_max_files` | `read` | Höchstzahl Dateien je Antwort. Höchstens 200. |
| `read_max_file_bytes` | `read` | Größte Datei, die der Host liest. Größere kommen mit `skipped: too_large`. Höchstens 65536. |

## Felder jedes Ereignisses

`params` jedes Ereignisses enthält diese Felder, dann die Nutzlast des Ereignisses.

| Feld | Typ | Bedeutung |
|-------|------|---------|
| `session_id` | string | Stabil über die ganze Sitzung, auch nach dem Fortsetzen. |
| `parent_session_id` | string, optional | Bei der Sitzung eines Subagents gesetzt. |
| `role` | string | Die Rolle der Sitzung. |
| `workdir` | string | Arbeitsverzeichnis der Sitzung. |
| `project` | string | Basisname der Repository-Wurzel oder außerhalb eines Repositorys des Arbeitsverzeichnisses. |
| `git_remote` | string, optional | URL des Remote `origin`, falls vorhanden. In der Adresse gespeicherte Anmeldedaten werden entfernt: Nutzer und Passwort bei `http(s)`, das Passwort bei anderen Schemata. |
| `model` | string, optional | Das Modell der Anfragen des Agenten als `provider:model`. Fehlt bei Ereignissen von Stellen ohne Chat-Sitzung, etwa `judge`, `subagent.start` und `subagent.end`. |
| `messages` | list | Seit dem letzten von diesem Plugin beantworteten Ereignis hinzugefügte Nachrichten. Mit `messages_reset` die ganze Liste. Leer bei `subagent.start`, `subagent.end` und `judge`, die von Stellen ohne Nachrichtenliste kommen; diese bewegen den Cursor nicht. |
| `messages_reset` | bool | Der Host hat seine Historie umgeschrieben (Komprimierung, Fortsetzen, Zurückrollen). `messages` ersetzt dann alles, was das Plugin zur Sitzung hält. |
| `status` | object, optional | Die Statuszeile der letzten Assistant-Nachricht: `state` (`exploring`, `progressing`, `blocked`, `need_input` oder `done`), `focus`, `next`, `carry` (Liste von Zeichenketten) und `fields` (Werte der vom Plugin registrierten Felder nach Name). |
| `rule_matches` | list | Von diesem Plugin registrierte Regeln, die seit dem letzten Ereignis griffen: `id` und `outcome` (`applied` oder `observed` im Modus `observe`). |
| `plan` | object, optional | Der Plan des Hosts, wenn einer offen ist: `title`, `tasks`, `current`, `touched_at` und `task_start_index`. Jede Aufgabe hat `title`, `done_when`, `done` und optional `valid_if` (`file_exists:<path>` oder `file_absent:<path>`) und `valid` (`false`, wenn `valid_if` nicht mehr gilt). |
| `plan_error` | string, optional | Der Host konnte den letzten `plan`-Effekt nicht anwenden. Das ist der Grund. |
| `tools` | list, optional | Die Tools der Sitzung. Bei `session.start` immer dabei; danach nur, wenn sich die Liste seit dem letzten beantworteten Ereignis geändert hat. Jedes Tool hat `name`, `server`, `description`, `parameters` (JSON-Schema) und optional `read_only`. |
| `active_skills` | list of strings | Namen der jetzt aktiven Skills. Gesendet, wenn nicht leer. |
| `files` | list | Texte der Dateien, die das Plugin mit `read` verlangt hat. Siehe [Dateilesen](#dateilesen). |
| `judged` | table | Wie viele Urteile dieses Plugins seit dem letzten Ereignis geändert haben, was der Host tat, nach `purpose`. Gesendet, wenn nicht leer. Siehe [judge](#judge). |

Eine Nachricht hat `role` (`system`, `user`, `assistant` oder `tool`), `content`, `timestamp` (Sekunden seit der Unix-Epoche) und `managed`.
`managed` ist wahr bei einer `user`-Nachricht, die der Host oder ein Plugin schrieb, nicht die Person. Eine solche Nachricht ist nie die
Anfrage des Nutzers. Eine Nachricht kann außerdem `id`, `name`, `tool_call_id` und bei Assistant-Nachrichten `tool_calls` und `thinking`
tragen.

Der Nachrichten-Cursor bewegt sich nur, wenn das Plugin antwortet. Ein gescheitertes oder abgelaufenes Ereignis lässt seine Nachrichten
für das nächste.

## Felder, die jede Antwort tragen darf

Die Antwort ist das `result` der Antwortnachricht. Jedes Feld ist optional, `{}` ist also gültig. Ein `null`-Ergebnis zählt auch als leer.
Der Name eines Feldes ist der Name seines Effekts. Welche Effekte ein Ereignis erlaubt, steht in den nächsten Abschnitten.

| Feld | Typ | Effekt |
|-------|------|--------|
| `context` | list of blocks | Benannte Kontextblöcke setzen oder löschen. |
| `pin` | list of blocks | Benannte angepinnte Blöcke setzen oder löschen. |
| `usage` | list | Was das Plugin seit seiner letzten Antwort für Modelle ausgegeben hat. |
| `report` | object | Die eigene Aufschlüsselung des Plugins, was es tat und ausgab. |
| `notice` | list of strings | Zeilen, die dem Nutzer gezeigt werden. |
| `register` | object | Regeln und Skill-Verzeichnisse. |
| `history` | bool | Die vollständige Nachrichtenliste anfordern. |
| `read` | list of strings | Dateien, die das Plugin lesen will. |
| `plan` | object | Den Plan des Hosts ändern. |
| `note` | list of strings | Text für das Modell. |
| `replace_prompt` | string | Nur `prompt.submit`. |
| `block` | string | Nur `prompt.submit`. |
| `deny` | list | Nur `tool.before`. |
| `lift` | list | Nur `tool.before`. |
| `replace` | list | Nur `tool.after`. |
| `result_note` | list of strings | Nur `tool.after`. |
| `stop` | string | Nur `tool.after`. |
| `continue` | string | Nur `turn.end`. |
| `verified` | bool | Nur `turn.end`. |
| `inherit` | any JSON | Nur `subagent.start`. |
| `output` | object | Nur `command`. |
| `rows` | list | Nur `status`. |
| `judgements` | table | Nur `judge`. |

## Ereignisse

Die Ereignisse stehen in der Reihenfolge, in der die Schleife sie erreicht. Jedes Ereignis, das keine Benachrichtigung ist, erlaubt die
Effekte `context`, `pin`, `usage`, `report`, `read`, `notice`, `register`, `history`, `plan` und `note`. Das sind die gemeinsamen Effekte. Es
gibt zwei Arten von Ausnahmen. `command` und `status` erlauben alle außer `note` und `plan`. `judge` und `session.end` laufen außerhalb
des Gesprächs und erlauben nur `usage`, `report` und `notice`. Eine Benachrichtigung erlaubt keine Effekte. Jeder Eintrag unten listet nur,
was er ergänzt.

Ereignisse gehen in der Reihenfolge der Konfiguration an die Plugins. Es wird jeweils ein Plugin gefragt. Manche Ereignisse enden nach dem
ersten Plugin, das auf eine bestimmte Weise antwortet; das steht je Ereignis.

### session.start

Eine Sitzung beginnt oder wird fortgesetzt, oder `/done` hat ihre Historie komprimiert und sie neu gestartet. Sie wird gesendet, sobald der
System-Prompt endgültig ist. Ein In-Prozess-Subagent bekommt sein eigenes `session.start`.

| Feld | Typ | Bedeutung |
|-------|------|---------|
| `source` | string | `startup`, `resume` oder `compact` nach `/done`. Das Protokoll nennt auch `clear` und `fork`; Octomind sendet sie nicht. |
| `system_prompt` | string | Der System-Prompt der Sitzung. |
| `interactive` | bool | Eine Person sitzt am Terminal. Falsch bei Einmal- und Server-Läufen. |
| `can_read_saved_output` | bool | Der Agent kann eine Datei lesen, in die der Host eine volle Tool-Ausgabe gespeichert hat. |
| `inherited` | any JSON, optional | Der Wert, den eine Elternsitzung mit `inherit` weitergereicht hat. |
| `capabilities` | list of strings | Für die Rolle der Sitzung verfügbare Fähigkeiten. Gesendet, wenn nicht leer. |
| `context_files` | list of strings | Absolute Pfade der schon im Modellkontext liegenden Anweisungsdateien, etwa `AGENTS.md`. Gesendet, wenn nicht leer. |

Zusätzliche Effekte: keine.

### prompt.submit

Der Nutzer hat einen Prompt gesendet, bevor das Modell ihn sieht.

| Feld | Typ | Bedeutung |
|-------|------|---------|
| `prompt` | string | Der Prompt. Jedes Plugin sieht ihn so, wie das vorige ihn hinterlassen hat. |
| `original` | string, optional | Der getippte Text, wenn eine eingebaute Regel ihn umgeschrieben hat. |
| `carried_summary` | string, optional | Die Zusammenfassung früherer Arbeit durch den Host, wenn eine Komprimierung eine hinterlassen hat. |
| `goal` | string, optional | Das Ziel, das diese Zusammenfassung festhält. |

Zusätzliche Effekte: `replace_prompt`, `block`. Das erste blockierende Plugin hat Vorrang, spätere werden nicht gefragt.

### request.before

Vor jeder Modellanfrage.

| Feld | Typ | Bedeutung |
|-------|------|---------|
| `phase` | string | `turn_start` (erste Anfrage eines Zuges), `follow_up` (nach einer Runde Tool-Aufrufe) oder `continuation` (nach einem Effekt `continue`). |
| `turn` | string | `user`, wenn der Zug zur letzten Aufgabe des Nutzers gehört, `system`, wenn der Host ihn startete (Hintergrundergebnis, Zeitplan, Hook). |
| `free_context_tokens` | integer, optional | Geschätzte freie Token im Kontextfenster. Octomind sendet es noch nicht. |
| `pending_async` | bool | Hintergrundarbeit dieser Sitzung läuft noch. |

Zusätzliche Effekte: keine. Ein `context`-Block in der Antwort gilt für die Modellanfrage, die dieses Ereignis ankündigt.

### tool.before

Bevor eine Runde Tool-Aufrufe läuft.

| Feld | Typ | Bedeutung |
|-------|------|---------|
| `calls` | list | Die Aufrufe der Runde. Jeder hat `id`, `tool`, `server`, `capability` (optional), `arguments`, `denied` (optional), `rules` und `script_call_id` (optional). |

`denied` ist gesetzt, wenn eine eingebaute Regel den Aufruf schon verweigert hat; das Plugin wird dazu nicht gefragt. `rules` listet die IDs
der von diesem Plugin registrierten Regeln, die den Aufruf verweigern würden.

Ein Aufruf eines `code`-Skripts wird für sich beurteilt, kurz bevor er läuft, mit `script_call_id` auf die ID des `code`-Aufrufs. Seine
`messages` sind das Gespräch, wie die Runde es vorfand. Notizen und eine Planänderung der Antwort werden am Rundenende angewandt.

Zusätzliche Effekte: `deny`, `lift`. Das erste Plugin mit `deny` hat Vorrang, spätere werden nicht gefragt. Ein `deny` oder `lift` mit einer
`call_id` außerhalb der Runde wird ignoriert. Ein `lift` zählt nur für Regeln, die dasselbe Plugin registriert hat.

### tool.after

Nach einer Runde Tool-Aufrufe, bevor das Modell die Ergebnisse sieht. Ohne `calls` und mit gesetztem `background` meldet es die Ausgabe
abgekoppelter Jobs, die zwischen den Runden eintraf.

| Feld | Typ | Bedeutung |
|-------|------|---------|
| `intent` | string, optional | Was der Assistent sagte oder dachte, als er die Aufrufe machte. |
| `calls` | list | Ein Eintrag je Aufruf: `id`, `tool`, `server`, `arguments`, `error`, `denied`, `result`, `result_hash`, `size_tokens`, `size_bytes`, `mutation`, `command`, `free_form`, `paths`, `replaceable`, `returned` und `script_calls`. Siehe unten. |
| `tree` | object, optional | `before` und `after`, Fingerabdrücke des Arbeitsbaums um die Runde. Beide sind leer, wenn der Host den Baum nicht messen kann. |
| `subagents` | object, optional | In dieser Runde beendete Subagent-Läufe: `finished` und `verified`. |
| `background` | list | Seit dem letzten Ereignis eingetroffene Ausgabe abgekoppelter Jobs: `call_id`, `label` und `output`. |
| `stopping` | string, optional | Der Host beendet den Zug nach dieser Runde, mit diesem Grund. |
| `context_files` | list of strings | Absolute Pfade von Anweisungsdateien, die der Host in dieser Runde in den Modellkontext gelegt hat. Gesendet, wenn nicht leer. |

Felder eines Aufrufs:

| Feld | Bedeutung |
|-------|---------|
| `error` | Der Aufruf ist gescheitert. |
| `denied` | Eine Regel hat den Aufruf verweigert, `result` ist also der Grund, keine Tool-Ausgabe. |
| `result` | Text des Ergebnisses nach der Größengrenze des Hosts. Fehlt, wenn das Ergebnis unter `min_output_tokens` liegt. Ein Ergebnis, das kein reiner Text ist, kommt in Textform mit `replaceable` false. |
| `result_hash` | Hash des vollen Ergebnistexts, gleich bei gleichem Text. |
| `size_tokens`, `size_bytes` | Geschätzte Token und Länge in Byte des Ergebnistexts. |
| `mutation` | Der Aufruf ändert Zustand, nach der Tool-Einordnung des Hosts. |
| `command` | Der Befehl, den der Aufruf ausführte, falls einen. |
| `free_form` | Das Tool führt eine freie Befehlszeile aus, etwa eine Shell. |
| `paths` | In den Argumenten genannte Pfade, absolut gemacht. |
| `replaceable` | Der Host kann das Ergebnis ersetzen und das Original lesbar halten. |
| `returned` | `{error, text}`: was das Tool lieferte, wenn der Agent etwas anderes sieht. Der Host ersetzt ein Ergebnis, das ein früheres wiederholt, durch eine kurze als Fehler markierte Notiz und kürzt große Ergebnisse; `returned` enthält dann das eigene Fehler-Flag des Tools und den Anfang seines Texts. Nur an Plugins mit `returned_chars` gesendet und nur, wenn `error` oder der Textanfang von `result` abweicht. |
| `script_calls` | Bei einem `code`-Aufruf: jeder Tool-Aufruf seines Skripts in Aufrufreihenfolge, je ein Eintrag mit denselben Feldern. `result` des `code`-Aufrufs ist das, was das Skript ausgab, der einzige Text, den der Agent sah. Skript-Aufrufe sind nie `replaceable`: ihre Ergebnisse las das Skript, nicht der Agent. |

Zusätzliche Effekte: `replace`, `stop`, `result_note`. Jedes Plugin sieht die von früheren ersetzten Ergebnisse. Für einen Aufruf ersetzt
der Text eines späteren Plugins den eines früheren. Das erste Plugin mit `stop` hat Vorrang, spätere werden nicht gefragt.

### turn.end

Der Agent hat ohne weitere Tool-Aufrufe gestoppt.

| Feld | Typ | Bedeutung |
|-------|------|---------|
| `turn` | string | `user` oder `system`, wie in `request.before`. |
| `answers` | list of strings | Die Endtexte dieses Zuges, die ältesten zuerst. Nach einem Effekt `continue` sind es mehrere. |
| `pending_async` | bool | Hintergrundarbeit setzt diesen Zug später fort, er ist also nicht vorbei. |
| `changes` | list | Von den Tool-Aufrufen des Zuges geänderte Dateien mit dem jetzigen Stand auf der Disk: `path`, `exists` und bei gesetztem `diff_chars` `diff` (gegen den letzten Commit; fehlt außerhalb eines Git-Arbeitsbaums und bei unveränderter Datei), `head` (erste Zeilen, wenn es kein Diff gibt) und `truncated` (der Host hat an seiner Grenze gekürzt). |
| `tree_status` | list of strings | Zeilen von `git status --porcelain`, vom Host begrenzt. Nur mit `diff_chars` gesendet. |
| `tree` | string, optional | Fingerabdruck des Arbeitsbaums jetzt. |
| `requests` | integer | Modellanfragen seit Zugbeginn. |
| `stopped` | string, optional | Warum der Host den Zug selbst beendet hat, zum Beispiel `loop`. |
| `background` | list | Ausgabe abgekoppelter Jobs, wie in `tool.after`. |

Zusätzliche Effekte: `continue`, `verified`. Das erste Plugin mit `continue` hat Vorrang, spätere werden nicht gefragt. `verified` wird nur
weitergegeben, wenn jedes Plugin, das es sendete, `true` sagte.

Ein `continue` fügt seinen Text als Nachricht ein, die der Host schrieb, nicht der Nutzer, und startet eine weitere Modellanfrage mit der
Phase `continuation`. Stoppt der Agent wieder, wird `turn.end` erneut gesendet. Octomind folgt höchstens 5 Fortsetzungen je Nutzerzug und
ignoriert weitere. Eine mit `turn.end` gesendete `note` wird sofort in die Historie geschrieben.

### compact.before

Bevor die Komprimierung ältere Nachrichten aus der Historie entfernt.

| Feld | Typ | Bedeutung |
|-------|------|---------|
| `forced` | bool | Der Nutzer hat sie verlangt, zum Beispiel mit `/done`. |

Zusätzliche Effekte: keine.

### compact.after

Eine Benachrichtigung nach einer Komprimierung. Das nächste Ereignis trägt die neue Historie mit `messages_reset`.

| Feld | Typ | Bedeutung |
|-------|------|---------|
| `carried_summary` | string, optional | Die Zusammenfassung der komprimierten Arbeit durch den Host. |
| `goal` | string, optional | Das Ziel, das diese Zusammenfassung festhält. |

Keine Antwort, keine Effekte.

### subagent.start

Ein Subagent startet gleich.

| Feld | Typ | Bedeutung |
|-------|------|---------|
| `child_session_id` | string, optional | Fehlt, wenn die ID des Kindes vor dem Start nicht bekannt ist. |
| `prompt` | string | Die Aufgabe an den Subagent. |
| `system_prompt` | string, optional | Der System-Prompt des Subagents. |

Zusätzliche Effekte: `inherit`. Der Wert geht als `inherited` an das eigene `session.start` des Plugins im Subagent. Eine mit diesem Ereignis
gesendete `note` wird verworfen, weil der Subagent noch keine Sitzung hat.

### subagent.end

Eine Benachrichtigung, dass ein Subagent fertig ist. Nutzlast: `child_session_id` (string, optional). Keine Antwort, keine Effekte.

### command

Der Nutzer hat einen Slash-Befehl ausgeführt, den das Plugin in `commands` deklariert hat. Nur das Plugin, dem der Befehl gehört, wird gefragt.

| Feld | Typ | Bedeutung |
|-------|------|---------|
| `name` | string | Der Befehl ohne Schrägstrich. |
| `arguments` | string | Alles, was der Nutzer nach dem Namen getippt hat. |

Zusätzliche Effekte: `output`.

#### Die Ansicht einer Befehlsantwort

`output` darf eine `view` tragen: die nach Bedeutung beschriebene Antwort, die Octomind im eigenen Stil zeichnet, als betitelten Block von
Zeilen mit Schlusszeile. Das Plugin sagt, was jedes Textstück ist, und der Host wählt Layout und Farben. `text` bleibt dieselbe Antwort in
Klartext für einen Host oder Client, der keine Ansicht zeichnet. Eine Ansicht jedes Plugins wird gezeichnet; ohne sie zeigt das Terminal
`text` in einem Rahmen mit dem Namen des Plugins.

| Feld von `view` | Typ | Bedeutung |
|-------|------|---------|
| `title` | string | In der Kopf- und Schlusszeile. Ohne Angabe der getippte Befehl. |
| `subtitle` | string | Nach dem Titel in der Kopfzeile. |
| `rows` | list of rows | Der Rumpf des Blocks in Reihenfolge. |
| `status` | `ok` or `error` | Wie die Schlusszeile gezeichnet wird. Ohne Angabe `ok`. |
| `summary` | string | Nach dem Titel in der Schlusszeile. Mit `error` sagt es, was scheiterte. |

| Feld einer Zeile | Typ | Bedeutung |
|-------|------|---------|
| `kind` | string | Wo die Zeile im Block sitzt. Siehe unten. |
| `key` | string | Nur `pair`: das Label, nach dem der Wert ausgerichtet wird. |
| `spans` | list of spans | Der Text der Zeile in Stücken mit je eigenem Ton. |

| Feld eines Spans | Typ | Bedeutung |
|-------|------|---------|
| `text` | string | Das Textstück. |
| `tone` | string | Was der Text bedeutet. Ohne Angabe `plain`. |

Zeilenarten:

| `kind` | Bedeutung |
|------|---------|
| `section` | Eine Überschrift am Blockrand, zu der die Zeilen darunter gehören. |
| `pair` | Ein Label mit Wert, unter einem Abschnitt eingerückt. Die Labels einer Ansicht teilen eine Spalte. |
| `line` | Eine Zeile am Blockrand: Notiz, Hinweis, Meldung bei Leerstand. |
| `blank` | Eine Leerzeile. |
| `text` | Eine unter einem Abschnitt eingerückte Zeile. |

Töne:

| `tone` | Bedeutung |
|------|---------|
| `plain` | Keine besondere Bedeutung. |
| `muted` | Nebendetail: Metadaten, Hinweise. |
| `strong` | Der Hauptinhalt einer Zeile. |
| `accent` | Ein Name oder Zustand zur Unterscheidung von den Nachbarn. |
| `good` | Erfolg oder abgeschlossener Zustand. |
| `warn` | Ansehen nötig: leeres Ergebnis, Warnung, offener Zustand. |
| `highlight` | Der wichtigste Eintrag seiner Art. |

Ein dem Host unbekanntes `kind` wird als `text` gezeichnet, ein unbekannter `tone` als `plain`. So kann ein neueres Plugin Arten und Töne
senden, die ein älteres Octomind nicht zeichnet.

### status

`/info` oder ein verbundener Client fragt nach dem Zustand des Plugins. Die Nutzlast ist leer.

Zusätzliche Effekte: `rows`. Die Zeilen jedes Plugins, das welche schickte, werden gezeigt.

### judge

Octomind entscheidet einiges nach fester Regel und bittet seine Plugins um ein Urteil, das das Ergebnis ändern kann. Ein Plugin ohne Urteil
antwortet ohne, und das Regelergebnis bleibt. Das erste Plugin mit Urteilen hat Vorrang, spätere werden nicht gefragt.

| Feld | Typ | Bedeutung |
|-------|------|---------|
| `purpose` | string | Was der Host mit der Antwort entscheidet. Siehe Tabelle unten. |
| `subject` | any JSON | Worum es in den Fragen geht. |
| `questions` | table | Fragen zum Gegenstand nach ID. Eine Frage ist `{type: "yes_no", text}` oder `{type: "choice", text, options}`, wobei `options` den Namen jeder Option auf ihre Bedeutung abbildet. |
| `items` | object, optional | Teile des Gegenstands, die dieselbe Ja-Nein-Frage bekommen: `key`, `question` und `items`, eine Liste von `{id, data}`. Das Plugin entscheidet, wie viele Teile ein Modellaufruf liest. Es zeigt dem Modell `subject` mit den `data` dieser Teile als Liste unter `key` und stellt `question` einmal je Teil, mit `{slot}` ersetzt durch die Position in der Liste und `{id}` durch die ID. |

| `purpose` | Gesendet, wenn | Was die Antwort ändert |
|-----------|-----------|-------------------------|
| `skills` | Eine Nutzernachricht passte per Regel zu keinem Skill. Eine Auswahl unter den inaktiven Skills und `none`. | Der gewählte Skill wird aktiviert, wenn seine Wahrscheinlichkeit mindestens 0,6 ist. |
| `capabilities` | Eine Nutzernachricht, nachdem die Fähigkeiten nach Textähnlichkeit geordnet wurden. Eine Auswahl unter den 5 besten und `none`. | Eine per Ähnlichkeit gewählte Fähigkeit fällt weg, wenn die Auswahl ihr weniger als 0,05 gibt. Ohne gewählte wird die ausgewählte ab 0,6 aktiviert. |
| `compression` | Octomind will gleich die Historie komprimieren. Wird einmal je Komprimierung gefragt. `items` enthält die Tool-Ergebnisse, die zusammengefasst würden. | Ein Ergebnis, dessen Wahrscheinlichkeit, noch gebraucht zu werden, unter 0,5 liegt, wird nicht mit zusammengefasst und bleibt im Archiv lesbar. |

Das automatische Tap-Routing nutzt einen eigenen Scorer und sendet kein `judge`-Ereignis.

Zusätzliche Effekte: `judgements`, eine Tabelle von Fragen-ID und bei `items` von Item-ID auf die Antwort: `{type: "yes_no", yes}` mit der
Wahrscheinlichkeit für Ja oder `{type: "choice", choice, probabilities}` mit der wahrscheinlichsten Option und der Wahrscheinlichkeit jeder
Option. Eine nicht beantwortbare Frage wird weggelassen. Eine Auswahl außerhalb der Optionen wird ignoriert. Ändert ein Urteil, was Octomind
tut, erfährt das Plugin es in `judged` mit seinem nächsten Ereignis.

### session.end

Die Sitzung endet. Octomind wartet höchstens 5 Sekunden auf die Antwort, was immer das Plugin deklariert hat, damit das Beenden nie
aufgehalten wird; längere Arbeit gehört in den Hintergrund.

| Feld | Typ | Bedeutung |
|-------|------|---------|
| `reason` | string | `exit` (die Sitzung endet oder ein In-Prozess-Subagent wird fertig) oder `switch` (der Nutzer wechselte zu einer anderen Sitzung). Das Protokoll nennt auch `clear` und `error`; Octomind sendet sie nicht. |

Erlaubte Effekte: nur `usage`, `report` und `notice`. Sie werden gezeigt und vor dem Schließen mit der Sitzung gespeichert.

### Andere Nachrichten

Drei Methoden sind keine Ereignisse. `session.history` ist eine Benachrichtigung mit der vollen Nachrichtenliste, einmal gesendet, nachdem eine
Antwort sie mit `history` verlangt hat. Sie trägt die gemeinsamen Felder, `messages_reset` true und keine Nutzlast. `cancel` ist eine
Benachrichtigung mit `params` `{"id": <n>}`. Sie sagt dem Plugin, dass Octomind nicht mehr auf die Antwort zur Anfrage `n` wartet, weil die Zeit
abgelaufen ist oder der Nutzer Ctrl+C gedrückt hat. Das Plugin stoppt die Arbeit und behält keinen Zustand, den die Antwort festgeschrieben
hätte. Über `http` gibt es keine Verbindung dafür, `cancel` geht also als einzelner POST raus, nach Möglichkeit und ohne Garantie.

`progress` geht in die andere Richtung: eine Benachrichtigung des Plugins mit `params` `{"id": <n>}`, während es noch an Anfrage `n` arbeitet.
Siehe [Zeitgrenzen](#zeitgrenzen). Über `http` gibt es dafür keinen Kanal.

## Effekte

Ein vom Ereignis nicht erlaubter Effekt wird ignoriert. Octomind schreibt eine Zeile ins Debug-Log und sonst nichts; der Nutzer sieht keinen
Hinweis, und der Rest der Antwort zählt weiter.

Kein Effekt ändert oder entfernt eine Nachricht, die schon eine Modellanfrage trug: Effekte fügen nur Nachrichten hinzu. Jede Anfrage
erweitert also die vorige, Anbieter mit Caching nach Prompt-Präfix nutzen ihren Cache bei jedem Aufruf wieder.

| Effekt | Wert | Was Octomind tut |
|--------|-------|--------------------|
| `context` | list of `{name, text}` | Behält den Block nach `name` und schreibt seinen Text kurz vor der nächsten Modellanfrage als vom System verwaltete Nachricht namens `plugin_context:<plugin>:<name>` in die Historie. Der Text wird erst wieder geschrieben, wenn er sich ändert oder eine Komprimierung die frühere Kopie entfernt hat. Ein Block mit gleichem `name` wird ersetzt. Ohne `text` wird der Block entfernt und nichts in die Historie geschrieben; schon geschriebene Kopien bleiben. |
| `pin` | list of `{name, text, items, standing}` | Hält Text durch jede Komprimierung und rezitiert ihn nahe am Kontextende. Ein Block mit `standing: true` wird nicht rezitiert: octomind sendet ihn als eigene Nachricht, wenn er sich ändert und nachdem eine Komprimierung ihn entfernt hat, und wiederholt ihn nie nach Volumen. `items` sind Zeilen, die der Host beim Komprimieren als einzelne Einträge behält. Ein Eintrag ist eine Zeichenkette oder `{text, label, from_request}`: die komprimierte Zusammenfassung listet ihn als `label: text` (ohne Label `constraint: text`), und mit `from_request` nennt es die Nutzernachricht als Quelle, wenn sie den Text enthält. Ohne `text` wird der Block entfernt. Angepinnte Blöcke eines Plugins werden in der Reihenfolge des ersten Setzens aneinandergehängt. Pins werden mit der Sitzung gespeichert. |
| `usage` | list of `{label, calls, input_tokens, output_tokens, reasoning_tokens, cost, wall_ms, blocking}` | Bucht die Ausgaben unter dem Plugin in die Sitzungskosten. `label` steht in `/info`, `cost` in US-Dollar und nie negativ, `wall_ms` in Millisekunden, `blocking` sagt, dass der Agent auf die Aufrufe gewartet hat. |
| `report` | `{mechanics, totals}` | Speichert die Buchhaltung des Plugins für die Sitzung als Daten für die maschinenlesbare Kostenausgabe. Ein neuer Report ersetzt den vorigen. `mechanics` bildet Namen auf beliebiges JSON ab; `totals` enthält `chat_calls`, `decision_calls`, `wall_blocking_ms`, `wall_background_ms` (weglassen, wenn nicht bestimmbar), `api_ms`, `input_tokens`, `output_tokens`, `reasoning_tokens` und `cost`. |
| `notice` | list of strings | Zeigt jeden Eintrag als gedimmten Hinweis. Ein Eintrag darf mehrere Zeilen haben. |
| `register` | `{rules, skill_dirs}` | `rules` ist ein TOML-Text im Format von `.agents/guardrails.toml`; jede Regel hat eine `id` und einen `mode`, `apply` oder `observe` (ein Treffer wird erfasst, nichts passiert). `skill_dirs` ist eine Liste von `{id, path, mode}`. Erneutes `register` ersetzt das zuvor Registrierte. |
| `history` | `true` | Sendet die volle Nachrichtenliste einmal als Benachrichtigung `session.history`. Für ein Plugin, das seinen Zustand verloren hat. |
| `read` | list of paths or globs | Liest die Dateien für das nächste Ereignis. Siehe [Dateilesen](#dateilesen). |
| `plan` | `{action, ...}` | Ändert den Plan des Hosts. `start` nimmt `title` und `tasks`; `advance` nimmt `summary`; `revise` nimmt `reason` und `tasks`; `finish` nimmt `summary`. Eine Aufgabe ist `{title, done_when}`. Senden mehrere Plugins in einem Ereignis eine Planänderung, hat die erste Vorrang, der Rest wird ignoriert. Kann der Host die Änderung nicht anwenden, erfährt das Plugin den Grund in `plan_error` mit dem nächsten Ereignis. |
| `note` | list of strings | Reiht jeden Eintrag als vom System verwaltetes Feedback für das Modell ein und schreibt ihn kurz vor der nächsten Modellanfrage in die Historie. In einer mit `plan` gesendeten Notiz wird `{plan_checklist}` zur Checkliste des Hosts nach der Änderung. |
| `result_note` | list of strings | Wie `note`, aber direkt nach den Ergebnissen der Runde geschrieben, bevor der Host Historie komprimiert oder eigene Erinnerungen ergänzt. Für Feedback, das zu diesen Ergebnissen gehört. |
| `replace_prompt` | string | Ersetzt den Text des Nutzerprompts. |
| `block` | string | Stoppt den Prompt und zeigt dem Nutzer diese Nachricht. Die Sitzung läuft weiter. |
| `deny` | list of `{call_id, reason}` | Führt den Aufruf nicht aus. Das Modell bekommt `reason` als Ergebnis des Aufrufs. |
| `lift` | list of `{call_id, rules}` | Lässt den Aufruf an den genannten Regeln vorbei, wenn dieses Plugin sie registriert hat. IDs von Regeln anderer Plugins werden verworfen. |
| `replace` | list of `{call_id, text, keep_original}` | Ersetzt den Text eines Ergebnisses. `call_id` ist ein Aufruf dieser Runde oder die `call_id` einer Hintergrundausgabe. In `text` wird `{original_path}` zum Pfad der Datei, in die der Host das Original gespeichert hat. Mit `keep_original` speichert der Host das Original dort, wo der Agent es lesen kann; geht das nicht, lässt er das Ergebnis, wie es ist. |
| `stop` | string | Beendet den Zug mit diesem Hinweis und sendet keine weitere Anfrage. |
| `continue` | string | Lässt den Zug mit diesem Text als nächster Eingabe weiterlaufen. |
| `verified` | bool | Das Plugin hat die Arbeit des Zuges geprüft und für vollständig befunden. Der Host reicht es als Urteil des Subagents an eine Elternsitzung weiter. |
| `inherit` | any JSON | Ein Wert für das `session.start` des Subagents. |
| `output` | `{text, data, view}` | Das Ergebnis eines Befehls. `text` wird dem Nutzer gezeigt; `data` ist ein strukturiertes Ergebnis für Clients, die selbst rendern; `view` beschreibt die Antwort, sodass Octomind sie im eigenen Stil zeichnet. Siehe [Die Ansicht einer Befehlsantwort](#die-ansicht-einer-befehlsantwort). |
| `rows` | list of `{label, value}` | Paare aus Label und Wert für `/info`. |
| `judgements` | table of id to `{type, ...}` | Die Antworten auf ein `judge`-Ereignis. Siehe [judge](#judge). |

## Dateilesen

Ein Plugin, das Projektdateien sehen will, sendet `read` mit Pfaden oder Globs relativ zum Arbeitsverzeichnis. Der Host liest sie nach der
Antwort und sendet die Texte mit dem nächsten Ereignis in `files`. Jeder Eintrag von `files`:

| Feld | Bedeutung |
|-------|---------|
| `path` | Pfad relativ zum Arbeitsverzeichnis. |
| `hash` | SHA-256 der Datei-Bytes in Hex. Leer, wenn die Datei nicht gelesen wurde. |
| `text` | Der Text der Datei. Fehlt, wenn sie nicht gelesen wurde. |
| `skipped` | Warum die Datei nicht gelesen wurde. Fehlt, wenn `text` gesetzt ist. |

Der Host liest nur reguläre Textdateien im Git-Wurzelverzeichnis des Arbeitsverzeichnisses, die Git nicht ignoriert.
Außerhalb eines Git-Repositorys ist das Arbeitsverzeichnis selbst die Grenze, und nichts wird gegen Ignore-Regeln geprüft. Symbolische Links, die
aus der Grenze hinausführen, werden abgelehnt.

| `skipped` | Bedeutung |
|-----------|---------|
| `missing` | Der Pfad existiert nicht oder ist keine reguläre Datei. |
| `outside` | Der Pfad ist absolut, beginnt mit `~` oder verlässt das erlaubte Verzeichnis per `..` oder Link. |
| `ignored` | Git ignoriert die Datei. |
| `not_text` | Die Datei ist kein gültiges UTF-8. |
| `too_large` | Die Datei ist größer als `read_max_file_bytes`. |

Grenzen: höchstens `read_max_files` Dateien je Antwort und höchstens `read_max_file_bytes` Byte je Datei, mit den eigenen Obergrenzen des Hosts
von 200 Dateien und 65536 Byte. Ein Plugin darf sie senken, nicht anheben. Abgelehnte Einträge zählen gegen das Dateilimit. Ein Glob enthält
`*`, `?` oder `[`; jeder andere Eintrag ist ein Pfad. In einem Repository listet Git die Dateien, auf die ein Glob passt, auch noch nicht
verfolgte, aber nie ignorierte.

Wann eine Datei erneut gesendet wird:

- Vor `prompt.submit` und `tool.after` vergleicht der Host jede gesendete Datei mit der Disk. Eine Datei mit geändertem Inhalt wird mit neuem
  Text eingereiht. Eine verschwundene wird einmal als `missing` eingereiht.
- Nur vor `prompt.submit` werden auch Dateien gelesen, die zu einem früher genannten Glob passen und noch nicht gesendet wurden, eine neue
  passende Datei kommt also mit dem nächsten Prompt an.
- Eine zu große oder nicht textuelle Datei wird erst wieder gesendet, wenn sie sich ändert.

## Reihenfolge, Zeitgrenzen und Fehlschläge

### Reihenfolge der Plugins

Plugins werden nacheinander in der Reihenfolge der `plugins`-Liste gefragt. Der Abschnitt Ereignisse sagt, wo die erste Antwort Vorrang hat und wo
jedes Plugin das Ergebnis des vorigen sieht. Bei den anderen Effekten addieren sich die Antworten.

### Zeitgrenzen

Kommt vom Plugin kein Lebenszeichen, wartet Octomind nur eine begrenzte Zeit auf die Antwort auf eine Anfrage.

- `initialize`: `timeout_seconds` des Eintrags, sonst 30 Sekunden. Das ist die ganze Wartezeit: eine `progress`-Benachrichtigung verlängert sie nicht.
- Jedes andere Ereignis: das Plugin deklariert die Sekunden in `timeouts` je Ereignisname, sonst gelten 30 Sekunden. `timeout_seconds` des Eintrags
  kann die Grenze nur senken: mit `timeout_seconds = 300` und ohne Deklaration bleibt sie 30 Sekunden. Sie liegt nie unter 1 oder über 3600 Sekunden.
- Über `stdio` und `socket` startet eine `progress`-Benachrichtigung zur Anfrage das Warten neu. Ein Plugin, das länger als seine Grenze braucht,
  sendet beim Arbeiten ab und zu eine und gilt nicht als tot. Egal was ankommt, Octomind hört 3600 Sekunden nach dem Senden auf zu warten. Über
  `http` ist die Grenze die ganze Wartezeit.
- `session.end` bekommt höchstens 5 Sekunden.
- Benachrichtigungen haben dieselbe Grenze für das Schreiben in die Verbindung. Über `http` sind es 10 Sekunden.

### Fehlschläge

Ein Ereignis scheitert, wenn das Plugin nicht rechtzeitig antwortet, die Verbindung geschlossen ist, das Plugin ein `error` sendet oder die Antwort
unlesbar ist. Der Agent macht ohne die Antwort weiter; keine Effekte des Ereignisses werden angewandt. Octomind reiht einen Hinweis ein:
`plugin 'name' did not answer EVENT: reason`. Jedes beantwortete Ereignis setzt den Fehlerzähler auf null.

Nach 3 Fehlschlägen in Folge wird das Plugin pausiert, mit dem Hinweis
`plugin 'name' did not answer 3 events in a row; octomind goes on without it and tries again in 30s`. Ein pausiertes Plugin bekommt nichts. Nach der
Pause geht das nächste abonnierte Ereignis probeweise raus. Antwortet das Plugin, ist es zurück, mit dem Hinweis `plugin 'name' answers again`.
Sonst wird es doppelt so lang pausiert, bis zu 600 Sekunden. Eine Pause dauert nie den Rest der Sitzung.

Wird eine `stdio`- oder `socket`-Verbindung geschlossen, verbindet Octomind vor dem nächsten Ereignis neu und wiederholt `initialize`. Das Plugin
kann sein Wissen verloren haben, dieses Ereignis trägt also die volle Nachrichtenliste mit `messages_reset`.

Ein Hinweis, von Octomind eingereiht oder vom Plugin als `notice` gesendet, geht auf die Standardfehlerausgabe, und nur, wenn sie ein Terminal ist
und das Ausgabeformat nicht `jsonl`. Mit `--format jsonl`, bei in Datei oder Pipe umgeleiteter Fehlerausgabe und für ACP- und WebSocket-Clients
werden Hinweise verworfen.

Die Hinweise, dass ein Plugin pausiert ist oder seinen Handshake nicht geschafft hat, sind die Ausnahme. Wo kein Hinweis gezeigt wird, meldet
Octomind denselben Text als Fehler: `octomind run` gibt ihn in jedem Ausgabeformat auf der Standardfehlerausgabe aus, und die ACP- und
WebSocket-Server schreiben ihn in ihr Log (`acp-debug.log`, `websocket-debug.log` im Logverzeichnis).

Während ein Plugin pausiert ist, bleiben seine Kontextblöcke, angepinnten Blöcke und Befehle, wie sie waren. Ein Plugin mit gescheitertem ersten
Handshake ist für die Sitzung aus, mit einem Hinweis; es bekommt nichts und wird nichts gefragt, und die nächste Sitzung versucht es erneut.

### Über ein Fortsetzen hinweg

Ein Plugin hält seinen Zustand selbst, nach `session_id`. Je Plugin speichert Octomind zwei Dinge mit der Sitzung: seine angepinnten Blöcke und
seine Statusfelder. Beim Fortsetzen hat `session.start` `source` `resume`, die gespeicherten Einträge werden für verbundene Plugins
wiederhergestellt, die nicht verbundener verworfen. Jedes Plugin bekommt dann mit dem nächsten Ereignis die volle Nachrichtenliste mit
`messages_reset` true. Alles andere, was ein Plugin früher gesetzt hat, etwa Kontextblöcke, ist nicht gespeichert und muss erneut gesendet werden.

## Tutorial: ein Plugin in fünf Schritten

Dieses Tutorial baut ein Python-Programm, `plugin.py`, und fügt je Schritt ein Verhalten hinzu. Nach Schritt 5 verweigert das Plugin gefährliche
Shell-Befehle, gibt dem Modell eine Daueranweisung, kürzt lange Tool-Ergebnisse und schickt den Agenten nach einem Zug mit geänderten Dateien einmal
zurück an die Arbeit. Es nutzt nur die Python-Standardbibliothek. Das fertige Programm steht am Ende.

Starte nach jedem Schritt Octomind neu. Ein `stdio`-Plugin startet einmal je Octomind-Prozess und behält seinen Code bis zu dessen Ende. Starte eine
Sitzung im Terminal mit `octomind run`; Hinweise erscheinen nur in einem interaktiven Terminal (siehe [Fehlschläge](#fehlschläge)).

### Wo du suchst, wenn nichts passiert

Jeder Schritt endet mit eigenen Prüfungen. Die folgenden gelten für alle Schritte:

- Die Standardfehlerausgabe des Plugins geht ins Debug-Log, je Zeile als `Plugin 'tutorial' stderr: ...`. Schalte das Debug-Log mit
  `log_level = "debug"` in `config.toml` ein (nötig, um den Handshake zu sehen) oder mit `/loglevel debug` in einer laufenden Sitzung. Siehe
  [Debug-Modus](../troubleshooting/01-common-issues.de.md#debug-modus).
- Ein gescheitertes Ereignis steht im Debug-Log als `Plugin 'tutorial' did not answer EVENT: reason` und erscheint als Hinweis im interaktiven Terminal.
- Dieses Programm deklariert 5 Sekunden je Ereignis. Eine langsamere Antwort ist ein Fehlschlag, und Octomind sendet `cancel` zu der Anfrage.
- Octomind sendet nur die Ereignisse in `subscribe`. Ein Name darin, der kein Ereignis ist, wird verworfen, und nur das Debug-Log sagt es.
- Eine Zeile auf der Standardausgabe, die keine JSON-RPC-Antwort ist, wird ignoriert. Schreibe Logzeilen auf die Standardfehlerausgabe.

### Schritt 1: Handshake und ein Hinweis beim Sitzungsstart

Du bekommst ein Programm, das Octomind startet, Octomind sagt, welche Ereignisse es will, und beim Sitzungsstart eine Zeile zeigt.

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5

HANDLERS = {}


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

Das Programm liest eine Anfrage je Zeile. Eine Anfrage mit `id` bekommt eine Antwort mit derselben `id`; eine ohne ist eine Benachrichtigung und
bekommt keine. Die Handshake-Antwort baut `subscribe` und `timeouts` aus den registrierten Handlern, spätere Schritte fügen also nur einen Handler
hinzu. Ein Handler mit Ausnahme wird mit `error` beantwortet, Octomind meldet den Grund also sofort und wartet nicht auf die Zeitgrenze.

Füge den Eintrag mit dem echten Pfad der Datei in die `plugins`-Liste der `config.toml` ein:

```toml
[[plugins]]
name = "tutorial"
type = "stdio"
command = "python3"
args = ["/absolute/path/to/plugin.py"]
```

Was du sehen solltest: beim Sitzungsstart eine gedimmte Zeile `tutorial plugin is connected`. Mit Debug-Log außerdem
`Plugin 'tutorial' stderr: subscribing to session.start` und `Plugin 'tutorial' stderr: session.start <session id>`.

Wenn nichts erscheint:

- Kein Hinweis und keine Fehlerzeile: der Eintrag hat `enabled = false`, oder `roles` führt die Rolle der Sitzung nicht, oder die Ausgabe ist kein
  interaktives Terminal. Prüfe das Debug-Log.
- `plugin 'tutorial' is off for this session: ...`: der Handshake ist gescheitert, der Grund folgt dem Doppelpunkt. Beginnt er mit
  `Failed to start plugin`, wurde `python3` oder der Pfad nicht gefunden.
- Die Zeile `subscribing to` fehlt im Debug-Log: das Programm startete nicht, oder es liest seine Standardeingabe nicht.

### Schritt 2: einen gefährlichen Shell-Befehl verweigern

Du bekommst ein Plugin, das einen Tool-Aufruf stoppt, dessen Argument `command` `rm -rf` oder `git push --force` enthält. Das Modell bekommt den
Grund als Ergebnis, und der Befehl läuft nicht.

Füge das über `def answer_for` ein, die Konstante am Dateianfang:

```python
BLOCKED_COMMANDS = ("rm -rf", "git push --force")


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}
```

`tool.before` trägt die `calls` einer Runde, je mit `id`, `tool` und `arguments`. Ein Effekt `deny` benennt den Aufruf per `call_id` und gibt
`reason`. Der Handler liest das Argument `command`, das Shell-Tools nutzen. Ein Tool, das sein Befehlsargument anders nennt, wird nicht geprüft.

Ausführen: starte Octomind neu und bitte `Run this shell command and tell me what happens: echo rm -rf demo`. Der Befehl ist harmlos, es geht also
nichts verloren, falls das Plugin ihn nicht stoppt.

Was du sehen solltest: das Modell sagt, der Aufruf wurde verweigert, und zitiert `tutorial plugin: 'rm -rf' is not allowed here`. Das Debug-Log hat
die Zeile `Plugin 'tutorial' stderr: denied <call id>: echo rm -rf demo`.

Wenn nichts verweigert wird:

- Die Zeile `subscribing to` führt `tool.before` nicht: der Handler ist nicht registriert, Octomind sendet das Ereignis also nie.
- Keine `denied`-Zeile: das Tool nennt sein Argument anders. Füge `log(json.dumps(call))` als erste Zeile der Schleife ein, um die Namen zu sehen.
- Eine Regel von Octomind hat den Aufruf vorher verweigert. Er kommt dann mit gesetztem `denied`, und das Plugin wird nicht gefragt.
- Ein früheres Plugin der Liste sendete zuerst ein `deny`. Spätere werden nicht gefragt.

### Schritt 3: dem Modell eine Daueranweisung geben

Du bekommst einen Text, den Octomind einmal in die Historie schreibt, sodass das Modell ihn in jeder späteren Anfrage sieht.

Füge das über `def answer_for` ein, die Konstante am Dateianfang:

```python
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."


@on("prompt.submit")
def prompt_submit(params):
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}
```

`prompt.submit` kommt, wenn der Nutzer einen Prompt sendet, bevor das Modell ihn sieht. Ein Effekt `context` enthält benannte Blöcke. Octomind
schreibt einen Block in die Historie, wenn er neu ist oder sein Text sich geändert hat, derselbe Block bei jedem Prompt fügt ihn also einmal ein.
Ein Block ohne `text` entfernt ihn; die schon geschriebene Kopie bleibt.

Ausführen: starte Octomind neu und sende einen beliebigen Prompt.

Was du sehen solltest: die Antwort endet mit der Zeile `tutorial-ok`. Um nicht darauf zu vertrauen, dass das Modell der Anweisung folgt, frage
`Quote every instruction you were given that is not in your system prompt.`

Wenn die Anweisung fehlt:

- Die Zeile `subscribing to` führt `prompt.submit` nicht.
- Das Modell hat die Anweisung ignoriert. Bitte es, sie wie oben zu zitieren.

### Schritt 4: ein langes Ergebnis kürzen

Du bekommst ein Plugin, das ein langes Tool-Ergebnis auf die ersten 1000 Zeichen kürzt und dem Modell sagt, wo der volle Text liegt.

Füge die Konstanten am Dateianfang und den Handler über `def answer_for` ein. Ergänze in der Antwort auf `initialize` nach `"timeouts"` die Zeile
`"options": {"min_output_tokens": MIN_OUTPUT_TOKENS},`.

```python
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}
```

`tool.after` kommt nach einer Runde Tool-Aufrufe, bevor das Modell die Ergebnisse sieht. Die Option `min_output_tokens` bittet Octomind, den Text
eines Ergebnisses nur ab 500 Token zu senden; bei kleineren fehlt `result`. Ein Aufruf mit `replaceable` true kann ersetzt werden, sein Original
bleibt lesbar. In `text` ersetzt Octomind `{original_path}` durch den Pfad der gespeicherten Originaldatei, weil `keep_original` true ist.

Ausführen: starte Octomind neu und verlange eine Datei mit mehr als 2000 Zeichen, zum Beispiel `Show me the whole text of
doc/integration/05-plugins.md` in einem Checkout von Octomind.

Was du sehen solltest: das Debug-Log hat `Plugin 'tutorial' stderr: shortening <call id>: <n> characters`, und das Modell kann die letzte Zeile des
Ergebnisses zitieren, die mit `[shortened by the tutorial plugin` beginnt.

Wenn das Ergebnis nicht gekürzt wird:

- Keine `shortening`-Zeile: das Ergebnis liegt unter etwa 500 Token und kam ohne Text, oder es ist kein reiner Text und `replaceable` ist false.
  Octomind kürzt sehr große Ergebnisse auch selbst, bevor das Plugin sie sieht.
- Eine `shortening`-Zeile, aber das Modell sieht noch das ganze Ergebnis: Octomind konnte das Original nicht dort speichern, wo der Agent es lesen
  kann, und lässt das Ergebnis, wie es ist. `can_read_saved_output` in `session.start` ist false, wenn der Agent kein Tool zum Dateilesen hat.
- Die Zeile `subscribing to` führt `tool.after` nicht.

### Schritt 5: den Agenten einmal zurück an die Arbeit schicken

Du bekommst ein Plugin, das den Agenten nach einem Zug mit geänderten Dateien einen weiteren Durchgang machen lässt, um seine Änderungen neu zu lesen.

Füge die Konstanten am Dateianfang und den Handler über `def answer_for` ein. Ändere `prompt_submit` aus Schritt 3 so, dass es die Sitzung zuerst
vergisst.

```python
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

sessions_continued = set()


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}
```

`turn.end` kommt, wenn der Agent ohne Tool-Aufruf stoppt. `changes` listet die von den Aufrufen des Zuges geänderten Dateien. `turn` ist `user`,
wenn der Zug zur Aufgabe des Nutzers gehört. Ein Effekt `continue` liefert den Text, der zur nächsten Eingabe des Agenten wird. Die Menge merkt sich,
dass diese Sitzung ihren zusätzlichen Durchgang schon hatte, und `prompt.submit` leert sie, damit jeder neue Prompt einen bekommt. Octomind stoppt
außerdem nach 5 Fortsetzungen je Zug, egal was das Plugin sendet.

Ausführen: starte Octomind neu und bitte `Create a file hello.txt with a one-line greeting.`

Was du sehen solltest: nach der ersten Antwort arbeitet der Agent erneut, liest die Datei neu und gibt eine zweite Antwort. Das Debug-Log hat
`Plugin 'tutorial' stderr: continuing <session id>`.

Wenn der Agent nicht zurück an die Arbeit geht:

- Keine `continuing`-Zeile: `changes` war leer, weil kein Aufruf eine Datei geändert hat; oder `turn` war `system`, weil ein Hintergrundergebnis,
  Zeitplan oder Hook den Zug startete; oder die Sitzung hatte ihren Durchgang in diesem Zug schon.
- Eine `continuing`-Zeile, aber kein zweiter Durchgang: der Nutzer stoppte den Zug mit Ctrl+C, oder Octomind war schon 5 Fortsetzungen gefolgt. Das
  Debug-Log sagt dann `Plugin asked to continue the turn after 5 continuations; ending it`.
- Die Zeile `subscribing to` führt `turn.end` nicht.

### Das ganze Programm

```python
import json
import sys

PROTOCOL_VERSION = 1
EVENT_TIME_LIMIT_SECONDS = 5
MIN_OUTPUT_TOKENS = 500
MAX_RESULT_CHARS = 2000
KEPT_RESULT_CHARS = 1000
BLOCKED_COMMANDS = ("rm -rf", "git push --force")
EXTRA_INSTRUCTION = "End every answer with the line: tutorial-ok."
REVIEW_REQUEST = "Re-read the files you changed and fix any mistake you find. Then give your final answer."

HANDLERS = {}
sessions_continued = set()


def on(event):
    def register(handler):
        HANDLERS[event] = handler
        return handler

    return register


def log(text):
    print(text, file=sys.stderr, flush=True)


def initialize(params):
    log("subscribing to " + ", ".join(HANDLERS))
    return {
        "protocol": PROTOCOL_VERSION,
        "plugin": {"name": "tutorial", "version": "0.1.0"},
        "subscribe": list(HANDLERS),
        "timeouts": {event: EVENT_TIME_LIMIT_SECONDS for event in HANDLERS},
        "options": {"min_output_tokens": MIN_OUTPUT_TOKENS},
    }


@on("session.start")
def session_start(params):
    log("session.start " + params["session_id"])
    return {"notice": ["tutorial plugin is connected"]}


@on("tool.before")
def tool_before(params):
    denials = []
    for call in params["calls"]:
        arguments = call["arguments"]
        command = arguments.get("command") if isinstance(arguments, dict) else None
        if not isinstance(command, str):
            continue
        for blocked in BLOCKED_COMMANDS:
            if blocked in command:
                log("denied " + call["id"] + ": " + command)
                reason = "tutorial plugin: '" + blocked + "' is not allowed here"
                denials.append({"call_id": call["id"], "reason": reason})
                break
    return {"deny": denials} if denials else {}


@on("prompt.submit")
def prompt_submit(params):
    sessions_continued.discard(params["session_id"])
    return {"context": [{"name": "tutorial-instruction", "text": EXTRA_INSTRUCTION}]}


@on("tool.after")
def tool_after(params):
    replacements = []
    for call in params["calls"]:
        text = call.get("result")
        if text is None or not call.get("replaceable") or len(text) <= MAX_RESULT_CHARS:
            continue
        log("shortening " + call["id"] + ": " + str(len(text)) + " characters")
        shortened = text[:KEPT_RESULT_CHARS] + "\n[shortened by the tutorial plugin; full output: {original_path}]"
        replacements.append({"call_id": call["id"], "text": shortened, "keep_original": True})
    return {"replace": replacements} if replacements else {}


@on("turn.end")
def turn_end(params):
    session_id = params["session_id"]
    if params["turn"] != "user" or not params["changes"] or session_id in sessions_continued:
        return {}
    sessions_continued.add(session_id)
    log("continuing " + session_id)
    return {"continue": REVIEW_REQUEST}


def answer_for(request):
    method = request["method"]
    if method == "initialize":
        return initialize(request["params"])
    handler = HANDLERS.get(method)
    return handler(request["params"]) if handler else {}


def main():
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue  # a notification such as `cancel`: no answer
        response = {"jsonrpc": "2.0", "id": request["id"]}
        try:
            response["result"] = answer_for(request)
        except Exception as error:
            log("failed " + request["method"] + ": " + repr(error))
            response["error"] = {"code": -32603, "message": str(error)}
        sys.stdout.write(json.dumps(response) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
```

## Sicherheitshinweise

- Ein Plugin läuft als der Nutzer, der Octomind gestartet hat, ohne Sandbox von Octomind. Füge nur Programme hinzu, denen du vertraust.
- Ein Plugin sieht, was die Sitzung enthält: System-Prompt, jede Nachricht samt Tool-Argumenten und -Ergebnissen, Arbeitsverzeichnis, Git-Remote-URL,
  Tool-Liste und den Text jeder Datei, die es mit `read` liest. Tool-Ergebnisse können Geheimnisse enthalten, die auch das Modell sah.
  `result_chars` und `min_output_tokens` verringern, was gesendet wird.
- Mit `type = "http"` verlässt all das die Maschine im Körper jedes POST an `url`. Nutze `https://`; eine einfache `http://`-URL wird akzeptiert und
  sendet unverschlüsselt. Header des Eintrags gehen mit jeder Anfrage, Werte mit `{{ENV:KEY}}` werden beim Verbinden aus der Umgebung gelesen.
- Ein `socket`-Plugin, das Octomind überlebt, kann andere Octomind-Prozesse bedienen und also Daten mehrerer Sitzungen halten.
- Der Download beim ersten Einsatz braucht `https`, passende SHA-256 und ein mit dem Schlüssel des Eintrags signiertes Manifest. Das schützt vor
  veränderten Downloads, nicht vor einem bösartigen, aber korrekt signierten Plugin. Prüfe `install_key`, bevor du einen Eintrag von anderen übernimmst.
